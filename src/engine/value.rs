use crate::engine::constants::Constant;
use crate::engine::errors::EngineError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Angle unit used by trigonometric and inverse trigonometric functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AngleMode {
    #[default]
    Rad,
    Deg,
}

impl fmt::Display for AngleMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rad => write!(f, "RAD"),
            Self::Deg => write!(f, "DEG"),
        }
    }
}

impl FromStr for AngleMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "rad" | "radian" | "radians" => Ok(Self::Rad),
            "deg" | "degree" | "degrees" => Ok(Self::Deg),
            other => Err(format!(
                "invalid angle mode '{other}' (expected 'rad' or 'deg')"
            )),
        }
    }
}

/// Abstraction over the numerical evaluation backend.
///
/// Keeping literal representation in the AST (`String`) and routing all
/// numerical operations through this trait ensures an arbitrary-precision
/// backend can be introduced later without rewriting the lexer or parser.
pub trait NumericBackend {
    type Value: Clone + fmt::Debug;

    /// Parses a validated numeric literal token into a backend value.
    fn parse_literal(raw: &str) -> Result<Self::Value, EngineError>;

    /// Returns the backend value for a built-in constant.
    fn constant(c: Constant) -> Self::Value;

    /// Unary negation.
    fn neg(v: &Self::Value) -> Result<Self::Value, EngineError>;

    /// Addition.
    fn add(a: &Self::Value, b: &Self::Value) -> Result<Self::Value, EngineError>;

    /// Subtraction.
    fn sub(a: &Self::Value, b: &Self::Value) -> Result<Self::Value, EngineError>;

    /// Multiplication.
    fn mul(a: &Self::Value, b: &Self::Value) -> Result<Self::Value, EngineError>;

    /// Division.
    fn div(a: &Self::Value, b: &Self::Value) -> Result<Self::Value, EngineError>;

    /// Remainder / modulo.
    fn rem(a: &Self::Value, b: &Self::Value) -> Result<Self::Value, EngineError>;

    /// Exponentiation `a ^ b`.
    fn pow(a: &Self::Value, b: &Self::Value) -> Result<Self::Value, EngineError>;

    /// Factorial `n!`.
    fn factorial(v: &Self::Value) -> Result<Self::Value, EngineError>;

    /// Calls a named mathematical function with evaluated arguments.
    fn call_function(
        name: &str,
        args: &[Self::Value],
        angle_mode: AngleMode,
    ) -> Result<Self::Value, EngineError>;
}

/// Standard IEEE-754 double-precision (`f64`) numerical backend.
#[derive(Debug, Clone, Copy, Default)]
pub struct F64Backend;

/// Checks an arithmetic/function output against finite inputs.
///
/// If both inputs were finite and the output became infinite, an overflow
/// error is reported. If any input was finite and the output became `NaN`, a
/// domain error is reported. If inputs already carried `inf` or `nan`
/// constants, IEEE-754 propagation is preserved unless explicitly undefined.
pub(crate) fn check_binary_result(
    a: f64,
    b: f64,
    result: f64,
    op_name: &str,
) -> Result<f64, EngineError> {
    if a.is_finite() && b.is_finite() {
        if result.is_infinite() {
            return Err(EngineError::Overflow(format!("{op_name} overflow")));
        }
        if result.is_nan() {
            return Err(EngineError::DomainError(format!(
                "{op_name} produced undefined result"
            )));
        }
    }
    Ok(normalize_zero(result))
}

/// Checks a unary operation output when its input was finite.
pub(crate) fn check_unary_result(
    input: f64,
    result: f64,
    op_name: &str,
) -> Result<f64, EngineError> {
    if input.is_finite() {
        if result.is_infinite() {
            return Err(EngineError::Overflow(format!("{op_name} overflow")));
        }
        if result.is_nan() {
            return Err(EngineError::DomainError(format!(
                "{op_name} input out of domain"
            )));
        }
    }
    Ok(normalize_zero(result))
}

/// Normalizes `-0.0` to `+0.0`.
#[inline]
pub(crate) fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

/// Parses a numeric literal (`decimal`, `scientific`, `0x...`, `0b...`, `0o...`) into `f64`.
pub fn parse_f64_literal(raw: &str) -> Result<f64, EngineError> {
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        return parse_radix_int(hex, 16, raw);
    }
    if let Some(bin) = raw.strip_prefix("0b").or_else(|| raw.strip_prefix("0B")) {
        return parse_radix_int(bin, 2, raw);
    }
    if let Some(oct) = raw.strip_prefix("0o").or_else(|| raw.strip_prefix("0O")) {
        return parse_radix_int(oct, 8, raw);
    }

    let val: f64 = raw
        .parse()
        .map_err(|_| EngineError::InvalidNumberLiteral(raw.to_string()))?;

    if val.is_infinite() {
        return Err(EngineError::Overflow(format!(
            "numeric literal '{raw}' overflows f64"
        )));
    }
    if val.is_nan() {
        return Err(EngineError::InvalidNumberLiteral(raw.to_string()));
    }
    Ok(normalize_zero(val))
}

fn parse_radix_int(digits: &str, radix: u32, raw: &str) -> Result<f64, EngineError> {
    if digits.is_empty() {
        return Err(EngineError::InvalidNumberLiteral(raw.to_string()));
    }
    let val = u128::from_str_radix(digits, radix)
        .map_err(|_| EngineError::Overflow(format!("integer literal '{raw}' is too large")))?;
    #[allow(clippy::cast_precision_loss)]
    let as_f64 = val as f64;
    if as_f64.is_infinite() {
        return Err(EngineError::Overflow(format!(
            "integer literal '{raw}' overflows f64"
        )));
    }
    Ok(as_f64)
}

impl NumericBackend for F64Backend {
    type Value = f64;

    fn parse_literal(raw: &str) -> Result<f64, EngineError> {
        parse_f64_literal(raw)
    }

    fn constant(c: Constant) -> f64 {
        c.as_f64()
    }

    fn neg(v: &f64) -> Result<f64, EngineError> {
        Ok(normalize_zero(-*v))
    }

    fn add(a: &f64, b: &f64) -> Result<f64, EngineError> {
        check_binary_result(*a, *b, *a + *b, "addition")
    }

    fn sub(a: &f64, b: &f64) -> Result<f64, EngineError> {
        check_binary_result(*a, *b, *a - *b, "subtraction")
    }

    fn mul(a: &f64, b: &f64) -> Result<f64, EngineError> {
        check_binary_result(*a, *b, *a * *b, "multiplication")
    }

    fn div(a: &f64, b: &f64) -> Result<f64, EngineError> {
        if *b == 0.0 {
            return Err(EngineError::DivisionByZero);
        }
        check_binary_result(*a, *b, *a / *b, "division")
    }

    fn rem(a: &f64, b: &f64) -> Result<f64, EngineError> {
        if *b == 0.0 {
            return Err(EngineError::DivisionByZero);
        }
        check_binary_result(*a, *b, *a % *b, "modulo")
    }

    fn pow(a: &f64, b: &f64) -> Result<f64, EngineError> {
        eval_pow(*a, *b)
    }

    fn factorial(v: &f64) -> Result<f64, EngineError> {
        eval_factorial(*v)
    }

    fn call_function(name: &str, args: &[f64], angle_mode: AngleMode) -> Result<f64, EngineError> {
        crate::engine::functions::evaluate(name, args, angle_mode)
    }
}

/// Safe exponentiation with explicit domain, zero-division, and overflow diagnostics.
pub(crate) fn eval_pow(base: f64, exp: f64) -> Result<f64, EngineError> {
    if base == 0.0 && exp < 0.0 {
        return Err(EngineError::DivisionByZero);
    }
    if base < 0.0 && exp.is_finite() && exp.fract() != 0.0 {
        return Err(EngineError::DomainError(
            "negative base raised to non-integer exponent".to_string(),
        ));
    }
    let result = base.powf(exp);
    check_binary_result(base, exp, result, "exponentiation")
}

/// Safe iterative factorial for non-negative integers up to `170` (`171!` overflows `f64`).
pub(crate) fn eval_factorial(v: f64) -> Result<f64, EngineError> {
    if v.is_nan() {
        return Ok(f64::NAN);
    }
    if v.is_infinite() {
        return if v.is_sign_negative() {
            Err(EngineError::DomainError(
                "factorial is undefined for negative numbers".to_string(),
            ))
        } else {
            Err(EngineError::Overflow(
                "factorial overflow (input > 170)".to_string(),
            ))
        };
    }
    if v < 0.0 {
        return Err(EngineError::DomainError(
            "factorial is undefined for negative numbers".to_string(),
        ));
    }
    if v.fract() != 0.0 {
        return Err(EngineError::DomainError(
            "factorial is only defined for non-negative integers".to_string(),
        ));
    }
    if v > 170.0 {
        return Err(EngineError::Overflow(
            "factorial overflow (maximum supported integer in f64 is 170)".to_string(),
        ));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = v as u64;
    let mut acc = 1.0_f64;
    for i in 2..=n {
        #[allow(clippy::cast_precision_loss)]
        {
            acc *= i as f64;
        }
    }
    Ok(acc)
}
