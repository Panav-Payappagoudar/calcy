//! Terminal formatting, themes, and optional Ratatui dashboard interface.

pub mod formatting;
pub mod interface;
pub mod theme;

pub use formatting::{
    DEFAULT_PRECISION, FormatOptions, MAX_PRECISION, MIN_PRECISION, NumberFormat, format_number,
    validate_precision,
};
pub use interface::run_tui;
pub use theme::{ThemeKind, ThemePalette, colors_disabled};
