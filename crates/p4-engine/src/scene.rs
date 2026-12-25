//! Serializable scene/result DTOs exchanged across `p4-engine`, the `p4` CLI,
//! and the WebAssembly worker (`p4-wasm`).

use p4_analysis::{
    BendixsonDulacResult, CenterReason, ChartKind, PoincareHopfCheck, Singularity, Stability,
    WeakFocusKind,
};
use p4_curves::CurveTraces;
use p4_ode::{
    project_to_view, Compactification, CycleStability, FilippovMode, LimitCycle, Orbit,
    SeparatrixTrace, SpherePoint, StopReason, ViewMode,
};
use serde::{Deserialize, Serialize};

/// Serializable singularity summary with projected 2D position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SingularityDto {
    pub index: usize,
    pub kind: String,
    pub label: String,
    pub chart: String,
    pub x0: f64,
    pub y0: f64,
    pub view_pos: Option<[f64; 2]>,
    pub stability: Option<String>,
    pub weakness_order: Option<usize>,
    pub center_reason: Option<String>,
    pub pb_index: Option<i32>,
    pub stype1: Option<i8>,
    pub is_infinite: bool,
    #[serde(default)]
    pub is_virtual: bool,
    #[serde(default)]
    pub poincare_index: i32,
}

impl SingularityDto {
    pub fn from_singularity(
        index: usize,
        s: &Singularity,
        is_infinite: bool,
        is_virtual: bool,
        comp: Compactification,
        view: ViewMode,
    ) -> Self {
        let (x0, y0) = s.position();
        let chart = s.chart();
        let sp = p4_ode::chart_to_sphere(x0, y0, chart, comp).ok();
        let view_pos = sp
            .and_then(|p| project_to_view(p, comp, view))
            .filter(|uv| uv[0].is_finite() && uv[1].is_finite());

        let (kind, stability, weakness_order, center_reason, pb_index, stype1) = match s {
            Singularity::Saddle { .. } => ("saddle", None, None, None, None, None),
            Singularity::Node { stability, .. } => (
                "node",
                Some(match stability {
                    Stability::Stable => "stable".to_owned(),
                    Stability::Unstable => "unstable".to_owned(),
                }),
                None,
                None,
                None,
                None,
            ),
            Singularity::StrongFocus { stability, .. } => (
                "strong_focus",
                Some(match stability {
                    Stability::Stable => "stable".to_owned(),
                    Stability::Unstable => "unstable".to_owned(),
                }),
                None,
                None,
                None,
                None,
            ),
            Singularity::WeakFocus {
                kind,
                weakness_order,
                center_reason,
                ..
            } => (
                match kind {
                    WeakFocusKind::Center => "center",
                    _ => "weak_focus",
                },
                match kind {
                    WeakFocusKind::Stable => Some("stable".to_owned()),
                    WeakFocusKind::Unstable => Some("unstable".to_owned()),
                    _ => None,
                },
                *weakness_order,
                center_reason.map(|r| {
                    match r {
                        CenterReason::Hamiltonian => "hamiltonian",
                        CenterReason::QuadraticBautin => "quadratic_bautin",
                        CenterReason::LinearPlusCubic => "linear_plus_cubic",
                    }
                    .to_owned()
                }),
                None,
                None,
            ),
            Singularity::SemiElementary { stype1, .. } => {
                ("semi_elementary", None, None, None, None, Some(*stype1))
            }
            Singularity::NonElementary { pb_index, .. } => {
                ("non_elementary", None, None, None, Some(*pb_index), None)
            }
        };

        Self {
            index,
            kind: kind.to_owned(),
            label: s.format_log().trim().to_owned(),
            chart: chart.label().to_owned(),
            x0,
            y0,
            view_pos,
            stability,
            weakness_order,
            center_reason,
            pb_index,
            stype1,
            is_infinite,
            is_virtual,
            poincare_index: s.poincare_index(),
        }
    }
}

/// Serializable polyline chunk with optional jump break.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PolylineDto {
    pub points: Vec<[f64; 2]>,
    pub stable: Option<bool>,
    pub label: Option<String>,
}

/// Serializable crossing event DTO.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrossingDto {
    pub curve_index: usize,
    pub point: [f64; 2],
    pub from_region: usize,
    pub to_region: usize,
    pub mode: String,
}

/// Serializable orbit result DTO.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrbitDto {
    pub segments: Vec<PolylineDto>,
    pub crossings: Vec<CrossingDto>,
    pub stop_reason: String,
}

impl OrbitDto {
    pub fn from_orbit(
        orbit: &Orbit,
        comp: Compactification,
        view: ViewMode,
        stable: Option<bool>,
        label: Option<String>,
    ) -> Self {
        let mut segments = Vec::new();
        let mut cur: Vec<[f64; 2]> = Vec::new();
        for op in &orbit.points {
            let Some(uv) = project_to_view(op.point, comp, view)
                .filter(|p| p[0].is_finite() && p[1].is_finite())
            else {
                if cur.len() >= 2 {
                    segments.push(PolylineDto {
                        points: std::mem::take(&mut cur),
                        stable,
                        label: label.clone(),
                    });
                } else {
                    cur.clear();
                }
                continue;
            };
            if !op.connected && !cur.is_empty() {
                if cur.len() >= 2 {
                    segments.push(PolylineDto {
                        points: std::mem::take(&mut cur),
                        stable,
                        label: label.clone(),
                    });
                } else {
                    cur.clear();
                }
            }
            cur.push(uv);
        }
        if !cur.is_empty() {
            segments.push(PolylineDto {
                points: cur,
                stable,
                label,
            });
        }
        let crossings = orbit
            .crossings
            .iter()
            .map(|c| CrossingDto {
                curve_index: c.curve_index,
                point: c.point,
                from_region: c.from_region,
                to_region: c.to_region,
                mode: match c.mode {
                    FilippovMode::Crossing => "crossing",
                    FilippovMode::Sliding => "sliding",
                    FilippovMode::Escaping => "escaping",
                    FilippovMode::Tangent => "tangent",
                }
                .to_owned(),
            })
            .collect();
        let stop_reason = match orbit.stop_reason {
            StopReason::MaxPoints => "max_points",
            StopReason::HitInfinity => "hit_infinity",
            StopReason::HitSliding => "hit_sliding",
            StopReason::HitEscaping => "hit_escaping",
            StopReason::NonFinite => "non_finite",
        }
        .to_owned();
        Self {
            segments,
            crossings,
            stop_reason,
        }
    }
}

/// Serializable limit cycle result DTO.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimitCycleDto {
    pub section_param: f64,
    pub seed_r2: [f64; 2],
    pub floquet_multiplier: f64,
    pub stability: String,
    pub orbit: OrbitDto,
}

impl LimitCycleDto {
    pub fn from_cycle(lc: &LimitCycle, comp: Compactification, view: ViewMode) -> Self {
        let stability = match lc.stability {
            CycleStability::Stable => "stable",
            CycleStability::Unstable => "unstable",
            CycleStability::Neutral => "neutral",
        };
        Self {
            section_param: lc.section_param,
            seed_r2: lc.seed_r2,
            floquet_multiplier: lc.floquet_multiplier,
            stability: stability.to_owned(),
            orbit: OrbitDto::from_orbit(
                &lc.orbit,
                comp,
                view,
                Some(lc.stability == CycleStability::Stable),
                Some(format!("LC ({stability})")),
            ),
        }
    }
}

/// Serializable separatrix trace DTO.
pub fn separatrix_to_dto(tr: &SeparatrixTrace, comp: Compactification, view: ViewMode) -> OrbitDto {
    OrbitDto::from_orbit(&tr.orbit, comp, view, Some(tr.stable), None)
}

/// Project a chart trace polyline list into the target `ViewMode`,
/// splitting segments cleanly across discontinuities or non-finite values.
pub fn project_chart_polylines(
    lines: &[Vec<[f64; 2]>],
    chart: ChartKind,
    comp: Compactification,
    view: ViewMode,
) -> Vec<PolylineDto> {
    let mut out = Vec::new();
    for line in lines {
        let mut pts = Vec::with_capacity(line.len());
        for &[x, y] in line {
            let projected = p4_ode::chart_to_sphere(x, y, chart, comp)
                .ok()
                .and_then(|sp| project_to_view(sp, comp, view))
                .filter(|uv| uv[0].is_finite() && uv[1].is_finite());
            if let Some(uv) = projected {
                pts.push(uv);
            } else if pts.len() >= 2 {
                out.push(PolylineDto {
                    points: std::mem::take(&mut pts),
                    stable: None,
                    label: None,
                });
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            out.push(PolylineDto {
                points: pts,
                stable: None,
                label: None,
            });
        }
    }
    out
}

/// Project Poincaré–Lyapunov cylinder traces (`[r, theta]`) into `view`.
pub fn project_cylinder_polylines(
    lines: &[Vec<[f64; 2]>],
    comp: Compactification,
    view: ViewMode,
) -> Vec<PolylineDto> {
    let mut out = Vec::new();
    for line in lines {
        let mut pts = Vec::with_capacity(line.len());
        for &[r, theta] in line {
            let projected = if r.is_finite() && theta.is_finite() {
                let sp = SpherePoint::PlCylinder {
                    r: r.clamp(0.0, 1.0),
                    theta,
                };
                project_to_view(sp, comp, view).filter(|uv| uv[0].is_finite() && uv[1].is_finite())
            } else {
                None
            };
            if let Some(uv) = projected {
                pts.push(uv);
            } else if pts.len() >= 2 {
                out.push(PolylineDto {
                    points: std::mem::take(&mut pts),
                    stable: None,
                    label: None,
                });
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            out.push(PolylineDto {
                points: pts,
                stable: None,
                label: None,
            });
        }
    }
    out
}

/// Project all relevant charts of a [`CurveTraces`] bundle into `view`.
pub fn project_curve_traces(
    traces: &CurveTraces,
    comp: Compactification,
    view: ViewMode,
) -> Vec<PolylineDto> {
    let mut out = Vec::new();
    match (comp, view) {
        (_, ViewMode::Plane { .. }) => {
            out.extend(project_chart_polylines(
                &traces.r2,
                ChartKind::R2,
                comp,
                view,
            ));
        }
        (Compactification::Poincare { .. }, ViewMode::Disc) => {
            out.extend(project_chart_polylines(
                &traces.r2,
                ChartKind::R2,
                comp,
                view,
            ));
            out.extend(project_chart_polylines(
                &traces.u1,
                ChartKind::U1,
                comp,
                view,
            ));
            out.extend(project_chart_polylines(
                &traces.u2,
                ChartKind::U2,
                comp,
                view,
            ));
            out.extend(project_chart_polylines(
                &traces.v1,
                ChartKind::V1,
                comp,
                view,
            ));
            out.extend(project_chart_polylines(
                &traces.v2,
                ChartKind::V2,
                comp,
                view,
            ));
        }
        (Compactification::PoincareLyapunov { .. }, ViewMode::Disc) => {
            out.extend(project_chart_polylines(
                &traces.r2,
                ChartKind::R2,
                comp,
                view,
            ));
            out.extend(project_cylinder_polylines(&traces.cylinder, comp, view));
        }
        (Compactification::Poincare { .. }, ViewMode::Chart(c)) => {
            let lines = match c {
                ChartKind::R2 => &traces.r2,
                ChartKind::U1 => &traces.u1,
                ChartKind::U2 => &traces.u2,
                ChartKind::V1 => &traces.v1,
                ChartKind::V2 => &traces.v2,
            };
            out.extend(project_chart_polylines(lines, c, comp, view));
            if c != ChartKind::R2 {
                out.extend(project_chart_polylines(
                    &traces.r2,
                    ChartKind::R2,
                    comp,
                    view,
                ));
            }
        }
        (Compactification::PoincareLyapunov { .. }, ViewMode::Chart(c)) => {
            let lines = match c {
                ChartKind::R2 => &traces.r2,
                ChartKind::U1 => &traces.u1,
                ChartKind::U2 => &traces.u2,
                ChartKind::V1 => &traces.v1,
                ChartKind::V2 => &traces.v2,
            };
            out.extend(project_chart_polylines(lines, c, comp, view));
            if c != ChartKind::R2 {
                out.extend(project_cylinder_polylines(&traces.cylinder, comp, view));
            }
        }
    }
    out
}

/// Project a `SpherePoint` list directly to `[u, v]`.
pub fn project_point_to_view(
    pt: SpherePoint,
    comp: Compactification,
    view: ViewMode,
) -> Option<[f64; 2]> {
    project_to_view(pt, comp, view).filter(|uv| uv[0].is_finite() && uv[1].is_finite())
}

/// Serializable Poincaré–Hopf index sum diagnostic on `S²`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoincareHopfDto {
    pub applicable: bool,
    pub finite_sum: i32,
    pub infinite_sum: i32,
    pub sphere_sum: i32,
    pub expected: i32,
    pub valid: bool,
    pub note: String,
}

impl From<&PoincareHopfCheck> for PoincareHopfDto {
    fn from(ph: &PoincareHopfCheck) -> Self {
        Self {
            applicable: ph.applicable,
            finite_sum: ph.finite_sum,
            infinite_sum: ph.infinite_sum,
            sphere_sum: ph.sphere_sum,
            expected: ph.expected,
            valid: ph.valid,
            note: ph.note.clone(),
        }
    }
}

/// Serializable Bendixson–Dulac divergence diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BendixsonDulacDto {
    pub divergence_expr: String,
    pub sign: String,
    pub no_limit_cycles: bool,
    pub summary: String,
}

impl From<&BendixsonDulacResult> for BendixsonDulacDto {
    fn from(bd: &BendixsonDulacResult) -> Self {
        Self {
            divergence_expr: bd.divergence_expr.clone(),
            sign: bd.sign.as_str().to_owned(),
            no_limit_cycles: bd.no_limit_cycles,
            summary: bd.summary.clone(),
        }
    }
}

/// Complete study result serialized as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StudyResult {
    pub singularities: Vec<SingularityDto>,
    pub gcf_curves: Vec<PolylineDto>,
    pub separating_curves: Vec<PolylineDto>,
    pub fin_log: String,
    pub inf_log: String,
    pub used_numeric_constants: bool,
    pub sing_inf: bool,
    pub p: usize,
    pub q: usize,
    #[serde(default)]
    pub poincare_hopf: Option<PoincareHopfDto>,
    #[serde(default)]
    pub hamiltonian: Option<String>,
    #[serde(default)]
    pub bendixson_dulac: Option<BendixsonDulacDto>,
}

/// Complete re-projected scene snapshot across all study and overlay layers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneSnapshot {
    pub study: StudyResult,
    pub orbits: Vec<OrbitDto>,
    pub separatrices: Vec<OrbitDto>,
    pub limit_cycles: Vec<LimitCycleDto>,
    pub arbitrary_curves: Vec<PolylineDto>,
    pub isoclines: Vec<PolylineDto>,
}
