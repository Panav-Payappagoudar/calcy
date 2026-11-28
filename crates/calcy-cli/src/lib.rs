//! Calcy terminal application crate consuming `calcy-core` and `calcy-common`.

pub mod cli;
pub mod repl;
pub mod terminal;
pub mod updater;

pub use calcy_common::{
    AppTheme, HistoryEntry, HistoryLog, Settings, clear_persistent_history, default_config_path,
    default_history_path,
};
pub use calcy_core::{
    AngleMode, Constant, EngineError, Environment, EvalConfig, EvalResult, Expr, F64Backend,
    FUNCTION_CATALOG, FormatOptions, Lexer, MatrixData, NumberBackend, NumberFormat, NumericMode,
    Parser, Span, Token, TokenKind, UnitCategory, Value, convert_value, evaluate, evaluate_f64,
    format_number, format_value, lex, parse, try_convert_expression,
};
pub use cli::{CliArgs, CliCommand, UpdateArgs};
pub use repl::{ExecutionOutcome, Session, SessionError};
pub use terminal::{ThemeKind, colors_disabled, run_tui};
