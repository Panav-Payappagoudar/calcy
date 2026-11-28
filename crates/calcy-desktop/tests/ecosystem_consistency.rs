use calcy_android::AndroidController;
use calcy_cli::{ExecutionOutcome, Session};
use calcy_common::Settings;
use calcy_core::{
    AngleMode, Environment, EvalConfig, FormatOptions, NumericMode, evaluate, format_value,
    try_convert_expression,
};
use calcy_desktop::DesktopController;

#[test]
fn cli_desktop_and_android_produce_identical_outputs_across_modes() {
    let cases = [
        (AngleMode::Rad, NumericMode::Standard, 12, "2 + 3 * 4"),
        (AngleMode::Rad, NumericMode::Standard, 12, "-5^2 + 2^3^2"),
        (
            AngleMode::Deg,
            NumericMode::Standard,
            12,
            "sin(30) + cos(60)",
        ),
        (AngleMode::Rad, NumericMode::Rational, 12, "0.1 + 0.2 + 1/5"),
        (
            AngleMode::Rad,
            NumericMode::Complex,
            12,
            "(3 + 4i) / (1 - 2i)",
        ),
        (AngleMode::Rad, NumericMode::Complex, 12, "sqrt(-16) + 2"),
        (AngleMode::Rad, NumericMode::BigFloat, 40, "sqrt(2)"),
        (
            AngleMode::Rad,
            NumericMode::Standard,
            12,
            "det([4, 7; 2, 6])",
        ),
        (
            AngleMode::Rad,
            NumericMode::Standard,
            12,
            "mean([2, 4, 4, 4, 5, 5, 7, 9])",
        ),
        (
            AngleMode::Rad,
            NumericMode::Standard,
            12,
            "normal_cdf(1.96, 0, 1)",
        ),
        (
            AngleMode::Rad,
            NumericMode::Standard,
            12,
            "integrate(sin(x), x, 0, pi)",
        ),
        (AngleMode::Rad, NumericMode::Standard, 12, "100 C to F"),
        (AngleMode::Rad, NumericMode::Standard, 12, "1 atm to kPa"),
    ];

    for (angle, numeric, precision, expr) in cases {
        // 1. Direct calcy-core evaluation
        let mut core_env = Environment::new();
        let opts = FormatOptions {
            precision,
            ..FormatOptions::default()
        };
        let core_text =
            if let Some(conv) = try_convert_expression(expr, &mut core_env, angle).unwrap() {
                format!(
                    "{} {}",
                    calcy_core::format_number(conv.output_value, opts),
                    conv.to_unit
                )
            } else {
                let res = evaluate(
                    expr,
                    &mut core_env,
                    EvalConfig {
                        angle_mode: angle,
                        numeric_mode: numeric,
                        precision,
                    },
                )
                .unwrap();
                format_value(&res.value, opts)
            };

        // 2. Calcy CLI Session
        let cli_settings = Settings {
            angle_mode: angle,
            numeric_mode: numeric,
            precision,
            ..Settings::default()
        };
        let (mut cli, _) = Session::new(cli_settings, None, None, true, false);
        let cli_text = match cli.execute_line(expr).unwrap() {
            ExecutionOutcome::Value {
                formatted, unit, ..
            } => match unit {
                Some(u) => format!("{formatted} {}", u.to_unit),
                None => formatted,
            },
            other => panic!("expected Value from CLI for '{expr}', got {other:?}"),
        };

        // 3. Calcy Desktop Controller
        let mut desktop = DesktopController::default();
        desktop.settings.angle_mode = angle;
        desktop.set_numeric_mode(numeric);
        desktop.set_precision(precision);
        let desktop_text = desktop.evaluate_expression(expr).unwrap();

        // 4. Calcy Android Controller
        let mut android = AndroidController::default();
        android.settings.angle_mode = angle;
        android.set_numeric_mode(numeric);
        android.set_precision(precision);
        let android_text = android.evaluate_expression(expr).unwrap();

        assert_eq!(cli_text, core_text, "CLI mismatch on '{expr}'");
        assert_eq!(desktop_text, core_text, "Desktop mismatch on '{expr}'");
        assert_eq!(android_text, core_text, "Android mismatch on '{expr}'");
    }
}
