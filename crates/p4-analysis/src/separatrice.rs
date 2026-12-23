use std::f64::consts::{PI, TAU};

use p4_poly::{Poly1, Poly2};

use crate::AnalysisError;

/// Number of sample points along the candidate separatrix (matching legacy `NUMBER = 100`).
pub const SAMPLE_COUNT: usize = 100;
/// Maximum permitted angular mismatch in radians (matching legacy `MAX_ERROR = 1e-6`).
pub const MAX_ANGLE_ERROR: f64 = 1e-6;
/// Iteration cap for doubling/halving the step bracket.
pub const MAX_BRACKET_ITERS: usize = 1024;
/// Iteration cap for bisecting inside the annulus.
pub const MAX_BISECT_ITERS: usize = 128;
/// Maximum permitted polynomial degree when parsing IPC input files.
pub const MAX_IPC_DEGREE: usize = 10_000;
const MAX_PREALLOC: usize = 4096;

/// Input describing a normalized vector field and candidate manifold Taylor series $y = S(x)$.
#[derive(Clone, Debug)]
pub struct SeparatrixInput {
    pub epsilon: f64,
    /// `+1` (branch in `x > 0`) or `-1` (branch in `x < 0`).
    pub direction: i8,
    /// `true` if testing a stable manifold, `false` if unstable.
    pub stable: bool,
    pub vf_p: Poly2<f64>,
    pub vf_q: Poly2<f64>,
    pub series: Poly1<f64>,
}

/// Result of validating tangency and flow orientation along the candidate separatrix.
#[derive(Clone, Debug, PartialEq)]
pub struct SeparatrixReport {
    pub passed: bool,
    pub t_star: f64,
    pub max_angle_error: f64,
    pub failed_sample: Option<usize>,
}

/// Validate that the candidate Taylor polynomial $y = S(x)$ is tangent to $(P, Q)$
/// and oriented consistently with `stable` and `direction` out to radius `1.5 * epsilon`.
///
/// Unlike legacy `separatrice.cpp`, this implementation:
/// - uses Horner evaluation (no `pow()`),
/// - enforces strict iteration caps in bracket/bisection search,
/// - rejects `NaN`/`Inf` and zero-magnitude vector fields instead of silently passing.
pub fn validate_separatrix(input: &SeparatrixInput) -> Result<SeparatrixReport, AnalysisError> {
    if !input.epsilon.is_finite() || input.epsilon <= 0.0 {
        return Err(AnalysisError::InvalidInput(format!(
            "epsilon must be finite and > 0, got {}",
            input.epsilon
        )));
    }
    if input.direction != 1 && input.direction != -1 {
        return Err(AnalysisError::InvalidInput(format!(
            "direction must be +1 or -1, got {}",
            input.direction
        )));
    }
    if !input.vf_p.all_finite() || !input.vf_q.all_finite() || !input.series.all_finite() {
        return Err(AnalysisError::NonFinite(
            "input polynomial contains NaN or infinity".to_owned(),
        ));
    }

    let r_target = 1.5 * input.epsilon;
    let t_star = find_step(&input.series, r_target, input.direction)?;

    let orient_offset =
        if (input.stable && input.direction == 1) || (!input.stable && input.direction == -1) {
            PI
        } else {
            0.0
        };

    let h = t_star / (SAMPLE_COUNT as f64);
    let mut max_angle_error = 0.0_f64;
    let mut failed_sample = None;

    for i in 0..SAMPLE_COUNT {
        let t = ((i + 1) as f64) * h;
        let y = input.series.eval(&t);
        let p0 = input.vf_p.eval(&t, &y);
        let p1 = input.vf_q.eval(&t, &y);
        let dy_dx = input.series.eval_deriv(&t);

        if !y.is_finite() || !p0.is_finite() || !p1.is_finite() || !dy_dx.is_finite() {
            return Err(AnalysisError::NonFinite(format!(
                "non-finite value at sample {i} (t={t})"
            )));
        }
        if p0.hypot(p1) == 0.0 {
            return Err(AnalysisError::DegenerateVectorField { sample: i });
        }

        let vec_angle = p1.atan2(p0);
        let sep_angle = dy_dx.atan2(1.0) + orient_offset;
        let mut diff = (vec_angle - sep_angle).rem_euclid(TAU);
        if diff > PI {
            diff = TAU - diff;
        }
        if !diff.is_finite() {
            return Err(AnalysisError::NonFinite(format!(
                "non-finite angle difference at sample {i}"
            )));
        }
        if diff > max_angle_error {
            max_angle_error = diff;
        }
        if diff > MAX_ANGLE_ERROR && failed_sample.is_none() {
            failed_sample = Some(i);
        }
    }

    Ok(SeparatrixReport {
        passed: failed_sample.is_none(),
        t_star,
        max_angle_error,
        failed_sample,
    })
}

fn radius(series: &Poly1<f64>, t: f64) -> Result<f64, AnalysisError> {
    if !t.is_finite() {
        return Err(AnalysisError::NonFinite(format!("non-finite t={t}")));
    }
    let y = series.eval(&t);
    if y.is_nan() {
        return Err(AnalysisError::NonFinite(format!("NaN S(t) at t={t}")));
    }
    // `hypot` avoids spurious overflow/underflow for very large or tiny `epsilon`.
    // A `+Inf` radius from a steep high-degree polynomial is allowed so bracketing
    // and bisection can halve back into the finite annulus.
    Ok(t.hypot(y))
}

/// Find `t` with `sign(t) == direction` such that `0.99 * r < hypot(t, S(t)) < 1.01 * r`.
fn find_step(series: &Poly1<f64>, r_target: f64, direction: i8) -> Result<f64, AnalysisError> {
    let r_low = 0.99 * r_target;
    let r_high = 1.01 * r_target;
    if !(r_low > 0.0 && r_high.is_finite() && r_low < r_high) {
        return Err(AnalysisError::InvalidInput(format!(
            "degenerate target radius annulus for r_target={r_target}"
        )));
    }

    let s0 = series.eval(&0.0);
    if !s0.is_finite() {
        return Err(AnalysisError::NonFinite("S(0) is not finite".to_owned()));
    }
    if s0.abs() >= r_high {
        return Err(AnalysisError::StepSearchFailed(format!(
            "|S(0)| = {} >= upper annulus bound {r_high}",
            s0.abs()
        )));
    }

    let mut t = r_target * f64::from(direction);
    let r0 = radius(series, t)?;
    if r0 > r_low && r0 < r_high {
        return Ok(t);
    }

    if r0 <= r_low {
        let mut converged_bracket = false;
        let mut prev_t = t;
        for _ in 0..MAX_BRACKET_ITERS {
            prev_t = t;
            t *= 2.0;
            if !t.is_finite() {
                break;
            }
            let r = radius(series, t)?;
            if r > r_low {
                if r < r_high {
                    return Ok(t);
                }
                converged_bracket = true;
                break;
            }
        }
        if !converged_bracket {
            return Err(AnalysisError::StepSearchFailed(
                "failed to bracket outer annulus bound while doubling t".to_owned(),
            ));
        }
        // `prev_t` has r <= r_low, `t` has r >= r_high (possibly +Inf)
        let mut lo = prev_t;
        let mut hi = t;
        for _ in 0..MAX_BISECT_ITERS {
            let mid = lo + 0.5 * (hi - lo);
            if mid == lo || mid == hi {
                break;
            }
            let r = radius(series, mid)?;
            if r > r_low && r < r_high {
                return Ok(mid);
            }
            if r <= r_low {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    } else {
        let mut converged_bracket = false;
        let mut prev_t = t;
        for _ in 0..MAX_BRACKET_ITERS {
            prev_t = t;
            t *= 0.5;
            if t == 0.0 {
                break;
            }
            let r = radius(series, t)?;
            if r < r_high {
                if r > r_low {
                    return Ok(t);
                }
                converged_bracket = true;
                break;
            }
        }
        if !converged_bracket {
            return Err(AnalysisError::StepSearchFailed(
                "failed to bracket inner annulus bound while halving t".to_owned(),
            ));
        }
        // `t` has r <= r_low, `prev_t` has r >= r_high (possibly +Inf)
        let mut lo = t;
        let mut hi = prev_t;
        for _ in 0..MAX_BISECT_ITERS {
            let mid = lo + 0.5 * (hi - lo);
            if mid == lo || mid == hi {
                break;
            }
            let r = radius(series, mid)?;
            if r > r_low && r < r_high {
                return Ok(mid);
            }
            if r <= r_low {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }

    Err(AnalysisError::StepSearchFailed(
        "bisection did not enter target annulus within iteration cap".to_owned(),
    ))
}

/// Parse a P4 `P4SEP_*.TMP` file strictly (`docs/file-formats-and-ipc.md` §6.2).
///
/// Accepts `0`-term polynomials without reading past EOF, rejects negative exponents,
/// invalid `direction`/`stable` flags, and trailing garbage.
pub fn parse_separatrice_input(text: &str) -> Result<SeparatrixInput, AnalysisError> {
    let mut tokens = text.split_whitespace();
    fn next_tok<'a>(
        iter: &mut std::str::SplitWhitespace<'a>,
        name: &str,
    ) -> Result<&'a str, AnalysisError> {
        iter.next()
            .ok_or_else(|| AnalysisError::Parse(format!("missing {name}")))
    }

    let epsilon: f64 = next_tok(&mut tokens, "epsilon")?
        .parse()
        .map_err(|_| AnalysisError::Parse("invalid float for epsilon".to_owned()))?;
    let direction: i8 = next_tok(&mut tokens, "direction")?
        .parse()
        .map_err(|_| AnalysisError::Parse("invalid integer for direction".to_owned()))?;
    let stable_raw: i32 = next_tok(&mut tokens, "stable")?
        .parse()
        .map_err(|_| AnalysisError::Parse("invalid integer for stable".to_owned()))?;
    let stable = match stable_raw {
        0 => false,
        1 => true,
        _ => {
            return Err(AnalysisError::Parse(format!(
                "stable flag must be 0 or 1, got {stable_raw}"
            )));
        }
    };

    let vf_p = parse_poly2(&mut tokens, "vf_p")?;
    let vf_q = parse_poly2(&mut tokens, "vf_q")?;
    let series = parse_poly1(&mut tokens, "series")?;

    if let Some(extra) = tokens.next() {
        return Err(AnalysisError::Parse(format!(
            "unexpected trailing token '{extra}'"
        )));
    }

    Ok(SeparatrixInput {
        epsilon,
        direction,
        stable,
        vf_p,
        vf_q,
        series,
    })
}

fn parse_poly2(
    tokens: &mut std::str::SplitWhitespace<'_>,
    label: &str,
) -> Result<Poly2<f64>, AnalysisError> {
    let count: usize = tokens
        .next()
        .ok_or_else(|| AnalysisError::Parse(format!("missing term count for {label}")))?
        .parse()
        .map_err(|_| AnalysisError::Parse(format!("invalid term count for {label}")))?;
    let mut terms = Vec::with_capacity(count.min(MAX_PREALLOC));
    for idx in 0..count {
        let ex: usize = tokens
            .next()
            .ok_or_else(|| AnalysisError::Parse(format!("missing exp_x[{idx}] in {label}")))?
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid exp_x[{idx}] in {label}")))?;
        let ey: usize = tokens
            .next()
            .ok_or_else(|| AnalysisError::Parse(format!("missing exp_y[{idx}] in {label}")))?
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid exp_y[{idx}] in {label}")))?;
        if ex > MAX_IPC_DEGREE || ey > MAX_IPC_DEGREE || ex.saturating_add(ey) > MAX_IPC_DEGREE {
            return Err(AnalysisError::InvalidInput(format!(
                "degree ({ex}, {ey}) at term {idx} in {label} exceeds limit {MAX_IPC_DEGREE}"
            )));
        }
        let c: f64 = tokens
            .next()
            .ok_or_else(|| AnalysisError::Parse(format!("missing coeff[{idx}] in {label}")))?
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid coeff[{idx}] in {label}")))?;
        terms.push((ex, ey, c));
    }
    Ok(Poly2::from_terms(terms))
}

fn parse_poly1(
    tokens: &mut std::str::SplitWhitespace<'_>,
    label: &str,
) -> Result<Poly1<f64>, AnalysisError> {
    let count: usize = tokens
        .next()
        .ok_or_else(|| AnalysisError::Parse(format!("missing term count for {label}")))?
        .parse()
        .map_err(|_| AnalysisError::Parse(format!("invalid term count for {label}")))?;
    let mut terms = Vec::with_capacity(count.min(MAX_PREALLOC));
    for idx in 0..count {
        let e: usize = tokens
            .next()
            .ok_or_else(|| AnalysisError::Parse(format!("missing exp[{idx}] in {label}")))?
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid exp[{idx}] in {label}")))?;
        if e > MAX_IPC_DEGREE {
            return Err(AnalysisError::InvalidInput(format!(
                "degree {e} at term {idx} in {label} exceeds limit {MAX_IPC_DEGREE}"
            )));
        }
        let c: f64 = tokens
            .next()
            .ok_or_else(|| AnalysisError::Parse(format!("missing coeff[{idx}] in {label}")))?
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid coeff[{idx}] in {label}")))?;
        terms.push((e, c));
    }
    Ok(Poly1::from_terms(&terms, &0.0))
}
