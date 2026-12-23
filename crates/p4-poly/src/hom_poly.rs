use crate::{Complex, PolyError, RealScalar};

/// Dense homogeneous polynomial of total degree `d` in `(z, w)`:
///
/// $$H(z, w) = \sum_{p=0}^{d} c_p z^p w^{d-p}.$$
///
/// Stored contiguously with `coeffs.len() == d + 1`.
#[derive(Clone, Debug, PartialEq)]
pub struct HomPoly2<T> {
    degree: usize,
    coeffs: Vec<T>,
}

impl<T: RealScalar> HomPoly2<Complex<T>> {
    /// Zero homogeneous polynomial of total degree `degree`.
    pub fn zero(degree: usize, proto: &T) -> Self {
        Self {
            degree,
            coeffs: vec![Complex::zero_like(proto); degree + 1],
        }
    }

    /// Constant homogeneous polynomial `1` of degree `0`.
    pub fn one(proto: &T) -> Self {
        Self {
            degree: 0,
            coeffs: vec![Complex::one_like(proto)],
        }
    }

    /// Construct from `(deg_z, deg_w, coeff)` terms, validating total degree and summing duplicates.
    pub fn from_terms(
        degree: usize,
        terms: &[(usize, usize, Complex<T>)],
        proto: &T,
    ) -> Result<Self, PolyError> {
        let mut out = Self::zero(degree, proto);
        for (deg_z, deg_w, c) in terms {
            if deg_z.checked_add(*deg_w) != Some(degree) {
                return Err(PolyError::HomogeneousDegreeMismatch {
                    deg_z: *deg_z,
                    deg_w: *deg_w,
                    expected: degree,
                });
            }
            out.coeffs[*deg_z] = out.coeffs[*deg_z].add_ref(c);
        }
        Ok(out)
    }

    /// Total degree `d`.
    #[inline]
    pub fn degree(&self) -> usize {
        self.degree
    }

    /// Coefficient slice `[c_0, c_1, ..., c_d]` where `c_p` multiplies `z^p w^(d-p)`.
    #[inline]
    pub fn coeffs(&self) -> &[Complex<T>] {
        &self.coeffs
    }

    /// Mutable coefficient slice.
    #[inline]
    pub fn coeffs_mut(&mut self) -> &mut [Complex<T>] {
        &mut self.coeffs
    }

    /// Returns `true` if every coefficient is identically zero.
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.coeffs.iter().all(Complex::is_zero)
    }

    /// Returns `true` if every coefficient is finite.
    #[inline]
    pub fn all_finite(&self) -> bool {
        self.coeffs.iter().all(Complex::is_finite)
    }

    /// Add `rhs` in place. Panics if degrees differ.
    pub fn add_assign(&mut self, rhs: &Self) {
        assert_eq!(self.degree, rhs.degree, "homogeneous degree mismatch");
        for (a, b) in self.coeffs.iter_mut().zip(rhs.coeffs.iter()) {
            *a = a.add_ref(b);
        }
    }

    /// Subtract `rhs` in place. Panics if degrees differ.
    pub fn sub_assign(&mut self, rhs: &Self) {
        assert_eq!(self.degree, rhs.degree, "homogeneous degree mismatch");
        for (a, b) in self.coeffs.iter_mut().zip(rhs.coeffs.iter()) {
            *a = a.sub_ref(b);
        }
    }

    /// Multiply two homogeneous polynomials via 1D convolution.
    pub fn convolve(&self, rhs: &Self, proto: &T) -> Self {
        let out_deg = self.degree + rhs.degree;
        let mut coeffs = vec![Complex::zero_like(proto); out_deg + 1];
        for (i, a) in self.coeffs.iter().enumerate() {
            if a.is_zero() {
                continue;
            }
            for (j, b) in rhs.coeffs.iter().enumerate() {
                if b.is_zero() {
                    continue;
                }
                let prod = a.mul_ref(b);
                coeffs[i + j] = coeffs[i + j].add_ref(&prod);
            }
        }
        Self {
            degree: out_deg,
            coeffs,
        }
    }

    /// Formal partial derivative $\partial_z H(z, w)$ (degree drops by 1).
    pub fn diff_z(&self, proto: &T) -> Self {
        if self.degree == 0 {
            return Self::zero(0, proto);
        }
        let out_deg = self.degree - 1;
        let mut coeffs = Vec::with_capacity(out_deg + 1);
        for (p, coeff) in self.coeffs.iter().enumerate().take(self.degree + 1).skip(1) {
            let factor = proto.usize_like(p);
            coeffs.push(coeff.scale_real(&factor));
        }
        Self {
            degree: out_deg,
            coeffs,
        }
    }

    /// Apply P4's integrating-factor operator $G$:
    ///
    /// $$G(c\,z^p w^q) = \begin{cases} \frac{2}{p - q} c\,z^p w^q & p \neq q, \\ 0 & p = q. \end{cases}$$
    pub fn apply_g(&self, proto: &T) -> Self {
        let d = self.degree as i64;
        let two = proto.i64_like(2);
        let mut coeffs = Vec::with_capacity(self.degree + 1);
        for (p, c) in self.coeffs.iter().enumerate() {
            let diff = 2 * (p as i64) - d;
            if diff == 0 || c.is_zero() {
                coeffs.push(Complex::zero_like(proto));
            } else {
                let factor = two.div_i64(diff);
                coeffs.push(c.scale_real(&factor));
            }
        }
        Self {
            degree: self.degree,
            coeffs,
        }
    }

    /// Conjugate and swap variables: $\overline{H(z, w)} = \sum \overline{c_{d-p}} z^p w^{d-p}$.
    pub fn conj_swap(&self) -> Self {
        let coeffs = self.coeffs.iter().rev().map(Complex::conj).collect();
        Self {
            degree: self.degree,
            coeffs,
        }
    }

    /// Compute the P4 operator $T(f, g) = \operatorname{Im}\!\big(G(\partial_z(f \cdot g))\big) = \frac{u - \bar{u}}{2i}$,
    /// matching `Imgz` / `Regz` in `src-gui/lyapunov/lypcoeff.cpp`.
    pub fn imgz_operator(f: &Self, g: &Self, proto: &T) -> Self {
        let prod = f.convolve(g, proto);
        let dz = prod.diff_z(proto);
        let u = dz.apply_g(proto);
        let u_conj = u.conj_swap();
        let half = proto.one_like().half();
        let coeffs = u
            .coeffs
            .iter()
            .zip(u_conj.coeffs.iter())
            .map(|(a, b)| a.sub_ref(b).mul_neg_i().scale_real(&half))
            .collect();
        Self {
            degree: u.degree,
            coeffs,
        }
    }

    /// Directly compute $[z^k w^k]\,\partial_z(f \cdot g) = (k + 1)\,[z^{k+1} w^k](f \cdot g)$
    /// in $O(\min(\deg f, \deg g))$ without allocating the full convolution.
    pub fn diag_diff_z_coeff(f: &Self, g: &Self, k: usize, proto: &T) -> Complex<T> {
        let target_p = k + 1;
        let out_deg = f.degree + g.degree;
        if out_deg != 2 * k + 1 || target_p > out_deg {
            return Complex::zero_like(proto);
        }
        let i_start = target_p.saturating_sub(g.degree);
        let i_end = target_p.min(f.degree);
        let mut sum = Complex::zero_like(proto);
        for (i, f_coeff) in f.coeffs.iter().enumerate().take(i_end + 1).skip(i_start) {
            let j = target_p - i;
            let prod = f_coeff.mul_ref(&g.coeffs[j]);
            sum = sum.add_ref(&prod);
        }
        let factor = proto.usize_like(k + 1);
        sum.scale_real(&factor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dashu_ratio::RBig;

    #[test]
    fn imgz_operator_is_hermitian_real() {
        let p = RBig::ZERO;
        let f = HomPoly2::from_terms(
            1,
            &[
                (1, 0, Complex::new(RBig::from(2), RBig::from(-3))),
                (0, 1, Complex::new(RBig::from(2), RBig::from(3))),
            ],
            &p,
        )
        .unwrap();
        let g = HomPoly2::from_terms(
            2,
            &[
                (2, 0, Complex::new(RBig::from(1), RBig::from(4))),
                (1, 1, Complex::new(RBig::from(-2), RBig::from(5))),
                (0, 2, Complex::new(RBig::from(3), RBig::from(-1))),
            ],
            &p,
        )
        .unwrap();
        let t = HomPoly2::imgz_operator(&f, &g, &p);
        assert_eq!(t.degree(), 2);
        // Must satisfy T == conj_swap(T) (real-valued on w = conj(z))
        assert_eq!(t, t.conj_swap());
    }

    #[test]
    fn diag_diff_z_matches_full_convolution() {
        let p = RBig::ZERO;
        let f = HomPoly2::from_terms(
            2,
            &[
                (2, 0, Complex::new(RBig::from(1), RBig::from(2))),
                (1, 1, Complex::new(RBig::from(-3), RBig::from(1))),
                (0, 2, Complex::new(RBig::from(4), RBig::from(-5))),
            ],
            &p,
        )
        .unwrap();
        let g = HomPoly2::from_terms(
            3,
            &[
                (3, 0, Complex::new(RBig::from(2), RBig::from(-1))),
                (2, 1, Complex::new(RBig::from(5), RBig::from(3))),
                (1, 2, Complex::new(RBig::from(-1), RBig::from(2))),
                (0, 3, Complex::new(RBig::from(7), RBig::from(-4))),
            ],
            &p,
        )
        .unwrap();
        let k = 2; // deg(f*g) = 5 = 2*2 + 1
        let full = f.convolve(&g, &p).diff_z(&p);
        assert_eq!(full.coeffs()[k], HomPoly2::diag_diff_z_coeff(&f, &g, k, &p));
    }
}
