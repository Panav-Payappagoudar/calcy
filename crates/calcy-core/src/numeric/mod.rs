//! Numeric representations, angle modes, numeric evaluation modes, and result types.

pub mod bigfloat;
pub mod rational;

use crate::errors::EngineError;
use crate::matrix::MatrixData;
use num_complex::Complex64;
use num_rational::BigRational;
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

pub use bigfloat::BigFloatValue;

/// Minimum configurable display precision.
pub const MIN_PRECISION: usize = 1;
/// Default display precision for standard evaluation.
pub const DEFAULT_PRECISION: usize = 12;
/// Maximum display precision for IEEE 754 `f64` (`Standard`) mode.
pub const MAX_STANDARD_PRECISION: usize = 17;
/// Maximum display precision for arbitrary-precision (`BigFloat`) mode.
pub const MAX_PRECISION: usize = 200;

/// Angular unit mode used by trigonometric and inverse trigonometric functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AngleMode {
    /// Radians (default).
    #[default]
    Rad,
    /// Degrees.
    Deg,
}

impl AngleMode {
    /// Converts a user-supplied angle into radians according to this mode.
    #[must_use]
    pub fn to_radians(self, angle: f64) -> f64 {
        match self {
            Self::Rad => angle,
            Self::Deg => angle.to_radians(),
        }
    }

    /// Converts an angle in radians into the configured unit mode.
    #[must_use]
    pub fn from_radians(self, radians: f64) -> f64 {
        match self {
            Self::Rad => radians,
            Self::Deg => radians.to_degrees(),
        }
    }
}

impl fmt::Display for AngleMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rad => write!(f, "rad"),
            Self::Deg => write!(f, "deg"),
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

/// Numeric evaluation mode determining how numbers and operations are represented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumericMode {
    /// Hardware IEEE 754 double-precision floating-point (`f64`).
    #[default]
    Standard,
    /// Software arbitrary-precision decimal floating-point (`astro-float`).
    BigFloat,
    /// Exact arbitrary-size rational fractions (`num-rational`).
    Rational,
    /// Complex numbers (`f64 + f64*i`).
    Complex,
}

impl fmt::Display for NumericMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Standard => write!(f, "standard"),
            Self::BigFloat => write!(f, "bigfloat"),
            Self::Rational => write!(f, "rational"),
            Self::Complex => write!(f, "complex"),
        }
    }
}

impl FromStr for NumericMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "standard" | "std" | "f64" | "float" => Ok(Self::Standard),
            "bigfloat" | "big" | "arbitrary" | "high" => Ok(Self::BigFloat),
            "rational" | "exact" | "fraction" | "frac" => Ok(Self::Rational),
            "complex" | "cmp" => Ok(Self::Complex),
            other => Err(format!(
                "invalid numeric mode '{other}' (expected 'standard', 'bigfloat', 'rational', or 'complex')"
            )),
        }
    }
}

/// Any mathematical value produced or stored by `calcy-core`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// IEEE 754 double-precision scalar.
    Real(f64),
    /// Arbitrary-precision floating-point scalar.
    BigFloat(BigFloatValue),
    /// Exact rational fraction.
    Rational(BigRational),
    /// Complex number (`a + bi`).
    Complex(Complex64),
    /// One-dimensional real numeric vector.
    Vector(Vec<f64>),
    /// Two-dimensional real matrix.
    Matrix(MatrixData),
}

impl Value {
    /// Extracts a real `f64` from any scalar `Value`.
    pub fn as_f64(&self) -> Result<f64, EngineError> {
        match self {
            Self::Real(v) => Ok(*v),
            Self::BigFloat(bf) => bf.to_f64(),
            Self::Rational(r) => r.to_f64().filter(|v| v.is_finite()).ok_or_else(|| {
                EngineError::Overflow("rational exceeds finite f64 range".to_string())
            }),
            Self::Complex(c) => {
                if c.im.abs() <= 1e-12 {
                    Ok(c.re)
                } else {
                    Err(EngineError::DomainError(
                        "expected a real number, got a complex number with non-zero imaginary part"
                            .to_string(),
                    ))
                }
            }
            Self::Vector(_) | Self::Matrix(_) => Err(EngineError::DomainError(
                "expected a scalar number, got a vector or matrix".to_string(),
            )),
        }
    }

    /// Converts a scalar `Value` into a complex number.
    pub fn as_complex(&self) -> Result<Complex64, EngineError> {
        match self {
            Self::Complex(c) => Ok(*c),
            Self::Real(_) | Self::BigFloat(_) | Self::Rational(_) => {
                Ok(Complex64::new(self.as_f64()?, 0.0))
            }
            Self::Vector(_) | Self::Matrix(_) => Err(EngineError::DomainError(
                "cannot convert a vector or matrix into a complex number".to_string(),
            )),
        }
    }

    /// Extracts an exact `BigRational` or finite decimal representation if compatible.
    pub fn as_rational(&self) -> Result<BigRational, EngineError> {
        match self {
            Self::Rational(r) => Ok(r.clone()),
            Self::Real(v) => rational::from_f64(*v),
            Self::BigFloat(bf) => rational::parse_decimal(&bf.to_raw_string()),
            Self::Complex(c) if c.im == 0.0 => rational::from_f64(c.re),
            _ => Err(EngineError::NonExactRational(
                "value cannot be represented as an exact rational".to_string(),
            )),
        }
    }

    /// Extracts a real vector slice if this value is a vector.
    pub fn as_vector(&self) -> Result<&[f64], EngineError> {
        match self {
            Self::Vector(v) => Ok(v),
            _ => Err(EngineError::DomainError("expected a vector".to_string())),
        }
    }

    /// Extracts a real matrix reference if this value is a matrix.
    pub fn as_matrix(&self) -> Result<&MatrixData, EngineError> {
        match self {
            Self::Matrix(m) => Ok(m),
            _ => Err(EngineError::DomainError("expected a matrix".to_string())),
        }
    }

    /// Returns a human-readable type label for diagnostics.
    #[must_use]
    pub const fn type_name(&self) -> &'static str {
        match self {
            Self::Real(_) => "real",
            Self::BigFloat(_) => "bigfloat",
            Self::Rational(_) => "rational",
            Self::Complex(_) => "complex",
            Self::Vector(_) => "vector",
            Self::Matrix(_) => "matrix",
        }
    }
}

/// Complete result produced by evaluating an expression or statement.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalResult {
    /// Computed mathematical value.
    pub value: Value,
    /// Mode used during evaluation.
    pub numeric_mode: NumericMode,
    /// Whether the result is mathematically exact (e.g., exact rational arithmetic).
    pub is_exact: bool,
}

impl EvalResult {
    /// Constructs a new `EvalResult`.
    #[must_use]
    pub const fn new(value: Value, numeric_mode: NumericMode, is_exact: bool) -> Self {
        Self {
            value,
            numeric_mode,
            is_exact,
        }
    }
}

/// Abstraction over a scalar numeric backend used by generic calculator helpers.
pub trait NumberBackend: Copy + Clone + Sized {
    /// Parses a literal string in this backend.
    fn from_literal(raw: &str) -> Result<Self, EngineError>;
    /// Wraps an `f64` value in this backend.
    fn from_f64(value: f64) -> Result<Self, EngineError>;
    /// Extracts an `f64` representation.
    fn to_f64(self) -> Result<f64, EngineError>;
    /// Checks finiteness of the value.
    fn check_finite(self) -> Result<Self, EngineError>;
    fn checked_add(self, rhs: Self) -> Result<Self, EngineError>;
    fn checked_sub(self, rhs: Self) -> Result<Self, EngineError>;
    fn checked_mul(self, rhs: Self) -> Result<Self, EngineError>;
    fn checked_div(self, rhs: Self) -> Result<Self, EngineError>;
    fn checked_rem(self, rhs: Self) -> Result<Self, EngineError>;
    fn checked_neg(self) -> Result<Self, EngineError>;
    fn checked_pow(self, exp: Self) -> Result<Self, EngineError>;
    fn checked_sqrt(self) -> Result<Self, EngineError>;
    fn checked_cbrt(self) -> Result<Self, EngineError>;
    fn checked_abs(self) -> Result<Self, EngineError>;
    fn checked_floor(self) -> Result<Self, EngineError>;
    fn checked_ceil(self) -> Result<Self, EngineError>;
    fn checked_round(self) -> Result<Self, EngineError>;
    fn checked_trunc(self) -> Result<Self, EngineError>;
    fn checked_ln(self) -> Result<Self, EngineError>;
    fn checked_log10(self) -> Result<Self, EngineError>;
    fn checked_log2(self) -> Result<Self, EngineError>;
    fn checked_exp(self) -> Result<Self, EngineError>;
    fn checked_exp2(self) -> Result<Self, EngineError>;
    fn checked_sin(self) -> Result<Self, EngineError>;
    fn checked_cos(self) -> Result<Self, EngineError>;
    fn checked_tan(self) -> Result<Self, EngineError>;
    fn checked_asin(self) -> Result<Self, EngineError>;
    fn checked_acos(self) -> Result<Self, EngineError>;
    fn checked_atan(self) -> Result<Self, EngineError>;
    fn checked_atan2(self, x: Self) -> Result<Self, EngineError>;
    fn checked_sinh(self) -> Result<Self, EngineError>;
    fn checked_cosh(self) -> Result<Self, EngineError>;
    fn checked_tanh(self) -> Result<Self, EngineError>;
    fn checked_asinh(self) -> Result<Self, EngineError>;
    fn checked_acosh(self) -> Result<Self, EngineError>;
    fn checked_atanh(self) -> Result<Self, EngineError>;
}

/// Hardware IEEE 754 `f64` backend with strict finiteness and domain checks.
pub type F64Backend = f64;

/// Ensures an `f64` value is finite, returning an appropriate `EngineError` otherwise.
pub fn ensure_finite_f64(value: f64) -> Result<f64, EngineError> {
    if value.is_nan() {
        Err(EngineError::DomainError(
            "operation produced non-finite NaN".to_string(),
        ))
    } else if value.is_infinite() {
        Err(EngineError::Overflow("floating-point overflow".to_string()))
    } else if value == 0.0 {
        Ok(0.0)
    } else {
        Ok(value)
    }
}

/// Parses a prefixed integer literal (`0x...`, `0b...`, `0o...`) into `i128`.
#[must_use]
pub fn parse_prefixed_int(raw: &str) -> Option<i128> {
    let cleaned = raw.trim().replace('_', "");
    if let Some(hex) = cleaned
        .strip_prefix("0x")
        .or_else(|| cleaned.strip_prefix("0X"))
    {
        i128::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = cleaned
        .strip_prefix("0b")
        .or_else(|| cleaned.strip_prefix("0B"))
    {
        i128::from_str_radix(bin, 2).ok()
    } else if let Some(oct) = cleaned
        .strip_prefix("0o")
        .or_else(|| cleaned.strip_prefix("0O"))
    {
        i128::from_str_radix(oct, 8).ok()
    } else {
        None
    }
}

impl NumberBackend for f64 {
    fn from_literal(raw: &str) -> Result<Self, EngineError> {
        if let Some(int_val) = parse_prefixed_int(raw) {
            return ensure_finite_f64(int_val as f64);
        }
        let normalized: String;
        let slice = if raw.contains('_') {
            normalized = raw.replace('_', "");
            &normalized
        } else {
            raw
        };
        let value: f64 = slice
            .parse()
            .map_err(|_| EngineError::DomainError(format!("invalid numeric literal '{raw}'")))?;
        ensure_finite_f64(value)
    }

    fn from_f64(value: f64) -> Result<Self, EngineError> {
        ensure_finite_f64(value)
    }

    fn to_f64(self) -> Result<f64, EngineError> {
        ensure_finite_f64(self)
    }

    fn check_finite(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self)
    }

    fn checked_add(self, rhs: Self) -> Result<Self, EngineError> {
        ensure_finite_f64(self + rhs)
    }

    fn checked_sub(self, rhs: Self) -> Result<Self, EngineError> {
        ensure_finite_f64(self - rhs)
    }

    fn checked_mul(self, rhs: Self) -> Result<Self, EngineError> {
        ensure_finite_f64(self * rhs)
    }

    fn checked_div(self, rhs: Self) -> Result<Self, EngineError> {
        if rhs == 0.0 {
            return Err(EngineError::DivisionByZero);
        }
        ensure_finite_f64(self / rhs)
    }

    fn checked_rem(self, rhs: Self) -> Result<Self, EngineError> {
        if rhs == 0.0 {
            return Err(EngineError::DivisionByZero);
        }
        ensure_finite_f64(self % rhs)
    }

    fn checked_neg(self) -> Result<Self, EngineError> {
        ensure_finite_f64(-self)
    }

    fn checked_pow(self, exp: Self) -> Result<Self, EngineError> {
        if self == 0.0 && exp < 0.0 {
            return Err(EngineError::DivisionByZero);
        }
        if self < 0.0 && exp.fract() != 0.0 {
            return Err(EngineError::DomainError(
                "cannot raise a negative real number to a fractional exponent; use complex mode"
                    .to_string(),
            ));
        }
        ensure_finite_f64(self.powf(exp))
    }

    fn checked_sqrt(self) -> Result<Self, EngineError> {
        if self < 0.0 {
            return Err(EngineError::DomainError(
                "sqrt input must be non-negative in real mode; use complex mode".to_string(),
            ));
        }
        ensure_finite_f64(self.sqrt())
    }

    fn checked_cbrt(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.cbrt())
    }

    fn checked_abs(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.abs())
    }

    fn checked_floor(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.floor())
    }

    fn checked_ceil(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.ceil())
    }

    fn checked_round(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.round())
    }

    fn checked_trunc(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.trunc())
    }

    fn checked_ln(self) -> Result<Self, EngineError> {
        if self <= 0.0 {
            return Err(EngineError::DomainError(
                "ln input must be greater than 0".to_string(),
            ));
        }
        ensure_finite_f64(self.ln())
    }

    fn checked_log10(self) -> Result<Self, EngineError> {
        if self <= 0.0 {
            return Err(EngineError::DomainError(
                "log10 input must be greater than 0".to_string(),
            ));
        }
        ensure_finite_f64(self.log10())
    }

    fn checked_log2(self) -> Result<Self, EngineError> {
        if self <= 0.0 {
            return Err(EngineError::DomainError(
                "log2 input must be greater than 0".to_string(),
            ));
        }
        ensure_finite_f64(self.log2())
    }

    fn checked_exp(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.exp())
    }

    fn checked_exp2(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.exp2())
    }

    fn checked_sin(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.sin())
    }

    fn checked_cos(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.cos())
    }

    fn checked_tan(self) -> Result<Self, EngineError> {
        let cos = self.cos();
        if cos.abs() < 1e-15 {
            return Err(EngineError::DomainError(
                "tan is undefined at odd multiples of pi/2 (90 deg)".to_string(),
            ));
        }
        ensure_finite_f64(self.tan())
    }

    fn checked_asin(self) -> Result<Self, EngineError> {
        if !(-1.0..=1.0).contains(&self) {
            return Err(EngineError::DomainError(
                "asin input must be in [-1, 1]".to_string(),
            ));
        }
        ensure_finite_f64(self.asin())
    }

    fn checked_acos(self) -> Result<Self, EngineError> {
        if !(-1.0..=1.0).contains(&self) {
            return Err(EngineError::DomainError(
                "acos input must be in [-1, 1]".to_string(),
            ));
        }
        ensure_finite_f64(self.acos())
    }

    fn checked_atan(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.atan())
    }

    fn checked_atan2(self, x: Self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.atan2(x))
    }

    fn checked_sinh(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.sinh())
    }

    fn checked_cosh(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.cosh())
    }

    fn checked_tanh(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.tanh())
    }

    fn checked_asinh(self) -> Result<Self, EngineError> {
        ensure_finite_f64(self.asinh())
    }

    fn checked_acosh(self) -> Result<Self, EngineError> {
        if self < 1.0 {
            return Err(EngineError::DomainError(
                "acosh input must be >= 1".to_string(),
            ));
        }
        ensure_finite_f64(self.acosh())
    }

    fn checked_atanh(self) -> Result<Self, EngineError> {
        if self <= -1.0 || self >= 1.0 {
            return Err(EngineError::DomainError(
                "atanh input must be in (-1, 1)".to_string(),
            ));
        }
        ensure_finite_f64(self.atanh())
    }
}
