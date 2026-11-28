use calcy::config::Settings;
use calcy::repl::history::HistoryLog;
use calcy::repl::session::{ExecutionOutcome, Session};
use calcy::terminal::formatting::{FormatOptions, NumberFormat, format_number};
use calcy::units::{UnitCategory, UnitError, convert_value};
use calcy::{AngleMode, EngineError, Environment, evaluate, evaluate_stateless, lex, parse};
use proptest::prelude::*;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_calcy")
}

fn new_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "calcy_test_{name}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn formats_numbers_across_modes_and_edge_cases() {
    assert_eq!(
        format_number(
            0.1 + 0.2,
            FormatOptions {
                precision: 12,
                format: NumberFormat::Auto,
            }
        ),
        "0.3"
    );
    assert_eq!(
        format_number(
            -0.0,
            FormatOptions {
                precision: 12,
                format: NumberFormat::Auto,
            }
        ),
        "0"
    );
    assert_eq!(
        format_number(
            -1e-12,
            FormatOptions {
                precision: 2,
                format: NumberFormat::Fixed,
            }
        ),
        "0.00"
    );
    assert_eq!(
        format_number(
            3.1,
            FormatOptions {
                precision: 4,
                format: NumberFormat::Fixed,
            }
        ),
        "3.1000"
    );
    assert_eq!(
        format_number(
            12_345.0,
            FormatOptions {
                precision: 5,
                format: NumberFormat::Scientific,
            }
        ),
        "1.2345e4"
    );
    assert_eq!(
        format_number(
            1e15,
            FormatOptions {
                precision: 12,
                format: NumberFormat::Auto,
            }
        ),
        "1e15"
    );
    assert_eq!(
        format_number(f64::INFINITY, FormatOptions::default()),
        "inf"
    );
    assert_eq!(
        format_number(f64::NEG_INFINITY, FormatOptions::default()),
        "-inf"
    );
    assert_eq!(format_number(f64::NAN, FormatOptions::default()), "nan");
    assert_eq!(
        format_number(
            123.0,
            FormatOptions {
                precision: 1,
                format: NumberFormat::Auto,
            }
        ),
        "100"
    );
    assert_eq!(
        format_number(
            0.000_45,
            FormatOptions {
                precision: 12,
                format: NumberFormat::Auto,
            }
        ),
        "0.00045"
    );
}

#[test]
fn converts_units_across_all_eight_categories() {
    let mut env = Environment::new(AngleMode::Rad);

    // Length
    let len = calcy::try_convert("10 km to miles", &mut env)
        .unwrap()
        .unwrap();
    assert_eq!(len.category, UnitCategory::Length);
    assert!((len.value - 6.213_711_922_373_34).abs() < 1e-9);

    // Weight
    let wt = calcy::try_convert("100 kg to lbs", &mut env)
        .unwrap()
        .unwrap();
    assert_eq!(wt.category, UnitCategory::Weight);
    assert!((wt.value - 220.462_262_184_877_57).abs() < 1e-9);

    // Temperature
    let c_to_f = calcy::try_convert("25 celsius to fahrenheit", &mut env)
        .unwrap()
        .unwrap();
    assert_eq!(c_to_f.category, UnitCategory::Temperature);
    assert_eq!(c_to_f.value, 77.0);
    assert_eq!(convert_value(-40.0, "c", "f").unwrap().value, -40.0);
    assert!(matches!(
        convert_value(-300.0, "c", "k"),
        Err(UnitError::DomainError(_))
    ));

    // Time
    let tm = convert_value(2.5, "hours", "min").unwrap();
    assert_eq!(tm.category, UnitCategory::Time);
    assert_eq!(tm.value, 150.0);

    // Speed
    let spd = convert_value(36.0, "km/h", "m/s").unwrap();
    assert_eq!(spd.category, UnitCategory::Speed);
    assert!((spd.value - 10.0).abs() < 1e-12);

    // Area (including attached suffixes)
    let area = calcy::try_convert("10m2 to cm2", &mut env)
        .unwrap()
        .unwrap();
    assert_eq!(area.category, UnitCategory::Area);
    assert_eq!(area.value, 100_000.0);

    // Volume
    let vol = calcy::try_convert("2 gal to l", &mut env).unwrap().unwrap();
    assert_eq!(vol.category, UnitCategory::Volume);
    assert!((vol.value - 7.570_823_568).abs() < 1e-9);

    // Data storage (SI decimal vs IEC binary)
    let data_si = calcy::try_convert("1 gb to mb", &mut env).unwrap().unwrap();
    assert_eq!(data_si.category, UnitCategory::DataStorage);
    assert_eq!(data_si.value, 1000.0);

    let data_iec = calcy::try_convert("1 gib to mib", &mut env)
        .unwrap()
        .unwrap();
    assert_eq!(data_iec.value, 1024.0);

    // Attached scientific unit expression `1e3m to km`
    let attached = calcy::try_convert("1e3m to km", &mut env).unwrap().unwrap();
    assert_eq!(attached.value, 1.0);
}

#[test]
fn rejects_ambiguous_and_incompatible_units() {
    assert!(matches!(
        convert_value(1.0, "ton", "kg"),
        Err(UnitError::AmbiguousUnit { .. })
    ));
    assert!(matches!(
        convert_value(8.0, "b", "byte"),
        Err(UnitError::AmbiguousUnit { .. })
    ));
    assert!(matches!(
        convert_value(10.0, "km", "kg"),
        Err(UnitError::IncompatibleCategories { .. })
    ));
    let mut env = Environment::new(AngleMode::Rad);
    assert!(matches!(
        calcy::try_convert("2 * 5 -> miles", &mut env),
        Some(Err(UnitError::InvalidSyntax(_)))
    ));
}

#[test]
fn loads_saves_and_recovers_config_and_bounded_history() {
    let dir = new_temp_dir("config");
    let cfg_path = dir.join("config.toml");

    let custom = Settings {
        angle_mode: AngleMode::Deg,
        precision: 8,
        number_format: NumberFormat::Fixed,
        history_size: 50,
        show_banner: false,
        startup_expressions: vec!["tax = 0.08".to_string()],
        ..Settings::default()
    };
    custom.save_to_path(&cfg_path).unwrap();

    let (loaded, warnings) = Settings::load_from_path(&cfg_path);
    assert!(warnings.is_empty());
    assert_eq!(loaded, custom);

    // Malformed TOML falls back safely with warning
    fs::write(&cfg_path, "precision = [invalid").unwrap();
    let (fallback, warn) = Settings::load_from_path(&cfg_path);
    assert_eq!(fallback, Settings::default());
    assert!(!warn.is_empty());

    // Bounded history evicts oldest entries
    let mut log = HistoryLog::new(2);
    log.push("1+1", "2", false);
    log.push("2+2", "4", false);
    log.push("3+3", "6", false);
    assert_eq!(log.entries().len(), 2);
    assert_eq!(log.entries()[0].expression, "2+2");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn repl_session_handles_commands_variables_and_multiline() {
    let dir = new_temp_dir("session");
    let cfg_path = dir.join("config.toml");
    let (mut session, _) = Session::new(
        Settings::default(),
        Some(cfg_path.clone()),
        None,
        true,
        false,
    );

    assert!(matches!(
        session.execute_line("mode DEG").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("DEG")
    ));
    assert_eq!(
        session.execute_line("sin(30)").unwrap(),
        ExecutionOutcome::Value {
            formatted: "0.5".to_string(),
            raw: 0.5,
            unit: None,
        }
    );
    assert_eq!(
        session.execute_line("x = 100").unwrap(),
        ExecutionOutcome::Value {
            formatted: "100".to_string(),
            raw: 100.0,
            unit: None,
        }
    );
    assert_eq!(
        session.execute_line("ans + x / 4").unwrap(),
        ExecutionOutcome::Value {
            formatted: "125".to_string(),
            raw: 125.0,
            unit: None,
        }
    );
    assert_eq!(
        session.execute_line("(2 + 3) * \\\n (4 + 5)").unwrap(),
        ExecutionOutcome::Value {
            formatted: "45".to_string(),
            raw: 45.0,
            unit: None,
        }
    );

    assert!(matches!(
        session.execute_line("vars").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("x = 100") && m.contains("ans = 45")
    ));
    assert!(matches!(
        session.execute_line("help sin").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("sin(x)")
    ));
    assert!(matches!(
        session.execute_line("help config").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("config [show|save|path]")
    ));
    assert!(matches!(
        session.execute_line("base 255").unwrap(),
        ExecutionOutcome::Message(m)
            if m.contains("dec: 255") && m.contains("hex: 0xff") && m.contains("oct: 0o377") && m.contains("bin: 0b11111111")
    ));
    assert!(matches!(
        session.execute_line("config save").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("Configuration saved")
    ));
    assert!(cfg_path.exists());
    let (saved_cfg, warnings) = Settings::load_from_path(&cfg_path);
    assert!(warnings.is_empty());
    assert_eq!(saved_cfg.angle_mode, AngleMode::Deg);

    assert!(matches!(
        session.execute_line("unset x").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("Removed variable 'x'")
    ));
    assert!(session.execute_line("x").is_err());

    assert_eq!(
        session
            .execute_line("(2 + 3) * \\ # first term\n (4 + 5) # second term")
            .unwrap(),
        ExecutionOutcome::Value {
            formatted: "45".to_string(),
            raw: 45.0,
            unit: None,
        }
    );

    assert!(matches!(
        session.execute_line("reset config").unwrap(),
        ExecutionOutcome::Message(_)
    ));
    assert!(cfg_path.exists());
    assert_eq!(
        session.execute_line("quit").unwrap(),
        ExecutionOutcome::Exit
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_one_shot_flags_and_exit_codes() {
    let ok = Command::new(bin_path())
        .args(["--no-config", "25 * 4 + sqrt(144)"])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&ok.stdout).trim(), "112");

    let deg = Command::new(bin_path())
        .args(["--no-config", "--mode", "deg", "sin(30)"])
        .output()
        .unwrap();
    assert_eq!(deg.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&deg.stdout).trim(), "0.5");

    let neg = Command::new(bin_path())
        .args(["--no-config", "-5 + 10"])
        .output()
        .unwrap();
    assert_eq!(neg.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&neg.stdout).trim(), "5");

    let prec = Command::new(bin_path())
        .args([
            "--no-config",
            "--format",
            "fixed",
            "--precision",
            "4",
            "sqrt(2)",
        ])
        .output()
        .unwrap();
    assert_eq!(prec.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&prec.stdout).trim(), "1.4142");

    let div0 = Command::new(bin_path())
        .args(["--no-config", "10 / 0"])
        .output()
        .unwrap();
    assert_eq!(div0.status.code(), Some(1));
    assert!(div0.stdout.is_empty());
    assert!(String::from_utf8_lossy(&div0.stderr).contains("division by zero"));

    let syntax = Command::new(bin_path())
        .args(["--no-config", "(2 + 3"])
        .output()
        .unwrap();
    assert_eq!(syntax.status.code(), Some(2));
    assert!(syntax.stdout.is_empty());

    let missing_script = Command::new(bin_path())
        .args(["--no-config", "nonexistent_script.calc"])
        .output()
        .unwrap();
    assert_eq!(missing_script.status.code(), Some(3));
}

#[test]
fn cli_piped_stdin_and_script_execution() {
    let mut child = Command::new(bin_path())
        .args(["--no-config"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(stdin, "# piped session").unwrap();
        writeln!(stdin, "mode deg").unwrap();
        writeln!(stdin, "x = 30").unwrap();
        writeln!(stdin, "sin(x)").unwrap();
        writeln!(stdin, "ans * 10").unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let lines: Vec<&str> = std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .collect();
    assert_eq!(lines, vec!["30", "0.5", "5"]);

    let dir = new_temp_dir("script");
    let script_path = dir.join("demo.calc");
    fs::write(
        &script_path,
        "# Calcy script\nmode deg\nprecision 6\na = 45\ntan(a)\n10 km to miles\n",
    )
    .unwrap();

    let script_out = Command::new(bin_path())
        .arg("--no-config")
        .arg(&script_path)
        .output()
        .unwrap();
    assert_eq!(script_out.status.code(), Some(0));
    let script_lines: Vec<&str> = std::str::from_utf8(&script_out.stdout)
        .unwrap()
        .lines()
        .collect();
    assert_eq!(script_lines, vec!["45", "1", "6.21371"]);

    // Regression: Windows PowerShell / editors may prepend UTF-8 BOM (`\u{FEFF}`) to stdin and scripts.
    let mut bom_child = Command::new(bin_path())
        .args(["--no-config"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = bom_child.stdin.as_mut().unwrap();
        stdin.write_all("\u{FEFF}25 * 4\n".as_bytes()).unwrap();
    }
    let bom_out = bom_child.wait_with_output().unwrap();
    assert_eq!(bom_out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&bom_out.stdout).trim(), "100");

    let _ = fs::remove_dir_all(&dir);
}

proptest! {
    #[test]
    fn lexer_and_parser_never_panic_on_arbitrary_input(s in "\\PC{0,128}") {
        let _ = lex(&s);
        let _ = parse(&s);
        let _ = evaluate_stateless(&s, AngleMode::Rad);
    }

    #[test]
    fn trig_pythagorean_identity_holds(x in -1e4f64..1e4f64) {
        let mut env = Environment::new(AngleMode::Rad);
        env.set_variable("x", x).unwrap();
        let res = evaluate("sin(x)^2 + cos(x)^2", &mut env).unwrap();
        prop_assert!((res - 1.0).abs() < 1e-12);
    }

    #[test]
    fn unit_conversion_roundtrip_holds(val in 1e-3f64..1e6f64) {
        let miles = convert_value(val, "km", "miles").unwrap().value;
        let back = convert_value(miles, "miles", "km").unwrap().value;
        prop_assert!((back - val).abs() / val < 1e-12);
    }

    #[test]
    fn caret_diagnostic_never_panics_on_syntax_errors(s in "[\\x20-\\x7e]{1,64}") {
        if let Err(err @ (EngineError::Lex { .. } | EngineError::Parse { .. })) = parse(&s) {
            let formatted = err.format_with_source(&s);
            prop_assert!(formatted.contains("error:"));
        }
    }
}
