//! Exact Rational Univariate Representation (RUR) for zero-dimensional bivariate
//! polynomial systems over $\mathbb{Q}$ using generic linear shearing, resultant
//! elimination, and D5 dynamic splitting over $\mathbb{Q}[u]/(f(u))$
//! (Della Dora–Dicrescenzo–Duval 1985; Rouillier 1999).

use dashu_ratio::RBig;
use p4_poly::gcd::{
    gcd_poly1_rbig, gcd_poly2_rbig, resultant_poly2_y_rbig, square_free_poly1_rbig,
};
use p4_poly::{MpFloat, Poly1, Poly2, RealScalar};

use crate::bivariate::{polish_2d_newton_pub, try_exact_point_pub, RealPoint, SystemWithJac};
use crate::univariate::{isolate_real_roots_rbig, RealRoot};
use crate::RootsError;

const SHEAR_LAMBDAS: &[i64] = &[0, 1, -1, 2, -2, 3, -3, 5, -5];
const MAX_D5_STEPS: usize = 4096;

/// One rational univariate representation component over a square-free separating polynomial `f(u)`.
///
/// Every root `u` of `f(u) = 0` corresponds to `(x, y) = (x_poly(u), y_poly(u))`
/// satisfying `P(x, y) = Q(x, y) = 0`.
#[derive(Clone, Debug, PartialEq)]
pub struct RurComponent {
    pub separating_poly: Poly1<RBig>,
    pub x_poly: Poly1<RBig>,
    pub y_poly: Poly1<RBig>,
    pub shear: i64,
}

/// Extended Euclidean algorithm in `Q[u]`: returns `(g, s, t)` with `g` monic and `s*a + t*b = g`.
fn poly1_ext_gcd(a: &Poly1<RBig>, b: &Poly1<RBig>) -> (Poly1<RBig>, Poly1<RBig>, Poly1<RBig>) {
    let mut old_r = a.clone();
    let mut r = b.clone();
    let mut old_s = Poly1::from_scalar(RBig::ONE);
    let mut s = Poly1::zero();
    let mut old_t = Poly1::zero();
    let mut t = Poly1::from_scalar(RBig::ONE);

    for _ in 0..MAX_D5_STEPS {
        if r.is_zero() {
            break;
        }
        let Some((q, rem)) = old_r.div_rem(&r) else {
            break;
        };
        let next_s = old_s.sub_ref(&q.mul_ref(&s));
        let next_t = old_t.sub_ref(&q.mul_ref(&t));
        old_r = r;
        r = rem;
        old_s = s;
        s = next_s;
        old_t = t;
        t = next_t;
    }

    if let Some(lc) = old_r.leading_coeff() {
        if !lc.is_zero() {
            let inv = RBig::ONE.div_ref(lc);
            return (old_r.scale(&inv), old_s.scale(&inv), old_t.scale(&inv));
        }
    }
    (old_r, old_s, old_t)
}

#[inline]
fn poly1_mod(a: &Poly1<RBig>, modulus: &Poly1<RBig>) -> Poly1<RBig> {
    a.div_rem(modulus)
        .map(|(_, r)| r)
        .unwrap_or_else(Poly1::zero)
}

#[inline]
fn poly1_mul_mod(a: &Poly1<RBig>, b: &Poly1<RBig>, modulus: &Poly1<RBig>) -> Poly1<RBig> {
    poly1_mod(&a.mul_ref(b), modulus)
}

/// Convert `Poly2<RBig>` in `(u, y)` into `Vec<Poly1<RBig>>` representing coefficients of `y^k` mod `f(u)`.
fn to_mod_y(p: &Poly2<RBig>, f: &Poly1<RBig>) -> Vec<Poly1<RBig>> {
    let Some(dy) = p.degree_y() else {
        return Vec::new();
    };
    let mut buckets: Vec<Vec<(usize, RBig)>> = vec![Vec::new(); dy + 1];
    for (eu, ey, c) in p.terms() {
        buckets[*ey].push((*eu, c.clone()));
    }
    let mut coeffs: Vec<Poly1<RBig>> = buckets
        .into_iter()
        .map(|terms| poly1_mod(&Poly1::from_terms(&terms, &RBig::ZERO), f))
        .collect();
    trim_mod_y(&mut coeffs);
    coeffs
}

fn trim_mod_y(coeffs: &mut Vec<Poly1<RBig>>) {
    while coeffs.last().is_some_and(Poly1::is_zero) {
        coeffs.pop();
    }
}

fn reduce_mod_y(coeffs: &[Poly1<RBig>], f: &Poly1<RBig>) -> Vec<Poly1<RBig>> {
    let mut out: Vec<Poly1<RBig>> = coeffs.iter().map(|c| poly1_mod(c, f)).collect();
    trim_mod_y(&mut out);
    out
}

/// Solve `gcd_y(a, b)` over `Q[u]/(f_init)` using D5 dynamic factor splitting.
/// Returns `Ok(Some(components))` if every component separates cleanly (`deg_y == 1`),
/// or `Ok(None)` if the chosen shear fails to separate a component.
fn rur_d5_factor(
    f_init: Poly1<RBig>,
    ps: &Poly2<RBig>,
    qs: &Poly2<RBig>,
    lambda: i64,
) -> Result<Option<Vec<RurComponent>>, RootsError> {
    let lam_r = RBig::from(lambda);
    let u_poly = Poly1::from_dense(vec![RBig::ZERO, RBig::ONE]);
    let a0 = to_mod_y(ps, &f_init);
    let b0 = to_mod_y(qs, &f_init);
    let mut stack = vec![(f_init, a0, b0)];

    let mut out = Vec::new();
    let mut steps = 0usize;

    while let Some((f_mod, mut a_y, mut b_y)) = stack.pop() {
        steps += 1;
        if steps > MAX_D5_STEPS {
            return Err(RootsError::ConvergenceFailed(
                "RUR D5 splitting exceeded maximum steps".into(),
            ));
        }
        if f_mod.degree().unwrap_or(0) == 0 {
            continue;
        }
        trim_mod_y(&mut a_y);
        trim_mod_y(&mut b_y);

        if a_y.len() < b_y.len() {
            std::mem::swap(&mut a_y, &mut b_y);
        }

        if b_y.is_empty() {
            // Expect linear gcd: a_y = A(u) y + B(u)
            if a_y.len() != 2 {
                return Ok(None);
            }
            let lead = &a_y[1];
            let (g, s, _) = poly1_ext_gcd(lead, &f_mod);
            let gd = g.degree().unwrap_or(0);
            let fd = f_mod.degree().unwrap_or(0);
            if gd >= 1 && gd < fd {
                let Some((q_mod, _)) = f_mod.div_rem(&g) else {
                    return Ok(None);
                };
                let g_m = g.monic();
                let q_m = q_mod.monic();
                stack.push((g_m.clone(), reduce_mod_y(&a_y, &g_m), Vec::new()));
                stack.push((q_m.clone(), reduce_mod_y(&a_y, &q_m), Vec::new()));
                continue;
            }
            if gd == fd {
                return Ok(None);
            }
            // Invert A(u) mod f_mod: s * lead ≡ g (nonzero constant)
            let g_const = g.coeff(0, &RBig::ZERO);
            if g_const.is_zero() {
                return Ok(None);
            }
            let inv_a = s.scale(&RBig::ONE.div_ref(&g_const));
            let y_poly = poly1_mul_mod(&a_y[0].neg_val(), &inv_a, &f_mod);
            let x_poly = poly1_mod(&u_poly.add_ref(&y_poly.scale(&lam_r)), &f_mod);
            out.push(RurComponent {
                separating_poly: f_mod.monic(),
                x_poly,
                y_poly,
                shear: lambda,
            });
            continue;
        }

        let Some(lc_b) = b_y.last() else {
            continue;
        };
        let (g, s, _) = poly1_ext_gcd(lc_b, &f_mod);
        let gd = g.degree().unwrap_or(0);
        let fd = f_mod.degree().unwrap_or(0);
        if gd >= 1 && gd < fd {
            // D5 dynamic split on non-unit leading coefficient
            let Some((q_mod, _)) = f_mod.div_rem(&g) else {
                return Ok(None);
            };
            let g_m = g.monic();
            let q_m = q_mod.monic();
            stack.push((
                g_m.clone(),
                reduce_mod_y(&a_y, &g_m),
                reduce_mod_y(&b_y, &g_m),
            ));
            stack.push((
                q_m.clone(),
                reduce_mod_y(&a_y, &q_m),
                reduce_mod_y(&b_y, &q_m),
            ));
            continue;
        }
        if gd == fd {
            // Leading coefficient vanishes identically modulo f_mod
            b_y.pop();
            stack.push((f_mod, a_y, b_y));
            continue;
        }

        let g_const = g.coeff(0, &RBig::ZERO);
        if g_const.is_zero() {
            return Ok(None);
        }
        let inv_lc_b = s.scale(&RBig::ONE.div_ref(&g_const));

        // Perform polynomial division step in y: a_y <- a_y mod b_y over Q[u]/(f_mod)
        let db = b_y.len() - 1;
        let mut rem = a_y;
        while rem.len() >= b_y.len() {
            let dr = rem.len() - 1;
            let shift = dr - db;
            let factor = poly1_mul_mod(&rem[dr], &inv_lc_b, &f_mod);
            if !factor.is_zero() {
                for j in 0..=db {
                    let sub = poly1_mul_mod(&factor, &b_y[j], &f_mod);
                    rem[shift + j] = poly1_mod(&rem[shift + j].sub_ref(&sub), &f_mod);
                }
            }
            rem.pop();
            trim_mod_y(&mut rem);
        }
        stack.push((f_mod, b_y, rem));
    }

    Ok(Some(out))
}

/// Compute an exact Rational Univariate Representation (RUR) for `P(x, y) = Q(x, y) = 0`.
///
/// Returns `Ok(Some(components))` for a separating shear in `SHEAR_LAMBDAS`, or `Ok(None)`
/// if none of the candidate shears cleanly separates all components (caller may fall back
/// to resultant back-substitution).
pub fn compute_rur_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
) -> Result<Option<Vec<RurComponent>>, RootsError> {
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
    if p.degree_y().unwrap_or(0) == 0 || q.degree_y().unwrap_or(0) == 0 {
        return Ok(None);
    }

    for &lambda in SHEAR_LAMBDAS {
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
        if res_u.degree().unwrap_or(0) == 0 {
            return Ok(Some(Vec::new()));
        }
        // Only try square-free splitting when gcd_poly1_rbig is well-formed
        let _ = gcd_poly1_rbig(&res_u, &res_u.deriv())?;
        let sqf_factors = square_free_poly1_rbig(&res_u)?;
        let mut all_comps = Vec::new();
        let mut ok = true;
        for (fac, _) in sqf_factors {
            match rur_d5_factor(fac, &ps, &qs, lambda)? {
                Some(mut comps) => all_comps.append(&mut comps),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok && !all_comps.is_empty() {
            return Ok(Some(all_comps));
        }
    }

    Ok(None)
}

fn eval_poly1_mpf(poly: &Poly1<RBig>, x: &MpFloat, prec: usize) -> MpFloat {
    let Some((last, rest)) = poly.coeffs().split_last() else {
        return MpFloat::zero(prec);
    };
    let mut acc = MpFloat::from_rbig(last, prec);
    for c in rest.iter().rev() {
        acc = acc.mul_ref(x).add_ref(&MpFloat::from_rbig(c, prec));
    }
    acc
}

/// Solve `P(x, y) = Q(x, y) = 0` via exact Rational Univariate Representation (RUR).
///
/// Returns `Ok(Some(points))` on success, or `Ok(None)` if no candidate shear separated
/// all fibers cleanly.
pub fn solve_bivariate_rur_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    precision: usize,
    working_digits: usize,
) -> Result<Option<Vec<RealPoint>>, RootsError> {
    let Some(components) = compute_rur_rbig(p, q)? else {
        return Ok(None);
    };
    let prec = precision.max(1);
    let work = working_digits.max(2 * prec + 20).max(40);
    let p_m = p.to_mpf(work);
    let q_m = q.to_mpf(work);
    let px_m = p_m.partial_x();
    let py_m = p_m.partial_y();
    let qx_m = q_m.partial_x();
    let qy_m = q_m.partial_y();
    let sys = SystemWithJac {
        p: &p_m,
        q: &q_m,
        px: &px_m,
        py: &py_m,
        qx: &qx_m,
        qy: &qy_m,
    };
    let tol_match = MpFloat::parse_decimal(&format!("1e-{}", prec.max(6)), work)?;

    let mut points = Vec::new();
    for comp in components {
        let roots = isolate_real_roots_rbig(&comp.separating_poly, work)?;
        for r in roots {
            match r {
                RealRoot::Exact { value: ru, .. } => {
                    let rx = comp.x_poly.eval(&ru);
                    let ry = comp.y_poly.eval(&ru);
                    if p.eval(&rx, &ry).is_zero() && q.eval(&rx, &ry).is_zero() {
                        points.push(RealPoint::Exact { x: rx, y: ry });
                    }
                }
                RealRoot::Interval { .. } => {
                    let um = r.to_mpf(work);
                    let x0 = eval_poly1_mpf(&comp.x_poly, &um, work);
                    let y0 = eval_poly1_mpf(&comp.y_poly, &um, work);
                    let (xm, ym) = polish_2d_newton_pub(&sys, x0, y0, work);
                    if p_m.eval(&xm, &ym).abs() <= tol_match
                        && q_m.eval(&xm, &ym).abs() <= tol_match
                    {
                        if let Some((rx, ry)) = try_exact_point_pub(p, q, &xm, &ym) {
                            points.push(RealPoint::Exact { x: rx, y: ry });
                        } else {
                            points.push(RealPoint::Numeric { x: xm, y: ym });
                        }
                    }
                }
            }
        }
    }

    Ok(Some(points))
}
