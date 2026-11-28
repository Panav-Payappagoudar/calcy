//! Shared configuration, themes, bounded history, and cross-platform storage paths.

pub mod history;
pub mod settings;

pub use history::{HistoryEntry, HistoryLog, clear_persistent_history};
pub use settings::{
    AppTheme, DEFAULT_HISTORY_SIZE, MAX_HISTORY_SIZE, Settings, default_config_path,
    default_history_path,
};
