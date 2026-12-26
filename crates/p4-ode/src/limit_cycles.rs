//! Limit cycle finder using a transverse Poincaré section across `R2`, Poincaré
//! discs, Poincaré–Lyapunov `(p, q)` annuli, and directional infinity charts,
//! with bounded **Brent** root-finding on `g(s) = P(s) - s`, Floquet multiplier
//! `μ = P'(s*)` stability classification, and backward integration for repelling cycles.

use p4_analysis::ChartKind;

use crate::charts::{
    chart_to_psphere, project_to_view, psphere_to_chart, r2_to_sphere, select_poincare_chart,
    sphere_to_r2, view_to_sphere, Compactification, SpherePoint, ViewMode,
};
use crate::dop853::Dop853Stepper;
use crate::integrator::{brent_root, IntParams};
use crate::orbits::{integrate_orbit, CompiledSystem, Orbit};
use crate::piecewise::FilippovMode;
use crate::OdeError;

/// Coordinate space in which the transverse Poincaré section segment `[p0, p1]` is defined.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SectionSpace {
    /// Cartesian `R2` coordinates `(x, y)` (default).
    #[default]
    R2,
    /// Compactified Poincaré disc or Poincaré–Lyapunov annulus `(u, v)`.
    Disc,
    /// Directional chart `(z1, z2)` (`U1`, `U2`, `V1`, `V2`, or `R2`).
    Chart(ChartKind),
}

impl SectionSpace {
    pub fn to_view_mode(self) -> ViewMode {
        match self {
            Self::R2 => ViewMode::Plane {
                x_min: -1.0,
                x_max: 1.0,
                y_min: -1.0,
                y_max: 1.0,
            },
            Self::Disc => ViewMode::Disc,
            Self::Chart(c) => ViewMode::Chart(c),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::R2 => "r2",
            Self::Disc => "disc",
            Self::Chart(ChartKind::R2) => "r2",
            Self::Chart(ChartKind::U1) => "u1",
            Self::Chart(ChartKind::U2) => "u2",
            Self::Chart(ChartKind::V1) => "v1",
            Self::Chart(ChartKind::V2) => "v2",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "r2" | "plane" => Some(Self::R2),
            "disc" => Some(Self::Disc),
            "u1" => Some(Self::Chart(ChartKind::U1)),
            "u2" => Some(Self::Chart(ChartKind::U2)),
            "v1" => Some(Self::Chart(ChartKind::V1)),
            "v2" => Some(Self::Chart(ChartKind::V2)),
            _ => None,
        }
    }
}

/// Stability classification of a detected limit cycle from its Floquet multiplier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleStability {
    /// `|μ| < 1` (attracting limit cycle).
    Stable,
    /// `|μ| > 1` (repelling limit cycle; traced backward).
    Unstable,
    /// `|μ| ≈ 1` (semi-stable / non-hyperbolic).
    Neutral,
}

/// A located limit cycle with precision seed, period, Floquet multiplier, and full orbit.
#[derive(Clone, Debug)]
pub struct LimitCycle {
    /// Section parameter `s* ∈ [0, 1]` along `[p0, p1]`.
    pub section_param: f64,
    /// Crossing point `[x*, y*]` in `R2` (or `[0, 0]` if ideal point at infinity).
    pub seed_r2: [f64; 2],
    /// Exact crossing point on the compactified sphere/cylinder.
    pub seed_sphere: SpherePoint,
    /// Estimated physical period `T > 0` in original time coordinates.
    pub period: f64,
    /// Estimated Floquet multiplier `μ = P'(s*)`.
    pub floquet_multiplier: f64,
    pub stability: CycleStability,
    pub orbit: Orbit,
}

/// One sampled point on the Poincaré return map `g(s) = P(s) - s`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReturnMapSample {
    pub s: f64,
    pub return_s: Option<f64>,
    pub displacement: Option<f64>,
    pub period: Option<f64>,
}

/// Complete output of inspecting a transverse Poincaré section.
#[derive(Clone, Debug)]
pub struct LimitCycleSearchResult {
    pub cycles: Vec<LimitCycle>,
    pub forward_samples: Vec<ReturnMapSample>,
    pub backward_samples: Vec<ReturnMapSample>,
}

/// Configuration for transverse section limit cycle search.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitCycleConfig {
    pub p0: [f64; 2],
    pub p1: [f64; 2],
    pub section_space: SectionSpace,
    pub grid_samples: usize,
    pub max_steps_per_return: usize,
    pub tol: f64,
}

impl Default for LimitCycleConfig {
    fn default() -> Self {
        Self {
            p0: [0.5, 0.0],
            p1: [4.0, 0.0],
            section_space: SectionSpace::R2,
            grid_samples: 60,
            max_steps_per_return: 4000,
            tol: 1e-8,
        }
    }
}

#[derive(Clone, Copy)]
struct StepState {
    in_cylinder: bool,
    chart: ChartKind,
    y: [f64; 2],
    vf_idx: usize,
}

impl StepState {
    fn from_sphere(sys: &CompiledSystem, sp: SpherePoint) -> Option<Self> {
        match sp {
            SpherePoint::Poincare(xyz) => {
                let chart = select_poincare_chart(xyz);
                let y = psphere_to_chart(xyz, chart)?;
                let vf_idx = sys.vf_index_in_chart(chart, y);
                Some(Self {
                    in_cylinder: false,
                    chart,
                    y,
                    vf_idx,
                })
            }
            SpherePoint::PlFinite(xy) => {
                let vf_idx = sys.vf_index_in_chart(ChartKind::R2, xy);
                Some(Self {
                    in_cylinder: false,
                    chart: ChartKind::R2,
                    y: xy,
                    vf_idx,
                })
            }
            SpherePoint::PlCylinder { r, theta } => {
                if r <= 1e-12 {
                    return None;
                }
                let vf_idx = sys.vf_index_in_cylinder(r, theta);
                Some(Self {
                    in_cylinder: true,
                    chart: ChartKind::R2,
                    y: [r, theta],
                    vf_idx,
                })
            }
        }
    }

    fn to_sphere(self, sys: &CompiledSystem) -> Option<SpherePoint> {
        if self.in_cylinder {
            let [r, theta] = self.y;
            if !r.is_finite() || !theta.is_finite() || r <= 1e-12 {
                return None;
            }
            Some(SpherePoint::PlCylinder { r, theta })
        } else {
            match sys.comp {
                Compactification::Poincare { .. } => Some(SpherePoint::Poincare(chart_to_psphere(
                    self.y[0], self.y[1], self.chart,
                ))),
                Compactification::PoincareLyapunov { .. } => {
                    Some(r2_to_sphere(self.y[0], self.y[1], sys.comp))
                }
            }
        }
    }

    fn eval_rhs(self, sys: &CompiledSystem, y: [f64; 2], use_original: bool) -> [f64; 2] {
        if self.in_cylinder {
            sys.eval_pl_cylinder(y[0], y[1], self.vf_idx, use_original)
        } else {
            sys.eval_chart(self.chart, y, self.vf_idx, use_original)
        }
    }

    fn time_scale(&self, sys: &CompiledSystem, y: [f64; 2], use_original: bool) -> f64 {
        if self.in_cylinder {
            let idx = self.vf_idx.min(sys.pl_charts.len().saturating_sub(1));
            let Some(pl) = sys.pl_charts.get(idx) else {
                return 1.0;
            };
            let g_qh = if use_original {
                sys.piecewise
                    .gcf_factors
                    .get(idx)
                    .and_then(|g| g.quasihom_degree(pl.p_weight, pl.q_weight))
                    .unwrap_or(0) as i32
            } else {
                0
            };
            let r = y[0].abs().max(1e-12);
            let (si, co) = y[1].sin_cos();
            let weight = (pl.p_weight as f64) * co * co + (pl.q_weight as f64) * si * si;
            let scale = r.powi(pl.quasi_degree as i32 + g_qh) * weight;
            if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            }
        } else if self.chart == ChartKind::R2 {
            1.0
        } else {
            let idx = self.vf_idx.min(sys.poincare_charts.len().saturating_sub(1));
            let Some(pc) = sys.poincare_charts.get(idx) else {
                return 1.0;
            };
            let g_deg = if use_original {
                sys.piecewise
                    .gcf_factors
                    .get(idx)
                    .and_then(|g| g.degree())
                    .unwrap_or(0) as i32
            } else {
                0
            };
            let exp = (pc.degree as i32) - 1 - i32::from(pc.sing_inf) + g_deg;
            let scale = y[1].abs().powi(exp);
            if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            }
        }
    }

    fn advance_chart(mut self, sys: &CompiledSystem) -> Option<(Self, SpherePoint)> {
        match sys.comp {
            Compactification::Poincare { .. } => {
                if self.chart != ChartKind::R2 && self.y[1] < -1e-6 {
                    return None;
                }
                let xyz = chart_to_psphere(self.y[0], self.y[1], self.chart);
                let next_chart = select_poincare_chart(xyz);
                if next_chart != self.chart {
                    let ny = psphere_to_chart(xyz, next_chart)?;
                    self.chart = next_chart;
                    self.y = ny;
                    self.vf_idx = sys.vf_index_in_chart(self.chart, self.y);
                }
                Some((self, SpherePoint::Poincare(xyz)))
            }
            Compactification::PoincareLyapunov { p, q } => {
                if self.in_cylinder {
                    let [r, theta] = self.y;
                    if !r.is_finite() || !theta.is_finite() || r <= 1e-10 {
                        return None;
                    }
                    if r > 1.0 {
                        let (si, co) = theta.sin_cos();
                        let x = co / r.powi(p as i32);
                        let y_c = si / r.powi(q as i32);
                        self.in_cylinder = false;
                        self.y = [x, y_c];
                        self.vf_idx = sys.vf_index_in_chart(ChartKind::R2, self.y);
                        Some((self, SpherePoint::PlFinite(self.y)))
                    } else {
                        Some((self, SpherePoint::PlCylinder { r, theta }))
                    }
                } else {
                    let sp = r2_to_sphere(self.y[0], self.y[1], sys.comp);
                    if let SpherePoint::PlCylinder { r, theta } = sp {
                        if r <= 1e-10 {
                            return None;
                        }
                        self.in_cylinder = true;
                        self.y = [r, theta];
                        self.vf_idx = sys.vf_index_in_cylinder(r, theta);
                    }
                    Some((self, sp))
                }
            }
        }
    }
}

/// Compute the Poincaré first-return parameter `P(s)` along segment `[p0, p1]`
/// in `cfg.section_space`, along with the initial crossing orientation sign (`+1` or `-1`)
/// and accumulated physical period `T > 0`.
fn poincare_return(
    sys: &CompiledSystem,
    cfg: &LimitCycleConfig,
    params: &IntParams,
    s: f64,
    dir: i8,
) -> Option<(f64, i8, f64)> {
    if params.validate().is_err() {
        return None;
    }
    let dx = cfg.p1[0] - cfg.p0[0];
    let dy = cfg.p1[1] - cfg.p0[1];
    let len2 = dx * dx + dy * dy;
    let len = len2.sqrt();
    if !len.is_finite() || len < 1e-12 {
        return None;
    }
    let view = cfg.section_space.to_view_mode();
    let line_val = |pt: [f64; 2]| (-dy * (pt[0] - cfg.p0[0]) + dx * (pt[1] - cfg.p0[1])) / len;
    let proj_s = |pt: [f64; 2]| ((pt[0] - cfg.p0[0]) * dx + (pt[1] - cfg.p0[1]) * dy) / len2;

    let uv0 = [cfg.p0[0] + s * dx, cfg.p0[1] + s * dy];
    let seed_sp = view_to_sphere(uv0[0], uv0[1], sys.comp, view)?;
    let mut state = StepState::from_sphere(sys, seed_sp)?;

    // Determine initial normal velocity sign in view coordinates via small forward tangent step
    let f0 = state.eval_rhs(sys, state.y, params.use_original_vf);
    let fnorm = f0[0].hypot(f0[1]);
    if !fnorm.is_finite() || fnorm < 1e-12 {
        return None;
    }
    let probe_dt = 1e-6 / fnorm;
    let probe_state = StepState {
        y: [state.y[0] + probe_dt * f0[0], state.y[1] + probe_dt * f0[1]],
        ..state
    };
    let probe_sp = probe_state.to_sphere(sys)?;
    let probe_uv = project_to_view(probe_sp, sys.comp, view)?;
    let init_vel = (line_val(probe_uv) - line_val(uv0)) / probe_dt;
    if !init_vel.is_finite() || init_vel.abs() < 1e-10 {
        return None;
    }
    let vel_sign = if init_vel > 0.0 { 1i8 } else { -1i8 };
    let want_pos_to_neg = if dir < 0 {
        init_vel > 0.0
    } else {
        init_vel < 0.0
    };

    let mut hh =
        params.step_size.abs().clamp(params.h_min, params.h_max) * if dir < 0 { -1.0 } else { 1.0 };
    let mut left_section = false;
    let leave_thresh = (1e-4 * len.min(1.0)).max(1e-7);
    let mut prev_l = 0.0_f64;
    let mut elapsed = 0.0_f64;
    let mut stepper = Dop853Stepper::new();

    for step in 0..cfg.max_steps_per_return {
        let prev_state = state;
        let mut next_y = state.y;
        let mut deriv = |st| prev_state.eval_rhs(sys, st, params.use_original_vf);
        let Ok(step_info) = stepper.step(
            &mut deriv,
            &mut next_y,
            &mut hh,
            params.h_min,
            params.h_max,
            params.tolerance,
        ) else {
            return None;
        };
        let step_h = step_info.h_taken;
        // Track piecewise separating curve crossings across all charts
        if !sys.piecewise.separating_curves.is_empty() {
            let cross = if state.in_cylinder {
                sys.detect_crossing_in_cylinder(
                    prev_state.y,
                    next_y,
                    state.vf_idx,
                    params.use_original_vf,
                    1e-9,
                )
            } else {
                sys.detect_crossing_in_chart(
                    state.chart,
                    prev_state.y,
                    next_y,
                    state.vf_idx,
                    params.use_original_vf,
                    1e-9,
                )
            };
            if let Ok(Some(ev)) = cross {
                match ev.mode {
                    FilippovMode::Sliding | FilippovMode::Escaping => return None,
                    FilippovMode::Crossing | FilippovMode::Tangent => {
                        let cross_state = StepState {
                            y: ev.point,
                            ..prev_state
                        };
                        let cross_sp = cross_state.to_sphere(sys)?;
                        let cross_uv = project_to_view(cross_sp, sys.comp, view);
                        let l_cross = cross_uv.map(line_val).filter(|v| v.is_finite());

                        // Check if the Poincaré section was crossed before the switching curve.
                        if left_section && prev_l != 0.0 {
                            if let Some(lc) = l_cross {
                                let crossing_pos_to_neg = prev_l > 0.0 && lc <= 0.0;
                                if prev_l * lc <= 0.0 && crossing_pos_to_neg == want_pos_to_neg {
                                    let dense = stepper.dense_output(&mut deriv, &step_info);
                                    let l_at = |theta: f64| -> Option<(f64, [f64; 2], [f64; 2])> {
                                        let y_mid = dense.eval(theta);
                                        let mid_state = StepState {
                                            y: y_mid,
                                            ..prev_state
                                        };
                                        let mid_sp = mid_state.to_sphere(sys)?;
                                        let mid_uv = project_to_view(mid_sp, sys.comp, view)?;
                                        let lm = line_val(mid_uv);
                                        lm.is_finite().then_some((lm, mid_uv, y_mid))
                                    };
                                    let (mut hit_uv, mut hit_h, mut hit_y) =
                                        (cross_uv.unwrap_or(uv0), ev.alpha * step_h, ev.point);
                                    let hi = ev.alpha.clamp(0.0, 1.0);
                                    if prev_l * lc <= 0.0 && hi > 0.0 {
                                        let g = |theta: f64| {
                                            l_at(theta).map(|t| t.0).unwrap_or(f64::NAN)
                                        };
                                        if let Ok(theta_star) = brent_root(&g, 0.0, hi, 1e-12, 48) {
                                            if let Some((_, m_uv, m_y)) = l_at(theta_star) {
                                                hit_uv = m_uv;
                                                hit_h = theta_star * step_h;
                                                hit_y = m_y;
                                            }
                                        }
                                    }
                                    let partial_dt = hit_h.abs()
                                        * 0.5
                                        * (prev_state.time_scale(
                                            sys,
                                            prev_state.y,
                                            params.use_original_vf,
                                        ) + prev_state.time_scale(
                                            sys,
                                            hit_y,
                                            params.use_original_vf,
                                        ));
                                    let s_ret = proj_s(hit_uv);
                                    let total_period = elapsed + partial_dt;
                                    if s_ret.is_finite() && total_period.is_finite() {
                                        return Some((s_ret, vel_sign, total_period));
                                    }
                                }
                            }
                        }

                        // Commit only the partial step up to `ev.point`, then nudge into `ev.to_region`.
                        let partial_dt = (ev.alpha.clamp(0.0, 1.0) * step_h).abs()
                            * 0.5
                            * (prev_state.time_scale(sys, prev_state.y, params.use_original_vf)
                                + cross_state.time_scale(
                                    sys,
                                    cross_state.y,
                                    params.use_original_vf,
                                ));
                        elapsed += partial_dt;

                        let sdx = next_y[0] - ev.point[0];
                        let sdy = next_y[1] - ev.point[1];
                        let slen = sdx.hypot(sdy);
                        let (ux, uy) = if slen.is_finite() && slen >= 1e-12 {
                            (sdx / slen, sdy / slen)
                        } else {
                            let f_dir = prev_state.eval_rhs(sys, ev.point, params.use_original_vf);
                            let flen = f_dir[0].hypot(f_dir[1]);
                            if !flen.is_finite() || flen < 1e-12 {
                                return None;
                            }
                            let sign = if hh < 0.0 { -1.0 } else { 1.0 };
                            (sign * f_dir[0] / flen, sign * f_dir[1] / flen)
                        };
                        let eps = 1e-7;
                        state.y = [ev.point[0] + ux * eps, ev.point[1] + uy * eps];
                        state.vf_idx = ev.to_region;
                        stepper.reset();
                        let (next_state, _) = state.advance_chart(sys)?;
                        state = next_state;
                        if let Some(lc) = l_cross {
                            if step > 2 && lc.abs() > leave_thresh {
                                left_section = true;
                            }
                            prev_l = lc;
                        } else {
                            prev_l = 0.0;
                        }
                        continue;
                    }
                }
            }
        }
        state.y = next_y;
        let step_dt = step_h.abs()
            * 0.5
            * (prev_state.time_scale(sys, prev_state.y, params.use_original_vf)
                + state.time_scale(sys, state.y, params.use_original_vf));
        let (next_state, sp) = state.advance_chart(sys)?;
        if next_state.chart != state.chart
            || next_state.in_cylinder != state.in_cylinder
            || next_state.vf_idx != state.vf_idx
        {
            stepper.reset();
        }
        state = next_state;

        let Some(uv) = project_to_view(sp, sys.comp, view) else {
            elapsed += step_dt;
            prev_l = 0.0;
            continue;
        };
        let l = line_val(uv);
        if !l.is_finite() {
            return None;
        }
        if step > 2 && l.abs() > leave_thresh {
            left_section = true;
        }
        if left_section && prev_l != 0.0 && prev_l * l <= 0.0 {
            let crossing_pos_to_neg = prev_l > 0.0 && l <= 0.0;
            if crossing_pos_to_neg == want_pos_to_neg {
                // Refine crossing inside the step directly on the DOP853 7th-order dense output
                let dense = stepper.dense_output(&mut deriv, &step_info);
                let l_at = |theta: f64| -> Option<(f64, [f64; 2], [f64; 2])> {
                    let y_mid = dense.eval(theta);
                    let mid_state = StepState {
                        y: y_mid,
                        ..prev_state
                    };
                    let mid_sp = mid_state.to_sphere(sys)?;
                    let mid_uv = project_to_view(mid_sp, sys.comp, view)?;
                    let lm = line_val(mid_uv);
                    lm.is_finite().then_some((lm, mid_uv, y_mid))
                };
                let (mut hit_uv, mut hit_h, mut hit_y) = (uv, step_h, next_y);
                let l0 = l_at(0.0).map(|t| t.0).unwrap_or(f64::NAN);
                let l1 = l_at(1.0).map(|t| t.0).unwrap_or(f64::NAN);
                if l0.is_finite() && l1.is_finite() && l0 * l1 <= 0.0 {
                    let g = |theta: f64| l_at(theta).map(|t| t.0).unwrap_or(f64::NAN);
                    if let Ok(theta_star) = brent_root(&g, 0.0, 1.0, 1e-12, 48) {
                        if let Some((_, m_uv, m_y)) = l_at(theta_star) {
                            hit_uv = m_uv;
                            hit_h = theta_star * step_h;
                            hit_y = m_y;
                        }
                    }
                }
                let partial_dt = hit_h.abs()
                    * 0.5
                    * (prev_state.time_scale(sys, prev_state.y, params.use_original_vf)
                        + prev_state.time_scale(sys, hit_y, params.use_original_vf));
                let s_ret = proj_s(hit_uv);
                let total_period = elapsed + partial_dt;
                if s_ret.is_finite() && total_period.is_finite() {
                    return Some((s_ret, vel_sign, total_period));
                }
            }
        }
        elapsed += step_dt;
        prev_l = l;
    }
    None
}

/// Search for limit cycles intersecting the transverse segment `[cfg.p0, cfg.p1]`
/// in `cfg.section_space` (`R2`, Poincaré/PL `Disc`, or directional `Chart`),
/// returning both located cycles and sampled Poincaré return-map curves.
pub fn inspect_limit_cycles(
    sys: &CompiledSystem,
    cfg: &LimitCycleConfig,
    params: &IntParams,
) -> Result<LimitCycleSearchResult, OdeError> {
    params.validate()?;
    if cfg.grid_samples < 4 {
        return Err(OdeError::InvalidInput("grid_samples must be >= 4".into()));
    }
    let view = cfg.section_space.to_view_mode();
    let mut found: Vec<LimitCycle> = Vec::new();
    let mut forward_samples: Vec<ReturnMapSample> = Vec::with_capacity(cfg.grid_samples + 1);
    let mut backward_samples: Vec<ReturnMapSample> = Vec::with_capacity(cfg.grid_samples + 1);
    let res_tol = cfg.tol * 10.0;

    type GridSample = (f64, Option<(f64, i8, f64)>);
    for dir in [1i8, -1i8] {
        let mut prev_s = 0.0_f64;
        let mut prev_sample: Option<(f64, i8)> = None;

        #[cfg(feature = "parallel")]
        let grid_results: Vec<GridSample> = {
            use rayon::prelude::*;
            (0..=cfg.grid_samples)
                .into_par_iter()
                .map(|i| {
                    let s = (i as f64) / (cfg.grid_samples as f64);
                    (s, poincare_return(sys, cfg, params, s, dir))
                })
                .collect()
        };
        #[cfg(not(feature = "parallel"))]
        let grid_results: Vec<GridSample> = (0..=cfg.grid_samples)
            .map(|i| {
                let s = (i as f64) / (cfg.grid_samples as f64);
                (s, poincare_return(sys, cfg, params, s, dir))
            })
            .collect();

        for (s, ret) in grid_results {
            let sample_entry = match ret {
                Some((p, _, period)) if p.is_finite() && period.is_finite() => ReturnMapSample {
                    s,
                    return_s: Some(p),
                    displacement: Some(p - s),
                    period: Some(period),
                },
                _ => ReturnMapSample {
                    s,
                    return_s: None,
                    displacement: None,
                    period: None,
                },
            };
            if dir > 0 {
                forward_samples.push(sample_entry);
            } else {
                backward_samples.push(sample_entry);
            }
            let cur_sample = ret.map(|(p, vs, _)| (p - s, vs));
            if let (Some((pg, pvs)), Some((cg, cvs))) = (prev_sample, cur_sample) {
                if pvs == cvs && pg.is_finite() && cg.is_finite() && pg * cg <= 0.0 {
                    let g_fn = |u: f64| {
                        poincare_return(sys, cfg, params, u, dir)
                            .filter(|(_, vs, _)| *vs == pvs)
                            .map(|(p, _, _)| p - u)
                            .unwrap_or(f64::NAN)
                    };
                    if let Ok(s_star) = brent_root(&g_fn, prev_s, s, cfg.tol.max(1e-10), 48) {
                        let Some((p_star, star_vs, period)) =
                            poincare_return(sys, cfg, params, s_star, dir)
                        else {
                            prev_s = s;
                            prev_sample = cur_sample;
                            continue;
                        };
                        if star_vs != pvs || (p_star - s_star).abs() > res_tol {
                            prev_s = s;
                            prev_sample = cur_sample;
                            continue;
                        }
                        let seed_uv = [
                            cfg.p0[0] + s_star * (cfg.p1[0] - cfg.p0[0]),
                            cfg.p0[1] + s_star * (cfg.p1[1] - cfg.p0[1]),
                        ];
                        let Some(seed_sphere) =
                            view_to_sphere(seed_uv[0], seed_uv[1], sys.comp, view)
                        else {
                            prev_s = s;
                            prev_sample = cur_sample;
                            continue;
                        };
                        let Some(st0) = StepState::from_sphere(sys, seed_sphere) else {
                            prev_s = s;
                            prev_sample = cur_sample;
                            continue;
                        };
                        let f_seed = st0.eval_rhs(sys, st0.y, params.use_original_vf);
                        if !f_seed[0].is_finite()
                            || !f_seed[1].is_finite()
                            || f_seed[0].hypot(f_seed[1]) <= 1e-6
                        {
                            prev_s = s;
                            prev_sample = cur_sample;
                            continue;
                        }
                        if found
                            .iter()
                            .any(|c| (c.section_param - s_star).abs() < 1e-3)
                        {
                            prev_s = s;
                            prev_sample = cur_sample;
                            continue;
                        }
                        let eps = 1e-4_f64;
                        let s_hi = (s_star + eps).min(1.0);
                        let s_lo = (s_star - eps).max(0.0);
                        let ds = s_hi - s_lo;
                        let p_plus = poincare_return(sys, cfg, params, s_hi, 1).map(|(p, _, _)| p);
                        let p_minus = poincare_return(sys, cfg, params, s_lo, 1).map(|(p, _, _)| p);
                        let floquet = match (p_plus, p_minus) {
                            (Some(pp), Some(pm)) if ds > 1e-12 => (pp - pm) / ds,
                            _ if ds > 1e-12 => {
                                let bm_p =
                                    poincare_return(sys, cfg, params, s_hi, -1).map(|(p, _, _)| p);
                                let bm_m =
                                    poincare_return(sys, cfg, params, s_lo, -1).map(|(p, _, _)| p);
                                match (bm_p, bm_m) {
                                    (Some(pp), Some(pm)) if (pp - pm).abs() > 1e-12 => {
                                        ds / (pp - pm)
                                    }
                                    (Some(_), Some(_)) => 2.0,
                                    _ => {
                                        if dir > 0 {
                                            0.5
                                        } else {
                                            2.0
                                        }
                                    }
                                }
                            }
                            _ => {
                                if dir > 0 {
                                    0.5
                                } else {
                                    2.0
                                }
                            }
                        };
                        let stability = if (floquet.abs() - 1.0).abs() < 1e-3 {
                            CycleStability::Neutral
                        } else if floquet.abs() < 1.0 {
                            CycleStability::Stable
                        } else {
                            CycleStability::Unstable
                        };
                        let trace_dir = if stability == CycleStability::Unstable {
                            -1i8
                        } else {
                            1i8
                        };
                        let orbit = integrate_orbit(sys, seed_sphere, trace_dir, params)?;
                        let seed_r2 = sphere_to_r2(seed_sphere, sys.comp).unwrap_or([0.0, 0.0]);
                        found.push(LimitCycle {
                            section_param: s_star,
                            seed_r2,
                            seed_sphere,
                            period,
                            floquet_multiplier: floquet,
                            stability,
                            orbit,
                        });
                    }
                }
            }
            prev_s = s;
            prev_sample = cur_sample;
        }
    }
    Ok(LimitCycleSearchResult {
        cycles: found,
        forward_samples,
        backward_samples,
    })
}

/// Search for limit cycles intersecting the transverse segment `[cfg.p0, cfg.p1]`
/// in `cfg.section_space` (`R2`, Poincaré/PL `Disc`, or directional `Chart`).
pub fn find_limit_cycles(
    sys: &CompiledSystem,
    cfg: &LimitCycleConfig,
    params: &IntParams,
) -> Result<Vec<LimitCycle>, OdeError> {
    inspect_limit_cycles(sys, cfg, params).map(|r| r.cycles)
}
