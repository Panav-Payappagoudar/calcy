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
    "unset",
    "constants",
    "functions",
    "mode",
    "precision",
    "format",
    "units",
    "base",
    "config",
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

/// Sub-action for the `config` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigAction {
    Show,
    Save,
    Path,
}

/// Parsed REPL command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help(Option<String>),
    History { clear: bool },
    Clear,
    Reset(ResetTarget),
    Vars,
    Unset(String),
    Constants,
    Functions(Option<String>),
    Mode(Option<AngleMode>),
    Precision(Option<usize>),
    Format(Option<NumberFormat>),
    Units(Option<String>),
    Base(String),
    Config(ConfigAction),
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
        && head != "base"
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
        "unset" => {
            if rest.is_empty() || rest.contains(char::is_whitespace) {
                Err("usage: unset <variable>".to_string())
            } else {
                Ok(Command::Unset(rest.to_string()))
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
        "base" => {
            if rest.is_empty() {
                Err("usage: base <integer_expression>".to_string())
            } else {
                Ok(Command::Base(rest.to_string()))
            }
        }
        "config" => {
            if rest.is_empty() || rest.eq_ignore_ascii_case("show") {
                Ok(Command::Config(ConfigAction::Show))
            } else if rest.eq_ignore_ascii_case("save") {
                Ok(Command::Config(ConfigAction::Save))
            } else if rest.eq_ignore_ascii_case("path") {
                Ok(Command::Config(ConfigAction::Path))
            } else {
                Err("usage: config [show|save|path]".to_string())
            }
        }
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

/// Renders contextual help for the REPL and TUI overlay.
#[must_use]
pub fn render_help(topic: Option<&str>) -> String {
    let Some(topic) = topic.map(str::trim).filter(|s| !s.is_empty()) else {
        return concat!(
            "Calcy Commands:\n",
            "  help [topic]            Show help (topics: syntax, functions, constants, units, <cmd>, <fn>)\n",
            "  mode [deg|rad]          Inspect or switch trigonometric angle mode\n",
            "  precision [1..17]       Inspect or set output precision\n",
            "  format [auto|fixed|sci] Inspect or set number display format\n",
            "  vars                    Show defined variables and ans\n",
            "  unset <var>             Remove a defined session variable\n",
            "  constants               List built-in mathematical constants\n",
            "  functions [filter]      List supported scientific functions\n",
            "  units [category]        List supported unit conversion categories\n",
            "  base <expr>             Show integer value in dec, hex, oct, and bin\n",
            "  history [clear]         Show session history or clear saved history\n",
            "  config [show|save|path] View config, save current settings, or show config path\n",
            "  theme [name]            Inspect or set theme (minimal, ocean, amber, mono)\n",
            "  clear                   Clear the terminal screen / TUI tape\n",
            "  reset [vars|config|all] Reset session variables and/or saved configuration\n",
            "  tui                     Launch full-screen TUI calculator dashboard\n",
            "  version                 Show Calcy version\n",
            "  quit / exit             Exit Calcy\n\n",
            "Quick Examples:\n",
            "  25 * 4 + sqrt(144)      x = 10; ans * 2       0xff + 0b1010\n",
            "  10 km to miles          25 celsius to f       ncr(10, 3)\n",
            "  (2 + 3) * \\             # trailing backslash continues to next line\n",
            "  (4 + 5)"
        )
        .to_string();
    };

    let lower = topic.to_ascii_lowercase();
    match lower.as_str() {
        "syntax" => return concat!(
            "Mathematical Syntax:\n",
            "  Operators (low -> high): =  |  + -  |  * / %  |  unary + -  |  ^ (right-assoc)  |  !\n",
            "  Unary vs Power:          -2^2 = -(2^2) = -4;  (-2)^2 = 4;  2^-3 = 0.125\n",
            "  Literals:                42, 3.14, .5, 1e-6, 1_000_000, 0xff, 0b1010, 0o755\n",
            "  Implicit multiplication: 2x, 2pi, 2(3 + 4), (2 + 3)(4 + 5), sin(x)cos(x)\n",
            "  Variables & ans:         x = 10; ans * 2\n",
            "  Unit conversions:        10 km to miles, 25 celsius to fahrenheit, 1 gb to mb\n",
            "  Comments & multiline:    # comment, or trailing '\\' to continue on next line"
        ).to_string(),
        "commands" => return render_help(None),
        "functions" => return render_functions(None),
        "constants" => return render_constants(FormatOptions::default()),
        "units" => return render_units(None),
        "mode" => return "mode [deg|rad]\n  Without arguments, prints the current angle mode.\n  With 'deg' or 'rad', switches sin/cos/tan/asin/acos/atan/atan2 behavior.".to_string(),
        "precision" => return "precision [1..17]\n  Without arguments, prints the current precision.\n  With N (1..=17), sets significant digits (auto/scientific) or decimal places (fixed).".to_string(),
        "format" => return "format [auto|fixed|scientific]\n  Sets number rendering mode: 'auto', 'fixed', or 'scientific' ('sci').".to_string(),
        "vars" => return "vars\n  Lists `ans` (previous result) and all defined session variables.".to_string(),
        "unset" => return "unset <variable>\n  Deletes a single user-defined variable from the current session.".to_string(),
        "base" => return "base <integer_expression>\n  Evaluates an integer expression and displays it in decimal, hexadecimal, octal, and binary.".to_string(),
        "history" => return "history [clear]\n  Displays numbered session entries, or clears both session and persistent input history.".to_string(),
        "config" => return "config [show|save|path]\n  show: displays current settings and config file path\n  save: writes current mode, precision, format, and theme to config.toml\n  path: prints the active config file path".to_string(),
        "theme" => return "theme [minimal|ocean|amber|mono]\n  Inspects or switches the TUI dashboard color palette.".to_string(),
        "clear" => return "clear\n  Clears the terminal screen (or TUI history tape) while keeping variables intact.".to_string(),
        "reset" => return "reset [vars|config|all]\n  vars (default): clears session variables and ans\n  config: resets config.toml on disk to defaults\n  all: resets variables, history, and config.toml".to_string(),
        "tui" => return "tui\n  Launches the full-screen Ratatui dashboard (F1 help, F2 mode, F3 format, F4 precision, F5 theme, Esc exit).".to_string(),
        "version" => return "version\n  Displays the Calcy version.".to_string(),
        "quit" | "exit" => return "quit / exit\n  Saves persistent history and exits the interactive session.".to_string(),
        _ => {}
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
