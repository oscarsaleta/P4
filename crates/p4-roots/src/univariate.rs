//! Exact univariate real root isolation over $\mathbb{Q}$ using Sturm sequences
//! and safeguarded Newton–bisection refinement to `MpFloat` / `f64`.

use dashu_int::ops::UnsignedAbs;
use dashu_int::IBig;
use dashu_ratio::RBig;
use p4_poly::gcd::square_free_poly1_rbig;
use p4_poly::{MpFloat, Poly1, RealScalar};

use crate::RootsError;

const MAX_STURM_STEPS: usize = 512;
const MAX_BISECT_ITERS: usize = 10_000;
const MAX_REFINE_ITERS: usize = 512;
const MAX_CF_DENOM: u64 = 1_000_000;

/// Isolated real root of a univariate polynomial over $\mathbb{Q}$.
#[derive(Clone, Debug, PartialEq)]
pub enum RealRoot {
    /// Exact rational root.
    Exact { value: RBig, multiplicity: usize },
    /// Irrational real root bracketed by disjoint rational bounds `[lo, hi]`.
    Interval {
        lo: RBig,
        hi: RBig,
        approx: MpFloat,
        multiplicity: usize,
    },
}

impl RealRoot {
    pub fn multiplicity(&self) -> usize {
        match self {
            Self::Exact { multiplicity, .. } | Self::Interval { multiplicity, .. } => *multiplicity,
        }
    }

    pub fn is_exact(&self) -> bool {
        matches!(self, Self::Exact { .. })
    }

    pub fn to_mpf(&self, prec_digits: usize) -> MpFloat {
        match self {
            Self::Exact { value, .. } => MpFloat::from_rbig(value, prec_digits),
            Self::Interval { approx, .. } => {
                if approx.prec_digits() >= prec_digits {
                    approx.clone()
                } else {
                    MpFloat::parse_decimal(&approx.to_scientific_string(), prec_digits)
                        .unwrap_or_else(|_| approx.clone())
                }
            }
        }
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            Self::Exact { value, .. } => MpFloat::from_rbig(value, 20).to_f64_lossy(),
            Self::Interval { approx, .. } => approx.to_f64_lossy(),
        }
    }
}

/// Cauchy upper bound on the magnitude of all roots of a nonzero polynomial:
/// `B = 1 + max_{i < d} |a_i / a_d|`.
pub fn cauchy_bound_rbig(f: &Poly1<RBig>) -> RBig {
    let Some(lc) = f.leading_coeff() else {
        return RBig::ONE;
    };
    if lc.is_zero() || f.degree().unwrap_or(0) == 0 {
        return RBig::ONE;
    }
    let abs_lc = lc.abs();
    let mut max_ratio = RBig::ZERO;
    for c in f.coeffs().iter().take(f.coeffs().len() - 1) {
        let ratio = c.abs().div_ref(&abs_lc);
        if ratio > max_ratio {
            max_ratio = ratio;
        }
    }
    RBig::ONE.add_ref(&max_ratio)
}

/// Build the Sturm sequence of a square-free univariate polynomial over $\mathbb{Q}$.
pub fn sturm_chain(f: &Poly1<RBig>) -> Result<Vec<Poly1<RBig>>, RootsError> {
    if f.is_zero() {
        return Ok(Vec::new());
    }
    let mut chain = vec![f.monic()];
    if f.degree().unwrap_or(0) >= 1 {
        chain.push(chain[0].deriv().monic());
    }
    for _ in 0..MAX_STURM_STEPS {
        let n = chain.len();
        if chain[n - 1].degree().unwrap_or(0) == 0 {
            return Ok(chain);
        }
        let Some((_, rem)) = chain[n - 2].div_rem(&chain[n - 1]) else {
            return Err(RootsError::InvalidInput(
                "zero divisor in Sturm chain".into(),
            ));
        };
        if rem.is_zero() {
            return Ok(chain);
        }
        chain.push(rem.neg_val());
    }
    Err(RootsError::ConvergenceFailed(
        "Sturm chain exceeded maximum steps".into(),
    ))
}

fn sign_variations(vals: &[RBig]) -> usize {
    let mut variations = 0usize;
    let mut last_sign: i8 = 0;
    for v in vals {
        let s = if v.is_zero() {
            0
        } else if v > &RBig::ZERO {
            1
        } else {
            -1
        };
        if s == 0 {
            continue;
        }
        if last_sign != 0 && s != last_sign {
            variations += 1;
        }
        last_sign = s;
    }
    variations
}

fn eval_sturm_variations(chain: &[Poly1<RBig>], x: &RBig) -> usize {
    let vals: Vec<RBig> = chain.iter().map(|p| p.eval(x)).collect();
    sign_variations(&vals)
}

/// Attempt to reconstruct a simple exact rational `p/q` (`q <= MAX_CF_DENOM`) from `x`
/// using continued fractions, returning `Some(r)` only if `f(r) == 0` identically.
pub fn try_exact_rational_root(f: &Poly1<RBig>, x: &MpFloat) -> Option<RBig> {
    if x.is_zero() && f.eval(&RBig::ZERO).is_zero() {
        return Some(RBig::ZERO);
    }
    if !x.is_finite() {
        return None;
    }
    let work = x.prec_digits().max(24);
    let mut val = x.clone();
    let mut p_prev = IBig::ZERO;
    let mut p_cur = IBig::ONE;
    let mut q_prev = IBig::ONE;
    let mut q_cur = IBig::ZERO;

    for _ in 0..32 {
        let f_approx = val.to_f64_lossy();
        if !f_approx.is_finite() {
            break;
        }
        // Floor toward -inf via integer truncation check
        let a_str = format!("{}", val.as_dbig().trunc());
        let a = match a_str.parse::<IBig>() {
            Ok(v) => v,
            Err(_) => break,
        };
        let p_next = &a * &p_cur + &p_prev;
        let q_next = &a * &q_cur + &q_prev;
        let q_abs = q_next.clone().unsigned_abs();
        if q_abs > MAX_CF_DENOM.into() {
            break;
        }
        if !q_next.is_zero() {
            let cand = if q_next > IBig::ZERO {
                RBig::from_parts(p_next.clone(), q_abs)
            } else {
                RBig::from_parts(-p_next.clone(), q_abs)
            };
            if f.eval(&cand).is_zero() {
                return Some(cand);
            }
        }
        let a_mpf = MpFloat::parse_decimal(&a.to_string(), work).ok()?;
        let frac = val.sub_ref(&a_mpf);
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

/// Refine a single simple root of `f` strictly inside `(lo, hi)` (where `f(lo)` and `f(hi)`
/// have opposite signs) to `prec_digits` decimal digits via safeguarded Newton–bisection.
pub fn refine_bracket_mpf(
    f: &Poly1<RBig>,
    lo: &RBig,
    hi: &RBig,
    prec_digits: usize,
) -> Result<MpFloat, RootsError> {
    let work = prec_digits.saturating_add(16);
    let mut a = MpFloat::from_rbig(lo, work);
    let mut b = MpFloat::from_rbig(hi, work);
    let f_mpf = Poly1::from_dense(
        f.coeffs()
            .iter()
            .map(|c| MpFloat::from_rbig(c, work))
            .collect(),
    );
    let df_mpf = f_mpf.deriv();
    let fa = f_mpf.eval(&a);
    let mut neg_at_a = fa < MpFloat::zero(work);
    if fa.is_zero() {
        return Ok(a);
    }
    let fb = f_mpf.eval(&b);
    if fb.is_zero() {
        return Ok(b);
    }
    if (fb < MpFloat::zero(work)) == neg_at_a {
        // Flip assumption if sign matches? Should not happen on valid Sturm bracket.
        neg_at_a = fa < MpFloat::zero(work);
    }

    let mut x = a.add_ref(&b).half();
    let tol_rel = MpFloat::parse_decimal(&format!("1e-{}", prec_digits.saturating_add(4)), work)?;
    let tol_abs = MpFloat::parse_decimal(&format!("1e-{}", work.saturating_sub(2)), work)?;

    for _ in 0..MAX_REFINE_ITERS {
        let fx = f_mpf.eval(&x);
        if fx.is_zero() {
            break;
        }
        let is_neg = fx < MpFloat::zero(work);
        if is_neg == neg_at_a {
            a = x.clone();
        } else {
            b = x.clone();
        }
        let width = b.sub_ref(&a).abs();
        let scale = a
            .abs()
            .add_ref(&b.abs())
            .add_ref(&MpFloat::from_i64(1, work));
        if width <= tol_rel.mul_ref(&scale) || width <= tol_abs {
            break;
        }
        // Try Newton step; accept only if strictly inside (a, b)
        let dfx = df_mpf.eval(&x);
        let newton = if !dfx.is_zero() && dfx.is_finite() {
            let cand = x.sub_ref(&fx.div_ref(&dfx));
            if cand > a && cand < b {
                Some(cand)
            } else {
                None
            }
        } else {
            None
        };
        x = newton.unwrap_or_else(|| a.add_ref(&b).half());
    }

    Ok(
        MpFloat::parse_decimal(&x.to_scientific_string_prec(prec_digits + 2), prec_digits)
            .unwrap_or(x),
    )
}

fn isolate_square_free(
    f: &Poly1<RBig>,
    multiplicity: usize,
    prec_digits: usize,
) -> Result<Vec<RealRoot>, RootsError> {
    let deg = f.degree().unwrap_or(0);
    if deg == 0 {
        return Ok(Vec::new());
    }
    if deg == 1 {
        let c0 = f.coeff(0, &RBig::ZERO);
        let c1 = f.coeff(1, &RBig::ZERO);
        let root = c0.neg_val().div_ref(&c1);
        return Ok(vec![RealRoot::Exact {
            value: root,
            multiplicity,
        }]);
    }

    let mut roots = Vec::new();
    let mut work_f = f.monic();

    // Peel off x = 0 exactly if present
    if work_f.coeff(0, &RBig::ZERO).is_zero() {
        roots.push(RealRoot::Exact {
            value: RBig::ZERO,
            multiplicity,
        });
        let x_poly = Poly1::from_dense(vec![RBig::ZERO, RBig::ONE]);
        if let Some((q, _)) = work_f.div_rem(&x_poly) {
            work_f = q;
        }
    }
    if work_f.degree().unwrap_or(0) == 0 {
        return Ok(roots);
    }
    if work_f.degree() == Some(1) {
        let c0 = work_f.coeff(0, &RBig::ZERO);
        let c1 = work_f.coeff(1, &RBig::ZERO);
        roots.push(RealRoot::Exact {
            value: c0.neg_val().div_ref(&c1),
            multiplicity,
        });
        return Ok(roots);
    }

    let chain = sturm_chain(&work_f)?;
    let bound = cauchy_bound_rbig(&work_f);
    // Slightly widen bound so no root lies on the outer endpoints
    let outer_hi = bound.add_ref(&RBig::ONE);
    let outer_lo = outer_hi.neg_val();
    let v_lo = eval_sturm_variations(&chain, &outer_lo);
    let v_hi = eval_sturm_variations(&chain, &outer_hi);
    let total = v_lo.saturating_sub(v_hi);
    if total == 0 {
        return Ok(roots);
    }

    let mut stack: Vec<(RBig, RBig, usize, usize)> = vec![(outer_lo, outer_hi, v_lo, v_hi)];
    let mut iters = 0usize;
    while let Some((lo, hi, vlo, vhi)) = stack.pop() {
        iters += 1;
        if iters > MAX_BISECT_ITERS {
            return Err(RootsError::ConvergenceFailed(
                "Sturm bisection exceeded maximum iterations".into(),
            ));
        }
        let count = vlo.saturating_sub(vhi);
        if count == 0 {
            continue;
        }
        if count == 1 {
            let approx = refine_bracket_mpf(&work_f, &lo, &hi, prec_digits)?;
            if let Some(exact) = try_exact_rational_root(&work_f, &approx) {
                roots.push(RealRoot::Exact {
                    value: exact,
                    multiplicity,
                });
            } else {
                roots.push(RealRoot::Interval {
                    lo,
                    hi,
                    approx,
                    multiplicity,
                });
            }
            continue;
        }
        let mid = lo.add_ref(&hi).half();
        if work_f.eval(&mid).is_zero() {
            roots.push(RealRoot::Exact {
                value: mid.clone(),
                multiplicity,
            });
            // Split around exact root by tiny offset using Sturm counts
            let eps = hi.sub_ref(&lo).div_i64(1024);
            let left_hi = mid.sub_ref(&eps);
            let right_lo = mid.add_ref(&eps);
            if left_hi > lo {
                let vlh = eval_sturm_variations(&chain, &left_hi);
                if vlo > vlh {
                    stack.push((lo.clone(), left_hi.clone(), vlo, vlh));
                }
            }
            if right_lo < hi {
                let vrl = eval_sturm_variations(&chain, &right_lo);
                if vrl > vhi {
                    stack.push((right_lo.clone(), hi.clone(), vrl, vhi));
                }
            }
            // Note: also check the tiny neighborhood (left_hi, right_lo) excluding `mid`
            if left_hi > lo && right_lo < hi {
                // If another root existed within eps of mid, keep bisecting via smaller eps
                let vlh = eval_sturm_variations(&chain, &left_hi);
                let vrl = eval_sturm_variations(&chain, &right_lo);
                let missed = vlh.saturating_sub(vrl);
                if missed > 1 {
                    let mut cur_eps = eps;
                    let mut ok = false;
                    for _ in 0..128 {
                        cur_eps = cur_eps.half();
                        let l = mid.sub_ref(&cur_eps);
                        let r = mid.add_ref(&cur_eps);
                        let vl = eval_sturm_variations(&chain, &l);
                        let vr = eval_sturm_variations(&chain, &r);
                        if vl.saturating_sub(vr) <= 1 {
                            if vlh > vl {
                                stack.push((left_hi.clone(), l, vlh, vl));
                            }
                            if vr > vrl {
                                stack.push((r, right_lo.clone(), vr, vrl));
                            }
                            ok = true;
                            break;
                        }
                    }
                    if !ok {
                        return Err(RootsError::ConvergenceFailed(
                            "failed to isolate root adjacent to exact midpoint".into(),
                        ));
                    }
                }
            }
        } else {
            let vmid = eval_sturm_variations(&chain, &mid);
            if vlo > vmid {
                stack.push((lo, mid.clone(), vlo, vmid));
            }
            if vmid > vhi {
                stack.push((mid, hi, vmid, vhi));
            }
        }
    }
    Ok(roots)
}

/// Isolate all distinct real roots (with exact multiplicities) of a univariate
/// polynomial over $\mathbb{Q}$, sorted in ascending order.
pub fn isolate_real_roots_rbig(
    f: &Poly1<RBig>,
    prec_digits: usize,
) -> Result<Vec<RealRoot>, RootsError> {
    if prec_digits == 0 {
        return Err(RootsError::InvalidInput("prec_digits must be >= 1".into()));
    }
    if f.is_zero() {
        return Err(RootsError::InfinitelyManySolutions(
            "zero univariate polynomial".into(),
        ));
    }
    if f.degree().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    let work_prec = prec_digits.max(16);
    let sqf = square_free_poly1_rbig(f)?;
    let mut roots = Vec::new();
    for (factor, mult) in sqf {
        let mut factor_roots = isolate_square_free(&factor, mult, work_prec)?;
        roots.append(&mut factor_roots);
    }
    roots.sort_by(|a, b| {
        let ma = a.to_mpf(work_prec);
        let mb = b.to_mpf(work_prec);
        ma.partial_cmp(&mb).unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(roots)
}
