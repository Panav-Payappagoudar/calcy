use calcy::engine::value::NumericBackend;
use calcy::{
    AngleMode, Constant, EngineError, Environment, Evaluator, evaluate, evaluate_stateless, parse,
};

fn approx_eq(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "expected {a} to be within {tol} of {b}"
    );
}

#[test]
fn evaluates_arithmetic_and_precedence() {
    assert_eq!(
        evaluate_stateless("2 + 3 * 4", AngleMode::Rad).unwrap(),
        14.0
    );
    assert_eq!(
        evaluate_stateless("(2 + 3) * 4", AngleMode::Rad).unwrap(),
        20.0
    );
    assert_eq!(evaluate_stateless("2^3^2", AngleMode::Rad).unwrap(), 512.0);
    assert_eq!(evaluate_stateless("-5 + 10", AngleMode::Rad).unwrap(), 5.0);
    assert_eq!(evaluate_stateless("-2^2", AngleMode::Rad).unwrap(), -4.0);
    assert_eq!(evaluate_stateless("(-2)^2", AngleMode::Rad).unwrap(), 4.0);
    assert_eq!(
        evaluate_stateless("2 * (3 + (4 * 5))", AngleMode::Rad).unwrap(),
        46.0
    );
    assert_eq!(evaluate_stateless("10 % 3", AngleMode::Rad).unwrap(), 1.0);
    assert_eq!(evaluate_stateless("5!", AngleMode::Rad).unwrap(), 120.0);
    assert_eq!(evaluate_stateless("0!", AngleMode::Rad).unwrap(), 1.0);
    assert_eq!(
        evaluate_stateless("0xff + 0b101", AngleMode::Rad).unwrap(),
        260.0
    );
}

#[test]
fn evaluates_scientific_functions_and_angle_modes() {
    approx_eq(
        evaluate_stateless("sin(pi / 2)", AngleMode::Rad).unwrap(),
        1.0,
        1e-12,
    );
    approx_eq(
        evaluate_stateless("sin(30)", AngleMode::Rad).unwrap(),
        30.0_f64.sin(),
        1e-12,
    );
    assert_eq!(evaluate_stateless("sin(30)", AngleMode::Deg).unwrap(), 0.5);
    assert_eq!(evaluate_stateless("cos(60)", AngleMode::Deg).unwrap(), 0.5);
    assert_eq!(evaluate_stateless("tan(45)", AngleMode::Deg).unwrap(), 1.0);
    assert_eq!(
        evaluate_stateless("asin(0.5)", AngleMode::Deg).unwrap(),
        30.0
    );
    assert_eq!(
        evaluate_stateless("acos(0.5)", AngleMode::Deg).unwrap(),
        60.0
    );
    assert_eq!(evaluate_stateless("atan(1)", AngleMode::Deg).unwrap(), 45.0);
    approx_eq(
        evaluate_stateless("atan2(1, 1)", AngleMode::Deg).unwrap(),
        45.0,
        1e-12,
    );

    approx_eq(
        evaluate_stateless("ln(e^3)", AngleMode::Rad).unwrap(),
        3.0,
        1e-12,
    );
    assert_eq!(
        evaluate_stateless("log10(1000)", AngleMode::Rad).unwrap(),
        3.0
    );
    assert_eq!(
        evaluate_stateless("log(1000)", AngleMode::Rad).unwrap(),
        3.0
    );
    assert_eq!(
        evaluate_stateless("log(8, 2)", AngleMode::Rad).unwrap(),
        3.0
    );
    assert_eq!(
        evaluate_stateless("log2(256)", AngleMode::Rad).unwrap(),
        8.0
    );
    assert_eq!(
        evaluate_stateless("sqrt(144)", AngleMode::Rad).unwrap(),
        12.0
    );
    assert_eq!(
        evaluate_stateless("cbrt(-27)", AngleMode::Rad).unwrap(),
        -3.0
    );
    assert_eq!(
        evaluate_stateless("min(3, -1, 7, 2)", AngleMode::Rad).unwrap(),
        -1.0
    );
    assert_eq!(
        evaluate_stateless("max(3, -1, 7, 2)", AngleMode::Rad).unwrap(),
        7.0
    );
    assert_eq!(
        evaluate_stateless("factorial(6)", AngleMode::Rad).unwrap(),
        720.0
    );
}

#[test]
fn evaluates_variables_and_ans() {
    let mut env = Environment::new(AngleMode::Rad);
    assert_eq!(evaluate("x = 25", &mut env).unwrap(), 25.0);
    assert_eq!(evaluate("y = 50", &mut env).unwrap(), 50.0);
    assert_eq!(evaluate("x + y", &mut env).unwrap(), 75.0);
    assert_eq!(evaluate("ans * 2", &mut env).unwrap(), 150.0);
    assert_eq!(evaluate("2x + 3(y - 10)", &mut env).unwrap(), 170.0);
}

#[test]
fn detects_division_by_zero_domain_and_overflow_errors() {
    assert!(matches!(
        evaluate_stateless("10 / 0", AngleMode::Rad),
        Err(EngineError::DivisionByZero)
    ));
    assert!(matches!(
        evaluate_stateless("10 % 0", AngleMode::Rad),
        Err(EngineError::DivisionByZero)
    ));
    assert!(matches!(
        evaluate_stateless("0^-1", AngleMode::Rad),
        Err(EngineError::DivisionByZero)
    ));
    assert!(matches!(
        evaluate_stateless("sqrt(-1)", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        evaluate_stateless("ln(0)", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        evaluate_stateless("asin(2)", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        evaluate_stateless("tan(90)", AngleMode::Deg),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        evaluate_stateless("(-2)^0.5", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        evaluate_stateless("(-3)!", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        evaluate_stateless("1.5!", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        evaluate_stateless("171!", AngleMode::Rad),
        Err(EngineError::Overflow(_))
    ));
    assert!(matches!(
        evaluate_stateless("1e12!", AngleMode::Rad),
        Err(EngineError::Overflow(_))
    ));
    assert!(matches!(
        evaluate_stateless("2^10000", AngleMode::Rad),
        Err(EngineError::Overflow(_))
    ));
    assert!(matches!(
        evaluate_stateless("unknown(1)", AngleMode::Rad),
        Err(EngineError::UnknownFunction(_))
    ));
    assert!(matches!(
        evaluate_stateless("missing_var + 1", AngleMode::Rad),
        Err(EngineError::UndefinedVariable(_))
    ));
}

#[test]
fn evaluates_hyperbolic_rounding_and_constants() {
    approx_eq(
        evaluate_stateless("sinh(0)", AngleMode::Rad).unwrap(),
        0.0,
        1e-12,
    );
    approx_eq(
        evaluate_stateless("cosh(0)", AngleMode::Rad).unwrap(),
        1.0,
        1e-12,
    );
    approx_eq(
        evaluate_stateless("tanh(0)", AngleMode::Rad).unwrap(),
        0.0,
        1e-12,
    );
    approx_eq(
        evaluate_stateless("exp(1)", AngleMode::Rad).unwrap(),
        std::f64::consts::E,
        1e-12,
    );
    assert_eq!(
        evaluate_stateless("abs(-42.5)", AngleMode::Rad).unwrap(),
        42.5
    );
    assert_eq!(
        evaluate_stateless("floor(3.9)", AngleMode::Rad).unwrap(),
        3.0
    );
    assert_eq!(
        evaluate_stateless("ceil(3.1)", AngleMode::Rad).unwrap(),
        4.0
    );
    assert_eq!(
        evaluate_stateless("round(3.5)", AngleMode::Rad).unwrap(),
        4.0
    );
    assert_eq!(
        evaluate_stateless("trunc(-3.9)", AngleMode::Rad).unwrap(),
        -3.0
    );
    approx_eq(
        evaluate_stateless("tau / pi", AngleMode::Rad).unwrap(),
        2.0,
        1e-12,
    );
    approx_eq(
        evaluate_stateless("phi^2 - phi - 1", AngleMode::Rad).unwrap(),
        0.0,
        1e-12,
    );
    assert!(
        evaluate_stateless("inf", AngleMode::Rad)
            .unwrap()
            .is_infinite()
    );
    assert!(evaluate_stateless("nan", AngleMode::Rad).unwrap().is_nan());
}

#[test]
fn supports_pluggable_numeric_backend_without_touching_parser() {
    #[derive(Debug, Clone, Copy, Default)]
    struct ScaledIntBackend;

    impl NumericBackend for ScaledIntBackend {
        type Value = i64;

        fn parse_literal(raw: &str) -> Result<i64, EngineError> {
            raw.parse::<i64>()
                .map_err(|_| EngineError::InvalidNumberLiteral(raw.to_string()))
        }

        fn constant(_: Constant) -> i64 {
            3
        }

        fn neg(v: &i64) -> Result<i64, EngineError> {
            v.checked_neg()
                .ok_or_else(|| EngineError::Overflow("neg".into()))
        }

        fn add(a: &i64, b: &i64) -> Result<i64, EngineError> {
            a.checked_add(*b)
                .ok_or_else(|| EngineError::Overflow("add".into()))
        }

        fn sub(a: &i64, b: &i64) -> Result<i64, EngineError> {
            a.checked_sub(*b)
                .ok_or_else(|| EngineError::Overflow("sub".into()))
        }

        fn mul(a: &i64, b: &i64) -> Result<i64, EngineError> {
            a.checked_mul(*b)
                .ok_or_else(|| EngineError::Overflow("mul".into()))
        }

        fn div(a: &i64, b: &i64) -> Result<i64, EngineError> {
            if *b == 0 {
                return Err(EngineError::DivisionByZero);
            }
            Ok(a / b)
        }

        fn rem(a: &i64, b: &i64) -> Result<i64, EngineError> {
            if *b == 0 {
                return Err(EngineError::DivisionByZero);
            }
            Ok(a % b)
        }

        fn pow(a: &i64, b: &i64) -> Result<i64, EngineError> {
            let exp = u32::try_from(*b).map_err(|_| EngineError::DomainError("pow".into()))?;
            a.checked_pow(exp)
                .ok_or_else(|| EngineError::Overflow("pow".into()))
        }

        fn factorial(v: &i64) -> Result<i64, EngineError> {
            let n = u64::try_from(*v).map_err(|_| EngineError::DomainError("fact".into()))?;
            (1..=n).try_fold(1i64, |acc, i| {
                acc.checked_mul(i as i64)
                    .ok_or_else(|| EngineError::Overflow("fact".into()))
            })
        }

        fn call_function(name: &str, _: &[i64], _: AngleMode) -> Result<i64, EngineError> {
            Err(EngineError::UnknownFunction(name.to_string()))
        }
    }

    let ast = parse("2 + 3 * 4! - pi").unwrap();
    let mut env = Environment::<i64>::new(AngleMode::Rad);
    let val = Evaluator::<ScaledIntBackend>::new()
        .eval(&ast, &mut env)
        .unwrap();
    assert_eq!(val, 2 + 3 * 24 - 3);
}

#[test]
fn evaluates_extended_scientific_and_combinatorial_functions() {
    approx_eq(
        evaluate_stateless("asinh(sinh(1.5))", AngleMode::Rad).unwrap(),
        1.5,
        1e-12,
    );
    approx_eq(
        evaluate_stateless("acosh(cosh(1.5))", AngleMode::Rad).unwrap(),
        1.5,
        1e-12,
    );
    approx_eq(
        evaluate_stateless("atanh(tanh(0.5))", AngleMode::Rad).unwrap(),
        0.5,
        1e-12,
    );
    assert!(matches!(
        evaluate_stateless("acosh(0.5)", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
    assert!(matches!(
        evaluate_stateless("atanh(1)", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));

    assert_eq!(
        evaluate_stateless("hypot(3, 4)", AngleMode::Rad).unwrap(),
        5.0
    );
    assert_eq!(
        evaluate_stateless("sign(-42)", AngleMode::Rad).unwrap(),
        -1.0
    );
    assert_eq!(evaluate_stateless("sign(0)", AngleMode::Rad).unwrap(), 0.0);
    assert_eq!(evaluate_stateless("sign(9)", AngleMode::Rad).unwrap(), 1.0);
    approx_eq(
        evaluate_stateless("deg(pi)", AngleMode::Rad).unwrap(),
        180.0,
        1e-12,
    );
    approx_eq(
        evaluate_stateless("rad(180)", AngleMode::Rad).unwrap(),
        std::f64::consts::PI,
        1e-12,
    );

    assert_eq!(
        evaluate_stateless("ncr(10, 3)", AngleMode::Rad).unwrap(),
        120.0
    );
    assert_eq!(
        evaluate_stateless("npr(5, 2)", AngleMode::Rad).unwrap(),
        20.0
    );
    assert_eq!(
        evaluate_stateless("gcd(48, 18)", AngleMode::Rad).unwrap(),
        6.0
    );
    assert_eq!(
        evaluate_stateless("lcm(12, 18)", AngleMode::Rad).unwrap(),
        36.0
    );
    assert!(matches!(
        evaluate_stateless("ncr(3, 5)", AngleMode::Rad),
        Err(EngineError::DomainError(_))
    ));
}
