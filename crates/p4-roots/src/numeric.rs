//! Numeric univariate real root finding via Aberth–Ehrlich iteration
//! in both `f64` and arbitrary-precision `MpFloat`.

use std::f64::consts::TAU;

use p4_poly::{Complex, MpFloat, Poly1, RealScalar};

use crate::RootsError;

const MAX_ABERTH_ITERS: usize = 500;
const MAX_NEWTON_POLISH: usize = 64;

fn complex_div_f64(a: &Complex<f64>, b: &Complex<f64>) -> Option<Complex<f64>> {
    let denom = b.re * b.re + b.im * b.im;
    if !denom.is_finite() || denom == 0.0 {
        return None;
    }
    Some(Complex::new(
        (a.re * b.re + a.im * b.im) / denom,
        (a.im * b.re - a.re * b.im) / denom,
    ))
}

fn complex_div_mpf(a: &Complex<MpFloat>, b: &Complex<MpFloat>) -> Option<Complex<MpFloat>> {
    let denom = b.re.mul_ref(&b.re).add_ref(&b.im.mul_ref(&b.im));
    if denom.is_zero() || !denom.is_finite() {
        return None;
    }
    let re =
        a.re.mul_ref(&b.re)
            .add_ref(&a.im.mul_ref(&b.im))
            .div_ref(&denom);
    let im =
        a.im.mul_ref(&b.re)
            .sub_ref(&a.re.mul_ref(&b.im))
            .div_ref(&denom);
    Some(Complex::new(re, im))
}

/// Find real roots of `poly` in `f64` using Aberth–Ehrlich iteration,
/// keeping roots with `|Im(z)| <= tol_im`, deduplicated within `dedup_tol`,
/// and sorted ascending.
pub fn real_roots_aberth_f64(
    poly: &Poly1<f64>,
    tol_im: f64,
    dedup_tol: f64,
) -> Result<Vec<f64>, RootsError> {
    if poly.is_zero() {
        return Err(RootsError::InfinitelyManySolutions(
            "zero univariate polynomial".into(),
        ));
    }
    if !poly.all_finite() {
        return Err(RootsError::InvalidInput("non-finite coefficient".into()));
    }
    let Some(raw_deg) = poly.degree() else {
        return Ok(Vec::new());
    };
    if raw_deg == 0 {
        return Ok(Vec::new());
    }

    let mut reals = Vec::new();
    // Strip zero roots first
    let first_nz = poly.coeffs().iter().position(|c| !c.is_zero()).unwrap_or(0);
    if first_nz > 0 {
        reals.push(0.0);
    }
    let reduced = Poly1::from_dense(poly.coeffs()[first_nz..].to_vec()).monic();
    if !reduced.all_finite() {
        return Err(RootsError::ConvergenceFailed(
            "monic normalization overflowed".into(),
        ));
    }
    let deg = reduced.degree().unwrap_or(0);
    if deg == 0 {
        return Ok(reals);
    }
    if deg == 1 {
        let r = -reduced.coeff(0, &0.0) / reduced.coeff(1, &0.0);
        reals.push(r);
        reals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        reals.dedup_by(|a, b| (*a - *b).abs() <= dedup_tol);
        return Ok(reals);
    }

    let radius = 1.0
        + reduced
            .coeffs()
            .iter()
            .take(deg)
            .map(|c| c.abs())
            .fold(0.0_f64, f64::max);
    let mut z: Vec<Complex<f64>> = (0..deg)
        .map(|k| {
            let angle = TAU * (k as f64) / (deg as f64) + 0.123_456_7;
            Complex::new(radius * angle.cos(), radius * angle.sin())
        })
        .collect();

    let mut converged = false;
    let mut last_had_skipped = false;
    for _ in 0..MAX_ABERTH_ITERS {
        let mut max_step = 0.0_f64;
        let mut had_skipped = false;
        let mut any_updated = false;
        for i in 0..deg {
            let zi = z[i].clone();
            let p_val = reduced.eval_complex(&zi, &0.0);
            let dp_val = reduced.eval_deriv_complex(&zi, &0.0);
            if !p_val.is_finite() || !dp_val.is_finite() {
                had_skipped = true;
                continue;
            }
            if p_val.re == 0.0 && p_val.im == 0.0 {
                continue;
            }
            let Some(ratio) = complex_div_f64(&p_val, &dp_val) else {
                had_skipped = true;
                continue;
            };
            let mut sum = Complex::new(0.0, 0.0);
            for (j, zj) in z.iter().enumerate() {
                if i == j {
                    continue;
                }
                let diff = zi.sub_ref(zj);
                if let Some(inv) = complex_div_f64(&Complex::new(1.0, 0.0), &diff) {
                    sum = sum.add_ref(&inv);
                }
            }
            let denom = Complex::new(1.0, 0.0).sub_ref(&ratio.mul_ref(&sum));
            let Some(step) = complex_div_f64(&ratio, &denom) else {
                had_skipped = true;
                continue;
            };
            if step.is_finite() {
                z[i] = zi.sub_ref(&step);
                any_updated = true;
                let mag = step.re.hypot(step.im);
                if mag > max_step {
                    max_step = mag;
                }
            } else {
                had_skipped = true;
            }
        }
        last_had_skipped = had_skipped;
        if had_skipped && !any_updated {
            return Err(RootsError::ConvergenceFailed(
                "Aberth-Ehrlich evaluation overflowed or produced non-finite updates".into(),
            ));
        }
        if !had_skipped && max_step <= 1e-14 * (1.0 + radius) {
            converged = true;
            break;
        }
    }
    if !converged && (last_had_skipped || z.iter().any(|zi| !zi.is_finite())) {
        return Err(RootsError::ConvergenceFailed(
            "Aberth-Ehrlich failed to converge due to non-finite iterates".into(),
        ));
    }

    for zi in z {
        if zi.is_finite() && zi.im.abs() <= tol_im {
            let mut r = zi.re;
            // Quick Newton polish on the real line
            for _ in 0..16 {
                let fx = reduced.eval(&r);
                let dfx = reduced.eval_deriv(&r);
                if !dfx.is_finite() || dfx.abs() < 1e-30 {
                    break;
                }
                let step = fx / dfx;
                if !step.is_finite() {
                    break;
                }
                r -= step;
                if step.abs() <= 1e-15 * (1.0 + r.abs()) {
                    break;
                }
            }
            if r.is_finite() {
                reals.push(r);
            }
        }
    }
    reals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    reals.dedup_by(|a, b| (*a - *b).abs() <= dedup_tol);
    Ok(reals)
}

/// Find real roots of `poly` in arbitrary-precision `MpFloat` using Aberth–Ehrlich
/// iteration, keeping roots with `|Im(z)| <= tol_im`, deduplicated within `dedup_tol`,
/// and sorted ascending.
pub fn real_roots_aberth_mpf(
    poly: &Poly1<MpFloat>,
    tol_im: &MpFloat,
    dedup_tol: &MpFloat,
) -> Result<Vec<MpFloat>, RootsError> {
    if poly.is_zero() {
        return Err(RootsError::InfinitelyManySolutions(
            "zero univariate polynomial".into(),
        ));
    }
    if !poly.all_finite() {
        return Err(RootsError::InvalidInput("non-finite coefficient".into()));
    }
    let proto = poly.coeffs()[0].clone();
    let prec = proto.prec_digits();
    let zero = MpFloat::zero(prec);
    let one = MpFloat::from_i64(1, prec);

    let mut reals = Vec::new();
    let first_nz = poly.coeffs().iter().position(|c| !c.is_zero()).unwrap_or(0);
    if first_nz > 0 {
        reals.push(zero.clone());
    }
    let reduced = Poly1::from_dense(poly.coeffs()[first_nz..].to_vec()).monic();
    if !reduced.all_finite() {
        return Err(RootsError::ConvergenceFailed(
            "monic normalization overflowed".into(),
        ));
    }
    let deg = reduced.degree().unwrap_or(0);
    if deg == 0 {
        return Ok(reals);
    }
    if deg == 1 {
        let r = reduced
            .coeff(0, &zero)
            .neg_val()
            .div_ref(&reduced.coeff(1, &zero));
        reals.push(r);
        reals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        reals.dedup_by(|a, b| a.sub_ref(b).abs() <= *dedup_tol);
        return Ok(reals);
    }

    let mut max_c = zero.clone();
    for c in reduced.coeffs().iter().take(deg) {
        let ca = c.abs();
        if ca > max_c {
            max_c = ca;
        }
    }
    let radius = one.add_ref(&max_c);
    let rad_f64 = radius.to_f64_lossy().clamp(1.0, 1e100);

    // Warm-start with f64 circle points promoted to MpFloat
    let mut z: Vec<Complex<MpFloat>> = (0..deg)
        .map(|k| {
            let angle = TAU * (k as f64) / (deg as f64) + 0.123_456_7;
            let re = MpFloat::from_f64(rad_f64 * angle.cos(), prec).unwrap_or_else(|_| one.clone());
            let im =
                MpFloat::from_f64(rad_f64 * angle.sin(), prec).unwrap_or_else(|_| zero.clone());
            Complex::new(re, im)
        })
        .collect();

    let conv_tol = MpFloat::parse_decimal(&format!("1e-{}", prec.saturating_sub(6).max(10)), prec)?;
    let one_c = Complex::from_real(one.clone());

    let mut converged = false;
    let mut last_had_skipped = false;
    for _ in 0..MAX_ABERTH_ITERS {
        let mut max_step = zero.clone();
        let mut had_skipped = false;
        let mut any_updated = false;
        for i in 0..deg {
            let zi = z[i].clone();
            let p_val = reduced.eval_complex(&zi, &zero);
            let dp_val = reduced.eval_deriv_complex(&zi, &zero);
            if !p_val.is_finite() || !dp_val.is_finite() {
                had_skipped = true;
                continue;
            }
            if p_val.re.is_zero() && p_val.im.is_zero() {
                continue;
            }
            let Some(ratio) = complex_div_mpf(&p_val, &dp_val) else {
                had_skipped = true;
                continue;
            };
            let mut sum = Complex::zero_like(&zero);
            for (j, zj) in z.iter().enumerate() {
                if i == j {
                    continue;
                }
                let diff = zi.sub_ref(zj);
                if let Some(inv) = complex_div_mpf(&one_c, &diff) {
                    sum = sum.add_ref(&inv);
                }
            }
            let denom = one_c.sub_ref(&ratio.mul_ref(&sum));
            let Some(step) = complex_div_mpf(&ratio, &denom) else {
                had_skipped = true;
                continue;
            };
            if step.is_finite() {
                z[i] = zi.sub_ref(&step);
                any_updated = true;
                let step_linf = step.re.abs().add_ref(&step.im.abs());
                if step_linf > max_step {
                    max_step = step_linf;
                }
            } else {
                had_skipped = true;
            }
        }
        last_had_skipped = had_skipped;
        if had_skipped && !any_updated {
            return Err(RootsError::ConvergenceFailed(
                "Aberth-Ehrlich evaluation overflowed or produced non-finite updates".into(),
            ));
        }
        let scale = one.add_ref(&radius);
        if !had_skipped && max_step <= conv_tol.mul_ref(&scale) {
            converged = true;
            break;
        }
    }
    if !converged && (last_had_skipped || z.iter().any(|zi| !zi.is_finite())) {
        return Err(RootsError::ConvergenceFailed(
            "Aberth-Ehrlich failed to converge due to non-finite iterates".into(),
        ));
    }

    let polish_tol =
        MpFloat::parse_decimal(&format!("1e-{}", prec.saturating_sub(4).max(12)), prec)?;
    for zi in z {
        if zi.is_finite() && zi.im.abs() <= *tol_im {
            let mut r = zi.re;
            for _ in 0..MAX_NEWTON_POLISH {
                let fx = reduced.eval(&r);
                let dfx = reduced.eval_deriv(&r);
                if dfx.is_zero() || !dfx.is_finite() {
                    break;
                }
                let step = fx.div_ref(&dfx);
                if !step.is_finite() {
                    break;
                }
                r = r.sub_ref(&step);
                let scale = one.add_ref(&r.abs());
                if step.abs() <= polish_tol.mul_ref(&scale) {
                    break;
                }
            }
            if r.is_finite() {
                reals.push(r);
            }
        }
    }
    reals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    reals.dedup_by(|a, b| a.sub_ref(b).abs() <= *dedup_tol);
    Ok(reals)
}
