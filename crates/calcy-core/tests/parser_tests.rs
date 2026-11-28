use calcy_core::{BinaryOp, Constant, EngineError, Expr, PostfixOp, UnaryOp, parse};

#[test]
fn parses_precedence_and_associativity() {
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
fn parses_functions_constants_vectors_matrices_and_implicit_mul() {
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
        parse("[1, 2; 3, 4]").unwrap(),
        Expr::Matrix(vec![
            vec![Expr::Number("1".into()), Expr::Number("2".into())],
            vec![Expr::Number("3".into()), Expr::Number("4".into())],
        ])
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
