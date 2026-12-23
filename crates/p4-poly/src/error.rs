use thiserror::Error;

/// Byte span in an expression source string (`start..end`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    #[inline]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// Errors returned by polynomial, scalar, parser, and algebra operations.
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

    /// Expression syntax or semantic error carrying a source byte span.
    #[error("{message} at {span:?}")]
    ExprParse { message: String, span: Span },

    /// Division by zero or non-exact division encountered.
    #[error("division error: {0}")]
    Division(String),

    /// Invalid compactification weights or parameters.
    #[error("invalid weights ({p}, {q}): {reason}")]
    InvalidWeights { p: usize, q: usize, reason: String },

    /// An iterative algebraic algorithm hit its safety iteration/degree cap.
    #[error("algebraic limit exceeded: {0}")]
    LimitExceeded(String),
}
