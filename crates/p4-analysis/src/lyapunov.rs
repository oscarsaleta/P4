use std::collections::BTreeMap;

use p4_poly::{Complex, HomPoly2, MpFloat, Poly2, RealScalar};

use crate::AnalysisError;

/// Default minimum decimal precision for `lyapunov_mpf` when `prec0` is small/unspecified.
pub const DEFAULT_MPF_DIGITS: usize = 60;
/// Guard digits added internally on top of requested decimal precision to absorb cancellation.
pub const MPF_GUARD_DIGITS: usize = 20;
/// Maximum permitted polynomial degree when parsing IPC input files.
pub const MAX_IPC_DEGREE: usize = 10_000;
const MAX_PREALLOC: usize = 4096;

/// Complexified nonlinear part $F(z, \bar{z}) = \sum_{d \ge 2} F_d(z, \bar{z})$
/// of a canonical weak-focus system $\dot{z} = i z + F(z, \bar{z})$.
#[derive(Clone, Debug)]
pub struct ComplexVectorField<T> {
    parts: BTreeMap<usize, HomPoly2<Complex<T>>>,
}

impl<T: RealScalar> ComplexVectorField<T> {
    /// Construct an empty vector field.
    pub fn new() -> Self {
        Self {
            parts: BTreeMap::new(),
        }
    }

    /// Construct from `(deg_z, deg_w, coeff)` terms, grouping by total degree.
    ///
    /// Rejects terms with total degree `< 2` since the linear part is normalized to `i * z`.
    pub fn from_terms(
        terms: &[(usize, usize, Complex<T>)],
        proto: &T,
    ) -> Result<Self, AnalysisError> {
        let mut grouped: BTreeMap<usize, Vec<(usize, usize, Complex<T>)>> = BTreeMap::new();
        for (dz, dw, c) in terms {
            if !c.is_finite() {
                return Err(AnalysisError::NonFinite(format!(
                    "coefficient for ({dz}, {dw}) is not finite"
                )));
            }
            // Skip exact zeros before checking degree so Maple's zero-polynomial
            // sentinel `0 0 0 0` (from `coeff_degree2` on linear centers) is accepted.
            if c.is_zero() {
                continue;
            }
            let deg = dz.checked_add(*dw).ok_or_else(|| {
                AnalysisError::InvalidInput(format!("degree overflow for term ({dz}, {dw})"))
            })?;
            if deg < 2 {
                return Err(AnalysisError::InvalidInput(format!(
                    "nonlinear term ({dz}, {dw}) has total degree {deg} < 2"
                )));
            }
            grouped.entry(deg).or_default().push((*dz, *dw, c.clone()));
        }
        let mut parts = BTreeMap::new();
        for (deg, group) in grouped {
            let hp = HomPoly2::from_terms(deg, &group, proto)?;
            if !hp.is_zero() {
                parts.insert(deg, hp);
            }
        }
        Ok(Self { parts })
    }

    /// Retrieve the homogeneous part $F_d(z, w)$ of total degree `d`, if nonzero.
    #[inline]
    pub fn part(&self, degree: usize) -> Option<&HomPoly2<Complex<T>>> {
        self.parts.get(&degree)
    }

    /// Iterate over `(degree, F_d)` pairs in ascending degree order.
    pub fn iter(&self) -> impl Iterator<Item = (&usize, &HomPoly2<Complex<T>>)> {
        self.parts.iter()
    }
}

impl<T: RealScalar> Default for ComplexVectorField<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Configuration for [`compute_lyapunov_constants`].
#[derive(Clone, Debug)]
pub struct LyapunovConfig<T> {
    /// Number of focal values $V_3, V_5, \dots, V_{2\cdot\text{weakness\_level}+1}$ to compute.
    pub weakness_level: usize,
    /// Threshold `|V| >= tolerance` above which a constant is classified nonzero.
    pub tolerance: T,
    /// Stop as soon as the first nonzero constant is found (matching P4 CLI behavior).
    pub stop_on_first_nonzero: bool,
}

/// Output of [`compute_lyapunov_constants`].
#[derive(Clone, Debug)]
pub struct LyapunovResult<T> {
    /// Computed `(order, V)` pairs where `order = 2*k + 1` (`3, 5, 7, ...`).
    pub constants: Vec<(usize, T)>,
    /// First nonzero `(k, V)` with `1 <= k <= weakness_level` if `|V| >= tolerance`.
    pub first_nonzero: Option<(usize, T)>,
}

/// Compute Poincaré–Lyapunov focal values via **$O(k^2)$ dynamic programming**.
///
/// Implements P4's formal integrating-factor recurrence (with resonant terms zeroed
/// in $G$, matching `src-gui/lyapunov/lypcoeff.cpp`):
///
/// $$M_0 = 1, \qquad M_n = -\sum_{j=0}^{n-1} T(M_j, F_{n+1-j}),$$
/// $$V_{\text{code}}(2k+1) = \sum_{j=0}^{2k-1} \operatorname{Re}\!\left([z^k w^k]\,\partial_z(M_j F_{2k+1-j})\right).$$
///
/// Note: Because P4's weak-focus normalization reverses time ($\tilde{t} = -s t$),
/// `V < 0` indicates an unstable weak focus and `V > 0` indicates a stable weak focus.
pub fn compute_lyapunov_constants<T: RealScalar>(
    vf: &ComplexVectorField<T>,
    config: &LyapunovConfig<T>,
) -> Result<LyapunovResult<T>, AnalysisError> {
    let proto = &config.tolerance;
    if !proto.is_finite() {
        return Err(AnalysisError::NonFinite(
            "tolerance must be finite".to_owned(),
        ));
    }
    if *proto < proto.zero_like() {
        return Err(AnalysisError::InvalidInput(
            "tolerance must be non-negative".to_owned(),
        ));
    }

    let m_cap = config
        .weakness_level
        .checked_mul(2)
        .ok_or_else(|| AnalysisError::InvalidInput("weakness_level overflow".to_owned()))?;
    let mut m: Vec<HomPoly2<Complex<T>>> = Vec::with_capacity(m_cap.min(512));
    m.push(HomPoly2::one(proto));

    let mut constants = Vec::with_capacity(config.weakness_level.min(256));
    let mut first_nonzero = None;

    for k in 1..=config.weakness_level {
        let needed_m = 2 * k - 1;
        while m.len() <= needed_m {
            let n = m.len();
            let mut acc = HomPoly2::zero(n, proto);
            let mut any_term = false;
            for (j, mj) in m.iter().enumerate().take(n) {
                if mj.is_zero() {
                    continue;
                }
                let f_deg = n + 1 - j;
                if let Some(fj) = vf.part(f_deg) {
                    let contrib = HomPoly2::imgz_operator(mj, fj, proto);
                    if !contrib.all_finite() {
                        return Err(AnalysisError::NonFinite(format!(
                            "overflow/NaN while computing M_{n} at j={j}"
                        )));
                    }
                    acc.sub_assign(&contrib);
                    any_term = true;
                }
            }
            if any_term && !acc.all_finite() {
                return Err(AnalysisError::NonFinite(format!(
                    "overflow/NaN accumulated in M_{n}"
                )));
            }
            m.push(acc);
        }

        let mut v = proto.zero_like();
        for (j, mj) in m.iter().enumerate().take(2 * k) {
            if mj.is_zero() {
                continue;
            }
            let f_deg = 2 * k + 1 - j;
            if let Some(fj) = vf.part(f_deg) {
                let coeff = HomPoly2::diag_diff_z_coeff(mj, fj, k, proto);
                if !coeff.is_finite() {
                    return Err(AnalysisError::NonFinite(format!(
                        "overflow/NaN while computing V({}) at j={j}",
                        2 * k + 1
                    )));
                }
                v = v.add_ref(&coeff.re);
            }
        }
        if !v.is_finite() {
            return Err(AnalysisError::NonFinite(format!(
                "V({}) is not finite",
                2 * k + 1
            )));
        }

        let is_nonzero = !v.is_zero() && v.abs() >= config.tolerance;
        constants.push((2 * k + 1, v.clone()));
        if is_nonzero && first_nonzero.is_none() {
            first_nonzero = Some((k, v));
            if config.stop_on_first_nonzero {
                break;
            }
        }
    }

    Ok(LyapunovResult {
        constants,
        first_nonzero,
    })
}

/// Convert the nonlinear parts of a canonical real weak-focus system
///
/// $$\dot{x} = -y + P_{\ge 2}(x, y), \qquad \dot{y} = x + Q_{\ge 2}(x, y)$$
///
/// into $F(z, w) = P_{\ge 2}\!\left(\frac{z+w}{2}, -\frac{i(z-w)}{2}\right) + i Q_{\ge 2}\!\left(\frac{z+w}{2}, -\frac{i(z-w)}{2}\right)$.
pub fn real_canonical_to_complex<T: RealScalar>(
    p_nl: &Poly2<T>,
    q_nl: &Poly2<T>,
    proto: &T,
) -> Result<ComplexVectorField<T>, AnalysisError> {
    let half = proto.one_like().half();
    let x_poly = HomPoly2::from_terms(
        1,
        &[
            (1, 0, Complex::from_real(half.clone())),
            (0, 1, Complex::from_real(half.clone())),
        ],
        proto,
    )?;
    // y = (z - w) / (2i) = -i/2 * z + i/2 * w
    let y_poly = HomPoly2::from_terms(
        1,
        &[
            (1, 0, Complex::new(proto.zero_like(), half.neg_val())),
            (0, 1, Complex::new(proto.zero_like(), half)),
        ],
        proto,
    )?;

    let mut terms: Vec<(usize, usize, Complex<T>)> = Vec::new();
    let mut expand_poly = |poly: &Poly2<T>, multiply_by_i: bool| {
        for (ex, ey, c) in poly.terms() {
            let mut mono = HomPoly2::one(proto);
            for _ in 0..*ex {
                mono = mono.convolve(&x_poly, proto);
            }
            for _ in 0..*ey {
                mono = mono.convolve(&y_poly, proto);
            }
            let factor = if multiply_by_i {
                Complex::new(proto.zero_like(), c.clone())
            } else {
                Complex::from_real(c.clone())
            };
            let deg = mono.degree();
            for (p, mc) in mono.coeffs().iter().enumerate() {
                let scaled = mc.mul_ref(&factor);
                if !scaled.is_zero() {
                    terms.push((p, deg - p, scaled));
                }
            }
        }
    };

    expand_poly(p_nl, false);
    expand_poly(q_nl, true);
    ComplexVectorField::from_terms(&terms, proto)
}

/// Raw parsed representation of a P4 `P4LYP_*.INP` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyapunovInputRaw {
    pub prec0: i32,
    pub weakness_level: usize,
    pub tolerance_str: String,
    pub terms: Vec<(usize, usize, String, String)>,
}

/// Parse a `P4LYP_*.INP` file strictly (rejecting truncated input, negative exponents,
/// or trailing unexpected tokens).
pub fn parse_lyapunov_input(text: &str) -> Result<LyapunovInputRaw, AnalysisError> {
    let mut tokens = text.split_whitespace();
    fn next_tok<'a>(
        iter: &mut std::str::SplitWhitespace<'a>,
        name: &str,
    ) -> Result<&'a str, AnalysisError> {
        iter.next()
            .ok_or_else(|| AnalysisError::Parse(format!("missing {name}")))
    }

    let prec0: i32 = next_tok(&mut tokens, "prec0")?
        .parse()
        .map_err(|_| AnalysisError::Parse("invalid integer for prec0".to_owned()))?;
    let weakness_level: usize = next_tok(&mut tokens, "weakness_level")?
        .parse()
        .map_err(|_| {
            AnalysisError::Parse("invalid non-negative integer for weakness_level".to_owned())
        })?;
    let tolerance_str = next_tok(&mut tokens, "tolerance")?.to_owned();
    let num_terms: usize = next_tok(&mut tokens, "num_terms")?.parse().map_err(|_| {
        AnalysisError::Parse("invalid non-negative integer for num_terms".to_owned())
    })?;

    let mut terms = Vec::with_capacity(num_terms.min(MAX_PREALLOC));
    for idx in 0..num_terms {
        let deg_z: usize = next_tok(&mut tokens, &format!("deg_z[{idx}]"))?
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid deg_z at term {idx}")))?;
        let deg_w: usize = next_tok(&mut tokens, &format!("deg_w[{idx}]"))?
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid deg_w at term {idx}")))?;
        if deg_z > MAX_IPC_DEGREE
            || deg_w > MAX_IPC_DEGREE
            || deg_z.saturating_add(deg_w) > MAX_IPC_DEGREE
        {
            return Err(AnalysisError::InvalidInput(format!(
                "degree ({deg_z}, {deg_w}) at term {idx} exceeds limit {MAX_IPC_DEGREE}"
            )));
        }
        let re_str = next_tok(&mut tokens, &format!("re[{idx}]"))?.to_owned();
        let im_str = next_tok(&mut tokens, &format!("im[{idx}]"))?.to_owned();
        terms.push((deg_z, deg_w, re_str, im_str));
    }

    if let Some(extra) = tokens.next() {
        return Err(AnalysisError::Parse(format!(
            "unexpected trailing token '{extra}'"
        )));
    }

    Ok(LyapunovInputRaw {
        prec0,
        weakness_level,
        tolerance_str,
        terms,
    })
}

/// Convert raw parsed input into a double-precision vector field and config.
pub fn build_f64_problem(
    raw: &LyapunovInputRaw,
) -> Result<(ComplexVectorField<f64>, LyapunovConfig<f64>), AnalysisError> {
    let tolerance: f64 = raw.tolerance_str.parse().map_err(|_| {
        AnalysisError::Parse(format!("invalid float tolerance '{}'", raw.tolerance_str))
    })?;
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(AnalysisError::InvalidInput(format!(
            "tolerance must be finite and non-negative, got {tolerance}"
        )));
    }
    let mut terms = Vec::with_capacity(raw.terms.len());
    for (idx, (dz, dw, re_s, im_s)) in raw.terms.iter().enumerate() {
        let re: f64 = re_s
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid float re[{idx}] = '{re_s}'")))?;
        let im: f64 = im_s
            .parse()
            .map_err(|_| AnalysisError::Parse(format!("invalid float im[{idx}] = '{im_s}'")))?;
        terms.push((*dz, *dw, Complex::new(re, im)));
    }
    let vf = ComplexVectorField::from_terms(&terms, &0.0)?;
    Ok((
        vf,
        LyapunovConfig {
            weakness_level: raw.weakness_level,
            tolerance,
            stop_on_first_nonzero: true,
        },
    ))
}

/// Derive working decimal digits for `lyapunov_mpf` from `prec0` (which Maple writes as
/// `2 * user_precision0 + 2`) or an explicit `--digits` override, plus [`MPF_GUARD_DIGITS`].
///
/// When `explicit_digits` is `None`, the derived precision is clamped to at least
/// [`DEFAULT_MPF_DIGITS`]. When `Some(d)` is passed, `d.max(1)` is honored directly.
pub fn mpf_working_digits(prec0: i32, explicit_digits: Option<usize>) -> usize {
    if let Some(d) = explicit_digits {
        return d.max(1).saturating_add(MPF_GUARD_DIGITS);
    }
    let requested = if prec0 > 2 {
        ((prec0 - 2) / 2) as usize
    } else {
        DEFAULT_MPF_DIGITS
    };
    requested
        .max(DEFAULT_MPF_DIGITS)
        .saturating_add(MPF_GUARD_DIGITS)
}

/// Convert raw parsed input into an arbitrary-precision [`MpFloat`] vector field and config.
pub fn build_mpf_problem(
    raw: &LyapunovInputRaw,
    working_digits: usize,
) -> Result<(ComplexVectorField<MpFloat>, LyapunovConfig<MpFloat>), AnalysisError> {
    if working_digits == 0 {
        return Err(AnalysisError::InvalidInput(
            "working_digits must be >= 1".to_owned(),
        ));
    }
    let tolerance = MpFloat::parse_decimal(&raw.tolerance_str, working_digits)?;
    if !tolerance.is_finite() || tolerance < MpFloat::zero(working_digits) {
        return Err(AnalysisError::InvalidInput(format!(
            "tolerance must be finite and non-negative, got '{}'",
            raw.tolerance_str
        )));
    }
    let mut terms = Vec::with_capacity(raw.terms.len());
    for (dz, dw, re_s, im_s) in &raw.terms {
        let re = MpFloat::parse_decimal(re_s, working_digits)?;
        let im = MpFloat::parse_decimal(im_s, working_digits)?;
        terms.push((*dz, *dw, Complex::new(re, im)));
    }
    let vf = ComplexVectorField::from_terms(&terms, &tolerance)?;
    Ok((
        vf,
        LyapunovConfig {
            weakness_level: raw.weakness_level,
            tolerance,
            stop_on_first_nonzero: true,
        },
    ))
}

/// Format a [`LyapunovResult`] in P4's `MAPLE` output schema (`docs/file-formats-and-ipc.md` §6.1).
pub fn format_lyapunov_output_maple<T>(
    result: &LyapunovResult<T>,
    fmt_val: impl Fn(&T) -> String,
) -> String {
    let mut out = String::new();
    for (order, val) in &result.constants {
        out.push_str(&format!("{order}\n{}\n", fmt_val(val)));
    }
    if let Some((k, ref val)) = result.first_nonzero {
        out.push_str(&format!("-1\n1\n{k}\n{}\n", fmt_val(val)));
    } else {
        out.push_str("0\n0\n0\n");
    }
    out
}

/// Format a [`LyapunovResult`] in P4's `REDUCE` output schema (`docs/file-formats-and-ipc.md` §6.1).
pub fn format_lyapunov_output_reduce<T>(
    result: &LyapunovResult<T>,
    fmt_val: impl Fn(&T) -> String,
) -> String {
    let mut out = String::from("off echo$\nopenfile(result_file)$\nwrite$\n");
    for (order, val) in &result.constants {
        out.push_str(&format!("write \"V({order})={}\"$\n", fmt_val(val)));
    }
    out.push_str("out 't$\n");
    if let Some((k, ref val)) = result.first_nonzero {
        out.push_str(&format!("w:={k}$\n lyp:={}$\n", fmt_val(val)));
    } else {
        out.push_str("lyp:=0$\n");
    }
    out
}

/// Standard scientific-notation formatter for `f64` values preserving full precision.
pub fn format_f64_sci(v: &f64) -> String {
    let v = if *v == 0.0 { 0.0 } else { *v };
    format!("{v:.15e}")
}

/// Scientific-notation formatter for [`MpFloat`] preserving nonzero digits even below `f64` underflow.
pub fn format_mpf_sci(v: &MpFloat) -> String {
    v.to_scientific_string()
}
