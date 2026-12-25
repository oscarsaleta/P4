//! Qualitative diagnostics: exact Bendixson–Dulac divergence sign checks.

use dashu_ratio::RBig;
use p4_poly::gcd::square_free_poly1_rbig;
use p4_poly::{format_poly2_f64, format_poly2_rbig, Poly1, Poly2, RealScalar};
use p4_roots::{isolate_real_roots_rbig, real_roots_aberth_f64};

/// Global sign classification of `div(P, Q) = ∂P/∂x + ∂Q/∂y` on `ℝ²`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DivergenceSign {
    /// Identically zero (`div ≡ 0`).
    Zero,
    /// Strictly positive everywhere (`div > 0`).
    Positive,
    /// Strictly negative everywhere (`div < 0`).
    Negative,
    /// Non-negative everywhere and not identically zero (`div ≥ 0`).
    NonNegative,
    /// Non-positive everywhere and not identically zero (`div ≤ 0`).
    NonPositive,
    /// Changes sign on `ℝ²`.
    Indefinite,
    /// Could not be certified globally (conservative fallback for high even degree).
    Unknown,
}

impl DivergenceSign {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::Positive => "positive",
            Self::Negative => "negative",
            Self::NonNegative => "non_negative",
            Self::NonPositive => "non_positive",
            Self::Indefinite => "indefinite",
            Self::Unknown => "unknown",
        }
    }
}

/// Output of the Bendixson–Dulac divergence sign check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BendixsonDulacResult {
    pub divergence_expr: String,
    pub sign: DivergenceSign,
    pub no_limit_cycles: bool,
    pub summary: String,
}

fn summary_for(expr: &str, sign: DivergenceSign) -> String {
    match sign {
        DivergenceSign::Zero => {
            format!("div = {expr} ≡ 0 (area-preserving; Bendixson inconclusive)")
        }
        DivergenceSign::Positive => {
            format!("div = {expr} > 0 on ℝ² — no limit cycles (Bendixson)")
        }
        DivergenceSign::Negative => {
            format!("div = {expr} < 0 on ℝ² — no limit cycles (Bendixson)")
        }
        DivergenceSign::NonNegative => {
            format!("div = {expr} ≥ 0 (≢ 0) on ℝ² — no limit cycles (Bendixson)")
        }
        DivergenceSign::NonPositive => {
            format!("div = {expr} ≤ 0 (≢ 0) on ℝ² — no limit cycles (Bendixson)")
        }
        DivergenceSign::Indefinite => {
            format!("div = {expr} changes sign — Bendixson inconclusive")
        }
        DivergenceSign::Unknown => {
            format!("div = {expr} sign not certified — Bendixson inconclusive")
        }
    }
}

fn make_result(expr: String, sign: DivergenceSign) -> BendixsonDulacResult {
    let no_limit_cycles = matches!(
        sign,
        DivergenceSign::Positive
            | DivergenceSign::Negative
            | DivergenceSign::NonNegative
            | DivergenceSign::NonPositive
    );
    let summary = summary_for(&expr, sign);
    BendixsonDulacResult {
        divergence_expr: expr,
        sign,
        no_limit_cycles,
        summary,
    }
}

fn poly2_to_univariate<T: RealScalar>(poly: &Poly2<T>) -> Option<Poly1<T>> {
    let has_x = poly.terms().iter().any(|(ex, _, _)| *ex > 0);
    let has_y = poly.terms().iter().any(|(_, ey, _)| *ey > 0);
    if has_x && has_y {
        return None;
    }
    let pairs: Vec<(usize, T)> = poly
        .terms()
        .iter()
        .map(|(ex, ey, c)| (if has_x { *ex } else { *ey }, c.clone()))
        .collect();
    let proto = poly.terms().first().map(|(_, _, c)| c.zero_like())?;
    let max_d = pairs.iter().map(|(d, _)| *d).max().unwrap_or(0);
    let mut dense = vec![proto.zero_like(); max_d + 1];
    for (d, c) in pairs {
        dense[d] = dense[d].add_ref(&c);
    }
    Some(Poly1::from_dense(dense))
}

fn classify_univariate_rbig(f: &Poly1<RBig>) -> DivergenceSign {
    let deg = f.degree().unwrap_or(0);
    if deg == 0 {
        let c = f.coeff(0, &RBig::ZERO);
        return if c.is_zero() {
            DivergenceSign::Zero
        } else if c > RBig::ZERO {
            DivergenceSign::Positive
        } else {
            DivergenceSign::Negative
        };
    }
    if deg % 2 == 1 {
        return DivergenceSign::Indefinite;
    }
    let lead_pos = f.coeff(deg, &RBig::ZERO) > RBig::ZERO;

    // Use Yun's square-free factorization to inspect exact root multiplicities.
    let Ok(factors) = square_free_poly1_rbig(f) else {
        return DivergenceSign::Unknown;
    };
    let mut has_even_real_root = false;
    for (fac, mult) in factors {
        if fac.degree().unwrap_or(0) == 0 {
            continue;
        }
        let Ok(roots) = isolate_real_roots_rbig(&fac, 40) else {
            return DivergenceSign::Unknown;
        };
        if !roots.is_empty() {
            if mult % 2 == 1 {
                return DivergenceSign::Indefinite;
            }
            has_even_real_root = true;
        }
    }

    match (lead_pos, has_even_real_root) {
        (true, false) => DivergenceSign::Positive,
        (true, true) => DivergenceSign::NonNegative,
        (false, false) => DivergenceSign::Negative,
        (false, true) => DivergenceSign::NonPositive,
    }
}

fn coeff_rbig(poly: &Poly2<RBig>, tx: usize, ty: usize) -> RBig {
    poly.terms()
        .iter()
        .find(|(ex, ey, _)| *ex == tx && *ey == ty)
        .map(|(_, _, c)| c.clone())
        .unwrap_or(RBig::ZERO)
}

fn classify_quadratic_rbig(poly: &Poly2<RBig>) -> DivergenceSign {
    // a*x^2 + b*x*y + c*y^2 + d*x + e*y + f
    let a = coeff_rbig(poly, 2, 0);
    let b = coeff_rbig(poly, 1, 1);
    let c = coeff_rbig(poly, 0, 2);
    let d = coeff_rbig(poly, 1, 0);
    let e = coeff_rbig(poly, 0, 1);
    let f = coeff_rbig(poly, 0, 0);

    let two = RBig::from(2);
    let four = RBig::from(4);
    let disc = four.mul_ref(&a).mul_ref(&c).sub_ref(&b.mul_ref(&b));

    if disc > RBig::ZERO {
        // Strictly definite quadratic part: find unique extremum
        let x_star = b
            .mul_ref(&e)
            .sub_ref(&two.mul_ref(&c).mul_ref(&d))
            .div_ref(&disc);
        let y_star = b
            .mul_ref(&d)
            .sub_ref(&two.mul_ref(&a).mul_ref(&e))
            .div_ref(&disc);
        let val = poly.eval(&x_star, &y_star);
        return if a > RBig::ZERO {
            if val > RBig::ZERO {
                DivergenceSign::Positive
            } else if val.is_zero() {
                DivergenceSign::NonNegative
            } else {
                DivergenceSign::Indefinite
            }
        } else if val < RBig::ZERO {
            DivergenceSign::Negative
        } else if val.is_zero() {
            DivergenceSign::NonPositive
        } else {
            DivergenceSign::Indefinite
        };
    }

    if disc < RBig::ZERO {
        return DivergenceSign::Indefinite;
    }

    // Degenerate parabolic cylinder: 4*a*c == b^2. If a != 0:
    // substitute x = u - (b / (2a)) * y -> a*u^2 + d*u + (e - b*d/(2a))*y + f.
    if !a.is_zero() {
        let two_a = two.mul_ref(&a);
        let e_prime = e.sub_ref(&b.mul_ref(&d).div_ref(&two_a));
        if !e_prime.is_zero() {
            return DivergenceSign::Indefinite;
        }
        let delta_u = d.mul_ref(&d).sub_ref(&four.mul_ref(&a).mul_ref(&f));
        return if a > RBig::ZERO {
            if delta_u < RBig::ZERO {
                DivergenceSign::Positive
            } else if delta_u.is_zero() {
                DivergenceSign::NonNegative
            } else {
                DivergenceSign::Indefinite
            }
        } else if delta_u < RBig::ZERO {
            DivergenceSign::Negative
        } else if delta_u.is_zero() {
            DivergenceSign::NonPositive
        } else {
            DivergenceSign::Indefinite
        };
    }

    // If a == 0 and disc == 0 then b == 0; univariate in y (handled earlier), fallback safely:
    if !c.is_zero() {
        if !d.is_zero() {
            return DivergenceSign::Indefinite;
        }
        let delta_y = e.mul_ref(&e).sub_ref(&four.mul_ref(&c).mul_ref(&f));
        return if c > RBig::ZERO {
            if delta_y < RBig::ZERO {
                DivergenceSign::Positive
            } else if delta_y.is_zero() {
                DivergenceSign::NonNegative
            } else {
                DivergenceSign::Indefinite
            }
        } else if delta_y < RBig::ZERO {
            DivergenceSign::Negative
        } else if delta_y.is_zero() {
            DivergenceSign::NonPositive
        } else {
            DivergenceSign::Indefinite
        };
    }
    DivergenceSign::Indefinite
}

fn has_opposite_signs_on_grid(poly: &Poly2<f64>, tol: f64) -> bool {
    let mut saw_pos = false;
    let mut saw_neg = false;
    let coords = [-5.0, -2.5, -1.0, -0.5, 0.0, 0.5, 1.0, 2.5, 5.0];
    for &x in &coords {
        for &y in &coords {
            let v = poly.eval(&x, &y);
            if !v.is_finite() {
                continue;
            }
            if v > tol {
                saw_pos = true;
            } else if v < -tol {
                saw_neg = true;
            }
            if saw_pos && saw_neg {
                return true;
            }
        }
    }
    // Check a larger ring for sign changes beyond [-5, 5]^2
    for k in 0..16 {
        let ang = (k as f64) * std::f64::consts::TAU / 16.0;
        let (si, co) = ang.sin_cos();
        for r in [20.0, 100.0] {
            let v = poly.eval(&(r * co), &(r * si));
            if !v.is_finite() {
                continue;
            }
            if v > tol {
                saw_pos = true;
            } else if v < -tol {
                saw_neg = true;
            }
            if saw_pos && saw_neg {
                return true;
            }
        }
    }
    false
}

/// Exact Bendixson–Dulac divergence check over `RBig`.
///
/// Never produces false positives: returns `Unknown` for higher-degree
/// multivariate polynomials whose sign cannot be certified without SOS/CAD.
pub fn analyze_bendixson_dulac_rbig(p: &Poly2<RBig>, q: &Poly2<RBig>) -> BendixsonDulacResult {
    let div = Poly2::divergence(p, q);
    let expr = format_poly2_rbig(&div);
    let Some(deg) = div.degree() else {
        return make_result(expr, DivergenceSign::Zero);
    };
    if deg == 0 {
        let c = div.constant_term(&RBig::ZERO);
        let sign = if c > RBig::ZERO {
            DivergenceSign::Positive
        } else {
            DivergenceSign::Negative
        };
        return make_result(expr, sign);
    }
    if deg % 2 == 1 {
        return make_result(expr, DivergenceSign::Indefinite);
    }

    // Pure even-exponent polynomial with identical coefficient signs (e.g., 1 + x^2 + y^4)
    let all_even_exp = div
        .terms()
        .iter()
        .all(|(ex, ey, _)| ex % 2 == 0 && ey % 2 == 0);
    if all_even_exp {
        let all_pos = div.terms().iter().all(|(_, _, c)| *c > RBig::ZERO);
        let all_neg = div.terms().iter().all(|(_, _, c)| *c < RBig::ZERO);
        let c0 = div.constant_term(&RBig::ZERO);
        if all_pos {
            return make_result(
                expr,
                if c0 > RBig::ZERO {
                    DivergenceSign::Positive
                } else {
                    DivergenceSign::NonNegative
                },
            );
        }
        if all_neg {
            return make_result(
                expr,
                if c0 < RBig::ZERO {
                    DivergenceSign::Negative
                } else {
                    DivergenceSign::NonPositive
                },
            );
        }
    }

    if let Some(uni) = poly2_to_univariate(&div) {
        return make_result(expr, classify_univariate_rbig(&uni));
    }
    if deg == 2 {
        return make_result(expr, classify_quadratic_rbig(&div));
    }
    let sign = if has_opposite_signs_on_grid(&div.to_f64(), 1e-10) {
        DivergenceSign::Indefinite
    } else {
        DivergenceSign::Unknown
    };
    make_result(expr, sign)
}

/// Conservative floating-point Bendixson–Dulac divergence check for numeric `MpFloat` VFs.
pub fn analyze_bendixson_dulac_f64(
    p: &Poly2<f64>,
    q: &Poly2<f64>,
    tol: f64,
) -> BendixsonDulacResult {
    let raw_div = Poly2::divergence(p, q);
    let div = Poly2::from_terms(
        raw_div
            .terms()
            .iter()
            .filter(|(_, _, c)| c.is_finite() && c.abs() > tol)
            .cloned()
            .collect(),
    );
    let expr = format_poly2_f64(&div);
    let Some(deg) = div.degree() else {
        return make_result(expr, DivergenceSign::Zero);
    };
    if deg == 0 {
        let c = div.constant_term(&0.0);
        let sign = if c > 0.0 {
            DivergenceSign::Positive
        } else {
            DivergenceSign::Negative
        };
        return make_result(expr, sign);
    }
    if deg % 2 == 1 {
        return make_result(expr, DivergenceSign::Indefinite);
    }
    let all_even_exp = div
        .terms()
        .iter()
        .all(|(ex, ey, _)| ex % 2 == 0 && ey % 2 == 0);
    if all_even_exp {
        let all_pos = div.terms().iter().all(|(_, _, c)| *c > tol);
        let all_neg = div.terms().iter().all(|(_, _, c)| *c < -tol);
        let c0 = div.constant_term(&0.0);
        if all_pos {
            return make_result(
                expr,
                if c0 > tol {
                    DivergenceSign::Positive
                } else {
                    DivergenceSign::NonNegative
                },
            );
        }
        if all_neg {
            return make_result(
                expr,
                if c0 < -tol {
                    DivergenceSign::Negative
                } else {
                    DivergenceSign::NonPositive
                },
            );
        }
    }
    if let Some(uni) = poly2_to_univariate(&div) {
        if let Ok(roots) = real_roots_aberth_f64(&uni, 1e-9, 1e-7) {
            if roots.is_empty() {
                let lead_pos = uni.coeff(deg, &0.0) > 0.0;
                return make_result(
                    expr,
                    if lead_pos {
                        DivergenceSign::Positive
                    } else {
                        DivergenceSign::Negative
                    },
                );
            }
            if has_opposite_signs_on_grid(&div, tol) {
                return make_result(expr, DivergenceSign::Indefinite);
            }
        }
    }
    let sign = if has_opposite_signs_on_grid(&div, tol) {
        DivergenceSign::Indefinite
    } else {
        DivergenceSign::Unknown
    };
    make_result(expr, sign)
}
