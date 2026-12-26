use crate::RealScalar;

/// Sparse sorted bivariate polynomial $P(x, y) = \sum c_{i,j} x^i y^j$.
///
/// Terms are stored contiguously sorted by `(exp_x, exp_y)` with duplicates
/// merged and zeros omitted. Evaluation uses nested 2D Horner's method with
/// zero `pow()` calls.
#[derive(Clone, Debug, PartialEq)]
pub struct Poly2<T> {
    terms: Vec<(usize, usize, T)>,
}

impl<T: RealScalar> Poly2<T> {
    /// Zero polynomial.
    pub fn zero() -> Self {
        Self { terms: Vec::new() }
    }

    /// Construct from `(exp_x, exp_y, coeff)` terms, sorting and merging duplicates.
    pub fn from_terms(mut terms: Vec<(usize, usize, T)>) -> Self {
        terms.sort_unstable_by_key(|(ex, ey, _)| (*ex, *ey));
        let mut merged: Vec<(usize, usize, T)> = Vec::with_capacity(terms.len());
        for (ex, ey, c) in terms {
            if c.is_zero() {
                continue;
            }
            if let Some(last) = merged.last_mut() {
                if last.0 == ex && last.1 == ey {
                    last.2 = last.2.add_ref(&c);
                    if last.2.is_zero() {
                        merged.pop();
                    }
                    continue;
                }
            }
            merged.push((ex, ey, c));
        }
        Self { terms: merged }
    }

    /// Returns `true` if identically zero.
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// Canonical sorted term slice `(exp_x, exp_y, coeff)`.
    #[inline]
    pub fn terms(&self) -> &[(usize, usize, T)] {
        &self.terms
    }

    /// Total degree, or `None` for the zero polynomial.
    pub fn degree(&self) -> Option<usize> {
        self.terms.iter().map(|(ex, ey, _)| ex + ey).max()
    }

    /// Returns `true` if every coefficient is finite.
    pub fn all_finite(&self) -> bool {
        self.terms.iter().all(|(_, _, c)| c.is_finite())
    }

    /// Evaluate $P(x, y)$ using nested 2D Horner's method (zero `pow()` calls).
    pub fn eval(&self, x: &T, y: &T) -> T {
        let Some(last) = self.terms.last() else {
            return x.zero_like();
        };
        let mut idx = self.terms.len();
        let mut prev_ex = last.0;
        let mut outer = x.zero_like();

        while idx > 0 {
            let cur_ex = self.terms[idx - 1].0;
            // Shift outer accumulator by x^(prev_ex - cur_ex)
            for _ in cur_ex..prev_ex {
                outer = outer.mul_ref(x);
            }
            // Inner Horner in y over all terms with exp_x == cur_ex
            let mut inner = x.zero_like();
            let mut prev_ey = self.terms[idx - 1].1;
            let mut first_in_slice = true;
            while idx > 0 && self.terms[idx - 1].0 == cur_ex {
                idx -= 1;
                let (_, ey, ref c) = self.terms[idx];
                if first_in_slice {
                    inner = c.clone();
                    first_in_slice = false;
                } else {
                    for _ in ey..prev_ey {
                        inner = inner.mul_ref(y);
                    }
                    inner = inner.add_ref(c);
                }
                prev_ey = ey;
            }
            for _ in 0..prev_ey {
                inner = inner.mul_ref(y);
            }
            outer = outer.add_ref(&inner);
            prev_ex = cur_ex;
        }
        for _ in 0..prev_ex {
            outer = outer.mul_ref(x);
        }
        outer
    }

    /// Return `self + rhs`.
    pub fn add_ref(&self, rhs: &Self) -> Self {
        let mut combined = Vec::with_capacity(self.terms.len() + rhs.terms.len());
        combined.extend(self.terms.iter().cloned());
        combined.extend(rhs.terms.iter().cloned());
        Self::from_terms(combined)
    }

    /// Return `self - rhs`.
    pub fn sub_ref(&self, rhs: &Self) -> Self {
        let mut combined = Vec::with_capacity(self.terms.len() + rhs.terms.len());
        combined.extend(self.terms.iter().cloned());
        combined.extend(rhs.terms.iter().map(|(ex, ey, c)| (*ex, *ey, c.neg_val())));
        Self::from_terms(combined)
    }

    /// Return `factor * self`.
    pub fn scale(&self, factor: &T) -> Self {
        if factor.is_zero() {
            return Self::zero();
        }
        Self::from_terms(
            self.terms
                .iter()
                .map(|(ex, ey, c)| (*ex, *ey, c.mul_ref(factor)))
                .collect(),
        )
    }

    /// Partial derivative $\partial P / \partial x$.
    pub fn partial_x(&self) -> Self {
        let out = self
            .terms
            .iter()
            .filter_map(|(ex, ey, c)| {
                if *ex == 0 {
                    None
                } else {
                    Some((ex - 1, *ey, c.mul_ref(&c.usize_like(*ex))))
                }
            })
            .collect();
        Self::from_terms(out)
    }

    /// Partial derivative $\partial P / \partial y$.
    pub fn partial_y(&self) -> Self {
        let out = self
            .terms
            .iter()
            .filter_map(|(ex, ey, c)| {
                if *ey == 0 {
                    None
                } else {
                    Some((*ex, ey - 1, c.mul_ref(&c.usize_like(*ey))))
                }
            })
            .collect();
        Self::from_terms(out)
    }

    /// Construct a constant polynomial `c`.
    pub fn from_scalar(c: T) -> Self {
        if c.is_zero() {
            Self::zero()
        } else {
            Self {
                terms: vec![(0, 0, c)],
            }
        }
    }

    /// Construct the monomial `x`.
    pub fn var_x(proto: &T) -> Self {
        Self {
            terms: vec![(1, 0, proto.one_like())],
        }
    }

    /// Construct the monomial `y`.
    pub fn var_y(proto: &T) -> Self {
        Self {
            terms: vec![(0, 1, proto.one_like())],
        }
    }

    /// Return `-self`.
    pub fn neg_val(&self) -> Self {
        Self {
            terms: self
                .terms
                .iter()
                .map(|(ex, ey, c)| (*ex, *ey, c.neg_val()))
                .collect(),
        }
    }

    /// Multiply two bivariate polynomials.
    pub fn mul_ref(&self, rhs: &Self) -> Self {
        if self.is_zero() || rhs.is_zero() {
            return Self::zero();
        }
        let mut out = Vec::with_capacity(self.terms.len() * rhs.terms.len());
        for (ax, ay, ac) in &self.terms {
            for (bx, by, bc) in &rhs.terms {
                out.push((ax + bx, ay + by, ac.mul_ref(bc)));
            }
        }
        Self::from_terms(out)
    }

    /// Raise `self` to a non-negative integer power.
    pub fn pow(&self, mut exp: usize, proto: &T) -> Self {
        let mut result = Self::from_scalar(proto.one_like());
        let mut base = self.clone();
        while exp > 0 {
            if exp & 1 == 1 {
                result = result.mul_ref(&base);
            }
            exp >>= 1;
            if exp > 0 {
                base = base.mul_ref(&base);
            }
        }
        result
    }

    /// Degree in `x`, or `None` for the zero polynomial.
    pub fn degree_x(&self) -> Option<usize> {
        self.terms.iter().map(|(ex, _, _)| *ex).max()
    }

    /// Degree in `y`, or `None` for the zero polynomial.
    pub fn degree_y(&self) -> Option<usize> {
        self.terms.iter().map(|(_, ey, _)| *ey).max()
    }

    /// Quasi-homogeneous degree `max(i*p + j*q)`, or `None` for the zero polynomial.
    pub fn quasihom_degree(&self, p: usize, q: usize) -> Option<usize> {
        self.terms.iter().map(|(ex, ey, _)| ex * p + ey * q).max()
    }

    /// Extract the homogeneous part of total degree `d`.
    pub fn homogeneous_part(&self, d: usize) -> Self {
        Self::from_terms(
            self.terms
                .iter()
                .filter(|(ex, ey, _)| ex + ey == d)
                .cloned()
                .collect(),
        )
    }

    /// Evaluate `self(x, y)` partially at fixed `x`, returning a univariate polynomial in `y`.
    pub fn eval_at_x(&self, x: &T) -> crate::Poly1<T> {
        let Some(max_y) = self.degree_y() else {
            return crate::Poly1::zero();
        };
        let mut coeffs = vec![x.zero_like(); max_y + 1];
        for (ex, ey, c) in &self.terms {
            let term = c.mul_ref(&x.pow_usize(*ex));
            coeffs[*ey] = coeffs[*ey].add_ref(&term);
        }
        crate::Poly1::from_dense(coeffs)
    }

    /// Evaluate `self(x, y)` partially at fixed `y`, returning a univariate polynomial in `x`.
    pub fn eval_at_y(&self, y: &T) -> crate::Poly1<T> {
        let Some(max_x) = self.degree_x() else {
            return crate::Poly1::zero();
        };
        let mut coeffs = vec![y.zero_like(); max_x + 1];
        for (ex, ey, c) in &self.terms {
            let term = c.mul_ref(&y.pow_usize(*ey));
            coeffs[*ex] = coeffs[*ex].add_ref(&term);
        }
        crate::Poly1::from_dense(coeffs)
    }

    /// Substitute `x -> fx(x, y)` and `y -> fy(x, y)`.
    pub fn compose(&self, fx: &Self, fy: &Self, proto: &T) -> Self {
        let mut acc = Self::zero();
        // Cache powers to avoid recomputing
        let max_x = self.degree_x().unwrap_or(0);
        let max_y = self.degree_y().unwrap_or(0);
        let mut xpows = Vec::with_capacity(max_x + 1);
        xpows.push(Self::from_scalar(proto.one_like()));
        for _ in 0..max_x {
            let next = xpows
                .last()
                .map(|p| p.mul_ref(fx))
                .unwrap_or_else(Self::zero);
            xpows.push(next);
        }
        let mut ypows = Vec::with_capacity(max_y + 1);
        ypows.push(Self::from_scalar(proto.one_like()));
        for _ in 0..max_y {
            let next = ypows
                .last()
                .map(|p| p.mul_ref(fy))
                .unwrap_or_else(Self::zero);
            ypows.push(next);
        }
        for (ex, ey, c) in &self.terms {
            let term = xpows[*ex].mul_ref(&ypows[*ey]).scale(c);
            acc = acc.add_ref(&term);
        }
        acc
    }

    /// Check if `P(x, y), Q(x, y)` is Hamiltonian (`∂P/∂x + ∂Q/∂y == 0`).
    pub fn is_hamiltonian(p: &Self, q: &Self) -> bool {
        Self::divergence(p, q).is_zero()
    }

    /// Compute the divergence `div(P, Q) = ∂P/∂x + ∂Q/∂y`.
    pub fn divergence(p: &Self, q: &Self) -> Self {
        p.partial_x().add_ref(&q.partial_y())
    }

    /// Compute the exact Hamiltonian `H(x, y)` satisfying `P = ∂H/∂y` and `Q = -∂H/∂x`,
    /// or `None` if `(P, Q)` is not Hamiltonian (`∂P/∂x + ∂Q/∂y != 0`).
    pub fn hamiltonian(p: &Self, q: &Self) -> Option<Self> {
        if !Self::is_hamiltonian(p, q) {
            return None;
        }
        Some(integrate_hamiltonian(p, q))
    }

    /// Normalize a vector field `(P, Q)` so the maximum coefficient magnitude is `<= 1000`
    /// (matching P4's `normalization` procedure in `type.mpl`). If all coefficients are already
    /// zero, returns clones unchanged.
    pub fn constant_term(&self, proto: &T) -> T {
        self.terms
            .iter()
            .find(|(ex, ey, _)| *ex == 0 && *ey == 0)
            .map(|(_, _, c)| c.clone())
            .unwrap_or_else(|| proto.zero_like())
    }
}

impl Poly2<f64> {
    /// Compute the approximate Hamiltonian `H(x, y)` satisfying `P = ∂H/∂y` and `Q = -∂H/∂x`
    /// when every divergence term is finite and has magnitude `<= tol`.
    pub fn hamiltonian_approx(p: &Self, q: &Self, tol: f64) -> Option<Self> {
        if !tol.is_finite() || tol < 0.0 {
            return None;
        }
        let div_zero = Self::divergence(p, q)
            .terms()
            .iter()
            .all(|(_, _, c)| c.is_finite() && c.abs() <= tol);
        if !div_zero {
            return None;
        }
        Some(integrate_hamiltonian(p, q))
    }
}

fn integrate_hamiltonian<T: RealScalar>(p: &Poly2<T>, q: &Poly2<T>) -> Poly2<T> {
    let mut terms = Vec::with_capacity(p.terms.len() + q.terms.len());
    // Integrate P with respect to y: H_1(x, y) = ∫ P(x, y) dy
    for (ex, ey, c) in &p.terms {
        let denom = c.usize_like(ey + 1);
        terms.push((*ex, ey + 1, c.div_ref(&denom)));
    }
    // Add -∫ Q(x, 0) dx so that -∂H/∂x = Q(x, y) identically
    for (ex, ey, c) in &q.terms {
        if *ey == 0 {
            let denom = c.usize_like(ex + 1);
            terms.push((ex + 1, 0, c.div_ref(&denom).neg_val()));
        }
    }
    Poly2::from_terms(terms)
}

impl Poly2<crate::RBig> {
    /// Convert an exact rational polynomial to `f64` coefficients.
    pub fn to_f64(&self) -> Poly2<f64> {
        Poly2::from_terms(
            self.terms
                .iter()
                .map(|(ex, ey, c)| {
                    let m = crate::MpFloat::from_rbig(c, 20);
                    (*ex, *ey, m.to_f64_lossy())
                })
                .collect(),
        )
    }

    /// Convert an exact rational polynomial to `MpFloat` coefficients at `prec_digits`.
    pub fn to_mpf(&self, prec_digits: usize) -> Poly2<crate::MpFloat> {
        Poly2::from_terms(
            self.terms
                .iter()
                .map(|(ex, ey, c)| (*ex, *ey, crate::MpFloat::from_rbig(c, prec_digits)))
                .collect(),
        )
    }
}

impl Poly2<crate::MpFloat> {
    /// Convert an `MpFloat` polynomial to `f64` coefficients.
    pub fn to_f64(&self) -> Poly2<f64> {
        Poly2::from_terms(
            self.terms
                .iter()
                .map(|(ex, ey, c)| (*ex, *ey, c.to_f64_lossy()))
                .collect(),
        )
    }
}

fn format_monomial(ex: usize, ey: usize) -> String {
    match (ex, ey) {
        (0, 0) => String::new(),
        (1, 0) => "x".to_owned(),
        (0, 1) => "y".to_owned(),
        (i, 0) => format!("x^{i}"),
        (0, j) => format!("y^{j}"),
        (1, 1) => "x*y".to_owned(),
        (1, j) => format!("x*y^{j}"),
        (i, 1) => format!("x^{i}*y"),
        (i, j) => format!("x^{i}*y^{j}"),
    }
}

fn format_poly2_terms<T: RealScalar>(
    poly: &Poly2<T>,
    is_neg: impl Fn(&T) -> bool,
    fmt_abs: impl Fn(&T) -> (String, bool),
) -> String {
    if poly.is_zero() {
        return "0".to_owned();
    }
    let mut terms: Vec<&(usize, usize, T)> = poly.terms().iter().collect();
    terms.sort_by_key(|a| std::cmp::Reverse((a.0 + a.1, a.0)));

    let mut out = String::new();
    for (idx, (ex, ey, c)) in terms.iter().enumerate() {
        let neg = is_neg(c);
        let (mag_str, is_one) = fmt_abs(c);
        let mono = format_monomial(*ex, *ey);
        if idx == 0 {
            if neg {
                out.push('-');
            }
        } else if neg {
            out.push_str(" - ");
        } else {
            out.push_str(" + ");
        }
        if mono.is_empty() {
            out.push_str(&mag_str);
        } else if is_one {
            out.push_str(&mono);
        } else {
            out.push_str(&mag_str);
            out.push('*');
            out.push_str(&mono);
        }
    }
    out
}

/// Format an exact rational polynomial as a human-readable string (e.g. `"1/2*x^2 + 1/2*y^2"`).
pub fn format_poly2_rbig(poly: &Poly2<crate::RBig>) -> String {
    format_poly2_terms(
        poly,
        |c| *c < crate::RBig::ZERO,
        |c| {
            let a = if *c < crate::RBig::ZERO {
                c.neg_val()
            } else {
                c.clone()
            };
            let is_one = a == crate::RBig::ONE;
            (format!("{a}"), is_one)
        },
    )
}

/// Format a floating-point polynomial as a human-readable string.
pub fn format_poly2_f64(poly: &Poly2<f64>) -> String {
    format_poly2_terms(
        poly,
        |c| *c < 0.0,
        |c| {
            let a = c.abs();
            let is_one = (a - 1.0).abs() <= 1e-12;
            let s = if (1e-4..1e6).contains(&a) {
                let rounded = (a * 1e6).round() / 1e6;
                format!("{rounded}")
            } else {
                format!("{a:.4e}")
            };
            (s, is_one)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use dashu_ratio::RBig;

    #[test]
    fn poly2_horner_matches_direct_eval() {
        // P(x, y) = 2 - 3xy + 4x^2 + 5x^2 y^3 - 7y^2 + x^4 y
        let p = Poly2::from_terms(vec![
            (0, 0, 2.0),
            (1, 1, -3.0),
            (2, 0, 4.0),
            (2, 3, 5.0),
            (0, 2, -7.0),
            (4, 1, 1.0),
            (1, 1, 0.0),
        ]);
        assert_eq!(p.degree(), Some(5));
        let (x, y) = (1.25_f64, -0.75_f64);
        let direct =
            2.0 - 3.0 * x * y + 4.0 * x * x + 5.0 * x * x * y.powi(3) - 7.0 * y * y + x.powi(4) * y;
        assert!((p.eval(&x, &y) - direct).abs() < 1e-12);

        // Exact rational check
        let pr = Poly2::from_terms(vec![
            (2, 1, RBig::from(3)),
            (0, 3, RBig::from(-1)),
            (2, 1, RBig::from(-1)),
        ]);
        let xr = RBig::from(2);
        let yr = RBig::from(3);
        // 2*x^2*y - y^3 = 2*4*3 - 27 = -3
        assert_eq!(pr.eval(&xr, &yr), RBig::from(-3));
        // dP/dx = 4*x*y = 24
        assert_eq!(pr.partial_x().eval(&xr, &yr), RBig::from(24));
        // dP/dy = 2*x^2 - 3*y^2 = 8 - 27 = -19
        assert_eq!(pr.partial_y().eval(&xr, &yr), RBig::from(-19));
    }

    #[test]
    fn poly2_zero_and_cancellation() {
        let p = Poly2::from_terms(vec![(1, 2, 3.0), (1, 2, -3.0)]);
        assert!(p.is_zero());
        assert_eq!(p.degree(), None);
        assert_eq!(p.eval(&5.0, &7.0), 0.0);
    }

    #[test]
    fn poly2_hamiltonian_round_trip_and_formatting() {
        // Harmonic oscillator: P = -y, Q = x => H = -1/2*x^2 - 1/2*y^2
        let p = Poly2::from_terms(vec![(0, 1, RBig::from(-1))]);
        let q = Poly2::from_terms(vec![(1, 0, RBig::from(1))]);
        let h = Poly2::hamiltonian(&p, &q).expect("harmonic oscillator is Hamiltonian");
        assert_eq!(h.partial_y(), p);
        assert_eq!(h.partial_x().neg_val(), q);
        assert!(format_poly2_rbig(&h).contains("x^2"));
        assert!(format_poly2_rbig(&h).contains("y^2"));

        // Nonlinear Hamiltonian: P = y, Q = x - x^2 => H = 1/3*x^3 - 1/2*x^2 + 1/2*y^2
        let p2 = Poly2::from_terms(vec![(0, 1, RBig::from(1))]);
        let q2 = Poly2::from_terms(vec![(1, 0, RBig::from(1)), (2, 0, RBig::from(-1))]);
        let h2 = Poly2::hamiltonian(&p2, &q2).expect("duffing homoclinic is Hamiltonian");
        assert_eq!(h2.partial_y(), p2);
        assert_eq!(h2.partial_x().neg_val(), q2);

        // Non-Hamiltonian: P = x, Q = y
        let pn = Poly2::from_terms(vec![(1, 0, RBig::from(1))]);
        let qn = Poly2::from_terms(vec![(0, 1, RBig::from(1))]);
        assert!(Poly2::hamiltonian(&pn, &qn).is_none());
    }
}
