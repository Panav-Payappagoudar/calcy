//! Pure-Rust scientific calculator mathematical engine shared across CLI, Desktop, and Android.
//!
//! # Quick Example
//!
//! ```
//! use calcy_core::{AngleMode, Environment, EvalConfig, NumericMode, evaluate, evaluate_f64, format_value, FormatOptions};
//!
//! let mut env = Environment::new();
//! assert_eq!(evaluate_f64("2 + 3 * 4", &mut env, AngleMode::Rad).unwrap(), 14.0);
//!
//! let rat = evaluate(
//!     "0.1 + 0.2",
//!     &mut env,
//!     EvalConfig {
//!         angle_mode: AngleMode::Rad,
//!         numeric_mode: NumericMode::Rational,
//!         precision: 12,
//!     },
//! ).unwrap();
//! assert_eq!(format_value(&rat.value, FormatOptions::default()), "3/10");
//! ```

pub mod ast;
pub mod calculus;
pub mod complex;
pub mod constants;
pub mod errors;
pub mod evaluator;
pub mod format;
pub mod functions;
pub mod lexer;
pub mod matrix;
pub mod numeric;
pub mod parser;
pub mod stats;
pub mod units;

pub use ast::{BinaryOp, Expr, PostfixOp, UnaryOp};
pub use constants::{Constant, ConstantInfo};
pub use errors::{EngineError, Span};
pub use evaluator::{Environment, EvalConfig, evaluate, evaluate_f64};
pub use format::{
    FormatOptions, NumberFormat, format_bigfloat, format_complex, format_matrix_inline,
    format_matrix_multiline, format_number, format_rational, format_rational_approx, format_value,
    format_vector, validate_precision, validate_precision_for_mode,
};
pub use functions::{FUNCTION_CATALOG, FunctionCategory, FunctionMeta};
pub use lexer::{Lexer, Token, TokenKind};
pub use matrix::MatrixData;
pub use numeric::{
    AngleMode, BigFloatValue, DEFAULT_PRECISION, EvalResult, F64Backend, MAX_PRECISION,
    MAX_STANDARD_PRECISION, MIN_PRECISION, NumberBackend, NumericMode, Value,
};
pub use parser::Parser;
pub use units::{
    ConversionResult, UnitCategory, completion_unit_names, convert_value, format_units_help,
    looks_like_conversion, try_convert_expression, unit_categories_summary,
};

/// Tokenizes an expression string into lexical tokens.
pub fn lex(input: &str) -> Result<Vec<Token>, EngineError> {
    Lexer::tokenize(input)
}

/// Lexes and parses an expression string into an AST `Expr`.
pub fn parse(input: &str) -> Result<Expr, EngineError> {
    let tokens = lex(input)?;
    Parser::parse_tokens(tokens)
}
