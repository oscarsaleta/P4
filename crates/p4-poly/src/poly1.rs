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
}
