use crate::terminal::theme::ThemeKind;
use calcy_core::{AngleMode, NumberFormat, NumericMode, format_units_help, validate_precision};

/// Built-in REPL command keywords used for autocomplete and help output.
pub const COMMAND_NAMES: &[&str] = &[
    "help",
    "mode",
    "numeric",
    "precision",
    "format",
    "vars",
    "unset",
    "base",
    "history",
    "config",
    "theme",
    "clear",
    "reset",
    "quit",
    "exit",
];

/// Sub-actions for `config ...`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigAction {
    Show,
    Save,
    Path,
}

/// Targets for `reset ...`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetTarget {
    Vars,
    History,
    Config,
    All,
}

/// Parsed REPL command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help(Option<String>),
    Mode(Option<AngleMode>),
    Numeric(Option<NumericMode>),
    Precision(Option<usize>),
    Format(Option<NumberFormat>),
    Theme(Option<ThemeKind>),
    Vars,
    Unset(String),
    Base(String),
    History,
    Config(ConfigAction),
    Clear,
    Reset(ResetTarget),
    Quit,
}

/// Parses a trimmed REPL line into a structured [`Command`], or `Ok(None)` if it is an expression.
pub fn parse_command(line: &str) -> Result<Option<Command>, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let head = parts.next().unwrap_or("");
    let rest = parts.next().map(str::trim).unwrap_or("");
    let lower = head.to_ascii_lowercase();

    match lower.as_str() {
        "quit" | "exit" => Ok(Some(Command::Quit)),
        "clear" | "cls" => Ok(Some(Command::Clear)),
        "vars" | "var" => Ok(Some(Command::Vars)),
        "history" | "hist" => Ok(Some(Command::History)),
        "help" | "?" => {
            if rest.is_empty() {
                Ok(Some(Command::Help(None)))
            } else {
                Ok(Some(Command::Help(Some(rest.to_string()))))
            }
        }
        "mode" => {
            if rest.is_empty() {
                Ok(Some(Command::Mode(None)))
            } else {
                rest.parse::<AngleMode>()
                    .map(|m| Some(Command::Mode(Some(m))))
            }
        }
        "numeric" => {
            if rest.is_empty() {
                Ok(Some(Command::Numeric(None)))
            } else {
                rest.parse::<NumericMode>()
                    .map(|m| Some(Command::Numeric(Some(m))))
            }
        }
        "precision" | "prec" => {
            if rest.is_empty() {
                Ok(Some(Command::Precision(None)))
            } else {
                let n: usize = rest
                    .parse()
                    .map_err(|_| format!("invalid precision '{rest}' (expected 1..=200)"))?;
                validate_precision(n).map(|v| Some(Command::Precision(Some(v))))
            }
        }
        "format" | "fmt" => {
            if rest.is_empty() {
                Ok(Some(Command::Format(None)))
            } else {
                rest.parse::<NumberFormat>()
                    .map(|f| Some(Command::Format(Some(f))))
            }
        }
        "theme" => {
            if rest.is_empty() {
                Ok(Some(Command::Theme(None)))
            } else {
                rest.parse::<ThemeKind>()
                    .map(|t| Some(Command::Theme(Some(t))))
            }
        }
        "unset" => {
            if rest.is_empty() {
                Err("usage: unset <variable>".to_string())
            } else {
                Ok(Some(Command::Unset(rest.to_string())))
            }
        }
        "base" => {
            if rest.is_empty() {
                Err("usage: base <integer>".to_string())
            } else {
                Ok(Some(Command::Base(rest.to_string())))
            }
        }
        "config" => {
            let sub = rest.to_ascii_lowercase();
            match sub.as_str() {
                "" | "show" => Ok(Some(Command::Config(ConfigAction::Show))),
                "save" => Ok(Some(Command::Config(ConfigAction::Save))),
                "path" => Ok(Some(Command::Config(ConfigAction::Path))),
                other => Err(format!(
                    "unknown config action '{other}' (expected 'show', 'save', or 'path')"
                )),
            }
        }
        "reset" => {
            let target = rest.to_ascii_lowercase();
            match target.as_str() {
                "" | "all" => Ok(Some(Command::Reset(ResetTarget::All))),
                "vars" => Ok(Some(Command::Reset(ResetTarget::Vars))),
                "history" => Ok(Some(Command::Reset(ResetTarget::History))),
                "config" => Ok(Some(Command::Reset(ResetTarget::Config))),
                other => Err(format!(
                    "unknown reset target '{other}' (expected 'vars', 'history', 'config', or 'all')"
                )),
            }
        }
        _ => Ok(None),
    }
}

/// Renders help reference text for general usage or a specific topic.
#[must_use]
pub fn format_help_topic(topic: Option<&str>) -> String {
    let Some(raw) = topic else {
        return concat!(
            "Calcy 2.0 Interactive Reference\n",
            "\n",
            "Expressions:\n",
            "  Arithmetic:    2 + 3 * 4, 2^3^2, 5!, 17 % 5, -5^2\n",
            "  Complex:       (3 + 4i) * (1 - 2i), abs(3 + 4i), exp(i * pi)\n",
            "  Vectors:       [1, 2, 3] + [4, 5, 6], dot([1,2], [3,4]), cross([1,0,0], [0,1,0])\n",
            "  Matrices:      det([1, 2; 3, 4]), inv([4, 7; 2, 6]), eig([2, 1; 1, 2])\n",
            "  Statistics:    mean([2,4,4,4,5,5,7,9]), stddev(...), normal_cdf(1.96, 0, 1)\n",
            "  Calculus:      diff(x^3, x, 2), integrate(sin(x), x, 0, pi), solve(x^2 - 2, x, 1.5)\n",
            "  Units:         100 km to mi, 25 C to F, 1 atm to kPa, 2.4 GHz to MHz\n",
            "\n",
            "REPL Commands:\n",
            "  mode [rad|deg]                        Show or switch trig angle mode\n",
            "  numeric [standard|bigfloat|rational|complex]\n",
            "                                        Switch calculation precision/representation\n",
            "  precision [1..=200]                   Set display digits (up to 200 in bigfloat)\n",
            "  format [auto|fixed|scientific]        Set number formatting style\n",
            "  vars | unset <name> | clear           Inspect variables or clear screen\n",
            "  base <n> | history | config [show|save|path] | reset [vars|history|config|all]\n",
            "  help [functions|units|modes|matrix|stats|calculus|<fn>]\n",
            "  quit | exit\n",
        )
        .to_string();
    };

    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "units" | "unit" => format_units_help(),
        "modes" | "numeric" => concat!(
            "Numeric & Angle Modes:\n",
            "  standard : IEEE 754 f64 floating-point (fast hardware math, 1..=17 digits)\n",
            "  bigfloat : Arbitrary-precision decimals via astro-float (1..=200 digits)\n",
            "  rational : Exact arbitrary-size fractions (0.1 + 0.2 = 3/10)\n",
            "  complex  : Full complex plane evaluation (sqrt(-1) = i)\n",
            "  rad/deg  : Angle unit for trig & inverse trig (default: rad)\n",
        )
        .to_string(),
        "config" => concat!(
            "config [show|save|path]\n",
            "  show : Display current runtime configuration\n",
            "  save : Persist current settings to your TOML configuration file\n",
            "  path : Show the active configuration file path\n",
        )
        .to_string(),
        "matrix" | "matrices" | "vectors" => concat!(
            "Matrices & Vectors:\n",
            "  Syntax   : Vectors [1, 2, 3], Matrices [1, 2; 3, 4]\n",
            "  Ops      : A + B, A - B, A * B, A^n, A * v, k * A\n",
            "  Functions: det(A), inv(A), transpose(A), trace(A), eig(A),\n",
            "             dot(u, v), cross(u, v), norm(x), eye(n), zeros(r, c), ones(r, c)\n",
        )
        .to_string(),
        "stats" | "statistics" | "probability" => concat!(
            "Statistics & Probability:\n",
            "  Summary  : mean, median, mode, variance, pvariance, stddev, pstddev,\n",
            "             percentile(vec, p), summary(vec)\n",
            "  Dist     : normal_pdf(x, mu, sigma), normal_cdf(x, mu, sigma),\n",
            "             binomial_pmf(k, n, p), binomial_cdf(k, n, p)\n",
        )
        .to_string(),
        "calculus" => concat!(
            "Numerical Calculus (floating-point approximations):\n",
            "  diff(expr, var, x)          5-point numerical derivative\n",
            "  integrate(expr, var, a, b)  Adaptive Simpson definite integral\n",
            "  bisect(expr, var, a, b)     Bracketed root finder on [a, b]\n",
            "  newton(expr, var, x0)       Newton-Raphson root finder from x0\n",
            "  solve(expr, var, x0 [, b])  Root solver (Newton from x0, or bisection on [x0, b])\n",
            "  limit(expr, var, x0)        Two-sided numerical limit\n",
        )
        .to_string(),
        "functions" | "fn" => {
            let mut out = String::from("Built-in Functions:\n");
            for meta in calcy_core::FUNCTION_CATALOG {
                out.push_str(&format!("  {:<28} {}\n", meta.signature, meta.summary));
            }
            out.trim_end().to_string()
        }
        other => {
            if let Some(meta) = calcy_core::FUNCTION_CATALOG
                .iter()
                .find(|m| m.name.eq_ignore_ascii_case(other))
            {
                format!(
                    "{} [{}]\n  {}",
                    meta.signature,
                    meta.category.label(),
                    meta.summary
                )
            } else {
                format!(
                    "No help entry for '{other}'. Try 'help functions', 'help units', 'help matrix', 'help stats', or 'help calculus'."
                )
            }
        }
    }
}
