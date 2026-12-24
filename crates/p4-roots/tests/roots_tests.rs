use p4_poly::parser::parse_poly2_exact;
use p4_poly::{MpFloat, Poly1, RBig, RealScalar};
use p4_roots::{
    isolate_real_roots_rbig, real_roots_aberth_f64, real_roots_aberth_mpf, solve_bivariate_mpf,
    solve_bivariate_rbig, RealPoint, RealRoot, RootsError,
};

fn rat(n: i64, d: u64) -> RBig {
    RBig::from_parts(n.into(), d.into())
}

#[test]
fn univariate_exact_rational_irrational_and_multiple_roots() {
    // (x - 1/3)^2 * (x + 2) * (x^2 - 2) * x
    let x = Poly1::from_dense(vec![RBig::ZERO, RBig::ONE]);
    let f = x
        .sub_ref(&Poly1::from_scalar(rat(1, 3)))
        .pow(2, &RBig::ZERO)
        .mul_ref(&x.add_ref(&Poly1::from_scalar(RBig::from(2))))
        .mul_ref(
            &x.pow(2, &RBig::ZERO)
                .sub_ref(&Poly1::from_scalar(RBig::from(2))),
        )
        .mul_ref(&x);

    let roots = isolate_real_roots_rbig(&f, 40).unwrap();
    assert_eq!(
        roots.len(),
        5,
        "expected 5 distinct real roots, got {roots:?}"
    );

    // Ascending order: -2, -sqrt(2), 0, 1/3 (mult 2), +sqrt(2)
    assert_eq!(
        roots[0],
        RealRoot::Exact {
            value: RBig::from(-2),
            multiplicity: 1
        }
    );
    assert!(!roots[1].is_exact());
    assert!((roots[1].to_f64() + std::f64::consts::SQRT_2).abs() < 1e-14);
    assert_eq!(roots[1].multiplicity(), 1);
    assert_eq!(
        roots[2],
        RealRoot::Exact {
            value: RBig::ZERO,
            multiplicity: 1
        }
    );
    assert_eq!(
        roots[3],
        RealRoot::Exact {
            value: rat(1, 3),
            multiplicity: 2
        }
    );
    assert!(!roots[4].is_exact());
    let s2 = roots[4].to_mpf(40);
    let err = s2.mul_ref(&s2).sub_ref(&MpFloat::from_i64(2, 40)).abs();
    assert!(err < MpFloat::parse_decimal("1e-35", 40).unwrap());
}

#[test]
fn univariate_root_near_zero_and_no_real_roots() {
    // x - 1e-20
    let tiny = Poly1::from_dense(vec![
        RBig::from_parts((-1i64).into(), 100_000_000_000_000_000_000u128.into()),
        RBig::ONE,
    ]);
    let rs = isolate_real_roots_rbig(&tiny, 40).unwrap();
    assert_eq!(rs.len(), 1);
    assert!(rs[0].is_exact());

    // x^2 + 1 has no real roots
    let none = Poly1::from_dense(vec![RBig::ONE, RBig::ZERO, RBig::ONE]);
    assert!(isolate_real_roots_rbig(&none, 30).unwrap().is_empty());
}

#[test]
fn aberth_ehrlich_f64_and_mpf() {
    // (x^2 - 2)(x^2 + 1)(x - 3)
    let p_f = Poly1::from_dense(vec![-6.0, 2.0, 3.0, -1.0])
        .mul_ref(&Poly1::from_dense(vec![1.0, 0.0, 1.0]));
    let r_f = real_roots_aberth_f64(&p_f, 1e-8, 1e-8).unwrap();
    assert_eq!(r_f.len(), 3);
    assert!((r_f[0] + std::f64::consts::SQRT_2).abs() < 1e-12);
    assert!((r_f[1] - std::f64::consts::SQRT_2).abs() < 1e-12);
    assert!((r_f[2] - 3.0).abs() < 1e-12);

    let prec = 50;
    let p_m = Poly1::from_dense(vec![
        MpFloat::from_i64(-2, prec),
        MpFloat::zero(prec),
        MpFloat::from_i64(1, prec),
    ])
    .mul_ref(&Poly1::from_dense(vec![
        MpFloat::from_i64(1, prec),
        MpFloat::zero(prec),
        MpFloat::from_i64(1, prec),
    ]));
    let tol = MpFloat::parse_decimal("1e-30", prec).unwrap();
    let r_m = real_roots_aberth_mpf(&p_m, &tol, &tol).unwrap();
    assert_eq!(r_m.len(), 2);
    let err = r_m[1]
        .mul_ref(&r_m[1])
        .sub_ref(&MpFloat::from_i64(2, prec))
        .abs();
    assert!(err < MpFloat::parse_decimal("1e-40", prec).unwrap());
}

#[test]
fn bivariate_exact_irrational_and_degree4() {
    // Circle x^2 + y^2 - 1 = 0 and line y - x = 0 -> (+/- sqrt(2)/2, +/- sqrt(2)/2)
    let c = parse_poly2_exact("x^2 + y^2 - 1").unwrap();
    let l = parse_poly2_exact("y - x").unwrap();
    let pts = solve_bivariate_rbig(&c, &l, 12, 50).unwrap();
    assert_eq!(pts.len(), 2);
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let (x0, y0) = pts[0].to_f64();
    let (x1, y1) = pts[1].to_f64();
    assert!((x0 + s).abs() < 1e-12 && (y0 + s).abs() < 1e-12);
    assert!((x1 - s).abs() < 1e-12 && (y1 - s).abs() < 1e-12);

    // Vertically aligned roots: x^2 + y^2 - 1 = 0 and x = 0 -> (0, -1), (0, 1) exact
    let x_eq = parse_poly2_exact("x").unwrap();
    let vpts = solve_bivariate_rbig(&c, &x_eq, 12, 50).unwrap();
    assert_eq!(
        vpts,
        vec![
            RealPoint::Exact {
                x: RBig::ZERO,
                y: RBig::from(-1)
            },
            RealPoint::Exact {
                x: RBig::ZERO,
                y: RBig::ONE
            },
        ]
    );

    // Degree-4 system: x^4 + y^4 - 17 = 0 and x^2 - y^2 - 15 = 0
    // => (x^2, y^2) = (16, 1) -> 4 exact rational solutions (+/-4, +/-1)?
    // Wait: 16^2 + 1^2 = 257 != 17; use x^4 + y^4 - 17 = 0 and x^2 - y^2 - 3 = 0 -> (4, 1)
    let d4a = parse_poly2_exact("x^4 + y^4 - 17").unwrap();
    let d4b = parse_poly2_exact("x^2 - y^2 - 3").unwrap();
    let d4_pts = solve_bivariate_rbig(&d4a, &d4b, 12, 50).unwrap();
    assert_eq!(d4_pts.len(), 4);
    for (sx, sy) in [(-2, -1), (-2, 1), (2, -1), (2, 1)] {
        assert!(d4_pts.contains(&RealPoint::Exact {
            x: RBig::from(sx),
            y: RBig::from(sy),
        }));
    }

    // Two vertically aligned points with general shear:
    // (x - 1)^2 + y^2 - 1 = 0 and (x - 1)^2 - 1/2 = 0 (already handled)
    // Non-constant common factor => InfinitelyManySolutions
    let shared = parse_poly2_exact("(x - y)*(x + 1)").unwrap();
    let shared2 = parse_poly2_exact("(x - y)*(y - 2)").unwrap();
    assert!(matches!(
        solve_bivariate_rbig(&shared, &shared2, 8, 40),
        Err(RootsError::InfinitelyManySolutions(_))
    ));
}

#[test]
fn bivariate_mpf_solver_matches_exact() {
    let prec = 50;
    let p = parse_poly2_exact("x^2 + y^2 - 2").unwrap().to_mpf(prec);
    let q = parse_poly2_exact("x - y").unwrap().to_mpf(prec);
    let pts = solve_bivariate_mpf(&p, &q, 10, prec).unwrap();
    assert_eq!(pts.len(), 2);
    let (x0, y0) = pts[0].to_f64();
    let (x1, y1) = pts[1].to_f64();
    assert!((x0 + 1.0).abs() < 1e-10 && (y0 + 1.0).abs() < 1e-10);
    assert!((x1 - 1.0).abs() < 1e-10 && (y1 - 1.0).abs() < 1e-10);
}
