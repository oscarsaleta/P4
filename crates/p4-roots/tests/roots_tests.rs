use p4_poly::parser::parse_poly2_exact;
use p4_poly::{MpFloat, Poly1, RBig, RealScalar};
use p4_roots::{
    compute_rur_rbig, eval_poly2_interval, isolate_real_roots_rbig, real_roots_aberth_f64,
    real_roots_aberth_mpf, solve_bivariate_krawczyk, solve_bivariate_mpf, solve_bivariate_rbig,
    solve_bivariate_rur_rbig, Interval, KrawczykConfig, RealPoint, RealRoot, RootsError,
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

#[test]
fn interval_arithmetic_outward_rounding_and_enclosure() {
    // Subnormal rounding across zero
    let neg_tiny = -f64::from_bits(1);
    assert!(p4_roots::next_down_f64(neg_tiny) < neg_tiny);
    assert_eq!(p4_roots::next_up_f64(neg_tiny), 0.0);

    // 1/3 is enclosed strictly between lo and hi
    let one_third = Interval::enclose(1.0 / 3.0);
    assert!(one_third.lo < 1.0 / 3.0 && one_third.hi > 1.0 / 3.0);

    // Negative-crossing product contains exact endpoints
    let a = Interval::new(-2.0, 3.0);
    let b = Interval::new(-4.0, 1.0);
    let prod = a * b;
    assert!(prod.lo <= -12.0 && prod.hi >= 6.0);

    // Even power of interval containing zero has lo == 0
    let sq = Interval::new(-2.0, 1.5).pow_usize(2);
    assert_eq!(sq.lo, 0.0);
    assert!(sq.hi >= 4.0);

    // Horner polynomial enclosure contains true point evaluations
    let p = parse_poly2_exact("x^3 - 2*x*y + y^2 - 1").unwrap().to_f64();
    let ix = Interval::new(-0.5, 1.2);
    let iy = Interval::new(-1.0, 0.8);
    let enc = eval_poly2_interval(&p, ix, iy);
    for x in [-0.5, 0.0, 0.7, 1.2] {
        for y in [-1.0, -0.2, 0.3, 0.8] {
            let v = p.eval(&x, &y);
            assert!(
                v >= enc.lo && v <= enc.hi,
                "value {v} outside enclosure [{}, {}]",
                enc.lo,
                enc.hi
            );
        }
    }
}

#[test]
fn krawczyk_certifies_degree_4_to_7_systems() {
    // Degree 4: x^4 + y^4 - 17 = 0, x^2 - y^2 - 3 = 0 -> 4 exact roots (±2, ±1)
    let p4 = parse_poly2_exact("x^4 + y^4 - 17").unwrap().to_f64();
    let q4 = parse_poly2_exact("x^2 - y^2 - 3").unwrap().to_f64();
    let cfg4 = KrawczykConfig {
        x_min: -5.0,
        x_max: 5.0,
        y_min: -5.0,
        y_max: 5.0,
        tol: 1e-12,
        ..KrawczykConfig::default()
    };
    let r4 = solve_bivariate_krawczyk(&p4, &q4, &cfg4).unwrap();
    assert_eq!(r4.len(), 4, "expected 4 roots for deg-4, got {r4:?}");
    for root in &r4 {
        assert!(root.certified_unique, "expected certified unique: {root:?}");
        assert!(root.residual < 1e-11);
    }

    // Degree 5: (x^2 + y^2 - 1)*(x^3 - x - y) -> solve with y - 0.3*x - 0.1 = 0
    // Intersects circle (2 roots) and cubic x^3 - 1.3*x - 0.1 = 0 (3 real roots) -> 5 simple roots
    let p5 = parse_poly2_exact("(x^2 + y^2 - 1)*(x^3 - x - y)")
        .unwrap()
        .to_f64();
    let q5 = parse_poly2_exact("y - 3/10*x - 1/10").unwrap().to_f64();
    let cfg5 = KrawczykConfig {
        x_min: -2.0,
        x_max: 2.0,
        y_min: -2.0,
        y_max: 2.0,
        tol: 1e-12,
        ..KrawczykConfig::default()
    };
    let r5 = solve_bivariate_krawczyk(&p5, &q5, &cfg5).unwrap();
    assert_eq!(r5.len(), 5, "expected 5 roots for deg-5, got {r5:?}");
    for root in &r5 {
        assert!(root.certified_unique, "expected certified unique: {root:?}");
        assert!(root.residual < 1e-11);
    }

    // Degree 6: (x^2 + y^2 - 4)*(x^2 - y^2 - 1)*(y - 0.5)
    // Wait: make both equations smooth non-factorized high-degree:
    //   p6 = x^6 + y^6 - 65 -> on line y = x/2: (65/64) x^6 = 65 => x^6 = 64 => x = ±2, y = ±1 (2 real roots)
    let p6 = parse_poly2_exact("x^6 + y^6 - 65").unwrap().to_f64();
    let q6 = parse_poly2_exact("x - 2*y").unwrap().to_f64();
    let r6 = solve_bivariate_krawczyk(&p6, &q6, &cfg4).unwrap();
    assert_eq!(r6.len(), 2, "expected 2 roots for deg-6, got {r6:?}");
    for root in &r6 {
        assert!(root.certified_unique);
        assert!(root.residual < 1e-11);
    }

    // Degree 7: y - (x^7 - 14*x^5 + 49*x^3 - 36*x)/36 = 0 and y = 0
    // Exact roots: x ∈ {-3, -2, -1, 0, 1, 2, 3}, y = 0 (7 roots!)
    let p7 = parse_poly2_exact("36*y - x*(x^2 - 1)*(x^2 - 4)*(x^2 - 9)")
        .unwrap()
        .to_f64();
    let q7 = parse_poly2_exact("y - 1/100*x").unwrap().to_f64();
    let r7 = solve_bivariate_krawczyk(&p7, &q7, &cfg4).unwrap();
    assert_eq!(r7.len(), 7, "expected 7 roots for deg-7, got {r7:?}");
    for root in &r7 {
        assert!(root.certified_unique, "expected certified unique: {root:?}");
        assert!(root.residual < 1e-10);
    }
}

#[test]
fn rur_exact_algebraic_identity_and_solver_parity() {
    let cases = [
        ("x^2 + y^2 - 1", "y - x"),
        ("x^2 + y^2 - 1", "x^2 - y"),
        ("x^4 + y^4 - 17", "x^2 - y^2 - 3"),
    ];
    for (p_str, q_str) in cases {
        let p = parse_poly2_exact(p_str).unwrap();
        let q = parse_poly2_exact(q_str).unwrap();
        let comps = compute_rur_rbig(&p, &q)
            .unwrap()
            .expect("expected exact RUR decomposition");
        assert!(!comps.is_empty());
        // Verify P(x_poly(u), y_poly(u)) ≡ 0 (mod f(u)) and Q(x_poly(u), y_poly(u)) ≡ 0 (mod f(u))
        for c in &comps {
            let f = &c.separating_poly;
            let eval_mod = |poly: &p4_poly::Poly2<RBig>| -> Poly1<RBig> {
                let mut acc = Poly1::zero();
                for (ex, ey, coeff) in poly.terms() {
                    let tx = c.x_poly.pow(*ex, &RBig::ZERO);
                    let ty = c.y_poly.pow(*ey, &RBig::ZERO);
                    let term = tx.mul_ref(&ty).scale(coeff);
                    acc = acc.add_ref(&term);
                }
                acc.div_rem(f).unwrap().1
            };
            assert!(
                eval_mod(&p).is_zero(),
                "P(x(u), y(u)) mod f(u) != 0 for ({p_str}, {q_str})"
            );
            assert!(
                eval_mod(&q).is_zero(),
                "Q(x(u), y(u)) mod f(u) != 0 for ({p_str}, {q_str})"
            );
        }

        let rur_pts = solve_bivariate_rur_rbig(&p, &q, 12, 50)
            .unwrap()
            .expect("expected RUR roots");
        let biv_pts = solve_bivariate_rbig(&p, &q, 12, 50).unwrap();
        assert_eq!(
            rur_pts.len(),
            biv_pts.len(),
            "parity mismatch for ({p_str}, {q_str})"
        );
    }
}

#[test]
fn aberth_overflow_returns_convergence_error_and_handles_multiple_roots() {
    // x^20 - 1e30 overflows f64 evaluation on the initial Cauchy circle.
    let mut coeffs = vec![0.0_f64; 21];
    coeffs[0] = -1e30;
    coeffs[20] = 1.0;
    let overflow_poly = Poly1::from_dense(coeffs);
    assert!(matches!(
        real_roots_aberth_f64(&overflow_poly, 1e-6, 1e-6),
        Err(RootsError::ConvergenceFailed(_))
    ));

    // Monic normalization overflow: leading coefficient tiny relative to constant term.
    let monic_overflow = Poly1::from_dense(vec![1.0, 0.0, 1e-308]);
    assert!(matches!(
        real_roots_aberth_f64(&monic_overflow, 1e-6, 1e-6),
        Err(RootsError::ConvergenceFailed(_))
    ));

    // Exact multiple root (x - 1)^2 must still succeed in both f64 and MpFloat.
    let mult_f64 = Poly1::from_dense(vec![1.0, -2.0, 1.0]);
    let r_f64 = real_roots_aberth_f64(&mult_f64, 1e-4, 1e-4).unwrap();
    assert_eq!(r_f64.len(), 1);
    assert!((r_f64[0] - 1.0).abs() < 1e-6);

    let digits = 40;
    let mult_mpf = Poly1::from_dense(vec![
        MpFloat::from_i64(1, digits),
        MpFloat::from_i64(-2, digits),
        MpFloat::from_i64(1, digits),
    ]);
    let tol = MpFloat::parse_decimal("1e-10", digits).unwrap();
    let r_mpf = real_roots_aberth_mpf(&mult_mpf, &tol, &tol).unwrap();
    assert_eq!(r_mpf.len(), 1);
    assert!((r_mpf[0].to_f64_lossy() - 1.0).abs() < 1e-10);
}

#[test]
fn krawczyk_handles_nan_mul_overflow_subdivision_and_ulp_leaves() {
    // 0 * Inf = NaN must not be swallowed into a finite interval.
    let prod = Interval::new(0.0, 1.0) * Interval::new(f64::INFINITY, f64::INFINITY);
    assert!(!prod.is_finite());
    assert!(prod.lo.is_nan() && prod.hi.is_nan());

    // Overflow on the initial wide box must subdivide instead of dropping roots.
    // On [-1000, 1000]^2, 1000^110 overflows f64 while (±1, ±1) are well-conditioned.
    let p_ov = p4_poly::Poly2::from_terms(vec![(110, 0, 1.0), (0, 0, -1.0)]);
    let q_ov = p4_poly::Poly2::from_terms(vec![(0, 110, 1.0), (0, 0, -1.0)]);
    let cfg_ov = KrawczykConfig {
        x_min: -1000.0,
        x_max: 1000.0,
        y_min: -1000.0,
        y_max: 1000.0,
        tol: 1e-9,
        max_boxes: 50_000,
        max_depth: 64,
    };
    let roots_ov = solve_bivariate_krawczyk(&p_ov, &q_ov, &cfg_ov).unwrap();
    assert_eq!(roots_ov.len(), 4, "expected (±1, ±1), got {roots_ov:?}");

    // 1-ULP wide box at large magnitude must route to leaf evaluation.
    let x0 = 1e12_f64;
    let x1 = p4_roots::next_up_f64(x0);
    let p_ulp = p4_poly::Poly2::from_terms(vec![(1, 0, 1.0), (0, 0, -x0)]);
    let q_ulp = p4_poly::Poly2::from_terms(vec![(0, 1, 1.0)]);
    let cfg_ulp = KrawczykConfig {
        x_min: x0,
        x_max: x1,
        y_min: 0.0,
        y_max: 0.0,
        tol: 1e-12,
        ..KrawczykConfig::default()
    };
    let roots_ulp = solve_bivariate_krawczyk(&p_ulp, &q_ulp, &cfg_ulp).unwrap();
    assert_eq!(
        roots_ulp.len(),
        1,
        "expected 1 ULP leaf root, got {roots_ulp:?}"
    );
    assert_eq!(roots_ulp[0].x, x0);
    assert_eq!(roots_ulp[0].y, 0.0);
}
