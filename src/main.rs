use calcy::cli::{CliArgs, CliCommand, UpdateArgs};
use calcy::config::{Settings, default_config_path, default_history_path};
use calcy::repl::session::{ExecutionOutcome, Session, SessionError, strip_inline_comment};
use calcy::updater::{UpdateError, UpdateOptions, UpdateOutcome, run_update};
use clap::Parser;
use std::fs;
use std::io::{self, BufRead, IsTerminal};
use std::path::Path;
use std::process::ExitCode;

const EXIT_OK: u8 = 0;
const EXIT_EVAL_ERROR: u8 = 1;
const EXIT_SYNTAX_ERROR: u8 = 2;
const EXIT_IO_ERROR: u8 = 3;

fn main() -> ExitCode {
    let args = CliArgs::parse();

    if let Some(CliCommand::Update(update_args)) = args.command {
        return ExitCode::from(run_update_command(&update_args));
    }

    let (mut settings, config_path, mut warnings) = load_settings(&args);
    if let Some(mode) = args.mode {
        settings.angle_mode = mode;
    }
    if let Some(precision) = args.precision {
        settings.precision = precision;
    }
    if let Some(format) = args.format {
        settings.number_format = format;
    }

    let history_path = if args.no_config {
        None
    } else {
        default_history_path()
    };

    let script_path = resolve_script_path(&args);
    let stdin_is_tty = io::stdin().is_terminal();
    let stdout_is_tty = io::stdout().is_terminal();

    let interactive_mode = args.tui
        || args.interactive
        || (script_path.is_none() && args.input.is_empty() && stdin_is_tty);

    let (mut session, startup_warnings) = Session::new(
        settings,
        config_path,
        history_path,
        interactive_mode,
        args.quiet,
    );
    warnings.extend(startup_warnings);

    for warning in warnings {
        eprintln!("warning: {warning}");
    }

    if args.tui {
        if !stdin_is_tty || !stdout_is_tty {
            eprintln!("error: --tui requires an interactive terminal for stdin and stdout");
            return ExitCode::from(EXIT_IO_ERROR);
        }
        return match calcy::terminal::run_tui(&mut session) {
            Ok(()) => ExitCode::from(EXIT_OK),
            Err(err) => {
                eprintln!("error: TUI failure: {err}");
                ExitCode::from(EXIT_IO_ERROR)
            }
        };
    }

    if let Some(path) = script_path {
        return ExitCode::from(run_script(&path, &mut session));
    }

    if !args.input.is_empty() {
        if let Some(unknown_flag) = args.input.iter().find(|arg| {
            arg.strip_prefix("--")
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()))
        }) {
            eprintln!("error: unexpected argument '{unknown_flag}'");
            return ExitCode::from(EXIT_SYNTAX_ERROR);
        }
        let joined = args.input.join(" ");
        return ExitCode::from(run_single_line(&joined, &mut session));
    }

    if !stdin_is_tty && !args.interactive {
        return ExitCode::from(run_piped_stdin(&mut session));
    }

    match session.run_repl() {
        Ok(()) => ExitCode::from(EXIT_OK),
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(EXIT_IO_ERROR)
        }
    }
}

fn load_settings(args: &CliArgs) -> (Settings, Option<std::path::PathBuf>, Vec<String>) {
    if args.no_config {
        return (Settings::default(), None, Vec::new());
    }

    if let Some(ref custom) = args.config {
        if !custom.exists() {
            return (
                Settings::default(),
                Some(custom.clone()),
                vec![format!(
                    "config file '{}' not found; using defaults",
                    custom.display()
                )],
            );
        }
        let (settings, warnings) = Settings::load_from_path(custom);
        return (settings, Some(custom.clone()), warnings);
    }

    let default_path = default_config_path();
    let (settings, warnings) = default_path.as_deref().map_or_else(
        || (Settings::default(), Vec::new()),
        Settings::load_from_path,
    );
    (settings, default_path, warnings)
}

fn resolve_script_path(args: &CliArgs) -> Option<std::path::PathBuf> {
    if let Some(ref script) = args.script {
        return Some(script.clone());
    }
    if args.input.len() == 1 {
        let candidate = Path::new(&args.input[0]);
        if candidate
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("calc"))
            || candidate.is_file()
        {
            return Some(candidate.to_path_buf());
        }
    }
    None
}

fn run_single_line(expr: &str, session: &mut Session) -> u8 {
    match session.execute_line_detailed(expr) {
        Ok(outcome) => {
            emit_noninteractive_outcome(outcome);
            EXIT_OK
        }
        Err(err) => {
            eprintln!("{}", err.message);
            exit_code_for_error(&err)
        }
    }
}

fn run_piped_stdin(session: &mut Session) -> u8 {
    let stdin = io::stdin();
    let reader = stdin.lock();
    run_line_stream(reader, None, session)
}

fn run_script(path: &Path, session: &mut Session) -> u8 {
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(err) => {
            eprintln!("error: could not open script '{}': {err}", path.display());
            return EXIT_IO_ERROR;
        }
    };
    let reader = io::BufReader::new(file);
    run_line_stream(reader, Some(path), session)
}

fn run_line_stream<R: BufRead>(reader: R, source_path: Option<&Path>, session: &mut Session) -> u8 {
    let mut pending = String::new();
    let mut start_line = 1usize;

    for (idx, line_res) in reader.lines().enumerate() {
        let line_no = idx + 1;
        let line = match line_res {
            Ok(l) => {
                if line_no == 1 {
                    l.strip_prefix('\u{FEFF}').unwrap_or(&l).to_string()
                } else {
                    l
                }
            }
            Err(err) => {
                eprintln!("error: failed reading input at line {line_no}: {err}");
                return EXIT_IO_ERROR;
            }
        };

        if pending.is_empty() {
            start_line = line_no;
        } else {
            pending.push('\n');
        }
        pending.push_str(&line);

        let trimmed = strip_inline_comment(&line).trim_end_matches([' ', '\t', '\r']);
        if trimmed.ends_with('\\') {
            continue;
        }

        match session.execute_line_detailed(&pending) {
            Ok(ExecutionOutcome::Exit) => return EXIT_OK,
            Ok(outcome) => emit_noninteractive_outcome(outcome),
            Err(err) => {
                match source_path {
                    Some(p) => eprintln!("{}:{start_line}: {}", p.display(), err.message),
                    None => eprintln!("line {start_line}: {}", err.message),
                }
                return exit_code_for_error(&err);
            }
        }
        pending.clear();
    }

    if !pending.trim().is_empty() {
        match session.execute_line_detailed(&pending) {
            Ok(ExecutionOutcome::Exit) => return EXIT_OK,
            Ok(outcome) => emit_noninteractive_outcome(outcome),
            Err(err) => {
                match source_path {
                    Some(p) => eprintln!("{}:{start_line}: {}", p.display(), err.message),
                    None => eprintln!("line {start_line}: {}", err.message),
                }
                return exit_code_for_error(&err);
            }
        }
    }

    EXIT_OK
}

fn emit_noninteractive_outcome(outcome: ExecutionOutcome) {
    match outcome {
        ExecutionOutcome::Value { formatted, .. } => println!("{formatted}"),
        ExecutionOutcome::Message(msg) => println!("{msg}"),
        ExecutionOutcome::ClearScreen
        | ExecutionOutcome::LaunchTui
        | ExecutionOutcome::Exit
        | ExecutionOutcome::Silent => {}
    }
}

const fn exit_code_for_error(err: &SessionError) -> u8 {
    if err.is_syntax {
        EXIT_SYNTAX_ERROR
    } else {
        EXIT_EVAL_ERROR
    }
}

fn run_update_command(args: &UpdateArgs) -> u8 {
    let opts = UpdateOptions {
        check_only: args.check,
        force: args.force,
        target_tag: args.tag.clone(),
        api_base_url: None,
    };

    match run_update(&opts) {
        Ok(UpdateOutcome::AlreadyUpToDate { current, latest }) => {
            println!("calcy is already up to date (v{current}, latest v{latest}).");
            EXIT_OK
        }
        Ok(UpdateOutcome::UpdateAvailable { current, latest }) => {
            println!("Update available: v{current} -> v{latest} (run `calcy update` to install).");
            EXIT_OK
        }
        Ok(UpdateOutcome::Updated {
            previous,
            current,
            asset,
        }) => {
            println!("Updated calcy from v{previous} to v{current} ({asset}).");
            EXIT_OK
        }
        Err(err @ UpdateError::Http(_)) | Err(err @ UpdateError::Replace(_)) => {
            eprintln!("error: {err}");
            EXIT_IO_ERROR
        }
        Err(err) => {
            eprintln!("error: {err}");
            EXIT_EVAL_ERROR
        }
    }
}
