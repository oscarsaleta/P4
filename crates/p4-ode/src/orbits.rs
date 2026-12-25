//! Adaptive orbit integration on Poincaré and Poincaré–Lyapunov compactifications
//! with automatic chart switching, GCF sign handling, and piecewise Filippov events.
//!
//! Fixes the legacy adaptive-step overwrite bug (`math_orbits.cpp:343,398,422`).

use p4_analysis::ChartKind;
use p4_poly::{pl_charts, poincare_charts, poly_bundle, PlCharts, PoincareCharts, PolyBundle};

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
    NonFinite,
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
    pub gcf_bundles: Vec<PolyBundle<f64>>,
    pub sep_bundles: Vec<PolyBundle<f64>>,
}

impl CompiledSystem {
    pub fn compile(piecewise: PiecewiseSystem, comp: Compactification) -> Result<Self, OdeError> {
        let mut pc = Vec::new();
        let mut pl = Vec::new();
        let (pw_w, qw_w) = match comp {
            Compactification::Poincare { .. } => (1, 1),
            Compactification::PoincareLyapunov { p, q } => (p, q),
        };
        for vf in &piecewise.reduced_fields {
            match comp {
                Compactification::Poincare { .. } => {
                    pc.push(poincare_charts(&vf.p, &vf.q, &0.0));
                }
                Compactification::PoincareLyapunov { p, q } => {
                    let charts = pl_charts(&vf.p, &vf.q, p, q, &0.0)
                        .map_err(|e| OdeError::InvalidInput(e.to_string()))?;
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
        let idx = vf_idx.min(self.piecewise.reduced_fields.len() - 1);
        let mut f = match self.comp {
            Compactification::Poincare { .. } => {
                let c = &self.poincare_charts[idx];
                let vf = match chart {
                    ChartKind::R2 => &self.piecewise.reduced_fields[idx],
                    ChartKind::U1 => &c.u1,
                    ChartKind::V1 => &c.v1,
                    ChartKind::U2 => &c.u2,
                    ChartKind::V2 => &c.v2,
                };
                [vf.p.eval(&y[0], &y[1]), vf.q.eval(&y[0], &y[1])]
            }
            Compactification::PoincareLyapunov { .. } => {
                let vf = if chart == ChartKind::R2 {
                    &self.piecewise.reduced_fields[idx]
                } else {
                    let c = &self.pl_charts[idx];
                    match chart {
                        ChartKind::U1 => &c.u1,
                        ChartKind::V1 => &c.v1,
                        ChartKind::U2 => &c.u2,
                        ChartKind::V2 => &c.v2,
                        ChartKind::R2 => unreachable!(),
                    }
                };
                [vf.p.eval(&y[0], &y[1]), vf.q.eval(&y[0], &y[1])]
            }
        };
        if use_original {
            let g = self.eval_gcf_chart(chart, y, idx);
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
                return (*vf_idx).min(self.piecewise.vector_fields.len() - 1);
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
pub fn integrate_orbit(
    sys: &CompiledSystem,
    seed: SpherePoint,
    dir: i8,
    params: &IntParams,
) -> Result<Orbit, OdeError> {
    let dir_sign = if dir < 0 { -1.0 } else { 1.0 };
    let dir_i8 = if dir < 0 { -1 } else { 1 };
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

    points.push(OrbitPoint {
        point: cur_pt,
        chart: cur_chart,
        connected: false,
        dir: dir_i8,
    });

    for _ in 0..params.max_points {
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
                    FilippovMode::Sliding => {
                        stop_reason = StopReason::HitSliding;
                        break;
                    }
                    FilippovMode::Escaping => {
                        stop_reason = StopReason::HitEscaping;
                        break;
                    }
                    FilippovMode::Crossing | FilippovMode::Tangent => {
                        // Advance only a tiny epsilon past the crossing point into the new region
                        let dx = next_y[0] - ev.point[0];
                        let dy = next_y[1] - ev.point[1];
                        let dlen = dx.hypot(dy).max(1e-12);
                        let eps = 1e-7;
                        y = [
                            ev.point[0] + (dx / dlen) * eps,
                            ev.point[1] + (dy / dlen) * eps,
                        ];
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
                    let idx = vf_idx.min(sys.poincare_charts.len() - 1);
                    let c = &sys.poincare_charts[idx];
                    if c.sing_inf {
                        // Antipodal jump across line of singularities at infinity
                        let anti = [-xyz[0], -xyz[1], -xyz[2]];
                        let next_chart = select_poincare_chart(anti);
                        if let Some(ny) = psphere_to_chart(anti, next_chart) {
                            cur_chart = next_chart;
                            y = ny;
                            hh *= c.dir_vec_field as f64;
                            pending_jump = true;
                            vf_idx = sys.vf_index_in_chart(cur_chart, y);
                            stepper.reset();
                            continue;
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
