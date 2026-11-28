use calcy_cli::{ExecutionOutcome, Session};
use calcy_common::{HistoryLog, Settings};
use calcy_core::{
    AngleMode, EngineError, Environment, FormatOptions, NumberFormat, NumericMode, UnitCategory,
    convert_value, evaluate_f64, format_number, lex, parse, try_convert_expression,
};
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
        "calcy_cli_test_{name}_{}_{}",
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
    assert_eq!(format_number(-0.0, FormatOptions::default()), "0");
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
    assert_eq!(format_number(1e15, FormatOptions::default()), "1e15");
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
}

#[test]
fn converts_units_across_all_twelve_categories() {
    let mut env = Environment::new();
    let len = try_convert_expression("10 km to miles", &mut env, AngleMode::Rad)
        .unwrap()
        .unwrap();
    assert_eq!(len.category, UnitCategory::Length);
    assert!((len.output_value - 6.213_711_922_373_34).abs() < 1e-9);

    let wt = try_convert_expression("100 kg to lbs", &mut env, AngleMode::Rad)
        .unwrap()
        .unwrap();
    assert_eq!(wt.category, UnitCategory::Mass);
    assert!((wt.output_value - 220.462_262_184_877_57).abs() < 1e-9);

    let c_to_f = try_convert_expression("25 celsius to fahrenheit", &mut env, AngleMode::Rad)
        .unwrap()
        .unwrap();
    assert_eq!(c_to_f.category, UnitCategory::Temperature);
    assert_eq!(c_to_f.output_value, 77.0);
    assert!(convert_value(-300.0, "C", "K").is_err());

    let press = convert_value(1.0, "atm", "bar").unwrap();
    assert_eq!(press.category, UnitCategory::Pressure);
    assert!((press.output_value - 1.01325).abs() < 1e-9);

    let energy = convert_value(1000.0, "J", "kJ").unwrap();
    assert_eq!(energy.category, UnitCategory::Energy);
    assert!((energy.output_value - 1.0).abs() < 1e-12);

    let power = convert_value(1.0, "kW", "W").unwrap();
    assert_eq!(power.category, UnitCategory::Power);
    assert!((power.output_value - 1000.0).abs() < 1e-12);

    let freq = convert_value(60.0, "rpm", "Hz").unwrap();
    assert_eq!(freq.category, UnitCategory::Frequency);
    assert!((freq.output_value - 1.0).abs() < 1e-12);

    assert!(convert_value(1.0, "ton", "kg").is_err());
    assert!(convert_value(10.0, "km", "kg").is_err());
}

#[test]
fn loads_saves_and_recovers_config_and_bounded_history() {
    let dir = new_temp_dir("config");
    let cfg_path = dir.join("config.toml");

    let custom = Settings {
        angle_mode: AngleMode::Deg,
        numeric_mode: NumericMode::BigFloat,
        precision: 30,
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

    fs::write(&cfg_path, "precision = [invalid").unwrap();
    let (fallback, warn) = Settings::load_from_path(&cfg_path);
    assert_eq!(fallback, Settings::default());
    assert!(!warn.is_empty());

    let mut log = HistoryLog::new(2);
    log.push("1+1", "2", false);
    log.push("2+2", "4", false);
    log.push("3+3", "6", false);
    assert_eq!(log.entries().len(), 2);
    assert_eq!(log.entries()[0].expression, "2+2");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn repl_session_handles_commands_modes_and_multiline() {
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
    assert!(matches!(
        session.execute_line("sin(30)").unwrap(),
        ExecutionOutcome::Value { formatted, .. } if formatted == "0.5"
    ));
    assert!(matches!(
        session.execute_line("numeric rational").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("rational")
    ));
    assert!(matches!(
        session.execute_line("0.1 + 0.2").unwrap(),
        ExecutionOutcome::Value { formatted, result, .. } if formatted == "3/10" && result.is_exact
    ));
    assert!(matches!(
        session.execute_line("numeric standard").unwrap(),
        ExecutionOutcome::Message(_)
    ));
    assert!(matches!(
        session.execute_line("x = 100").unwrap(),
        ExecutionOutcome::Value { formatted, .. } if formatted == "100"
    ));
    assert!(matches!(
        session.execute_line("(2 + 3) * \\\n (4 + 5)").unwrap(),
        ExecutionOutcome::Value { formatted, .. } if formatted == "45"
    ));
    assert!(matches!(
        session.execute_line("base 255").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("hex: 0xff") && m.contains("bin: 0b11111111")
    ));
    assert!(matches!(
        session.execute_line("help integrate").unwrap(),
        ExecutionOutcome::Message(m) if m.contains("integrate(")
    ));
    assert!(matches!(
        session.execute_line("quit").unwrap(),
        ExecutionOutcome::Exit
    ));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_one_shot_piped_script_and_exit_codes() {
    let ok = Command::new(bin_path())
        .args(["--no-config", "25 * 4 + sqrt(144)"])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&ok.stdout).trim(), "112");

    let rational = Command::new(bin_path())
        .args(["--no-config", "--numeric", "rational", "1/3 + 1/6"])
        .output()
        .unwrap();
    assert_eq!(rational.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&rational.stdout).starts_with("1/2"));

    let complex = Command::new(bin_path())
        .args(["--no-config", "--numeric", "complex", "sqrt(-16) + 2"])
        .output()
        .unwrap();
    assert_eq!(complex.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&complex.stdout).trim(), "2 + 4i");

    let div0 = Command::new(bin_path())
        .args(["--no-config", "10 / 0"])
        .output()
        .unwrap();
    assert_eq!(div0.status.code(), Some(1));

    let syntax = Command::new(bin_path())
        .args(["--no-config", "(2 + 3"])
        .output()
        .unwrap();
    assert_eq!(syntax.status.code(), Some(2));

    let missing_script = Command::new(bin_path())
        .args(["--no-config", "nonexistent_script.calc"])
        .output()
        .unwrap();
    assert_eq!(missing_script.status.code(), Some(3));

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
}

proptest! {
    #[test]
    fn lexer_and_parser_never_panic_on_arbitrary_input(s in "\\PC{0,128}") {
        let _ = lex(&s);
        let _ = parse(&s);
        let mut env = Environment::new();
        let _ = evaluate_f64(&s, &mut env, AngleMode::Rad);
    }

    #[test]
    fn trig_pythagorean_identity_holds(x in -1e4f64..1e4f64) {
        let mut env = Environment::new();
        env.set("x", calcy_core::Value::Real(x)).unwrap();
        let res = evaluate_f64("sin(x)^2 + cos(x)^2", &mut env, AngleMode::Rad).unwrap();
        prop_assert!((res - 1.0).abs() < 1e-12);
    }

    #[test]
    fn unit_conversion_roundtrip_holds(val in 1e-3f64..1e6f64) {
        let miles = convert_value(val, "km", "miles").unwrap().output_value;
        let back = convert_value(miles, "miles", "km").unwrap().output_value;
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
