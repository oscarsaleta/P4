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

/// A computed separatrix branch ready for plotting/continuation.
#[derive(Clone, Debug)]
pub struct SeparatrixTrace {
    pub origin: [f64; 2],
    pub chart: ChartKind,
    /// `true` if stable (integrated backward), `false` if unstable (integrated forward).
    pub stable: bool,
    pub orbit: Orbit,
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

fn blow_down_point(traj: &BlowupTrajectory, t: f64) -> [f64; 2] {
    let s = traj.sep.eval(&t);
    let mut x0 = traj.point.0 + traj.matrix[0] * t + traj.matrix[1] * s;
    let mut y0 = traj.point.1 + traj.matrix[2] * t + traj.matrix[3] * s;
    for step in traj.steps.iter().rev() {
        let x1 = step.x0 + step.c1 * x0.powi(step.d1) * y0.powi(step.d2);
        let y1 = step.y0 + step.c2 * x0.powi(step.d3) * y0.powi(step.d4);
        x0 = x1;
        y0 = y1;
    }
    [x0, y0]
}

/// Integrate all separatrix branches of a single singularity.
pub fn plot_singularity_separatrices(
    sys: &CompiledSystem,
    sing: &Singularity,
    params: &IntParams,
) -> Result<Vec<SeparatrixTrace>, OdeError> {
    let mut traces = Vec::new();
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
                let stable = branch.stype < 0;
                let dir = if stable { -1i8 } else { 1i8 };
                let t_exit = find_exit_parameter(&branch.series, *epsilon);
                for sign in [1.0_f64, -1.0_f64] {
                    let mut local_pts = Vec::with_capacity(64);
                    // Properly increment t (fixing legacy math_desep.cpp bug!)
                    let steps = 40usize;
                    let h = sign * t_exit / (steps as f64);
                    let mut t = 0.0_f64;
                    for i in 0..=steps {
                        let s = branch.series.eval(&t);
                        let (lx, ly) = if b_idx == 0 { (t, s) } else { (s, t) };
                        let [cx, cy] = map_local_to_chart(*x0, *y0, *matrix, lx, ly);
                        let sp = chart_to_sphere(cx, cy, *chart, sys.comp)?;
                        local_pts.push(OrbitPoint {
                            point: sp,
                            chart: *chart,
                            connected: i > 0,
                            dir,
                        });
                        t += h;
                    }
                    let seed = local_pts
                        .last()
                        .map(|p| p.point)
                        .unwrap_or_else(|| r2_to_sphere(*x0, *y0, sys.comp));
                    let mut orbit = integrate_orbit(sys, seed, dir, params)?;
                    if let Some(first) = orbit.points.first_mut() {
                        first.connected = true;
                    }
                    local_pts.append(&mut orbit.points);
                    orbit.points = local_pts;
                    traces.push(SeparatrixTrace {
                        origin: [*x0, *y0],
                        chart: *chart,
                        stable,
                        orbit,
                    });
                }
            }
        }
        Singularity::SemiElementary {
            x0,
            y0,
            matrix,
            stype1,
            center_sep,
            hyperbolic_sep,
            epsilon,
            chart,
            ..
        } => {
            let hyp_stable = matches!(stype1, 2 | 4 | 6 | 8);
            let branches: Vec<(&Poly1<f64>, bool, bool)> = vec![
                (center_sep, matches!(stype1, 4 | 7 | 8), false),
                (hyperbolic_sep, hyp_stable, true),
            ];
            for (series, stable, swapped) in branches {
                let dir = if stable { -1i8 } else { 1i8 };
                let t_exit = find_exit_parameter(series, *epsilon);
                for sign in [1.0_f64, -1.0_f64] {
                    let s = series.eval(&(sign * t_exit));
                    let (lx, ly) = if swapped {
                        (s, sign * t_exit)
                    } else {
                        (sign * t_exit, s)
                    };
                    let [cx, cy] = map_local_to_chart(*x0, *y0, *matrix, lx, ly);
                    let seed = chart_to_sphere(cx, cy, *chart, sys.comp)?;
                    let orbit = integrate_orbit(sys, seed, dir, params)?;
                    traces.push(SeparatrixTrace {
                        origin: [*x0, *y0],
                        chart: *chart,
                        stable,
                        orbit,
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
            for traj in trajectories {
                let stable = matches!(traj.stype, 2 | 4 | 6 | 8 | 11 | 12 | 15 | 16);
                let dir = if stable { -1i8 } else { 1i8 };
                let mut local_pts = Vec::with_capacity(64);
                let steps = 40usize;
                let h = (*epsilon).max(1e-6) / (steps as f64);
                let mut t = 0.0_f64;
                for i in 0..=steps {
                    let [cx, cy] = blow_down_point(traj, t);
                    if cx.is_finite() && cy.is_finite() {
                        let sp = chart_to_sphere(cx, cy, *chart, sys.comp)?;
                        local_pts.push(OrbitPoint {
                            point: sp,
                            chart: *chart,
                            connected: i > 0,
                            dir,
                        });
                    }
                    // Fix legacy math_desep.cpp bug: increment t!
                    t += h;
                }
                let seed: SpherePoint = local_pts
                    .last()
                    .map(|p| p.point)
                    .unwrap_or_else(|| r2_to_sphere(*x0, *y0, sys.comp));
                let mut orbit = integrate_orbit(sys, seed, dir, params)?;
                if let Some(first) = orbit.points.first_mut() {
                    first.connected = true;
                }
                local_pts.append(&mut orbit.points);
                orbit.points = local_pts;
                traces.push(SeparatrixTrace {
                    origin: [*x0, *y0],
                    chart: *chart,
                    stable,
                    orbit,
                });
            }
        }
        _ => {}
    }
    Ok(traces)
}

/// Convenience helper for plotting all separatrices across a slice of singularities.
pub fn plot_all_separatrices(
    sys: &CompiledSystem,
    sings: &[Singularity],
    params: &IntParams,
) -> Result<Vec<SeparatrixTrace>, OdeError> {
    let mut out = Vec::new();
    for s in sings {
        out.extend(plot_singularity_separatrices(sys, s, params)?);
    }
    Ok(out)
}

/// Continue an existing separatrix trace from its last point.
pub fn continue_separatrix(
    sys: &CompiledSystem,
    trace: &mut SeparatrixTrace,
    params: &IntParams,
) -> Result<(), OdeError> {
    let Some(last) = trace.orbit.points.last().copied() else {
        return Ok(());
    };
    let dir = if trace.stable { -1i8 } else { 1i8 };
    let mut ext = integrate_orbit(sys, last.point, dir, params)?;
    if let Some(first) = ext.points.first_mut() {
        first.connected = true;
    }
    trace.orbit.points.append(&mut ext.points);
    trace.orbit.crossings.append(&mut ext.crossings);
    trace.orbit.stop_reason = ext.stop_reason;
    Ok(())
}

/// Silence unused import lint for `Compactification` when used through `sys.comp`.
#[allow(dead_code)]
fn _comp_marker(_: Compactification) {}
