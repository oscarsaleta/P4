#![forbid(unsafe_code)]

//! Univariate and bivariate real root isolation and polishing for P4.
//!
//! Replaces `src-mpl/realroot.mpl` with pure-Rust Sturm sequence isolation,
//! Aberth–Ehrlich numeric polishing, and exact Sylvester resultant bivariate solving.

pub mod bivariate;
pub mod error;
pub mod numeric;
pub mod univariate;

pub use bivariate::{solve_bivariate_mpf, solve_bivariate_rbig, RealPoint};
pub use error::RootsError;
pub use numeric::{real_roots_aberth_f64, real_roots_aberth_mpf};
pub use univariate::{cauchy_bound_rbig, isolate_real_roots_rbig, sturm_chain, RealRoot};
