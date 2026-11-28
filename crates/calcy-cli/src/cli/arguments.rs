use calcy_core::{AngleMode, NumberFormat, NumericMode, validate_precision};
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

/// Command-line interface specification for `calcy`.
#[derive(Debug, Clone, Parser)]
#[command(
    name = "calcy",
    version,
    about = "A fast, cross-platform terminal scientific calculator",
    long_about = "Calcy evaluates mathematical expressions and unit conversions via an interactive REPL, one-shot arguments, piped stdin, .calc scripts, or an optional TUI dashboard.",
    args_conflicts_with_subcommands = true
)]
pub struct CliArgs {
    /// Subcommands such as `calcy update`.
    #[command(subcommand)]
    pub command: Option<CliCommand>,

    /// Expression to evaluate or `.calc` script path to execute.
    #[arg(value_name = "EXPR_OR_SCRIPT", allow_hyphen_values = true)]
    pub input: Vec<String>,

    /// Execute a `.calc` script file explicitly.
    #[arg(short = 's', long = "script", value_name = "FILE")]
    pub script: Option<PathBuf>,

    /// Display precision in significant digits (or decimal places in fixed format), 1..=200.
    #[arg(short = 'p', long = "precision", value_name = "N", value_parser = parse_precision)]
    pub precision: Option<usize>,

    /// Output number format (`auto`, `fixed`, or `scientific`).
    #[arg(short = 'f', long = "format", value_name = "FORMAT")]
    pub format: Option<NumberFormat>,

    /// Trigonometric angle mode (`rad` or `deg`).
    #[arg(short = 'm', long = "mode", value_name = "MODE")]
    pub mode: Option<AngleMode>,

    /// Numeric evaluation mode (`standard`, `bigfloat`, `rational`, or `complex`).
    #[arg(short = 'n', long = "numeric", value_name = "NUMERIC")]
    pub numeric: Option<NumericMode>,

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

/// Top-level CLI subcommands.
#[derive(Debug, Clone, Subcommand)]
pub enum CliCommand {
    /// Check for and install prebuilt updates from GitHub Releases without rebuilding.
    Update(UpdateArgs),
}

/// Arguments for `calcy update`.
#[derive(Debug, Clone, Args)]
pub struct UpdateArgs {
    /// Check whether a newer version is available without installing it.
    #[arg(long = "check")]
    pub check: bool,

    /// Reinstall the release even if already on the latest version.
    #[arg(long = "force")]
    pub force: bool,

    /// Install a specific release tag (for example `v2.0.1`).
    #[arg(long = "tag", value_name = "TAG")]
    pub tag: Option<String>,
}

fn parse_precision(raw: &str) -> Result<usize, String> {
    let val: usize = raw
        .parse()
        .map_err(|_| format!("invalid precision '{raw}' (expected integer 1..=200)"))?;
    validate_precision(val)
}
