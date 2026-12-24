//! Limit cycle finder using a transverse Poincaré section, bounded **Brent**
//! root-finding on `g(s) = P(s) - s`, Floquet multiplier `μ = P'(s*)` stability
//! classification, and backward integration for repelling cycles.
//!
//! Fixes the legacy midpoint-only accuracy, missing stability classification, and
//! forward-integration-of-repelling-cycles bug (`src-gui/p4/math_limitcycles.cpp:412`).

use crate::charts::r2_to_sphere;
use crate::integrator::{brent_root, rk78_step, IntParams};
use crate::orbits::{integrate_orbit, CompiledSystem, Orbit};
use crate::OdeError;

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

/// A located limit cycle with precision seed, Floquet multiplier, and full orbit.
#[derive(Clone, Debug)]
pub struct LimitCycle {
    /// Section parameter `s* ∈ [0, 1]` along `[p0, p1]`.
    pub section_param: f64,
    /// Exact crossing point `[x*, y*]` on the Poincaré section.
    pub seed_r2: [f64; 2],
    /// Estimated Floquet multiplier `μ = P'(s*)`.
    pub floquet_multiplier: f64,
    pub stability: CycleStability,
    pub orbit: Orbit,
}

/// Configuration for transverse section limit cycle search.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitCycleConfig {
    pub p0: [f64; 2],
    pub p1: [f64; 2],
    pub grid_samples: usize,
    pub max_steps_per_return: usize,
    pub tol: f64,
}

impl Default for LimitCycleConfig {
    fn default() -> Self {
        Self {
            p0: [0.5, 0.0],
            p1: [4.0, 0.0],
            grid_samples: 60,
            max_steps_per_return: 4000,
            tol: 1e-8,
        }
    }
}

/// Compute the Poincaré first-return parameter `P(s)` along segment `[p0, p1]`
/// along with the sign of the initial normal velocity (`+1` or `-1`).
fn poincare_return(
    sys: &CompiledSystem,
    cfg: &LimitCycleConfig,
    params: &IntParams,
    s: f64,
    dir: i8,
) -> Option<(f64, i8)> {
    let dx = cfg.p1[0] - cfg.p0[0];
    let dy = cfg.p1[1] - cfg.p0[1];
    let len2 = dx * dx + dy * dy;
    let len = len2.sqrt();
    if !len.is_finite() || len < 1e-12 {
        return None;
    }
    // Unit-normalized signed Euclidean distance to segment line
    let line_val = |pt: [f64; 2]| (-dy * (pt[0] - cfg.p0[0]) + dx * (pt[1] - cfg.p0[1])) / len;
    let proj_s = |pt: [f64; 2]| ((pt[0] - cfg.p0[0]) * dx + (pt[1] - cfg.p0[1]) * dy) / len2;

    let mut y = [cfg.p0[0] + s * dx, cfg.p0[1] + s * dy];
    let mut hh =
        params.step_size.abs().clamp(params.h_min, params.h_max) * if dir < 0 { -1.0 } else { 1.0 };
    let mut left_section = false;
    let leave_thresh = (1e-4 * len.min(1.0)).max(1e-7);
    let mut prev_l = 0.0_f64;
    let mut vf_idx = sys.piecewise.vf_index_at(y[0], y[1]);

    // Determine initial normal velocity sign so we count full-period same-direction returns
    let f0 = sys.eval_chart(
        p4_analysis::ChartKind::R2,
        y,
        vf_idx,
        params.use_original_vf,
    );
    let init_vel = (-dy * f0[0] + dx * f0[1]) / len;
    if !init_vel.is_finite() || init_vel.abs() < 1e-12 {
        return None;
    }
    let vel_sign = if init_vel > 0.0 { 1i8 } else { -1i8 };
    let want_pos_to_neg = if dir < 0 {
        init_vel > 0.0
    } else {
        init_vel < 0.0
    };

    for step in 0..cfg.max_steps_per_return {
        let prev_y = y;
        let step_h = hh;
        let step_ok = rk78_step(
            &|st| {
                sys.eval_chart(
                    p4_analysis::ChartKind::R2,
                    st,
                    vf_idx,
                    params.use_original_vf,
                )
            },
            &mut y,
            &mut hh,
            params.h_min,
            params.h_max,
            params.tolerance,
        );
        if step_ok.is_err() {
            return None;
        }
        // Track piecewise separating curve crossings so P5 limit cycles work accurately
        if !sys.piecewise.separating_curves.is_empty() {
            if let Ok(Some(ev)) =
                sys.piecewise
                    .detect_crossing(prev_y, y, vf_idx, params.use_original_vf, 1e-9)
            {
                match ev.mode {
                    crate::piecewise::FilippovMode::Sliding
                    | crate::piecewise::FilippovMode::Escaping => return None,
                    _ => {
                        vf_idx = ev.to_region;
                    }
                }
            }
        }
        let l = line_val(y);
        if !l.is_finite() {
            return None;
        }
        if step > 2 && l.abs() > leave_thresh {
            left_section = true;
        }
        if left_section && prev_l != 0.0 && prev_l * l <= 0.0 {
            let crossing_pos_to_neg = prev_l > 0.0 && l <= 0.0;
            if crossing_pos_to_neg == want_pos_to_neg {
                // Refine crossing by bisecting the final RK7(8) step to |l| <= 1e-12
                let mut h_lo = 0.0_f64;
                let mut h_hi = step_h;
                let mut hit = y;
                for _ in 0..40 {
                    let h_mid = 0.5 * (h_lo + h_hi);
                    let mut y_mid = prev_y;
                    let mut h_tmp = h_mid;
                    let ok = rk78_step(
                        &|st| {
                            sys.eval_chart(
                                p4_analysis::ChartKind::R2,
                                st,
                                vf_idx,
                                params.use_original_vf,
                            )
                        },
                        &mut y_mid,
                        &mut h_tmp,
                        h_mid.abs().max(1e-15),
                        h_mid.abs().max(1e-15),
                        params.tolerance,
                    );
                    if ok.is_err() {
                        break;
                    }
                    let l_mid = line_val(y_mid);
                    if !l_mid.is_finite() {
                        break;
                    }
                    hit = y_mid;
                    if l_mid.abs() <= 1e-12 {
                        break;
                    }
                    if (prev_l > 0.0) == (l_mid > 0.0) {
                        h_lo = h_mid;
                    } else {
                        h_hi = h_mid;
                    }
                }
                let s_ret = proj_s(hit);
                if s_ret.is_finite() {
                    return Some((s_ret, vel_sign));
                }
            }
        }
        prev_l = l;
    }
    None
}

/// Search for limit cycles intersecting the transverse segment `[cfg.p0, cfg.p1]`.
///
/// Scans both forward (for attracting cycles) and backward (for repelling cycles),
/// refines fixed points `P(s) - s = 0` via bounded Brent root-finding, verifies the
/// return residual, estimates Floquet multipliers, and integrates repelling cycles
/// backward so they stay on the cycle.
pub fn find_limit_cycles(
    sys: &CompiledSystem,
    cfg: &LimitCycleConfig,
    params: &IntParams,
) -> Result<Vec<LimitCycle>, OdeError> {
    if cfg.grid_samples < 4 {
        return Err(OdeError::InvalidInput("grid_samples must be >= 4".into()));
    }
    let mut found: Vec<LimitCycle> = Vec::new();
    let res_tol = cfg.tol * 10.0;

    for dir in [1i8, -1i8] {
        let mut prev_s = 0.0_f64;
        let mut prev_sample: Option<(f64, i8)> = None;

        for i in 0..=cfg.grid_samples {
            let s = (i as f64) / (cfg.grid_samples as f64);
            let cur_sample = poincare_return(sys, cfg, params, s, dir).map(|(p, vs)| (p - s, vs));
            if let (Some((pg, pvs)), Some((cg, cvs))) = (prev_sample, cur_sample) {
                if pvs == cvs && pg.is_finite() && cg.is_finite() && pg * cg <= 0.0 {
                    let g_fn = |u: f64| {
                        poincare_return(sys, cfg, params, u, dir)
                            .filter(|(_, vs)| *vs == pvs)
                            .map(|(p, _)| p - u)
                            .unwrap_or(f64::NAN)
                    };
                    if let Ok(s_star) = brent_root(&g_fn, prev_s, s, cfg.tol.max(1e-10), 48) {
                        // Verify fixed-point residual and distance from equilibria (rejects jump discontinuities & foci)
                        let Some((p_star, star_vs)) =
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
                        let seed_r2 = [
                            cfg.p0[0] + s_star * (cfg.p1[0] - cfg.p0[0]),
                            cfg.p0[1] + s_star * (cfg.p1[1] - cfg.p0[1]),
                        ];
                        let vf0_idx = sys.piecewise.vf_index_at(seed_r2[0], seed_r2[1]);
                        let f_seed = sys.eval_chart(
                            p4_analysis::ChartKind::R2,
                            seed_r2,
                            vf0_idx,
                            params.use_original_vf,
                        );
                        if !f_seed[0].is_finite()
                            || !f_seed[1].is_finite()
                            || f_seed[0].hypot(f_seed[1]) <= 1e-6
                        {
                            prev_s = s;
                            prev_sample = cur_sample;
                            continue;
                        }
                        // Deduplicate against already found cycles
                        if found
                            .iter()
                            .any(|c| (c.section_param - s_star).abs() < 1e-3)
                        {
                            prev_s = s;
                            prev_sample = cur_sample;
                            continue;
                        }
                        // Estimate Floquet multiplier mu = P'(s*) in FORWARD time (or 1 / P_-'(s*) if backward)
                        let eps = 1e-4_f64;
                        let s_hi = (s_star + eps).min(1.0);
                        let s_lo = (s_star - eps).max(0.0);
                        let ds = s_hi - s_lo;
                        let p_plus = poincare_return(sys, cfg, params, s_hi, 1).map(|(p, _)| p);
                        let p_minus = poincare_return(sys, cfg, params, s_lo, 1).map(|(p, _)| p);
                        let floquet = match (p_plus, p_minus) {
                            (Some(pp), Some(pm)) if ds > 1e-12 => (pp - pm) / ds,
                            _ if dir < 0 && ds > 1e-12 => {
                                let bm_p =
                                    poincare_return(sys, cfg, params, s_hi, -1).map(|(p, _)| p);
                                let bm_m =
                                    poincare_return(sys, cfg, params, s_lo, -1).map(|(p, _)| p);
                                match (bm_p, bm_m) {
                                    (Some(pp), Some(pm)) if (pp - pm).abs() > 1e-12 => {
                                        ds / (pp - pm)
                                    }
                                    _ => 2.0,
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
                        // Integrate repelling cycles BACKWARD (fixing math_limitcycles.cpp:412!)
                        let trace_dir = if stability == CycleStability::Unstable {
                            -1i8
                        } else {
                            1i8
                        };
                        let orbit = integrate_orbit(
                            sys,
                            r2_to_sphere(seed_r2[0], seed_r2[1], sys.comp),
                            trace_dir,
                            params,
                        )?;
                        found.push(LimitCycle {
                            section_param: s_star,
                            seed_r2,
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
    Ok(found)
}
