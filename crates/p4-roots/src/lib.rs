#![forbid(unsafe_code)]

//! Univariate and bivariate real root isolation and polishing for P4.
//!
//! Replaces `src-mpl/realroot.mpl` with pure-Rust Sturm sequence isolation,
//! Aberth–Ehrlich numeric polishing, exact Sylvester resultant / RUR elimination,
//! and certified Krawczyk interval Newton subdivision.

pub mod bivariate;
pub mod error;
pub mod interval;
pub mod numeric;
pub mod rur;
pub mod univariate;

pub use bivariate::{
    solve_bivariate_mpf, solve_bivariate_mpf_in_box, solve_bivariate_rbig, RealPoint,
};
pub use error::RootsError;
pub use interval::{
    eval_poly2_interval, next_down_f64, next_up_f64, solve_bivariate_krawczyk, CertifiedRoot,
    Interval, KrawczykConfig,
};
pub use numeric::{real_roots_aberth_f64, real_roots_aberth_mpf};
pub use rur::{compute_rur_rbig, solve_bivariate_rur_rbig, RurComponent};
pub use univariate::{cauchy_bound_rbig, isolate_real_roots_rbig, sturm_chain, RealRoot};
