//! Interactive REPL session, built-in commands, and variable formatting.

pub mod commands;
pub mod session;
pub mod variables;

pub use commands::{COMMAND_NAMES, Command, ConfigAction, ResetTarget, parse_command};
pub use session::{ExecutionOutcome, Session, SessionError};
pub use variables::format_variables_report;
