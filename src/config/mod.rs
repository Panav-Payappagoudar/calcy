//! Persistent configuration and cross-platform OS path handling.

pub mod settings;

pub use settings::{
    DEFAULT_HISTORY_SIZE, MAX_HISTORY_SIZE, Settings, default_config_path, default_history_path,
};
