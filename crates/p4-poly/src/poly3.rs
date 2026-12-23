use crate::RealScalar;

/// Sparse sorted trivariate polynomial $P(r, c, s) = \sum a_{i,j,k} r^i c^j s^k$.
///
/// Used primarily for Poincaré–Lyapunov cylinder coordinates `(r, cos θ, sin θ)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Poly3<T> {
    terms: Vec<(usize, usize, usize, T)>,
}

impl<T: RealScalar> Poly3<T> {
    /// Zero polynomial.
    pub fn zero() -> Self {
        Self { terms: Vec::new() }
    }

    /// Construct from `(er, eco, esi, coeff)` terms, sorting and merging duplicates.
    pub fn from_terms(mut terms: Vec<(usize, usize, usize, T)>) -> Self {
        terms.sort_unstable_by_key(|(er, eco, esi, _)| (*er, *eco, *esi));
        let mut merged: Vec<(usize, usize, usize, T)> = Vec::with_capacity(terms.len());
        for (er, eco, esi, c) in terms {
            if c.is_zero() {
                continue;
            }
            if let Some(last) = merged.last_mut() {
                if last.0 == er && last.1 == eco && last.2 == esi {
                    last.3 = last.3.add_ref(&c);
                    if last.3.is_zero() {
                        merged.pop();
                    }
                    continue;
                }
            }
            merged.push((er, eco, esi, c));
        }
        Self { terms: merged }
    }

    /// Returns `true` if identically zero.
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// Canonical sorted term slice `(e_r, e_co, e_si, coeff)`.
    #[inline]
    pub fn terms(&self) -> &[(usize, usize, usize, T)] {
        &self.terms
    }

    /// Total degree, or `None` for the zero polynomial.
    pub fn degree(&self) -> Option<usize> {
        self.terms.iter().map(|(er, ec, es, _)| er + ec + es).max()
    }

    /// Returns `true` if every coefficient is finite.
    pub fn all_finite(&self) -> bool {
        self.terms.iter().all(|(_, _, _, c)| c.is_finite())
    }

    /// Evaluate $P(r, c, s)$ directly using binary exponentiation.
    pub fn eval(&self, r: &T, co: &T, si: &T) -> T {
        let mut acc = r.zero_like();
        for (er, ec, es, c) in &self.terms {
            let term = c
                .mul_ref(&r.pow_usize(*er))
                .mul_ref(&co.pow_usize(*ec))
                .mul_ref(&si.pow_usize(*es));
            acc = acc.add_ref(&term);
        }
        acc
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
        combined.extend(
            rhs.terms
                .iter()
                .map(|(er, ec, es, c)| (*er, *ec, *es, c.neg_val())),
        );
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
                .map(|(er, ec, es, c)| (*er, *ec, *es, c.mul_ref(factor)))
                .collect(),
        )
    }
}

impl Poly3<crate::RBig> {
    /// Convert an exact rational polynomial to `f64`.
    pub fn to_f64(&self) -> Poly3<f64> {
        Poly3::from_terms(
            self.terms
                .iter()
                .map(|(er, ec, es, c)| {
                    (
                        *er,
                        *ec,
                        *es,
                        crate::MpFloat::from_rbig(c, 20).to_f64_lossy(),
                    )
                })
                .collect(),
        )
    }
}
