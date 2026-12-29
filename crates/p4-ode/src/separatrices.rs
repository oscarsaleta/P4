//! Separatrix seeding and integration from classified `Saddle`, `SemiElementary`,
//! and `NonElementary` (blow-up) singularities.
//!
//! Fixes the legacy `math_desep.cpp` missing `t += h` bug and missing `chart_U2` case.

use p4_analysis::{BlowupTrajectory, ChartKind, Singularity};
use p4_poly::Poly1;

use crate::charts::{chart_to_sphere, r2_to_sphere, Compactification, SpherePoint};
use crate::integrator::IntParams;
use crate::orbits::{integrate_orbit, CompiledSystem, Orbit, OrbitPoint};
use crate::OdeError;

/// Semantic kind of a separatrix branch (matching classic P4 `OT_*` constants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeparatrixKind {
    Stable,
    Unstable,
    CenterStable,
    CenterUnstable,
}

impl SeparatrixKind {
    pub fn from_flags(stable: bool, is_center: bool) -> Self {
        match (stable, is_center) {
            (true, false) => Self::Stable,
            (false, false) => Self::Unstable,
            (true, true) => Self::CenterStable,
            (false, true) => Self::CenterUnstable,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Unstable => "unstable",
            Self::CenterStable => "center_stable",
            Self::CenterUnstable => "center_unstable",
        }
    }
}

/// Origin manifold family for a separatrix branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeparatrixSource {
    Hyperbolic,
    Center,
    Blowup,
}

impl SeparatrixSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hyperbolic => "hyperbolic",
            Self::Center => "center",
            Self::Blowup => "blowup",
        }
    }
}

/// Metadata describing one integrable separatrix branch of a singularity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeparatrixBranchDesc {
    pub branch_index: usize,
    pub kind: SeparatrixKind,
    pub source: SeparatrixSource,
    pub chart: ChartKind,
    pub default_epsilon: f64,
}

/// A computed separatrix branch ready for plotting/continuation.
#[derive(Clone, Debug)]
pub struct SeparatrixTrace {
    pub origin: [f64; 2],
    pub chart: ChartKind,
    /// `true` if stable (integrated backward), `false` if unstable (integrated forward).
    pub stable: bool,
    /// `true` for center-manifold separatrices of semi-elementary singularities.
    pub is_center: bool,
    /// Optional index of the owning singularity in the study result.
    pub sing_index: Option<usize>,
    /// Optional 0-based branch index within the owning singularity.
    pub branch_index: Option<usize>,
    /// Effective `epsilon` used when seeding this separatrix branch.
    pub epsilon: f64,
    pub orbit: Orbit,
}

impl SeparatrixTrace {
    /// Semantic separatrix classification combining stability and center-manifold origin.
    pub fn kind(&self) -> SeparatrixKind {
        SeparatrixKind::from_flags(self.stable, self.is_center)
    }
}

enum BranchGeometry<'a> {
    Taylor {
        x0: f64,
        y0: f64,
        matrix: [f64; 4],
        series: &'a Poly1<f64>,
        swapped: bool,
        sign: f64,
        reduced_stable: bool,
        is_center: bool,
    },
    Blowup {
        x0: f64,
        y0: f64,
        traj: &'a BlowupTrajectory,
        reduced_stable: bool,
    },
}

struct BranchSpec<'a> {
    desc: SeparatrixBranchDesc,
    geometry: BranchGeometry<'a>,
}

/// Find exit parameter `t_exit > 0` where `t^2 + g(t)^2 ≈ epsilon^2`.
pub fn find_exit_parameter(series: &Poly1<f64>, epsilon: f64) -> f64 {
    let eps2 = epsilon * epsilon;
    let r2 = |t: f64| {
        let g = series.eval(&t);
        t * t + g * g
    };
    let mut lo = 0.0;
    let mut hi = epsilon.max(1e-8);
    for _ in 0..32 {
        let v = r2(hi);
        if !v.is_finite() || v >= eps2 {
            break;
        }
        hi *= 2.0;
    }
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        let v = r2(mid);
        if !v.is_finite() || v > eps2 {
            hi = mid;
        } else {
            lo = mid;
        }
        if (hi - lo) <= 1e-12 * hi.max(1.0) {
            break;
        }
    }
    0.5 * (lo + hi)
}

fn map_local_to_chart(x0: f64, y0: f64, matrix: [f64; 4], local_x: f64, local_y: f64) -> [f64; 2] {
    [
        x0 + matrix[0] * local_x + matrix[1] * local_y,
        y0 + matrix[2] * local_x + matrix[3] * local_y,
    ]
}

fn blow_down_xy(traj: &BlowupTrajectory, lx: f64, ly: f64) -> [f64; 2] {
    let mut x0 = traj.point.0 + traj.matrix[0] * lx + traj.matrix[1] * ly;
    let mut y0 = traj.point.1 + traj.matrix[2] * lx + traj.matrix[3] * ly;
    for step in traj.steps.iter().rev() {
        let x1 = step.x0 + step.c1 * x0.powi(step.d1) * y0.powi(step.d2);
        let y1 = step.y0 + step.c2 * x0.powi(step.d3) * y0.powi(step.d4);
        x0 = x1;
        y0 = y1;
    }
    [x0, y0]
}

fn blow_down_point(traj: &BlowupTrajectory, t: f64) -> [f64; 2] {
    blow_down_xy(traj, t, traj.sep.eval(&t))
}

/// Find exit parameter `t_exit ∈ (0, max_t]` along `traj.sep` where the blown-down
/// point reaches physical distance `target_eps` from `(x0, y0)`.
fn find_blowup_exit_parameter(traj: &BlowupTrajectory, x0: f64, y0: f64, target_eps: f64) -> f64 {
    let max_t = (target_eps * 4.0).clamp(1.0, 8.0);
    let max_local_r = (target_eps * 8.0).clamp(1.0, 16.0);
    let reached = |t: f64| -> bool {
        let s = traj.sep.eval(&t);
        if !s.is_finite() || t.hypot(s) >= max_local_r {
            return true;
        }
        let [cx, cy] = blow_down_xy(traj, t, s);
        if !cx.is_finite() || !cy.is_finite() {
            return true;
        }
        (cx - x0).hypot(cy - y0) >= target_eps
    };

    let mut lo = 0.0_f64;
    let mut hi = 1e-4_f64.min(max_t);
    for _ in 0..24 {
        if reached(hi) || hi >= max_t {
            break;
        }
        hi = (hi * 2.0).min(max_t);
    }
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if reached(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
        if (hi - lo) <= 1e-12 * hi.max(1.0) {
            break;
        }
    }
    let mid = 0.5 * (lo + hi);
    let [mx, my] = blow_down_point(traj, mid);
    if mx.is_finite() && my.is_finite() {
        mid
    } else {
        lo
    }
}

fn gcf_is_negative(
    sys: &CompiledSystem,
    chart: ChartKind,
    probe_pt: [f64; 2],
    origin: [f64; 2],
    use_original: bool,
) -> bool {
    if !use_original {
        return false;
    }
    let vf_idx = sys.vf_index_in_chart(chart, probe_pt);
    let g_probe = sys.eval_gcf_chart(chart, probe_pt, vf_idx);
    if g_probe.is_finite() && g_probe.abs() > 1e-12 {
        return g_probe < 0.0;
    }
    let orig_vf = sys.vf_index_in_chart(chart, origin);
    let g_orig = sys.eval_gcf_chart(chart, origin, orig_vf);
    g_orig.is_finite() && g_orig < 0.0
}

fn collect_branch_specs<'a>(
    sys: &CompiledSystem,
    sing: &'a Singularity,
    use_original_vf: bool,
) -> Vec<BranchSpec<'a>> {
    let mut specs = Vec::new();
    match sing {
        Singularity::Saddle {
            x0,
            y0,
            matrix,
            branches,
            epsilon,
            chart,
            ..
        } => {
            for (b_idx, branch) in branches.iter().enumerate() {
                let reduced_stable = branch.stype < 0;
                let swapped = b_idx != 0;
                let t_exit = find_exit_parameter(&branch.series, *epsilon);
                for sign in [1.0_f64, -1.0_f64] {
                    let s_exit = branch.series.eval(&(sign * t_exit));
                    let (ex, ey) = if swapped {
                        (s_exit, sign * t_exit)
                    } else {
                        (sign * t_exit, s_exit)
                    };
                    let [exit_cx, exit_cy] = map_local_to_chart(*x0, *y0, *matrix, ex, ey);
                    if *chart != ChartKind::R2 && exit_cy < 0.0 {
                        continue;
                    }
                    let flip = gcf_is_negative(
                        sys,
                        *chart,
                        [exit_cx, exit_cy],
                        [*x0, *y0],
                        use_original_vf,
                    );
                    let stable = if flip {
                        !reduced_stable
                    } else {
                        reduced_stable
                    };
                    let branch_index = specs.len();
                    specs.push(BranchSpec {
                        desc: SeparatrixBranchDesc {
                            branch_index,
                            kind: SeparatrixKind::from_flags(stable, false),
                            source: SeparatrixSource::Hyperbolic,
                            chart: *chart,
                            default_epsilon: *epsilon,
                        },
                        geometry: BranchGeometry::Taylor {
                            x0: *x0,
                            y0: *y0,
                            matrix: *matrix,
                            series: &branch.series,
                            swapped,
                            sign,
                            reduced_stable,
                            is_center: false,
                        },
                    });
                }
            }
        }
        Singularity::SemiElementary {
            x0,
            y0,
            matrix,
            stype1,
            stype2,
            center_sep,
            hyperbolic_sep,
            epsilon,
            chart,
            ..
        } => {
            let hyp_stable = matches!(stype1, 2 | 4 | 6 | 8);
            let mut branches: Vec<(&'a Poly1<f64>, bool, bool)> = Vec::new();
            if *chart == ChartKind::R2 {
                branches.push((center_sep, false, false));
                branches.push((hyperbolic_sep, hyp_stable, true));
            } else if *stype2 == 0 {
                // Infinite point where equator is center: trace only the transverse hyperbolic branch.
                branches.push((hyperbolic_sep, hyp_stable, true));
            } else {
                // Infinite point where equator is hyperbolic: trace only the transverse center branch.
                branches.push((center_sep, false, false));
            }
            for (series, fixed_stable, swapped) in branches {
                let t_exit = find_exit_parameter(series, *epsilon);
                let is_center = !swapped;
                for sign in [1.0_f64, -1.0_f64] {
                    let reduced_stable = if swapped {
                        fixed_stable
                    } else {
                        match *stype1 {
                            1 | 2 => sign < 0.0,
                            3 | 4 => sign > 0.0,
                            5 | 6 => false,
                            7 | 8 => true,
                            _ => fixed_stable,
                        }
                    };
                    let s_exit = series.eval(&(sign * t_exit));
                    let (ex, ey) = if swapped {
                        (s_exit, sign * t_exit)
                    } else {
                        (sign * t_exit, s_exit)
                    };
                    let [exit_cx, exit_cy] = map_local_to_chart(*x0, *y0, *matrix, ex, ey);
                    if *chart != ChartKind::R2 && exit_cy < 0.0 {
                        continue;
                    }
                    let flip = gcf_is_negative(
                        sys,
                        *chart,
                        [exit_cx, exit_cy],
                        [*x0, *y0],
                        use_original_vf,
                    );
                    let stable = if flip {
                        !reduced_stable
                    } else {
                        reduced_stable
                    };
                    let branch_index = specs.len();
                    specs.push(BranchSpec {
                        desc: SeparatrixBranchDesc {
                            branch_index,
                            kind: SeparatrixKind::from_flags(stable, is_center),
                            source: if is_center {
                                SeparatrixSource::Center
                            } else {
                                SeparatrixSource::Hyperbolic
                            },
                            chart: *chart,
                            default_epsilon: *epsilon,
                        },
                        geometry: BranchGeometry::Taylor {
                            x0: *x0,
                            y0: *y0,
                            matrix: *matrix,
                            series,
                            swapped,
                            sign,
                            reduced_stable,
                            is_center,
                        },
                    });
                }
            }
        }
        Singularity::NonElementary {
            x0,
            y0,
            epsilon,
            trajectories,
            chart,
            ..
        } => {
            let default_eps = (*epsilon).max(1e-6);
            for traj in trajectories {
                let reduced_stable = matches!(traj.stype, 2 | 4 | 6 | 8 | 11 | 12 | 15 | 16);
                let t_exit = find_blowup_exit_parameter(traj, *x0, *y0, default_eps);
                if t_exit <= 0.0 {
                    continue;
                }
                let [exit_cx, exit_cy] = blow_down_point(traj, t_exit);
                if !exit_cx.is_finite() || !exit_cy.is_finite() {
                    continue;
                }
                if *chart != ChartKind::R2 && exit_cy < 0.0 {
                    continue;
                }
                let flip =
                    gcf_is_negative(sys, *chart, [exit_cx, exit_cy], [*x0, *y0], use_original_vf);
                let stable = if flip {
                    !reduced_stable
                } else {
                    reduced_stable
                };
                let branch_index = specs.len();
                specs.push(BranchSpec {
                    desc: SeparatrixBranchDesc {
                        branch_index,
                        kind: SeparatrixKind::from_flags(stable, false),
                        source: SeparatrixSource::Blowup,
                        chart: *chart,
                        default_epsilon: default_eps,
                    },
                    geometry: BranchGeometry::Blowup {
                        x0: *x0,
                        y0: *y0,
                        traj,
                        reduced_stable,
                    },
                });
            }
        }
        _ => {}
    }
    specs
}

fn validate_epsilon_override(epsilon_override: Option<f64>) -> Result<(), OdeError> {
    if let Some(eps) = epsilon_override {
        if !eps.is_finite() || eps <= 0.0 {
            return Err(OdeError::InvalidInput(
                "separatrix epsilon must be finite and positive".into(),
            ));
        }
    }
    Ok(())
}

fn integrate_branch_spec(
    sys: &CompiledSystem,
    spec: &BranchSpec<'_>,
    epsilon_override: Option<f64>,
    params: &IntParams,
) -> Result<SeparatrixTrace, OdeError> {
    validate_epsilon_override(epsilon_override)?;
    let chart = spec.desc.chart;
    let branch_index = spec.desc.branch_index;
    match spec.geometry {
        BranchGeometry::Taylor {
            x0,
            y0,
            matrix,
            series,
            swapped,
            sign,
            reduced_stable,
            is_center,
        } => {
            let effective_eps = epsilon_override.unwrap_or(spec.desc.default_epsilon);
            let t_exit = find_exit_parameter(series, effective_eps);
            let s_exit = series.eval(&(sign * t_exit));
            let (ex, ey) = if swapped {
                (s_exit, sign * t_exit)
            } else {
                (sign * t_exit, s_exit)
            };
            let [exit_cx, exit_cy] = map_local_to_chart(x0, y0, matrix, ex, ey);
            if !exit_cx.is_finite() || !exit_cy.is_finite() {
                return Err(OdeError::NonFinite(
                    "separatrix exit point is non-finite".into(),
                ));
            }
            if chart != ChartKind::R2 && exit_cy < 0.0 {
                return Err(OdeError::InvalidInput(
                    "separatrix exit point left chart half-plane".into(),
                ));
            }
            let flip = gcf_is_negative(
                sys,
                chart,
                [exit_cx, exit_cy],
                [x0, y0],
                params.use_original_vf,
            );
            let stable = if flip {
                !reduced_stable
            } else {
                reduced_stable
            };
            let dir = if stable { -1i8 } else { 1i8 };
            let mut local_pts = Vec::with_capacity(64);
            let steps = 40usize;
            let h = sign * t_exit / (steps as f64);
            let mut t = 0.0_f64;
            for i in 0..=steps {
                let s = series.eval(&t);
                let (lx, ly) = if swapped { (s, t) } else { (t, s) };
                let [cx, cy] = map_local_to_chart(x0, y0, matrix, lx, ly);
                if !cx.is_finite() || !cy.is_finite() || (chart != ChartKind::R2 && cy < 0.0) {
                    break;
                }
                let sp = chart_to_sphere(cx, cy, chart, sys.comp)?;
                local_pts.push(OrbitPoint {
                    point: sp,
                    chart,
                    connected: i > 0,
                    dir,
                });
                t += h;
            }
            let seed = local_pts
                .last()
                .map(|p| p.point)
                .unwrap_or_else(|| r2_to_sphere(x0, y0, sys.comp));
            let mut orbit = integrate_orbit(sys, seed, dir, params)?;
            if local_pts.is_empty() {
                local_pts = orbit.points;
            } else {
                local_pts.extend(orbit.points.into_iter().skip(1));
            }
            orbit.points = local_pts;
            Ok(SeparatrixTrace {
                origin: [x0, y0],
                chart,
                stable,
                is_center,
                sing_index: None,
                branch_index: Some(branch_index),
                epsilon: effective_eps,
                orbit,
            })
        }
        BranchGeometry::Blowup {
            x0,
            y0,
            traj,
            reduced_stable,
        } => {
            let effective_eps = epsilon_override
                .unwrap_or(spec.desc.default_epsilon)
                .max(1e-6);
            let t_exit = find_blowup_exit_parameter(traj, x0, y0, effective_eps);
            if t_exit <= 0.0 {
                return Err(OdeError::InvalidInput(
                    "blow-up separatrix exit parameter collapsed to zero".into(),
                ));
            }
            let [exit_cx, exit_cy] = blow_down_point(traj, t_exit);
            if !exit_cx.is_finite() || !exit_cy.is_finite() {
                return Err(OdeError::NonFinite(
                    "blow-up separatrix exit point is non-finite".into(),
                ));
            }
            if chart != ChartKind::R2 && exit_cy < 0.0 {
                return Err(OdeError::InvalidInput(
                    "blow-up separatrix exit point left chart half-plane".into(),
                ));
            }
            let flip = gcf_is_negative(
                sys,
                chart,
                [exit_cx, exit_cy],
                [x0, y0],
                params.use_original_vf,
            );
            let stable = if flip {
                !reduced_stable
            } else {
                reduced_stable
            };
            let dir = if stable { -1i8 } else { 1i8 };

            let mut local_pts = Vec::with_capacity(64);
            let origin_sp = chart_to_sphere(x0, y0, chart, sys.comp)?;
            let steps = 40usize;
            let h = t_exit / (steps as f64);
            let mut t = 0.0_f64;
            for i in 0..=steps {
                let [cx, cy] = if i == 0 {
                    [x0, y0]
                } else {
                    blow_down_point(traj, t)
                };
                if !cx.is_finite() || !cy.is_finite() || (chart != ChartKind::R2 && cy < 0.0) {
                    break;
                }
                let sp = chart_to_sphere(cx, cy, chart, sys.comp)?;
                local_pts.push(OrbitPoint {
                    point: sp,
                    chart,
                    connected: i > 0,
                    dir,
                });
                t += h;
            }

            let seed: SpherePoint = local_pts.last().map(|p| p.point).unwrap_or(origin_sp);
            let mut orbit = integrate_orbit(sys, seed, dir, params)?;
            if local_pts.is_empty() {
                local_pts = orbit.points;
            } else {
                local_pts.extend(orbit.points.into_iter().skip(1));
            }
            orbit.points = local_pts;
            Ok(SeparatrixTrace {
                origin: [x0, y0],
                chart,
                stable,
                is_center: false,
                sing_index: None,
                branch_index: Some(branch_index),
                epsilon: effective_eps,
                orbit,
            })
        }
    }
}

/// Enumerate all integrable separatrix branches of a single singularity.
pub fn list_singularity_branches(
    sys: &CompiledSystem,
    sing: &Singularity,
    use_original_vf: bool,
) -> Vec<SeparatrixBranchDesc> {
    collect_branch_specs(sys, sing, use_original_vf)
        .into_iter()
        .map(|spec| spec.desc)
        .collect()
}

/// Integrate a single separatrix branch of a singularity with an optional `epsilon` override.
pub fn plot_single_separatrix(
    sys: &CompiledSystem,
    sing: &Singularity,
    branch_index: usize,
    epsilon_override: Option<f64>,
    params: &IntParams,
) -> Result<SeparatrixTrace, OdeError> {
    params.validate()?;
    validate_epsilon_override(epsilon_override)?;
    let specs = collect_branch_specs(sys, sing, params.use_original_vf);
    let spec = specs.get(branch_index).ok_or_else(|| {
        OdeError::InvalidInput(format!(
            "invalid separatrix branch index {branch_index} (count = {})",
            specs.len()
        ))
    })?;
    integrate_branch_spec(sys, spec, epsilon_override, params)
}

/// Integrate all separatrix branches of a single singularity.
pub fn plot_singularity_separatrices(
    sys: &CompiledSystem,
    sing: &Singularity,
    params: &IntParams,
) -> Result<Vec<SeparatrixTrace>, OdeError> {
    params.validate()?;
    let specs = collect_branch_specs(sys, sing, params.use_original_vf);
    let mut traces = Vec::with_capacity(specs.len());
    for spec in &specs {
        traces.push(integrate_branch_spec(sys, spec, None, params)?);
    }
    Ok(traces)
}

/// Convenience helper for plotting all separatrices across a slice of singularities.
pub fn plot_all_separatrices(
    sys: &CompiledSystem,
    sings: &[Singularity],
    params: &IntParams,
) -> Result<Vec<SeparatrixTrace>, OdeError> {
    #[cfg(feature = "parallel")]
    let per_sing: Result<Vec<Vec<SeparatrixTrace>>, OdeError> = {
        use rayon::prelude::*;
        sings
            .par_iter()
            .enumerate()
            .map(|(idx, s)| {
                let mut traces = plot_singularity_separatrices(sys, s, params)?;
                for t in &mut traces {
                    t.sing_index = Some(idx);
                }
                Ok(traces)
            })
            .collect()
    };
    #[cfg(not(feature = "parallel"))]
    let per_sing: Result<Vec<Vec<SeparatrixTrace>>, OdeError> = sings
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            let mut traces = plot_singularity_separatrices(sys, s, params)?;
            for t in &mut traces {
                t.sing_index = Some(idx);
            }
            Ok(traces)
        })
        .collect();
    let mut out = Vec::new();
    for mut traces in per_sing? {
        out.append(&mut traces);
    }
    Ok(out)
}

/// Continue an existing separatrix trace from its last point.
pub fn continue_separatrix(
    sys: &CompiledSystem,
    trace: &mut SeparatrixTrace,
    params: &IntParams,
) -> Result<(), OdeError> {
    params.validate()?;
    let Some(last) = trace.orbit.points.last().copied() else {
        return Ok(());
    };
    let dir = if last.dir < 0 { -1i8 } else { 1i8 };
    let mut ext = integrate_orbit(sys, last.point, dir, params)?;
    trace.orbit.points.extend(ext.points.into_iter().skip(1));
    trace.orbit.crossings.append(&mut ext.crossings);
    trace.orbit.stop_reason = ext.stop_reason;
    Ok(())
}

/// Silence unused import lint for `Compactification` when used through `sys.comp`.
#[allow(dead_code)]
fn _comp_marker(_: Compactification) {}
