use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use p4_tools::{parse_lyapunov_args, strip_quotes, OutputMode};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        Self(std::env::temp_dir().join(format!("p4_cli_ext_{pid}_{id}_{name}")))
    }

    fn path(&self) -> &PathBuf {
        &self.0
    }

    fn as_str(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn s(vals: &[&str]) -> Vec<String> {
    vals.iter().map(|v| (*v).to_owned()).collect()
}

#[test]
fn strip_quotes_handles_whitespace_and_quotes() {
    assert_eq!(strip_quotes("  \"hello\"  "), "hello");
    assert_eq!(strip_quotes("plain"), "plain");
    assert_eq!(strip_quotes("\"\""), "");
    assert_eq!(strip_quotes("   "), "");
}

#[test]
fn parse_lyapunov_args_digits_forms_and_errors() {
    let a = parse_lyapunov_args(&s(&["--digits", "120", "in.txt", "out.txt"]), true).unwrap();
    assert_eq!(a.digits, Some(120));
    assert_eq!(a.mode, OutputMode::Reduce);
    assert_eq!(a.input_path, "in.txt");
    assert_eq!(a.output_path, "out.txt");

    let b = parse_lyapunov_args(&s(&["in.txt", "out.txt", "--digits=80", "MAPLE"]), true).unwrap();
    assert_eq!(b.digits, Some(80));
    assert_eq!(b.mode, OutputMode::Maple);

    // --digits 0 rejected
    assert!(parse_lyapunov_args(&s(&["--digits", "0", "in", "out"]), true).is_err());
    assert!(parse_lyapunov_args(&s(&["--digits=0", "in", "out"]), true).is_err());
    // Missing value after --digits
    assert!(parse_lyapunov_args(&s(&["--digits"]), true).is_err());
    // Non-numeric --digits
    assert!(parse_lyapunov_args(&s(&["--digits", "abc", "in", "out"]), true).is_err());
    assert!(parse_lyapunov_args(&s(&["--digits=xyz", "in", "out"]), true).is_err());
    // Rejected when allow_digits == false
    assert!(parse_lyapunov_args(&s(&["--digits", "50", "in", "out"]), false).is_err());
    assert!(parse_lyapunov_args(&s(&["--digits=50", "in", "out"]), false).is_err());
}

#[test]
fn parse_lyapunov_args_modes_bounds_and_quotes() {
    // 4th arg WINDOWS implies MAPLE mode even if 3rd arg is not MAPLE
    let w = parse_lyapunov_args(&s(&["in", "out", "OTHER", "WINDOWS"]), false).unwrap();
    assert_eq!(w.mode, OutputMode::Maple);

    // 5 positional args allowed (sumtables path ignored)
    let five = parse_lyapunov_args(&s(&["in", "out", "MAPLE", "LINUX", "/tmp/st"]), false).unwrap();
    assert_eq!(five.mode, OutputMode::Maple);

    // >5 positional args rejected
    assert!(parse_lyapunov_args(&s(&["a", "b", "c", "d", "e", "f"]), false).is_err());
    // <2 positional args rejected
    assert!(parse_lyapunov_args(&s(&["only_one"]), false).is_err());
    // Empty paths rejected
    assert!(parse_lyapunov_args(&s(&["\"\"", "out"]), false).is_err());
    assert!(parse_lyapunov_args(&s(&["in", "   "]), false).is_err());
    // Unknown option rejected
    assert!(parse_lyapunov_args(&s(&["--unknown", "in", "out"]), false).is_err());
}

#[test]
fn lyapunov_clis_exit_codes_for_missing_input_and_unwritable_output() {
    let missing = TempFile::new("missing.inp");
    let valid_inp = TempFile::new("valid.inp");
    fs::write(valid_inp.path(), "0\n1\n1e-8\n2\n2 0 1 0\n1 1 0 1\n").unwrap();
    // Point output path at a directory so fs::write fails cleanly across platforms.
    let bad_out = std::env::temp_dir();

    for bin in [
        env!("CARGO_BIN_EXE_lyapunov"),
        env!("CARGO_BIN_EXE_lyapunov_mpf"),
    ] {
        let s_missing = Command::new(bin)
            .args([missing.as_str(), valid_inp.as_str()])
            .status()
            .unwrap();
        assert_eq!(
            s_missing.code(),
            Some(3),
            "expected exit 3 for missing input in {bin}"
        );

        let s_out = Command::new(bin)
            .args([valid_inp.as_str(), bad_out.to_str().unwrap()])
            .status()
            .unwrap();
        assert_eq!(
            s_out.code(),
            Some(3),
            "expected exit 3 for unwritable output in {bin}"
        );
    }
}

#[test]
fn separatrice_cli_exit_code_for_missing_args_and_empty_path() {
    let bin = env!("CARGO_BIN_EXE_separatrice");
    assert_eq!(Command::new(bin).status().unwrap().code(), Some(2));
    assert_eq!(
        Command::new(bin).arg("\"\"").status().unwrap().code(),
        Some(2)
    );
    assert_eq!(
        Command::new(bin).args(["a", "b"]).status().unwrap().code(),
        Some(2)
    );
}
