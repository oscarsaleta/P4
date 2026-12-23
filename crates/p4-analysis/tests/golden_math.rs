use std::f64::consts::PI;

use dashu_ratio::RBig;
use p4_analysis::lyapunov::{
    compute_lyapunov_constants, mpf_working_digits, parse_lyapunov_input,
    real_canonical_to_complex, ComplexVectorField, LyapunovConfig, DEFAULT_MPF_DIGITS,
    MPF_GUARD_DIGITS,
};
use p4_analysis::separatrice::{parse_separatrice_input, validate_separatrix, SeparatrixInput};
use p4_analysis::AnalysisError;
use p4_poly::{Complex, HomPoly2, MpFloat, Poly1, Poly2, RealScalar};

fn rat(n: i64, d: u64) -> RBig {
    RBig::from_parts(n.into(), d.into())
}

/// Exact legacy $2^{2k-1}$ ordered-composition sum oracle matching `src-gui/lyapunov/lypcoeff.cpp`.
fn compositions(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for first in 1..=n {
        for mut tail in compositions(n - first) {
            let mut seq = Vec::with_capacity(tail.len() + 1);
            seq.push(first);
            seq.append(&mut tail);
            out.push(seq);
        }
    }
    out
}

fn brute_force_lyapunov_oracle(vf: &ComplexVectorField<RBig>, k: usize) -> RBig {
    let proto = RBig::ZERO;
    let mut total = RBig::ZERO;
    for comp in compositions(2 * k) {
        let mut r_polys = Vec::with_capacity(comp.len());
        let mut missing = false;
        for a in comp {
            match vf.part(a + 1) {
                Some(p) => r_polys.push(p),
                None => {
                    missing = true;
                    break;
                }
            }
        }
        if missing {
            continue;
        }
        let t = r_polys.len() - 1;
        // f = -1
        let mut f =
            HomPoly2::from_terms(0, &[(0, 0, Complex::from_real(rat(-1, 1)))], &proto).unwrap();
        for &r in r_polys.iter().take(t) {
            // Imgz and Regz compute the exact same operator in lypcoeff.cpp.
            f = HomPoly2::imgz_operator(&f, r, &proto);
        }
        let w = if t % 2 == 1 {
            // Multiply by -i and take imaginary part (matches lypcoeff.cpp:269-274)
            let v = HomPoly2::diag_diff_z_coeff(&f, r_polys[t], k, &proto).mul_neg_i();
            v.im
        } else {
            HomPoly2::diag_diff_z_coeff(&f, r_polys[t], k, &proto).re
        };
        total = total.sub_ref(&w);
    }
    total
}

/// Bautin normal form:
///   x' = -y - l3*x^2 + (2*l2 + l5)*x*y + l6*y^2
///   y' =  x + l2*x^2 + (2*l3 + l4)*x*y - l2*y^2
fn bautin_vf_rational(l2: i64, l3: i64, l4: i64, l5: i64, l6: i64) -> ComplexVectorField<RBig> {
    let p_nl = Poly2::from_terms(vec![
        (2, 0, RBig::from(-l3)),
        (1, 1, RBig::from(2 * l2 + l5)),
        (0, 2, RBig::from(l6)),
    ]);
    let q_nl = Poly2::from_terms(vec![
        (2, 0, RBig::from(l2)),
        (1, 1, RBig::from(2 * l3 + l4)),
        (0, 2, RBig::from(-l2)),
    ]);
    real_canonical_to_complex(&p_nl, &q_nl, &RBig::ZERO).unwrap()
}

fn bautin_vf_f64(l2: f64, l3: f64, l4: f64, l5: f64, l6: f64) -> ComplexVectorField<f64> {
    let p_nl = Poly2::from_terms(vec![(2, 0, -l3), (1, 1, 2.0 * l2 + l5), (0, 2, l6)]);
    let q_nl = Poly2::from_terms(vec![(2, 0, l2), (1, 1, 2.0 * l3 + l4), (0, 2, -l2)]);
    real_canonical_to_complex(&p_nl, &q_nl, &0.0).unwrap()
}

fn bautin_vf_mpf(
    l2: i64,
    l3: i64,
    l4: i64,
    l5: i64,
    l6: i64,
    prec: usize,
) -> ComplexVectorField<MpFloat> {
    let p_nl = Poly2::from_terms(vec![
        (2, 0, MpFloat::from_i64(-l3, prec)),
        (1, 1, MpFloat::from_i64(2 * l2 + l5, prec)),
        (0, 2, MpFloat::from_i64(l6, prec)),
    ]);
    let q_nl = Poly2::from_terms(vec![
        (2, 0, MpFloat::from_i64(l2, prec)),
        (1, 1, MpFloat::from_i64(2 * l3 + l4, prec)),
        (0, 2, MpFloat::from_i64(-l2, prec)),
    ]);
    real_canonical_to_complex(&p_nl, &q_nl, &MpFloat::zero(prec)).unwrap()
}

#[test]
fn dp_solver_matches_legacy_composition_oracle_exact() {
    // General degree-3 complex vector field with nonzero F_2 and F_3 terms
    let p = RBig::ZERO;
    let vf = ComplexVectorField::from_terms(
        &[
            (2, 0, Complex::new(rat(1, 1), rat(2, 3))),
            (1, 1, Complex::new(rat(-1, 2), rat(3, 5))),
            (0, 2, Complex::new(rat(2, 7), rat(-1, 1))),
            (3, 0, Complex::new(rat(1, 4), rat(-1, 3))),
            (2, 1, Complex::new(rat(2, 5), rat(1, 2))),
            (1, 2, Complex::new(rat(-3, 2), rat(2, 3))),
            (0, 3, Complex::new(rat(1, 1), rat(1, 5))),
        ],
        &p,
    )
    .unwrap();

    let res = compute_lyapunov_constants(
        &vf,
        &LyapunovConfig {
            weakness_level: 4,
            tolerance: rat(1, 1_000_000_000),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();

    assert_eq!(res.constants.len(), 4);
    for (idx, (order, dp_val)) in res.constants.iter().enumerate() {
        let k = idx + 1;
        assert_eq!(*order, 2 * k + 1);
        let oracle_val = brute_force_lyapunov_oracle(&vf, k);
        assert_eq!(*dp_val, oracle_val, "mismatch at k={k} (order {order})");
    }
}

#[test]
fn quadratic_analytical_first_lyapunov_constant() {
    // z' = i*z + A*z^2 + B*z*w + C*w^2  =>  V_code(3) = -2 * Im(A * B)
    let a = Complex::new(rat(3, 2), rat(-1, 3));
    let b = Complex::new(rat(2, 5), rat(4, 7));
    let c = Complex::new(rat(-5, 1), rat(9, 1));
    let expected = a.mul_ref(&b).im.mul_ref(&rat(-2, 1));

    let vf =
        ComplexVectorField::from_terms(&[(2, 0, a), (1, 1, b), (0, 2, c)], &RBig::ZERO).unwrap();
    let res = compute_lyapunov_constants(
        &vf,
        &LyapunovConfig {
            weakness_level: 1,
            tolerance: rat(1, 1_000_000),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    assert_eq!(res.constants[0], (3, expected));
}

#[test]
fn bautin_quadratic_weak_foci_orders_1_2_3() {
    let run_r = |l2, l3, l4, l5, l6| {
        let vf = bautin_vf_rational(l2, l3, l4, l5, l6);
        compute_lyapunov_constants(
            &vf,
            &LyapunovConfig {
                weakness_level: 3,
                tolerance: rat(1, 1_000_000_000_000),
                stop_on_first_nonzero: false,
            },
        )
        .unwrap()
    };

    // Order 1: l2=0, l3=2, l4=0, l5=1, l6=1 => V1 != 0
    let o1 = run_r(0, 2, 0, 1, 1);
    assert!(!o1.constants[0].1.is_zero(), "expected V1 != 0");
    assert_eq!(o1.first_nonzero.as_ref().map(|x| x.0), Some(1));

    // Order 2: l2=1, l3=2, l4=1, l5=0, l6=1 => V1 == 0, V2 != 0
    let o2 = run_r(1, 2, 1, 0, 1);
    assert!(o2.constants[0].1.is_zero(), "expected V1 == 0");
    assert!(!o2.constants[1].1.is_zero(), "expected V2 != 0");
    assert_eq!(o2.first_nonzero.as_ref().map(|x| x.0), Some(2));

    // Order 3: l2=1, l3=2, l4=-5, l5=0, l6=1 => V1 == 0, V2 == 0, V3 != 0
    let o3 = run_r(1, 2, -5, 0, 1);
    assert!(o3.constants[0].1.is_zero(), "expected V1 == 0");
    assert!(o3.constants[1].1.is_zero(), "expected V2 == 0");
    assert!(!o3.constants[2].1.is_zero(), "expected V3 != 0");
    assert_eq!(o3.first_nonzero.as_ref().map(|x| x.0), Some(3));

    // Cross-check order 3 in f64 and MpFloat(80)
    let o3_f = compute_lyapunov_constants(
        &bautin_vf_f64(1.0, 2.0, -5.0, 0.0, 1.0),
        &LyapunovConfig {
            weakness_level: 3,
            tolerance: 1e-12,
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    assert_eq!(o3_f.first_nonzero.as_ref().map(|x| x.0), Some(3));

    let o3_m = compute_lyapunov_constants(
        &bautin_vf_mpf(1, 2, -5, 0, 1, 80),
        &LyapunovConfig {
            weakness_level: 3,
            tolerance: MpFloat::parse_decimal("1e-50", 80).unwrap(),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    assert_eq!(o3_m.first_nonzero.as_ref().map(|x| x.0), Some(3));
}

#[test]
fn bautin_four_quadratic_center_strata() {
    let check_center = |name: &str, vf: ComplexVectorField<RBig>| {
        let res = compute_lyapunov_constants(
            &vf,
            &LyapunovConfig {
                weakness_level: 3,
                tolerance: rat(1, 1_000_000_000),
                stop_on_first_nonzero: false,
            },
        )
        .unwrap();
        for (order, v) in &res.constants {
            assert!(v.is_zero(), "{name}: expected V({order}) == 0, got {v}");
        }
    };

    // 1. Hamiltonian: l4 = l5 = 0
    check_center("hamiltonian", bautin_vf_rational(1, 2, 0, 0, 3));

    // 2. Reversible: x' = -y + 3xy, y' = x + x^2 - y^2  (l2=1, l3=0, l4=0, l5=1, l6=0)
    check_center("reversible", bautin_vf_rational(1, 0, 0, 1, 0));

    // 3. Lotka-Volterra: x' = -y - x*y, y' = x + x*y
    let lv = real_canonical_to_complex(
        &Poly2::from_terms(vec![(1, 1, RBig::from(-1))]),
        &Poly2::from_terms(vec![(1, 1, RBig::from(1))]),
        &RBig::ZERO,
    )
    .unwrap();
    check_center("lotka_volterra", lv);

    // 4. Darboux Q4 center (non-Hamiltonian, non-reversible, non-LV):
    //    l5 = 0, l4 + 5*(l3 - l6) = 0, l3*l6 - 2*l6^2 - l2^2 = 0 => (l2, l3, l4, l5, l6) = (1, 3, -10, 0, 1)
    check_center("darboux_q4", bautin_vf_rational(1, 3, -10, 0, 1));

    // Also verify Darboux Q4 in MpFloat(80) where f64 exhibits cancellation (~ -1.8e-12 at V(7)).
    let q4_mpf = compute_lyapunov_constants(
        &bautin_vf_mpf(1, 3, -10, 0, 1, 80),
        &LyapunovConfig {
            weakness_level: 3,
            tolerance: MpFloat::parse_decimal("1e-50", 80).unwrap(),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    assert!(
        q4_mpf.first_nonzero.is_none(),
        "darboux_q4 MpFloat(80) should satisfy |V_k| < 1e-50, got {:?}",
        q4_mpf.constants
    );
}

#[test]
fn cubic_weak_foci_and_centers_up_to_k5() {
    // 1. Cubic Hamiltonian center: H = (x^2+y^2)/2 + (x^2+y^2)^2/4
    //    x' = -y - y*(x^2+y^2), y' = x + x*(x^2+y^2)
    let ham = real_canonical_to_complex(
        &Poly2::from_terms(vec![(2, 1, RBig::from(-1)), (0, 3, RBig::from(-1))]),
        &Poly2::from_terms(vec![(3, 0, RBig::from(1)), (1, 2, RBig::from(1))]),
        &RBig::ZERO,
    )
    .unwrap();
    let ham_res = compute_lyapunov_constants(
        &ham,
        &LyapunovConfig {
            weakness_level: 5,
            tolerance: rat(1, 1_000_000_000),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    assert_eq!(ham_res.constants.len(), 5);
    for (order, v) in &ham_res.constants {
        assert!(v.is_zero(), "cubic ham V({order}) = {v}");
    }

    // 1b. Cubic reversible center: x' = -y + x^2*y, y' = x + x^3 + x*y^2
    let rev = real_canonical_to_complex(
        &Poly2::from_terms(vec![(2, 1, RBig::from(1))]),
        &Poly2::from_terms(vec![(3, 0, RBig::from(1)), (1, 2, RBig::from(1))]),
        &RBig::ZERO,
    )
    .unwrap();
    let rev_res = compute_lyapunov_constants(
        &rev,
        &LyapunovConfig {
            weakness_level: 5,
            tolerance: rat(1, 1_000_000_000),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    for (order, v) in &rev_res.constants {
        assert!(v.is_zero(), "cubic rev V({order}) = {v}");
    }

    // 2. Cubic order-1 weak focus: x' = -y + x^3, y' = x => V_code(3) = 3/4
    let wf1 = real_canonical_to_complex(
        &Poly2::from_terms(vec![(3, 0, RBig::from(1))]),
        &Poly2::zero(),
        &RBig::ZERO,
    )
    .unwrap();
    let wf1_res = compute_lyapunov_constants(
        &wf1,
        &LyapunovConfig {
            weakness_level: 1,
            tolerance: rat(1, 1_000_000),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();
    assert_eq!(wf1_res.constants[0], (3, rat(3, 4)));

    // 3. General cubic computed to k = 5 (2k = 10, which broke legacy char a[DIM1]!)
    //    Compare exact RBig, f64, and MpFloat(80) across all 5 constants V_3..V_11.
    let p_r = Poly2::from_terms(vec![
        (3, 0, rat(1, 2)),
        (2, 1, rat(-1, 3)),
        (1, 2, rat(1, 5)),
        (0, 3, rat(1, 7)),
    ]);
    let q_r = Poly2::from_terms(vec![
        (3, 0, rat(-1, 4)),
        (2, 1, rat(2, 3)),
        (1, 2, rat(-1, 6)),
        (0, 3, rat(1, 2)),
    ]);
    let vf_r = real_canonical_to_complex(&p_r, &q_r, &RBig::ZERO).unwrap();
    let res_r = compute_lyapunov_constants(
        &vf_r,
        &LyapunovConfig {
            weakness_level: 5,
            tolerance: rat(1, 1_000_000_000_000),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();

    let p_f = Poly2::from_terms(vec![
        (3, 0, 0.5),
        (2, 1, -1.0 / 3.0),
        (1, 2, 0.2),
        (0, 3, 1.0 / 7.0),
    ]);
    let q_f = Poly2::from_terms(vec![
        (3, 0, -0.25),
        (2, 1, 2.0 / 3.0),
        (1, 2, -1.0 / 6.0),
        (0, 3, 0.5),
    ]);
    let vf_f = real_canonical_to_complex(&p_f, &q_f, &0.0).unwrap();
    let res_f = compute_lyapunov_constants(
        &vf_f,
        &LyapunovConfig {
            weakness_level: 5,
            tolerance: 1e-12,
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();

    let prec = 80;
    let m_rat = |n: i64, d: i64| MpFloat::from_i64(n, prec).div_i64(d);
    let p_m = Poly2::from_terms(vec![
        (3, 0, m_rat(1, 2)),
        (2, 1, m_rat(-1, 3)),
        (1, 2, m_rat(1, 5)),
        (0, 3, m_rat(1, 7)),
    ]);
    let q_m = Poly2::from_terms(vec![
        (3, 0, m_rat(-1, 4)),
        (2, 1, m_rat(2, 3)),
        (1, 2, m_rat(-1, 6)),
        (0, 3, m_rat(1, 2)),
    ]);
    let vf_m = real_canonical_to_complex(&p_m, &q_m, &MpFloat::zero(prec)).unwrap();
    let res_m = compute_lyapunov_constants(
        &vf_m,
        &LyapunovConfig {
            weakness_level: 5,
            tolerance: MpFloat::parse_decimal("1e-50", prec).unwrap(),
            stop_on_first_nonzero: false,
        },
    )
    .unwrap();

    let tol_60 = MpFloat::parse_decimal("1e-60", prec).unwrap();
    for idx in 0..5 {
        let (ord, ref vr) = res_r.constants[idx];
        let (_, vf_val) = res_f.constants[idx];
        let (_, ref vm) = res_m.constants[idx];
        assert!(!vr.is_zero(), "expected nonzero cubic V({ord})");
        assert!(vf_val.is_finite());

        let vr_mpf = MpFloat::from_rbig(vr, prec);
        let rel_mpf = vm.sub_ref(&vr_mpf).abs().div_ref(&vr_mpf.abs());
        assert!(
            rel_mpf < tol_60,
            "k={} exact RBig vs MpFloat(80) mismatch: rel_err={}",
            idx + 1,
            rel_mpf.to_scientific_string()
        );

        let vm_f64: f64 = vm.to_scientific_string().parse().unwrap();
        let rel_err = (vf_val - vm_f64).abs() / vm_f64.abs().max(1e-30);
        assert!(
            rel_err < 1e-11,
            "k={} f64 ({vf_val:e}) vs mpf ({vm_f64:e}) mismatch: rel_err={rel_err:e}",
            idx + 1
        );
    }
}

#[test]
fn mpfloat_detects_subnormal_lyapunov_constant_without_underflow() {
    for exp in [200usize, 400usize] {
        let digits = exp + 40;
        let b_im = MpFloat::parse_decimal(&format!("1e-{exp}"), digits).unwrap();
        let tol = MpFloat::parse_decimal(&format!("1e-{}", exp + 10), digits).unwrap();
        let vf = ComplexVectorField::from_terms(
            &[
                (2, 0, Complex::from_real(MpFloat::from_i64(1, digits))),
                (1, 1, Complex::new(MpFloat::zero(digits), b_im)),
            ],
            &tol,
        )
        .unwrap();

        let res = compute_lyapunov_constants(
            &vf,
            &LyapunovConfig {
                weakness_level: 1,
                tolerance: tol,
                stop_on_first_nonzero: true,
            },
        )
        .unwrap();

        let (k, ref v) = res.first_nonzero.expect("must detect tiny nonzero V");
        assert_eq!(k, 1);
        let formatted = v.to_scientific_string();
        assert!(
            formatted.contains("-2") && formatted.contains(&format!("e-{exp}")),
            "expected -2e-{exp}, got '{formatted}'"
        );
    }
}

#[test]
fn separatrice_validates_exact_and_truncated_manifolds() {
    // Exact unstable manifold for x' = x, y' = -y + x^2 is y = x^2 / 3
    let exact = SeparatrixInput {
        epsilon: 0.1,
        direction: 1,
        stable: false,
        vf_p: Poly2::from_terms(vec![(1, 0, 1.0)]),
        vf_q: Poly2::from_terms(vec![(0, 1, -1.0), (2, 0, 1.0)]),
        series: Poly1::from_terms(&[(2, 1.0 / 3.0)], &0.0),
    };
    let pass_pos = validate_separatrix(&exact).unwrap();
    assert!(pass_pos.passed);
    assert!(pass_pos.max_angle_error < 1e-12);

    let mut exact_neg = exact.clone();
    exact_neg.direction = -1;
    let pass_neg = validate_separatrix(&exact_neg).unwrap();
    assert!(pass_neg.passed);

    // Wrong orientation (claimed stable = true on unstable manifold) must fail with ~pi error.
    let mut wrong_orient = exact.clone();
    wrong_orient.stable = true;
    let fail_orient = validate_separatrix(&wrong_orient).unwrap();
    assert!(!fail_orient.passed);
    assert!((fail_orient.max_angle_error - PI).abs() < 1e-6);

    // Nonlinear saddle x' = x, y' = -y + x^2 + x*y:
    // y(x) = sum_{n>=2} c_n x^n where (n + 1) c_n = c_{n-1} (n>=3), c_2 = 1/3.
    // => c_n = 2 / (n+1)! for n >= 2!
    let make_series = |deg: usize| {
        let mut fact = 2.0_f64;
        let mut terms = Vec::new();
        for n in 2..=deg {
            fact *= (n + 1) as f64;
            terms.push((n, 2.0 / fact));
        }
        Poly1::from_terms(&terms, &0.0)
    };
    let base = SeparatrixInput {
        epsilon: 0.25,
        direction: 1,
        stable: false,
        vf_p: Poly2::from_terms(vec![(1, 0, 1.0)]),
        vf_q: Poly2::from_terms(vec![(0, 1, -1.0), (2, 0, 1.0), (1, 1, 1.0)]),
        series: make_series(2),
    };
    assert!(!validate_separatrix(&base).unwrap().passed);

    let mut accurate = base.clone();
    accurate.series = make_series(8);
    assert!(validate_separatrix(&accurate).unwrap().passed);
}

#[test]
fn separatrice_rejects_invalid_and_degenerate_inputs() {
    // Non-positive epsilon
    let bad_eps = SeparatrixInput {
        epsilon: 0.0,
        direction: 1,
        stable: false,
        vf_p: Poly2::from_terms(vec![(1, 0, 1.0)]),
        vf_q: Poly2::from_terms(vec![(0, 1, -1.0)]),
        series: Poly1::zero(),
    };
    assert!(matches!(
        validate_separatrix(&bad_eps),
        Err(AnalysisError::InvalidInput(_))
    ));

    // NaN coefficient must never silently pass
    let nan_input = SeparatrixInput {
        epsilon: 0.1,
        direction: 1,
        stable: false,
        vf_p: Poly2::from_terms(vec![(1, 0, 1.0)]),
        vf_q: Poly2::from_terms(vec![(0, 1, f64::NAN)]),
        series: Poly1::zero(),
    };
    assert!(matches!(
        validate_separatrix(&nan_input),
        Err(AnalysisError::NonFinite(_))
    ));

    // S(0)^2 >= b must fail immediately rather than hanging
    let big_const = SeparatrixInput {
        epsilon: 0.1,
        direction: 1,
        stable: false,
        vf_p: Poly2::from_terms(vec![(1, 0, 1.0)]),
        vf_q: Poly2::from_terms(vec![(0, 1, -1.0)]),
        series: Poly1::from_terms(&[(0, 10.0)], &0.0),
    };
    assert!(matches!(
        validate_separatrix(&big_const),
        Err(AnalysisError::StepSearchFailed(_))
    ));

    // Zero vector field must fail rather than returning atan2(0, 0) == 0
    let zero_vf = SeparatrixInput {
        epsilon: 0.1,
        direction: 1,
        stable: false,
        vf_p: Poly2::zero(),
        vf_q: Poly2::zero(),
        series: Poly1::zero(),
    };
    assert!(matches!(
        validate_separatrix(&zero_vf),
        Err(AnalysisError::DegenerateVectorField { .. })
    ));

    // Parser rejects zero-term underflow bug safely and rejects malformed input
    let zero_terms = "0.1\n1\n0\n0\n0\n0\n";
    let parsed = parse_separatrice_input(zero_terms).unwrap();
    assert!(parsed.vf_p.is_zero());
    assert!(parsed.vf_q.is_zero());
    assert!(parsed.series.is_zero());
    assert!(matches!(
        parse_separatrice_input("0.1 1 0 1 0"),
        Err(AnalysisError::Parse(_))
    ));
}

#[test]
fn lyapunov_zero_and_negative_tolerance_and_linear_center() {
    // Exact center with tolerance = 0 must NOT be classified as a nonzero weak focus.
    let center = bautin_vf_rational(1, 2, 0, 0, 3);
    let res = compute_lyapunov_constants(
        &center,
        &LyapunovConfig {
            weakness_level: 3,
            tolerance: RBig::ZERO,
            stop_on_first_nonzero: true,
        },
    )
    .unwrap();
    assert!(res.first_nonzero.is_none());

    // Negative tolerance must be rejected.
    let neg_tol = compute_lyapunov_constants(
        &center,
        &LyapunovConfig {
            weakness_level: 1,
            tolerance: RBig::from(-1),
            stop_on_first_nonzero: true,
        },
    );
    assert!(matches!(neg_tol, Err(AnalysisError::InvalidInput(_))));

    // Maple's linear-center sentinel (0, 0, 0 + 0i) must be accepted as an empty nonlinear field.
    let linear = ComplexVectorField::from_terms(
        &[(0, 0, Complex::new(RBig::ZERO, RBig::ZERO))],
        &RBig::ZERO,
    )
    .unwrap();
    let linear_res = compute_lyapunov_constants(
        &linear,
        &LyapunovConfig {
            weakness_level: 3,
            tolerance: rat(1, 1_000_000),
            stop_on_first_nonzero: true,
        },
    )
    .unwrap();
    assert!(linear_res.first_nonzero.is_none());
    assert_eq!(linear_res.constants.len(), 3);
}

#[test]
fn mpf_working_digits_honors_explicit_override() {
    assert_eq!(
        mpf_working_digits(0, None),
        DEFAULT_MPF_DIGITS + MPF_GUARD_DIGITS
    );
    assert_eq!(mpf_working_digits(202, None), 100 + MPF_GUARD_DIGITS);
    assert_eq!(mpf_working_digits(202, Some(10)), 10 + MPF_GUARD_DIGITS);
    assert_eq!(mpf_working_digits(0, Some(0)), 1 + MPF_GUARD_DIGITS);
}

#[test]
fn separatrice_handles_steep_overflow_and_tiny_epsilon() {
    // S(1.5) = 1e305 * 1.5^20 (~3.3e308) overflows f64 to +Inf, yet find_step must halve
    // cleanly to a finite t_star on the exact invariant manifold y = 1e305 * x^20
    // of x' = x, y' = 20 y (note 20 * 1e305 = 2e306 remains finite in Horner eval_deriv).
    let steep = SeparatrixInput {
        epsilon: 1.0,
        direction: 1,
        stable: false,
        vf_p: Poly2::from_terms(vec![(1, 0, 1.0)]),
        vf_q: Poly2::from_terms(vec![(0, 1, 20.0)]),
        series: Poly1::from_terms(&[(20, 1e305)], &0.0),
    };
    let steep_report = validate_separatrix(&steep).unwrap();
    assert!(steep_report.t_star.is_finite() && steep_report.t_star > 0.0);
    assert!(steep_report.passed);

    // Tiny epsilon where epsilon^2 underflows to 0.0 must still validate cleanly with hypot().
    let tiny = SeparatrixInput {
        epsilon: 1e-200,
        direction: 1,
        stable: false,
        vf_p: Poly2::from_terms(vec![(1, 0, 1.0)]),
        vf_q: Poly2::from_terms(vec![(0, 1, -1.0)]),
        series: Poly1::zero(),
    };
    let tiny_report = validate_separatrix(&tiny).unwrap();
    assert!(tiny_report.t_star.is_finite() && tiny_report.t_star > 0.0);
    assert!(tiny_report.passed);
}

#[test]
fn ipc_parsers_reject_huge_counts_and_degrees_without_oom() {
    // Huge term count must fail cleanly during parsing, never OOM.
    let lyp_huge_count = "0\n3\n1e-10\n999999999999\n";
    assert!(matches!(
        parse_lyapunov_input(lyp_huge_count),
        Err(AnalysisError::Parse(_))
    ));
    let sep_huge_count = "0.1\n1\n0\n999999999999\n";
    assert!(matches!(
        parse_separatrice_input(sep_huge_count),
        Err(AnalysisError::Parse(_))
    ));

    // Huge polynomial degree must be rejected by both parsers.
    let lyp_huge_deg = "0\n3\n1e-10\n1\n1000000000 0 1 0\n";
    assert!(matches!(
        parse_lyapunov_input(lyp_huge_deg),
        Err(AnalysisError::InvalidInput(_))
    ));
    let sep_huge_deg = "0.1\n1\n0\n1\n1000000000 0 1\n0\n0\n";
    assert!(matches!(
        parse_separatrice_input(sep_huge_deg),
        Err(AnalysisError::InvalidInput(_))
    ));
}
