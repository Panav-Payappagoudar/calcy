use calcy_core::{Environment, FormatOptions, format_value};
use std::fmt::Write as _;

/// Formats defined session variables and `ans` for display in the REPL.
#[must_use]
pub fn format_variables_report(env: &Environment, opts: FormatOptions) -> String {
    let vars: Vec<(&str, &calcy_core::Value)> = env.variables().collect();
    if env.ans().is_none() && vars.is_empty() {
        return "No variables defined.".to_string();
    }

    let mut out = String::new();
    if let Some(ans) = env.ans() {
        let _ = writeln!(out, "  ans = {}", format_value(ans, opts));
    }
    for (name, value) in vars {
        let _ = writeln!(out, "  {name} = {}", format_value(value, opts));
    }
    out.trim_end().to_string()
}
