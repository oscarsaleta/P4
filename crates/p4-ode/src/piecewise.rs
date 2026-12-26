//! Piecewise polynomial region lookup, exact crossing detection via Brent
//! root-finding, and Filippov sliding/crossing/escaping classification.
//!
//! Eliminates the legacy `.back()` bug (`math_charts.cpp`), inverted PL tag check
//! (`math_regions.cpp`), sign-check bug (`math_regions.cpp:554`), and crude
//! `branchhmi` step-halving (issue `#47`).

use p4_poly::{Poly2, Vf2};

use crate::integrator::brent_root;
use crate::OdeError;

/// Filippov classification of a switching manifold boundary point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilippovMode {
    /// Both vector fields point in the same direction across `h_k = 0` (transversal crossing).
    Crossing,
    /// Both vector fields point toward `h_k = 0` (attracting sliding region).
    Sliding,
    /// Both vector fields point away from `h_k = 0` (repelling escaping region).
    Escaping,
    /// At least one Lie derivative vanishes (tangency / fold point).
    Tangent,
}

/// Filippov sliding vector field evaluation at a point on a switching manifold `h_k = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilippovSlideEval {
    /// Convex-combination velocity `f_S = ((L_{f+} h) f- - (L_{f-} h) f+) / (L_{f+} h - L_{f-} h)`.
    pub velocity: [f64; 2],
    /// Blending weight `λ = -L_{f-} h / (L_{f+} h - L_{f-} h) ∈ [0, 1]` on sliding/escaping segments.
    pub lambda: f64,
    pub l_pos: f64,
    pub l_neg: f64,
    pub mode: FilippovMode,
}

/// Exact crossing event detected along an integration step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossingEvent {
    pub curve_index: usize,
    pub point: [f64; 2],
    pub from_region: usize,
    pub to_region: usize,
    pub mode: FilippovMode,
    /// Fraction `s ∈ [0, 1]` along the step segment where crossing occurred.
    pub alpha: f64,
}

/// A piecewise vector field system partitioned by separating curves `h_k(x, y) = 0`.
#[derive(Clone, Debug)]
pub struct PiecewiseSystem {
    /// Vector fields per piece (original and reduced + GCF factor).
    pub vector_fields: Vec<Vf2<f64>>,
    pub reduced_fields: Vec<Vf2<f64>>,
    pub gcf_factors: Vec<Poly2<f64>>,
    /// Separating curves `h_k(x, y) = 0`.
    pub separating_curves: Vec<Poly2<f64>>,
    /// Region mapping: `(vf_index, signs)` where `signs[k] ∈ {-1, 1}`.
    pub vf_regions: Vec<(usize, Vec<i8>)>,
}

impl PiecewiseSystem {
    /// Convenience constructor for a single smooth polynomial vector field.
    pub fn single(orig: Vf2<f64>, reduced: Vf2<f64>, gcf: Poly2<f64>) -> Self {
        Self {
            vector_fields: vec![orig],
            reduced_fields: vec![reduced],
            gcf_factors: vec![gcf],
            separating_curves: Vec::new(),
            vf_regions: Vec::new(),
        }
    }

    /// Evaluate sign vector `s_k ∈ {-1, 0, +1}` of all separating curves at `(x, y)`.
    pub fn sign_vector(&self, x: f64, y: f64, tol: f64) -> Vec<i8> {
        self.separating_curves
            .iter()
            .map(|c| {
                let v = c.eval(&x, &y);
                if v > tol {
                    1
                } else if v < -tol {
                    -1
                } else {
                    0
                }
            })
            .collect()
    }

    /// Determine the active VF index `K` at `(x, y)` (fixes `math_charts.cpp` `.back()` bug!).
    pub fn vf_index_at(&self, x: f64, y: f64) -> usize {
        if self.vector_fields.len() <= 1 || self.separating_curves.is_empty() {
            return 0;
        }
        let signs = self.sign_vector(x, y, 1e-12);
        for (vf_idx, reg_signs) in &self.vf_regions {
            if reg_signs.len() == signs.len()
                && reg_signs
                    .iter()
                    .zip(&signs)
                    .all(|(r, s)| *s == 0 || *r == *s)
            {
                return (*vf_idx).min(self.vector_fields.len().saturating_sub(1));
            }
        }
        0
    }

    /// Check whether two points lie in the same open region (fixing `math_regions.cpp:554`).
    pub fn in_same_region(&self, p1: [f64; 2], p2: [f64; 2], tol: f64) -> bool {
        if self.separating_curves.is_empty() {
            return true;
        }
        let s1 = self.sign_vector(p1[0], p1[1], tol);
        let s2 = self.sign_vector(p2[0], p2[1], tol);
        s1.iter().zip(&s2).all(|(a, b)| *a != 0 && *a == *b)
    }

    /// Evaluate the active vector field at `(x, y)` in `R2`, optionally using reduced VF.
    pub fn eval_r2(&self, x: f64, y: f64, vf_idx: usize, use_original: bool) -> [f64; 2] {
        let fields = if use_original {
            &self.vector_fields
        } else {
            &self.reduced_fields
        };
        let Some(vf) = fields.get(vf_idx.min(fields.len().saturating_sub(1))) else {
            return [f64::NAN, f64::NAN];
        };
        [vf.p.eval(&x, &y), vf.q.eval(&x, &y)]
    }

    /// Evaluate GCF at `(x, y)` for piece `vf_idx`.
    pub fn eval_gcf(&self, x: f64, y: f64, vf_idx: usize) -> f64 {
        let Some(g) = self
            .gcf_factors
            .get(vf_idx.min(self.gcf_factors.len().saturating_sub(1)))
        else {
            return 1.0;
        };
        g.eval(&x, &y)
    }

    /// Determine `(vf_pos, vf_neg)` for sides `h_k > 0` and `h_k < 0` around a point on `h_k = 0`.
    pub fn adjacent_regions_on_curve(&self, curve_index: usize, pt: [f64; 2]) -> (usize, usize) {
        let Some(curve) = self.separating_curves.get(curve_index) else {
            return (0, 0);
        };
        let gx = curve.partial_x().eval(&pt[0], &pt[1]);
        let gy = curve.partial_y().eval(&pt[0], &pt[1]);
        let gnorm = gx.hypot(gy);
        if !gnorm.is_finite() || gnorm < 1e-12 {
            return (0, 1.min(self.vector_fields.len().saturating_sub(1)));
        }
        let eps = 1e-6;
        let nx = gx / gnorm;
        let ny = gy / gnorm;
        let vf_pos = self.vf_index_at(pt[0] + eps * nx, pt[1] + eps * ny);
        let vf_neg = self.vf_index_at(pt[0] - eps * nx, pt[1] - eps * ny);
        (vf_pos, vf_neg)
    }

    /// Project `pt` onto `h_k(x, y) = 0` using bounded exact-gradient Newton iterations.
    pub fn project_onto_curve(&self, curve_index: usize, mut pt: [f64; 2], tol: f64) -> [f64; 2] {
        let Some(curve) = self.separating_curves.get(curve_index) else {
            return pt;
        };
        let px_poly = curve.partial_x();
        let py_poly = curve.partial_y();
        for _ in 0..8 {
            let v = curve.eval(&pt[0], &pt[1]);
            if !v.is_finite() || v.abs() <= tol {
                break;
            }
            let gx = px_poly.eval(&pt[0], &pt[1]);
            let gy = py_poly.eval(&pt[0], &pt[1]);
            if !gx.is_finite() || !gy.is_finite() {
                break;
            }
            let g2 = gx * gx + gy * gy;
            if g2 < 1e-24 {
                break;
            }
            let next = [pt[0] - v * gx / g2, pt[1] - v * gy / g2];
            if !next[0].is_finite() || !next[1].is_finite() {
                break;
            }
            let nv = curve.eval(&next[0], &next[1]);
            if nv.is_finite() && nv.abs() <= v.abs() {
                pt = next;
            } else {
                break;
            }
        }
        pt
    }

    /// Evaluate the Filippov convex-combination vector field `f_S` at `pt` on curve `curve_index`
    /// between `vf_pos` (`h_k > 0`) and `vf_neg` (`h_k < 0`).
    pub fn eval_filippov_sliding(
        &self,
        curve_index: usize,
        pt: [f64; 2],
        vf_pos: usize,
        vf_neg: usize,
        use_original: bool,
        tol: f64,
    ) -> Option<FilippovSlideEval> {
        let curve = self.separating_curves.get(curve_index)?;
        let gx = curve.partial_x().eval(&pt[0], &pt[1]);
        let gy = curve.partial_y().eval(&pt[0], &pt[1]);
        if !gx.is_finite() || !gy.is_finite() {
            return None;
        }
        let fp = self.eval_r2(pt[0], pt[1], vf_pos, use_original);
        let fn_ = self.eval_r2(pt[0], pt[1], vf_neg, use_original);
        if !fp[0].is_finite() || !fp[1].is_finite() || !fn_[0].is_finite() || !fn_[1].is_finite() {
            return None;
        }
        let l_pos = gx * fp[0] + gy * fp[1];
        let l_neg = gx * fn_[0] + gy * fn_[1];
        let denom = l_pos - l_neg;
        if !denom.is_finite() || denom.abs() <= 1e-14 {
            return None;
        }
        let velocity = [
            (l_pos * fn_[0] - l_neg * fp[0]) / denom,
            (l_pos * fn_[1] - l_neg * fp[1]) / denom,
        ];
        if !velocity[0].is_finite() || !velocity[1].is_finite() {
            return None;
        }
        let lambda = -l_neg / denom;
        let mode = classify_lie_derivatives(l_pos, l_neg, tol);
        Some(FilippovSlideEval {
            velocity,
            lambda,
            l_pos,
            l_neg,
            mode,
        })
    }

    /// Classify Filippov dynamics on separating curve `curve_index` at boundary point `pt`
    /// between `vf_neg` (side `h < 0`) and `vf_pos` (side `h > 0`).
    pub fn classify_filippov(
        &self,
        curve_index: usize,
        pt: [f64; 2],
        vf_pos: usize,
        vf_neg: usize,
        use_original: bool,
        tol: f64,
    ) -> FilippovMode {
        let Some(curve) = self.separating_curves.get(curve_index) else {
            return FilippovMode::Crossing;
        };
        let gx = curve.partial_x().eval(&pt[0], &pt[1]);
        let gy = curve.partial_y().eval(&pt[0], &pt[1]);
        let fp = self.eval_r2(pt[0], pt[1], vf_pos, use_original);
        let fn_ = self.eval_r2(pt[0], pt[1], vf_neg, use_original);
        let l_pos = gx * fp[0] + gy * fp[1];
        let l_neg = gx * fn_[0] + gy * fn_[1];
        classify_lie_derivatives(l_pos, l_neg, tol)
    }

    /// Detect the earliest crossing of any separating curve along the segment `p0 -> p1`
    /// using bounded Brent root-finding.
    pub fn detect_crossing(
        &self,
        p0: [f64; 2],
        p1: [f64; 2],
        from_region: usize,
        use_original: bool,
        tol: f64,
    ) -> Result<Option<CrossingEvent>, OdeError> {
        if self.separating_curves.is_empty() {
            return Ok(None);
        }
        let mut earliest: Option<(f64, usize, [f64; 2], f64, f64)> = None;
        for (idx, curve) in self.separating_curves.iter().enumerate() {
            let v0 = curve.eval(&p0[0], &p0[1]);
            let v1 = curve.eval(&p1[0], &p1[1]);
            if !v0.is_finite() || !v1.is_finite() {
                continue;
            }
            if v0 * v1 < 0.0 {
                let g = |s: f64| {
                    let x = p0[0] + s * (p1[0] - p0[0]);
                    let y = p0[1] + s * (p1[1] - p0[1]);
                    curve.eval(&x, &y)
                };
                let alpha = brent_root(&g, 0.0, 1.0, tol.max(1e-12), 64)?;
                let pt = [
                    p0[0] + alpha * (p1[0] - p0[0]),
                    p0[1] + alpha * (p1[1] - p0[1]),
                ];
                let replace = match earliest {
                    None => true,
                    Some((best_a, _, _, _, _)) => alpha < best_a,
                };
                if replace {
                    earliest = Some((alpha, idx, pt, v0, v1));
                }
            } else if v1.abs() <= tol && v0.abs() > tol {
                let replace = match earliest {
                    None => true,
                    Some((best_a, _, _, _, _)) => 1.0 < best_a,
                };
                if replace {
                    earliest = Some((1.0, idx, p1, v0, v1));
                }
            }
        }
        let Some((alpha, curve_index, pt, v0, _)) = earliest else {
            return Ok(None);
        };
        let eps = 1e-7;
        let dx = p1[0] - p0[0];
        let dy = p1[1] - p0[1];
        let len = dx.hypot(dy).max(1e-12);
        let nx = dx / len;
        let ny = dy / len;
        let side_after = [pt[0] + eps * nx, pt[1] + eps * ny];
        let side_before = [pt[0] - eps * nx, pt[1] - eps * ny];
        let to_region = self.vf_index_at(side_after[0], side_after[1]);
        let (vf_pos, vf_neg) = if v0 > 0.0 {
            (self.vf_index_at(side_before[0], side_before[1]), to_region)
        } else {
            (to_region, self.vf_index_at(side_before[0], side_before[1]))
        };
        let mode = self.classify_filippov(curve_index, pt, vf_pos, vf_neg, use_original, tol);
        Ok(Some(CrossingEvent {
            curve_index,
            point: pt,
            from_region,
            to_region,
            mode,
            alpha,
        }))
    }
}

/// Classify Filippov mode from Lie derivatives `L_{f+} h` (side `h > 0`) and `L_{f-} h` (side `h < 0`).
pub fn classify_lie_derivatives(l_pos: f64, l_neg: f64, tol: f64) -> FilippovMode {
    if l_pos.abs() <= tol || l_neg.abs() <= tol {
        return FilippovMode::Tangent;
    }
    if l_pos * l_neg > 0.0 {
        FilippovMode::Crossing
    } else if l_pos < 0.0 && l_neg > 0.0 {
        // f+ points toward h=0 (down) and f- points toward h=0 (up)
        FilippovMode::Sliding
    } else {
        // f+ points away (up) and f- points away (down)
        FilippovMode::Escaping
    }
}
