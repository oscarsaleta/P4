//! Poincaré and Poincaré–Lyapunov `(p, q)` compactification chart substitutions.
//!
//! Ported from `src-mpl/infinity.mpl` (`vec_field_diff_chart`, `pl_chart`) and
//! `src-mpl/writelog.mpl` (`write_gcf`, `write_curve`, `write_isoclines`).

use crate::{Poly2, Poly3, PolyError, RealScalar};

/// A 2D polynomial vector field `(P, Q)` in chart coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Vf2<T> {
    pub p: Poly2<T>,
    pub q: Poly2<T>,
}

/// Poincaré compactification charts (`p = q = 1`).
#[derive(Clone, Debug, PartialEq)]
pub struct PoincareCharts<T> {
    pub degree: usize,
    pub u1: Vf2<T>,
    pub v1: Vf2<T>,
    pub u2: Vf2<T>,
    pub v2: Vf2<T>,
    /// `true` if infinity is a line of singularities (all charts already divided by `z2`).
    pub sing_inf: bool,
    /// Antipodal sign factor `(-1)^(d-1)` (`1` if `d-1` even, `-1` if `d-1` odd).
    pub dir_vec_field: i8,
}

/// Poincaré–Lyapunov `(p, q)` compactification charts.
#[derive(Clone, Debug, PartialEq)]
pub struct PlCharts<T> {
    pub p_weight: usize,
    pub q_weight: usize,
    pub quasi_degree: isize,
    pub u1: Vf2<T>,
    pub v1: Vf2<T>,
    pub u2: Vf2<T>,
    pub v2: Vf2<T>,
    /// Cylinder chart `(r', theta')` in `(r, cos θ, sin θ)`.
    pub cylinder: (Poly3<T>, Poly3<T>),
    /// `true` if infinity is a line of singularities (all charts already divided by `z2` / `r`).
    pub sing_inf: bool,
}

/// A scalar polynomial (GCF, curve, isocline) expressed across all compactification charts.
/// Matches `write_gcf`/`write_curve`/`write_isoclines` in `src-mpl/writelog.mpl`.
#[derive(Clone, Debug, PartialEq)]
pub struct PolyBundle<T> {
    pub degree: usize,
    pub r2: Poly2<T>,
    pub u1: Poly2<T>,
    pub u2: Poly2<T>,
    pub v1: Poly2<T>,
    pub v2: Poly2<T>,
    /// Present when `p_weight != 1 || q_weight != 1`.
    pub cylinder: Option<Poly3<T>>,
}

/// Compute `z2^d * f(sx / z2^wp, sy / z2^wq)` where `sx` or `sy` is `z1` or `±1`.
fn subst_chart_scalar<T: RealScalar>(
    f: &Poly2<T>,
    d: isize,
    wp: usize,
    wq: usize,
    x_is_z1: bool,
    sign: i64,
    proto: &T,
) -> Poly2<T> {
    let mut terms = Vec::with_capacity(f.terms().len());
    for (i, j, c) in f.terms() {
        let ez = d - (i * wp + j * wq) as isize;
        debug_assert!(ez >= 0, "negative z2 exponent {ez}");
        let (ez1, sgn) = if x_is_z1 {
            (*i, if sign < 0 && j % 2 == 1 { -1 } else { 1 })
        } else {
            (*j, if sign < 0 && i % 2 == 1 { -1 } else { 1 })
        };
        let coeff = if sgn < 0 { c.neg_val() } else { c.clone() };
        terms.push((ez1, ez.max(0) as usize, coeff));
    }
    let _ = proto;
    Poly2::from_terms(terms)
}

fn div_by_z2<T: RealScalar>(f: &Poly2<T>) -> Poly2<T> {
    Poly2::from_terms(
        f.terms()
            .iter()
            .filter_map(|(z1, z2, c)| {
                if *z2 == 0 {
                    None
                } else {
                    Some((*z1, z2 - 1, c.clone()))
                }
            })
            .collect(),
    )
}

fn div_poly3_by_r<T: RealScalar>(f: &Poly3<T>) -> Poly3<T> {
    Poly3::from_terms(
        f.terms()
            .iter()
            .filter_map(|(er, eco, esi, c)| {
                if *er == 0 {
                    None
                } else {
                    Some((er - 1, *eco, *esi, c.clone()))
                }
            })
            .collect(),
    )
}

/// Compute Poincaré compactification charts `U1, V1, U2, V2` for `(P, Q)`.
///
/// Mirrors `vec_field_diff_chart` in `src-mpl/infinity.mpl`, including the
/// `sing_inf` desingularization (dividing by `z2`) and `(-1)^(d-1)` antipodal sign.
pub fn poincare_charts<T: RealScalar>(p: &Poly2<T>, q: &Poly2<T>, proto: &T) -> PoincareCharts<T> {
    let d = p.degree().unwrap_or(0).max(q.degree().unwrap_or(0));
    let di = d as isize;
    let z1 = Poly2::var_x(proto);
    let z2 = Poly2::var_y(proto);

    // U1: x = 1/z2, y = z1/z2
    let pu1 = subst_chart_scalar(p, di, 1, 1, false, 1, proto);
    let qu1 = subst_chart_scalar(q, di, 1, 1, false, 1, proto);
    let mut u1 = Vf2 {
        p: qu1.sub_ref(&z1.mul_ref(&pu1)),
        q: z2.mul_ref(&pu1).neg_val(),
    };

    // V1: x = -1/z2, y = z1/z2
    let pv1 = subst_chart_scalar(p, di, 1, 1, false, -1, proto);
    let qv1 = subst_chart_scalar(q, di, 1, 1, false, -1, proto);
    let mut v1 = Vf2 {
        p: qv1.add_ref(&z1.mul_ref(&pv1)),
        q: z2.mul_ref(&pv1),
    };

    // U2: x = z1/z2, y = 1/z2
    let pu2 = subst_chart_scalar(p, di, 1, 1, true, 1, proto);
    let qu2 = subst_chart_scalar(q, di, 1, 1, true, 1, proto);
    let mut u2 = Vf2 {
        p: pu2.sub_ref(&z1.mul_ref(&qu2)),
        q: z2.mul_ref(&qu2).neg_val(),
    };

    // V2: x = z1/z2, y = -1/z2
    let pv2 = subst_chart_scalar(p, di, 1, 1, true, -1, proto);
    let qv2 = subst_chart_scalar(q, di, 1, 1, true, -1, proto);
    let mut v2 = Vf2 {
        p: pv2.add_ref(&z1.mul_ref(&qv2)),
        q: z2.mul_ref(&qv2),
    };

    // Check if z2 = 0 makes U1 vanish identically (line of singularities at infinity)
    let zero = proto.zero_like();
    let u1_p_at_0 = u1.p.eval_at_y(&zero);
    let u1_q_at_0 = u1.q.eval_at_y(&zero);
    let sing_inf = u1_p_at_0.is_zero() && u1_q_at_0.is_zero() && d > 0;
    if sing_inf {
        u1 = Vf2 {
            p: div_by_z2(&u1.p),
            q: div_by_z2(&u1.q),
        };
        v1 = Vf2 {
            p: div_by_z2(&v1.p),
            q: div_by_z2(&v1.q),
        };
        u2 = Vf2 {
            p: div_by_z2(&u2.p),
            q: div_by_z2(&u2.q),
        };
        v2 = Vf2 {
            p: div_by_z2(&v2.p),
            q: div_by_z2(&v2.q),
        };
    }

    let dir_vec_field = if d == 0 || (d - 1) % 2 == 0 { 1 } else { -1 };
    PoincareCharts {
        degree: d,
        u1,
        v1,
        u2,
        v2,
        sing_inf,
        dir_vec_field,
    }
}

/// Compute Poincaré–Lyapunov `(p_weight, q_weight)` compactification charts,
/// including the cylinder `(r, cos θ, sin θ)` form.
///
/// Mirrors `pl_chart` in `src-mpl/infinity.mpl`.
pub fn pl_charts<T: RealScalar>(
    p: &Poly2<T>,
    q: &Poly2<T>,
    p_weight: usize,
    q_weight: usize,
    proto: &T,
) -> Result<PlCharts<T>, PolyError> {
    if p_weight == 0 || q_weight == 0 {
        return Err(PolyError::InvalidWeights {
            p: p_weight,
            q: q_weight,
            reason: "weights must be positive integers".into(),
        });
    }
    let wp = p_weight as isize;
    let wq = q_weight as isize;
    let c_p = p.quasihom_degree(p_weight, q_weight).unwrap_or(0) as isize - wp;
    let c_q = q.quasihom_degree(p_weight, q_weight).unwrap_or(0) as isize - wq;
    let c = c_p.max(c_q);

    let p_rat = proto.usize_like(p_weight);
    let q_rat = proto.usize_like(q_weight);
    let q_over_p = q_rat.div_ref(&p_rat);
    let p_over_q = p_rat.div_ref(&q_rat);
    let inv_p = proto.one_like().div_ref(&p_rat);
    let inv_q = proto.one_like().div_ref(&q_rat);

    let z1 = Poly2::var_x(proto);
    let z2 = Poly2::var_y(proto);

    let build_u1v1 = |sign: i64| -> Vf2<T> {
        let p_sub_p = subst_chart_scalar(p, c + wp, p_weight, q_weight, false, sign, proto);
        let q_sub_q = subst_chart_scalar(q, c + wq, p_weight, q_weight, false, sign, proto);
        let d_q_over_p = if sign < 0 {
            q_over_p.neg_val()
        } else {
            q_over_p.clone()
        };
        let neg_d_over_p = if sign < 0 {
            inv_p.clone()
        } else {
            inv_p.neg_val()
        };
        Vf2 {
            p: q_sub_q.sub_ref(&z1.mul_ref(&p_sub_p).scale(&d_q_over_p)),
            q: z2.mul_ref(&p_sub_p).scale(&neg_d_over_p),
        }
    };

    let build_u2v2 = |sign: i64| -> Vf2<T> {
        let p_sub_p = subst_chart_scalar(p, c + wp, p_weight, q_weight, true, sign, proto);
        let q_sub_q = subst_chart_scalar(q, c + wq, p_weight, q_weight, true, sign, proto);
        let d_p_over_q = if sign < 0 {
            p_over_q.neg_val()
        } else {
            p_over_q.clone()
        };
        let neg_d_over_q = if sign < 0 {
            inv_q.clone()
        } else {
            inv_q.neg_val()
        };
        Vf2 {
            p: p_sub_p.sub_ref(&z1.mul_ref(&q_sub_q).scale(&d_p_over_q)),
            q: z2.mul_ref(&q_sub_q).scale(&neg_d_over_q),
        }
    };

    // Cylinder form (r, co, si)
    let mut r_terms = Vec::with_capacity(p.terms().len() + q.terms().len());
    let mut th_terms = Vec::with_capacity(p.terms().len() + q.terms().len());
    for (i, j, coeff) in p.terms() {
        let base_exp = c + wp - (i * p_weight + j * q_weight) as isize;
        r_terms.push(((base_exp + 1).max(0) as usize, i + 1, *j, coeff.neg_val()));
        th_terms.push((
            base_exp.max(0) as usize,
            *i,
            j + 1,
            coeff.mul_ref(&q_rat).neg_val(),
        ));
    }
    for (i, j, coeff) in q.terms() {
        let base_exp = c + wq - (i * p_weight + j * q_weight) as isize;
        r_terms.push(((base_exp + 1).max(0) as usize, *i, j + 1, coeff.neg_val()));
        th_terms.push((base_exp.max(0) as usize, i + 1, *j, coeff.mul_ref(&p_rat)));
    }

    let mut u1 = build_u1v1(1);
    let mut v1 = build_u1v1(-1);
    let mut u2 = build_u2v2(1);
    let mut v2 = build_u2v2(-1);
    let mut cylinder = (Poly3::from_terms(r_terms), Poly3::from_terms(th_terms));

    let zero = proto.zero_like();
    let sing_inf = (!p.is_zero() || !q.is_zero())
        && u1.p.eval_at_y(&zero).is_zero()
        && u1.q.eval_at_y(&zero).is_zero()
        && v1.p.eval_at_y(&zero).is_zero()
        && v1.q.eval_at_y(&zero).is_zero()
        && u2.p.eval_at_y(&zero).is_zero()
        && u2.q.eval_at_y(&zero).is_zero()
        && v2.p.eval_at_y(&zero).is_zero()
        && v2.q.eval_at_y(&zero).is_zero();
    if sing_inf {
        u1 = Vf2 {
            p: div_by_z2(&u1.p),
            q: div_by_z2(&u1.q),
        };
        v1 = Vf2 {
            p: div_by_z2(&v1.p),
            q: div_by_z2(&v1.q),
        };
        u2 = Vf2 {
            p: div_by_z2(&u2.p),
            q: div_by_z2(&u2.q),
        };
        v2 = Vf2 {
            p: div_by_z2(&v2.p),
            q: div_by_z2(&v2.q),
        };
        if cylinder.0.terms().iter().all(|(er, _, _, _)| *er > 0)
            && cylinder.1.terms().iter().all(|(er, _, _, _)| *er > 0)
        {
            cylinder = (div_poly3_by_r(&cylinder.0), div_poly3_by_r(&cylinder.1));
        }
    }

    Ok(PlCharts {
        p_weight,
        q_weight,
        quasi_degree: c,
        u1,
        v1,
        u2,
        v2,
        cylinder,
        sing_inf,
    })
}

/// Build a [`PolyBundle`] for a scalar curve/GCF/isocline `F(x, y)` across all charts.
pub fn poly_bundle<T: RealScalar>(
    f: &Poly2<T>,
    p_weight: usize,
    q_weight: usize,
    proto: &T,
) -> Result<PolyBundle<T>, PolyError> {
    if p_weight == 0 || q_weight == 0 {
        return Err(PolyError::InvalidWeights {
            p: p_weight,
            q: q_weight,
            reason: "weights must be positive integers".into(),
        });
    }
    let degree = f.degree().unwrap_or(0);
    if degree == 0 {
        return Ok(PolyBundle {
            degree: 0,
            r2: f.clone(),
            u1: Poly2::zero(),
            u2: Poly2::zero(),
            v1: Poly2::zero(),
            v2: Poly2::zero(),
            cylinder: None,
        });
    }
    let qd = f.quasihom_degree(p_weight, q_weight).unwrap_or(0) as isize;
    let u1 = subst_chart_scalar(f, qd, p_weight, q_weight, false, 1, proto);
    let u2 = subst_chart_scalar(f, qd, p_weight, q_weight, true, 1, proto);
    let v1 = subst_chart_scalar(f, qd, p_weight, q_weight, false, -1, proto);
    let v2 = subst_chart_scalar(f, qd, p_weight, q_weight, true, -1, proto);
    let cylinder = if p_weight != 1 || q_weight != 1 {
        let mut terms = Vec::with_capacity(f.terms().len());
        for (i, j, c) in f.terms() {
            let er = (qd - (i * p_weight + j * q_weight) as isize).max(0) as usize;
            terms.push((er, *i, *j, c.clone()));
        }
        Some(Poly3::from_terms(terms))
    } else {
        None
    };
    Ok(PolyBundle {
        degree,
        r2: f.clone(),
        u1,
        u2,
        v1,
        v2,
        cylinder,
    })
}
