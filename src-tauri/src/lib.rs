use std::path::Path;
use std::process::Command;
use tauri_plugin_dialog::DialogExt;

const REPO_URL: &str = "https://github.com/oscarsaleta/P4";
const REPO_URL_PREFIX: &str = "https://github.com/oscarsaleta/P4/";
const MAX_EXTERNAL_URL_LEN: usize = 2048;

#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
struct DesktopInfo {
    version: String,
    os: String,
    arch: String,
    is_appimage: bool,
}

#[tauri::command]
fn get_desktop_info() -> DesktopInfo {
    DesktopInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        is_appimage: cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some(),
    }
}

fn validate_external_url(url: &str) -> Result<(), String> {
    if url.len() > MAX_EXTERNAL_URL_LEN {
        return Err("URL exceeds maximum allowed length".to_string());
    }
    if url != REPO_URL && !url.starts_with(REPO_URL_PREFIX) {
        return Err("Only links to the official P4 GitHub repository are allowed".to_string());
    }
    if url.contains("..") {
        return Err("Invalid URL path".to_string());
    }
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\'' | '\\'))
    {
        return Err("URL contains disallowed characters".to_string());
    }
    Ok(())
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    validate_external_url(&url)?;

    #[cfg(target_os = "macos")]
    let spawn_result = Command::new("open").arg(&url).spawn();

    #[cfg(target_os = "windows")]
    let spawn_result = Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &url])
        .spawn();

    #[cfg(target_os = "linux")]
    let spawn_result = Command::new("xdg-open").arg(&url).spawn();

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    return Err("Opening external links is not supported on this operating system".to_string());

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    spawn_result
        .map(|_| ())
        .map_err(|e| format!("Failed to open browser: {e}"))
}

fn file_filter_for_filename(filename: &str) -> Option<(&'static str, &'static [&'static str])> {
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)?;
    match ext.as_str() {
        "json" => Some(("P4 Project", &["json"])),
        "svg" => Some(("SVG Vector Image", &["svg"])),
        "pdf" => Some(("PDF Document", &["pdf"])),
        "tex" => Some(("LaTeX / TikZ Source", &["tex"])),
        "png" => Some(("PNG Image", &["png"])),
        _ => None,
    }
}

#[tauri::command]
async fn save_file(
    app: tauri::AppHandle,
    filename: String,
    bytes: Vec<u8>,
) -> Result<bool, String> {
    let mut dialog = app.dialog().file().set_file_name(&filename);

    if let Some((label, exts)) = file_filter_for_filename(&filename) {
        dialog = dialog.add_filter(label, exts);
    }

    let (tx, mut rx) = tauri::async_runtime::channel(1);
    dialog.save_file(move |file_path| {
        let _ = tx.try_send(file_path);
    });

    let Some(file_path) = rx.recv().await.flatten() else {
        return Ok(false);
    };

    let path = file_path
        .into_path()
        .map_err(|e| format!("Invalid save path: {e}"))?;
    tauri::async_runtime::spawn_blocking(move || std::fs::write(&path, bytes))
        .await
        .map_err(|e| format!("Save task failed: {e}"))?
        .map_err(|e| format!("Failed to save file: {e}"))?;
    Ok(true)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            save_file,
            get_desktop_info,
            open_external_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running P4 desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_info_reports_package_version_and_platform() {
        let info = get_desktop_info();
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert!(!info.os.is_empty());
        assert!(!info.arch.is_empty());
    }

    #[test]
    fn save_file_command_is_async_and_send() {
        fn assert_async_send<F, Fut>(_: F)
        where
            F: Fn(tauri::AppHandle, String, Vec<u8>) -> Fut,
            Fut: std::future::Future<Output = Result<bool, String>> + Send,
        {
        }
        assert_async_send(save_file);
    }

    #[test]
    fn validate_external_url_accepts_official_p4_urls() {
        assert!(validate_external_url("https://github.com/oscarsaleta/P4").is_ok());
        assert!(
            validate_external_url("https://github.com/oscarsaleta/P4/releases/tag/v9.2.0").is_ok()
        );
        assert!(validate_external_url(
            "https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_universal.dmg"
        )
        .is_ok());
        assert!(validate_external_url(
            "https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_x64-setup.exe"
        )
        .is_ok());
        assert!(validate_external_url(
            "https://github.com/oscarsaleta/P4/releases/download/v9.2.0/P4_9.2.0_amd64.AppImage"
        )
        .is_ok());
    }

    #[test]
    fn validate_external_url_rejects_untrusted_or_malformed_urls() {
        let rejected = [
            "http://github.com/oscarsaleta/P4",
            "https://github.com/other/repo",
            "https://github.com/oscarsaleta/P4-evil/releases/latest",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://github.com/oscarsaleta/P4/releases/../secret",
            "https://github.com/oscarsaleta/P4/releases/latest with space",
            "https://github.com/oscarsaleta/P4/releases/\"quoted\"",
            "https://github.com/oscarsaleta/P4/releases/'quoted'",
            "https://github.com/oscarsaleta/P4/releases\\backslash",
            "https://github.com/oscarsaleta/P4/releases/latest\n",
        ];
        for url in rejected {
            assert!(
                validate_external_url(url).is_err(),
                "expected URL to be rejected: {url}"
            );
        }
        let too_long = format!(
            "https://github.com/oscarsaleta/P4/{}",
            "a".repeat(MAX_EXTERNAL_URL_LEN)
        );
        assert!(validate_external_url(&too_long).is_err());
    }

    #[test]
    fn file_filter_covers_all_export_extensions() {
        assert_eq!(
            file_filter_for_filename("portrait.json"),
            Some(("P4 Project", &["json"][..]))
        );
        assert_eq!(
            file_filter_for_filename("portrait.svg"),
            Some(("SVG Vector Image", &["svg"][..]))
        );
        assert_eq!(
            file_filter_for_filename("portrait.PDF"),
            Some(("PDF Document", &["pdf"][..]))
        );
        assert_eq!(
            file_filter_for_filename("portrait.TEX"),
            Some(("LaTeX / TikZ Source", &["tex"][..]))
        );
        assert_eq!(
            file_filter_for_filename("portrait@2x.png"),
            Some(("PNG Image", &["png"][..]))
        );
        assert_eq!(file_filter_for_filename("README"), None);
        assert_eq!(file_filter_for_filename("archive.zip"), None);
    }
}
