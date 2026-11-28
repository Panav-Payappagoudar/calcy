use crate::config::{Settings, default_config_path};
use crate::engine::constants;
use crate::engine::errors::EngineError;
use crate::engine::evaluator::{Environment, Evaluator};
use crate::engine::functions;
use crate::engine::lexer::Lexer;
use crate::engine::parser::Parser;
use crate::engine::value::{AngleMode, F64Backend};
use crate::repl::commands::{
    COMMAND_NAMES, Command, ConfigAction, ResetTarget, parse_command, render_constants,
    render_functions, render_help, render_units,
};
use crate::repl::history::{HistoryLog, clear_persistent_history};
use crate::repl::variables::format_variables_report;
use crate::terminal::formatting::{NumberFormat, format_number};
use crate::terminal::interface::run_tui;
use crate::terminal::theme::colors_disabled;
use crate::units;
use crossterm::cursor::MoveTo;
use crossterm::execute;
use crossterm::terminal::{Clear, ClearType};
use rustyline::completion::{Completer, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::{CmdKind, Highlighter, MatchingBracketHighlighter};
use rustyline::hint::{Hinter, HistoryHinter};
use rustyline::history::DefaultHistory;
use rustyline::validate::{ValidationContext, ValidationResult, Validator};
use rustyline::{ColorMode, CompletionType, Config, Context, Editor, Helper};
use std::borrow::Cow::{self, Borrowed, Owned};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

/// Outcome of executing a single input line in a [`Session`].
#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionOutcome {
    /// Numeric result from an expression or unit conversion.
    Value {
        formatted: String,
        raw: f64,
        unit: Option<&'static str>,
    },
    /// Human-readable message from a command.
    Message(String),
    /// Request to clear the terminal screen.
    ClearScreen,
    /// Request to launch the optional TUI dashboard.
    LaunchTui,
    /// Request to exit the interactive session.
    Exit,
    /// Valid directive or empty/comment line that produces no output.
    Silent,
}

/// Structured evaluation error indicating whether syntax validation or runtime evaluation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionError {
    pub message: String,
    pub is_syntax: bool,
}

impl SessionError {
    fn runtime(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            is_syntax: false,
        }
    }

    fn syntax(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            is_syntax: true,
        }
    }
}

/// Persistent calculator session tying together math evaluation, formatting, history, and settings.
pub struct Session {
    pub env: Environment<f64>,
    pub settings: Settings,
    pub history: HistoryLog,
    pub config_path: Option<PathBuf>,
    pub history_path: Option<PathBuf>,
    pub interactive: bool,
    pub quiet: bool,
    shared_vars: Arc<RwLock<Vec<String>>>,
}

impl Session {
    /// Creates a new calculator session and evaluates any configured startup expressions.
    #[must_use]
    pub fn new(
        settings: Settings,
        config_path: Option<PathBuf>,
        history_path: Option<PathBuf>,
        interactive: bool,
        quiet: bool,
    ) -> (Self, Vec<String>) {
        let env = Environment::new(settings.angle_mode);
        let history = HistoryLog::new(settings.history_size);
        let mut session = Self {
            env,
            settings,
            history,
            config_path,
            history_path,
            interactive,
            quiet,
            shared_vars: Arc::new(RwLock::new(Vec::new())),
        };

        let mut warnings = Vec::new();
        let startup = session.settings.startup_expressions.clone();
        for expr in startup {
            if let Err(err) = session.eval_math_only(&expr) {
                warnings.push(format!("startup expression '{expr}' failed: {err}"));
            }
        }
        session.sync_completion_vars();
        (session, warnings)
    }

    /// Updates the session angle mode consistently across environment and settings.
    pub fn set_angle_mode(&mut self, mode: AngleMode) {
        self.env.angle_mode = mode;
        self.settings.angle_mode = mode;
    }

    /// Updates display precision consistently.
    pub fn set_precision(&mut self, precision: usize) {
        self.settings.precision = precision;
    }

    /// Updates number display format consistently.
    pub fn set_number_format(&mut self, format: NumberFormat) {
        self.settings.number_format = format;
    }

    fn sync_completion_vars(&self) {
        if let Ok(mut guard) = self.shared_vars.write() {
            guard.clear();
            if self.env.ans().is_some() {
                guard.push("ans".to_string());
            }
            for (name, _) in self.env.variables() {
                guard.push(name.to_string());
            }
        }
    }

    fn eval_math_only(&mut self, expr_str: &str) -> Result<f64, EngineError> {
        let tokens = Lexer::tokenize(expr_str)?;
        let ast = Parser::parse_tokens(tokens)?;
        Evaluator::<F64Backend>::new().eval_and_record(&ast, &mut self.env)
    }

    /// Executes a single line (potentially containing trailing-`\` continuations joined with spaces).
    pub fn execute_line(&mut self, raw_input: &str) -> Result<ExecutionOutcome, String> {
        self.execute_line_detailed(raw_input)
            .map_err(|err| err.message)
    }

    /// Executes a single line and returns structured error metadata (syntax vs runtime).
    pub fn execute_line_detailed(
        &mut self,
        raw_input: &str,
    ) -> Result<ExecutionOutcome, SessionError> {
        let normalized = collapse_line_continuations(raw_input);
        let stripped = normalized.trim();

        if stripped.is_empty() {
            return Ok(ExecutionOutcome::Silent);
        }

        if let Some(cmd_res) = parse_command(stripped) {
            return self.execute_command(cmd_res.map_err(SessionError::syntax)?);
        }

        if let Some(conv_res) = units::try_convert(stripped, &mut self.env) {
            return match conv_res {
                Ok(conv) => {
                    let formatted = format_number(conv.value, self.settings.format_options());
                    self.history
                        .push(stripped, format!("{formatted} {}", conv.to_unit), false);
                    self.sync_completion_vars();
                    Ok(ExecutionOutcome::Value {
                        formatted,
                        raw: conv.value,
                        unit: Some(conv.to_unit),
                    })
                }
                Err(err) => {
                    let is_syntax = matches!(err, units::UnitError::InvalidSyntax(_))
                        || matches!(&err, units::UnitError::Engine(e) if e.is_syntax_error());
                    let msg = format!("error: {err}");
                    self.history.push(stripped, msg.clone(), true);
                    Err(SessionError {
                        message: msg,
                        is_syntax,
                    })
                }
            };
        }

        match self.eval_math_only(stripped) {
            Ok(val) => {
                let formatted = format_number(val, self.settings.format_options());
                self.history.push(stripped, formatted.clone(), false);
                self.sync_completion_vars();
                Ok(ExecutionOutcome::Value {
                    formatted,
                    raw: val,
                    unit: None,
                })
            }
            Err(err) => {
                let is_syntax = err.is_syntax_error();
                let msg = if self.interactive {
                    err.format_with_source(stripped)
                } else {
                    format!("error: {err}")
                };
                let short_msg = format!("error: {err}");
                self.history.push(stripped, short_msg, true);
                Err(SessionError {
                    message: msg,
                    is_syntax,
                })
            }
        }
    }

    fn execute_command(&mut self, cmd: Command) -> Result<ExecutionOutcome, SessionError> {
        match cmd {
            Command::Help(topic) => Ok(ExecutionOutcome::Message(render_help(topic.as_deref()))),
            Command::History { clear } => {
                if clear {
                    self.history.clear();
                    if let Some(ref path) = self.history_path
                        && let Err(err) = clear_persistent_history(path)
                    {
                        return Err(SessionError::runtime(format!(
                            "error: failed to clear persistent history: {err}"
                        )));
                    }
                    Ok(ExecutionOutcome::Message("History cleared.".to_string()))
                } else {
                    Ok(ExecutionOutcome::Message(self.history.format_report()))
                }
            }
            Command::Clear => Ok(ExecutionOutcome::ClearScreen),
            Command::Reset(target) => self.handle_reset(target),
            Command::Vars => Ok(ExecutionOutcome::Message(format_variables_report(
                &self.env,
                self.settings.format_options(),
            ))),
            Command::Unset(name) => {
                if self.env.remove_variable(&name).is_some() {
                    self.sync_completion_vars();
                    Ok(ExecutionOutcome::Message(format!(
                        "Removed variable '{name}'."
                    )))
                } else {
                    Err(SessionError::runtime(format!(
                        "error: variable '{name}' is not defined"
                    )))
                }
            }
            Command::Constants => Ok(ExecutionOutcome::Message(render_constants(
                self.settings.format_options(),
            ))),
            Command::Functions(filter) => Ok(ExecutionOutcome::Message(render_functions(
                filter.as_deref(),
            ))),
            Command::Mode(Some(mode)) => {
                self.set_angle_mode(mode);
                if self.interactive {
                    Ok(ExecutionOutcome::Message(format!(
                        "Angle mode changed to {mode}"
                    )))
                } else {
                    Ok(ExecutionOutcome::Silent)
                }
            }
            Command::Mode(None) => Ok(ExecutionOutcome::Message(format!(
                "Current angle mode: {}",
                self.env.angle_mode
            ))),
            Command::Precision(Some(p)) => {
                self.set_precision(p);
                if self.interactive {
                    Ok(ExecutionOutcome::Message(format!("Precision set to {p}")))
                } else {
                    Ok(ExecutionOutcome::Silent)
                }
            }
            Command::Precision(None) => Ok(ExecutionOutcome::Message(format!(
                "Current precision: {}",
                self.settings.precision
            ))),
            Command::Format(Some(fmt)) => {
                self.set_number_format(fmt);
                if self.interactive {
                    Ok(ExecutionOutcome::Message(format!(
                        "Number format set to {fmt}"
                    )))
                } else {
                    Ok(ExecutionOutcome::Silent)
                }
            }
            Command::Format(None) => Ok(ExecutionOutcome::Message(format!(
                "Current number format: {}",
                self.settings.number_format
            ))),
            Command::Units(filter) => {
                Ok(ExecutionOutcome::Message(render_units(filter.as_deref())))
            }
            Command::Base(expr_str) => self.handle_base(&expr_str),
            Command::Config(action) => self.handle_config(action),
            Command::Theme(Some(theme)) => {
                self.settings.theme = theme;
                if self.interactive {
                    Ok(ExecutionOutcome::Message(format!("Theme set to {theme}")))
                } else {
                    Ok(ExecutionOutcome::Silent)
                }
            }
            Command::Theme(None) => Ok(ExecutionOutcome::Message(format!(
                "Current theme: {}",
                self.settings.theme
            ))),
            Command::Tui => Ok(ExecutionOutcome::LaunchTui),
            Command::Version => Ok(ExecutionOutcome::Message(format!(
                "calcy {}",
                env!("CARGO_PKG_VERSION")
            ))),
            Command::Quit => Ok(ExecutionOutcome::Exit),
        }
    }

    fn handle_reset(&mut self, target: ResetTarget) -> Result<ExecutionOutcome, SessionError> {
        match target {
            ResetTarget::Vars => {
                self.env.reset();
                self.sync_completion_vars();
                Ok(ExecutionOutcome::Message(
                    "Session variables cleared.".to_string(),
                ))
            }
            ResetTarget::Config => {
                let target_path = self.config_path.clone().or_else(default_config_path);
                if let Some(path) = target_path {
                    match Settings::reset_at_path(&path) {
                        Ok(defaults) => {
                            self.settings = defaults;
                            self.env.angle_mode = self.settings.angle_mode;
                            self.history.set_max_entries(self.settings.history_size);
                            Ok(ExecutionOutcome::Message(format!(
                                "Configuration reset to defaults at '{}'.",
                                path.display()
                            )))
                        }
                        Err(err) => Err(SessionError::runtime(format!(
                            "error: failed to reset configuration: {err}"
                        ))),
                    }
                } else {
                    self.settings = Settings::default();
                    self.env.angle_mode = self.settings.angle_mode;
                    Ok(ExecutionOutcome::Message(
                        "Configuration reset to in-memory defaults.".to_string(),
                    ))
                }
            }
            ResetTarget::All => {
                self.env.reset();
                self.history.clear();
                self.sync_completion_vars();
                if let Some(ref hpath) = self.history_path {
                    let _ = clear_persistent_history(hpath);
                }
                let target_path = self.config_path.clone().or_else(default_config_path);
                if let Some(path) = target_path {
                    let defaults = Settings::reset_at_path(&path).map_err(|err| {
                        SessionError::runtime(format!(
                            "error: failed to reset configuration: {err}"
                        ))
                    })?;
                    self.settings = defaults;
                    self.env.angle_mode = self.settings.angle_mode;
                    self.history.set_max_entries(self.settings.history_size);
                } else {
                    self.settings = Settings::default();
                    self.env.angle_mode = self.settings.angle_mode;
                }
                Ok(ExecutionOutcome::Message(
                    "Variables, history, and configuration reset to defaults.".to_string(),
                ))
            }
        }
    }

    /// Runs the interactive `rustyline` REPL loop until `quit`, `exit`, or `Ctrl+D`.
    pub fn run_repl(&mut self) -> Result<(), String> {
        let color_mode = if colors_disabled() {
            ColorMode::Disabled
        } else {
            ColorMode::Enabled
        };

        let cfg = Config::builder()
            .max_history_size(self.settings.history_size.max(1))
            .map_err(|e| format!("failed to configure REPL history: {e}"))?
            .completion_type(CompletionType::List)
            .color_mode(color_mode)
            .auto_add_history(false)
            .build();

        let helper = CalcyHelper::new(Arc::clone(&self.shared_vars), !colors_disabled());
        let mut rl: Editor<CalcyHelper, DefaultHistory> =
            Editor::with_config(cfg).map_err(|e| format!("failed to initialize REPL: {e}"))?;
        rl.set_helper(Some(helper));

        if let Some(ref hist_path) = self.history_path
            && hist_path.exists()
        {
            let _ = rl.load_history(hist_path);
        }

        if self.settings.show_banner && !self.quiet {
            println!(
                "calcy v{} ({}, precision {}) — type 'help' or 'exit'",
                env!("CARGO_PKG_VERSION"),
                self.env.angle_mode,
                self.settings.precision
            );
        }

        loop {
            match rl.readline("calcy> ") {
                Ok(line) => {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        let _ = rl.add_history_entry(trimmed);
                    }

                    // Special case: `history clear` also clears rustyline's in-memory buffer.
                    if let Some(Ok(Command::History { clear: true })) = parse_command(trimmed) {
                        let _ = rl.clear_history();
                    }

                    match self.execute_line_detailed(&line) {
                        Ok(ExecutionOutcome::Exit) => break,
                        Ok(ExecutionOutcome::Silent) => {}
                        Ok(ExecutionOutcome::ClearScreen) => {
                            let _ = execute!(io::stdout(), Clear(ClearType::All), MoveTo(0, 0));
                            let _ = io::stdout().flush();
                        }
                        Ok(ExecutionOutcome::LaunchTui) => {
                            if let Err(err) = run_tui(self) {
                                eprintln!("error: failed to launch TUI: {err}");
                            }
                        }
                        Ok(ExecutionOutcome::Message(msg)) => println!("{msg}"),
                        Ok(ExecutionOutcome::Value {
                            formatted,
                            unit: Some(unit),
                            ..
                        }) => println!("{formatted} {unit}"),
                        Ok(ExecutionOutcome::Value { formatted, .. }) => println!("{formatted}"),
                        Err(err) => eprintln!("{}", err.message),
                    }
                }
                Err(ReadlineError::Interrupted) => {
                    // Ctrl+C clears current line and keeps session alive.
                    continue;
                }
                Err(ReadlineError::Eof) => break,
                Err(err) => return Err(format!("terminal read error: {err}")),
            }
        }

        if let Some(ref hist_path) = self.history_path {
            if let Some(parent) = hist_path.parent()
                && !parent.as_os_str().is_empty()
            {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = rl.save_history(hist_path);
        }

        Ok(())
    }

    fn handle_base(&mut self, expr_str: &str) -> Result<ExecutionOutcome, SessionError> {
        let tokens = Lexer::tokenize(expr_str).map_err(|e| SessionError {
            message: format!("error: {e}"),
            is_syntax: e.is_syntax_error(),
        })?;
        let ast = Parser::parse_tokens(tokens).map_err(|e| SessionError {
            message: format!("error: {e}"),
            is_syntax: e.is_syntax_error(),
        })?;
        let val = Evaluator::<F64Backend>::new()
            .eval(&ast, &mut self.env)
            .map_err(|e| SessionError {
                message: format!("error: {e}"),
                is_syntax: e.is_syntax_error(),
            })?;

        const MAX_EXACT_INT: f64 = 9_007_199_254_740_992.0;
        if !val.is_finite() || val.fract() != 0.0 || val.abs() > MAX_EXACT_INT {
            return Err(SessionError::runtime(
                "error: base requires a finite integer within exact 53-bit f64 range",
            ));
        }

        #[allow(clippy::cast_possible_truncation)]
        let n = val as i64;
        let abs = n.unsigned_abs();
        let sign = if n < 0 { "-" } else { "" };

        Ok(ExecutionOutcome::Message(format!(
            "dec: {n}\nhex: {sign}0x{abs:x}\noct: {sign}0o{abs:o}\nbin: {sign}0b{abs:b}"
        )))
    }

    fn handle_config(&self, action: ConfigAction) -> Result<ExecutionOutcome, SessionError> {
        let resolved_path = self.config_path.clone().or_else(default_config_path);
        match action {
            ConfigAction::Path => Ok(ExecutionOutcome::Message(resolved_path.map_or_else(
                || "No OS config directory available.".to_string(),
                |p| p.display().to_string(),
            ))),
            ConfigAction::Show => {
                let path_str =
                    resolved_path.map_or_else(|| "(none)".to_string(), |p| p.display().to_string());
                Ok(ExecutionOutcome::Message(format!(
                    "Configuration:\n  path:          {path_str}\n  angle_mode:    {}\n  precision:     {}\n  number_format: {}\n  theme:         {}\n  history_size:  {}\n  show_banner:   {}",
                    self.settings.angle_mode,
                    self.settings.precision,
                    self.settings.number_format,
                    self.settings.theme,
                    self.settings.history_size,
                    self.settings.show_banner,
                )))
            }
            ConfigAction::Save => {
                let Some(path) = resolved_path else {
                    return Err(SessionError::runtime(
                        "error: no config directory available to save settings",
                    ));
                };
                self.settings.save_to_path(&path).map_err(|err| {
                    SessionError::runtime(format!("error: failed to save config: {err}"))
                })?;
                Ok(ExecutionOutcome::Message(format!(
                    "Configuration saved to '{}'.",
                    path.display()
                )))
            }
        }
    }
}

/// Strips inline `#` comments from an input line.
#[must_use]
pub fn strip_inline_comment(line: &str) -> &str {
    match line.find('#') {
        Some(idx) => &line[..idx],
        None => line,
    }
}

/// Strips UTF-8 BOM and per-line `#` comments, then collapses trailing-`\` line continuations.
#[must_use]
pub fn collapse_line_continuations(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, part) in input.split('\n').enumerate() {
        let no_cr = part.strip_suffix('\r').unwrap_or(part);
        let no_bom = if idx == 0 {
            no_cr.strip_prefix('\u{FEFF}').unwrap_or(no_cr)
        } else {
            no_cr
        };
        let no_comment = strip_inline_comment(no_bom);
        let trimmed_end = no_comment.trim_end();
        let segment = trimmed_end.strip_suffix('\\').unwrap_or(no_comment).trim();
        if segment.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(segment);
    }
    out
}

struct CalcyHelper {
    vars: Arc<RwLock<Vec<String>>>,
    hinter: HistoryHinter,
    highlighter: MatchingBracketHighlighter,
    use_color: bool,
}

impl CalcyHelper {
    fn new(vars: Arc<RwLock<Vec<String>>>, use_color: bool) -> Self {
        Self {
            vars,
            hinter: HistoryHinter::new(),
            highlighter: MatchingBracketHighlighter::new(),
            use_color,
        }
    }
}

impl Helper for CalcyHelper {}

impl Completer for CalcyHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let prefix = &line[..pos];
        let start = prefix
            .char_indices()
            .rev()
            .find(|&(_, c)| !c.is_ascii_alphanumeric() && c != '_' && c != '/')
            .map_or(0, |(idx, c)| idx + c.len_utf8());
        let word = &prefix[start..];
        let word_lower = word.to_ascii_lowercase();

        let mut candidates: Vec<String> = Vec::new();

        if start == 0 {
            for &cmd in COMMAND_NAMES {
                if cmd.starts_with(&word_lower) {
                    candidates.push(cmd.to_string());
                }
            }
        }

        for info in functions::all() {
            if info.name.starts_with(&word_lower) {
                candidates.push(info.name.to_string());
            }
        }

        for info in constants::all() {
            if info.name.starts_with(&word_lower) {
                candidates.push(info.name.to_string());
            }
        }

        if let Ok(guard) = self.vars.read() {
            for var in guard.iter() {
                if var.starts_with(word) {
                    candidates.push(var.clone());
                }
            }
        }

        if prefix[..start].contains(" to ") || prefix[..start].chars().any(|c| c.is_ascii_digit()) {
            for &unit in units::completion_unit_names() {
                if unit.starts_with(&word_lower) {
                    candidates.push(unit.to_string());
                }
            }
        }

        candidates.sort();
        candidates.dedup();

        let pairs = candidates
            .into_iter()
            .map(|c| Pair {
                display: c.clone(),
                replacement: c,
            })
            .collect();

        Ok((start, pairs))
    }
}

impl Hinter for CalcyHelper {
    type Hint = String;

    fn hint(&self, line: &str, pos: usize, ctx: &Context<'_>) -> Option<String> {
        self.hinter.hint(line, pos, ctx)
    }
}

impl Highlighter for CalcyHelper {
    fn highlight<'l>(&self, line: &'l str, pos: usize) -> Cow<'l, str> {
        if self.use_color {
            self.highlighter.highlight(line, pos)
        } else {
            Borrowed(line)
        }
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        default: bool,
    ) -> Cow<'b, str> {
        if default && self.use_color {
            Owned(format!("\x1b[1;36m{prompt}\x1b[0m"))
        } else {
            Borrowed(prompt)
        }
    }

    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        if self.use_color {
            Owned(format!("\x1b[90m{hint}\x1b[0m"))
        } else {
            Borrowed(hint)
        }
    }

    fn highlight_char(&self, line: &str, pos: usize, kind: CmdKind) -> bool {
        if self.use_color {
            self.highlighter.highlight_char(line, pos, kind)
        } else {
            false
        }
    }
}

impl Validator for CalcyHelper {
    fn validate(&self, ctx: &mut ValidationContext<'_>) -> rustyline::Result<ValidationResult> {
        let last_line = ctx.input().rsplit('\n').next().unwrap_or("");
        let trimmed = strip_inline_comment(last_line).trim_end_matches([' ', '\t', '\r']);
        if trimmed.ends_with('\\') {
            Ok(ValidationResult::Incomplete)
        } else {
            Ok(ValidationResult::Valid(None))
        }
    }
}
