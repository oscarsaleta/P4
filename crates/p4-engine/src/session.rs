//! Interactive, WASM-safe P4 study session.

use std::collections::BTreeMap;

use p4_analysis::{
    study_vector_field_mpf, study_vector_field_rbig, ChartKind, Singularity, StudyConfig, StudyType,
};
use p4_curves::{isocline_poly, trace_poly_bundle_f64, trace_poly_bundle_rbig, TraceConfig};
use p4_ode::{
    find_limit_cycles, integrate_orbit, plot_all_separatrices, plot_singularity_separatrices,
    r2_to_sphere, Compactification, CompiledSystem, IntParams, LimitCycleConfig, PiecewiseSystem,
    ViewMode,
};
use p4_poly::parser::{parse_param_value, parse_poly2_expr, ParamValue, ParsedPoly};
use p4_poly::{MpFloat, Poly2, RBig, Vf2};

use crate::project::{Project, StudyMode, VectorFieldSpec, ViewKind, ViewSettings};
use crate::scene::{
    project_chart_polylines, separatrix_to_dto, LimitCycleDto, OrbitDto, PolylineDto,
    SingularityDto, StudyResult,
};
use crate::EngineError;

fn to_study_config(project: &Project) -> StudyConfig {
    let s = &project.study;
    StudyConfig {
        numeric: s.numeric,
        precision: s.precision.clamp(1, 30),
        precision0: s.precision0,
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

fn parse_vf_spec(
    spec: &VectorFieldSpec,
    prec_digits: usize,
) -> Result<(ParsedPoly, ParsedPoly, Option<ParsedPoly>, bool), EngineError> {
    let mut params: BTreeMap<String, ParamValue> = BTreeMap::new();
    let mut used_num = false;
    for ps in &spec.params {
        if ps.label.trim().is_empty() {
            continue;
        }
        let (val, num) = parse_param_value(&ps.value, &params, prec_digits)?;
        used_num |= num;
        params.insert(ps.label.trim().to_owned(), val);
    }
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
    Ok((p, q, user_gcf, used_num))
}

/// Interactive stateful session owning compiled ODE system and study results.
pub struct Session {
    project: Project,
    compiled: Option<CompiledSystem>,
    reduced_rbig: Vec<Option<Vf2<RBig>>>,
    singularities: Vec<(Singularity, bool)>,
    sep_curves_dto: Vec<PolylineDto>,
    gcf_curves_dto: Vec<PolylineDto>,
    fin_log: String,
    inf_log: String,
    sing_inf: bool,
    used_numeric_constants: bool,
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
        Ok(Self {
            project,
            compiled: None,
            reduced_rbig: Vec::new(),
            singularities: Vec::new(),
            sep_curves_dto: Vec::new(),
            gcf_curves_dto: Vec::new(),
            fin_log: String::new(),
            inf_log: String::new(),
            sing_inf: false,
            used_numeric_constants: false,
        })
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Execute the full qualitative study across all vector field pieces.
    pub fn study(
        &mut self,
        on_progress: &mut dyn FnMut(f64, &str),
        is_cancelled: &dyn Fn() -> bool,
    ) -> Result<StudyResult, EngineError> {
        let cfg = to_study_config(&self.project);
        let work = cfg.working_digits();
        let stype = to_study_type(&self.project);
        let comp = compactification_of(&self.project);
        let view = view_mode_of(&self.project.view);

        let n_vf = self.project.vector_fields.len();
        let n_curves = self.project.separating_curves.len();
        let total_steps = (n_vf + n_curves).max(1) as f64;

        let mut orig_fields = Vec::with_capacity(n_vf);
        let mut red_fields = Vec::with_capacity(n_vf);
        let mut red_rbig_fields: Vec<Option<Vf2<RBig>>> = Vec::with_capacity(n_vf);
        let mut gcf_factors = Vec::with_capacity(n_vf);
        let mut all_sings: Vec<(Singularity, bool)> = Vec::new();
        let mut gcf_curves_dto = Vec::new();
        let mut fin_log = String::new();
        let mut inf_log = String::new();
        let mut used_num_any = false;
        let mut sing_inf_any = false;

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

            let (p_parsed, q_parsed, gcf_parsed, used_num) = parse_vf_spec(vf_spec, work)?;
            used_num_any |= used_num;

            let (res, red_r_opt) = match (&p_parsed, &q_parsed) {
                (ParsedPoly::Exact(pr), ParsedPoly::Exact(qr)) => {
                    let ug = match gcf_parsed {
                        Some(ParsedPoly::Exact(ref g)) => Some(g),
                        _ => None,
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
                    let pm = p_parsed.to_mpf(work);
                    let qm = q_parsed.to_mpf(work);
                    (study_vector_field_mpf(&pm, &qm, &stype, &cfg)?, None)
                }
            };
            red_rbig_fields.push(red_r_opt);

            if n_vf > 1 {
                fin_log.push_str(&format!("=== Region VF #{i} ===\n"));
                inf_log.push_str(&format!("=== Region VF #{i} ===\n"));
            }
            fin_log.push_str(&res.fin_log);
            inf_log.push_str(&res.inf_log);

            for s in res.finite_singularities {
                all_sings.push((s, false));
            }
            if let Some(ref inf) = res.infinite {
                sing_inf_any |= inf.sing_inf;
                for s in &inf.u1_v1_sings {
                    all_sings.push((s.clone(), true));
                }
                for s in &inf.u2_v2_sings {
                    all_sings.push((s.clone(), true));
                }
            }

            if res.gcf.had_common_factor {
                let traces =
                    trace_poly_bundle_f64(&res.gcf.gcf, cfg.p_weight, cfg.q_weight, &trace_cfg)?;
                gcf_curves_dto.extend(project_chart_polylines(
                    &traces.r2,
                    ChartKind::R2,
                    comp,
                    view,
                ));
            }

            orig_fields.push(res.gcf.orig);
            red_fields.push(res.gcf.reduced);
            gcf_factors.push(res.gcf.gcf);
        }

        // Parse and trace separating curves
        let mut sep_polys = Vec::with_capacity(n_curves);
        let mut sep_curves_dto = Vec::new();
        for (k, cs) in self.project.separating_curves.iter().enumerate() {
            if is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            on_progress(
                ((n_vf + k) as f64) / total_steps,
                &format!("Tracing separating curve {}...", k + 1),
            );
            let parsed = parse_poly2_expr(&cs.expr, &BTreeMap::new(), work)?;
            used_num_any |= parsed.used_numeric_constants();
            let traces = match &parsed {
                ParsedPoly::Exact(pr) => {
                    trace_poly_bundle_rbig(pr, cfg.p_weight, cfg.q_weight, &trace_cfg)?
                }
                ParsedPoly::Numeric { poly, .. } => {
                    trace_poly_bundle_f64(&poly.to_f64(), cfg.p_weight, cfg.q_weight, &trace_cfg)?
                }
            };
            sep_curves_dto.extend(project_chart_polylines(
                &traces.r2,
                ChartKind::R2,
                comp,
                view,
            ));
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

        self.compiled = Some(compiled);
        self.reduced_rbig = red_rbig_fields;
        self.singularities = all_sings;
        self.sep_curves_dto = sep_curves_dto;
        self.gcf_curves_dto = gcf_curves_dto;
        self.fin_log = fin_log;
        self.inf_log = inf_log;
        self.sing_inf = sing_inf_any;
        self.used_numeric_constants = used_num_any;

        on_progress(1.0, "Study complete.");
        self.build_study_result(view)
    }

    fn build_study_result(&self, view: ViewMode) -> Result<StudyResult, EngineError> {
        let comp = compactification_of(&self.project);
        let singularities = self
            .singularities
            .iter()
            .enumerate()
            .map(|(i, (s, is_inf))| SingularityDto::from_singularity(i, s, *is_inf, comp, view))
            .collect();
        Ok(StudyResult {
            singularities,
            gcf_curves: self.gcf_curves_dto.clone(),
            separating_curves: self.sep_curves_dto.clone(),
            fin_log: self.fin_log.clone(),
            inf_log: self.inf_log.clone(),
            used_numeric_constants: self.used_numeric_constants,
            sing_inf: self.sing_inf,
            p: self.project.study.p,
            q: self.project.study.q,
        })
    }

    /// Integrate an orbit from Cartesian `(x, y)` in direction `dir` (`+1` forward, `-1` backward).
    pub fn integrate_orbit(
        &self,
        x: f64,
        y: f64,
        dir: i8,
        view: Option<ViewSettings>,
    ) -> Result<OrbitDto, EngineError> {
        let sys = self.compiled.as_ref().ok_or(EngineError::NotStudied)?;
        let params = to_int_params(&self.project);
        let comp = compactification_of(&self.project);
        let vm = view_mode_of(view.as_ref().unwrap_or(&self.project.view));
        let seed = r2_to_sphere(x, y, comp);
        let orbit = integrate_orbit(sys, seed, dir, &params)?;
        Ok(OrbitDto::from_orbit(&orbit, comp, vm, None, None))
    }

    /// Integrate all separatrices of all studied singularities.
    pub fn plot_all_separatrices(
        &self,
        view: Option<ViewSettings>,
    ) -> Result<Vec<OrbitDto>, EngineError> {
        let sys = self.compiled.as_ref().ok_or(EngineError::NotStudied)?;
        let params = to_int_params(&self.project);
        let comp = compactification_of(&self.project);
        let vm = view_mode_of(view.as_ref().unwrap_or(&self.project.view));
        let raw_sings: Vec<Singularity> =
            self.singularities.iter().map(|(s, _)| s.clone()).collect();
        let traces = plot_all_separatrices(sys, &raw_sings, &params)?;
        Ok(traces
            .iter()
            .map(|t| separatrix_to_dto(t, comp, vm))
            .collect())
    }

    /// Integrate separatrices for a single singularity by index.
    pub fn plot_singularity_separatrices(
        &self,
        sing_index: usize,
        view: Option<ViewSettings>,
    ) -> Result<Vec<OrbitDto>, EngineError> {
        let sys = self.compiled.as_ref().ok_or(EngineError::NotStudied)?;
        let (sing, _) = self.singularities.get(sing_index).ok_or_else(|| {
            EngineError::InvalidProject(format!("invalid singularity index {sing_index}"))
        })?;
        let params = to_int_params(&self.project);
        let comp = compactification_of(&self.project);
        let vm = view_mode_of(view.as_ref().unwrap_or(&self.project.view));
        let traces = plot_singularity_separatrices(sys, sing, &params)?;
        Ok(traces
            .iter()
            .map(|t| separatrix_to_dto(t, comp, vm))
            .collect())
    }

    /// Trace an arbitrary algebraic curve expression `expr = 0`.
    pub fn compute_arbitrary_curve(
        &self,
        expr: &str,
        bounds: [f64; 4],
        view: Option<ViewSettings>,
    ) -> Result<Vec<PolylineDto>, EngineError> {
        let cfg = to_study_config(&self.project);
        let work = cfg.working_digits();
        let parsed = parse_poly2_expr(expr, &BTreeMap::new(), work)?;
        let tcfg = TraceConfig::with_bounds(bounds[0], bounds[1], bounds[2], bounds[3]);
        let traces = match &parsed {
            ParsedPoly::Exact(pr) => trace_poly_bundle_rbig(pr, cfg.p_weight, cfg.q_weight, &tcfg)?,
            ParsedPoly::Numeric { poly, .. } => {
                trace_poly_bundle_f64(&poly.to_f64(), cfg.p_weight, cfg.q_weight, &tcfg)?
            }
        };
        let comp = compactification_of(&self.project);
        let vm = view_mode_of(view.as_ref().unwrap_or(&self.project.view));
        Ok(project_chart_polylines(&traces.r2, ChartKind::R2, comp, vm))
    }

    /// Trace an isocline (`slope = Some(k)` for `Q - k*P = 0`, `None` for vertical `P = 0`).
    pub fn compute_isoclines(
        &self,
        vf_index: usize,
        slope: Option<f64>,
        bounds: [f64; 4],
        view: Option<ViewSettings>,
    ) -> Result<Vec<PolylineDto>, EngineError> {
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
        let comp = compactification_of(&self.project);
        let vm = view_mode_of(view.as_ref().unwrap_or(&self.project.view));
        Ok(project_chart_polylines(&traces.r2, ChartKind::R2, comp, vm))
    }

    /// Search for limit cycles intersecting transverse segment `[p0, p1]`.
    pub fn find_limit_cycles(
        &self,
        p0: [f64; 2],
        p1: [f64; 2],
        grid_samples: usize,
        view: Option<ViewSettings>,
    ) -> Result<Vec<LimitCycleDto>, EngineError> {
        let sys = self.compiled.as_ref().ok_or(EngineError::NotStudied)?;
        let params = to_int_params(&self.project);
        let comp = compactification_of(&self.project);
        let vm = view_mode_of(view.as_ref().unwrap_or(&self.project.view));
        let lc_cfg = LimitCycleConfig {
            p0,
            p1,
            grid_samples: grid_samples.max(4),
            ..LimitCycleConfig::default()
        };
        let cycles = find_limit_cycles(sys, &lc_cfg, &params)?;
        Ok(cycles
            .iter()
            .map(|c| LimitCycleDto::from_cycle(c, comp, vm))
            .collect())
    }

    /// Find the index of the nearest studied singularity to view coordinate `[u, v]`.
    pub fn find_nearest_singularity(
        &self,
        u: f64,
        v: f64,
        view: Option<ViewSettings>,
    ) -> Option<usize> {
        let comp = compactification_of(&self.project);
        let vm = view_mode_of(view.as_ref().unwrap_or(&self.project.view));
        self.singularities
            .iter()
            .enumerate()
            .filter_map(|(i, (s, _))| {
                let (x0, y0) = s.position();
                let sp = p4_ode::chart_to_sphere(x0, y0, s.chart(), comp).ok()?;
                let [su, sv] = p4_ode::project_to_view(sp, comp, vm)?;
                let d2 = (su - u) * (su - u) + (sv - v) * (sv - v);
                Some((i, d2))
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i)
    }

    /// Re-project the current study scene into a different view mode.
    pub fn project_scene(&self, view: &ViewSettings) -> Result<StudyResult, EngineError> {
        let _ = (
            MpFloat::zero(16),
            RBig::ZERO,
            Vf2::<f64> {
                p: Poly2::zero(),
                q: Poly2::zero(),
            },
        );
        self.build_study_result(view_mode_of(view))
    }
}
