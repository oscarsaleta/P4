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
    line: &str,
    name: &str,
) -> Result<(T1, T2), EngineError> {
    let mut it = line.split_whitespace();
    let a = it
        .next()
        .ok_or_else(|| EngineError::InpParse(format!("missing first value in {name}")))?
        .parse::<T1>()
        .map_err(|_| EngineError::InpParse(format!("invalid first value in {name}: '{line}'")))?;
    let b = it
        .next()
        .ok_or_else(|| EngineError::InpParse(format!("missing second value in {name}")))?
        .parse::<T2>()
        .map_err(|_| EngineError::InpParse(format!("invalid second value in {name}: '{line}'")))?;
    Ok((a, b))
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
    let epsilon: f64 = next_line(lines, &mut i, "epsilon")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid epsilon".into()))?;
    let test_sep_raw: i32 = next_line(lines, &mut i, "testsep")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid testsep".into()))?;

    let lvl_line = next_line(lines, &mut i, "levels")?;
    let lvl: Vec<&str> = lvl_line.split_whitespace().collect();
    if lvl.len() < 4 {
        return Err(EngineError::InpParse(format!(
            "expected 4 level values, got '{}'",
            lvl_line
        )));
    }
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

    let pq_line = next_line(lines, &mut i, "p/q or x0/y0")?;
    if mode == StudyMode::OnePoint {
        let (x0, y0) = parse_pair::<f64, f64>(pq_line, "x0 y0")?;
        study.x0 = x0;
        study.y0 = y0;
    } else {
        let (p, q) = parse_pair::<usize, usize>(pq_line, "p q")?;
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
        let mut it = pline.split_whitespace();
        let label = clean_null(
            it.next()
                .ok_or_else(|| EngineError::InpParse("missing param label".into()))?,
        );
        let value = clean_null(it.next().unwrap_or("0"));
        params.push(ParamSpec { label, value });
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

    let pq_line = next_line(lines, &mut i, "p/q or x0/y0")?;
    if mode == StudyMode::OnePoint {
        let (x0, y0) = parse_pair::<f64, f64>(pq_line, "x0 y0")?;
        study.x0 = x0;
        study.y0 = y0;
    } else {
        let (p, q) = parse_pair::<usize, usize>(pq_line, "p q")?;
        study.p = p;
        study.q = q;
    }

    let (num_vf, num_curves) = parse_pair::<usize, usize>(
        next_line(lines, &mut i, "numVF numSeparatingCurves")?,
        "numVF numSeparatingCurves",
    )?;
    let mut separating_curves = Vec::with_capacity(num_curves);
    for k in 0..num_curves {
        let line = next_line(lines, &mut i, &format!("curve[{k}]"))?;
        let mut parts = line.split_whitespace().collect::<Vec<_>>();
        let num_points = if parts.len() >= 2 {
            parts
                .pop()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(400)
        } else {
            400
        };
        let expr = clean_null(&parts.join(" "));
        separating_curves.push(SeparatingCurveSpec { expr, num_points });
    }

    let num_params: usize = next_line(lines, &mut i, "numParams")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numParams".into()))?;
    let mut param_labels = Vec::with_capacity(num_params);
    if num_params > 0 {
        let label_line = next_line(lines, &mut i, "param labels")?;
        for tok in label_line.split_whitespace() {
            param_labels.push(clean_null(tok));
        }
    }

    let num_vf_regions: usize = next_line(lines, &mut i, "numVFRegions")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numVFRegions".into()))?;
    let mut vf_regions = Vec::with_capacity(num_vf_regions);
    for k in 0..num_vf_regions {
        let rline = next_line(lines, &mut i, &format!("vf_region[{k}]"))?;
        vf_regions.push(parse_region_line(rline, num_curves)?);
    }

    let num_curve_regions: usize = next_line(lines, &mut i, "numCurveRegions")?
        .parse()
        .map_err(|_| EngineError::InpParse("invalid numCurveRegions".into()))?;
    let mut curve_regions = Vec::with_capacity(num_curve_regions);
    for k in 0..num_curve_regions {
        let rline = next_line(lines, &mut i, &format!("curve_region[{k}]"))?;
        curve_regions.push(parse_region_line(rline, num_curves)?);
    }

    let mut vector_fields = Vec::with_capacity(num_vf);
    for v_idx in 0..num_vf {
        let sline = next_line(lines, &mut i, &format!("vf[{v_idx}] settings"))?;
        let stoks: Vec<&str> = sline.split_whitespace().collect();
        if stoks.len() < 4 {
            return Err(EngineError::InpParse(format!(
                "expected 4 settings for vf[{v_idx}], got '{sline}'"
            )));
        }
        let lline = next_line(lines, &mut i, &format!("vf[{v_idx}] levels"))?;
        let ltoks: Vec<&str> = lline.split_whitespace().collect();
        if ltoks.len() < 4 {
            return Err(EngineError::InpParse(format!(
                "expected 4 levels for vf[{v_idx}], got '{lline}'"
            )));
        }
        if v_idx == 0 {
            study.numeric = stoks[0].parse::<i32>().unwrap_or(1) != 0;
            study.precision = stoks[1].parse().unwrap_or(8);
            study.epsilon = stoks[2].parse().unwrap_or(0.01);
            study.test_sep = stoks[3].parse::<i32>().unwrap_or(0) != 0;
            study.taylor_level = ltoks[0].parse().unwrap_or(10);
            study.numeric_level = ltoks[1].parse().unwrap_or(10);
            study.max_level = ltoks[2].parse().unwrap_or(10);
            study.weakness_level = ltoks[3].parse().unwrap_or(5);
        }

        let xdot = clean_null(next_line(lines, &mut i, &format!("vf[{v_idx}] xdot"))?);
        let ydot = clean_null(next_line(lines, &mut i, &format!("vf[{v_idx}] ydot"))?);
        let gcf = clean_null(next_line(lines, &mut i, &format!("vf[{v_idx}] gcf"))?);
        let mut params = Vec::with_capacity(num_params);
        if num_params > 0 {
            let vline = next_line(lines, &mut i, &format!("vf[{v_idx}] param values"))?;
            let vals: Vec<&str> = vline.split_whitespace().collect();
            for (k, lbl) in param_labels.iter().enumerate() {
                params.push(ParamSpec {
                    label: lbl.clone(),
                    value: clean_null(vals.get(k).copied().unwrap_or("0")),
                });
            }
        }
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
