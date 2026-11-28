use calcy::engine::ast::{BinaryOp, Expr, PostfixOp, UnaryOp};
use calcy::engine::constants::Constant;
use calcy::{EngineError, parse};

#[test]
fn parses_precedence_and_associativity() {
    // 2 + 3 * 4 => 2 + (3 * 4)
    assert_eq!(
        parse("2 + 3 * 4").unwrap(),
        Expr::Binary {
            left: Box::new(Expr::Number("2".into())),
            op: BinaryOp::Add,
            right: Box::new(Expr::Binary {
                left: Box::new(Expr::Number("3".into())),
                op: BinaryOp::Mul,
                right: Box::new(Expr::Number("4".into())),
            }),
        }
    );

    // 2^3^2 => 2^(3^2)
    assert_eq!(
        parse("2^3^2").unwrap(),
        Expr::Binary {
            left: Box::new(Expr::Number("2".into())),
            op: BinaryOp::Pow,
            right: Box::new(Expr::Binary {
                left: Box::new(Expr::Number("3".into())),
                op: BinaryOp::Pow,
                right: Box::new(Expr::Number("2".into())),
            }),
        }
    );
}

#[test]
fn parses_unary_minus_vs_exponentiation_and_factorial() {
    // -2^2 => -(2^2)
    assert_eq!(
        parse("-2^2").unwrap(),
        Expr::Unary {
            op: UnaryOp::Minus,
            expr: Box::new(Expr::Binary {
                left: Box::new(Expr::Number("2".into())),
                op: BinaryOp::Pow,
                right: Box::new(Expr::Number("2".into())),
            }),
        }
    );

    // 2^-3 => 2^(-3)
    assert_eq!(
        parse("2^-3").unwrap(),
        Expr::Binary {
            left: Box::new(Expr::Number("2".into())),
            op: BinaryOp::Pow,
            right: Box::new(Expr::Unary {
                op: UnaryOp::Minus,
                expr: Box::new(Expr::Number("3".into())),
            }),
        }
    );

    // -3! => -(3!)
    assert_eq!(
        parse("-3!").unwrap(),
        Expr::Unary {
            op: UnaryOp::Minus,
            expr: Box::new(Expr::Postfix {
                expr: Box::new(Expr::Number("3".into())),
                op: PostfixOp::Factorial,
            }),
        }
    );
}

#[test]
fn parses_functions_constants_assignments_and_implicit_multiplication() {
    assert_eq!(
        parse("sin(pi / 2)").unwrap(),
        Expr::Call {
            name: "sin".into(),
            args: vec![Expr::Binary {
                left: Box::new(Expr::Constant(Constant::Pi)),
                op: BinaryOp::Div,
                right: Box::new(Expr::Number("2".into())),
            }],
        }
    );

    assert_eq!(
        parse("x = 2pi").unwrap(),
        Expr::Assign {
            name: "x".into(),
            value: Box::new(Expr::Binary {
                left: Box::new(Expr::Number("2".into())),
                op: BinaryOp::Mul,
                right: Box::new(Expr::Constant(Constant::Pi)),
            }),
        }
    );

    assert_eq!(
        parse("(2 + 3)(4 + 5)").unwrap(),
        Expr::Binary {
            left: Box::new(Expr::Binary {
                left: Box::new(Expr::Number("2".into())),
                op: BinaryOp::Add,
                right: Box::new(Expr::Number("3".into())),
            }),
            op: BinaryOp::Mul,
            right: Box::new(Expr::Binary {
                left: Box::new(Expr::Number("4".into())),
                op: BinaryOp::Add,
                right: Box::new(Expr::Number("5".into())),
            }),
        }
    );
}

#[test]
fn rejects_malformed_expressions_and_excessive_depth() {
    let invalid = [
        "",
        "   ",
        "2 +",
        "(2 + 3",
        "2 + 3)",
        "()",
        "min(1,)",
        "min(,1)",
        "2 3",
        "a b",
        "sin x",
        "1 + x = 2",
        "pi = 3",
        "ans = 5",
        "sin = 5",
    ];

    for expr in invalid {
        assert!(
            parse(expr).is_err(),
            "expected parse error for malformed expression '{expr}'"
        );
    }

    let deep = "(".repeat(300) + "1" + &")".repeat(300);
    let err = parse(&deep).unwrap_err();
    assert!(matches!(err, EngineError::MaxDepthExceeded { .. }));
}
