//! Terminal themes and optional Ratatui dashboard interface.

pub mod interface;
pub mod theme;

pub use interface::run_tui;
pub use theme::{ThemeKind, ThemePalette, colors_disabled};
