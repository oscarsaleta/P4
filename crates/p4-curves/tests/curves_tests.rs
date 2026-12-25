use p4_curves::{
    find_singular_points_f64, isocline_poly, trace_implicit_f64, trace_implicit_rbig,
    trace_poly_bundle_rbig, CurvesError, SingularPointKind, TraceConfig,
};
use p4_poly::parser::parse_poly2_exact;
use p4_poly::RBig;

fn assert_residuals_small(lines: &[Vec<[f64; 2]>], f: &p4_poly::Poly2<f64>, tol: f64, label: &str) {
    let total: usize = lines.iter().map(Vec::len).sum();
    assert!(total >= 4, "{label}: expected non-empty trace, got {total}");
    let fx = f.partial_x();
    let fy = f.partial_y();
    for line in lines {
        for &[x, y] in line {
            let grad = fx.eval(&x, &y).hypot(fy.eval(&x, &y));
            if grad > 0.05 {
                let r = f.eval(&x, &y).abs();
                assert!(
                    r < tol,
                    "{label}: point ({x}, {y}) has residual {r:e} >= {tol:e} (grad={grad:e})"
                );
            }
        }
    }
}

#[test]
fn traces_circle_line_cusp_and_lemniscate() {
    let cfg = TraceConfig::with_bounds(-2.0, 2.0, -2.0, 2.0);

    for (name, expr) in [
        ("circle", "x^2 + y^2 - 1"),
        ("line", "x - 2*y + 0.5"),
        ("cusp", "y^2 - x^3"),
        ("lemniscate", "(x^2 + y^2)^2 - 2*(x^2 - y^2)"),
    ] {
        let f = parse_poly2_exact(expr).unwrap().to_f64();
        let lines = trace_implicit_f64(&f, &cfg).unwrap();
        assert_residuals_small(&lines, &f, 1e-6, name);
    }
}

#[test]
fn repeated_factor_even_multiplicity_traces_via_square_free() {
    let f = parse_poly2_exact("(x - y)^2").unwrap();
    let cfg = TraceConfig::with_bounds(-1.5, 1.5, -1.5, 1.5);
    let lines = trace_implicit_rbig(&f, &cfg).unwrap();
    let sqf_f = parse_poly2_exact("x - y").unwrap().to_f64();
    assert_residuals_small(&lines, &sqf_f, 1e-6, "repeated_factor");
}

#[test]
fn isoclines_bundle_and_config_validation() {
    let p = parse_poly2_exact("y").unwrap();
    let q = parse_poly2_exact("-x - x^3").unwrap();
    assert_eq!(isocline_poly(&p, &q, None), p);
    assert_eq!(isocline_poly(&p, &q, Some(RBig::ZERO)), q);
    assert_eq!(
        isocline_poly(&p, &q, Some(RBig::ONE)),
        parse_poly2_exact("-x - x^3 - y").unwrap()
    );

    // Use x^2 - y^2 - 1 (reaches infinity in U1 and on the PL cylinder)
    let hyp = parse_poly2_exact("x^2 - y^2 - 1").unwrap();
    let bundle =
        trace_poly_bundle_rbig(&hyp, 1, 2, &TraceConfig::with_bounds(-2.0, 2.0, -2.0, 2.0))
            .unwrap();
    assert!(!bundle.r2.is_empty());
    assert!(!bundle.u1.is_empty());
    assert!(!bundle.cylinder.is_empty());

    let circle = parse_poly2_exact("x^2 + y^2 - 1").unwrap();
    let bad = TraceConfig {
        x_min: 1.0,
        x_max: -1.0,
        ..TraceConfig::default()
    };
    assert!(matches!(
        trace_implicit_f64(&circle.to_f64(), &bad),
        Err(CurvesError::InvalidConfig(_))
    ));

    let too_deep = TraceConfig {
        initial_depth: 9,
        max_depth: 10,
        ..TraceConfig::default()
    };
    assert!(matches!(
        trace_implicit_f64(&circle.to_f64(), &too_deep),
        Err(CurvesError::InvalidConfig(_))
    ));
}

#[test]
fn small_rational_circle_and_even_multiplicity_pl_cylinder() {
    let small = parse_poly2_exact("(x - 3/10)^2 + (y - 3/10)^2 - 1/25").unwrap();
    let cfg = TraceConfig::with_bounds(-5.0, 5.0, -5.0, 5.0);
    let lines = trace_implicit_rbig(&small, &cfg).unwrap();
    assert_residuals_small(&lines, &small.to_f64(), 1e-5, "small_rational_circle");

    let even_line = parse_poly2_exact("(x - y)^2").unwrap();
    let bundle = trace_poly_bundle_rbig(
        &even_line,
        1,
        2,
        &TraceConfig::with_bounds(-2.0, 2.0, -2.0, 2.0),
    )
    .unwrap();
    assert!(
        !bundle.cylinder.is_empty(),
        "even-multiplicity PL curve must trace on cylinder after square-free decomposition"
    );
}

#[test]
fn singular_branch_following_lemniscate_and_crossing_lines() {
    let cfg = TraceConfig::with_bounds(-2.0, 2.0, -2.0, 2.0);

    // 1. Crossing lines x^2 - y^2 = 0 -> 2 continuous diagonal lines through (0, 0)
    let lines_f = parse_poly2_exact("x^2 - y^2").unwrap().to_f64();
    let sings = find_singular_points_f64(&lines_f, &cfg).unwrap();
    assert_eq!(sings.len(), 1);
    assert_eq!(sings[0].kind, SingularPointKind::Node);
    assert!(sings[0].pos[0].hypot(sings[0].pos[1]) < 1e-6);

    let polys = trace_implicit_f64(&lines_f, &cfg).unwrap();
    assert_residuals_small(&polys, &lines_f, 1e-6, "crossing_lines");
    // Expect two continuous diagonal lines connecting opposite quadrants across (0, 0)
    let has_pos_diag = polys.iter().any(|pl| {
        pl.iter().any(|&[x, y]| x < -1.0 && y < -1.0)
            && pl.iter().any(|&[x, y]| x > 1.0 && y > 1.0)
            && pl.iter().any(|&[x, y]| x.hypot(y) < 1e-3)
    });
    let has_neg_diag = polys.iter().any(|pl| {
        pl.iter().any(|&[x, y]| x < -1.0 && y > 1.0)
            && pl.iter().any(|&[x, y]| x > 1.0 && y < -1.0)
            && pl.iter().any(|&[x, y]| x.hypot(y) < 1e-3)
    });
    assert!(
        has_pos_diag && has_neg_diag,
        "expected continuous diagonal lines across (0, 0), got {} polylines",
        polys.len()
    );

    // 2. Lemniscate (x^2 + y^2)^2 - 2*(x^2 - y^2) = 0 passes cleanly through (0, 0)
    let lem = parse_poly2_exact("(x^2 + y^2)^2 - 2*(x^2 - y^2)")
        .unwrap()
        .to_f64();
    let lem_sings = find_singular_points_f64(&lem, &cfg).unwrap();
    assert_eq!(lem_sings.len(), 1);
    assert_eq!(lem_sings[0].kind, SingularPointKind::Node);
    let lem_polys = trace_implicit_f64(&lem, &cfg).unwrap();
    assert_residuals_small(&lem_polys, &lem, 1e-6, "lemniscate_node");
    assert!(
        lem_polys
            .iter()
            .any(|pl| pl.iter().any(|&[x, y]| x.hypot(y) < 1e-3)),
        "lemniscate must pass continuously through (0, 0)"
    );
}

#[test]
fn singular_branch_following_nodal_cubic_cusp_and_tacnode() {
    let cfg = TraceConfig::with_bounds(-2.0, 2.0, -2.0, 2.0);

    // 1. Nodal cubic: y^2 - x^2*(x + 1) = 0
    let nodal = parse_poly2_exact("y^2 - x^2*(x + 1)").unwrap().to_f64();
    let n_sings = find_singular_points_f64(&nodal, &cfg).unwrap();
    assert_eq!(n_sings.len(), 1);
    assert_eq!(n_sings[0].kind, SingularPointKind::Node);
    let n_polys = trace_implicit_f64(&nodal, &cfg).unwrap();
    assert_residuals_small(&n_polys, &nodal, 1e-6, "nodal_cubic");
    assert!(n_polys
        .iter()
        .any(|pl| pl.iter().any(|&[x, y]| x.hypot(y) < 1e-3)));

    // 2. Cusp: y^2 - x^3 = 0 -> single connected polyline spanning both y > 0 and y < 0 wings
    let cusp = parse_poly2_exact("y^2 - x^3").unwrap().to_f64();
    let c_sings = find_singular_points_f64(&cusp, &cfg).unwrap();
    assert_eq!(c_sings.len(), 1);
    assert_eq!(c_sings[0].kind, SingularPointKind::Cusp);
    let c_polys = trace_implicit_f64(&cusp, &cfg).unwrap();
    assert_residuals_small(&c_polys, &cusp, 1e-6, "cusp_branch");
    assert!(
        c_polys.iter().any(|pl| {
            pl.iter().any(|&[x, y]| x.hypot(y) < 1e-3)
                && pl.iter().any(|&[x, y]| x > 0.5 && y > 0.3)
                && pl.iter().any(|&[x, y]| x > 0.5 && y < -0.3)
        }),
        "cusp wings must join continuously at (0, 0)"
    );

    // 3. Tacnode: y^2 - x^4 = 0 -> two smooth parabolas y = +x^2 and y = -x^2 preserving sign of y
    let tac = parse_poly2_exact("y^2 - x^4").unwrap().to_f64();
    let t_sings = find_singular_points_f64(&tac, &cfg).unwrap();
    assert_eq!(t_sings.len(), 1);
    assert_eq!(t_sings[0].kind, SingularPointKind::Tacnode);
    let t_polys = trace_implicit_f64(&tac, &cfg).unwrap();
    assert_residuals_small(&t_polys, &tac, 1e-5, "tacnode");
    let has_upper = t_polys.iter().any(|pl| {
        pl.iter().any(|&[x, _]| x < -0.5)
            && pl.iter().any(|&[x, _]| x > 0.5)
            && pl.iter().any(|&[x, y]| x.hypot(y) < 1e-3)
            && pl.iter().all(|&[_, y]| y >= -1e-4)
    });
    let has_lower = t_polys.iter().any(|pl| {
        pl.iter().any(|&[x, _]| x < -0.5)
            && pl.iter().any(|&[x, _]| x > 0.5)
            && pl.iter().any(|&[x, y]| x.hypot(y) < 1e-3)
            && pl.iter().all(|&[_, y]| y <= 1e-4)
    });
    assert!(
        has_upper && has_lower,
        "expected two smooth parabolas preserving sign of y across tacnode (0, 0)"
    );
}
