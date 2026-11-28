//! Interactive REPL session, built-in commands, variables display, and history management.

pub mod commands;
pub mod history;
pub mod session;
pub mod variables;

pub use commands::{COMMAND_NAMES, Command, ConfigAction, ResetTarget, parse_command};
pub use history::{HistoryEntry, HistoryLog, clear_persistent_history};
pub use session::{ExecutionOutcome, Session, SessionError};
pub use variables::format_variables_report;
