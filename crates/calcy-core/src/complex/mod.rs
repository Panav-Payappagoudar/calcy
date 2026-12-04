//! Complex arithmetic and transcendental functions built on `num-complex`.

use crate::errors::EngineError;
use crate::numeric::{AngleMode, ensure_finite_f64};
use num_complex::Complex64;
use std::f64::consts::{LN_2, PI};

/// Verifies both real and imaginary components of a `Complex64` are finite.
pub fn check_complex(z: Complex64) -> Result<Complex64, EngineError> {
    if !z.re.is_finite() || !z.im.is_finite() {
        if z.re.is_infinite() || z.im.is_infinite() {
            return Err(EngineError::Overflow(
                "complex floating-point overflow".to_string(),
            ));
        }
        return Err(EngineError::DomainError(
            "complex operation produced non-finite NaN".to_string(),
        ));
    }
    Ok(Complex64::new(
        if z.re == 0.0 { 0.0 } else { z.re },
        if z.im == 0.0 { 0.0 } else { z.im },
    ))
}

pub fn add(a: Complex64, b: Complex64) -> Result<Complex64, EngineError> {
    check_complex(a + b)
}

pub fn sub(a: Complex64, b: Complex64) -> Result<Complex64, EngineError> {
    check_complex(a - b)
}

pub fn mul(a: Complex64, b: Complex64) -> Result<Complex64, EngineError> {
    check_complex(a * b)
}

pub fn div(a: Complex64, b: Complex64) -> Result<Complex64, EngineError> {
    if b.re == 0.0 && b.im == 0.0 {
        return Err(EngineError::DivisionByZero);
    }
    check_complex(a / b)
}

pub fn neg(a: Complex64) -> Result<Complex64, EngineError> {
    check_complex(-a)
}

pub fn pow(a: Complex64, b: Complex64) -> Result<Complex64, EngineError> {
    if a.re == 0.0 && a.im == 0.0 {
        if b.re == 0.0 && b.im == 0.0 {
            return Ok(Complex64::new(1.0, 0.0));
        }
        if b.re < 0.0 {
            return Err(EngineError::DivisionByZero);
        }
        if b.re > 0.0 && b.im == 0.0 {
            return Ok(Complex64::new(0.0, 0.0));
        }
    }
    check_complex(a.powc(b))
}

pub fn sqrt(z: Complex64) -> Result<Complex64, EngineError> {
    check_complex(z.sqrt())
}

pub fn cbrt(z: Complex64) -> Result<Complex64, EngineError> {
    if z.im == 0.0 {
        return check_complex(Complex64::new(z.re.cbrt(), 0.0));
    }
    check_complex(z.powf(1.0 / 3.0))
}

pub fn modulus(z: Complex64) -> Result<f64, EngineError> {
    ensure_finite_f64(z.norm())
}

pub fn arg(z: Complex64, mode: AngleMode) -> Result<f64, EngineError> {
    let rad = if z.re == 0.0 && z.im == 0.0 {
        0.0
    } else {
        z.arg()
    };
    ensure_finite_f64(mode.from_radians(rad))
}

#[must_use]
pub fn conj(z: Complex64) -> Complex64 {
    let c = z.conj();
    Complex64::new(c.re, if c.im == 0.0 { 0.0 } else { c.im })
}

#[must_use]
pub fn real(z: Complex64) -> f64 {
    if z.re == 0.0 { 0.0 } else { z.re }
}

#[must_use]
pub fn imag(z: Complex64) -> f64 {
    if z.im == 0.0 { 0.0 } else { z.im }
}

pub fn exp(z: Complex64) -> Result<Complex64, EngineError> {
    check_complex(z.exp())
}

pub fn exp2(z: Complex64) -> Result<Complex64, EngineError> {
    check_complex((z * LN_2).exp())
}

pub fn ln(z: Complex64) -> Result<Complex64, EngineError> {
    if z.re == 0.0 && z.im == 0.0 {
        return Err(EngineError::DomainError(
            "complex ln(0) is undefined".to_string(),
        ));
    }
    check_complex(z.ln())
}

pub fn log10(z: Complex64) -> Result<Complex64, EngineError> {
    if z.re == 0.0 && z.im == 0.0 {
        return Err(EngineError::DomainError(
            "complex log10(0) is undefined".to_string(),
        ));
    }
    check_complex(z.log10())
}

pub fn log2(z: Complex64) -> Result<Complex64, EngineError> {
    if z.re == 0.0 && z.im == 0.0 {
        return Err(EngineError::DomainError(
            "complex log2(0) is undefined".to_string(),
        ));
    }
    check_complex(z.ln() / LN_2)
}

pub fn log_base(z: Complex64, base: Complex64) -> Result<Complex64, EngineError> {
    if (z.re == 0.0 && z.im == 0.0) || (base.re == 0.0 && base.im == 0.0) {
        return Err(EngineError::DomainError(
            "complex log input and base must be non-zero".to_string(),
        ));
    }
    if (base.re - 1.0).abs() == 0.0 && base.im == 0.0 {
        return Err(EngineError::DomainError("log base cannot be 1".to_string()));
    }
    div(ln(z)?, ln(base)?)
}

fn to_rad_complex(z: Complex64, mode: AngleMode) -> Complex64 {
    match mode {
        AngleMode::Rad => z,
        AngleMode::Deg => z * (PI / 180.0),
    }
}

fn from_rad_complex(z: Complex64, mode: AngleMode) -> Complex64 {
    match mode {
        AngleMode::Rad => z,
        AngleMode::Deg => z * (180.0 / PI),
    }
}

pub fn sin(z: Complex64, mode: AngleMode) -> Result<Complex64, EngineError> {
    check_complex(to_rad_complex(z, mode).sin())
}

pub fn cos(z: Complex64, mode: AngleMode) -> Result<Complex64, EngineError> {
    check_complex(to_rad_complex(z, mode).cos())
}

pub fn tan(z: Complex64, mode: AngleMode) -> Result<Complex64, EngineError> {
    let rad = to_rad_complex(z, mode);
    let c = rad.cos();
    if c.norm() < 1e-15 {
        return Err(EngineError::DomainError(
            "complex tan pole encountered".to_string(),
        ));
    }
    check_complex(rad.tan())
}

pub fn asin(z: Complex64, mode: AngleMode) -> Result<Complex64, EngineError> {
    check_complex(from_rad_complex(z.asin(), mode))
}

pub fn acos(z: Complex64, mode: AngleMode) -> Result<Complex64, EngineError> {
    check_complex(from_rad_complex(z.acos(), mode))
}

pub fn atan(z: Complex64, mode: AngleMode) -> Result<Complex64, EngineError> {
    if (z.re == 0.0 && (z.im - 1.0).abs() < 1e-15) || (z.re == 0.0 && (z.im + 1.0).abs() < 1e-15) {
        return Err(EngineError::DomainError(
            "complex atan is undefined at +-i".to_string(),
        ));
    }
    check_complex(from_rad_complex(z.atan(), mode))
}

pub fn sinh(z: Complex64) -> Result<Complex64, EngineError> {
    check_complex(z.sinh())
}

pub fn cosh(z: Complex64) -> Result<Complex64, EngineError> {
    check_complex(z.cosh())
}

pub fn tanh(z: Complex64) -> Result<Complex64, EngineError> {
    check_complex(z.tanh())
}

pub fn asinh(z: Complex64) -> Result<Complex64, EngineError> {
    check_complex(z.asinh())
}

pub fn acosh(z: Complex64) -> Result<Complex64, EngineError> {
    check_complex(z.acosh())
}

pub fn atanh(z: Complex64) -> Result<Complex64, EngineError> {
    if (z.im == 0.0 && (z.re - 1.0).abs() < 1e-15) || (z.im == 0.0 && (z.re + 1.0).abs() < 1e-15) {
        return Err(EngineError::DomainError(
            "atanh is undefined at +-1".to_string(),
        ));
    }
    check_complex(z.atanh())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euler_identity_holds() {
        let i_pi = Complex64::new(0.0, PI);
        let res = add(exp(i_pi).expect("exp"), Complex64::new(1.0, 0.0)).expect("add");
        assert!(res.norm() < 1e-14);
    }

    #[test]
    fn complex_sqrt_negative_one() {
        let res = sqrt(Complex64::new(-1.0, 0.0)).expect("sqrt(-1)");
        assert!((res - Complex64::new(0.0, 1.0)).norm() < 1e-15);
    }
}
