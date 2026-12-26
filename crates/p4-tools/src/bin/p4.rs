#![forbid(unsafe_code)]

//! Unified pure-Rust P4 CLI:
//! - `p4 study <file.json|.inp> [-o result.json]`
//! - `p4 study --batch <dir|manifest.json> [-o summary.json]`
//! - `p4 batch <dir|manifest.json> [-o summary.json]`
//! - `p4 convert <file.inp> -o project.json`
//! - `p4 render <file.json|.inp> -o <out.svg|pdf|tex|png> [options]`

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use p4_engine::{import_inp, Project, Session, ViewKind, ViewSettings};
use p4_export::{render, ExportFormat, ExportOptions, ExportScene};
use serde::{Deserialize, Serialize};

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

fn parse_view_kind(s: &str) -> Option<ViewKind> {
    match s.trim().to_ascii_lowercase().as_str() {
        "disc" | "poincare" | "pl" => Some(ViewKind::Disc),
        "plane" | "r2" => Some(ViewKind::Plane),
        "u1" => Some(ViewKind::U1),
        "u2" => Some(ViewKind::U2),
        "v1" => Some(ViewKind::V1),
        "v2" => Some(ViewKind::V2),
        _ => None,
    }
}

fn print_usage() {
    eprintln!("usage:");
    eprintln!("  p4 study <file.json|.inp> [-o <result.json>]");
    eprintln!("  p4 study --batch <dir|manifest.json> [-o <summary.json>]");
    eprintln!("  p4 batch <dir|manifest.json> [-o <summary.json>]");
    eprintln!("  p4 convert <file.inp> -o <project.json>");
    eprintln!("  p4 render <file.json|.inp> -o <out.svg|pdf|tex|png> [options]");
    eprintln!();
    eprintln!("render options:");
    eprintln!("  --format <svg|pdf|tex|png>   Override output format inferred from -o");
    eprintln!("  --width <u32>                Plot width in px/pt (default: 800)");
    eprintln!("  --height <u32>               Plot height in px/pt (default: 600)");
    eprintln!("  --scale <1..4>               PNG HiDPI scale factor (default: 2)");
    eprintln!("  --line-scale <f64>           Stroke width multiplier (default: 1.0)");
    eprintln!("  --view <disc|plane|u1|u2|v1|v2>");
    eprintln!("  --legend                     Include symbol legend footer");
    eprintln!("  --no-axes                    Hide coordinate axes");
    eprintln!("  --no-frame                   Hide outer viewport frame");
    eprintln!("  --no-arrows                  Hide trajectory flow arrows");
    eprintln!("  --auto-portrait              Generate balanced global orbits + separatrices");
    eprintln!("  --study-only                 Skip plotting separatrices");
    eprintln!("  --direction-field [density]  Overlay normalized direction field (default: 16)");
}

#[derive(Debug, Default)]
struct RenderArgs {
    input: PathBuf,
    output: PathBuf,
    format: Option<ExportFormat>,
    view_override: Option<ViewKind>,
    options: ExportOptions,
    auto_portrait: bool,
    study_only: bool,
    direction_field_density: Option<usize>,
}

fn parse_render_args(args: &[String]) -> Result<RenderArgs, String> {
    if args.is_empty() {
        return Err("render requires an input file and -o <output>".to_owned());
    }
    let input = PathBuf::from(&args[0]);
    let mut output: Option<PathBuf> = None;
    let mut format: Option<ExportFormat> = None;
    let mut view_override: Option<ViewKind> = None;
    let mut options = ExportOptions::default();
    let mut auto_portrait = false;
    let mut study_only = false;
    let mut direction_field_density: Option<usize> = None;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing path after -o/--output".to_owned())?;
                output = Some(PathBuf::from(val));
                i += 2;
            }
            "--format" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value after --format".to_owned())?;
                format = Some(
                    ExportFormat::parse(val)
                        .ok_or_else(|| format!("unsupported format '{val}'"))?,
                );
                i += 2;
            }
            "--width" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value after --width".to_owned())?;
                options.width = val
                    .parse::<u32>()
                    .map_err(|_| format!("invalid --width '{val}'"))?;
                i += 2;
            }
            "--height" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value after --height".to_owned())?;
                options.height = val
                    .parse::<u32>()
                    .map_err(|_| format!("invalid --height '{val}'"))?;
                i += 2;
            }
            "--scale" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value after --scale".to_owned())?;
                options.png_scale = val
                    .parse::<u8>()
                    .map_err(|_| format!("invalid --scale '{val}'"))?;
                i += 2;
            }
            "--line-scale" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value after --line-scale".to_owned())?;
                options.line_scale = val
                    .parse::<f64>()
                    .map_err(|_| format!("invalid --line-scale '{val}'"))?;
                i += 2;
            }
            "--view" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "missing value after --view".to_owned())?;
                view_override =
                    Some(parse_view_kind(val).ok_or_else(|| format!("invalid --view '{val}'"))?);
                i += 2;
            }
            "--legend" => {
                options.include_legend = true;
                i += 1;
            }
            "--no-axes" => {
                options.include_axes = false;
                i += 1;
            }
            "--no-frame" => {
                options.include_frame = false;
                i += 1;
            }
            "--no-arrows" => {
                options.show_flow_arrows = false;
                i += 1;
            }
            "--auto-portrait" => {
                auto_portrait = true;
                i += 1;
            }
            "--study-only" => {
                study_only = true;
                i += 1;
            }
            "--direction-field" => {
                if let Some(next) = args.get(i + 1) {
                    if let Ok(d) = next.parse::<usize>() {
                        direction_field_density = Some(d.clamp(4, 40));
                        i += 2;
                        continue;
                    }
                }
                direction_field_density = Some(16);
                i += 1;
            }
            other => return Err(format!("unknown render option '{other}'")),
        }
    }

    let output = output.ok_or_else(|| "'render' requires -o <out.svg|pdf|tex|png>".to_owned())?;
    let format = format
        .or_else(|| {
            output
                .extension()
                .and_then(|e| e.to_str())
                .and_then(ExportFormat::from_extension)
        })
        .ok_or_else(|| {
            format!(
                "cannot infer export format from '{}' (pass --format svg|pdf|tex|png)",
                output.display()
            )
        })?;

    Ok(RenderArgs {
        input,
        output,
        format: Some(format),
        view_override,
        options,
        auto_portrait,
        study_only,
        direction_field_density,
    })
}

fn cmd_render(args: &[String]) -> ExitCode {
    let parsed = match parse_render_args(args) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("p4 error: {msg}");
            print_usage();
            return ExitCode::from(EXIT_USAGE);
        }
    };
    let project = match load_project(&parsed.input) {
        Ok(p) => p,
        Err((code, msg)) => {
            eprintln!("p4 error: {msg}");
            return ExitCode::from(code);
        }
    };
    let mut view: ViewSettings = project.view.clone();
    if let Some(kind) = parsed.view_override {
        view.kind = kind;
    }
    let palette = project.colors.clone();
    let title = project.name.clone();

    let mut session = match Session::new(project) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("p4 error: {e}");
            return ExitCode::from(EXIT_ERROR);
        }
    };
    if let Err(e) = session.study(&mut |_, _| {}, &|| false) {
        eprintln!("p4 error: {e}");
        return ExitCode::from(EXIT_ERROR);
    }
    if parsed.auto_portrait {
        if let Err(e) = session.auto_portrait(None, Some(view.clone())) {
            eprintln!("p4 error: {e}");
            return ExitCode::from(EXIT_ERROR);
        }
    } else if !parsed.study_only {
        if let Err(e) = session.plot_all_separatrices(Some(view.clone())) {
            eprintln!("p4 error: {e}");
            return ExitCode::from(EXIT_ERROR);
        }
    }
    let direction_field = match parsed.direction_field_density {
        Some(density) => match session.compute_direction_field(density, Some(view.clone())) {
            Ok(arrows) => arrows,
            Err(e) => {
                eprintln!("p4 error: {e}");
                return ExitCode::from(EXIT_ERROR);
            }
        },
        None => Vec::new(),
    };
    let snap = match session.project_full_scene(&view) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("p4 error: {e}");
            return ExitCode::from(EXIT_ERROR);
        }
    };
    let scene = ExportScene::from_snapshot(snap, view, palette, direction_field);
    let mut options = parsed.options;
    if options.title.is_none() {
        options.title = Some(title);
    }
    let fmt = parsed.format.unwrap_or(ExportFormat::Svg);
    let bytes = match render(&scene, &options, fmt) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("p4 error: {e}");
            return ExitCode::from(EXIT_ERROR);
        }
    };
    if let Err(e) = fs::write(&parsed.output, bytes) {
        eprintln!(
            "p4 error: failed to write '{}': {e}",
            parsed.output.display()
        );
        return ExitCode::from(EXIT_IO);
    }
    ExitCode::from(EXIT_OK)
}

#[derive(Debug, Deserialize)]
struct BatchManifest {
    projects: Vec<BatchManifestEntry>,
}

#[derive(Debug, Deserialize)]
struct BatchManifestEntry {
    path: String,
    #[serde(default)]
    expected_singularities: Option<usize>,
    #[serde(default)]
    require_poincare_hopf_valid: Option<bool>,
}

#[derive(Debug, Serialize)]
struct BatchItemResult {
    path: String,
    name: Option<String>,
    ok: bool,
    error: Option<String>,
    singularities_count: Option<usize>,
    poincare_hopf_valid: Option<bool>,
    elapsed_ms: u64,
}

#[derive(Debug, Serialize)]
struct BatchSummary {
    total: usize,
    passed: usize,
    failed: usize,
    results: Vec<BatchItemResult>,
}

struct BatchTarget {
    path: PathBuf,
    expected_singularities: Option<usize>,
    require_poincare_hopf_valid: Option<bool>,
}

fn collect_batch_entries(target: &Path) -> Result<Vec<BatchTarget>, (u8, String)> {
    if target.is_dir() {
        let rd = fs::read_dir(target).map_err(|e| {
            (
                EXIT_IO,
                format!("failed to read directory '{}': {e}", target.display()),
            )
        })?;
        let mut paths = Vec::new();
        for entry in rd {
            let entry = entry.map_err(|e| (EXIT_IO, e.to_string()))?;
            let path = entry.path();
            if path.is_file() {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase());
                if matches!(ext.as_deref(), Some("json") | Some("inp")) {
                    paths.push(path);
                }
            }
        }
        paths.sort();
        Ok(paths
            .into_iter()
            .map(|path| BatchTarget {
                path,
                expected_singularities: None,
                require_poincare_hopf_valid: None,
            })
            .collect())
    } else if target.is_file() {
        let text = fs::read_to_string(target).map_err(|e| {
            (
                EXIT_IO,
                format!("failed to read manifest '{}': {e}", target.display()),
            )
        })?;
        let manifest: BatchManifest = serde_json::from_str(&text)
            .map_err(|e| (EXIT_ERROR, format!("invalid batch manifest JSON: {e}")))?;
        let base_dir = target.parent().unwrap_or_else(|| Path::new("."));
        Ok(manifest
            .projects
            .into_iter()
            .map(|e| {
                let p = PathBuf::from(&e.path);
                let path = if p.is_absolute() { p } else { base_dir.join(p) };
                BatchTarget {
                    path,
                    expected_singularities: e.expected_singularities,
                    require_poincare_hopf_valid: e.require_poincare_hopf_valid,
                }
            })
            .collect())
    } else {
        Err((
            EXIT_IO,
            format!("batch target '{}' does not exist", target.display()),
        ))
    }
}

fn cmd_batch(target: &Path, out_path: Option<String>) -> ExitCode {
    let entries = match collect_batch_entries(target) {
        Ok(e) => e,
        Err((code, msg)) => {
            eprintln!("p4 error: {msg}");
            return ExitCode::from(code);
        }
    };
    let mut results = Vec::with_capacity(entries.len());
    let mut passed = 0usize;
    let mut failed = 0usize;

    for entry in entries {
        let BatchTarget {
            path,
            expected_singularities: expected_sings,
            require_poincare_hopf_valid: require_ph,
        } = entry;
        let started = Instant::now();
        let display_path = path.display().to_string();
        let mut item = BatchItemResult {
            path: display_path,
            name: None,
            ok: false,
            error: None,
            singularities_count: None,
            poincare_hopf_valid: None,
            elapsed_ms: 0,
        };
        match load_project(&path) {
            Ok(proj) => {
                item.name = Some(proj.name.clone());
                match Session::new(proj).and_then(|mut s| s.study(&mut |_, _| {}, &|| false)) {
                    Ok(res) => {
                        let count = res.singularities.len();
                        let ph_valid = res
                            .poincare_hopf
                            .as_ref()
                            .filter(|ph| ph.applicable)
                            .map(|ph| ph.valid);
                        item.singularities_count = Some(count);
                        item.poincare_hopf_valid = ph_valid;

                        let mut errs = Vec::new();
                        if let Some(exp) = expected_sings {
                            if count != exp {
                                errs.push(format!("expected {exp} singularities, got {count}"));
                            }
                        }
                        if require_ph == Some(true) && ph_valid != Some(true) {
                            errs.push(format!(
                                "Poincaré–Hopf check failed or not applicable ({ph_valid:?})"
                            ));
                        }
                        if errs.is_empty() {
                            item.ok = true;
                        } else {
                            item.error = Some(errs.join("; "));
                        }
                    }
                    Err(e) => item.error = Some(e.to_string()),
                }
            }
            Err((_, msg)) => item.error = Some(msg),
        }
        item.elapsed_ms = started.elapsed().as_millis() as u64;
        if item.ok {
            passed += 1;
        } else {
            failed += 1;
        }
        results.push(item);
    }

    let summary = BatchSummary {
        total: results.len(),
        passed,
        failed,
        results,
    };
    let json = match serde_json::to_string_pretty(&summary) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("p4 error: failed to serialize batch summary: {e}");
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
    if failed == 0 {
        ExitCode::from(EXIT_OK)
    } else {
        ExitCode::from(EXIT_ERROR)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 {
        print_usage();
        return ExitCode::from(EXIT_USAGE);
    }
    let cmd = args[0].as_str();

    if cmd == "render" {
        return cmd_render(&args[1..]);
    }
    if cmd == "batch" {
        let out_path = match parse_out_flag(&args[2..]) {
            Ok(p) => p,
            Err(msg) => {
                eprintln!("p4 error: {msg}");
                print_usage();
                return ExitCode::from(EXIT_USAGE);
            }
        };
        return cmd_batch(Path::new(&args[1]), out_path);
    }
    if cmd == "study" && args[1] == "--batch" {
        if args.len() < 3 {
            eprintln!("p4 error: 'study --batch' requires <dir|manifest.json>");
            print_usage();
            return ExitCode::from(EXIT_USAGE);
        }
        let out_path = match parse_out_flag(&args[3..]) {
            Ok(p) => p,
            Err(msg) => {
                eprintln!("p4 error: {msg}");
                print_usage();
                return ExitCode::from(EXIT_USAGE);
            }
        };
        return cmd_batch(Path::new(&args[2]), out_path);
    }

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
            if let Err(e) = Session::new(project.clone()) {
                eprintln!("p4 error: {e}");
                return ExitCode::from(EXIT_ERROR);
            }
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
