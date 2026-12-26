use std::collections::BTreeMap;

use p4_poly::gcd::{
    exact_div_poly2_rbig, gcd_poly1_rbig, gcd_poly2_rbig, reduce_vf_gcd_rbig,
    resultant_poly2_y_rbig, square_free_poly1_rbig, square_free_poly2_rbig,
};
use p4_poly::parser::{
    parse_param_value, parse_poly2_exact, parse_poly2_expr, resolve_params, ParamValue,
};
use p4_poly::{
    pl_charts, poincare_charts, poly_bundle, MpFloat, Poly1, Poly2, PolyError, RBig, RealScalar,
    Span,
};

fn rat(n: i64, d: u64) -> RBig {
    RBig::from_parts(n.into(), d.into())
}

#[test]
fn parser_exact_decimals_precedence_and_powers() {
    let p = parse_poly2_exact("0.1*x^2 + 1.25e-3*y**3 - (x - y)/2 + +x").unwrap();
    // 0.1 == 1/10, 1.25e-3 == 1/800
    assert_eq!(p.eval(&RBig::ZERO, &RBig::ZERO), RBig::ZERO);
    let expected = Poly2::from_terms(vec![
        (2, 0, rat(1, 10)),
        (0, 3, rat(1, 800)),
        (1, 0, rat(1, 2)),
        (0, 1, rat(1, 2)),
    ]);
    assert_eq!(p, expected);

    // Unary minus binds looser than ^: -x^2 == -(x^2)
    let neg_sq = parse_poly2_exact("-x^2").unwrap();
    assert_eq!(neg_sq.eval(&RBig::from(3), &RBig::ZERO), RBig::from(-9));

    // (-x)^2 == x^2
    let paren_sq = parse_poly2_exact("(-x)^2").unwrap();
    assert_eq!(paren_sq.eval(&RBig::from(3), &RBig::ZERO), RBig::from(9));

    // (x+y)^0 == 1
    let zero_pow = parse_poly2_exact("(x + y)^0").unwrap();
    assert_eq!(zero_pow, Poly2::from_scalar(RBig::ONE));
}

#[test]
fn parser_params_numeric_constants_and_error_spans() {
    let mut params = BTreeMap::new();
    let (a_val, a_num) = parse_param_value("3/4", &params, 50).unwrap();
    assert!(!a_num);
    assert_eq!(a_val, ParamValue::Exact(rat(3, 4)));
    params.insert("a".to_owned(), a_val);

    let expr_exact = parse_poly2_expr("a*x - y", &params, 50).unwrap();
    assert!(expr_exact.is_rational());
    assert!(!expr_exact.used_numeric_constants());

    // sqrt, Pi, exp allowed in parameter expressions and force numeric mode
    let (s_val, s_num) = parse_param_value("sqrt(2) + Pi + exp(1)", &params, 50).unwrap();
    assert!(s_num);
    params.insert("s".to_owned(), s_val);

    let expr_num = parse_poly2_expr("s*x + y", &params, 50).unwrap();
    assert!(!expr_num.is_rational());
    assert!(expr_num.used_numeric_constants());

    // sqrt/Pi rejected inside main VF expression
    let e_sqrt = parse_poly2_expr("sqrt(2)*x", &BTreeMap::new(), 50).unwrap_err();
    assert!(matches!(
        e_sqrt,
        PolyError::ExprParse {
            span: Span { start: 0, end: 4 },
            ..
        }
    ));
    let e_pi = parse_poly2_expr("Pi*x", &BTreeMap::new(), 50).unwrap_err();
    assert!(matches!(
        e_pi,
        PolyError::ExprParse {
            span: Span { start: 0, end: 2 },
            ..
        }
    ));

    // Division by variable rejected with span pointing at '/'
    let e_div = parse_poly2_expr("x / y", &BTreeMap::new(), 50).unwrap_err();
    assert!(matches!(
        e_div,
        PolyError::ExprParse {
            span: Span { start: 2, end: 3 },
            ..
        }
    ));

    // Division by zero rejected
    assert!(parse_poly2_exact("x / 0").is_err());
    // Negative / non-integer exponent rejected
    assert!(parse_poly2_exact("x^(-1)").is_err());
    assert!(parse_poly2_exact("x^(1/2)").is_err());
    // Unexpected character carries span
    let e_ch = parse_poly2_expr("x + @", &BTreeMap::new(), 50).unwrap_err();
    assert!(matches!(
        e_ch,
        PolyError::ExprParse {
            span: Span { start: 4, end: 5 },
            ..
        }
    ));
}

#[test]
fn resolve_params_forward_refs_and_edge_cases() {
    // Forward reference and multi-hop chain (from F12_c1.inp)
    let defs = [
        ("l1", "0"),
        ("l2", "l4+1"),
        ("l3", "l1+2"),
        ("l4", "(l3^2+1)/4"),
    ];
    let (resolved, used_num) = resolve_params(&defs, 50).unwrap();
    assert!(!used_num);
    assert_eq!(resolved["l1"], ParamValue::Exact(rat(0, 1)));
    assert_eq!(resolved["l2"], ParamValue::Exact(rat(9, 4)));
    assert_eq!(resolved["l3"], ParamValue::Exact(rat(2, 1)));
    assert_eq!(resolved["l4"], ParamValue::Exact(rat(5, 4)));

    // Repeated dependency in one expression must only count once in in-degree
    let (rep, rep_num) = resolve_params(&[("a", "b + b^2"), ("b", "3")], 50).unwrap();
    assert!(!rep_num);
    assert_eq!(rep["a"], ParamValue::Exact(rat(12, 1)));
    assert_eq!(rep["b"], ParamValue::Exact(rat(3, 1)));

    // Forward reference with numeric functions/constants promotes to numeric mode
    let (num_map, is_num) = resolve_params(&[("a", "sqrt(b) + Pi"), ("b", "2")], 50).unwrap();
    assert!(is_num);
    assert!(matches!(num_map["a"], ParamValue::Numeric(_)));
    assert_eq!(num_map["b"], ParamValue::Exact(rat(2, 1)));

    // Self-cycle
    let err_self = resolve_params(&[("a", "a + 1")], 50).unwrap_err();
    match err_self {
        PolyError::ExprParse { message, .. } => {
            assert!(
                message.contains("circular parameter dependency"),
                "unexpected message: {message}"
            );
            assert!(message.contains("a -> a"), "unexpected cycle: {message}");
        }
        other => panic!("expected ExprParse, got {other:?}"),
    }

    // 3-node cycle
    let err_three =
        resolve_params(&[("a", "b + 1"), ("b", "c + 1"), ("c", "a + 1")], 50).unwrap_err();
    match err_three {
        PolyError::ExprParse { message, .. } => {
            assert!(
                message.contains("circular parameter dependency"),
                "unexpected message: {message}"
            );
            assert!(
                message.contains("a -> b -> c -> a"),
                "unexpected cycle: {message}"
            );
        }
        other => panic!("expected ExprParse, got {other:?}"),
    }

    // Downstream node depending on a cycle must not be reported as part of the cycle
    let err_down = resolve_params(&[("d", "a + 1"), ("a", "b"), ("b", "a")], 50).unwrap_err();
    match err_down {
        PolyError::ExprParse { message, .. } => {
            assert_eq!(
                message, "circular parameter dependency: a -> b -> a",
                "downstream node should not appear in cycle: {message}"
            );
        }
        other => panic!("expected ExprParse, got {other:?}"),
    }

    // Unknown identifier fails cleanly
    let err_unknown = resolve_params(&[("a", "missing + 1"), ("b", "a + 1")], 50).unwrap_err();
    match err_unknown {
        PolyError::ExprParse { message, .. } => {
            assert!(
                message.contains("unknown identifier 'missing'"),
                "unexpected message: {message}"
            );
        }
        other => panic!("expected ExprParse, got {other:?}"),
    }

    // Empty labels skipped and duplicate labels use last definition
    let (dup, dup_num) = resolve_params(
        &[
            ("", "123"),
            ("  ", "456"),
            ("a", "1"),
            ("b", "a + 1"),
            ("a", "2"),
        ],
        50,
    )
    .unwrap();
    assert!(!dup_num);
    assert_eq!(dup.len(), 2);
    assert_eq!(dup["a"], ParamValue::Exact(rat(2, 1)));
    assert_eq!(dup["b"], ParamValue::Exact(rat(3, 1)));
}

#[test]
fn mpfloat_sqrt_pi_exp_high_precision() {
    let prec = 60;
    let two = MpFloat::from_i64(2, prec);
    let s2 = two.sqrt().unwrap();
    let s2_sq = s2.mul_ref(&s2);
    let tol = MpFloat::parse_decimal("1e-50", prec).unwrap();
    assert!(s2_sq.sub_ref(&two).abs() < tol);

    let pi = MpFloat::pi(prec);
    let expected_pi =
        MpFloat::parse_decimal("3.14159265358979323846264338327950288419716939937510", prec)
            .unwrap();
    assert!(pi.sub_ref(&expected_pi).abs() < MpFloat::parse_decimal("1e-48", prec).unwrap());

    let e1 = MpFloat::from_i64(1, prec).exp().unwrap();
    let expected_e =
        MpFloat::parse_decimal("2.71828182845904523536028747135266249775724709369995", prec)
            .unwrap();
    assert!(e1.sub_ref(&expected_e).abs() < MpFloat::parse_decimal("1e-48", prec).unwrap());
}

#[test]
fn univariate_gcd_and_square_free_exact() {
    // (x - 1)^2 * (x + 2)
    let x = Poly1::from_dense(vec![RBig::ZERO, RBig::ONE]);
    let f1 = x.sub_ref(&Poly1::from_scalar(RBig::ONE));
    let f2 = x.add_ref(&Poly1::from_scalar(RBig::from(2)));
    let p = f1.pow(2, &RBig::ZERO).mul_ref(&f2);
    let q = f1.mul_ref(&x.sub_ref(&Poly1::from_scalar(RBig::from(3))));

    let g = gcd_poly1_rbig(&p, &q).unwrap();
    assert_eq!(g, f1);

    let sqf = square_free_poly1_rbig(&p).unwrap();
    assert_eq!(sqf.len(), 2);
    assert!(sqf.contains(&(f2, 1)));
    assert!(sqf.contains(&(f1, 2)));
}

#[test]
fn bivariate_gcd_square_free_and_reduce_vf() {
    let circle = parse_poly2_exact("x^2 + y^2 - 1").unwrap();
    let px = parse_poly2_exact("y").unwrap();
    let qx = parse_poly2_exact("-x").unwrap();
    let p = circle.mul_ref(&px);
    let q = circle.mul_ref(&qx);

    let g = gcd_poly2_rbig(&p, &q).unwrap();
    // normalize_primitive_poly2_rbig produces positive leading term in lex order (x^2 + y^2 - 1)
    assert_eq!(g, circle);
    assert_eq!(exact_div_poly2_rbig(&p, &g).unwrap(), Some(px.clone()));
    assert_eq!(exact_div_poly2_rbig(&q, &g).unwrap(), Some(qx.clone()));
    assert_eq!(
        exact_div_poly2_rbig(&p, &parse_poly2_exact("x + 2").unwrap()).unwrap(),
        None
    );

    let red = reduce_vf_gcd_rbig(&p, &q).unwrap();
    assert!(red.had_common_factor);
    assert_eq!(red.p, px);
    assert_eq!(red.q, qx);
    assert_eq!(red.gcf, circle);

    // Zero component case
    let red_zero = reduce_vf_gcd_rbig(&Poly2::zero(), &circle).unwrap();
    assert!(red_zero.had_common_factor);
    assert_eq!(red_zero.q, Poly2::from_scalar(RBig::ONE));
    assert_eq!(red_zero.gcf, circle);

    // Square-free factorization: (x - 1)^2 * (x - y)^2 * (x^2 + y^2 - 1)
    let x_minus_1 = parse_poly2_exact("x - 1").unwrap();
    let x_minus_y = parse_poly2_exact("x - y").unwrap();
    let big = x_minus_1
        .pow(2, &RBig::ZERO)
        .mul_ref(&x_minus_y.pow(2, &RBig::ZERO))
        .mul_ref(&circle);
    let factors = square_free_poly2_rbig(&big).unwrap();
    let mut reconstructed = Poly2::from_scalar(RBig::ONE);
    for (fac, mult) in &factors {
        assert!(*mult >= 1);
        reconstructed = reconstructed.mul_ref(&fac.pow(*mult, &RBig::ZERO));
    }
    assert_eq!(reconstructed, big);
    assert!(factors.iter().any(|(f, m)| f == &x_minus_1 && *m == 2));
    assert!(factors.iter().any(|(f, m)| f == &x_minus_y && *m == 2));
    assert!(factors.iter().any(|(f, m)| f == &circle && *m == 1));
}

#[test]
fn resultant_and_hamiltonian_checks() {
    // Circle x^2 + y^2 - 1 = 0 and line y - x = 0 => Res_y = 2x^2 - 1
    let c = parse_poly2_exact("x^2 + y^2 - 1").unwrap();
    let l = parse_poly2_exact("y - x").unwrap();
    let res = resultant_poly2_y_rbig(&c, &l).unwrap().monic();
    let expected = Poly1::from_dense(vec![rat(-1, 2), RBig::ZERO, RBig::ONE]);
    assert_eq!(res, expected);

    // Common factor gives zero resultant
    let c2 = c.mul_ref(&l);
    assert!(resultant_poly2_y_rbig(&c2, &l).unwrap().is_zero());

    // Hamiltonian checks
    assert!(Poly2::is_hamiltonian(
        &parse_poly2_exact("-y - y*(x^2 + y^2)").unwrap(),
        &parse_poly2_exact("x + x*(x^2 + y^2)").unwrap(),
    ));
    // Van der Pol is not Hamiltonian
    assert!(!Poly2::is_hamiltonian(
        &parse_poly2_exact("y").unwrap(),
        &parse_poly2_exact("(1 - x^2)*y - x").unwrap(),
    ));
}

#[test]
fn poincare_and_pl_charts_and_bundle_match_hand_derived() {
    // Linear saddle: x' = x, y' = -y (d = 1, dir_vec_field = (-1)^0 = 1)
    let p = parse_poly2_exact("x").unwrap();
    let q = parse_poly2_exact("-y").unwrap();
    let pc = poincare_charts(&p, &q, &RBig::ZERO);
    assert_eq!(pc.degree, 1);
    assert!(!pc.sing_inf);
    assert_eq!(pc.dir_vec_field, 1);
    // U1: z1' = -2*z1, z2' = -z2
    assert_eq!(pc.u1.p, parse_poly2_exact("-2*x").unwrap());
    assert_eq!(pc.u1.q, parse_poly2_exact("-y").unwrap());
    // U2: z1' = 2*z1, z2' = z2
    assert_eq!(pc.u2.p, parse_poly2_exact("2*x").unwrap());
    assert_eq!(pc.u2.q, parse_poly2_exact("y").unwrap());

    // Homogeneous system: x' = x^2, y' = x*y => sing_inf = true, d = 2, dir_vec_field = -1
    let hp = parse_poly2_exact("x^2").unwrap();
    let hq = parse_poly2_exact("x*y").unwrap();
    let hpc = poincare_charts(&hp, &hq, &RBig::ZERO);
    assert!(hpc.sing_inf);
    assert_eq!(hpc.degree, 2);
    assert_eq!(hpc.dir_vec_field, -1);
    // Before dividing by z2: U1 = (0, -z2). After dividing by z2: (0, -1).
    assert!(hpc.u1.p.is_zero());
    assert_eq!(hpc.u1.q, Poly2::from_scalar(RBig::from(-1)));

    // Quadratic antipodal check: d = 2 => dir_vec_field = -1 (2*x*y - y*x^2|_{x=1} = y != 0)
    let qp = parse_poly2_exact("x^2 + y").unwrap();
    let qq = parse_poly2_exact("2*x*y - 1").unwrap();
    let qpc = poincare_charts(&qp, &qq, &RBig::ZERO);
    assert!(!qpc.sing_inf);
    assert_eq!(qpc.dir_vec_field, -1);

    // PL (1, 2) on Lienard: x' = y, y' = -x - x^3 - x*y (or simpler: x' = y, y' = -x^3)
    let lp = parse_poly2_exact("y").unwrap();
    let lq = parse_poly2_exact("-x^3").unwrap();
    let plc = pl_charts(&lp, &lq, 1, 2, &RBig::ZERO).unwrap();
    // c = max(2-1, 3-2) = 1
    assert_eq!(plc.quasi_degree, 1);
    // U1: z1' = -1 - 2*z1^2, z2' = -z1*z2
    assert_eq!(plc.u1.p, parse_poly2_exact("-1 - 2*x^2").unwrap());
    assert_eq!(plc.u1.q, parse_poly2_exact("-x*y").unwrap());
    // V1: d=-1 => z1' = 1 + 2*z1^2, z2' = z1*z2
    assert_eq!(plc.v1.p, parse_poly2_exact("1 + 2*x^2").unwrap());
    assert_eq!(plc.v1.q, parse_poly2_exact("x*y").unwrap());
    assert!(!plc.cylinder.0.is_zero());
    assert!(!plc.cylinder.1.is_zero());

    // PolyBundle for circle x^2 + y^2 - 1
    let circle = parse_poly2_exact("x^2 + y^2 - 1").unwrap();
    let b11 = poly_bundle(&circle, 1, 1, &RBig::ZERO).unwrap();
    assert_eq!(b11.degree, 2);
    assert!(b11.cylinder.is_none());
    // U1: z2^2 * (1/z2^2 + z1^2/z2^2 - 1) = 1 + z1^2 - z2^2
    assert_eq!(b11.u1, parse_poly2_exact("1 + x^2 - y^2").unwrap());

    let b12 = poly_bundle(&circle, 1, 2, &RBig::ZERO).unwrap();
    assert!(b12.cylinder.is_some());

    // Constant bundle
    let b0 = poly_bundle(&Poly2::from_scalar(RBig::from(5)), 1, 1, &RBig::ZERO).unwrap();
    assert_eq!(b0.degree, 0);
    assert!(b0.u1.is_zero());

    // Invalid weights
    assert!(matches!(
        pl_charts(&lp, &lq, 0, 2, &RBig::ZERO),
        Err(PolyError::InvalidWeights { .. })
    ));
}

#[test]
fn pl_charts_detects_and_factors_sing_inf() {
    // Quasi-homogeneous (1, 2): P = x + 1, Q = 2*y vanishes on z2 = 0 in all PL charts
    let p = parse_poly2_exact("x + 1").unwrap();
    let q = parse_poly2_exact("2*y").unwrap();
    let plc = pl_charts(&p, &q, 1, 2, &RBig::ZERO).unwrap();
    assert!(plc.sing_inf);
    assert_eq!(plc.u1.p, parse_poly2_exact("-2*x").unwrap());
    assert_eq!(plc.u1.q, parse_poly2_exact("-1 - y").unwrap());
    // Cylinder charts also have factor of r removed
    assert!(plc.cylinder.0.terms().iter().any(|(er, _, _, _)| *er == 0));
    assert!(plc.cylinder.1.terms().iter().any(|(er, _, _, _)| *er == 0));

    // Non-sing_inf Lienard remains false
    let lp = parse_poly2_exact("y").unwrap();
    let lq = parse_poly2_exact("-x^3").unwrap();
    let lplc = pl_charts(&lp, &lq, 1, 2, &RBig::ZERO).unwrap();
    assert!(!lplc.sing_inf);
}
