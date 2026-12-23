use dashu_ratio::RBig;
use p4_analysis::lyapunov::{
    build_f64_problem, build_mpf_problem, compute_lyapunov_constants, parse_lyapunov_input,
    real_canonical_to_complex, ComplexVectorField, LyapunovConfig,
};
use p4_analysis::separatrice::parse_separatrice_input;
use p4_analysis::AnalysisError;
use p4_poly::{MpFloat, Poly2, RealScalar};
use proptest::prelude::*;

fn rat(n: i64, d: u64) -> RBig {
    RBig::from_parts(n.into(), d.into())
}

#[test]
fn parse_lyapunov_input_rejects_malformed_inputs() {
    let cases = [
        ("", "empty"),
        ("0\n3\n", "missing tolerance and num_terms"),
        ("abc\n3\n1e-8\n0\n", "non-integer prec0"),
        ("0\n-1\n1e-8\n0\n", "negative weakness_level"),
        ("0\n3\n1e-8\n2\n2 0 1 0\n", "fewer terms than declared"),
        (
            "0\n3\n1e-8\n1\n2 0 1 0\nextra\n",
            "trailing garbage after terms",
        ),
        ("0\n3\n1e-8\n1\n-2 0 1 0\n", "negative deg_z"),
        ("0\n3\n1e-8\n1\n2 -1 1 0\n", "negative deg_w"),
        ("0\n3\n1e-8\n1\n2 0 1\n", "missing imaginary part"),
    ];
    for (input, label) in cases {
        let res = parse_lyapunov_input(input);
        assert!(
            matches!(res, Err(AnalysisError::Parse(_))),
            "{label}: expected Parse error, got {res:?}"
        );
    }

    // NaN/Inf in tolerance or coefficients rejected by builders
    let nan_tol = parse_lyapunov_input("0\n3\nNaN\n0\n").unwrap();
    assert!(matches!(
        build_f64_problem(&nan_tol),
        Err(AnalysisError::InvalidInput(_))
    ));
    assert!(matches!(
        build_mpf_problem(&nan_tol, 40),
        Err(AnalysisError::Parse(_))
            | Err(AnalysisError::InvalidInput(_))
            | Err(AnalysisError::Poly(_))
    ));

    let inf_coeff = parse_lyapunov_input("0\n3\n1e-8\n1\n2 0 inf 0\n").unwrap();
    assert!(matches!(
        build_f64_problem(&inf_coeff),
        Err(AnalysisError::NonFinite(_))
    ));
    assert!(matches!(
        build_mpf_problem(&inf_coeff, 40),
        Err(AnalysisError::NonFinite(_))
            | Err(AnalysisError::Parse(_))
            | Err(AnalysisError::Poly(_))
    ));

    let nan_coeff = parse_lyapunov_input("0\n3\n1e-8\n1\n2 0 1 NaN\n").unwrap();
    assert!(matches!(
        build_f64_problem(&nan_coeff),
        Err(AnalysisError::NonFinite(_))
    ));
}

#[test]
fn parse_separatrice_input_rejects_malformed_inputs() {
    let cases = [
        ("", "empty"),
        ("0.1\n1\n", "missing stable flag"),
        ("0.1\n1\n2\n0\n0\n0\n", "invalid stable flag 2"),
        ("0.1\n1\n0\n1\n1 0\n0\n0\n", "missing coeff in vf_p"),
        ("0.1\n1\n0\n0\n1\n0 1\n0\n", "missing coeff in vf_q"),
        ("0.1\n1\n0\n0\n0\n2\n2 0.5\n", "wrong term count in series"),
        ("0.1\n1\n0\n0\n0\n0\ntrailing\n", "trailing garbage"),
        ("0.1\n1\n0\n1\n-1 0 1\n0\n0\n", "negative exponent in vf_p"),
        (
            "0.1\n1\n0\n0\n0\n1\n-2 0.1\n",
            "negative exponent in series",
        ),
        ("0.1\n999\n0\n0\n0\n0\n", "direction out of i8 range"),
    ];
    for (input, label) in cases {
        let res = parse_separatrice_input(input);
        assert!(
            matches!(res, Err(AnalysisError::Parse(_))),
            "{label}: expected Parse error, got {res:?}"
        );
    }

    // NaN/Inf epsilon or coefficients parsed, rejected at validation
    let parsed_nan = parse_separatrice_input("NaN\n1\n0\n0\n0\n0\n").unwrap();
    assert!(matches!(
        p4_analysis::separatrice::validate_separatrix(&parsed_nan),
        Err(AnalysisError::NonFinite(_)) | Err(AnalysisError::InvalidInput(_))
    ));
    let parsed_inf = parse_separatrice_input("0.1\n1\n0\n1\n1 0 inf\n0\n0\n").unwrap();
    assert!(matches!(
        p4_analysis::separatrice::validate_separatrix(&parsed_inf),
        Err(AnalysisError::NonFinite(_))
    ));
}

#[test]
fn linear_center_and_hamiltonian_cubic_center_all_vk_zero() {
    let linear_vf = ComplexVectorField::new();
    let lin_res = compute_lyapunov_constants(
        &linear_vf,
        &LyapunovConfig {
            weakness_level: 6,
            tolerance: RBig::ZERO,
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    assert_eq!(lin_res.constants.len(), 6);
    assert!(lin_res.first_nonzero.is_none());
    for (_, v) in &lin_res.constants {
        assert!(v.is_zero());
    }

    // H(x,y) = (x^2 + y^2)/2 + x^4/4 + x^2*y^2/2 + y^4/4
    // => x' = -dH/dy = -y - x^2*y - y^3, y' = dH/dx = x + x^3 + x*y^2
    let p_nl = Poly2::from_terms(vec![(2, 1, RBig::from(-1)), (0, 3, RBig::from(-1))]);
    let q_nl = Poly2::from_terms(vec![(3, 0, RBig::from(1)), (1, 2, RBig::from(1))]);
    let ham = real_canonical_to_complex(&p_nl, &q_nl, &RBig::ZERO).unwrap();
    let ham_res = compute_lyapunov_constants(
        &ham,
        &LyapunovConfig {
            weakness_level: 5,
            tolerance: RBig::ZERO,
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    assert!(ham_res.first_nonzero.is_none());
    for (order, v) in &ham_res.constants {
        assert!(v.is_zero(), "expected V({order}) = 0, got {v}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn lyapunov_f64_mpf_rbig_agree_on_random_rational_quadratic_systems(
        a in -5i64..=5,
        b in -5i64..=5,
        c in -5i64..=5,
        d in -5i64..=5,
        e in -5i64..=5,
        f in -5i64..=5,
    ) {
        let prec = 60;
        let denom = 3u64;
        let r = |n: i64| rat(n, denom);
        let m = |n: i64| MpFloat::from_i64(n, prec).div_i64(denom as i64);
        let fl = |n: i64| n as f64 / denom as f64;

        let vf_r = real_canonical_to_complex(
            &Poly2::from_terms(vec![(2, 0, r(a)), (1, 1, r(b)), (0, 2, r(c))]),
            &Poly2::from_terms(vec![(2, 0, r(d)), (1, 1, r(e)), (0, 2, r(f))]),
            &RBig::ZERO,
        ).unwrap();
        let vf_m = real_canonical_to_complex(
            &Poly2::from_terms(vec![(2, 0, m(a)), (1, 1, m(b)), (0, 2, m(c))]),
            &Poly2::from_terms(vec![(2, 0, m(d)), (1, 1, m(e)), (0, 2, m(f))]),
            &MpFloat::zero(prec),
        ).unwrap();
        let vf_f = real_canonical_to_complex(
            &Poly2::from_terms(vec![(2, 0, fl(a)), (1, 1, fl(b)), (0, 2, fl(c))]),
            &Poly2::from_terms(vec![(2, 0, fl(d)), (1, 1, fl(e)), (0, 2, fl(f))]),
            &0.0,
        ).unwrap();

        let res_r = compute_lyapunov_constants(
            &vf_r,
            &LyapunovConfig {
                weakness_level: 3,
                tolerance: RBig::ZERO,
                stop_on_first_nonzero: false,
            },
        ).unwrap();
        let res_m = compute_lyapunov_constants(
            &vf_m,
            &LyapunovConfig {
                weakness_level: 3,
                tolerance: MpFloat::parse_decimal("1e-40", prec).unwrap(),
                stop_on_first_nonzero: false,
            },
        ).unwrap();
        let res_f = compute_lyapunov_constants(
            &vf_f,
            &LyapunovConfig {
                weakness_level: 3,
                tolerance: 1e-12,
                stop_on_first_nonzero: false,
            },
        ).unwrap();

        let m_tol = MpFloat::parse_decimal("1e-45", prec).unwrap();
        for idx in 0..3 {
            let vr = &res_r.constants[idx].1;
            let vm = &res_m.constants[idx].1;
            let vf = res_f.constants[idx].1;
            let vr_m = MpFloat::from_rbig(vr, prec);
            let scale = vr_m.abs().add_ref(&MpFloat::from_i64(1, prec));
            let err_m = vm.sub_ref(&vr_m).abs();
            prop_assert!(err_m <= m_tol.mul_ref(&scale));

            let vr_f64: f64 = vr_m.to_scientific_string().parse().unwrap();
            let err_f = (vf - vr_f64).abs();
            prop_assert!(err_f <= 1e-10 * (1.0 + vr_f64.abs()));
        }
    }
}
