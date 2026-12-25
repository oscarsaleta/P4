//! SIMD-friendly fused `(P, Q)` bivariate polynomial evaluator (`#![forbid(unsafe_code)]`).
//!
//! Stores paired coefficients `[c_p, c_q]` in a dense row-major `(deg_x + 1) × (deg_y + 1)`
//! table (falling back to sparse `Poly2<f64>` if the dense grid would exceed 256 entries).
//! The single nested 2D Horner pass uses `f64::mul_add` over `[f64; 2]` lanes so LLVM
//! auto-vectorizes cleanly to 2-lane NEON/AVX2 FMA instructions with zero heap allocation
//! and zero branching in the hot ODE RHS loop.

use crate::{Poly2, Vf2};

const MAX_DENSE_CELLS: usize = 256;

/// Precompiled paired evaluator for a planar polynomial vector field `(P(x, y), Q(x, y))`.
#[derive(Clone, Debug)]
pub enum CompiledVf2 {
    /// Dense row-major `(stride = deg_y + 1)` paired `[p_ij, q_ij]` coefficients.
    Dense {
        nx: usize,
        ny: usize,
        coeffs: Vec<[f64; 2]>,
    },
    /// Sparse fallback for very high-degree or lacunary polynomials.
    Sparse { p: Poly2<f64>, q: Poly2<f64> },
}

impl CompiledVf2 {
    /// Compile a `Vf2<f64>` into a fused evaluator.
    pub fn compile(vf: &Vf2<f64>) -> Self {
        let max_x =
            vf.p.degree_x()
                .unwrap_or(0)
                .max(vf.q.degree_x().unwrap_or(0));
        let max_y =
            vf.p.degree_y()
                .unwrap_or(0)
                .max(vf.q.degree_y().unwrap_or(0));
        let nx = max_x + 1;
        let ny = max_y + 1;
        if let Some(total) = nx.checked_mul(ny) {
            if total <= MAX_DENSE_CELLS {
                let mut coeffs = vec![[0.0_f64; 2]; total];
                for &(ex, ey, c) in vf.p.terms() {
                    coeffs[ex * ny + ey][0] = c;
                }
                for &(ex, ey, c) in vf.q.terms() {
                    coeffs[ex * ny + ey][1] = c;
                }
                return Self::Dense { nx, ny, coeffs };
            }
        }
        Self::Sparse {
            p: vf.p.clone(),
            q: vf.q.clone(),
        }
    }

    /// Evaluate `[P(x, y), Q(x, y)]` in a single fused 2D Horner pass.
    #[inline]
    pub fn eval_pair(&self, x: f64, y: f64) -> [f64; 2] {
        match self {
            Self::Dense { nx, ny, coeffs } => {
                let stride = *ny;
                let mut outer_p = 0.0_f64;
                let mut outer_q = 0.0_f64;
                for ix in (0..*nx).rev() {
                    let row = &coeffs[ix * stride..(ix + 1) * stride];
                    let mut inner_p = 0.0_f64;
                    let mut inner_q = 0.0_f64;
                    for &[cp, cq] in row.iter().rev() {
                        inner_p = inner_p.mul_add(y, cp);
                        inner_q = inner_q.mul_add(y, cq);
                    }
                    outer_p = outer_p.mul_add(x, inner_p);
                    outer_q = outer_q.mul_add(x, inner_q);
                }
                [outer_p, outer_q]
            }
            Self::Sparse { p, q } => [p.eval(&x, &y), q.eval(&x, &y)],
        }
    }

    /// Evaluate `(P, Q)` at 4 points simultaneously using 4-lane SIMD-friendly arrays.
    #[inline]
    pub fn eval_batch_4(&self, xs: [f64; 4], ys: [f64; 4]) -> ([f64; 4], [f64; 4]) {
        match self {
            Self::Dense { nx, ny, coeffs } => {
                let stride = *ny;
                let mut op = [0.0_f64; 4];
                let mut oq = [0.0_f64; 4];
                for ix in (0..*nx).rev() {
                    let row = &coeffs[ix * stride..(ix + 1) * stride];
                    let mut ip = [0.0_f64; 4];
                    let mut iq = [0.0_f64; 4];
                    for &[cp, cq] in row.iter().rev() {
                        for k in 0..4 {
                            ip[k] = ip[k].mul_add(ys[k], cp);
                            iq[k] = iq[k].mul_add(ys[k], cq);
                        }
                    }
                    for k in 0..4 {
                        op[k] = op[k].mul_add(xs[k], ip[k]);
                        oq[k] = oq[k].mul_add(xs[k], iq[k]);
                    }
                }
                (op, oq)
            }
            Self::Sparse { p, q } => {
                let mut rp = [0.0_f64; 4];
                let mut rq = [0.0_f64; 4];
                for k in 0..4 {
                    rp[k] = p.eval(&xs[k], &ys[k]);
                    rq[k] = q.eval(&xs[k], &ys[k]);
                }
                (rp, rq)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_poly2_exact;

    #[test]
    fn compiled_vf2_matches_sparse_horner_degrees_1_to_7() {
        let cases = [
            ("x - y", "x + y"),
            ("-y - 2*x^2 + 2*x*y + y^2", "x + x^2 - x*y - y^2"),
            ("y + x^4 - 3*x^2*y^2 + 0.5*y^4", "-x + x^3*y - y^3"),
            (
                "x^7 - 3*x^5*y^2 + 2*x^3*y^4 - y^7 + x - 0.25",
                "y^7 + 4*x^4*y^3 - 5*x^2*y^5 + x^6*y - y + 0.5",
            ),
        ];
        let pts = [
            (0.0, 0.0),
            (0.75, -1.25),
            (-1.3, 0.85),
            (1.1, 1.4),
            (-0.6, -0.9),
        ];
        for (ps, qs) in cases {
            let vf = Vf2 {
                p: parse_poly2_exact(ps).unwrap().to_f64(),
                q: parse_poly2_exact(qs).unwrap().to_f64(),
            };
            let fast = CompiledVf2::compile(&vf);
            for (x, y) in pts {
                let got = fast.eval_pair(x, y);
                let exp_p = vf.p.eval(&x, &y);
                let exp_q = vf.q.eval(&x, &y);
                let scale_p = 1.0 + exp_p.abs();
                let scale_q = 1.0 + exp_q.abs();
                assert!(
                    (got[0] - exp_p).abs() <= 1e-13 * scale_p,
                    "P mismatch for {ps} at ({x}, {y}): got {} vs {exp_p}",
                    got[0]
                );
                assert!(
                    (got[1] - exp_q).abs() <= 1e-13 * scale_q,
                    "Q mismatch for {qs} at ({x}, {y}): got {} vs {exp_q}",
                    got[1]
                );
            }
            let xs = [pts[0].0, pts[1].0, pts[2].0, pts[3].0];
            let ys = [pts[0].1, pts[1].1, pts[2].1, pts[3].1];
            let (bp, bq) = fast.eval_batch_4(xs, ys);
            for k in 0..4 {
                let exp_p = vf.p.eval(&xs[k], &ys[k]);
                let exp_q = vf.q.eval(&xs[k], &ys[k]);
                assert!((bp[k] - exp_p).abs() <= 1e-13 * (1.0 + exp_p.abs()));
                assert!((bq[k] - exp_q).abs() <= 1e-13 * (1.0 + exp_q.abs()));
            }
        }
    }
}
