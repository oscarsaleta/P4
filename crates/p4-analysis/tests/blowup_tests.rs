use p4_analysis::blowup::{
    blow_up_singularity, classify_sectors_and_index, gamma_1, newton_polygon, quasi_degree,
};
use p4_analysis::classify::classify_finite_singularity_rbig;
use p4_analysis::{
    AnalysisError, BlowupTrajectory, ChartKind, SectorKind, Singularity, StudyConfig,
};
use p4_poly::parser::parse_poly2_exact;
use p4_poly::{Poly1, RBig, Vf2};
use p4_roots::RealPoint;

fn vf_f64(p: &str, q: &str) -> Vf2<f64> {
    Vf2 {
        p: parse_poly2_exact(p).unwrap().to_f64(),
        q: parse_poly2_exact(q).unwrap().to_f64(),
    }
}

#[test]
fn newton_polygon_and_quasi_degree_for_cusp() {
    // Cusp: x' = y, y' = x^2 -> assoc points (-1, 1) and (2, -1)
    let vf = vf_f64("y", "x^2");
    let hull = newton_polygon(&vf, 1e-10);
    assert_eq!(hull, vec![(-1, 1), (2, -1)]);
    let seg = gamma_1(&hull).unwrap();
    let qd = quasi_degree(seg);
    assert_eq!(qd.alpha, 2);
    assert_eq!(qd.beta, 3);
    assert_eq!(qd.d, 1);

    // Extra dominated points must be removed by the monotone chain
    let dominated = vf_f64("y + x^3*y^2 + x^2*y", "x^2 + x^4*y");
    assert_eq!(newton_polygon(&dominated, 1e-10), vec![(-1, 1), (2, -1)]);
}

#[test]
fn cusp_takens_bogdanov_and_dicritical_star() {
    let cfg = StudyConfig::default();
    let origin = RealPoint::Exact {
        x: RBig::ZERO,
        y: RBig::ZERO,
    };

    // 1. Cusp: x' = y, y' = x^2 -> 2 hyperbolic sectors, PB index = 0
    let cp = parse_poly2_exact("y").unwrap();
    let cq = parse_poly2_exact("x^2").unwrap();
    match classify_finite_singularity_rbig(&cp, &cq, &origin, &cfg, ChartKind::R2).unwrap() {
        Singularity::NonElementary {
            trajectories,
            sectors,
            pb_index,
            ..
        } => {
            assert_eq!(
                trajectories.len(),
                2,
                "cusp should have 2 separatrix branches"
            );
            assert_eq!(
                sectors,
                vec![SectorKind::Hyperbolic, SectorKind::Hyperbolic]
            );
            assert_eq!(pb_index, 0);
        }
        other => panic!("expected NonElementary cusp, got {other:?}"),
    }

    // 2. Nilpotent Takens-Bogdanov: x' = y, y' = x^2 + x*y -> cusp-like index 0
    let tb = blow_up_singularity(&vf_f64("y", "x^2 + x*y"), 0.0, 0.0, &cfg).unwrap();
    assert_eq!(tb.pb_index, 0);
    assert_eq!(tb.trajectories.len(), 2);

    // 3. Dicritical star: x' = x^2, y' = x*y (line of singularities after blow-up)
    let star = blow_up_singularity(&vf_f64("x^2", "x*y"), 0.0, 0.0, &cfg).unwrap();
    assert!(star.pb_index.abs() <= 2);

    // 4. Depth cap returns BlowupDepthExceeded
    let zero_depth = StudyConfig {
        max_level: 0,
        ..StudyConfig::default()
    };
    assert!(matches!(
        blow_up_singularity(&vf_f64("y", "x^2"), 0.0, 0.0, &zero_depth),
        Err(AnalysisError::BlowupDepthExceeded(0))
    ));
}

#[test]
fn wrap_around_elliptic_sector_includes_star_types() {
    let mk = |stype: i8| BlowupTrajectory {
        steps: Vec::new(),
        point: (0.0, 0.0),
        matrix: [1.0, 0.0, 0.0, 1.0],
        local_vf: Vf2 {
            p: Poly1::zero().eval(&0.0).into_poly2_zero(),
            q: Poly1::zero().eval(&0.0).into_poly2_zero(),
        },
        sep: Poly1::zero(),
        stype,
    };
    // Verify wrap-around pairs (14, 15) and (16, 13) are classified as Elliptic (fixing blowup.mpl:367)
    let (sectors, pb_index) = classify_sectors_and_index(&[mk(15), mk(16), mk(13), mk(14)]);
    assert_eq!(
        sectors,
        vec![
            SectorKind::Parabolic,
            SectorKind::Elliptic,
            SectorKind::Parabolic,
            SectorKind::Elliptic,
        ]
    );
    assert_eq!(pb_index, 2);
}

#[test]
fn multiple_roots_on_divisor_are_not_dropped() {
    let cfg = StudyConfig::default();

    // Double root on exceptional divisor: tg(y) = (y - 1)^2
    // P = x^2, Q = y^2 - x*y + x^2 => at x = +1, tg = y^2 - 2y + 1 = (y - 1)^2
    let r2 = blow_up_singularity(&vf_f64("x^2", "y^2 - x*y + x^2"), 0.0, 0.0, &cfg).unwrap();
    assert!(
        r2.trajectories
            .iter()
            .any(|t| (t.point.1 - 1.0).abs() < 1e-4),
        "expected divisor root at y = 1 for multiplicity 2, got {:?}",
        r2.trajectories.iter().map(|t| t.point).collect::<Vec<_>>()
    );

    // Quadruple root on exceptional divisor: tg(y) = (y - 1)^4
    let r4 = blow_up_singularity(
        &vf_f64("x^4", "y^4 - 3*x*y^3 + 6*x^2*y^2 - 4*x^3*y + x^4"),
        0.0,
        0.0,
        &cfg,
    )
    .unwrap();
    assert!(
        r4.trajectories
            .iter()
            .any(|t| (t.point.1 - 1.0).abs() < 1e-4),
        "expected divisor root at y = 1 for multiplicity 4, got {:?}",
        r4.trajectories.iter().map(|t| t.point).collect::<Vec<_>>()
    );
}

#[test]
fn small_eigenvalue_divisor_node_is_not_classified_as_saddle() {
    let cfg = StudyConfig {
        precision: 8,
        ..StudyConfig::default()
    };
    // P = 1e-5 * x^2, Q = 2e-5 * x*y => on x=+1 divisor: pg = 1e-5, tg = 1e-5 * y
    // l1 = 1e-5, l2 = 1e-5 => both > tol=1e-8, l1*l2 = 1e-10 (<= tol in old buggy check!)
    // Must be classified as node (stype = 3), not saddle (stype = 1).
    let res = blow_up_singularity(&vf_f64("1/100000*x^2", "2/100000*x*y"), 0.0, 0.0, &cfg).unwrap();
    let x_pos_origin = res
        .trajectories
        .iter()
        .find(|t| {
            t.steps.len() == 1
                && t.steps[0].d2 == 0
                && t.steps[0].c1 == 1.0
                && t.point.1.abs() < 1e-8
        })
        .expect("expected divisor singularity at (0, 0) on x+ blow-up");
    assert_eq!(
        x_pos_origin.stype, 3,
        "small positive eigenvalues must give node (3), not saddle (1)"
    );
}

#[test]
fn level2_left_half_plane_uses_xpos_orientation() {
    let cfg = StudyConfig::default();
    // Level-1 x=-1 blow-up gives a nilpotent point at y=0, level-2 gives divisor with saddle-node.
    // Simple check that left-half-plane blow-up of x' = y^2, y' = x^2*y + x^3 runs cleanly and preserves finite index.
    let res = blow_up_singularity(&vf_f64("y^2", "x^2*y + x^3"), 0.0, 0.0, &cfg).unwrap();
    assert!(
        res.trajectories
            .iter()
            .any(|t| !t.steps.is_empty() && t.steps[0].c1 < 0.0),
        "expected left half-plane trajectories"
    );
    assert!(res.pb_index.abs() <= 4);
}

trait IntoPoly2Zero {
    fn into_poly2_zero(self) -> p4_poly::Poly2<f64>;
}
impl IntoPoly2Zero for f64 {
    fn into_poly2_zero(self) -> p4_poly::Poly2<f64> {
        p4_poly::Poly2::zero()
    }
}

#[test]
fn extended_log_for_cusp_and_wrap_around_elliptic_sectors() {
    let cfg = StudyConfig::default();
    let origin = RealPoint::Exact {
        x: RBig::ZERO,
        y: RBig::ZERO,
    };
    let cp = parse_poly2_exact("y").unwrap();
    let cq = parse_poly2_exact("x^2").unwrap();
    let cusp = classify_finite_singularity_rbig(&cp, &cq, &origin, &cfg, ChartKind::R2).unwrap();
    let short = cusp.format_log_short();
    assert!(short.contains("[2H, 0E, 0P]"), "short log: {short}");
    let ext = cusp.format_log_extended();
    for needle in [
        "Newton polygon",
        "GAMMA_1",
        "[alpha, beta, d]",
        "[01]:",
        "[02]:",
        "hyperbolic sector",
        "Poincaré–Bendixson index: 1 + (0 - 2) / 2 = 0",
        "Sector representation (counterclockwise):",
        "HYP",
        "01",
        "02",
    ] {
        assert!(ext.contains(needle), "missing '{needle}' in:\n{ext}");
    }

    // Wrap-around elliptic sectors {13..16} appear as ELL in the ASCII diagram.
    let mk = |stype: i8| BlowupTrajectory {
        steps: Vec::new(),
        point: (0.0, 0.0),
        matrix: [1.0, 0.0, 0.0, 1.0],
        local_vf: Vf2 {
            p: p4_poly::Poly2::zero(),
            q: p4_poly::Poly2::zero(),
        },
        sep: Poly1::zero(),
        stype,
    };
    let trajs = vec![mk(15), mk(16), mk(13), mk(14)];
    let (sectors, pb_index) = classify_sectors_and_index(&trajs);
    let synth = Singularity::NonElementary {
        x0: 0.0,
        y0: 0.0,
        epsilon: 0.01,
        trajectories: trajs,
        sectors,
        pb_index,
        chart: ChartKind::R2,
        details: Box::default(),
    };
    let synth_ext = synth.format_log_extended();
    assert!(
        synth_ext.contains("ELL"),
        "expected ELL in wrap-around diagram:\n{synth_ext}"
    );
    assert!(
        synth_ext.contains("Poincaré–Bendixson index: 1 + (2 - 0) / 2 = 2"),
        "expected PB index 2 formula in:\n{synth_ext}"
    );
}
