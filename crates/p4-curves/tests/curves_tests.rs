use p4_curves::{
    isocline_poly, trace_implicit_f64, trace_implicit_rbig, trace_poly_bundle_rbig, CurvesError,
    TraceConfig,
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
