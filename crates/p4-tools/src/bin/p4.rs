#![forbid(unsafe_code)]

//! Unified pure-Rust P4 CLI:
//! - `p4 study <file.json|.inp> [-o result.json]`
//! - `p4 convert <file.inp> -o project.json`

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use p4_engine::{import_inp, Project, Session};

const EXIT_OK: u8 = 0;
const EXIT_USAGE: u8 = 2;
const EXIT_IO: u8 = 3;
const EXIT_ERROR: u8 = 4;

fn load_project(path: &Path) -> Result<Project, (u8, String)> {
    let text = fs::read_to_string(path)
        .map_err(|e| (EXIT_IO, format!("failed to read '{}': {e}", path.display())))?;
    let is_json = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        || text.trim_start().starts_with('{');
    if is_json {
        serde_json::from_str::<Project>(&text)
            .map_err(|e| (EXIT_ERROR, format!("invalid JSON project: {e}")))
    } else {
        import_inp(&text).map_err(|e| (EXIT_ERROR, e.to_string()))
    }
}

fn parse_out_flag(args: &[String]) -> Result<Option<String>, String> {
    match args {
        [] => Ok(None),
        [flag, path] if flag == "-o" || flag == "--output" => Ok(Some(path.clone())),
        _ => Err(format!("unexpected arguments: {}", args.join(" "))),
    }
}

fn print_usage() {
    eprintln!("usage:");
    eprintln!("  p4 study <file.json|.inp> [-o <result.json>]");
    eprintln!("  p4 convert <file.inp> -o <project.json>");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 {
        print_usage();
        return ExitCode::from(EXIT_USAGE);
    }
    let cmd = args[0].as_str();
    let input_path = Path::new(&args[1]);
    let out_path = match parse_out_flag(&args[2..]) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("p4 error: {msg}");
            print_usage();
            return ExitCode::from(EXIT_USAGE);
        }
    };

    match cmd {
        "convert" => {
            let Some(out) = out_path else {
                eprintln!("p4 error: 'convert' requires -o <project.json>");
                return ExitCode::from(EXIT_USAGE);
            };
            let text = match fs::read_to_string(input_path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("p4 error: failed to read '{}': {e}", input_path.display());
                    return ExitCode::from(EXIT_IO);
                }
            };
            let project = match import_inp(&text) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("p4 error: {e}");
                    return ExitCode::from(EXIT_ERROR);
                }
            };
            let json = match serde_json::to_string_pretty(&project) {
                Ok(j) => j,
                Err(e) => {
                    eprintln!("p4 error: failed to serialize project: {e}");
                    return ExitCode::from(EXIT_ERROR);
                }
            };
            if let Err(e) = fs::write(&out, json) {
                eprintln!("p4 error: failed to write '{out}': {e}");
                return ExitCode::from(EXIT_IO);
            }
            ExitCode::from(EXIT_OK)
        }
        "study" => {
            let project = match load_project(input_path) {
                Ok(p) => p,
                Err((code, msg)) => {
                    eprintln!("p4 error: {msg}");
                    return ExitCode::from(code);
                }
            };
            let mut session = match Session::new(project) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("p4 error: {e}");
                    return ExitCode::from(EXIT_ERROR);
                }
            };
            let result = match session.study(&mut |_, _| {}, &|| false) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("p4 error: {e}");
                    return ExitCode::from(EXIT_ERROR);
                }
            };
            let json = match serde_json::to_string_pretty(&result) {
                Ok(j) => j,
                Err(e) => {
                    eprintln!("p4 error: failed to serialize study result: {e}");
                    return ExitCode::from(EXIT_ERROR);
                }
            };
            if let Some(out) = out_path {
                if let Err(e) = fs::write(&out, json) {
                    eprintln!("p4 error: failed to write '{out}': {e}");
                    return ExitCode::from(EXIT_IO);
                }
            } else {
                println!("{json}");
            }
            ExitCode::from(EXIT_OK)
        }
        _ => {
            eprintln!("p4 error: unknown subcommand '{cmd}'");
            print_usage();
            ExitCode::from(EXIT_USAGE)
        }
    }
}
