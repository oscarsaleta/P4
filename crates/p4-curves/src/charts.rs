//! Per-chart implicit curve tracing helpers for GCFs, arbitrary curves,
//! separating curves, and isoclines.

use std::f64::consts::TAU;

use dashu_ratio::RBig;
use p4_poly::gcd::square_free_poly2_rbig;
use p4_poly::{poly_bundle, Poly2, PolyBundle, RealScalar};

use crate::tracer::{trace_cylinder_f64, trace_implicit_f64, TraceConfig};
use crate::CurvesError;

/// Traced polylines across all compactification charts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CurveTraces {
    pub r2: Vec<Vec<[f64; 2]>>,
    pub u1: Vec<Vec<[f64; 2]>>,
    pub u2: Vec<Vec<[f64; 2]>>,
    pub v1: Vec<Vec<[f64; 2]>>,
    pub v2: Vec<Vec<[f64; 2]>>,
    pub cylinder: Vec<Vec<[f64; 2]>>,
}

/// Build the isocline polynomial for vector field `(P, Q)`:
/// - `slope = Some(k)`: `Q - k * P = 0` (`Some(0.0)` gives horizontal nullcline `Q = 0`).
/// - `slope = None`: vertical nullcline `P = 0` (infinite slope).
pub fn isocline_poly<T: RealScalar>(p: &Poly2<T>, q: &Poly2<T>, slope: Option<T>) -> Poly2<T> {
    match slope {
        Some(k) => q.sub_ref(&p.scale(&k)),
        None => p.clone(),
    }
}

/// Trace a [`PolyBundle<RBig>`] across `R2`, `U1`, `U2`, `V1`, `V2`, and (for PL) `Cylinder`.
///
/// Uses `[-1, 1] × [-1, 1]` on `R2` (or custom `r2_bounds`), `[-1, 1] × [0, 1]` on the
/// infinity charts `U1/U2/V1/V2`, and `[0, 1] × [0, 2π]` on the PL cylinder.
pub fn trace_poly_bundle_rbig(
    f: &Poly2<RBig>,
    p_weight: usize,
    q_weight: usize,
    r2_cfg: &TraceConfig,
) -> Result<CurveTraces, CurvesError> {
    if f.degree().unwrap_or(0) == 0 {
        return Ok(CurveTraces::default());
    }
    let inf_cfg = TraceConfig {
        x_min: -1.0,
        x_max: 1.0,
        y_min: 0.0,
        y_max: 1.0,
        ..r2_cfg.clone()
    };
    let cyl_cfg = TraceConfig {
        x_min: 0.0,
        x_max: 1.0,
        y_min: 0.0,
        y_max: TAU,
        ..r2_cfg.clone()
    };
    let mut out = CurveTraces::default();
    let factors = square_free_poly2_rbig(f)?;
    for (fac, _) in factors {
        let bundle: PolyBundle<RBig> = poly_bundle(&fac, p_weight, q_weight, &RBig::ZERO)?;
        if bundle.degree == 0 {
            continue;
        }
        out.r2
            .extend(trace_implicit_f64(&bundle.r2.to_f64(), r2_cfg)?);
        out.u1
            .extend(trace_implicit_f64(&bundle.u1.to_f64(), &inf_cfg)?);
        out.u2
            .extend(trace_implicit_f64(&bundle.u2.to_f64(), &inf_cfg)?);
        out.v1
            .extend(trace_implicit_f64(&bundle.v1.to_f64(), &inf_cfg)?);
        out.v2
            .extend(trace_implicit_f64(&bundle.v2.to_f64(), &inf_cfg)?);
        if let Some(ref c) = bundle.cylinder {
            out.cylinder
                .extend(trace_cylinder_f64(&c.to_f64(), &cyl_cfg)?);
        }
    }
    Ok(out)
}

/// Trace a [`Poly2<f64>`] across `R2`, `U1`, `U2`, `V1`, `V2`, and (for PL) `Cylinder`.
pub fn trace_poly_bundle_f64(
    f: &Poly2<f64>,
    p_weight: usize,
    q_weight: usize,
    r2_cfg: &TraceConfig,
) -> Result<CurveTraces, CurvesError> {
    let bundle: PolyBundle<f64> = poly_bundle(f, p_weight, q_weight, &0.0)?;
    if bundle.degree == 0 {
        return Ok(CurveTraces::default());
    }
    let inf_cfg = TraceConfig {
        x_min: -1.0,
        x_max: 1.0,
        y_min: 0.0,
        y_max: 1.0,
        ..r2_cfg.clone()
    };
    let cyl_cfg = TraceConfig {
        x_min: 0.0,
        x_max: 1.0,
        y_min: 0.0,
        y_max: TAU,
        ..r2_cfg.clone()
    };
    let cylinder = if let Some(ref c) = bundle.cylinder {
        trace_cylinder_f64(c, &cyl_cfg)?
    } else {
        Vec::new()
    };
    Ok(CurveTraces {
        r2: trace_implicit_f64(&bundle.r2, r2_cfg)?,
        u1: trace_implicit_f64(&bundle.u1, &inf_cfg)?,
        u2: trace_implicit_f64(&bundle.u2, &inf_cfg)?,
        v1: trace_implicit_f64(&bundle.v1, &inf_cfg)?,
        v2: trace_implicit_f64(&bundle.v2, &inf_cfg)?,
        cylinder,
    })
}
