//! Framework-agnostic state controller for the Calcy desktop application.
//!
//! All mathematical parsing, evaluation, unit conversions, matrices, statistics,
//! and arbitrary-precision arithmetic delegate directly to `calcy-core`.

use calcy_common::{AppTheme, HistoryLog, Settings};
use calcy_core::{
    AngleMode, Environment, EvalConfig, FUNCTION_CATALOG, FormatOptions, MAX_PRECISION,
    MAX_STANDARD_PRECISION, MIN_PRECISION, NumberFormat, NumericMode, Value, convert_value,
    evaluate, format_number, format_rational_approx, format_value, stats, try_convert_expression,
    unit_categories_summary, validate_precision_for_mode,
};
use std::path::PathBuf;

/// UI row representing one calculation history entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryItemView {
    pub expression: String,
    pub output: String,
    pub is_error: bool,
}

/// UI row representing `ans` or a defined user variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableItemView {
    pub name: String,
    pub value: String,
}

/// Lightweight immutable snapshot synchronized with the Slint UI properties.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopSnapshot {
    pub angle_label: String,
    pub numeric_label: String,
    pub format_label: String,
    pub precision: i32,
    pub is_dark: bool,
    pub expression: String,
    pub result_text: String,
    pub approx_hint: String,
    pub exact_badge: String,
    pub type_badge: String,
    pub is_error: bool,
    pub status_message: String,
}

/// Pure-Rust application controller behind the Slint desktop interface.
#[derive(Debug, Clone)]
pub struct DesktopController {
    pub env: Environment,
    pub settings: Settings,
    pub history: HistoryLog,
    pub config_path: Option<PathBuf>,
    expression: String,
    result_text: String,
    approx_hint: String,
    exact_badge: String,
    type_badge: String,
    is_error: bool,
    status_message: String,
}

impl Default for DesktopController {
    fn default() -> Self {
        Self::new(None, false)
    }
}

impl DesktopController {
    /// Initializes the desktop controller, optionally loading TOML settings from `config_path`.
    #[must_use]
    pub fn new(config_path: Option<PathBuf>, load_from_disk: bool) -> Self {
        let (mut settings, mut warnings) = if load_from_disk && let Some(ref p) = config_path {
            Settings::load_from_path(p)
        } else {
            (Settings::default(), Vec::new())
        };
        warnings.extend(settings.sanitize());

        let history = HistoryLog::new(settings.history_size);
        let startup = if load_from_disk {
            settings.startup_expressions.clone()
        } else {
            Vec::new()
        };

        let mut controller = Self {
            env: Environment::new(),
            settings,
            history,
            config_path,
            expression: String::new(),
            result_text: "0".to_string(),
            approx_hint: String::new(),
            exact_badge: "READY".to_string(),
            type_badge: "STANDARD".to_string(),
            is_error: false,
            status_message: if warnings.is_empty() {
                "Ready — Calcy 2.0 pure-Rust engine".to_string()
            } else {
                warnings.join("; ")
            },
        };

        for expr in startup {
            let _ = controller.evaluate_expression(&expr);
        }
        controller.expression.clear();
        controller
    }

    /// Returns the active display formatting options bounded by current numeric mode capabilities.
    #[must_use]
    pub fn format_options(&self) -> FormatOptions {
        let prec = match self.settings.numeric_mode {
            NumericMode::BigFloat => self.settings.precision.clamp(MIN_PRECISION, MAX_PRECISION),
            NumericMode::Standard | NumericMode::Complex | NumericMode::Rational => self
                .settings
                .precision
                .clamp(MIN_PRECISION, MAX_STANDARD_PRECISION),
        };
        FormatOptions {
            precision: prec,
            format: self.settings.number_format,
        }
    }

    /// Produces a snapshot synchronized into Slint root window properties.
    #[must_use]
    pub fn snapshot(&self) -> DesktopSnapshot {
        DesktopSnapshot {
            angle_label: self.settings.angle_mode.to_string().to_ascii_uppercase(),
            numeric_label: match self.settings.numeric_mode {
                NumericMode::Standard => "STD".to_string(),
                NumericMode::BigFloat => "BIG".to_string(),
                NumericMode::Rational => "RAT".to_string(),
                NumericMode::Complex => "CMP".to_string(),
            },
            format_label: match self.settings.number_format {
                NumberFormat::Auto => "AUTO".to_string(),
                NumberFormat::Fixed => "FIX".to_string(),
                NumberFormat::Scientific => "SCI".to_string(),
            },
            precision: self.settings.precision as i32,
            is_dark: !self.settings.theme.is_light(),
            expression: self.expression.clone(),
            result_text: self.result_text.clone(),
            approx_hint: self.approx_hint.clone(),
            exact_badge: self.exact_badge.clone(),
            type_badge: self.type_badge.clone(),
            is_error: self.is_error,
            status_message: self.status_message.clone(),
        }
    }

    /// Returns calculation history ordered newest-first for desktop inspector display.
    #[must_use]
    pub fn history_items(&self) -> Vec<HistoryItemView> {
        self.history
            .entries()
            .iter()
            .rev()
            .map(|e| HistoryItemView {
                expression: e.expression.clone(),
                output: e.output.clone(),
                is_error: e.is_error,
            })
            .collect()
    }

    /// Returns `ans` and all defined user variables formatted cleanly.
    #[must_use]
    pub fn variable_items(&self) -> Vec<VariableItemView> {
        let opts = self.format_options();
        let mut out = Vec::new();
        if let Some(ans) = self.env.ans() {
            out.push(VariableItemView {
                name: "ans".to_string(),
                value: format_value(ans, opts),
            });
        }
        for (name, value) in self.env.variables() {
            out.push(VariableItemView {
                name: name.to_string(),
                value: format_value(value, opts),
            });
        }
        out
    }

    /// Replaces the current expression text.
    pub fn set_expression(&mut self, expr: impl Into<String>) {
        self.expression = expr.into();
    }

    /// Appends a button token (operator, function snippet, constant, digit) to the expression.
    pub fn append_token(&mut self, token: &str) {
        self.expression.push_str(token);
        self.is_error = false;
    }

    /// Deletes the last token or UTF-8 character from the current expression.
    pub fn backspace(&mut self) {
        for op in [" + ", " - ", " * ", " / ", ", "] {
            if self.expression.ends_with(op) {
                self.expression.truncate(self.expression.len() - op.len());
                return;
            }
        }
        self.expression.pop();
    }

    /// Clears only the current input expression (`CE`).
    pub fn clear_entry(&mut self) {
        self.expression.clear();
        self.is_error = false;
    }

    /// Clears the expression and resets the active result readout (`AC`).
    pub fn clear_all(&mut self) {
        self.expression.clear();
        self.result_text = "0".to_string();
        self.approx_hint.clear();
        self.exact_badge = "READY".to_string();
        self.type_badge = self.settings.numeric_mode.to_string().to_ascii_uppercase();
        self.is_error = false;
        self.status_message = "Cleared active expression".to_string();
    }

    /// Evaluates the current expression stored in `self.expression`.
    pub fn evaluate_current(&mut self) -> Result<String, String> {
        let raw = self.expression.clone();
        self.evaluate_expression(&raw)
    }

    /// Evaluates a mathematical expression or unit conversion string and updates controller state.
    pub fn evaluate_expression(&mut self, raw: &str) -> Result<String, String> {
        let trimmed = raw.trim();
        self.expression = raw.to_string();
        if trimmed.is_empty() {
            self.result_text = "0".to_string();
            self.approx_hint.clear();
            self.exact_badge = "READY".to_string();
            self.type_badge = self.settings.numeric_mode.to_string().to_ascii_uppercase();
            self.is_error = false;
            return Ok(self.result_text.clone());
        }

        if let Some(conv) = try_convert_expression(trimmed, &mut self.env, self.settings.angle_mode)
            .map_err(|e| {
                let msg = e.to_string();
                self.record_error(trimmed, &msg);
                msg
            })?
        {
            let formatted = format_number(conv.output_value, self.format_options());
            let display = format!("{formatted} {}", conv.to_unit);
            self.env.set_ans(Value::Real(conv.output_value));
            self.result_text = display.clone();
            self.approx_hint = format!(
                "{} {} -> {} ({})",
                format_number(conv.input_value, self.format_options()),
                conv.from_unit,
                conv.to_unit,
                conv.category.label()
            );
            self.exact_badge = "UNIT".to_string();
            self.type_badge = conv.category.label().to_ascii_uppercase();
            self.is_error = false;
            self.status_message = format!("Converted {} -> {}", conv.from_unit, conv.to_unit);
            self.history.push(trimmed, &display, false);
            return Ok(display);
        }

        let cfg = EvalConfig {
            angle_mode: self.settings.angle_mode,
            numeric_mode: self.settings.numeric_mode,
            precision: self.settings.precision,
        };
        match evaluate(trimmed, &mut self.env, cfg) {
            Ok(eval_res) => {
                let opts = self.format_options();
                let formatted = format_value(&eval_res.value, opts);
                self.result_text = formatted.clone();
                self.approx_hint = match &eval_res.value {
                    Value::Rational(r) => format_rational_approx(r, opts)
                        .map(|d| format!("approx {d}"))
                        .unwrap_or_default(),
                    Value::Complex(z) => {
                        let mag = z.norm();
                        let angle = self.settings.angle_mode.from_radians(z.arg());
                        format!(
                            "|z| = {}, arg = {} {}",
                            format_number(mag, opts),
                            format_number(angle, opts),
                            self.settings.angle_mode
                        )
                    }
                    Value::Vector(v) => format!("length = {}", v.len()),
                    Value::Matrix(m) => format!("shape = {}x{}", m.rows, m.cols),
                    _ => String::new(),
                };
                self.exact_badge = if eval_res.is_exact {
                    "EXACT".to_string()
                } else {
                    "APPROX".to_string()
                };
                self.type_badge = eval_res.value.type_name().to_ascii_uppercase();
                self.is_error = false;
                self.status_message = format!(
                    "Evaluated in {} mode ({})",
                    self.settings.numeric_mode, self.exact_badge
                );
                self.history.push(trimmed, &formatted, false);
                Ok(formatted)
            }
            Err(err) => {
                let msg = err.to_string();
                self.record_error(trimmed, &msg);
                Err(msg)
            }
        }
    }

    fn record_error(&mut self, expr: &str, msg: &str) {
        self.result_text = msg.to_string();
        self.approx_hint.clear();
        self.exact_badge = "ERROR".to_string();
        self.type_badge = "ERROR".to_string();
        self.is_error = true;
        self.status_message = msg.to_string();
        self.history.push(expr, msg, true);
    }

    /// Toggles trigonometric angle mode between `RAD` and `DEG`.
    pub fn toggle_angle_mode(&mut self) {
        self.settings.angle_mode = match self.settings.angle_mode {
            AngleMode::Rad => AngleMode::Deg,
            AngleMode::Deg => AngleMode::Rad,
        };
        self.status_message = format!("Angle mode: {}", self.settings.angle_mode);
    }

    /// Cycles numeric evaluation mode (`Standard -> BigFloat -> Rational -> Complex`).
    pub fn cycle_numeric_mode(&mut self) {
        let next = match self.settings.numeric_mode {
            NumericMode::Standard => NumericMode::BigFloat,
            NumericMode::BigFloat => NumericMode::Rational,
            NumericMode::Rational => NumericMode::Complex,
            NumericMode::Complex => NumericMode::Standard,
        };
        self.set_numeric_mode(next);
    }

    /// Selects a specific numeric evaluation mode.
    pub fn set_numeric_mode(&mut self, mode: NumericMode) {
        self.settings.numeric_mode = mode;
        if mode == NumericMode::BigFloat && self.settings.precision < 20 {
            self.settings.precision = 40;
        }
        self.status_message = format!("Numeric mode: {mode}");
    }

    /// Cycles number formatting (`Auto -> Fixed -> Scientific`).
    pub fn cycle_number_format(&mut self) {
        self.settings.number_format = match self.settings.number_format {
            NumberFormat::Auto => NumberFormat::Fixed,
            NumberFormat::Fixed => NumberFormat::Scientific,
            NumberFormat::Scientific => NumberFormat::Auto,
        };
        self.status_message = format!("Number format: {}", self.settings.number_format);
    }

    /// Adjusts display precision safely, promoting to `BigFloat` if `precision > 17` is requested.
    pub fn step_precision(&mut self, delta: isize) {
        let target =
            (self.settings.precision as isize + delta).clamp(1, MAX_PRECISION as isize) as usize;
        self.set_precision(target);
    }

    /// Sets explicit display precision, promoting to `BigFloat` when exceeding `f64` limits.
    pub fn set_precision(&mut self, prec: usize) {
        let clamped = prec.clamp(MIN_PRECISION, MAX_PRECISION);
        if validate_precision_for_mode(clamped, self.settings.numeric_mode).is_err()
            && clamped > MAX_STANDARD_PRECISION
        {
            self.settings.numeric_mode = NumericMode::BigFloat;
        }
        self.settings.precision = clamped;
        self.status_message = format!(
            "Precision set to {clamped} digits ({})",
            self.settings.numeric_mode
        );
    }

    /// Switches between Dark and Light desktop themes.
    pub fn toggle_theme(&mut self) {
        self.settings.theme = if self.settings.theme.is_light() {
            AppTheme::Minimal
        } else {
            AppTheme::Light
        };
        self.status_message = format!(
            "Theme: {}",
            if self.settings.theme.is_light() {
                "Light"
            } else {
                "Dark"
            }
        );
    }

    /// Persists settings to the active TOML configuration path.
    pub fn save_settings(&mut self) -> Result<String, String> {
        let path = self
            .config_path
            .as_ref()
            .ok_or_else(|| "No configuration path configured".to_string())?;
        self.settings
            .save_to_path(path)
            .map_err(|e| format!("Failed saving settings: {e}"))?;
        let msg = format!("Saved configuration to {}", path.display());
        self.status_message = msg.clone();
        Ok(msg)
    }

    /// Resets configuration to factory defaults.
    pub fn reset_defaults(&mut self) {
        self.settings = Settings::default();
        self.status_message = "Settings restored to defaults".to_string();
    }

    /// Recalls the expression from `history_items()[rev_idx]` into the input bar.
    pub fn recall_history(&mut self, rev_idx: usize) {
        if let Some(item) = self.history_items().get(rev_idx) {
            self.expression = item.expression.clone();
            self.is_error = false;
            self.status_message = "Recalled history expression".to_string();
        }
    }

    /// Inserts `ans` or a variable name into the active expression.
    pub fn insert_variable(&mut self, name: &str) {
        if !self.expression.is_empty()
            && !self
                .expression
                .ends_with([' ', '(', '+', '-', '*', '/', '^', ',', '['])
        {
            self.expression.push(' ');
        }
        self.expression.push_str(name);
    }

    /// Clears all in-memory history entries.
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.status_message = "History cleared".to_string();
    }

    /// Clears all session variables and `ans`.
    pub fn clear_variables(&mut self) {
        self.env.clear();
        self.status_message = "Variables cleared".to_string();
    }

    /// Converts units directly for the dedicated Converter workspace view.
    #[must_use]
    pub fn convert_panel(
        &self,
        value_raw: &str,
        from_unit: &str,
        to_unit: &str,
    ) -> (String, String, bool) {
        let val_str = value_raw.trim();
        if val_str.is_empty() {
            return ("Enter a number to convert".to_string(), String::new(), true);
        }
        let mut temp_env = self.env.clone();
        let val = match evaluate(
            val_str,
            &mut temp_env,
            EvalConfig {
                angle_mode: self.settings.angle_mode,
                numeric_mode: NumericMode::Standard,
                precision: MAX_STANDARD_PRECISION,
            },
        )
        .and_then(|r| r.value.as_f64())
        {
            Ok(v) => v,
            Err(err) => return (err.to_string(), String::new(), true),
        };

        match convert_value(val, from_unit, to_unit) {
            Ok(conv) => {
                let opts = self.format_options();
                let out = format!(
                    "{} {}",
                    format_number(conv.output_value, opts),
                    conv.to_unit
                );
                let detail = format!(
                    "{} {} = {} ({})",
                    format_number(conv.input_value, opts),
                    conv.from_unit,
                    out,
                    conv.category.label()
                );
                (out, detail, false)
            }
            Err(err) => (err.to_string(), String::new(), true),
        }
    }

    /// Runs a quick matrix operation from the Matrices workspace view (`det`, `inv`, `transpose`, `trace`, `eig`, `add`, `sub`, `mul`).
    pub fn run_matrix_op(&mut self, mat_a: &str, mat_b: &str, op: &str) -> (String, bool) {
        let a = mat_a.trim();
        let b = mat_b.trim();
        let expr = match op {
            "det" => format!("det({a})"),
            "inv" => format!("inv({a})"),
            "transpose" => format!("transpose({a})"),
            "trace" => format!("trace({a})"),
            "eig" => format!("eig({a})"),
            "norm" => format!("norm({a})"),
            "add" => format!("({a}) + ({b})"),
            "sub" => format!("({a}) - ({b})"),
            "mul" => format!("({a}) * ({b})"),
            _ => return (format!("Unknown matrix operation '{op}'"), true),
        };
        match self.evaluate_expression(&expr) {
            Ok(out) => (out, false),
            Err(err) => (err, true),
        }
    }

    /// Computes statistical summaries or distribution values from the Statistics workspace view.
    pub fn run_stats_panel(&mut self, series_raw: &str) -> (String, bool) {
        let trimmed = series_raw.trim();
        if trimmed.is_empty() {
            return (
                "Enter a numeric vector like [2, 4, 4, 4, 5, 5, 7, 9]".to_string(),
                true,
            );
        }
        let expr = if trimmed.starts_with('[') {
            trimmed.to_string()
        } else {
            format!("[{trimmed}]")
        };
        let mut temp_env = self.env.clone();
        let eval_res = match evaluate(
            &expr,
            &mut temp_env,
            EvalConfig {
                angle_mode: self.settings.angle_mode,
                numeric_mode: NumericMode::Standard,
                precision: MAX_STANDARD_PRECISION,
            },
        ) {
            Ok(res) => res,
            Err(err) => return (err.to_string(), true),
        };
        let data = match eval_res.value.as_vector() {
            Ok(v) => v.to_vec(),
            Err(err) => return (err.to_string(), true),
        };

        let opts = self.format_options();
        let mean_v = stats::mean(&data);
        let median_v = stats::median(&data);
        let mode_v = stats::mode(&data);
        let std_v = stats::sample_stddev(&data);
        let pstd_v = stats::population_stddev(&data);
        let sum5 = stats::five_number_summary(&data);

        match (mean_v, median_v, mode_v, pstd_v, sum5) {
            (Ok(mu), Ok(med), Ok(md), Ok(ps), Ok(s5)) => {
                let sample_sd = std_v
                    .map(|s| format_number(s, opts))
                    .unwrap_or_else(|_| "n/a (need >=2)".to_string());
                let report = format!(
                    "n = {} | mean = {} | median = {} | mode = {}\nstddev(s) = {} | pstddev(pop) = {}\nmin = {} | Q1 = {} | Q3 = {} | max = {}",
                    data.len(),
                    format_number(mu, opts),
                    format_number(med, opts),
                    format_number(md, opts),
                    sample_sd,
                    format_number(ps, opts),
                    format_number(s5[0], opts),
                    format_number(s5[1], opts),
                    format_number(s5[3], opts),
                    format_number(s5[4], opts),
                );
                self.history
                    .push(format!("summary({expr})"), &report, false);
                (report, false)
            }
            _ => ("Failed computing descriptive statistics".to_string(), true),
        }
    }

    /// Evaluates a normal or binomial distribution call from the Statistics view.
    pub fn run_distribution_op(&mut self, expr: &str) -> (String, bool) {
        match self.evaluate_expression(expr) {
            Ok(v) => (v, false),
            Err(e) => (e, true),
        }
    }

    /// Lists all 12 unit conversion categories.
    #[must_use]
    pub fn unit_category_labels() -> Vec<String> {
        unit_categories_summary()
            .into_iter()
            .map(|(cat, _)| cat.label().to_string())
            .collect()
    }

    /// Returns canonical units for a given category index (`0..12`).
    #[must_use]
    pub fn unit_symbols_for_category(category_idx: usize) -> Vec<String> {
        let all = unit_categories_summary();
        all.get(category_idx)
            .map(|(_, units)| units.iter().map(|u| (*u).to_string()).collect())
            .unwrap_or_default()
    }

    /// Searches the `calcy-core` function catalog for desktop inspector reference.
    #[must_use]
    pub fn search_functions(query: &str) -> Vec<(String, String, String)> {
        let q = query.trim().to_ascii_lowercase();
        FUNCTION_CATALOG
            .iter()
            .filter(|f| {
                q.is_empty()
                    || f.name.to_ascii_lowercase().contains(&q)
                    || f.summary.to_ascii_lowercase().contains(&q)
                    || f.category.label().to_ascii_lowercase().contains(&q)
            })
            .map(|f| {
                (
                    f.name.to_string(),
                    f.signature.to_string(),
                    f.summary.to_string(),
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_controller_handles_exact_rational_complex_and_bigfloat() {
        let mut ctrl = DesktopController::default();

        assert_eq!(ctrl.evaluate_expression("2 + 3 * 4").unwrap(), "14");
        assert_eq!(ctrl.snapshot().exact_badge, "APPROX");

        ctrl.set_numeric_mode(NumericMode::Rational);
        assert_eq!(ctrl.evaluate_expression("0.1 + 0.2").unwrap(), "3/10");
        assert_eq!(ctrl.snapshot().exact_badge, "EXACT");
        assert!(ctrl.snapshot().approx_hint.contains("0.3"));

        ctrl.set_numeric_mode(NumericMode::Complex);
        assert_eq!(ctrl.evaluate_expression("sqrt(-9) + 2").unwrap(), "2 + 3i");
        assert_eq!(ctrl.snapshot().type_badge, "COMPLEX");

        ctrl.set_numeric_mode(NumericMode::BigFloat);
        ctrl.set_precision(40);
        let pi = ctrl.evaluate_expression("pi").unwrap();
        assert!(pi.starts_with("3.141592653589793238462643383279502884"));
    }

    #[test]
    fn desktop_controller_converter_matrix_and_stats_work() {
        let mut ctrl = DesktopController::default();
        let (out, _, is_err) = ctrl.convert_panel("100", "C", "F");
        assert!(!is_err);
        assert_eq!(out, "212 F");

        let (det, is_err) = ctrl.run_matrix_op("[4, 7; 2, 6]", "", "det");
        assert!(!is_err);
        assert_eq!(det, "10");

        let (report, is_err) = ctrl.run_stats_panel("[2, 4, 4, 4, 5, 5, 7, 9]");
        assert!(!is_err);
        assert!(report.contains("mean = 5"));
        assert!(report.contains("median = 4.5"));
    }

    #[test]
    fn desktop_controller_history_variables_and_theme_toggle() {
        let mut ctrl = DesktopController::default();
        assert!(ctrl.snapshot().is_dark);
        ctrl.toggle_theme();
        assert!(!ctrl.snapshot().is_dark);

        ctrl.evaluate_expression("r = 5").unwrap();
        ctrl.evaluate_expression("pi * r^2").unwrap();
        assert_eq!(ctrl.history_items().len(), 2);
        assert_eq!(ctrl.variable_items()[0].name, "ans");
        assert_eq!(ctrl.variable_items()[1].name, "r");

        ctrl.recall_history(1);
        assert_eq!(ctrl.snapshot().expression, "r = 5");

        ctrl.set_expression("12 + ");
        ctrl.backspace();
        assert_eq!(ctrl.snapshot().expression, "12");
    }
}
