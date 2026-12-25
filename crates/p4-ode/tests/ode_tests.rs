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
    assert_eq!(orbit.stop_reason, StopReason::HitSliding);
    assert_eq!(orbit.crossings.len(), 1);
    assert!((orbit.crossings[0].point[0] - 1.0).abs() < 1e-7);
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
