//! Legacy `.inp` project importer supporting both classic P4 and P5 formats.
//!
//! Normalizes `\r\n` line endings and accepts region sign vectors **with or without**
//! spaces (working around the legacy `P4InputVF.cpp:740-753` missing-space save bug).

use crate::project::{
    ParamSpec, Project, RegionAssignment, SeparatingCurveSpec, StudyMode, StudySettings,
    VectorFieldSpec,
};
use crate::EngineError;

fn clean_null(s: &str) -> String {
    if s == "(null)" {
        String::new()
    } else {
        s.to_owned()
    }
}

fn parse_mode(raw: i32) -> Result<StudyMode, EngineError> {
    match raw {
        0 => Ok(StudyMode::All),
        1 => Ok(StudyMode::FiniteOnly),
        2 => Ok(StudyMode::InfiniteOnly),
        3 => Ok(StudyMode::OnePoint),
        _ => Err(EngineError::InpParse(format!(
            "invalid typeofstudy '{raw}', expected 0..=3"
        ))),
    }
}

/// Parse a region assignment line either spaced (`"0 -1 1"`) or concatenated (`"0-11"`).
fn parse_region_line(line: &str, num_curves: usize) -> Result<RegionAssignment, EngineError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(EngineError::InpParse("empty region line".into()));
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() == num_curves + 1 {
        let index = parts[0]
            .parse::<usize>()
            .map_err(|_| EngineError::InpParse(format!("invalid region index '{}'", parts[0])))?;
        let mut signs = Vec::with_capacity(num_curves);
        for p in &parts[1..] {
            let s = p
                .parse::<i8>()
                .map_err(|_| EngineError::InpParse(format!("invalid region sign '{p}'")))?;
            if s != -1 && s != 1 && s != 0 {
                return Err(EngineError::InpParse(format!(
                    "region sign must be -1 or 1, got {s}"
                )));
            }
            signs.push(s);
        }
        return Ok(RegionAssignment { index, signs });
    }

    // Legacy P4InputVF.cpp:740-753 bug: concatenated without spaces, e.g. "0-11" or "11-1"
    // Parse trailing `num_curves` signs from right to left (`-1`, `+1`, `1`, `0`).
    let mut rem = trimmed;
    let mut signs = Vec::with_capacity(num_curves);
    for _ in 0..num_curves {
        rem = rem.trim_end();
        if let Some(rest) = rem.strip_suffix("-1") {
            signs.push(-1);
            rem = rest;
        } else if let Some(rest) = rem.strip_suffix("+1") {
            signs.push(1);
            rem = rest;
        } else if let Some(rest) = rem.strip_suffix('1') {
            signs.push(1);
            rem = rest;
        } else if let Some(rest) = rem.strip_suffix('0') {
            signs.push(0);
            rem = rest;
        } else {
            return Err(EngineError::InpParse(format!(
                "cannot parse concatenated region line '{trimmed}' for {num_curves} curves"
            )));
        }
    }
    signs.reverse();
    let index = rem
        .trim()
        .parse::<usize>()
        .map_err(|_| EngineError::InpParse(format!("invalid region index prefix '{rem}'")))?;
    Ok(RegionAssignment { index, signs })
}

/// Import a legacy P4 or P5 `.inp` file text into a canonical [`Project`].
pub fn import_inp(text: &str) -> Result<Project, EngineError> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return Err(EngineError::InpParse("empty .inp file".into()));
    }

    if lines[0] == "P5" {
        import_p5(&lines[1..])
    } else {
        import_p4(&lines)
    }
}

fn next_line<'a>(
    lines: &'a [&'a str],
    idx: &mut usize,
    name: &str,
) -> Result<&'a str, EngineError> {
    let line = lines
        .get(*idx)
        .ok_or_else(|| EngineError::InpParse(format!("missing {name}")))?;
    *idx += 1;
    Ok(*line)
}

fn parse_pair<T1: std::str::FromStr, T2: std::str::FromStr>(
    lines: &[&str],
    idx: &mut usize,
    name: &str,
) -> Result<(T1, T2), EngineError> {
    let mut toks = Vec::with_capacity(2);
    while toks.len() < 2 {
        let line = next_line(lines, idx, name)?;
        for t in line.split_whitespace() {
            toks.push(t);
            if toks.len() == 2 {
                break;
            }
        }
    }
    let a = toks[0].parse::<T1>().map_err(|_| {
        EngineError::InpParse(format!("invalid first value in {name}: '{}'", toks[0]))
    })?;
    let b = toks[1].parse::<T2>().map_err(|_| {
        EngineError::InpParse(format!("invalid second value in {name}: '{}'", toks[1]))
    })?;
    Ok((a, b))
}

fn read_n_tokens<'a>(
    lines: &'a [&'a str],
    idx: &mut usize,
    n: usize,
    name: &str,
) -> Result<Vec<&'a str>, EngineError> {
    let mut toks = Vec::with_capacity(n);
    while toks.len() < n {
        let line = next_line(lines, idx, name)?;
        for t in line.split_whitespace() {
            toks.push(t);
            if toks.len() == n {
                break;
            }
        }
    }
    Ok(toks)
}

fn parse_float_or_null(tok: &str, default: f64, name: &str) -> Result<f64, EngineError> {
    if tok == "(null)" || tok.is_empty() {
        return Ok(default);
    }
    let val = tok
        .parse::<f64>()
        .map_err(|_| EngineError::InpParse(format!("invalid {name}: '{tok}'")))?;
    if !val.is_finite() {
        return Err(EngineError::InpParse(format!("non-finite {name}: '{tok}'")));
    }
    Ok(val)
}

fn is_splittable_expr_list(toks: &[&str], count: usize) -> bool {
    if count <= 1 || toks.len() != count {
        return false;
    }
    toks.iter().all(|tok| {
        !matches!(*tok, "+" | "-" | "*" | "/" | "^")
            && !tok.starts_with(['+', '*', '/', '^'])
            && !tok.ends_with(['+', '*', '/', '^'])
    })
}

fn looks_like_vf_settings_header(line: &str) -> bool {
    let toks: Vec<&str> = line.split_whitespace().collect();
    toks.len() == 4
        && toks[0].parse::<i32>().is_ok()
        && toks[1].parse::<usize>().is_ok()
        && (toks[2] == "(null)" || toks[2].parse::<f64>().is_ok())
        && toks[3].parse::<i32>().is_ok()
}

#[derive(Clone, Copy)]
enum ExprListContext {
    ParamLabels,
    VfParams { has_more_vfs: bool },
}

fn read_expr_items(
    lines: &[&str],
    idx: &mut usize,
    count: usize,
    name: &str,
    ctx: ExprListContext,
) -> Result<Vec<String>, EngineError> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let first = next_line(lines, idx, name)?;
    if count == 1 {
        return Ok(vec![clean_null(first)]);
    }
    let toks: Vec<&str> = first.split_whitespace().collect();
    let allow_single_line = is_splittable_expr_list(&toks, count)
        && match ctx {
            ExprListContext::ParamLabels => {
                lines.get(*idx).is_some_and(|l| l.parse::<usize>().is_ok())
            }
            ExprListContext::VfParams { has_more_vfs } => {
                let remaining = lines.len().saturating_sub(*idx);
                remaining < count - 1
                    || (has_more_vfs
                        && lines
                            .get(*idx)
                            .copied()
                            .is_some_and(looks_like_vf_settings_header))
                    || (!has_more_vfs
                        && remaining == 1
                        && lines.get(*idx).is_some_and(|l| l.parse::<usize>().is_ok()))
            }
        };
    if allow_single_line {
        return Ok(toks.into_iter().map(clean_null).collect());
    }
    let mut out = Vec::with_capacity(count);
    out.push(clean_null(first));
    for _ in 1..count {
        out.push(clean_null(next_line(lines, idx, name)?));
    }
    Ok(out)
}

fn ends_with_operator(s: &str) -> bool {
    matches!(
        s.trim_end().chars().last(),
        Some('+' | '-' | '*' | '/' | '^' | '(' | ',')
    )
}

fn import_p4(lines: &[&str]) -> Result<Project, EngineError> {
    let mut i = 0;
    let mode_raw: i32 = next_line(lines, &mut i, "typeofstudy")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid typeofstudy".into()))?;
    let mode = parse_mode(mode_raw)?;
    let numeric_raw: i32 = next_line(lines, &mut i, "numeric")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numeric flag".into()))?;
    let precision: usize = next_line(lines, &mut i, "precision")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid precision".into()))?;
    let epsilon = parse_float_or_null(next_line(lines, &mut i, "epsilon")?, 0.01, "epsilon")?;
    let test_sep_raw: i32 = next_line(lines, &mut i, "testsep")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid testsep".into()))?;

    let lvl = read_n_tokens(lines, &mut i, 4, "levels")?;
    let taylor_level = lvl[0]
        .parse()
        .map_err(|_| EngineError::InpParse("invalid taylorlevel".into()))?;
    let numeric_level = lvl[1]
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numericlevel".into()))?;
    let max_level = lvl[2]
        .parse()
        .map_err(|_| EngineError::InpParse("invalid maxlevel".into()))?;
    let weakness_level = lvl[3]
        .parse()
        .map_err(|_| EngineError::InpParse("invalid weakness".into()))?;

    let mut study = StudySettings {
        mode,
        numeric: numeric_raw != 0,
        precision,
        precision0: 0,
        epsilon,
        test_sep: test_sep_raw != 0,
        taylor_level,
        numeric_level,
        max_level,
        weakness_level,
        ..StudySettings::default()
    };

    if mode == StudyMode::OnePoint {
        let (x0_s, y0_s) = parse_pair::<String, String>(lines, &mut i, "x0 y0")?;
        study.x0 = parse_float_or_null(&x0_s, 0.0, "x0")?;
        study.y0 = parse_float_or_null(&y0_s, 0.0, "y0")?;
    } else {
        let (p, q) = parse_pair::<usize, usize>(lines, &mut i, "p q")?;
        if p == 0 || q == 0 {
            return Err(EngineError::InpParse(format!(
                "weights p and q must be positive, got ({p}, {q})"
            )));
        }
        study.p = p;
        study.q = q;
    }

    let xdot = clean_null(next_line(lines, &mut i, "xdot")?);
    let ydot = clean_null(next_line(lines, &mut i, "ydot")?);
    let gcf = clean_null(next_line(lines, &mut i, "gcf")?);

    let num_params: usize = next_line(lines, &mut i, "numParams")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numParams".into()))?;
    let mut params = Vec::with_capacity(num_params);
    for k in 0..num_params {
        let pline = next_line(lines, &mut i, &format!("param[{k}]"))?;
        if let Some((lbl, rest)) = pline.split_once(char::is_whitespace) {
            // Preserve the entire remainder of the line so spaced expressions like "mu 1 / 2" stay intact.
            params.push(ParamSpec {
                label: clean_null(lbl.trim()),
                value: clean_null(rest.trim()),
            });
        } else {
            // Real legacy P4 format: label and value sit on consecutive lines.
            let val_line = next_line(lines, &mut i, &format!("param[{k}] value"))?;
            params.push(ParamSpec {
                label: clean_null(pline),
                value: clean_null(val_line),
            });
        }
    }
    if let Some(p0_line) = lines.get(i) {
        if let Ok(p0) = p0_line.parse::<usize>() {
            study.precision0 = p0;
        }
    }

    Ok(Project {
        vector_fields: vec![VectorFieldSpec {
            xdot,
            ydot,
            gcf: if gcf.is_empty() { "0".into() } else { gcf },
            params,
        }],
        study,
        ..Project::default()
    })
}

fn import_p5(lines: &[&str]) -> Result<Project, EngineError> {
    let mut i = 0;
    let mode_raw: i32 = next_line(lines, &mut i, "typeofstudy")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid typeofstudy".into()))?;
    let mode = parse_mode(mode_raw)?;
    let mut study = StudySettings {
        mode,
        ..StudySettings::default()
    };

    if mode == StudyMode::OnePoint {
        let (x0_s, y0_s) = parse_pair::<String, String>(lines, &mut i, "x0 y0")?;
        study.x0 = parse_float_or_null(&x0_s, 0.0, "x0")?;
        study.y0 = parse_float_or_null(&y0_s, 0.0, "y0")?;
    } else {
        let (p, q) = parse_pair::<usize, usize>(lines, &mut i, "p q")?;
        if p == 0 || q == 0 {
            return Err(EngineError::InpParse(format!(
                "weights p and q must be positive, got ({p}, {q})"
            )));
        }
        study.p = p;
        study.q = q;
    }

    let (num_vf, num_curves) =
        parse_pair::<usize, usize>(lines, &mut i, "numVF numSeparatingCurves")?;
    if num_vf == 0 {
        return Err(EngineError::InpParse("numVF must be >= 1".into()));
    }
    let mut separating_curves = Vec::with_capacity(num_curves);
    for k in 0..num_curves {
        let line = next_line(lines, &mut i, &format!("curve[{k}]"))?;
        // Compact single-line fixture: e.g. "x^2+y^2-1 400" where prefix doesn't end in an operator.
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            if let Ok(pts) = parts[parts.len() - 1].parse::<usize>() {
                let prefix = parts[..parts.len() - 1].join(" ");
                if !ends_with_operator(&prefix) && pts >= 1 {
                    separating_curves.push(SeparatingCurveSpec {
                        expr: clean_null(&prefix),
                        num_points: pts,
                    });
                    continue;
                }
            }
        }
        // Real legacy P5 puts numPoints (>= 1) on the next line by itself.
        // On the final separating curve, guard against mistaking numParams for numPoints
        // when numPoints was omitted (numParams is followed by a parameter label, not a usize).
        if let Some(next) = lines.get(i) {
            if let Ok(pts) = next.parse::<usize>() {
                let has_following_num_params = k + 1 < num_curves
                    || lines.get(i + 1).is_some_and(|l| l.parse::<usize>().is_ok());
                if pts >= 1 && has_following_num_params {
                    i += 1;
                    separating_curves.push(SeparatingCurveSpec {
                        expr: clean_null(line),
                        num_points: pts,
                    });
                    continue;
                }
            }
        }
        separating_curves.push(SeparatingCurveSpec {
            expr: clean_null(line),
            num_points: 400,
        });
    }

    let num_params: usize = next_line(lines, &mut i, "numParams")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numParams".into()))?;
    let param_labels = read_expr_items(
        lines,
        &mut i,
        num_params,
        "param labels",
        ExprListContext::ParamLabels,
    )?;

    let num_vf_regions: usize = next_line(lines, &mut i, "numVFRegions")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numVFRegions".into()))?;
    let mut vf_regions = Vec::with_capacity(num_vf_regions);
    for k in 0..num_vf_regions {
        let rline = next_line(lines, &mut i, &format!("vf_region[{k}]"))?;
        let reg = parse_region_line(rline, num_curves)?;
        if reg.index >= num_vf {
            return Err(EngineError::InpParse(format!(
                "vf_region[{k}].index {} out of range (num_vf = {num_vf})",
                reg.index
            )));
        }
        if reg.signs.contains(&0) {
            return Err(EngineError::InpParse(format!(
                "vf_region[{k}] must not contain sign 0"
            )));
        }
        vf_regions.push(reg);
    }

    let num_curve_regions: usize = next_line(lines, &mut i, "numCurveRegions")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numCurveRegions".into()))?;
    let mut curve_regions = Vec::with_capacity(num_curve_regions);
    for k in 0..num_curve_regions {
        let rline = next_line(lines, &mut i, &format!("curve_region[{k}]"))?;
        let reg = parse_region_line(rline, num_curves)?;
        if reg.index >= num_curves {
            return Err(EngineError::InpParse(format!(
                "curve_region[{k}].index {} out of range (num_curves = {num_curves})",
                reg.index
            )));
        }
        curve_regions.push(reg);
    }

    let mut vector_fields = Vec::with_capacity(num_vf);
    for v_idx in 0..num_vf {
        let stoks = read_n_tokens(lines, &mut i, 4, &format!("vf[{v_idx}] settings"))?;
        let numeric_v = stoks[0]
            .parse::<i32>()
            .map_err(|_| EngineError::InpParse(format!("invalid numeric flag in vf[{v_idx}]")))?;
        let precision_v = stoks[1]
            .parse::<usize>()
            .map_err(|_| EngineError::InpParse(format!("invalid precision in vf[{v_idx}]")))?;
        let epsilon_v = parse_float_or_null(stoks[2], 0.01, &format!("epsilon in vf[{v_idx}]"))?;
        let test_sep_v = stoks[3]
            .parse::<i32>()
            .map_err(|_| EngineError::InpParse(format!("invalid testsep in vf[{v_idx}]")))?;

        let ltoks = read_n_tokens(lines, &mut i, 4, &format!("vf[{v_idx}] levels"))?;
        let taylor_v = ltoks[0]
            .parse::<usize>()
            .map_err(|_| EngineError::InpParse(format!("invalid taylorlevel in vf[{v_idx}]")))?;
        let numlvl_v = ltoks[1]
            .parse::<usize>()
            .map_err(|_| EngineError::InpParse(format!("invalid numericlevel in vf[{v_idx}]")))?;
        let maxlvl_v = ltoks[2]
            .parse::<usize>()
            .map_err(|_| EngineError::InpParse(format!("invalid maxlevel in vf[{v_idx}]")))?;
        let weak_v = ltoks[3]
            .parse::<usize>()
            .map_err(|_| EngineError::InpParse(format!("invalid weakness in vf[{v_idx}]")))?;

        if v_idx == 0 {
            study.numeric = numeric_v != 0;
            study.precision = precision_v;
            study.epsilon = epsilon_v;
            study.test_sep = test_sep_v != 0;
            study.taylor_level = taylor_v;
            study.numeric_level = numlvl_v;
            study.max_level = maxlvl_v;
            study.weakness_level = weak_v;
        }

        let xdot = clean_null(next_line(lines, &mut i, &format!("vf[{v_idx}] xdot"))?);
        let ydot = clean_null(next_line(lines, &mut i, &format!("vf[{v_idx}] ydot"))?);
        let gcf = clean_null(next_line(lines, &mut i, &format!("vf[{v_idx}] gcf"))?);
        let vals = read_expr_items(
            lines,
            &mut i,
            num_params,
            &format!("vf[{v_idx}] param values"),
            ExprListContext::VfParams {
                has_more_vfs: v_idx + 1 < num_vf,
            },
        )?;
        let params: Vec<ParamSpec> = param_labels
            .iter()
            .zip(vals)
            .map(|(lbl, value)| ParamSpec {
                label: lbl.clone(),
                value,
            })
            .collect();
        vector_fields.push(VectorFieldSpec {
            xdot,
            ydot,
            gcf: if gcf.is_empty() { "0".into() } else { gcf },
            params,
        });
    }

    if let Some(p0_line) = lines.get(i) {
        if let Ok(p0) = p0_line.parse::<usize>() {
            study.precision0 = p0;
        }
    }

    Ok(Project {
        vector_fields,
        separating_curves,
        vf_regions,
        curve_regions,
        study,
        ..Project::default()
    })
}
