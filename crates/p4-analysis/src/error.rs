use p4_poly::PolyError;
use p4_roots::RootsError;
use thiserror::Error;

/// Errors returned by `p4-analysis` solvers and IPC parsers.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    /// Input text or file contents did not conform to the expected IPC schema.
    #[error("parse error: {0}")]
    Parse(String),

    /// Invalid parameter or configuration value.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// A numerical calculation produced NaN or infinity.
    #[error("non-finite value encountered: {0}")]
    NonFinite(String),

    /// Separatrix step-size bracket/bisection failed to converge within iteration bounds.
    #[error("step search failed to converge: {0}")]
    StepSearchFailed(String),

    /// Vector field vanished along the candidate separatrix sample points.
    #[error("degenerate (zero) vector field encountered at sample {sample}")]
    DegenerateVectorField { sample: usize },

    /// Blow-up recursion exceeded configured `max_level`.
    #[error("blow-up recursion exceeded max depth {0}")]
    BlowupDepthExceeded(usize),

    /// Underlying polynomial or scalar error.
    #[error(transparent)]
    Poly(#[from] PolyError),

    /// Underlying root-finding error.
    #[error(transparent)]
    Roots(#[from] RootsError),
}
