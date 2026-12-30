use crate::RealScalar;

/// Dense univariate polynomial $P(x) = \sum_{k=0}^{d} c_k x^k$ stored contiguously.
///
/// Evaluated exclusively with Horner's method (zero `pow()` calls).
#[derive(Clone, Debug, PartialEq)]
pub struct Poly1<T> {
    /// `coeffs[k]` is the coefficient of `x^k`. Trailing zeros are trimmed.
    coeffs: Vec<T>,
}

impl<T: RealScalar> Poly1<T> {
    /// Zero polynomial.
    pub fn zero() -> Self {
        Self { coeffs: Vec::new() }
    }

    /// Construct from `(exponent, coeff)` pairs, summing duplicates and trimming trailing zeros.
    pub fn from_terms(terms: &[(usize, T)], prototype: &T) -> Self {
        let Some(max_deg) = terms.iter().map(|(e, _)| *e).max() else {
            return Self::zero();
        };
        let len = max_deg.checked_add(1).expect("polynomial degree overflow");
        let mut coeffs = vec![prototype.zero_like(); len];
        for (exp, coeff) in terms {
            coeffs[*exp] = coeffs[*exp].add_ref(coeff);
        }
        Self::from_dense(coeffs)
    }

    /// Construct directly from dense coefficients `[c_0, c_1, ...]`, trimming trailing zeros.
    pub fn from_dense(mut coeffs: Vec<T>) -> Self {
        while coeffs.last().is_some_and(RealScalar::is_zero) {
            coeffs.pop();
        }
        Self { coeffs }
    }

    /// Returns `true` if identically zero.
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    /// Polynomial degree, or `None` for the zero polynomial.
    #[inline]
    pub fn degree(&self) -> Option<usize> {
        self.coeffs.len().checked_sub(1)
    }

    /// Dense coefficient slice `[c_0, c_1, ...]`.
    #[inline]
    pub fn coeffs(&self) -> &[T] {
        &self.coeffs
    }

    /// Coefficient of `x^exp`, returning zero if beyond degree.
    pub fn coeff(&self, exp: usize, prototype: &T) -> T {
        self.coeffs
            .get(exp)
            .cloned()
            .unwrap_or_else(|| prototype.zero_like())
    }

    /// Returns `true` if every coefficient is finite.
    pub fn all_finite(&self) -> bool {
        self.coeffs.iter().all(RealScalar::is_finite)
    }

    /// Evaluate $P(x)$ via Horner's method.
    pub fn eval(&self, x: &T) -> T {
        let Some((last, rest)) = self.coeffs.split_last() else {
            return x.zero_like();
        };
        let mut acc = last.clone();
        for c in rest.iter().rev() {
            acc = acc.mul_ref(x).add_ref(c);
        }
        acc
    }

    /// Evaluate $P'(x)$ via Horner's method without allocating a derivative polynomial.
    pub fn eval_deriv(&self, x: &T) -> T {
        if self.coeffs.len() <= 1 {
            return x.zero_like();
        }
        let mut idx = self.coeffs.len() - 1;
        let mut acc = self.coeffs[idx].mul_ref(&x.usize_like(idx));
        while idx > 1 {
            idx -= 1;
            let term = self.coeffs[idx].mul_ref(&x.usize_like(idx));
            acc = acc.mul_ref(x).add_ref(&term);
        }
        acc
    }

    /// Return the formal derivative $P'(x)$.
    pub fn deriv(&self) -> Self {
        if self.coeffs.len() <= 1 {
            return Self::zero();
        }
        let proto = &self.coeffs[0];
        let coeffs = self
            .coeffs
            .iter()
            .enumerate()
            .skip(1)
            .map(|(k, c)| c.mul_ref(&proto.usize_like(k)))
            .collect();
        Self::from_dense(coeffs)
    }

    /// Construct a constant polynomial `c`.
    pub fn from_scalar(c: T) -> Self {
        if c.is_zero() {
            Self::zero()
        } else {
            Self { coeffs: vec![c] }
        }
    }

    /// Leading coefficient (highest degree term), or `None` for the zero polynomial.
    #[inline]
    pub fn leading_coeff(&self) -> Option<&T> {
        self.coeffs.last()
    }

    /// Return `-self`.
    pub fn neg_val(&self) -> Self {
        Self {
            coeffs: self.coeffs.iter().map(RealScalar::neg_val).collect(),
        }
    }

    /// Return `self + rhs`.
    pub fn add_ref(&self, rhs: &Self) -> Self {
        let len = self.coeffs.len().max(rhs.coeffs.len());
        let Some(proto) = self.coeffs.first().or_else(|| rhs.coeffs.first()) else {
            return Self::zero();
        };
        let mut out = Vec::with_capacity(len);
        for k in 0..len {
            let a = self.coeffs.get(k);
            let b = rhs.coeffs.get(k);
            let sum = match (a, b) {
                (Some(x), Some(y)) => x.add_ref(y),
                (Some(x), None) => x.clone(),
                (None, Some(y)) => y.clone(),
                (None, None) => proto.zero_like(),
            };
            out.push(sum);
        }
        Self::from_dense(out)
    }

    /// Return `self - rhs`.
    pub fn sub_ref(&self, rhs: &Self) -> Self {
        self.add_ref(&rhs.neg_val())
    }

    /// Return `factor * self`.
    pub fn scale(&self, factor: &T) -> Self {
        if factor.is_zero() || self.is_zero() {
            return Self::zero();
        }
        Self::from_dense(self.coeffs.iter().map(|c| c.mul_ref(factor)).collect())
    }

    /// Return `self * rhs`.
    pub fn mul_ref(&self, rhs: &Self) -> Self {
        if self.is_zero() || rhs.is_zero() {
            return Self::zero();
        }
        let proto = &self.coeffs[0];
        let mut out = vec![proto.zero_like(); self.coeffs.len() + rhs.coeffs.len() - 1];
        for (i, a) in self.coeffs.iter().enumerate() {
            if a.is_zero() {
                continue;
            }
            for (j, b) in rhs.coeffs.iter().enumerate() {
                if b.is_zero() {
                    continue;
                }
                let prod = a.mul_ref(b);
                out[i + j] = out[i + j].add_ref(&prod);
            }
        }
        Self::from_dense(out)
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

    /// Make polynomial monic (leading coefficient `1`). Zero stays zero.
    pub fn monic(&self) -> Self {
        let Some(lc) = self.leading_coeff() else {
            return Self::zero();
        };
        if lc.is_zero() {
            return Self::zero();
        }
        let inv = lc.one_like().div_ref(lc);
        self.scale(&inv)
    }

    /// Euclidean division returning `(quotient, remainder)` over a field scalar `T`.
    /// Returns `None` if `rhs` is zero.
    pub fn div_rem(&self, rhs: &Self) -> Option<(Self, Self)> {
        let b_deg = rhs.degree()?;
        let b_lc = rhs.leading_coeff()?;
        let proto = b_lc.zero_like();
        let mut rem = self.coeffs.clone();
        if rem.len() <= b_deg {
            return Some((Self::zero(), self.clone()));
        }
        let mut quot = vec![proto.zero_like(); rem.len() - b_deg];
        while rem.len() > b_deg {
            let cur_deg = rem.len() - 1;
            let coeff = rem[cur_deg].div_ref(b_lc);
            let q_idx = cur_deg - b_deg;
            quot[q_idx] = coeff.clone();
            rem.pop();
            for (j, rc) in rhs.coeffs.iter().enumerate().take(b_deg) {
                let prod = coeff.mul_ref(rc);
                rem[q_idx + j] = rem[q_idx + j].sub_ref(&prod);
            }
            while rem.last().is_some_and(RealScalar::is_zero) {
                rem.pop();
            }
        }
        Some((Self::from_dense(quot), Self::from_dense(rem)))
    }

    /// Compose `self(inner(x))` via Horner's method.
    pub fn compose(&self, inner: &Self, proto: &T) -> Self {
        let Some((last, rest)) = self.coeffs.split_last() else {
            return Self::zero();
        };
        let mut acc = Self::from_scalar(last.clone());
        for c in rest.iter().rev() {
            acc = acc.mul_ref(inner).add_ref(&Self::from_scalar(c.clone()));
            if acc.is_zero() {
                acc = Self::from_scalar(proto.zero_like());
            }
        }
        Self::from_dense(acc.coeffs)
    }

    /// Evaluate $P(z)$ at a complex point via Horner's method.
    pub fn eval_complex(&self, z: &crate::Complex<T>, proto: &T) -> crate::Complex<T> {
        let Some((last, rest)) = self.coeffs.split_last() else {
            return crate::Complex::zero_like(proto);
        };
        let mut acc = crate::Complex::from_real(last.clone());
        for c in rest.iter().rev() {
            acc = acc
                .mul_ref(z)
                .add_ref(&crate::Complex::from_real(c.clone()));
        }
        acc
    }

    /// Evaluate $P'(z)$ at a complex point via Horner's method.
    pub fn eval_deriv_complex(&self, z: &crate::Complex<T>, proto: &T) -> crate::Complex<T> {
        if self.coeffs.len() <= 1 {
            return crate::Complex::zero_like(proto);
        }
        let mut idx = self.coeffs.len() - 1;
        let mut acc = crate::Complex::from_real(self.coeffs[idx].mul_ref(&proto.usize_like(idx)));
        while idx > 1 {
            idx -= 1;
            let term = crate::Complex::from_real(self.coeffs[idx].mul_ref(&proto.usize_like(idx)));
            acc = acc.mul_ref(z).add_ref(&term);
        }
        acc
    }
}

/// Format a floating-point univariate polynomial in ascending degree order
/// (matching standard Taylor expansion form, e.g. `"t - 0.5*t^2 + 2*t^3"`).
pub fn format_poly1_f64(poly: &Poly1<f64>, var: &str) -> String {
    let mut out = String::new();
    let mut first = true;
    for (deg, &c) in poly.coeffs().iter().enumerate() {
        if !c.is_finite() || c.abs() <= 1e-14 {
            continue;
        }
        let neg = c < 0.0;
        let a = c.abs();
        let is_one = (a - 1.0).abs() <= 1e-12;
        let mag_str = if (1e-4..1e6).contains(&a) {
            let rounded = (a * 1e6).round() / 1e6;
            format!("{rounded}")
        } else {
            format!("{a:.4e}")
        };
        if first {
            if neg {
                out.push('-');
            }
            first = false;
        } else if neg {
            out.push_str(" - ");
        } else {
            out.push_str(" + ");
        }
        match deg {
            0 => out.push_str(&mag_str),
            1 => {
                if is_one {
                    out.push_str(var);
                } else {
                    out.push_str(&mag_str);
                    out.push('*');
                    out.push_str(var);
                }
            }
            k => {
                if is_one {
                    out.push_str(&format!("{var}^{k}"));
                } else {
                    out.push_str(&format!("{mag_str}*{var}^{k}"));
                }
            }
        }
    }
    if first {
        "0".to_owned()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dashu_ratio::RBig;

    #[test]
    fn poly1_horner_eval_and_deriv() {
        // P(x) = 3 - 2x + 5x^3
        let p = Poly1::from_terms(&[(0, 3.0), (1, -2.0), (3, 5.0)], &0.0);
        assert_eq!(p.degree(), Some(3));
        let x = 1.5;
        let expected = 3.0 - 2.0 * x + 5.0 * x * x * x;
        let expected_d = -2.0 + 15.0 * x * x;
        assert!((p.eval(&x) - expected).abs() < 1e-12);
        assert!((p.eval_deriv(&x) - expected_d).abs() < 1e-12);
        assert!((p.deriv().eval(&x) - expected_d).abs() < 1e-12);

        // Exact rational check
        let pr = Poly1::from_terms(&[(2, RBig::from_parts(1.into(), 3u8.into()))], &RBig::ZERO);
        let xr = RBig::from(3);
        assert_eq!(pr.eval(&xr), RBig::from(3));
        assert_eq!(pr.eval_deriv(&xr), RBig::from(2));
    }

    #[test]
    fn format_poly1_f64_formats_taylor_ascending() {
        assert_eq!(format_poly1_f64(&Poly1::zero(), "t"), "0");
        assert_eq!(
            format_poly1_f64(
                &Poly1::from_dense(vec![1e-16, f64::NAN, f64::INFINITY]),
                "t"
            ),
            "0"
        );
        assert_eq!(
            format_poly1_f64(&Poly1::from_dense(vec![-2.5]), "t"),
            "-2.5"
        );
        assert_eq!(
            format_poly1_f64(&Poly1::from_dense(vec![0.0, 1.0, -0.5, 2.0]), "t"),
            "t - 0.5*t^2 + 2*t^3"
        );
        assert_eq!(
            format_poly1_f64(&Poly1::from_dense(vec![0.0, -1.0, 1.0, -1.0]), "u"),
            "-u + u^2 - u^3"
        );
        assert_eq!(
            format_poly1_f64(&Poly1::from_dense(vec![0.0, 1e-8, -2e7]), "t"),
            "1.0000e-8*t - 2.0000e7*t^2"
        );
    }
}
