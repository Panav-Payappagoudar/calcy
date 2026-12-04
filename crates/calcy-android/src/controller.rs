//! Mobile-first controller backing the Calcy Android application.
//!
//! Uses the exact same `calcy-core` expression, numeric, complex, matrix,
//! statistics, calculus, and unit-conversion engine as Calcy CLI and Desktop.

use calcy_common::{AppTheme, HistoryLog, Settings};
use calcy_core::{
    AngleMode, Environment, EvalConfig, FormatOptions, MAX_PRECISION, MAX_STANDARD_PRECISION,
    MIN_PRECISION, NumberFormat, NumericMode, Value, convert_value, evaluate, format_number,
    format_rational_approx, format_value, try_convert_expression, unit_categories_summary,
    validate_precision_for_mode,
};
use std::path::PathBuf;

/// Mobile history item displayed in the Android History tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobileHistoryItem {
    pub expression: String,
    pub output: String,
    pub is_error: bool,
}

/// Snapshot synchronized to the mobile Slint window properties.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobileSnapshot {
    pub angle_label: String,
    pub numeric_label: String,
    pub format_label: String,
    pub precision: i32,
    pub is_dark: bool,
    pub expression: String,
    pub result_text: String,
    pub approx_hint: String,
    pub exact_badge: String,
    pub is_error: bool,
}

/// Shared Rust state machine for Calcy Android.
#[derive(Debug, Clone)]
pub struct AndroidController {
    pub env: Environment,
    pub settings: Settings,
    pub history: HistoryLog,
    pub config_path: Option<PathBuf>,
    expression: String,
    result_text: String,
    approx_hint: String,
    exact_badge: String,
    is_error: bool,
}

impl Default for AndroidController {
    fn default() -> Self {
        Self::new()
    }
}

impl AndroidController {
    /// Initializes mobile controller with Calcy defaults (dark theme, RAD mode, 1000-entry history).
    #[must_use]
    pub fn new() -> Self {
        Self::new_with_config(None, false)
    }

    /// Initializes mobile controller with optional on-disk settings persistence.
    #[must_use]
    pub fn new_with_config(config_path: Option<PathBuf>, load_from_disk: bool) -> Self {
        let (mut settings, _) = if load_from_disk && let Some(ref p) = config_path {
            Settings::load_from_path(p)
        } else {
            (Settings::default(), Vec::new())
        };
        settings.sanitize();
        let history = HistoryLog::new(settings.history_size);
        Self {
            env: Environment::new(),
            settings,
            history,
            config_path,
            expression: String::new(),
            result_text: "0".to_string(),
            approx_hint: String::new(),
            exact_badge: "READY".to_string(),
            is_error: false,
        }
    }

    fn persist_settings(&self) {
        if let Some(ref path) = self.config_path {
            let _ = self.settings.save_to_path(path);
        }
    }

    /// Returns active formatting options respecting numeric mode digit limits.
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

    /// Produces a UI state snapshot for `MobileWindow`.
    #[must_use]
    pub fn snapshot(&self) -> MobileSnapshot {
        MobileSnapshot {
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
            is_error: self.is_error,
        }
    }

    /// Returns history entries ordered newest-first.
    #[must_use]
    pub fn history_items(&self) -> Vec<MobileHistoryItem> {
        self.history
            .entries()
            .iter()
            .rev()
            .map(|e| MobileHistoryItem {
                expression: e.expression.clone(),
                output: e.output.clone(),
                is_error: e.is_error,
            })
            .collect()
    }

    pub fn set_expression(&mut self, expr: impl Into<String>) {
        self.expression = expr.into();
    }

    pub fn append_token(&mut self, tok: &str) {
        self.expression.push_str(tok);
        self.is_error = false;
    }

    pub fn backspace(&mut self) {
        for op in [" + ", " - ", " * ", " / ", ", "] {
            if self.expression.ends_with(op) {
                self.expression.truncate(self.expression.len() - op.len());
                return;
            }
        }
        self.expression.pop();
    }

    pub fn clear_all(&mut self) {
        self.expression.clear();
        self.result_text = "0".to_string();
        self.approx_hint.clear();
        self.exact_badge = "READY".to_string();
        self.is_error = false;
    }

    /// Evaluates an expression or unit conversion string on mobile.
    pub fn evaluate_expression(&mut self, raw: &str) -> Result<String, String> {
        let trimmed = raw.trim();
        self.expression = raw.to_string();
        if trimmed.is_empty() {
            self.result_text = "0".to_string();
            self.approx_hint.clear();
            self.exact_badge = "READY".to_string();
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
                "{} {} -> {}",
                format_number(conv.input_value, self.format_options()),
                conv.from_unit,
                conv.to_unit
            );
            self.exact_badge = "UNIT".to_string();
            self.is_error = false;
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
                    Value::Complex(z) => format!(
                        "|z| = {}, arg = {} {}",
                        format_number(z.norm(), opts),
                        format_number(self.settings.angle_mode.from_radians(z.arg()), opts),
                        self.settings.angle_mode
                    ),
                    _ => String::new(),
                };
                self.exact_badge = if eval_res.is_exact {
                    "EXACT".to_string()
                } else {
                    "APPROX".to_string()
                };
                self.is_error = false;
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
        self.is_error = true;
        self.history.push(expr, msg, true);
    }

    pub fn toggle_angle_mode(&mut self) {
        self.settings.angle_mode = match self.settings.angle_mode {
            AngleMode::Rad => AngleMode::Deg,
            AngleMode::Deg => AngleMode::Rad,
        };
        self.persist_settings();
    }

    pub fn cycle_numeric_mode(&mut self) {
        let next = match self.settings.numeric_mode {
            NumericMode::Standard => NumericMode::BigFloat,
            NumericMode::BigFloat => NumericMode::Rational,
            NumericMode::Rational => NumericMode::Complex,
            NumericMode::Complex => NumericMode::Standard,
        };
        self.set_numeric_mode(next);
    }

    pub fn set_numeric_mode(&mut self, mode: NumericMode) {
        self.settings.numeric_mode = mode;
        if mode == NumericMode::BigFloat && self.settings.precision < 20 {
            self.settings.precision = 40;
        }
        self.persist_settings();
    }

    pub fn cycle_number_format(&mut self) {
        self.settings.number_format = match self.settings.number_format {
            NumberFormat::Auto => NumberFormat::Fixed,
            NumberFormat::Fixed => NumberFormat::Scientific,
            NumberFormat::Scientific => NumberFormat::Auto,
        };
        self.persist_settings();
    }

    pub fn set_precision(&mut self, prec: usize) {
        let clamped = prec.clamp(MIN_PRECISION, MAX_PRECISION);
        if validate_precision_for_mode(clamped, self.settings.numeric_mode).is_err()
            && clamped > MAX_STANDARD_PRECISION
        {
            self.settings.numeric_mode = NumericMode::BigFloat;
        }
        self.settings.precision = clamped;
        self.persist_settings();
    }

    pub fn toggle_theme(&mut self) {
        self.settings.theme = if self.settings.theme.is_light() {
            AppTheme::Minimal
        } else {
            AppTheme::Light
        };
        self.persist_settings();
    }

    pub fn recall_history(&mut self, rev_idx: usize) {
        if let Some(item) = self.history_items().get(rev_idx) {
            self.expression = item.expression.clone();
            self.is_error = false;
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    /// Converts physical units for the Android Converter tab.
    #[must_use]
    pub fn convert_panel(&self, value_raw: &str, from_unit: &str, to_unit: &str) -> (String, bool) {
        let trimmed = value_raw.trim();
        if trimmed.is_empty() {
            return ("Enter value".to_string(), true);
        }
        let mut temp_env = self.env.clone();
        let val = match evaluate(
            trimmed,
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
            Err(err) => return (err.to_string(), true),
        };

        match convert_value(val, from_unit, to_unit) {
            Ok(conv) => (
                format!(
                    "{} {}",
                    format_number(conv.output_value, self.format_options()),
                    conv.to_unit
                ),
                false,
            ),
            Err(err) => (err.to_string(), true),
        }
    }

    #[must_use]
    pub fn unit_category_labels() -> Vec<String> {
        unit_categories_summary()
            .into_iter()
            .map(|(cat, _)| cat.label().to_string())
            .collect()
    }

    #[must_use]
    pub fn unit_symbols_for_category(category_idx: usize) -> Vec<String> {
        let all = unit_categories_summary();
        all.get(category_idx)
            .map(|(_, units)| units.iter().map(|u| (*u).to_string()).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_controller_consistent_with_core_engine() {
        let mut ctrl = AndroidController::default();
        assert_eq!(ctrl.evaluate_expression("2 + 3 * 4").unwrap(), "14");

        ctrl.toggle_angle_mode(); // DEG
        assert_eq!(ctrl.evaluate_expression("sin(30)").unwrap(), "0.5");

        ctrl.set_numeric_mode(NumericMode::Rational);
        assert_eq!(ctrl.evaluate_expression("0.1 + 0.2").unwrap(), "3/10");
        assert_eq!(ctrl.snapshot().exact_badge, "EXACT");

        ctrl.set_numeric_mode(NumericMode::Complex);
        assert_eq!(ctrl.evaluate_expression("sqrt(-16)").unwrap(), "4i");

        let (conv, is_err) = ctrl.convert_panel("1", "atm", "kPa");
        assert!(!is_err);
        assert_eq!(conv, "101.325 kPa");
    }

    #[test]
    fn mobile_backspace_removes_spaced_operators_and_persists_settings() {
        let mut ctrl = AndroidController::new();
        ctrl.append_token("12");
        ctrl.append_token(" + ");
        ctrl.backspace();
        assert_eq!(ctrl.snapshot().expression, "12");
        ctrl.backspace();
        assert_eq!(ctrl.snapshot().expression, "1");

        let cfg = std::env::temp_dir().join(format!(
            "calcy_android_cfg_test_{}.toml",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&cfg);

        let mut saved = AndroidController::new_with_config(Some(cfg.clone()), true);
        saved.toggle_angle_mode();
        saved.toggle_theme();
        saved.set_precision(40);

        let reloaded = AndroidController::new_with_config(Some(cfg.clone()), true);
        assert_eq!(reloaded.snapshot().angle_label, "DEG");
        assert!(!reloaded.snapshot().is_dark);
        assert_eq!(reloaded.snapshot().precision, 40);
        let _ = std::fs::remove_file(&cfg);
    }
}
