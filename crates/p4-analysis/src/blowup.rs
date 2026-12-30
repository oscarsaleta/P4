//! Monotone-chain Newton polygon and quasi-homogeneous directional blow-up solver
//! for non-elementary planar singularities.
//!
//! Ported from `src-mpl/blowup.mpl` with the following upgrades and bug fixes:
//! - $O(N \log N)$ monotone-chain lower-left convex hull replacing the $O(N^3)$ triple loop.
//! - Zero global mutable state (explicit `BlowupState` struct).
//! - Explicit recursion depth cap (`config.max_level`) returning
//!   [`AnalysisError::BlowupDepthExceeded`] instead of looping indefinitely.
//! - Fixes `blowup.mpl:1070,1078` (missing `trf :=` in `else` branch of `blowing_up2`).
//! - Fixes `blowup.mpl:367` (wrap-around elliptic sector check omitted `{13..16}`).

use std::collections::BTreeSet;

use dashu_ratio::RBig;
use p4_poly::parser::parse_decimal_exact;
use p4_poly::{format_poly1_f64, format_poly2_f64, Poly1, Poly2, Vf2};
use p4_roots::{isolate_real_roots_rbig, real_roots_aberth_f64};

use crate::classify::{prune_vf_f64, transform_vf, translate_vf};
use crate::types::{
    BlowupStep, BlowupTrajectory, ChartKind, SectorKind, Singularity, SingularityDetails,
    StudyConfig,
};
use crate::AnalysisError;

/// Quasi-homogeneous weights `(alpha, beta, d)` from a Newton polygon segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuasiDegree {
    pub alpha: i64,
    pub beta: i64,
    pub d: i64,
}

/// Complete result of blowing up a non-elementary singularity.
#[derive(Clone, Debug, PartialEq)]
pub struct BlowupResult {
    pub trajectories: Vec<BlowupTrajectory>,
    pub sectors: Vec<SectorKind>,
    pub pb_index: i32,
    pub blowup_log: Vec<String>,
}

#[derive(Clone, Debug)]
struct RawSep {
    steps: Vec<BlowupStep>,
    point: (f64, f64),
    matrix: [f64; 4],
    local_vf: Vf2<f64>,
    sep: Poly1<f64>,
    stype: i8,
}

struct BlowupCtx<'a> {
    config: &'a StudyConfig,
    state: BlowupState,
}

impl<'a> BlowupCtx<'a> {
    fn new(config: &'a StudyConfig) -> Self {
        Self {
            config,
            state: BlowupState::default(),
        }
    }
}

#[derive(Default)]
struct BlowupState {
    man_x_pos: Vec<RawSep>,
    man_x_neg: Vec<RawSep>,
    man_y_pos: Option<RawSep>,
    man_y_neg: Option<RawSep>,
    star_like: bool,
    log: Vec<String>,
}

fn format_blowup_vf(vf: &Vf2<f64>) -> String {
    format!(
        "x' = {}, y' = {}",
        format_poly2_f64(&vf.p),
        format_poly2_f64(&vf.q)
    )
}

fn poly1_prune_trunc(coeffs: Vec<f64>, max_deg: usize) -> Poly1<f64> {
    let take = coeffs.len().min(max_deg.saturating_add(1));
    let mut out = Vec::with_capacity(take);
    for c in coeffs.into_iter().take(take) {
        if c.is_finite() && c.abs() > 1e-14 {
            out.push(c);
        } else {
            out.push(0.0);
        }
    }
    Poly1::from_dense(out)
}

fn poly1_mul_trunc(a: &Poly1<f64>, b: &Poly1<f64>, max_deg: usize) -> Poly1<f64> {
    if a.is_zero() || b.is_zero() {
        return Poly1::zero();
    }
    let out_len = (a.coeffs().len() + b.coeffs().len() - 1).min(max_deg.saturating_add(1));
    let mut out = vec![0.0_f64; out_len];
    for (i, &ca) in a.coeffs().iter().enumerate() {
        if i >= out_len || ca == 0.0 || !ca.is_finite() {
            continue;
        }
        for (j, &cb) in b.coeffs().iter().enumerate() {
            if i + j >= out_len {
                break;
            }
            if cb == 0.0 || !cb.is_finite() {
                continue;
            }
            let prod = ca * cb;
            if prod.is_finite() {
                out[i + j] += prod;
            }
        }
    }
    poly1_prune_trunc(out, max_deg)
}

fn poly1_pow_trunc(base: &Poly1<f64>, exp: i32, max_deg: usize) -> Option<Poly1<f64>> {
    if exp < 0 {
        return None;
    }
    if exp == 0 {
        return Some(Poly1::from_scalar(1.0));
    }
    let mut e = exp as usize;
    let mut result = Poly1::from_scalar(1.0);
    let mut cur = poly1_prune_trunc(base.coeffs().to_vec(), max_deg);
    while e > 0 {
        if e & 1 == 1 {
            result = poly1_mul_trunc(&result, &cur, max_deg);
        }
        e >>= 1;
        if e > 0 {
            cur = poly1_mul_trunc(&cur, &cur, max_deg);
        }
    }
    Some(result)
}

/// Blow down a desingularized separatrix trajectory back to `(x(t), y(t))`
/// truncated to `max_deg` (capped at `16`), mirroring `make_transformation` in
/// `v7.0.1:src-mpl/blowup.mpl:237-262`.
pub fn blow_down_trajectory(traj: &BlowupTrajectory, max_deg: usize) -> (Poly1<f64>, Poly1<f64>) {
    let cap = max_deg.min(16);
    let t_poly = Poly1::from_dense(vec![0.0, 1.0]);
    let s_poly = poly1_prune_trunc(traj.sep.coeffs().to_vec(), cap);
    let mut x0 = Poly1::from_scalar(traj.point.0)
        .add_ref(&t_poly.scale(&traj.matrix[0]))
        .add_ref(&s_poly.scale(&traj.matrix[1]));
    let mut y0 = Poly1::from_scalar(traj.point.1)
        .add_ref(&t_poly.scale(&traj.matrix[2]))
        .add_ref(&s_poly.scale(&traj.matrix[3]));
    x0 = poly1_prune_trunc(x0.coeffs().to_vec(), cap);
    y0 = poly1_prune_trunc(y0.coeffs().to_vec(), cap);

    for step in traj.steps.iter().rev() {
        let (Some(xd1), Some(yd2), Some(xd3), Some(yd4)) = (
            poly1_pow_trunc(&x0, step.d1, cap),
            poly1_pow_trunc(&y0, step.d2, cap),
            poly1_pow_trunc(&x0, step.d3, cap),
            poly1_pow_trunc(&y0, step.d4, cap),
        ) else {
            break;
        };
        let x1 =
            Poly1::from_scalar(step.x0).add_ref(&poly1_mul_trunc(&xd1, &yd2, cap).scale(&step.c1));
        let y1 =
            Poly1::from_scalar(step.y0).add_ref(&poly1_mul_trunc(&xd3, &yd4, cap).scale(&step.c2));
        x0 = poly1_prune_trunc(x1.coeffs().to_vec(), cap);
        y0 = poly1_prune_trunc(y1.coeffs().to_vec(), cap);
        if x0.is_zero() && y0.is_zero() {
            break;
        }
    }
    (x0, y0)
}

/// Determine the sign of `z2` (i.e. blown-down `y(t)`) along a blow-up trajectory.
pub(crate) fn trajectory_z2_sign(traj: &BlowupTrajectory) -> i8 {
    for &t in &[1e-4_f64, 1e-3, 1e-2] {
        let s = traj.sep.eval(&t);
        let mut x0 = traj.point.0 + traj.matrix[0] * t + traj.matrix[1] * s;
        let mut y0 = traj.point.1 + traj.matrix[2] * t + traj.matrix[3] * s;
        for step in traj.steps.iter().rev() {
            let x1 = step.x0 + step.c1 * x0.powi(step.d1) * y0.powi(step.d2);
            let y1 = step.y0 + step.c2 * x0.powi(step.d3) * y0.powi(step.d4);
            x0 = x1;
            y0 = y1;
        }
        if y0.is_finite() && y0.abs() > 1e-18 {
            return if y0 > 0.0 { 1 } else { -1 };
        }
    }
    0
}

impl BlowupState {
    fn push_x(&mut self, xpos: i8, entry: RawSep) {
        if xpos == 1 {
            self.man_x_pos.push(entry);
        } else {
            self.man_x_neg.push(entry);
        }
    }
}

/// Return associated support points `{(i-1, j) | a_{ij} != 0} ∪ {(i, j-1) | b_{ij} != 0}`.
pub fn assoc_points(vf: &Vf2<f64>, tol: f64) -> Vec<(i64, i64)> {
    let mut set = BTreeSet::new();
    for (ex, ey, c) in vf.p.terms() {
        if c.abs() > tol {
            set.insert((*ex as i64 - 1, *ey as i64));
        }
    }
    for (ex, ey, c) in vf.q.terms() {
        if c.abs() > tol {
            set.insert((*ex as i64, *ey as i64 - 1));
        }
    }
    set.into_iter().collect()
}

fn cross_i128(o: (i64, i64), a: (i64, i64), b: (i64, i64)) -> i128 {
    let ax = (a.0 - o.0) as i128;
    let ay = (a.1 - o.1) as i128;
    let bx = (b.0 - o.0) as i128;
    let by = (b.1 - o.1) as i128;
    ax * by - ay * bx
}

/// $O(N \log N)$ monotone-chain lower-left convex hull of the associated support points
/// (Newton polygon). Filters dominated points (`p <= q` componentwise) and collinear
/// interior points so only true vertices remain, sorted ascending by `x`.
pub fn newton_polygon(vf: &Vf2<f64>, tol: f64) -> Vec<(i64, i64)> {
    let mut pts = assoc_points(vf, tol);
    if pts.len() <= 1 {
        return pts;
    }
    // Sort by (x asc, y asc)
    pts.sort_unstable();
    pts.dedup();

    // Remove Pareto-dominated points (keep only strictly decreasing y as x increases)
    let mut pareto: Vec<(i64, i64)> = Vec::with_capacity(pts.len());
    for p in pts {
        if let Some(last) = pareto.last() {
            if last.0 == p.0 {
                // Same x, larger y is dominated by smaller y
                continue;
            }
            if p.1 >= last.1 {
                // Dominated by earlier point with smaller x and <= y
                continue;
            }
        }
        pareto.push(p);
    }

    if pareto.len() <= 2 {
        return pareto;
    }

    // Lower hull (remove non-left turns: cross <= 0)
    let mut hull: Vec<(i64, i64)> = Vec::with_capacity(pareto.len());
    for p in pareto {
        while hull.len() >= 2 {
            let n = hull.len();
            if cross_i128(hull[n - 2], hull[n - 1], p) <= 0 {
                hull.pop();
            } else {
                break;
            }
        }
        hull.push(p);
    }
    hull
}

fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

/// Select segment `GAMMA_1` from the Newton polygon (matches `GAMMA_1` in `blowup.mpl`).
/// For a single-point Newton diagram (homogeneous/dicritical), returns `(p, p)`.
pub fn gamma_1(hull: &[(i64, i64)]) -> Option<((i64, i64), (i64, i64))> {
    match hull.len() {
        0 => None,
        1 => Some((hull[0], hull[0])),
        2 => Some((hull[0], hull[1])),
        _ => {
            if hull[1].0 > 0 {
                Some((hull[0], hull[1]))
            } else {
                Some((hull[1], hull[2]))
            }
        }
    }
}

/// Compute reduced positive integer weights `(alpha, beta, d)` from segment `GAMMA_1`.
pub fn quasi_degree(seg: ((i64, i64), (i64, i64))) -> QuasiDegree {
    let (p, q) = seg;
    if p == q || q.0 == p.0 {
        return QuasiDegree {
            alpha: 1,
            beta: 1,
            d: p.0 + p.1,
        };
    }
    let dy = -(q.1 - p.1); // positive since y decreases
    let dx = q.0 - p.0; // positive since x increases
    let g = gcd_i64(dy, dx);
    let alpha = (dy / g).max(1);
    let beta = (dx / g).max(1);
    let d = alpha * p.0 + beta * p.1;
    QuasiDegree { alpha, beta, d }
}

/// Pullback result of `blow_upx`.
#[derive(Clone, Debug)]
struct BlowUpXResult {
    vf: Vf2<f64>,
    pg: Poly1<f64>,
    tg: Poly1<f64>,
}

fn eval_dir_sign(dir: i8, exp: usize) -> f64 {
    if dir < 0 && exp % 2 == 1 {
        -1.0
    } else {
        1.0
    }
}

/// Quasi-homogeneous directional blow-up in the `x`-direction (`dir = ±1`).
/// Ported directly from `blow_upx` in `src-mpl/blowup.mpl`.
fn blow_upx(vf: &Vf2<f64>, q: QuasiDegree, dir: i8) -> BlowUpXResult {
    let alpha = q.alpha;
    let beta = q.beta;
    let d = q.d;
    let mut vx_terms = Vec::new();
    let mut vy_terms = Vec::new();
    let mut pg_terms = Vec::new();
    let mut tg_terms = Vec::new();

    for (ex, ey, c) in vf.p.terms() {
        let r = *ex as i64 - 1;
        let s = *ey as i64;
        let delta = alpha * r + beta * s;
        if delta < d {
            continue;
        }
        let sgn_x = eval_dir_sign(dir, *ex);
        let dir_f = dir as f64;
        let val = dir_f * c * sgn_x;
        vx_terms.push(((delta + 1 - d) as usize, *ey, val));
        vy_terms.push(((delta - d) as usize, *ey + 1, -val * (beta as f64)));
        if delta == d {
            pg_terms.push((*ey, val));
            tg_terms.push((*ey + 1, -val * (beta as f64)));
        }
    }

    for (ex, ey, c) in vf.q.terms() {
        let r = *ex as i64;
        let s = *ey as i64 - 1;
        let delta = alpha * r + beta * s;
        if delta < d {
            continue;
        }
        let sgn_x = eval_dir_sign(dir, *ex);
        let val = c * sgn_x;
        vy_terms.push(((delta - d) as usize, *ey, (alpha as f64) * val));
        if delta == d {
            tg_terms.push((*ey, (alpha as f64) * val));
        }
    }

    BlowUpXResult {
        vf: Vf2 {
            p: Poly2::from_terms(vx_terms),
            q: Poly2::from_terms(vy_terms),
        },
        pg: Poly1::from_terms(&pg_terms, &0.0),
        tg: Poly1::from_terms(&tg_terms, &0.0),
    }
}

fn sign_i8(v: f64) -> i8 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

fn first_term_info_min_deg(f: &Poly1<f64>, min_deg: usize, tol: f64) -> Option<(usize, f64)> {
    f.coeffs()
        .iter()
        .enumerate()
        .skip(min_deg)
        .find(|(_, c)| c.is_finite() && c.abs() > tol)
        .map(|(deg, c)| (deg, *c))
}

fn first_term_info(f: &Poly1<f64>, tol: f64) -> Option<(usize, f64)> {
    first_term_info_min_deg(f, 0, tol)
}

fn center_type1(f: &Poly1<f64>, l1: f64, dir: i8, tol: f64) -> i8 {
    let (m, c) = first_term_info(f, tol).unwrap_or((0, 0.0));
    let b = sign_i8(c);
    let par = if m % 2 == 0 { 1 } else { -1 };
    let ls = sign_i8(l1);
    match (dir == 1, b, par, ls) {
        (true, -1, 1, 1) | (false, 1, 1, 1) => 10,
        (true, 1, 1, 1) | (false, -1, 1, 1) => 9,
        (_, 1, -1, 1) => 3,
        (_, -1, -1, 1) => 1,
        (true, -1, 1, -1) | (false, 1, 1, -1) => 12,
        (true, 1, 1, -1) | (false, -1, 1, -1) => 11,
        (_, 1, -1, -1) => 2,
        _ => 4,
    }
}

fn center_type2(f: &Poly1<f64>, l1: f64, dir: i8, tol: f64) -> i8 {
    center_type1(f, l1, -dir, tol)
}

fn manifold_blow_up(g: &Vf2<f64>, n: usize) -> Poly1<f64> {
    let l1 = g.p.eval_at_y(&0.0).coeff(1, &0.0);
    let l2 = g.q.eval_at_x(&0.0).coeff(1, &0.0);
    let mut vf1 = g.p.clone();
    let mut vf2 = g.q.clone();
    let mut coeffs = Vec::new();
    let x_var = Poly2::var_x(&0.0);
    let y_var = Poly2::var_y(&0.0);

    for k in 2..=n.min(20) {
        let denom = l1 * (k as f64) - l2;
        if !denom.is_finite() || denom.abs() < 1e-14 {
            break;
        }
        let ck = vf2.eval_at_y(&0.0).coeff(k, &0.0);
        let lambda = ck / denom;
        if !lambda.is_finite() || lambda == 0.0 {
            continue;
        }
        let xk = x_var.pow(k, &0.0);
        let sub_y = y_var.add_ref(&xk.scale(&lambda));
        let h1 = vf1.compose(&x_var, &sub_y, &0.0);
        let deriv_term = x_var
            .pow(k - 1, &0.0)
            .scale(&(lambda * (k as f64)))
            .mul_ref(&h1);
        let h2 = vf2.compose(&x_var, &sub_y, &0.0).sub_ref(&deriv_term);
        vf1 = h1;
        vf2 = h2;
        coeffs.push((k, lambda));
    }
    Poly1::from_terms(&coeffs, &0.0)
}

fn center_manifold_blow_up(g: &Vf2<f64>, n: usize, tol: f64) -> (Poly1<f64>, Option<(usize, f64)>) {
    crate::classify::compute_center_manifold_series(
        g,
        n.clamp(2, 16),
        24,
        tol.clamp(1e-12, 1e-8),
        1e-14,
    )
}

fn real_roots_sorted_f64(
    poly: &Poly1<f64>,
    tol: f64,
    xpos: i8,
    config: &StudyConfig,
) -> Result<Vec<f64>, AnalysisError> {
    if poly.is_zero() || poly.degree().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    let max_c = poly
        .coeffs()
        .iter()
        .filter(|c| c.is_finite())
        .map(|c| c.abs())
        .fold(0.0_f64, f64::max);
    if max_c == 0.0 || !max_c.is_finite() {
        return Ok(Vec::new());
    }

    let cutoff = tol * max_c;
    let mut rbig_coeffs = Vec::with_capacity(poly.coeffs().len());
    let mut rbig_ok = true;
    for &c in poly.coeffs() {
        if !c.is_finite() {
            return Err(AnalysisError::NonFinite(
                "non-finite coefficient in blow-up divisor polynomial".into(),
            ));
        }
        if c.abs() <= cutoff {
            rbig_coeffs.push(RBig::ZERO);
        } else if let Ok(r) = parse_decimal_exact(&format!("{c}")) {
            rbig_coeffs.push(r);
        } else {
            rbig_ok = false;
            break;
        }
    }

    let mut roots = if rbig_ok {
        let poly_r = Poly1::from_dense(rbig_coeffs);
        if poly_r.is_zero() || poly_r.degree().unwrap_or(0) == 0 {
            Vec::new()
        } else {
            let mut isolated: Vec<f64> = isolate_real_roots_rbig(&poly_r, config.working_digits())?
                .into_iter()
                .map(|r| r.to_f64())
                .filter(|r| r.is_finite())
                .collect();
            // Also catch f64-perturbed even-multiplicity roots via critical points of deriv()
            if poly_r.degree().unwrap_or(0) >= 2 {
                let d_poly = poly_r.deriv();
                let res_tol = tol.max(1e-8) * max_c;
                if let Ok(crit_roots) = isolate_real_roots_rbig(&d_poly, config.working_digits()) {
                    for rc in crit_roots {
                        let rf = rc.to_f64();
                        if rf.is_finite() && poly.eval(&rf).abs() <= res_tol {
                            isolated.push(rf);
                        }
                    }
                }
            }
            isolated
        }
    } else {
        let abs_tol = tol.max(1e-8);
        real_roots_aberth_f64(poly, abs_tol, abs_tol)?
    };

    // Prune tiny near-zero dust to exact 0.0
    for r in &mut roots {
        if r.abs() <= tol {
            *r = 0.0;
        }
    }
    roots.sort_by(|a, b| {
        if xpos == 1 {
            a.total_cmp(b)
        } else {
            b.total_cmp(a)
        }
    });
    roots.dedup_by(|a, b| (*a - *b).abs() <= tol.max(1e-7));
    Ok(roots)
}

fn blowing_up_y_top(
    vf: &Vf2<f64>,
    q: QuasiDegree,
    dir: i8,
    step: BlowupStep,
    config: &StudyConfig,
) -> Result<Option<RawSep>, AnalysisError> {
    let tol = config.tol_f64().max(1e-10);
    let vf_swapped = transform_vf(vf, 0.0, 1.0, 1.0, 0.0)?;
    let q_swap = QuasiDegree {
        alpha: q.beta,
        beta: q.alpha,
        d: q.d,
    };
    let z = blow_upx(&vf_swapped, q_swap, dir);
    let vf2 = transform_vf(&z.vf, 0.0, 1.0, 1.0, 0.0)?;

    let l1 = z.pg.eval(&0.0);
    let l2 = z.tg.eval_deriv(&0.0);
    let steps = vec![step];

    if l1.abs() <= tol || l2.abs() <= tol || l1 * l2 < 0.0 {
        let vec = if (l1 - l2).abs() > tol {
            z.vf.q.partial_x().eval(&0.0, &0.0) / (l1 - l2)
        } else {
            0.0
        };
        let g = transform_vf(&z.vf, 1.0, 0.0, vec, 1.0)?;
        let stype_and_sep = if l1 > tol {
            let sep = manifold_blow_up(&g, config.taylor_level);
            let stype = if l2.abs() > tol {
                1
            } else {
                center_type2(&vf2.p.eval_at_y(&0.0), l1, dir, tol)
            };
            (stype, sep)
        } else if l1 < -tol {
            let sep = manifold_blow_up(&g, config.taylor_level);
            let stype = if l2.abs() > tol {
                2
            } else {
                center_type2(&vf2.p.eval_at_y(&0.0), l1, dir, tol)
            };
            (stype, sep)
        } else {
            let (sep, leading) = center_manifold_blow_up(&g, config.taylor_level, tol);
            let am = leading.map_or(0.0, |(_, c)| c);
            let stype = if l2 > tol {
                if am > 0.0 {
                    5
                } else {
                    6
                }
            } else if am > 0.0 {
                7
            } else {
                8
            };
            (stype, sep)
        };
        Ok(Some(RawSep {
            steps,
            point: (0.0, 0.0),
            matrix: [vec, 1.0, 1.0, 0.0],
            local_vf: g,
            sep: stype_and_sep.1,
            stype: stype_and_sep.0,
        }))
    } else if l1 > 0.0 {
        if (l1 - l2).abs() > tol {
            let vec = z.vf.q.partial_x().eval(&0.0, &0.0) / (l1 - l2);
            let g = transform_vf(&z.vf, 1.0, 0.0, vec, 1.0)?;
            let sep = manifold_blow_up(&g, config.taylor_level);
            Ok(Some(RawSep {
                steps,
                point: (0.0, 0.0),
                matrix: [vec, 1.0, 1.0, 0.0],
                local_vf: g,
                sep,
                stype: 3,
            }))
        } else {
            Ok(Some(RawSep {
                steps,
                point: (0.0, 0.0),
                matrix: [0.0, 1.0, 1.0, 0.0],
                local_vf: z.vf,
                sep: Poly1::zero(),
                stype: 3,
            }))
        }
    } else if (l1 - l2).abs() > tol {
        let vec = z.vf.q.partial_x().eval(&0.0, &0.0) / (l1 - l2);
        let g = transform_vf(&z.vf, 1.0, 0.0, vec, 1.0)?;
        let sep = manifold_blow_up(&g, config.taylor_level);
        Ok(Some(RawSep {
            steps,
            point: (0.0, 0.0),
            matrix: [vec, 1.0, 1.0, 0.0],
            local_vf: g,
            sep,
            stype: 4,
        }))
    } else {
        Ok(Some(RawSep {
            steps,
            point: (0.0, 0.0),
            matrix: [0.0, 1.0, 1.0, 0.0],
            local_vf: z.vf,
            sep: Poly1::zero(),
            stype: 4,
        }))
    }
}

fn blowing_upy2(
    vf: &Vf2<f64>,
    q: QuasiDegree,
    dir: i8,
    steps: Vec<BlowupStep>,
    xpos: i8,
    sing: bool,
    ctx: &mut BlowupCtx<'_>,
) -> Result<(), AnalysisError> {
    let tol = ctx.config.tol_f64().max(1e-10);
    let vf_swapped = transform_vf(vf, 0.0, 1.0, 1.0, 0.0)?;
    let q_swap = QuasiDegree {
        alpha: q.beta,
        beta: q.alpha,
        d: q.d,
    };
    let z = blow_upx(&vf_swapped, q_swap, dir);
    let vf2 = transform_vf(&z.vf, 0.0, 1.0, 1.0, 0.0)?;
    let x_lead = first_term_info(&vf2.p.eval_at_y(&0.0), tol).map_or(0, |(_, c)| sign_i8(c));
    let y_lead = first_term_info(&vf2.q.eval_at_x(&0.0), tol).map_or(0, |(_, c)| sign_i8(c));
    let t_poly = Poly1::from_dense(vec![0.0, 1.0]);

    if !sing {
        if x_lead != 0 && x_lead == y_lead {
            let stype = if x_lead > 0 { 3 } else { 4 };
            ctx.state.push_x(
                xpos,
                RawSep {
                    steps,
                    point: (0.0, 0.0),
                    matrix: [1.0, 0.0, 0.0, 1.0],
                    local_vf: vf2,
                    sep: t_poly,
                    stype,
                },
            );
        }
    } else if x_lead != 0 {
        let stype = if (dir as i32) * (xpos as i32) > 0 {
            14 - x_lead
        } else {
            15 - x_lead
        };
        ctx.state.log.push(format!(
            "{}  y-axis blow-up (dir={dir}): stype={stype}, sep=[t, {}]",
            "  ".repeat(steps.len().saturating_sub(1)),
            format_poly1_f64(&t_poly, "t")
        ));
        ctx.state.push_x(
            xpos,
            RawSep {
                steps,
                point: (0.0, 0.0),
                matrix: [1.0, 0.0, 0.0, 1.0],
                local_vf: vf2,
                sep: t_poly,
                stype,
            },
        );
    }
    Ok(())
}

fn blowing_up2(
    vf: &Vf2<f64>,
    pt: f64,
    lvl: usize,
    steps: Vec<BlowupStep>,
    xpos: i8,
    sing: bool,
    ctx: &mut BlowupCtx<'_>,
) -> Result<(), AnalysisError> {
    if lvl > ctx.config.max_level {
        return Err(AnalysisError::BlowupDepthExceeded(ctx.config.max_level));
    }
    let tol = ctx.config.tol_f64().max(1e-10);
    let indent = "  ".repeat(lvl.saturating_sub(1));
    let vf2 = if pt.abs() > tol {
        prune_vf_f64(&translate_vf(&vf.p, &vf.q, &0.0, &pt), tol)
    } else {
        vf.clone()
    };
    let hull = newton_polygon(&vf2, tol);
    let Some(seg) = gamma_1(&hull) else {
        return Ok(());
    };
    let q = quasi_degree(seg);
    ctx.state.log.push(format!(
        "{indent}Recursive blow-up level {lvl} at (0, {pt:.6}): Newton polygon={hull:?}, GAMMA_1={seg:?}, [alpha, beta, d]=[{}, {}, {}]",
        q.alpha, q.beta, q.d
    ));

    // Note: fixes legacy blowup.mpl:1070,1078 missing `trf :=` in `else` branch!
    let (y_dir_1, y_dir_2) = if xpos == 1 { (-1i8, 1i8) } else { (1i8, -1i8) };
    let mut s1 = steps.clone();
    s1.push(BlowupStep {
        x0: 0.0,
        y0: pt,
        c1: 1.0,
        c2: y_dir_1 as f64,
        d1: 1,
        d2: q.alpha as i32,
        d3: 0,
        d4: q.beta as i32,
        d: q.d as i32,
    });
    blowing_upy2(&vf2, q, y_dir_1, s1, xpos, sing, ctx)?;

    let z = blow_upx(&vf2, q, 1);
    let mut sx = steps.clone();
    sx.push(BlowupStep {
        x0: 0.0,
        y0: pt,
        c1: 1.0,
        c2: 1.0,
        d1: q.alpha as i32,
        d2: 0,
        d3: q.beta as i32,
        d4: 1,
        d: q.d as i32,
    });
    sing_eigenv(&z, xpos, lvl, sx, xpos, ctx)?;

    let mut s2 = steps;
    s2.push(BlowupStep {
        x0: 0.0,
        y0: pt,
        c1: 1.0,
        c2: y_dir_2 as f64,
        d1: 1,
        d2: q.alpha as i32,
        d3: 0,
        d4: q.beta as i32,
        d: q.d as i32,
    });
    blowing_upy2(&vf2, q, y_dir_2, s2, xpos, sing, ctx)?;
    Ok(())
}

fn sing_eigenv(
    z: &BlowUpXResult,
    dir: i8,
    lvl: usize,
    steps: Vec<BlowupStep>,
    xpos: i8,
    ctx: &mut BlowupCtx<'_>,
) -> Result<(), AnalysisError> {
    if lvl > ctx.config.max_level {
        return Err(AnalysisError::BlowupDepthExceeded(ctx.config.max_level));
    }
    let tol = ctx.config.tol_f64().max(1e-10);
    let taylor_level = ctx.config.taylor_level;
    let indent = "  ".repeat(lvl.saturating_sub(1));

    if z.tg.coeffs().iter().any(|c| c.abs() > tol) {
        let roots = real_roots_sorted_f64(&z.tg, tol, xpos, ctx.config)?;
        if roots.is_empty() {
            ctx.state
                .log
                .push(format!("{indent}Divisor roots (dir={dir}): none"));
        } else {
            ctx.state.log.push(format!(
                "{indent}Divisor roots (dir={dir}): {:?}",
                roots
                    .iter()
                    .map(|r| (r * 1e6).round() / 1e6)
                    .collect::<Vec<_>>()
            ));
        }
        for pt in roots {
            let l1 = z.pg.eval(&pt);
            let l2 = z.tg.eval_deriv(&pt);
            if l1.abs() <= tol && l2.abs() <= tol {
                ctx.state.log.push(format!(
                    "{indent}  (0, {pt:.6}): l1={l1:.4e}, l2={l2:.4e} -> non-elementary, recursing"
                ));
                blowing_up2(&z.vf, pt, lvl + 1, steps.clone(), xpos, false, ctx)?;
            } else if l1.abs() <= tol || l2.abs() <= tol || l1 * l2 < 0.0 {
                let vec = if (l1 - l2).abs() > tol {
                    z.vf.q.partial_x().eval(&0.0, &pt) / (l1 - l2)
                } else {
                    0.0
                };
                let ff = translate_vf(&z.vf.p, &z.vf.q, &0.0, &pt);
                let g = transform_vf(&ff, 1.0, 0.0, vec, 1.0)?;
                let (stype, sep) = if l1 > tol {
                    let s = manifold_blow_up(&g, taylor_level);
                    let st = if l2.abs() > tol {
                        1
                    } else {
                        center_type1(&g.q.eval_at_x(&0.0), l1, dir, tol)
                    };
                    (st, s)
                } else if l1 < -tol {
                    let s = manifold_blow_up(&g, taylor_level);
                    let st = if l2.abs() > tol {
                        2
                    } else {
                        center_type1(&g.q.eval_at_x(&0.0), l1, dir, tol)
                    };
                    (st, s)
                } else {
                    let (s, leading) = center_manifold_blow_up(&g, taylor_level, tol);
                    let am = leading.map_or(0.0, |(_, c)| c);
                    let st = if l2 > tol {
                        if am > 0.0 {
                            5
                        } else {
                            6
                        }
                    } else if am > 0.0 {
                        7
                    } else {
                        8
                    };
                    (st, s)
                };
                ctx.state.log.push(format!(
                    "{indent}  (0, {pt:.6}): l1={l1:.4e}, l2={l2:.4e}, stype={stype}, sep={}",
                    format_poly1_f64(&sep, "t")
                ));
                ctx.state.push_x(
                    xpos,
                    RawSep {
                        steps: steps.clone(),
                        point: (0.0, pt),
                        matrix: [1.0, 0.0, vec, 1.0],
                        local_vf: g,
                        sep,
                        stype,
                    },
                );
            } else {
                let stype = if l1 > 0.0 { 3 } else { 4 };
                if (l1 - l2).abs() > tol {
                    let vec = z.vf.q.partial_x().eval(&0.0, &pt) / (l1 - l2);
                    let ff = translate_vf(&z.vf.p, &z.vf.q, &0.0, &pt);
                    let g = transform_vf(&ff, 1.0, 0.0, vec, 1.0)?;
                    let sep = manifold_blow_up(&g, taylor_level);
                    ctx.state.log.push(format!(
                        "{indent}  (0, {pt:.6}): l1={l1:.4e}, l2={l2:.4e}, stype={stype}, sep={}",
                        format_poly1_f64(&sep, "t")
                    ));
                    ctx.state.push_x(
                        xpos,
                        RawSep {
                            steps: steps.clone(),
                            point: (0.0, pt),
                            matrix: [1.0, 0.0, vec, 1.0],
                            local_vf: g,
                            sep,
                            stype,
                        },
                    );
                } else {
                    let ff = translate_vf(&z.vf.p, &z.vf.q, &0.0, &pt);
                    ctx.state.log.push(format!(
                        "{indent}  (0, {pt:.6}): l1={l1:.4e}, l2={l2:.4e}, stype={stype}, sep=0"
                    ));
                    ctx.state.push_x(
                        xpos,
                        RawSep {
                            steps: steps.clone(),
                            point: (0.0, pt),
                            matrix: [1.0, 0.0, 0.0, 1.0],
                            local_vf: ff,
                            sep: Poly1::zero(),
                            stype,
                        },
                    );
                }
            }
        }
    } else {
        // Line of singularities (star-like/dicritical point)
        ctx.state.star_like = true;
        let contact_roots = real_roots_sorted_f64(&z.pg, tol, xpos, ctx.config)?;
        ctx.state.log.push(format!(
            "{indent}Line of singularities (dicritical/star-like, dir={dir}); contact roots: {:?}",
            contact_roots
                .iter()
                .map(|r| (r * 1e6).round() / 1e6)
                .collect::<Vec<_>>()
        ));
        for pt in contact_roots {
            blowing_up2(&z.vf, pt, lvl + 1, steps.clone(), xpos, true, ctx)?;
        }
    }
    Ok(())
}

/// Classify consecutive sectors around a blow-up singularity and compute the
/// Poincaré–Bendixson index `1 + (e - h) / 2` (fixing the wrap-around `{13..16}` bug).
pub fn classify_sectors_and_index(trajectories: &[BlowupTrajectory]) -> (Vec<SectorKind>, i32) {
    if trajectories.is_empty() {
        return (Vec::new(), 1);
    }
    let pair_sector = |s1: i8, s2: i8| -> SectorKind {
        let is_hyp = (matches!(s1, 1 | 7 | 10) && matches!(s2, 2 | 6 | 12))
            || (matches!(s1, 2 | 6 | 11) && matches!(s2, 1 | 7 | 9));
        if is_hyp {
            return SectorKind::Hyperbolic;
        }
        let is_ell = (matches!(s1, 3 | 5 | 9 | 14) && matches!(s2, 4 | 8 | 11 | 15))
            || (matches!(s1, 4 | 8 | 12 | 16) && matches!(s2, 3 | 5 | 10 | 13));
        if is_ell {
            SectorKind::Elliptic
        } else {
            SectorKind::Parabolic
        }
    };

    let mut sectors = Vec::with_capacity(trajectories.len());
    let mut ell = 0i32;
    let mut hyp = 0i32;
    for i in 0..trajectories.len() {
        let s1 = trajectories[i].stype;
        let s2 = trajectories[(i + 1) % trajectories.len()].stype;
        let sec = pair_sector(s1, s2);
        match sec {
            SectorKind::Elliptic => ell += 1,
            SectorKind::Hyperbolic => hyp += 1,
            SectorKind::Parabolic => {}
        }
        sectors.push(sec);
    }
    (sectors, 1 + (ell - hyp) / 2)
}

/// Perform full quasi-homogeneous blow-up of `(P, Q)` at `(x0, y0)`.
pub fn blow_up_singularity(
    vf: &Vf2<f64>,
    x0: f64,
    y0: f64,
    config: &StudyConfig,
) -> Result<BlowupResult, AnalysisError> {
    if config.max_level == 0 {
        return Err(AnalysisError::BlowupDepthExceeded(0));
    }
    let tol = config.tol_f64().max(1e-10);
    let vf2 = if x0.abs() > tol || y0.abs() > tol {
        translate_vf(&vf.p, &vf.q, &x0, &y0)
    } else {
        vf.clone()
    };

    let hull = newton_polygon(&vf2, tol);
    let Some(seg) = gamma_1(&hull) else {
        return Ok(BlowupResult {
            trajectories: Vec::new(),
            sectors: Vec::new(),
            pb_index: 0,
            blowup_log: vec!["Empty Newton polygon.".to_owned()],
        });
    };
    let q = quasi_degree(seg);
    let mut ctx = BlowupCtx::new(config);
    if x0.abs() > tol || y0.abs() > tol {
        ctx.state.log.push(format!(
            "Translated ({x0:.6}, {y0:.6}) to origin: {}",
            format_blowup_vf(&vf2)
        ));
    }
    ctx.state.log.push(format!(
        "Newton polygon: {hull:?}, GAMMA_1 = {seg:?}, [alpha, beta, d] = [{}, {}, {}]",
        q.alpha, q.beta, q.d
    ));

    // 1. Positive x-direction
    let z_pos = blow_upx(&vf2, q, 1);
    ctx.state.log.push(format!(
        "1. Positive x blow-up: {}",
        format_blowup_vf(&z_pos.vf)
    ));
    sing_eigenv(
        &z_pos,
        1,
        1,
        vec![BlowupStep {
            x0,
            y0,
            c1: 1.0,
            c2: 1.0,
            d1: q.alpha as i32,
            d2: 0,
            d3: q.beta as i32,
            d4: 1,
            d: q.d as i32,
        }],
        1,
        &mut ctx,
    )?;

    // 2. Negative x-direction
    let z_neg = blow_upx(&vf2, q, -1);
    ctx.state.log.push(format!(
        "2. Negative x blow-up: {}",
        format_blowup_vf(&z_neg.vf)
    ));
    sing_eigenv(
        &z_neg,
        -1,
        1,
        vec![BlowupStep {
            x0,
            y0,
            c1: -1.0,
            c2: 1.0,
            d1: q.alpha as i32,
            d2: 0,
            d3: q.beta as i32,
            d4: 1,
            d: q.d as i32,
        }],
        -1,
        &mut ctx,
    )?;
    let mut state = ctx.state;

    // 3 & 4. Positive & negative y-directions if not star-like and g1[0].x > -1
    if seg.0 .0 > -1 && z_neg.tg.coeffs().iter().any(|c| c.abs() > tol) {
        state.man_y_pos = blowing_up_y_top(
            &vf2,
            q,
            1,
            BlowupStep {
                x0,
                y0,
                c1: 1.0,
                c2: 1.0,
                d1: 1,
                d2: q.alpha as i32,
                d3: 0,
                d4: q.beta as i32,
                d: q.d as i32,
            },
            config,
        )?;
        if let Some(ref m) = state.man_y_pos {
            state.log.push(format!(
                "3. Positive y blow-up: stype={}, sep={}",
                m.stype,
                format_poly1_f64(&m.sep, "t")
            ));
        }
        state.man_y_neg = blowing_up_y_top(
            &vf2,
            q,
            -1,
            BlowupStep {
                x0,
                y0,
                c1: 1.0,
                c2: -1.0,
                d1: 1,
                d2: q.alpha as i32,
                d3: 0,
                d4: q.beta as i32,
                d: q.d as i32,
            },
            config,
        )?;
        if let Some(ref m) = state.man_y_neg {
            state.log.push(format!(
                "4. Negative y blow-up: stype={}, sep={}",
                m.stype,
                format_poly1_f64(&m.sep, "t")
            ));
        }
    }

    // Order counterclockwise matching append_trajectors in blowup.mpl:
    // Y-, X+, Y+, X-
    let mut raw_all = Vec::new();
    if let Some(m) = state.man_y_neg {
        raw_all.push(m);
    }
    raw_all.extend(state.man_x_pos);
    if let Some(m) = state.man_y_pos {
        raw_all.push(m);
    }
    raw_all.extend(state.man_x_neg);

    let trajectories: Vec<BlowupTrajectory> = raw_all
        .into_iter()
        .map(|r| BlowupTrajectory {
            steps: r.steps,
            point: r.point,
            matrix: r.matrix,
            local_vf: r.local_vf,
            sep: r.sep,
            stype: r.stype,
        })
        .collect();

    let (sectors, pb_index) = if state.star_like && trajectories.is_empty() {
        (Vec::new(), 1)
    } else {
        classify_sectors_and_index(&trajectories)
    };

    Ok(BlowupResult {
        trajectories,
        sectors,
        pb_index,
        blowup_log: state.log,
    })
}

/// Convenience helper returning a `Singularity::NonElementary` populated by [`blow_up_singularity`].
pub fn analyze_non_elementary(
    vf: &Vf2<f64>,
    x0: f64,
    y0: f64,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    let res = blow_up_singularity(vf, x0, y0, config)?;
    Ok(Singularity::NonElementary {
        x0,
        y0,
        epsilon: config.epsilon,
        trajectories: res.trajectories,
        sectors: res.sectors,
        pb_index: res.pb_index,
        chart,
        details: Box::new(SingularityDetails {
            blowup_log: res.blowup_log,
            ..SingularityDetails::default()
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_roots_sorted_f64_scales_residual_tol_with_small_coeffs() {
        // 1e-9 * (1 + v^2)^2 = 1e-9 * (1 + 2v^2 + v^4) has NO real roots,
        // yet has a critical point at v = 0 with value 1e-9.
        let poly = Poly1::from_dense(vec![1e-9, 0.0, 2e-9, 0.0, 1e-9]);
        let cfg = StudyConfig {
            precision: 12,
            ..StudyConfig::default()
        };
        let roots = real_roots_sorted_f64(&poly, cfg.tol_f64(), 1, &cfg).unwrap();
        assert!(
            roots.is_empty(),
            "expected no spurious roots, got {roots:?}"
        );
    }

    #[test]
    fn blow_up_singularity_is_scale_invariant_for_small_coeffs() {
        let p = Poly2::from_terms(vec![(2, 0, 1.0)]);
        let q = Poly2::from_terms(vec![(1, 1, 1.0)]);
        let vf = Vf2 { p, q };
        let scale = 1e-9_f64;
        let vf_scaled = Vf2 {
            p: vf.p.scale(&scale),
            q: vf.q.scale(&scale),
        };
        let cfg = StudyConfig {
            precision: 12,
            ..StudyConfig::default()
        };

        let r1 = blow_up_singularity(&vf, 0.0, 0.0, &cfg).unwrap();
        let r2 = blow_up_singularity(&vf_scaled, 0.0, 0.0, &cfg).unwrap();
        assert_eq!(r1.sectors, r2.sectors);
        assert_eq!(r1.pb_index, r2.pb_index);
        assert_eq!(r1.trajectories.len(), r2.trajectories.len());
    }
}
