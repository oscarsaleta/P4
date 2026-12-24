use p4_poly::PolyError;
use thiserror::Error;

/// Errors returned by implicit curve tracing operations.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CurvesError {
    /// Invalid bounding box or tracing configuration.
    #[error("invalid trace configuration: {0}")]
    InvalidConfig(String),

    /// Underlying polynomial algebra error.
    #[error(transparent)]
    Poly(#[from] PolyError),
}
