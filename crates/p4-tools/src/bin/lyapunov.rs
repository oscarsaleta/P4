#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::ExitCode;

use p4_analysis::lyapunov::{
    build_f64_problem, compute_lyapunov_constants, format_f64_sci, format_lyapunov_output_maple,
    format_lyapunov_output_reduce, parse_lyapunov_input,
};
use p4_tools::{parse_lyapunov_args, write_output, OutputMode};

const EXIT_OK: u8 = 0;
const EXIT_USAGE: u8 = 2;
const EXIT_IO_OR_PARSE: u8 = 3;
const EXIT_MATH: u8 = 4;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let cli = match parse_lyapunov_args(&args, false) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("lyapunov error: {msg}");
            eprintln!(
                "usage: lyapunov <inputfile> <outputfile> [MAPLE [WINDOWS|LINUX [sumtablepath]]]"
            );
            return ExitCode::from(EXIT_USAGE);
        }
    };

    let text = match fs::read_to_string(&cli.input_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("lyapunov error: failed to read '{}': {e}", cli.input_path);
            return ExitCode::from(EXIT_IO_OR_PARSE);
        }
    };

    let raw = match parse_lyapunov_input(&text) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("lyapunov error: {e}");
            return ExitCode::from(EXIT_IO_OR_PARSE);
        }
    };

    let (vf, config) = match build_f64_problem(&raw) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("lyapunov error: {e}");
            return ExitCode::from(EXIT_IO_OR_PARSE);
        }
    };

    let result = match compute_lyapunov_constants(&vf, &config) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("lyapunov error: {e}");
            return ExitCode::from(EXIT_MATH);
        }
    };

    let output = match cli.mode {
        OutputMode::Maple => format_lyapunov_output_maple(&result, format_f64_sci),
        OutputMode::Reduce => format_lyapunov_output_reduce(&result, format_f64_sci),
    };

    if let Err(e) = write_output(&cli.output_path, &output) {
        eprintln!("lyapunov error: failed to write '{}': {e}", cli.output_path);
        return ExitCode::from(EXIT_IO_OR_PARSE);
    }

    ExitCode::from(EXIT_OK)
}
