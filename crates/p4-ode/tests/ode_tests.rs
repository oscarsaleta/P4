use p4_analysis::{study_vector_field_rbig, ChartKind, StudyConfig, StudyType};
use p4_ode::{
    annulus_to_plsphere, chart_to_psphere, find_limit_cycles, integrate_orbit,
    plot_all_separatrices, plsphere_to_annulus, plsphere_to_r2, project_to_view, psphere_to_chart,
    psphere_to_r2, psphere_to_ucircle, r2_to_plsphere, r2_to_psphere, r2_to_sphere, rk78_step,
    ucircle_to_psphere, Compactification, CompiledSystem, CycleStability, FilippovMode, IntParams,
    LimitCycleConfig, OdeError, PiecewiseSystem, StopReason, ViewMode,
};
use p4_poly::parser::parse_poly2_exact;
use p4_poly::{Poly2, Vf2};

fn vf(p: &str, q: &str) -> Vf2<f64> {
    Vf2 {
        p: parse_poly2_exact(p).unwrap().to_f64(),
        q: parse_poly2_exact(q).unwrap().to_f64(),
    }
}

#[test]
fn chart_round_trips_poincare_and_pl() {
    for (x, y) in [(0.0, 0.0), (0.5, -0.3), (2.5, 1.7), (-10.0, 4.0)] {
        let p = r2_to_psphere(x, y);
        let [rx, ry] = psphere_to_r2(p).unwrap();
        assert!((rx - x).abs() < 1e-12 && (ry - y).abs() < 1e-12);

        let [u, v] = psphere_to_ucircle(p, -1.0);
        let p2 = ucircle_to_psphere(u, v, -1.0).unwrap();
        assert!((p2[0] - p[0]).abs() < 1e-12 && (p2[1] - p[1]).abs() < 1e-12);

        for chart in [ChartKind::U1, ChartKind::U2, ChartKind::V1, ChartKind::V2] {
            if let Some([z1, z2]) = psphere_to_chart(p, chart) {
                let p3 = chart_to_psphere(z1, z2, chart);
                // Match up to antipodal sign for V1/V2
                let dot = p[0] * p3[0] + p[1] * p3[1] + p[2] * p3[2];
                assert!((dot.abs() - 1.0).abs() < 1e-12);
            }
        }

        // PL (1, 2) round-trip
        let pl = r2_to_plsphere(x, y, 1, 2);
        let [px, py] = plsphere_to_r2(pl, 1, 2).unwrap();
        assert!((px - x).abs() < 1e-10 && (py - y).abs() < 1e-10);
        let ann = plsphere_to_annulus(pl);
        let pl2 = annulus_to_plsphere(ann[0], ann[1]).unwrap();
        let [ax, ay] = plsphere_to_r2(pl2, 1, 2).unwrap();
        assert!((ax - x).abs() < 1e-10 && (ay - y).abs() < 1e-10);
    }

    // Projection to disc stays inside unit circle
    let comp = Compactification::PoincareLyapunov { p: 1, q: 2 };
    let sp = r2_to_sphere(3.0, -4.0, comp);
    let [u, v] = project_to_view(sp, comp, ViewMode::Disc).unwrap();
    assert!(u.hypot(v) <= 1.0);
}

#[test]
fn rk78_aborts_on_nan_and_conserves_harmonic_oscillator() {
    let mut y = [1.0, 0.0];
    let mut h = 0.1;
    let res = rk78_step(&|_| [f64::NAN, 0.0], &mut y, &mut h, 1e-6, 0.1, 1e-8);
    assert!(matches!(res, Err(OdeError::NonFinite(_))));

    // Harmonic oscillator: x' = -y, y' = x => radius == 1 conserved
    let field = vf("-y", "x");
    let pw = PiecewiseSystem::single(field.clone(), field, Poly2::from_scalar(1.0));
    let comp = Compactification::default();
    let sys = CompiledSystem::compile(pw, comp).unwrap();
    let params = IntParams {
        max_points: 500,
        ..IntParams::default()
    };
    let orbit = integrate_orbit(&sys, r2_to_sphere(1.0, 0.0, comp), 1, &params).unwrap();
    assert_eq!(orbit.points.len(), 501);
    for pt in &orbit.points {
        if let Some([x, y]) = p4_ode::sphere_to_r2(pt.point, comp) {
            let r = x.hypot(y);
            assert!((r - 1.0).abs() < 1e-7, "radius drifted to {r}");
        }
    }
}

#[test]
fn saddle_separatrix_follows_exact_invariant_manifold() {
    // x' = x, y' = -y + x^2 => unstable manifold is y = x^2 / 3
    let p = parse_poly2_exact("x").unwrap();
    let q = parse_poly2_exact("-y + x^2").unwrap();
    let study = study_vector_field_rbig(
        &p,
        &q,
        None,
        &StudyType::FiniteOnly,
        &StudyConfig {
            test_sep: true,
            ..StudyConfig::default()
        },
    )
    .unwrap();
    let field = Vf2 {
        p: p.to_f64(),
        q: q.to_f64(),
    };
    let comp = Compactification::default();
    let sys = CompiledSystem::compile(
        PiecewiseSystem::single(field.clone(), field, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let params = IntParams {
        max_points: 100,
        h_max: 0.05,
        ..IntParams::default()
    };
    let seps = plot_all_separatrices(&sys, &study.finite_singularities, &params).unwrap();
    assert_eq!(seps.len(), 4);
    for tr in seps.iter().filter(|t| !t.stable) {
        for pt in &tr.orbit.points {
            if let Some([x, y]) = p4_ode::sphere_to_r2(pt.point, comp) {
                if x.abs() < 1.5 {
                    let err = (y - x * x / 3.0).abs();
                    assert!(
                        err < 1e-3,
                        "unstable separatrix drifted: ({x}, {y}), err={err}"
                    );
                }
            }
        }
    }
}

#[test]
fn van_der_pol_stable_and_repelling_limit_cycles() {
    let comp = Compactification::default();
    let params = IntParams {
        max_points: 600,
        h_max: 0.1,
        tolerance: 1e-8,
        ..IntParams::default()
    };
    let lc_cfg = LimitCycleConfig {
        p0: [1.0, 0.0],
        p1: [3.2, 0.0],
        grid_samples: 24,
        max_steps_per_return: 4000,
        tol: 1e-6,
    };

    // Forward Van der Pol: mu = 0.2 -> stable limit cycle with amplitude ~ 2.0
    let vdp = vf("y", "0.2*(1 - x^2)*y - x");
    let sys_s = CompiledSystem::compile(
        PiecewiseSystem::single(vdp.clone(), vdp, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let cycles_s = find_limit_cycles(&sys_s, &lc_cfg, &params).unwrap();
    assert!(
        !cycles_s.is_empty(),
        "expected stable Van der Pol limit cycle"
    );
    let c = &cycles_s[0];
    assert!(
        (c.seed_r2[0] - 2.0).abs() < 0.1,
        "expected x* ~ 2.0, got {}",
        c.seed_r2[0]
    );
    assert_eq!(c.stability, CycleStability::Stable);
    assert!(c.floquet_multiplier.abs() < 1.0);

    // Time-reversed Van der Pol -> repelling limit cycle integrated backward!
    let vdp_rev = vf("-y", "-0.2*(1 - x^2)*y + x");
    let sys_u = CompiledSystem::compile(
        PiecewiseSystem::single(vdp_rev.clone(), vdp_rev, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let cycles_u = find_limit_cycles(&sys_u, &lc_cfg, &params).unwrap();
    assert!(
        !cycles_u.is_empty(),
        "expected unstable Van der Pol limit cycle"
    );
    let cu = &cycles_u[0];
    assert!((cu.seed_r2[0] - 2.0).abs() < 0.1);
    assert_eq!(cu.stability, CycleStability::Unstable);
    assert!(cu.floquet_multiplier.abs() > 1.0);
    // Verify backward-traced repelling cycle stayed bounded near radius ~2
    for pt in &cu.orbit.points {
        if let Some([x, y]) = p4_ode::sphere_to_r2(pt.point, comp) {
            assert!(x.hypot(y) < 3.5, "repelling cycle diverged to ({x}, {y})");
        }
    }
}

#[test]
fn piecewise_crossing_and_filippov_sliding_detection() {
    // 1. Crossing on x = 0: both sides have x' = +1, y' = ±1
    let f1 = vf("1", "1");
    let f2 = vf("1", "-1");
    let line_x = parse_poly2_exact("x").unwrap().to_f64();
    let pw_cross = PiecewiseSystem {
        vector_fields: vec![f1.clone(), f2.clone()],
        reduced_fields: vec![f1, f2],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![line_x.clone()],
        vf_regions: vec![(0, vec![-1]), (1, vec![1])],
    };
    assert_eq!(pw_cross.vf_index_at(-0.5, 0.0), 0);
    assert_eq!(pw_cross.vf_index_at(0.5, 0.0), 1);
    let ev = pw_cross
        .detect_crossing([-0.2, 0.1], [0.2, 0.1], 0, true, 1e-10)
        .unwrap()
        .expect("expected crossing at x = 0");
    assert!((ev.point[0]).abs() < 1e-9);
    assert_eq!(ev.mode, FilippovMode::Crossing);
    assert_eq!(ev.to_region, 1);

    // 2. Sliding on unit circle x^2 + y^2 - 1 = 0:
    //    inside (h < 0): outward (x, y) => L_f- h > 0
    //    outside (h > 0): inward (-x, -y) => L_f+ h < 0
    let f_out = vf("x", "y");
    let f_in = vf("-x", "-y");
    let circle = parse_poly2_exact("x^2 + y^2 - 1").unwrap().to_f64();
    let pw_slide = PiecewiseSystem {
        vector_fields: vec![f_out.clone(), f_in.clone()],
        reduced_fields: vec![f_out, f_in],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![circle],
        vf_regions: vec![(0, vec![-1]), (1, vec![1])],
    };
    let comp = Compactification::default();
    let sys = CompiledSystem::compile(pw_slide, comp).unwrap();
    let orbit =
        integrate_orbit(&sys, r2_to_sphere(0.5, 0.0, comp), 1, &IntParams::default()).unwrap();
    assert_eq!(orbit.stop_reason, StopReason::HitSliding);
    assert_eq!(orbit.crossings.len(), 1);
    assert!((orbit.crossings[0].point[0] - 1.0).abs() < 1e-7);
}
