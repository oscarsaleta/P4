use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        Self(std::env::temp_dir().join(format!("p4_unified_cli_{pid}_{id}_{name}")))
    }

    fn path(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn p4_cli_convert_and_study_round_trip() {
    let bin = env!("CARGO_BIN_EXE_p4");
    let inp = TempFile::new("saddle.inp");
    let proj_json = TempFile::new("saddle.json");
    let res_json = TempFile::new("result.json");

    fs::write(
        inp.path(),
        "0\n1\n8\n0.01\n1\n10 10 10 5\n1 1\nx\n-y\n0\n0\n",
    )
    .unwrap();

    let s_conv = Command::new(bin)
        .args([
            "convert",
            inp.path().to_str().unwrap(),
            "-o",
            proj_json.path().to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(s_conv.success());
    let proj_text = fs::read_to_string(proj_json.path()).unwrap();
    assert!(proj_text.contains("\"xdot\": \"x\""));

    let s_study = Command::new(bin)
        .args([
            "study",
            proj_json.path().to_str().unwrap(),
            "-o",
            res_json.path().to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(s_study.success());
    let res_text = fs::read_to_string(res_json.path()).unwrap();
    assert!(res_text.contains("\"kind\": \"saddle\""));

    // Invalid subcommand -> exit 2
    assert_eq!(
        Command::new(bin)
            .args(["bogus", "file"])
            .status()
            .unwrap()
            .code(),
        Some(2)
    );
}
