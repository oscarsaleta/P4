use crate::RealScalar;

/// Complex number over a generic real scalar `T`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Complex<T> {
    pub re: T,
    pub im: T,
}

impl<T: RealScalar> Complex<T> {
    #[inline]
    pub fn new(re: T, im: T) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn zero_like(proto: &T) -> Self {
        Self {
            re: proto.zero_like(),
            im: proto.zero_like(),
        }
    }

    #[inline]
    pub fn one_like(proto: &T) -> Self {
        Self {
            re: proto.one_like(),
            im: proto.zero_like(),
        }
    }

    #[inline]
    pub fn from_real(re: T) -> Self {
        let im = re.zero_like();
        Self { re, im }
    }

    #[inline]
    pub fn conj(&self) -> Self {
        Self {
            re: self.re.clone(),
            im: self.im.neg_val(),
        }
    }

    #[inline]
    pub fn is_zero(&self) -> bool {
        self.re.is_zero() && self.im.is_zero()
    }

    #[inline]
    pub fn is_finite(&self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    #[inline]
    pub fn neg_val(&self) -> Self {
        Self {
            re: self.re.neg_val(),
            im: self.im.neg_val(),
        }
    }

    #[inline]
    pub fn add_ref(&self, rhs: &Self) -> Self {
        Self {
            re: self.re.add_ref(&rhs.re),
            im: self.im.add_ref(&rhs.im),
        }
    }

    #[inline]
    pub fn sub_ref(&self, rhs: &Self) -> Self {
        Self {
            re: self.re.sub_ref(&rhs.re),
            im: self.im.sub_ref(&rhs.im),
        }
    }

    #[inline]
    pub fn mul_ref(&self, rhs: &Self) -> Self {
        let ac = self.re.mul_ref(&rhs.re);
        let bd = self.im.mul_ref(&rhs.im);
        let ad = self.re.mul_ref(&rhs.im);
        let bc = self.im.mul_ref(&rhs.re);
        Self {
            re: ac.sub_ref(&bd),
            im: ad.add_ref(&bc),
        }
    }

    #[inline]
    pub fn scale_real(&self, factor: &T) -> Self {
        Self {
            re: self.re.mul_ref(factor),
            im: self.im.mul_ref(factor),
        }
    }

    /// Multiply by `-i`: `(a + bi) * (-i) = b - ai`.
    #[inline]
    pub fn mul_neg_i(&self) -> Self {
        Self {
            re: self.im.clone(),
            im: self.re.neg_val(),
        }
    }

    /// Multiply by `i`: `(a + bi) * i = -b + ai`.
    #[inline]
    pub fn mul_i(&self) -> Self {
        Self {
            re: self.im.neg_val(),
            im: self.re.clone(),
        }
    }

    #[inline]
    pub fn div_i64(&self, n: i64) -> Self {
        Self {
            re: self.re.div_i64(n),
            im: self.im.div_i64(n),
        }
    }
}
