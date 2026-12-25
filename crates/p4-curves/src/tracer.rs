//! Adaptive quadtree + Marching Squares + exact-gradient Newton projection
//! implicit curve tracer for `F(x, y) = 0` and PL cylinder `G(r, cos θ, sin θ) = 0`.
//!
//! Replaces Maple's `plots[implicitplot]` IPC (`src-mpl/p4gcf.mpl`).

use std::collections::HashMap;

use dashu_ratio::RBig;
use p4_poly::gcd::square_free_poly2_rbig;
use p4_poly::{Poly2, Poly3};

use crate::CurvesError;

/// Bounding box and accuracy parameters for implicit curve tracing.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceConfig {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    /// Minimum subdivision depth (`2^initial_depth` cells per side).
    pub initial_depth: usize,
    /// Maximum adaptive quadtree depth.
    pub max_depth: usize,
    /// Hard cap on emitted polyline vertices.
    pub max_points: usize,
    /// Maximum Newton projection iterations per vertex.
    pub newton_iters: usize,
    /// Target residual tolerance `|F(x, y)|`.
    pub tol: f64,
}

impl Default for TraceConfig {
    fn default() -> Self {
        Self {
            x_min: -1.0,
            x_max: 1.0,
            y_min: -1.0,
            y_max: 1.0,
            initial_depth: 4,
            max_depth: 7,
            max_points: 20_000,
            newton_iters: 8,
            tol: 1e-9,
        }
    }
}

impl TraceConfig {
    pub fn with_bounds(x_min: f64, x_max: f64, y_min: f64, y_max: f64) -> Self {
        Self {
            x_min,
            x_max,
            y_min,
            y_max,
            ..Self::default()
        }
    }

    fn validate(&self) -> Result<(), CurvesError> {
        if !self.x_min.is_finite()
            || !self.x_max.is_finite()
            || !self.y_min.is_finite()
            || !self.y_max.is_finite()
        {
            return Err(CurvesError::InvalidConfig("bounds must be finite".into()));
        }
        if self.x_max <= self.x_min || self.y_max <= self.y_min {
            return Err(CurvesError::InvalidConfig(
                "max bounds must exceed min bounds".into(),
            ));
        }
        if self.initial_depth > 8 || self.max_depth < self.initial_depth || self.max_depth > 12 {
            return Err(CurvesError::InvalidConfig(
                "depths must satisfy initial_depth <= 8 and initial_depth <= max_depth <= 12"
                    .into(),
            ));
        }
        if !self.tol.is_finite() || self.tol <= 0.0 {
            return Err(CurvesError::InvalidConfig(
                "tolerance must be finite and positive".into(),
            ));
        }
        Ok(())
    }
}

/// Refine a zero crossing along the canonically oriented segment `(p0, v0) -> (p1, v1)`
/// using 1D safeguarded Newton–bisection, guaranteeing bit-for-bit identical endpoints
/// across shared Marching Squares cell edges.
fn refine_edge_root<F>(
    p0: [f64; 2],
    v0: f64,
    p1: [f64; 2],
    v1: f64,
    eval_fg: F,
    tol: f64,
) -> [f64; 2]
where
    F: Fn(f64, f64) -> (f64, f64, f64),
{
    if v0 == 0.0 {
        return p0;
    }
    if v1 == 0.0 {
        return p1;
    }
    let dx = p1[0] - p0[0];
    let dy = p1[1] - p0[1];
    let denom = v1 - v0;
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut f_lo = v0;
    let mut t = if denom.is_finite() && denom.abs() > 1e-30 {
        (-v0 / denom).clamp(0.0, 1.0)
    } else {
        0.5
    };
    for _ in 0..24 {
        let x = p0[0] + t * dx;
        let y = p0[1] + t * dy;
        let (f, gx, gy) = eval_fg(x, y);
        if !f.is_finite() || f.abs() <= tol || (hi - lo) <= 1e-12 {
            break;
        }
        if (f_lo > 0.0) == (f > 0.0) {
            lo = t;
            f_lo = f;
        } else {
            hi = t;
        }
        let df_dt = gx * dx + gy * dy;
        let newton = if df_dt.is_finite() && df_dt.abs() > 1e-24 {
            t - f / df_dt
        } else {
            f64::NAN
        };
        t = if newton.is_finite() && newton > lo && newton < hi {
            newton
        } else {
            0.5 * (lo + hi)
        };
    }
    [p0[0] + t * dx, p0[1] + t * dy]
}

/// Quantize a 2D point for segment endpoint stitching.
fn quantize(p: [f64; 2], scale: f64) -> (i64, i64) {
    ((p[0] * scale).round() as i64, (p[1] * scale).round() as i64)
}

/// Local topological classification of a curve singularity `F = 0, ∇F = 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SingularPointKind {
    Node,
    Cusp,
    Tacnode,
    Isolated,
    HigherOrder,
}

/// Detected singular point on an implicit curve `F(x, y) = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SingularPoint {
    pub pos: [f64; 2],
    pub kind: SingularPointKind,
    pub branch_count: usize,
}

/// Exact value, gradient, and Hessian `(F, Fx, Fy, Fxx, Fxy, Fyy)`.
type Jet2 = (f64, f64, f64, f64, f64, f64);

/// Stitch unordered line segments into connected polylines, preferring maximum
/// tangent continuity `dot(prev_dir, next_dir)` at multi-way junctions.
fn stitch_segments(segments: Vec<([f64; 2], [f64; 2])>, cell_eps: f64) -> Vec<Vec<[f64; 2]>> {
    if segments.is_empty() {
        return Vec::new();
    }
    let scale = (1.0 / cell_eps.max(1e-9)).min(1e9);
    let n = segments.len();
    let mut used = vec![false; n];
    let mut adj: HashMap<(i64, i64), Vec<(usize, bool)>> = HashMap::with_capacity(n * 2);

    for (idx, (a, b)) in segments.iter().enumerate() {
        adj.entry(quantize(*a, scale))
            .or_default()
            .push((idx, false));
        adj.entry(quantize(*b, scale))
            .or_default()
            .push((idx, true));
    }

    let pick_best = |list: &[(usize, bool)],
                     used: &[bool],
                     cur: [f64; 2],
                     prev_dir: Option<[f64; 2]>|
     -> Option<(usize, bool)> {
        let mut best: Option<(f64, usize, bool)> = None;
        for &(idx, reversed) in list {
            if used[idx] {
                continue;
            }
            let (a, b) = segments[idx];
            let next = if reversed { a } else { b };
            let score = if let Some([px, py]) = prev_dir {
                let dx = next[0] - cur[0];
                let dy = next[1] - cur[1];
                let len = dx.hypot(dy);
                if len > 1e-15 {
                    (dx * px + dy * py) / len
                } else {
                    0.0
                }
            } else {
                1.0
            };
            if best.map_or(true, |(bs, _, _)| score > bs) {
                best = Some((score, idx, reversed));
            }
        }
        best.map(|(_, idx, rev)| (idx, rev))
    };

    let mut polylines = Vec::new();
    for start in 0..n {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (sa, sb) = segments[start];
        let mut chain = vec![sa, sb];

        // Extend forward from tail
        while let Some(&tail) = chain.last() {
            let prev_dir = if chain.len() >= 2 {
                let p = chain[chain.len() - 2];
                let dx = tail[0] - p[0];
                let dy = tail[1] - p[1];
                let len = dx.hypot(dy);
                (len > 1e-15).then_some([dx / len, dy / len])
            } else {
                None
            };
            let key = quantize(tail, scale);
            let next = adj
                .get(&key)
                .and_then(|list| pick_best(list, &used, tail, prev_dir));
            let Some((idx, reversed)) = next else {
                break;
            };
            used[idx] = true;
            let (a, b) = segments[idx];
            chain.push(if reversed { a } else { b });
        }

        // Extend backward from head
        let mut head_ext = Vec::new();
        let mut head = chain[0];
        let mut prev_next = chain[1];
        loop {
            let dx = head[0] - prev_next[0];
            let dy = head[1] - prev_next[1];
            let len = dx.hypot(dy);
            let prev_dir = (len > 1e-15).then_some([dx / len, dy / len]);
            let key = quantize(head, scale);
            let next = adj
                .get(&key)
                .and_then(|list| pick_best(list, &used, head, prev_dir));
            let Some((idx, reversed)) = next else {
                break;
            };
            used[idx] = true;
            let (a, b) = segments[idx];
            let prev = if reversed { a } else { b };
            head_ext.push(prev);
            prev_next = head;
            head = prev;
        }
        if !head_ext.is_empty() {
            head_ext.reverse();
            head_ext.append(&mut chain);
            chain = head_ext;
        }
        polylines.push(chain);
    }
    polylines
}

/// Refine a candidate singular point `F(p) = 0, ∇F(p) = 0` using exact-Hessian 2D Newton
/// with damped Levenberg–Marquardt fallback for degenerate Hessians (cusps/tacnodes).
fn refine_singular_point(
    mut p: [f64; 2],
    eval_jet: &dyn Fn(f64, f64) -> Jet2,
    bounds: [f64; 4],
) -> Option<[f64; 2]> {
    let [x0, x1, y0, y1] = bounds;
    let pad_x = 0.05 * (x1 - x0);
    let pad_y = 0.05 * (y1 - y0);
    let mut lambda = 1e-6_f64;

    for _ in 0..32 {
        let (f, fx, fy, fxx, fxy, fyy) = eval_jet(p[0], p[1]);
        if !f.is_finite()
            || !fx.is_finite()
            || !fy.is_finite()
            || !fxx.is_finite()
            || !fxy.is_finite()
            || !fyy.is_finite()
        {
            return None;
        }
        let cost = f * f + fx * fx + fy * fy;
        if cost < 1e-24 {
            break;
        }

        // First try pure 2D Hessian Newton on ∇F = 0 when well-conditioned
        let det = fxx * fyy - fxy * fxy;
        let mut accepted = false;
        if det.abs() > 1e-10 * (fxx.abs() + fyy.abs() + fxy.abs() + 1.0) {
            let dx = -(fyy * fx - fxy * fy) / det;
            let dy = -(-fxy * fx + fxx * fy) / det;
            if dx.is_finite() && dy.is_finite() {
                let np = [p[0] + dx, p[1] + dy];
                let (nf, nfx, nfy, _, _, _) = eval_jet(np[0], np[1]);
                let ncost = nf * nf + nfx * nfx + nfy * nfy;
                if ncost.is_finite() && ncost < cost {
                    p = np;
                    lambda = (lambda * 0.5).max(1e-12);
                    accepted = true;
                }
            }
        }
        if !accepted {
            // Damped Levenberg–Marquardt step on residual r = [F, Fx, Fy]
            let h00 = fx * fx + fxx * fxx + fxy * fxy + lambda;
            let h01 = fx * fy + fxx * fxy + fxy * fyy;
            let h11 = fy * fy + fxy * fxy + fyy * fyy + lambda;
            let g0 = fx * f + fxx * fx + fxy * fy;
            let g1 = fy * f + fxy * fx + fyy * fy;
            let hdet = h00 * h11 - h01 * h01;
            if !hdet.is_finite() || hdet.abs() < 1e-30 {
                break;
            }
            let dx = -(h11 * g0 - h01 * g1) / hdet;
            let dy = -(-h01 * g0 + h00 * g1) / hdet;
            if !dx.is_finite() || !dy.is_finite() {
                break;
            }
            let np = [p[0] + dx, p[1] + dy];
            let (nf, nfx, nfy, _, _, _) = eval_jet(np[0], np[1]);
            let ncost = nf * nf + nfx * nfx + nfy * nfy;
            if ncost.is_finite() && ncost < cost {
                p = np;
                lambda = (lambda * 0.3).max(1e-12);
            } else {
                lambda *= 10.0;
                if lambda > 1e12 {
                    break;
                }
            }
        }
    }

    if p[0] < x0 - pad_x || p[0] > x1 + pad_x || p[1] < y0 - pad_y || p[1] > y1 + pad_y {
        return None;
    }
    let (f, fx, fy, _, _, _) = eval_jet(p[0], p[1]);
    let gnorm = fx.hypot(fy);
    if f.is_finite() && gnorm.is_finite() && f.abs() < 1e-7 && gnorm < 1e-5 {
        Some(p)
    } else {
        None
    }
}

struct BranchExit {
    theta: f64,
    pos: [f64; 2],
    /// Unit tangent pointing outward from the singular point.
    tangent: [f64; 2],
    /// Vector curvature `κ_vec = -(Fxx tx^2 + 2 Fxy tx ty + Fyy ty^2) / ||∇F||^2 * ∇F`.
    curvature_vec: [f64; 2],
}

/// Resolve branches around a singular point `ps` on exclusion circle `|p - ps| = r_s`.
/// Returns `(kind, exits, paired_polylines)`.
fn resolve_singular_disk(
    ps: [f64; 2],
    r_s: f64,
    eval_jet: &dyn Fn(f64, f64) -> Jet2,
) -> (SingularPointKind, Vec<BranchExit>, Vec<Vec<[f64; 2]>>) {
    const N_ANGLES: usize = 512;
    let dth = std::f64::consts::TAU / (N_ANGLES as f64);
    let f_at_angle = |th: f64| {
        let (s, c) = th.sin_cos();
        eval_jet(ps[0] + r_s * c, ps[1] + r_s * s).0
    };

    let mut vals = [0.0_f64; N_ANGLES];
    for (i, v) in vals.iter_mut().enumerate() {
        *v = f_at_angle((i as f64) * dth);
    }

    let mut exits: Vec<BranchExit> = Vec::new();
    for i in 0..N_ANGLES {
        let j = (i + 1) % N_ANGLES;
        let v0 = vals[i];
        let v1 = vals[j];
        if !v0.is_finite() || !v1.is_finite() {
            continue;
        }
        let bracket = if v0 * v1 < 0.0 {
            Some(((i as f64) * dth, (i as f64 + 1.0) * dth))
        } else if v0.abs() <= 1e-13 {
            Some(((i as f64) * dth, (i as f64) * dth))
        } else {
            None
        };
        let Some((mut lo, mut hi)) = bracket else {
            continue;
        };
        let mut th = 0.5 * (lo + hi);
        if hi > lo {
            let flo = f_at_angle(lo);
            for _ in 0..32 {
                th = 0.5 * (lo + hi);
                let fm = f_at_angle(th);
                if !fm.is_finite() || fm.abs() <= 1e-13 || (hi - lo) <= 1e-12 {
                    break;
                }
                if (flo > 0.0) == (fm > 0.0) {
                    lo = th;
                } else {
                    hi = th;
                }
            }
            th = 0.5 * (lo + hi);
        }
        let (si, co) = th.sin_cos();
        let pos = [ps[0] + r_s * co, ps[1] + r_s * si];
        if exits
            .iter()
            .any(|e| (e.pos[0] - pos[0]).hypot(e.pos[1] - pos[1]) < r_s * 1e-4)
        {
            continue;
        }
        let (_, fx, fy, fxx, fxy, fyy) = eval_jet(pos[0], pos[1]);
        let g2 = fx * fx + fy * fy;
        let gnorm = g2.sqrt();
        if !gnorm.is_finite() || gnorm < 1e-15 {
            continue;
        }
        let mut tx = -fy / gnorm;
        let mut ty = fx / gnorm;
        if tx * co + ty * si < 0.0 {
            tx = -tx;
            ty = -ty;
        }
        let q_form = fxx * tx * tx + 2.0 * fxy * tx * ty + fyy * ty * ty;
        let scale = -q_form / g2;
        let curvature_vec = if scale.is_finite() {
            [scale * fx, scale * fy]
        } else {
            [0.0, 0.0]
        };
        exits.push(BranchExit {
            theta: th,
            pos,
            tangent: [tx, ty],
            curvature_vec,
        });
    }

    let kind = match exits.len() {
        0 => SingularPointKind::Isolated,
        2 => {
            let dot = exits[0].tangent[0] * exits[1].tangent[0]
                + exits[0].tangent[1] * exits[1].tangent[1];
            if dot > 0.7 {
                SingularPointKind::Cusp
            } else {
                SingularPointKind::HigherOrder
            }
        }
        4 => {
            let mut has_parallel_pair = false;
            for i in 0..4 {
                for j in (i + 1)..4 {
                    let dot = exits[i].tangent[0] * exits[j].tangent[0]
                        + exits[i].tangent[1] * exits[j].tangent[1];
                    if dot > 0.92 {
                        has_parallel_pair = true;
                    }
                }
            }
            if has_parallel_pair {
                SingularPointKind::Tacnode
            } else {
                SingularPointKind::Node
            }
        }
        _ => SingularPointKind::HigherOrder,
    };

    let trace_inward = |exit: &BranchExit| -> Vec<[f64; 2]> {
        const STEPS: usize = 6;
        let mut pts = Vec::with_capacity(STEPS + 1);
        pts.push(exit.pos);
        let mut cur_th = exit.theta;
        for step in 1..STEPS {
            let r = r_s * ((STEPS - step) as f64) / (STEPS as f64);
            let mut th = cur_th;
            for _ in 0..8 {
                let (s, c) = th.sin_cos();
                let x = ps[0] + r * c;
                let y = ps[1] + r * s;
                let (f, fx, fy, _, _, _) = eval_jet(x, y);
                let df_dth = r * (-fx * s + fy * c);
                if !f.is_finite() || !df_dth.is_finite() || df_dth.abs() < 1e-18 {
                    break;
                }
                let d = (-f / df_dth).clamp(-0.08, 0.08);
                th += d;
                if f.abs() <= 1e-12 {
                    break;
                }
            }
            cur_th = th;
            let (s, c) = th.sin_cos();
            pts.push([ps[0] + r * c, ps[1] + r * s]);
        }
        pts.push(ps);
        pts
    };

    let inward_traces: Vec<Vec<[f64; 2]>> = exits.iter().map(trace_inward).collect();

    let mut paired = vec![false; exits.len()];
    let mut polylines: Vec<Vec<[f64; 2]>> = Vec::new();
    if exits.len() == 2 {
        let mut line = inward_traces[0].clone();
        let mut other = inward_traces[1].clone();
        other.reverse();
        line.extend(other.into_iter().skip(1));
        polylines.push(line);
        paired[0] = true;
        paired[1] = true;
    } else if exits.len() >= 4 {
        loop {
            let mut best: Option<(f64, usize, usize)> = None;
            for i in 0..exits.len() {
                if paired[i] {
                    continue;
                }
                for j in (i + 1)..exits.len() {
                    if paired[j] {
                        continue;
                    }
                    let t_dot = exits[i].tangent[0] * exits[j].tangent[0]
                        + exits[i].tangent[1] * exits[j].tangent[1];
                    if t_dot >= -0.3 {
                        continue;
                    }
                    let ki = exits[i].curvature_vec;
                    let kj = exits[j].curvature_vec;
                    let k_diff = (ki[0] - kj[0]).hypot(ki[1] - kj[1]);
                    let k_norm = 1.0 + ki[0].hypot(ki[1]) + kj[0].hypot(kj[1]);
                    let cost = (1.0 + t_dot) + 0.25 * (k_diff / k_norm);
                    if best.map_or(true, |(bc, _, _)| cost < bc) {
                        best = Some((cost, i, j));
                    }
                }
            }
            let Some((_, i, j)) = best else {
                break;
            };
            paired[i] = true;
            paired[j] = true;
            let mut line = inward_traces[i].clone();
            let mut other = inward_traces[j].clone();
            other.reverse();
            line.extend(other.into_iter().skip(1));
            polylines.push(line);
        }
    }

    for (i, is_paired) in paired.into_iter().enumerate() {
        if !is_paired {
            polylines.push(inward_traces[i].clone());
        }
    }

    (kind, exits, polylines)
}

/// Splice exterior stitched polylines with pre-resolved singular-disk branch polylines
/// wherever their endpoints coincide within `snap_eps`.
fn splice_polylines(mut lines: Vec<Vec<[f64; 2]>>, snap_eps: f64) -> Vec<Vec<[f64; 2]>> {
    let eps2 = snap_eps * snap_eps;
    let mut changed = true;
    let mut guard = 0usize;
    while changed && guard < 10_000 {
        changed = false;
        guard += 1;
        'outer: for i in 0..lines.len() {
            if lines[i].len() < 2 {
                continue;
            }
            let (ai, bi) = (lines[i][0], lines[i][lines[i].len() - 1]);
            for j in (i + 1)..lines.len() {
                if lines[j].len() < 2 {
                    continue;
                }
                let (aj, bj) = (lines[j][0], lines[j][lines[j].len() - 1]);
                let d2 = |p: [f64; 2], q: [f64; 2]| {
                    (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1])
                };
                if d2(bi, aj) <= eps2 {
                    let tail = lines.remove(j);
                    lines[i].extend(tail.into_iter().skip(1));
                    changed = true;
                    break 'outer;
                }
                if d2(bi, bj) <= eps2 {
                    let mut tail = lines.remove(j);
                    tail.reverse();
                    lines[i].extend(tail.into_iter().skip(1));
                    changed = true;
                    break 'outer;
                }
                if d2(ai, bj) <= eps2 {
                    let mut head = lines.remove(j);
                    let tail = std::mem::take(&mut lines[i]);
                    head.extend(tail.into_iter().skip(1));
                    lines[i] = head;
                    changed = true;
                    break 'outer;
                }
                if d2(ai, aj) <= eps2 {
                    let mut head = lines.remove(j);
                    head.reverse();
                    let tail = std::mem::take(&mut lines[i]);
                    head.extend(tail.into_iter().skip(1));
                    lines[i] = head;
                    changed = true;
                    break 'outer;
                }
            }
        }
    }
    lines
}

type TraceResult = (Vec<Vec<[f64; 2]>>, Vec<SingularPoint>);

/// Core adaptive quadtree + Marching Squares tracer parameterized by `(F, ∂F/∂x, ∂F/∂y)`,
/// with optional exact-Hessian singular-point branch resolution.
fn trace_generic(
    eval_fg: &(dyn Fn(f64, f64) -> (f64, f64, f64) + Sync),
    eval_jet: Option<&dyn Fn(f64, f64) -> Jet2>,
    cfg: &TraceConfig,
) -> Result<TraceResult, CurvesError> {
    cfg.validate()?;
    let n0 = 1usize << cfg.initial_depth;
    let dx0 = (cfg.x_max - cfg.x_min) / (n0 as f64);
    let dy0 = (cfg.y_max - cfg.y_min) / (n0 as f64);
    let min_dim = (cfg.x_max - cfg.x_min).min(cfg.y_max - cfg.y_min);
    let min_cell = min_dim / ((1usize << cfg.max_depth) as f64);

    let mut roots: Vec<(f64, f64, f64, f64, usize)> = Vec::with_capacity(n0 * n0);
    for ix in 0..n0 {
        let x0 = cfg.x_min + (ix as f64) * dx0;
        let x1 = if ix + 1 == n0 { cfg.x_max } else { x0 + dx0 };
        for iy in 0..n0 {
            let y0 = cfg.y_min + (iy as f64) * dy0;
            let y1 = if iy + 1 == n0 { cfg.y_max } else { y0 + dy0 };
            roots.push((x0, x1, y0, y1, cfg.initial_depth));
        }
    }

    let max_segments = (cfg.max_points / 2).max(1);
    let max_nodes_per_root = (200_000usize / roots.len().max(1)).max(512);
    let has_jet = eval_jet.is_some();

    let trace_cell = |root: (f64, f64, f64, f64, usize)| {
        let mut stack = vec![root];
        let mut cell_segs: Vec<([f64; 2], [f64; 2])> = Vec::new();
        let mut cell_sings: Vec<[f64; 2]> = Vec::new();
        let mut visited = 0usize;

        while let Some((x0, x1, y0, y1, depth)) = stack.pop() {
            visited += 1;
            if visited > max_nodes_per_root || cell_segs.len() >= max_segments {
                break;
            }
            let v00 = eval_fg(x0, y0).0;
            let v10 = eval_fg(x1, y0).0;
            let v11 = eval_fg(x1, y1).0;
            let v01 = eval_fg(x0, y1).0;
            if !v00.is_finite() || !v10.is_finite() || !v11.is_finite() || !v01.is_finite() {
                continue;
            }
            let (fc, gx, gy) = eval_fg(0.5 * (x0 + x1), 0.5 * (y0 + y1));
            let diag = (x1 - x0).hypot(y1 - y0);
            let grad_mag = gx.hypot(gy);

            let b0 = u8::from(v00 >= 0.0);
            let b1 = u8::from(v10 >= 0.0);
            let b2 = u8::from(v11 >= 0.0);
            let b3 = u8::from(v01 >= 0.0);
            let case = b0 | (b1 << 1) | (b2 << 2) | (b3 << 3);

            let has_crossing = case != 0 && case != 15;
            let center_crossing = fc.is_finite() && ((fc >= 0.0) != (v00 >= 0.0));
            let near_curve =
                fc.is_finite() && grad_mag.is_finite() && fc.abs() <= 0.8 * grad_mag * diag;
            let near_singular =
                fc.is_finite() && fc.abs() <= diag * diag * 2.0 && grad_mag < 0.5 * diag;

            if depth < cfg.max_depth
                && (has_crossing || center_crossing || near_curve || near_singular)
            {
                let xm = 0.5 * (x0 + x1);
                let ym = 0.5 * (y0 + y1);
                let nd = depth + 1;
                stack.push((x0, xm, y0, ym, nd));
                stack.push((xm, x1, y0, ym, nd));
                stack.push((x0, xm, ym, y1, nd));
                stack.push((xm, x1, ym, y1, nd));
                continue;
            }

            if has_jet
                && fc.is_finite()
                && fc.abs() <= diag * (grad_mag + 2.0 * diag)
                && grad_mag < 2.5 * diag
            {
                cell_sings.push([0.5 * (x0 + x1), 0.5 * (y0 + y1)]);
            }

            if !has_crossing {
                continue;
            }

            let e_bot = refine_edge_root([x0, y0], v00, [x1, y0], v10, eval_fg, cfg.tol);
            let e_right = refine_edge_root([x1, y0], v10, [x1, y1], v11, eval_fg, cfg.tol);
            let e_top = refine_edge_root([x0, y1], v01, [x1, y1], v11, eval_fg, cfg.tol);
            let e_left = refine_edge_root([x0, y0], v00, [x0, y1], v01, eval_fg, cfg.tol);

            let push_seg = |segs: &mut Vec<([f64; 2], [f64; 2])>, pa: [f64; 2], pb: [f64; 2]| {
                if (pa[0] - pb[0]).hypot(pa[1] - pb[1]) > 1e-12 {
                    segs.push((pa, pb));
                }
            };

            match case {
                1 | 14 => push_seg(&mut cell_segs, e_left, e_bot),
                2 | 13 => push_seg(&mut cell_segs, e_bot, e_right),
                3 | 12 => push_seg(&mut cell_segs, e_left, e_right),
                4 | 11 => push_seg(&mut cell_segs, e_right, e_top),
                6 | 9 => push_seg(&mut cell_segs, e_bot, e_top),
                7 | 8 => push_seg(&mut cell_segs, e_left, e_top),
                5 => {
                    if fc >= 0.0 {
                        push_seg(&mut cell_segs, e_left, e_top);
                        push_seg(&mut cell_segs, e_bot, e_right);
                    } else {
                        push_seg(&mut cell_segs, e_left, e_bot);
                        push_seg(&mut cell_segs, e_right, e_top);
                    }
                }
                10 => {
                    if fc >= 0.0 {
                        push_seg(&mut cell_segs, e_left, e_bot);
                        push_seg(&mut cell_segs, e_right, e_top);
                    } else {
                        push_seg(&mut cell_segs, e_left, e_top);
                        push_seg(&mut cell_segs, e_bot, e_right);
                    }
                }
                _ => {}
            }
        }
        (cell_segs, cell_sings)
    };

    #[cfg(feature = "parallel")]
    let batches: Vec<_> = {
        use rayon::prelude::*;
        roots.into_par_iter().map(trace_cell).collect()
    };
    #[cfg(not(feature = "parallel"))]
    let batches: Vec<_> = roots.into_iter().map(trace_cell).collect();

    let mut segments: Vec<([f64; 2], [f64; 2])> = Vec::new();
    let mut sing_candidates: Vec<[f64; 2]> = Vec::new();
    for (mut cs, mut cands) in batches {
        if segments.len() >= max_segments {
            break;
        }
        let rem = max_segments - segments.len();
        if cs.len() > rem {
            cs.truncate(rem);
        }
        segments.append(&mut cs);
        sing_candidates.append(&mut cands);
    }

    let Some(jet_fn) = eval_jet else {
        return Ok((stitch_segments(segments, min_cell * 1e-3), Vec::new()));
    };

    let cfg_bounds = [cfg.x_min, cfg.x_max, cfg.y_min, cfg.y_max];
    let mut sing_positions: Vec<[f64; 2]> = Vec::new();
    let dedup_eps = 2.5 * min_cell;
    for cand in sing_candidates {
        if let Some(sp) = refine_singular_point(cand, jet_fn, cfg_bounds) {
            if !sing_positions
                .iter()
                .any(|p| (p[0] - sp[0]).hypot(p[1] - sp[1]) < dedup_eps)
            {
                sing_positions.push(sp);
            }
        }
    }

    if sing_positions.is_empty() {
        return Ok((stitch_segments(segments, min_cell * 1e-3), Vec::new()));
    }

    let mut disks: Vec<([f64; 2], f64, Vec<BranchExit>)> = Vec::with_capacity(sing_positions.len());
    let mut singular_points: Vec<SingularPoint> = Vec::with_capacity(sing_positions.len());
    let mut resolved_lines: Vec<Vec<[f64; 2]>> = Vec::new();

    for (i, &ps) in sing_positions.iter().enumerate() {
        let mut nearest = f64::INFINITY;
        for (j, &other) in sing_positions.iter().enumerate() {
            if i != j {
                nearest = nearest.min((ps[0] - other[0]).hypot(ps[1] - other[1]));
            }
        }
        let r_s = (2.5 * min_cell).min(0.4 * nearest);
        if !r_s.is_finite() || r_s <= 1e-9 {
            continue;
        }
        let (kind, exits, mut branch_lines) = resolve_singular_disk(ps, r_s, jet_fn);
        singular_points.push(SingularPoint {
            pos: ps,
            kind,
            branch_count: exits.len(),
        });
        resolved_lines.append(&mut branch_lines);
        disks.push((ps, r_s, exits));
    }

    let snap_to_exit = |p: [f64; 2], exits: &[BranchExit]| -> [f64; 2] {
        let mut best_p = p;
        let mut best_d = f64::INFINITY;
        for e in exits {
            let d = (p[0] - e.pos[0]).hypot(p[1] - e.pos[1]);
            if d < best_d {
                best_d = d;
                best_p = e.pos;
            }
        }
        best_p
    };

    let mut filtered_segments: Vec<([f64; 2], [f64; 2])> = Vec::with_capacity(segments.len());
    for (mut a, mut b) in segments {
        let mut drop = false;
        for &(ps, r_s, ref exits) in &disks {
            let a_in = (a[0] - ps[0]).hypot(a[1] - ps[1]) < r_s;
            let b_in = (b[0] - ps[0]).hypot(b[1] - ps[1]) < r_s;
            if a_in && b_in {
                drop = true;
                break;
            }
            if a_in {
                a = snap_to_exit(a, exits);
            } else if b_in {
                b = snap_to_exit(b, exits);
            }
        }
        if !drop && (a[0] - b[0]).hypot(a[1] - b[1]) > 1e-12 {
            filtered_segments.push((a, b));
        }
    }

    let mut stitched = stitch_segments(filtered_segments, min_cell * 1e-3);
    stitched.append(&mut resolved_lines);
    let spliced = splice_polylines(stitched, min_cell * 1e-2);
    Ok((spliced, singular_points))
}

/// Detect singular self-intersections (`F = 0, ∇F = 0`) of an `f64` bivariate polynomial
/// inside `cfg` bounds.
pub fn find_singular_points_f64(
    f: &Poly2<f64>,
    cfg: &TraceConfig,
) -> Result<Vec<SingularPoint>, CurvesError> {
    if f.degree().unwrap_or(0) <= 1 {
        return Ok(Vec::new());
    }
    let max_c = f
        .terms()
        .iter()
        .filter(|(_, _, c)| c.is_finite())
        .map(|(_, _, c)| c.abs())
        .fold(0.0_f64, f64::max);
    if max_c == 0.0 || !max_c.is_finite() {
        return Ok(Vec::new());
    }
    let norm = f.scale(&(1.0 / max_c));
    let fx = norm.partial_x();
    let fy = norm.partial_y();
    let fxx = fx.partial_x();
    let fxy = fx.partial_y();
    let fyy = fy.partial_y();
    let eval_fg = |x: f64, y: f64| (norm.eval(&x, &y), fx.eval(&x, &y), fy.eval(&x, &y));
    let eval_jet = |x: f64, y: f64| {
        (
            norm.eval(&x, &y),
            fx.eval(&x, &y),
            fy.eval(&x, &y),
            fxx.eval(&x, &y),
            fxy.eval(&x, &y),
            fyy.eval(&x, &y),
        )
    };
    let (_, sings) = trace_generic(&eval_fg, Some(&eval_jet), cfg)?;
    Ok(sings)
}

/// Trace `F(x, y) = 0` directly for an `f64` bivariate polynomial, resolving branches
/// through nodal, cuspidal, and tacnodal singular points (`∇F = 0`).
pub fn trace_implicit_f64(
    f: &Poly2<f64>,
    cfg: &TraceConfig,
) -> Result<Vec<Vec<[f64; 2]>>, CurvesError> {
    if f.degree().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    let max_c = f
        .terms()
        .iter()
        .filter(|(_, _, c)| c.is_finite())
        .map(|(_, _, c)| c.abs())
        .fold(0.0_f64, f64::max);
    if max_c == 0.0 || !max_c.is_finite() {
        return Ok(Vec::new());
    }
    let norm = f.scale(&(1.0 / max_c));
    let fx = norm.partial_x();
    let fy = norm.partial_y();
    let fxx = fx.partial_x();
    let fxy = fx.partial_y();
    let fyy = fy.partial_y();
    let eval_fg = |x: f64, y: f64| (norm.eval(&x, &y), fx.eval(&x, &y), fy.eval(&x, &y));
    let eval_jet = |x: f64, y: f64| {
        (
            norm.eval(&x, &y),
            fx.eval(&x, &y),
            fy.eval(&x, &y),
            fxx.eval(&x, &y),
            fxy.eval(&x, &y),
            fyy.eval(&x, &y),
        )
    };
    let (lines, _) = trace_generic(&eval_fg, Some(&eval_jet), cfg)?;
    Ok(lines)
}

/// Trace `F(x, y) = 0` for an exact rational polynomial, first running exact
/// square-free decomposition so even-multiplicity factors (e.g. `(x - y)^2`) keep
/// their sign changes and trace cleanly.
pub fn trace_implicit_rbig(
    f: &Poly2<RBig>,
    cfg: &TraceConfig,
) -> Result<Vec<Vec<[f64; 2]>>, CurvesError> {
    if f.degree().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    let factors = square_free_poly2_rbig(f)?;
    let mut all_polylines = Vec::new();
    let mut remaining = cfg.max_points;
    for (fac, _) in factors {
        if remaining == 0 {
            break;
        }
        let mut sub_cfg = cfg.clone();
        sub_cfg.max_points = remaining;
        let fac_f = fac.to_f64();
        let mut lines = trace_implicit_f64(&fac_f, &sub_cfg)?;
        let used: usize = lines.iter().map(Vec::len).sum();
        remaining = remaining.saturating_sub(used);
        all_polylines.append(&mut lines);
    }
    Ok(all_polylines)
}

/// Trace a Poincaré–Lyapunov cylinder curve `G(r, cos θ, sin θ) = 0` on
/// `r ∈ [0, 1], θ ∈ [0, 2π]` returning polylines of `[r, theta]`.
pub fn trace_cylinder_f64(
    f: &Poly3<f64>,
    cfg: &TraceConfig,
) -> Result<Vec<Vec<[f64; 2]>>, CurvesError> {
    if f.degree().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    let max_c = f
        .terms()
        .iter()
        .filter(|(_, _, _, c)| c.is_finite())
        .map(|(_, _, _, c)| c.abs())
        .fold(0.0_f64, f64::max);
    if max_c == 0.0 || !max_c.is_finite() {
        return Ok(Vec::new());
    }
    let inv = 1.0 / max_c;
    let eval_fg = |r: f64, theta: f64| {
        let (si, co) = theta.sin_cos();
        let mut val = 0.0;
        let mut dr = 0.0;
        let mut dth = 0.0;
        for (er, ec, es, coeff) in f.terms() {
            let c_norm = coeff * inv;
            let rp = if *er == 0 { 1.0 } else { r.powi(*er as i32) };
            let cp = if *ec == 0 { 1.0 } else { co.powi(*ec as i32) };
            let sp = if *es == 0 { 1.0 } else { si.powi(*es as i32) };
            val += c_norm * rp * cp * sp;
            if *er >= 1 {
                dr += c_norm * (*er as f64) * r.powi((*er - 1) as i32) * cp * sp;
            }
            let dco = if *ec >= 1 {
                -(*ec as f64) * co.powi((*ec - 1) as i32) * si * sp
            } else {
                0.0
            };
            let dsi = if *es >= 1 {
                (*es as f64) * cp * si.powi((*es - 1) as i32) * co
            } else {
                0.0
            };
            dth += c_norm * rp * (dco + dsi);
        }
        (val, dr, dth)
    };
    trace_generic(&eval_fg, None, cfg).map(|(lines, _)| lines)
}
