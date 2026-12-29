#![forbid(unsafe_code)]

//! Type-safe compactification charts, Fehlberg RK7(8) integrator, orbits,
//! separatrices, Brent/Floquet limit cycles, and Filippov piecewise crossings.

pub mod charts;
pub mod dop853;
pub mod error;
pub mod integrator;
pub mod limit_cycles;
pub mod orbits;
pub mod piecewise;
pub mod portrait;
pub mod separatrices;

pub use charts::{
    annulus_to_plsphere, chart_to_psphere, chart_to_sphere, plsphere_to_annulus, plsphere_to_r2,
    project_to_view, psphere_to_chart, psphere_to_r2, psphere_to_ucircle, r2_to_plsphere,
    r2_to_psphere, r2_to_sphere, select_poincare_chart, sphere_to_r2, ucircle_to_psphere,
    view_to_sphere, Compactification, SpherePoint, ViewMode,
};
pub use dop853::{dop853_step, DenseOutput, Dop853Step, Dop853Stepper};
pub use error::OdeError;
pub use integrator::{brent_root, rk78_step, IntParams};
pub use limit_cycles::{
    find_limit_cycles, inspect_limit_cycles, CycleStability, LimitCycle, LimitCycleConfig,
    LimitCycleSearchResult, ReturnMapSample, SectionSpace,
};
pub use orbits::{integrate_orbit, CompiledSystem, Orbit, OrbitPoint, StopReason};
pub use piecewise::{
    classify_lie_derivatives, CrossingEvent, FilippovMode, FilippovSlideEval, PiecewiseSystem,
};
pub use portrait::{
    compute_auto_portrait, detect_saddle_connections, AutoPortraitConfig, AutoPortraitResult,
    ConnectionKind, SaddleConnection,
};
pub use separatrices::{
    continue_separatrix, find_exit_parameter, list_singularity_branches, plot_all_separatrices,
    plot_single_separatrix, plot_singularity_separatrices, SeparatrixBranchDesc, SeparatrixKind,
    SeparatrixSource, SeparatrixTrace,
};
