//! Library entry point exposing [`DesktopController`] for GUI testing and desktop runtime.

pub mod controller;

pub use controller::{DesktopController, DesktopSnapshot, HistoryItemView, VariableItemView};
