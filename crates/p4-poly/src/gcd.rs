//! Exact univariate and bivariate polynomial GCD, square-free factorization,
//! resultant, and vector-field common factor reduction over $\mathbb{Q}$.
//!
//! All iterative loops enforce explicit safety bounds and return `Result<_, PolyError>`.

use dashu_base::{Abs, Gcd};
use dashu_int::{IBig, UBig};
use dashu_ratio::RBig;

use crate::{Poly1, Poly2, PolyError, RealScalar};

const MAX_PRS_STEPS: usize = 2048;

/// Compute the greatest common divisor of two univariate polynomials over $\mathbb{Q}$.
///
/// The returned polynomial is monic when nonzero, and zero only if both inputs are zero.
pub fn gcd_poly1_rbig(a: &Poly1<RBig>, b: &Poly1<RBig>) -> Result<Poly1<RBig>, PolyError> {
    if a.is_zero() {
        return Ok(b.monic());
    }
    if b.is_zero() {
        return Ok(a.monic());
    }
    let mut x = a.monic();
    let mut y = b.monic();
    for _ in 0..MAX_PRS_STEPS {
        if y.is_zero() {
            return Ok(x.monic());
        }
        let Some((_, rem)) = x.div_rem(&y) else {
            return Err(PolyError::Division("zero divisor in univariate GCD".into()));
        };
        x = y;
        y = if rem.is_zero() { rem } else { rem.monic() };
    }
    Err(PolyError::LimitExceeded(
        "univariate GCD exceeded maximum PRS steps".into(),
    ))
}

/// Yun's square-free factorization of a nonzero polynomial over $\mathbb{Q}$:
/// returns `Vec<(factor, multiplicity)>` where `factor` is monic of degree `>= 1`
/// and pairwise coprime.
pub fn square_free_poly1_rbig(f: &Poly1<RBig>) -> Result<Vec<(Poly1<RBig>, usize)>, PolyError> {
    if f.degree().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    let f_monic = f.monic();
    let df = f_monic.deriv();
    let g = gcd_poly1_rbig(&f_monic, &df)?;
    let Some((mut w, _)) = f_monic.div_rem(&g) else {
        return Err(PolyError::Division("zero divisor in square-free".into()));
    };
    let mut out = Vec::new();
    let mut c = g;
    for i in (1usize..).take(MAX_PRS_STEPS) {
        if w.degree().unwrap_or(0) == 0 {
            return Ok(out);
        }
        let y = gcd_poly1_rbig(&w, &c)?;
        let Some((z, _)) = w.div_rem(&y) else {
            return Err(PolyError::Division("zero divisor in square-free".into()));
        };
        if z.degree().unwrap_or(0) >= 1 {
            out.push((z.monic(), i));
        }
        let Some((next_c, _)) = c.div_rem(&y) else {
            return Err(PolyError::Division("zero divisor in square-free".into()));
        };
        w = y;
        c = next_c;
    }
    Err(PolyError::LimitExceeded(
        "square-free factorization exceeded maximum iterations".into(),
    ))
}

/// Representation of a bivariate polynomial in `Q[x][y]`, where `coeffs[k]` is
/// the univariate polynomial in `x` multiplying `y^k`.
#[derive(Clone, Debug, PartialEq)]
struct BivY {
    coeffs: Vec<Poly1<RBig>>,
}

impl BivY {
    fn from_poly2(p: &Poly2<RBig>) -> Self {
        let Some(dy) = p.degree_y() else {
            return Self { coeffs: Vec::new() };
        };
        let mut by_y: Vec<Vec<(usize, RBig)>> = vec![Vec::new(); dy + 1];
        for (ex, ey, c) in p.terms() {
            by_y[*ey].push((*ex, c.clone()));
        }
        let coeffs = by_y
            .into_iter()
            .map(|terms| Poly1::from_terms(&terms, &RBig::ZERO))
            .collect();
        Self::trim(coeffs)
    }

    fn trim(mut coeffs: Vec<Poly1<RBig>>) -> Self {
        while coeffs.last().is_some_and(Poly1::is_zero) {
            coeffs.pop();
        }
        Self { coeffs }
    }

    fn to_poly2(&self) -> Poly2<RBig> {
        let mut terms = Vec::new();
        for (ey, px) in self.coeffs.iter().enumerate() {
            for (ex, c) in px.coeffs().iter().enumerate() {
                if !c.is_zero() {
                    terms.push((ex, ey, c.clone()));
                }
            }
        }
        Poly2::from_terms(terms)
    }

    fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    fn degree(&self) -> Option<usize> {
        self.coeffs.len().checked_sub(1)
    }

    fn lc(&self) -> Option<&Poly1<RBig>> {
        self.coeffs.last()
    }

    fn content(&self) -> Result<Poly1<RBig>, PolyError> {
        let mut g = Poly1::zero();
        for c in &self.coeffs {
            if !c.is_zero() {
                g = if g.is_zero() {
                    c.monic()
                } else {
                    gcd_poly1_rbig(&g, c)?
                };
                if g.degree() == Some(0) {
                    return Ok(Poly1::from_scalar(RBig::ONE));
                }
            }
        }
        Ok(g)
    }

    fn div_by_poly1(&self, d: &Poly1<RBig>) -> Result<Self, PolyError> {
        let mut out = Vec::with_capacity(self.coeffs.len());
        for c in &self.coeffs {
            if c.is_zero() {
                out.push(Poly1::zero());
            } else {
                let Some((q, rem)) = c.div_rem(d) else {
                    return Err(PolyError::Division("zero divisor in content div".into()));
                };
                if !rem.is_zero() {
                    return Err(PolyError::Division("inexact division by content".into()));
                }
                out.push(q);
            }
        }
        Ok(Self::trim(out))
    }

    fn mul_by_poly1(&self, s: &Poly1<RBig>) -> Self {
        if s.is_zero() || self.is_zero() {
            return Self { coeffs: Vec::new() };
        }
        Self::trim(self.coeffs.iter().map(|c| c.mul_ref(s)).collect())
    }

    fn primitive_part(&self) -> Result<(Poly1<RBig>, Self), PolyError> {
        if self.is_zero() {
            return Ok((Poly1::zero(), self.clone()));
        }
        let c = self.content()?;
        let pp = self.div_by_poly1(&c)?;
        Ok((c, pp))
    }

    fn deriv_y(&self) -> Self {
        if self.coeffs.len() <= 1 {
            return Self { coeffs: Vec::new() };
        }
        let out = self
            .coeffs
            .iter()
            .enumerate()
            .skip(1)
            .map(|(k, c)| c.scale(&RBig::from(k)))
            .collect();
        Self::trim(out)
    }

    /// Pseudo-remainder of `self` divided by `rhs` in `Q[x][y]`.
    fn pseudo_rem(&self, rhs: &Self) -> Result<Self, PolyError> {
        let Some(b_deg) = rhs.degree() else {
            return Err(PolyError::Division("zero divisor in pseudo_rem".into()));
        };
        let b_lc = rhs
            .lc()
            .ok_or_else(|| PolyError::Division("missing leading coeff in pseudo_rem".into()))?;
        let mut r = self.coeffs.clone();
        while r.len() > b_deg {
            let cur_deg = r.len() - 1;
            let a_lc = r[cur_deg].clone();
            let shift = cur_deg - b_deg;
            // r = b_lc * r - a_lc * y^shift * rhs
            for c in &mut r {
                *c = c.mul_ref(b_lc);
            }
            for (j, bc) in rhs.coeffs.iter().enumerate() {
                let prod = a_lc.mul_ref(bc);
                r[shift + j] = r[shift + j].sub_ref(&prod);
            }
            while r.last().is_some_and(Poly1::is_zero) {
                r.pop();
            }
        }
        Ok(Self::trim(r))
    }

    /// Exact division `self / rhs` in `Q[x][y]`, returning `None` if not evenly divisible.
    fn exact_div(&self, rhs: &Self) -> Result<Option<Self>, PolyError> {
        let Some(b_deg) = rhs.degree() else {
            return Err(PolyError::Division("division by zero polynomial".into()));
        };
        if self.is_zero() {
            return Ok(Some(Self { coeffs: Vec::new() }));
        }
        let b_lc = rhs
            .lc()
            .ok_or_else(|| PolyError::Division("missing leading coeff".into()))?;
        let mut rem = self.coeffs.clone();
        if rem.len() <= b_deg {
            return Ok(None);
        }
        let mut quot = vec![Poly1::zero(); rem.len() - b_deg];
        while rem.len() > b_deg {
            let cur_deg = rem.len() - 1;
            let Some((q_c, r_c)) = rem[cur_deg].div_rem(b_lc) else {
                return Err(PolyError::Division("zero leading coeff".into()));
            };
            if !r_c.is_zero() {
                return Ok(None);
            }
            let shift = cur_deg - b_deg;
            quot[shift] = q_c.clone();
            for (j, bc) in rhs.coeffs.iter().enumerate() {
                let prod = q_c.mul_ref(bc);
                rem[shift + j] = rem[shift + j].sub_ref(&prod);
            }
            while rem.last().is_some_and(Poly1::is_zero) {
                rem.pop();
            }
        }
        if !rem.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self::trim(quot)))
    }
}

/// Normalize a nonzero rational polynomial so its leading term in lex order `(ex, ey)`
/// has integer numerator/denominator stripped to a primitive positive-leading form.
pub fn normalize_primitive_poly2_rbig(p: &Poly2<RBig>) -> Poly2<RBig> {
    if p.is_zero() {
        return Poly2::zero();
    }
    // Clear denominators via LCM
    let mut lcm_den = UBig::ONE;
    for (_, _, c) in p.terms() {
        let d = c.denominator();
        let g = lcm_den.clone().gcd(d);
        lcm_den = (lcm_den / g) * d;
    }
    let int_coeffs: Vec<IBig> = p
        .terms()
        .iter()
        .map(|(_, _, c)| {
            let scale = RBig::from(IBig::from(lcm_den.clone()));
            let prod = c.mul_ref(&scale);
            prod.numerator().clone()
        })
        .collect();
    let mut g = UBig::ZERO;
    for n in &int_coeffs {
        g = g.gcd(n.clone().abs());
    }
    if g.is_zero() {
        return Poly2::zero();
    }
    let sign = int_coeffs.last().is_some_and(|last| *last < IBig::ZERO);
    let mut terms = Vec::with_capacity(p.terms().len());
    for ((ex, ey, _), ic) in p.terms().iter().zip(int_coeffs) {
        let mut q = ic / IBig::from(g.clone());
        if sign {
            q = -q;
        }
        terms.push((*ex, *ey, RBig::from(q)));
    }
    Poly2::from_terms(terms)
}

fn gcd_bivy_primitive(a: &BivY, b: &BivY) -> Result<BivY, PolyError> {
    let (_, mut u) = a.primitive_part()?;
    let (_, mut v) = b.primitive_part()?;
    if u.degree().unwrap_or(0) < v.degree().unwrap_or(0) {
        std::mem::swap(&mut u, &mut v);
    }
    for _ in 0..MAX_PRS_STEPS {
        if v.is_zero() {
            return Ok(u);
        }
        if v.degree() == Some(0) {
            return Ok(BivY {
                coeffs: vec![Poly1::from_scalar(RBig::ONE)],
            });
        }
        let rem = u.pseudo_rem(&v)?;
        u = v;
        if rem.is_zero() {
            v = rem;
        } else {
            let (_, pp) = rem.primitive_part()?;
            v = pp;
        }
    }
    Err(PolyError::LimitExceeded(
        "bivariate GCD exceeded maximum PRS steps".into(),
    ))
}

/// Exact bivariate GCD of two polynomials in $\mathbb{Q}[x, y]$.
///
/// Returned polynomial is primitive with positive leading integer coefficient (or zero
/// if both inputs are zero).
pub fn gcd_poly2_rbig(a: &Poly2<RBig>, b: &Poly2<RBig>) -> Result<Poly2<RBig>, PolyError> {
    if a.is_zero() {
        return Ok(normalize_primitive_poly2_rbig(b));
    }
    if b.is_zero() {
        return Ok(normalize_primitive_poly2_rbig(a));
    }
    let pa = BivY::from_poly2(a);
    let pb = BivY::from_poly2(b);
    let (ca, ppa) = pa.primitive_part()?;
    let (cb, ppb) = pb.primitive_part()?;
    let cg = gcd_poly1_rbig(&ca, &cb)?;
    let pg = gcd_bivy_primitive(&ppa, &ppb)?;
    let combined = pg.mul_by_poly1(&cg).to_poly2();
    Ok(normalize_primitive_poly2_rbig(&combined))
}

/// Exact bivariate division `a / b` over $\mathbb{Q}[x, y]$.
/// Returns `Ok(None)` if `b` does not evenly divide `a`.
pub fn exact_div_poly2_rbig(
    a: &Poly2<RBig>,
    b: &Poly2<RBig>,
) -> Result<Option<Poly2<RBig>>, PolyError> {
    let pa = BivY::from_poly2(a);
    let pb = BivY::from_poly2(b);
    Ok(pa.exact_div(&pb)?.map(|q| q.to_poly2()))
}

/// Result of reducing a polynomial vector field `(P, Q)` by its GCD (common factor).
#[derive(Clone, Debug, PartialEq)]
pub struct ReducedVectorField<T> {
    pub p: Poly2<T>,
    pub q: Poly2<T>,
    pub gcf: Poly2<T>,
    pub had_common_factor: bool,
}

/// Port of `my_gcd` from `src-mpl/gcd.mpl` over exact $\mathbb{Q}[x, y]$.
pub fn reduce_vf_gcd_rbig(
    p: &Poly2<RBig>,
    q: &Poly2<RBig>,
) -> Result<ReducedVectorField<RBig>, PolyError> {
    if p.is_zero() && q.degree().unwrap_or(0) != 0 {
        return Ok(ReducedVectorField {
            p: Poly2::zero(),
            q: Poly2::from_scalar(RBig::ONE),
            gcf: q.clone(),
            had_common_factor: true,
        });
    }
    if q.is_zero() && p.degree().unwrap_or(0) != 0 {
        return Ok(ReducedVectorField {
            p: Poly2::from_scalar(RBig::ONE),
            q: Poly2::zero(),
            gcf: p.clone(),
            had_common_factor: true,
        });
    }
    let g = gcd_poly2_rbig(p, q)?;
    if g.degree().unwrap_or(0) == 0 {
        return Ok(ReducedVectorField {
            p: p.clone(),
            q: q.clone(),
            gcf: Poly2::from_scalar(RBig::ONE),
            had_common_factor: false,
        });
    }
    let rp = exact_div_poly2_rbig(p, &g)?
        .ok_or_else(|| PolyError::Division("GCD did not divide P".into()))?;
    let rq = exact_div_poly2_rbig(q, &g)?
        .ok_or_else(|| PolyError::Division("GCD did not divide Q".into()))?;
    Ok(ReducedVectorField {
        p: rp,
        q: rq,
        gcf: g,
        had_common_factor: true,
    })
}

/// Square-free decomposition of a bivariate polynomial in $\mathbb{Q}[x, y]$.
///
/// Ensures repeated factors (e.g. `(x - y)^2`) are returned with multiplicity so
/// implicit curve tracers don't lose sign changes on even-multiplicity factors.
pub fn square_free_poly2_rbig(f: &Poly2<RBig>) -> Result<Vec<(Poly2<RBig>, usize)>, PolyError> {
    if f.degree().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    let fy = BivY::from_poly2(f);
    let (content_x, pp_y) = fy.primitive_part()?;
    let mut out = Vec::new();

    // 1. Decompose the x-only content factor
    if content_x.degree().unwrap_or(0) >= 1 {
        for (fx, mult) in square_free_poly1_rbig(&content_x)? {
            let terms = fx
                .coeffs()
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.is_zero())
                .map(|(ex, c)| (ex, 0usize, c.clone()))
                .collect();
            out.push((
                normalize_primitive_poly2_rbig(&Poly2::from_terms(terms)),
                mult,
            ));
        }
    }

    // 2. Yun-style square-free decomposition in y on the y-primitive part
    if pp_y.degree().unwrap_or(0) >= 1 {
        let df_y = pp_y.deriv_y();
        let g = BivY::from_poly2(&gcd_poly2_rbig(&pp_y.to_poly2(), &df_y.to_poly2())?);
        let mut w = pp_y
            .exact_div(&g)?
            .ok_or_else(|| PolyError::Division("inexact square-free division".into()))?;
        let mut c = g;
        for i in (1usize..).take(MAX_PRS_STEPS) {
            if w.degree().unwrap_or(0) == 0 {
                break;
            }
            let y = BivY::from_poly2(&gcd_poly2_rbig(&w.to_poly2(), &c.to_poly2())?);
            let z = w
                .exact_div(&y)?
                .ok_or_else(|| PolyError::Division("inexact square-free division".into()))?;
            if z.degree().unwrap_or(0) >= 1 {
                out.push((normalize_primitive_poly2_rbig(&z.to_poly2()), i));
            }
            c = c
                .exact_div(&y)?
                .ok_or_else(|| PolyError::Division("inexact square-free division".into()))?;
            w = y;
        }
    }
    Ok(out)
}

/// Compute the Sylvester resultant $\operatorname{Res}_y(P, Q) \in \mathbb{Q}[x]$
/// using exact Bareiss fraction-free determinant elimination over $\mathbb{Q}[x]$.
pub fn resultant_poly2_y_rbig(p: &Poly2<RBig>, q: &Poly2<RBig>) -> Result<Poly1<RBig>, PolyError> {
    let ap = BivY::from_poly2(p);
    let bq = BivY::from_poly2(q);
    let Some(m) = ap.degree() else {
        return Ok(Poly1::zero());
    };
    let Some(n) = bq.degree() else {
        return Ok(Poly1::zero());
    };
    if m == 0 && n == 0 {
        return Ok(Poly1::from_scalar(RBig::ONE));
    }
    if m == 0 {
        return Ok(ap.coeffs[0].pow(n, &RBig::ZERO));
    }
    if n == 0 {
        return Ok(bq.coeffs[0].pow(m, &RBig::ZERO));
    }
    let size = m + n;
    if size > 64 {
        return Err(PolyError::LimitExceeded(format!(
            "Sylvester matrix dimension {size} exceeds cap 64"
        )));
    }
    let mut mat = vec![vec![Poly1::zero(); size]; size];
    // First n rows: shifts of P (high degree first)
    for row in 0..n {
        for j in 0..=m {
            mat[row][row + j] = ap.coeffs[m - j].clone();
        }
    }
    // Next m rows: shifts of Q (high degree first)
    for row in 0..m {
        for j in 0..=n {
            mat[n + row][row + j] = bq.coeffs[n - j].clone();
        }
    }

    // Bareiss fraction-free elimination in Q[x]
    let mut sign_neg = false;
    let mut prev_pivot = Poly1::from_scalar(RBig::ONE);
    for k in 0..size {
        let mut pivot_row = None;
        for (r, row) in mat.iter().enumerate().take(size).skip(k) {
            if !row[k].is_zero() {
                pivot_row = Some(r);
                break;
            }
        }
        let Some(pr) = pivot_row else {
            return Ok(Poly1::zero());
        };
        if pr != k {
            mat.swap(k, pr);
            sign_neg = !sign_neg;
        }
        let pivot = mat[k][k].clone();
        for i in (k + 1)..size {
            let mik = mat[i][k].clone();
            mat[i][k] = Poly1::zero();
            for j in (k + 1)..size {
                let num = pivot.mul_ref(&mat[i][j]).sub_ref(&mik.mul_ref(&mat[k][j]));
                let Some((q_val, rem)) = num.div_rem(&prev_pivot) else {
                    return Err(PolyError::Division("zero prev_pivot in Bareiss".into()));
                };
                if !rem.is_zero() {
                    return Err(PolyError::Division(
                        "inexact Bareiss division in resultant".into(),
                    ));
                }
                mat[i][j] = q_val;
            }
        }
        prev_pivot = pivot;
    }
    let det = mat[size - 1][size - 1].clone();
    Ok(if sign_neg { det.neg_val() } else { det })
}
