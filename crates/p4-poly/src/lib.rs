#![forbid(unsafe_code)]

//! Polynomial, scalar, and complex arithmetic primitives for P4.
//!
//! All types are pure Rust, enforce `#![forbid(unsafe_code)]`, and avoid
//! global mutable state. Precision for arbitrary-precision floats ([`MpFloat`])
//! is carried directly on each value.

mod complex;
mod error;
mod hom_poly;
mod poly1;
mod poly2;
mod scalar;

pub use complex::Complex;
pub use dashu_ratio::RBig;
pub use error::PolyError;
pub use hom_poly::HomPoly2;
pub use poly1::Poly1;
pub use poly2::Poly2;
pub use scalar::{MpFloat, RealScalar};
