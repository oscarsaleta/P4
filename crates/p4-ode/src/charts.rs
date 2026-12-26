//! Type-safe Poincaré and Poincaré–Lyapunov `(p, q)` compactification charts
//! and bidirectional coordinate conversions.
//!
//! Replaces the untyped `pcoord[3]` union convention (`0.0` vs `1.0` tag bug)
//! from `src-gui/p4/math_charts.cpp` with [`SpherePoint`].

use p4_analysis::ChartKind;

use crate::OdeError;

/// Default threshold `sqrt(2) / 2` switching between `R2` and infinity charts.
pub const ZCOORD: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Inner finite disk radius inside the Poincaré–Lyapunov annulus view.
pub const PL_ANNULUS_RADIUS: f64 = 0.25;

/// Type-safe point on a compactified sphere/disc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpherePoint {
    /// Unit Poincaré sphere point `(X, Y, Z)` with `X^2 + Y^2 + Z^2 = 1`, `Z >= 0`.
    Poincare([f64; 3]),
    /// Finite `R2` point `(x, y)` inside a Poincaré–Lyapunov compactification.
    PlFinite([f64; 2]),
    /// Exterior Poincaré–Lyapunov cylinder point `(r, theta)` with `0 <= r <= 1`.
    PlCylinder { r: f64, theta: f64 },
}

/// Compactification type and projection parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Compactification {
    /// Standard Poincaré compactification with stereographic projection point `<= 0`
    /// (`-1.0` default; `0.0` for orthographic).
    Poincare { projection: f64 },
    /// Poincaré–Lyapunov `(p, q)` compactification.
    PoincareLyapunov { p: usize, q: usize },
}

impl Default for Compactification {
    fn default() -> Self {
        Self::Poincare { projection: -1.0 }
    }
}

/// View projection mode for rendering or interactive picking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewMode {
    /// Full Poincaré or PL unit disc (`u^2 + v^2 <= 1`).
    Disc,
    /// Planar Cartesian window `[x_min, x_max] × [y_min, y_max]`.
    Plane {
        x_min: f64,
        x_max: f64,
        y_min: f64,
        y_max: f64,
    },
    /// Individual chart view (`U1`, `U2`, `V1`, `V2`).
    Chart(ChartKind),
}

// -----------------------------------------------------------------------
// Poincaré conversions
// -----------------------------------------------------------------------

#[inline]
fn norm3_unit(a: f64, b: f64) -> f64 {
    1.0_f64.hypot(a.hypot(b))
}

pub fn r2_to_psphere(x: f64, y: f64) -> [f64; 3] {
    let s = norm3_unit(x, y);
    [x / s, y / s, 1.0 / s]
}

pub fn psphere_to_r2(p: [f64; 3]) -> Option<[f64; 2]> {
    if !p[2].is_finite() || p[2].abs() < 1e-15 {
        return None;
    }
    Some([p[0] / p[2], p[1] / p[2]])
}

pub fn psphere_to_ucircle(p: [f64; 3], projection: f64) -> [f64; 2] {
    if projection == 0.0 {
        [p[0], p[1]]
    } else {
        let k = -p[2] / (p[2] - projection);
        [(1.0 + k) * p[0], (1.0 + k) * p[1]]
    }
}

pub fn ucircle_to_psphere(u: f64, v: f64, projection: f64) -> Option<[f64; 3]> {
    let r2 = u * u + v * v;
    if !r2.is_finite() || r2 > 1.0 + 1e-12 {
        return None;
    }
    let r2 = r2.min(1.0);
    if projection == 0.0 {
        Some([u, v, (1.0 - r2).max(0.0).sqrt()])
    } else {
        let p2 = projection * projection;
        let disc = (p2 * (1.0 - r2) + r2).max(0.0).sqrt();
        let k = (disc - r2) / (p2 + r2);
        Some([(1.0 + k) * u, (1.0 + k) * v, -k * projection])
    }
}

pub fn u1_to_psphere(z1: f64, z2: f64) -> [f64; 3] {
    let s = norm3_unit(z1, z2);
    [1.0 / s, z1 / s, z2 / s]
}

pub fn v1_to_psphere(z1: f64, z2: f64) -> [f64; 3] {
    let s = norm3_unit(z1, z2);
    [-1.0 / s, z1 / s, z2 / s]
}

pub fn u2_to_psphere(z1: f64, z2: f64) -> [f64; 3] {
    let s = norm3_unit(z1, z2);
    [z1 / s, 1.0 / s, z2 / s]
}

pub fn v2_to_psphere(z1: f64, z2: f64) -> [f64; 3] {
    let s = norm3_unit(z1, z2);
    [z1 / s, -1.0 / s, z2 / s]
}

pub fn psphere_to_chart(p: [f64; 3], chart: ChartKind) -> Option<[f64; 2]> {
    match chart {
        ChartKind::R2 => psphere_to_r2(p),
        ChartKind::U1 => (p[0].abs() > 1e-15).then(|| [p[1] / p[0], p[2] / p[0]]),
        ChartKind::V1 => (p[0].abs() > 1e-15).then(|| [-p[1] / p[0], -p[2] / p[0]]),
        ChartKind::U2 => (p[1].abs() > 1e-15).then(|| [p[0] / p[1], p[2] / p[1]]),
        ChartKind::V2 => (p[1].abs() > 1e-15).then(|| [-p[0] / p[1], -p[2] / p[1]]),
    }
}

pub fn chart_to_psphere(z1: f64, z2: f64, chart: ChartKind) -> [f64; 3] {
    match chart {
        ChartKind::R2 => r2_to_psphere(z1, z2),
        ChartKind::U1 => u1_to_psphere(z1, z2),
        ChartKind::V1 => v1_to_psphere(z1, z2),
        ChartKind::U2 => u2_to_psphere(z1, z2),
        ChartKind::V2 => v2_to_psphere(z1, z2),
    }
}

/// Choose the best Poincaré chart for integrating at sphere point `p`.
pub fn select_poincare_chart(p: [f64; 3]) -> ChartKind {
    if p[2].abs() >= ZCOORD {
        ChartKind::R2
    } else if p[0].abs() >= p[1].abs() {
        if p[0] >= 0.0 {
            ChartKind::U1
        } else {
            ChartKind::V1
        }
    } else if p[1] >= 0.0 {
        ChartKind::U2
    } else {
        ChartKind::V2
    }
}

// -----------------------------------------------------------------------
// Poincaré–Lyapunov (p, q) conversions
// -----------------------------------------------------------------------

/// Solve `x^2 * z^(2p) + y^2 * z^(2q) = 1` for `z ∈ (0, 1]` using safeguarded bisection+Newton.
fn solve_pl_radius(x: f64, y: f64, p: usize, q: usize) -> f64 {
    let p = p.max(1);
    let q = q.max(1);
    if x.hypot(y) <= 1.0 {
        return 1.0;
    }
    let ax = x.abs();
    let ay = y.abs();
    let pf = p as f64;
    let qf = q as f64;
    if ax == 0.0 {
        return (-ay.ln() / qf).exp().min(1.0);
    }
    if ay == 0.0 {
        return (-ax.ln() / pf).exp().min(1.0);
    }
    let ln_ax = ax.ln();
    let ln_ay = ay.ln();
    let ln_hi = (-ln_ax / pf).min(-ln_ay / qf).min(0.0);
    let ln_lo = ln_hi - (0.5 * std::f64::consts::LN_2) / pf.min(qf);
    let mut lo = ln_lo.exp();
    let mut hi = ln_hi.exp();
    if lo <= 0.0 || !hi.is_finite() {
        return hi;
    }
    let scaled_sq = |a: f64, ln_a: f64, w: usize, z: f64| -> f64 {
        let u = a * z.powi(w as i32);
        if u.is_finite() && u > 0.0 {
            u * u
        } else {
            (2.0 * (ln_a + (w as f64) * z.ln())).exp()
        }
    };
    let mut z = 0.5 * (lo + hi);
    for _ in 0..64 {
        let ux2 = scaled_sq(ax, ln_ax, p, z);
        let uy2 = scaled_sq(ay, ln_ay, q, z);
        let fz = ux2 + uy2 - 1.0;
        if fz.abs() < 1e-13 {
            break;
        }
        if fz < 0.0 {
            lo = z;
        } else {
            hi = z;
        }
        if (hi - lo) <= 1e-14 * hi.max(f64::MIN_POSITIVE) {
            break;
        }
        let d = (2.0 * pf * ux2 + 2.0 * qf * uy2) / z;
        let cand = if d.is_finite() && d > 1e-30 {
            z - fz / d
        } else {
            0.5 * (lo + hi)
        };
        z = if cand > lo && cand < hi {
            cand
        } else {
            0.5 * (lo + hi)
        };
    }
    z
}

pub fn r2_to_plsphere(x: f64, y: f64, p: usize, q: usize) -> SpherePoint {
    if x.hypot(y) <= 1.0 {
        SpherePoint::PlFinite([x, y])
    } else {
        let r = solve_pl_radius(x, y, p, q);
        let co = x * r.powi(p as i32);
        let si = y * r.powi(q as i32);
        let theta = si.atan2(co);
        SpherePoint::PlCylinder { r, theta }
    }
}

pub fn plsphere_to_r2(pt: SpherePoint, p: usize, q: usize) -> Option<[f64; 2]> {
    match pt {
        SpherePoint::PlFinite(xy) => Some(xy),
        SpherePoint::PlCylinder { r, theta } => {
            if r.abs() < 1e-15 {
                return None;
            }
            let (si, co) = theta.sin_cos();
            Some([co / r.powi(p as i32), si / r.powi(q as i32)])
        }
        SpherePoint::Poincare(xyz) => psphere_to_r2(xyz),
    }
}

/// Map a `SpherePoint` inside PL compactification to the 2D annulus disc view (`u^2 + v^2 <= 1`).
///
/// Finite unit disc `x^2 + y^2 <= 1` maps linearly to radius `<= 0.25`;
/// cylinder `(r, theta)` with `0 <= r <= 1` maps linearly to radius `1.0 - 0.75 * r`.
pub fn plsphere_to_annulus(pt: SpherePoint) -> [f64; 2] {
    match pt {
        SpherePoint::PlFinite([x, y]) => [PL_ANNULUS_RADIUS * x, PL_ANNULUS_RADIUS * y],
        SpherePoint::PlCylinder { r, theta } => {
            let view_r = (1.0 - (1.0 - PL_ANNULUS_RADIUS) * r.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let (si, co) = theta.sin_cos();
            [view_r * co, view_r * si]
        }
        SpherePoint::Poincare(xyz) => psphere_to_ucircle(xyz, -1.0),
    }
}

/// Inverse of [`plsphere_to_annulus`].
pub fn annulus_to_plsphere(u: f64, v: f64) -> Option<SpherePoint> {
    let view_r = u.hypot(v);
    if !view_r.is_finite() || view_r > 1.0 + 1e-12 {
        return None;
    }
    if view_r <= PL_ANNULUS_RADIUS {
        Some(SpherePoint::PlFinite([
            u / PL_ANNULUS_RADIUS,
            v / PL_ANNULUS_RADIUS,
        ]))
    } else {
        let r = ((1.0 - view_r) / (1.0 - PL_ANNULUS_RADIUS)).clamp(0.0, 1.0);
        let theta = v.atan2(u);
        Some(SpherePoint::PlCylinder { r, theta })
    }
}

/// Project a [`SpherePoint`] to 2D view coordinates `[u, v]`.
pub fn project_to_view(
    pt: SpherePoint,
    comp: Compactification,
    view: ViewMode,
) -> Option<[f64; 2]> {
    match (comp, view) {
        (Compactification::Poincare { projection }, ViewMode::Disc) => match pt {
            SpherePoint::Poincare(xyz) => Some(psphere_to_ucircle(xyz, projection)),
            _ => None,
        },
        (Compactification::PoincareLyapunov { .. }, ViewMode::Disc) => {
            Some(plsphere_to_annulus(pt))
        }
        (Compactification::Poincare { .. }, ViewMode::Plane { .. }) => match pt {
            SpherePoint::Poincare(xyz) => psphere_to_r2(xyz),
            _ => None,
        },
        (Compactification::PoincareLyapunov { p, q }, ViewMode::Plane { .. }) => {
            plsphere_to_r2(pt, p, q)
        }
        (Compactification::Poincare { .. }, ViewMode::Chart(c)) => match pt {
            SpherePoint::Poincare(xyz) => psphere_to_chart(xyz, c),
            _ => None,
        },
        (Compactification::PoincareLyapunov { p, q }, ViewMode::Chart(c)) => match pt {
            SpherePoint::PlCylinder { r, theta } => {
                if c == ChartKind::R2 {
                    return plsphere_to_r2(pt, p, q);
                }
                let (si, co) = theta.sin_cos();
                let pf = p as f64;
                let qf = q as f64;
                match c {
                    ChartKind::R2 => unreachable!(),
                    ChartKind::U1 => (co > 1e-15).then(|| {
                        let z2 = r / co.powf(1.0 / pf);
                        let z1 = si / co.powf(qf / pf);
                        [z1, z2]
                    }),
                    ChartKind::V1 => (co < -1e-15).then(|| {
                        let ac = -co;
                        let z2 = r / ac.powf(1.0 / pf);
                        let z1 = si / ac.powf(qf / pf);
                        [z1, z2]
                    }),
                    ChartKind::U2 => (si > 1e-15).then(|| {
                        let z2 = r / si.powf(1.0 / qf);
                        let z1 = co / si.powf(pf / qf);
                        [z1, z2]
                    }),
                    ChartKind::V2 => (si < -1e-15).then(|| {
                        let as_ = -si;
                        let z2 = r / as_.powf(1.0 / qf);
                        let z1 = co / as_.powf(pf / qf);
                        [z1, z2]
                    }),
                }
            }
            _ => {
                let [x, y] = plsphere_to_r2(pt, p, q)?;
                match c {
                    ChartKind::R2 => Some([x, y]),
                    ChartKind::U1 => (x > 1e-15).then(|| {
                        let z2 = (1.0 / x).powf(1.0 / (p as f64));
                        [y * z2.powi(q as i32), z2]
                    }),
                    ChartKind::V1 => (x < -1e-15).then(|| {
                        let z2 = (-1.0 / x).powf(1.0 / (p as f64));
                        [y * z2.powi(q as i32), z2]
                    }),
                    ChartKind::U2 => (y > 1e-15).then(|| {
                        let z2 = (1.0 / y).powf(1.0 / (q as f64));
                        [x * z2.powi(p as i32), z2]
                    }),
                    ChartKind::V2 => (y < -1e-15).then(|| {
                        let z2 = (-1.0 / y).powf(1.0 / (q as f64));
                        [x * z2.powi(p as i32), z2]
                    }),
                }
            }
        },
    }
}

/// Convert a 2D view coordinate `[u, v]` back into a [`SpherePoint`] under `comp` and `view`.
///
/// Inverse of [`project_to_view`]; returns `None` outside the compactified disc or on `z2 = 0`.
pub fn view_to_sphere(
    u: f64,
    v: f64,
    comp: Compactification,
    view: ViewMode,
) -> Option<SpherePoint> {
    if !u.is_finite() || !v.is_finite() {
        return None;
    }
    match (comp, view) {
        (_, ViewMode::Plane { .. }) => Some(r2_to_sphere(u, v, comp)),
        (Compactification::Poincare { projection }, ViewMode::Disc) => {
            ucircle_to_psphere(u, v, projection).map(SpherePoint::Poincare)
        }
        (Compactification::PoincareLyapunov { .. }, ViewMode::Disc) => annulus_to_plsphere(u, v),
        (_, ViewMode::Chart(c)) => {
            if c != ChartKind::R2 && v.abs() < 1e-12 {
                return None;
            }
            if matches!(comp, Compactification::PoincareLyapunov { .. })
                && c != ChartKind::R2
                && v <= 0.0
            {
                return None;
            }
            chart_to_sphere(u, v, c, comp).ok()
        }
    }
}

/// Convert an `R2` Cartesian point into a [`SpherePoint`] under `comp`.
pub fn r2_to_sphere(x: f64, y: f64, comp: Compactification) -> SpherePoint {
    match comp {
        Compactification::Poincare { .. } => SpherePoint::Poincare(r2_to_psphere(x, y)),
        Compactification::PoincareLyapunov { p, q } => r2_to_plsphere(x, y, p, q),
    }
}

/// Convert a [`SpherePoint`] back to `R2` Cartesian coordinates, if finite.
pub fn sphere_to_r2(pt: SpherePoint, comp: Compactification) -> Option<[f64; 2]> {
    match comp {
        Compactification::Poincare { .. } => match pt {
            SpherePoint::Poincare(xyz) => psphere_to_r2(xyz),
            SpherePoint::PlFinite(xy) => Some(xy),
            SpherePoint::PlCylinder { .. } => None,
        },
        Compactification::PoincareLyapunov { p, q } => plsphere_to_r2(pt, p, q),
    }
}

/// Convert a chart coordinate `(z1, z2)` in `chart` into a [`SpherePoint`].
pub fn chart_to_sphere(
    z1: f64,
    z2: f64,
    chart: ChartKind,
    comp: Compactification,
) -> Result<SpherePoint, OdeError> {
    if !z1.is_finite() || !z2.is_finite() {
        return Err(OdeError::InvalidInput(
            "non-finite chart coordinates".into(),
        ));
    }
    match comp {
        Compactification::Poincare { .. } => {
            Ok(SpherePoint::Poincare(chart_to_psphere(z1, z2, chart)))
        }
        Compactification::PoincareLyapunov { p, q } => {
            if p == 0 || q == 0 {
                return Err(OdeError::InvalidInput(
                    "Poincare-Lyapunov weights p and q must be >= 1".into(),
                ));
            }
            if chart == ChartKind::R2 {
                return Ok(r2_to_plsphere(z1, z2, p, q));
            }
            let (u, co, si) = match chart {
                ChartKind::U1 => {
                    let u = solve_pl_radius(1.0, z1, p, q);
                    (u, u.powi(p as i32), z1 * u.powi(q as i32))
                }
                ChartKind::V1 => {
                    let u = solve_pl_radius(1.0, z1, p, q);
                    (u, -u.powi(p as i32), z1 * u.powi(q as i32))
                }
                ChartKind::U2 => {
                    let u = solve_pl_radius(z1, 1.0, p, q);
                    (u, z1 * u.powi(p as i32), u.powi(q as i32))
                }
                ChartKind::V2 => {
                    let u = solve_pl_radius(z1, 1.0, p, q);
                    (u, z1 * u.powi(p as i32), -u.powi(q as i32))
                }
                ChartKind::R2 => unreachable!(),
            };
            let theta = si.atan2(co);
            let r = z2.abs() * u;
            if z2.abs() < 1e-15 || r < 1e-15 {
                return Ok(SpherePoint::PlCylinder { r: 0.0, theta });
            }
            if r < 1.0 {
                return Ok(SpherePoint::PlCylinder { r, theta });
            }
            Ok(SpherePoint::PlFinite([
                co / r.powi(p as i32),
                si / r.powi(q as i32),
            ]))
        }
    }
}
