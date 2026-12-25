#![forbid(unsafe_code)]

//! Adaptive quadtree + Marching Squares + exact-gradient Newton implicit curve tracer.
//!
//! Replaces `src-mpl/p4gcf.mpl`, `src-mpl/separatingcurves.mpl`, and Maple's
//! `plots[implicitplot]` IPC.

pub mod charts;
pub mod error;
pub mod tracer;

pub use charts::{isocline_poly, trace_poly_bundle_f64, trace_poly_bundle_rbig, CurveTraces};
pub use error::CurvesError;
pub use tracer::{
    find_singular_points_f64, trace_cylinder_f64, trace_implicit_f64, trace_implicit_rbig,
    SingularPoint, SingularPointKind, TraceConfig,
};
