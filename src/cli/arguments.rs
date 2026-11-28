use crate::engine::value::AngleMode;
use crate::terminal::formatting::{NumberFormat, validate_precision};
use clap::Parser;
use std::path::PathBuf;

/// Command-line interface specification for `calcy`.
#[derive(Debug, Clone, Parser)]
#[command(
    name = "calcy",
    version,
    about = "A fast, cross-platform terminal scientific calculator",
    long_about = "Calcy evaluates mathematical expressions and unit conversions via an interactive REPL, one-shot arguments, piped stdin, .calc scripts, or an optional TUI dashboard."
)]
pub struct CliArgs {
    /// Expression to evaluate or `.calc` script path to execute.
    #[arg(value_name = "EXPR_OR_SCRIPT", allow_hyphen_values = true)]
    pub input: Vec<String>,

    /// Execute a `.calc` script file explicitly.
    #[arg(short = 's', long = "script", value_name = "FILE")]
    pub script: Option<PathBuf>,

    /// Display precision in significant digits (or decimal places in fixed format), 1..=17.
    #[arg(short = 'p', long = "precision", value_name = "N", value_parser = parse_precision)]
    pub precision: Option<usize>,

    /// Output number format (`auto`, `fixed`, or `scientific`).
    #[arg(short = 'f', long = "format", value_name = "FORMAT")]
    pub format: Option<NumberFormat>,

    /// Trigonometric angle mode (`rad` or `deg`).
    #[arg(short = 'm', long = "mode", value_name = "MODE")]
    pub mode: Option<AngleMode>,

    /// Launch the optional full-screen terminal UI dashboard.
    #[arg(long = "tui")]
    pub tui: bool,

    /// Path to a custom TOML configuration file.
    #[arg(long = "config", value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Ignore user configuration files and use built-in defaults.
    #[arg(long = "no-config")]
    pub no_config: bool,

    /// Suppress the welcome banner in interactive REPL mode.
    #[arg(short = 'q', long = "quiet")]
    pub quiet: bool,

    /// Force interactive REPL mode.
    #[arg(short = 'i', long = "interactive")]
    pub interactive: bool,
}

fn parse_precision(raw: &str) -> Result<usize, String> {
    let val: usize = raw
        .parse()
        .map_err(|_| format!("invalid precision '{raw}' (expected integer 1..=17)"))?;
    validate_precision(val)
}
