//! Exact arbitrary-size rational fraction backend (`num-rational`).

use crate::errors::EngineError;
use num_bigint::{BigInt, BigUint, Sign};
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

const MAX_DECIMAL_EXPONENT: i32 = 10_000;
const MAX_RATIONAL_POWER: i64 = 10_000;
const MAX_FACTORIAL_N: u64 = 5_000;
const MAX_RATIONAL_BITS: u64 = 65_536;

/// Parses an integer, radix-prefixed integer, or decimal literal string into an exact `BigRational`.
pub fn parse_decimal(raw: &str) -> Result<BigRational, EngineError> {
    if let Some(int_val) = crate::numeric::parse_prefixed_int(raw) {
        return Ok(BigRational::from_integer(BigInt::from(int_val)));
    }
    let cleaned = raw.trim().replace('_', "");
    if cleaned.is_empty() {
        return Err(EngineError::DomainError(format!(
            "invalid rational literal '{raw}'"
        )));
    }

    let (mantissa, exp10) = match cleaned.split_once(['e', 'E']) {
        Some((m, e)) => {
            let exp: i32 = e.parse().map_err(|_| {
                EngineError::DomainError(format!("invalid exponent in literal '{raw}'"))
            })?;
            (m, exp)
        }
        None => (cleaned.as_str(), 0),
    };

    let (negative, unsigned) = match mantissa.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mantissa.strip_prefix('+').unwrap_or(mantissa)),
    };

    let (whole, frac) = match unsigned.split_once('.') {
        Some((w, f)) => {
            if f.contains('.') || (w.is_empty() && f.is_empty()) {
                return Err(EngineError::DomainError(format!("invalid literal '{raw}'")));
            }
            (w, f)
        }
        None => (unsigned, ""),
    };

    if !whole.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return Err(EngineError::DomainError(format!("invalid literal '{raw}'")));
    }

    let mut digits = String::with_capacity(whole.len() + frac.len());
    digits.push_str(whole);
    digits.push_str(frac);
    if digits.is_empty() {
        return Err(EngineError::DomainError(format!("invalid literal '{raw}'")));
    }

    let net_exp = exp10 - (frac.len() as i32);
    if net_exp.abs() > MAX_DECIMAL_EXPONENT {
        return Err(EngineError::LimitExceeded(format!(
            "exponent in rational literal '{raw}' exceeds limit"
        )));
    }

    let mut numer: BigInt = digits
        .parse()
        .map_err(|_| EngineError::DomainError(format!("invalid literal '{raw}'")))?;
    if negative {
        numer = -numer;
    }

    let ten = BigInt::from(10u8);
    if net_exp >= 0 {
        let factor = ten.pow(net_exp as u32);
        Ok(BigRational::from_integer(numer * factor))
    } else {
        let denom = ten.pow((-net_exp) as u32);
        Ok(BigRational::new(numer, denom))
    }
}

/// Converts a finite `f64` into an exact IEEE-754 dyadic rational when possible.
pub fn from_f64(value: f64) -> Result<BigRational, EngineError> {
    if !value.is_finite() {
        return Err(EngineError::DomainError(
            "non-finite value cannot be represented as a rational".to_string(),
        ));
    }
    BigRational::from_float(value).ok_or_else(|| {
        EngineError::NonExactRational(
            "float cannot be represented as a finite rational".to_string(),
        )
    })
}

fn check_size(r: BigRational) -> Result<BigRational, EngineError> {
    if r.numer().bits() > MAX_RATIONAL_BITS || r.denom().bits() > MAX_RATIONAL_BITS {
        return Err(EngineError::LimitExceeded(
            "rational numerator or denominator exceeds bit limit".to_string(),
        ));
    }
    Ok(r)
}

pub fn add(a: &BigRational, b: &BigRational) -> Result<BigRational, EngineError> {
    check_size(a + b)
}

pub fn sub(a: &BigRational, b: &BigRational) -> Result<BigRational, EngineError> {
    check_size(a - b)
}

pub fn mul(a: &BigRational, b: &BigRational) -> Result<BigRational, EngineError> {
    check_size(a * b)
}

pub fn div(a: &BigRational, b: &BigRational) -> Result<BigRational, EngineError> {
    if b.is_zero() {
        return Err(EngineError::DivisionByZero);
    }
    check_size(a / b)
}

pub fn rem(a: &BigRational, b: &BigRational) -> Result<BigRational, EngineError> {
    if b.is_zero() {
        return Err(EngineError::DivisionByZero);
    }
    let q = (a / b).trunc();
    check_size(a - &(q * b))
}

#[must_use]
pub fn neg(a: &BigRational) -> BigRational {
    -a
}

#[must_use]
pub fn abs(a: &BigRational) -> BigRational {
    a.abs()
}

#[must_use]
pub fn floor(a: &BigRational) -> BigRational {
    a.floor()
}

#[must_use]
pub fn ceil(a: &BigRational) -> BigRational {
    a.ceil()
}

#[must_use]
pub fn trunc(a: &BigRational) -> BigRational {
    a.trunc()
}

#[must_use]
pub fn round(a: &BigRational) -> BigRational {
    a.round()
}

#[must_use]
pub fn min(a: &BigRational, b: &BigRational) -> BigRational {
    if a <= b { a.clone() } else { b.clone() }
}

#[must_use]
pub fn max(a: &BigRational, b: &BigRational) -> BigRational {
    if a >= b { a.clone() } else { b.clone() }
}

/// Raises `a` to exact rational exponent `b`, returning `NonExactRational` for irrational roots.
pub fn pow(a: &BigRational, b: &BigRational) -> Result<BigRational, EngineError> {
    if b.is_integer() {
        let exp = b.to_integer();
        let e = exp.to_i64().ok_or_else(|| {
            EngineError::LimitExceeded(
                "rational exponent exceeds supported integer range".to_string(),
            )
        })?;
        if e.abs() > MAX_RATIONAL_POWER {
            return Err(EngineError::LimitExceeded(format!(
                "exponent {e} exceeds rational power limit ({MAX_RATIONAL_POWER})"
            )));
        }
        if a.is_zero() && e < 0 {
            return Err(EngineError::DivisionByZero);
        }
        if a.is_zero() && e == 0 {
            return Ok(BigRational::one());
        }
        let mag = e.unsigned_abs() as u32;
        if a.numer().bits().saturating_mul(u64::from(mag)) > MAX_RATIONAL_BITS
            || a.denom().bits().saturating_mul(u64::from(mag)) > MAX_RATIONAL_BITS
        {
            return Err(EngineError::LimitExceeded(
                "rational power result exceeds bit limit".to_string(),
            ));
        }
        let out = if e >= 0 {
            a.pow(e as i32)
        } else {
            let inv = BigRational::new(a.denom().clone(), a.numer().clone());
            inv.pow((-e) as i32)
        };
        return check_size(out);
    }

    let q = b.denom().to_u32().ok_or_else(|| {
        EngineError::NonExactRational("irrational or non-exact power in rational mode".to_string())
    })?;
    let p = b.numer().to_i64().ok_or_else(|| {
        EngineError::LimitExceeded("exponent exceeds supported integer range".to_string())
    })?;
    if q == 0 || p.abs() > MAX_RATIONAL_POWER {
        return Err(EngineError::NonExactRational(
            "exponent cannot be evaluated exactly in rational mode".to_string(),
        ));
    }
    let root = exact_nth_root(a, q)?;
    pow(&root, &BigRational::from_integer(BigInt::from(p)))
}

/// Computes the exact square root if both numerator and denominator are perfect squares.
pub fn sqrt(a: &BigRational) -> Result<BigRational, EngineError> {
    if a.is_negative() {
        return Err(EngineError::DomainError(
            "sqrt input must be non-negative in rational mode".to_string(),
        ));
    }
    exact_nth_root(a, 2)
}

/// Computes the exact cube root if both numerator and denominator are perfect cubes.
pub fn cbrt(a: &BigRational) -> Result<BigRational, EngineError> {
    if a.is_negative() {
        let neg_root = exact_nth_root(&(-a), 3)?;
        Ok(-neg_root)
    } else {
        exact_nth_root(a, 3)
    }
}

fn exact_nth_root(a: &BigRational, n: u32) -> Result<BigRational, EngineError> {
    if a.is_zero() {
        return Ok(BigRational::zero());
    }
    if a.is_negative() && n.is_multiple_of(2) {
        return Err(EngineError::DomainError(
            "even root of a negative number is not real".to_string(),
        ));
    }
    let (sign, abs_num) = if a.numer().is_negative() {
        (Sign::Minus, (-a.numer()).to_biguint().unwrap_or_default())
    } else {
        (Sign::Plus, a.numer().to_biguint().unwrap_or_default())
    };
    let abs_den = a.denom().to_biguint().unwrap_or_default();

    let rn = exact_uint_root(&abs_num, n).ok_or_else(|| {
        EngineError::NonExactRational("number does not have an exact rational root".to_string())
    })?;
    let rd = exact_uint_root(&abs_den, n).ok_or_else(|| {
        EngineError::NonExactRational("number does not have an exact rational root".to_string())
    })?;

    let signed_num = BigInt::from_biguint(sign, rn);
    let signed_den = BigInt::from_biguint(Sign::Plus, rd);
    Ok(BigRational::new(signed_num, signed_den))
}

fn exact_uint_root(val: &BigUint, n: u32) -> Option<BigUint> {
    let root = val.nth_root(n);
    if &root.pow(n) == val {
        Some(root)
    } else {
        None
    }
}

pub fn factorial(a: &BigRational) -> Result<BigRational, EngineError> {
    if !a.is_integer() || a.is_negative() {
        return Err(EngineError::DomainError(
            "factorial input must be a non-negative integer".to_string(),
        ));
    }
    let n = a
        .to_integer()
        .to_u64()
        .ok_or_else(|| EngineError::LimitExceeded("factorial argument too large".to_string()))?;
    if n > MAX_FACTORIAL_N {
        return Err(EngineError::LimitExceeded(format!(
            "factorial input {n} exceeds rational limit ({MAX_FACTORIAL_N})"
        )));
    }
    let mut acc = BigInt::one();
    for k in 2..=n {
        acc *= k;
    }
    Ok(BigRational::from_integer(acc))
}

/// Computes the exact greatest common divisor of two `BigInt` values.
#[must_use]
pub fn gcd_bigint(a: &BigInt, b: &BigInt) -> BigInt {
    let mut x = a.abs();
    let mut y = b.abs();
    while !y.is_zero() {
        let r = &x % &y;
        x = y;
        y = r;
    }
    x
}

/// Computes the exact least common multiple of two `BigInt` values.
#[must_use]
pub fn lcm_bigint(a: &BigInt, b: &BigInt) -> BigInt {
    if a.is_zero() || b.is_zero() {
        return BigInt::zero();
    }
    let g = gcd_bigint(a, b);
    (a / g).abs() * b.abs()
}

pub fn gcd(a: &BigRational, b: &BigRational) -> Result<BigRational, EngineError> {
    if !a.is_integer() || !b.is_integer() {
        return Err(EngineError::DomainError(
            "gcd inputs must be integers".to_string(),
        ));
    }
    Ok(BigRational::from_integer(gcd_bigint(
        &a.to_integer(),
        &b.to_integer(),
    )))
}

pub fn lcm(a: &BigRational, b: &BigRational) -> Result<BigRational, EngineError> {
    if !a.is_integer() || !b.is_integer() {
        return Err(EngineError::DomainError(
            "lcm inputs must be integers".to_string(),
        ));
    }
    Ok(BigRational::from_integer(lcm_bigint(
        &a.to_integer(),
        &b.to_integer(),
    )))
}

pub fn npr(n: &BigRational, r: &BigRational) -> Result<BigRational, EngineError> {
    let (nv, rv) = extract_nr(n, r, "nPr")?;
    let mut acc = BigInt::one();
    for k in 0..rv {
        acc *= nv - k;
    }
    Ok(BigRational::from_integer(acc))
}

pub fn ncr(n: &BigRational, r: &BigRational) -> Result<BigRational, EngineError> {
    let (nv, rv) = extract_nr(n, r, "nCr")?;
    let k_max = rv.min(nv - rv);
    let mut acc = BigInt::one();
    for k in 1..=k_max {
        acc *= nv - k_max + k;
        acc /= k;
    }
    Ok(BigRational::from_integer(acc))
}

fn extract_nr(n: &BigRational, r: &BigRational, name: &str) -> Result<(u64, u64), EngineError> {
    if !n.is_integer() || !r.is_integer() || n.is_negative() || r.is_negative() {
        return Err(EngineError::DomainError(format!(
            "{name} requires non-negative integers"
        )));
    }
    let nv = n
        .to_integer()
        .to_u64()
        .ok_or_else(|| EngineError::Overflow(format!("{name} n overflow")))?;
    let rv = r
        .to_integer()
        .to_u64()
        .ok_or_else(|| EngineError::Overflow(format!("{name} r overflow")))?;
    if rv > nv {
        return Err(EngineError::DomainError(format!(
            "{name} requires 0 <= r <= n"
        )));
    }
    if nv > 100_000 || rv.min(nv - rv) > MAX_FACTORIAL_N {
        return Err(EngineError::LimitExceeded(format!(
            "{name} arguments exceed rational computation limit"
        )));
    }
    Ok((nv, rv))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_addition_is_exact() {
        let a = parse_decimal("0.1").expect("0.1");
        let b = parse_decimal("0.2").expect("0.2");
        let sum = add(&a, &b).expect("sum");
        assert_eq!(sum, BigRational::new(BigInt::from(3), BigInt::from(10)));
    }

    #[test]
    fn exact_root_and_irrational_rejection() {
        let nine_quarters = parse_decimal("2.25").expect("2.25");
        let r = sqrt(&nine_quarters).expect("exact sqrt");
        assert_eq!(r, BigRational::new(BigInt::from(3), BigInt::from(2)));

        let two = parse_decimal("2").expect("2");
        assert!(matches!(sqrt(&two), Err(EngineError::NonExactRational(_))));
    }
}
