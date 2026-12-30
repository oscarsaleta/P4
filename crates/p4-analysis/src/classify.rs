//! Finite singularity classification, affine normalization, invariant & center
//! manifold Taylor jets, weak-focus analysis, and in-process separatrix validation.
//!
//! Ported from `src-mpl/type.mpl` and `src-mpl/weakfocus.mpl` with the documented
//! legacy bugs fixed:
//! - `type.mpl:377,412,454,461,487,494,502`: passes `dir` (`-1` on `x < 0` branch)
//!   and evaluates `vf2(x, 0)` instead of `vf2(x, sep)`.
//! - `type.mpl:303`: labels `stype = 5` as unstable node (not stable).
//! - `weakfocus.mpl`: calls the in-process $O(k^2)$ DP solver directly (no temp files,
//!   no `sumtables`, no `mpfr_get_d` underflow).

use dashu_ratio::RBig;
use p4_poly::{MpFloat, Poly1, Poly2, RealScalar, Vf2};
use p4_roots::{solve_bivariate_mpf, solve_bivariate_rbig, RealPoint};

use crate::lyapunov::{compute_lyapunov_constants, real_canonical_to_complex, LyapunovConfig};
use crate::separatrice::{validate_separatrix, SeparatrixInput};
use crate::types::{
    CenterReason, ChartKind, SeparatrixBranch, Singularity, SingularityDetails, Stability,
    StudyConfig, WeakFocusKind,
};
use crate::AnalysisError;

/// Compute the Jacobian `[dP/dx, dP/dy, dQ/dx, dQ/dy]` at `(x0, y0)`.
pub fn jacobian_at<T: RealScalar>(p: &Poly2<T>, q: &Poly2<T>, x0: &T, y0: &T) -> [T; 4] {
    [
        p.partial_x().eval(x0, y0),
        p.partial_y().eval(x0, y0),
        q.partial_x().eval(x0, y0),
        q.partial_y().eval(x0, y0),
    ]
}

/// Eigenvector helper selecting the better-conditioned row of `[[a, b], [c, d]]`.
pub fn eigenvector_2x2(a: f64, b: f64, c: f64, d: f64, tol: f64) -> [f64; 2] {
    let n1 = a.hypot(b);
    let n2 = c.hypot(d);
    let (r1, r2, norm) = if n1.is_finite() && (!n2.is_finite() || n1 >= n2) {
        (a, b, n1)
    } else if n2.is_finite() {
        (c, d, n2)
    } else {
        return [0.0, 1.0];
    };
    if !norm.is_finite() || norm <= tol || norm == 0.0 {
        return [0.0, 1.0];
    }
    if r2 > 0.0 {
        [r2 / norm, -r1 / norm]
    } else if r2 < 0.0 {
        [-r2 / norm, r1 / norm]
    } else {
        [0.0, 1.0]
    }
}

/// Translate vector field `(P, Q)` so `(x0, y0)` moves to the origin.
pub fn translate_vf<T: RealScalar>(p: &Poly2<T>, q: &Poly2<T>, x0: &T, y0: &T) -> Vf2<T> {
    let x = Poly2::var_x(x0);
    let y = Poly2::var_y(x0);
    let fx = x.add_ref(&Poly2::from_scalar(x0.clone()));
    let fy = y.add_ref(&Poly2::from_scalar(y0.clone()));
    Vf2 {
        p: p.compose(&fx, &fy, x0),
        q: q.compose(&fx, &fy, x0),
    }
}

/// Apply linear change of coordinates `[x; y] = [[a, b], [c, d]] [u; v]` to `(P, Q)`.
pub fn transform_vf(
    vf: &Vf2<f64>,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
) -> Result<Vf2<f64>, AnalysisError> {
    let det = a * d - b * c;
    if !det.is_finite() || det.abs() < 1e-30 {
        return Err(AnalysisError::InvalidInput(
            "singular transformation matrix in transform_vf".into(),
        ));
    }
    let u = Poly2::var_x(&0.0);
    let v = Poly2::var_y(&0.0);
    let fx = u.scale(&a).add_ref(&v.scale(&b));
    let fy = u.scale(&c).add_ref(&v.scale(&d));
    let f1 = vf.p.compose(&fx, &fy, &0.0);
    let f2 = vf.q.compose(&fx, &fy, &0.0);
    let ia = d / det;
    let ib = -b / det;
    let ic = -c / det;
    let id = a / det;
    Ok(Vf2 {
        p: f1.scale(&ia).add_ref(&f2.scale(&ib)),
        q: f1.scale(&ic).add_ref(&f2.scale(&id)),
    })
}

/// Scale `(P, Q)` so its maximum coefficient magnitude is `1000`, preserving the
/// legacy hotfix that reverts if scaling would annihilate the linear terms.
pub fn normalize_1000(vf: &Vf2<f64>) -> Vf2<f64> {
    let max_c =
        vf.p.terms()
            .iter()
            .chain(vf.q.terms().iter())
            .map(|(_, _, c)| c.abs())
            .fold(0.0_f64, f64::max);
    if !max_c.is_finite() || max_c == 0.0 {
        return vf.clone();
    }
    let scale = 1000.0 / max_c;
    let norm = Vf2 {
        p: vf.p.scale(&scale),
        q: vf.q.scale(&scale),
    };
    let l1 = norm.p.eval_at_y(&0.0).coeff(1, &0.0);
    let l2 = norm.q.eval_at_x(&0.0).coeff(1, &0.0);
    if l1 == 0.0 && l2 == 0.0 {
        vf.clone()
    } else {
        norm
    }
}

/// Helper to prune tiny floating-point noise from a `Poly2<f64>`.
pub fn prune_vf_f64(vf: &Vf2<f64>, tol: f64) -> Vf2<f64> {
    let prune = |poly: &Poly2<f64>| {
        Poly2::from_terms(
            poly.terms()
                .iter()
                .filter(|(_, _, c)| c.is_finite() && c.abs() > tol)
                .cloned()
                .collect(),
        )
    };
    Vf2 {
        p: prune(&vf.p),
        q: prune(&vf.q),
    }
}

fn validate_sep_at_eps(
    vf: &Vf2<f64>,
    series: &Poly1<f64>,
    epsilon: f64,
    direction: i8,
    stable: bool,
) -> bool {
    let input = SeparatrixInput {
        epsilon: epsilon.max(1e-8),
        direction,
        stable,
        vf_p: vf.p.clone(),
        vf_q: vf.q.clone(),
        series: series.clone(),
    };
    matches!(validate_separatrix(&input), Ok(report) if report.passed)
}

fn validate_sep_adaptive(
    vf: &Vf2<f64>,
    series: &Poly1<f64>,
    epsilon: f64,
    direction: i8,
    stable: bool,
) -> (bool, f64) {
    let mut eps = epsilon.max(1e-8);
    for _ in 0..8 {
        if validate_sep_at_eps(vf, series, eps, direction, stable) {
            return (true, eps);
        }
        eps *= 0.5;
    }
    (false, epsilon)
}

fn compute_manifold_jet_inner(
    g: &Vf2<f64>,
    config: &StudyConfig,
    stable: bool,
    allow_shrink: bool,
) -> (Poly1<f64>, Option<bool>, f64) {
    let l1 = g.p.eval_at_y(&0.0).coeff(1, &0.0);
    let l2 = g.q.eval_at_x(&0.0).coeff(1, &0.0);
    let mut vf1 = g.p.clone();
    let mut vf2 = g.q.clone();
    let mut coeffs: Vec<(usize, f64)> = Vec::new();
    let x_var = Poly2::var_x(&0.0);
    let y_var = Poly2::var_y(&0.0);

    let add_term =
        |k: usize, vf1: &mut Poly2<f64>, vf2: &mut Poly2<f64>, coeffs: &mut Vec<(usize, f64)>| {
            let denom = l1 * (k as f64) - l2;
            if !denom.is_finite() || denom.abs() < 1e-30 {
                return;
            }
            let c_k = vf2.eval_at_y(&0.0).coeff(k, &0.0);
            let lambda = c_k / denom;
            if !lambda.is_finite() || lambda == 0.0 {
                return;
            }
            let xk = x_var.pow(k, &0.0);
            let sub_y = y_var.add_ref(&xk.scale(&lambda));
            let h1 = vf1.compose(&x_var, &sub_y, &0.0);
            let deriv_term = x_var
                .pow(k - 1, &0.0)
                .scale(&(lambda * (k as f64)))
                .mul_ref(&h1);
            let h2 = vf2.compose(&x_var, &sub_y, &0.0).sub_ref(&deriv_term);
            *vf1 = h1;
            *vf2 = h2;
            coeffs.push((k, lambda));
        };

    let n_base = config.taylor_level.clamp(2, 32);
    for k in 2..=n_base {
        add_term(k, &mut vf1, &mut vf2, &mut coeffs);
    }

    if !config.test_sep {
        return (Poly1::from_terms(&coeffs, &0.0), None, config.epsilon);
    }

    let eps0 = config.epsilon.max(1e-8);
    let mut sep = Poly1::from_terms(&coeffs, &0.0);
    let mut n_cur = n_base;
    let max_n = config.max_level.max(n_base).min(32);

    let passes_both = |s: &Poly1<f64>| {
        validate_sep_at_eps(g, s, eps0, 1, stable) && validate_sep_at_eps(g, s, eps0, -1, stable)
    };
    let mut ok_at_eps0 = passes_both(&sep);
    while !ok_at_eps0 && n_cur < max_n {
        n_cur += 1;
        add_term(n_cur, &mut vf1, &mut vf2, &mut coeffs);
        sep = Poly1::from_terms(&coeffs, &0.0);
        ok_at_eps0 = passes_both(&sep);
    }
    if ok_at_eps0 {
        return (sep, Some(true), config.epsilon);
    }
    if !allow_shrink {
        return (sep, Some(false), config.epsilon);
    }

    let mut all_ok = true;
    let mut effective_eps = eps0;
    for dir in [1i8, -1i8] {
        if validate_sep_at_eps(g, &sep, eps0, dir, stable) {
            continue;
        }
        let (ok, shrunk_eps) = validate_sep_adaptive(g, &sep, eps0, dir, stable);
        if ok {
            effective_eps = effective_eps.min(shrunk_eps);
        } else {
            all_ok = false;
        }
    }
    (sep, Some(all_ok), effective_eps)
}

/// Compute the hyperbolic invariant manifold Taylor jet `y = sum_{k=2}^n c_k x^k`
/// for a diagonalized local vector field `x' = L1 x + ..., y' = L2 y + ...`,
/// returning the validated step size `epsilon` (shrunk only after reaching `max_level`).
pub fn compute_manifold_jet_with_eps(
    g: &Vf2<f64>,
    config: &StudyConfig,
    stable: bool,
) -> (Poly1<f64>, Option<bool>, f64) {
    compute_manifold_jet_inner(g, config, stable, true)
}

/// Compute the hyperbolic invariant manifold Taylor jet `y = sum_{k=2}^n c_k x^k`
/// for a diagonalized local vector field `x' = L1 x + ..., y' = L2 y + ...`.
///
/// Mirrors `manifold` in `src-mpl/type.mpl`, fixing the `dir = -1` retry bug and
/// validating strictly at `config.epsilon` without premature shrinking.
pub fn compute_manifold_jet(
    g: &Vf2<f64>,
    config: &StudyConfig,
    stable: bool,
) -> (Poly1<f64>, Option<bool>) {
    let (sep, validated, _) = compute_manifold_jet_inner(g, config, stable, false);
    (sep, validated)
}

fn all_finite_poly2(poly: &Poly2<f64>) -> bool {
    poly.terms().iter().all(|(_, _, c)| c.is_finite())
}

fn prune_weighted_deg(poly: &Poly2<f64>, max_wdeg: usize) -> Poly2<f64> {
    Poly2::from_terms(
        poly.terms()
            .iter()
            .filter(|(ex, ey, _)| ex.saturating_add(ey.saturating_mul(2)) <= max_wdeg)
            .cloned()
            .collect(),
    )
}

/// Compute the center manifold Taylor jet and its first nonzero reduced term `(m, a_m)`
/// with per-degree dust pruning so rapid high-order growth cannot mask low-degree terms.
pub(crate) fn compute_center_manifold_series(
    g: &Vf2<f64>,
    n_base: usize,
    max_k: usize,
    rel_tol: f64,
    l2_min: f64,
) -> (Poly1<f64>, Option<(usize, f64)>) {
    let l2 = g.q.eval_at_x(&0.0).coeff(1, &0.0);
    // Strip degree < 2 dust from vf1 and (0, 0)/(1, 0) dust from vf2 so tiny
    // diagonalization noise cannot amplify into spurious x^k terms.
    let mut vf1 = Poly2::from_terms(
        g.p.terms()
            .iter()
            .filter(|(ex, ey, c)| ex + ey >= 2 && c.is_finite())
            .cloned()
            .collect(),
    );
    let mut vf2 = Poly2::from_terms(
        g.q.terms()
            .iter()
            .filter(|(ex, ey, c)| ((*ex == 0 && *ey == 1) || ex + ey >= 2) && c.is_finite())
            .cloned()
            .collect(),
    );
    let initial_scale = vf1
        .terms()
        .iter()
        .chain(vf2.terms().iter())
        .map(|(_, _, c)| c.abs())
        .fold(0.0_f64, f64::max);
    let mut coeffs: Vec<(usize, f64)> = Vec::new();
    let x_var = Poly2::var_x(&0.0);
    let y_var = Poly2::var_y(&0.0);

    let mut n_cur = n_base;
    let max_vf1_wdeg = (max_k + 1).max(vf1.degree().unwrap_or(0));
    let mut deg_scale = vec![initial_scale; max_vf1_wdeg + 1];
    let init_tol = initial_scale * rel_tol;
    let dust_for = |deg: usize, scales: &[f64]| -> f64 {
        let s = scales.get(deg).copied().unwrap_or(initial_scale);
        (s * 1e-12).max(init_tol)
    };

    // On a strictly nonlinear vf1, substitutions y -> y + lambda_k x^k (k >= 2)
    // only alter degrees >= k + 1 in vf1(x, 0), so degree 2 is already final.
    let mut leading: Option<(usize, f64)> = None;
    let c2 = vf1.eval_at_y(&0.0).coeff(2, &0.0);
    if c2.is_finite() && c2.abs() > dust_for(2, &deg_scale) {
        leading = Some((2, c2));
    }

    let mut k = 2usize;
    while k <= n_cur && k <= max_k {
        if l2.is_finite() && l2.abs() > l2_min {
            let c_k = vf2.eval_at_y(&0.0).coeff(k, &0.0);
            let lambda = -c_k / l2;
            if lambda.is_finite() && lambda != 0.0 {
                for &(ex, ey, c) in vf1.terms() {
                    if ey >= 1 && c.is_finite() {
                        let target = ex.saturating_add(k.saturating_mul(ey));
                        if target < deg_scale.len() {
                            let contrib = (c * lambda.powi(ey as i32)).abs();
                            if contrib.is_finite() && contrib > deg_scale[target] {
                                deg_scale[target] = contrib;
                            }
                        }
                    }
                }
                let xk = x_var.pow(k, &0.0);
                let sub_y = y_var.add_ref(&xk.scale(&lambda));
                let h1 = prune_weighted_deg(&vf1.compose(&x_var, &sub_y, &0.0), max_vf1_wdeg);
                let deriv_term = x_var
                    .pow(k - 1, &0.0)
                    .scale(&(lambda * (k as f64)))
                    .mul_ref(&h1);
                let h2 = prune_weighted_deg(
                    &vf2.compose(&x_var, &sub_y, &0.0).sub_ref(&deriv_term),
                    max_k,
                );
                if !all_finite_poly2(&h1) || !all_finite_poly2(&h2) {
                    break;
                }
                vf1 = h1;
                vf2 = h2;
                coeffs.push((k, lambda));
            }
        }
        if leading.is_none() {
            let next_deg = k + 1;
            let c_next = vf1.eval_at_y(&0.0).coeff(next_deg, &0.0);
            if c_next.is_finite() && c_next.abs() > dust_for(next_deg, &deg_scale) {
                leading = Some((next_deg, c_next));
            } else if k == n_cur && n_cur < max_k {
                n_cur += 1;
            }
        }
        k += 1;
    }

    if leading.is_none() && max_vf1_wdeg > max_k + 1 {
        let dx = vf1.eval_at_y(&0.0);
        for deg in (max_k + 2)..=max_vf1_wdeg {
            let c = dx.coeff(deg, &0.0);
            if c.is_finite() && c.abs() > dust_for(deg, &deg_scale) {
                leading = Some((deg, c));
                break;
            }
        }
    }

    (Poly1::from_terms(&coeffs, &0.0), leading)
}

/// Compute the center manifold Taylor jet, semi-elementary `stype1` (`1..=8`),
/// and first nonzero reduced leading term `(m, a_m)`.
pub(crate) fn compute_center_manifold_jet_with_leading(
    g: &Vf2<f64>,
    config: &StudyConfig,
    stable: bool,
) -> (Poly1<f64>, i8, Option<(usize, f64)>) {
    let n_base = config.taylor_level.clamp(2, 24);
    let max_k = config.max_level.max(n_base).min(32);
    let rel_tol = config.tol_f64().clamp(1e-12, 1e-8);
    let (sep, leading) = compute_center_manifold_series(g, n_base, max_k, rel_tol, 1e-30);
    let (m, am) = leading.unwrap_or((2, 0.0));

    let stype = if m % 2 == 0 {
        if am >= 0.0 {
            if !stable {
                1
            } else {
                2
            }
        } else if !stable {
            3
        } else {
            4
        }
    } else if am >= 0.0 {
        if !stable {
            5
        } else {
            6
        }
    } else if !stable {
        7
    } else {
        8
    };

    (sep, stype, leading)
}

/// Compute the center manifold Taylor jet and classify semi-elementary `stype1` (`1..=8`).
///
/// Mirrors `center_manifold` in `src-mpl/type.mpl` with `y = 0` and `dir = -1` fixes.
pub fn compute_center_manifold_jet(
    g: &Vf2<f64>,
    config: &StudyConfig,
    stable: bool,
) -> (Poly1<f64>, i8) {
    let (sep, stype, _) = compute_center_manifold_jet_with_leading(g, config, stable);
    (sep, stype)
}

fn eigenvalue_ratio(lambda1: f64, lambda2: f64) -> (f64, f64) {
    if !lambda1.is_finite() || !lambda2.is_finite() || lambda1 == 0.0 || lambda2 == 0.0 {
        return (1.0, 1.0);
    }
    let (big, small) = if lambda1.abs() >= lambda2.abs() {
        (lambda1, lambda2)
    } else {
        (lambda2, lambda1)
    };
    (1.0, big / small)
}

/// Analyze a weak focus / center at `(x0, y0)` using the in-process $O(k^2)$ DP solver.
pub fn analyze_weak_focus_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    x0: &RBig,
    y0: &RBig,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    let x0_f = MpFloat::from_rbig(x0, 20).to_f64_lossy();
    let y0_f = MpFloat::from_rbig(y0, 20).to_f64_lossy();
    let [ja, jb, jc, jd] = jacobian_at(p, q, x0, y0);
    let jac_f = [
        MpFloat::from_rbig(&ja, 20).to_f64_lossy(),
        MpFloat::from_rbig(&jb, 20).to_f64_lossy(),
        MpFloat::from_rbig(&jc, 20).to_f64_lossy(),
        MpFloat::from_rbig(&jd, 20).to_f64_lossy(),
    ];
    let det_f = jac_f[0] * jac_f[3] - jac_f[1] * jac_f[2];
    let omega_f = det_f.max(0.0).sqrt();
    let base_details = || {
        Box::new(SingularityDetails {
            jacobian: Some(jac_f),
            complex_eigenvalues: Some((0.0, omega_f)),
            ..SingularityDetails::default()
        })
    };
    if Poly2::is_hamiltonian(p, q) {
        return Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind: WeakFocusKind::Center,
            center_reason: Some(CenterReason::Hamiltonian),
            weakness_order: None,
            lyapunov_constants: Vec::new(),
            chart,
            details: base_details(),
        });
    }
    if config.weakness_level == 0 {
        return Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind: WeakFocusKind::Undetermined,
            center_reason: None,
            weakness_order: None,
            lyapunov_constants: Vec::new(),
            chart,
            details: base_details(),
        });
    }

    let work = config.working_digits();
    let pm = p.to_mpf(work);
    let qm = q.to_mpf(work);
    let x0_m = MpFloat::from_rbig(x0, work);
    let y0_m = MpFloat::from_rbig(y0, work);
    analyze_weak_focus_mpf(&pm, &qm, &x0_m, &y0_m, config, chart)
}

/// Analyze a weak focus / center at `(x0, y0)` in arbitrary-precision `MpFloat`.
pub fn analyze_weak_focus_mpf(
    p: &Poly2<MpFloat>,
    q: &Poly2<MpFloat>,
    x0: &MpFloat,
    y0: &MpFloat,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    let x0_f = x0.to_f64_lossy();
    let y0_f = y0.to_f64_lossy();
    let [ja, jb, jc, jd] = jacobian_at(p, q, x0, y0);
    let jac_f = [
        ja.to_f64_lossy(),
        jb.to_f64_lossy(),
        jc.to_f64_lossy(),
        jd.to_f64_lossy(),
    ];
    let det_f = jac_f[0] * jac_f[3] - jac_f[1] * jac_f[2];
    let tr_f = jac_f[0] + jac_f[3];
    let omega_f = (det_f - 0.25 * tr_f * tr_f).max(0.0).sqrt();
    let base_details = || {
        Box::new(SingularityDetails {
            jacobian: Some(jac_f),
            complex_eigenvalues: Some((0.0, omega_f)),
            ..SingularityDetails::default()
        })
    };
    if Poly2::is_hamiltonian(p, q) {
        return Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind: WeakFocusKind::Center,
            center_reason: Some(CenterReason::Hamiltonian),
            weakness_order: None,
            lyapunov_constants: Vec::new(),
            chart,
            details: base_details(),
        });
    }
    if config.weakness_level == 0 {
        return Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind: WeakFocusKind::Undetermined,
            center_reason: None,
            weakness_order: None,
            lyapunov_constants: Vec::new(),
            chart,
            details: base_details(),
        });
    }

    let work = x0.prec_digits().max(config.working_digits());
    let ff = translate_vf(p, q, x0, y0);
    let aa10 =
        ff.p.eval_at_y(&MpFloat::zero(work))
            .coeff(1, &MpFloat::zero(work));
    let aa01 =
        ff.p.eval_at_x(&MpFloat::zero(work))
            .coeff(1, &MpFloat::zero(work));
    let bb10 =
        ff.q.eval_at_y(&MpFloat::zero(work))
            .coeff(1, &MpFloat::zero(work));

    let neg_disc = aa01.mul_ref(&bb10).neg_val().sub_ref(&aa10.mul_ref(&aa10));
    let s = neg_disc.sqrt()?;
    let s2 = s.mul_ref(&s);
    if s.is_zero() || bb10.is_zero() {
        return Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind: WeakFocusKind::Undetermined,
            center_reason: None,
            weakness_order: None,
            lyapunov_constants: Vec::new(),
            chart,
            details: base_details(),
        });
    }

    // Matching weakfocus.mpl:38-40:
    //   x -> -s*x/bb10 + aa10*y/bb10, y -> y
    //   g1 = (bb10 * f1 - aa10 * f2) / s^2
    //   g2 = -f2 / s
    let x_var = Poly2::var_x(&MpFloat::zero(work));
    let y_var = Poly2::var_y(&MpFloat::zero(work));
    let fx = x_var
        .scale(&s.neg_val().div_ref(&bb10))
        .add_ref(&y_var.scale(&aa10.div_ref(&bb10)));
    let f1 = ff.p.compose(&fx, &y_var, &MpFloat::zero(work));
    let f2 = ff.q.compose(&fx, &y_var, &MpFloat::zero(work));
    let g1 = f1
        .scale(&bb10)
        .sub_ref(&f2.scale(&aa10))
        .scale(&MpFloat::from_i64(1, work).div_ref(&s2));
    let g2 = f2.scale(&MpFloat::from_i64(-1, work).div_ref(&s));

    // Extract purely nonlinear part (total degree >= 2)
    let nl_only = |poly: &Poly2<MpFloat>| {
        Poly2::from_terms(
            poly.terms()
                .iter()
                .filter(|(ex, ey, _)| ex + ey >= 2)
                .cloned()
                .collect(),
        )
    };
    let p_nl = nl_only(&g1);
    let q_nl = nl_only(&g2);

    let deg = p_nl.degree().unwrap_or(0).max(q_nl.degree().unwrap_or(0));
    let is_quadratic = deg <= 2;
    let is_linear_plus_cubic = !is_quadratic
        && p_nl.terms().iter().all(|(ex, ey, _)| ex + ey == 3)
        && q_nl.terms().iter().all(|(ex, ey, _)| ex + ey == 3);

    let eff_level = if is_quadratic {
        config.weakness_level.max(3)
    } else if is_linear_plus_cubic {
        config.weakness_level.max(5)
    } else {
        config.weakness_level
    };

    let tol = MpFloat::parse_decimal(&format!("1e-{}", config.precision.max(6)), work)?;
    let cvf = real_canonical_to_complex(&p_nl, &q_nl, &MpFloat::zero(work))?;
    let res = compute_lyapunov_constants(
        &cvf,
        &LyapunovConfig {
            weakness_level: eff_level,
            tolerance: tol,
            stop_on_first_nonzero: true,
        },
    )?;

    let constants_f64: Vec<(usize, f64)> = res
        .constants
        .iter()
        .map(|(ord, v)| (*ord, v.to_f64_lossy()))
        .collect();
    let sig_digits = config.precision.clamp(12, 24);
    let constants_exact: Vec<(usize, String)> = res
        .constants
        .iter()
        .map(|(ord, v)| (*ord, v.to_scientific_string_prec(sig_digits)))
        .collect();
    let details = Box::new(SingularityDetails {
        jacobian: Some(jac_f),
        complex_eigenvalues: Some((0.0, s.to_f64_lossy())),
        diagonalized_vf: Some(Vf2 {
            p: g1.to_f64(),
            q: g2.to_f64(),
        }),
        lyapunov_constants_exact: constants_exact,
        ..SingularityDetails::default()
    });

    if let Some((k, ref v)) = res.first_nonzero {
        let kind = if v < &MpFloat::zero(work) {
            WeakFocusKind::Unstable
        } else {
            WeakFocusKind::Stable
        };
        Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind,
            center_reason: None,
            weakness_order: Some(k),
            lyapunov_constants: constants_f64,
            chart,
            details,
        })
    } else if is_quadratic && eff_level >= 3 {
        Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind: WeakFocusKind::Center,
            center_reason: Some(CenterReason::QuadraticBautin),
            weakness_order: None,
            lyapunov_constants: constants_f64,
            chart,
            details,
        })
    } else if is_linear_plus_cubic && eff_level >= 5 {
        Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind: WeakFocusKind::Center,
            center_reason: Some(CenterReason::LinearPlusCubic),
            weakness_order: None,
            lyapunov_constants: constants_f64,
            chart,
            details,
        })
    } else {
        Ok(Singularity::WeakFocus {
            x0: x0_f,
            y0: y0_f,
            kind: WeakFocusKind::Undetermined,
            center_reason: None,
            weakness_order: None,
            lyapunov_constants: constants_f64,
            chart,
            details,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn build_saddle_f64(
    vf_f64: &Vf2<f64>,
    x0: f64,
    y0: f64,
    jac: [f64; 4],
    l1: f64,
    l2: f64,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    let [a, b, c, d] = jac;
    let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs());
    let eig_tol = config.tol_f64() * scale.max(1e-30);
    let v1 = eigenvector_2x2(a - l1, b, c, d - l1, eig_tol);
    let v2 = eigenvector_2x2(a - l2, b, c, d - l2, eig_tol);
    let ff = translate_vf(&vf_f64.p, &vf_f64.q, &x0, &y0);
    let translated_vf = (x0 != 0.0 || y0 != 0.0).then(|| ff.clone());
    let g1 = transform_vf(&ff, v1[0], v2[0], v1[1], v2[1])?;
    let g = normalize_1000(&g1);
    let (sep1, val1, eps1) = compute_manifold_jet_with_eps(&g, config, l1 < 0.0);
    let g_swap = transform_vf(&g, 0.0, 1.0, 1.0, 0.0)?;
    let (sep2, val2, eps2) = compute_manifold_jet_with_eps(&g_swap, config, l2 < 0.0);
    Ok(Singularity::Saddle {
        x0,
        y0,
        matrix: [v1[0], v2[0], v1[1], v2[1]],
        local_vf: g,
        branches: vec![
            SeparatrixBranch {
                series: sep1,
                stype: if l1 < 0.0 { -1 } else { 1 },
                validated: val1,
            },
            SeparatrixBranch {
                series: sep2,
                stype: if l2 < 0.0 { -1 } else { 1 },
                validated: val2,
            },
        ],
        epsilon: eps1.min(eps2),
        chart,
        eigenvalue_ratio: eigenvalue_ratio(l1, l2),
        details: Box::new(SingularityDetails {
            jacobian: Some(jac),
            real_eigenvalues: Some((l1, l2)),
            eigenvectors: Some((v1, v2)),
            translated_vf,
            diagonalized_vf: Some(g1),
            ..SingularityDetails::default()
        }),
    })
}

#[allow(clippy::too_many_arguments)]
fn build_semi_elementary_f64(
    vf_f64: &Vf2<f64>,
    x0: f64,
    y0: f64,
    jac: [f64; 4],
    rho: f64,
    stable: bool,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    let [a, b, c, d] = jac;
    let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs());
    let eig_tol = config.tol_f64() * scale.max(1e-30);
    let v1 = eigenvector_2x2(a, b, c, d, eig_tol);
    let v2 = eigenvector_2x2(a - rho, b, c, d - rho, eig_tol);
    let ff = translate_vf(&vf_f64.p, &vf_f64.q, &x0, &y0);
    let translated_vf = (x0 != 0.0 || y0 != 0.0).then(|| ff.clone());
    let g1 = transform_vf(&ff, v1[0], v2[0], v1[1], v2[1])?;
    let g = normalize_1000(&g1);
    let (center_sep, stype1, center_leading_term) =
        compute_center_manifold_jet_with_leading(&g, config, stable);
    let g_swap = transform_vf(&g, 0.0, 1.0, 1.0, 0.0)?;
    let (hyperbolic_sep, _) = compute_manifold_jet(&g_swap, config, stable);
    Ok(Singularity::SemiElementary {
        x0,
        y0,
        matrix: [v1[0], v2[0], v1[1], v2[1]],
        local_vf: g,
        stype1,
        stype2: 1,
        center_sep,
        hyperbolic_sep,
        epsilon: config.epsilon,
        chart,
        details: Box::new(SingularityDetails {
            jacobian: Some(jac),
            real_eigenvalues: Some((0.0, rho)),
            eigenvectors: Some((v1, v2)),
            translated_vf,
            diagonalized_vf: Some(g1),
            center_leading_term,
            ..SingularityDetails::default()
        }),
    })
}

fn build_non_elementary_f64(
    vf_f64: &Vf2<f64>,
    x0: f64,
    y0: f64,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    crate::blowup::analyze_non_elementary(vf_f64, x0, y0, config, chart)
}

/// Classify a single singularity `(x0, y0)` given its Jacobian `[a, b, c, d]`
/// and local `f64` vector field `(P, Q)` (for saddles, semi-elementary, and degenerate).
pub fn classify_from_jacobian_f64(
    vf_f64: &Vf2<f64>,
    x0: f64,
    y0: f64,
    jac: [f64; 4],
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    if !x0.is_finite() || !y0.is_finite() || jac.iter().any(|v| !v.is_finite()) {
        return Err(AnalysisError::NonFinite(
            "non-finite singularity coordinates or Jacobian".into(),
        ));
    }
    let [a, b, c, d] = jac;
    let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs());
    if scale == 0.0 {
        return build_non_elementary_f64(vf_f64, x0, y0, config, chart);
    }
    let delta = a * d - b * c;
    let rho = a + d;
    let sigma = rho * rho - 4.0 * delta;
    if !delta.is_finite() || !rho.is_finite() || !sigma.is_finite() {
        return Err(AnalysisError::NonFinite(
            "non-finite Jacobian invariants".into(),
        ));
    }
    let rel_tol = config.tol_f64();
    let rho_tol = rel_tol * scale;
    let delta_tol = rho_tol * scale;
    let sigma_tol = delta_tol;

    if delta < -delta_tol {
        let s = sigma.max(0.0).sqrt();
        let l1 = (rho - s) * 0.5;
        let l2 = (rho + s) * 0.5;
        build_saddle_f64(vf_f64, x0, y0, jac, l1, l2, config, chart)
    } else if delta > delta_tol {
        if sigma >= -sigma_tol {
            let s = sigma.max(0.0).sqrt();
            let l1 = (rho - s) * 0.5;
            let l2 = (rho + s) * 0.5;
            let eig_tol = rho_tol.max(1e-30);
            let v1 = eigenvector_2x2(a - l1, b, c, d - l1, eig_tol);
            let v2 = eigenvector_2x2(a - l2, b, c, d - l2, eig_tol);
            Ok(Singularity::Node {
                x0,
                y0,
                stability: if rho < 0.0 {
                    Stability::Stable
                } else {
                    Stability::Unstable
                },
                chart,
                eigenvalue_ratio: eigenvalue_ratio(l1, l2),
                details: Box::new(SingularityDetails {
                    jacobian: Some(jac),
                    real_eigenvalues: Some((l1, l2)),
                    eigenvectors: Some((v1, v2)),
                    ..SingularityDetails::default()
                }),
            })
        } else if rho.abs() <= rho_tol {
            let omega = (-sigma).max(0.0).sqrt() * 0.5;
            Ok(Singularity::WeakFocus {
                x0,
                y0,
                kind: WeakFocusKind::Undetermined,
                center_reason: None,
                weakness_order: None,
                lyapunov_constants: Vec::new(),
                chart,
                details: Box::new(SingularityDetails {
                    jacobian: Some(jac),
                    complex_eigenvalues: Some((0.0, omega)),
                    ..SingularityDetails::default()
                }),
            })
        } else {
            let omega = (-sigma).max(0.0).sqrt() * 0.5;
            Ok(Singularity::StrongFocus {
                x0,
                y0,
                stability: if rho < 0.0 {
                    Stability::Stable
                } else {
                    Stability::Unstable
                },
                chart,
                details: Box::new(SingularityDetails {
                    jacobian: Some(jac),
                    complex_eigenvalues: Some((rho * 0.5, omega)),
                    ..SingularityDetails::default()
                }),
            })
        }
    } else if rho.abs() <= rho_tol {
        build_non_elementary_f64(vf_f64, x0, y0, config, chart)
    } else {
        build_semi_elementary_f64(vf_f64, x0, y0, jac, rho, rho < 0.0, config, chart)
    }
}

/// Classify a finite singularity of an exact rational vector field using exact `RBig`
/// decisions for `delta`, `rho`, and `sigma` whenever `(x0, y0)` is rational.
pub fn classify_finite_singularity_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    pt: &RealPoint,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    let vf_f64 = Vf2 {
        p: p.to_f64(),
        q: q.to_f64(),
    };
    let (x0_f, y0_f) = pt.to_f64();

    if let RealPoint::Exact { x, y } = pt {
        let [a, b, c, d] = jacobian_at(p, q, x, y);
        let delta = a.mul_ref(&d).sub_ref(&b.mul_ref(&c));
        let rho = a.add_ref(&d);
        let sigma = rho.mul_ref(&rho).sub_ref(&delta.mul_ref(&RBig::from(4)));
        let zero = RBig::ZERO;
        if delta > zero && sigma < zero && rho.is_zero() {
            return analyze_weak_focus_rbig(p, q, x, y, config, chart);
        }
        let jac_f = [
            MpFloat::from_rbig(&a, 20).to_f64_lossy(),
            MpFloat::from_rbig(&b, 20).to_f64_lossy(),
            MpFloat::from_rbig(&c, 20).to_f64_lossy(),
            MpFloat::from_rbig(&d, 20).to_f64_lossy(),
        ];
        if delta < zero {
            let d_f = jac_f[0] * jac_f[3] - jac_f[1] * jac_f[2];
            let r_f = jac_f[0] + jac_f[3];
            let (l1, l2) = if d_f.is_finite() && r_f.is_finite() && d_f < 0.0 {
                let s_f = (r_f * r_f - 4.0 * d_f).max(0.0).sqrt();
                ((r_f - s_f) * 0.5, (r_f + s_f) * 0.5)
            } else {
                let rm = MpFloat::from_rbig(&rho, 30);
                let sm = MpFloat::from_rbig(&sigma, 30)
                    .sqrt()
                    .unwrap_or_else(|_| MpFloat::zero(30));
                (
                    rm.sub_ref(&sm).half().to_f64_lossy(),
                    rm.add_ref(&sm).half().to_f64_lossy(),
                )
            };
            return build_saddle_f64(&vf_f64, x0_f, y0_f, jac_f, l1, l2, config, chart);
        }
        if delta > zero && sigma < zero {
            let d_f = jac_f[0] * jac_f[3] - jac_f[1] * jac_f[2];
            let r_f = jac_f[0] + jac_f[3];
            let omega = (d_f - 0.25 * r_f * r_f).max(0.0).sqrt();
            return Ok(Singularity::StrongFocus {
                x0: x0_f,
                y0: y0_f,
                stability: if rho < zero {
                    Stability::Stable
                } else {
                    Stability::Unstable
                },
                chart,
                details: Box::new(SingularityDetails {
                    jacobian: Some(jac_f),
                    complex_eigenvalues: Some((r_f * 0.5, omega)),
                    ..SingularityDetails::default()
                }),
            });
        }
        if delta > zero && sigma >= zero {
            let rm = MpFloat::from_rbig(&rho, 30);
            let sm = MpFloat::from_rbig(&sigma, 30)
                .sqrt()
                .unwrap_or_else(|_| MpFloat::zero(30));
            let l1 = rm.sub_ref(&sm).half().to_f64_lossy();
            let l2 = rm.add_ref(&sm).half().to_f64_lossy();
            let scale = jac_f[0]
                .abs()
                .max(jac_f[1].abs())
                .max(jac_f[2].abs())
                .max(jac_f[3].abs());
            let eig_tol = config.tol_f64() * scale.max(1e-30);
            let v1 = eigenvector_2x2(jac_f[0] - l1, jac_f[1], jac_f[2], jac_f[3] - l1, eig_tol);
            let v2 = eigenvector_2x2(jac_f[0] - l2, jac_f[1], jac_f[2], jac_f[3] - l2, eig_tol);
            return Ok(Singularity::Node {
                x0: x0_f,
                y0: y0_f,
                stability: if rho < zero {
                    Stability::Stable
                } else {
                    Stability::Unstable
                },
                chart,
                eigenvalue_ratio: eigenvalue_ratio(l1, l2),
                details: Box::new(SingularityDetails {
                    jacobian: Some(jac_f),
                    real_eigenvalues: Some((l1, l2)),
                    eigenvectors: Some((v1, v2)),
                    ..SingularityDetails::default()
                }),
            });
        }
        if rho.is_zero() {
            return build_non_elementary_f64(&vf_f64, x0_f, y0_f, config, chart);
        }
        let rho_f = MpFloat::from_rbig(&rho, 20).to_f64_lossy();
        return build_semi_elementary_f64(
            &vf_f64,
            x0_f,
            y0_f,
            jac_f,
            rho_f,
            rho < zero,
            config,
            chart,
        );
    }

    let work = config.working_digits();
    let pm = p.to_mpf(work);
    let qm = q.to_mpf(work);
    let (xm, ym) = pt.to_mpf(work);
    classify_finite_singularity_mpf(&pm, &qm, &xm, &ym, config, chart)
}

/// Classify a finite singularity of an `MpFloat` vector field at `(x0, y0)`.
pub fn classify_finite_singularity_mpf(
    p: &Poly2<MpFloat>,
    q: &Poly2<MpFloat>,
    x0: &MpFloat,
    y0: &MpFloat,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Singularity, AnalysisError> {
    let work = x0.prec_digits().max(config.working_digits());
    let [a, b, c, d] = jacobian_at(p, q, x0, y0);
    let zero = MpFloat::zero(work);
    let mut scale = a.abs();
    for entry in [&b, &c, &d] {
        let abs_e = entry.abs();
        if abs_e > scale {
            scale = abs_e;
        }
    }
    let vf_f64 = Vf2 {
        p: p.to_f64(),
        q: q.to_f64(),
    };
    let x0_f = x0.to_f64_lossy();
    let y0_f = y0.to_f64_lossy();
    if scale.is_zero() {
        return build_non_elementary_f64(&vf_f64, x0_f, y0_f, config, chart);
    }

    let delta = a.mul_ref(&d).sub_ref(&b.mul_ref(&c));
    let rho = a.add_ref(&d);
    let sigma = rho
        .mul_ref(&rho)
        .sub_ref(&delta.mul_ref(&MpFloat::from_i64(4, work)));
    let rel_tol = MpFloat::parse_decimal(&format!("1e-{}", config.precision.max(6)), work)?;
    let rho_tol = rel_tol.mul_ref(&scale);
    let delta_tol = rho_tol.mul_ref(&scale);
    let sigma_tol = delta_tol.clone();

    let jac_f = [
        a.to_f64_lossy(),
        b.to_f64_lossy(),
        c.to_f64_lossy(),
        d.to_f64_lossy(),
    ];

    if delta < delta_tol.neg_val() {
        let s = if sigma > zero {
            sigma.sqrt()?
        } else {
            zero.clone()
        };
        let l1 = rho.sub_ref(&s).half().to_f64_lossy();
        let l2 = rho.add_ref(&s).half().to_f64_lossy();
        build_saddle_f64(&vf_f64, x0_f, y0_f, jac_f, l1, l2, config, chart)
    } else if delta > delta_tol {
        if sigma >= sigma_tol.neg_val() {
            let s = if sigma > zero {
                sigma.sqrt()?
            } else {
                zero.clone()
            };
            let l1 = rho.sub_ref(&s).half().to_f64_lossy();
            let l2 = rho.add_ref(&s).half().to_f64_lossy();
            let eig_tol = rho_tol.to_f64_lossy().max(1e-30);
            let v1 = eigenvector_2x2(jac_f[0] - l1, jac_f[1], jac_f[2], jac_f[3] - l1, eig_tol);
            let v2 = eigenvector_2x2(jac_f[0] - l2, jac_f[1], jac_f[2], jac_f[3] - l2, eig_tol);
            Ok(Singularity::Node {
                x0: x0_f,
                y0: y0_f,
                stability: if rho < zero {
                    Stability::Stable
                } else {
                    Stability::Unstable
                },
                chart,
                eigenvalue_ratio: eigenvalue_ratio(l1, l2),
                details: Box::new(SingularityDetails {
                    jacobian: Some(jac_f),
                    real_eigenvalues: Some((l1, l2)),
                    eigenvectors: Some((v1, v2)),
                    ..SingularityDetails::default()
                }),
            })
        } else if rho.abs() <= rho_tol {
            analyze_weak_focus_mpf(p, q, x0, y0, config, chart)
        } else {
            let r_f = rho.to_f64_lossy();
            let d_f = delta.to_f64_lossy();
            let omega = (d_f - 0.25 * r_f * r_f).max(0.0).sqrt();
            Ok(Singularity::StrongFocus {
                x0: x0_f,
                y0: y0_f,
                stability: if rho < zero {
                    Stability::Stable
                } else {
                    Stability::Unstable
                },
                chart,
                details: Box::new(SingularityDetails {
                    jacobian: Some(jac_f),
                    complex_eigenvalues: Some((r_f * 0.5, omega)),
                    ..SingularityDetails::default()
                }),
            })
        }
    } else if rho.abs() <= rho_tol {
        build_non_elementary_f64(&vf_f64, x0_f, y0_f, config, chart)
    } else {
        let rho_f = rho.to_f64_lossy();
        build_semi_elementary_f64(&vf_f64, x0_f, y0_f, jac_f, rho_f, rho < zero, config, chart)
    }
}

/// Find and classify all finite singularities of an exact rational vector field `(P, Q)`.
pub fn analyze_finite_singularities_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Vec<Singularity>, AnalysisError> {
    let pts = solve_bivariate_rbig(p, q, config.precision, config.working_digits())?;
    let mut out = Vec::with_capacity(pts.len());
    for pt in &pts {
        out.push(classify_finite_singularity_rbig(p, q, pt, config, chart)?);
    }
    Ok(out)
}

/// Find and classify all finite singularities of a numeric `MpFloat` vector field `(P, Q)`.
pub fn analyze_finite_singularities_mpf(
    p: &Poly2<MpFloat>,
    q: &Poly2<MpFloat>,
    config: &StudyConfig,
    chart: ChartKind,
) -> Result<Vec<Singularity>, AnalysisError> {
    let work = config.working_digits();
    let pts = solve_bivariate_mpf(p, q, config.precision, work)?;
    let mut out = Vec::with_capacity(pts.len());
    for pt in &pts {
        let (x, y) = pt.to_mpf(work);
        out.push(classify_finite_singularity_mpf(
            p, q, &x, &y, config, chart,
        )?);
    }
    Ok(out)
}
