use p4_analysis::classify::{
    analyze_finite_singularities_rbig, classify_finite_singularity_rbig,
    compute_center_manifold_jet, eigenvector_2x2, jacobian_at, normalize_1000, transform_vf,
    translate_vf,
};
use p4_analysis::{CenterReason, ChartKind, Singularity, Stability, StudyConfig, WeakFocusKind};
use p4_poly::parser::parse_poly2_exact;
use p4_poly::{RBig, Vf2};
use p4_roots::RealPoint;

#[test]
fn linear_saddle_node_strong_focus_and_center() {
    let cfg = StudyConfig {
        test_sep: true,
        ..StudyConfig::default()
    };

    // Saddle: x' = x, y' = -y
    let p = parse_poly2_exact("x").unwrap();
    let q = parse_poly2_exact("-y").unwrap();
    let sings = analyze_finite_singularities_rbig(&p, &q, &cfg, ChartKind::R2).unwrap();
    assert_eq!(sings.len(), 1);
    match &sings[0] {
        Singularity::Saddle {
            x0, y0, branches, ..
        } => {
            assert_eq!((*x0, *y0), (0.0, 0.0));
            assert_eq!(branches.len(), 2);
            assert!(branches.iter().any(|b| b.stype == -1));
            assert!(branches.iter().any(|b| b.stype == 1));
            assert!(branches.iter().all(|b| b.validated == Some(true)));
        }
        other => panic!("expected saddle, got {other:?}"),
    }

    // Nonlinear saddle with manifold jet & validation: x' = x, y' = -y + x^2
    let p_nl = parse_poly2_exact("x").unwrap();
    let q_nl = parse_poly2_exact("-y + x^2").unwrap();
    let s_nl = analyze_finite_singularities_rbig(&p_nl, &q_nl, &cfg, ChartKind::R2).unwrap();
    assert_eq!(s_nl.len(), 1);
    match &s_nl[0] {
        Singularity::Saddle { branches, .. } => {
            assert!(branches.iter().all(|b| b.validated == Some(true)));
        }
        other => panic!("expected nonlinear saddle, got {other:?}"),
    }

    // Stable node: x' = -x, y' = -2y
    let pn = parse_poly2_exact("-x").unwrap();
    let qn = parse_poly2_exact("-2*y").unwrap();
    let sn = analyze_finite_singularities_rbig(&pn, &qn, &cfg, ChartKind::R2).unwrap();
    assert!(matches!(
        sn[0],
        Singularity::Node {
            stability: Stability::Stable,
            ..
        }
    ));

    // Unstable strong focus: x' = x - y, y' = x + y
    let pf = parse_poly2_exact("x - y").unwrap();
    let qf = parse_poly2_exact("x + y").unwrap();
    let sf = analyze_finite_singularities_rbig(&pf, &qf, &cfg, ChartKind::R2).unwrap();
    assert!(matches!(
        sf[0],
        Singularity::StrongFocus {
            stability: Stability::Unstable,
            ..
        }
    ));

    // Linear Hamiltonian center: x' = -y, y' = x
    let pc = parse_poly2_exact("-y").unwrap();
    let qc = parse_poly2_exact("x").unwrap();
    let sc = analyze_finite_singularities_rbig(&pc, &qc, &cfg, ChartKind::R2).unwrap();
    assert!(matches!(
        sc[0],
        Singularity::WeakFocus {
            kind: WeakFocusKind::Center,
            center_reason: Some(CenterReason::Hamiltonian),
            ..
        }
    ));
}

#[test]
fn lotka_volterra_and_bautin_weak_foci() {
    let cfg = StudyConfig::default();

    // Lotka-Volterra: x' = x*(1 - y), y' = y*(x - 1) -> saddle at (0,0), center at (1,1)
    let p_lv = parse_poly2_exact("x - x*y").unwrap();
    let q_lv = parse_poly2_exact("x*y - y").unwrap();
    let sings = analyze_finite_singularities_rbig(&p_lv, &q_lv, &cfg, ChartKind::R2).unwrap();
    assert_eq!(sings.len(), 2);
    assert!(matches!(sings[0], Singularity::Saddle { .. }));
    assert!(matches!(
        sings[1],
        Singularity::WeakFocus {
            kind: WeakFocusKind::Center,
            center_reason: Some(CenterReason::QuadraticBautin),
            ..
        }
    ));

    // Bautin quadratic order 1, 2, 3 at origin
    let origin = RealPoint::Exact {
        x: RBig::ZERO,
        y: RBig::ZERO,
    };
    let bautin = |l2: i64, l3: i64, l4: i64, l5: i64, l6: i64| {
        let p = parse_poly2_exact(&format!(
            "-y - ({l3})*x^2 + ({})*x*y + ({l6})*y^2",
            2 * l2 + l5
        ))
        .unwrap();
        let q = parse_poly2_exact(&format!(
            "x + ({l2})*x^2 + ({})*x*y - ({l2})*y^2",
            2 * l3 + l4
        ))
        .unwrap();
        classify_finite_singularity_rbig(&p, &q, &origin, &cfg, ChartKind::R2).unwrap()
    };

    match bautin(0, 2, 0, 1, 1) {
        Singularity::WeakFocus {
            weakness_order: Some(1),
            ..
        } => {}
        other => panic!("expected order 1 weak focus, got {other:?}"),
    }
    match bautin(1, 2, 1, 0, 1) {
        Singularity::WeakFocus {
            weakness_order: Some(2),
            ..
        } => {}
        other => panic!("expected order 2 weak focus, got {other:?}"),
    }
    match bautin(1, 2, -5, 0, 1) {
        Singularity::WeakFocus {
            weakness_order: Some(3),
            ..
        } => {}
        other => panic!("expected order 3 weak focus, got {other:?}"),
    }

    // Darboux Q4 center: (l2, l3, l4, l5, l6) = (1, 3, -10, 0, 1)
    assert!(matches!(
        bautin(1, 3, -10, 0, 1),
        Singularity::WeakFocus {
            kind: WeakFocusKind::Center,
            center_reason: Some(CenterReason::QuadraticBautin),
            ..
        }
    ));
}

#[test]
fn cubic_weak_focus_and_semi_elementary_saddle_node() {
    let cfg = StudyConfig::default();
    let origin = RealPoint::Exact {
        x: RBig::ZERO,
        y: RBig::ZERO,
    };

    // Cubic order 1 weak focus: x' = -y + x^3, y' = x
    // Since d/dt((x^2 + y^2)/2) = x^4 >= 0, the origin is genuinely unstable.
    // Under P4's time reversal (t~ = -s*t), V_code(3) = -3/4 < 0 => Unstable.
    let pc = parse_poly2_exact("-y + x^3").unwrap();
    let qc = parse_poly2_exact("x").unwrap();
    match classify_finite_singularity_rbig(&pc, &qc, &origin, &cfg, ChartKind::R2).unwrap() {
        Singularity::WeakFocus {
            kind: WeakFocusKind::Unstable,
            weakness_order: Some(1),
            ..
        } => {}
        other => panic!("expected unstable order-1 cubic weak focus, got {other:?}"),
    }

    // Semi-elementary saddle-node: x' = x^2, y' = y -> stype1 == 1
    let ps = parse_poly2_exact("x^2").unwrap();
    let qs = parse_poly2_exact("y").unwrap();
    match classify_finite_singularity_rbig(&ps, &qs, &origin, &cfg, ChartKind::R2).unwrap() {
        Singularity::SemiElementary {
            stype1: 1,
            stype2: 1,
            ..
        } => {}
        other => panic!("expected saddle-node stype1=1, got {other:?}"),
    }
}

#[test]
fn exact_rbig_dispatch_handles_cancellation_and_small_scale() {
    let cfg = StudyConfig::default();
    let origin = RealPoint::Exact {
        x: RBig::ZERO,
        y: RBig::ZERO,
    };

    // Exact nilpotent Jacobian with large non-dyadic entries where f64 cancels:
    // J = 10^9 * [[1/3, 1/7], [-7/9, -1/3]] => det = 0, trace = 0.
    let pn = parse_poly2_exact("1000000000*(1/3*x + 1/7*y) + y^2").unwrap();
    let qn = parse_poly2_exact("1000000000*(-7/9*x - 1/3*y) + x^2").unwrap();
    assert!(
        matches!(
            classify_finite_singularity_rbig(&pn, &qn, &origin, &cfg, ChartKind::R2).unwrap(),
            Singularity::NonElementary { .. }
        ),
        "expected exact nilpotent singularity despite f64 cancellation"
    );

    // Exact semi-elementary with large non-dyadic entries:
    // J = 10^9 * [[1/3, 1/7], [1/3, 1/7]] => det = 0, trace = 10^9 * 10/21 != 0.
    let pse = parse_poly2_exact("1000000000*(1/3*x + 1/7*y) + y^2").unwrap();
    let qse = parse_poly2_exact("1000000000*(1/3*x + 1/7*y) + x^2").unwrap();
    assert!(
        matches!(
            classify_finite_singularity_rbig(&pse, &qse, &origin, &cfg, ChartKind::R2).unwrap(),
            Singularity::SemiElementary { .. }
        ),
        "expected exact semi-elementary singularity despite f64 cancellation"
    );

    // Small-scale exact saddle: x' = 1e-5*x, y' = -1e-5*y (det = -1e-10 < 0).
    let ps = parse_poly2_exact("1/100000*x").unwrap();
    let qs = parse_poly2_exact("-1/100000*y").unwrap();
    assert!(
        matches!(
            classify_finite_singularity_rbig(&ps, &qs, &origin, &cfg, ChartKind::R2).unwrap(),
            Singularity::Saddle { .. }
        ),
        "expected small-scale exact saddle"
    );

    // Small-scale exact semi-elementary: x' = x^2, y' = 1e-9*y (det = 0, trace = 1e-9 != 0).
    let psm = parse_poly2_exact("x^2").unwrap();
    let qsm = parse_poly2_exact("1/1000000000*y").unwrap();
    assert!(
        matches!(
            classify_finite_singularity_rbig(&psm, &qsm, &origin, &cfg, ChartKind::R2).unwrap(),
            Singularity::SemiElementary { .. }
        ),
        "expected small-scale exact semi-elementary singularity"
    );
}

#[test]
fn center_manifold_ignores_deg_lt_2_dust() {
    let cfg = StudyConfig::default();
    let vf = Vf2 {
        p: parse_poly2_exact("1/1000000 + 1/1000000*x - x^3")
            .unwrap()
            .to_f64(),
        q: parse_poly2_exact("-y").unwrap().to_f64(),
    };
    let (_sep, stype1) = compute_center_manifold_jet(&vf, &cfg, true);
    // True leading term is -x^3 (odd m=3, am=-1 < 0) with stable hyperbolic direction => stype1 = 8.
    assert_eq!(stype1, 8);
}

#[test]
fn manifold_jet_escalates_degree_before_shrinking_epsilon() {
    let origin = RealPoint::Exact {
        x: RBig::ZERO,
        y: RBig::ZERO,
    };
    let p = parse_poly2_exact("x + x*y").unwrap();
    let q = parse_poly2_exact("-y + x^2").unwrap();

    // With max_level > taylor_level, degree must escalate at config.epsilon instead of stopping at 2.
    let cfg_escalate = StudyConfig {
        taylor_level: 2,
        max_level: 12,
        epsilon: 0.2,
        test_sep: true,
        ..StudyConfig::default()
    };
    match classify_finite_singularity_rbig(&p, &q, &origin, &cfg_escalate, ChartKind::R2).unwrap() {
        Singularity::Saddle {
            branches, epsilon, ..
        } => {
            let max_deg = branches
                .iter()
                .map(|b| b.series.degree().unwrap_or(0))
                .max()
                .unwrap_or(0);
            assert!(
                max_deg > 2,
                "expected manifold jet degree escalation > 2, got {max_deg}"
            );
            assert!(
                (epsilon - 0.2).abs() < 1e-12,
                "expected un-shrunk epsilon 0.2 after degree escalation, got {epsilon}"
            );
            assert!(branches.iter().all(|b| b.validated == Some(true)));
        }
        other => panic!("expected saddle, got {other:?}"),
    }

    // With max_level == 2, shrinking is forced and the shrunk epsilon must be propagated.
    let cfg_shrink = StudyConfig {
        taylor_level: 2,
        max_level: 2,
        epsilon: 0.2,
        test_sep: true,
        ..StudyConfig::default()
    };
    match classify_finite_singularity_rbig(&p, &q, &origin, &cfg_shrink, ChartKind::R2).unwrap() {
        Singularity::Saddle {
            branches, epsilon, ..
        } => {
            assert!(
                epsilon < 0.2,
                "expected shrunk epsilon < 0.2 when max_level=2 forces fallback, got {epsilon}"
            );
            assert!(branches.iter().all(|b| b.validated == Some(true)));
        }
        other => panic!("expected saddle, got {other:?}"),
    }
}

#[test]
fn center_manifold_preserves_low_degree_leading_term_under_high_order_growth() {
    // AA16.inp at (15/416, -5/416): l2 = -1/13 is small while quadratic terms are large,
    // so high-order center-manifold coefficients grow past 1e15.
    let p = parse_poly2_exact("x^2 + 6*x*y + 9*y^2").unwrap().to_f64();
    let q = parse_poly2_exact("y + 11/5*x^2 - 62/5*x*y + 131/5*y^2 + 1/1000*(x^2 + 6*x*y + 9*y^2)")
        .unwrap()
        .to_f64();
    let x0 = 15.0 / 416.0;
    let y0 = -5.0 / 416.0;
    let [a, b, c, d] = jacobian_at(&p, &q, &x0, &y0);
    let rho = a + d;
    let v1 = eigenvector_2x2(a, b, c, d, 1e-8);
    let v2 = eigenvector_2x2(a - rho, b, c, d - rho, 1e-8);
    let ff = translate_vf(&p, &q, &x0, &y0);
    let g = normalize_1000(&transform_vf(&ff, v1[0], v2[0], v1[1], v2[1]).unwrap());

    for taylor_level in [6, 10] {
        let cfg = StudyConfig {
            taylor_level,
            max_level: 20,
            ..StudyConfig::default()
        };
        let (_sep, stype1) = compute_center_manifold_jet(&g, &cfg, true);
        assert_eq!(
            stype1, 2,
            "expected saddle-node (stype1=2) at taylor_level={taylor_level}, got {stype1}"
        );
    }
}

#[test]
fn center_manifold_prunes_cancellation_dust_and_escalates_degree() {
    let cfg = StudyConfig {
        taylor_level: 2,
        max_level: 10,
        ..StudyConfig::default()
    };

    // Degree 2 vanishes (up to tiny dust); substitution y = x^2 yields dx = -x^3 => stype1 = 8.
    let vf_cubic = Vf2 {
        p: parse_poly2_exact("-x*y + 1/10000000000000000*x^2")
            .unwrap()
            .to_f64(),
        q: parse_poly2_exact("-y + x^2").unwrap().to_f64(),
    };
    let (_sep, stype_cubic) = compute_center_manifold_jet(&vf_cubic, &cfg, true);
    assert_eq!(stype_cubic, 8);

    // Degrees 2 and 3 vanish (up to tiny dust); substitution y = x^2 yields dx = x^4 => stype1 = 2.
    let vf_quartic = Vf2 {
        p: parse_poly2_exact("x^2*y + 1/10000000000000000*x^2")
            .unwrap()
            .to_f64(),
        q: parse_poly2_exact("-y + x^2").unwrap().to_f64(),
    };
    let (_sep, stype_quartic) = compute_center_manifold_jet(&vf_quartic, &cfg, true);
    assert_eq!(stype_quartic, 2);
}

#[test]
fn eigenvector_2x2_selects_better_conditioned_row() {
    let v = eigenvector_2x2(1e-7, 1e-7, 1.0, 1.0, 1e-8);
    let expected = [
        std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ];
    assert!(
        (v[0] - expected[0]).abs() < 1e-12 && (v[1] - expected[1]).abs() < 1e-12,
        "expected {expected:?}, got {v:?}"
    );

    let v_tiny_b = eigenvector_2x2(1.0, 1e-310, 0.0, 0.0, 1e-8);
    assert!(v_tiny_b[0].is_finite() && v_tiny_b[1].is_finite());
    assert!((v_tiny_b[0].hypot(v_tiny_b[1]) - 1.0).abs() < 1e-12);

    assert_eq!(eigenvector_2x2(2.0, 0.0, 0.0, 0.0, 1e-8), [0.0, 1.0]);
}

#[test]
fn extended_logs_for_elementary_and_semi_elementary_points() {
    let cfg = StudyConfig {
        weakness_level: 5,
        ..StudyConfig::default()
    };
    let origin = RealPoint::Exact {
        x: RBig::ZERO,
        y: RBig::ZERO,
    };

    // Saddle
    let ps = parse_poly2_exact("x + x*y").unwrap();
    let qs = parse_poly2_exact("-y + x^2").unwrap();
    let saddle = classify_finite_singularity_rbig(&ps, &qs, &origin, &cfg, ChartKind::R2).unwrap();
    let saddle_ext = saddle.format_log_extended();
    for needle in [
        "Jacobian =",
        "Delta =",
        "Eigenvalues:",
        "Eigenvectors:",
        "Diagonalized VF:",
        "1000-normalized VF:",
        "Separatrix (unstable):",
        "Separatrix (stable):",
    ] {
        assert!(
            saddle_ext.contains(needle),
            "saddle extended log missing '{needle}':\n{saddle_ext}"
        );
    }

    // Node
    let pn = parse_poly2_exact("-x").unwrap();
    let qn = parse_poly2_exact("-2*y").unwrap();
    let node = classify_finite_singularity_rbig(&pn, &qn, &origin, &cfg, ChartKind::R2).unwrap();
    let node_ext = node.format_log_extended();
    assert!(node_ext.contains("Eigenvalues: {-2, -1}"));
    assert!(node_ext.contains("Eigenvectors:"));

    // Strong focus
    let pf = parse_poly2_exact("x - y").unwrap();
    let qf = parse_poly2_exact("x + y").unwrap();
    let focus = classify_finite_singularity_rbig(&pf, &qf, &origin, &cfg, ChartKind::R2).unwrap();
    let focus_ext = focus.format_log_extended();
    assert!(focus_ext.contains("Eigenvalues: 1 ± 1*i"));

    // Weak focus with high-precision Lyapunov constant string (Bautin order 3).
    let pw = parse_poly2_exact("-y - 2*x^2 + 2*x*y + y^2").unwrap();
    let qw = parse_poly2_exact("x + x^2 - x*y - y^2").unwrap();
    let weak = classify_finite_singularity_rbig(&pw, &qw, &origin, &cfg, ChartKind::R2).unwrap();
    assert!(
        !weak.details().lyapunov_constants_exact.is_empty(),
        "expected exact Lyapunov constant strings"
    );
    let weak_ext = weak.format_log_extended();
    assert!(weak_ext.contains("Eigenvalues: ± 1*i"));
    assert!(weak_ext.contains("Canonical normal form:"));
    assert!(weak_ext.contains("V(3) ="));

    // Semi-elementary saddle-node
    let pse = parse_poly2_exact("x^2").unwrap();
    let qse = parse_poly2_exact("-y + x^2").unwrap();
    let se = classify_finite_singularity_rbig(&pse, &qse, &origin, &cfg, ChartKind::R2).unwrap();
    let se_ext = se.format_log_extended();
    assert!(se_ext.contains("Center manifold reduced flow: u' ="));
    assert!(se_ext.contains("center separatrix: [t,"));
    assert!(se_ext.contains("stable separatrix: ["));
}
