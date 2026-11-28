//! Calcy 2.0 mathematical expression engine and terminal application library.
//!
//! # Quick Engine Example
//!
//! ```
//! use calcy::{AngleMode, Environment, evaluate, evaluate_stateless};
//!
//! let val = evaluate_stateless("2 + 3 * 4", AngleMode::Rad).unwrap();
//! assert_eq!(val, 14.0);
//!
//! let mut env = Environment::new(AngleMode::Deg);
//! assert_eq!(evaluate("x = 30", &mut env).unwrap(), 30.0);
//! assert_eq!(evaluate("sin(x)", &mut env).unwrap(), 0.5);
//! assert_eq!(evaluate("ans * 4", &mut env).unwrap(), 2.0);
//! ```

pub mod cli;
pub mod config;
pub mod engine;
pub mod repl;
pub mod terminal;
pub mod units;
pub mod updater;

pub use cli::{CliArgs, CliCommand, UpdateArgs};
pub use config::Settings;
pub use engine::{
    AngleMode, Constant, EngineError, Environment, Evaluator, Expr, F64Backend, Lexer,
    NumericBackend, Parser, Span, Token, TokenKind, evaluate, evaluate_stateless, lex, parse,
};
pub use repl::{ExecutionOutcome, Session, SessionError};
pub use terminal::{FormatOptions, NumberFormat, ThemeKind, format_number};
pub use units::{ConversionResult, UnitCategory, UnitError, convert_value, try_convert};
