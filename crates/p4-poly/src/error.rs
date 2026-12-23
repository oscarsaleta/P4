use thiserror::Error;

/// Errors returned by polynomial and scalar parsing/construction operations.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PolyError {
    /// Failed to parse a decimal floating-point literal.
    #[error("invalid decimal float literal '{input}': {reason}")]
    InvalidDecimal { input: String, reason: String },

    /// Failed to parse a rational or numeric literal.
    #[error("invalid precision {0}: must be at least 1 decimal digit")]
    InvalidPrecision(usize),

    /// A monomial's total degree did not match the homogeneous polynomial degree.
    #[error(
        "monomial degree ({deg_z}, {deg_w}) does not match expected homogeneous degree {expected}"
    )]
    HomogeneousDegreeMismatch {
        deg_z: usize,
        deg_w: usize,
        expected: usize,
    },
}
