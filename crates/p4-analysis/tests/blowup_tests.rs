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

trait IntoPoly2Zero {
    fn into_poly2_zero(self) -> p4_poly::Poly2<f64>;
}
impl IntoPoly2Zero for f64 {
    fn into_poly2_zero(self) -> p4_poly::Poly2<f64> {
        p4_poly::Poly2::zero()
    }
}
