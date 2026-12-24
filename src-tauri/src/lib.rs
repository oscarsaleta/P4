use std::path::Path;
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
fn save_file(app: tauri::AppHandle, filename: String, bytes: Vec<u8>) -> Result<bool, String> {
    let mut dialog = app.dialog().file().set_file_name(&filename);

    if let Some(ext) = Path::new(&filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
    {
        match ext.as_str() {
            "json" => {
                dialog = dialog.add_filter("P4 Project", &["json"]);
            }
            "svg" => {
                dialog = dialog.add_filter("SVG Vector Image", &["svg"]);
            }
            "png" => {
                dialog = dialog.add_filter("PNG Image", &["png"]);
            }
            _ => {}
        }
    }

    let Some(file_path) = dialog.blocking_save_file() else {
        return Ok(false);
    };

    let path = file_path
        .into_path()
        .map_err(|e| format!("Invalid save path: {e}"))?;
    std::fs::write(&path, bytes).map_err(|e| format!("Failed to save file: {e}"))?;
    Ok(true)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![save_file])
        .run(tauri::generate_context!())
        .expect("error while running P4 desktop application");
}
