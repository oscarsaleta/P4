//! Serializable scene/result DTOs exchanged across `p4-engine`, the `p4` CLI,
//! and the WebAssembly worker (`p4-wasm`).

use p4_analysis::{
    BendixsonDulacResult, CenterReason, ChartKind, FilippovBoundaryPoint, FilippovPointKind,
    PoincareHopfCheck, Singularity, Stability, WeakFocusKind,
};
use p4_curves::CurveTraces;
use p4_ode::{
    project_to_view, Compactification, CycleStability, FilippovMode, LimitCycle, Orbit,
    SaddleConnection, SeparatrixTrace, SpherePoint, StopReason, ViewMode,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sectors: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extended_details: Option<String>,
}

impl SingularityDto {
    pub fn from_filippov_point(
        index: usize,
        fp: &FilippovBoundaryPoint,
        comp: Compactification,
        view: ViewMode,
    ) -> Self {
        let sp = p4_ode::r2_to_sphere(fp.x0, fp.y0, comp);
        let view_pos =
            project_to_view(sp, comp, view).filter(|uv| uv[0].is_finite() && uv[1].is_finite());
        let (kind, stability) = match fp.kind {
            FilippovPointKind::PseudoEquilibrium { stability, .. } => (
                "pseudo_equilibrium",
                Some(match stability {
                    Stability::Stable => "stable".to_owned(),
                    Stability::Unstable => "unstable".to_owned(),
                }),
            ),
            FilippovPointKind::Fold { .. } => ("fold_point", None),
        };
        Self {
            index,
            kind: kind.to_owned(),
            label: fp.label.clone(),
            chart: ChartKind::R2.label().to_owned(),
            x0: fp.x0,
            y0: fp.y0,
            view_pos,
            stability,
            weakness_order: None,
            center_reason: None,
            pb_index: None,
            stype1: None,
            is_infinite: false,
            is_virtual: false,
            poincare_index: 0,
            sectors: None,
            extended_details: None,
        }
    }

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

        let (kind, stability, weakness_order, center_reason, pb_index, stype1, sectors) = match s {
            Singularity::Saddle { .. } => ("saddle", None, None, None, None, None, None),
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
                None,
            ),
            Singularity::SemiElementary { stype1, .. } => (
                "semi_elementary",
                None,
                None,
                None,
                None,
                Some(*stype1),
                None,
            ),
            Singularity::NonElementary {
                pb_index, sectors, ..
            } => (
                "non_elementary",
                None,
                None,
                None,
                Some(*pb_index),
                None,
                Some(sectors.iter().map(|sec| sec.label().to_owned()).collect()),
            ),
        };

        Self {
            index,
            kind: kind.to_owned(),
            label: s.format_log_short().trim().to_owned(),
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
            sectors,
            extended_details: Some(s.format_log_extended().trim().to_owned()),
        }
    }
}

fn default_flow_dir() -> i8 {
    1
}

/// Serializable polyline chunk with optional jump break.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PolylineDto {
    pub points: Vec<[f64; 2]>,
    pub stable: Option<bool>,
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filippov_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sep_kind: Option<String>,
    #[serde(default = "default_flow_dir")]
    pub flow_dir: i8,
}

/// One normalized direction-field arrow in view coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DirectionArrowDto {
    pub pos: [f64; 2],
    pub dir: [f64; 2],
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

pub(crate) fn stop_reason_str(sr: StopReason) -> &'static str {
    match sr {
        StopReason::MaxPoints => "max_points",
        StopReason::HitInfinity => "hit_infinity",
        StopReason::HitSliding => "hit_sliding",
        StopReason::HitEscaping => "hit_escaping",
        StopReason::HitPseudoEquilibrium => "hit_pseudo_equilibrium",
        StopReason::NonFinite => "non_finite",
    }
}

/// Serializable orbit result DTO.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrbitDto {
    pub segments: Vec<PolylineDto>,
    pub crossings: Vec<CrossingDto>,
    pub stop_reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sing_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_index: Option<usize>,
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
        let mut cur_dir: i8 = 1;
        for op in &orbit.points {
            let op_dir = if op.dir < 0 { -1 } else { 1 };
            let Some(uv) = project_to_view(op.point, comp, view)
                .filter(|p| p[0].is_finite() && p[1].is_finite())
            else {
                if cur.len() >= 2 {
                    segments.push(PolylineDto {
                        points: std::mem::take(&mut cur),
                        stable,
                        label: label.clone(),
                        filippov_mode: None,
                        sep_kind: None,
                        flow_dir: cur_dir,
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
                        filippov_mode: None,
                        sep_kind: None,
                        flow_dir: cur_dir,
                    });
                } else {
                    cur.clear();
                }
                cur_dir = op_dir;
            } else if !cur.is_empty() && op_dir != cur_dir {
                let junction = cur.last().copied();
                if cur.len() >= 2 {
                    segments.push(PolylineDto {
                        points: std::mem::take(&mut cur),
                        stable,
                        label: label.clone(),
                        filippov_mode: None,
                        sep_kind: None,
                        flow_dir: cur_dir,
                    });
                } else {
                    cur.clear();
                }
                if let Some(j) = junction {
                    cur.push(j);
                }
                cur_dir = op_dir;
            } else if cur.is_empty() {
                cur_dir = op_dir;
            }
            cur.push(uv);
        }
        if !cur.is_empty() {
            segments.push(PolylineDto {
                points: cur,
                stable,
                label,
                filippov_mode: None,
                sep_kind: None,
                flow_dir: cur_dir,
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
        let stop_reason = stop_reason_str(orbit.stop_reason).to_owned();
        Self {
            segments,
            crossings,
            stop_reason,
            sing_index: None,
            branch_index: None,
        }
    }
}

/// Serializable limit cycle result DTO.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimitCycleDto {
    pub section_param: f64,
    pub seed_r2: [f64; 2],
    #[serde(default)]
    pub seed_view: Option<[f64; 2]>,
    #[serde(default)]
    pub period: f64,
    pub floquet_multiplier: f64,
    pub stability: String,
    pub orbit: OrbitDto,
}

/// One sampled point on the Poincaré return map `g(s) = P(s) - s`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReturnMapSampleDto {
    pub s: f64,
    pub return_s: Option<f64>,
    pub displacement: Option<f64>,
    pub period: Option<f64>,
}

/// Complete return-map inspection payload for a Poincaré section search.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimitCycleSearchDto {
    pub cycles: Vec<LimitCycleDto>,
    pub p0: [f64; 2],
    pub p1: [f64; 2],
    pub section_space: String,
    pub forward_samples: Vec<ReturnMapSampleDto>,
    pub backward_samples: Vec<ReturnMapSampleDto>,
}

impl LimitCycleDto {
    pub fn from_cycle(lc: &LimitCycle, comp: Compactification, view: ViewMode) -> Self {
        let stability = match lc.stability {
            CycleStability::Stable => "stable",
            CycleStability::Unstable => "unstable",
            CycleStability::Neutral => "neutral",
        };
        let seed_view = project_to_view(lc.seed_sphere, comp, view)
            .filter(|uv| uv[0].is_finite() && uv[1].is_finite());
        Self {
            section_param: lc.section_param,
            seed_r2: lc.seed_r2,
            seed_view,
            period: lc.period,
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
    let mut dto = OrbitDto::from_orbit(&tr.orbit, comp, view, Some(tr.stable), None);
    let kind = tr.kind().as_str().to_owned();
    for seg in &mut dto.segments {
        seg.sep_kind = Some(kind.clone());
    }
    dto.sing_index = tr.sing_index;
    dto.branch_index = tr.branch_index;
    dto
}

/// Serializable metadata and plotted status for one separatrix branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeparatrixBranchInfo {
    pub sing_index: usize,
    pub branch_index: usize,
    pub kind: String,
    pub source: String,
    pub chart: String,
    pub default_epsilon: f64,
    pub active_epsilon: f64,
    pub plotted: bool,
    pub stop_reason: Option<String>,
    pub point_count: usize,
}

/// Updated separatrix scene payload returned after per-branch operations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeparatrixUpdateDto {
    pub separatrices: Vec<OrbitDto>,
    pub connections: Vec<SaddleConnectionDto>,
    pub branches: Vec<SeparatrixBranchInfo>,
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
                    filippov_mode: None,
                    sep_kind: None,
                    flow_dir: 1,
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
                filippov_mode: None,
                sep_kind: None,
                flow_dir: 1,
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
                    filippov_mode: None,
                    sep_kind: None,
                    flow_dir: 1,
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
                filippov_mode: None,
                sep_kind: None,
                flow_dir: 1,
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

/// Classify and split separating-curve polylines into `crossing`, `sliding`, `escaping`,
/// and `tangent` segments when adjacent piecewise regions exist along curve `curve_index`.
pub fn classify_separating_curve_polylines(
    traces: &CurveTraces,
    curve_index: usize,
    pw: &p4_ode::PiecewiseSystem,
    comp: Compactification,
    view: ViewMode,
) -> Vec<PolylineDto> {
    if pw.vector_fields.len() <= 1 || pw.separating_curves.is_empty() || pw.vf_regions.len() <= 1 {
        return project_curve_traces(traces, comp, view);
    }

    let n_curves = pw.separating_curves.len();
    let Some(hk) = pw.separating_curves.get(curve_index) else {
        return project_curve_traces(traces, comp, view);
    };
    let hk_x = hk.partial_x();
    let hk_y = hk.partial_y();

    let mode_at_r2 = |pt: [f64; 2]| -> Option<&'static str> {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            return None;
        }
        let signs = pw.sign_vector(pt[0], pt[1], 1e-6);
        // Find adjacent region pair agreeing on j != curve_index with +1 vs -1 at curve_index
        let mut pair: Option<(usize, usize)> = None;
        for (i, (va, sa)) in pw.vf_regions.iter().enumerate() {
            if sa.len() != n_curves {
                continue;
            }
            for (vb, sb) in pw.vf_regions.iter().skip(i + 1) {
                if sb.len() != n_curves || va == vb || sa[curve_index] == sb[curve_index] {
                    continue;
                }
                let ok_other = sa.iter().zip(sb).enumerate().all(|(j, (a, b))| {
                    j == curve_index || (a == b && (signs[j] == 0 || signs[j] == *a))
                });
                if ok_other {
                    pair = Some(if sa[curve_index] > 0 {
                        (*va, *vb)
                    } else {
                        (*vb, *va)
                    });
                    break;
                }
            }
            if pair.is_some() {
                break;
            }
        }
        let (vf_pos, vf_neg) = pair?;
        let gx = hk_x.eval(&pt[0], &pt[1]);
        let gy = hk_y.eval(&pt[0], &pt[1]);
        let fp = pw.eval_r2(pt[0], pt[1], vf_pos, true);
        let fn_ = pw.eval_r2(pt[0], pt[1], vf_neg, true);
        let lp = gx * fp[0] + gy * fp[1];
        let ln = gx * fn_[0] + gy * fn_[1];
        if !lp.is_finite() || !ln.is_finite() {
            return None;
        }
        Some(match p4_ode::classify_lie_derivatives(lp, ln, 1e-7) {
            FilippovMode::Crossing => "crossing",
            FilippovMode::Sliding => "sliding",
            FilippovMode::Escaping => "escaping",
            FilippovMode::Tangent => "tangent",
        })
    };

    let split_chart_line = |line: &[[f64; 2]],
                            to_sp: &dyn Fn([f64; 2]) -> Option<SpherePoint>,
                            out: &mut Vec<PolylineDto>| {
        let mut cur_pts: Vec<[f64; 2]> = Vec::new();
        let mut cur_mode: Option<&'static str> = None;
        for &raw in line {
            let Some(sp) = to_sp(raw) else {
                if cur_pts.len() >= 2 {
                    out.push(PolylineDto {
                        points: std::mem::take(&mut cur_pts),
                        stable: None,
                        label: None,
                        filippov_mode: cur_mode.map(str::to_owned),
                        sep_kind: None,
                        flow_dir: 1,
                    });
                } else {
                    cur_pts.clear();
                }
                cur_mode = None;
                continue;
            };
            let Some(uv) =
                project_to_view(sp, comp, view).filter(|p| p[0].is_finite() && p[1].is_finite())
            else {
                if cur_pts.len() >= 2 {
                    out.push(PolylineDto {
                        points: std::mem::take(&mut cur_pts),
                        stable: None,
                        label: None,
                        filippov_mode: cur_mode.map(str::to_owned),
                        sep_kind: None,
                        flow_dir: 1,
                    });
                } else {
                    cur_pts.clear();
                }
                cur_mode = None;
                continue;
            };
            let mode = p4_ode::sphere_to_r2(sp, comp).and_then(mode_at_r2);
            if cur_pts.is_empty() {
                cur_mode = mode;
                cur_pts.push(uv);
            } else if mode == cur_mode {
                cur_pts.push(uv);
            } else {
                // Share the transition vertex so adjacent colored segments join seamlessly
                cur_pts.push(uv);
                if cur_pts.len() >= 2 {
                    out.push(PolylineDto {
                        points: std::mem::take(&mut cur_pts),
                        stable: None,
                        label: None,
                        filippov_mode: cur_mode.map(str::to_owned),
                        sep_kind: None,
                        flow_dir: 1,
                    });
                } else {
                    cur_pts.clear();
                }
                cur_mode = mode;
                cur_pts.push(uv);
            }
        }
        if cur_pts.len() >= 2 {
            out.push(PolylineDto {
                points: cur_pts,
                stable: None,
                label: None,
                filippov_mode: cur_mode.map(str::to_owned),
                sep_kind: None,
                flow_dir: 1,
            });
        }
    };

    let mut out = Vec::new();
    let emit_chart = |lines: &[Vec<[f64; 2]>], chart: ChartKind, out: &mut Vec<PolylineDto>| {
        let to_sp = |xy: [f64; 2]| p4_ode::chart_to_sphere(xy[0], xy[1], chart, comp).ok();
        for l in lines {
            split_chart_line(l, &to_sp, out);
        }
    };
    let emit_cyl = |lines: &[Vec<[f64; 2]>], out: &mut Vec<PolylineDto>| {
        let to_sp = |rt: [f64; 2]| {
            (rt[0].is_finite() && rt[1].is_finite()).then_some(SpherePoint::PlCylinder {
                r: rt[0].clamp(0.0, 1.0),
                theta: rt[1],
            })
        };
        for l in lines {
            split_chart_line(l, &to_sp, out);
        }
    };

    match (comp, view) {
        (_, ViewMode::Plane { .. }) => emit_chart(&traces.r2, ChartKind::R2, &mut out),
        (Compactification::Poincare { .. }, ViewMode::Disc) => {
            emit_chart(&traces.r2, ChartKind::R2, &mut out);
            emit_chart(&traces.u1, ChartKind::U1, &mut out);
            emit_chart(&traces.u2, ChartKind::U2, &mut out);
            emit_chart(&traces.v1, ChartKind::V1, &mut out);
            emit_chart(&traces.v2, ChartKind::V2, &mut out);
        }
        (Compactification::PoincareLyapunov { .. }, ViewMode::Disc) => {
            emit_chart(&traces.r2, ChartKind::R2, &mut out);
            emit_cyl(&traces.cylinder, &mut out);
        }
        (Compactification::Poincare { .. }, ViewMode::Chart(c)) => {
            let lines = match c {
                ChartKind::R2 => &traces.r2,
                ChartKind::U1 => &traces.u1,
                ChartKind::U2 => &traces.u2,
                ChartKind::V1 => &traces.v1,
                ChartKind::V2 => &traces.v2,
            };
            emit_chart(lines, c, &mut out);
            if c != ChartKind::R2 {
                emit_chart(&traces.r2, ChartKind::R2, &mut out);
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
            emit_chart(lines, c, &mut out);
            if c != ChartKind::R2 {
                emit_cyl(&traces.cylinder, &mut out);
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
    #[serde(default)]
    pub fin_log_extended: String,
    #[serde(default)]
    pub inf_log_extended: String,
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

/// Serializable candidate homoclinic/heteroclinic saddle connection DTO.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SaddleConnectionDto {
    pub kind: String,
    pub from_sing: usize,
    pub to_sing: usize,
    pub min_distance: f64,
    pub alignment: f64,
    pub view_pos: Option<[f64; 2]>,
}

impl SaddleConnectionDto {
    pub fn from_connection(c: &SaddleConnection, comp: Compactification, view: ViewMode) -> Self {
        let view_pos = project_to_view(c.midpoint, comp, view)
            .filter(|uv| uv[0].is_finite() && uv[1].is_finite());
        Self {
            kind: c.kind.as_str().to_owned(),
            from_sing: c.from_sing,
            to_sing: c.to_sing,
            min_distance: c.min_distance,
            alignment: c.alignment,
            view_pos,
        }
    }
}

/// Complete Auto Portrait output payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoPortraitDto {
    pub orbits: Vec<OrbitDto>,
    pub separatrices: Vec<OrbitDto>,
    pub connections: Vec<SaddleConnectionDto>,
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
    #[serde(default)]
    pub connections: Vec<SaddleConnectionDto>,
}
