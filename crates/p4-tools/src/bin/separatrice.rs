#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::ExitCode;

use p4_analysis::separatrice::{parse_separatrice_input, validate_separatrix};
use p4_tools::strip_quotes;

// Preserve Maple's contract for pass/fail while eliminating the legacy exit(1) error collision.
const EXIT_FAIL: u8 = 0;
const EXIT_PASS: u8 = 1;
const EXIT_ERROR: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 1 {
        eprintln!("separatrice error: expected exactly one <inputfile>");
        eprintln!("usage: separatrice <inputfile>");
        return ExitCode::from(EXIT_ERROR);
    }

    let input_path = strip_quotes(&args[0]);
    if input_path.is_empty() {
        eprintln!("separatrice error: empty input file path");
        return ExitCode::from(EXIT_ERROR);
    }

    let text = match fs::read_to_string(input_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("separatrice error: failed to read '{input_path}': {e}");
            return ExitCode::from(EXIT_ERROR);
        }
    };

    let input = match parse_separatrice_input(&text) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("separatrice error: {e}");
            return ExitCode::from(EXIT_ERROR);
        }
    };

    match validate_separatrix(&input) {
        Ok(report) if report.passed => ExitCode::from(EXIT_PASS),
        Ok(report) => {
            if let Some(i) = report.failed_sample {
                eprintln!(
                    "separatrice test failed at sample {i} (max angle error = {:.3e} rad)",
                    report.max_angle_error
                );
            }
            ExitCode::from(EXIT_FAIL)
        }
        Err(e) => {
            eprintln!("separatrice error: {e}");
            ExitCode::from(EXIT_ERROR)
        }
    }
}
