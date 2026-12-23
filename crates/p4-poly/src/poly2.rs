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
}
