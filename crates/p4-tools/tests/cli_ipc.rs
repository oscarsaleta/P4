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
        Self(std::env::temp_dir().join(format!("p4_cli_ipc_{pid}_{id}_{name}")))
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

fn temp_file(name: &str) -> TempFile {
    TempFile::new(name)
}

#[test]
fn lyapunov_cli_maple_and_reduce_round_trip() {
    let bin = env!("CARGO_BIN_EXE_lyapunov");
    let inp = temp_file("lyp_nonzero.inp");
    let out_maple = temp_file("lyp_maple.out");
    let out_reduce = temp_file("lyp_reduce.out");

    // z' = i*z + z^2 + i*z*w => V_code(3) = -2 * Im(1 * i) = -2
    fs::write(inp.path(), "0\n3\n1e-8\n2\n2 0 1 0\n1 1 0 1\n").unwrap();

    let status = Command::new(bin)
        .args([
            inp.as_str(),
            out_maple.as_str(),
            "MAPLE",
            "LINUX",
            "/nonexistent/sumtables",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "lyapunov MAPLE exited with {status}");
    let maple_text = fs::read_to_string(out_maple.path()).unwrap();
    let lines: Vec<&str> = maple_text.lines().collect();
    assert_eq!(lines.len(), 6, "unexpected MAPLE output:\n{maple_text}");
    assert_eq!(lines[0], "3");
    let v: f64 = lines[1].parse().unwrap();
    assert!((v + 2.0).abs() < 1e-12);
    assert_eq!(lines[2], "-1");
    assert_eq!(lines[3], "1");
    assert_eq!(lines[4], "1");

    let status_r = Command::new(bin)
        .args([inp.as_str(), out_reduce.as_str()])
        .status()
        .unwrap();
    assert!(status_r.success());
    let reduce_text = fs::read_to_string(out_reduce.path()).unwrap();
    assert!(reduce_text.contains("off echo$"));
    assert!(reduce_text.contains("write \"V(3)="));
    assert!(reduce_text.contains("w:=1$"));
}

#[test]
fn lyapunov_cli_center_returns_zero_sentinel() {
    let bin = env!("CARGO_BIN_EXE_lyapunov");
    let inp = temp_file("lyp_center.inp");
    let out = temp_file("lyp_center.out");

    // Hamiltonian cubic center: z' = i*z + i*z^2*w => V_3=V_5=V_7=0
    fs::write(inp.path(), "0\n3\n1e-10\n1\n2 1 0 1\n").unwrap();
    let status = Command::new(bin)
        .args([inp.as_str(), out.as_str(), "MAPLE"])
        .status()
        .unwrap();
    assert!(status.success());
    let text = fs::read_to_string(out.path()).unwrap();
    assert!(
        text.ends_with("0\n0\n0\n"),
        "expected center sentinel, got:\n{text}"
    );
}

#[test]
fn lyapunov_mpf_cli_handles_subnormal_values() {
    let bin = env!("CARGO_BIN_EXE_lyapunov_mpf");
    let inp = temp_file("lyp_subnormal.inp");
    let out = temp_file("lyp_subnormal.out");

    // prec0 = 2*420 + 2 = 842 => 420 decimal digits requested
    // z' = i*z + z^2 + (1e-400 i)*z*w => V_code(3) = -2e-400
    fs::write(inp.path(), "842\n3\n1e-410\n2\n2 0 1 0\n1 1 0 1e-400\n").unwrap();

    let status = Command::new(bin)
        .args([inp.as_str(), out.as_str(), "MAPLE"])
        .status()
        .unwrap();
    assert!(status.success(), "lyapunov_mpf exited with {status}");
    let text = fs::read_to_string(out.path()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 6, "unexpected output:\n{text}");
    assert_eq!(lines[0], "3");
    assert!(
        lines[1].contains("-2") && lines[1].contains("e-400"),
        "subnormal value lost: '{}'",
        lines[1]
    );
    assert_eq!(lines[2], "-1");
    assert_eq!(lines[3], "1");
    assert_eq!(lines[4], "1");
}

#[test]
fn separatrice_cli_exit_codes_pass_fail_error() {
    let bin = env!("CARGO_BIN_EXE_separatrice");
    let pass_file = temp_file("sep_pass.tmp");
    let fail_file = temp_file("sep_fail.tmp");
    let bad_file = temp_file("sep_bad.tmp");

    // Exact unstable manifold for x'=x, y'=-y+x^2 is y=x^2/3
    fs::write(
        pass_file.path(),
        "0.1\n1\n0\n1\n1 0 1\n2\n0 1 -1\n2 0 1\n1\n2 0.3333333333333333\n",
    )
    .unwrap();
    let s_pass = Command::new(bin).arg(pass_file.path()).status().unwrap();
    assert_eq!(s_pass.code(), Some(1));

    // Wrong orientation (stable=1) => exit 0 (fail)
    fs::write(
        fail_file.path(),
        "0.1\n1\n1\n1\n1 0 1\n2\n0 1 -1\n2 0 1\n1\n2 0.3333333333333333\n",
    )
    .unwrap();
    let s_fail = Command::new(bin).arg(fail_file.path()).status().unwrap();
    assert_eq!(s_fail.code(), Some(0));

    // Malformed input => exit 2 (distinct from pass=1 and fail=0!)
    fs::write(bad_file.path(), "not_a_number\n").unwrap();
    let s_bad = Command::new(bin).arg(bad_file.path()).status().unwrap();
    assert_eq!(s_bad.code(), Some(2));

    // Missing file => exit 2
    let s_missing = Command::new(bin)
        .arg(temp_file("does_not_exist.tmp").path())
        .status()
        .unwrap();
    assert_eq!(s_missing.code(), Some(2));
}

#[test]
fn lyapunov_clis_accept_linear_center_maple_sentinel() {
    let inp = temp_file("lyp_linear_sentinel.inp");
    let out_f64 = temp_file("lyp_linear_f64.out");
    let out_mpf = temp_file("lyp_linear_mpf.out");
    fs::write(inp.path(), "0\n3\n1e-10\n1\n0 0 0 0\n").unwrap();

    for (bin, out) in [
        (env!("CARGO_BIN_EXE_lyapunov"), &out_f64),
        (env!("CARGO_BIN_EXE_lyapunov_mpf"), &out_mpf),
    ] {
        let status = Command::new(bin)
            .args([inp.as_str(), out.as_str(), "MAPLE"])
            .status()
            .unwrap();
        assert!(status.success(), "{bin} exited with {status}");
        let text = fs::read_to_string(out.path()).unwrap();
        assert!(
            text.ends_with("0\n0\n0\n"),
            "expected center sentinel from {bin}, got:\n{text}"
        );
    }
}

#[test]
fn lyapunov_mpf_cli_digits_flags_and_invalid_options() {
    let bin = env!("CARGO_BIN_EXE_lyapunov_mpf");
    let inp = temp_file("lyp_digits.inp");
    let out1 = temp_file("lyp_digits1.out");
    let out2 = temp_file("lyp_digits2.out");
    fs::write(inp.path(), "0\n1\n1e-410\n2\n2 0 1 0\n1 1 0 1e-400\n").unwrap();

    // --digits 500
    let s1 = Command::new(bin)
        .args(["--digits", "500", inp.as_str(), out1.as_str(), "MAPLE"])
        .status()
        .unwrap();
    assert!(s1.success(), "lyapunov_mpf --digits 500 failed: {s1}");
    let t1 = fs::read_to_string(out1.path()).unwrap();
    assert!(t1.contains("-2") && t1.contains("e-400"), "got:\n{t1}");

    // --digits=500
    let s2 = Command::new(bin)
        .args(["--digits=500", inp.as_str(), out2.as_str(), "MAPLE"])
        .status()
        .unwrap();
    assert!(s2.success(), "lyapunov_mpf --digits=500 failed: {s2}");
    let t2 = fs::read_to_string(out2.path()).unwrap();
    assert!(t2.contains("-2") && t2.contains("e-400"), "got:\n{t2}");

    // Invalid --digits 0 => exit 2
    let s_zero = Command::new(bin)
        .args(["--digits", "0", inp.as_str(), out1.as_str()])
        .status()
        .unwrap();
    assert_eq!(s_zero.code(), Some(2));

    // Unknown option --foo => exit 2
    let s_unk = Command::new(bin)
        .args(["--foo", inp.as_str(), out1.as_str()])
        .status()
        .unwrap();
    assert_eq!(s_unk.code(), Some(2));

    // --digits rejected on non-mpf lyapunov => exit 2
    let s_lyp_digits = Command::new(env!("CARGO_BIN_EXE_lyapunov"))
        .args(["--digits", "100", inp.as_str(), out1.as_str()])
        .status()
        .unwrap();
    assert_eq!(s_lyp_digits.code(), Some(2));
}

#[test]
fn clis_accept_quoted_paths_and_reject_huge_num_terms() {
    let lyp_bin = env!("CARGO_BIN_EXE_lyapunov");
    let sep_bin = env!("CARGO_BIN_EXE_separatrice");

    let lyp_inp = temp_file("lyp_quoted.inp");
    let lyp_out = temp_file("lyp_quoted.out");
    fs::write(lyp_inp.path(), "0\n3\n1e-8\n2\n2 0 1 0\n1 1 0 1\n").unwrap();
    let s_lyp_q = Command::new(lyp_bin)
        .args([
            format!("\"{}\"", lyp_inp.as_str()),
            format!("\"{}\"", lyp_out.as_str()),
            "\"MAPLE\"".to_owned(),
        ])
        .status()
        .unwrap();
    assert!(s_lyp_q.success(), "quoted lyapunov failed: {s_lyp_q}");
    assert!(fs::read_to_string(lyp_out.path())
        .unwrap()
        .contains("-1\n1\n1\n"));

    let sep_inp = temp_file("sep_quoted.tmp");
    fs::write(
        sep_inp.path(),
        "0.1\n1\n0\n1\n1 0 1\n2\n0 1 -1\n2 0 1\n1\n2 0.3333333333333333\n",
    )
    .unwrap();
    let s_sep_q = Command::new(sep_bin)
        .arg(format!("\"{}\"", sep_inp.as_str()))
        .status()
        .unwrap();
    assert_eq!(s_sep_q.code(), Some(1));

    // Huge num_terms => exit 3 (lyapunov) and exit 2 (separatrice) without panic/OOM
    let lyp_huge = temp_file("lyp_huge.inp");
    fs::write(lyp_huge.path(), "0\n3\n1e-10\n999999999999\n").unwrap();
    let s_lyp_huge = Command::new(lyp_bin)
        .args([lyp_huge.as_str(), lyp_out.as_str()])
        .status()
        .unwrap();
    assert_eq!(s_lyp_huge.code(), Some(3));

    let sep_huge = temp_file("sep_huge.tmp");
    fs::write(sep_huge.path(), "0.1\n1\n0\n999999999999\n").unwrap();
    let s_sep_huge = Command::new(sep_bin).arg(sep_huge.path()).status().unwrap();
    assert_eq!(s_sep_huge.code(), Some(2));
}
