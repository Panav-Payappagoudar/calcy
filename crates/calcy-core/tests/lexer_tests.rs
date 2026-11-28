use calcy_core::{EngineError, TokenKind, lex};

fn kinds(input: &str) -> Vec<TokenKind> {
    lex(input)
        .expect("expected valid tokens")
        .into_iter()
        .map(|t| t.kind)
        .collect()
}

#[test]
fn lexes_integers_floats_and_scientific_notation() {
    assert_eq!(
        kinds("42 3.14 .5 1e6 2.5E-3 1_000_000 0xff 0b1010 0o755"),
        vec![
            TokenKind::Number("42".into()),
            TokenKind::Number("3.14".into()),
            TokenKind::Number(".5".into()),
            TokenKind::Number("1e6".into()),
            TokenKind::Number("2.5E-3".into()),
            TokenKind::Number("1000000".into()),
            TokenKind::Number("0xff".into()),
            TokenKind::Number("0b1010".into()),
            TokenKind::Number("0o755".into()),
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_operators_punctuation_vectors_and_matrices() {
    assert_eq!(
        kinds("x = sin(pi / 2) + [1, 2; 3, 4] - 3! * _v"),
        vec![
            TokenKind::Ident("x".into()),
            TokenKind::Assign,
            TokenKind::Ident("sin".into()),
            TokenKind::LParen,
            TokenKind::Ident("pi".into()),
            TokenKind::Slash,
            TokenKind::Number("2".into()),
            TokenKind::RParen,
            TokenKind::Plus,
            TokenKind::LBracket,
            TokenKind::Number("1".into()),
            TokenKind::Comma,
            TokenKind::Number("2".into()),
            TokenKind::Semicolon,
            TokenKind::Number("3".into()),
            TokenKind::Comma,
            TokenKind::Number("4".into()),
            TokenKind::RBracket,
            TokenKind::Minus,
            TokenKind::Number("3".into()),
            TokenKind::Bang,
            TokenKind::Star,
            TokenKind::Ident("_v".into()),
            TokenKind::Eof,
        ]
    );
}

#[test]
fn rejects_invalid_characters_and_malformed_numbers() {
    let cases = [
        "@", "2 + $", "π", "1..2", "1.2.3", "5.", ".", "1e", "1e+", "1e-", "1e2.5", "10_", "1__0",
        "0x", "0xG", "0b102", "0o89", "0x1.2",
    ];

    for bad in cases {
        let err = lex(bad).expect_err(&format!("expected lex error for '{bad}'"));
        assert!(
            matches!(err, EngineError::Lex { .. }),
            "expected Lex error for '{bad}', got {err:?}"
        );
    }
}

#[test]
fn rejects_overlong_input() {
    let huge = "1+".repeat(40_000);
    let err = lex(&huge).unwrap_err();
    assert!(matches!(err, EngineError::InputTooLong { .. }));
}

#[test]
fn formats_caret_diagnostic_with_accurate_alignment() {
    let src = "2 + @";
    let err = lex(src).unwrap_err();
    let rendered = err.format_with_source(src);
    assert!(rendered.contains("2 + @"));
    assert!(rendered.contains("    ^"));
}
