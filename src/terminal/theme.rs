use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Visual theme options for the TUI dashboard and terminal diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind {
    #[default]
    Minimal,
    Ocean,
    Amber,
    Mono,
}

impl fmt::Display for ThemeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Minimal => write!(f, "minimal"),
            Self::Ocean => write!(f, "ocean"),
            Self::Amber => write!(f, "amber"),
            Self::Mono => write!(f, "mono"),
        }
    }
}

impl FromStr for ThemeKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "minimal" => Ok(Self::Minimal),
            "ocean" => Ok(Self::Ocean),
            "amber" => Ok(Self::Amber),
            "mono" => Ok(Self::Mono),
            other => Err(format!(
                "invalid theme '{other}' (expected 'minimal', 'ocean', 'amber', or 'mono')"
            )),
        }
    }
}

/// Color palette used by the optional Ratatui dashboard.
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub fg: Color,
    pub accent: Color,
    pub result: Color,
    pub error: Color,
    pub muted: Color,
    pub border: Color,
}

impl ThemeKind {
    /// Returns the color palette for this theme.
    #[must_use]
    pub const fn palette(self) -> ThemePalette {
        match self {
            Self::Minimal => ThemePalette {
                fg: Color::Reset,
                accent: Color::Cyan,
                result: Color::Green,
                error: Color::Red,
                muted: Color::DarkGray,
                border: Color::Gray,
            },
            Self::Ocean => ThemePalette {
                fg: Color::White,
                accent: Color::LightCyan,
                result: Color::LightBlue,
                error: Color::LightRed,
                muted: Color::Gray,
                border: Color::Cyan,
            },
            Self::Amber => ThemePalette {
                fg: Color::White,
                accent: Color::Yellow,
                result: Color::LightYellow,
                error: Color::LightRed,
                muted: Color::DarkGray,
                border: Color::Yellow,
            },
            Self::Mono => ThemePalette {
                fg: Color::Reset,
                accent: Color::Reset,
                result: Color::Reset,
                error: Color::Reset,
                muted: Color::DarkGray,
                border: Color::Gray,
            },
        }
    }

    /// Cycles to the next theme variant.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Minimal => Self::Ocean,
            Self::Ocean => Self::Amber,
            Self::Amber => Self::Mono,
            Self::Mono => Self::Minimal,
        }
    }
}

/// Returns `true` when ANSI terminal color output should be suppressed.
#[must_use]
pub fn colors_disabled() -> bool {
    std::env::var_os("NO_COLOR").is_some()
}
