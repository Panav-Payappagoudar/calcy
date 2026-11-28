use crate::constants::Constant;

/// Unary prefix operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Plus,
    Minus,
}

/// Binary infix operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
}

/// Postfix unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostfixOp {
    Factorial,
}

/// Abstract syntax tree node for a mathematical expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// Numeric literal represented in raw source form for backend independence.
    Number(String),
    /// Built-in mathematical constant (`pi`, `e`, `tau`, `phi`, `inf`, `nan`, `i`).
    Constant(Constant),
    /// Variable reference (including `ans`).
    Variable(String),
    /// Unary prefix operation (`+x`, `-x`).
    Unary { op: UnaryOp, expr: Box<Expr> },
    /// Binary operation (`a + b`, `a * b`, `a ^ b`, etc.).
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
    },
    /// Postfix operation (`n!`).
    Postfix { expr: Box<Expr>, op: PostfixOp },
    /// Function call (`sin(x)`, `atan2(y, x)`, `min(a, b, c)`).
    Call { name: String, args: Vec<Expr> },
    /// Variable assignment (`x = expr`).
    Assign { name: String, value: Box<Expr> },
    /// Vector literal (`[1, 2, 3]`) or nested row list (`[[1, 2], [3, 4]]`).
    Vector(Vec<Expr>),
    /// 2D Matrix literal (`[1, 2; 3, 4]`).
    Matrix(Vec<Vec<Expr>>),
    /// Explicit complex construction (`complex(re, im)`).
    Complex { real: Box<Expr>, imag: Box<Expr> },
}
