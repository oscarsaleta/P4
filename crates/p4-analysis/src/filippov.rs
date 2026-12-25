//! Filippov switching-manifold boundary point analysis:
//! pseudo-equilibria (`f_S = 0` inside sliding/escaping regions) and
//! fold / tangency points (`L_{f±} h_k = 0`).

use dashu_ratio::RBig;
use p4_poly::{MpFloat, Poly2, Vf2};
use p4_roots::{solve_bivariate_mpf, solve_bivariate_rbig, RootsError};

use crate::types::{Stability, StudyConfig};

/// Classification of a distinguished point on a Filippov switching manifold `h_k = 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilippovPointKind {
    /// Point where the Filippov sliding/escaping vector field vanishes (`L^+ f^- - L^- f^+ = 0`).
    PseudoEquilibrium { sliding: bool, stability: Stability },
    /// Point where at least one adjacent vector field is tangent to `h_k = 0`.
    /// `side = +1` for `f^+`, `-1` for `f^-`, `0` for a two-fold (`L^+ = L^- = 0`).
    Fold {
        side: i8,
        visible: bool,
        two_fold: bool,
    },
}

/// A located pseudo-equilibrium or fold/tangency point on a separating curve.
#[derive(Clone, Debug, PartialEq)]
pub struct FilippovBoundaryPoint {
    pub x0: f64,
    pub y0: f64,
    pub curve_index: usize,
    pub kind: FilippovPointKind,
    pub label: String,
}

fn poly2_f64_to_mpf(poly: &Poly2<f64>, work: usize) -> Option<Poly2<MpFloat>> {
    let mut terms = Vec::with_capacity(poly.terms().len());
    for &(ex, ey, c) in poly.terms() {
        terms.push((ex, ey, MpFloat::from_f64(c, work).ok()?));
    }
    Some(Poly2::from_terms(terms))
}

fn solve_pair_safe(
    a_r: Option<&Poly2<RBig>>,
    b_r: Option<&Poly2<RBig>>,
    a_f: &Poly2<f64>,
    b_f: &Poly2<f64>,
    config: &StudyConfig,
) -> Vec<(f64, f64)> {
    let work = config.working_digits();
    let pts = match (a_r, b_r) {
        (Some(ar), Some(br)) => {
            if ar.degree().unwrap_or(0) == 0 || br.degree().unwrap_or(0) == 0 {
                return Vec::new();
            }
            match solve_bivariate_rbig(ar, br, config.precision, work) {
                Ok(v) => v,
                Err(RootsError::InfinitelyManySolutions(_)) | Err(_) => return Vec::new(),
            }
        }
        _ => {
            if a_f.degree().unwrap_or(0) == 0 || b_f.degree().unwrap_or(0) == 0 {
                return Vec::new();
            }
            let (Some(am), Some(bm)) = (poly2_f64_to_mpf(a_f, work), poly2_f64_to_mpf(b_f, work))
            else {
                return Vec::new();
            };
            match solve_bivariate_mpf(&am, &bm, config.precision, work) {
                Ok(v) => v,
                Err(RootsError::InfinitelyManySolutions(_)) | Err(_) => return Vec::new(),
            }
        }
    };
    pts.into_iter()
        .map(|p| p.to_f64())
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect()
}

fn matches_shared_signs(
    curves: &[Poly2<f64>],
    curve_index: usize,
    signs_pos: &[i8],
    x: f64,
    y: f64,
    tol: f64,
) -> bool {
    for (j, c) in curves.iter().enumerate() {
        if j == curve_index {
            continue;
        }
        let v = c.eval(&x, &y);
        if !v.is_finite() {
            return false;
        }
        let want = signs_pos[j];
        if want > 0 && v < -tol {
            return false;
        }
        if want < 0 && v > tol {
            return false;
        }
    }
    true
}

fn project_onto_curve(
    curve: &Poly2<f64>,
    cx: &Poly2<f64>,
    cy: &Poly2<f64>,
    mut x: f64,
    mut y: f64,
) -> [f64; 2] {
    for _ in 0..4 {
        let v = curve.eval(&x, &y);
        let gx = cx.eval(&x, &y);
        let gy = cy.eval(&x, &y);
        let g2 = gx * gx + gy * gy;
        if !v.is_finite() || !g2.is_finite() || g2 < 1e-20 {
            break;
        }
        x -= v * gx / g2;
        y -= v * gy / g2;
    }
    [x, y]
}

fn sliding_tangential_speed(
    pt: [f64; 2],
    cx: &Poly2<f64>,
    cy: &Poly2<f64>,
    vf_pos: &Vf2<f64>,
    vf_neg: &Vf2<f64>,
) -> Option<f64> {
    let gx = cx.eval(&pt[0], &pt[1]);
    let gy = cy.eval(&pt[0], &pt[1]);
    let gnorm = gx.hypot(gy);
    if !gnorm.is_finite() || gnorm < 1e-12 {
        return None;
    }
    // Unit tangent along h_k = 0: T = (-gy, gx) / |grad h|
    let tx = -gy / gnorm;
    let ty = gx / gnorm;
    let fp = [vf_pos.p.eval(&pt[0], &pt[1]), vf_pos.q.eval(&pt[0], &pt[1])];
    let fn_ = [vf_neg.p.eval(&pt[0], &pt[1]), vf_neg.q.eval(&pt[0], &pt[1])];
    let lp = gx * fp[0] + gy * fp[1];
    let ln = gx * fn_[0] + gy * fn_[1];
    let denom = lp - ln;
    if !denom.is_finite() || denom.abs() < 1e-12 {
        return None;
    }
    let fsx = (lp * fn_[0] - ln * fp[0]) / denom;
    let fsy = (lp * fn_[1] - ln * fp[1]) / denom;
    let speed = fsx * tx + fsy * ty;
    speed.is_finite().then_some(speed)
}

fn push_or_merge_point(out: &mut Vec<FilippovBoundaryPoint>, cand: FilippovBoundaryPoint) {
    let dedup_tol = 1e-5;
    for existing in out.iter_mut() {
        if existing.curve_index == cand.curve_index
            && (existing.x0 - cand.x0).hypot(existing.y0 - cand.y0) <= dedup_tol
        {
            match (&mut existing.kind, &cand.kind) {
                (
                    FilippovPointKind::Fold {
                        side: s1,
                        visible: v1,
                        two_fold: tf1,
                    },
                    FilippovPointKind::Fold { side: s2, .. },
                ) if *s1 != *s2 && !*tf1 => {
                    *s1 = 0;
                    *v1 = true;
                    *tf1 = true;
                    existing.label = format!(
                        "({:.6}, {:.6}) is a two-fold point on curve #{}.",
                        existing.x0, existing.y0, existing.curve_index
                    );
                }
                _ => {}
            }
            return;
        }
    }
    out.push(cand);
}

/// Locate pseudo-equilibria and fold/tangency points along all adjacent separating-curve
/// boundaries of a piecewise polynomial vector field.
pub fn analyze_filippov_boundary_points(
    vfs_rbig: &[Option<Vf2<RBig>>],
    vfs_f64: &[Vf2<f64>],
    curves_rbig: &[Option<Poly2<RBig>>],
    curves_f64: &[Poly2<f64>],
    vf_regions: &[(usize, Vec<i8>)],
    config: &StudyConfig,
) -> Vec<FilippovBoundaryPoint> {
    let mut out = Vec::new();
    let n_curves = curves_f64.len();
    if n_curves == 0 || vfs_f64.len() <= 1 || vf_regions.len() <= 1 {
        return out;
    }

    for (k, hk_f) in curves_f64.iter().enumerate() {
        let hk_x_f = hk_f.partial_x();
        let hk_y_f = hk_f.partial_y();
        let hk_r = curves_rbig.get(k).and_then(Option::as_ref);
        let hk_x_r = hk_r.map(Poly2::partial_x);
        let hk_y_r = hk_r.map(Poly2::partial_y);

        // Find pairs of adjacent regions agreeing on all j != k and differing at k (+1 vs -1)
        for (i_a, (vf_a, signs_a)) in vf_regions.iter().enumerate() {
            if signs_a.len() != n_curves {
                continue;
            }
            for (vf_b, signs_b) in vf_regions.iter().skip(i_a + 1) {
                if signs_b.len() != n_curves || vf_a == vf_b {
                    continue;
                }
                if signs_a[k] == signs_b[k] {
                    continue;
                }
                let agree_other = signs_a
                    .iter()
                    .zip(signs_b)
                    .enumerate()
                    .all(|(j, (sa, sb))| j == k || sa == sb);
                if !agree_other {
                    continue;
                }

                let (vf_pos_idx, vf_neg_idx, shared_signs) = if signs_a[k] > 0 {
                    (*vf_a, *vf_b, signs_a)
                } else {
                    (*vf_b, *vf_a, signs_b)
                };
                let (Some(vp_f), Some(vn_f)) = (vfs_f64.get(vf_pos_idx), vfs_f64.get(vf_neg_idx))
                else {
                    continue;
                };
                let vp_r = vfs_rbig.get(vf_pos_idx).and_then(Option::as_ref);
                let vn_r = vfs_rbig.get(vf_neg_idx).and_then(Option::as_ref);

                let lp_f = hk_x_f.mul_ref(&vp_f.p).add_ref(&hk_y_f.mul_ref(&vp_f.q));
                let ln_f = hk_x_f.mul_ref(&vn_f.p).add_ref(&hk_y_f.mul_ref(&vn_f.q));
                let lp_r = match (hk_x_r.as_ref(), hk_y_r.as_ref(), vp_r) {
                    (Some(hx), Some(hy), Some(vp)) => {
                        Some(hx.mul_ref(&vp.p).add_ref(&hy.mul_ref(&vp.q)))
                    }
                    _ => None,
                };
                let ln_r = match (hk_x_r.as_ref(), hk_y_r.as_ref(), vn_r) {
                    (Some(hx), Some(hy), Some(vn)) => {
                        Some(hx.mul_ref(&vn.p).add_ref(&hy.mul_ref(&vn.q)))
                    }
                    _ => None,
                };

                // 1. Fold / tangency points for f+ (side = +1) and f- (side = -1)
                for (side, vf_f, l_f, l_r, other_l_f) in [
                    (1i8, vp_f, &lp_f, lp_r.as_ref(), &ln_f),
                    (-1i8, vn_f, &ln_f, ln_r.as_ref(), &lp_f),
                ] {
                    let l2_f = l_f
                        .partial_x()
                        .mul_ref(&vf_f.p)
                        .add_ref(&l_f.partial_y().mul_ref(&vf_f.q));
                    for (x, y) in solve_pair_safe(hk_r, l_r, hk_f, l_f, config) {
                        if !matches_shared_signs(curves_f64, k, shared_signs, x, y, 1e-6) {
                            continue;
                        }
                        let gx = hk_x_f.eval(&x, &y);
                        let gy = hk_y_f.eval(&x, &y);
                        if !gx.is_finite() || !gy.is_finite() || gx.hypot(gy) <= 1e-10 {
                            continue;
                        }
                        let fx = vf_f.p.eval(&x, &y);
                        let fy = vf_f.q.eval(&x, &y);
                        if !fx.is_finite() || !fy.is_finite() || fx.hypot(fy) <= 1e-8 {
                            continue;
                        }
                        let other_l = other_l_f.eval(&x, &y);
                        let two_fold = other_l.is_finite() && other_l.abs() <= 1e-7;
                        let l2 = l2_f.eval(&x, &y);
                        let visible = if two_fold {
                            true
                        } else if side > 0 {
                            l2 > 0.0
                        } else {
                            l2 < 0.0
                        };
                        let label = if two_fold {
                            format!("({x:.6}, {y:.6}) is a two-fold point on curve #{k}.")
                        } else {
                            let vis = if visible { "visible" } else { "invisible" };
                            let sname = if side > 0 { "f+" } else { "f-" };
                            format!("({x:.6}, {y:.6}) is a {vis} {sname}-fold on curve #{k}.")
                        };
                        push_or_merge_point(
                            &mut out,
                            FilippovBoundaryPoint {
                                x0: x,
                                y0: y,
                                curve_index: k,
                                kind: FilippovPointKind::Fold {
                                    side: if two_fold { 0 } else { side },
                                    visible,
                                    two_fold,
                                },
                                label,
                            },
                        );
                    }
                }

                // 2. Pseudo-equilibria: collinearity P+ * Q- - Q+ * P- = 0 on h_k = 0
                // inside strict sliding/escaping region (L+ * L- < 0).
                let coll_f = vp_f.p.mul_ref(&vn_f.q).sub_ref(&vp_f.q.mul_ref(&vn_f.p));
                let coll_r = match (vp_r, vn_r) {
                    (Some(vp), Some(vn)) => Some(vp.p.mul_ref(&vn.q).sub_ref(&vp.q.mul_ref(&vn.p))),
                    _ => None,
                };
                for (x, y) in solve_pair_safe(hk_r, coll_r.as_ref(), hk_f, &coll_f, config) {
                    if !matches_shared_signs(curves_f64, k, shared_signs, x, y, 1e-6) {
                        continue;
                    }
                    let gx = hk_x_f.eval(&x, &y);
                    let gy = hk_y_f.eval(&x, &y);
                    if !gx.is_finite() || !gy.is_finite() || gx.hypot(gy) <= 1e-10 {
                        continue;
                    }
                    let lp = lp_f.eval(&x, &y);
                    let ln = ln_f.eval(&x, &y);
                    if !lp.is_finite() || !ln.is_finite() || lp * ln >= -1e-10 {
                        continue;
                    }
                    let sliding = lp < 0.0 && ln > 0.0;
                    // Tangential derivative along h_k = 0 using symmetric projected step
                    let gnorm = gx.hypot(gy);
                    let tx = -gy / gnorm;
                    let ty = gx / gnorm;
                    let delta = 1e-5;
                    let p_plus =
                        project_onto_curve(hk_f, &hk_x_f, &hk_y_f, x + delta * tx, y + delta * ty);
                    let p_minus =
                        project_onto_curve(hk_f, &hk_x_f, &hk_y_f, x - delta * tx, y - delta * ty);
                    let ds = (p_plus[0] - p_minus[0]).hypot(p_plus[1] - p_minus[1]);
                    let lambda_s = match (
                        sliding_tangential_speed(p_plus, &hk_x_f, &hk_y_f, vp_f, vn_f),
                        sliding_tangential_speed(p_minus, &hk_x_f, &hk_y_f, vp_f, vn_f),
                    ) {
                        (Some(sp), Some(sm)) if ds > 1e-12 => (sp - sm) / ds,
                        _ => 0.0,
                    };
                    let (stability, desc) = if sliding {
                        if lambda_s < 0.0 {
                            (Stability::Stable, "stable sliding pseudo-node")
                        } else {
                            (Stability::Unstable, "sliding pseudo-saddle")
                        }
                    } else if lambda_s > 0.0 {
                        (Stability::Unstable, "unstable escaping pseudo-node")
                    } else {
                        (Stability::Unstable, "escaping pseudo-saddle")
                    };
                    push_or_merge_point(
                        &mut out,
                        FilippovBoundaryPoint {
                            x0: x,
                            y0: y,
                            curve_index: k,
                            kind: FilippovPointKind::PseudoEquilibrium { sliding, stability },
                            label: format!("({x:.6}, {y:.6}) is a {desc} on curve #{k}."),
                        },
                    );
                }
            }
        }
    }

    out
}
