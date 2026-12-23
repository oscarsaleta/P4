use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_file(name: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir().join(format!("p4_cli_ipc_{pid}_{id}_{name}"))
}

#[test]
fn lyapunov_cli_maple_and_reduce_round_trip() {
    let bin = env!("CARGO_BIN_EXE_lyapunov");
    let inp = temp_file("lyp_nonzero.inp");
    let out_maple = temp_file("lyp_maple.out");
    let out_reduce = temp_file("lyp_reduce.out");

    // z' = i*z + z^2 + i*z*w => V_code(3) = -2 * Im(1 * i) = -2
    fs::write(&inp, "0\n3\n1e-8\n2\n2 0 1 0\n1 1 0 1\n").unwrap();

    let status = Command::new(bin)
        .args([
            inp.to_str().unwrap(),
            out_maple.to_str().unwrap(),
            "MAPLE",
            "LINUX",
            "/nonexistent/sumtables",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "lyapunov MAPLE exited with {status}");
    let maple_text = fs::read_to_string(&out_maple).unwrap();
    let lines: Vec<&str> = maple_text.lines().collect();
    assert_eq!(lines.len(), 6, "unexpected MAPLE output:\n{maple_text}");
    assert_eq!(lines[0], "3");
    let v: f64 = lines[1].parse().unwrap();
    assert!((v + 2.0).abs() < 1e-12);
    assert_eq!(lines[2], "-1");
    assert_eq!(lines[3], "1");
    assert_eq!(lines[4], "1");

    let status_r = Command::new(bin)
        .args([inp.to_str().unwrap(), out_reduce.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(status_r.success());
    let reduce_text = fs::read_to_string(&out_reduce).unwrap();
    assert!(reduce_text.contains("off echo$"));
    assert!(reduce_text.contains("write \"V(3)="));
    assert!(reduce_text.contains("w:=1$"));

    let _ = fs::remove_file(&inp);
    let _ = fs::remove_file(&out_maple);
    let _ = fs::remove_file(&out_reduce);
}

#[test]
fn lyapunov_cli_center_returns_zero_sentinel() {
    let bin = env!("CARGO_BIN_EXE_lyapunov");
    let inp = temp_file("lyp_center.inp");
    let out = temp_file("lyp_center.out");

    // Hamiltonian cubic center: z' = i*z + i*z^2*w => V_3=V_5=V_7=0
    fs::write(&inp, "0\n3\n1e-10\n1\n2 1 0 1\n").unwrap();
    let status = Command::new(bin)
        .args([inp.to_str().unwrap(), out.to_str().unwrap(), "MAPLE"])
        .status()
        .unwrap();
    assert!(status.success());
    let text = fs::read_to_string(&out).unwrap();
    assert!(
        text.ends_with("0\n0\n0\n"),
        "expected center sentinel, got:\n{text}"
    );

    let _ = fs::remove_file(&inp);
    let _ = fs::remove_file(&out);
}

#[test]
fn lyapunov_mpf_cli_handles_subnormal_values() {
    let bin = env!("CARGO_BIN_EXE_lyapunov_mpf");
    let inp = temp_file("lyp_subnormal.inp");
    let out = temp_file("lyp_subnormal.out");

    // prec0 = 2*420 + 2 = 842 => 420 decimal digits requested
    // z' = i*z + z^2 + (1e-400 i)*z*w => V_code(3) = -2e-400
    fs::write(&inp, "842\n3\n1e-410\n2\n2 0 1 0\n1 1 0 1e-400\n").unwrap();

    let status = Command::new(bin)
        .args([inp.to_str().unwrap(), out.to_str().unwrap(), "MAPLE"])
        .status()
        .unwrap();
    assert!(status.success(), "lyapunov_mpf exited with {status}");
    let text = fs::read_to_string(&out).unwrap();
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

    let _ = fs::remove_file(&inp);
    let _ = fs::remove_file(&out);
}

#[test]
fn separatrice_cli_exit_codes_pass_fail_error() {
    let bin = env!("CARGO_BIN_EXE_separatrice");
    let pass_file = temp_file("sep_pass.tmp");
    let fail_file = temp_file("sep_fail.tmp");
    let bad_file = temp_file("sep_bad.tmp");

    // Exact unstable manifold for x'=x, y'=-y+x^2 is y=x^2/3
    fs::write(
        &pass_file,
        "0.1\n1\n0\n1\n1 0 1\n2\n0 1 -1\n2 0 1\n1\n2 0.3333333333333333\n",
    )
    .unwrap();
    let s_pass = Command::new(bin).arg(&pass_file).status().unwrap();
    assert_eq!(s_pass.code(), Some(1));

    // Wrong orientation (stable=1) => exit 0 (fail)
    fs::write(
        &fail_file,
        "0.1\n1\n1\n1\n1 0 1\n2\n0 1 -1\n2 0 1\n1\n2 0.3333333333333333\n",
    )
    .unwrap();
    let s_fail = Command::new(bin).arg(&fail_file).status().unwrap();
    assert_eq!(s_fail.code(), Some(0));

    // Malformed input => exit 2 (distinct from pass=1 and fail=0!)
    fs::write(&bad_file, "not_a_number\n").unwrap();
    let s_bad = Command::new(bin).arg(&bad_file).status().unwrap();
    assert_eq!(s_bad.code(), Some(2));

    // Missing file => exit 2
    let s_missing = Command::new(bin)
        .arg(temp_file("does_not_exist.tmp"))
        .status()
        .unwrap();
    assert_eq!(s_missing.code(), Some(2));

    let _ = fs::remove_file(&pass_file);
    let _ = fs::remove_file(&fail_file);
    let _ = fs::remove_file(&bad_file);
}
