//! Core mathematical expression engine: lexer, parser, AST, evaluator, functions, and constants.
//!
//! This module is completely decoupled from terminal rendering and CLI concerns so
//! it can be reused as a standalone Rust library.

pub mod ast;
pub mod constants;
pub mod errors;
pub mod evaluator;
pub mod functions;
pub mod lexer;
pub mod parser;
pub mod token;
pub mod value;

pub use ast::{BinaryOp, Expr, PostfixOp, UnaryOp};
pub use constants::Constant;
pub use errors::{EngineError, Span};
pub use evaluator::{Environment, Evaluator};
pub use lexer::Lexer;
pub use parser::Parser;
pub use token::{Token, TokenKind};
pub use value::{AngleMode, F64Backend, NumericBackend};

/// Tokenizes an expression string into [`Token`]s.
pub fn lex(input: &str) -> Result<Vec<Token>, EngineError> {
    Lexer::tokenize(input)
}

/// Lexes and parses an expression string into an AST [`Expr`].
pub fn parse(input: &str) -> Result<Expr, EngineError> {
    let tokens = lex(input)?;
    Parser::parse_tokens(tokens)
}

/// Evaluates an expression string within a mutable [`Environment`], updating `ans` on success.
pub fn evaluate(input: &str, env: &mut Environment<f64>) -> Result<f64, EngineError> {
    let expr = parse(input)?;
    Evaluator::<F64Backend>::new().eval_and_record(&expr, env)
}

/// Evaluates a standalone expression without persistent variables or `ans`.
pub fn evaluate_stateless(input: &str, angle_mode: AngleMode) -> Result<f64, EngineError> {
    let mut env = Environment::new(angle_mode);
    evaluate(input, &mut env)
}
