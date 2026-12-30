//! Single-vector-field qualitative study orchestrator (`p4main` replacement).

use dashu_ratio::RBig;
use p4_poly::gcd::{exact_div_poly2_rbig, reduce_vf_gcd_rbig};
use p4_poly::{format_poly2_f64, format_poly2_rbig, MpFloat, PlCharts, PoincareCharts, Poly2, Vf2};
use p4_roots::RealPoint;

use crate::classify::{
    analyze_finite_singularities_mpf, analyze_finite_singularities_rbig,
    classify_finite_singularity_rbig,
};
use crate::diagnostics::{
    analyze_bendixson_dulac_f64, analyze_bendixson_dulac_rbig, BendixsonDulacResult,
};
use crate::infinity::{analyze_infinite_mpf, analyze_infinite_rbig, InfiniteAnalysis};
use crate::types::{ChartKind, Singularity, StudyConfig};
use crate::AnalysisError;

/// Study mode mirroring P4's `all_crit_points` (`0..=3`).
#[derive(Clone, Debug, PartialEq)]
pub enum StudyType {
    /// Study both finite and infinite singularities (`0`).
    All,
    /// Study finite singularities only (`1`).
    FiniteOnly,
    /// Study infinite singularities only (`2`).
    InfiniteOnly,
    /// Study a single finite singularity `(x0, y0)` inside a window (`3`).
    OnePoint {
        x0: f64,
        y0: f64,
        x_min: f64,
        x_max: f64,
        y_min: f64,
        y_max: f64,
    },
}

/// Reduced vector field and common-factor (GCF) metadata.
#[derive(Clone, Debug)]
pub struct GcfInfo {
    pub orig: Vf2<f64>,
    pub reduced: Vf2<f64>,
    pub gcf: Poly2<f64>,
    pub had_common_factor: bool,
    pub is_hamiltonian: bool,
}

/// Poincaré–Hopf index sum verification on the Poincaré sphere `S²`.
///
/// For isolated singularities of a smooth polynomial vector field on `S²`,
/// finite singularities appear on both hemispheres (contributing `2 * finite_sum`),
/// while infinite singularities on `S¹_∞` are already listed with antipodal pairs.
/// The expected total index is the Euler characteristic `χ(S²) = 2`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoincareHopfCheck {
    pub applicable: bool,
    pub finite_sum: i32,
    pub infinite_sum: i32,
    pub sphere_sum: i32,
    pub expected: i32,
    pub valid: bool,
    pub note: String,
}

impl PoincareHopfCheck {
    /// Compute the Poincaré–Hopf check from study outputs.
    pub fn compute(
        study_type: &StudyType,
        config: &StudyConfig,
        finite_sings: &[Singularity],
        infinite: Option<&InfiniteAnalysis>,
    ) -> Self {
        let expected = 2;
        if !matches!(study_type, StudyType::All) {
            return Self {
                applicable: false,
                finite_sum: 0,
                infinite_sum: 0,
                sphere_sum: 0,
                expected,
                valid: false,
                note: "Not applicable: partial study mode".to_owned(),
            };
        }
        if config.p_weight != 1 || config.q_weight != 1 {
            return Self {
                applicable: false,
                finite_sum: 0,
                infinite_sum: 0,
                sphere_sum: 0,
                expected,
                valid: false,
                note: format!(
                    "Not applicable: Poincaré–Lyapunov ({}, {}) compactification",
                    config.p_weight, config.q_weight
                ),
            };
        }
        let Some(inf) = infinite else {
            return Self {
                applicable: false,
                finite_sum: 0,
                infinite_sum: 0,
                sphere_sum: 0,
                expected,
                valid: false,
                note: "Not applicable: infinite singularities not analyzed".to_owned(),
            };
        };
        if inf.sing_inf {
            return Self {
                applicable: false,
                finite_sum: 0,
                infinite_sum: 0,
                sphere_sum: 0,
                expected,
                valid: false,
                note: "Not applicable: line of singularities at infinity".to_owned(),
            };
        }
        let finite_sum: i32 = finite_sings.iter().map(Singularity::poincare_index).sum();
        let infinite_sum: i32 = inf
            .u1_v1_sings
            .iter()
            .chain(&inf.u2_v2_sings)
            .map(Singularity::poincare_index)
            .sum();
        let sphere_sum = 2 * finite_sum + infinite_sum;
        let valid = sphere_sum == expected;
        let note = format!(
            "Σ ind(p) on S² = 2·({finite_sum}) + ({infinite_sum}) = {sphere_sum} (expected {expected})"
        );
        Self {
            applicable: true,
            finite_sum,
            infinite_sum,
            sphere_sum,
            expected,
            valid,
            note,
        }
    }
}

/// Complete qualitative study output for one polynomial vector field.
#[derive(Clone, Debug)]
pub struct VfStudyResult {
    pub gcf: GcfInfo,
    pub finite_singularities: Vec<Singularity>,
    pub infinite: Option<InfiniteAnalysis>,
    pub poincare_charts: Option<PoincareCharts<f64>>,
    pub pl_charts: Option<PlCharts<f64>>,
    pub poincare_hopf: PoincareHopfCheck,
    pub hamiltonian_expr: Option<String>,
    pub bendixson_dulac: BendixsonDulacResult,
    pub fin_log: String,
    pub inf_log: String,
    pub fin_log_extended: String,
    pub inf_log_extended: String,
}

/// Run a full qualitative study on an exact rational vector field `(P, Q)`.
///
/// If `user_gcf` is `Some(g)` with non-constant `g`, verifies exact divisibility and
/// studies `(P / g, Q / g)`. Otherwise computes `gcd(P, Q)` automatically.
pub fn study_vector_field_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    user_gcf: Option<&Poly2<RBig>>,
    study_type: &StudyType,
    config: &StudyConfig,
) -> Result<VfStudyResult, AnalysisError> {
    let (p_red, q_red, gcf_r, had_common_factor) = if let Some(g) = user_gcf {
        if g.degree().unwrap_or(0) == 0 {
            (p.clone(), q.clone(), Poly2::from_scalar(RBig::ONE), false)
        } else {
            let rp = exact_div_poly2_rbig(p, g)?.ok_or_else(|| {
                AnalysisError::InvalidInput("given GCF does not evenly divide P(x, y)".into())
            })?;
            let rq = exact_div_poly2_rbig(q, g)?.ok_or_else(|| {
                AnalysisError::InvalidInput("given GCF does not evenly divide Q(x, y)".into())
            })?;
            (rp, rq, g.clone(), true)
        }
    } else {
        let red = reduce_vf_gcd_rbig(p, q)?;
        (red.p, red.q, red.gcf, red.had_common_factor)
    };

    let is_hamiltonian = Poly2::is_hamiltonian(&p_red, &q_red);
    let hamiltonian_expr = is_hamiltonian
        .then(|| Poly2::hamiltonian(&p_red, &q_red))
        .flatten()
        .map(|h| format_poly2_rbig(&h));
    let bendixson_dulac = analyze_bendixson_dulac_rbig(&p_red, &q_red);
    let gcf_info = GcfInfo {
        orig: Vf2 {
            p: p.to_f64(),
            q: q.to_f64(),
        },
        reduced: Vf2 {
            p: p_red.to_f64(),
            q: q_red.to_f64(),
        },
        gcf: gcf_r.to_f64(),
        had_common_factor,
        is_hamiltonian,
    };

    let mut fin_log = String::new();
    if had_common_factor {
        fin_log.push_str("The system has a common factor (GCF).\n");
    }
    if let Some(ref h_expr) = hamiltonian_expr {
        fin_log.push_str(&format!(
            "The reduced system is Hamiltonian: H(x, y) = {h_expr}\n"
        ));
    }
    fin_log.push_str(&format!("Bendixson–Dulac: {}\n", bendixson_dulac.summary));
    let mut fin_log_extended = fin_log.clone();

    let finite_singularities = match study_type {
        StudyType::All | StudyType::FiniteOnly => {
            let sings = analyze_finite_singularities_rbig(&p_red, &q_red, config, ChartKind::R2)?;
            for s in &sings {
                fin_log.push_str(&s.format_log());
                fin_log_extended.push_str(&s.format_log_extended());
                fin_log_extended
                    .push_str("------------------------------------------------------------\n");
            }
            sings
        }
        StudyType::OnePoint { x0, y0, .. } => {
            let xr = p4_poly::parser::parse_decimal_exact(&format!("{x0}"))
                .map_err(AnalysisError::InvalidInput)?;
            let yr = p4_poly::parser::parse_decimal_exact(&format!("{y0}"))
                .map_err(AnalysisError::InvalidInput)?;
            let pt = RealPoint::Exact { x: xr, y: yr };
            let s = classify_finite_singularity_rbig(&p_red, &q_red, &pt, config, ChartKind::R2)?;
            fin_log.push_str(&s.format_log());
            fin_log_extended.push_str(&s.format_log_extended());
            fin_log_extended
                .push_str("------------------------------------------------------------\n");
            vec![s]
        }
        StudyType::InfiniteOnly => Vec::new(),
    };

    let (infinite, poincare_charts, pl_charts, inf_log, inf_log_extended) = match study_type {
        StudyType::All | StudyType::InfiniteOnly => {
            let inf = analyze_infinite_rbig(&p_red, &q_red, config)?;
            let pc = inf.poincare.clone();
            let pl = inf.pl.clone();
            let il = inf.log.clone();
            let ile = inf.log_extended.clone();
            (Some(inf), pc, pl, il, ile)
        }
        StudyType::FiniteOnly | StudyType::OnePoint { .. } => {
            let mut pc = None;
            let mut pl = None;
            if config.p_weight == 1 && config.q_weight == 1 {
                let raw = p4_poly::poincare_charts(&p_red, &q_red, &RBig::ZERO);
                pc = Some(PoincareCharts {
                    degree: raw.degree,
                    u1: Vf2 {
                        p: raw.u1.p.to_f64(),
                        q: raw.u1.q.to_f64(),
                    },
                    v1: Vf2 {
                        p: raw.v1.p.to_f64(),
                        q: raw.v1.q.to_f64(),
                    },
                    u2: Vf2 {
                        p: raw.u2.p.to_f64(),
                        q: raw.u2.q.to_f64(),
                    },
                    v2: Vf2 {
                        p: raw.v2.p.to_f64(),
                        q: raw.v2.q.to_f64(),
                    },
                    sing_inf: raw.sing_inf,
                    dir_vec_field: raw.dir_vec_field,
                });
            } else {
                let raw = p4_poly::pl_charts(
                    &p_red,
                    &q_red,
                    config.p_weight,
                    config.q_weight,
                    &RBig::ZERO,
                )?;
                pl = Some(PlCharts {
                    p_weight: raw.p_weight,
                    q_weight: raw.q_weight,
                    quasi_degree: raw.quasi_degree,
                    u1: Vf2 {
                        p: raw.u1.p.to_f64(),
                        q: raw.u1.q.to_f64(),
                    },
                    v1: Vf2 {
                        p: raw.v1.p.to_f64(),
                        q: raw.v1.q.to_f64(),
                    },
                    u2: Vf2 {
                        p: raw.u2.p.to_f64(),
                        q: raw.u2.q.to_f64(),
                    },
                    v2: Vf2 {
                        p: raw.v2.p.to_f64(),
                        q: raw.v2.q.to_f64(),
                    },
                    cylinder: (raw.cylinder.0.to_f64(), raw.cylinder.1.to_f64()),
                    sing_inf: raw.sing_inf,
                });
            }
            (
                None,
                pc,
                pl,
                "Singularities at infinity are not determined.\n".to_owned(),
                "Singularities at infinity are not determined.\n".to_owned(),
            )
        }
    };

    let poincare_hopf =
        PoincareHopfCheck::compute(study_type, config, &finite_singularities, infinite.as_ref());
    let mut inf_log = inf_log;
    let mut inf_log_extended = inf_log_extended;
    let ph_line = format!("\nPoincaré–Hopf check: {}\n", poincare_hopf.note);
    inf_log.push_str(&ph_line);
    inf_log_extended.push_str(&ph_line);

    Ok(VfStudyResult {
        gcf: gcf_info,
        finite_singularities,
        infinite,
        poincare_charts,
        pl_charts,
        poincare_hopf,
        hamiltonian_expr,
        bendixson_dulac,
        fin_log,
        inf_log,
        fin_log_extended,
        inf_log_extended,
    })
}

/// Run a full qualitative study on a numeric `MpFloat` vector field `(P, Q)`.
pub fn study_vector_field_mpf(
    p: &Poly2<MpFloat>,
    q: &Poly2<MpFloat>,
    study_type: &StudyType,
    config: &StudyConfig,
) -> Result<VfStudyResult, AnalysisError> {
    let work = config.working_digits();
    let zero = MpFloat::zero(work);
    let p_f = p.to_f64();
    let q_f = q.to_f64();
    let div_tol = config.tol_f64().max(1e-12);
    let bendixson_dulac = analyze_bendixson_dulac_f64(&p_f, &q_f, div_tol);
    let hamiltonian_poly = if bendixson_dulac.sign == crate::diagnostics::DivergenceSign::Zero {
        Poly2::hamiltonian_approx(&p_f, &q_f, div_tol)
    } else {
        None
    };
    let is_hamiltonian = hamiltonian_poly.is_some();
    let hamiltonian_expr = hamiltonian_poly.map(|h| format_poly2_f64(&h));
    let gcf_info = GcfInfo {
        orig: Vf2 {
            p: p_f.clone(),
            q: q_f.clone(),
        },
        reduced: Vf2 { p: p_f, q: q_f },
        gcf: Poly2::from_scalar(1.0),
        had_common_factor: false,
        is_hamiltonian,
    };

    let mut fin_log = String::new();
    if let Some(ref h_expr) = hamiltonian_expr {
        fin_log.push_str(&format!(
            "The reduced system is Hamiltonian: H(x, y) = {h_expr}\n"
        ));
    }
    fin_log.push_str(&format!("Bendixson–Dulac: {}\n", bendixson_dulac.summary));
    let mut fin_log_extended = fin_log.clone();
    let finite_singularities = match study_type {
        StudyType::All | StudyType::FiniteOnly => {
            let sings = analyze_finite_singularities_mpf(p, q, config, ChartKind::R2)?;
            for s in &sings {
                fin_log.push_str(&s.format_log());
                fin_log_extended.push_str(&s.format_log_extended());
                fin_log_extended
                    .push_str("------------------------------------------------------------\n");
            }
            sings
        }
        StudyType::OnePoint { x0, y0, .. } => {
            let xm = MpFloat::from_f64(*x0, work)?;
            let ym = MpFloat::from_f64(*y0, work)?;
            let s = crate::classify::classify_finite_singularity_mpf(
                p,
                q,
                &xm,
                &ym,
                config,
                ChartKind::R2,
            )?;
            fin_log.push_str(&s.format_log());
            fin_log_extended.push_str(&s.format_log_extended());
            fin_log_extended
                .push_str("------------------------------------------------------------\n");
            vec![s]
        }
        StudyType::InfiniteOnly => Vec::new(),
    };

    let (infinite, poincare_charts, pl_charts, inf_log, inf_log_extended) = match study_type {
        StudyType::All | StudyType::InfiniteOnly => {
            let inf = analyze_infinite_mpf(p, q, config)?;
            let pc = inf.poincare.clone();
            let pl = inf.pl.clone();
            let il = inf.log.clone();
            let ile = inf.log_extended.clone();
            (Some(inf), pc, pl, il, ile)
        }
        StudyType::FiniteOnly | StudyType::OnePoint { .. } => {
            let mut pc = None;
            let mut pl = None;
            if config.p_weight == 1 && config.q_weight == 1 {
                let raw = p4_poly::poincare_charts(p, q, &zero);
                pc = Some(PoincareCharts {
                    degree: raw.degree,
                    u1: Vf2 {
                        p: raw.u1.p.to_f64(),
                        q: raw.u1.q.to_f64(),
                    },
                    v1: Vf2 {
                        p: raw.v1.p.to_f64(),
                        q: raw.v1.q.to_f64(),
                    },
                    u2: Vf2 {
                        p: raw.u2.p.to_f64(),
                        q: raw.u2.q.to_f64(),
                    },
                    v2: Vf2 {
                        p: raw.v2.p.to_f64(),
                        q: raw.v2.q.to_f64(),
                    },
                    sing_inf: raw.sing_inf,
                    dir_vec_field: raw.dir_vec_field,
                });
            } else {
                let raw = p4_poly::pl_charts(p, q, config.p_weight, config.q_weight, &zero)?;
                pl = Some(PlCharts {
                    p_weight: raw.p_weight,
                    q_weight: raw.q_weight,
                    quasi_degree: raw.quasi_degree,
                    u1: Vf2 {
                        p: raw.u1.p.to_f64(),
                        q: raw.u1.q.to_f64(),
                    },
                    v1: Vf2 {
                        p: raw.v1.p.to_f64(),
                        q: raw.v1.q.to_f64(),
                    },
                    u2: Vf2 {
                        p: raw.u2.p.to_f64(),
                        q: raw.u2.q.to_f64(),
                    },
                    v2: Vf2 {
                        p: raw.v2.p.to_f64(),
                        q: raw.v2.q.to_f64(),
                    },
                    cylinder: (
                        p4_poly::Poly3::from_terms(
                            raw.cylinder
                                .0
                                .terms()
                                .iter()
                                .map(|(a, b, c, v)| (*a, *b, *c, v.to_f64_lossy()))
                                .collect(),
                        ),
                        p4_poly::Poly3::from_terms(
                            raw.cylinder
                                .1
                                .terms()
                                .iter()
                                .map(|(a, b, c, v)| (*a, *b, *c, v.to_f64_lossy()))
                                .collect(),
                        ),
                    ),
                    sing_inf: raw.sing_inf,
                });
            }
            (
                None,
                pc,
                pl,
                "Singularities at infinity are not determined.\n".to_owned(),
                "Singularities at infinity are not determined.\n".to_owned(),
            )
        }
    };

    let poincare_hopf =
        PoincareHopfCheck::compute(study_type, config, &finite_singularities, infinite.as_ref());
    let mut inf_log = inf_log;
    let mut inf_log_extended = inf_log_extended;
    let ph_line = format!("\nPoincaré–Hopf check: {}\n", poincare_hopf.note);
    inf_log.push_str(&ph_line);
    inf_log_extended.push_str(&ph_line);

    Ok(VfStudyResult {
        gcf: gcf_info,
        finite_singularities,
        infinite,
        poincare_charts,
        pl_charts,
        poincare_hopf,
        hamiltonian_expr,
        bendixson_dulac,
        fin_log,
        inf_log,
        fin_log_extended,
        inf_log_extended,
    })
}
