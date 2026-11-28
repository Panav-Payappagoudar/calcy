use crate::engine::errors::{EngineError, Span};
use crate::engine::token::{Token, TokenKind};

/// Maximum input size in bytes accepted by the lexer (64 KiB).
pub const MAX_INPUT_BYTES: usize = 64 * 1024;

/// Tokenizer for mathematical expressions.
pub struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    /// Creates a new lexer for the given input slice.
    #[must_use]
    pub const fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    /// Tokenizes the entire input string, appending a trailing [`TokenKind::Eof`].
    pub fn tokenize(src: &'a str) -> Result<Vec<Token>, EngineError> {
        if src.len() > MAX_INPUT_BYTES {
            return Err(EngineError::InputTooLong {
                len: src.len(),
                max: MAX_INPUT_BYTES,
            });
        }
        let mut lexer = Self::new(src);
        let mut tokens = Vec::new();
        loop {
            let tok = lexer.next_token()?;
            let is_eof = tok.kind == TokenKind::Eof;
            tokens.push(tok);
            if is_eof {
                break;
            }
        }
        Ok(tokens)
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek_char(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek_next_char(&self) -> Option<char> {
        let mut chars = self.rest().chars();
        chars.next()?;
        chars.next()
    }

    fn advance_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn next_token(&mut self) -> Result<Token, EngineError> {
        self.skip_whitespace();
        let start = self.pos;

        let Some(ch) = self.peek_char() else {
            return Ok(Token::new(TokenKind::Eof, Span::new(start, start)));
        };

        if ch.is_ascii_digit() || ch == '.' {
            return self.lex_number();
        }

        if is_ident_start(ch) {
            return Ok(self.lex_ident());
        }

        self.advance_char();
        let end = self.pos;
        let span = Span::new(start, end);
        let kind = match ch {
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '^' => TokenKind::Caret,
            '!' => TokenKind::Bang,
            '=' => TokenKind::Assign,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            ',' => TokenKind::Comma,
            other => {
                return Err(EngineError::Lex {
                    message: format!("unexpected character '{other}'"),
                    span,
                });
            }
        };

        Ok(Token::new(kind, span))
    }

    fn lex_ident(&mut self) -> Token {
        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if is_ident_continue(ch) {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        let end = self.pos;
        Token::new(
            TokenKind::Ident(self.src[start..end].to_string()),
            Span::new(start, end),
        )
    }

    fn lex_number(&mut self) -> Result<Token, EngineError> {
        let start = self.pos;

        // Check for base-prefixed integer literals: 0x, 0b, 0o
        if self.peek_char() == Some('0')
            && let Some(prefix) = self.peek_next_char()
            && matches!(prefix, 'x' | 'X' | 'b' | 'B' | 'o' | 'O')
        {
            return self.lex_radix_number(start, prefix);
        }

        let mut clean = String::new();
        let mut saw_dot = false;

        if self.peek_char() == Some('.') {
            // Leading decimal point, e.g. `.5`
            self.advance_char();
            saw_dot = true;
            clean.push('.');
            if !self.peek_char().is_some_and(|c| c.is_ascii_digit()) {
                return Err(EngineError::Lex {
                    message: "expected digit after decimal point".to_string(),
                    span: Span::new(start, self.pos),
                });
            }
            self.consume_digits(&mut clean, start, |c| c.is_ascii_digit())?;
        } else {
            self.consume_digits(&mut clean, start, |c| c.is_ascii_digit())?;
            if self.peek_char() == Some('.') {
                self.advance_char();
                saw_dot = true;
                clean.push('.');
                if !self.peek_char().is_some_and(|c| c.is_ascii_digit()) {
                    return Err(EngineError::Lex {
                        message: "expected digit after decimal point".to_string(),
                        span: Span::new(start, self.pos),
                    });
                }
                self.consume_digits(&mut clean, start, |c| c.is_ascii_digit())?;
            }
        }

        if self.peek_char() == Some('.') {
            self.advance_char();
            return Err(EngineError::Lex {
                message: if saw_dot {
                    "multiple decimal points in numeric literal".to_string()
                } else {
                    "unexpected decimal point in numeric literal".to_string()
                },
                span: Span::new(start, self.pos),
            });
        }

        // Optional scientific exponent: [eE][+-]?digits
        if let Some(exp_marker @ ('e' | 'E')) = self.peek_char() {
            self.advance_char();
            clean.push(exp_marker);

            if let Some(sign @ ('+' | '-')) = self.peek_char() {
                self.advance_char();
                clean.push(sign);
            }

            if !self.peek_char().is_some_and(|c| c.is_ascii_digit()) {
                return Err(EngineError::Lex {
                    message: "incomplete exponent in scientific notation".to_string(),
                    span: Span::new(start, self.pos),
                });
            }
            self.consume_digits(&mut clean, start, |c| c.is_ascii_digit())?;

            if self.peek_char() == Some('.') {
                self.advance_char();
                return Err(EngineError::Lex {
                    message: "decimal point is not allowed in exponent".to_string(),
                    span: Span::new(start, self.pos),
                });
            }
        }

        if self.peek_char() == Some('_') {
            self.advance_char();
            return Err(EngineError::Lex {
                message: "invalid trailing underscore in numeric literal".to_string(),
                span: Span::new(start, self.pos),
            });
        }

        Ok(Token::new(
            TokenKind::Number(clean),
            Span::new(start, self.pos),
        ))
    }

    fn lex_radix_number(&mut self, start: usize, prefix: char) -> Result<Token, EngineError> {
        self.advance_char(); // '0'
        self.advance_char(); // prefix
        let (radix_name, is_valid_digit): (&str, fn(char) -> bool) = match prefix {
            'x' | 'X' => ("hexadecimal", |c| c.is_ascii_hexdigit()),
            'b' | 'B' => ("binary", |c| c == '0' || c == '1'),
            'o' | 'O' => ("octal", |c| matches!(c, '0'..='7')),
            _ => unreachable!(),
        };

        let mut clean = String::from("0");
        clean.push(prefix.to_ascii_lowercase());

        if !self.peek_char().is_some_and(is_valid_digit) {
            return Err(EngineError::Lex {
                message: format!("expected {radix_name} digit after '0{prefix}'"),
                span: Span::new(start, self.pos),
            });
        }

        self.consume_digits(&mut clean, start, is_valid_digit)?;

        if self.peek_char() == Some('.') {
            self.advance_char();
            return Err(EngineError::Lex {
                message: format!("fractional point is not allowed in {radix_name} literal"),
                span: Span::new(start, self.pos),
            });
        }

        if let Some(ch) = self.peek_char()
            && (ch.is_ascii_alphanumeric() || ch == '_')
        {
            self.advance_char();
            return Err(EngineError::Lex {
                message: format!("invalid character '{ch}' in {radix_name} literal"),
                span: Span::new(start, self.pos),
            });
        }

        Ok(Token::new(
            TokenKind::Number(clean),
            Span::new(start, self.pos),
        ))
    }

    fn consume_digits<F>(
        &mut self,
        out: &mut String,
        lit_start: usize,
        is_digit: F,
    ) -> Result<(), EngineError>
    where
        F: Fn(char) -> bool,
    {
        while let Some(ch) = self.peek_char() {
            if is_digit(ch) {
                self.advance_char();
                out.push(ch);
            } else if ch == '_' {
                self.advance_char();
                if !self.peek_char().is_some_and(&is_digit) {
                    return Err(EngineError::Lex {
                        message: "underscore in numeric literal must separate digits".to_string(),
                        span: Span::new(lit_start, self.pos),
                    });
                }
            } else {
                break;
            }
        }
        Ok(())
    }
}

const fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

const fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}
