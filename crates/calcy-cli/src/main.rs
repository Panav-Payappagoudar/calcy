use calcy_cli::cli::{CliArgs, CliCommand, UpdateArgs};
use calcy_cli::repl::{COMMAND_NAMES, ExecutionOutcome, Session};
use calcy_cli::terminal::{colors_disabled, run_tui};
use calcy_cli::updater::{UpdateError, UpdateOptions, UpdateOutcome, run_update};
use calcy_common::{Settings, default_config_path, default_history_path};
use calcy_core::{FUNCTION_CATALOG, NumericMode, completion_unit_names};
use clap::Parser;
use rustyline::completion::{Completer, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::{ValidationContext, ValidationResult, Validator};
use rustyline::{Config, Editor, Helper};
use std::fs;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::path::Path;
use std::process::ExitCode;

struct CalcyHelper;

impl Helper for CalcyHelper {}
impl Hinter for CalcyHelper {
    type Hint = String;
}
impl Highlighter for CalcyHelper {}

impl Validator for CalcyHelper {
    fn validate(&self, ctx: &mut ValidationContext<'_>) -> rustyline::Result<ValidationResult> {
        let trimmed = ctx.input().trim_end();
        if trimmed.ends_with('\\') {
            Ok(ValidationResult::Incomplete)
        } else {
            Ok(ValidationResult::Valid(None))
        }
    }
}

impl Completer for CalcyHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &rustyline::Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let prefix_slice = &line[..pos];
        let start = prefix_slice
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .map_or(0, |i| i + 1);
        let word = &prefix_slice[start..];
        if word.is_empty() {
            return Ok((pos, Vec::new()));
        }

        let lower = word.to_ascii_lowercase();
        let mut matches = Vec::new();
        for cmd in COMMAND_NAMES {
            if cmd.starts_with(&lower) {
                matches.push(Pair {
                    display: (*cmd).to_string(),
                    replacement: (*cmd).to_string(),
                });
            }
        }
        for func in FUNCTION_CATALOG {
            if func.name.to_ascii_lowercase().starts_with(&lower) {
                matches.push(Pair {
                    display: func.signature.to_string(),
                    replacement: format!("{}(", func.name),
                });
            }
        }
        for c in calcy_core::constants::all() {
            if c.name.starts_with(&lower) {
                matches.push(Pair {
                    display: c.name.to_string(),
                    replacement: c.name.to_string(),
                });
            }
        }
        for unit in completion_unit_names() {
            if unit.to_ascii_lowercase().starts_with(&lower) {
                matches.push(Pair {
                    display: unit.to_string(),
                    replacement: unit.to_string(),
                });
            }
        }

        Ok((start, matches))
    }
}

fn main() -> ExitCode {
    let args = CliArgs::parse();

    if let Some(CliCommand::Update(update_args)) = args.command {
        return run_update_command(&update_args);
    }

    let (mut settings, config_path, mut warnings) = if args.no_config {
        (Settings::default(), None, Vec::new())
    } else {
        let path = args.config.clone().or_else(default_config_path);
        match path {
            Some(ref p) => {
                let (loaded, warns) = Settings::load_from_path(p);
                (loaded, Some(p.clone()), warns)
            }
            None => (Settings::default(), None, Vec::new()),
        }
    };

    if let Some(mode) = args.mode {
        settings.angle_mode = mode;
    }
    if let Some(numeric) = args.numeric {
        settings.numeric_mode = numeric;
    }
    if let Some(fmt) = args.format {
        settings.number_format = fmt;
    }
    if let Some(prec) = args.precision {
        if prec > calcy_core::MAX_STANDARD_PRECISION
            && settings.numeric_mode == NumericMode::Standard
        {
            settings.numeric_mode = NumericMode::BigFloat;
        }
        settings.precision = prec;
    }

    let history_path = if args.no_config {
        None
    } else {
        default_history_path()
    };

    let (mut session, startup_warnings) = Session::new(
        settings,
        config_path,
        history_path,
        args.no_config,
        !args.no_config,
    );
    warnings.extend(startup_warnings);

    for w in warnings {
        eprintln!("warning: {w}");
    }

    if args.tui {
        if let Err(err) = run_tui(&mut session) {
            eprintln!("error: failed to start TUI dashboard: {err}");
            return ExitCode::from(3);
        }
        return ExitCode::SUCCESS;
    }

    if let Some(ref script_path) = args.script {
        return run_script(&mut session, script_path);
    }

    if !args.input.is_empty() && !args.interactive {
        let joined = args.input.join(" ");
        if args.input.len() == 1
            && (looks_like_calc_script(&args.input[0]) || Path::new(&args.input[0]).is_file())
        {
            return run_script(&mut session, Path::new(&args.input[0]));
        }
        return run_one_shot(&mut session, &joined);
    }

    if !io::stdin().is_terminal() && !args.interactive {
        return run_piped_stdin(&mut session);
    }

    run_interactive_repl(&mut session, args.quiet)
}

fn looks_like_calc_script(arg: &str) -> bool {
    arg.ends_with(".calc")
}

fn run_one_shot(session: &mut Session, expr: &str) -> ExitCode {
    match session.execute_line(expr) {
        Ok(ExecutionOutcome::Value {
            formatted,
            unit,
            approx_hint,
            ..
        }) => {
            if let Some(conv) = unit {
                println!("{formatted} {}", conv.to_unit);
            } else if let Some(hint) = approx_hint {
                println!("{formatted} (~ {hint})");
            } else {
                println!("{formatted}");
            }
            ExitCode::SUCCESS
        }
        Ok(ExecutionOutcome::Message(msg)) => {
            if !msg.is_empty() {
                println!("{msg}");
            }
            ExitCode::SUCCESS
        }
        Ok(ExecutionOutcome::Clear | ExecutionOutcome::Exit) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(err.exit_code() as u8)
        }
    }
}

fn run_script(session: &mut Session, path: &Path) -> ExitCode {
    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("error: failed reading script '{}': {err}", path.display());
            return ExitCode::from(3);
        }
    };
    let clean = content.strip_prefix('\u{FEFF}').unwrap_or(&content);
    let mut pending = String::new();
    for (idx, line) in clean.lines().enumerate() {
        if let Some(code) = process_stream_line(session, line, &mut pending, idx + 1) {
            return code;
        }
    }
    if !pending.trim().is_empty()
        && let Some(code) = flush_stream_buffer(session, &pending, 0)
    {
        return code;
    }
    ExitCode::SUCCESS
}

fn run_piped_stdin(session: &mut Session) -> ExitCode {
    let mut raw = String::new();
    if let Err(err) = io::stdin().read_to_string(&mut raw) {
        eprintln!("error: failed reading stdin: {err}");
        return ExitCode::from(3);
    }
    let clean = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    let mut pending = String::new();
    for (idx, line) in clean.lines().enumerate() {
        if let Some(code) = process_stream_line(session, line, &mut pending, idx + 1) {
            return code;
        }
    }
    if !pending.trim().is_empty()
        && let Some(code) = flush_stream_buffer(session, &pending, 0)
    {
        return code;
    }
    ExitCode::SUCCESS
}

fn process_stream_line(
    session: &mut Session,
    line: &str,
    pending: &mut String,
    line_num: usize,
) -> Option<ExitCode> {
    let trimmed = line.trim();
    if trimmed.ends_with('\\') {
        pending.push_str(line);
        pending.push('\n');
        return None;
    }
    if pending.is_empty() {
        flush_stream_buffer(session, line, line_num)
    } else {
        pending.push_str(line);
        let full = std::mem::take(pending);
        flush_stream_buffer(session, &full, line_num)
    }
}

fn flush_stream_buffer(session: &mut Session, buffer: &str, line_num: usize) -> Option<ExitCode> {
    match session.execute_line(buffer) {
        Ok(ExecutionOutcome::Value {
            formatted,
            unit,
            approx_hint,
            ..
        }) => {
            let trimmed_cmd = buffer.trim().to_ascii_lowercase();
            // Assignment in scripts/stdin also prints cleanly like original calcy (`45`, `30`).
            let _ = trimmed_cmd;
            if let Some(conv) = unit {
                println!("{formatted} {}", conv.to_unit);
            } else if let Some(hint) = approx_hint {
                println!("{formatted} (~ {hint})");
            } else {
                println!("{formatted}");
            }
            None
        }
        Ok(ExecutionOutcome::Message(msg)) => {
            if !msg.is_empty()
                && !buffer.split_whitespace().next().is_some_and(|w| {
                    w.eq_ignore_ascii_case("mode")
                        || w.eq_ignore_ascii_case("precision")
                        || w.eq_ignore_ascii_case("numeric")
                        || w.eq_ignore_ascii_case("format")
                })
            {
                println!("{msg}");
            }
            None
        }
        Ok(ExecutionOutcome::Exit) => Some(ExitCode::SUCCESS),
        Ok(ExecutionOutcome::Clear) => None,
        Err(err) => {
            if line_num > 0 {
                eprintln!("error (line {line_num}): {err}");
            } else {
                eprintln!("error: {err}");
            }
            Some(ExitCode::from(err.exit_code() as u8))
        }
    }
}

fn run_interactive_repl(session: &mut Session, quiet: bool) -> ExitCode {
    if !quiet && session.settings.show_banner {
        println!(
            "Calcy {} [{} | {}] — type 'help' for commands, 'quit' to exit",
            env!("CARGO_PKG_VERSION"),
            session.format_angle_status(),
            session.settings.numeric_mode
        );
    }

    let cfg = Config::builder().auto_add_history(true).build();
    let mut editor = match Editor::with_config(cfg) {
        Ok(ed) => ed,
        Err(_) => return run_fallback_repl(session),
    };
    editor.set_helper(Some(CalcyHelper));

    if let Some(ref hist_path) = session.history_path {
        if let Some(parent) = hist_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = editor.load_history(hist_path);
    }

    let use_color = !colors_disabled() && io::stdout().is_terminal();

    loop {
        let prompt = format!(
            "calcy({}/{})> ",
            session.format_angle_status().to_ascii_lowercase(),
            session.settings.numeric_mode
        );
        match editor.readline(&prompt) {
            Ok(line) => {
                if handle_repl_line(session, &line, use_color) {
                    break;
                }
            }
            Err(ReadlineError::Interrupted) => {
                println!("^C");
            }
            Err(ReadlineError::Eof) => break,
            Err(err) => {
                eprintln!("readline error: {err}");
                break;
            }
        }
    }

    if let Some(ref hist_path) = session.history_path {
        let _ = editor.save_history(hist_path);
    }
    ExitCode::SUCCESS
}

fn run_fallback_repl(session: &mut Session) -> ExitCode {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut line = String::new();
    loop {
        print!(
            "calcy({}/{})> ",
            session.format_angle_status().to_ascii_lowercase(),
            session.settings.numeric_mode
        );
        let _ = stdout.flush();
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                if handle_repl_line(session, &line, false) {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    ExitCode::SUCCESS
}

fn handle_repl_line(session: &mut Session, line: &str, use_color: bool) -> bool {
    match session.execute_line(line) {
        Ok(ExecutionOutcome::Exit) => return true,
        Ok(ExecutionOutcome::Clear) => {
            print!("\x1B[2J\x1B[1;1H");
            let _ = io::stdout().flush();
        }
        Ok(ExecutionOutcome::Message(msg)) => {
            if !msg.is_empty() {
                println!("{msg}");
            }
        }
        Ok(ExecutionOutcome::Value {
            formatted,
            result,
            unit,
            approx_hint,
        }) => {
            let mut out = if let Some(u) = unit {
                format!("{formatted} {}", u.to_unit)
            } else if let Some(hint) = approx_hint {
                format!("{formatted} (~ {hint})")
            } else {
                formatted
            };
            if result.is_exact {
                out.push_str("  [exact]");
            }
            if use_color {
                println!("\x1b[32m= {out}\x1b[0m");
            } else {
                println!("= {out}");
            }
        }
        Err(err) => {
            if use_color {
                eprintln!("\x1b[31merror: {err}\x1b[0m");
            } else {
                eprintln!("error: {err}");
            }
        }
    }
    false
}

fn run_update_command(args: &UpdateArgs) -> ExitCode {
    let opts = UpdateOptions {
        check_only: args.check,
        force: args.force,
        target_tag: args.tag.clone(),
        api_base_url: None,
    };

    match run_update(&opts) {
        Ok(UpdateOutcome::AlreadyUpToDate { current, latest }) => {
            println!("Calcy v{current} is already up to date (latest: v{latest}).");
            ExitCode::SUCCESS
        }
        Ok(UpdateOutcome::UpdateAvailable { current, latest }) => {
            println!("Update available: v{current} -> v{latest}. Run `calcy update` to install.");
            ExitCode::SUCCESS
        }
        Ok(UpdateOutcome::Updated {
            previous,
            current,
            asset,
        }) => {
            println!("Updated Calcy v{previous} -> v{current} from verified release '{asset}'.");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("update failed: {err}");
            let code = match err {
                UpdateError::UnsupportedPlatform(_) => 2,
                _ => 1,
            };
            ExitCode::from(code)
        }
    }
}
