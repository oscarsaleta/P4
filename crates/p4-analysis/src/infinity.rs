//! Infinite singularity classification on Poincaré `(1, 1)` and Poincaré–Lyapunov
//! `(p, q)` compactification charts.
//!
//! Ported from `src-mpl/infinity.mpl` with documented legacy bugs fixed:
//! - `infinity.mpl:487`: `se_inf` substitutes `z1 = x + x0` instead of hardcoded `x + 1`.
//! - `infinity.mpl:418`: `normalize_1000` fixes missing `= 0` boolean comparison.

use dashu_ratio::RBig;
use p4_poly::{
    format_poly2_f64, pl_charts, poincare_charts, MpFloat, PlCharts, PoincareCharts, Poly1, Poly2,
    RealScalar, Vf2,
};
use p4_roots::{isolate_real_roots_rbig, real_roots_aberth_mpf};

use crate::blowup::{blow_up_singularity, trajectory_z2_sign};
use crate::classify::{
    classify_finite_singularity_mpf, classify_finite_singularity_rbig,
    compute_center_manifold_jet_with_leading, compute_manifold_jet, normalize_1000, transform_vf,
    translate_vf,
};
use crate::types::{
    BlowupTrajectory, ChartKind, SeparatrixBranch, Singularity, SingularityDetails, Stability,
    StudyConfig,
};
use crate::AnalysisError;

/// Result of analyzing singularities at infinity for a single vector field.
#[derive(Clone, Debug)]
pub struct InfiniteAnalysis {
    pub poincare: Option<PoincareCharts<f64>>,
    pub pl: Option<PlCharts<f64>>,
    pub sing_inf: bool,
    pub dir_vec_field: i8,
    /// Singularities on `U1` (and paired antipodal `V1` for Poincaré, or `V1` separately for PL).
    pub u1_v1_sings: Vec<Singularity>,
    /// Singularities on `U2` (and paired antipodal `V2` for Poincaré, or `V2` separately for PL).
    pub u2_v2_sings: Vec<Singularity>,
    pub log: String,
    pub log_extended: String,
}

fn format_chart_poly(poly: &Poly2<f64>) -> String {
    format_poly2_f64(poly).replace('x', "z1").replace('y', "z2")
}

fn append_chart_equations(
    log: &mut String,
    u1: &Vf2<f64>,
    v1: &Vf2<f64>,
    u2: &Vf2<f64>,
    v2: &Vf2<f64>,
) {
    for (name, vf) in [("U1", u1), ("V1", v1), ("U2", u2), ("V2", v2)] {
        log.push_str(&format!(
            "{name}: z1' = {}, z2' = {}\n",
            format_chart_poly(&vf.p),
            format_chart_poly(&vf.q),
        ));
    }
    log.push('\n');
}

fn antipodal_chart(chart: ChartKind) -> ChartKind {
    match chart {
        ChartKind::U1 => ChartKind::V1,
        ChartKind::U2 => ChartKind::V2,
        other => other,
    }
}

fn first_nonzero_term_min_deg(f: &Poly1<f64>, min_deg: usize, tol: f64) -> Option<(usize, f64)> {
    f.coeffs()
        .iter()
        .enumerate()
        .skip(min_deg)
        .find(|(_, c)| c.is_finite() && c.abs() > tol)
        .map(|(deg, c)| (deg, *c))
}

struct InfPointSpec<'a> {
    vf_chart: &'a Vf2<f64>,
    vf_antipodal: Option<&'a Vf2<f64>>,
    chart: ChartKind,
    x0: f64,
    l1: f64,
    b: f64,
    l2: f64,
    sdegree: u8,
    pair_antipodal: bool,
}

fn classify_inf_point(
    spec: InfPointSpec<'_>,
    config: &StudyConfig,
    out: &mut Vec<Singularity>,
    log: &mut String,
    log_ext: &mut String,
) -> Result<(), AnalysisError> {
    let InfPointSpec {
        vf_chart,
        vf_antipodal,
        chart,
        x0,
        l1,
        b,
        l2,
        sdegree,
        pair_antipodal,
    } = spec;
    if !x0.is_finite() || !l1.is_finite() || !b.is_finite() || !l2.is_finite() {
        return Err(AnalysisError::NonFinite(format!(
            "infinite point classification on {} received non-finite data (x0={x0}, l1={l1}, b={b}, l2={l2})",
            chart.label()
        )));
    }
    let tol = config.tol_f64().max(1e-10);
    let flow_sign = if sdegree == 0 { 1.0 } else { -1.0 };

    if l1.abs() <= tol && l2.abs() <= tol {
        // Non-elementary infinite singularity (de_inf): keep only physical z2 > 0 trajectories
        // for plotting, while preserving the full-neighborhood sectors and PB index on S².
        let res = blow_up_singularity(vf_chart, x0, 0.0, config)?;
        let pb_index_full = res.pb_index;
        let full_trajs = res.trajectories;
        let trajs_u: Vec<BlowupTrajectory> = full_trajs
            .iter()
            .filter(|t| trajectory_z2_sign(t) > 0)
            .cloned()
            .collect();
        let s1 = Singularity::NonElementary {
            x0,
            y0: 0.0,
            epsilon: config.epsilon,
            trajectories: trajs_u,
            sectors: res.sectors,
            pb_index: pb_index_full,
            chart,
            details: Box::new(SingularityDetails {
                jacobian: Some([l1, b, 0.0, l2]),
                blowup_log: res.blowup_log,
                full_blowup_trajectories: Some(full_trajs),
                ..SingularityDetails::default()
            }),
        };
        log.push_str(&format!("[{}] {}", chart.label(), s1.format_log()));
        log_ext.push_str(&format!("[{}] {}", chart.label(), s1.format_log_extended()));
        log_ext.push_str("------------------------------------------------------------\n");
        out.push(s1);
        if pair_antipodal {
            if let Some(vf_v) = vf_antipodal {
                let ac = antipodal_chart(chart);
                let res_v = blow_up_singularity(vf_v, -x0, 0.0, config)?;
                let pb_index_v_full = res_v.pb_index;
                let full_trajs_v = res_v.trajectories;
                let trajs_v: Vec<BlowupTrajectory> = full_trajs_v
                    .iter()
                    .filter(|t| trajectory_z2_sign(t) > 0)
                    .cloned()
                    .collect();
                let s2 = Singularity::NonElementary {
                    x0: -x0,
                    y0: 0.0,
                    epsilon: config.epsilon,
                    trajectories: trajs_v,
                    sectors: res_v.sectors,
                    pb_index: pb_index_v_full,
                    chart: ac,
                    details: Box::new(SingularityDetails {
                        jacobian: Some([flow_sign * l1, flow_sign * b, 0.0, flow_sign * l2]),
                        blowup_log: res_v.blowup_log,
                        full_blowup_trajectories: Some(full_trajs_v),
                        ..SingularityDetails::default()
                    }),
                };
                log.push_str(&format!("[{}] {}", ac.label(), s2.format_log()));
                log_ext.push_str(&format!("[{}] {}", ac.label(), s2.format_log_extended()));
                log_ext.push_str("------------------------------------------------------------\n");
                out.push(s2);
            }
        }
    } else if l1.abs() <= tol || l2.abs() <= tol {
        // Semi-elementary infinite singularity (se_inf)
        let ff = translate_vf(&vf_chart.p, &vf_chart.q, &x0, &0.0);
        let translated_vf = (x0 != 0.0).then(|| ff.clone());
        let (
            matrix,
            diag_vf,
            h,
            stype1,
            stype2,
            center_sep,
            hyperbolic_sep,
            center_leading_term,
            eigvals,
            eigvecs,
        ) = if l1.abs() <= tol {
            // z2 = 0 (col 1) is the center separatrix; transverse direction (col 2) is hyperbolic.
            let c = if l2.abs() > tol { b / l2 } else { 0.0 };
            let g = transform_vf(&ff, 1.0, c, 0.0, 1.0)?;
            let h = normalize_1000(&g);
            let stable = l2 < 0.0;
            let g_swap = transform_vf(&h, 0.0, 1.0, 1.0, 0.0)?;
            let (hyp_sep, _) = compute_manifold_jet(&g_swap, config, stable);
            // FIX for legacy infinity.mpl:487: translate by `x + x0` and skip deg < 2 noise.
            let s1_poly = ff.p.eval_at_y(&0.0);
            let leading = first_nonzero_term_min_deg(&s1_poly, 2, tol);
            let (m, am) = leading.unwrap_or((2, 0.0));
            let st1 = if m % 2 == 0 {
                if am >= 0.0 {
                    if !stable {
                        1
                    } else {
                        2
                    }
                } else if !stable {
                    3
                } else {
                    4
                }
            } else if am >= 0.0 {
                if !stable {
                    5
                } else {
                    6
                }
            } else if !stable {
                7
            } else {
                8
            };
            (
                [1.0, c, 0.0, 1.0],
                g,
                h,
                st1,
                0,
                Poly1::zero(),
                hyp_sep,
                leading,
                (0.0, l2),
                ([1.0, 0.0], [c, 1.0]),
            )
        } else {
            // z2 = 0 (col 2) is hyperbolic; transverse direction (col 1) is the center manifold.
            let c = if (l2 - l1).abs() > tol {
                b / (l2 - l1)
            } else {
                0.0
            };
            let g = transform_vf(&ff, c, 1.0, 1.0, 0.0)?;
            let h = normalize_1000(&g);
            let stable = l1 < 0.0;
            let (sep, st1, leading) = compute_center_manifold_jet_with_leading(&h, config, stable);
            (
                [c, 1.0, 1.0, 0.0],
                g,
                h,
                st1,
                1,
                sep,
                Poly1::zero(),
                leading,
                (0.0, l1),
                ([c, 1.0], [1.0, 0.0]),
            )
        };
        let s1 = Singularity::SemiElementary {
            x0,
            y0: 0.0,
            matrix,
            local_vf: h,
            stype1,
            stype2,
            center_sep,
            hyperbolic_sep,
            epsilon: config.epsilon,
            chart,
            details: Box::new(SingularityDetails {
                jacobian: Some([l1, b, 0.0, l2]),
                real_eigenvalues: Some(eigvals),
                eigenvectors: Some(eigvecs),
                translated_vf,
                diagonalized_vf: Some(diag_vf),
                center_leading_term,
                ..SingularityDetails::default()
            }),
        };
        log.push_str(&format!("[{}] {}", chart.label(), s1.format_log()));
        log_ext.push_str(&format!("[{}] {}", chart.label(), s1.format_log_extended()));
        log_ext.push_str("------------------------------------------------------------\n");
        out.push(s1);
        if pair_antipodal {
            if let Some(vf_v) = vf_antipodal {
                classify_inf_point(
                    InfPointSpec {
                        vf_chart: vf_v,
                        vf_antipodal: None,
                        chart: antipodal_chart(chart),
                        x0: -x0,
                        l1: flow_sign * l1,
                        b: flow_sign * b,
                        l2: flow_sign * l2,
                        sdegree,
                        pair_antipodal: false,
                    },
                    config,
                    out,
                    log,
                    log_ext,
                )?;
            }
        }
    } else if l1 * l2 < 0.0 {
        // Saddle at infinity (saddle_inf)
        let c = b / (l2 - l1);
        let ff = translate_vf(&vf_chart.p, &vf_chart.q, &x0, &0.0);
        let translated_vf = (x0 != 0.0).then(|| ff.clone());
        let g = transform_vf(&ff, c, 1.0, 1.0, 0.0)?;
        let h = normalize_1000(&g);
        let stable = l2 < 0.0;
        let stype = if stable { -1 } else { 1 };
        let (sep, val) = compute_manifold_jet(&h, config, stable);
        let ratio = if l1.abs() >= l2.abs() {
            (1.0, l1 / l2)
        } else {
            (1.0, l2 / l1)
        };
        if !ratio.1.is_finite() {
            return Err(AnalysisError::NonFinite(format!(
                "non-finite saddle eigenvalue ratio on {} (l1={l1}, l2={l2})",
                chart.label()
            )));
        }
        let s1 = Singularity::Saddle {
            x0,
            y0: 0.0,
            matrix: [c, 1.0, 1.0, 0.0],
            local_vf: h,
            branches: vec![SeparatrixBranch {
                series: sep,
                stype,
                validated: val,
            }],
            epsilon: config.epsilon,
            chart,
            eigenvalue_ratio: ratio,
            details: Box::new(SingularityDetails {
                jacobian: Some([l1, b, 0.0, l2]),
                real_eigenvalues: Some((l2, l1)),
                eigenvectors: Some(([c, 1.0], [1.0, 0.0])),
                translated_vf,
                diagonalized_vf: Some(g),
                ..SingularityDetails::default()
            }),
        };
        log.push_str(&format!("[{}] {}", chart.label(), s1.format_log()));
        log_ext.push_str(&format!("[{}] {}", chart.label(), s1.format_log_extended()));
        log_ext.push_str("------------------------------------------------------------\n");
        out.push(s1);
        if pair_antipodal {
            if let Some(vf_v) = vf_antipodal {
                classify_inf_point(
                    InfPointSpec {
                        vf_chart: vf_v,
                        vf_antipodal: None,
                        chart: antipodal_chart(chart),
                        x0: -x0,
                        l1: flow_sign * l1,
                        b: flow_sign * b,
                        l2: flow_sign * l2,
                        sdegree,
                        pair_antipodal: false,
                    },
                    config,
                    out,
                    log,
                    log_ext,
                )?;
            }
        }
    } else {
        // Node at infinity
        let stab = if l2 > 0.0 {
            Stability::Unstable
        } else {
            Stability::Stable
        };
        let ratio = if l1.abs() >= l2.abs() {
            (1.0, l1 / l2)
        } else {
            (1.0, l2 / l1)
        };
        if !ratio.1.is_finite() {
            return Err(AnalysisError::NonFinite(format!(
                "non-finite node eigenvalue ratio on {} (l1={l1}, l2={l2})",
                chart.label()
            )));
        }
        let c = if (l2 - l1).abs() > tol {
            b / (l2 - l1)
        } else {
            0.0
        };
        let s1 = Singularity::Node {
            x0,
            y0: 0.0,
            stability: stab,
            chart,
            eigenvalue_ratio: ratio,
            details: Box::new(SingularityDetails {
                jacobian: Some([l1, b, 0.0, l2]),
                real_eigenvalues: Some((l1, l2)),
                eigenvectors: Some(([1.0, 0.0], [c, 1.0])),
                ..SingularityDetails::default()
            }),
        };
        log.push_str(&format!("[{}] {}", chart.label(), s1.format_log()));
        log_ext.push_str(&format!("[{}] {}", chart.label(), s1.format_log_extended()));
        log_ext.push_str("------------------------------------------------------------\n");
        out.push(s1);
        if pair_antipodal {
            let ac = antipodal_chart(chart);
            let a_stab = if sdegree != 0 {
                match stab {
                    Stability::Stable => Stability::Unstable,
                    Stability::Unstable => Stability::Stable,
                }
            } else {
                stab
            };
            let s2 = Singularity::Node {
                x0: -x0,
                y0: 0.0,
                stability: a_stab,
                chart: ac,
                eigenvalue_ratio: ratio,
                details: Box::new(SingularityDetails {
                    jacobian: Some([flow_sign * l1, flow_sign * b, 0.0, flow_sign * l2]),
                    real_eigenvalues: Some((flow_sign * l1, flow_sign * l2)),
                    eigenvectors: Some(([1.0, 0.0], [c, 1.0])),
                    ..SingularityDetails::default()
                }),
            };
            log.push_str(&format!("[{}] {}", ac.label(), s2.format_log()));
            log_ext.push_str(&format!("[{}] {}", ac.label(), s2.format_log_extended()));
            log_ext.push_str("------------------------------------------------------------\n");
            out.push(s2);
        }
    }
    Ok(())
}

/// Analyze infinite singularities for an exact rational vector field `(P, Q)`
/// on either the Poincaré `(1, 1)` disc or Poincaré–Lyapunov `(p, q)` disc.
pub fn analyze_infinite_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    config: &StudyConfig,
) -> Result<InfiniteAnalysis, AnalysisError> {
    let work = config.working_digits();
    let mut log = String::new();
    let mut log_ext = String::new();
    let mut u1_v1_sings = Vec::new();
    let mut u2_v2_sings = Vec::new();

    if config.p_weight == 1 && config.q_weight == 1 {
        let pc_r = poincare_charts(p, q, &RBig::ZERO);
        let pc_f = PoincareCharts {
            degree: pc_r.degree,
            u1: Vf2 {
                p: pc_r.u1.p.to_f64(),
                q: pc_r.u1.q.to_f64(),
            },
            v1: Vf2 {
                p: pc_r.v1.p.to_f64(),
                q: pc_r.v1.q.to_f64(),
            },
            u2: Vf2 {
                p: pc_r.u2.p.to_f64(),
                q: pc_r.u2.q.to_f64(),
            },
            v2: Vf2 {
                p: pc_r.v2.p.to_f64(),
                q: pc_r.v2.q.to_f64(),
            },
            sing_inf: pc_r.sing_inf,
            dir_vec_field: pc_r.dir_vec_field,
        };
        let sdegree = if pc_r.dir_vec_field > 0 { 0 } else { 1 };
        log.push_str("We make a study on the Poincare disc.\n\n");
        append_chart_equations(&mut log, &pc_f.u1, &pc_f.v1, &pc_f.u2, &pc_f.v2);
        log_ext.push_str(&log);

        if !pc_r.sing_inf {
            let d = pc_r.degree;
            let p_d = p.homogeneous_part(d);
            let q_d = q.homogeneous_part(d);
            let p_dm1 = if d >= 1 {
                p.homogeneous_part(d - 1)
            } else {
                Poly2::zero()
            };
            let q_dm1 = if d >= 1 {
                q.homogeneous_part(d - 1)
            } else {
                Poly2::zero()
            };

            // U1 roots: h(y) = Q_d(1, y) - y * P_d(1, y)
            let y_poly = Poly1::from_dense(vec![RBig::ZERO, RBig::ONE]);
            let pd_1 = p_d.eval_at_x(&RBig::ONE);
            let qd_1 = q_d.eval_at_x(&RBig::ONE);
            let h_u1 = qd_1.sub_ref(&y_poly.mul_ref(&pd_1));
            let dh_u1 = h_u1.deriv();
            let q_m_yp_u1 = q_dm1
                .eval_at_x(&RBig::ONE)
                .sub_ref(&y_poly.mul_ref(&p_dm1.eval_at_x(&RBig::ONE)));

            if !h_u1.is_zero() {
                for r in isolate_real_roots_rbig(&h_u1, work)? {
                    let y0_m = r.to_mpf(work);
                    let y0_f = r.to_f64();
                    let t1 = if let p4_roots::RealRoot::Exact { ref value, .. } = r {
                        MpFloat::from_rbig(&dh_u1.eval(value), 20).to_f64_lossy()
                    } else {
                        dh_u1.eval_mpf(&y0_m, work).to_f64_lossy()
                    };
                    let t2 = if let p4_roots::RealRoot::Exact { ref value, .. } = r {
                        MpFloat::from_rbig(&q_m_yp_u1.eval(value), 20).to_f64_lossy()
                    } else {
                        q_m_yp_u1.eval_mpf(&y0_m, work).to_f64_lossy()
                    };
                    let t3 = if let p4_roots::RealRoot::Exact { ref value, .. } = r {
                        MpFloat::from_rbig(&pd_1.eval(value).neg_val(), 20).to_f64_lossy()
                    } else {
                        pd_1.eval_mpf(&y0_m, work).neg_val().to_f64_lossy()
                    };
                    classify_inf_point(
                        InfPointSpec {
                            vf_chart: &pc_f.u1,
                            vf_antipodal: Some(&pc_f.v1),
                            chart: ChartKind::U1,
                            x0: y0_f,
                            l1: t1,
                            b: t2,
                            l2: t3,
                            sdegree,
                            pair_antipodal: true,
                        },
                        config,
                        &mut u1_v1_sings,
                        &mut log,
                        &mut log_ext,
                    )?;
                }
            }

            // U2 origin: is (0, 0) a singularity of U2?
            let pd_y1 = p_d.eval_at_y(&RBig::ONE);
            let qd_y1 = q_d.eval_at_y(&RBig::ONE);
            let x_poly = Poly1::from_dense(vec![RBig::ZERO, RBig::ONE]);
            let h_u2 = pd_y1.sub_ref(&x_poly.mul_ref(&qd_y1));
            if h_u2.eval(&RBig::ZERO).is_zero() {
                let t1 = MpFloat::from_rbig(&h_u2.deriv().eval(&RBig::ZERO), 20).to_f64_lossy();
                let t2 =
                    MpFloat::from_rbig(&p_dm1.eval(&RBig::ZERO, &RBig::ONE), 20).to_f64_lossy();
                let t3 = MpFloat::from_rbig(&q_d.eval(&RBig::ZERO, &RBig::ONE).neg_val(), 20)
                    .to_f64_lossy();
                classify_inf_point(
                    InfPointSpec {
                        vf_chart: &pc_f.u2,
                        vf_antipodal: Some(&pc_f.v2),
                        chart: ChartKind::U2,
                        x0: 0.0,
                        l1: t1,
                        b: t2,
                        l2: t3,
                        sdegree,
                        pair_antipodal: true,
                    },
                    config,
                    &mut u2_v2_sings,
                    &mut log,
                    &mut log_ext,
                )?;
            }
        } else {
            // Line of singularities at infinity (find_inf_roots_sing)
            log.push_str("Infinity is a line of singularities.\n");
            log_ext.push_str("Infinity is a line of singularities.\n");
            for (vf_r, chart) in [(&pc_r.u1, ChartKind::U1), (&pc_r.v1, ChartKind::V1)] {
                let p0_poly = vf_r.p.eval_at_y(&RBig::ZERO);
                let q0_poly = vf_r.q.eval_at_y(&RBig::ZERO);
                let (primary, secondary) = if p0_poly.degree().unwrap_or(0) > 0 {
                    (&p0_poly, &q0_poly)
                } else {
                    (&q0_poly, &p0_poly)
                };
                if primary.degree().unwrap_or(0) > 0 {
                    for r in isolate_real_roots_rbig(primary, work)? {
                        let pt = match r {
                            p4_roots::RealRoot::Exact { value, .. } => {
                                if secondary.eval(&value).is_zero() {
                                    Some(p4_roots::RealPoint::Exact {
                                        x: value,
                                        y: RBig::ZERO,
                                    })
                                } else {
                                    None
                                }
                            }
                            _ => {
                                let xm = r.to_mpf(work);
                                let tol = MpFloat::parse_decimal(
                                    &format!("1e-{}", config.precision),
                                    work,
                                )?;
                                if secondary.eval_mpf(&xm, work).abs() <= tol {
                                    Some(p4_roots::RealPoint::Numeric {
                                        x: xm,
                                        y: MpFloat::zero(work),
                                    })
                                } else {
                                    None
                                }
                            }
                        };
                        if let Some(p0) = pt {
                            let s = classify_finite_singularity_rbig(
                                &vf_r.p, &vf_r.q, &p0, config, chart,
                            )?;
                            log.push_str(&format!("[{}] {}", chart.label(), s.format_log()));
                            log_ext.push_str(&format!(
                                "[{}] {}",
                                chart.label(),
                                s.format_log_extended()
                            ));
                            log_ext.push_str(
                                "------------------------------------------------------------\n",
                            );
                            u1_v1_sings.push(s);
                        }
                    }
                }
            }
            for (vf_r, chart) in [(&pc_r.u2, ChartKind::U2), (&pc_r.v2, ChartKind::V2)] {
                if vf_r.p.eval(&RBig::ZERO, &RBig::ZERO).is_zero()
                    && vf_r.q.eval(&RBig::ZERO, &RBig::ZERO).is_zero()
                {
                    let origin = p4_roots::RealPoint::Exact {
                        x: RBig::ZERO,
                        y: RBig::ZERO,
                    };
                    let s =
                        classify_finite_singularity_rbig(&vf_r.p, &vf_r.q, &origin, config, chart)?;
                    log.push_str(&format!("[{}] {}", chart.label(), s.format_log()));
                    log_ext.push_str(&format!("[{}] {}", chart.label(), s.format_log_extended()));
                    log_ext
                        .push_str("------------------------------------------------------------\n");
                    u2_v2_sings.push(s);
                }
            }
        }

        return Ok(InfiniteAnalysis {
            poincare: Some(pc_f),
            pl: None,
            sing_inf: pc_r.sing_inf,
            dir_vec_field: pc_r.dir_vec_field,
            u1_v1_sings,
            u2_v2_sings,
            log,
            log_extended: log_ext,
        });
    }

    // Poincaré–Lyapunov (p, q) compactification
    let pl_r = pl_charts(p, q, config.p_weight, config.q_weight, &RBig::ZERO)?;
    let pl_f = PlCharts {
        p_weight: pl_r.p_weight,
        q_weight: pl_r.q_weight,
        quasi_degree: pl_r.quasi_degree,
        u1: Vf2 {
            p: pl_r.u1.p.to_f64(),
            q: pl_r.u1.q.to_f64(),
        },
        v1: Vf2 {
            p: pl_r.v1.p.to_f64(),
            q: pl_r.v1.q.to_f64(),
        },
        u2: Vf2 {
            p: pl_r.u2.p.to_f64(),
            q: pl_r.u2.q.to_f64(),
        },
        v2: Vf2 {
            p: pl_r.v2.p.to_f64(),
            q: pl_r.v2.q.to_f64(),
        },
        cylinder: (pl_r.cylinder.0.to_f64(), pl_r.cylinder.1.to_f64()),
        sing_inf: pl_r.sing_inf,
    };
    log.push_str(&format!(
        "We make the study on the Poincare-Lyapunov disc of degree ({}, {}).\n",
        config.p_weight, config.q_weight
    ));
    append_chart_equations(&mut log, &pl_f.u1, &pl_f.v1, &pl_f.u2, &pl_f.v2);
    log_ext.push_str(&log);

    if !pl_r.sing_inf {
        for (vf_r, vf_f, chart) in [
            (&pl_r.u1, &pl_f.u1, ChartKind::U1),
            (&pl_r.v1, &pl_f.v1, ChartKind::V1),
        ] {
            let p_z20 = vf_r.p.eval_at_y(&RBig::ZERO);
            if p_z20.is_zero() || p_z20.degree().unwrap_or(0) == 0 {
                continue;
            }
            for r in isolate_real_roots_rbig(&p_z20, work)? {
                let x0_m = r.to_mpf(work);
                let x0_f = r.to_f64();
                let t1 = vf_f.p.partial_x().eval(&x0_f, &0.0);
                let t2 = vf_f.p.partial_y().eval(&x0_f, &0.0);
                let t3 = vf_f.q.partial_y().eval(&x0_f, &0.0);
                let _ = x0_m;
                classify_inf_point(
                    InfPointSpec {
                        vf_chart: vf_f,
                        vf_antipodal: None,
                        chart,
                        x0: x0_f,
                        l1: t1,
                        b: t2,
                        l2: t3,
                        sdegree: 0,
                        pair_antipodal: false,
                    },
                    config,
                    &mut u1_v1_sings,
                    &mut log,
                    &mut log_ext,
                )?;
            }
        }

        for (vf_r, vf_f, chart) in [
            (&pl_r.u2, &pl_f.u2, ChartKind::U2),
            (&pl_r.v2, &pl_f.v2, ChartKind::V2),
        ] {
            if vf_r.p.eval(&RBig::ZERO, &RBig::ZERO).is_zero()
                && vf_r.q.eval(&RBig::ZERO, &RBig::ZERO).is_zero()
            {
                let t1 = vf_f.p.partial_x().eval(&0.0, &0.0);
                let t2 = vf_f.p.partial_y().eval(&0.0, &0.0);
                let t3 = vf_f.q.partial_y().eval(&0.0, &0.0);
                classify_inf_point(
                    InfPointSpec {
                        vf_chart: vf_f,
                        vf_antipodal: None,
                        chart,
                        x0: 0.0,
                        l1: t1,
                        b: t2,
                        l2: t3,
                        sdegree: 0,
                        pair_antipodal: false,
                    },
                    config,
                    &mut u2_v2_sings,
                    &mut log,
                    &mut log_ext,
                )?;
            }
        }
    } else {
        log.push_str("Infinity is a line of singularities.\n");
        log_ext.push_str("Infinity is a line of singularities.\n");
        for (vf_r, chart) in [(&pl_r.u1, ChartKind::U1), (&pl_r.v1, ChartKind::V1)] {
            let p0_poly = vf_r.p.eval_at_y(&RBig::ZERO);
            let q0_poly = vf_r.q.eval_at_y(&RBig::ZERO);
            let (primary, secondary) = if p0_poly.degree().unwrap_or(0) > 0 {
                (&p0_poly, &q0_poly)
            } else {
                (&q0_poly, &p0_poly)
            };
            if primary.degree().unwrap_or(0) > 0 {
                for r in isolate_real_roots_rbig(primary, work)? {
                    let pt = match r {
                        p4_roots::RealRoot::Exact { value, .. } => {
                            if secondary.eval(&value).is_zero() {
                                Some(p4_roots::RealPoint::Exact {
                                    x: value,
                                    y: RBig::ZERO,
                                })
                            } else {
                                None
                            }
                        }
                        _ => {
                            let xm = r.to_mpf(work);
                            let tol =
                                MpFloat::parse_decimal(&format!("1e-{}", config.precision), work)?;
                            if secondary.eval_mpf(&xm, work).abs() <= tol {
                                Some(p4_roots::RealPoint::Numeric {
                                    x: xm,
                                    y: MpFloat::zero(work),
                                })
                            } else {
                                None
                            }
                        }
                    };
                    if let Some(p0) = pt {
                        let s =
                            classify_finite_singularity_rbig(&vf_r.p, &vf_r.q, &p0, config, chart)?;
                        log.push_str(&format!("[{}] {}", chart.label(), s.format_log()));
                        log_ext.push_str(&format!(
                            "[{}] {}",
                            chart.label(),
                            s.format_log_extended()
                        ));
                        log_ext.push_str(
                            "------------------------------------------------------------\n",
                        );
                        u1_v1_sings.push(s);
                    }
                }
            }
        }
        for (vf_r, chart) in [(&pl_r.u2, ChartKind::U2), (&pl_r.v2, ChartKind::V2)] {
            if vf_r.p.eval(&RBig::ZERO, &RBig::ZERO).is_zero()
                && vf_r.q.eval(&RBig::ZERO, &RBig::ZERO).is_zero()
            {
                let origin = p4_roots::RealPoint::Exact {
                    x: RBig::ZERO,
                    y: RBig::ZERO,
                };
                let s = classify_finite_singularity_rbig(&vf_r.p, &vf_r.q, &origin, config, chart)?;
                log.push_str(&format!("[{}] {}", chart.label(), s.format_log()));
                log_ext.push_str(&format!("[{}] {}", chart.label(), s.format_log_extended()));
                log_ext.push_str("------------------------------------------------------------\n");
                u2_v2_sings.push(s);
            }
        }
    }

    Ok(InfiniteAnalysis {
        poincare: None,
        pl: Some(pl_f),
        sing_inf: pl_r.sing_inf,
        dir_vec_field: 1,
        u1_v1_sings,
        u2_v2_sings,
        log,
        log_extended: log_ext,
    })
}

/// Analyze infinite singularities for a numeric `MpFloat` vector field `(P, Q)`.
pub fn analyze_infinite_mpf(
    p: &Poly2<MpFloat>,
    q: &Poly2<MpFloat>,
    config: &StudyConfig,
) -> Result<InfiniteAnalysis, AnalysisError> {
    let work = config.working_digits();
    let zero = MpFloat::zero(work);
    let tol_im = MpFloat::parse_decimal(&format!("1e-{}", config.precision + 4), work)?;
    let dedup = MpFloat::parse_decimal(&format!("1e-{}", config.precision + 4), work)?;
    let tol = MpFloat::parse_decimal(&format!("1e-{}", config.precision), work)?;
    let mut log = String::new();
    let mut log_ext = String::new();
    let mut u1_v1_sings = Vec::new();
    let mut u2_v2_sings = Vec::new();

    if config.p_weight == 1 && config.q_weight == 1 {
        let pc_m = poincare_charts(p, q, &zero);
        let pc_f = PoincareCharts {
            degree: pc_m.degree,
            u1: Vf2 {
                p: pc_m.u1.p.to_f64(),
                q: pc_m.u1.q.to_f64(),
            },
            v1: Vf2 {
                p: pc_m.v1.p.to_f64(),
                q: pc_m.v1.q.to_f64(),
            },
            u2: Vf2 {
                p: pc_m.u2.p.to_f64(),
                q: pc_m.u2.q.to_f64(),
            },
            v2: Vf2 {
                p: pc_m.v2.p.to_f64(),
                q: pc_m.v2.q.to_f64(),
            },
            sing_inf: pc_m.sing_inf,
            dir_vec_field: pc_m.dir_vec_field,
        };
        let sdegree = if pc_m.dir_vec_field > 0 { 0 } else { 1 };
        log.push_str("We make a study on the Poincare disc.\n\n");
        append_chart_equations(&mut log, &pc_f.u1, &pc_f.v1, &pc_f.u2, &pc_f.v2);
        log_ext.push_str(&log);

        if !pc_m.sing_inf {
            let h_u1 = pc_m.u1.p.eval_at_y(&zero);
            if !h_u1.is_zero() && h_u1.degree().unwrap_or(0) > 0 {
                for r in real_roots_aberth_mpf(&h_u1, &tol_im, &dedup)? {
                    let x0_f = r.to_f64_lossy();
                    let t1 = pc_f.u1.p.partial_x().eval(&x0_f, &0.0);
                    let t2 = pc_f.u1.p.partial_y().eval(&x0_f, &0.0);
                    let t3 = pc_f.u1.q.partial_y().eval(&x0_f, &0.0);
                    classify_inf_point(
                        InfPointSpec {
                            vf_chart: &pc_f.u1,
                            vf_antipodal: Some(&pc_f.v1),
                            chart: ChartKind::U1,
                            x0: x0_f,
                            l1: t1,
                            b: t2,
                            l2: t3,
                            sdegree,
                            pair_antipodal: true,
                        },
                        config,
                        &mut u1_v1_sings,
                        &mut log,
                        &mut log_ext,
                    )?;
                }
            }
            if pc_m.u2.p.eval(&zero, &zero).abs() <= tol
                && pc_m.u2.q.eval(&zero, &zero).abs() <= tol
            {
                let t1 = pc_f.u2.p.partial_x().eval(&0.0, &0.0);
                let t2 = pc_f.u2.p.partial_y().eval(&0.0, &0.0);
                let t3 = pc_f.u2.q.partial_y().eval(&0.0, &0.0);
                classify_inf_point(
                    InfPointSpec {
                        vf_chart: &pc_f.u2,
                        vf_antipodal: Some(&pc_f.v2),
                        chart: ChartKind::U2,
                        x0: 0.0,
                        l1: t1,
                        b: t2,
                        l2: t3,
                        sdegree,
                        pair_antipodal: true,
                    },
                    config,
                    &mut u2_v2_sings,
                    &mut log,
                    &mut log_ext,
                )?;
            }
        } else {
            log.push_str("Infinity is a line of singularities.\n");
            log_ext.push_str("Infinity is a line of singularities.\n");
            for (vf_m, chart) in [(&pc_m.u1, ChartKind::U1), (&pc_m.v1, ChartKind::V1)] {
                let p0_poly = vf_m.p.eval_at_y(&zero);
                let q0_poly = vf_m.q.eval_at_y(&zero);
                let (primary, secondary) = if p0_poly.degree().unwrap_or(0) > 0 {
                    (&p0_poly, &q0_poly)
                } else {
                    (&q0_poly, &p0_poly)
                };
                if !primary.is_zero() && primary.degree().unwrap_or(0) > 0 {
                    for r in real_roots_aberth_mpf(primary, &tol_im, &dedup)? {
                        if secondary.eval(&r).abs() <= tol {
                            let s = classify_finite_singularity_mpf(
                                &vf_m.p, &vf_m.q, &r, &zero, config, chart,
                            )?;
                            log.push_str(&format!("[{}] {}", chart.label(), s.format_log()));
                            log_ext.push_str(&format!(
                                "[{}] {}",
                                chart.label(),
                                s.format_log_extended()
                            ));
                            log_ext.push_str(
                                "------------------------------------------------------------\n",
                            );
                            u1_v1_sings.push(s);
                        }
                    }
                }
            }
            for (vf_m, chart) in [(&pc_m.u2, ChartKind::U2), (&pc_m.v2, ChartKind::V2)] {
                if vf_m.p.eval(&zero, &zero).abs() <= tol && vf_m.q.eval(&zero, &zero).abs() <= tol
                {
                    let s = classify_finite_singularity_mpf(
                        &vf_m.p, &vf_m.q, &zero, &zero, config, chart,
                    )?;
                    log.push_str(&format!("[{}] {}", chart.label(), s.format_log()));
                    log_ext.push_str(&format!("[{}] {}", chart.label(), s.format_log_extended()));
                    log_ext
                        .push_str("------------------------------------------------------------\n");
                    u2_v2_sings.push(s);
                }
            }
        }
        return Ok(InfiniteAnalysis {
            poincare: Some(pc_f),
            pl: None,
            sing_inf: pc_m.sing_inf,
            dir_vec_field: pc_m.dir_vec_field,
            u1_v1_sings,
            u2_v2_sings,
            log,
            log_extended: log_ext,
        });
    }

    // Numeric PL (p, q)
    let pl_m = pl_charts(p, q, config.p_weight, config.q_weight, &zero)?;
    let pl_f = PlCharts {
        p_weight: pl_m.p_weight,
        q_weight: pl_m.q_weight,
        quasi_degree: pl_m.quasi_degree,
        u1: Vf2 {
            p: pl_m.u1.p.to_f64(),
            q: pl_m.u1.q.to_f64(),
        },
        v1: Vf2 {
            p: pl_m.v1.p.to_f64(),
            q: pl_m.v1.q.to_f64(),
        },
        u2: Vf2 {
            p: pl_m.u2.p.to_f64(),
            q: pl_m.u2.q.to_f64(),
        },
        v2: Vf2 {
            p: pl_m.v2.p.to_f64(),
            q: pl_m.v2.q.to_f64(),
        },
        cylinder: (
            p4_poly::Poly3::from_terms(
                pl_m.cylinder
                    .0
                    .terms()
                    .iter()
                    .map(|(a, b, c, v)| (*a, *b, *c, v.to_f64_lossy()))
                    .collect(),
            ),
            p4_poly::Poly3::from_terms(
                pl_m.cylinder
                    .1
                    .terms()
                    .iter()
                    .map(|(a, b, c, v)| (*a, *b, *c, v.to_f64_lossy()))
                    .collect(),
            ),
        ),
        sing_inf: pl_m.sing_inf,
    };
    log.push_str(&format!(
        "We make the study on the Poincare-Lyapunov disc of degree ({}, {}).\n",
        config.p_weight, config.q_weight
    ));
    append_chart_equations(&mut log, &pl_f.u1, &pl_f.v1, &pl_f.u2, &pl_f.v2);
    log_ext.push_str(&log);
    if !pl_m.sing_inf {
        for (vf_m, vf_f, chart) in [
            (&pl_m.u1, &pl_f.u1, ChartKind::U1),
            (&pl_m.v1, &pl_f.v1, ChartKind::V1),
        ] {
            let p_z20 = vf_m.p.eval_at_y(&zero);
            if !p_z20.is_zero() && p_z20.degree().unwrap_or(0) > 0 {
                for r in real_roots_aberth_mpf(&p_z20, &tol_im, &dedup)? {
                    let x0_f = r.to_f64_lossy();
                    let t1 = vf_f.p.partial_x().eval(&x0_f, &0.0);
                    let t2 = vf_f.p.partial_y().eval(&x0_f, &0.0);
                    let t3 = vf_f.q.partial_y().eval(&x0_f, &0.0);
                    classify_inf_point(
                        InfPointSpec {
                            vf_chart: vf_f,
                            vf_antipodal: None,
                            chart,
                            x0: x0_f,
                            l1: t1,
                            b: t2,
                            l2: t3,
                            sdegree: 0,
                            pair_antipodal: false,
                        },
                        config,
                        &mut u1_v1_sings,
                        &mut log,
                        &mut log_ext,
                    )?;
                }
            }
        }
        for (vf_m, vf_f, chart) in [
            (&pl_m.u2, &pl_f.u2, ChartKind::U2),
            (&pl_m.v2, &pl_f.v2, ChartKind::V2),
        ] {
            if vf_m.p.eval(&zero, &zero).abs() <= tol && vf_m.q.eval(&zero, &zero).abs() <= tol {
                let t1 = vf_f.p.partial_x().eval(&0.0, &0.0);
                let t2 = vf_f.p.partial_y().eval(&0.0, &0.0);
                let t3 = vf_f.q.partial_y().eval(&0.0, &0.0);
                classify_inf_point(
                    InfPointSpec {
                        vf_chart: vf_f,
                        vf_antipodal: None,
                        chart,
                        x0: 0.0,
                        l1: t1,
                        b: t2,
                        l2: t3,
                        sdegree: 0,
                        pair_antipodal: false,
                    },
                    config,
                    &mut u2_v2_sings,
                    &mut log,
                    &mut log_ext,
                )?;
            }
        }
    } else {
        log.push_str("Infinity is a line of singularities.\n");
        log_ext.push_str("Infinity is a line of singularities.\n");
        for (vf_m, chart) in [(&pl_m.u1, ChartKind::U1), (&pl_m.v1, ChartKind::V1)] {
            let p0_poly = vf_m.p.eval_at_y(&zero);
            let q0_poly = vf_m.q.eval_at_y(&zero);
            let (primary, secondary) = if p0_poly.degree().unwrap_or(0) > 0 {
                (&p0_poly, &q0_poly)
            } else {
                (&q0_poly, &p0_poly)
            };
            if !primary.is_zero() && primary.degree().unwrap_or(0) > 0 {
                for r in real_roots_aberth_mpf(primary, &tol_im, &dedup)? {
                    if secondary.eval(&r).abs() <= tol {
                        let s = classify_finite_singularity_mpf(
                            &vf_m.p, &vf_m.q, &r, &zero, config, chart,
                        )?;
                        log.push_str(&format!("[{}] {}", chart.label(), s.format_log()));
                        log_ext.push_str(&format!(
                            "[{}] {}",
                            chart.label(),
                            s.format_log_extended()
                        ));
                        log_ext.push_str(
                            "------------------------------------------------------------\n",
                        );
                        u1_v1_sings.push(s);
                    }
                }
            }
        }
        for (vf_m, chart) in [(&pl_m.u2, ChartKind::U2), (&pl_m.v2, ChartKind::V2)] {
            if vf_m.p.eval(&zero, &zero).abs() <= tol && vf_m.q.eval(&zero, &zero).abs() <= tol {
                let s =
                    classify_finite_singularity_mpf(&vf_m.p, &vf_m.q, &zero, &zero, config, chart)?;
                log.push_str(&format!("[{}] {}", chart.label(), s.format_log()));
                log_ext.push_str(&format!("[{}] {}", chart.label(), s.format_log_extended()));
                log_ext.push_str("------------------------------------------------------------\n");
                u2_v2_sings.push(s);
            }
        }
    }

    Ok(InfiniteAnalysis {
        poincare: None,
        pl: Some(pl_f),
        sing_inf: pl_m.sing_inf,
        dir_vec_field: 1,
        u1_v1_sings,
        u2_v2_sings,
        log,
        log_extended: log_ext,
    })
}

trait EvalMpf {
    fn eval_mpf(&self, x: &MpFloat, prec: usize) -> MpFloat;
}

impl EvalMpf for Poly1<RBig> {
    fn eval_mpf(&self, x: &MpFloat, prec: usize) -> MpFloat {
        let m = Poly1::from_dense(
            self.coeffs()
                .iter()
                .map(|c| MpFloat::from_rbig(c, prec))
                .collect(),
        );
        m.eval(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_inf_point_rejects_non_finite_data() {
        let vf = Vf2 {
            p: Poly2::zero(),
            q: Poly2::zero(),
        };
        let cfg = StudyConfig::default();
        let cases = [
            (f64::NAN, 1.0, 0.0, 1.0),
            (0.0, f64::NAN, 0.0, 1.0),
            (0.0, 1.0, f64::NAN, 1.0),
            (0.0, 1.0, 0.0, f64::NAN),
            (f64::INFINITY, 1.0, 0.0, 1.0),
            (0.0, f64::NEG_INFINITY, 0.0, 1.0),
            (0.0, 1.0, f64::INFINITY, 1.0),
            (0.0, 1.0, 0.0, f64::NEG_INFINITY),
            (0.0, 1e308, 0.0, 1e-5),
            (0.0, -1e308, 0.0, 1e-5),
        ];
        for (x0, l1, b, l2) in cases {
            let mut out = Vec::new();
            let mut log = String::new();
            let mut log_ext = String::new();
            let res = classify_inf_point(
                InfPointSpec {
                    vf_chart: &vf,
                    vf_antipodal: None,
                    chart: ChartKind::U1,
                    x0,
                    l1,
                    b,
                    l2,
                    sdegree: 0,
                    pair_antipodal: false,
                },
                &cfg,
                &mut out,
                &mut log,
                &mut log_ext,
            );
            assert!(
                matches!(res, Err(AnalysisError::NonFinite(_))),
                "expected NonFinite for ({x0}, {l1}, {b}, {l2}), got {res:?}"
            );
            assert!(out.is_empty());
        }
    }
}
