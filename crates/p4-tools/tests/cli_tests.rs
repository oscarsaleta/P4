use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use p4_engine::builtin_examples;
use serde_json::Value;

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("p4-{prefix}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn p4_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_p4"))
}

#[test]
fn cli_render_emits_svg_pdf_tikz_and_png() {
    let tmp = TempDir::new("cli-render");
    let saddle = builtin_examples()
        .into_iter()
        .find(|p| p.name == "Linear Saddle")
        .unwrap();
    let proj_path = tmp.0.join("saddle.json");
    fs::write(&proj_path, serde_json::to_string_pretty(&saddle).unwrap()).unwrap();

    // SVG
    let svg_path = tmp.0.join("out.svg");
    let status = p4_bin()
        .args([
            "render",
            proj_path.to_str().unwrap(),
            "-o",
            svg_path.to_str().unwrap(),
            "--legend",
            "--auto-portrait",
            "--width",
            "400",
            "--height",
            "300",
            "--direction-field",
            "8",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let svg = fs::read_to_string(&svg_path).unwrap();
    assert!(svg.contains("<svg "));
    assert!(svg.contains("Saddle</text>"));

    // PDF
    let pdf_path = tmp.0.join("out.pdf");
    let status = p4_bin()
        .args([
            "render",
            proj_path.to_str().unwrap(),
            "-o",
            pdf_path.to_str().unwrap(),
            "--view",
            "plane",
            "--legend",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let pdf = fs::read(&pdf_path).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4\n"));
    assert!(pdf.windows(6).any(|w| w == b"%%EOF\n"));

    // TikZ
    let tex_path = tmp.0.join("out.tex");
    let status = p4_bin()
        .args([
            "render",
            proj_path.to_str().unwrap(),
            "-o",
            tex_path.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let tex = fs::read_to_string(&tex_path).unwrap();
    assert!(tex.contains("\\begin{tikzpicture}"));

    // PNG
    let png_path = tmp.0.join("out.png");
    let status = p4_bin()
        .args([
            "render",
            proj_path.to_str().unwrap(),
            "-o",
            png_path.to_str().unwrap(),
            "--width",
            "320",
            "--height",
            "240",
            "--scale",
            "1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let png = fs::read(&png_path).unwrap();
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn cli_batch_directory_and_manifest() {
    let tmp = TempDir::new("cli-batch");
    let examples = builtin_examples();
    let saddle = examples.iter().find(|p| p.name == "Linear Saddle").unwrap();
    let lv = examples
        .iter()
        .find(|p| p.name == "Lotka–Volterra")
        .unwrap();

    let dir = tmp.0.join("projects");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("01_saddle.json"),
        serde_json::to_string_pretty(saddle).unwrap(),
    )
    .unwrap();
    fs::write(
        dir.join("02_lv.json"),
        serde_json::to_string_pretty(lv).unwrap(),
    )
    .unwrap();

    // Directory batch via `p4 study --batch`
    let out_dir = tmp.0.join("dir_summary.json");
    let status = p4_bin()
        .args([
            "study",
            "--batch",
            dir.to_str().unwrap(),
            "-o",
            out_dir.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let summary: Value = serde_json::from_str(&fs::read_to_string(&out_dir).unwrap()).unwrap();
    assert_eq!(summary["total"], 2);
    assert_eq!(summary["passed"], 2);
    assert_eq!(summary["failed"], 0);

    // Passing manifest via `p4 batch`
    let saddle_out = p4_bin()
        .args(["study", dir.join("01_saddle.json").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(saddle_out.status.success());
    let saddle_study: Value = serde_json::from_slice(&saddle_out.stdout).unwrap();
    let saddle_count = saddle_study["singularities"].as_array().unwrap().len();

    let manifest_ok = tmp.0.join("manifest_ok.json");
    fs::write(
        &manifest_ok,
        serde_json::json!({
            "projects": [
                {
                    "path": "projects/01_saddle.json",
                    "expected_singularities": saddle_count,
                    "require_poincare_hopf_valid": true
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let status = p4_bin()
        .args(["batch", manifest_ok.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(status.success());

    // Failing manifest returns exit code 4
    let manifest_fail = tmp.0.join("manifest_fail.json");
    fs::write(
        &manifest_fail,
        serde_json::json!({
            "projects": [
                {
                    "path": "projects/01_saddle.json",
                    "expected_singularities": 999
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let status = p4_bin()
        .args(["batch", manifest_fail.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(4));
}
