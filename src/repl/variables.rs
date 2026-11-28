use crate::engine::evaluator::Environment;
use crate::terminal::formatting::{FormatOptions, format_number};
use std::fmt::Write;

/// Formats defined session variables and `ans` for display in the REPL.
#[must_use]
pub fn format_variables_report(env: &Environment<f64>, opts: FormatOptions) -> String {
    let vars: Vec<(&str, &f64)> = env.variables().collect();
    if env.ans().is_none() && vars.is_empty() {
        return "No variables defined.".to_string();
    }

    let mut out = String::new();
    if let Some(&ans) = env.ans() {
        let _ = writeln!(out, "  ans = {}", format_number(ans, opts));
    }
    for (name, &value) in vars {
        let _ = writeln!(out, "  {name} = {}", format_number(value, opts));
    }
    out.trim_end().to_string()
}
