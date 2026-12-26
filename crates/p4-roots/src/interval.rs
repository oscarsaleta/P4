//! Outward-rounded IEEE-754 interval arithmetic and 2D Krawczyk interval Newton
//! subdivision for certified isolation of bivariate polynomial roots `P(x, y) = Q(x, y) = 0`.
//!
//! Uses `#![forbid(unsafe_code)]` and MSRV-1.80-compatible bit-level `next_up_f64` /
//! `next_down_f64` rounding helpers (Moore 1966; Krawczyk 1969).

use std::ops::{Add, Mul, Neg, Sub};

use p4_poly::Poly2;

use crate::RootsError;

/// Smallest `f64` strictly greater than `x` (MSRV 1.80 safe replacement for `f64::next_up`).
#[inline]
pub fn next_up_f64(x: f64) -> f64 {
    const TINY_BITS: u64 = 0x1;
    const CLEAR_SIGN_MASK: u64 = 0x7fff_ffff_ffff_ffff;
    let bits = x.to_bits();
    if x.is_nan() || bits == f64::INFINITY.to_bits() {
        return x;
    }
    let abs = bits & CLEAR_SIGN_MASK;
    let next_bits = if abs == 0 {
        TINY_BITS
    } else if bits == abs {
        bits + 1
    } else {
        bits - 1
    };
    f64::from_bits(next_bits)
}

/// Largest `f64` strictly less than `x` (MSRV 1.80 safe replacement for `f64::next_down`).
#[inline]
pub fn next_down_f64(x: f64) -> f64 {
    const NEG_TINY_BITS: u64 = 0x8000_0000_0000_0001;
    const CLEAR_SIGN_MASK: u64 = 0x7fff_ffff_ffff_ffff;
    let bits = x.to_bits();
    if x.is_nan() || bits == f64::NEG_INFINITY.to_bits() {
        return x;
    }
    let abs = bits & CLEAR_SIGN_MASK;
    let next_bits = if abs == 0 {
        NEG_TINY_BITS
    } else if bits == abs {
        bits - 1
    } else {
        bits + 1
    };
    f64::from_bits(next_bits)
}

/// Closed real interval `[lo, hi]` with outward-rounded arithmetic operations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

impl Interval {
    /// Construct `[lo, hi]`, ordering endpoints if needed.
    #[inline]
    pub fn new(lo: f64, hi: f64) -> Self {
        if lo <= hi {
            Self { lo, hi }
        } else {
            Self { lo: hi, hi: lo }
        }
    }

    /// Point interval `[x, x]`.
    #[inline]
    pub fn point(x: f64) -> Self {
        Self { lo: x, hi: x }
    }

    /// Outward-rounded single-value enclosure `[next_down(x), next_up(x)]`.
    #[inline]
    pub fn enclose(x: f64) -> Self {
        if x.is_finite() {
            Self {
                lo: next_down_f64(x),
                hi: next_up_f64(x),
            }
        } else {
            Self { lo: x, hi: x }
        }
    }

    #[inline]
    pub fn is_finite(self) -> bool {
        self.lo.is_finite() && self.hi.is_finite() && self.lo <= self.hi
    }

    #[inline]
    pub fn midpoint(self) -> f64 {
        0.5 * self.lo + 0.5 * self.hi
    }

    #[inline]
    pub fn width(self) -> f64 {
        self.hi - self.lo
    }

    #[inline]
    pub fn radius(self) -> f64 {
        next_up_f64(0.5 * (self.hi - self.lo))
    }

    #[inline]
    pub fn contains_zero(self) -> bool {
        self.lo <= 0.0 && self.hi >= 0.0
    }

    /// Returns `true` iff `self` lies strictly inside the interior of `other`.
    #[inline]
    pub fn subset_strict(self, other: Self) -> bool {
        self.lo > other.lo && self.hi < other.hi
    }

    /// Return the intersection `self ∩ other`, or `None` if disjoint.
    #[inline]
    pub fn intersect(self, other: Self) -> Option<Self> {
        let lo = self.lo.max(other.lo);
        let hi = self.hi.min(other.hi);
        if lo <= hi && lo.is_finite() && hi.is_finite() {
            Some(Self { lo, hi })
        } else {
            None
        }
    }

    /// Tight interval power `self^exp` (handles even exponents containing 0 tightly!).
    pub fn pow_usize(self, mut exp: usize) -> Self {
        if exp == 0 {
            return Self::point(1.0);
        }
        if exp == 1 {
            return self;
        }
        if exp % 2 == 0 {
            let mut sq = self * self;
            if self.contains_zero() {
                sq.lo = 0.0;
            } else {
                let a = self.lo.abs().min(self.hi.abs());
                let b = self.lo.abs().max(self.hi.abs());
                sq = Self {
                    lo: next_down_f64(a * a),
                    hi: next_up_f64(b * b),
                };
            }
            return sq.pow_usize(exp / 2);
        }
        let mut result = Self::point(1.0);
        let mut base = self;
        while exp > 0 {
            if exp & 1 == 1 {
                result = result * base;
            }
            exp >>= 1;
            if exp > 0 {
                base = base * base;
            }
        }
        result
    }
}

impl Neg for Interval {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self {
            lo: -self.hi,
            hi: -self.lo,
        }
    }
}

impl Add for Interval {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self {
            lo: next_down_f64(self.lo + rhs.lo),
            hi: next_up_f64(self.hi + rhs.hi),
        }
    }
}

impl Sub for Interval {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self {
            lo: next_down_f64(self.lo - rhs.hi),
            hi: next_up_f64(self.hi - rhs.lo),
        }
    }
}

impl Mul for Interval {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        if self.lo.is_nan() || self.hi.is_nan() || rhs.lo.is_nan() || rhs.hi.is_nan() {
            return Self {
                lo: f64::NAN,
                hi: f64::NAN,
            };
        }
        let p0 = self.lo * rhs.lo;
        let p1 = self.lo * rhs.hi;
        let p2 = self.hi * rhs.lo;
        let p3 = self.hi * rhs.hi;
        if p0.is_nan() || p1.is_nan() || p2.is_nan() || p3.is_nan() {
            return Self {
                lo: f64::NAN,
                hi: f64::NAN,
            };
        }
        let lo = p0.min(p1).min(p2.min(p3));
        let hi = p0.max(p1).max(p2.max(p3));
        Self {
            lo: next_down_f64(lo),
            hi: next_up_f64(hi),
        }
    }
}

/// Evaluate a bivariate polynomial `P(x, y)` over interval box `[ix, iy]` using
/// nested 2D Horner's method with outward rounding.
pub fn eval_poly2_interval(p: &Poly2<f64>, ix: Interval, iy: Interval) -> Interval {
    let terms = p.terms();
    let Some(last) = terms.last() else {
        return Interval::point(0.0);
    };
    let mut idx = terms.len();
    let mut prev_ex = last.0;
    let mut outer = Interval::point(0.0);

    while idx > 0 {
        let cur_ex = terms[idx - 1].0;
        for _ in cur_ex..prev_ex {
            outer = outer * ix;
        }
        let mut inner = Interval::point(0.0);
        let mut prev_ey = terms[idx - 1].1;
        let mut first = true;
        while idx > 0 && terms[idx - 1].0 == cur_ex {
            idx -= 1;
            let (_, ey, c) = terms[idx];
            let ci = Interval::point(c);
            if first {
                inner = ci;
                first = false;
            } else {
                for _ in ey..prev_ey {
                    inner = inner * iy;
                }
                inner = inner + ci;
            }
            prev_ey = ey;
        }
        for _ in 0..prev_ey {
            inner = inner * iy;
        }
        outer = outer + inner;
        prev_ex = cur_ex;
    }
    for _ in 0..prev_ex {
        outer = outer * ix;
    }
    outer
}

/// Configuration for 2D Krawczyk interval Newton subdivision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KrawczykConfig {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    pub tol: f64,
    pub max_boxes: usize,
    pub max_depth: usize,
}

impl Default for KrawczykConfig {
    fn default() -> Self {
        Self {
            x_min: -1e3,
            x_max: 1e3,
            y_min: -1e3,
            y_max: 1e3,
            tol: 1e-12,
            max_boxes: 50_000,
            max_depth: 48,
        }
    }
}

/// Root candidate isolated by Krawczyk interval Newton subdivision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CertifiedRoot {
    pub x: f64,
    pub y: f64,
    pub box_x: Interval,
    pub box_y: Interval,
    /// `true` iff `K(X) ⊂ int(X)` rigorously certified a unique simple root in the box.
    pub certified_unique: bool,
    /// Backward residual `max(|P(x, y)|, |Q(x, y)|)`.
    pub residual: f64,
}

#[allow(clippy::too_many_arguments)]
fn krawczyk_operator(
    p: &Poly2<f64>,
    q: &Poly2<f64>,
    px: &Poly2<f64>,
    py: &Poly2<f64>,
    qx: &Poly2<f64>,
    qy: &Poly2<f64>,
    bx: Interval,
    by: Interval,
) -> Option<(Interval, Interval)> {
    let mx = bx.midpoint();
    let my = by.midpoint();
    if !mx.is_finite() || !my.is_finite() {
        return None;
    }
    let j11m = px.eval(&mx, &my);
    let j12m = py.eval(&mx, &my);
    let j21m = qx.eval(&mx, &my);
    let j22m = qy.eval(&mx, &my);
    let det = j11m * j22m - j12m * j21m;
    if !det.is_finite() || det.abs() <= 1e-30 {
        return None;
    }
    // Preconditioner Y ≈ J(m)^{-1}
    let y00 = Interval::point(j22m / det);
    let y01 = Interval::point(-j12m / det);
    let y10 = Interval::point(-j21m / det);
    let y11 = Interval::point(j11m / det);
    if !y00.is_finite() || !y01.is_finite() || !y10.is_finite() || !y11.is_finite() {
        return None;
    }

    // Rigorous interval enclosure of F(m)
    let imx = Interval::point(mx);
    let imy = Interval::point(my);
    let fm0 = eval_poly2_interval(p, imx, imy);
    let fm1 = eval_poly2_interval(q, imx, imy);
    if !fm0.is_finite() || !fm1.is_finite() {
        return None;
    }

    // Jacobian enclosure J(X)
    let j00 = eval_poly2_interval(px, bx, by);
    let j01 = eval_poly2_interval(py, bx, by);
    let j10 = eval_poly2_interval(qx, bx, by);
    let j11 = eval_poly2_interval(qy, bx, by);
    if !j00.is_finite() || !j01.is_finite() || !j10.is_finite() || !j11.is_finite() {
        return None;
    }

    // M = I - Y * J(X)
    let one = Interval::point(1.0);
    let m00 = one - (y00 * j00 + y01 * j10);
    let m01 = -(y00 * j01 + y01 * j11);
    let m10 = -(y10 * j00 + y11 * j10);
    let m11 = one - (y10 * j01 + y11 * j11);

    // dx = X - m
    let dx = bx - imx;
    let dy = by - imy;

    // K(X) = m - Y * F(m) + M * (X - m)
    let kx = imx - (y00 * fm0 + y01 * fm1) + (m00 * dx + m01 * dy);
    let ky = imy - (y10 * fm0 + y11 * fm1) + (m10 * dx + m11 * dy);
    if !kx.is_finite() || !ky.is_finite() {
        return None;
    }
    Some((kx, ky))
}

#[allow(clippy::too_many_arguments)]
fn polish_2d_f64(
    p: &Poly2<f64>,
    q: &Poly2<f64>,
    px: &Poly2<f64>,
    py: &Poly2<f64>,
    qx: &Poly2<f64>,
    qy: &Poly2<f64>,
    mut x: f64,
    mut y: f64,
    tol: f64,
) -> (f64, f64) {
    for _ in 0..32 {
        let fv = p.eval(&x, &y);
        let gv = q.eval(&x, &y);
        let res = fv.abs().max(gv.abs());
        if !res.is_finite() || res <= tol * 1e-2 {
            break;
        }
        let j11 = px.eval(&x, &y);
        let j12 = py.eval(&x, &y);
        let j21 = qx.eval(&x, &y);
        let j22 = qy.eval(&x, &y);
        let det = j11 * j22 - j12 * j21;
        if !det.is_finite() || det.abs() <= 1e-30 {
            break;
        }
        let dx = (fv * j22 - j12 * gv) / det;
        let dy = (j11 * gv - fv * j21) / det;
        if !dx.is_finite() || !dy.is_finite() {
            break;
        }
        let nx = x - dx;
        let ny = y - dy;
        let nres = p.eval(&nx, &ny).abs().max(q.eval(&nx, &ny).abs());
        if nres.is_finite() && nres <= res {
            x = nx;
            y = ny;
        } else {
            break;
        }
        if dx.abs().max(dy.abs()) <= tol * (1.0 + x.abs().max(y.abs())) {
            break;
        }
    }
    (x, y)
}

/// Isolate all real solutions of `P(x, y) = Q(x, y) = 0` inside `[x_min, x_max] × [y_min, y_max]`
/// using outward-rounded interval arithmetic and the Krawczyk operator.
pub fn solve_bivariate_krawczyk(
    p: &Poly2<f64>,
    q: &Poly2<f64>,
    cfg: &KrawczykConfig,
) -> Result<Vec<CertifiedRoot>, RootsError> {
    if !cfg.x_min.is_finite()
        || !cfg.x_max.is_finite()
        || !cfg.y_min.is_finite()
        || !cfg.y_max.is_finite()
        || cfg.x_max < cfg.x_min
        || cfg.y_max < cfg.y_min
        || !cfg.tol.is_finite()
        || cfg.tol <= 0.0
    {
        return Err(RootsError::InvalidInput(
            "invalid Krawczyk search configuration".into(),
        ));
    }
    if p.is_zero() || q.is_zero() {
        return Err(RootsError::InfinitelyManySolutions(
            "at least one polynomial is identically zero".into(),
        ));
    }

    let px = p.partial_x();
    let py = p.partial_y();
    let qx = q.partial_x();
    let qy = q.partial_y();

    let mut stack = vec![(
        Interval::new(cfg.x_min, cfg.x_max),
        Interval::new(cfg.y_min, cfg.y_max),
        0usize,
    )];
    let mut visited = 0usize;
    let mut found: Vec<CertifiedRoot> = Vec::new();
    let res_tol = (cfg.tol * 1e4).max(1e-7);

    while let Some((mut bx, mut by, depth)) = stack.pop() {
        visited += 1;
        if visited > cfg.max_boxes {
            break;
        }

        // Fast interval inclusion test (do not prune on overflow that still straddles zero or NaN; subdivide instead)
        let fp = eval_poly2_interval(p, bx, by);
        if !fp.lo.is_nan() && !fp.hi.is_nan() && !fp.contains_zero() {
            continue;
        }
        let fq = eval_poly2_interval(q, bx, by);
        if !fq.lo.is_nan() && !fq.hi.is_nan() && !fq.contains_zero() {
            continue;
        }

        // Krawczyk existence/uniqueness/exclusion test (requires finite enclosures)
        if fp.is_finite() && fq.is_finite() {
            if let Some((kx, ky)) = krawczyk_operator(p, q, &px, &py, &qx, &qy, bx, by) {
                let Some(nx) = bx.intersect(kx) else {
                    continue;
                };
                let Some(ny) = by.intersect(ky) else {
                    continue;
                };
                if kx.subset_strict(bx) && ky.subset_strict(by) {
                    // Certified unique simple root inside [nx, ny] — contract via Krawczyk iterations
                    bx = nx;
                    by = ny;
                    for _ in 0..64 {
                        if bx.width().max(by.width()) <= cfg.tol {
                            break;
                        }
                        let Some((ckx, cky)) = krawczyk_operator(p, q, &px, &py, &qx, &qy, bx, by)
                        else {
                            break;
                        };
                        let (Some(cx), Some(cy)) = (bx.intersect(ckx), by.intersect(cky)) else {
                            break;
                        };
                        if cx.width() >= bx.width() * 0.99 && cy.width() >= by.width() * 0.99 {
                            bx = cx;
                            by = cy;
                            break;
                        }
                        bx = cx;
                        by = cy;
                    }
                    let (mut x, mut y) = (bx.midpoint(), by.midpoint());
                    let (px_, py_) = polish_2d_f64(p, q, &px, &py, &qx, &qy, x, y, cfg.tol);
                    if px_ >= bx.lo && px_ <= bx.hi && py_ >= by.lo && py_ <= by.hi {
                        x = px_;
                        y = py_;
                    }
                    let residual = p.eval(&x, &y).abs().max(q.eval(&x, &y).abs());
                    if residual.is_finite() {
                        found.push(CertifiedRoot {
                            x,
                            y,
                            box_x: bx,
                            box_y: by,
                            certified_unique: true,
                            residual,
                        });
                    }
                    continue;
                }
                bx = nx;
                by = ny;
            }
        }

        let mid_x = bx.midpoint();
        let mid_y = by.midpoint();
        let can_split_x = mid_x > bx.lo && mid_x < bx.hi;
        let can_split_y = mid_y > by.lo && mid_y < by.hi;
        let max_w = bx.width().max(by.width());
        if max_w <= cfg.tol || depth >= cfg.max_depth || (!can_split_x && !can_split_y) {
            let (x, y) = polish_2d_f64(p, q, &px, &py, &qx, &qy, mid_x, mid_y, cfg.tol);
            let residual = p.eval(&x, &y).abs().max(q.eval(&x, &y).abs());
            if residual.is_finite() && residual <= res_tol {
                // Epsilon-inflation around polished candidate certifies roots lying on bisection seams.
                let mut cert_bx = bx;
                let mut cert_by = by;
                let mut certified_unique = false;
                let rad = (cfg.tol * 8.0).max(1e-11);
                let inf_x = Interval::new(x - rad, x + rad);
                let inf_y = Interval::new(y - rad, y + rad);
                if let Some((kx, ky)) = krawczyk_operator(p, q, &px, &py, &qx, &qy, inf_x, inf_y) {
                    if kx.subset_strict(inf_x) && ky.subset_strict(inf_y) {
                        cert_bx = inf_x.intersect(kx).unwrap_or(inf_x);
                        cert_by = inf_y.intersect(ky).unwrap_or(inf_y);
                        certified_unique = true;
                    }
                }
                found.push(CertifiedRoot {
                    x,
                    y,
                    box_x: cert_bx,
                    box_y: cert_by,
                    certified_unique,
                    residual,
                });
            }
            continue;
        }

        // Bisect widest splittable dimension
        if (bx.width() >= by.width() && can_split_x) || !can_split_y {
            stack.push((
                Interval {
                    lo: bx.lo,
                    hi: mid_x,
                },
                by,
                depth + 1,
            ));
            stack.push((
                Interval {
                    lo: mid_x,
                    hi: bx.hi,
                },
                by,
                depth + 1,
            ));
        } else {
            stack.push((
                bx,
                Interval {
                    lo: by.lo,
                    hi: mid_y,
                },
                depth + 1,
            ));
            stack.push((
                bx,
                Interval {
                    lo: mid_y,
                    hi: by.hi,
                },
                depth + 1,
            ));
        }
    }

    // Deduplicate overlapping certified boxes or nearly identical polished points
    found.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    let merge_tol = (cfg.tol * 1e3).max(1e-7);
    let mut deduped: Vec<CertifiedRoot> = Vec::with_capacity(found.len());
    for cand in found {
        let mut merged = false;
        for existing in &mut deduped {
            let boxes_overlap = existing.box_x.intersect(cand.box_x).is_some()
                && existing.box_y.intersect(cand.box_y).is_some();
            let close = (existing.x - cand.x).abs() <= merge_tol
                && (existing.y - cand.y).abs() <= merge_tol;
            if boxes_overlap || close {
                if (cand.certified_unique && !existing.certified_unique)
                    || (cand.certified_unique == existing.certified_unique
                        && cand.residual < existing.residual)
                {
                    *existing = cand;
                }
                merged = true;
                break;
            }
        }
        if !merged {
            deduped.push(cand);
        }
    }
    Ok(deduped)
}
