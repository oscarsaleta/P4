#![forbid(unsafe_code)]

//! Shared CLI helpers for P4 drop-in Rust executables.

use std::fs;
use std::io;
use std::path::Path;

/// Strip surrounding ASCII whitespace and double quotes (matching legacy `RemoveQuotes`).
pub fn strip_quotes(arg: &str) -> &str {
    arg.trim_matches(|c: char| c == '"' || c.is_ascii_whitespace())
}

/// Output format mode matching legacy `lyapunov` / `lyapunov_mpf`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputMode {
    Reduce,
    Maple,
}

/// Parsed CLI arguments for `lyapunov` and `lyapunov_mpf`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyapunovCliArgs {
    pub input_path: String,
    pub output_path: String,
    pub mode: OutputMode,
    pub digits: Option<usize>,
}

/// Parse CLI args supporting legacy syntax:
/// `<inputfile> <outputfile> [MAPLE [WINDOWS|LINUX [sumtablepath]]]`
/// plus optional `--digits <N>` (for `lyapunov_mpf`).
pub fn parse_lyapunov_args(args: &[String], allow_digits: bool) -> Result<LyapunovCliArgs, String> {
    let mut positional: Vec<String> = Vec::new();
    let mut digits: Option<usize> = None;
    let mut idx = 0;

    while idx < args.len() {
        let arg = &args[idx];
        if allow_digits && arg == "--digits" {
            let val = args
                .get(idx + 1)
                .ok_or_else(|| "missing value after --digits".to_owned())?;
            let parsed: usize = val
                .parse()
                .map_err(|_| format!("invalid integer for --digits: '{val}'"))?;
            if parsed == 0 {
                return Err("--digits must be >= 1".to_owned());
            }
            digits = Some(parsed);
            idx += 2;
        } else if allow_digits && arg.starts_with("--digits=") {
            let val = &arg["--digits=".len()..];
            let parsed: usize = val
                .parse()
                .map_err(|_| format!("invalid integer for --digits: '{val}'"))?;
            if parsed == 0 {
                return Err("--digits must be >= 1".to_owned());
            }
            digits = Some(parsed);
            idx += 1;
        } else if arg.starts_with('-') {
            return Err(format!("unknown option '{arg}'"));
        } else {
            positional.push(arg.clone());
            idx += 1;
        }
    }

    if positional.len() < 2 {
        return Err("expected <inputfile> and <outputfile>".to_owned());
    }
    if positional.len() > 5 {
        return Err(format!(
            "expected at most 5 positional arguments, got {}",
            positional.len()
        ));
    }

    let input_path = strip_quotes(&positional[0]).to_owned();
    let output_path = strip_quotes(&positional[1]).to_owned();
    if input_path.is_empty() || output_path.is_empty() {
        return Err("input and output file paths must be non-empty".to_owned());
    }

    // Legacy 3rd arg is "MAPLE"; optional 4th/5th args are platform and sumtablepath
    // (accepted and ignored on all platforms because the O(k^2) DP solver needs no disk tables).
    // Matching legacy `lyapunov.cpp:158`, `WINDOWS` as the 4th arg also implies MAPLE mode.
    let is_maple = positional
        .get(2)
        .is_some_and(|s| strip_quotes(s) == "MAPLE");
    let is_windows = positional
        .get(3)
        .is_some_and(|s| strip_quotes(s) == "WINDOWS");
    let mode = if is_maple || is_windows {
        OutputMode::Maple
    } else {
        OutputMode::Reduce
    };

    Ok(LyapunovCliArgs {
        input_path,
        output_path,
        mode,
        digits,
    })
}

/// Write output file cleanly.
pub fn write_output(path: &str, content: &str) -> io::Result<()> {
    fs::write(Path::new(path), content)
}
