use crate::repl::commands::{Command, ConfigAction, ResetTarget, format_help_topic, parse_command};
use crate::repl::variables::format_variables_report;
use crate::terminal::theme::ThemeKind;
use calcy_common::{HistoryLog, Settings, clear_persistent_history};
use calcy_core::{
    AngleMode, ConversionResult, EngineError, Environment, EvalConfig, EvalResult, FormatOptions,
    MAX_STANDARD_PRECISION, NumberFormat, NumericMode, Value, evaluate, format_number,
    format_rational_approx, format_value, try_convert_expression, validate_precision_for_mode,
};
use std::path::PathBuf;
use thiserror::Error;

/// Unified outcome produced by executing one line in the REPL, script, piped stdin, or TUI.
#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionOutcome {
    Value {
        formatted: String,
        result: EvalResult,
        unit: Option<ConversionResult>,
        approx_hint: Option<String>,
    },
    Message(String),
    Clear,
    Exit,
}

/// Errors emitted when executing a REPL command or mathematical expression.
#[derive(Debug, Error)]
pub enum SessionError {
    #[error("{0}")]
    Engine(#[from] EngineError),

    #[error("{0}")]
    Command(String),
}

impl SessionError {
    /// Classifies error into deterministic CLI process exit code (`1` math/runtime, `2` syntax/command, `3` I/O).
    #[must_use]
    pub const fn exit_code(&self) -> i32 {
        match self {
            Self::Engine(
                EngineError::EmptyInput
                | EngineError::Lex { .. }
                | EngineError::Parse { .. }
                | EngineError::InputTooLong { .. }
                | EngineError::MaxDepthExceeded { .. },
            )
            | Self::Command(_) => 2,
            Self::Engine(_) => 1,
        }
    }
}

/// Stateful interactive/script session backed by `calcy-core` and `calcy-common`.
#[derive(Debug, Clone)]
pub struct Session {
    pub env: Environment,
    pub settings: Settings,
    pub terminal_theme: ThemeKind,
    pub history: HistoryLog,
    pub config_path: Option<PathBuf>,
    pub history_path: Option<PathBuf>,
    pub no_config: bool,
}

impl Session {
    /// Initializes a new calculator session and runs any configured startup expressions.
    #[must_use]
    pub fn new(
        mut settings: Settings,
        config_path: Option<PathBuf>,
        history_path: Option<PathBuf>,
        no_config: bool,
        run_startup: bool,
    ) -> (Self, Vec<String>) {
        let mut warnings = settings.sanitize();
        let history_cap = settings.history_size;
        let startup = if run_startup {
            settings.startup_expressions.clone()
        } else {
            Vec::new()
        };

        let mut session = Self {
            env: Environment::new(),
            settings,
            terminal_theme: ThemeKind::Minimal,
            history: HistoryLog::new(history_cap),
            config_path,
            history_path,
            no_config,
        };

        for expr in startup {
            if let Err(err) = session.execute_line(&expr) {
                warnings.push(format!("startup expression '{expr}' failed: {err}"));
            }
        }
        (session, warnings)
    }

    /// Returns current formatting options derived from `settings`.
    #[must_use]
    pub fn format_options(&self) -> FormatOptions {
        let prec = match self.settings.numeric_mode {
            NumericMode::BigFloat => self.settings.precision,
            NumericMode::Standard | NumericMode::Complex | NumericMode::Rational => {
                self.settings.precision.min(MAX_STANDARD_PRECISION)
            }
        };
        FormatOptions {
            precision: prec,
            format: self.settings.number_format,
        }
    }

    /// Executes one line (expression, unit conversion, or REPL command), supporting trailing `\` continuation and `#` comments.
    pub fn execute_line(&mut self, raw_input: &str) -> Result<ExecutionOutcome, SessionError> {
        let normalized = preprocess_logical_line(raw_input);
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Ok(ExecutionOutcome::Message(String::new()));
        }

        match parse_command(trimmed) {
            Ok(Some(cmd)) => return self.execute_command(cmd, trimmed),
            Ok(None) => {}
            Err(msg) => {
                self.history.push(trimmed, &msg, true);
                return Err(SessionError::Command(msg));
            }
        }

        if let Some(conv) = try_convert_expression(trimmed, &mut self.env, self.settings.angle_mode)
            .map_err(|e| {
                self.history.push(trimmed, e.to_string(), true);
                SessionError::Engine(e)
            })?
        {
            let formatted = format_number(conv.output_value, self.format_options());
            let result =
                EvalResult::new(Value::Real(conv.output_value), NumericMode::Standard, false);
            self.env.set_ans(Value::Real(conv.output_value));
            let display = format!("{formatted} {}", conv.to_unit);
            self.history.push(trimmed, &display, false);
            return Ok(ExecutionOutcome::Value {
                formatted,
                result,
                unit: Some(conv),
                approx_hint: None,
            });
        }

        let cfg = EvalConfig {
            angle_mode: self.settings.angle_mode,
            numeric_mode: self.settings.numeric_mode,
            precision: self.settings.precision,
        };
        match evaluate(trimmed, &mut self.env, cfg) {
            Ok(result) => {
                let opts = self.format_options();
                let formatted = format_value(&result.value, opts);
                let approx_hint = match &result.value {
                    Value::Rational(r) => format_rational_approx(r, opts),
                    _ => None,
                };
                self.history.push(trimmed, &formatted, false);
                Ok(ExecutionOutcome::Value {
                    formatted,
                    result,
                    unit: None,
                    approx_hint,
                })
            }
            Err(err) => {
                self.history.push(trimmed, err.to_string(), true);
                Err(SessionError::Engine(err))
            }
        }
    }

    fn execute_command(
        &mut self,
        cmd: Command,
        raw_trimmed: &str,
    ) -> Result<ExecutionOutcome, SessionError> {
        let out = match cmd {
            Command::Quit => return Ok(ExecutionOutcome::Exit),
            Command::Clear => return Ok(ExecutionOutcome::Clear),
            Command::Help(topic) => format_help_topic(topic.as_deref()),
            Command::Mode(None) => format!(
                "Angle mode: {}",
                self.settings.angle_mode.to_string().to_ascii_uppercase()
            ),
            Command::Mode(Some(mode)) => {
                self.settings.angle_mode = mode;
                format!(
                    "Angle mode set to {}",
                    mode.to_string().to_ascii_uppercase()
                )
            }
            Command::Numeric(None) => format!("Numeric mode: {}", self.settings.numeric_mode),
            Command::Numeric(Some(mode)) => {
                self.settings.numeric_mode = mode;
                format!("Numeric mode set to {mode}")
            }
            Command::Precision(None) => format!("Precision: {} digits", self.settings.precision),
            Command::Precision(Some(p)) => {
                if let Err(msg) = validate_precision_for_mode(p, self.settings.numeric_mode) {
                    if self.settings.numeric_mode == NumericMode::Standard
                        && p > MAX_STANDARD_PRECISION
                    {
                        // Automatically promote to BigFloat when the user asks for > 17 digits.
                        self.settings.numeric_mode = NumericMode::BigFloat;
                        self.settings.precision = p;
                        format!("Precision set to {p} digits (switched numeric mode to bigfloat)")
                    } else {
                        return Err(SessionError::Command(msg));
                    }
                } else {
                    self.settings.precision = p;
                    format!("Precision set to {p} digits")
                }
            }
            Command::Format(None) => format!("Number format: {}", self.settings.number_format),
            Command::Format(Some(fmt)) => {
                self.settings.number_format = fmt;
                format!("Number format set to {fmt}")
            }
            Command::Theme(None) => format!("Theme: {}", self.terminal_theme),
            Command::Theme(Some(t)) => {
                self.terminal_theme = t;
                format!("Theme set to {t}")
            }
            Command::Vars => format_variables_report(&self.env, self.format_options()),
            Command::Unset(name) => {
                if self.env.remove(&name) {
                    format!("Removed variable '{name}'.")
                } else {
                    return Err(SessionError::Command(format!(
                        "variable '{name}' is not defined"
                    )));
                }
            }
            Command::Base(arg) => format_base_conversions(&arg)?,
            Command::History => self.history.format_report(),
            Command::Config(action) => self.handle_config(action)?,
            Command::Reset(target) => self.handle_reset(target)?,
        };
        self.history.push(raw_trimmed, &out, false);
        Ok(ExecutionOutcome::Message(out))
    }

    fn handle_config(&self, action: ConfigAction) -> Result<String, SessionError> {
        match action {
            ConfigAction::Show => Ok(format!(
                "angle_mode = {}\nnumeric_mode = {}\nprecision = {}\nnumber_format = {}\nshow_banner = {}\nhistory_size = {}",
                self.settings.angle_mode,
                self.settings.numeric_mode,
                self.settings.precision,
                self.settings.number_format,
                self.settings.show_banner,
                self.settings.history_size,
            )),
            ConfigAction::Path => Ok(match &self.config_path {
                Some(p) => p.display().to_string(),
                None => "(disabled with --no-config)".to_string(),
            }),
            ConfigAction::Save => {
                if self.no_config {
                    return Err(SessionError::Command(
                        "cannot save configuration when --no-config is active".to_string(),
                    ));
                }
                let path = self.config_path.as_ref().ok_or_else(|| {
                    SessionError::Command("no configuration path available".to_string())
                })?;
                self.settings
                    .save_to_path(path)
                    .map_err(|e| SessionError::Command(format!("failed to save config: {e}")))?;
                Ok(format!("Configuration saved to {}", path.display()))
            }
        }
    }

    fn handle_reset(&mut self, target: ResetTarget) -> Result<String, SessionError> {
        match target {
            ResetTarget::Vars => {
                self.env.clear();
                Ok("Variables and ans cleared.".to_string())
            }
            ResetTarget::History => {
                self.history.clear();
                if let Some(ref p) = self.history_path {
                    clear_persistent_history(p).map_err(|e| {
                        SessionError::Command(format!("failed to clear history file: {e}"))
                    })?;
                }
                Ok("Session and persistent history cleared.".to_string())
            }
            ResetTarget::Config => {
                self.settings = Settings::default();
                if !self.no_config
                    && let Some(ref p) = self.config_path
                {
                    self.settings.save_to_path(p).map_err(|e| {
                        SessionError::Command(format!("failed to reset config: {e}"))
                    })?;
                }
                Ok("Settings reset to defaults.".to_string())
            }
            ResetTarget::All => {
                self.env.clear();
                self.history.clear();
                self.settings = Settings::default();
                if let Some(ref p) = self.history_path {
                    let _ = clear_persistent_history(p);
                }
                if !self.no_config
                    && let Some(ref p) = self.config_path
                {
                    let _ = self.settings.save_to_path(p);
                }
                Ok("Reset variables, history, and configuration.".to_string())
            }
        }
    }

    /// Evaluates one script or piped stdin line cleanly and reports formatting options.
    pub fn format_angle_status(&self) -> String {
        match self.settings.angle_mode {
            AngleMode::Rad => "RAD".to_string(),
            AngleMode::Deg => "DEG".to_string(),
        }
    }

    /// Formats the active number format display label.
    #[must_use]
    pub fn format_number_status(&self) -> &'static str {
        match self.settings.number_format {
            NumberFormat::Auto => "AUTO",
            NumberFormat::Fixed => "FIXED",
            NumberFormat::Scientific => "SCI",
        }
    }
}

/// Strips trailing `#` comments per physical line and joins trailing `\` continuations.
fn preprocess_logical_line(raw: &str) -> String {
    let mut joined = String::new();
    for part in raw.lines() {
        let stripped_comment = part.split('#').next().unwrap_or("");
        let trimmed_end = stripped_comment.trim_end();
        if let Some(before_slash) = trimmed_end.strip_suffix('\\') {
            joined.push_str(before_slash);
            joined.push(' ');
        } else {
            joined.push_str(trimmed_end);
            joined.push(' ');
        }
    }
    joined
}

fn format_base_conversions(raw: &str) -> Result<String, SessionError> {
    let s = raw.trim();
    let parsed: i128 = if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i128::from_str_radix(&hex.replace('_', ""), 16)
    } else if let Some(bin) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        i128::from_str_radix(&bin.replace('_', ""), 2)
    } else if let Some(oct) = s.strip_prefix("0o").or_else(|| s.strip_prefix("0O")) {
        i128::from_str_radix(&oct.replace('_', ""), 8)
    } else {
        s.replace('_', "").parse::<i128>()
    }
    .map_err(|_| SessionError::Command(format!("invalid integer '{raw}' for base conversion")))?;

    if parsed < 0 {
        let mag = parsed.unsigned_abs();
        Ok(format!(
            "  dec: {parsed}\n  hex: -0x{mag:x}\n  oct: -0o{mag:o}\n  bin: -0b{mag:b}"
        ))
    } else {
        Ok(format!(
            "  dec: {parsed}\n  hex: 0x{parsed:x}\n  oct: 0o{parsed:o}\n  bin: 0b{parsed:b}"
        ))
    }
}
