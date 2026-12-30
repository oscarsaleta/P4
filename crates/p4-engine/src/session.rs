//! Interactive, WASM-safe P4 study session.

use std::collections::BTreeMap;

use p4_analysis::{
    analyze_filippov_boundary_points, study_vector_field_mpf, study_vector_field_rbig, ChartKind,
    FilippovBoundaryPoint, Singularity, StudyConfig, StudyType,
};
use p4_curves::{
    isocline_poly, trace_poly_bundle_f64, trace_poly_bundle_rbig, CurveTraces, TraceConfig,
};
use p4_ode::{
    compute_auto_portrait, continue_separatrix, detect_saddle_connections, find_limit_cycles,
    inspect_limit_cycles, integrate_orbit, list_singularity_branches, plot_all_separatrices,
    plot_single_separatrix, plot_singularity_separatrices, r2_to_sphere, AutoPortraitConfig,
    Compactification, CompiledSystem, IntParams, LimitCycle, LimitCycleConfig, Orbit,
    PiecewiseSystem, SaddleConnection, SectionSpace, SeparatrixTrace, ViewMode,
};
use p4_poly::parser::{parse_poly2_expr, resolve_params, ParamValue, ParsedPoly};
use p4_poly::{Poly2, RBig, Vf2};

use crate::project::{
    IntegrationSettings, Project, StudyMode, VectorFieldSpec, ViewKind, ViewSettings,
};
use crate::scene::{
    classify_separating_curve_polylines, project_curve_traces, separatrix_to_dto, stop_reason_str,
    AutoPortraitDto, BendixsonDulacDto, DirectionArrowDto, LimitCycleDto, LimitCycleSearchDto,
    OrbitDto, PoincareHopfDto, PolylineDto, ReturnMapSampleDto, SaddleConnectionDto, SceneSnapshot,
    SeparatrixBranchInfo, SeparatrixUpdateDto, SingularityDto, StudyResult,
};
use crate::EngineError;

fn to_study_config(project: &Project) -> StudyConfig {
    let s = &project.study;
    StudyConfig {
        numeric: s.numeric,
        precision: s.precision.clamp(1, 30),
        // Working decimal digits are always sized automatically: max(2 * precision + 20, 40).
        precision0: 0,
        epsilon: s.epsilon.max(1e-8),
        test_sep: s.test_sep,
        taylor_level: s.taylor_level.clamp(2, 32),
        numeric_level: s.numeric_level.clamp(2, 32),
        max_level: s.max_level.clamp(1, 32),
        weakness_level: s.weakness_level.min(12),
        p_weight: s.p.max(1),
        q_weight: s.q.max(1),
        save_all: false,
    }
}

fn to_study_type(project: &Project) -> StudyType {
    let s = &project.study;
    match s.mode {
        StudyMode::All => StudyType::All,
        StudyMode::FiniteOnly => StudyType::FiniteOnly,
        StudyMode::InfiniteOnly => StudyType::InfiniteOnly,
        StudyMode::OnePoint => StudyType::OnePoint {
            x0: s.x0,
            y0: s.y0,
            x_min: s.x_min,
            x_max: s.x_max,
            y_min: s.y_min,
            y_max: s.y_max,
        },
    }
}

fn to_int_params(project: &Project) -> IntParams {
    let i = &project.integration;
    IntParams {
        h_min: i.h_min.max(1e-12),
        h_max: i.h_max.max(i.h_min.max(1e-12)),
        step_size: i.step_size.max(1e-10),
        tolerance: i.tolerance.max(1e-14),
        max_points: i.max_points.clamp(1, 50_000),
        branch_h_min: i.branch_h_min.max(1e-10),
        use_original_vf: i.use_original_vf,
    }
}

pub fn compactification_of(project: &Project) -> Compactification {
    if project.study.p == 1 && project.study.q == 1 {
        Compactification::Poincare {
            projection: project.view.projection,
        }
    } else {
        Compactification::PoincareLyapunov {
            p: project.study.p.max(1),
            q: project.study.q.max(1),
        }
    }
}

fn validate_projection(projection: f64) -> Result<(), EngineError> {
    if !projection.is_finite() || projection > 0.0 {
        return Err(EngineError::InvalidProject(format!(
            "view projection pole must be finite and <= 0, got {projection}"
        )));
    }
    Ok(())
}

fn validate_view(view: &ViewSettings) -> Result<(), EngineError> {
    validate_projection(view.projection)?;
    if !view.x_min.is_finite()
        || !view.x_max.is_finite()
        || !view.y_min.is_finite()
        || !view.y_max.is_finite()
    {
        return Err(EngineError::InvalidProject(
            "view bounds must be finite".into(),
        ));
    }
    if view.x_min >= view.x_max || view.y_min >= view.y_max {
        return Err(EngineError::InvalidProject(
            "view bounds must satisfy x_min < x_max and y_min < y_max".into(),
        ));
    }
    Ok(())
}

pub fn compactification_for_view(
    project: &Project,
    view: &ViewSettings,
) -> Result<Compactification, EngineError> {
    validate_view(view)?;
    if project.study.p == 1 && project.study.q == 1 {
        Ok(Compactification::Poincare {
            projection: view.projection,
        })
    } else {
        Ok(Compactification::PoincareLyapunov {
            p: project.study.p.max(1),
            q: project.study.q.max(1),
        })
    }
}

fn validate_regions(project: &Project) -> Result<(), EngineError> {
    let n_vf = project.vector_fields.len();
    let n_curves = project.separating_curves.len();
    for (i, r) in project.vf_regions.iter().enumerate() {
        if r.index >= n_vf {
            return Err(EngineError::InvalidProject(format!(
                "vf_regions[{i}].index {} out of range (num_vf = {n_vf})",
                r.index
            )));
        }
        if r.signs.len() != n_curves {
            return Err(EngineError::InvalidProject(format!(
                "vf_regions[{i}].signs length {} does not match separating_curves count {n_curves}",
                r.signs.len()
            )));
        }
        if r.signs.iter().any(|&s| s != -1 && s != 1) {
            return Err(EngineError::InvalidProject(format!(
                "vf_regions[{i}].signs must contain only -1 or 1"
            )));
        }
    }
    for (i, r) in project.curve_regions.iter().enumerate() {
        if r.index >= n_curves {
            return Err(EngineError::InvalidProject(format!(
                "curve_regions[{i}].index {} out of range (num_curves = {n_curves})",
                r.index
            )));
        }
        if r.signs.len() != n_curves {
            return Err(EngineError::InvalidProject(format!(
                "curve_regions[{i}].signs length {} does not match separating_curves count {n_curves}",
                r.signs.len()
            )));
        }
        if r.signs.iter().any(|&s| s != -1 && s != 0 && s != 1) {
            return Err(EngineError::InvalidProject(format!(
                "curve_regions[{i}].signs must contain only -1, 0, or 1"
            )));
        }
    }
    Ok(())
}

fn validate_bounds(bounds: [f64; 4]) -> Result<(), EngineError> {
    if bounds.iter().any(|v| !v.is_finite()) {
        return Err(EngineError::InvalidProject(
            "curve bounds must be finite".into(),
        ));
    }
    if bounds[1] <= bounds[0] || bounds[3] <= bounds[2] {
        return Err(EngineError::InvalidProject(
            "curve max bounds must exceed min bounds".into(),
        ));
    }
    Ok(())
}

pub fn view_mode_of(vs: &ViewSettings) -> ViewMode {
    match vs.kind {
        ViewKind::Disc => ViewMode::Disc,
        ViewKind::Plane => ViewMode::Plane {
            x_min: vs.x_min,
            x_max: vs.x_max,
            y_min: vs.y_min,
            y_max: vs.y_max,
        },
        ViewKind::U1 => ViewMode::Chart(ChartKind::U1),
        ViewKind::U2 => ViewMode::Chart(ChartKind::U2),
        ViewKind::V1 => ViewMode::Chart(ChartKind::V1),
        ViewKind::V2 => ViewMode::Chart(ChartKind::V2),
    }
}

struct ParsedVfSpec {
    p: ParsedPoly,
    q: ParsedPoly,
    user_gcf: Option<ParsedPoly>,
    params: BTreeMap<String, ParamValue>,
    used_num: bool,
}

fn parse_vf_spec(spec: &VectorFieldSpec, prec_digits: usize) -> Result<ParsedVfSpec, EngineError> {
    let defs: Vec<(&str, &str)> = spec
        .params
        .iter()
        .map(|ps| (ps.label.as_str(), ps.value.as_str()))
        .collect();
    let (params, mut used_num) = resolve_params(&defs, prec_digits)?;
    let p = parse_poly2_expr(&spec.xdot, &params, prec_digits)?;
    let q = parse_poly2_expr(&spec.ydot, &params, prec_digits)?;
    used_num |= p.used_numeric_constants() || q.used_numeric_constants();

    let gcf_trim = spec.gcf.trim();
    let user_gcf = if gcf_trim.is_empty() || gcf_trim == "0" {
        None
    } else {
        let g = parse_poly2_expr(gcf_trim, &params, prec_digits)?;
        used_num |= g.used_numeric_constants();
        Some(g)
    };
    Ok(ParsedVfSpec {
        p,
        q,
        user_gcf,
        params,
        used_num,
    })
}

fn compile_for_comp(
    compiled: Option<&CompiledSystem>,
    comp: Compactification,
) -> Result<std::borrow::Cow<'_, CompiledSystem>, EngineError> {
    let sys = compiled.ok_or(EngineError::NotStudied)?;
    if sys.comp == comp {
        Ok(std::borrow::Cow::Borrowed(sys))
    } else {
        match (sys.comp, comp) {
            (Compactification::Poincare { .. }, Compactification::Poincare { .. }) => {
                let mut cloned = sys.clone();
                cloned.comp = comp;
                Ok(std::borrow::Cow::Owned(cloned))
            }
            _ => Ok(std::borrow::Cow::Owned(CompiledSystem::compile(
                sys.piecewise.clone(),
                comp,
            )?)),
        }
    }
}

fn validate_epsilon_override(epsilon_override: Option<f64>) -> Result<(), EngineError> {
    if let Some(eps) = epsilon_override {
        if !eps.is_finite() || eps <= 0.0 {
            return Err(EngineError::InvalidProject(
                "separatrix epsilon must be finite and positive".into(),
            ));
        }
    }
    Ok(())
}

/// Interactive stateful session owning compiled ODE system, study results, and
/// view-independent plotted overlays so switching views re-projects cleanly.
pub struct Session {
    project: Project,
    compiled: Option<CompiledSystem>,
    reduced_rbig: Vec<Option<Vf2<RBig>>>,
    shared_params: BTreeMap<String, ParamValue>,
    /// `(singularity, is_infinite, vf_index, is_virtual)`
    singularities: Vec<(Singularity, bool, usize, bool)>,
    filippov_points: Vec<FilippovBoundaryPoint>,
    gcf_traces: Vec<CurveTraces>,
    sep_traces: Vec<CurveTraces>,
    orbits: Vec<Orbit>,
    separatrices: Vec<SeparatrixTrace>,
    connections: Vec<SaddleConnection>,
    limit_cycles: Vec<LimitCycle>,
    arbitrary_curves: Vec<CurveTraces>,
    isoclines: Vec<CurveTraces>,
    fin_log: String,
    inf_log: String,
    fin_log_extended: String,
    inf_log_extended: String,
    sing_inf: bool,
    used_numeric_constants: bool,
    poincare_hopf: Option<PoincareHopfDto>,
    hamiltonian: Option<String>,
    bendixson_dulac: Option<BendixsonDulacDto>,
}

impl Session {
    pub fn new(project: Project) -> Result<Self, EngineError> {
        if project.vector_fields.is_empty() {
            return Err(EngineError::InvalidProject(
                "project must contain at least one vector field".into(),
            ));
        }
        if project.study.p == 0 || project.study.q == 0 {
            return Err(EngineError::InvalidProject(
                "weights p and q must be positive".into(),
            ));
        }
        validate_view(&project.view)?;
        validate_regions(&project)?;
        Ok(Self {
            project,
            compiled: None,
            reduced_rbig: Vec::new(),
            shared_params: BTreeMap::new(),
            singularities: Vec::new(),
            filippov_points: Vec::new(),
            gcf_traces: Vec::new(),
            sep_traces: Vec::new(),
            orbits: Vec::new(),
            separatrices: Vec::new(),
            connections: Vec::new(),
            limit_cycles: Vec::new(),
            arbitrary_curves: Vec::new(),
            isoclines: Vec::new(),
            fin_log: String::new(),
            inf_log: String::new(),
            fin_log_extended: String::new(),
            inf_log_extended: String::new(),
            sing_inf: false,
            used_numeric_constants: false,
            poincare_hopf: None,
            hamiltonian: None,
            bendixson_dulac: None,
        })
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Update RK7(8) integration parameters live without re-running the study.
    pub fn set_integration(&mut self, settings: IntegrationSettings) -> Result<(), EngineError> {
        if !settings.h_min.is_finite()
            || !settings.h_max.is_finite()
            || !settings.step_size.is_finite()
            || !settings.tolerance.is_finite()
            || !settings.branch_h_min.is_finite()
        {
            return Err(EngineError::InvalidProject(
                "integration parameters must be finite".into(),
            ));
        }
        if settings.h_min <= 0.0 {
            return Err(EngineError::InvalidProject(
                "h_min must be strictly positive".into(),
            ));
        }
        if settings.h_max <= 0.0 {
            return Err(EngineError::InvalidProject(
                "h_max must be strictly positive".into(),
            ));
        }
        if settings.h_min > settings.h_max {
            return Err(EngineError::InvalidProject(
                "h_min must be less than or equal to h_max".into(),
            ));
        }
        if settings.step_size <= 0.0 {
            return Err(EngineError::InvalidProject(
                "step_size must be strictly positive".into(),
            ));
        }
        if settings.tolerance <= 0.0 {
            return Err(EngineError::InvalidProject(
                "tolerance must be strictly positive".into(),
            ));
        }
        if settings.branch_h_min <= 0.0 {
            return Err(EngineError::InvalidProject(
                "branch_h_min must be strictly positive".into(),
            ));
        }
        if settings.max_points == 0 {
            return Err(EngineError::InvalidProject(
                "max_points must be at least 1".into(),
            ));
        }
        self.project.integration = settings;
        Ok(())
    }

    pub fn undo_orbit(&mut self) {
        self.orbits.pop();
    }

    pub fn clear_orbits(&mut self) {
        self.orbits.clear();
    }

    pub fn clear_separatrices(&mut self) {
        self.separatrices.clear();
        self.connections.clear();
    }

    pub fn undo_arbitrary_curve(&mut self) {
        self.arbitrary_curves.pop();
    }

    pub fn clear_arbitrary_curves(&mut self) {
        self.arbitrary_curves.clear();
    }

    pub fn undo_isocline(&mut self) {
        self.isoclines.pop();
    }

    pub fn clear_isoclines(&mut self) {
        self.isoclines.clear();
    }

    pub fn undo_limit_cycle(&mut self) {
        self.limit_cycles.pop();
    }

    pub fn clear_limit_cycles(&mut self) {
        self.limit_cycles.clear();
    }

    /// Execute the full qualitative study across all vector field pieces.
    pub fn study(
        &mut self,
        on_progress: &mut dyn FnMut(f64, &str),
        is_cancelled: &dyn Fn() -> bool,
    ) -> Result<StudyResult, EngineError> {
        validate_view(&self.project.view)?;
        validate_regions(&self.project)?;
        let cfg = to_study_config(&self.project);
        let work = cfg.working_digits();
        let stype = to_study_type(&self.project);
        let comp = compactification_for_view(&self.project, &self.project.view)?;
        let view = view_mode_of(&self.project.view);

        let n_vf = self.project.vector_fields.len();
        let n_curves = self.project.separating_curves.len();
        let total_steps = (n_vf + n_curves).max(1) as f64;

        let mut orig_fields = Vec::with_capacity(n_vf);
        let mut red_fields = Vec::with_capacity(n_vf);
        let mut red_rbig_fields: Vec<Option<Vf2<RBig>>> = Vec::with_capacity(n_vf);
        let mut gcf_factors = Vec::with_capacity(n_vf);
        let mut all_sings: Vec<(Singularity, bool, usize, bool)> = Vec::new();
        let mut gcf_traces = Vec::new();
        let mut shared_params = BTreeMap::new();
        let mut fin_log = String::new();
        let mut inf_log = String::new();
        let mut fin_log_extended = String::new();
        let mut inf_log_extended = String::new();
        let mut used_num_any = false;
        let mut sing_inf_any = false;
        let mut poincare_hopf: Option<PoincareHopfDto> = None;
        let mut hamiltonian: Option<String> = None;
        let mut bendixson_dulac: Option<BendixsonDulacDto> = None;

        let trace_cfg = TraceConfig::with_bounds(
            self.project.view.x_min.min(-5.0),
            self.project.view.x_max.max(5.0),
            self.project.view.y_min.min(-5.0),
            self.project.view.y_max.max(5.0),
        );

        for (i, vf_spec) in self.project.vector_fields.iter().enumerate() {
            if is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            on_progress(
                (i as f64) / total_steps,
                &format!("Studying vector field {}...", i + 1),
            );

            let ParsedVfSpec {
                p: p_parsed,
                q: q_parsed,
                user_gcf: gcf_parsed,
                params: params_i,
                used_num,
            } = parse_vf_spec(vf_spec, work)?;
            if i == 0 {
                shared_params = params_i;
            }
            used_num_any |= used_num;

            let (res, red_r_opt) = match (&p_parsed, &q_parsed) {
                (ParsedPoly::Exact(pr), ParsedPoly::Exact(qr)) => {
                    let ug = match gcf_parsed {
                        Some(ParsedPoly::Exact(ref g)) => Some(g),
                        Some(ParsedPoly::Numeric { .. }) => {
                            return Err(EngineError::InvalidProject(
                                "explicit GCF with numeric constants is not yet supported in exact mode".into(),
                            ));
                        }
                        None => None,
                    };
                    let r = study_vector_field_rbig(pr, qr, ug, &stype, &cfg)?;
                    let red_r = if let Some(g) = ug {
                        if g.degree().unwrap_or(0) > 0 {
                            let rp = p4_poly::gcd::exact_div_poly2_rbig(pr, g)?
                                .unwrap_or_else(|| pr.clone());
                            let rq = p4_poly::gcd::exact_div_poly2_rbig(qr, g)?
                                .unwrap_or_else(|| qr.clone());
                            Vf2 { p: rp, q: rq }
                        } else {
                            Vf2 {
                                p: pr.clone(),
                                q: qr.clone(),
                            }
                        }
                    } else {
                        let g_red = p4_poly::gcd::reduce_vf_gcd_rbig(pr, qr)?;
                        Vf2 {
                            p: g_red.p,
                            q: g_red.q,
                        }
                    };
                    (r, Some(red_r))
                }
                _ => {
                    if gcf_parsed.is_some() {
                        return Err(EngineError::InvalidProject(
                            "explicit GCF is not supported with numeric constants; set GCF to 0 for auto".into(),
                        ));
                    }
                    let pm = p_parsed.to_mpf(work);
                    let qm = q_parsed.to_mpf(work);
                    (study_vector_field_mpf(&pm, &qm, &stype, &cfg)?, None)
                }
            };
            red_rbig_fields.push(red_r_opt);

            if n_vf > 1 {
                fin_log.push_str(&format!("=== Region VF #{i} ===\n"));
                inf_log.push_str(&format!("=== Region VF #{i} ===\n"));
                fin_log_extended.push_str(&format!("=== Region VF #{i} ===\n"));
                inf_log_extended.push_str(&format!("=== Region VF #{i} ===\n"));
            } else if n_curves == 0 {
                poincare_hopf = Some(PoincareHopfDto::from(&res.poincare_hopf));
                hamiltonian = res.hamiltonian_expr.clone();
                bendixson_dulac = Some(BendixsonDulacDto::from(&res.bendixson_dulac));
            }
            fin_log.push_str(&res.fin_log);
            inf_log.push_str(&res.inf_log);
            fin_log_extended.push_str(&res.fin_log_extended);
            inf_log_extended.push_str(&res.inf_log_extended);

            for s in res.finite_singularities {
                all_sings.push((s, false, i, false));
            }
            if let Some(ref inf) = res.infinite {
                sing_inf_any |= inf.sing_inf;
                for s in &inf.u1_v1_sings {
                    all_sings.push((s.clone(), true, i, false));
                }
                for s in &inf.u2_v2_sings {
                    all_sings.push((s.clone(), true, i, false));
                }
            }

            if res.gcf.had_common_factor {
                gcf_traces.push(trace_poly_bundle_f64(
                    &res.gcf.gcf,
                    cfg.p_weight,
                    cfg.q_weight,
                    &trace_cfg,
                )?);
            }

            orig_fields.push(res.gcf.orig);
            red_fields.push(res.gcf.reduced);
            gcf_factors.push(res.gcf.gcf);
        }

        // Parse and trace separating curves using piece 0's parameter map
        let mut sep_polys = Vec::with_capacity(n_curves);
        let mut sep_polys_rbig: Vec<Option<Poly2<RBig>>> = Vec::with_capacity(n_curves);
        let mut sep_traces = Vec::new();
        for (k, cs) in self.project.separating_curves.iter().enumerate() {
            if is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            on_progress(
                ((n_vf + k) as f64) / total_steps,
                &format!("Tracing separating curve {}...", k + 1),
            );
            let parsed = parse_poly2_expr(&cs.expr, &shared_params, work)?;
            used_num_any |= parsed.used_numeric_constants();
            let traces = match &parsed {
                ParsedPoly::Exact(pr) => {
                    sep_polys_rbig.push(Some(pr.clone()));
                    trace_poly_bundle_rbig(pr, cfg.p_weight, cfg.q_weight, &trace_cfg)?
                }
                ParsedPoly::Numeric { poly, .. } => {
                    sep_polys_rbig.push(None);
                    trace_poly_bundle_f64(&poly.to_f64(), cfg.p_weight, cfg.q_weight, &trace_cfg)?
                }
            };
            sep_traces.push(traces);
            sep_polys.push(parsed.to_f64());
        }

        let vf_regions = self
            .project
            .vf_regions
            .iter()
            .map(|r| (r.index, r.signs.clone()))
            .collect();

        let pw = PiecewiseSystem {
            vector_fields: orig_fields,
            reduced_fields: red_fields,
            gcf_factors,
            separating_curves: sep_polys,
            vf_regions,
        };
        let compiled = CompiledSystem::compile(pw, comp)?;

        // Tag virtual singularities in piecewise systems
        if n_vf > 1 && !compiled.piecewise.separating_curves.is_empty() {
            for (s, is_inf, vf_idx, is_virtual) in &mut all_sings {
                if !*is_inf {
                    let (x, y) = s.position();
                    let active = compiled.piecewise.vf_index_at(x, y);
                    let on_boundary = compiled.piecewise.sign_vector(x, y, 1e-9).contains(&0);
                    if !on_boundary && active != *vf_idx {
                        *is_virtual = true;
                    }
                }
            }
        }

        if n_vf > 1 || n_curves > 0 {
            poincare_hopf = Some(PoincareHopfDto {
                applicable: false,
                finite_sum: 0,
                infinite_sum: 0,
                sphere_sum: 0,
                expected: 2,
                valid: false,
                note: "Not applicable: piecewise polynomial system".to_owned(),
            });
        }

        let filippov_points = if n_vf > 1 && n_curves > 0 {
            let pts = analyze_filippov_boundary_points(
                &red_rbig_fields,
                &compiled.piecewise.vector_fields,
                &sep_polys_rbig,
                &compiled.piecewise.separating_curves,
                &compiled.piecewise.vf_regions,
                &cfg,
            );
            if !pts.is_empty() {
                fin_log.push_str("=== Filippov Switching Boundary ===\n");
                fin_log_extended.push_str("=== Filippov Switching Boundary ===\n");
                for fp in &pts {
                    fin_log.push_str(&fp.label);
                    fin_log.push('\n');
                    fin_log_extended.push_str(&fp.label);
                    fin_log_extended.push('\n');
                }
            }
            pts
        } else {
            Vec::new()
        };

        self.compiled = Some(compiled);
        self.reduced_rbig = red_rbig_fields;
        self.shared_params = shared_params;
        self.singularities = all_sings;
        self.filippov_points = filippov_points;
        self.gcf_traces = gcf_traces;
        self.sep_traces = sep_traces;
        self.orbits.clear();
        self.separatrices.clear();
        self.connections.clear();
        self.limit_cycles.clear();
        self.arbitrary_curves.clear();
        self.isoclines.clear();
        self.fin_log = fin_log;
        self.inf_log = inf_log;
        self.fin_log_extended = fin_log_extended;
        self.inf_log_extended = inf_log_extended;
        self.sing_inf = sing_inf_any;
        self.used_numeric_constants = used_num_any;
        self.poincare_hopf = poincare_hopf;
        self.hamiltonian = hamiltonian;
        self.bendixson_dulac = bendixson_dulac;

        on_progress(1.0, "Study complete.");
        self.build_study_result(comp, view)
    }

    fn build_study_result(
        &self,
        comp: Compactification,
        view: ViewMode,
    ) -> Result<StudyResult, EngineError> {
        let mut singularities: Vec<SingularityDto> = self
            .singularities
            .iter()
            .enumerate()
            .map(|(i, (s, is_inf, _, is_virt))| {
                SingularityDto::from_singularity(i, s, *is_inf, *is_virt, comp, view)
            })
            .collect();
        let base_idx = singularities.len();
        for (j, fp) in self.filippov_points.iter().enumerate() {
            singularities.push(SingularityDto::from_filippov_point(
                base_idx + j,
                fp,
                comp,
                view,
            ));
        }
        let gcf_curves = self
            .gcf_traces
            .iter()
            .flat_map(|t| project_curve_traces(t, comp, view))
            .collect();
        let separating_curves = if let Some(ref sys) = self.compiled {
            self.sep_traces
                .iter()
                .enumerate()
                .flat_map(|(k, t)| {
                    classify_separating_curve_polylines(t, k, &sys.piecewise, comp, view)
                })
                .collect()
        } else {
            self.sep_traces
                .iter()
                .flat_map(|t| project_curve_traces(t, comp, view))
                .collect()
        };
        Ok(StudyResult {
            singularities,
            gcf_curves,
            separating_curves,
            fin_log: self.fin_log.clone(),
            inf_log: self.inf_log.clone(),
            fin_log_extended: self.fin_log_extended.clone(),
            inf_log_extended: self.inf_log_extended.clone(),
            used_numeric_constants: self.used_numeric_constants,
            sing_inf: self.sing_inf,
            p: self.project.study.p,
            q: self.project.study.q,
            poincare_hopf: self.poincare_hopf.clone(),
            hamiltonian: self.hamiltonian.clone(),
            bendixson_dulac: self.bendixson_dulac.clone(),
        })
    }

    /// Integrate an orbit from Cartesian `(x, y)` in direction `dir` (`+1` forward, `-1` backward).
    /// Return a `CompiledSystem` matching `comp`, borrowing `self.compiled` when unchanged
    /// or cloning/recompiling only the lightweight compactification wrapper when overridden.
    fn compiled_for_comp(
        &self,
        comp: Compactification,
    ) -> Result<std::borrow::Cow<'_, CompiledSystem>, EngineError> {
        compile_for_comp(self.compiled.as_ref(), comp)
    }

    pub fn integrate_orbit(
        &mut self,
        x: f64,
        y: f64,
        dir: i8,
        view: Option<ViewSettings>,
    ) -> Result<OrbitDto, EngineError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(EngineError::InvalidProject(
                "orbit seed coordinates must be finite".into(),
            ));
        }
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let seed = r2_to_sphere(x, y, comp);
        let orbit = {
            let sys = self.compiled_for_comp(comp)?;
            integrate_orbit(&sys, seed, dir, &params)?
        };
        let dto = OrbitDto::from_orbit(&orbit, comp, vm, None, None);
        self.orbits.push(orbit);
        Ok(dto)
    }

    /// Continue integrating the most recent orbit from its terminal point.
    ///
    /// If `dir` is `None`, continues in the same time direction as the last point.
    /// If the last orbit already stopped for a terminal condition (other than
    /// `MaxPoints`) in the requested direction, returns it unchanged without
    /// appending duplicate points or crossings.
    pub fn continue_last_orbit(
        &mut self,
        dir: Option<i8>,
        view: Option<ViewSettings>,
    ) -> Result<OrbitDto, EngineError> {
        if self.compiled.is_none() {
            return Err(EngineError::NotStudied);
        }
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let (last_pt, last_stop) = {
            let last = self
                .orbits
                .last()
                .ok_or_else(|| EngineError::InvalidProject("no orbit to continue".into()))?;
            let pt = *last
                .points
                .last()
                .ok_or_else(|| EngineError::InvalidProject("last orbit has no points".into()))?;
            (pt, last.stop_reason)
        };
        let continue_dir = dir.unwrap_or(last_pt.dir);
        if last_stop != p4_ode::StopReason::MaxPoints && continue_dir == last_pt.dir {
            let last = self
                .orbits
                .last()
                .ok_or_else(|| EngineError::InvalidProject("no orbit to continue".into()))?;
            return Ok(OrbitDto::from_orbit(last, comp, vm, None, None));
        }
        let ext = {
            let sys = self.compiled_for_comp(comp)?;
            integrate_orbit(&sys, last_pt.point, continue_dir, &params)?
        };
        let last = self
            .orbits
            .last_mut()
            .ok_or_else(|| EngineError::InvalidProject("no orbit to continue".into()))?;
        last.points.extend(ext.points.into_iter().skip(1));
        last.crossings.extend(ext.crossings);
        last.stop_reason = ext.stop_reason;
        Ok(OrbitDto::from_orbit(last, comp, vm, None, None))
    }

    /// Collect non-virtual singularities along with their original indices in `self.singularities`.
    fn active_singularities(&self) -> (Vec<usize>, Vec<Singularity>) {
        let mut orig_indices = Vec::new();
        let mut raw_sings = Vec::new();
        for (orig_idx, (s, _, _, is_virt)) in self.singularities.iter().enumerate() {
            if !*is_virt {
                orig_indices.push(orig_idx);
                raw_sings.push(s.clone());
            }
        }
        (orig_indices, raw_sings)
    }

    /// Integrate all separatrices of all non-virtual studied singularities.
    pub fn plot_all_separatrices(
        &mut self,
        view: Option<ViewSettings>,
    ) -> Result<Vec<OrbitDto>, EngineError> {
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let (orig_indices, raw_sings) = self.active_singularities();
        let mut traces = {
            let sys = self.compiled_for_comp(comp)?;
            plot_all_separatrices(&sys, &raw_sings, &params)?
        };
        for t in &mut traces {
            t.sing_index = t.sing_index.and_then(|i| orig_indices.get(i).copied());
        }
        let conns = detect_saddle_connections(&traces, comp, 0.035);
        let dtos = traces
            .iter()
            .map(|t| separatrix_to_dto(t, comp, vm))
            .collect();
        self.separatrices = traces;
        self.connections = conns;
        Ok(dtos)
    }

    /// Generate a balanced phase portrait with all separatrices, detected saddle
    /// connections, and evenly-spaced Jobard–Lefer global orbits.
    pub fn auto_portrait(
        &mut self,
        density: Option<f64>,
        view: Option<ViewSettings>,
    ) -> Result<AutoPortraitDto, EngineError> {
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let (orig_indices, raw_sings) = self.active_singularities();
        let ap_cfg = AutoPortraitConfig::for_view(vm, density);
        let mut res = {
            let sys = self.compiled_for_comp(comp)?;
            compute_auto_portrait(&sys, &raw_sings, vm, &params, &ap_cfg)?
        };
        for t in &mut res.separatrices {
            t.sing_index = t.sing_index.and_then(|i| orig_indices.get(i).copied());
        }
        for c in &mut res.connections {
            if let Some(&orig) = orig_indices.get(c.from_sing) {
                c.from_sing = orig;
            }
            if let Some(&orig) = orig_indices.get(c.to_sing) {
                c.to_sing = orig;
            }
        }
        let orbits = res
            .orbits
            .iter()
            .map(|o| OrbitDto::from_orbit(o, comp, vm, None, None))
            .collect();
        let separatrices = res
            .separatrices
            .iter()
            .map(|t| separatrix_to_dto(t, comp, vm))
            .collect();
        let connections = res
            .connections
            .iter()
            .map(|c| SaddleConnectionDto::from_connection(c, comp, vm))
            .collect();
        self.orbits = res.orbits;
        self.separatrices = res.separatrices;
        self.connections = res.connections;
        Ok(AutoPortraitDto {
            orbits,
            separatrices,
            connections,
        })
    }

    fn build_separatrix_update(
        &self,
        sing_index: usize,
        comp: Compactification,
        vm: ViewMode,
    ) -> Result<SeparatrixUpdateDto, EngineError> {
        let separatrices = self
            .separatrices
            .iter()
            .map(|t| separatrix_to_dto(t, comp, vm))
            .collect();
        let connections = self
            .connections
            .iter()
            .map(|c| SaddleConnectionDto::from_connection(c, comp, vm))
            .collect();
        let branches = self.list_singularity_branches(sing_index)?;
        Ok(SeparatrixUpdateDto {
            separatrices,
            connections,
            branches,
        })
    }

    /// Enumerate all integrable separatrix branches for `sing_index` along with
    /// their current plotted status, active `epsilon`, point count, and stop reason.
    pub fn list_singularity_branches(
        &self,
        sing_index: usize,
    ) -> Result<Vec<SeparatrixBranchInfo>, EngineError> {
        let sys = self.compiled.as_ref().ok_or(EngineError::NotStudied)?;
        if sing_index >= self.singularities.len()
            && sing_index < self.singularities.len() + self.filippov_points.len()
        {
            return Ok(Vec::new());
        }
        let (sing, _, _, _) = self.singularities.get(sing_index).ok_or_else(|| {
            EngineError::InvalidProject(format!("invalid singularity index {sing_index}"))
        })?;
        let descs = list_singularity_branches(sys, sing, self.project.integration.use_original_vf);
        let branches = descs
            .into_iter()
            .map(|desc| {
                let plotted = self.separatrices.iter().find(|t| {
                    t.sing_index == Some(sing_index) && t.branch_index == Some(desc.branch_index)
                });
                match plotted {
                    Some(tr) => SeparatrixBranchInfo {
                        sing_index,
                        branch_index: desc.branch_index,
                        kind: tr.kind().as_str().to_owned(),
                        source: desc.source.as_str().to_owned(),
                        chart: desc.chart.label().to_owned(),
                        default_epsilon: desc.default_epsilon,
                        active_epsilon: tr.epsilon,
                        plotted: true,
                        stop_reason: Some(stop_reason_str(tr.orbit.stop_reason).to_owned()),
                        point_count: tr.orbit.points.len(),
                    },
                    None => SeparatrixBranchInfo {
                        sing_index,
                        branch_index: desc.branch_index,
                        kind: desc.kind.as_str().to_owned(),
                        source: desc.source.as_str().to_owned(),
                        chart: desc.chart.label().to_owned(),
                        default_epsilon: desc.default_epsilon,
                        active_epsilon: desc.default_epsilon,
                        plotted: false,
                        stop_reason: None,
                        point_count: 0,
                    },
                }
            })
            .collect();
        Ok(branches)
    }

    /// Integrate a single separatrix branch of `sing_index`, replacing any existing
    /// trace for `(sing_index, branch_index)` instead of duplicating it.
    pub fn plot_single_separatrix(
        &mut self,
        sing_index: usize,
        branch_index: usize,
        epsilon_override: Option<f64>,
        view: Option<ViewSettings>,
    ) -> Result<SeparatrixUpdateDto, EngineError> {
        if self.compiled.is_none() {
            return Err(EngineError::NotStudied);
        }
        if sing_index >= self.singularities.len()
            && sing_index < self.singularities.len() + self.filippov_points.len()
        {
            return Err(EngineError::InvalidProject(
                "Filippov boundary points do not have separatrices".into(),
            ));
        }
        validate_epsilon_override(epsilon_override)?;
        let (sing, _, _, _) = self.singularities.get(sing_index).ok_or_else(|| {
            EngineError::InvalidProject(format!("invalid singularity index {sing_index}"))
        })?;
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let mut trace = {
            let sys = self.compiled_for_comp(comp)?;
            plot_single_separatrix(&sys, sing, branch_index, epsilon_override, &params)?
        };
        trace.sing_index = Some(sing_index);
        trace.branch_index = Some(branch_index);

        if let Some(slot) = self
            .separatrices
            .iter_mut()
            .find(|t| t.sing_index == Some(sing_index) && t.branch_index == Some(branch_index))
        {
            *slot = trace;
        } else {
            self.separatrices.push(trace);
        }
        self.connections = detect_saddle_connections(&self.separatrices, comp, 0.035);
        self.build_separatrix_update(sing_index, comp, vm)
    }

    /// Continue an already-plotted separatrix branch using the current `IntParams`.
    pub fn continue_separatrix_branch(
        &mut self,
        sing_index: usize,
        branch_index: usize,
        view: Option<ViewSettings>,
    ) -> Result<SeparatrixUpdateDto, EngineError> {
        if self.compiled.is_none() {
            return Err(EngineError::NotStudied);
        }
        if sing_index >= self.singularities.len()
            && sing_index < self.singularities.len() + self.filippov_points.len()
        {
            return Err(EngineError::InvalidProject(
                "Filippov boundary points do not have separatrices".into(),
            ));
        }
        if sing_index >= self.singularities.len() {
            return Err(EngineError::InvalidProject(format!(
                "invalid singularity index {sing_index}"
            )));
        }
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let pos = self
            .separatrices
            .iter()
            .position(|t| t.sing_index == Some(sing_index) && t.branch_index == Some(branch_index))
            .ok_or_else(|| {
                EngineError::InvalidProject(format!(
                    "separatrix branch #{branch_index} for singularity #{sing_index} is not plotted"
                ))
            })?;
        {
            let sys = compile_for_comp(self.compiled.as_ref(), comp)?;
            continue_separatrix(&sys, &mut self.separatrices[pos], &params)?;
        }
        self.connections = detect_saddle_connections(&self.separatrices, comp, 0.035);
        self.build_separatrix_update(sing_index, comp, vm)
    }

    /// Remove a single plotted separatrix branch for `sing_index`.
    pub fn remove_separatrix_branch(
        &mut self,
        sing_index: usize,
        branch_index: usize,
        view: Option<ViewSettings>,
    ) -> Result<SeparatrixUpdateDto, EngineError> {
        if self.compiled.is_none() {
            return Err(EngineError::NotStudied);
        }
        if sing_index >= self.singularities.len() + self.filippov_points.len() {
            return Err(EngineError::InvalidProject(format!(
                "invalid singularity index {sing_index}"
            )));
        }
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        self.separatrices.retain(|t| {
            !(t.sing_index == Some(sing_index) && t.branch_index == Some(branch_index))
        });
        self.connections = detect_saddle_connections(&self.separatrices, comp, 0.035);
        self.build_separatrix_update(sing_index, comp, vm)
    }

    /// Integrate separatrices for a single singularity by index, replacing any existing
    /// traces for that singularity instead of duplicating them.
    pub fn plot_singularity_separatrices(
        &mut self,
        sing_index: usize,
        view: Option<ViewSettings>,
    ) -> Result<Vec<OrbitDto>, EngineError> {
        if self.compiled.is_none() {
            return Err(EngineError::NotStudied);
        }
        if sing_index >= self.singularities.len()
            && sing_index < self.singularities.len() + self.filippov_points.len()
        {
            return Ok(Vec::new());
        }
        let (sing, _, _, _) = self.singularities.get(sing_index).ok_or_else(|| {
            EngineError::InvalidProject(format!("invalid singularity index {sing_index}"))
        })?;
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let mut traces = {
            let sys = self.compiled_for_comp(comp)?;
            plot_singularity_separatrices(&sys, sing, &params)?
        };
        for t in &mut traces {
            t.sing_index = Some(sing_index);
        }
        let dtos = traces
            .iter()
            .map(|t| separatrix_to_dto(t, comp, vm))
            .collect();
        self.separatrices
            .retain(|t| t.sing_index != Some(sing_index));
        self.separatrices.extend(traces);
        self.connections = detect_saddle_connections(&self.separatrices, comp, 0.035);
        Ok(dtos)
    }

    /// Trace an arbitrary algebraic curve expression `expr = 0`.
    pub fn compute_arbitrary_curve(
        &mut self,
        expr: &str,
        bounds: [f64; 4],
        view: Option<ViewSettings>,
    ) -> Result<Vec<PolylineDto>, EngineError> {
        if self.compiled.is_none() {
            return Err(EngineError::NotStudied);
        }
        validate_bounds(bounds)?;
        let cfg = to_study_config(&self.project);
        let work = cfg.working_digits();
        let parsed = parse_poly2_expr(expr, &self.shared_params, work)?;
        let tcfg = TraceConfig::with_bounds(bounds[0], bounds[1], bounds[2], bounds[3]);
        let traces = match &parsed {
            ParsedPoly::Exact(pr) => trace_poly_bundle_rbig(pr, cfg.p_weight, cfg.q_weight, &tcfg)?,
            ParsedPoly::Numeric { poly, .. } => {
                trace_poly_bundle_f64(&poly.to_f64(), cfg.p_weight, cfg.q_weight, &tcfg)?
            }
        };
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let dtos = project_curve_traces(&traces, comp, vm);
        self.arbitrary_curves.push(traces);
        Ok(dtos)
    }

    /// Trace an isocline (`slope = Some(k)` for `Q - k*P = 0`, `None` for vertical `P = 0`).
    pub fn compute_isoclines(
        &mut self,
        vf_index: usize,
        slope: Option<f64>,
        bounds: [f64; 4],
        view: Option<ViewSettings>,
    ) -> Result<Vec<PolylineDto>, EngineError> {
        validate_bounds(bounds)?;
        if let Some(k) = slope {
            if !k.is_finite() {
                return Err(EngineError::InvalidProject(
                    "isocline slope must be finite".into(),
                ));
            }
        }
        let sys = self.compiled.as_ref().ok_or(EngineError::NotStudied)?;
        let vf =
            sys.piecewise.reduced_fields.get(vf_index).ok_or_else(|| {
                EngineError::InvalidProject(format!("invalid VF index {vf_index}"))
            })?;
        let cfg = to_study_config(&self.project);
        let tcfg = TraceConfig::with_bounds(bounds[0], bounds[1], bounds[2], bounds[3]);
        let traces = if let Some(Some(vf_r)) = self.reduced_rbig.get(vf_index) {
            let slope_r = slope
                .map(|k| p4_poly::parser::parse_decimal_exact(&format!("{k}")))
                .transpose()
                .map_err(EngineError::InvalidProject)?;
            let poly_r = isocline_poly(&vf_r.p, &vf_r.q, slope_r);
            trace_poly_bundle_rbig(&poly_r, cfg.p_weight, cfg.q_weight, &tcfg)?
        } else {
            let poly: Poly2<f64> = isocline_poly(&vf.p, &vf.q, slope);
            trace_poly_bundle_f64(&poly, cfg.p_weight, cfg.q_weight, &tcfg)?
        };
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let dtos = project_curve_traces(&traces, comp, vm);
        self.isoclines.push(traces);
        Ok(dtos)
    }

    /// Search for limit cycles intersecting transverse segment `[p0, p1]` in Cartesian `R²`.
    pub fn find_limit_cycles(
        &mut self,
        p0: [f64; 2],
        p1: [f64; 2],
        grid_samples: usize,
        view: Option<ViewSettings>,
    ) -> Result<Vec<LimitCycleDto>, EngineError> {
        self.find_limit_cycles_in_space(p0, p1, SectionSpace::R2, grid_samples, view)
    }

    /// Search for limit cycles intersecting transverse segment `[p0, p1]` in `section_space`
    /// (`R2`, Poincaré/PL `Disc`, or directional `Chart`), returning both cycles and return-map samples.
    pub fn inspect_limit_cycles(
        &mut self,
        p0: [f64; 2],
        p1: [f64; 2],
        section_space: SectionSpace,
        grid_samples: usize,
        view: Option<ViewSettings>,
    ) -> Result<LimitCycleSearchDto, EngineError> {
        if !p0[0].is_finite() || !p0[1].is_finite() || !p1[0].is_finite() || !p1[1].is_finite() {
            return Err(EngineError::InvalidProject(
                "limit cycle segment endpoints must be finite".into(),
            ));
        }
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let lc_cfg = LimitCycleConfig {
            p0,
            p1,
            section_space,
            grid_samples: grid_samples.clamp(4, 2_000),
            ..LimitCycleConfig::default()
        };
        let result = {
            let sys = self.compiled_for_comp(comp)?;
            inspect_limit_cycles(&sys, &lc_cfg, &params)?
        };
        let cycles = result
            .cycles
            .iter()
            .map(|c| LimitCycleDto::from_cycle(c, comp, vm))
            .collect();
        let forward_samples = result
            .forward_samples
            .into_iter()
            .map(|s| ReturnMapSampleDto {
                s: s.s,
                return_s: s.return_s,
                displacement: s.displacement,
                period: s.period,
            })
            .collect();
        let backward_samples = result
            .backward_samples
            .into_iter()
            .map(|s| ReturnMapSampleDto {
                s: s.s,
                return_s: s.return_s,
                displacement: s.displacement,
                period: s.period,
            })
            .collect();
        self.limit_cycles.extend(result.cycles);
        Ok(LimitCycleSearchDto {
            cycles,
            p0,
            p1,
            section_space: section_space.label().to_owned(),
            forward_samples,
            backward_samples,
        })
    }

    /// Search for limit cycles intersecting transverse segment `[p0, p1]` in `section_space`
    /// (`R2`, Poincaré/PL `Disc`, or directional `Chart`).
    pub fn find_limit_cycles_in_space(
        &mut self,
        p0: [f64; 2],
        p1: [f64; 2],
        section_space: SectionSpace,
        grid_samples: usize,
        view: Option<ViewSettings>,
    ) -> Result<Vec<LimitCycleDto>, EngineError> {
        if !p0[0].is_finite() || !p0[1].is_finite() || !p1[0].is_finite() || !p1[1].is_finite() {
            return Err(EngineError::InvalidProject(
                "limit cycle segment endpoints must be finite".into(),
            ));
        }
        let params = to_int_params(&self.project);
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let vm = view_mode_of(vs);
        let lc_cfg = LimitCycleConfig {
            p0,
            p1,
            section_space,
            grid_samples: grid_samples.clamp(4, 2_000),
            ..LimitCycleConfig::default()
        };
        let cycles = {
            let sys = self.compiled_for_comp(comp)?;
            find_limit_cycles(&sys, &lc_cfg, &params)?
        };
        let dtos = cycles
            .iter()
            .map(|c| LimitCycleDto::from_cycle(c, comp, vm))
            .collect();
        self.limit_cycles.extend(cycles);
        Ok(dtos)
    }

    /// Sample a normalized direction field (quiver) in the target view coordinates.
    pub fn compute_direction_field(
        &self,
        density: usize,
        view: Option<ViewSettings>,
    ) -> Result<Vec<DirectionArrowDto>, EngineError> {
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs)?;
        let sys = self.compiled_for_comp(comp)?;
        let vm = view_mode_of(vs);
        let use_orig = self.project.integration.use_original_vf;
        let n = density.clamp(4, 40);

        let (u_min, u_max, v_min, v_max, is_disc) = match vm {
            ViewMode::Disc => (-0.94, 0.94, -0.94, 0.94, true),
            ViewMode::Plane {
                x_min,
                x_max,
                y_min,
                y_max,
            } => (x_min, x_max, y_min, y_max, false),
            ViewMode::Chart(_) => (vs.x_min, vs.x_max, vs.y_min, vs.y_max, false),
        };
        let mut arrows = Vec::with_capacity(n * n);
        for iy in 0..n {
            let ty = (iy as f64 + 0.5) / (n as f64);
            let v0 = v_min + ty * (v_max - v_min);
            for ix in 0..n {
                let tx = (ix as f64 + 0.5) / (n as f64);
                let u0 = u_min + tx * (u_max - u_min);
                if is_disc && u0 * u0 + v0 * v0 > 0.94 * 0.94 {
                    continue;
                }
                let Some(sp0) = p4_ode::view_to_sphere(u0, v0, comp, vm) else {
                    continue;
                };
                let (p1_sp, norm_ok) = match sp0 {
                    p4_ode::SpherePoint::Poincare(xyz) => {
                        let ch = p4_ode::select_poincare_chart(xyz);
                        let Some(y) = p4_ode::psphere_to_chart(xyz, ch) else {
                            continue;
                        };
                        let vf_idx = sys.vf_index_in_chart(ch, y);
                        let f = sys.eval_chart(ch, y, vf_idx, use_orig);
                        let fnm = f[0].hypot(f[1]);
                        if !fnm.is_finite() || fnm < 1e-10 {
                            continue;
                        }
                        let dt = 1e-5 / fnm;
                        let xyz1 = p4_ode::chart_to_psphere(y[0] + dt * f[0], y[1] + dt * f[1], ch);
                        (p4_ode::SpherePoint::Poincare(xyz1), true)
                    }
                    p4_ode::SpherePoint::PlFinite(xy) => {
                        let vf_idx = sys.vf_index_in_chart(ChartKind::R2, xy);
                        let f = sys.eval_chart(ChartKind::R2, xy, vf_idx, use_orig);
                        let fnm = f[0].hypot(f[1]);
                        if !fnm.is_finite() || fnm < 1e-10 {
                            continue;
                        }
                        let dt = 1e-5 / fnm;
                        (
                            p4_ode::r2_to_sphere(xy[0] + dt * f[0], xy[1] + dt * f[1], comp),
                            true,
                        )
                    }
                    p4_ode::SpherePoint::PlCylinder { r, theta } => {
                        if r <= 1e-4 {
                            continue;
                        }
                        let vf_idx = sys.vf_index_in_cylinder(r, theta);
                        let f = sys.eval_pl_cylinder(r, theta, vf_idx, use_orig);
                        let fnm = f[0].hypot(f[1]);
                        if !fnm.is_finite() || fnm < 1e-10 {
                            continue;
                        }
                        let dt = 1e-5 / fnm;
                        (
                            p4_ode::SpherePoint::PlCylinder {
                                r: (r + dt * f[0]).clamp(1e-5, 1.0),
                                theta: theta + dt * f[1],
                            },
                            true,
                        )
                    }
                };
                if !norm_ok {
                    continue;
                }
                let Some(uv1) = p4_ode::project_to_view(p1_sp, comp, vm) else {
                    continue;
                };
                let du = uv1[0] - u0;
                let dv = uv1[1] - v0;
                let dl = du.hypot(dv);
                if !dl.is_finite() || dl < 1e-12 {
                    continue;
                }
                arrows.push(DirectionArrowDto {
                    pos: [u0, v0],
                    dir: [du / dl, dv / dl],
                });
            }
        }
        Ok(arrows)
    }

    /// Find the index of the nearest studied singularity to view coordinate `[u, v]`.
    pub fn find_nearest_singularity(
        &self,
        u: f64,
        v: f64,
        view: Option<ViewSettings>,
    ) -> Option<usize> {
        if !u.is_finite() || !v.is_finite() {
            return None;
        }
        let vs = view.as_ref().unwrap_or(&self.project.view);
        let comp = compactification_for_view(&self.project, vs).ok()?;
        let vm = view_mode_of(vs);
        self.singularities
            .iter()
            .enumerate()
            .filter_map(|(i, (s, _, _, _))| {
                let (x0, y0) = s.position();
                let sp = p4_ode::chart_to_sphere(x0, y0, s.chart(), comp).ok()?;
                let [su, sv] = p4_ode::project_to_view(sp, comp, vm)?;
                let d2 = (su - u) * (su - u) + (sv - v) * (sv - v);
                d2.is_finite().then_some((i, d2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Re-project the study summary (singularities, GCF, separating curves) into `view`.
    pub fn project_scene(&self, view: &ViewSettings) -> Result<StudyResult, EngineError> {
        let comp = compactification_for_view(&self.project, view)?;
        self.build_study_result(comp, view_mode_of(view))
    }

    /// Re-project ALL scene layers (study + orbits + separatrices + limit cycles + curves + isoclines)
    /// into `view` without re-integrating any ODEs.
    pub fn project_full_scene(&self, view: &ViewSettings) -> Result<SceneSnapshot, EngineError> {
        let comp = compactification_for_view(&self.project, view)?;
        let vm = view_mode_of(view);
        let study = self.build_study_result(comp, vm)?;
        let orbits = self
            .orbits
            .iter()
            .map(|o| OrbitDto::from_orbit(o, comp, vm, None, None))
            .collect();
        let separatrices = self
            .separatrices
            .iter()
            .map(|t| separatrix_to_dto(t, comp, vm))
            .collect();
        let limit_cycles = self
            .limit_cycles
            .iter()
            .map(|c| LimitCycleDto::from_cycle(c, comp, vm))
            .collect();
        let arbitrary_curves = self
            .arbitrary_curves
            .iter()
            .flat_map(|t| project_curve_traces(t, comp, vm))
            .collect();
        let isoclines = self
            .isoclines
            .iter()
            .flat_map(|t| project_curve_traces(t, comp, vm))
            .collect();
        let connections = self
            .connections
            .iter()
            .map(|c| SaddleConnectionDto::from_connection(c, comp, vm))
            .collect();
        Ok(SceneSnapshot {
            study,
            orbits,
            separatrices,
            limit_cycles,
            arbitrary_curves,
            isoclines,
            connections,
        })
    }
}
