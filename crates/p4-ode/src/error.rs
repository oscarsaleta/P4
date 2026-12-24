use thiserror::Error;

/// Errors returned by ODE integration, chart conversion, and dynamical analysis.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum OdeError {
    /// Non-finite state or RHS value encountered during integration.
    #[error("non-finite value encountered during integration: {0}")]
    NonFinite(String),

    /// Invalid configuration or input parameters.
    #[error("invalid ODE parameter: {0}")]
    InvalidInput(String),

    /// Root finder or event detector failed to converge within iteration cap.
    #[error("convergence failed: {0}")]
    ConvergenceFailed(String),
}
