use calcy_core::{
    AngleMode, EngineError, Environment, EvalConfig, NumericMode, Value, evaluate, evaluate_f64,
};

fn eval_std(expr: &str, mode: AngleMode) -> Result<f64, EngineError> {
    let mut env = Environment::new();
    evaluate_f64(expr, &mut env, mode)
}

fn approx_eq(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "expected {a} to be within {tol} of {b}"
    );
}

#[test]
fn evaluates_arithmetic_and_precedence() {
    assert_eq!(eval_std("2 + 3 * 4", AngleMode::Rad).unwrap(), 14.0);
    assert_eq!(eval_std("(2 + 3) * 4", AngleMode::Rad).unwrap(), 20.0);
    assert_eq!(eval_std("2^3^2", AngleMode::Rad).unwrap(), 512.0);
    assert_eq!(eval_std("-5 + 10", AngleMode::Rad).unwrap(), 5.0);
    assert_eq!(eval_std("-2^2", AngleMode::Rad).unwrap(), -4.0);
    assert_eq!(eval_std("(-2)^2", AngleMode::Rad).unwrap(), 4.0);
    assert_eq!(eval_std("10 % 3", AngleMode::Rad).unwrap(), 1.0);
    assert_eq!(eval_std("5!", AngleMode::Rad).unwrap(), 120.0);
    assert_eq!(eval_std("0!", AngleMode::Rad).unwrap(), 1.0);
    assert_eq!(eval_std("0xff + 0b101", AngleMode::Rad).unwrap(), 260.0);
}

#[test]
fn evaluates_scientific_functions_and_angle_modes() {
    approx_eq(eval_std("sin(pi / 2)", AngleMode::Rad).unwrap(), 1.0, 1e-12);
    approx_eq(
        eval_std("sin(30)", AngleMode::Rad).unwrap(),
        30.0_f64.sin(),
        1e-12,
    );
    assert_eq!(eval_std("sin(30)", AngleMode::Deg).unwrap(), 0.5);
    assert_eq!(eval_std("cos(60)", AngleMode::Deg).unwrap(), 0.5);
    assert_eq!(eval_std("tan(45)", AngleMode::Deg).unwrap(), 1.0);
    assert_eq!(eval_std("asin(0.5)", AngleMode::Deg).unwrap(), 30.0);
    assert_eq!(eval_std("acos(0.5)", AngleMode::Deg).unwrap(), 60.0);
    assert_eq!(eval_std("atan(1)", AngleMode::Deg).unwrap(), 45.0);
    approx_eq(
        eval_std("atan2(1, 1)", AngleMode::Deg).unwrap(),
        45.0,
        1e-12,
    );

    approx_eq(eval_std("ln(e^3)", AngleMode::Rad).unwrap(), 3.0, 1e-12);
    approx_eq(eval_std("log10(1000)", AngleMode::Rad).unwrap(), 3.0, 1e-12);
    approx_eq(eval_std("log(1000)", AngleMode::Rad).unwrap(), 3.0, 1e-12);
    approx_eq(eval_std("log(8, 2)", AngleMode::Rad).unwrap(), 3.0, 1e-12);
    approx_eq(eval_std("log2(256)", AngleMode::Rad).unwrap(), 8.0, 1e-12);
    assert_eq!(eval_std("sqrt(144)", AngleMode::Rad).unwrap(), 12.0);
    approx_eq(eval_std("cbrt(-27)", AngleMode::Rad).unwrap(), -3.0, 1e-12);
    assert_eq!(eval_std("min(3, -1, 7, 2)", AngleMode::Rad).unwrap(), -1.0);
    assert_eq!(eval_std("max(3, -1, 7, 2)", AngleMode::Rad).unwrap(), 7.0);
    assert_eq!(eval_std("factorial(6)", AngleMode::Rad).unwrap(), 720.0);
    approx_eq(eval_std("hypot(3, 4)", AngleMode::Rad).unwrap(), 5.0, 1e-12);
    assert_eq!(eval_std("sign(-42)", AngleMode::Rad).unwrap(), -1.0);
    approx_eq(eval_std("deg(pi)", AngleMode::Rad).unwrap(), 180.0, 1e-12);
    approx_eq(
        eval_std("rad(180)", AngleMode::Rad).unwrap(),
        std::f64::consts::PI,
        1e-12,
    );
    assert_eq!(eval_std("ncr(10, 3)", AngleMode::Rad).unwrap(), 120.0);
    assert_eq!(eval_std("npr(5, 2)", AngleMode::Rad).unwrap(), 20.0);
    assert_eq!(eval_std("gcd(48, 18)", AngleMode::Rad).unwrap(), 6.0);
    assert_eq!(eval_std("lcm(12, 18)", AngleMode::Rad).unwrap(), 36.0);
}

#[test]
fn detects_division_by_zero_domain_and_overflow_errors() {
    assert!(matches!(
        eval_std("10 / 0", AngleMode::Rad),
        Err(EngineError::DivisionByZero)
    ));
    assert!(matches!(
        eval_std("10 % 0", AngleMode::Rad),
        Err(EngineError::DivisionByZero)
    ));
    assert!(matches!(
        eval_std("0^-1", AngleMode::Rad),
        Err(EngineError::DivisionByZero)
    ));
    assert!(matches!(
        eval_std("sqrt(-1)", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        eval_std("ln(0)", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        eval_std("tan(90)", AngleMode::Deg),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        eval_std("171!", AngleMode::Rad),
        Err(EngineError::Overflow(_))
    ));
    assert!(matches!(
        eval_std("2^10000", AngleMode::Rad),
        Err(EngineError::Overflow(_))
    ));
    assert!(matches!(
        eval_std("unknown(1)", AngleMode::Rad),
        Err(EngineError::UnknownFunction(_))
    ));
    assert!(matches!(
        eval_std("missing_var + 1", AngleMode::Rad),
        Err(EngineError::UndefinedVariable(_))
    ));
}

#[test]
fn evaluates_matrices_vectors_statistics_calculus_and_arbitrary_precision() {
    let mut env = Environment::new();
    evaluate("a = [1, 2; 3, 4]", &mut env, EvalConfig::default()).unwrap();
    let inv_det = evaluate_f64("det(inv(a) * a)", &mut env, AngleMode::Rad).unwrap();
    approx_eq(inv_det, 1.0, 1e-12);

    let eig = evaluate("eig([2, 1; 1, 2])", &mut env, EvalConfig::default()).unwrap();
    match eig.value {
        Value::Vector(v) => {
            approx_eq(v[0], 3.0, 1e-12);
            approx_eq(v[1], 1.0, 1e-12);
        }
        other => panic!("expected vector of eigenvalues, got {other:?}"),
    }

    approx_eq(
        eval_std("mean([10, 20, 30, 40])", AngleMode::Rad).unwrap(),
        25.0,
        1e-12,
    );
    approx_eq(
        eval_std("normal_cdf(0, 0, 1)", AngleMode::Rad).unwrap(),
        0.5,
        1e-12,
    );
    approx_eq(
        eval_std("binomial_pmf(2, 4, 0.5)", AngleMode::Rad).unwrap(),
        0.375,
        1e-12,
    );
    approx_eq(
        eval_std("diff(sin(x), x, 0)", AngleMode::Rad).unwrap(),
        1.0,
        1e-8,
    );
    approx_eq(
        eval_std("integrate(x^3, x, 0, 2)", AngleMode::Rad).unwrap(),
        4.0,
        1e-10,
    );
    approx_eq(
        eval_std("solve(cos(x) - x, x, 0.7)", AngleMode::Rad).unwrap(),
        0.739_085_133_215_160_7,
        1e-11,
    );
    approx_eq(
        eval_std("limit((1 - cos(x)) / x^2, x, 0)", AngleMode::Rad).unwrap(),
        0.5,
        1e-5,
    );

    let bf = evaluate(
        "pi",
        &mut env,
        EvalConfig {
            angle_mode: AngleMode::Rad,
            numeric_mode: NumericMode::BigFloat,
            precision: 50,
        },
    )
    .unwrap();
    let formatted = calcy_core::format_value(
        &bf.value,
        calcy_core::FormatOptions {
            precision: 40,
            format: calcy_core::NumberFormat::Auto,
        },
    );
    assert!(formatted.starts_with("3.141592653589793238462643383279502884"));

    let bf_min = evaluate(
        "min(1.00000000000000000001, 1.00000000000000000002, 2)",
        &mut env,
        EvalConfig {
            angle_mode: AngleMode::Rad,
            numeric_mode: NumericMode::BigFloat,
            precision: 40,
        },
    )
    .unwrap();
    let bf_min_str = calcy_core::format_value(
        &bf_min.value,
        calcy_core::FormatOptions {
            precision: 30,
            format: calcy_core::NumberFormat::Auto,
        },
    );
    assert!(bf_min.value.type_name() == "bigfloat");
    assert_eq!(bf_min_str, "1.00000000000000000001");

    let rat_max = evaluate(
        "max(1/3, 1/2, 2/5)",
        &mut env,
        EvalConfig {
            angle_mode: AngleMode::Rad,
            numeric_mode: NumericMode::Rational,
            precision: 12,
        },
    )
    .unwrap();
    assert!(rat_max.is_exact);
    assert_eq!(
        calcy_core::format_value(&rat_max.value, calcy_core::FormatOptions::default()),
        "1/2"
    );
}
