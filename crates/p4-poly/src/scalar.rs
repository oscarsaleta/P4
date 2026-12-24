use std::cmp::Ordering;
use std::fmt::Debug;
use std::str::FromStr;

use dashu_base::{Abs, Approximation};
use dashu_float::round::mode::HalfAway;
use dashu_float::{Context, DBig};
use dashu_int::IBig;
use dashu_ratio::RBig;

use crate::PolyError;

/// Abstraction over real scalar arithmetic used in P4 polynomial engines.
///
/// Constructors such as [`zero_like`](Self::zero_like) and [`one_like`](Self::one_like)
/// take a prototype `&self` so stateful scalars (notably [`MpFloat`]) propagate
/// working precision without relying on global mutable state.
pub trait RealScalar: Clone + Debug + PartialEq + PartialOrd {
    /// Return `0` with the same configuration/precision as `self`.
    fn zero_like(&self) -> Self;
    /// Return `1` with the same configuration/precision as `self`.
    fn one_like(&self) -> Self;
    /// Convert a signed integer to `Self` with the same configuration/precision as `self`.
    fn i64_like(&self, n: i64) -> Self;
    /// Convert an unsigned integer to `Self` with the same configuration/precision as `self`.
    fn usize_like(&self, n: usize) -> Self;

    /// Returns `true` if this value is identically zero.
    fn is_zero(&self) -> bool;
    /// Returns `true` if this value is finite (neither NaN nor ±infinity).
    fn is_finite(&self) -> bool;

    /// Absolute value.
    fn abs(&self) -> Self;
    /// Negation.
    fn neg_val(&self) -> Self;

    /// Addition.
    fn add_ref(&self, rhs: &Self) -> Self;
    /// Subtraction.
    fn sub_ref(&self, rhs: &Self) -> Self;
    /// Multiplication.
    fn mul_ref(&self, rhs: &Self) -> Self;
    /// Division.
    fn div_ref(&self, rhs: &Self) -> Self;

    /// Divide by a nonzero signed integer `n`.
    fn div_i64(&self, n: i64) -> Self {
        let denom = self.i64_like(n);
        self.div_ref(&denom)
    }

    /// Multiply by `1/2`.
    fn half(&self) -> Self {
        self.div_i64(2)
    }

    /// Raise `self` to a non-negative integer power via binary exponentiation.
    fn pow_usize(&self, mut exp: usize) -> Self {
        let mut result = self.one_like();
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
}

impl RealScalar for f64 {
    #[inline]
    fn zero_like(&self) -> Self {
        0.0
    }

    #[inline]
    fn one_like(&self) -> Self {
        1.0
    }

    #[inline]
    fn i64_like(&self, n: i64) -> Self {
        n as f64
    }

    #[inline]
    fn usize_like(&self, n: usize) -> Self {
        n as f64
    }

    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0.0
    }

    #[inline]
    fn is_finite(&self) -> bool {
        f64::is_finite(*self)
    }

    #[inline]
    fn abs(&self) -> Self {
        f64::abs(*self)
    }

    #[inline]
    fn neg_val(&self) -> Self {
        -*self
    }

    #[inline]
    fn add_ref(&self, rhs: &Self) -> Self {
        *self + *rhs
    }

    #[inline]
    fn sub_ref(&self, rhs: &Self) -> Self {
        *self - *rhs
    }

    #[inline]
    fn mul_ref(&self, rhs: &Self) -> Self {
        *self * *rhs
    }

    #[inline]
    fn div_ref(&self, rhs: &Self) -> Self {
        *self / *rhs
    }

    #[inline]
    fn half(&self) -> Self {
        *self * 0.5
    }
}

impl RealScalar for RBig {
    #[inline]
    fn zero_like(&self) -> Self {
        RBig::ZERO
    }

    #[inline]
    fn one_like(&self) -> Self {
        RBig::ONE
    }

    #[inline]
    fn i64_like(&self, n: i64) -> Self {
        RBig::from(n)
    }

    #[inline]
    fn usize_like(&self, n: usize) -> Self {
        RBig::from(n)
    }

    #[inline]
    fn is_zero(&self) -> bool {
        self.numerator().is_zero()
    }

    #[inline]
    fn is_finite(&self) -> bool {
        true
    }

    #[inline]
    fn abs(&self) -> Self {
        if self < &RBig::ZERO {
            -self.clone()
        } else {
            self.clone()
        }
    }

    #[inline]
    fn neg_val(&self) -> Self {
        -self.clone()
    }

    #[inline]
    fn add_ref(&self, rhs: &Self) -> Self {
        self + rhs
    }

    #[inline]
    fn sub_ref(&self, rhs: &Self) -> Self {
        self - rhs
    }

    #[inline]
    fn mul_ref(&self, rhs: &Self) -> Self {
        self * rhs
    }

    #[inline]
    fn div_ref(&self, rhs: &Self) -> Self {
        self / rhs
    }
}

/// Pure-Rust arbitrary-precision decimal floating-point scalar backed by `dashu-float`.
///
/// Every value carries its own decimal working precision (`prec_digits >= 1`), and
/// every arithmetic operation evaluates through an explicit [`Context<HalfAway>`]
/// at `max(lhs.prec_digits, rhs.prec_digits)` so precision never explodes or leaks
/// into global state.
#[derive(Clone, Debug)]
pub struct MpFloat {
    val: DBig,
    prec_digits: usize,
}

impl MpFloat {
    /// Construct `0` with `prec_digits` decimal digits of working precision.
    pub fn zero(prec_digits: usize) -> Self {
        let prec = prec_digits.max(1);
        Self {
            val: DBig::ZERO,
            prec_digits: prec,
        }
    }

    /// Construct an integer value with `prec_digits` decimal digits of working precision.
    pub fn from_i64(n: i64, prec_digits: usize) -> Self {
        let prec = prec_digits.max(1);
        let raw = DBig::from(n);
        let rounded = raw.with_precision(prec).value();
        Self {
            val: rounded,
            prec_digits: prec,
        }
    }

    /// Construct a value from an exact [`RBig`] rational rounded to `prec_digits`
    /// significant decimal digits.
    pub fn from_rbig(r: &RBig, prec_digits: usize) -> Self {
        let prec = prec_digits.max(1);
        let num = DBig::from(r.numerator().clone());
        let den = DBig::from(IBig::from(r.denominator().clone()));
        let ctx = Context::<HalfAway>::new(prec);
        Self::apply_ctx(ctx.div(num.repr(), den.repr()), prec)
    }

    /// Construct a value from a decimal string (e.g. `"-1.25e-400"`) rounded to
    /// `prec_digits` significant decimal digits.
    pub fn parse_decimal(input: &str, prec_digits: usize) -> Result<Self, PolyError> {
        if prec_digits == 0 {
            return Err(PolyError::InvalidPrecision(prec_digits));
        }
        let trimmed = input.trim();
        let parsed = DBig::from_str(trimmed).map_err(|e| PolyError::InvalidDecimal {
            input: trimmed.to_owned(),
            reason: format!("{e:?}"),
        })?;
        let val = if parsed.repr().is_infinite() || parsed.repr().significand().is_zero() {
            parsed
        } else {
            parsed.with_precision(prec_digits).value()
        };
        Ok(Self { val, prec_digits })
    }

    /// Return the working precision in decimal digits.
    #[inline]
    pub fn prec_digits(&self) -> usize {
        self.prec_digits
    }

    /// Access the underlying `dashu_float::DBig`.
    #[inline]
    pub fn as_dbig(&self) -> &DBig {
        &self.val
    }

    /// Format in scientific notation preserving full decimal precision so even
    /// subnormal-for-`f64` values (e.g. `2e-400`) never underflow to `0.000000e+00`.
    pub fn to_scientific_string(&self) -> String {
        if self.val.repr().is_infinite() {
            return format!("{}", self.val);
        }
        if self.val.repr().significand().is_zero() {
            return "0e0".to_owned();
        }
        format!("{:e}", self.val)
    }

    /// Format in scientific notation rounded to at most `sig_digits` significant
    /// decimal digits (`>= 1`). Always outputs a nonzero significand for nonzero values.
    pub fn to_scientific_string_prec(&self, sig_digits: usize) -> String {
        if self.val.repr().is_infinite() {
            return format!("{}", self.val);
        }
        if self.val.repr().significand().is_zero() {
            return "0e0".to_owned();
        }
        let frac = sig_digits.saturating_sub(1);
        format!("{:.frac$e}", self.val)
    }

    /// Convert to `f64` (lossy when `prec_digits > 15` or exponent is out of range).
    pub fn to_f64_lossy(&self) -> f64 {
        if self.val.repr().is_infinite() {
            return if self.val < DBig::ZERO {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }
        if self.val.repr().significand().is_zero() {
            return 0.0;
        }
        self.to_scientific_string_prec(17)
            .parse::<f64>()
            .unwrap_or(f64::NAN)
    }

    /// Construct from a finite `f64` rounded to `prec_digits` significant decimal digits.
    pub fn from_f64(v: f64, prec_digits: usize) -> Result<Self, PolyError> {
        if prec_digits == 0 {
            return Err(PolyError::InvalidPrecision(prec_digits));
        }
        if !v.is_finite() {
            return Err(PolyError::InvalidDecimal {
                input: v.to_string(),
                reason: "non-finite f64".to_owned(),
            });
        }
        if v == 0.0 {
            return Ok(Self::zero(prec_digits));
        }
        Self::parse_decimal(&format!("{v:e}"), prec_digits)
    }

    /// Compute $\sqrt{x}$ to `self.prec_digits` using Newton's method (bounded iterations).
    pub fn sqrt(&self) -> Result<Self, PolyError> {
        if !self.is_finite() {
            return Err(PolyError::InvalidDecimal {
                input: self.to_scientific_string(),
                reason: "sqrt of non-finite value".to_owned(),
            });
        }
        if self.is_zero() {
            return Ok(self.zero_like());
        }
        if self < &self.zero_like() {
            return Err(PolyError::InvalidDecimal {
                input: self.to_scientific_string(),
                reason: "sqrt of negative value".to_owned(),
            });
        }
        let work_prec = self.prec_digits.saturating_add(16);
        let target = Self {
            val: self.val.clone(),
            prec_digits: work_prec,
        };
        let init_f = target.to_f64_lossy();
        let mut x = if init_f.is_finite() && init_f > 0.0 {
            Self::from_f64(init_f.sqrt(), work_prec)?
        } else {
            // Shift exponent by half for subnormal/huge values
            let exp = target.val.repr().exponent();
            let half_exp = exp / 2;
            Self::parse_decimal(&format!("1e{half_exp}"), work_prec)?
        };
        let tol = Self::parse_decimal(&format!("1e-{}", work_prec.saturating_sub(4)), work_prec)?;
        for _ in 0..256 {
            let next = x.add_ref(&target.div_ref(&x)).half();
            let diff = next.sub_ref(&x).abs();
            x = next;
            if diff <= tol.mul_ref(&x.abs()) {
                break;
            }
        }
        Ok(Self {
            val: x.val.with_precision(self.prec_digits).value(),
            prec_digits: self.prec_digits,
        })
    }

    /// Compute $\pi$ to `prec_digits` decimal digits using Machin's formula:
    /// $\pi/4 = 4 \arctan(1/5) - \arctan(1/239)$.
    pub fn pi(prec_digits: usize) -> Self {
        let prec = prec_digits.max(1);
        let work = prec.saturating_add(20);
        let arctan_inv = |k: i64| -> Self {
            let k_val = Self::from_i64(k, work);
            let k2 = k_val.mul_ref(&k_val);
            let mut term = Self::from_i64(1, work).div_ref(&k_val);
            let mut sum = term.clone();
            let tol = Self::parse_decimal(&format!("1e-{}", work.saturating_sub(2)), work)
                .unwrap_or_else(|_| Self::zero(work));
            for n in 1usize..50_000 {
                term = term.div_ref(&k2).neg_val();
                let contrib = term.div_i64((2 * n + 1) as i64);
                sum = sum.add_ref(&contrib);
                if contrib.abs() <= tol {
                    break;
                }
            }
            sum
        };
        let four = Self::from_i64(4, work);
        let pi_over_4 = four.mul_ref(&arctan_inv(5)).sub_ref(&arctan_inv(239));
        let pi_w = four.mul_ref(&pi_over_4);
        Self {
            val: pi_w.val.with_precision(prec).value(),
            prec_digits: prec,
        }
    }

    /// Compute $e^x$ to `self.prec_digits` using argument halving and Taylor series.
    pub fn exp(&self) -> Result<Self, PolyError> {
        if !self.is_finite() {
            return Err(PolyError::InvalidDecimal {
                input: self.to_scientific_string(),
                reason: "exp of non-finite value".to_owned(),
            });
        }
        if self.is_zero() {
            return Ok(self.one_like());
        }
        let work = self.prec_digits.saturating_add(20);
        let mut x = Self {
            val: self.val.clone(),
            prec_digits: work,
        };
        // Halve until |x| <= 1
        let one = Self::from_i64(1, work);
        let mut halvings = 0usize;
        while x.abs() > one {
            x = x.half();
            halvings += 1;
            if halvings > 1000 {
                return Err(PolyError::LimitExceeded(
                    "exp argument magnitude exceeds safe range".to_owned(),
                ));
            }
        }
        let tol = Self::parse_decimal(&format!("1e-{}", work.saturating_sub(2)), work)?;
        let mut sum = one.clone();
        let mut term = one;
        for n in 1usize..10_000 {
            term = term.mul_ref(&x).div_i64(n as i64);
            sum = sum.add_ref(&term);
            if term.abs() <= tol.mul_ref(&sum.abs()) {
                break;
            }
        }
        for _ in 0..halvings {
            sum = sum.mul_ref(&sum);
        }
        Ok(Self {
            val: sum.val.with_precision(self.prec_digits).value(),
            prec_digits: self.prec_digits,
        })
    }

    fn apply_ctx(res: dashu_float::FpResult<DBig>, prec_digits: usize) -> Self {
        let val = match res {
            Ok(Approximation::Exact(v)) | Ok(Approximation::Inexact(v, _)) => v,
            Err(_) => DBig::INFINITY,
        };
        Self { val, prec_digits }
    }
}

impl PartialEq for MpFloat {
    fn eq(&self, other: &Self) -> bool {
        self.val == other.val
    }
}

impl PartialOrd for MpFloat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.val.partial_cmp(&other.val)
    }
}

impl RealScalar for MpFloat {
    #[inline]
    fn zero_like(&self) -> Self {
        Self {
            val: DBig::ZERO,
            prec_digits: self.prec_digits,
        }
    }

    #[inline]
    fn one_like(&self) -> Self {
        Self::from_i64(1, self.prec_digits)
    }

    #[inline]
    fn i64_like(&self, n: i64) -> Self {
        Self::from_i64(n, self.prec_digits)
    }

    #[inline]
    fn usize_like(&self, n: usize) -> Self {
        let prec = self.prec_digits;
        let raw = DBig::from(IBig::from(n));
        Self {
            val: raw.with_precision(prec).value(),
            prec_digits: prec,
        }
    }

    #[inline]
    fn is_zero(&self) -> bool {
        self.val.repr().significand().is_zero()
    }

    #[inline]
    fn is_finite(&self) -> bool {
        !self.val.repr().is_infinite()
    }

    #[inline]
    fn abs(&self) -> Self {
        Self {
            val: self.val.clone().abs(),
            prec_digits: self.prec_digits,
        }
    }

    #[inline]
    fn neg_val(&self) -> Self {
        Self {
            val: -self.val.clone(),
            prec_digits: self.prec_digits,
        }
    }

    fn add_ref(&self, rhs: &Self) -> Self {
        let prec = self.prec_digits.max(rhs.prec_digits).max(1);
        let ctx = Context::<HalfAway>::new(prec);
        Self::apply_ctx(ctx.add(self.val.repr(), rhs.val.repr()), prec)
    }

    fn sub_ref(&self, rhs: &Self) -> Self {
        let prec = self.prec_digits.max(rhs.prec_digits).max(1);
        let ctx = Context::<HalfAway>::new(prec);
        Self::apply_ctx(ctx.sub(self.val.repr(), rhs.val.repr()), prec)
    }

    fn mul_ref(&self, rhs: &Self) -> Self {
        let prec = self.prec_digits.max(rhs.prec_digits).max(1);
        let ctx = Context::<HalfAway>::new(prec);
        Self::apply_ctx(ctx.mul(self.val.repr(), rhs.val.repr()), prec)
    }

    fn div_ref(&self, rhs: &Self) -> Self {
        let prec = self.prec_digits.max(rhs.prec_digits).max(1);
        let ctx = Context::<HalfAway>::new(prec);
        Self::apply_ctx(ctx.div(self.val.repr(), rhs.val.repr()), prec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpfloat_preserves_subnormal_values_and_precision() {
        let tiny = MpFloat::parse_decimal("-2e-400", 80).unwrap();
        assert!(!tiny.is_zero());
        assert!(tiny.is_finite());
        let s = tiny.to_scientific_string();
        assert!(s.contains("-2"), "unexpected format: {s}");
        assert!(s.contains("e-400"), "unexpected format: {s}");

        let one = MpFloat::from_i64(1, 80);
        let sum = one.add_ref(&tiny);
        let diff = sum.sub_ref(&one);
        assert_eq!(diff.prec_digits(), 80);
        // 80 digits cannot resolve 1e-400 relative to 1
        assert!(diff.is_zero());

        let high = MpFloat::from_i64(1, 420);
        let tiny_hi = MpFloat::parse_decimal("3e-400", 420).unwrap();
        let diff_hi = high.add_ref(&tiny_hi).sub_ref(&high);
        assert_eq!(diff_hi.to_scientific_string(), "3e-400");
    }

    #[test]
    fn mpfloat_div_by_zero_is_non_finite() {
        let one = MpFloat::from_i64(1, 40);
        let zero = MpFloat::zero(40);
        let bad = one.div_ref(&zero);
        assert!(!bad.is_finite());
    }

    #[test]
    fn mpfloat_from_rbig_preserves_precision() {
        let third = RBig::from_parts(1.into(), 3u8.into());
        let m = MpFloat::from_rbig(&third, 40);
        assert_eq!(m.prec_digits(), 40);
        let s = m.to_scientific_string();
        assert!(
            s.starts_with("3.333333333333333333333333333333333333333") && s.ends_with("e-1"),
            "unexpected 1/3 formatting: {s}"
        );
    }
}
