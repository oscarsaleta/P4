//! One-click Jobard–Lefer style evenly-spaced Auto Portrait seeding and
//! candidate homoclinic / heteroclinic saddle-connection detection.

use std::collections::{HashMap, VecDeque};

use p4_analysis::Singularity;

use crate::charts::{
    chart_to_sphere, project_to_view, view_to_sphere, Compactification, SpherePoint, ViewMode,
};
use crate::integrator::IntParams;
use crate::orbits::{integrate_orbit, CompiledSystem, Orbit, OrbitPoint, StopReason};
use crate::piecewise::CrossingEvent;
use crate::separatrices::plot_all_separatrices;
use crate::separatrices::SeparatrixTrace;
use crate::OdeError;

/// Kind of detected candidate saddle connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionKind {
    Homoclinic,
    Heteroclinic,
}

impl ConnectionKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Homoclinic => "homoclinic",
            Self::Heteroclinic => "heteroclinic",
        }
    }
}

/// Candidate homoclinic or heteroclinic connection between two saddle separatrices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SaddleConnection {
    pub kind: ConnectionKind,
    pub from_sing: usize,
    pub to_sing: usize,
    pub min_distance: f64,
    pub alignment: f64,
    pub midpoint: SpherePoint,
}

/// Configuration for Jobard–Lefer style evenly-spaced Auto Portrait generation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoPortraitConfig {
    /// Minimum separation distance between newly seeded orbits in view coordinates.
    pub d_sep: f64,
    /// Stopping proximity distance when integrating candidate streamlines.
    pub d_test: f64,
    /// Maximum number of non-separatrix global orbits to add.
    pub max_orbits: usize,
    /// Distance threshold in normalized disc coordinates for saddle-connection detection.
    pub connection_tol: f64,
}

impl AutoPortraitConfig {
    pub fn for_view(view: ViewMode, density: Option<f64>) -> Self {
        let span = match view {
            ViewMode::Disc => 2.0,
            ViewMode::Plane {
                x_min,
                x_max,
                y_min,
                y_max,
            } => (x_max - x_min).abs().max((y_max - y_min).abs()).max(1.0),
            ViewMode::Chart(_) => 6.0,
        };
        let rel = density
            .filter(|d| d.is_finite())
            .unwrap_or(0.075)
            .clamp(0.03, 0.25);
        let d_sep = span * rel;
        Self {
            d_sep,
            d_test: 0.55 * d_sep,
            max_orbits: 28,
            connection_tol: 0.035,
        }
    }
}

/// Output of `compute_auto_portrait`.
#[derive(Clone, Debug)]
pub struct AutoPortraitResult {
    pub separatrices: Vec<SeparatrixTrace>,
    pub orbits: Vec<Orbit>,
    pub connections: Vec<SaddleConnection>,
}

fn project_disc_trace(
    tr: &SeparatrixTrace,
    comp: Compactification,
) -> Vec<([f64; 2], SpherePoint)> {
    tr.orbit
        .points
        .iter()
        .filter_map(|op| {
            let uv = project_to_view(op.point, comp, ViewMode::Disc)?;
            (uv[0].is_finite() && uv[1].is_finite()).then_some((uv, op.point))
        })
        .collect()
}

fn unit_tangent(pts: &[([f64; 2], SpherePoint)], i: usize) -> Option<[f64; 2]> {
    if pts.len() < 2 {
        return None;
    }
    let a = if i > 0 { i - 1 } else { i };
    let b = if i + 1 < pts.len() { i + 1 } else { i };
    if a == b {
        return None;
    }
    let dx = pts[b].0[0] - pts[a].0[0];
    let dy = pts[b].0[1] - pts[a].0[1];
    let len = dx.hypot(dy);
    if !len.is_finite() || len < 1e-9 {
        return None;
    }
    Some([dx / len, dy / len])
}

/// Detect candidate homoclinic and heteroclinic saddle connections by comparing
/// unstable separatrices against stable separatrices in normalized Poincaré/PL disc coords.
pub fn detect_saddle_connections(
    seps: &[SeparatrixTrace],
    comp: Compactification,
    tol: f64,
) -> Vec<SaddleConnection> {
    let mut connections: Vec<SaddleConnection> = Vec::new();
    if seps.is_empty() || !tol.is_finite() || tol <= 0.0 {
        return connections;
    }

    let projected: Vec<Vec<([f64; 2], SpherePoint)>> =
        seps.iter().map(|t| project_disc_trace(t, comp)).collect();
    let mut origins: Vec<Option<[f64; 2]>> = Vec::with_capacity(seps.len());
    for t in seps {
        let orig = chart_to_sphere(t.origin[0], t.origin[1], t.chart, comp)
            .ok()
            .and_then(|sp| project_to_view(sp, comp, ViewMode::Disc))
            .filter(|uv| uv[0].is_finite() && uv[1].is_finite());
        origins.push(orig);
    }

    let min_escape_r = 0.06_f64;
    let min_align = 0.85_f64;

    for (u_idx, u_tr) in seps.iter().enumerate() {
        if u_tr.stable {
            continue;
        }
        let Some(from_sing) = u_tr.sing_index else {
            continue;
        };
        let u_pts = &projected[u_idx];
        let Some(u_orig) = origins[u_idx] else {
            continue;
        };
        let Some(first_far) = u_pts
            .iter()
            .position(|(uv, _)| (uv[0] - u_orig[0]).hypot(uv[1] - u_orig[1]) >= min_escape_r)
        else {
            continue;
        };

        for (s_idx, s_tr) in seps.iter().enumerate() {
            if !s_tr.stable {
                continue;
            }
            let Some(to_sing) = s_tr.sing_index else {
                continue;
            };
            let s_pts = &projected[s_idx];
            if s_pts.len() < 3 {
                continue;
            }
            let Some(s_orig) = origins[s_idx] else {
                continue;
            };
            let s_first_far = s_pts
                .iter()
                .position(|(uv, _)| (uv[0] - s_orig[0]).hypot(uv[1] - s_orig[1]) >= min_escape_r)
                .unwrap_or(0);

            let mut best: Option<(f64, f64, SpherePoint)> = None;
            // Subsample slightly for O(N) fast matching even on long separatrices
            let u_stride = (u_pts.len() / 250).max(1);
            let s_stride = (s_pts.len() / 250).max(1);

            for i in (first_far..u_pts.len()).step_by(u_stride) {
                let (u_uv, u_sp) = u_pts[i];
                let Some(t_u) = unit_tangent(u_pts, i) else {
                    continue;
                };
                for j in (s_first_far..s_pts.len()).step_by(s_stride) {
                    let (s_uv, _) = s_pts[j];
                    let dist = (u_uv[0] - s_uv[0]).hypot(u_uv[1] - s_uv[1]);
                    if dist > tol {
                        continue;
                    }
                    // Stable separatrix is integrated backward, so forward flow tangent is -t_s
                    let Some(t_s_raw) = unit_tangent(s_pts, j) else {
                        continue;
                    };
                    let align = -(t_u[0] * t_s_raw[0] + t_u[1] * t_s_raw[1]);
                    if align < min_align {
                        continue;
                    }
                    if match best {
                        None => true,
                        Some((bd, _, _)) => dist < bd,
                    } {
                        best = Some((dist, align, u_sp));
                    }
                }
            }

            if let Some((min_distance, alignment, midpoint)) = best {
                let kind = if from_sing == to_sing {
                    ConnectionKind::Homoclinic
                } else {
                    ConnectionKind::Heteroclinic
                };
                // Deduplicate identical (from, to, kind) hits that share nearly the same midpoint
                let dup = connections.iter().any(|c| {
                    if c.from_sing != from_sing || c.to_sing != to_sing || c.kind != kind {
                        return false;
                    }
                    let Some(a) = project_to_view(c.midpoint, comp, ViewMode::Disc) else {
                        return false;
                    };
                    let Some(b) = project_to_view(midpoint, comp, ViewMode::Disc) else {
                        return false;
                    };
                    (a[0] - b[0]).hypot(a[1] - b[1]) < tol * 4.0
                });
                if !dup {
                    connections.push(SaddleConnection {
                        kind,
                        from_sing,
                        to_sing,
                        min_distance,
                        alignment,
                        midpoint,
                    });
                }
            }
        }
    }

    connections.sort_by(|a, b| a.min_distance.total_cmp(&b.min_distance));
    connections
}

struct SpatialGrid {
    cell: f64,
    buckets: HashMap<(i32, i32), Vec<[f64; 2]>>,
}

impl SpatialGrid {
    fn new(cell: f64) -> Self {
        Self {
            cell: cell.max(1e-4),
            buckets: HashMap::new(),
        }
    }

    fn key(&self, p: [f64; 2]) -> Option<(i32, i32)> {
        if !p[0].is_finite() || !p[1].is_finite() {
            return None;
        }
        let sx = (p[0] / self.cell).floor();
        let sy = (p[1] / self.cell).floor();
        const MIN_KEY: f64 = (i32::MIN + 1) as f64;
        const MAX_KEY: f64 = (i32::MAX - 1) as f64;
        if !sx.is_finite()
            || !sy.is_finite()
            || !(MIN_KEY..=MAX_KEY).contains(&sx)
            || !(MIN_KEY..=MAX_KEY).contains(&sy)
        {
            return None;
        }
        Some((sx as i32, sy as i32))
    }

    fn insert(&mut self, p: [f64; 2]) {
        let Some(k) = self.key(p) else {
            return;
        };
        self.buckets.entry(k).or_default().push(p);
    }

    fn is_far(&self, p: [f64; 2], min_dist: f64) -> bool {
        let Some((cx, cy)) = self.key(p) else {
            return false;
        };
        let md2 = min_dist * min_dist;
        for dx in -1..=1 {
            let Some(nx) = cx.checked_add(dx) else {
                continue;
            };
            for dy in -1..=1 {
                let Some(ny) = cy.checked_add(dy) else {
                    continue;
                };
                if let Some(bucket) = self.buckets.get(&(nx, ny)) {
                    for q in bucket {
                        let d2 = (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]);
                        if d2 < md2 {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }
}

fn in_view_bounds(uv: [f64; 2], view: ViewMode) -> bool {
    if !uv[0].is_finite() || !uv[1].is_finite() {
        return false;
    }
    match view {
        ViewMode::Disc => uv[0] * uv[0] + uv[1] * uv[1] <= 0.92 * 0.92,
        ViewMode::Plane {
            x_min,
            x_max,
            y_min,
            y_max,
        } => uv[0] >= x_min && uv[0] <= x_max && uv[1] >= y_min && uv[1] <= y_max,
        ViewMode::Chart(_) => uv[0].abs() <= 4.0 && uv[1] >= 0.05 && uv[1] <= 4.0,
    }
}

fn enqueue_offsets(queue: &mut VecDeque<[f64; 2]>, pts: &[[f64; 2]], d_sep: f64, view: ViewMode) {
    let stride = (pts.len() / 10).max(1);
    for i in (1..pts.len().saturating_sub(1)).step_by(stride) {
        let dx = pts[i + 1][0] - pts[i - 1][0];
        let dy = pts[i + 1][1] - pts[i - 1][1];
        let len = dx.hypot(dy);
        if !len.is_finite() || len < 1e-9 {
            continue;
        }
        let nx = -dy / len;
        let ny = dx / len;
        for sign in [-1.0_f64, 1.0_f64] {
            let cand = [pts[i][0] + sign * d_sep * nx, pts[i][1] + sign * d_sep * ny];
            if in_view_bounds(cand, view) {
                queue.push_back(cand);
            }
        }
    }
}

fn trim_orbit_against_grid(
    raw: &Orbit,
    comp: Compactification,
    view: ViewMode,
    grid: &SpatialGrid,
    d_test: f64,
) -> (Vec<OrbitPoint>, Vec<[f64; 2]>) {
    let mut kept_pts = Vec::with_capacity(raw.points.len().min(300));
    let mut kept_uv = Vec::with_capacity(raw.points.len().min(300));
    let mut traveled = 0.0_f64;
    let mut prev_uv: Option<[f64; 2]> = None;

    for (idx, op) in raw.points.iter().enumerate() {
        let Some(uv) =
            project_to_view(op.point, comp, view).filter(|p| p[0].is_finite() && p[1].is_finite())
        else {
            break;
        };
        if let ViewMode::Plane {
            x_min,
            x_max,
            y_min,
            y_max,
        } = view
        {
            let span = (x_max - x_min).abs().max((y_max - y_min).abs()).max(1.0);
            let cx = 0.5 * x_min + 0.5 * x_max;
            let cy = 0.5 * y_min + 0.5 * y_max;
            if (uv[0] - cx).abs() > 10.0 * span || (uv[1] - cy).abs() > 10.0 * span {
                break;
            }
        }
        if grid.key(uv).is_none() {
            break;
        }
        if let Some(puv) = prev_uv {
            traveled += (uv[0] - puv[0]).hypot(uv[1] - puv[1]);
        }
        if idx > 8 && traveled > d_test * 2.5 && !grid.is_far(uv, d_test) {
            kept_pts.push(*op);
            kept_uv.push(uv);
            break;
        }
        // Stop on closing back onto own start
        if idx > 12 && traveled > d_test * 4.0 {
            if let Some(start_uv) = kept_uv.first() {
                if (uv[0] - start_uv[0]).hypot(uv[1] - start_uv[1]) < d_test * 0.6 {
                    kept_pts.push(*op);
                    kept_uv.push(uv);
                    break;
                }
            }
        }
        kept_pts.push(*op);
        kept_uv.push(uv);
        prev_uv = Some(uv);
    }
    (kept_pts, kept_uv)
}

/// Assemble backward-then-forward orbit segments into chronological forward order,
/// negating `dir` on reversed backward points, preserving jump `connected` flags,
/// and merging reversed backward crossings with swapped `from_region`/`to_region`.
fn assemble_bidirectional_orbit(
    bwd_pts: Vec<OrbitPoint>,
    fwd_pts: Vec<OrbitPoint>,
    bwd_crossings: &[CrossingEvent],
    fwd_crossings: &[CrossingEvent],
) -> (Vec<OrbitPoint>, Vec<CrossingEvent>) {
    let mut combined_pts = Vec::with_capacity(bwd_pts.len() + fwd_pts.len());
    let bwd_len = bwd_pts.len();
    for rev_idx in 0..bwd_len {
        let orig_idx = bwd_len - 1 - rev_idx;
        let pt = bwd_pts[orig_idx];
        let connected = if rev_idx == 0 {
            false
        } else {
            bwd_pts[orig_idx + 1].connected
        };
        combined_pts.push(OrbitPoint {
            connected,
            dir: -pt.dir,
            ..pt
        });
    }
    for (idx, pt) in fwd_pts.into_iter().enumerate() {
        if idx == 0 && !combined_pts.is_empty() {
            continue;
        }
        let connected = if combined_pts.is_empty() {
            false
        } else {
            pt.connected
        };
        combined_pts.push(OrbitPoint { connected, ..pt });
    }

    let mut crossings = Vec::with_capacity(bwd_crossings.len() + fwd_crossings.len());
    for c in bwd_crossings.iter().rev() {
        crossings.push(CrossingEvent {
            from_region: c.to_region,
            to_region: c.from_region,
            alpha: (1.0 - c.alpha).clamp(0.0, 1.0),
            ..*c
        });
    }
    crossings.extend_from_slice(fwd_crossings);

    (combined_pts, crossings)
}

/// Generate a balanced phase portrait with all separatrices, detected saddle
/// connections, and Jobard–Lefer style evenly-spaced orbits.
pub fn compute_auto_portrait(
    sys: &CompiledSystem,
    sings: &[Singularity],
    view: ViewMode,
    params: &IntParams,
    cfg: &AutoPortraitConfig,
) -> Result<AutoPortraitResult, OdeError> {
    params.validate()?;
    let separatrices = plot_all_separatrices(sys, sings, params)?;
    let connections = detect_saddle_connections(&separatrices, sys.comp, cfg.connection_tol);

    let mut grid = SpatialGrid::new(cfg.d_sep);
    let mut queue: VecDeque<[f64; 2]> = VecDeque::new();

    // Seed spatial grid with singularities and separatrix curves
    for s in sings {
        let (x0, y0) = s.position();
        if let Ok(sp) = chart_to_sphere(x0, y0, s.chart(), sys.comp) {
            if let Some(uv) = project_to_view(sp, sys.comp, view) {
                grid.insert(uv);
            }
        }
    }
    for tr in &separatrices {
        let uvs: Vec<[f64; 2]> = tr
            .orbit
            .points
            .iter()
            .filter_map(|op| project_to_view(op.point, sys.comp, view))
            .collect();
        for uv in &uvs {
            grid.insert(*uv);
        }
        enqueue_offsets(&mut queue, &uvs, cfg.d_sep * 1.1, view);
    }

    // Stratified fallback grid covering the whole view domain
    let (u_min, u_max, v_min, v_max) = match view {
        ViewMode::Disc => (-0.88, 0.88, -0.88, 0.88),
        ViewMode::Plane {
            x_min,
            x_max,
            y_min,
            y_max,
        } => (x_min, x_max, y_min, y_max),
        ViewMode::Chart(_) => (-3.0, 3.0, 0.2, 3.0),
    };
    let steps = 7usize;
    for iy in 0..steps {
        let v = v_min + ((iy as f64 + 0.5) / steps as f64) * (v_max - v_min);
        for ix in 0..steps {
            let u = u_min + ((ix as f64 + 0.5) / steps as f64) * (u_max - u_min);
            let uv = [u, v];
            if in_view_bounds(uv, view) {
                queue.push_back(uv);
            }
        }
    }

    let branch_params = IntParams {
        max_points: params.max_points.min(450),
        ..*params
    };
    let mut orbits: Vec<Orbit> = Vec::new();
    while orbits.len() < cfg.max_orbits {
        let Some(cand) = queue.pop_front() else {
            break;
        };
        if !in_view_bounds(cand, view) || !grid.is_far(cand, cfg.d_sep) {
            continue;
        }
        let Some(seed_sp) = view_to_sphere(cand[0], cand[1], sys.comp, view) else {
            continue;
        };

        let fwd_raw = integrate_orbit(sys, seed_sp, 1, &branch_params)?;
        let bwd_raw = integrate_orbit(sys, seed_sp, -1, &branch_params)?;

        let (fwd_pts, fwd_uv) =
            trim_orbit_against_grid(&fwd_raw, sys.comp, view, &grid, cfg.d_test);
        let (bwd_pts, bwd_uv) =
            trim_orbit_against_grid(&bwd_raw, sys.comp, view, &grid, cfg.d_test);

        if fwd_pts.len() + bwd_pts.len() < 6 {
            continue;
        }

        // Assemble backward (chronologically reversed with negated dir) -> forward.
        let bwd_was_empty = bwd_uv.is_empty();
        let (combined_pts, crossings) =
            assemble_bidirectional_orbit(bwd_pts, fwd_pts, &bwd_raw.crossings, &fwd_raw.crossings);
        let mut all_uv = Vec::with_capacity(bwd_uv.len() + fwd_uv.len());
        all_uv.extend(bwd_uv.into_iter().rev());
        all_uv.extend(fwd_uv.into_iter().skip(usize::from(!bwd_was_empty)));

        for uv in &all_uv {
            grid.insert(*uv);
        }
        enqueue_offsets(&mut queue, &all_uv, cfg.d_sep * 1.15, view);

        orbits.push(Orbit {
            seed: seed_sp,
            points: combined_pts,
            crossings,
            stop_reason: StopReason::MaxPoints,
        });
    }

    Ok(AutoPortraitResult {
        separatrices,
        orbits,
        connections,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piecewise::FilippovMode;
    use p4_analysis::ChartKind;
    use p4_poly::parser::parse_poly2_exact;
    use p4_poly::Vf2;

    #[test]
    fn assemble_bidirectional_orbit_flips_dir_preserves_jumps_and_merges_crossings() {
        let sp = |x: f64| SpherePoint::Poincare([x, 0.0, 1.0]);
        let bwd = vec![
            OrbitPoint {
                point: sp(0.0),
                chart: ChartKind::R2,
                connected: false,
                dir: -1,
            },
            OrbitPoint {
                point: sp(-1.0),
                chart: ChartKind::R2,
                connected: true,
                dir: -1,
            },
            OrbitPoint {
                point: sp(-2.0),
                chart: ChartKind::R2,
                connected: false, // jump break
                dir: 1,           // post-antipodal flipped dir
            },
            OrbitPoint {
                point: sp(-3.0),
                chart: ChartKind::R2,
                connected: true,
                dir: 1,
            },
        ];
        let fwd = vec![
            OrbitPoint {
                point: sp(0.0),
                chart: ChartKind::R2,
                connected: false,
                dir: 1,
            },
            OrbitPoint {
                point: sp(1.0),
                chart: ChartKind::R2,
                connected: true,
                dir: 1,
            },
            OrbitPoint {
                point: sp(2.0),
                chart: ChartKind::R2,
                connected: false, // forward jump break
                dir: -1,
            },
        ];
        let bwd_cross = vec![CrossingEvent {
            curve_index: 0,
            point: [-0.5, 0.0],
            from_region: 1,
            to_region: 0,
            mode: FilippovMode::Crossing,
            alpha: 0.25,
        }];
        let fwd_cross = vec![CrossingEvent {
            curve_index: 0,
            point: [0.5, 0.0],
            from_region: 1,
            to_region: 2,
            mode: FilippovMode::Crossing,
            alpha: 0.75,
        }];

        let (pts, crossings) = assemble_bidirectional_orbit(bwd, fwd, &bwd_cross, &fwd_cross);
        assert_eq!(pts.len(), 6);
        assert_eq!(
            pts.iter().map(|p| p.connected).collect::<Vec<_>>(),
            vec![false, true, false, true, true, false]
        );
        assert_eq!(
            pts.iter().map(|p| p.dir).collect::<Vec<_>>(),
            vec![-1, -1, 1, 1, 1, -1]
        );
        assert_eq!(crossings.len(), 2);
        assert_eq!(crossings[0].from_region, 0);
        assert_eq!(crossings[0].to_region, 1);
        assert!((crossings[0].alpha - 0.75).abs() < 1e-12);
        assert_eq!(crossings[1].from_region, 1);
        assert_eq!(crossings[1].to_region, 2);
    }

    #[test]
    fn auto_portrait_smooth_orbits_have_uniform_forward_dir() {
        let p = parse_poly2_exact("-y").unwrap().to_f64();
        let q = parse_poly2_exact("x").unwrap().to_f64();
        let gcf = parse_poly2_exact("1").unwrap().to_f64();
        let comp = Compactification::Poincare { projection: -1.0 };
        let sys = CompiledSystem::compile(
            crate::piecewise::PiecewiseSystem::single(
                Vf2 {
                    p: p.clone(),
                    q: q.clone(),
                },
                Vf2 { p, q },
                gcf,
            ),
            comp,
        )
        .unwrap();
        let cfg = AutoPortraitConfig {
            max_orbits: 4,
            ..AutoPortraitConfig::for_view(ViewMode::Disc, Some(0.15))
        };
        let res =
            compute_auto_portrait(&sys, &[], ViewMode::Disc, &IntParams::default(), &cfg).unwrap();
        assert!(!res.orbits.is_empty());
        for orb in &res.orbits {
            assert!(
                orb.points.iter().all(|pt| pt.dir == 1),
                "expected uniform dir == +1 on smooth auto-portrait orbit"
            );
        }
    }

    #[test]
    fn spatial_grid_guards_extreme_i32_overflow_coords() {
        let mut grid = SpatialGrid::new(0.1);
        grid.insert([1e15, -1e15]);
        grid.insert([f64::NAN, 0.0]);
        assert!(!grid.is_far([1e15, -1e15], 0.1));
        assert!(!grid.is_far([i32::MAX as f64, 0.0], 0.1));
        assert!(!grid.is_far([i32::MIN as f64, 0.0], 0.1));
    }
}
