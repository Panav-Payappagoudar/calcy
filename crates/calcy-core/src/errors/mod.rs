use std::fmt;
use thiserror::Error;

/// Byte-offset span within an input expression string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    /// Creates a new byte span.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Merges two spans into the smallest covering span.
    #[must_use]
    pub const fn merge(self, other: Self) -> Self {
        let start = if self.start < other.start {
            self.start
        } else {
            other.start
        };
        let end = if self.end > other.end {
            self.end
        } else {
            other.end
        };
        Self { start, end }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

/// Errors produced by lexing, parsing, or evaluating an expression.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// The input exceeds the maximum allowed byte length.
    #[error("input too long ({len} bytes, maximum is {max} bytes)")]
    InputTooLong { len: usize, max: usize },

    /// The input contains no expression tokens.
    #[error("empty expression")]
    EmptyInput,

    /// Lexical analysis error at a source span.
    #[error("{message}")]
    Lex { message: String, span: Span },

    /// Syntax / parsing error at a source span.
    #[error("{message}")]
    Parse { message: String, span: Span },

    /// Nesting depth exceeded the recursion safety limit.
    #[error("expression nesting exceeds maximum depth of {max_depth}")]
    MaxDepthExceeded { max_depth: usize },

    /// Numeric literal failed to parse into the active numeric backend.
    #[error("invalid numeric literal: {0}")]
    InvalidNumberLiteral(String),

    /// Attempted division or modulo by zero.
    #[error("division by zero")]
    DivisionByZero,

    /// Mathematical domain constraint violated (e.g., `sqrt(-1)` in real mode).
    #[error("domain error: {0}")]
    DomainError(String),

    /// Numeric computation overflowed or exceeded resource bounds.
    #[error("overflow: {0}")]
    Overflow(String),

    /// Incompatible vector or matrix dimensions.
    #[error("dimension mismatch: {0}")]
    DimensionMismatch(String),

    /// Matrix algebra error (e.g. singular matrix inverse).
    #[error("matrix error: {0}")]
    MatrixError(String),

    /// Operation cannot be represented exactly in Rational mode.
    #[error("exact rational error: {0}")]
    NonExactRational(String),

    /// Reference to an undefined variable.
    #[error("undefined variable '{0}'")]
    UndefinedVariable(String),

    /// Call to an unknown function.
    #[error("unknown function '{0}'")]
    UnknownFunction(String),

    /// Function called with the wrong number of arguments.
    #[error("function '{name}' expects {expected} argument(s), got {actual}")]
    InvalidArity {
        name: String,
        expected: String,
        actual: usize,
    },

    /// Attempted to assign to a built-in constant or reserved identifier.
    #[error("cannot assign to reserved identifier '{0}'")]
    ReservedIdentifier(String),

    /// Evaluation or solver step budget exceeded.
    #[error("computation limit exceeded: {0}")]
    LimitExceeded(String),
}

impl EngineError {
    /// Returns the source span associated with this error, if available.
    #[must_use]
    pub const fn span(&self) -> Option<Span> {
        match self {
            Self::Lex { span, .. } | Self::Parse { span, .. } => Some(*span),
            _ => None,
        }
    }

    /// Formats the error with an optional visual caret pointing to the offending span.
    #[must_use]
    pub fn format_with_source(&self, source: &str) -> String {
        let Some(span) = self.span() else {
            return format!("error: {self}");
        };

        if source.contains('\n') || source.is_empty() {
            return format!("error: {self}");
        }

        let start = span.start.min(source.len());
        let end = span.end.min(source.len()).max(start);
        let prefix_chars = source.get(..start).map_or(0, |s| s.chars().count());
        let width = source
            .get(start..end)
            .map_or(1, |s| s.chars().count().max(1));

        let spaces = " ".repeat(prefix_chars);
        let carets = "^".repeat(width);
        format!("error: {self}\n  {source}\n  {spaces}{carets}")
    }

    /// Returns `true` if the error originated from lexical/syntactic validation rather than runtime math.
    #[must_use]
    pub const fn is_syntax_error(&self) -> bool {
        matches!(
            self,
            Self::InputTooLong { .. }
                | Self::EmptyInput
                | Self::Lex { .. }
                | Self::Parse { .. }
                | Self::MaxDepthExceeded { .. }
                | Self::InvalidNumberLiteral(_)
        )
    }
}
