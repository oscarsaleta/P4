//! Bivariate real root solver for `P(x, y) = 0, Q(x, y) = 0` using exact
//! Sylvester resultant $\operatorname{Res}_y(P, Q)$, generic shearing, Sturm
//! isolation, high-precision Aberth–Ehrlich back-substitution, and 2D Newton polishing.

use dashu_int::ops::UnsignedAbs;
use dashu_int::IBig;
use dashu_ratio::RBig;
use p4_poly::gcd::{gcd_poly2_rbig, resultant_poly2_y_rbig};
use p4_poly::{MpFloat, Poly1, Poly2, RealScalar};

use crate::numeric::real_roots_aberth_mpf;
use crate::univariate::{isolate_real_roots_rbig, try_exact_rational_root, RealRoot};
use crate::RootsError;

const SHEAR_LAMBDAS: &[i64] = &[0, 1, -1, 2, -2, 3, -3, 5, -5];
const MAX_NEWTON_2D_ITERS: usize = 64;

/// Isolated real solution `(x, y)` of a bivariate polynomial system.
#[derive(Clone, Debug, PartialEq)]
pub enum RealPoint {
    /// Certified exact rational solution.
    Exact { x: RBig, y: RBig },
    /// High-precision numeric solution (irrational or numeric input).
    Numeric { x: MpFloat, y: MpFloat },
}

impl RealPoint {
    pub fn is_exact(&self) -> bool {
        matches!(self, Self::Exact { .. })
    }

    pub fn to_mpf(&self, prec_digits: usize) -> (MpFloat, MpFloat) {
        match self {
            Self::Exact { x, y } => (
                MpFloat::from_rbig(x, prec_digits),
                MpFloat::from_rbig(y, prec_digits),
            ),
            Self::Numeric { x, y } => {
                let cx = if x.prec_digits() >= prec_digits {
                    x.clone()
                } else {
                    MpFloat::parse_decimal(&x.to_scientific_string(), prec_digits)
                        .unwrap_or_else(|_| x.clone())
                };
                let cy = if y.prec_digits() >= prec_digits {
                    y.clone()
                } else {
                    MpFloat::parse_decimal(&y.to_scientific_string(), prec_digits)
                        .unwrap_or_else(|_| y.clone())
                };
                (cx, cy)
            }
        }
    }

    pub fn to_f64(&self) -> (f64, f64) {
        match self {
            Self::Exact { x, y } => (
                MpFloat::from_rbig(x, 20).to_f64_lossy(),
                MpFloat::from_rbig(y, 20).to_f64_lossy(),
            ),
            Self::Numeric { x, y } => (x.to_f64_lossy(), y.to_f64_lossy()),
        }
    }
}

pub(crate) struct SystemWithJac<'a> {
    pub(crate) p: &'a Poly2<MpFloat>,
    pub(crate) q: &'a Poly2<MpFloat>,
    pub(crate) px: &'a Poly2<MpFloat>,
    pub(crate) py: &'a Poly2<MpFloat>,
    pub(crate) qx: &'a Poly2<MpFloat>,
    pub(crate) qy: &'a Poly2<MpFloat>,
}

pub(crate) fn polish_2d_newton_pub(
    sys: &SystemWithJac<'_>,
    x: MpFloat,
    y: MpFloat,
    prec: usize,
) -> (MpFloat, MpFloat) {
    polish_2d_newton(sys, x, y, prec)
}

pub(crate) fn try_exact_point_pub(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    x: &MpFloat,
    y: &MpFloat,
) -> Option<(RBig, RBig)> {
    try_exact_point(p, q, x, y)
}

fn polish_2d_newton(
    sys: &SystemWithJac<'_>,
    mut x: MpFloat,
    mut y: MpFloat,
    prec: usize,
) -> (MpFloat, MpFloat) {
    let SystemWithJac {
        p,
        q,
        px,
        py,
        qx,
        qy,
    } = sys;
    let zero = MpFloat::zero(prec);
    let one = MpFloat::from_i64(1, prec);
    let tol = MpFloat::parse_decimal(&format!("1e-{}", prec.saturating_sub(6).max(12)), prec)
        .unwrap_or(zero.clone());

    for _ in 0..MAX_NEWTON_2D_ITERS {
        let fv = p.eval(&x, &y);
        let gv = q.eval(&x, &y);
        let res = fv.abs().add_ref(&gv.abs());
        if res.is_zero() || !res.is_finite() {
            break;
        }
        let j11 = px.eval(&x, &y);
        let j12 = py.eval(&x, &y);
        let j21 = qx.eval(&x, &y);
        let j22 = qy.eval(&x, &y);
        let det = j11.mul_ref(&j22).sub_ref(&j12.mul_ref(&j21));
        if det.is_zero() || !det.is_finite() {
            break;
        }
        let dx = fv.mul_ref(&j22).sub_ref(&j12.mul_ref(&gv)).div_ref(&det);
        let dy = j11.mul_ref(&gv).sub_ref(&fv.mul_ref(&j21)).div_ref(&det);
        if !dx.is_finite() || !dy.is_finite() {
            break;
        }
        let nx = x.sub_ref(&dx);
        let ny = y.sub_ref(&dy);
        let nres = p.eval(&nx, &ny).abs().add_ref(&q.eval(&nx, &ny).abs());
        if nres <= res {
            x = nx;
            y = ny;
        } else {
            break;
        }
        let step_mag = dx.abs().add_ref(&dy.abs());
        let scale = one.add_ref(&x.abs()).add_ref(&y.abs());
        if step_mag <= tol.mul_ref(&scale) {
            break;
        }
    }
    (x, y)
}

fn try_exact_point(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    x: &MpFloat,
    y: &MpFloat,
) -> Option<(RBig, RBig)> {
    // Check x against univariate resultant or directly via continued fractions
    let rx = try_exact_rational_from_mpf(x)?;
    let py = p.eval_at_x(&rx);
    let qy = q.eval_at_x(&rx);
    let ry = if !py.is_zero() {
        try_exact_rational_root(&py, y)?
    } else if !qy.is_zero() {
        try_exact_rational_root(&qy, y)?
    } else {
        return None;
    };
    if p.eval(&rx, &ry).is_zero() && q.eval(&rx, &ry).is_zero() {
        Some((rx, ry))
    } else {
        None
    }
}

fn try_exact_rational_from_mpf(x: &MpFloat) -> Option<RBig> {
    if x.is_zero() {
        return Some(RBig::ZERO);
    }
    let work = x.prec_digits().max(24);
    let mut val = x.clone();
    let mut p_prev = IBig::ZERO;
    let mut p_cur = IBig::ONE;
    let mut q_prev = IBig::ONE;
    let mut q_cur = IBig::ZERO;
    let tol =
        MpFloat::parse_decimal(&format!("1e-{}", work.saturating_sub(10).max(12)), work).ok()?;

    for _ in 0..24 {
        let a_str = format!("{}", val.as_dbig().trunc());
        let a = a_str.parse::<IBig>().ok()?;
        let p_next = &a * &p_cur + &p_prev;
        let q_next = &a * &q_cur + &q_prev;
        let q_abs = q_next.clone().unsigned_abs();
        if q_abs > 100_000u64.into() {
            break;
        }
        if !q_next.is_zero() {
            let cand = if q_next > IBig::ZERO {
                RBig::from_parts(p_next.clone(), q_abs)
            } else {
                RBig::from_parts(-p_next.clone(), q_abs)
            };
            let cand_m = MpFloat::from_rbig(&cand, work);
            if cand_m.sub_ref(x).abs() <= tol.mul_ref(&MpFloat::from_i64(1, work).add_ref(&x.abs()))
            {
                return Some(cand);
            }
        }
        let a_m = MpFloat::parse_decimal(&a.to_string(), work).ok()?;
        let frac = val.sub_ref(&a_m);
        if frac.is_zero() {
            break;
        }
        let inv = MpFloat::from_i64(1, work).div_ref(&frac);
        if !inv.is_finite() {
            break;
        }
        p_prev = p_cur;
        p_cur = p_next;
        q_prev = q_cur;
        q_cur = q_next;
        val = inv;
    }
    None
}

/// Evaluate `poly(xm, y)` into a univariate `MpFloat` polynomial in `y`, zeroing
/// coefficients dominated by cancellation noise relative to the largest term contributing
/// to that `y`-power (so identically vanishing irrational fibers become `Poly1::zero()`).
fn eval_poly2_at_x_mpf(
    poly: &Poly2<RBig>,
    xm: &MpFloat,
    work_digits: usize,
    cancel_tol: &MpFloat,
) -> Poly1<MpFloat> {
    let n = poly.degree_y().unwrap_or(0) + 1;
    let zero = MpFloat::zero(work_digits);
    let mut coeffs = vec![zero.clone(); n];
    let mut max_term = vec![zero; n];
    for (ex, ey, c) in poly.terms() {
        let cm = MpFloat::from_rbig(c, work_digits);
        let term = cm.mul_ref(&xm.pow_usize(*ex));
        let mag = term.abs();
        if mag > max_term[*ey] {
            max_term[*ey] = mag;
        }
        coeffs[*ey] = coeffs[*ey].add_ref(&term);
    }
    for (coeff, scale) in coeffs.iter_mut().zip(&max_term) {
        if !scale.is_zero() && coeff.abs() <= cancel_tol.mul_ref(scale) {
            *coeff = MpFloat::zero(work_digits);
        }
    }
    Poly1::from_dense(coeffs)
}

fn solve_bivariate_with_shear(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    lambda: i64,
    precision: usize,
    work_digits: usize,
) -> Result<(Vec<RealPoint>, bool), RootsError> {
    // Shear: x = u + lambda * y, so we substitute x -> u + lambda * y
    let (ps, qs) = if lambda == 0 {
        (p.clone(), q.clone())
    } else {
        let u = Poly2::var_x(&RBig::ZERO);
        let y = Poly2::var_y(&RBig::ZERO);
        let fx = u.add_ref(&y.scale(&RBig::from(lambda)));
        (
            p.compose(&fx, &y, &RBig::ZERO),
            q.compose(&fx, &y, &RBig::ZERO),
        )
    };

    let res_u = resultant_poly2_y_rbig(&ps, &qs)?;
    if res_u.is_zero() {
        return Err(RootsError::InfinitelyManySolutions(
            "resultant is identically zero".into(),
        ));
    }

    let u_roots = isolate_real_roots_rbig(&res_u, work_digits)?;
    let p_m = p.to_mpf(work_digits);
    let q_m = q.to_mpf(work_digits);
    let px_m = p_m.partial_x();
    let py_m = p_m.partial_y();
    let qx_m = q_m.partial_x();
    let qy_m = q_m.partial_y();

    let tol_match = MpFloat::parse_decimal(&format!("1e-{}", precision.max(6)), work_digits)?;
    let tol_im = MpFloat::parse_decimal(
        &format!("1e-{}", (precision + 4).min(work_digits - 6)),
        work_digits,
    )?;
    let cancel_digits = (work_digits / 2)
        .max(precision + 6)
        .min(work_digits.saturating_sub(6));
    let cancel_tol = MpFloat::parse_decimal(&format!("1e-{cancel_digits}"), work_digits)?;
    let dedup_tol =
        MpFloat::parse_decimal(&format!("1e-{}", precision.saturating_add(4)), work_digits)?;
    let lam_r = RBig::from(lambda);
    let lam_m = MpFloat::from_i64(lambda, work_digits);

    let mut need_shear = false;
    let mut points = Vec::new();

    for ur in u_roots {
        let um = ur.to_mpf(work_digits);
        // Evaluate both substituted polynomials in y, stripping cancellation noise.
        let ps_y = eval_poly2_at_x_mpf(&ps, &um, work_digits, &cancel_tol);
        let qs_y = eval_poly2_at_x_mpf(&qs, &um, work_digits, &cancel_tol);

        // Pick non-degenerate polynomial in y to find candidates
        let mut y_candidates = Vec::new();
        if let RealRoot::Exact { value: ref ru, .. } = ur {
            let py_exact = ps.eval_at_x(ru);
            let qy_exact = qs.eval_at_x(ru);
            if !py_exact.is_zero() && py_exact.degree().unwrap_or(0) >= 1 {
                for yr in isolate_real_roots_rbig(&py_exact, work_digits)? {
                    if let RealRoot::Exact { value: ry, .. } = yr {
                        if qy_exact.eval(&ry).is_zero() {
                            let rx = ru.add_ref(&lam_r.mul_ref(&ry));
                            points.push(RealPoint::Exact { x: rx, y: ry });
                        }
                    } else {
                        y_candidates.push(yr.to_mpf(work_digits));
                    }
                }
            } else if !qy_exact.is_zero() && qy_exact.degree().unwrap_or(0) >= 1 {
                for yr in isolate_real_roots_rbig(&qy_exact, work_digits)? {
                    if let RealRoot::Exact { value: ry, .. } = yr {
                        if py_exact.eval(&ry).is_zero() {
                            let rx = ru.add_ref(&lam_r.mul_ref(&ry));
                            points.push(RealPoint::Exact { x: rx, y: ry });
                        }
                    } else {
                        y_candidates.push(yr.to_mpf(work_digits));
                    }
                }
            } else if py_exact.is_zero() && qy_exact.is_zero() {
                need_shear = true;
            }
        } else {
            let ps_dropped = ps_y.degree().unwrap_or(0) < ps.degree_y().unwrap_or(0);
            let qs_dropped = qs_y.degree().unwrap_or(0) < qs.degree_y().unwrap_or(0);
            if ps_dropped && qs_dropped {
                need_shear = true;
            }
            let mut ps_err = None;
            if !ps_y.is_zero() && ps_y.degree().unwrap_or(0) >= 1 {
                match real_roots_aberth_mpf(&ps_y, &tol_im, &dedup_tol) {
                    Ok(mut ys) => y_candidates.append(&mut ys),
                    Err(RootsError::ConvergenceFailed(msg)) => ps_err = Some(msg),
                    Err(e) => return Err(e),
                }
            }
            if (y_candidates.is_empty() || ps_dropped)
                && !qs_y.is_zero()
                && qs_y.degree().unwrap_or(0) >= 1
            {
                match real_roots_aberth_mpf(&qs_y, &tol_im, &dedup_tol) {
                    Ok(mut ys) => y_candidates.append(&mut ys),
                    Err(RootsError::ConvergenceFailed(_)) if !y_candidates.is_empty() => {}
                    Err(e) => return Err(e),
                }
            } else if y_candidates.is_empty() {
                if let Some(msg) = ps_err {
                    return Err(RootsError::ConvergenceFailed(msg));
                }
            }
        }

        let sys = SystemWithJac {
            p: &p_m,
            q: &q_m,
            px: &px_m,
            py: &py_m,
            qx: &qx_m,
            qy: &qy_m,
        };
        for ym in y_candidates {
            let xm0 = um.add_ref(&lam_m.mul_ref(&ym));
            let (xm, ym_p) = polish_2d_newton(&sys, xm0, ym, work_digits);
            let rp = p_m.eval(&xm, &ym_p).abs();
            let rq = q_m.eval(&xm, &ym_p).abs();
            if rp <= tol_match && rq <= tol_match {
                if let Some((rx, ry)) = try_exact_point(p, q, &xm, &ym_p) {
                    points.push(RealPoint::Exact { x: rx, y: ry });
                } else {
                    points.push(RealPoint::Numeric { x: xm, y: ym_p });
                }
            }
        }
    }

    Ok((points, need_shear))
}

/// Find all isolated real solutions `(x, y)` of `P(x, y) = 0, Q(x, y) = 0` over $\mathbb{Q}$.
///
/// Returns `RootsError::InfinitelyManySolutions` if `gcd(P, Q)` is non-constant or either
/// polynomial is identically zero.
pub fn solve_bivariate_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    precision: usize,
    working_digits: usize,
) -> Result<Vec<RealPoint>, RootsError> {
    if p.is_zero() || q.is_zero() {
        return Err(RootsError::InfinitelyManySolutions(
            "at least one polynomial is identically zero".into(),
        ));
    }
    let g = gcd_poly2_rbig(p, q)?;
    if g.degree().unwrap_or(0) >= 1 {
        return Err(RootsError::InfinitelyManySolutions(
            "polynomials share a non-constant common factor".into(),
        ));
    }
    if p.degree().unwrap_or(0) == 0 || q.degree().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }

    let prec = precision.max(1);
    let work = working_digits.max(2 * prec + 20).max(40);

    // Handle pure univariate cases cleanly
    if p.degree_y().unwrap_or(0) == 0 {
        let px = p.eval_at_y(&RBig::ZERO);
        let xs = isolate_real_roots_rbig(&px, work)?;
        let mut out = Vec::new();
        for xr in xs {
            if let RealRoot::Exact { value: rx, .. } = xr {
                let qy = q.eval_at_x(&rx);
                if qy.is_zero() {
                    return Err(RootsError::InfinitelyManySolutions(
                        "vertical line factor".into(),
                    ));
                }
                for yr in isolate_real_roots_rbig(&qy, work)? {
                    match yr {
                        RealRoot::Exact { value: ry, .. } => {
                            out.push(RealPoint::Exact {
                                x: rx.clone(),
                                y: ry,
                            });
                        }
                        _ => {
                            out.push(RealPoint::Numeric {
                                x: MpFloat::from_rbig(&rx, work),
                                y: yr.to_mpf(work),
                            });
                        }
                    }
                }
            } else {
                let xm = xr.to_mpf(work);
                let cancel_digits = (work / 2).max(prec + 6).min(work.saturating_sub(6));
                let cancel_tol = MpFloat::parse_decimal(&format!("1e-{cancel_digits}"), work)?;
                let qy = eval_poly2_at_x_mpf(q, &xm, work, &cancel_tol);
                if qy.is_zero() || qy.degree().unwrap_or(0) == 0 {
                    continue;
                }
                let tol_im = MpFloat::parse_decimal(&format!("1e-{}", prec + 4), work)?;
                let dedup = MpFloat::parse_decimal(&format!("1e-{}", prec + 4), work)?;
                let candidates = match real_roots_aberth_mpf(&qy, &tol_im, &dedup) {
                    Ok(ys) => ys,
                    Err(RootsError::ConvergenceFailed(_)) => continue,
                    Err(e) => return Err(e),
                };
                if candidates.is_empty() {
                    continue;
                }
                let p_m = p.to_mpf(work);
                let q_m = q.to_mpf(work);
                let px_m = p_m.partial_x();
                let py_m = p_m.partial_y();
                let qx_m = q_m.partial_x();
                let qy_m = q_m.partial_y();
                let tol_match = MpFloat::parse_decimal(&format!("1e-{}", prec.max(6)), work)?;
                let sys = SystemWithJac {
                    p: &p_m,
                    q: &q_m,
                    px: &px_m,
                    py: &py_m,
                    qx: &qx_m,
                    qy: &qy_m,
                };
                for ym in candidates {
                    let (xm_p, ym_p) = polish_2d_newton(&sys, xm.clone(), ym, work);
                    let rp = p_m.eval(&xm_p, &ym_p).abs();
                    let rq = q_m.eval(&xm_p, &ym_p).abs();
                    if rp <= tol_match && rq <= tol_match {
                        if let Some((rx, ry)) = try_exact_point(p, q, &xm_p, &ym_p) {
                            out.push(RealPoint::Exact { x: rx, y: ry });
                        } else {
                            out.push(RealPoint::Numeric { x: xm_p, y: ym_p });
                        }
                    }
                }
            }
        }
        return Ok(dedup_and_sort_points(out, prec, work));
    }
    if q.degree_y().unwrap_or(0) == 0 {
        return solve_bivariate_rbig(q, p, prec, work);
    }

    // Try exact Rational Univariate Representation (RUR) first when a separating shear exists.
    if let Ok(Some(pts)) = crate::rur::solve_bivariate_rur_rbig(p, q, prec, work) {
        return Ok(dedup_and_sort_points(pts, prec, work));
    }

    let mut best_points = Vec::new();
    for &lambda in SHEAR_LAMBDAS {
        match solve_bivariate_with_shear(p, q, lambda, prec, work) {
            Ok((pts, need_shear)) => {
                if !need_shear {
                    return Ok(dedup_and_sort_points(pts, prec, work));
                }
                if pts.len() > best_points.len() {
                    best_points = pts;
                }
            }
            Err(RootsError::InfinitelyManySolutions(msg)) => {
                return Err(RootsError::InfinitelyManySolutions(msg));
            }
            Err(_) => continue,
        }
    }
    Ok(dedup_and_sort_points(best_points, prec, work))
}

/// Find isolated real solutions `(x, y)` of a numeric `Poly2<MpFloat>` system inside
/// a bounded box using outward-rounded Krawczyk interval Newton subdivision followed
/// by high-precision `MpFloat` 2D Newton polishing.
pub fn solve_bivariate_mpf_in_box(
    p: &Poly2<MpFloat>,
    q: &Poly2<MpFloat>,
    cfg: &crate::interval::KrawczykConfig,
    precision: usize,
    working_digits: usize,
) -> Result<Vec<RealPoint>, RootsError> {
    let work = working_digits.max(2 * precision + 20).max(40);
    let pf = p.to_f64();
    let qf = q.to_f64();
    let roots = crate::interval::solve_bivariate_krawczyk(&pf, &qf, cfg)?;
    let px_m = p.partial_x();
    let py_m = p.partial_y();
    let qx_m = q.partial_x();
    let qy_m = q.partial_y();
    let tol = MpFloat::parse_decimal(&format!("1e-{}", precision.max(4)), work)?;
    let sys = SystemWithJac {
        p,
        q,
        px: &px_m,
        py: &py_m,
        qx: &qx_m,
        qy: &qy_m,
    };
    let mut out = Vec::with_capacity(roots.len());
    for r in roots {
        let x0 = MpFloat::parse_decimal(&format!("{:.17e}", r.x), work)?;
        let y0 = MpFloat::parse_decimal(&format!("{:.17e}", r.y), work)?;
        let (x, y) = polish_2d_newton(&sys, x0, y0, work);
        if p.eval(&x, &y).abs() <= tol && q.eval(&x, &y).abs() <= tol {
            out.push(RealPoint::Numeric { x, y });
        }
    }
    Ok(dedup_and_sort_points(out, precision, work))
}

/// Find isolated real solutions `(x, y)` of a numeric `Poly2<MpFloat>` system.
///
/// Uses exact resultant/RUR elimination for low-degree systems (`deg(P) * deg(Q) <= 16`),
/// falling back to certified Krawczyk interval Newton subdivision when higher-degree
/// elimination blows up or fails.
pub fn solve_bivariate_mpf(
    p: &Poly2<MpFloat>,
    q: &Poly2<MpFloat>,
    precision: usize,
    working_digits: usize,
) -> Result<Vec<RealPoint>, RootsError> {
    let work = working_digits.max(2 * precision + 20).max(40);
    let deg_prod = p
        .degree()
        .unwrap_or(0)
        .saturating_mul(q.degree().unwrap_or(0));
    let exact_res = if deg_prod <= 16 {
        let convert = |poly: &Poly2<MpFloat>| -> Result<Poly2<RBig>, RootsError> {
            let mut terms = Vec::with_capacity(poly.terms().len());
            for (ex, ey, c) in poly.terms() {
                // Round to a capped rational precision so resultant matrix stays compact
                let sig = work.min(24);
                let s = c.to_scientific_string_prec(sig);
                let r =
                    p4_poly::parser::parse_decimal_exact(&s).map_err(RootsError::InvalidInput)?;
                terms.push((*ex, *ey, r));
            }
            Ok(Poly2::from_terms(terms))
        };
        convert(p).and_then(|pr| {
            convert(q).and_then(|qr| solve_bivariate_rbig(&pr, &qr, precision.min(18), work))
        })
    } else {
        Err(RootsError::ConvergenceFailed(
            "degree product exceeds exact resultant threshold".into(),
        ))
    };

    let pts = match exact_res {
        Ok(pts) => pts,
        Err(RootsError::InfinitelyManySolutions(msg)) => {
            return Err(RootsError::InfinitelyManySolutions(msg));
        }
        Err(_) => {
            let cfg = crate::interval::KrawczykConfig::default();
            return solve_bivariate_mpf_in_box(p, q, &cfg, precision, work);
        }
    };
    let px_m = p.partial_x();
    let py_m = p.partial_y();
    let qx_m = q.partial_x();
    let qy_m = q.partial_y();
    let tol = MpFloat::parse_decimal(&format!("1e-{}", precision.max(4)), work)?;
    let mut out = Vec::with_capacity(pts.len());
    let sys = SystemWithJac {
        p,
        q,
        px: &px_m,
        py: &py_m,
        qx: &qx_m,
        qy: &qy_m,
    };
    for pt in pts {
        let (x0, y0) = pt.to_mpf(work);
        let (x, y) = polish_2d_newton(&sys, x0, y0, work);
        if p.eval(&x, &y).abs() <= tol && q.eval(&x, &y).abs() <= tol {
            out.push(RealPoint::Numeric { x, y });
        }
    }
    Ok(dedup_and_sort_points(out, precision, work))
}

fn dedup_and_sort_points(
    mut pts: Vec<RealPoint>,
    precision: usize,
    work_digits: usize,
) -> Vec<RealPoint> {
    let tol = MpFloat::parse_decimal(&format!("1e-{}", precision.max(4)), work_digits)
        .unwrap_or_else(|_| MpFloat::zero(work_digits));
    pts.sort_by(|a, b| {
        let (ax, ay) = a.to_mpf(work_digits);
        let (bx, by) = b.to_mpf(work_digits);
        ax.partial_cmp(&bx)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| ay.partial_cmp(&by).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut out: Vec<RealPoint> = Vec::with_capacity(pts.len());
    for p in pts {
        let (px, py) = p.to_mpf(work_digits);
        let mut merged = false;
        for existing in &mut out {
            let (ex, ey) = existing.to_mpf(work_digits);
            if px.sub_ref(&ex).abs() <= tol && py.sub_ref(&ey).abs() <= tol {
                // Prefer exact rational representation if either is exact
                if p.is_exact() && !existing.is_exact() {
                    *existing = p.clone();
                }
                merged = true;
                break;
            }
        }
        if !merged {
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use p4_poly::parser::parse_poly2_exact;

    #[test]
    fn shear_zero_recovers_roots_on_vanishing_irrational_fiber() {
        let p = parse_poly2_exact("(x^2 - 2)^2 * (y - 1)").unwrap();
        let q = parse_poly2_exact("(y^2 - 3)^2 * (x - 1)").unwrap();
        let (shear_pts, _) = solve_bivariate_with_shear(&p, &q, 0, 12, 48).unwrap();
        let deduped = dedup_and_sort_points(shear_pts, 12, 48);
        assert_eq!(
            deduped.len(),
            5,
            "expected 5 real roots on shear=0, got {deduped:?}"
        );

        let full_pts = solve_bivariate_rbig(&p, &q, 12, 48).unwrap();
        assert_eq!(
            full_pts.len(),
            5,
            "expected 5 real roots from solve_bivariate_rbig, got {full_pts:?}"
        );
    }

    #[test]
    fn univariate_p_branch_rejects_spurious_asymptote_and_keeps_true_roots() {
        // Leading y-coeff of Q vanishes at x = ±sqrt(2), leaving Q = 1 != 0 (no real roots).
        let p_empty = parse_poly2_exact("x^2 - 2").unwrap();
        let q_empty = parse_poly2_exact("(x^2 - 2)*y + 1").unwrap();
        let empty = solve_bivariate_rbig(&p_empty, &q_empty, 12, 48).unwrap();
        assert!(empty.is_empty(), "expected no roots, got {empty:?}");

        // Leading y^2-coeff of Q vanishes at x = ±sqrt(2), leaving Q = y - 1 => (±sqrt(2), 1).
        let q_true = parse_poly2_exact("(x^2 - 2)*y^2 + y - 1").unwrap();
        let found = solve_bivariate_rbig(&p_empty, &q_true, 12, 48).unwrap();
        assert_eq!(found.len(), 2, "expected 2 roots, got {found:?}");
        for pt in &found {
            let (x, y) = pt.to_f64();
            assert!((x * x - 2.0).abs() < 1e-10);
            assert!((y - 1.0).abs() < 1e-10);
        }
    }
}
