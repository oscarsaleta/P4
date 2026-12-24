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

/// Interpolate the zero crossing along an edge `(p0, v0) -> (p1, v1)`.
fn interp_edge(p0: [f64; 2], v0: f64, p1: [f64; 2], v1: f64) -> [f64; 2] {
    let denom = v1 - v0;
    let t = if denom.is_finite() && denom.abs() > 1e-30 {
        (-v0 / denom).clamp(0.0, 1.0)
    } else {
        0.5
    };
    [p0[0] + t * (p1[0] - p0[0]), p0[1] + t * (p1[1] - p0[1])]
}

/// Project a point onto `F = 0` along the exact gradient `∇F`, staying inside `[x0, x1] × [y0, y1]`.
fn newton_project(
    mut p: [f64; 2],
    bounds: [f64; 4],
    eval_fg: &dyn Fn(f64, f64) -> (f64, f64, f64),
    iters: usize,
    tol: f64,
) -> [f64; 2] {
    let [x0, x1, y0, y1] = bounds;
    let pad_x = 0.05 * (x1 - x0);
    let pad_y = 0.05 * (y1 - y0);
    for _ in 0..iters {
        let (f, gx, gy) = eval_fg(p[0], p[1]);
        if !f.is_finite() || !gx.is_finite() || !gy.is_finite() {
            break;
        }
        if f.abs() <= tol {
            break;
        }
        let g2 = gx * gx + gy * gy;
        if g2 < 1e-24 {
            // Near a singular point (∇F = 0); stop without jumping wildly
            break;
        }
        let nx = p[0] - f * gx / g2;
        let ny = p[1] - f * gy / g2;
        if !nx.is_finite()
            || !ny.is_finite()
            || nx < x0 - pad_x
            || nx > x1 + pad_x
            || ny < y0 - pad_y
            || ny > y1 + pad_y
        {
            break;
        }
        let (nf, _, _) = eval_fg(nx, ny);
        if nf.is_finite() && nf.abs() < f.abs() {
            p = [nx, ny];
        } else {
            break;
        }
    }
    p
}

/// Quantize a 2D point for segment endpoint stitching.
fn quantize(p: [f64; 2], scale: f64) -> (i64, i64) {
    ((p[0] * scale).round() as i64, (p[1] * scale).round() as i64)
}

/// Stitch unordered line segments into connected polylines.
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
            let key = quantize(tail, scale);
            let next = adj
                .get(&key)
                .and_then(|list| list.iter().copied().find(|(idx, _)| !used[*idx]));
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
        loop {
            let key = quantize(head, scale);
            let next = adj
                .get(&key)
                .and_then(|list| list.iter().copied().find(|(idx, _)| !used[*idx]));
            let Some((idx, reversed)) = next else {
                break;
            };
            used[idx] = true;
            let (a, b) = segments[idx];
            let prev = if reversed { a } else { b };
            head_ext.push(prev);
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

/// Core adaptive quadtree + Marching Squares tracer parameterized by `(F, ∂F/∂x, ∂F/∂y)`.
fn trace_generic(
    eval_fg: &dyn Fn(f64, f64) -> (f64, f64, f64),
    cfg: &TraceConfig,
) -> Result<Vec<Vec<[f64; 2]>>, CurvesError> {
    cfg.validate()?;
    let n0 = 1usize << cfg.initial_depth;
    let dx0 = (cfg.x_max - cfg.x_min) / (n0 as f64);
    let dy0 = (cfg.y_max - cfg.y_min) / (n0 as f64);
    let min_dim = (cfg.x_max - cfg.x_min).min(cfg.y_max - cfg.y_min);
    let min_cell = min_dim / ((1usize << cfg.max_depth) as f64);

    let mut stack: Vec<(f64, f64, f64, f64, usize)> = Vec::with_capacity(n0 * n0);
    for ix in 0..n0 {
        let x0 = cfg.x_min + (ix as f64) * dx0;
        let x1 = if ix + 1 == n0 { cfg.x_max } else { x0 + dx0 };
        for iy in 0..n0 {
            let y0 = cfg.y_min + (iy as f64) * dy0;
            let y1 = if iy + 1 == n0 { cfg.y_max } else { y0 + dy0 };
            stack.push((x0, x1, y0, y1, cfg.initial_depth));
        }
    }

    let mut segments: Vec<([f64; 2], [f64; 2])> = Vec::new();
    let max_segments = (cfg.max_points / 2).max(1);
    let mut visited_nodes = 0usize;
    let max_nodes = 200_000usize;

    while let Some((x0, x1, y0, y1, depth)) = stack.pop() {
        visited_nodes += 1;
        if visited_nodes > max_nodes || segments.len() >= max_segments {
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
            fc.is_finite() && fc.abs() <= diag * diag * 2.0 && grad_mag < 0.25 * diag;

        if depth < cfg.max_depth && (has_crossing || center_crossing || near_curve || near_singular)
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

        if !has_crossing {
            continue;
        }

        let e_bot = interp_edge([x0, y0], v00, [x1, y0], v10);
        let e_right = interp_edge([x1, y0], v10, [x1, y1], v11);
        let e_top = interp_edge([x0, y1], v01, [x1, y1], v11);
        let e_left = interp_edge([x0, y0], v00, [x0, y1], v01);
        let bounds = [x0, x1, y0, y1];
        let proj = |p: [f64; 2]| newton_project(p, bounds, eval_fg, cfg.newton_iters, cfg.tol);

        let push_seg = |segs: &mut Vec<([f64; 2], [f64; 2])>, a: [f64; 2], b: [f64; 2]| {
            let pa = proj(a);
            let pb = proj(b);
            if (pa[0] - pb[0]).hypot(pa[1] - pb[1]) > 1e-12 {
                segs.push((pa, pb));
            }
        };

        match case {
            1 | 14 => push_seg(&mut segments, e_left, e_bot),
            2 | 13 => push_seg(&mut segments, e_bot, e_right),
            3 | 12 => push_seg(&mut segments, e_left, e_right),
            4 | 11 => push_seg(&mut segments, e_right, e_top),
            6 | 9 => push_seg(&mut segments, e_bot, e_top),
            7 | 8 => push_seg(&mut segments, e_left, e_top),
            5 => {
                // Asymptotic decider using center sign
                if fc >= 0.0 {
                    push_seg(&mut segments, e_left, e_top);
                    push_seg(&mut segments, e_bot, e_right);
                } else {
                    push_seg(&mut segments, e_left, e_bot);
                    push_seg(&mut segments, e_right, e_top);
                }
            }
            10 => {
                if fc >= 0.0 {
                    push_seg(&mut segments, e_left, e_bot);
                    push_seg(&mut segments, e_right, e_top);
                } else {
                    push_seg(&mut segments, e_left, e_top);
                    push_seg(&mut segments, e_bot, e_right);
                }
            }
            _ => {}
        }
    }

    Ok(stitch_segments(segments, min_cell * 1e-3))
}

/// Trace `F(x, y) = 0` directly for an `f64` bivariate polynomial.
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
    let eval_fg = |x: f64, y: f64| (norm.eval(&x, &y), fx.eval(&x, &y), fy.eval(&x, &y));
    trace_generic(&eval_fg, cfg)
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
    trace_generic(&eval_fg, cfg)
}
