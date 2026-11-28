use crate::engine::value::AngleMode;
use crate::terminal::formatting::{
    DEFAULT_PRECISION, FormatOptions, MAX_PRECISION, MIN_PRECISION, NumberFormat,
};
use crate::terminal::theme::ThemeKind;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Maximum history length permitted in configuration to guard memory usage.
pub const MAX_HISTORY_SIZE: usize = 100_000;
/// Default persistent history capacity.
pub const DEFAULT_HISTORY_SIZE: usize = 1000;

/// Persistent user configuration loaded from OS-standard config directories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub angle_mode: AngleMode,
    pub precision: usize,
    pub number_format: NumberFormat,
    pub theme: ThemeKind,
    pub history_size: usize,
    pub show_banner: bool,
    pub startup_expressions: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            angle_mode: AngleMode::Rad,
            precision: DEFAULT_PRECISION,
            number_format: NumberFormat::Auto,
            theme: ThemeKind::Minimal,
            history_size: DEFAULT_HISTORY_SIZE,
            show_banner: true,
            startup_expressions: Vec::new(),
        }
    }
}

impl Settings {
    /// Returns [`FormatOptions`] derived from these settings.
    #[must_use]
    pub const fn format_options(&self) -> FormatOptions {
        FormatOptions {
            precision: self.precision,
            format: self.number_format,
        }
    }

    /// Sanitizes out-of-bounds fields and returns optional warning diagnostics.
    pub fn sanitize(&mut self) -> Vec<String> {
        let mut warnings = Vec::new();
        if !(MIN_PRECISION..=MAX_PRECISION).contains(&self.precision) {
            let clamped = self.precision.clamp(MIN_PRECISION, MAX_PRECISION);
            warnings.push(format!(
                "config precision {} out of range ({MIN_PRECISION}..={MAX_PRECISION}); clamped to {clamped}",
                self.precision
            ));
            self.precision = clamped;
        }
        if self.history_size > MAX_HISTORY_SIZE {
            warnings.push(format!(
                "config history_size {} exceeds maximum {MAX_HISTORY_SIZE}; clamped to {MAX_HISTORY_SIZE}",
                self.history_size
            ));
            self.history_size = MAX_HISTORY_SIZE;
        }
        warnings
    }

    /// Loads settings from `path`, falling back gracefully to defaults if missing or malformed.
    #[must_use]
    pub fn load_from_path(path: &Path) -> (Self, Vec<String>) {
        match fs::read_to_string(path) {
            Ok(raw) => {
                let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
                match toml::from_str::<Self>(raw) {
                    Ok(mut settings) => {
                        let warnings = settings.sanitize();
                        (settings, warnings)
                    }
                    Err(err) => (
                        Self::default(),
                        vec![format!(
                            "malformed config file '{}': {err}; using defaults",
                            path.display()
                        )],
                    ),
                }
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => (Self::default(), Vec::new()),
            Err(err) => (
                Self::default(),
                vec![format!(
                    "could not read config file '{}': {err}; using defaults",
                    path.display()
                )],
            ),
        }
    }

    /// Saves settings as TOML to `path`, creating parent directories if necessary.
    pub fn save_to_path(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(path, encoded)
    }

    /// Resets `path` on disk back to default settings and returns the defaults.
    pub fn reset_at_path(path: &Path) -> io::Result<Self> {
        let defaults = Self::default();
        defaults.save_to_path(path)?;
        Ok(defaults)
    }
}

/// Returns the default OS-specific path for `config.toml`.
#[must_use]
pub fn default_config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("calcy").join("config.toml"))
}

/// Returns the default OS-specific path for persistent REPL input history.
#[must_use]
pub fn default_history_path() -> Option<PathBuf> {
    dirs::data_local_dir()
        .or_else(dirs::config_dir)
        .map(|dir| dir.join("calcy").join("history.txt"))
}
