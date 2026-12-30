use p4_analysis::{
    study_vector_field_rbig, CenterReason, ChartKind, Singularity, Stability, StudyConfig,
    StudyType, WeakFocusKind,
};
use p4_poly::parser::parse_poly2_exact;

#[test]
fn linear_saddle_and_lotka_volterra_infinity_antipodal_symmetry() {
    let cfg = StudyConfig::default();

    // Linear saddle: x' = x, y' = -y (d = 1 => dir_vec_field = +1)
    let p = parse_poly2_exact("x").unwrap();
    let q = parse_poly2_exact("-y").unwrap();
    let res = study_vector_field_rbig(&p, &q, None, &StudyType::All, &cfg).unwrap();
    assert!(!res.gcf.had_common_factor);
    assert!(res.gcf.is_hamiltonian);
    assert_eq!(res.finite_singularities.len(), 1);
    assert!(matches!(
        res.finite_singularities[0],
        Singularity::Saddle { .. }
    ));

    let inf = res.infinite.unwrap();
    assert!(!inf.sing_inf);
    assert_eq!(inf.dir_vec_field, 1);
    // U1 root at z1=0 + antipodal V1 => 2 singularities
    assert_eq!(inf.u1_v1_sings.len(), 2);
    assert_eq!(inf.u1_v1_sings[0].chart(), ChartKind::U1);
    assert_eq!(inf.u1_v1_sings[1].chart(), ChartKind::V1);
    assert!(matches!(
        inf.u1_v1_sings[0],
        Singularity::Node {
            stability: Stability::Stable,
            ..
        }
    ));
    assert!(matches!(
        inf.u1_v1_sings[1],
        Singularity::Node {
            stability: Stability::Stable,
            ..
        }
    ));
    // U2 origin + antipodal V2 => 2 unstable nodes
    assert_eq!(inf.u2_v2_sings.len(), 2);
    assert!(matches!(
        inf.u2_v2_sings[0],
        Singularity::Node {
            stability: Stability::Unstable,
            ..
        }
    ));
    assert!(matches!(
        inf.u2_v2_sings[1],
        Singularity::Node {
            stability: Stability::Unstable,
            ..
        }
    ));

    // Lotka-Volterra: x' = x - x*y, y' = x*y - y (d = 2 => dir_vec_field = -1, antipodal flip!)
    let plv = parse_poly2_exact("x - x*y").unwrap();
    let qlv = parse_poly2_exact("x*y - y").unwrap();
    let lv_res = study_vector_field_rbig(&plv, &qlv, None, &StudyType::All, &cfg).unwrap();
    let lv_inf = lv_res.infinite.unwrap();
    assert_eq!(lv_inf.dir_vec_field, -1);
    assert!(!lv_inf.sing_inf);
    // Check antipodal pairing flips saddle branch stype when d-1 is odd
    assert!(!lv_inf.u1_v1_sings.is_empty());
    assert_eq!(lv_inf.u1_v1_sings.len() % 2, 0);
}

#[test]
fn gcf_reduction_and_sing_inf_line_of_singularities() {
    let cfg = StudyConfig::default();

    // (x^2 + y^2 - 1) * (y, -x) => GCF = x^2 + y^2 - 1, reduced = (y, -x) Hamiltonian center
    let p = parse_poly2_exact("(x^2 + y^2 - 1)*y").unwrap();
    let q = parse_poly2_exact("-(x^2 + y^2 - 1)*x").unwrap();
    let res = study_vector_field_rbig(&p, &q, None, &StudyType::All, &cfg).unwrap();
    assert!(res.gcf.had_common_factor);
    assert!(res.gcf.is_hamiltonian);
    assert_eq!(
        res.gcf.gcf,
        parse_poly2_exact("x^2 + y^2 - 1").unwrap().to_f64()
    );
    assert_eq!(res.finite_singularities.len(), 1);
    assert!(matches!(
        res.finite_singularities[0],
        Singularity::WeakFocus {
            kind: WeakFocusKind::Center,
            center_reason: Some(CenterReason::Hamiltonian),
            ..
        }
    ));
    // Reduced (y, -x) has NO infinite singularities on the equator
    let inf = res.infinite.unwrap();
    assert!(inf.u1_v1_sings.is_empty());
    assert!(inf.u2_v2_sings.is_empty());

    // Homogeneous radial system: x' = x^2, y' = x*y
    // Full study extracts GCF = x and studies reduced (x, y) (d = 1 => dir_vec_field = +1, sing_inf = true)
    let hp = parse_poly2_exact("x^2").unwrap();
    let hq = parse_poly2_exact("x*y").unwrap();
    let hres = study_vector_field_rbig(&hp, &hq, None, &StudyType::InfiniteOnly, &cfg).unwrap();
    assert!(hres.gcf.had_common_factor);
    assert!(hres.finite_singularities.is_empty());
    let hinf = hres.infinite.unwrap();
    assert!(hinf.sing_inf);
    assert_eq!(hinf.dir_vec_field, 1);

    // Direct infinite analysis on unreduced (x^2, x*y) sees d = 2 => dir_vec_field = -1, sing_inf = true
    let hinf_raw = p4_analysis::analyze_infinite_rbig(&hp, &hq, &cfg).unwrap();
    assert!(hinf_raw.sing_inf);
    assert_eq!(hinf_raw.dir_vec_field, -1);
}

#[test]
fn pl_lienard_and_se_inf_translation_fix_and_study_modes() {
    // PL (1, 2) study on Lienard: x' = y, y' = -x - x^3
    let pl_cfg = StudyConfig {
        p_weight: 1,
        q_weight: 2,
        ..StudyConfig::default()
    };
    let lp = parse_poly2_exact("y").unwrap();
    let lq = parse_poly2_exact("-x - x^3").unwrap();
    let lres = study_vector_field_rbig(&lp, &lq, None, &StudyType::All, &pl_cfg).unwrap();
    assert!(lres.pl_charts.is_some());
    assert!(lres.infinite.unwrap().pl.is_some());
    assert!(lres.inf_log.contains("Poincare-Lyapunov"));

    // StudyType::FiniteOnly skips infinity classification
    let fin_only = study_vector_field_rbig(
        &lp,
        &lq,
        None,
        &StudyType::FiniteOnly,
        &StudyConfig::default(),
    )
    .unwrap();
    assert!(fin_only.infinite.is_none());
    assert!(!fin_only.finite_singularities.is_empty());

    // StudyType::OnePoint studies exactly (0, 0)
    let one = study_vector_field_rbig(
        &lp,
        &lq,
        None,
        &StudyType::OnePoint {
            x0: 0.0,
            y0: 0.0,
            x_min: -1.0,
            x_max: 1.0,
            y_min: -1.0,
            y_max: 1.0,
        },
        &StudyConfig::default(),
    )
    .unwrap();
    assert_eq!(one.finite_singularities.len(), 1);
    assert!(one.infinite.is_none());

    // Semi-elementary at infinity with x0 = 2 != 1 (exercises fixed infinity.mpl:487 `x + x0`!)
    // On U1, Q_d(1, z1) - z1*P_d(1, z1) = -(z1 - 2)^2 with P_d(1, z1) = 1
    // Take P = x^2, Q = x^2*(y/x - 2)^2 = y^2 - 4*x*y + 4*x^2 => wait Q_2(1,z1) - z1*P_2(1,z1) = (z1-2)^2 - z1
    // Easier: P = x^2, Q = x^2*2 + (y - 2*x)^2 - 2*x^2 = y^2 - 4*x*y + 4*x^2 + ...
    // Actually take P = x^2, Q = y^2 - 3*x*y + 4*x^2 => h(z1) = z1^2 - 3*z1 + 4 - z1 = (z1 - 2)^2!
    let sep = parse_poly2_exact("x^2").unwrap();
    let seq = parse_poly2_exact("y^2 - 3*x*y + 4*x^2").unwrap();
    let seres = study_vector_field_rbig(
        &sep,
        &seq,
        None,
        &StudyType::InfiniteOnly,
        &StudyConfig::default(),
    )
    .unwrap();
    let se_inf = seres.infinite.unwrap();
    assert_eq!(se_inf.u1_v1_sings.len(), 2);
    match &se_inf.u1_v1_sings[0] {
        Singularity::SemiElementary {
            x0,
            matrix,
            center_sep,
            hyperbolic_sep,
            stype1,
            stype2: 0,
            ..
        } => {
            assert!((*x0 - 2.0).abs() < 1e-10);
            // h(z1) = (z1 - 2)^2 -> leading term at x+2 is +1*x^2 (even, positive);
            // L2 = -P_2(1, 2) = -1 < 0 (stable) => stype1 = 2 (saddle-node)
            assert_eq!(*stype1, 2);
            // Equator (center) in col 1, transverse (hyperbolic) in col 2
            assert!((matrix[0] - 1.0).abs() < 1e-12 && matrix[2].abs() < 1e-12);
            assert!(center_sep.is_zero());
            let _ = hyperbolic_sep;
        }
        other => panic!("expected SemiElementary at x0=2, stype1=2, got {other:?}"),
    }
    // Antipodal V1 singularity must be at x0 = -2.0 (true V1 chart, NOT legacy VV1 +2.0)
    match &se_inf.u1_v1_sings[1] {
        Singularity::SemiElementary { x0, chart, .. } => {
            assert_eq!(*chart, ChartKind::V1);
            assert!((*x0 + 2.0).abs() < 1e-10);
        }
        other => panic!("expected V1 SemiElementary at x0=-2, got {other:?}"),
    }
}

#[test]
fn v1_antipodal_coordinates_and_sing_inf_coverage() {
    let cfg = StudyConfig::default();

    // 1. Lotka-Volterra: U1 has stable node at x0 = -1.0; true antipodal V1 must be at x0 = +1.0 (unstable)
    let plv = parse_poly2_exact("x - x*y").unwrap();
    let qlv = parse_poly2_exact("x*y - y").unwrap();
    let lv_inf = p4_analysis::analyze_infinite_rbig(&plv, &qlv, &cfg).unwrap();
    let pc = lv_inf.poincare.as_ref().unwrap();
    let u1_node = lv_inf
        .u1_v1_sings
        .iter()
        .find(|s| s.chart() == ChartKind::U1)
        .unwrap();
    let v1_node = lv_inf
        .u1_v1_sings
        .iter()
        .find(|s| s.chart() == ChartKind::V1)
        .unwrap();
    assert!((u1_node.position().0 + 1.0).abs() < 1e-10);
    assert!((v1_node.position().0 - 1.0).abs() < 1e-10);
    assert!(pc.v1.p.eval(&1.0, &0.0).abs() < 1e-10);

    // 2. Saddle at infinity: P = x^2, Q = 2*x*y - x^2 + x + 1
    // U1 at x0 = +1, V1 at x0 = -1 with true V1 separatrix z1 = -1 - 0.5*z2 + (1/3)*z2^2
    let sp = parse_poly2_exact("x^2").unwrap();
    let sq = parse_poly2_exact("2*x*y - x^2 + x + 1").unwrap();
    let s_inf = p4_analysis::analyze_infinite_rbig(&sp, &sq, &cfg).unwrap();
    let v1_sad = s_inf
        .u1_v1_sings
        .iter()
        .find(|s| s.chart() == ChartKind::V1)
        .unwrap();
    match v1_sad {
        Singularity::Saddle {
            x0,
            matrix,
            branches,
            ..
        } => {
            assert!((*x0 + 1.0).abs() < 1e-10);
            let z2 = 0.01_f64;
            let s = branches[0].series.eval(&z2);
            let z1 = x0 + matrix[0] * z2 + matrix[1] * s;
            let expected = -1.0 - 0.5 * z2 + (1.0 / 3.0) * z2 * z2;
            assert!(
                (z1 - expected).abs() < 1e-5,
                "V1 saddle separatrix mismatch: z1={z1}, expected={expected}"
            );
        }
        other => panic!("expected V1 saddle, got {other:?}"),
    }

    // 3. sing_inf emits V1 singularities in BOTH rbig and mpf (including when u1_p0 == 0)
    let gp = parse_poly2_exact("x*(x^2 - y^2) + 1").unwrap();
    let gq = parse_poly2_exact("y*(x^2 - y^2)").unwrap();
    let g_rbig = p4_analysis::analyze_infinite_rbig(&gp, &gq, &cfg).unwrap();
    assert!(g_rbig.sing_inf);
    assert!(g_rbig
        .u1_v1_sings
        .iter()
        .any(|s| s.chart() == ChartKind::U1));
    assert!(g_rbig
        .u1_v1_sings
        .iter()
        .any(|s| s.chart() == ChartKind::V1));

    let work = cfg.working_digits();
    let gpm = gp.to_mpf(work);
    let gqm = gq.to_mpf(work);
    let g_mpf = p4_analysis::analyze_infinite_mpf(&gpm, &gqm, &cfg).unwrap();
    assert!(g_mpf.sing_inf);
    assert!(g_mpf.u1_v1_sings.iter().any(|s| s.chart() == ChartKind::U1));
    assert!(g_mpf.u1_v1_sings.iter().any(|s| s.chart() == ChartKind::V1));
}

#[test]
fn pl_sing_inf_detects_and_classifies_equator_singularities() {
    let cfg = StudyConfig {
        p_weight: 1,
        q_weight: 2,
        ..StudyConfig::default()
    };
    let p = parse_poly2_exact("x^3 + x*y + x^2").unwrap();
    let q = parse_poly2_exact("2*x^2*y + 2*y^2 + 3*x*y + x^3").unwrap();

    let inf_r = p4_analysis::analyze_infinite_rbig(&p, &q, &cfg).unwrap();
    assert!(inf_r.sing_inf);
    assert!(inf_r.log.contains("Infinity is a line of singularities."));
    assert!(inf_r
        .u1_v1_sings
        .iter()
        .any(|s| s.chart() == ChartKind::U1 && (s.position().0 + 1.0).abs() < 1e-10));
    assert!(inf_r
        .u1_v1_sings
        .iter()
        .any(|s| s.chart() == ChartKind::V1 && (s.position().0 + 1.0).abs() < 1e-10));

    let work = cfg.working_digits();
    let inf_m = p4_analysis::analyze_infinite_mpf(&p.to_mpf(work), &q.to_mpf(work), &cfg).unwrap();
    assert!(inf_m.sing_inf);
    assert!(inf_m.log.contains("Infinity is a line of singularities."));
    assert!(inf_m
        .u1_v1_sings
        .iter()
        .any(|s| s.chart() == ChartKind::U1 && (s.position().0 + 1.0).abs() < 1e-10));
    assert!(inf_m
        .u1_v1_sings
        .iter()
        .any(|s| s.chart() == ChartKind::V1 && (s.position().0 + 1.0).abs() < 1e-10));
}

#[test]
fn study_mpf_populates_charts_in_partial_modes_and_matches_hamiltonian_tolerance() {
    let cfg = StudyConfig::default();
    let work = cfg.working_digits();
    // Nearly-Hamiltonian system: div = 1e-15 <= tol (1e-12)
    let p = parse_poly2_exact("y + (1/1000000000000000)*x")
        .unwrap()
        .to_mpf(work);
    let q = parse_poly2_exact("-x").unwrap().to_mpf(work);

    let fin = p4_analysis::study_vector_field_mpf(&p, &q, &StudyType::FiniteOnly, &cfg).unwrap();
    assert!(fin.poincare_charts.is_some());
    assert!(fin.pl_charts.is_none());
    assert!(fin.gcf.is_hamiltonian);
    assert!(fin.hamiltonian_expr.is_some());

    let one_pt = StudyType::OnePoint {
        x0: 0.0,
        y0: 0.0,
        x_min: -1.0,
        x_max: 1.0,
        y_min: -1.0,
        y_max: 1.0,
    };
    let pl_cfg = StudyConfig {
        p_weight: 1,
        q_weight: 2,
        ..cfg
    };
    let op = p4_analysis::study_vector_field_mpf(&p, &q, &one_pt, &pl_cfg).unwrap();
    assert!(op.pl_charts.is_some());
    assert!(op.poincare_charts.is_none());
    assert!(op.gcf.is_hamiltonian);
    assert!(op.hamiltonian_expr.is_some());
}

#[test]
fn poincare_hopf_index_sum_holds_on_canonical_systems() {
    let cfg = StudyConfig::default();

    let cases = [
        ("linear saddle", "x", "-y", -1, 4),
        ("harmonic center", "-y", "x", 1, 0),
        ("lotka-volterra", "x*(1 - y)", "y*(x - 1)", 0, 2),
        ("saddle-node", "x^2", "y", 0, 2),
        ("cusp", "y", "x^2", 0, 2),
    ];

    for (name, p_expr, q_expr, exp_fin, exp_inf) in cases {
        let p = parse_poly2_exact(p_expr).unwrap();
        let q = parse_poly2_exact(q_expr).unwrap();
        let res = study_vector_field_rbig(&p, &q, None, &StudyType::All, &cfg).unwrap();
        assert!(res.poincare_hopf.applicable, "{name}: should be applicable");
        assert_eq!(res.poincare_hopf.finite_sum, exp_fin, "{name}: finite_sum");
        assert_eq!(
            res.poincare_hopf.infinite_sum, exp_inf,
            "{name}: infinite_sum"
        );
        assert_eq!(res.poincare_hopf.sphere_sum, 2, "{name}: sphere_sum");
        assert!(res.poincare_hopf.valid, "{name}: should be valid");
        assert!(
            res.inf_log.contains("Poincaré–Hopf check:"),
            "{name}: log missing summary"
        );
    }

    // Van der Pol (mu = 0.2) and Bautin weak focus (order 3)
    for (name, p_expr, q_expr) in [
        ("van der pol", "y", "(1/5)*(1 - x^2)*y - x"),
        (
            "bautin order 3",
            "-y - 2*x^2 + 2*x*y + y^2",
            "x + x^2 - x*y - y^2",
        ),
    ] {
        let p = parse_poly2_exact(p_expr).unwrap();
        let q = parse_poly2_exact(q_expr).unwrap();
        let res = study_vector_field_rbig(&p, &q, None, &StudyType::All, &cfg).unwrap();
        assert!(res.poincare_hopf.applicable, "{name}: should be applicable");
        assert_eq!(res.poincare_hopf.sphere_sum, 2, "{name}: sphere_sum");
        assert!(res.poincare_hopf.valid, "{name}: should be valid");
    }

    // Non-applicable: line of singularities at infinity
    let p_hom = parse_poly2_exact("x^2").unwrap();
    let q_hom = parse_poly2_exact("x*y").unwrap();
    let res_hom = study_vector_field_rbig(&p_hom, &q_hom, None, &StudyType::All, &cfg).unwrap();
    assert!(!res_hom.poincare_hopf.applicable);
    assert!(res_hom.poincare_hopf.note.contains("line of singularities"));

    // Non-applicable: Poincaré–Lyapunov (1, 2)
    let pl_cfg = StudyConfig {
        p_weight: 1,
        q_weight: 2,
        ..cfg.clone()
    };
    let p_h = parse_poly2_exact("-y").unwrap();
    let q_h = parse_poly2_exact("x").unwrap();
    let res_pl = study_vector_field_rbig(&p_h, &q_h, None, &StudyType::All, &pl_cfg).unwrap();
    assert!(!res_pl.poincare_hopf.applicable);
    assert!(res_pl.poincare_hopf.note.contains("Poincaré–Lyapunov"));

    // Non-applicable: finite-only study mode
    let res_fin = study_vector_field_rbig(&p_h, &q_h, None, &StudyType::FiniteOnly, &cfg).unwrap();
    assert!(!res_fin.poincare_hopf.applicable);
}

#[test]
fn hamiltonian_and_bendixson_dulac_diagnostics() {
    use p4_analysis::{analyze_bendixson_dulac_rbig, DivergenceSign};

    // 1. Harmonic oscillator: Hamiltonian, div = 0
    let p_h = parse_poly2_exact("-y").unwrap();
    let q_h = parse_poly2_exact("x").unwrap();
    let cfg = StudyConfig::default();
    let res_h = study_vector_field_rbig(&p_h, &q_h, None, &StudyType::All, &cfg).unwrap();
    assert!(res_h.hamiltonian_expr.is_some());
    assert_eq!(res_h.bendixson_dulac.sign, DivergenceSign::Zero);
    assert!(!res_h.bendixson_dulac.no_limit_cycles);

    // 2. Damped oscillator: div = -1 < 0 -> no limit cycles
    let p_d = parse_poly2_exact("y").unwrap();
    let q_d = parse_poly2_exact("-x - y").unwrap();
    let bd_d = analyze_bendixson_dulac_rbig(&p_d, &q_d);
    assert_eq!(bd_d.sign, DivergenceSign::Negative);
    assert!(bd_d.no_limit_cycles);

    // 3. Nonlinear damping: P = y, Q = -x - y - x^2*y -> div = -1 - x^2 < 0
    let q_nd = parse_poly2_exact("-x - y - x^2*y").unwrap();
    let bd_nd = analyze_bendixson_dulac_rbig(&p_d, &q_nd);
    assert_eq!(bd_nd.sign, DivergenceSign::Negative);
    assert!(bd_nd.no_limit_cycles);

    // 4. Univariate non-negative with double root: P = x^3/3 - 2*x^2/2 + x, Q = 0 -> div = (x-1)^2 >= 0
    let p_sq = parse_poly2_exact("(1/3)*x^3 - x^2 + x").unwrap();
    let q_sq = parse_poly2_exact("0").unwrap();
    let bd_sq = analyze_bendixson_dulac_rbig(&p_sq, &q_sq);
    assert_eq!(bd_sq.sign, DivergenceSign::NonNegative);
    assert!(bd_sq.no_limit_cycles);

    // 5. Quadratic positive definite divergence: div = x^2 + x*y + y^2 + 1 > 0
    let p_q = parse_poly2_exact("(1/3)*x^3 + (1/2)*x^2*y + x*y^2 + x").unwrap();
    let q_q = parse_poly2_exact("0").unwrap();
    let bd_q = analyze_bendixson_dulac_rbig(&p_q, &q_q);
    assert_eq!(bd_q.sign, DivergenceSign::Positive);
    assert!(bd_q.no_limit_cycles);

    // 6. Van der Pol: div = mu*(1 - x^2) -> Indefinite
    let p_v = parse_poly2_exact("y").unwrap();
    let q_v = parse_poly2_exact("(1/5)*(1 - x^2)*y - x").unwrap();
    let bd_v = analyze_bendixson_dulac_rbig(&p_v, &q_v);
    assert_eq!(bd_v.sign, DivergenceSign::Indefinite);
    assert!(!bd_v.no_limit_cycles);

    // 7. Linear saddle: Hamiltonian (div = 0)
    let p_s = parse_poly2_exact("x").unwrap();
    let q_s = parse_poly2_exact("-y").unwrap();
    let res_s = study_vector_field_rbig(&p_s, &q_s, None, &StudyType::All, &cfg).unwrap();
    assert_eq!(res_s.hamiltonian_expr.as_deref(), Some("x*y"));
    assert!(res_s.fin_log.contains("H(x, y) = x*y"));
    assert!(res_s.fin_log.contains("Bendixson–Dulac:"));
}

#[test]
fn extended_logs_and_infinite_nonelem_full_sectors() {
    let cfg = StudyConfig::default();
    // Linear saddle produces finite saddle + infinite nodes with extended logs.
    let p_s = parse_poly2_exact("x").unwrap();
    let q_s = parse_poly2_exact("-y").unwrap();
    let res_s = study_vector_field_rbig(&p_s, &q_s, None, &StudyType::All, &cfg).unwrap();
    assert!(res_s.fin_log_extended.contains("Eigenvalues:"));
    assert!(res_s.fin_log_extended.contains("Eigenvectors:"));
    assert!(res_s.fin_log_extended.contains("Separatrix"));
    assert!(res_s.inf_log_extended.contains("Eigenvalues:"));
    assert!(res_s.inf_log_extended.contains("Poincaré–Hopf check:"));

    // System with degenerate infinite point on U1/V1 (ex02.inp equations).
    let p_ex = parse_poly2_exact("x^3 + 2*x^2*y - x*y^2 + y^4").unwrap();
    let q_ex = parse_poly2_exact("x^2*y + 2*x*y^2 - y^3").unwrap();
    let res_ex = study_vector_field_rbig(&p_ex, &q_ex, None, &StudyType::All, &cfg).unwrap();
    let inf = res_ex.infinite.expect("expected infinite analysis");
    let non_elem_inf: Vec<_> = inf
        .u1_v1_sings
        .iter()
        .chain(&inf.u2_v2_sings)
        .filter(|s| matches!(s, Singularity::NonElementary { .. }))
        .collect();
    assert!(
        !non_elem_inf.is_empty(),
        "expected non-elementary infinite singularities"
    );
    for s in non_elem_inf {
        if let Singularity::NonElementary {
            sectors,
            pb_index,
            trajectories,
            details,
            ..
        } = s
        {
            let full = details
                .full_blowup_trajectories
                .as_deref()
                .expect("expected full_blowup_trajectories on infinite point");
            assert_eq!(
                sectors.len(),
                full.len(),
                "full-neighborhood sectors must match full blow-up trajectories"
            );
            assert!(
                full.len() >= trajectories.len(),
                "plotted trajectories are filtered to z2 > 0"
            );
            let (_, recomputed_idx) = p4_analysis::classify_sectors_and_index(full);
            assert_eq!(
                *pb_index, recomputed_idx,
                "stored pb_index must match full-neighborhood sectors"
            );
        }
    }
    assert!(res_ex.inf_log_extended.contains("Sector representation"));
}
