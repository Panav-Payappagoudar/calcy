use crate::ast::{BinaryOp, Expr, PostfixOp, UnaryOp};
use crate::constants;
use crate::errors::{EngineError, Span};
use crate::functions;
use crate::lexer::{Token, TokenKind};

/// Maximum AST nesting depth allowed during parsing and evaluation.
pub const MAX_AST_DEPTH: usize = 128;

/// Tracks the syntactic shape of the rightmost sub-expression to decide
/// whether unambiguous implicit multiplication applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtomTail {
    Number,
    GroupOrCall,
    Postfix,
    Identifier,
}

/// Pratt recursive-descent expression parser.
pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    /// Creates a parser over a token stream produced by [`crate::lexer::Lexer`].
    #[must_use]
    pub const fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    /// Parses a complete token stream into an AST [`Expr`].
    pub fn parse_tokens(tokens: Vec<Token>) -> Result<Expr, EngineError> {
        if tokens.is_empty() || matches!(tokens[0].kind, TokenKind::Eof) {
            return Err(EngineError::EmptyInput);
        }
        let mut parser = Self::new(tokens);
        let (expr, tail, _) = parser.parse_expr(0, 0)?;

        let next = parser.peek();
        if next.kind != TokenKind::Eof {
            return Err(unexpected_token_error(next, &expr, tail));
        }

        Ok(expr)
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("token stream always ends in Eof"))
    }

    fn peek_next(&self) -> Option<&Token> {
        self.tokens.get(self.pos + 1)
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if tok.kind != TokenKind::Eof {
            self.pos += 1;
        }
        tok
    }

    fn check_depth(depth: usize) -> Result<(), EngineError> {
        if depth >= MAX_AST_DEPTH {
            Err(EngineError::MaxDepthExceeded {
                max_depth: MAX_AST_DEPTH,
            })
        } else {
            Ok(())
        }
    }

    fn parse_expr(
        &mut self,
        min_bp: u8,
        depth: usize,
    ) -> Result<(Expr, AtomTail, Span), EngineError> {
        Self::check_depth(depth)?;
        let (mut lhs, mut lhs_tail, mut lhs_span) = self.parse_prefix(depth)?;

        loop {
            let next = self.peek();

            // Postfix factorial: `!`
            if next.kind == TokenKind::Bang {
                let l_bp = 35;
                if l_bp < min_bp {
                    break;
                }
                let bang = self.advance();
                lhs = Expr::Postfix {
                    expr: Box::new(lhs),
                    op: PostfixOp::Factorial,
                };
                lhs_tail = AtomTail::Postfix;
                lhs_span = lhs_span.merge(bang.span);
                continue;
            }

            // Explicit binary infix operators
            if let Some((l_bp, r_bp)) = infix_binding_power(&next.kind) {
                if l_bp < min_bp {
                    break;
                }
                let op_tok = self.advance();

                if op_tok.kind == TokenKind::Assign {
                    let name = match lhs {
                        Expr::Variable(var_name) => {
                            if constants::is_reserved_name(&var_name)
                                || functions::exists(&var_name)
                            {
                                return Err(EngineError::ReservedIdentifier(var_name));
                            }
                            var_name
                        }
                        Expr::Constant(c) => {
                            return Err(EngineError::ReservedIdentifier(c.name().to_string()));
                        }
                        _ => {
                            return Err(EngineError::Parse {
                                message: "invalid assignment target (expected variable name)"
                                    .to_string(),
                                span: lhs_span,
                            });
                        }
                    };
                    let (rhs, rhs_tail, rhs_span) = self.parse_expr(r_bp, depth + 1)?;
                    lhs_span = lhs_span.merge(rhs_span);
                    lhs = Expr::Assign {
                        name,
                        value: Box::new(rhs),
                    };
                    lhs_tail = rhs_tail;
                    continue;
                }

                let bin_op = match op_tok.kind {
                    TokenKind::Plus => BinaryOp::Add,
                    TokenKind::Minus => BinaryOp::Sub,
                    TokenKind::Star => BinaryOp::Mul,
                    TokenKind::Slash => BinaryOp::Div,
                    TokenKind::Percent => BinaryOp::Mod,
                    TokenKind::Caret => BinaryOp::Pow,
                    _ => unreachable!(),
                };

                let (rhs, rhs_tail, rhs_span) = self.parse_expr(r_bp, depth + 1)?;
                lhs_span = lhs_span.merge(rhs_span);
                lhs = Expr::Binary {
                    left: Box::new(lhs),
                    op: bin_op,
                    right: Box::new(rhs),
                };
                lhs_tail = rhs_tail;
                continue;
            }

            // Unambiguous implicit multiplication:
            // e.g. `2x`, `2pi`, `3i`, `2(3+4)`, `(2+3)(4+5)`, `(2+3)x`, `sin(x)cos(x)`, `3!(2)`
            if can_implicit_multiply(lhs_tail, &next.kind) {
                let (l_bp, r_bp) = (20, 21);
                if l_bp < min_bp {
                    break;
                }
                let (rhs, rhs_tail, rhs_span) = self.parse_expr(r_bp, depth + 1)?;
                lhs_span = lhs_span.merge(rhs_span);
                lhs = Expr::Binary {
                    left: Box::new(lhs),
                    op: BinaryOp::Mul,
                    right: Box::new(rhs),
                };
                lhs_tail = rhs_tail;
                continue;
            }

            break;
        }

        Ok((lhs, lhs_tail, lhs_span))
    }

    fn parse_prefix(&mut self, depth: usize) -> Result<(Expr, AtomTail, Span), EngineError> {
        Self::check_depth(depth)?;
        let tok = self.peek().clone();

        match tok.kind {
            TokenKind::Number(lit) => {
                self.advance();
                Ok((Expr::Number(lit), AtomTail::Number, tok.span))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.peek().kind == TokenKind::LParen {
                    let lparen = self.advance();
                    let (args, end_span) = self.parse_call_args(depth + 1, lparen.span)?;
                    if name.eq_ignore_ascii_case("complex") && args.len() == 2 {
                        let mut iter = args.into_iter();
                        let real = iter.next().unwrap();
                        let imag = iter.next().unwrap();
                        return Ok((
                            Expr::Complex {
                                real: Box::new(real),
                                imag: Box::new(imag),
                            },
                            AtomTail::GroupOrCall,
                            tok.span.merge(end_span),
                        ));
                    }
                    Ok((
                        Expr::Call { name, args },
                        AtomTail::GroupOrCall,
                        tok.span.merge(end_span),
                    ))
                } else if let Some(constant) = constants::lookup(&name) {
                    Ok((Expr::Constant(constant), AtomTail::Identifier, tok.span))
                } else {
                    Ok((Expr::Variable(name), AtomTail::Identifier, tok.span))
                }
            }
            TokenKind::LParen => {
                self.advance();
                if self.peek().kind == TokenKind::RParen {
                    let close = self.advance();
                    return Err(EngineError::Parse {
                        message: "empty parentheses '()'".to_string(),
                        span: tok.span.merge(close.span),
                    });
                }
                let (inner, _, _) = self.parse_expr(0, depth + 1)?;
                let close = self.peek().clone();
                if close.kind != TokenKind::RParen {
                    return Err(EngineError::Parse {
                        message: "expected ')'".to_string(),
                        span: close.span,
                    });
                }
                self.advance();
                Ok((inner, AtomTail::GroupOrCall, tok.span.merge(close.span)))
            }
            TokenKind::LBracket => self.parse_vector_or_matrix(depth + 1),
            TokenKind::Plus | TokenKind::Minus => {
                self.advance();
                let op = if tok.kind == TokenKind::Plus {
                    UnaryOp::Plus
                } else {
                    UnaryOp::Minus
                };
                // Prefix binding power 25 sits below `^` (31, 30) and `!` (35),
                // so `-2^2 == -(2^2) == -4` and `-3! == -(3!) == -6`.
                let (rhs, rhs_tail, rhs_span) = self.parse_expr(25, depth + 1)?;
                Ok((
                    Expr::Unary {
                        op,
                        expr: Box::new(rhs),
                    },
                    rhs_tail,
                    tok.span.merge(rhs_span),
                ))
            }
            TokenKind::Eof => Err(EngineError::Parse {
                message: "expected expression".to_string(),
                span: tok.span,
            }),
            TokenKind::RParen => Err(EngineError::Parse {
                message: "unexpected ')'".to_string(),
                span: tok.span,
            }),
            TokenKind::RBracket => Err(EngineError::Parse {
                message: "unexpected ']'".to_string(),
                span: tok.span,
            }),
            _ => Err(EngineError::Parse {
                message: format!("expected expression, found {}", tok.kind),
                span: tok.span,
            }),
        }
    }

    fn parse_vector_or_matrix(
        &mut self,
        depth: usize,
    ) -> Result<(Expr, AtomTail, Span), EngineError> {
        Self::check_depth(depth)?;
        let open = self.advance(); // '['
        if self.peek().kind == TokenKind::RBracket {
            let close = self.advance();
            return Err(EngineError::Parse {
                message: "empty vector or matrix literal '[]'".to_string(),
                span: open.span.merge(close.span),
            });
        }

        let mut rows: Vec<Vec<Expr>> = Vec::new();
        let mut current_row: Vec<Expr> = Vec::new();

        loop {
            let next = self.peek();
            if matches!(
                next.kind,
                TokenKind::Comma | TokenKind::Semicolon | TokenKind::Eof | TokenKind::RBracket
            ) {
                return Err(EngineError::Parse {
                    message: format!("expected element in vector/matrix, found {}", next.kind),
                    span: next.span,
                });
            }

            let (elem, _, _) = self.parse_expr(0, depth + 1)?;
            current_row.push(elem);

            match self.peek().kind {
                TokenKind::Comma => {
                    self.advance();
                }
                TokenKind::Semicolon => {
                    let semi = self.advance();
                    if self.peek().kind == TokenKind::RBracket {
                        return Err(EngineError::Parse {
                            message: "trailing ';' in matrix literal".to_string(),
                            span: semi.span,
                        });
                    }
                    rows.push(std::mem::take(&mut current_row));
                }
                TokenKind::RBracket => {
                    let close = self.advance();
                    rows.push(current_row);
                    let span = open.span.merge(close.span);
                    if rows.len() == 1 {
                        return Ok((
                            Expr::Vector(rows.into_iter().next().unwrap()),
                            AtomTail::GroupOrCall,
                            span,
                        ));
                    }
                    let expected_cols = rows[0].len();
                    if rows.iter().any(|r| r.len() != expected_cols) {
                        return Err(EngineError::Parse {
                            message: "matrix rows must all have the same number of columns"
                                .to_string(),
                            span,
                        });
                    }
                    return Ok((Expr::Matrix(rows), AtomTail::GroupOrCall, span));
                }
                _ => {
                    let tok = self.peek().clone();
                    return Err(EngineError::Parse {
                        message: format!(
                            "expected ',', ';', or ']' in vector/matrix literal, found {}",
                            tok.kind
                        ),
                        span: tok.span,
                    });
                }
            }
        }
    }

    fn parse_call_args(
        &mut self,
        depth: usize,
        lparen_span: Span,
    ) -> Result<(Vec<Expr>, Span), EngineError> {
        Self::check_depth(depth)?;
        let mut args = Vec::new();

        if self.peek().kind == TokenKind::RParen {
            let close = self.advance();
            return Ok((args, close.span));
        }

        loop {
            let next = self.peek();
            if next.kind == TokenKind::Comma {
                return Err(EngineError::Parse {
                    message: "expected expression before ','".to_string(),
                    span: next.span,
                });
            }
            if next.kind == TokenKind::Eof {
                return Err(EngineError::Parse {
                    message: "expected ')' to close function call".to_string(),
                    span: lparen_span,
                });
            }

            let (arg, _, _) = self.parse_expr(0, depth + 1)?;
            args.push(arg);

            match self.peek().kind {
                TokenKind::Comma => {
                    let comma = self.advance();
                    if self.peek().kind == TokenKind::RParen {
                        return Err(EngineError::Parse {
                            message: "trailing comma in function arguments".to_string(),
                            span: comma.span,
                        });
                    }
                }
                TokenKind::RParen => {
                    let close = self.advance();
                    return Ok((args, close.span));
                }
                _ => {
                    let tok = self.peek().clone();
                    if self.peek_next().is_some() || tok.kind != TokenKind::Eof {
                        return Err(EngineError::Parse {
                            message: format!(
                                "expected ',' or ')' in function arguments, found {}",
                                tok.kind
                            ),
                            span: tok.span,
                        });
                    }
                    return Err(EngineError::Parse {
                        message: "expected ')' to close function call".to_string(),
                        span: lparen_span,
                    });
                }
            }
        }
    }
}

const fn infix_binding_power(kind: &TokenKind) -> Option<(u8, u8)> {
    match kind {
        TokenKind::Assign => Some((2, 1)),
        TokenKind::Plus | TokenKind::Minus => Some((10, 11)),
        TokenKind::Star | TokenKind::Slash | TokenKind::Percent => Some((20, 21)),
        TokenKind::Caret => Some((31, 30)),
        _ => None,
    }
}

const fn can_implicit_multiply(lhs_tail: AtomTail, next: &TokenKind) -> bool {
    matches!(
        (lhs_tail, next),
        (
            AtomTail::Number | AtomTail::GroupOrCall | AtomTail::Postfix,
            TokenKind::Ident(_) | TokenKind::LParen
        )
    )
}

fn unexpected_token_error(tok: &Token, lhs: &Expr, tail: AtomTail) -> EngineError {
    if tok.kind == TokenKind::RParen {
        return EngineError::Parse {
            message: "unmatched ')'".to_string(),
            span: tok.span,
        };
    }

    if tail == AtomTail::Identifier
        && let Expr::Variable(name) = lhs
        && functions::exists(name)
    {
        return EngineError::Parse {
            message: format!(
                "unexpected {} after function '{name}' (did you mean '{name}(...)'?)",
                tok.kind
            ),
            span: tok.span,
        };
    }

    EngineError::Parse {
        message: format!("unexpected {}", tok.kind),
        span: tok.span,
    }
}
