#![forbid(unsafe_code)]

//! Polynomial, scalar, parser, GCD, chart substitution, and complex arithmetic primitives for P4.
//!
//! All types are pure Rust, enforce `#![forbid(unsafe_code)]`, and avoid
//! global mutable state. Precision for arbitrary-precision floats ([`MpFloat`])
//! is carried directly on each value.

pub mod charts;
mod complex;
mod error;
mod fast_eval;
pub mod gcd;
mod hom_poly;
pub mod parser;
mod poly1;
mod poly2;
mod poly3;
mod scalar;

pub use charts::{
    pl_charts, poincare_charts, poly_bundle, PlCharts, PoincareCharts, PolyBundle, Vf2,
};
pub use complex::Complex;
pub use dashu_ratio::RBig;
pub use error::{PolyError, Span};
pub use fast_eval::CompiledVf2;
pub use gcd::{
    exact_div_poly2_rbig, gcd_poly1_rbig, gcd_poly2_rbig, normalize_primitive_poly2_rbig,
    reduce_vf_gcd_rbig, resultant_poly2_y_rbig, square_free_poly1_rbig, square_free_poly2_rbig,
    ReducedVectorField,
};
pub use hom_poly::HomPoly2;
pub use parser::{
    parse_decimal_exact, parse_param_value, parse_poly2_exact, parse_poly2_expr, resolve_params,
    ParamValue, ParsedPoly,
};
pub use poly1::{format_poly1_f64, Poly1};
pub use poly2::{format_poly2_f64, format_poly2_rbig, Poly2};
pub use poly3::Poly3;
pub use scalar::{MpFloat, RealScalar};
