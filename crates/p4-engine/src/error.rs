use p4_analysis::AnalysisError;
use p4_curves::CurvesError;
use p4_ode::OdeError;
use p4_poly::PolyError;
use thiserror::Error;

/// Errors returned by `p4-engine` project parsing, `.inp` import, and study execution.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum EngineError {
    #[error("invalid project: {0}")]
    InvalidProject(String),

    #[error("legacy .inp parse error: {0}")]
    InpParse(String),

    #[error("JSON error: {0}")]
    Json(String),

    #[error("operation cancelled by caller")]
    Cancelled,

    #[error("study has not been executed yet")]
    NotStudied,

    #[error(transparent)]
    Poly(#[from] PolyError),

    #[error(transparent)]
    Analysis(#[from] AnalysisError),

    #[error(transparent)]
    Curves(#[from] CurvesError),

    #[error(transparent)]
    Ode(#[from] OdeError),
}
