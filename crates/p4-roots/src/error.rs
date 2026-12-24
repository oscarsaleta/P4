use p4_poly::PolyError;
use thiserror::Error;

/// Errors returned by univariate and bivariate real root solvers.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum RootsError {
    /// Polynomial system has a non-constant common factor (infinitely many solutions).
    #[error("system has infinitely many solutions: {0}")]
    InfinitelyManySolutions(String),

    /// Iterative root isolation/refinement reached its safety cap without converging.
    #[error("root solver failed to converge: {0}")]
    ConvergenceFailed(String),

    /// Invalid solver input or tolerance/precision parameter.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Underlying polynomial/scalar error.
    #[error(transparent)]
    Poly(#[from] PolyError),
}
