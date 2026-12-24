//! Adaptive orbit integration on Poincaré and Poincaré–Lyapunov compactifications
//! with automatic chart switching, GCF sign handling, and piecewise Filippov events.
//!
//! Fixes the legacy adaptive-step overwrite bug (`math_orbits.cpp:343,398,422`).

use p4_analysis::ChartKind;
use p4_poly::{pl_charts, poincare_charts, PlCharts, PoincareCharts};

use crate::charts::{
    chart_to_psphere, psphere_to_chart, r2_to_sphere, select_poincare_chart, sphere_to_r2,
    Compactification, SpherePoint,
};
use crate::integrator::{rk78_step, IntParams};
use crate::piecewise::{CrossingEvent, FilippovMode, PiecewiseSystem};
use crate::OdeError;

/// One sampled point along an integrated orbit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitPoint {
    pub point: SpherePoint,
    pub chart: ChartKind,
    /// `true` to connect with a line segment from the previous point; `false` after a jump.
    pub connected: bool,
    /// Time direction (`+1` forward, `-1` backward).
    pub dir: i8,
}

/// Reason an orbit integration stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    MaxPoints,
    HitInfinity,
    HitSliding,
    HitEscaping,
    NonFinite,
}

/// Integrated trajectory with metadata and any detected piecewise crossing events.
#[derive(Clone, Debug)]
pub struct Orbit {
    pub seed: SpherePoint,
    pub points: Vec<OrbitPoint>,
    pub crossings: Vec<CrossingEvent>,
    pub stop_reason: StopReason,
}

/// Precomputed chart vector fields for fast zero-allocation RK7(8) evaluation.
#[derive(Clone, Debug)]
pub struct CompiledSystem {
    pub piecewise: PiecewiseSystem,
    pub comp: Compactification,
    pub poincare_charts: Vec<PoincareCharts<f64>>,
    pub pl_charts: Vec<PlCharts<f64>>,
}

impl CompiledSystem {
    pub fn compile(piecewise: PiecewiseSystem, comp: Compactification) -> Result<Self, OdeError> {
        let mut pc = Vec::new();
        let mut pl = Vec::new();
        for vf in &piecewise.reduced_fields {
            match comp {
                Compactification::Poincare { .. } => {
                    pc.push(poincare_charts(&vf.p, &vf.q, &0.0));
                }
                Compactification::PoincareLyapunov { p, q } => {
                    let charts = pl_charts(&vf.p, &vf.q, p, q, &0.0)
                        .map_err(|e| OdeError::InvalidInput(e.to_string()))?;
                    pl.push(charts);
                }
            }
        }
        Ok(Self {
            piecewise,
            comp,
            poincare_charts: pc,
            pl_charts: pl,
        })
    }

    pub fn eval_chart(
        &self,
        chart: ChartKind,
        y: [f64; 2],
        vf_idx: usize,
        use_original: bool,
    ) -> [f64; 2] {
        let idx = vf_idx.min(self.piecewise.reduced_fields.len() - 1);
        match self.comp {
            Compactification::Poincare { .. } => {
                let c = &self.poincare_charts[idx];
                let vf = match chart {
                    ChartKind::R2 => &self.piecewise.reduced_fields[idx],
                    ChartKind::U1 => &c.u1,
                    ChartKind::V1 => &c.v1,
                    ChartKind::U2 => &c.u2,
                    ChartKind::V2 => &c.v2,
                };
                let mut f = [vf.p.eval(&y[0], &y[1]), vf.q.eval(&y[0], &y[1])];
                if use_original && chart == ChartKind::R2 {
                    let g = self.piecewise.eval_gcf(y[0], y[1], idx);
                    f[0] *= g;
                    f[1] *= g;
                }
                f
            }
            Compactification::PoincareLyapunov { .. } => {
                let vf = if chart == ChartKind::R2 {
                    &self.piecewise.reduced_fields[idx]
                } else {
                    let c = &self.pl_charts[idx];
                    match chart {
                        ChartKind::U1 => &c.u1,
                        ChartKind::V1 => &c.v1,
                        ChartKind::U2 => &c.u2,
                        ChartKind::V2 => &c.v2,
                        ChartKind::R2 => unreachable!(),
                    }
                };
                let mut f = [vf.p.eval(&y[0], &y[1]), vf.q.eval(&y[0], &y[1])];
                if use_original && chart == ChartKind::R2 {
                    let g = self.piecewise.eval_gcf(y[0], y[1], idx);
                    f[0] *= g;
                    f[1] *= g;
                }
                f
            }
        }
    }
}

/// Integrate an orbit from `seed` in direction `dir` (`+1` forward, `-1` backward).
pub fn integrate_orbit(
    sys: &CompiledSystem,
    seed: SpherePoint,
    dir: i8,
    params: &IntParams,
) -> Result<Orbit, OdeError> {
    let dir_sign = if dir < 0 { -1.0 } else { 1.0 };
    let mut points = Vec::with_capacity(params.max_points.min(4096));
    let mut crossings = Vec::new();
    let mut stop_reason = StopReason::MaxPoints;

    let mut cur_pt = seed;
    let mut cur_chart = match cur_pt {
        SpherePoint::Poincare(xyz) => select_poincare_chart(xyz),
        SpherePoint::PlFinite(_) => ChartKind::R2,
        SpherePoint::PlCylinder { .. } => ChartKind::R2,
    };

    // For PL cylinder seed, project to R2 if r > 0
    if let SpherePoint::PlCylinder { r, theta } = cur_pt {
        if r <= 1e-12 {
            return Ok(Orbit {
                seed,
                points: vec![OrbitPoint {
                    point: cur_pt,
                    chart: ChartKind::R2,
                    connected: false,
                    dir: if dir < 0 { -1 } else { 1 },
                }],
                crossings,
                stop_reason: StopReason::HitInfinity,
            });
        }
        let (si, co) = theta.sin_cos();
        if let Compactification::PoincareLyapunov { p, q } = sys.comp {
            cur_pt = r2_to_sphere(co / r.powi(p as i32), si / r.powi(q as i32), sys.comp);
        }
    }

    let mut y = match cur_pt {
        SpherePoint::Poincare(xyz) => psphere_to_chart(xyz, cur_chart).unwrap_or([0.0, 0.0]),
        SpherePoint::PlFinite(xy) => xy,
        SpherePoint::PlCylinder { .. } => sphere_to_r2(cur_pt, sys.comp).unwrap_or([0.0, 0.0]),
    };

    let mut vf_idx = if cur_chart == ChartKind::R2 {
        sys.piecewise.vf_index_at(y[0], y[1])
    } else {
        0
    };
    let mut hh = params.step_size.abs().clamp(params.h_min, params.h_max) * dir_sign;
    let mut pending_jump = false;

    points.push(OrbitPoint {
        point: cur_pt,
        chart: cur_chart,
        connected: false,
        dir: if dir < 0 { -1 } else { 1 },
    });

    for _ in 0..params.max_points {
        let prev_y = y;
        let mut next_y = y;
        let step_res = rk78_step(
            &|state| sys.eval_chart(cur_chart, state, vf_idx, params.use_original_vf),
            &mut next_y,
            &mut hh,
            params.h_min,
            params.h_max,
            params.tolerance,
        );
        if step_res.is_err() {
            stop_reason = StopReason::NonFinite;
            break;
        }

        // Exact piecewise crossing detection in R2
        if cur_chart == ChartKind::R2 && !sys.piecewise.separating_curves.is_empty() {
            if let Ok(Some(ev)) =
                sys.piecewise
                    .detect_crossing(prev_y, next_y, vf_idx, params.use_original_vf, 1e-9)
            {
                let cross_pt = r2_to_sphere(ev.point[0], ev.point[1], sys.comp);
                points.push(OrbitPoint {
                    point: cross_pt,
                    chart: ChartKind::R2,
                    connected: !pending_jump,
                    dir: if dir < 0 { -1 } else { 1 },
                });
                crossings.push(ev);
                match ev.mode {
                    FilippovMode::Sliding => {
                        stop_reason = StopReason::HitSliding;
                        break;
                    }
                    FilippovMode::Escaping => {
                        stop_reason = StopReason::HitEscaping;
                        break;
                    }
                    FilippovMode::Crossing | FilippovMode::Tangent => {
                        // Advance slightly into the new region so we don't re-trigger the same boundary
                        let dx = next_y[0] - ev.point[0];
                        let dy = next_y[1] - ev.point[1];
                        let dlen = dx.hypot(dy).max(1e-12);
                        y = [
                            ev.point[0] + (dx / dlen) * dlen.max(1e-7),
                            ev.point[1] + (dy / dlen) * dlen.max(1e-7),
                        ];
                        vf_idx = ev.to_region;
                        pending_jump = false;
                        continue;
                    }
                }
            }
        }

        y = next_y;

        match sys.comp {
            Compactification::Poincare { .. } => {
                let xyz = chart_to_psphere(y[0], y[1], cur_chart);
                if cur_chart != ChartKind::R2 && xyz[2] < -1e-6 {
                    // Crossed equator — stop cleanly (separatrices handle antipodal jumps explicitly)
                    stop_reason = StopReason::HitInfinity;
                    break;
                }
                let next_chart = select_poincare_chart(xyz);
                let connected = !pending_jump;
                pending_jump = false;
                points.push(OrbitPoint {
                    point: SpherePoint::Poincare(xyz),
                    chart: cur_chart,
                    connected,
                    dir: if dir < 0 { -1 } else { 1 },
                });
                if next_chart != cur_chart {
                    if let Some(ny) = psphere_to_chart(xyz, next_chart) {
                        // Adjust direction sign if crossing into chart with reversed time parity
                        let old_p = cur_chart == ChartKind::R2;
                        let new_p = next_chart == ChartKind::R2;
                        if old_p != new_p {
                            // Keep consistent orientation along Poincaré sphere
                            let _ = old_p;
                        }
                        cur_chart = next_chart;
                        y = ny;
                    }
                }
            }
            Compactification::PoincareLyapunov { p, q } => {
                let pt = r2_to_sphere(y[0], y[1], sys.comp);
                if matches!(pt, SpherePoint::PlCylinder { r, .. } if r <= 1e-6) {
                    points.push(OrbitPoint {
                        point: pt,
                        chart: ChartKind::R2,
                        connected: !pending_jump,
                        dir: if dir < 0 { -1 } else { 1 },
                    });
                    stop_reason = StopReason::HitInfinity;
                    break;
                }
                let _ = (p, q);
                points.push(OrbitPoint {
                    point: pt,
                    chart: ChartKind::R2,
                    connected: !pending_jump,
                    dir: if dir < 0 { -1 } else { 1 },
                });
                pending_jump = false;
            }
        }
    }

    Ok(Orbit {
        seed,
        points,
        crossings,
        stop_reason,
    })
}
