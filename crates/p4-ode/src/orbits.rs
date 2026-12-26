//! Adaptive orbit integration on Poincaré and Poincaré–Lyapunov compactifications
//! with automatic chart switching, GCF sign handling, and piecewise Filippov events.
//!
//! Fixes the legacy adaptive-step overwrite bug (`math_orbits.cpp:343,398,422`).

use p4_analysis::ChartKind;
use p4_poly::{
    pl_charts, poincare_charts, poly_bundle, CompiledVf2, PlCharts, PoincareCharts, PolyBundle,
};

use crate::charts::{
    chart_to_psphere, psphere_to_chart, r2_to_sphere, select_poincare_chart, sphere_to_r2,
    Compactification, SpherePoint,
};
use crate::dop853::{DenseOutput, Dop853Stepper};
use crate::integrator::{brent_root, IntParams};
use crate::piecewise::{CrossingEvent, FilippovMode, PiecewiseSystem};
use crate::OdeError;

/// One sampled point along an integrated orbit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitPoint {
    pub point: SpherePoint,
    pub chart: ChartKind,
    /// `true` to connect with a line segment from the previous point; `false` after a jump.
    pub connected: bool,
    /// Time direction (`+1` forward, `-1` backward).
    pub dir: i8,
}

/// Reason an orbit integration stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    MaxPoints,
    HitInfinity,
    HitSliding,
    HitEscaping,
    HitPseudoEquilibrium,
    NonFinite,
}

#[derive(Clone, Copy, Debug)]
struct SlidingState {
    curve_index: usize,
    vf_pos: usize,
    vf_neg: usize,
    mode: FilippovMode,
}

/// Integrated trajectory with metadata and any detected piecewise crossing events.
#[derive(Clone, Debug)]
pub struct Orbit {
    pub seed: SpherePoint,
    pub points: Vec<OrbitPoint>,
    pub crossings: Vec<CrossingEvent>,
    pub stop_reason: StopReason,
}

/// Precomputed chart vector fields for fast zero-allocation RK7(8) evaluation.
#[derive(Clone, Debug)]
pub struct CompiledSystem {
    pub piecewise: PiecewiseSystem,
    pub comp: Compactification,
    pub poincare_charts: Vec<PoincareCharts<f64>>,
    pub pl_charts: Vec<PlCharts<f64>>,
    /// Precompiled SIMD-friendly paired `(P, Q)` evaluators for `[R2, U1, V1, U2, V2]`.
    pub fast_charts: Vec<[CompiledVf2; 5]>,
    pub gcf_bundles: Vec<PolyBundle<f64>>,
    pub sep_bundles: Vec<PolyBundle<f64>>,
}

impl CompiledSystem {
    pub fn compile(piecewise: PiecewiseSystem, comp: Compactification) -> Result<Self, OdeError> {
        if piecewise.vector_fields.is_empty() {
            return Err(OdeError::InvalidInput(
                "piecewise system must contain at least one vector field".into(),
            ));
        }
        if piecewise.reduced_fields.len() != piecewise.vector_fields.len() {
            return Err(OdeError::InvalidInput(
                "reduced_fields length must match vector_fields length".into(),
            ));
        }
        if piecewise.gcf_factors.len() != piecewise.vector_fields.len() {
            return Err(OdeError::InvalidInput(
                "gcf_factors length must match vector_fields length".into(),
            ));
        }
        if let Compactification::PoincareLyapunov { p, q } = comp {
            if p == 0 || q == 0 {
                return Err(OdeError::InvalidInput(
                    "Poincare-Lyapunov weights p and q must be >= 1".into(),
                ));
            }
        }
        let mut pc = Vec::new();
        let mut pl = Vec::new();
        let mut fast_charts = Vec::with_capacity(piecewise.reduced_fields.len());
        let (pw_w, qw_w) = match comp {
            Compactification::Poincare { .. } => (1, 1),
            Compactification::PoincareLyapunov { p, q } => (p, q),
        };
        for vf in &piecewise.reduced_fields {
            let r2_fast = CompiledVf2::compile(vf);
            match comp {
                Compactification::Poincare { .. } => {
                    let c = poincare_charts(&vf.p, &vf.q, &0.0);
                    fast_charts.push([
                        r2_fast,
                        CompiledVf2::compile(&c.u1),
                        CompiledVf2::compile(&c.v1),
                        CompiledVf2::compile(&c.u2),
                        CompiledVf2::compile(&c.v2),
                    ]);
                    pc.push(c);
                }
                Compactification::PoincareLyapunov { p, q } => {
                    let charts = pl_charts(&vf.p, &vf.q, p, q, &0.0)
                        .map_err(|e| OdeError::InvalidInput(e.to_string()))?;
                    fast_charts.push([
                        r2_fast,
                        CompiledVf2::compile(&charts.u1),
                        CompiledVf2::compile(&charts.v1),
                        CompiledVf2::compile(&charts.u2),
                        CompiledVf2::compile(&charts.v2),
                    ]);
                    pl.push(charts);
                }
            }
        }
        let mut gcf_bundles = Vec::with_capacity(piecewise.gcf_factors.len());
        for g in &piecewise.gcf_factors {
            gcf_bundles.push(
                poly_bundle(g, pw_w, qw_w, &0.0)
                    .map_err(|e| OdeError::InvalidInput(e.to_string()))?,
            );
        }
        let mut sep_bundles = Vec::with_capacity(piecewise.separating_curves.len());
        for c in &piecewise.separating_curves {
            sep_bundles.push(
                poly_bundle(c, pw_w, qw_w, &0.0)
                    .map_err(|e| OdeError::InvalidInput(e.to_string()))?,
            );
        }
        Ok(Self {
            piecewise,
            comp,
            poincare_charts: pc,
            pl_charts: pl,
            fast_charts,
            gcf_bundles,
            sep_bundles,
        })
    }

    pub fn eval_gcf_chart(&self, chart: ChartKind, y: [f64; 2], vf_idx: usize) -> f64 {
        let idx = vf_idx.min(self.gcf_bundles.len().saturating_sub(1));
        let Some(bundle) = self.gcf_bundles.get(idx) else {
            return 1.0;
        };
        if bundle.degree == 0 {
            return bundle.r2.eval(&0.0, &0.0);
        }
        match chart {
            ChartKind::R2 => bundle.r2.eval(&y[0], &y[1]),
            ChartKind::U1 => bundle.u1.eval(&y[0], &y[1]),
            ChartKind::V1 => bundle.v1.eval(&y[0], &y[1]),
            ChartKind::U2 => bundle.u2.eval(&y[0], &y[1]),
            ChartKind::V2 => bundle.v2.eval(&y[0], &y[1]),
        }
    }

    pub fn eval_gcf_cylinder(&self, r: f64, theta: f64, vf_idx: usize) -> f64 {
        let idx = vf_idx.min(self.gcf_bundles.len().saturating_sub(1));
        let Some(bundle) = self.gcf_bundles.get(idx) else {
            return 1.0;
        };
        if bundle.degree == 0 {
            return bundle.r2.eval(&0.0, &0.0);
        }
        let Some(ref cyl) = bundle.cylinder else {
            return 1.0;
        };
        let (si, co) = theta.sin_cos();
        cyl.eval(&r, &co, &si)
    }

    pub fn eval_chart(
        &self,
        chart: ChartKind,
        y: [f64; 2],
        vf_idx: usize,
        use_original: bool,
    ) -> [f64; 2] {
        let Some(charts) = self
            .fast_charts
            .get(vf_idx.min(self.fast_charts.len().saturating_sub(1)))
        else {
            return [f64::NAN, f64::NAN];
        };
        let slot = match chart {
            ChartKind::R2 => 0,
            ChartKind::U1 => 1,
            ChartKind::V1 => 2,
            ChartKind::U2 => 3,
            ChartKind::V2 => 4,
        };
        let mut f = charts[slot].eval_pair(y[0], y[1]);
        if use_original {
            let g = self.eval_gcf_chart(chart, y, vf_idx);
            f[0] *= g;
            f[1] *= g;
        }
        f
    }

    /// Evaluate the Poincaré–Lyapunov cylinder vector field `(r', theta')` at `(r, theta)`.
    pub fn eval_pl_cylinder(
        &self,
        r: f64,
        theta: f64,
        vf_idx: usize,
        use_original: bool,
    ) -> [f64; 2] {
        let idx = vf_idx.min(self.pl_charts.len().saturating_sub(1));
        let Some(c) = self.pl_charts.get(idx) else {
            return [f64::NAN, f64::NAN];
        };
        let (si, co) = theta.sin_cos();
        let mut f = [
            c.cylinder.0.eval(&r, &co, &si),
            c.cylinder.1.eval(&r, &co, &si),
        ];
        if use_original {
            let g = self.eval_gcf_cylinder(r, theta, idx);
            f[0] *= g;
            f[1] *= g;
        }
        f
    }

    fn sep_val_chart(&self, curve_idx: usize, chart: ChartKind, y: [f64; 2]) -> f64 {
        let Some(b) = self.sep_bundles.get(curve_idx) else {
            return 0.0;
        };
        if b.degree == 0 {
            return b.r2.eval(&0.0, &0.0);
        }
        match chart {
            ChartKind::R2 => b.r2.eval(&y[0], &y[1]),
            ChartKind::U1 => b.u1.eval(&y[0], &y[1]),
            ChartKind::V1 => b.v1.eval(&y[0], &y[1]),
            ChartKind::U2 => b.u2.eval(&y[0], &y[1]),
            ChartKind::V2 => b.v2.eval(&y[0], &y[1]),
        }
    }

    fn sep_val_cylinder(&self, curve_idx: usize, r: f64, theta: f64) -> f64 {
        let Some(b) = self.sep_bundles.get(curve_idx) else {
            return 0.0;
        };
        if b.degree == 0 {
            return b.r2.eval(&0.0, &0.0);
        }
        let Some(ref cyl) = b.cylinder else {
            return 0.0;
        };
        let (si, co) = theta.sin_cos();
        cyl.eval(&r, &co, &si)
    }

    pub fn vf_index_from_signs(&self, signs: &[i8]) -> usize {
        if self.piecewise.vector_fields.len() <= 1 || self.piecewise.separating_curves.is_empty() {
            return 0;
        }
        for (vf_idx, reg_signs) in &self.piecewise.vf_regions {
            if reg_signs.len() == signs.len()
                && reg_signs
                    .iter()
                    .zip(signs)
                    .all(|(r, s)| *s == 0 || *r == *s)
            {
                return (*vf_idx).min(self.piecewise.vector_fields.len().saturating_sub(1));
            }
        }
        0
    }

    pub fn vf_index_in_chart(&self, chart: ChartKind, y: [f64; 2]) -> usize {
        if self.piecewise.vector_fields.len() <= 1 || self.piecewise.separating_curves.is_empty() {
            return 0;
        }
        if chart == ChartKind::R2 {
            return self.piecewise.vf_index_at(y[0], y[1]);
        }
        let signs: Vec<i8> = (0..self.sep_bundles.len())
            .map(|k| {
                let v = self.sep_val_chart(k, chart, y);
                if v > 1e-12 {
                    1
                } else if v < -1e-12 {
                    -1
                } else {
                    0
                }
            })
            .collect();
        self.vf_index_from_signs(&signs)
    }

    pub fn vf_index_in_cylinder(&self, r: f64, theta: f64) -> usize {
        if self.piecewise.vector_fields.len() <= 1 || self.piecewise.separating_curves.is_empty() {
            return 0;
        }
        let signs: Vec<i8> = (0..self.sep_bundles.len())
            .map(|k| {
                let v = self.sep_val_cylinder(k, r, theta);
                if v > 1e-12 {
                    1
                } else if v < -1e-12 {
                    -1
                } else {
                    0
                }
            })
            .collect();
        self.vf_index_from_signs(&signs)
    }

    pub fn detect_crossing_in_chart(
        &self,
        chart: ChartKind,
        p0: [f64; 2],
        p1: [f64; 2],
        from_region: usize,
        use_original: bool,
        tol: f64,
    ) -> Result<Option<CrossingEvent>, OdeError> {
        if self.piecewise.separating_curves.is_empty() {
            return Ok(None);
        }
        if chart == ChartKind::R2 {
            return self
                .piecewise
                .detect_crossing(p0, p1, from_region, use_original, tol);
        }
        let mut earliest: Option<(f64, usize, [f64; 2], f64)> = None;
        for idx in 0..self.sep_bundles.len() {
            let v0 = self.sep_val_chart(idx, chart, p0);
            let v1 = self.sep_val_chart(idx, chart, p1);
            if !v0.is_finite() || !v1.is_finite() {
                continue;
            }
            if v0 * v1 < 0.0 {
                let g = |s: f64| {
                    let pt = [p0[0] + s * (p1[0] - p0[0]), p0[1] + s * (p1[1] - p0[1])];
                    self.sep_val_chart(idx, chart, pt)
                };
                let alpha = brent_root(&g, 0.0, 1.0, tol.max(1e-12), 64)?;
                let pt = [
                    p0[0] + alpha * (p1[0] - p0[0]),
                    p0[1] + alpha * (p1[1] - p0[1]),
                ];
                if match earliest {
                    None => true,
                    Some((best_a, _, _, _)) => alpha < best_a,
                } {
                    earliest = Some((alpha, idx, pt, v0));
                }
            } else if v1.abs() <= tol
                && v0.abs() > tol
                && match earliest {
                    None => true,
                    Some((best_a, _, _, _)) => 1.0 < best_a,
                }
            {
                earliest = Some((1.0, idx, p1, v0));
            }
        }
        let Some((alpha, curve_index, pt, v0)) = earliest else {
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
        let to_region = self.vf_index_in_chart(chart, side_after);
        let (vf_pos, vf_neg) = if v0 > 0.0 {
            (self.vf_index_in_chart(chart, side_before), to_region)
        } else {
            (to_region, self.vf_index_in_chart(chart, side_before))
        };
        let mode = match self.comp {
            Compactification::Poincare { .. } => {
                let xyz = chart_to_psphere(pt[0], pt[1], chart);
                if let Some(r2_pt) = crate::charts::psphere_to_r2(xyz) {
                    self.piecewise.classify_filippov(
                        curve_index,
                        r2_pt,
                        vf_pos,
                        vf_neg,
                        use_original,
                        tol,
                    )
                } else {
                    FilippovMode::Crossing
                }
            }
            Compactification::PoincareLyapunov { p, q } => {
                let sp = crate::charts::chart_to_sphere(pt[0], pt[1], chart, self.comp)
                    .unwrap_or(SpherePoint::PlFinite([0.0, 0.0]));
                if let Some(r2_pt) = crate::charts::plsphere_to_r2(sp, p, q) {
                    self.piecewise.classify_filippov(
                        curve_index,
                        r2_pt,
                        vf_pos,
                        vf_neg,
                        use_original,
                        tol,
                    )
                } else {
                    FilippovMode::Crossing
                }
            }
        };
        Ok(Some(CrossingEvent {
            curve_index,
            point: pt,
            from_region,
            to_region,
            mode,
            alpha,
        }))
    }

    pub fn detect_crossing_in_cylinder(
        &self,
        p0: [f64; 2],
        p1: [f64; 2],
        from_region: usize,
        use_original: bool,
        tol: f64,
    ) -> Result<Option<CrossingEvent>, OdeError> {
        self.detect_crossing_in_cylinder_with(p0, p1, None, from_region, use_original, tol)
    }

    pub fn detect_crossing_on_dense_in_chart(
        &self,
        chart: ChartKind,
        dense: &DenseOutput,
        from_region: usize,
        use_original: bool,
        tol: f64,
    ) -> Result<Option<CrossingEvent>, OdeError> {
        if self.piecewise.separating_curves.is_empty() {
            return Ok(None);
        }
        let p0 = dense.y0;
        let p1 = dense.y1;
        let mut earliest: Option<(f64, usize, [f64; 2], f64)> = None;
        for idx in 0..self.sep_bundles.len() {
            let v0 = self.sep_val_chart(idx, chart, p0);
            let v1 = self.sep_val_chart(idx, chart, p1);
            if !v0.is_finite() || !v1.is_finite() {
                continue;
            }
            if v0 * v1 < 0.0 {
                let g = |s: f64| {
                    let pt = dense.eval(s);
                    self.sep_val_chart(idx, chart, pt)
                };
                let alpha = brent_root(&g, 0.0, 1.0, tol.max(1e-12), 64)?;
                let pt = dense.eval(alpha);
                if match earliest {
                    None => true,
                    Some((best_a, _, _, _)) => alpha < best_a,
                } {
                    earliest = Some((alpha, idx, pt, v0));
                }
            } else if v1.abs() <= tol
                && v0.abs() > tol
                && match earliest {
                    None => true,
                    Some((best_a, _, _, _)) => 1.0 < best_a,
                }
            {
                earliest = Some((1.0, idx, p1, v0));
            }
        }
        let Some((alpha, curve_index, pt, v0)) = earliest else {
            return Ok(None);
        };
        Ok(Some(self.build_chart_crossing_event(
            chart,
            p0,
            p1,
            curve_index,
            pt,
            v0,
            alpha,
            from_region,
            use_original,
            tol,
        )))
    }

    pub fn has_crossing_bracket_in_chart(
        &self,
        chart: ChartKind,
        p0: [f64; 2],
        p1: [f64; 2],
        tol: f64,
    ) -> bool {
        for idx in 0..self.sep_bundles.len() {
            let v0 = self.sep_val_chart(idx, chart, p0);
            let v1 = self.sep_val_chart(idx, chart, p1);
            if !v0.is_finite() || !v1.is_finite() {
                continue;
            }
            if v0 * v1 < 0.0 || (v1.abs() <= tol && v0.abs() > tol) {
                return true;
            }
        }
        false
    }

    pub fn has_crossing_bracket_in_cylinder(&self, p0: [f64; 2], p1: [f64; 2], tol: f64) -> bool {
        for idx in 0..self.sep_bundles.len() {
            let v0 = self.sep_val_cylinder(idx, p0[0], p0[1]);
            let v1 = self.sep_val_cylinder(idx, p1[0], p1[1]);
            if !v0.is_finite() || !v1.is_finite() {
                continue;
            }
            if v0 * v1 < 0.0 || (v1.abs() <= tol && v0.abs() > tol) {
                return true;
            }
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn build_chart_crossing_event(
        &self,
        chart: ChartKind,
        p0: [f64; 2],
        p1: [f64; 2],
        curve_index: usize,
        pt: [f64; 2],
        v0: f64,
        alpha: f64,
        from_region: usize,
        use_original: bool,
        tol: f64,
    ) -> CrossingEvent {
        let eps = 1e-7;
        let dx = p1[0] - p0[0];
        let dy = p1[1] - p0[1];
        let len = dx.hypot(dy).max(1e-12);
        let nx = dx / len;
        let ny = dy / len;
        let side_after = [pt[0] + eps * nx, pt[1] + eps * ny];
        let side_before = [pt[0] - eps * nx, pt[1] - eps * ny];
        let to_region = self.vf_index_in_chart(chart, side_after);
        let (vf_pos, vf_neg) = if v0 > 0.0 {
            (self.vf_index_in_chart(chart, side_before), to_region)
        } else {
            (to_region, self.vf_index_in_chart(chart, side_before))
        };
        let mode = match self.comp {
            Compactification::Poincare { .. } => {
                let xyz = chart_to_psphere(pt[0], pt[1], chart);
                if let Some(r2_pt) = crate::charts::psphere_to_r2(xyz) {
                    self.piecewise.classify_filippov(
                        curve_index,
                        r2_pt,
                        vf_pos,
                        vf_neg,
                        use_original,
                        tol,
                    )
                } else {
                    FilippovMode::Crossing
                }
            }
            Compactification::PoincareLyapunov { p, q } => {
                let sp = crate::charts::chart_to_sphere(pt[0], pt[1], chart, self.comp)
                    .unwrap_or(SpherePoint::PlFinite([0.0, 0.0]));
                if let Some(r2_pt) = crate::charts::plsphere_to_r2(sp, p, q) {
                    self.piecewise.classify_filippov(
                        curve_index,
                        r2_pt,
                        vf_pos,
                        vf_neg,
                        use_original,
                        tol,
                    )
                } else {
                    FilippovMode::Crossing
                }
            }
        };
        CrossingEvent {
            curve_index,
            point: pt,
            from_region,
            to_region,
            mode,
            alpha,
        }
    }

    pub fn detect_crossing_on_dense_in_cylinder(
        &self,
        dense: &DenseOutput,
        from_region: usize,
        use_original: bool,
        tol: f64,
    ) -> Result<Option<CrossingEvent>, OdeError> {
        self.detect_crossing_in_cylinder_with(
            dense.y0,
            dense.y1,
            Some(dense),
            from_region,
            use_original,
            tol,
        )
    }

    fn detect_crossing_in_cylinder_with(
        &self,
        p0: [f64; 2],
        p1: [f64; 2],
        dense: Option<&DenseOutput>,
        from_region: usize,
        use_original: bool,
        tol: f64,
    ) -> Result<Option<CrossingEvent>, OdeError> {
        if self.piecewise.separating_curves.is_empty() {
            return Ok(None);
        }
        let mut earliest: Option<(f64, usize, [f64; 2], f64)> = None;
        for idx in 0..self.sep_bundles.len() {
            let v0 = self.sep_val_cylinder(idx, p0[0], p0[1]);
            let v1 = self.sep_val_cylinder(idx, p1[0], p1[1]);
            if !v0.is_finite() || !v1.is_finite() {
                continue;
            }
            if v0 * v1 < 0.0 {
                let g = |s: f64| {
                    let pt = if let Some(d) = dense {
                        d.eval(s)
                    } else {
                        [p0[0] + s * (p1[0] - p0[0]), p0[1] + s * (p1[1] - p0[1])]
                    };
                    self.sep_val_cylinder(idx, pt[0], pt[1])
                };
                let alpha = brent_root(&g, 0.0, 1.0, tol.max(1e-12), 64)?;
                let pt = if let Some(d) = dense {
                    d.eval(alpha)
                } else {
                    [
                        p0[0] + alpha * (p1[0] - p0[0]),
                        p0[1] + alpha * (p1[1] - p0[1]),
                    ]
                };
                if match earliest {
                    None => true,
                    Some((best_a, _, _, _)) => alpha < best_a,
                } {
                    earliest = Some((alpha, idx, pt, v0));
                }
            } else if v1.abs() <= tol
                && v0.abs() > tol
                && match earliest {
                    None => true,
                    Some((best_a, _, _, _)) => 1.0 < best_a,
                }
            {
                earliest = Some((1.0, idx, p1, v0));
            }
        }
        let Some((alpha, curve_index, pt, v0)) = earliest else {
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
        let to_region = self.vf_index_in_cylinder(side_after[0], side_after[1]);
        let (vf_pos, vf_neg) = if v0 > 0.0 {
            (
                self.vf_index_in_cylinder(side_before[0], side_before[1]),
                to_region,
            )
        } else {
            (
                to_region,
                self.vf_index_in_cylinder(side_before[0], side_before[1]),
            )
        };
        let mode = if let Some(r2_pt) = sphere_to_r2(
            SpherePoint::PlCylinder {
                r: pt[0],
                theta: pt[1],
            },
            self.comp,
        ) {
            self.piecewise
                .classify_filippov(curve_index, r2_pt, vf_pos, vf_neg, use_original, tol)
        } else {
            FilippovMode::Crossing
        };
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

/// Integrate an orbit from `seed` in direction `dir` (`+1` forward, `-1` backward).
fn sliding_signed_speed(curve: &p4_poly::Poly2<f64>, pt: [f64; 2], vel: [f64; 2]) -> Option<f64> {
    let gx = curve.partial_x().eval(&pt[0], &pt[1]);
    let gy = curve.partial_y().eval(&pt[0], &pt[1]);
    let gnorm = gx.hypot(gy);
    if !gnorm.is_finite() || gnorm <= 1e-12 {
        return None;
    }
    // Unit curve tangent T = (-h_y, h_x) / |∇h| varies smoothly along regular manifolds.
    let vt = (-gy * vel[0] + gx * vel[1]) / gnorm;
    vt.is_finite().then_some(vt)
}

pub fn integrate_orbit(
    sys: &CompiledSystem,
    seed: SpherePoint,
    dir: i8,
    params: &IntParams,
) -> Result<Orbit, OdeError> {
    params.validate()?;
    let mut dir_sign = if dir < 0 { -1.0 } else { 1.0 };
    let mut dir_i8 = if dir < 0 { -1 } else { 1 };
    let mut points = Vec::with_capacity(params.max_points.min(4096));
    let mut crossings = Vec::new();
    let mut stop_reason = StopReason::MaxPoints;

    let mut cur_pt = seed;
    let mut in_cylinder = false;
    let mut cur_chart = match cur_pt {
        SpherePoint::Poincare(xyz) => select_poincare_chart(xyz),
        SpherePoint::PlFinite(_) => ChartKind::R2,
        SpherePoint::PlCylinder { r, theta } => {
            if r <= 1e-12 {
                return Ok(Orbit {
                    seed,
                    points: vec![OrbitPoint {
                        point: SpherePoint::PlCylinder { r: 0.0, theta },
                        chart: ChartKind::R2,
                        connected: false,
                        dir: dir_i8,
                    }],
                    crossings,
                    stop_reason: StopReason::HitInfinity,
                });
            }
            in_cylinder = true;
            ChartKind::R2
        }
    };

    let mut y = match cur_pt {
        SpherePoint::Poincare(xyz) => psphere_to_chart(xyz, cur_chart).unwrap_or([0.0, 0.0]),
        SpherePoint::PlFinite(xy) => xy,
        SpherePoint::PlCylinder { r, theta } => [r, theta],
    };

    let mut vf_idx = if in_cylinder {
        sys.vf_index_in_cylinder(y[0], y[1])
    } else {
        sys.vf_index_in_chart(cur_chart, y)
    };
    let mut hh = params.step_size.abs().clamp(params.h_min, params.h_max) * dir_sign;
    let mut pending_jump = false;
    let mut stepper = Dop853Stepper::new();
    let mut sliding_state: Option<SlidingState> = None;

    // If seeded directly on a sliding (forward) or escaping (backward) segment, start in sliding mode.
    if !sys.piecewise.separating_curves.is_empty() {
        if let Some(r2_seed) = sphere_to_r2(cur_pt, sys.comp) {
            for (c_idx, curve) in sys.piecewise.separating_curves.iter().enumerate() {
                let v = curve.eval(&r2_seed[0], &r2_seed[1]);
                if v.is_finite() && v.abs() <= 1e-9 {
                    let (vf_pos, vf_neg) = sys.piecewise.adjacent_regions_on_curve(c_idx, r2_seed);
                    if let Some(ev) = sys.piecewise.eval_filippov_sliding(
                        c_idx,
                        r2_seed,
                        vf_pos,
                        vf_neg,
                        params.use_original_vf,
                        1e-12,
                    ) {
                        if (ev.mode == FilippovMode::Sliding && dir_i8 > 0)
                            || (ev.mode == FilippovMode::Escaping && dir_i8 < 0)
                        {
                            sliding_state = Some(SlidingState {
                                curve_index: c_idx,
                                vf_pos,
                                vf_neg,
                                mode: ev.mode,
                            });
                            in_cylinder = false;
                            cur_chart = ChartKind::R2;
                            y = sys.piecewise.project_onto_curve(c_idx, r2_seed, 1e-12);
                            break;
                        }
                    }
                }
            }
        }
    }

    points.push(OrbitPoint {
        point: cur_pt,
        chart: cur_chart,
        connected: false,
        dir: dir_i8,
    });

    for _ in 0..params.max_points {
        if let Some(sl) = sliding_state {
            let Some(cur_eval) = sys.piecewise.eval_filippov_sliding(
                sl.curve_index,
                y,
                sl.vf_pos,
                sl.vf_neg,
                params.use_original_vf,
                1e-12,
            ) else {
                stop_reason = StopReason::NonFinite;
                break;
            };
            let fp0 = sys
                .piecewise
                .eval_r2(y[0], y[1], sl.vf_pos, params.use_original_vf);
            let fn0 = sys
                .piecewise
                .eval_r2(y[0], y[1], sl.vf_neg, params.use_original_vf);
            let pseudo_tol = 1e-8 * (fp0[0].hypot(fp0[1]) + fn0[0].hypot(fn0[1]) + 1.0);
            let cur_speed = cur_eval.velocity[0].hypot(cur_eval.velocity[1]);
            if !cur_speed.is_finite() {
                stop_reason = StopReason::NonFinite;
                break;
            }
            if cur_speed <= pseudo_tol {
                stop_reason = StopReason::HitPseudoEquilibrium;
                break;
            }

            let prev_r2 = y;
            let mut next_r2 = y;
            let mut slide_deriv = |st: [f64; 2]| {
                let p = sys.piecewise.project_onto_curve(sl.curve_index, st, 1e-12);
                sys.piecewise
                    .eval_filippov_sliding(
                        sl.curve_index,
                        p,
                        sl.vf_pos,
                        sl.vf_neg,
                        params.use_original_vf,
                        1e-12,
                    )
                    .map(|e| e.velocity)
                    .unwrap_or([f64::NAN, f64::NAN])
            };
            let Ok(step_info) = stepper.step(
                &mut slide_deriv,
                &mut next_r2,
                &mut hh,
                params.h_min,
                params.h_max,
                params.tolerance,
            ) else {
                stop_reason = StopReason::NonFinite;
                break;
            };
            next_r2 = sys
                .piecewise
                .project_onto_curve(sl.curve_index, next_r2, 1e-12);
            if !next_r2[0].is_finite() || !next_r2[1].is_finite() {
                stop_reason = StopReason::NonFinite;
                break;
            }
            if next_r2[0].hypot(next_r2[1]) > 1e6 {
                let sp = r2_to_sphere(next_r2[0], next_r2[1], sys.comp);
                points.push(OrbitPoint {
                    point: sp,
                    chart: ChartKind::R2,
                    connected: !pending_jump,
                    dir: dir_i8,
                });
                stop_reason = StopReason::HitInfinity;
                break;
            }

            // Check if a secondary separating curve j != sl.curve_index was crossed.
            let mut sec_hit: Option<(f64, usize, [f64; 2])> = None;
            for (c_idx, curve) in sys.piecewise.separating_curves.iter().enumerate() {
                if c_idx == sl.curve_index {
                    continue;
                }
                let v0 = curve.eval(&prev_r2[0], &prev_r2[1]);
                let v1 = curve.eval(&next_r2[0], &next_r2[1]);
                if v0.is_finite() && v1.is_finite() && v0 * v1 < 0.0 {
                    let dense = stepper.dense_output(&mut slide_deriv, &step_info);
                    let g = |s: f64| {
                        let p =
                            sys.piecewise
                                .project_onto_curve(sl.curve_index, dense.eval(s), 1e-12);
                        curve.eval(&p[0], &p[1])
                    };
                    if let Ok(alpha) = brent_root(&g, 0.0, 1.0, 1e-12, 64) {
                        let pt = sys.piecewise.project_onto_curve(
                            sl.curve_index,
                            dense.eval(alpha),
                            1e-12,
                        );
                        if sec_hit.map_or(true, |(ba, _, _)| alpha < ba) {
                            sec_hit = Some((alpha, c_idx, pt));
                        }
                    }
                }
            }
            if let Some((alpha, sec_idx, pt)) = sec_hit {
                let sp = r2_to_sphere(pt[0], pt[1], sys.comp);
                points.push(OrbitPoint {
                    point: sp,
                    chart: ChartKind::R2,
                    connected: !pending_jump,
                    dir: dir_i8,
                });

                // Advance slightly past the secondary curve h_2 = 0 before probing
                // adjacent regions along h_1 = 0 so h_2 does not match as a sign=0 wildcard.
                let sec_curve = &sys.piecewise.separating_curves[sec_idx];
                let v_prev = sec_curve.eval(&prev_r2[0], &prev_r2[1]);
                let step_dx = next_r2[0] - pt[0];
                let step_dy = next_r2[1] - pt[1];
                let step_len = step_dx.hypot(step_dy);
                let (tdx, tdy) = if step_len.is_finite() && step_len > 1e-12 {
                    (step_dx / step_len, step_dy / step_len)
                } else {
                    (
                        dir_sign * cur_eval.velocity[0] / cur_speed.max(1e-12),
                        dir_sign * cur_eval.velocity[1] / cur_speed.max(1e-12),
                    )
                };
                let probe_delta = (1e-4_f64).min(0.5 * step_len).max(1e-5);
                let mut probe_pt = sys.piecewise.project_onto_curve(
                    sl.curve_index,
                    [pt[0] + probe_delta * tdx, pt[1] + probe_delta * tdy],
                    1e-12,
                );
                let v_probe = sec_curve.eval(&probe_pt[0], &probe_pt[1]);
                if !v_probe.is_finite() || (v_prev.is_finite() && v_prev * v_probe >= 0.0) {
                    probe_pt = next_r2;
                }

                let (new_pos, new_neg) = sys
                    .piecewise
                    .adjacent_regions_on_curve(sl.curve_index, probe_pt);
                let ev_opt = sys.piecewise.eval_filippov_sliding(
                    sl.curve_index,
                    probe_pt,
                    new_pos,
                    new_neg,
                    params.use_original_vf,
                    1e-12,
                );
                if let Some(ev) = ev_opt {
                    if (ev.mode == FilippovMode::Sliding && dir_i8 > 0)
                        || (ev.mode == FilippovMode::Escaping && dir_i8 < 0)
                    {
                        crossings.push(CrossingEvent {
                            curve_index: sec_idx,
                            point: pt,
                            from_region: sl.vf_pos,
                            to_region: new_pos,
                            mode: FilippovMode::Crossing,
                            alpha,
                        });
                        y = probe_pt;
                        sliding_state = Some(SlidingState {
                            curve_index: sl.curve_index,
                            vf_pos: new_pos,
                            vf_neg: new_neg,
                            mode: ev.mode,
                        });
                        pending_jump = false;
                        stepper.reset();
                        continue;
                    }
                }

                // Exit sliding into the open region selected by the Lie-derivative sign.
                // Compute Lie derivatives directly so continuous crossings (`l_pos == l_neg`)
                // do not lose direction when `eval_filippov_sliding` returns `None`.
                let curve = &sys.piecewise.separating_curves[sl.curve_index];
                let gx = curve.partial_x().eval(&probe_pt[0], &probe_pt[1]);
                let gy = curve.partial_y().eval(&probe_pt[0], &probe_pt[1]);
                let gnorm = gx.hypot(gy).max(1e-12);
                let (l_pos, l_neg) = if let Some(ev) = ev_opt {
                    (ev.l_pos, ev.l_neg)
                } else {
                    let fp = sys.piecewise.eval_r2(
                        probe_pt[0],
                        probe_pt[1],
                        new_pos,
                        params.use_original_vf,
                    );
                    let fn_ = sys.piecewise.eval_r2(
                        probe_pt[0],
                        probe_pt[1],
                        new_neg,
                        params.use_original_vf,
                    );
                    (gx * fp[0] + gy * fp[1], gx * fn_[0] + gy * fn_[1])
                };
                let (target_region, side_sign) = if dir_sign * l_pos > 0.0 {
                    (new_pos, 1.0_f64)
                } else if dir_sign * l_neg < 0.0 {
                    (new_neg, -1.0_f64)
                } else if l_pos.abs() >= l_neg.abs() {
                    (new_pos, 1.0_f64)
                } else {
                    (new_neg, -1.0_f64)
                };
                crossings.push(CrossingEvent {
                    curve_index: sec_idx,
                    point: pt,
                    from_region: sl.vf_pos,
                    to_region: target_region,
                    mode: FilippovMode::Crossing,
                    alpha,
                });

                let dep_r2 = [
                    probe_pt[0] + 1e-5 * side_sign * gx / gnorm,
                    probe_pt[1] + 1e-5 * side_sign * gy / gnorm,
                ];
                cur_pt = r2_to_sphere(dep_r2[0], dep_r2[1], sys.comp);
                match sys.comp {
                    Compactification::Poincare { .. } => {
                        if let SpherePoint::Poincare(xyz) = cur_pt {
                            cur_chart = select_poincare_chart(xyz);
                            y = psphere_to_chart(xyz, cur_chart).unwrap_or(dep_r2);
                        }
                    }
                    Compactification::PoincareLyapunov { .. } => {
                        if let SpherePoint::PlCylinder { r, theta } = cur_pt {
                            in_cylinder = true;
                            cur_chart = ChartKind::R2;
                            y = [r, theta];
                        } else {
                            in_cylinder = false;
                            cur_chart = ChartKind::R2;
                            y = dep_r2;
                        }
                    }
                }
                vf_idx = target_region;
                sliding_state = None;
                pending_jump = false;
                stepper.reset();
                continue;
            }

            let next_eval_opt = sys.piecewise.eval_filippov_sliding(
                sl.curve_index,
                next_r2,
                sl.vf_pos,
                sl.vf_neg,
                params.use_original_vf,
                1e-12,
            );
            let Some(next_eval) = next_eval_opt else {
                stop_reason = StopReason::NonFinite;
                break;
            };

            // Check fold / tangency departure (L_{f+} h = 0 or L_{f-} h = 0).
            let fold_exit = match sl.mode {
                FilippovMode::Sliding => {
                    if next_eval.l_pos >= -1e-10 {
                        Some((true, sl.vf_pos, 1.0_f64))
                    } else if next_eval.l_neg <= 1e-10 {
                        Some((false, sl.vf_neg, -1.0_f64))
                    } else {
                        None
                    }
                }
                FilippovMode::Escaping => {
                    if next_eval.l_pos <= 1e-10 {
                        Some((true, sl.vf_pos, 1.0_f64))
                    } else if next_eval.l_neg >= -1e-10 {
                        Some((false, sl.vf_neg, -1.0_f64))
                    } else {
                        None
                    }
                }
                _ => None,
            };

            if let Some((is_pos_side, target_vf, side_sign)) = fold_exit {
                let dense = stepper.dense_output(&mut slide_deriv, &step_info);
                let l_at = |s: f64| -> f64 {
                    let p = sys
                        .piecewise
                        .project_onto_curve(sl.curve_index, dense.eval(s), 1e-12);
                    sys.piecewise
                        .eval_filippov_sliding(
                            sl.curve_index,
                            p,
                            sl.vf_pos,
                            sl.vf_neg,
                            params.use_original_vf,
                            1e-12,
                        )
                        .map(|e| if is_pos_side { e.l_pos } else { e.l_neg })
                        .unwrap_or(f64::NAN)
                };
                let (alpha, fold_pt) = if l_at(0.0) * l_at(1.0) <= 0.0 {
                    let a = brent_root(&l_at, 0.0, 1.0, 1e-12, 64).unwrap_or(1.0);
                    let pt = sys
                        .piecewise
                        .project_onto_curve(sl.curve_index, dense.eval(a), 1e-12);
                    (a, pt)
                } else {
                    (1.0, next_r2)
                };
                let fold_sp = r2_to_sphere(fold_pt[0], fold_pt[1], sys.comp);
                points.push(OrbitPoint {
                    point: fold_sp,
                    chart: ChartKind::R2,
                    connected: !pending_jump,
                    dir: dir_i8,
                });
                crossings.push(CrossingEvent {
                    curve_index: sl.curve_index,
                    point: fold_pt,
                    from_region: if is_pos_side { sl.vf_neg } else { sl.vf_pos },
                    to_region: target_vf,
                    mode: FilippovMode::Tangent,
                    alpha,
                });

                // Nudge slightly into the departing open region and follow the vector field tangent.
                let curve = &sys.piecewise.separating_curves[sl.curve_index];
                let gx = curve.partial_x().eval(&fold_pt[0], &fold_pt[1]);
                let gy = curve.partial_y().eval(&fold_pt[0], &fold_pt[1]);
                let gnorm = gx.hypot(gy).max(1e-12);
                let f_dep = sys.piecewise.eval_r2(
                    fold_pt[0],
                    fold_pt[1],
                    target_vf,
                    params.use_original_vf,
                );
                let fnorm = f_dep[0].hypot(f_dep[1]).max(1e-12);
                let eps = 1e-5_f64;
                let dep_r2 = [
                    fold_pt[0] + eps * (side_sign * gx / gnorm + dir_sign * f_dep[0] / fnorm),
                    fold_pt[1] + eps * (side_sign * gy / gnorm + dir_sign * f_dep[1] / fnorm),
                ];
                let dep_sp = r2_to_sphere(dep_r2[0], dep_r2[1], sys.comp);
                match sys.comp {
                    Compactification::Poincare { .. } => {
                        if let SpherePoint::Poincare(xyz) = dep_sp {
                            cur_chart = select_poincare_chart(xyz);
                            y = psphere_to_chart(xyz, cur_chart).unwrap_or(dep_r2);
                        }
                    }
                    Compactification::PoincareLyapunov { .. } => {
                        if let SpherePoint::PlCylinder { r, theta } = dep_sp {
                            in_cylinder = true;
                            cur_chart = ChartKind::R2;
                            y = [r, theta];
                        } else {
                            in_cylinder = false;
                            cur_chart = ChartKind::R2;
                            y = dep_r2;
                        }
                    }
                }
                vf_idx = target_vf;
                sliding_state = None;
                pending_jump = false;
                stepper.reset();
                continue;
            }

            // Check pseudo-equilibrium along step via tangential signed speed v · T
            // (so tightly curved regular sliding manifolds never falsely halt when steps bend >= 90°).
            let curve = &sys.piecewise.separating_curves[sl.curve_index];
            let cur_vt = sliding_signed_speed(curve, y, cur_eval.velocity);
            let next_vt = sliding_signed_speed(curve, next_r2, next_eval.velocity);
            let reversed = match (cur_vt, next_vt) {
                (Some(a), Some(b)) => a * b <= 0.0,
                _ => {
                    cur_eval.velocity[0] * next_eval.velocity[0]
                        + cur_eval.velocity[1] * next_eval.velocity[1]
                        <= 0.0
                }
            };
            let next_speed = next_eval.velocity[0].hypot(next_eval.velocity[1]);
            if reversed || next_speed <= pseudo_tol {
                let pe_pt = if reversed {
                    let dense = stepper.dense_output(&mut slide_deriv, &step_info);
                    let ref_v = cur_eval.velocity;
                    let use_tangent = cur_vt.is_some();
                    let g = |s: f64| -> f64 {
                        let p =
                            sys.piecewise
                                .project_onto_curve(sl.curve_index, dense.eval(s), 1e-12);
                        sys.piecewise
                            .eval_filippov_sliding(
                                sl.curve_index,
                                p,
                                sl.vf_pos,
                                sl.vf_neg,
                                params.use_original_vf,
                                1e-12,
                            )
                            .and_then(|e| {
                                if use_tangent {
                                    sliding_signed_speed(curve, p, e.velocity)
                                } else {
                                    Some(e.velocity[0] * ref_v[0] + e.velocity[1] * ref_v[1])
                                }
                            })
                            .unwrap_or(f64::NAN)
                    };
                    let alpha = brent_root(&g, 0.0, 1.0, 1e-12, 64).unwrap_or(1.0);
                    sys.piecewise
                        .project_onto_curve(sl.curve_index, dense.eval(alpha), 1e-12)
                } else {
                    next_r2
                };
                points.push(OrbitPoint {
                    point: r2_to_sphere(pe_pt[0], pe_pt[1], sys.comp),
                    chart: ChartKind::R2,
                    connected: !pending_jump,
                    dir: dir_i8,
                });
                stop_reason = StopReason::HitPseudoEquilibrium;
                break;
            }

            y = next_r2;
            cur_pt = r2_to_sphere(y[0], y[1], sys.comp);
            points.push(OrbitPoint {
                point: cur_pt,
                chart: ChartKind::R2,
                connected: !pending_jump,
                dir: dir_i8,
            });
            pending_jump = false;
            continue;
        }

        let prev_y = y;
        let mut next_y = y;
        let step_res = if in_cylinder {
            let mut deriv = |state: [f64; 2]| {
                sys.eval_pl_cylinder(state[0], state[1], vf_idx, params.use_original_vf)
            };
            stepper.step(
                &mut deriv,
                &mut next_y,
                &mut hh,
                params.h_min,
                params.h_max,
                params.tolerance,
            )
        } else {
            let mut deriv =
                |state: [f64; 2]| sys.eval_chart(cur_chart, state, vf_idx, params.use_original_vf);
            stepper.step(
                &mut deriv,
                &mut next_y,
                &mut hh,
                params.h_min,
                params.h_max,
                params.tolerance,
            )
        };
        let Ok(step_info) = step_res else {
            stop_reason = StopReason::NonFinite;
            break;
        };

        // Exact piecewise crossing detection across ALL charts using DOP853 dense output
        if !sys.piecewise.separating_curves.is_empty() {
            let cross_res = if in_cylinder {
                if sys.has_crossing_bracket_in_cylinder(prev_y, next_y, 1e-9) {
                    let mut deriv = |state: [f64; 2]| {
                        sys.eval_pl_cylinder(state[0], state[1], vf_idx, params.use_original_vf)
                    };
                    let dense = stepper.dense_output(&mut deriv, &step_info);
                    sys.detect_crossing_on_dense_in_cylinder(
                        &dense,
                        vf_idx,
                        params.use_original_vf,
                        1e-9,
                    )
                } else {
                    Ok(None)
                }
            } else if sys.has_crossing_bracket_in_chart(cur_chart, prev_y, next_y, 1e-9) {
                let mut deriv = |state: [f64; 2]| {
                    sys.eval_chart(cur_chart, state, vf_idx, params.use_original_vf)
                };
                let dense = stepper.dense_output(&mut deriv, &step_info);
                sys.detect_crossing_on_dense_in_chart(
                    cur_chart,
                    &dense,
                    vf_idx,
                    params.use_original_vf,
                    1e-9,
                )
            } else {
                Ok(None)
            };
            if let Ok(Some(ev)) = cross_res {
                let cross_pt = if in_cylinder {
                    SpherePoint::PlCylinder {
                        r: ev.point[0],
                        theta: ev.point[1],
                    }
                } else {
                    match sys.comp {
                        Compactification::Poincare { .. } => SpherePoint::Poincare(
                            chart_to_psphere(ev.point[0], ev.point[1], cur_chart),
                        ),
                        Compactification::PoincareLyapunov { .. } => {
                            r2_to_sphere(ev.point[0], ev.point[1], sys.comp)
                        }
                    }
                };
                points.push(OrbitPoint {
                    point: cross_pt,
                    chart: cur_chart,
                    connected: !pending_jump,
                    dir: dir_i8,
                });
                crossings.push(ev);
                match ev.mode {
                    FilippovMode::Sliding if dir_i8 > 0 => {
                        if let Some(r2_pt) = sphere_to_r2(cross_pt, sys.comp) {
                            let proj =
                                sys.piecewise
                                    .project_onto_curve(ev.curve_index, r2_pt, 1e-12);
                            let (vf_pos, vf_neg) = sys
                                .piecewise
                                .adjacent_regions_on_curve(ev.curve_index, proj);
                            sliding_state = Some(SlidingState {
                                curve_index: ev.curve_index,
                                vf_pos,
                                vf_neg,
                                mode: FilippovMode::Sliding,
                            });
                            in_cylinder = false;
                            cur_chart = ChartKind::R2;
                            y = proj;
                            pending_jump = false;
                            stepper.reset();
                            continue;
                        }
                        stop_reason = StopReason::HitSliding;
                        break;
                    }
                    FilippovMode::Escaping if dir_i8 < 0 => {
                        if let Some(r2_pt) = sphere_to_r2(cross_pt, sys.comp) {
                            let proj =
                                sys.piecewise
                                    .project_onto_curve(ev.curve_index, r2_pt, 1e-12);
                            let (vf_pos, vf_neg) = sys
                                .piecewise
                                .adjacent_regions_on_curve(ev.curve_index, proj);
                            sliding_state = Some(SlidingState {
                                curve_index: ev.curve_index,
                                vf_pos,
                                vf_neg,
                                mode: FilippovMode::Escaping,
                            });
                            in_cylinder = false;
                            cur_chart = ChartKind::R2;
                            y = proj;
                            pending_jump = false;
                            stepper.reset();
                            continue;
                        }
                        stop_reason = StopReason::HitEscaping;
                        break;
                    }
                    FilippovMode::Sliding => {
                        stop_reason = StopReason::HitSliding;
                        break;
                    }
                    FilippovMode::Escaping => {
                        stop_reason = StopReason::HitEscaping;
                        break;
                    }
                    FilippovMode::Crossing | FilippovMode::Tangent => {
                        // Advance only a tiny epsilon past the crossing point into the new region.
                        // When a step lands directly on the boundary (alpha == 1.0, next_y == ev.point),
                        // fall back to the outgoing flow direction so we never stall on h = 0.
                        let dx = next_y[0] - ev.point[0];
                        let dy = next_y[1] - ev.point[1];
                        let dlen = dx.hypot(dy);
                        let (ux, uy) = if dlen.is_finite() && dlen >= 1e-12 {
                            (dx / dlen, dy / dlen)
                        } else {
                            let f_out = if in_cylinder {
                                sys.eval_pl_cylinder(
                                    ev.point[0],
                                    ev.point[1],
                                    ev.to_region,
                                    params.use_original_vf,
                                )
                            } else {
                                sys.eval_chart(
                                    cur_chart,
                                    ev.point,
                                    ev.to_region,
                                    params.use_original_vf,
                                )
                            };
                            let vx = dir_sign * f_out[0];
                            let vy = dir_sign * f_out[1];
                            let vlen = vx.hypot(vy);
                            if vlen.is_finite() && vlen >= 1e-12 {
                                (vx / vlen, vy / vlen)
                            } else {
                                let bx = ev.point[0] - prev_y[0];
                                let by = ev.point[1] - prev_y[1];
                                let blen = bx.hypot(by);
                                if blen.is_finite() && blen >= 1e-12 {
                                    (bx / blen, by / blen)
                                } else {
                                    (0.0, 0.0)
                                }
                            }
                        };
                        let eps = 1e-7;
                        y = [ev.point[0] + ux * eps, ev.point[1] + uy * eps];
                        vf_idx = ev.to_region;
                        stepper.reset();
                        pending_jump = false;
                        continue;
                    }
                }
            }
        }

        y = next_y;

        match sys.comp {
            Compactification::Poincare { .. } => {
                let xyz = chart_to_psphere(y[0], y[1], cur_chart);
                if cur_chart != ChartKind::R2 && y[1] < -1e-6 {
                    let idx = vf_idx.min(sys.poincare_charts.len().saturating_sub(1));
                    if let Some(c) = sys.poincare_charts.get(idx) {
                        if c.sing_inf {
                            // Antipodal jump across a line of singularities at infinity.
                            // Because `poincare_charts` already divided out one factor of `z2`,
                            // the desingularized time rescaling across `z2 = 0` flips by
                            // (-1)^(d - 2 + g_eff) = -c.dir_vec_field * (-1)^g_eff, where g_eff is
                            // the GCF degree when `use_original_vf` is enabled (and 0 otherwise).
                            let anti = [-xyz[0], -xyz[1], -xyz[2]];
                            let next_chart = select_poincare_chart(anti);
                            if let Some(ny) = psphere_to_chart(anti, next_chart) {
                                let gcf_sign: i8 = if params.use_original_vf {
                                    let g_deg = sys
                                        .gcf_bundles
                                        .get(vf_idx.min(sys.gcf_bundles.len().saturating_sub(1)))
                                        .map_or(0, |b| b.degree);
                                    if g_deg % 2 == 1 {
                                        -1
                                    } else {
                                        1
                                    }
                                } else {
                                    1
                                };
                                let flip = -c.dir_vec_field * gcf_sign;
                                cur_chart = next_chart;
                                y = ny;
                                if flip < 0 {
                                    hh = -hh;
                                    dir_i8 = -dir_i8;
                                    dir_sign = -dir_sign;
                                }
                                pending_jump = true;
                                vf_idx = sys.vf_index_in_chart(cur_chart, y);
                                stepper.reset();
                                continue;
                            }
                        }
                    }
                    stop_reason = StopReason::HitInfinity;
                    break;
                }
                let next_chart = select_poincare_chart(xyz);
                let connected = !pending_jump;
                pending_jump = false;
                points.push(OrbitPoint {
                    point: SpherePoint::Poincare(xyz),
                    chart: cur_chart,
                    connected,
                    dir: dir_i8,
                });
                if next_chart != cur_chart {
                    if let Some(ny) = psphere_to_chart(xyz, next_chart) {
                        cur_chart = next_chart;
                        y = ny;
                        vf_idx = sys.vf_index_in_chart(cur_chart, y);
                        stepper.reset();
                    }
                }
            }
            Compactification::PoincareLyapunov { p, q } => {
                if in_cylinder {
                    let [r, theta] = y;
                    if !r.is_finite() || !theta.is_finite() {
                        stop_reason = StopReason::NonFinite;
                        break;
                    }
                    if r <= 1e-10 {
                        points.push(OrbitPoint {
                            point: SpherePoint::PlCylinder { r: 0.0, theta },
                            chart: ChartKind::R2,
                            connected: !pending_jump,
                            dir: dir_i8,
                        });
                        stop_reason = StopReason::HitInfinity;
                        break;
                    }
                    if r > 1.0 {
                        let (si, co) = theta.sin_cos();
                        let x = co / r.powi(p as i32);
                        let y_c = si / r.powi(q as i32);
                        in_cylinder = false;
                        y = [x, y_c];
                        cur_pt = SpherePoint::PlFinite(y);
                        vf_idx = sys.vf_index_in_chart(ChartKind::R2, y);
                        stepper.reset();
                    } else {
                        cur_pt = SpherePoint::PlCylinder { r, theta };
                    }
                    points.push(OrbitPoint {
                        point: cur_pt,
                        chart: ChartKind::R2,
                        connected: !pending_jump,
                        dir: dir_i8,
                    });
                    pending_jump = false;
                } else {
                    if y[0] * y[0] + y[1] * y[1] > 1.0 {
                        let sp = r2_to_sphere(y[0], y[1], sys.comp);
                        if let SpherePoint::PlCylinder { r, theta } = sp {
                            if r <= 1e-10 {
                                points.push(OrbitPoint {
                                    point: SpherePoint::PlCylinder { r: 0.0, theta },
                                    chart: ChartKind::R2,
                                    connected: !pending_jump,
                                    dir: dir_i8,
                                });
                                stop_reason = StopReason::HitInfinity;
                                break;
                            }
                            in_cylinder = true;
                            y = [r, theta];
                            vf_idx = sys.vf_index_in_cylinder(r, theta);
                            stepper.reset();
                            cur_pt = sp;
                        } else {
                            cur_pt = sp;
                        }
                    } else {
                        cur_pt = SpherePoint::PlFinite(y);
                    }
                    points.push(OrbitPoint {
                        point: cur_pt,
                        chart: ChartKind::R2,
                        connected: !pending_jump,
                        dir: dir_i8,
                    });
                    pending_jump = false;
                }
            }
        }
    }

    Ok(Orbit {
        seed,
        points,
        crossings,
        stop_reason,
    })
}
