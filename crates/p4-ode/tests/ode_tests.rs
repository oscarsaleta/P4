use p4_analysis::{study_vector_field_rbig, ChartKind, StudyConfig, StudyType};
use p4_ode::{
    annulus_to_plsphere, chart_to_psphere, dop853_step, find_limit_cycles, integrate_orbit,
    plot_all_separatrices, plsphere_to_annulus, plsphere_to_r2, project_to_view, psphere_to_chart,
    psphere_to_r2, psphere_to_ucircle, r2_to_plsphere, r2_to_psphere, r2_to_sphere, rk78_step,
    ucircle_to_psphere, Compactification, CompiledSystem, CycleStability, Dop853Stepper,
    FilippovMode, IntParams, LimitCycleConfig, OdeError, PiecewiseSystem, StopReason, ViewMode,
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
        ..LimitCycleConfig::default()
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
    // f_out = (x, y) and f_in = (-x, -y) are collinear opposites, so f_S ≡ 0 at (1, 0)
    assert_eq!(orbit.stop_reason, StopReason::HitPseudoEquilibrium);
    assert_eq!(orbit.crossings.len(), 1);
    assert_eq!(orbit.crossings[0].mode, FilippovMode::Sliding);
    assert!((orbit.crossings[0].point[0] - 1.0).abs() < 1e-7);
}

#[test]
fn filippov_sliding_circle_example_rotates_on_manifold() {
    // Built-in Filippov circle:
    //   inside (h < 0): f- = (x - y, x + y)  -> outward spiral
    //   outside (h > 0): f+ = (-x - y, x - y) -> inward spiral
    //   on h = x^2 + y^2 - 1 = 0: f_S = (-y, x) (unit counterclockwise rotation!)
    let f_in = vf("x - y", "x + y");
    let f_out = vf("-x - y", "x - y");
    let circle = parse_poly2_exact("x^2 + y^2 - 1").unwrap().to_f64();
    let pw = PiecewiseSystem {
        vector_fields: vec![f_in.clone(), f_out.clone()],
        reduced_fields: vec![f_in, f_out],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![circle],
        vf_regions: vec![(0, vec![-1]), (1, vec![1])],
    };
    let comp = Compactification::default();
    let sys = CompiledSystem::compile(pw, comp).unwrap();
    let params = IntParams {
        max_points: 200,
        h_max: 0.05,
        tolerance: 1e-9,
        ..IntParams::default()
    };
    let orbit = integrate_orbit(&sys, r2_to_sphere(0.5, 0.0, comp), 1, &params).unwrap();
    assert_eq!(orbit.crossings.len(), 1);
    assert_eq!(orbit.crossings[0].mode, FilippovMode::Sliding);

    // Every point after entering sliding must stay tightly on x^2 + y^2 = 1 and rotate CCW
    let hit_idx = orbit
        .points
        .iter()
        .position(|p| {
            p4_ode::sphere_to_r2(p.point, comp)
                .is_some_and(|[x, y]| (x.hypot(y) - 1.0).abs() < 1e-5)
        })
        .expect("orbit must reach unit circle");
    let [hx, hy] = p4_ode::sphere_to_r2(orbit.points[hit_idx].point, comp).unwrap();
    let start_angle = hy.atan2(hx);
    let mut total_dtheta = 0.0_f64;
    let mut prev_angle = start_angle;
    for pt in &orbit.points[hit_idx..] {
        let [x, y] = p4_ode::sphere_to_r2(pt.point, comp).unwrap();
        let r = x.hypot(y);
        assert!(
            (r - 1.0).abs() < 1e-6,
            "sliding orbit drifted off circle: r = {r}"
        );
        let a = y.atan2(x);
        let mut da = a - prev_angle;
        if da < -std::f64::consts::PI {
            da += std::f64::consts::TAU;
        }
        total_dtheta += da;
        prev_angle = a;
    }
    assert!(
        total_dtheta > 0.5,
        "expected CCW sliding rotation > 0.5 rad, got {total_dtheta}"
    );
}

#[test]
fn filippov_sliding_pseudo_equilibrium_and_fold_departure() {
    let comp = Compactification::default();
    let params = IntParams {
        max_points: 400,
        h_max: 0.05,
        tolerance: 1e-9,
        ..IntParams::default()
    };

    // 1. Built-in Filippov Sliding-Mode: f+ = (1 - x, x^2 - 1), f- = (-1 - x, 1), h = y
    //    Sliding segment on |x| < 1 has stable pseudo-equilibrium at (0, 0).
    let fp1 = vf("1 - x", "x^2 - 1");
    let fm1 = vf("-1 - x", "1");
    let line_y = parse_poly2_exact("y").unwrap().to_f64();
    let pw_pe = PiecewiseSystem {
        vector_fields: vec![fp1.clone(), fm1.clone()],
        reduced_fields: vec![fp1, fm1],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![line_y.clone()],
        vf_regions: vec![(0, vec![1]), (1, vec![-1])],
    };
    let sys_pe = CompiledSystem::compile(pw_pe, comp).unwrap();
    let orb_pe = integrate_orbit(&sys_pe, r2_to_sphere(0.4, 0.3, comp), 1, &params).unwrap();
    assert_eq!(orb_pe.stop_reason, StopReason::HitPseudoEquilibrium);
    let end_pe = p4_ode::sphere_to_r2(orb_pe.points.last().unwrap().point, comp).unwrap();
    assert!(
        end_pe[0].abs() < 1e-4 && end_pe[1].abs() < 1e-7,
        "expected pseudo-equilibrium near (0, 0), got {end_pe:?}"
    );

    // 2. Fold departure (forward sliding): f+ = (1, x - 1), f- = (1, 1), h = y
    //    Sliding for x < 1 moves right to visible fold (1, 0), then departs cleanly into y > 0.
    let fp2 = vf("1", "x - 1");
    let fm2 = vf("1", "1");
    let pw_fold = PiecewiseSystem {
        vector_fields: vec![fp2.clone(), fm2.clone()],
        reduced_fields: vec![fp2, fm2],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![line_y.clone()],
        vf_regions: vec![(0, vec![1]), (1, vec![-1])],
    };
    let sys_fold = CompiledSystem::compile(pw_fold, comp).unwrap();
    let orb_fold = integrate_orbit(&sys_fold, r2_to_sphere(0.0, 0.2, comp), 1, &params).unwrap();
    assert!(
        orb_fold
            .crossings
            .iter()
            .any(|c| c.mode == FilippovMode::Sliding),
        "expected sliding entry"
    );
    assert!(
        orb_fold
            .crossings
            .iter()
            .any(|c| c.mode == FilippovMode::Tangent),
        "expected fold/tangency departure"
    );
    assert!(
        orb_fold.points.iter().any(|pt| {
            p4_ode::sphere_to_r2(pt.point, comp).is_some_and(|[x, y]| x > 1.3 && y > 0.1)
        }),
        "expected orbit to depart fold (1, 0) cleanly into y > 0"
    );

    // 3. Escaping backward integration: f+ = (-1, 1 - x), f- = (-1, -1), h = y, dir = -1
    //    Time-reversed copy of the fold system: slides backward along escaping segment to (1, 0), exits into y > 0.
    let fp3 = vf("-1", "1 - x");
    let fm3 = vf("-1", "-1");
    let pw_esc = PiecewiseSystem {
        vector_fields: vec![fp3.clone(), fm3.clone()],
        reduced_fields: vec![fp3, fm3],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![line_y],
        vf_regions: vec![(0, vec![1]), (1, vec![-1])],
    };
    let sys_esc = CompiledSystem::compile(pw_esc, comp).unwrap();
    let orb_esc = integrate_orbit(&sys_esc, r2_to_sphere(0.0, 0.2, comp), -1, &params).unwrap();
    assert!(
        orb_esc
            .crossings
            .iter()
            .any(|c| c.mode == FilippovMode::Escaping),
        "expected escaping entry"
    );
    assert!(
        orb_esc
            .crossings
            .iter()
            .any(|c| c.mode == FilippovMode::Tangent),
        "expected fold departure from escaping segment"
    );
    assert!(
        orb_esc.points.iter().any(|pt| {
            p4_ode::sphere_to_r2(pt.point, comp).is_some_and(|[x, y]| x > 1.3 && y > 0.1)
        }),
        "expected backward escaping orbit to depart fold (1, 0) cleanly into y > 0"
    );
}

#[test]
fn pl_infinite_chart_projection_and_cylinder_integration() {
    let comp = Compactification::PoincareLyapunov { p: 1, q: 2 };
    let sp = p4_ode::chart_to_sphere(2.0, 0.0, ChartKind::U1, comp).unwrap();
    match sp {
        p4_ode::SpherePoint::PlCylinder { r, theta } => {
            assert_eq!(r, 0.0);
            // Exact: sin(theta) = 2 * cos(theta)^2 => theta ≈ 0.8958 rad (NOT atan2(2, 1) = 1.1071)
            assert!((theta - 0.8958).abs() < 1e-3, "got theta={theta}");
        }
        other => panic!("expected PlCylinder, got {other:?}"),
    }
    // project_to_view in U1 must keep r == 0 infinite point visible
    let uv = project_to_view(sp, comp, ViewMode::Chart(ChartKind::U1)).unwrap();
    assert!((uv[0] - 2.0).abs() < 1e-6 && uv[1].abs() < 1e-12);

    // Cylinder integration: x' = x, y' = y escapes smoothly into PlCylinder without NonFinite
    let field = vf("x", "y");
    let sys = CompiledSystem::compile(
        PiecewiseSystem::single(field.clone(), field, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let orbit = integrate_orbit(
        &sys,
        r2_to_sphere(0.5, 0.5, comp),
        1,
        &IntParams {
            max_points: 200,
            ..IntParams::default()
        },
    )
    .unwrap();
    assert_ne!(orbit.stop_reason, StopReason::NonFinite);
    assert!(orbit
        .points
        .iter()
        .any(|p| matches!(p.point, p4_ode::SpherePoint::PlCylinder { .. })));
}

#[test]
fn gcf_all_charts_and_p5_crossing_outside_unit_disk() {
    let comp = Compactification::default();
    // GCF: (x^2 + y^2 - 4) * (-x, -y). At (1.5, 0), G = -1.75 < 0 => original flow moves OUTWARD to r = 2!
    let orig = vf("(x^2 + y^2 - 4)*(-x)", "(x^2 + y^2 - 4)*(-y)");
    let red = vf("-x", "-y");
    let gcf = parse_poly2_exact("x^2 + y^2 - 4").unwrap().to_f64();
    let sys = CompiledSystem::compile(PiecewiseSystem::single(orig, red, gcf), comp).unwrap();
    let orb = integrate_orbit(
        &sys,
        r2_to_sphere(1.5, 0.0, comp),
        1,
        &IntParams {
            max_points: 100,
            use_original_vf: true,
            ..IntParams::default()
        },
    )
    .unwrap();
    let last_r = p4_ode::sphere_to_r2(orb.points.last().unwrap().point, comp).unwrap()[0];
    assert!(
        last_r > 1.7,
        "GCF orbit in U1 must flow outward toward r=2 without reversing at r=1, got x={last_r}"
    );

    // P5 crossing outside unit disk: x' = 1 on both sides of x = 0, seed at (-0.5, 2.0)
    let f1 = vf("1", "1");
    let f2 = vf("1", "-1");
    let pw = PiecewiseSystem {
        vector_fields: vec![f1.clone(), f2.clone()],
        reduced_fields: vec![f1, f2],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![parse_poly2_exact("x").unwrap().to_f64()],
        vf_regions: vec![(0, vec![-1]), (1, vec![1])],
    };
    let sys_p5 = CompiledSystem::compile(pw, comp).unwrap();
    let orb_p5 = integrate_orbit(
        &sys_p5,
        r2_to_sphere(-0.5, 2.0, comp),
        1,
        &IntParams {
            max_points: 200,
            ..IntParams::default()
        },
    )
    .unwrap();
    assert!(
        !orb_p5.crossings.is_empty(),
        "expected P5 crossing on x = 0 outside the unit disk"
    );
}

#[test]
fn saddle_node_branches_cusp_escape_and_no_false_focus_limit_cycle() {
    let comp = Compactification::default();

    // 1. Saddle-node x' = x^2, y' = y: both center branches move in +x direction
    //    (x > 0 integrates forward, x < 0 integrates backward away from origin).
    let ps = parse_poly2_exact("x^2").unwrap();
    let qs = parse_poly2_exact("y").unwrap();
    let st = study_vector_field_rbig(
        &ps,
        &qs,
        None,
        &StudyType::FiniteOnly,
        &StudyConfig::default(),
    )
    .unwrap();
    let field_s = Vf2 {
        p: ps.to_f64(),
        q: qs.to_f64(),
    };
    let sys_s = CompiledSystem::compile(
        PiecewiseSystem::single(field_s.clone(), field_s, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let seps_s = plot_all_separatrices(
        &sys_s,
        &st.finite_singularities,
        &IntParams {
            max_points: 1200,
            h_max: 0.2,
            ..IntParams::default()
        },
    )
    .unwrap();
    assert!(
        seps_s.iter().any(|t| {
            !t.stable
                && t.orbit
                    .points
                    .iter()
                    .any(|pt| p4_ode::sphere_to_r2(pt.point, comp).is_some_and(|[x, _]| x > 0.05))
        }),
        "expected unstable branch escaping x > 0.05, got {:?}",
        seps_s
            .iter()
            .map(|t| (
                t.stable,
                t.orbit.stop_reason,
                t.orbit
                    .points
                    .last()
                    .and_then(|p| p4_ode::sphere_to_r2(p.point, comp))
            ))
            .collect::<Vec<_>>()
    );
    assert!(
        seps_s.iter().any(|t| {
            t.stable
                && t.orbit
                    .points
                    .iter()
                    .any(|pt| p4_ode::sphere_to_r2(pt.point, comp).is_some_and(|[x, _]| x < -0.05))
        }),
        "expected stable branch escaping x < -0.05, got {:?}",
        seps_s
            .iter()
            .map(|t| (
                t.stable,
                t.orbit.stop_reason,
                t.orbit
                    .points
                    .last()
                    .and_then(|p| p4_ode::sphere_to_r2(p.point, comp))
            ))
            .collect::<Vec<_>>()
    );

    // 2. Cusp blow-up separatrix escapes well past origin (not stalled at 0.003)
    let cp = parse_poly2_exact("y").unwrap();
    let cq = parse_poly2_exact("x^2").unwrap();
    let cst = study_vector_field_rbig(
        &cp,
        &cq,
        None,
        &StudyType::FiniteOnly,
        &StudyConfig::default(),
    )
    .unwrap();
    let field_c = Vf2 {
        p: cp.to_f64(),
        q: cq.to_f64(),
    };
    let sys_c = CompiledSystem::compile(
        PiecewiseSystem::single(field_c.clone(), field_c, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let seps_c = plot_all_separatrices(
        &sys_c,
        &cst.finite_singularities,
        &IntParams {
            max_points: 400,
            ..IntParams::default()
        },
    )
    .unwrap();
    assert!(seps_c.iter().any(|t| {
        t.orbit
            .points
            .iter()
            .any(|pt| p4_ode::sphere_to_r2(pt.point, comp).is_some_and(|[x, y]| x.hypot(y) > 0.1))
    }));

    // 3. Linear stable focus reports ZERO limit cycles on a section passing through the origin
    let foc = vf("-x - y", "x - y");
    let sys_f = CompiledSystem::compile(
        PiecewiseSystem::single(foc.clone(), foc, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let lc_foc = find_limit_cycles(
        &sys_f,
        &LimitCycleConfig {
            p0: [-2.0, 0.0],
            p1: [2.0, 0.0],
            grid_samples: 24,
            max_steps_per_return: 2000,
            tol: 1e-6,
            ..LimitCycleConfig::default()
        },
        &IntParams::default(),
    )
    .unwrap();
    assert!(
        lc_foc.is_empty(),
        "linear focus must not report false limit cycles, got {}",
        lc_foc.len()
    );
}

#[test]
fn psphere_to_r2_handles_equator_and_non_finite() {
    assert_eq!(psphere_to_r2([1.0, 0.0, 0.0]), None);
    assert_eq!(psphere_to_r2([0.0, -1.0, 0.0]), None);
    assert_eq!(psphere_to_r2([1.0, 0.0, 1e-16]), None);
    assert_eq!(psphere_to_r2([1.0, 0.0, f64::NAN]), None);
    assert_eq!(psphere_to_r2([1.0, 0.0, f64::INFINITY]), None);
}

#[test]
fn compactified_po_and_pl_limit_cycles() {
    use p4_ode::SectionSpace;

    // 1. Large circle limit cycle (R = 10) on Poincaré Disc crossing infinity charts
    // x' = -y + x*(1 - (x^2 + y^2)/100), y' = x + y*(1 - (x^2 + y^2)/100)
    let po_comp = Compactification::Poincare { projection: -1.0 };
    let big_lc = vf(
        "-y + 0.01*x*(100 - x^2 - y^2)",
        "x + 0.01*y*(100 - x^2 - y^2)",
    );
    let sys_po = CompiledSystem::compile(
        PiecewiseSystem::single(big_lc.clone(), big_lc, Poly2::from_scalar(1.0)),
        po_comp,
    )
    .unwrap();
    // On stereographic projection = -1, R = 10 maps to u = 10 / (1 + sqrt(101)) ≈ 0.905
    let cycles_po = find_limit_cycles(
        &sys_po,
        &LimitCycleConfig {
            p0: [0.7, 0.0],
            p1: [0.96, 0.0],
            section_space: SectionSpace::Disc,
            grid_samples: 24,
            max_steps_per_return: 4000,
            tol: 1e-6,
        },
        &IntParams {
            h_max: 0.05,
            tolerance: 1e-9,
            max_points: 1000,
            ..IntParams::default()
        },
    )
    .unwrap();
    assert!(
        !cycles_po.is_empty(),
        "expected R=10 limit cycle found across Poincaré Disc"
    );
    let r_po = cycles_po[0].seed_r2[0].hypot(cycles_po[0].seed_r2[1]);
    assert!((r_po - 10.0).abs() < 0.05, "expected R≈10.0, got {r_po}");
    assert_eq!(cycles_po[0].stability, CycleStability::Stable);

    // 2. Circle limit cycle (R = 3) in Poincaré–Lyapunov (1, 2) outer annulus (PlCylinder)
    let pl_comp = Compactification::PoincareLyapunov { p: 1, q: 2 };
    let pl_lc = vf("-y + 0.1*x*(9 - x^2 - y^2)", "x + 0.1*y*(9 - x^2 - y^2)");
    let sys_pl = CompiledSystem::compile(
        PiecewiseSystem::single(pl_lc.clone(), pl_lc, Poly2::from_scalar(1.0)),
        pl_comp,
    )
    .unwrap();
    // In PL (1, 2), at y=0, x=3 => r = 1/3 => annulus u = 1 - 0.75*(1/3) = 0.75.
    // Note: quasi-homogeneous rescaling multiplies time by r^c = r^4 ≈ 1/81,
    // so one revolution takes τ ~ 2π * 81 ≈ 500; use h_max = 0.5 for fast integration.
    let cycles_pl = find_limit_cycles(
        &sys_pl,
        &LimitCycleConfig {
            p0: [0.55, 0.0],
            p1: [0.85, 0.0],
            section_space: SectionSpace::Disc,
            grid_samples: 20,
            max_steps_per_return: 8000,
            tol: 1e-6,
        },
        &IntParams {
            h_max: 0.5,
            tolerance: 1e-9,
            max_points: 2000,
            ..IntParams::default()
        },
    )
    .unwrap();
    assert!(
        !cycles_pl.is_empty(),
        "expected R=3 limit cycle found across PL (1, 2) outer annulus"
    );
    let r_pl = cycles_pl[0].seed_r2[0].hypot(cycles_pl[0].seed_r2[1]);
    assert!((r_pl - 3.0).abs() < 0.05, "expected R≈3.0, got {r_pl}");

    // Verify exact physical period T ≈ 2π on both Poincaré (R=10) and PL (1, 2) (R=3) cycles
    let two_pi = std::f64::consts::TAU;
    assert!(
        (cycles_po[0].period - two_pi).abs() < 0.05,
        "expected Poincaré period ≈ 2π ({two_pi}), got {}",
        cycles_po[0].period
    );
    assert!(
        (cycles_pl[0].period - two_pi).abs() < 0.05,
        "expected PL (1, 2) period ≈ 2π ({two_pi}), got {}",
        cycles_pl[0].period
    );

    // Verify inspect_limit_cycles produces return-map samples with a sign change
    let inspected = p4_ode::inspect_limit_cycles(
        &sys_po,
        &LimitCycleConfig {
            p0: [0.7, 0.0],
            p1: [0.96, 0.0],
            section_space: SectionSpace::Disc,
            grid_samples: 16,
            max_steps_per_return: 4000,
            tol: 1e-6,
        },
        &IntParams {
            h_max: 0.05,
            tolerance: 1e-9,
            max_points: 1000,
            ..IntParams::default()
        },
    )
    .unwrap();
    assert_eq!(inspected.forward_samples.len(), 17);
    assert_eq!(inspected.backward_samples.len(), 17);
    let disps: Vec<f64> = inspected
        .forward_samples
        .iter()
        .filter_map(|s| s.displacement)
        .collect();
    assert!(
        disps.iter().any(|&d| d > 0.0) && disps.iter().any(|&d| d < 0.0),
        "expected sign change in return displacement g(s) = P(s) - s"
    );
}

#[test]
fn auto_portrait_and_saddle_connection_detection() {
    use p4_ode::{
        compute_auto_portrait, detect_saddle_connections, AutoPortraitConfig, ConnectionKind,
    };

    let comp = Compactification::default();
    let cfg = StudyConfig::default();
    let params = IntParams {
        max_points: 1200,
        h_max: 0.05,
        tolerance: 1e-8,
        ..IntParams::default()
    };

    // 1. Duffing homoclinic loop: x' = y, y' = x - x^2 -> homoclinic loop at (0, 0)
    let dp = parse_poly2_exact("y").unwrap();
    let dq = parse_poly2_exact("x - x^2").unwrap();
    let dst = study_vector_field_rbig(&dp, &dq, None, &StudyType::FiniteOnly, &cfg).unwrap();
    let df = Vf2 {
        p: dp.to_f64(),
        q: dq.to_f64(),
    };
    let sys_d = CompiledSystem::compile(
        PiecewiseSystem::single(df.clone(), df, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let seps_d = plot_all_separatrices(&sys_d, &dst.finite_singularities, &params).unwrap();
    let conns_d = detect_saddle_connections(&seps_d, comp, 0.04);
    assert!(
        conns_d.iter().any(|c| c.kind == ConnectionKind::Homoclinic),
        "expected candidate homoclinic loop for x'=y, y'=x-x^2, got {conns_d:?}"
    );

    // 2. Heteroclinic connections: x' = y, y' = x^3 - x -> saddles at (-1, 0) and (1, 0)
    let hp = parse_poly2_exact("y").unwrap();
    let hq = parse_poly2_exact("x^3 - x").unwrap();
    let hst = study_vector_field_rbig(&hp, &hq, None, &StudyType::FiniteOnly, &cfg).unwrap();
    let hf = Vf2 {
        p: hp.to_f64(),
        q: hq.to_f64(),
    };
    let sys_h = CompiledSystem::compile(
        PiecewiseSystem::single(hf.clone(), hf, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let seps_h = plot_all_separatrices(&sys_h, &hst.finite_singularities, &params).unwrap();
    let conns_h = detect_saddle_connections(&seps_h, comp, 0.04);
    assert!(
        conns_h
            .iter()
            .any(|c| c.kind == ConnectionKind::Heteroclinic),
        "expected candidate heteroclinic connection for x'=y, y'=x^3-x, got {conns_h:?}"
    );

    // 3. Linear saddle: zero false-positive connections and balanced Auto Portrait
    let lp = parse_poly2_exact("x").unwrap();
    let lq = parse_poly2_exact("-y").unwrap();
    let lst = study_vector_field_rbig(&lp, &lq, None, &StudyType::FiniteOnly, &cfg).unwrap();
    let lf = Vf2 {
        p: lp.to_f64(),
        q: lq.to_f64(),
    };
    let sys_l = CompiledSystem::compile(
        PiecewiseSystem::single(lf.clone(), lf, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let ap_cfg = AutoPortraitConfig::for_view(ViewMode::Disc, Some(0.12));
    let ap = compute_auto_portrait(
        &sys_l,
        &lst.finite_singularities,
        ViewMode::Disc,
        &params,
        &ap_cfg,
    )
    .unwrap();
    assert!(
        ap.connections.is_empty(),
        "linear saddle must have zero saddle connections"
    );
    assert!(
        !ap.orbits.is_empty(),
        "auto portrait should seed global orbits"
    );
    assert!(ap.orbits.len() <= ap_cfg.max_orbits);
}

#[test]
fn dop853_order8_convergence_and_dense_order7() {
    // Harmonic oscillator: x' = -y, y' = x, exact solution (cos t, sin t)
    let mut deriv = |s: [f64; 2]| [-s[1], s[0]];

    // Verify NonFinite abort
    let mut y_bad = [1.0, 0.0];
    let mut h_bad = 0.1;
    assert!(matches!(
        dop853_step(
            &|_| [f64::NAN, 0.0],
            &mut y_bad,
            &mut h_bad,
            1e-6,
            0.1,
            1e-8
        ),
        Err(OdeError::NonFinite(_))
    ));

    // Fixed-step convergence order for step (O(h^9) local error) and dense output (O(h^8) local error)
    let mut take_step = |h: f64| -> (f64, f64) {
        let mut stepper = Dop853Stepper::new();
        let mut y = [1.0, 0.0];
        let mut hh = h;
        // tol = 1.0 with h_min = h_max = h forces exact step size h
        let step = stepper
            .step(&mut deriv, &mut y, &mut hh, h, h, 1.0)
            .expect("dop853 step");
        let step_err = (y[0] - h.cos()).hypot(y[1] - h.sin());

        let dense = stepper.dense_output(&mut deriv, &step);
        assert!(dense.is_order7());
        // Endpoints match y0, y1 to machine precision
        let e0 = dense.eval(0.0);
        let e1 = dense.eval(1.0);
        assert!((e0[0] - 1.0).hypot(e0[1]) < 1e-14);
        assert!((e1[0] - y[0]).hypot(e1[1] - y[1]) < 1e-14);

        let mut max_dense_err = 0.0_f64;
        for theta in [0.25, 0.5, 0.75] {
            let p = dense.eval(theta);
            let t = theta * h;
            let err = (p[0] - t.cos()).hypot(p[1] - t.sin());
            max_dense_err = max_dense_err.max(err);
        }
        (step_err, max_dense_err)
    };

    let (s1, d1) = take_step(0.4);
    let (s2, d2) = take_step(0.2);
    // Halving h reduces O(h^9) local step error by ~512 (accept > 150)
    assert!(
        s1 / s2 > 150.0,
        "expected DOP853 local error ratio > 150, got {} ({s1:e} vs {s2:e})",
        s1 / s2
    );
    // Halving h reduces O(h^8) dense-output local error by ~256 (accept > 100)
    assert!(
        d1 / d2 > 100.0,
        "expected dense output error ratio > 100, got {} ({d1:e} vs {d2:e})",
        d1 / d2
    );
    assert!(d2 < 1e-11, "expected tight dense output error, got {d2:e}");
}

#[test]
fn dop853_vs_rk78_energy_and_eval_counts() {
    use std::cell::Cell;

    let run_compare = |name: &str,
                       y0: [f64; 2],
                       t_end: f64,
                       dop_tol: f64,
                       rk_tol: f64,
                       require_fewer_evals: bool,
                       rhs: &dyn Fn([f64; 2]) -> [f64; 2],
                       energy: &dyn Fn([f64; 2]) -> f64| {
        let e0 = energy(y0);

        // RK7(8)
        let rk_evals = Cell::new(0usize);
        let rk_rhs = |s: [f64; 2]| {
            rk_evals.set(rk_evals.get() + 1);
            rhs(s)
        };
        let mut y_rk = y0;
        let mut t_rk = 0.0;
        let mut h_rk = 0.05;
        let mut max_drift_rk = 0.0_f64;
        while t_rk < t_end {
            let h_cap = (t_end - t_rk).min(0.5);
            if h_rk > h_cap {
                h_rk = h_cap;
            }
            let taken = rk78_step(&rk_rhs, &mut y_rk, &mut h_rk, 1e-8, 0.5, rk_tol).unwrap();
            t_rk += taken;
            max_drift_rk = max_drift_rk.max((energy(y_rk) - e0).abs());
        }

        // DOP853 with FSAL
        let mut stepper = Dop853Stepper::new();
        let mut dop_rhs = |s: [f64; 2]| rhs(s);
        let mut y_d = y0;
        let mut t_d = 0.0;
        let mut h_d = 0.05;
        let mut max_drift_d = 0.0_f64;
        while t_d < t_end {
            let h_cap = (t_end - t_d).min(0.5);
            if h_d > h_cap {
                h_d = h_cap;
            }
            let step = stepper
                .step(&mut dop_rhs, &mut y_d, &mut h_d, 1e-8, 0.5, dop_tol)
                .unwrap();
            t_d += step.h_taken;
            max_drift_d = max_drift_d.max((energy(y_d) - e0).abs());
        }

        assert!(
            max_drift_d < max_drift_rk,
            "{name}: expected DOP853 drift ({max_drift_d:e}) < RK7(8) drift ({max_drift_rk:e})"
        );
        if require_fewer_evals {
            assert!(
                stepper.rhs_evals < rk_evals.get(),
                "{name}: expected DOP853 evals ({}) < RK7(8) evals ({})",
                stepper.rhs_evals,
                rk_evals.get()
            );
        }
    };

    // Harmonic oscillator (same tol = 1e-9): DOP853 uses fewer RHS evals AND has tighter drift
    run_compare(
        "harmonic_oscillator",
        [1.0, 0.0],
        20.0,
        1e-9,
        1e-9,
        true,
        &|s| [-s[1], s[0]],
        &|s| s[0] * s[0] + s[1] * s[1],
    );

    // Lotka–Volterra (same tol = 1e-9): DOP853 achieves >10x tighter energy conservation
    run_compare(
        "lotka_volterra_same_tol",
        [1.5, 0.8],
        20.0,
        1e-9,
        1e-9,
        false,
        &|s| [s[0] * (1.0 - s[1]), s[1] * (s[0] - 1.0)],
        &|s| s[0] - s[0].ln() + s[1] - s[1].ln(),
    );

    // Lotka–Volterra (matched accuracy: DOP853 tol=1e-8 vs RK7(8) tol=1e-9): fewer evals & tighter drift
    run_compare(
        "lotka_volterra_matched",
        [1.5, 0.8],
        20.0,
        1e-8,
        1e-9,
        true,
        &|s| [s[0] * (1.0 - s[1]), s[1] * (s[0] - 1.0)],
        &|s| s[0] - s[0].ln() + s[1] - s[1].ln(),
    );
}

#[test]
fn sing_inf_antipodal_jump_preserves_dynamics_and_flow_direction() {
    let comp = Compactification::default();
    let base_params = IntParams {
        max_points: 300,
        h_max: 0.05,
        ..IntParams::default()
    };

    // 1. d = 1, sing_inf = true, no GCF: x' = x, y' = y
    let f1 = vf("x", "y");
    let sys1 = CompiledSystem::compile(
        PiecewiseSystem::single(f1.clone(), f1, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    assert!(sys1.poincare_charts[0].sing_inf);
    let orb1 = integrate_orbit(&sys1, r2_to_sphere(2.0, 0.0, comp), 1, &base_params).unwrap();
    let jumps1: Vec<usize> = orb1
        .points
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, p)| (!p.connected).then_some(i))
        .collect();
    assert_eq!(jumps1.len(), 1, "expected exactly 1 antipodal jump for d=1");
    let post1 = &orb1.points[jumps1[0]..];
    assert!(
        post1.iter().all(|p| p.dir == -1),
        "expected flow dir = -1 after jump for d=1"
    );
    assert!(
        post1.iter().any(|p| {
            p4_ode::sphere_to_r2(p.point, comp).is_some_and(|[x, _]| x > -1.0 && x < 0.0)
        }),
        "expected post-jump orbit to enter R2 with -1 < x < 0 for d=1"
    );

    // 2. d = 2, sing_inf = true, no GCF: x' = x^2 + 1, y' = x*y
    let f2 = vf("x^2 + 1", "x*y");
    let sys2 = CompiledSystem::compile(
        PiecewiseSystem::single(f2.clone(), f2, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    assert!(sys2.poincare_charts[0].sing_inf);
    let orb2 = integrate_orbit(&sys2, r2_to_sphere(2.0, 1.0, comp), 1, &base_params).unwrap();
    let jumps2: Vec<usize> = orb2
        .points
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, p)| (!p.connected).then_some(i))
        .collect();
    assert!(!jumps2.is_empty(), "expected antipodal jump for d=2");
    // No ping-pong: consecutive jumps must be separated by many points.
    assert!(
        jumps2.windows(2).all(|w| w[1] - w[0] > 10),
        "detected antipodal ping-pong for d=2: jumps at {jumps2:?}"
    );
    let post2 = &orb2.points[jumps2[0]..];
    assert!(
        post2.iter().all(|p| p.dir == 1),
        "expected flow dir = +1 after jump for d=2"
    );
    let r2_xs: Vec<f64> = post2
        .iter()
        .enumerate()
        .take_while(|(i, p)| *i == 0 || p.connected)
        .filter_map(|(_, p)| p4_ode::sphere_to_r2(p.point, comp).map(|[x, _]| x))
        .collect();
    assert!(
        r2_xs.iter().any(|&x| x < 0.0) && r2_xs.iter().any(|&x| x > 0.0),
        "expected d=2 orbit to cross R2 from x < 0 to x > 0 without ping-pong"
    );
    assert!(
        r2_xs.windows(2).all(|w| w[1] > w[0]),
        "expected x strictly increasing under x' = x^2 + 1"
    );

    // 3 & 4. Reduced (x, y) with odd-degree GCF G = x (original (x^2, x*y))
    let orig = vf("x^2", "x*y");
    let red = vf("x", "y");
    let gcf = parse_poly2_exact("x").unwrap().to_f64();
    let sys_gcf = CompiledSystem::compile(PiecewiseSystem::single(orig, red, gcf), comp).unwrap();
    assert!(sys_gcf.poincare_charts[0].sing_inf);

    // 3. use_original_vf = true -> odd-degree GCF flips sign, so dir stays +1 (x' = x^2 > 0)
    let orb_orig = integrate_orbit(
        &sys_gcf,
        r2_to_sphere(2.0, 0.0, comp),
        1,
        &IntParams {
            use_original_vf: true,
            ..base_params
        },
    )
    .unwrap();
    let jumps_orig: Vec<usize> = orb_orig
        .points
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, p)| (!p.connected).then_some(i))
        .collect();
    assert_eq!(
        jumps_orig.len(),
        1,
        "expected 1 jump for GCF use_original_vf=true"
    );
    let post_orig = &orb_orig.points[jumps_orig[0]..];
    assert!(
        post_orig.iter().all(|p| p.dir == 1),
        "expected flow dir = +1 after jump for original (x^2, x*y)"
    );
    let orig_xs: Vec<f64> = post_orig
        .iter()
        .filter_map(|p| p4_ode::sphere_to_r2(p.point, comp).map(|[x, _]| x))
        .collect();
    assert!(
        orig_xs.len() >= 2 && orig_xs[0] < 0.0 && orig_xs.last().unwrap() > &orig_xs[0],
        "expected orbit on x < 0 to move toward 0^- under x' = x^2"
    );

    // 4. use_original_vf = false -> ignores GCF, so dir flips to -1 (reduced x' = x < 0 on x < 0)
    let orb_red = integrate_orbit(
        &sys_gcf,
        r2_to_sphere(2.0, 0.0, comp),
        1,
        &IntParams {
            use_original_vf: false,
            ..base_params
        },
    )
    .unwrap();
    let jumps_red: Vec<usize> = orb_red
        .points
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, p)| (!p.connected).then_some(i))
        .collect();
    assert_eq!(
        jumps_red.len(),
        1,
        "expected 1 jump for GCF use_original_vf=false"
    );
    let post_red = &orb_red.points[jumps_red[0]..];
    assert!(
        post_red.iter().all(|p| p.dir == -1),
        "expected flow dir = -1 after jump for reduced (x, y)"
    );
    assert!(
        post_red.iter().any(|p| {
            p4_ode::sphere_to_r2(p.point, comp).is_some_and(|[x, _]| x > -1.0 && x < 0.0)
        }),
        "expected reduced post-jump orbit to enter R2 with -1 < x < 0"
    );
}

#[test]
fn separatrix_flips_direction_when_gcf_is_negative() {
    // Original VF: (x^2 + y^2 - 4) * (x, -y). At (0, 0), G(0, 0) = -4 < 0,
    // so the reduced unstable x-axis becomes stable in original time and vice versa.
    let p_orig = parse_poly2_exact("(x^2 + y^2 - 4)*x").unwrap().to_f64();
    let q_orig = parse_poly2_exact("(x^2 + y^2 - 4)*(-y)").unwrap().to_f64();
    let p_red = parse_poly2_exact("x").unwrap().to_f64();
    let q_red = parse_poly2_exact("-y").unwrap().to_f64();
    let gcf = parse_poly2_exact("x^2 + y^2 - 4").unwrap().to_f64();

    let comp = Compactification::Poincare { projection: -1.0 };
    let sys = CompiledSystem::compile(
        PiecewiseSystem::single(
            Vf2 {
                p: p_orig,
                q: q_orig,
            },
            Vf2 { p: p_red, q: q_red },
            gcf,
        ),
        comp,
    )
    .unwrap();

    let study_res = study_vector_field_rbig(
        &parse_poly2_exact("(x^2 + y^2 - 4)*x").unwrap(),
        &parse_poly2_exact("(x^2 + y^2 - 4)*(-y)").unwrap(),
        None,
        &StudyType::FiniteOnly,
        &StudyConfig {
            epsilon: 0.05,
            ..StudyConfig::default()
        },
    )
    .unwrap();

    let params_orig = IntParams {
        use_original_vf: true,
        max_points: 200,
        ..IntParams::default()
    };
    let mut seps_orig =
        plot_all_separatrices(&sys, &study_res.finite_singularities, &params_orig).unwrap();
    assert_eq!(seps_orig.len(), 4);
    for tr in &mut seps_orig {
        let max_r = tr
            .orbit
            .points
            .iter()
            .filter_map(|p| p4_ode::sphere_to_r2(p.point, comp))
            .map(|[x, y]| x.hypot(y))
            .fold(0.0_f64, f64::max);
        assert!(
            max_r > 0.5,
            "separatrix failed to integrate outward under G < 0 (max_r = {max_r})"
        );
        let last = p4_ode::sphere_to_r2(tr.orbit.points.last().unwrap().point, comp).unwrap();
        if last[0].abs() > last[1].abs() {
            assert!(tr.stable, "x-axis branch must be stable when G(0,0) < 0");
        } else {
            assert!(!tr.stable, "y-axis branch must be unstable when G(0,0) < 0");
        }
        let prev_len = tr.orbit.points.len();
        p4_ode::continue_separatrix(&sys, tr, &params_orig).unwrap();
        assert!(tr.orbit.points.len() > prev_len);
    }

    let params_red = IntParams {
        use_original_vf: false,
        max_points: 200,
        ..IntParams::default()
    };
    let seps_red =
        plot_all_separatrices(&sys, &study_res.finite_singularities, &params_red).unwrap();
    assert_eq!(seps_red.len(), 4);
    for tr in &seps_red {
        let last = p4_ode::sphere_to_r2(tr.orbit.points.last().unwrap().point, comp).unwrap();
        if last[0].abs() > last[1].abs() {
            assert!(!tr.stable, "x-axis branch must be unstable on reduced VF");
        } else {
            assert!(tr.stable, "y-axis branch must be stable on reduced VF");
        }
    }
}

#[test]
fn piecewise_limit_cycle_stops_at_crossing_for_accurate_return_map() {
    // Van der Pol (mu = 0.6) split across x = 0 with a strong jump in speed on x > 0 vs x < 0:
    //   x < 0: (y, 0.6*(1 - x^2)*y - x)
    //   x > 0: 2 * (y, 0.6*(1 - x^2)*y - x)
    // The geometric orbits and exact stable limit cycle (amplitude ≈ 2.0) are unchanged,
    // while the O(h) overshoot across x = 0 before our fix corrupts P(s) and Floquet multipliers.
    let p_l = parse_poly2_exact("y").unwrap().to_f64();
    let q_l = parse_poly2_exact("0.6*(1 - x^2)*y - x").unwrap().to_f64();
    let p_r = parse_poly2_exact("2*y").unwrap().to_f64();
    let q_r = parse_poly2_exact("1.2*(1 - x^2)*y - 2*x").unwrap().to_f64();
    let one = parse_poly2_exact("1").unwrap().to_f64();
    let sep = parse_poly2_exact("x").unwrap().to_f64();

    let vf_l = Vf2 {
        p: p_l.clone(),
        q: q_l.clone(),
    };
    let vf_r = Vf2 {
        p: p_r.clone(),
        q: q_r.clone(),
    };
    let pw = PiecewiseSystem {
        vector_fields: vec![vf_l.clone(), vf_r.clone()],
        reduced_fields: vec![vf_l, vf_r],
        gcf_factors: vec![one.clone(), one],
        separating_curves: vec![sep],
        vf_regions: vec![(0, vec![-1]), (1, vec![1])],
    };
    let comp = Compactification::Poincare { projection: -1.0 };
    let sys = CompiledSystem::compile(pw, comp).unwrap();
    let cfg = LimitCycleConfig {
        p0: [0.5, 0.0],
        p1: [3.2, 0.0],
        grid_samples: 18,
        tol: 1e-6,
        ..LimitCycleConfig::default()
    };
    let params = IntParams {
        h_max: 0.2,
        step_size: 0.05,
        tolerance: 1e-8,
        ..IntParams::default()
    };
    let cycles = find_limit_cycles(&sys, &cfg, &params).unwrap();
    assert_eq!(
        cycles.len(),
        1,
        "expected 1 piecewise Van der Pol cycle, got {cycles:?}"
    );
    let lc = &cycles[0];
    assert_eq!(lc.stability, CycleStability::Stable);
    assert!(
        (lc.seed_r2[0] - 2.0).abs() < 0.08,
        "expected amplitude ~2.0, got {}",
        lc.seed_r2[0]
    );
    assert!(
        lc.floquet_multiplier.is_finite() && lc.floquet_multiplier.abs() < 0.5,
        "expected well-behaved stable Floquet multiplier, got {}",
        lc.floquet_multiplier
    );
}

#[test]
fn filippov_sliding_secondary_curve_probes_past_and_exits_by_lie_derivative() {
    // 4-region system split by h1 = y and h2 = x:
    //   x < 0, y > 0 (vf 0): (1, -1)   -> pushes down onto y = 0, slides right
    //   x < 0, y < 0 (vf 1): (1,  1)   -> pushes up onto y = 0, slides right
    //   x > 0, y > 0 (vf 2): (1, -1)   -> crosses downward across y = 0
    //   x > 0, y < 0 (vf 3): (1, -1)   -> continues downward into y < 0
    let vf0 = Vf2 {
        p: parse_poly2_exact("1").unwrap().to_f64(),
        q: parse_poly2_exact("-1").unwrap().to_f64(),
    };
    let vf1 = Vf2 {
        p: parse_poly2_exact("1").unwrap().to_f64(),
        q: parse_poly2_exact("1").unwrap().to_f64(),
    };
    let vf2 = Vf2 {
        p: parse_poly2_exact("1").unwrap().to_f64(),
        q: parse_poly2_exact("-1").unwrap().to_f64(),
    };
    let vf3 = Vf2 {
        p: parse_poly2_exact("1").unwrap().to_f64(),
        q: parse_poly2_exact("-1").unwrap().to_f64(),
    };
    let one = parse_poly2_exact("1").unwrap().to_f64();
    let h1 = parse_poly2_exact("y").unwrap().to_f64();
    let h2 = parse_poly2_exact("x").unwrap().to_f64();
    let comp = Compactification::Poincare { projection: -1.0 };

    let pw_exit = PiecewiseSystem {
        vector_fields: vec![vf0.clone(), vf1.clone(), vf2.clone(), vf3.clone()],
        reduced_fields: vec![vf0.clone(), vf1.clone(), vf2, vf3],
        gcf_factors: vec![one.clone(), one.clone(), one.clone(), one.clone()],
        separating_curves: vec![h1.clone(), h2.clone()],
        vf_regions: vec![
            (0, vec![1, -1]),
            (1, vec![-1, -1]),
            (2, vec![1, 1]),
            (3, vec![-1, 1]),
        ],
    };
    let sys_exit = CompiledSystem::compile(pw_exit, comp).unwrap();
    let orb = integrate_orbit(
        &sys_exit,
        r2_to_sphere(-0.5, 0.0, comp),
        1,
        &IntParams {
            max_points: 120,
            h_max: 0.05,
            step_size: 0.02,
            ..IntParams::default()
        },
    )
    .unwrap();
    let last_r2 = p4_ode::sphere_to_r2(orb.points.last().unwrap().point, comp).unwrap();
    assert!(
        last_r2[0] > 0.1 && last_r2[1] < -0.1,
        "expected sliding trajectory to exit into y < 0 after crossing x = 0, got {last_r2:?}"
    );
    assert!(
        orb.crossings
            .iter()
            .any(|c| c.curve_index == 1 && c.to_region == 3),
        "expected secondary crossing event targeting region 3, got {:?}",
        orb.crossings
    );

    // Second test: sliding on x < 0 crosses x = 0 into a new sliding pair with vf2/vf3
    // moving faster (vx = 3), verifying adjacent regions update past x = 0.
    let vf2_s = Vf2 {
        p: parse_poly2_exact("3").unwrap().to_f64(),
        q: parse_poly2_exact("-1").unwrap().to_f64(),
    };
    let vf3_s = Vf2 {
        p: parse_poly2_exact("3").unwrap().to_f64(),
        q: parse_poly2_exact("1").unwrap().to_f64(),
    };
    let pw_slide = PiecewiseSystem {
        vector_fields: vec![vf0.clone(), vf1.clone(), vf2_s.clone(), vf3_s.clone()],
        reduced_fields: vec![vf0, vf1, vf2_s, vf3_s],
        gcf_factors: vec![one.clone(), one.clone(), one.clone(), one],
        separating_curves: vec![h1, h2],
        vf_regions: vec![
            (0, vec![1, -1]),
            (1, vec![-1, -1]),
            (2, vec![1, 1]),
            (3, vec![-1, 1]),
        ],
    };
    let sys_slide = CompiledSystem::compile(pw_slide, comp).unwrap();
    let orb_s = integrate_orbit(
        &sys_slide,
        r2_to_sphere(-0.3, 0.0, comp),
        1,
        &IntParams {
            max_points: 80,
            h_max: 0.05,
            step_size: 0.02,
            ..IntParams::default()
        },
    )
    .unwrap();
    let end_s = p4_ode::sphere_to_r2(orb_s.points.last().unwrap().point, comp).unwrap();
    assert!(
        end_s[0] > 0.5 && end_s[1].abs() < 1e-6,
        "expected continued sliding along y = 0 past x = 0, got {end_s:?}"
    );
    assert!(
        orb_s
            .crossings
            .iter()
            .any(|c| c.curve_index == 1 && c.to_region == 2),
        "expected crossing event updating to region 2, got {:?}",
        orb_s.crossings
    );
}

#[test]
fn non_elementary_blowup_separatrix_marches_to_epsilon() {
    // Non-elementary singularity (x' = x^3, y' = y^2) with slow center manifold along x-axis.
    let p_r = parse_poly2_exact("x^3").unwrap();
    let q_r = parse_poly2_exact("y^2").unwrap();
    let eps = 0.05_f64;
    let study_res = study_vector_field_rbig(
        &p_r,
        &q_r,
        None,
        &StudyType::FiniteOnly,
        &StudyConfig {
            epsilon: eps,
            ..StudyConfig::default()
        },
    )
    .unwrap();
    assert!(!study_res.finite_singularities.is_empty());

    let comp = Compactification::Poincare { projection: -1.0 };
    let sys = CompiledSystem::compile(
        PiecewiseSystem::single(
            Vf2 {
                p: p_r.to_f64(),
                q: q_r.to_f64(),
            },
            Vf2 {
                p: p_r.to_f64(),
                q: q_r.to_f64(),
            },
            parse_poly2_exact("1").unwrap().to_f64(),
        ),
        comp,
    )
    .unwrap();
    let params = IntParams {
        max_points: 120,
        ..IntParams::default()
    };
    let traces = plot_all_separatrices(&sys, &study_res.finite_singularities, &params).unwrap();
    assert!(!traces.is_empty(), "expected non-elementary blow-up traces");
    for tr in &traces {
        // The local marched segment (first 41 points) must reach ~epsilon instead of stalling at 1e-4.
        let local_end = tr.orbit.points[tr.orbit.points.len().min(41) - 1].point;
        let [lx, ly] = p4_ode::sphere_to_r2(local_end, comp).unwrap();
        let dist = lx.hypot(ly);
        assert!(
            dist >= 0.9 * eps,
            "blow-up local march stalled before epsilon: dist = {dist}, eps = {eps}"
        );
    }
}

#[test]
fn ode_validation_rejects_invalid_inputs_without_panicking() {
    // 1. Empty / mismatched PiecewiseSystem
    let empty_pw = PiecewiseSystem {
        vector_fields: Vec::new(),
        reduced_fields: Vec::new(),
        gcf_factors: Vec::new(),
        separating_curves: Vec::new(),
        vf_regions: Vec::new(),
    };
    assert!(empty_pw.eval_r2(0.0, 0.0, 0, true)[0].is_nan());
    assert_eq!(empty_pw.eval_gcf(0.0, 0.0, 0), 1.0);
    assert!(matches!(
        CompiledSystem::compile(empty_pw, Compactification::Poincare { projection: -1.0 }),
        Err(OdeError::InvalidInput(_))
    ));

    let vf = Vf2 {
        p: parse_poly2_exact("x").unwrap().to_f64(),
        q: parse_poly2_exact("y").unwrap().to_f64(),
    };
    let one = parse_poly2_exact("1").unwrap().to_f64();
    let mismatched = PiecewiseSystem {
        vector_fields: vec![vf.clone()],
        reduced_fields: Vec::new(),
        gcf_factors: vec![one.clone()],
        separating_curves: Vec::new(),
        vf_regions: Vec::new(),
    };
    assert!(matches!(
        CompiledSystem::compile(mismatched, Compactification::Poincare { projection: -1.0 }),
        Err(OdeError::InvalidInput(_))
    ));

    // 2. Zero PL weights (p == 0 or q == 0) must not underflow
    let single = PiecewiseSystem::single(vf.clone(), vf, one);
    assert!(matches!(
        CompiledSystem::compile(
            single.clone(),
            Compactification::PoincareLyapunov { p: 0, q: 1 }
        ),
        Err(OdeError::InvalidInput(_))
    ));
    let _ = r2_to_plsphere(10.0, 10.0, 0, 1);
    assert!(matches!(
        p4_ode::chart_to_sphere(
            0.0,
            0.0,
            ChartKind::U1,
            Compactification::PoincareLyapunov { p: 1, q: 0 }
        ),
        Err(OdeError::InvalidInput(_))
    ));

    // 3. Inverted or NaN IntParams must return Err(InvalidInput), never panic in clamp()
    let comp = Compactification::Poincare { projection: -1.0 };
    let sys = CompiledSystem::compile(single, comp).unwrap();
    let bad_inverted = IntParams {
        h_min: 1.0,
        h_max: 0.1,
        ..IntParams::default()
    };
    let bad_nan = IntParams {
        tolerance: f64::NAN,
        ..IntParams::default()
    };
    assert!(matches!(
        integrate_orbit(&sys, r2_to_sphere(1.0, 0.0, comp), 1, &bad_inverted),
        Err(OdeError::InvalidInput(_))
    ));
    assert!(matches!(
        integrate_orbit(&sys, r2_to_sphere(1.0, 0.0, comp), 1, &bad_nan),
        Err(OdeError::InvalidInput(_))
    ));
    assert!(matches!(
        find_limit_cycles(&sys, &LimitCycleConfig::default(), &bad_inverted),
        Err(OdeError::InvalidInput(_))
    ));
}

#[test]
fn chart_projections_avoid_overflow_and_preserve_pl_relative_accuracy() {
    let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;

    let p = p4_ode::r2_to_psphere(1e200, 1e200);
    assert!(p.iter().all(|v| v.is_finite()));
    assert!((p[0] - inv_sqrt2).abs() < 1e-12);
    assert!((p[1] - inv_sqrt2).abs() < 1e-12);
    assert_eq!(p[2], 1.0 / 1.0_f64.hypot(1e200_f64.hypot(1e200)));

    for proj in [
        p4_ode::charts::u1_to_psphere(1e200, 1e200),
        p4_ode::charts::v1_to_psphere(1e200, 1e200),
        p4_ode::charts::u2_to_psphere(1e200, 1e200),
        p4_ode::charts::v2_to_psphere(1e200, 1e200),
    ] {
        assert!(proj.iter().all(|v| v.is_finite()));
        let n = (proj[0] * proj[0] + proj[1] * proj[1] + proj[2] * proj[2]).sqrt();
        assert!((n - 1.0).abs() < 1e-12, "unit norm violated: {n}");
    }

    // Extreme PL (1, 2) point where absolute 1e-14 tol fails completely
    let (x, y) = (1e20_f64, 1e40_f64);
    let p4_ode::SpherePoint::PlCylinder { r, .. } = r2_to_plsphere(x, y, 1, 2) else {
        panic!("expected PlCylinder");
    };
    assert!(r.is_finite() && r > 0.0);
    let res = (x * r).powi(2) + (y * r * r).powi(2) - 1.0;
    assert!(res.abs() < 1e-12, "PL residual too large: {res}");

    let p4_ode::SpherePoint::PlCylinder { r: r_axis, .. } = r2_to_plsphere(1e16, 0.0, 1, 2) else {
        panic!("expected PlCylinder on x-axis");
    };
    let rel_err = (r_axis - 1e-16).abs() / 1e-16;
    assert!(rel_err < 1e-12, "PL relative error too large: {rel_err}");
}

#[test]
fn exact_boundary_crossing_nudges_into_outgoing_region_without_duplicates() {
    let f = Vf2 {
        p: parse_poly2_exact("1").unwrap().to_f64(),
        q: Poly2::zero(),
    };
    let sep = parse_poly2_exact("x").unwrap().to_f64();
    let pw = PiecewiseSystem {
        vector_fields: vec![f.clone(), f.clone()],
        reduced_fields: vec![f.clone(), f],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![sep],
        vf_regions: vec![(0, vec![-1]), (1, vec![1])],
    };
    let comp = Compactification::Poincare { projection: -1.0 };
    let sys = CompiledSystem::compile(pw, comp).unwrap();
    let params = IntParams {
        h_min: 0.5,
        h_max: 0.5,
        step_size: 0.5,
        max_points: 10,
        ..IntParams::default()
    };
    // First step from (-0.5, 0) with h = 0.5 lands exactly on x = 0 (alpha == 1.0)
    let orb = integrate_orbit(&sys, r2_to_sphere(-0.5, 0.0, comp), 1, &params).unwrap();
    assert_eq!(
        orb.crossings.len(),
        1,
        "expected exactly 1 crossing event, got {:?}",
        orb.crossings
    );
    let last_r2 = p4_ode::sphere_to_r2(orb.points.last().unwrap().point, comp).unwrap();
    assert!(
        last_r2[0] > 0.5,
        "expected orbit to continue into x > 0 after exact boundary hit, got {last_r2:?}"
    );
}

#[test]
fn tightly_curved_sliding_manifold_does_not_falsely_hit_pseudo_equilibrium() {
    // Circle r = 0.1 with attracting sliding flow f_S = (-y, x) (constant speed 0.1, no pseudo-eq).
    let f_pos = Vf2 {
        p: parse_poly2_exact("-x - y").unwrap().to_f64(),
        q: parse_poly2_exact("-y + x").unwrap().to_f64(),
    };
    let f_neg = Vf2 {
        p: parse_poly2_exact("x - y").unwrap().to_f64(),
        q: parse_poly2_exact("y + x").unwrap().to_f64(),
    };
    let circle = parse_poly2_exact("x^2 + y^2 - 1/100").unwrap().to_f64();
    let pw = PiecewiseSystem {
        vector_fields: vec![f_neg.clone(), f_pos.clone()],
        reduced_fields: vec![f_neg, f_pos],
        gcf_factors: vec![Poly2::from_scalar(1.0), Poly2::from_scalar(1.0)],
        separating_curves: vec![circle],
        vf_regions: vec![(0, vec![-1]), (1, vec![1])],
    };
    let comp = Compactification::Poincare { projection: -1.0 };
    let sys = CompiledSystem::compile(pw, comp).unwrap();
    let params = IntParams {
        h_min: 1e-4,
        h_max: 0.5,
        step_size: 0.5,
        tolerance: 1e-6,
        max_points: 40,
        ..IntParams::default()
    };
    let orb = integrate_orbit(&sys, r2_to_sphere(0.12, 0.0, comp), 1, &params).unwrap();
    assert_ne!(
        orb.stop_reason,
        StopReason::HitPseudoEquilibrium,
        "regular circular sliding manifold falsely halted as pseudo-equilibrium"
    );
    assert!(
        orb.points.len() >= 10,
        "expected orbit to circulate smoothly around the manifold, got {} points",
        orb.points.len()
    );
}

#[test]
fn strongly_repelling_limit_cycle_uses_backward_floquet_fallback() {
    // r' = 2*r*(r^2 - 1), theta' = 1 => unstable cycle at r = 1 with mu = exp(8*pi) ~ 8.2e10.
    // Forward perturbations escape before returning; backward returns pin down mu > 1.
    let f = Vf2 {
        p: parse_poly2_exact("-y + 2*x*(x^2 + y^2 - 1)")
            .unwrap()
            .to_f64(),
        q: parse_poly2_exact("x + 2*y*(x^2 + y^2 - 1)")
            .unwrap()
            .to_f64(),
    };
    let comp = Compactification::Poincare { projection: -1.0 };
    let sys = CompiledSystem::compile(
        PiecewiseSystem::single(f.clone(), f, Poly2::from_scalar(1.0)),
        comp,
    )
    .unwrap();
    let cfg = LimitCycleConfig {
        p0: [0.5, 0.0],
        p1: [1.5, 0.0],
        grid_samples: 8,
        ..LimitCycleConfig::default()
    };
    let res = p4_ode::inspect_limit_cycles(&sys, &cfg, &IntParams::default()).unwrap();
    assert_eq!(res.cycles.len(), 1, "expected exactly 1 cycle at r = 1");
    let lc = &res.cycles[0];
    assert_eq!(lc.stability, p4_ode::CycleStability::Unstable);
    assert!(
        lc.floquet_multiplier.abs() > 1.0,
        "expected |mu| > 1, got {}",
        lc.floquet_multiplier
    );
    assert!(
        lc.orbit.points.iter().all(|pt| {
            p4_ode::sphere_to_r2(pt.point, comp)
                .is_some_and(|[x, y]| (x.hypot(y) - 1.0).abs() < 0.05)
        }),
        "expected traced orbit of repelling cycle to stay near r = 1"
    );
}

#[test]
fn single_separatrix_branch_enumeration_override_and_validation() {
    let p = parse_poly2_exact("x").unwrap();
    let q = parse_poly2_exact("-y + x^2").unwrap();
    let study = study_vector_field_rbig(
        &p,
        &q,
        None,
        &StudyType::FiniteOnly,
        &StudyConfig::default(),
    )
    .unwrap();
    let sing = &study.finite_singularities[0];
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

    let branches = p4_ode::list_singularity_branches(&sys, sing, true);
    assert_eq!(branches.len(), 4);
    for (i, b) in branches.iter().enumerate() {
        assert_eq!(b.branch_index, i);
        assert_eq!(b.source, p4_ode::SeparatrixSource::Hyperbolic);
        assert_eq!(b.chart, ChartKind::R2);
    }

    let params = IntParams {
        max_points: 60,
        h_max: 0.05,
        ..IntParams::default()
    };
    let mut tr_default = p4_ode::plot_single_separatrix(&sys, sing, 0, None, &params).unwrap();
    assert_eq!(tr_default.branch_index, Some(0));
    assert!((tr_default.epsilon - branches[0].default_epsilon).abs() < 1e-12);
    let len_before = tr_default.orbit.points.len();
    p4_ode::continue_separatrix(&sys, &mut tr_default, &params).unwrap();
    assert_eq!(
        tr_default.orbit.points.len(),
        len_before + params.max_points
    );

    let tr_override = p4_ode::plot_single_separatrix(&sys, sing, 0, Some(0.15), &params).unwrap();
    assert!((tr_override.epsilon - 0.15).abs() < 1e-12);
    assert_eq!(tr_override.branch_index, Some(0));

    // Validation guards
    assert!(p4_ode::plot_single_separatrix(&sys, sing, 99, None, &params).is_err());
    assert!(p4_ode::plot_single_separatrix(&sys, sing, 0, Some(0.0), &params).is_err());
    assert!(p4_ode::plot_single_separatrix(&sys, sing, 0, Some(-0.1), &params).is_err());
    assert!(p4_ode::plot_single_separatrix(&sys, sing, 0, Some(f64::NAN), &params).is_err());
    assert!(p4_ode::plot_single_separatrix(&sys, sing, 0, Some(f64::INFINITY), &params).is_err());
}
