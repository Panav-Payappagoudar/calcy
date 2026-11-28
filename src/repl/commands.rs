use crate::engine::constants;
use crate::engine::functions;
use crate::engine::value::AngleMode;
use crate::terminal::formatting::{FormatOptions, NumberFormat, format_number, validate_precision};
use crate::terminal::theme::ThemeKind;
use crate::units;
use std::fmt::Write;

/// Built-in REPL command names offered in completion and help output.
pub const COMMAND_NAMES: &[&str] = &[
    "help",
    "history",
    "clear",
    "reset",
    "vars",
    "constants",
    "functions",
    "mode",
    "precision",
    "format",
    "units",
    "theme",
    "tui",
    "version",
    "quit",
    "exit",
];

/// Target for the `reset` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetTarget {
    Vars,
    Config,
    All,
}

/// Parsed REPL command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help(Option<String>),
    History { clear: bool },
    Clear,
    Reset(ResetTarget),
    Vars,
    Constants,
    Functions(Option<String>),
    Mode(Option<AngleMode>),
    Precision(Option<usize>),
    Format(Option<NumberFormat>),
    Units(Option<String>),
    Theme(Option<ThemeKind>),
    Tui,
    Version,
    Quit,
}

/// Attempts to parse `line` as a built-in REPL command.
///
/// Returns `None` if the line looks like a mathematical expression (for instance
/// an assignment like `mode = 5` or arithmetic `mode + 1`).
#[must_use]
pub fn parse_command(line: &str) -> Option<Result<Command, String>> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let explicit_colon = trimmed.starts_with(':');
    let body = trimmed.strip_prefix(':').unwrap_or(trimmed).trim_start();
    let mut parts = body.splitn(2, char::is_whitespace);
    let head = parts.next()?.to_ascii_lowercase();
    let rest = parts.next().map_or("", str::trim);

    if !COMMAND_NAMES.contains(&head.as_str()) {
        if explicit_colon {
            return Some(Err(format!(
                "unknown command ':{head}' (type 'help' for commands)"
            )));
        }
        return None;
    }

    // Allow mathematical expressions starting with a command keyword if followed by an operator,
    // e.g. `mode = 2` or `vars + 1`, unless prefixed explicitly with `:`.
    if !explicit_colon
        && !rest.is_empty()
        && rest.starts_with(['=', '+', '-', '*', '/', '%', '^', '!', '('])
    {
        return None;
    }

    Some(match head.as_str() {
        "help" => Ok(Command::Help((!rest.is_empty()).then(|| rest.to_string()))),
        "history" => {
            if rest.is_empty() {
                Ok(Command::History { clear: false })
            } else if rest.eq_ignore_ascii_case("clear") {
                Ok(Command::History { clear: true })
            } else {
                Err("usage: history [clear]".to_string())
            }
        }
        "clear" => {
            if rest.is_empty() {
                Ok(Command::Clear)
            } else {
                Err("usage: clear".to_string())
            }
        }
        "reset" => {
            if rest.is_empty() || rest.eq_ignore_ascii_case("vars") {
                Ok(Command::Reset(ResetTarget::Vars))
            } else if rest.eq_ignore_ascii_case("config") {
                Ok(Command::Reset(ResetTarget::Config))
            } else if rest.eq_ignore_ascii_case("all") {
                Ok(Command::Reset(ResetTarget::All))
            } else {
                Err("usage: reset [vars|config|all]".to_string())
            }
        }
        "vars" => {
            if rest.is_empty() {
                Ok(Command::Vars)
            } else {
                Err("usage: vars".to_string())
            }
        }
        "constants" => {
            if rest.is_empty() {
                Ok(Command::Constants)
            } else {
                Err("usage: constants".to_string())
            }
        }
        "functions" => Ok(Command::Functions(
            (!rest.is_empty()).then(|| rest.to_string()),
        )),
        "mode" => {
            if rest.is_empty() {
                Ok(Command::Mode(None))
            } else {
                rest.parse::<AngleMode>().map(|m| Command::Mode(Some(m)))
            }
        }
        "precision" => {
            if rest.is_empty() {
                Ok(Command::Precision(None))
            } else {
                match rest.parse::<usize>() {
                    Ok(p) => validate_precision(p).map(|v| Command::Precision(Some(v))),
                    Err(_) => Err(format!(
                        "invalid precision '{rest}' (expected integer 1..=17)"
                    )),
                }
            }
        }
        "format" => {
            if rest.is_empty() {
                Ok(Command::Format(None))
            } else {
                rest.parse::<NumberFormat>()
                    .map(|f| Command::Format(Some(f)))
            }
        }
        "units" => Ok(Command::Units((!rest.is_empty()).then(|| rest.to_string()))),
        "theme" => {
            if rest.is_empty() {
                Ok(Command::Theme(None))
            } else {
                rest.parse::<ThemeKind>().map(|t| Command::Theme(Some(t)))
            }
        }
        "tui" => {
            if rest.is_empty() {
                Ok(Command::Tui)
            } else {
                Err("usage: tui".to_string())
            }
        }
        "version" => {
            if rest.is_empty() {
                Ok(Command::Version)
            } else {
                Err("usage: version".to_string())
            }
        }
        "quit" | "exit" => {
            if rest.is_empty() {
                Ok(Command::Quit)
            } else {
                Err(format!("usage: {head}"))
            }
        }
        _ => unreachable!(),
    })
}

/// Renders contextual help for the REPL.
#[must_use]
pub fn render_help(topic: Option<&str>) -> String {
    let Some(topic) = topic.map(str::trim).filter(|s| !s.is_empty()) else {
        return concat!(
            "Calcy commands:\n",
            "  help [topic]            Show help (topics: syntax, commands, functions, units, <fn>)\n",
            "  mode [deg|rad]          Inspect or switch trigonometric angle mode\n",
            "  precision [1..17]       Inspect or set output precision\n",
            "  format [auto|fixed|sci] Inspect or set number display format\n",
            "  vars                    Show defined variables and ans\n",
            "  constants               List built-in mathematical constants\n",
            "  functions [filter]      List supported mathematical functions\n",
            "  units [category]        List supported unit conversion categories\n",
            "  history [clear]         Show session history or clear saved history\n",
            "  theme [name]            Inspect or set theme (minimal, ocean, amber, mono)\n",
            "  clear                   Clear the terminal screen\n",
            "  reset [vars|config|all] Reset session variables and/or saved configuration\n",
            "  tui                     Launch full-screen TUI calculator dashboard\n",
            "  version                 Show Calcy version\n",
            "  quit / exit             Exit Calcy\n\n",
            "Tip: end a line with '\\' for multiline input, or use '<expr> <unit> to <unit>' for conversions."
        )
        .to_string();
    };

    if topic.eq_ignore_ascii_case("syntax") {
        return concat!(
            "Mathematical syntax:\n",
            "  Operators (low -> high): =  |  + -  |  * / %  |  unary + -  |  ^ (right-assoc)  |  !\n",
            "  Unary vs Power:          -2^2 = -(2^2) = -4;  (-2)^2 = 4;  2^-3 = 0.125\n",
            "  Literals:                42, 3.14, .5, 1e-6, 1_000_000, 0xff, 0b1010, 0o755\n",
            "  Implicit multiplication: 2x, 2pi, 2(3 + 4), (2 + 3)(4 + 5), sin(x)cos(x)\n",
            "  Variables & ans:         x = 10; ans * 2\n",
            "  Unit conversions:        10 km to miles, 25 celsius to fahrenheit, 1 gb to mb\n",
            "  Comments & multiline:    # comment, or trailing '\\' to continue on next line"
        )
        .to_string();
    }

    if topic.eq_ignore_ascii_case("commands") {
        return render_help(None);
    }

    if topic.eq_ignore_ascii_case("functions") {
        return render_functions(None);
    }

    if topic.eq_ignore_ascii_case("constants") {
        return render_constants(FormatOptions::default());
    }

    if topic.eq_ignore_ascii_case("units") {
        return render_units(None);
    }

    if let Some(info) = functions::lookup(topic) {
        return format!(
            "{}  [{}]\n  {}",
            info.signature, info.category, info.summary
        );
    }

    if let Some(c) = constants::lookup(topic)
        && let Some(info) = constants::all().iter().find(|i| i.constant == c)
    {
        return format!("{} = {}\n  {}", info.name, info.value, info.description);
    }

    format!(
        "No help topic found for '{topic}'. Try 'help', 'help syntax', 'help functions', or 'help units'."
    )
}

/// Formats built-in constants for display.
#[must_use]
pub fn render_constants(opts: FormatOptions) -> String {
    let mut out = String::from("Built-in constants:\n");
    for info in constants::all() {
        let val = format_number(info.value, opts);
        let _ = writeln!(out, "  {:<5} = {:<20} {}", info.name, val, info.description);
    }
    out.trim_end().to_string()
}

/// Formats supported functions, optionally filtered by substring or category.
#[must_use]
pub fn render_functions(filter: Option<&str>) -> String {
    let needle = filter.map(|s| s.trim().to_ascii_lowercase());
    let mut out = String::new();
    let mut current_category = "";
    let mut count = 0;

    for info in functions::all() {
        if let Some(ref q) = needle
            && !info.name.to_ascii_lowercase().contains(q)
            && !info.category.to_ascii_lowercase().contains(q)
            && !info.summary.to_ascii_lowercase().contains(q)
        {
            continue;
        }
        if info.category != current_category {
            if !out.is_empty() {
                out.push('\n');
            }
            let _ = writeln!(out, "{}:", info.category);
            current_category = info.category;
        }
        let _ = writeln!(out, "  {:<18} {}", info.signature, info.summary);
        count += 1;
    }

    if count == 0 {
        format!(
            "No functions matched '{}'.",
            filter.unwrap_or_default().trim()
        )
    } else {
        out.trim_end().to_string()
    }
}

/// Formats supported unit conversion categories.
#[must_use]
pub fn render_units(filter: Option<&str>) -> String {
    let needle = filter.map(|s| s.trim().to_ascii_lowercase());
    let mut out = String::from("Supported unit conversions (`<expr> <from> to <to>`):\n");
    let mut count = 0;

    for item in units::category_summaries() {
        let cat_name = item.category.to_string();
        if let Some(ref q) = needle
            && !cat_name.to_ascii_lowercase().contains(q)
            && !item.units.to_ascii_lowercase().contains(q)
        {
            continue;
        }
        let _ = writeln!(out, "  {:<14} {}", format!("{cat_name}:"), item.units);
        count += 1;
    }

    if count == 0 {
        format!(
            "No unit categories matched '{}'.",
            filter.unwrap_or_default().trim()
        )
    } else {
        out.trim_end().to_string()
    }
}
