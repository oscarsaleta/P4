use p4_poly::{Complex, HomPoly2, MpFloat, Poly1, Poly2, PolyError, RBig, RealScalar};
use proptest::prelude::*;

fn rat(n: i64, d: u64) -> RBig {
    RBig::from_parts(n.into(), d.into())
}

fn pow_rbig(base: &RBig, exp: usize) -> RBig {
    let mut acc = RBig::ONE;
    for _ in 0..exp {
        acc = acc.mul_ref(base);
    }
    acc
}

fn pow_f64(base: f64, exp: usize) -> f64 {
    let mut acc = 1.0;
    for _ in 0..exp {
        acc *= base;
    }
    acc
}

fn arb_small_rat() -> impl Strategy<Value = RBig> {
    (-20i64..=20i64, 1u64..=7u64).prop_map(|(n, d)| rat(n, d))
}

fn arb_small_f64() -> impl Strategy<Value = f64> {
    (-50i64..=50i64).prop_map(|n| n as f64 * 0.125)
}

proptest! {
    #[test]
    fn poly1_horner_matches_naive_f64(
        coeffs in prop::collection::vec(arb_small_f64(), 0..=10),
        x in -3.0f64..=3.0f64,
    ) {
        let p = Poly1::from_dense(coeffs.clone());
        let expected: f64 = coeffs
            .iter()
            .enumerate()
            .map(|(k, c)| c * pow_f64(x, k))
            .sum();
        let expected_d: f64 = coeffs
            .iter()
            .enumerate()
            .skip(1)
            .map(|(k, c)| c * (k as f64) * pow_f64(x, k - 1))
            .sum();

        let scale = 1.0 + expected.abs();
        let scale_d = 1.0 + expected_d.abs();
        prop_assert!((p.eval(&x) - expected).abs() <= 1e-11 * scale);
        prop_assert!((p.eval_deriv(&x) - expected_d).abs() <= 1e-11 * scale_d);
        prop_assert!((p.deriv().eval(&x) - expected_d).abs() <= 1e-11 * scale_d);
    }

    #[test]
    fn poly1_horner_matches_naive_rbig_exact(
        coeffs in prop::collection::vec(arb_small_rat(), 0..=8),
        x in arb_small_rat(),
    ) {
        let p = Poly1::from_dense(coeffs.clone());
        let mut expected = RBig::ZERO;
        let mut expected_d = RBig::ZERO;
        for (k, c) in coeffs.iter().enumerate() {
            expected = expected.add_ref(&c.mul_ref(&pow_rbig(&x, k)));
            if k >= 1 {
                let term = c.mul_ref(&RBig::from(k)).mul_ref(&pow_rbig(&x, k - 1));
                expected_d = expected_d.add_ref(&term);
            }
        }
        prop_assert_eq!(p.eval(&x), expected);
        prop_assert_eq!(p.eval_deriv(&x), expected_d.clone());
        prop_assert_eq!(p.deriv().eval(&x), expected_d);
    }

    #[test]
    fn poly2_horner_matches_naive_f64(
        terms in prop::collection::vec((0usize..=5, 0usize..=5, arb_small_f64()), 0..=15),
        x in -2.0f64..=2.0f64,
        y in -2.0f64..=2.0f64,
    ) {
        let p = Poly2::from_terms(terms.clone());
        let expected: f64 = terms
            .iter()
            .map(|(ex, ey, c)| c * pow_f64(x, *ex) * pow_f64(y, *ey))
            .sum();
        let expected_dx: f64 = terms
            .iter()
            .filter(|(ex, _, _)| *ex >= 1)
            .map(|(ex, ey, c)| c * (*ex as f64) * pow_f64(x, ex - 1) * pow_f64(y, *ey))
            .sum();
        let expected_dy: f64 = terms
            .iter()
            .filter(|(_, ey, _)| *ey >= 1)
            .map(|(ex, ey, c)| c * (*ey as f64) * pow_f64(x, *ex) * pow_f64(y, ey - 1))
            .sum();

        prop_assert!((p.eval(&x, &y) - expected).abs() <= 1e-10 * (1.0 + expected.abs()));
        prop_assert!((p.partial_x().eval(&x, &y) - expected_dx).abs() <= 1e-10 * (1.0 + expected_dx.abs()));
        prop_assert!((p.partial_y().eval(&x, &y) - expected_dy).abs() <= 1e-10 * (1.0 + expected_dy.abs()));
    }

    #[test]
    fn poly2_horner_matches_naive_rbig_exact(
        terms in prop::collection::vec((0usize..=4, 0usize..=4, arb_small_rat()), 0..=12),
        x in arb_small_rat(),
        y in arb_small_rat(),
    ) {
        let p = Poly2::from_terms(terms.clone());
        let mut expected = RBig::ZERO;
        let mut expected_dx = RBig::ZERO;
        let mut expected_dy = RBig::ZERO;
        for (ex, ey, c) in &terms {
            let px = pow_rbig(&x, *ex);
            let py = pow_rbig(&y, *ey);
            expected = expected.add_ref(&c.mul_ref(&px).mul_ref(&py));
            if *ex >= 1 {
                expected_dx = expected_dx.add_ref(
                    &c.mul_ref(&RBig::from(*ex))
                        .mul_ref(&pow_rbig(&x, ex - 1))
                        .mul_ref(&py),
                );
            }
            if *ey >= 1 {
                expected_dy = expected_dy.add_ref(
                    &c.mul_ref(&RBig::from(*ey))
                        .mul_ref(&px)
                        .mul_ref(&pow_rbig(&y, ey - 1)),
                );
            }
        }
        prop_assert_eq!(p.eval(&x, &y), expected);
        prop_assert_eq!(p.partial_x().eval(&x, &y), expected_dx);
        prop_assert_eq!(p.partial_y().eval(&x, &y), expected_dy);
    }

    #[test]
    fn poly2_add_sub_scale_identities(
        t1 in prop::collection::vec((0usize..=3, 0usize..=3, arb_small_rat()), 0..=8),
        t2 in prop::collection::vec((0usize..=3, 0usize..=3, arb_small_rat()), 0..=8),
        s in arb_small_rat(),
    ) {
        let a = Poly2::from_terms(t1);
        let b = Poly2::from_terms(t2);
        prop_assert_eq!(a.add_ref(&b), b.add_ref(&a));
        prop_assert!(a.sub_ref(&a).is_zero());
        prop_assert_eq!(a.add_ref(&b).scale(&s), a.scale(&s).add_ref(&b.scale(&s)));
    }

    #[test]
    fn hom_poly2_convolution_and_diff_exact(
        d1 in 0usize..=4,
        d2 in 0usize..=4,
        raw1 in prop::collection::vec((arb_small_rat(), arb_small_rat()), 5),
        raw2 in prop::collection::vec((arb_small_rat(), arb_small_rat()), 5),
        z_re in arb_small_rat(),
        z_im in arb_small_rat(),
        w_re in arb_small_rat(),
        w_im in arb_small_rat(),
    ) {
        let proto = RBig::ZERO;
        let t1: Vec<_> = (0..=d1)
            .map(|p| (p, d1 - p, Complex::new(raw1[p].0.clone(), raw1[p].1.clone())))
            .collect();
        let t2: Vec<_> = (0..=d2)
            .map(|p| (p, d2 - p, Complex::new(raw2[p].0.clone(), raw2[p].1.clone())))
            .collect();
        let f = HomPoly2::from_terms(d1, &t1, &proto).unwrap();
        let g = HomPoly2::from_terms(d2, &t2, &proto).unwrap();
        let prod = f.convolve(&g, &proto);
        prop_assert_eq!(prod.degree(), d1 + d2);

        let eval_hom = |h: &HomPoly2<Complex<RBig>>, z: &Complex<RBig>, w: &Complex<RBig>| {
            let mut sum = Complex::zero_like(&proto);
            for (p, c) in h.coeffs().iter().enumerate() {
                let mut zp = Complex::one_like(&proto);
                for _ in 0..p {
                    zp = zp.mul_ref(z);
                }
                let mut wq = Complex::one_like(&proto);
                for _ in 0..(h.degree() - p) {
                    wq = wq.mul_ref(w);
                }
                sum = sum.add_ref(&c.mul_ref(&zp).mul_ref(&wq));
            }
            sum
        };

        let z = Complex::new(z_re, z_im);
        let w = Complex::new(w_re, w_im);
        prop_assert_eq!(eval_hom(&prod, &z, &w), eval_hom(&f, &z, &w).mul_ref(&eval_hom(&g, &z, &w)));

        // Product rule for diff_z
        let lhs = prod.diff_z(&proto);
        if d1 >= 1 && d2 >= 1 {
            let mut rhs = f.diff_z(&proto).convolve(&g, &proto);
            rhs.add_assign(&f.convolve(&g.diff_z(&proto), &proto));
            prop_assert_eq!(&lhs, &rhs);
        } else if d1 == 0 && d2 >= 1 {
            prop_assert_eq!(&lhs, &f.convolve(&g.diff_z(&proto), &proto));
        } else if d1 >= 1 && d2 == 0 {
            prop_assert_eq!(&lhs, &f.diff_z(&proto).convolve(&g, &proto));
        } else {
            prop_assert!(lhs.is_zero());
        }

        // imgz_operator must always be Hermitian-real (fixed by conj_swap)
        let imgz = HomPoly2::imgz_operator(&f, &g, &proto);
        prop_assert_eq!(imgz.clone(), imgz.conj_swap());

        // diag_diff_z_coeff matches full convolution when deg(f*g) = 2k + 1
        if (d1 + d2) % 2 == 1 {
            let k = (d1 + d2 - 1) / 2;
            prop_assert_eq!(lhs.coeffs()[k].clone(), HomPoly2::diag_diff_z_coeff(&f, &g, k, &proto));
        }
    }

    #[test]
    fn complex_field_identities_exact(
        a in (arb_small_rat(), arb_small_rat()),
        b in (arb_small_rat(), arb_small_rat()),
        c in (arb_small_rat(), arb_small_rat()),
    ) {
        let p = RBig::ZERO;
        let za = Complex::new(a.0, a.1);
        let zb = Complex::new(b.0, b.1);
        let zc = Complex::new(c.0, c.1);
        let zero = Complex::zero_like(&p);
        let one = Complex::one_like(&p);

        prop_assert_eq!(za.add_ref(&zero), za.clone());
        prop_assert_eq!(za.mul_ref(&one), za.clone());
        prop_assert_eq!(za.add_ref(&zb), zb.add_ref(&za));
        prop_assert_eq!(za.mul_ref(&zb), zb.mul_ref(&za));
        prop_assert_eq!(za.add_ref(&zb).mul_ref(&zc), za.mul_ref(&zc).add_ref(&zb.mul_ref(&zc)));
        prop_assert_eq!(za.sub_ref(&za), zero);
        prop_assert_eq!(za.conj().conj(), za.clone());
        prop_assert_eq!(za.mul_i().mul_neg_i(), za.clone());
        prop_assert_eq!(za.mul_i().mul_i(), za.neg_val());
    }

    #[test]
    fn real_scalar_and_mpfloat_precision_preservation(
        n in -1000i64..=1000i64,
        d in 1u64..=99u64,
        prec1 in 10usize..=60usize,
        prec2 in 10usize..=60usize,
    ) {
        let r = rat(n, d);
        let m1 = MpFloat::from_rbig(&r, prec1);
        let m2 = MpFloat::from_i64(n, prec2);
        prop_assert_eq!(m1.prec_digits(), prec1);
        prop_assert_eq!(m2.prec_digits(), prec2);
        prop_assert_eq!(m1.zero_like().prec_digits(), prec1);
        prop_assert_eq!(m1.one_like().prec_digits(), prec1);
        prop_assert_eq!(m1.add_ref(&m2).prec_digits(), prec1.max(prec2));
        prop_assert_eq!(m1.sub_ref(&m2).prec_digits(), prec1.max(prec2));
        prop_assert_eq!(m1.mul_ref(&m2).prec_digits(), prec1.max(prec2));
        if n != 0 {
            let q = m1.div_ref(&m2);
            prop_assert_eq!(q.prec_digits(), prec1.max(prec2));
            prop_assert!(q.is_finite());
        }
    }
}

#[test]
fn poly_error_variants_and_display() {
    let e_prec = MpFloat::parse_decimal("1.23", 0).unwrap_err();
    assert_eq!(e_prec, PolyError::InvalidPrecision(0));
    assert!(e_prec.to_string().contains("precision"));

    let e_dec = MpFloat::parse_decimal("not_a_float", 20).unwrap_err();
    assert!(matches!(e_dec, PolyError::InvalidDecimal { .. }));
    assert!(e_dec.to_string().contains("not_a_float"));

    let e_hom = HomPoly2::from_terms(
        2,
        &[(1, 0, Complex::new(RBig::ONE, RBig::ZERO))],
        &RBig::ZERO,
    )
    .unwrap_err();
    assert_eq!(
        e_hom,
        PolyError::HomogeneousDegreeMismatch {
            deg_z: 1,
            deg_w: 0,
            expected: 2,
        }
    );
    assert!(e_hom.to_string().contains("homogeneous degree 2"));
}
