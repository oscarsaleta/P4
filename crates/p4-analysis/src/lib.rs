#![forbid(unsafe_code)]

//! Mathematical analysis modules for P4.
//!
//! Currently provides:
//! - [`lyapunov`]: $O(k^2)$ dynamic-programming Poincaré–Lyapunov constant solver
//!   generic over `f64`, exact [`dashu_ratio::RBig`], and pure-Rust arbitrary-precision
//!   [`p4_poly::MpFloat`], plus IPC parsing/formatting for `P4LYP_*.INP/.OUT`.
//! - [`separatrice`]: Bounded, `NaN`-safe numerical tangency and orientation validator
//!   for invariant/center manifold Taylor expansions, plus IPC parsing for `P4SEP_*.TMP`.

pub mod error;
pub mod lyapunov;
pub mod separatrice;

pub use error::AnalysisError;
