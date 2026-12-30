#![forbid(unsafe_code)]

//! Mathematical analysis modules for P4.
//!
//! Provides:
//! - [`lyapunov`]: $O(k^2)$ dynamic-programming Poincaré–Lyapunov constant solver
//!   generic over `f64`, exact [`p4_poly::RBig`], and pure-Rust arbitrary-precision
//!   [`p4_poly::MpFloat`], plus IPC parsing/formatting for `P4LYP_*.INP/.OUT`.
//! - [`separatrice`]: Bounded, `NaN`-safe numerical tangency and orientation validator
//!   for invariant/center manifold Taylor expansions, plus IPC parsing for `P4SEP_*.TMP`.
//! - [`types`] & [`classify`]: Finite singularity classification, affine normal forms,
//!   invariant/center manifold Taylor jets, and in-process separatrix validation.

pub mod blowup;
pub mod classify;
pub mod diagnostics;
pub mod error;
pub mod filippov;
pub mod infinity;
pub mod lyapunov;
pub mod separatrice;
pub mod study;
pub mod types;

pub use blowup::{
    blow_down_trajectory, blow_up_singularity, classify_sectors_and_index, newton_polygon,
    BlowupResult,
};
pub use diagnostics::{
    analyze_bendixson_dulac_f64, analyze_bendixson_dulac_rbig, BendixsonDulacResult, DivergenceSign,
};
pub use error::AnalysisError;
pub use filippov::{analyze_filippov_boundary_points, FilippovBoundaryPoint, FilippovPointKind};
pub use infinity::{analyze_infinite_mpf, analyze_infinite_rbig, InfiniteAnalysis};
pub use study::{
    study_vector_field_mpf, study_vector_field_rbig, GcfInfo, PoincareHopfCheck, StudyType,
    VfStudyResult,
};
pub use types::{
    BlowupStep, BlowupTrajectory, CenterReason, ChartKind, SectorKind, SeparatrixBranch,
    Singularity, SingularityDetails, Stability, StudyConfig, WeakFocusKind,
};
