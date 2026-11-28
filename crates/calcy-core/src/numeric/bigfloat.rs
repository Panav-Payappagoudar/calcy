//! Arbitrary-precision floating-point backend powered by `astro-float`.

use crate::errors::EngineError;
use crate::numeric::rational::{gcd_bigint, lcm_bigint};
use crate::numeric::{AngleMode, MAX_PRECISION, MIN_PRECISION};
use astro_float::{BigFloat, Consts, Radix, RoundingMode};
use num_bigint::{BigInt, Sign as BigIntSign};

const MAX_FACTORIAL_N: u64 = 5_000;
const MAX_COMBINATORIAL_N: u64 = 100_000;

/// Arbitrary-precision floating-point scalar together with its target decimal precision.
#[derive(Debug, Clone)]
pub struct BigFloatValue {
    inner: BigFloat,
    dec_precision: usize,
}

impl PartialEq for BigFloatValue {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}

impl BigFloatValue {
    /// Wraps an already-validated `BigFloat`.
    #[must_use]
    pub const fn new(inner: BigFloat, dec_precision: usize) -> Self {
        Self {
            inner,
            dec_precision,
        }
    }

    /// Returns the underlying `astro_float::BigFloat`.
    #[must_use]
    pub const fn inner(&self) -> &BigFloat {
        &self.inner
    }

    /// Returns the decimal precision associated with this value.
    #[must_use]
    pub const fn dec_precision(&self) -> usize {
        self.dec_precision
    }

    /// Formats the internal full-precision value in base-10 scientific string form.
    #[must_use]
    pub fn to_raw_string(&self) -> String {
        let Ok(mut cc) = Consts::new() else {
            return self.inner.to_string();
        };
        self.inner
            .format(Radix::Dec, RoundingMode::ToEven, &mut cc)
            .unwrap_or_else(|_| self.inner.to_string())
    }

    /// Approximates this arbitrary-precision value as an `f64` for interop with vectors/units.
    pub fn to_f64(&self) -> Result<f64, EngineError> {
        let s = self.to_raw_string();
        let val: f64 = s
            .parse()
            .map_err(|_| EngineError::Overflow("value exceeds f64 range".to_string()))?;
        if val.is_nan() {
            Err(EngineError::DomainError(
                "arbitrary-precision value produced NaN".to_string(),
            ))
        } else if val.is_infinite() {
            Err(EngineError::Overflow(
                "value exceeds finite f64 range".to_string(),
            ))
        } else {
            Ok(val)
        }
    }
}

/// Converts a decimal precision into an internal working bit precision with guard bits.
#[must_use]
pub fn working_bits(dec_precision: usize) -> usize {
    let clamped = dec_precision.clamp(MIN_PRECISION, MAX_PRECISION);
    ((clamped + 24) * 4).max(128).div_ceil(64) * 64
}

fn validate_bf(val: BigFloat, dec_precision: usize) -> Result<BigFloatValue, EngineError> {
    if let Some(err) = val.err() {
        return Err(match err {
            astro_float::Error::ExponentOverflow(_) => {
                EngineError::Overflow("arbitrary-precision exponent overflow".to_string())
            }
            astro_float::Error::DivisionByZero => EngineError::DivisionByZero,
            astro_float::Error::InvalidArgument => EngineError::DomainError(
                "invalid domain for arbitrary-precision operation".to_string(),
            ),
            other => {
                EngineError::DomainError(format!("arbitrary-precision arithmetic error: {other:?}"))
            }
        });
    }
    if val.is_nan() {
        return Err(EngineError::DomainError(
            "arbitrary-precision operation produced NaN".to_string(),
        ));
    }
    if val.is_inf() {
        return Err(EngineError::Overflow(
            "arbitrary-precision result is infinite".to_string(),
        ));
    }
    Ok(BigFloatValue::new(val, dec_precision))
}

/// Holds the cached mathematical constants table and precision settings for `BigFloat` evaluation.
#[derive(Debug)]
pub struct BigFloatContext {
    consts: Consts,
    dec_precision: usize,
    bits: usize,
}

impl Clone for BigFloatContext {
    fn clone(&self) -> Self {
        Self::new(self.dec_precision)
    }
}

impl BigFloatContext {
    /// Builds a new arbitrary-precision context for the requested decimal digits.
    #[must_use]
    pub fn new(dec_precision: usize) -> Self {
        let clamped = dec_precision.clamp(MIN_PRECISION, MAX_PRECISION);
        let consts = Consts::new()
            .unwrap_or_else(|_| panic!("failed to initialize astro-float constant cache"));
        Self {
            consts,
            dec_precision: clamped,
            bits: working_bits(clamped),
        }
    }

    /// Updates the decimal precision of this context.
    pub fn set_precision(&mut self, dec_precision: usize) {
        let clamped = dec_precision.clamp(MIN_PRECISION, MAX_PRECISION);
        self.dec_precision = clamped;
        self.bits = working_bits(clamped);
    }

    /// Returns the configured decimal precision.
    #[must_use]
    pub const fn dec_precision(&self) -> usize {
        self.dec_precision
    }

    /// Returns the working bit precision.
    #[must_use]
    pub const fn bits(&self) -> usize {
        self.bits
    }

    /// Parses a decimal or radix-prefixed integer literal cleanly without binary `f64` rounding.
    pub fn parse(&mut self, raw: &str) -> Result<BigFloatValue, EngineError> {
        if let Some(int_val) = crate::numeric::parse_prefixed_int(raw) {
            return self.parse(&int_val.to_string());
        }
        let cleaned;
        let s = if raw.contains('_') {
            cleaned = raw.replace('_', "");
            &cleaned
        } else {
            raw
        };
        let bf = BigFloat::parse(
            s,
            Radix::Dec,
            self.bits,
            RoundingMode::ToEven,
            &mut self.consts,
        );
        if bf.is_nan() {
            return Err(EngineError::DomainError(format!(
                "invalid arbitrary-precision number '{raw}'"
            )));
        }
        validate_bf(bf, self.dec_precision)
    }

    /// Converts an `f64` scalar into `BigFloatValue`.
    pub fn from_f64(&self, value: f64) -> Result<BigFloatValue, EngineError> {
        if !value.is_finite() {
            return Err(EngineError::DomainError(
                "cannot convert non-finite f64 into BigFloat".to_string(),
            ));
        }
        validate_bf(BigFloat::from_f64(value, self.bits), self.dec_precision)
    }

    /// Converts a `u64` scalar into `BigFloatValue`.
    #[must_use]
    pub fn from_u64(&self, value: u64) -> BigFloatValue {
        BigFloatValue::new(BigFloat::from_u64(value, self.bits), self.dec_precision)
    }

    /// Converts an `i64` scalar into `BigFloatValue`.
    #[must_use]
    pub fn from_i64(&self, value: i64) -> BigFloatValue {
        BigFloatValue::new(BigFloat::from_i64(value, self.bits), self.dec_precision)
    }

    /// Computes pi at the active working precision.
    #[must_use]
    pub fn pi(&mut self) -> BigFloatValue {
        BigFloatValue::new(
            self.consts.pi(self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    /// Computes Euler's number at the active working precision.
    #[must_use]
    pub fn e(&mut self) -> BigFloatValue {
        BigFloatValue::new(
            self.consts.e(self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    /// Computes tau = 2*pi at the active working precision.
    #[must_use]
    pub fn tau(&mut self) -> BigFloatValue {
        let two = BigFloat::from_word(2, self.bits);
        let pi = self.consts.pi(self.bits, RoundingMode::ToEven);
        BigFloatValue::new(
            pi.mul(&two, self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    /// Computes the golden ratio `(1 + sqrt(5)) / 2` at working precision.
    #[must_use]
    pub fn phi(&mut self) -> BigFloatValue {
        let one = BigFloat::from_word(1, self.bits);
        let two = BigFloat::from_word(2, self.bits);
        let five = BigFloat::from_word(5, self.bits);
        let sqrt5 = five.sqrt(self.bits, RoundingMode::ToEven);
        let val = one.add(&sqrt5, self.bits, RoundingMode::ToEven).div(
            &two,
            self.bits,
            RoundingMode::ToEven,
        );
        BigFloatValue::new(val, self.dec_precision)
    }

    pub fn add(&self, a: &BigFloatValue, b: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner.add(&b.inner, self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    pub fn sub(&self, a: &BigFloatValue, b: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner.sub(&b.inner, self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    pub fn mul(&self, a: &BigFloatValue, b: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner.mul(&b.inner, self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    pub fn div(&self, a: &BigFloatValue, b: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        if b.inner.is_zero() {
            return Err(EngineError::DivisionByZero);
        }
        validate_bf(
            a.inner.div(&b.inner, self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    pub fn rem(&self, a: &BigFloatValue, b: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        if b.inner.is_zero() {
            return Err(EngineError::DivisionByZero);
        }
        validate_bf(a.inner.rem(&b.inner), self.dec_precision)
    }

    pub fn neg(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(a.inner.neg(), self.dec_precision)
    }

    pub fn pow(
        &mut self,
        a: &BigFloatValue,
        b: &BigFloatValue,
    ) -> Result<BigFloatValue, EngineError> {
        if a.inner.is_zero() {
            if b.inner.is_zero() {
                return Ok(self.from_u64(1));
            }
            if b.inner.is_negative() {
                return Err(EngineError::DivisionByZero);
            }
            return Ok(self.from_u64(0));
        }
        if a.inner.is_negative() && !b.inner.is_int() {
            return Err(EngineError::DomainError(
                "cannot raise a negative real number to a fractional exponent; use complex mode"
                    .to_string(),
            ));
        }
        if a.inner.is_negative() && b.inner.is_int() {
            let pos = a.inner.abs();
            let mag = pos.pow(&b.inner, self.bits, RoundingMode::ToEven, &mut self.consts);
            let two = BigFloat::from_word(2, self.bits);
            let parity = b.inner.rem(&two);
            let signed = if parity.is_zero() { mag } else { mag.neg() };
            return validate_bf(signed, self.dec_precision);
        }
        validate_bf(
            a.inner
                .pow(&b.inner, self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn sqrt(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        if a.inner.is_negative() {
            return Err(EngineError::DomainError(
                "sqrt input must be non-negative in real mode".to_string(),
            ));
        }
        validate_bf(
            a.inner.sqrt(self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    pub fn cbrt(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner.cbrt(self.bits, RoundingMode::ToEven),
            self.dec_precision,
        )
    }

    pub fn abs(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(a.inner.abs(), self.dec_precision)
    }

    pub fn floor(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(a.inner.floor(), self.dec_precision)
    }

    pub fn ceil(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(a.inner.ceil(), self.dec_precision)
    }

    pub fn round(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(a.inner.round(0, RoundingMode::FromZero), self.dec_precision)
    }

    pub fn trunc(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(a.inner.int(), self.dec_precision)
    }

    pub fn ln(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        if a.inner.is_zero() || a.inner.is_negative() {
            return Err(EngineError::DomainError(
                "ln input must be greater than 0".to_string(),
            ));
        }
        validate_bf(
            a.inner
                .ln(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn log10(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        if a.inner.is_zero() || a.inner.is_negative() {
            return Err(EngineError::DomainError(
                "log10 input must be greater than 0".to_string(),
            ));
        }
        validate_bf(
            a.inner
                .log10(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn log2(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        if a.inner.is_zero() || a.inner.is_negative() {
            return Err(EngineError::DomainError(
                "log2 input must be greater than 0".to_string(),
            ));
        }
        validate_bf(
            a.inner
                .log2(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn log_base(
        &mut self,
        x: &BigFloatValue,
        base: &BigFloatValue,
    ) -> Result<BigFloatValue, EngineError> {
        if x.inner.is_zero() || x.inner.is_negative() {
            return Err(EngineError::DomainError(
                "log value must be greater than 0".to_string(),
            ));
        }
        let one = BigFloat::from_word(1, self.bits);
        if base.inner.is_zero() || base.inner.is_negative() || base.inner == one {
            return Err(EngineError::DomainError(
                "log base must be > 0 and != 1".to_string(),
            ));
        }
        validate_bf(
            x.inner.log(
                &base.inner,
                self.bits,
                RoundingMode::ToEven,
                &mut self.consts,
            ),
            self.dec_precision,
        )
    }

    pub fn exp(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner
                .exp(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn exp2(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        let two = self.from_u64(2);
        self.pow(&two, a)
    }

    fn angle_to_radians(&mut self, a: &BigFloat, mode: AngleMode) -> BigFloat {
        match mode {
            AngleMode::Rad => a.clone(),
            AngleMode::Deg => {
                let pi = self.consts.pi(self.bits, RoundingMode::ToEven);
                let d180 = BigFloat::from_word(180, self.bits);
                a.mul(&pi, self.bits, RoundingMode::ToEven).div(
                    &d180,
                    self.bits,
                    RoundingMode::ToEven,
                )
            }
        }
    }

    fn radians_to_angle(&mut self, r: &BigFloat, mode: AngleMode) -> BigFloat {
        match mode {
            AngleMode::Rad => r.clone(),
            AngleMode::Deg => {
                let pi = self.consts.pi(self.bits, RoundingMode::ToEven);
                let d180 = BigFloat::from_word(180, self.bits);
                r.mul(&d180, self.bits, RoundingMode::ToEven).div(
                    &pi,
                    self.bits,
                    RoundingMode::ToEven,
                )
            }
        }
    }

    pub fn sin(
        &mut self,
        a: &BigFloatValue,
        mode: AngleMode,
    ) -> Result<BigFloatValue, EngineError> {
        if mode == AngleMode::Deg && a.inner.is_int() {
            let rem = a.inner.rem(&BigFloat::from_word(180, self.bits));
            if rem.is_zero() {
                return Ok(self.from_u64(0));
            }
        }
        let rad = self.angle_to_radians(&a.inner, mode);
        validate_bf(
            rad.sin(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn cos(
        &mut self,
        a: &BigFloatValue,
        mode: AngleMode,
    ) -> Result<BigFloatValue, EngineError> {
        if mode == AngleMode::Deg && a.inner.is_int() {
            let rem = a.inner.abs().rem(&BigFloat::from_word(180, self.bits));
            if rem == BigFloat::from_word(90, self.bits) {
                return Ok(self.from_u64(0));
            }
        }
        let rad = self.angle_to_radians(&a.inner, mode);
        validate_bf(
            rad.cos(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn tan(
        &mut self,
        a: &BigFloatValue,
        mode: AngleMode,
    ) -> Result<BigFloatValue, EngineError> {
        let rad = self.angle_to_radians(&a.inner, mode);
        let c = rad.cos(self.bits, RoundingMode::ToEven, &mut self.consts);
        let tiny = BigFloat::from_f64(1e-30, self.bits);
        if c.abs().cmp(&tiny) == Some(-1) || c.is_zero() {
            return Err(EngineError::DomainError(
                "tan is undefined at odd multiples of pi/2 (90 deg)".to_string(),
            ));
        }
        validate_bf(
            rad.tan(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn asin(
        &mut self,
        a: &BigFloatValue,
        mode: AngleMode,
    ) -> Result<BigFloatValue, EngineError> {
        let one = BigFloat::from_word(1, self.bits);
        if a.inner.abs().cmp(&one) == Some(1) {
            return Err(EngineError::DomainError(
                "asin input must be in [-1, 1]".to_string(),
            ));
        }
        let rad = a
            .inner
            .asin(self.bits, RoundingMode::ToEven, &mut self.consts);
        let out = self.radians_to_angle(&rad, mode);
        validate_bf(out, self.dec_precision)
    }

    pub fn acos(
        &mut self,
        a: &BigFloatValue,
        mode: AngleMode,
    ) -> Result<BigFloatValue, EngineError> {
        let one = BigFloat::from_word(1, self.bits);
        if a.inner.abs().cmp(&one) == Some(1) {
            return Err(EngineError::DomainError(
                "acos input must be in [-1, 1]".to_string(),
            ));
        }
        let rad = a
            .inner
            .acos(self.bits, RoundingMode::ToEven, &mut self.consts);
        let out = self.radians_to_angle(&rad, mode);
        validate_bf(out, self.dec_precision)
    }

    pub fn atan(
        &mut self,
        a: &BigFloatValue,
        mode: AngleMode,
    ) -> Result<BigFloatValue, EngineError> {
        let rad = a
            .inner
            .atan(self.bits, RoundingMode::ToEven, &mut self.consts);
        let out = self.radians_to_angle(&rad, mode);
        validate_bf(out, self.dec_precision)
    }

    pub fn atan2(
        &mut self,
        y: &BigFloatValue,
        x: &BigFloatValue,
        mode: AngleMode,
    ) -> Result<BigFloatValue, EngineError> {
        if x.inner.is_zero() && y.inner.is_zero() {
            return Ok(self.from_u64(0));
        }
        let pi = self.consts.pi(self.bits, RoundingMode::ToEven);
        let two = BigFloat::from_word(2, self.bits);
        let half_pi = pi.div(&two, self.bits, RoundingMode::ToEven);

        let rad = if x.inner.is_zero() {
            if y.inner.is_positive() {
                half_pi
            } else {
                half_pi.neg()
            }
        } else {
            let ratio = y.inner.div(&x.inner, self.bits, RoundingMode::ToEven);
            let base = ratio.atan(self.bits, RoundingMode::ToEven, &mut self.consts);
            if x.inner.is_positive() {
                base
            } else if y.inner.is_negative() {
                base.sub(&pi, self.bits, RoundingMode::ToEven)
            } else {
                base.add(&pi, self.bits, RoundingMode::ToEven)
            }
        };

        let out = self.radians_to_angle(&rad, mode);
        validate_bf(out, self.dec_precision)
    }

    pub fn sinh(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner
                .sinh(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn cosh(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner
                .cosh(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn tanh(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner
                .tanh(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn asinh(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(
            a.inner
                .asinh(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn acosh(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        let one = BigFloat::from_word(1, self.bits);
        if a.inner.cmp(&one) == Some(-1) {
            return Err(EngineError::DomainError(
                "acosh input must be >= 1".to_string(),
            ));
        }
        validate_bf(
            a.inner
                .acosh(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn atanh(&mut self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        let one = BigFloat::from_word(1, self.bits);
        if a.inner.abs().cmp(&one) != Some(-1) {
            return Err(EngineError::DomainError(
                "atanh input must be in (-1, 1)".to_string(),
            ));
        }
        validate_bf(
            a.inner
                .atanh(self.bits, RoundingMode::ToEven, &mut self.consts),
            self.dec_precision,
        )
    }

    pub fn min(&self, a: &BigFloatValue, b: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(a.inner.min(&b.inner), self.dec_precision)
    }

    pub fn max(&self, a: &BigFloatValue, b: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        validate_bf(a.inner.max(&b.inner), self.dec_precision)
    }

    /// Computes $n!$ in arbitrary precision for non-negative integers $0 \le n \le 5000$.
    pub fn factorial(&self, a: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        let n = parse_u64_exact(a, "factorial input")?;
        if n > MAX_FACTORIAL_N {
            return Err(EngineError::LimitExceeded(format!(
                "factorial input {n} exceeds arbitrary-precision limit ({MAX_FACTORIAL_N})"
            )));
        }
        let mut acc = BigFloat::from_word(1, self.bits);
        for k in 2..=n {
            acc = acc.mul(
                &BigFloat::from_u64(k, self.bits),
                self.bits,
                RoundingMode::ToEven,
            );
        }
        validate_bf(acc, self.dec_precision)
    }

    /// Computes gcd(a, b) on integer `BigFloat` arguments.
    pub fn gcd(
        &mut self,
        a: &BigFloatValue,
        b: &BigFloatValue,
    ) -> Result<BigFloatValue, EngineError> {
        let ia = parse_bigint_exact(a, "gcd input")?;
        let ib = parse_bigint_exact(b, "gcd input")?;
        let g = gcd_bigint(&ia, &ib);
        self.parse(&g.to_string())
    }

    /// Computes lcm(a, b) on integer `BigFloat` arguments.
    pub fn lcm(
        &mut self,
        a: &BigFloatValue,
        b: &BigFloatValue,
    ) -> Result<BigFloatValue, EngineError> {
        let ia = parse_bigint_exact(a, "lcm input")?;
        let ib = parse_bigint_exact(b, "lcm input")?;
        let l = lcm_bigint(&ia, &ib);
        self.parse(&l.to_string())
    }

    /// Computes permutations P(n, r) at arbitrary precision.
    pub fn npr(&self, n: &BigFloatValue, r: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        let nv = parse_u64_exact(n, "nPr input")?;
        let rv = parse_u64_exact(r, "nPr input")?;
        if rv > nv {
            return Err(EngineError::DomainError(
                "nPr requires 0 <= r <= n".to_string(),
            ));
        }
        if nv > MAX_COMBINATORIAL_N || rv > MAX_FACTORIAL_N {
            return Err(EngineError::LimitExceeded(
                "nPr arguments exceed computational budget".to_string(),
            ));
        }
        let mut acc = BigFloat::from_word(1, self.bits);
        for k in 0..rv {
            acc = acc.mul(
                &BigFloat::from_u64(nv - k, self.bits),
                self.bits,
                RoundingMode::ToEven,
            );
        }
        validate_bf(acc, self.dec_precision)
    }

    /// Computes combinations C(n, r) at arbitrary precision.
    pub fn ncr(&self, n: &BigFloatValue, r: &BigFloatValue) -> Result<BigFloatValue, EngineError> {
        let nv = parse_u64_exact(n, "nCr input")?;
        let rv = parse_u64_exact(r, "nCr input")?;
        if rv > nv {
            return Err(EngineError::DomainError(
                "nCr requires 0 <= r <= n".to_string(),
            ));
        }
        let k_max = rv.min(nv - rv);
        if nv > MAX_COMBINATORIAL_N || k_max > MAX_FACTORIAL_N {
            return Err(EngineError::LimitExceeded(
                "nCr arguments exceed computational budget".to_string(),
            ));
        }
        let mut acc = BigInt::from(1u8);
        for k in 1..=k_max {
            acc *= BigInt::from(nv - k_max + k);
            acc /= BigInt::from(k);
        }
        let mut cc = Consts::new()
            .map_err(|_| EngineError::Overflow("constant cache allocation failed".to_string()))?;
        let bf = BigFloat::parse(
            &acc.to_string(),
            Radix::Dec,
            self.bits,
            RoundingMode::ToEven,
            &mut cc,
        );
        validate_bf(bf, self.dec_precision)
    }
}

fn parse_u64_exact(value: &BigFloatValue, label: &str) -> Result<u64, EngineError> {
    if !value.inner.is_int() || value.inner.is_negative() {
        return Err(EngineError::DomainError(format!(
            "{label} must be a non-negative integer"
        )));
    }
    let bi = parse_bigint_exact(value, label)?;
    let (sign, digits) = bi.to_u64_digits();
    if sign == BigIntSign::Minus || digits.len() > 1 {
        return Err(EngineError::Overflow(format!("{label} exceeds u64 range")));
    }
    Ok(digits.first().copied().unwrap_or(0))
}

fn parse_bigint_exact(value: &BigFloatValue, label: &str) -> Result<BigInt, EngineError> {
    if !value.inner.is_int() {
        return Err(EngineError::DomainError(format!(
            "{label} must be an integer"
        )));
    }
    let raw = value.to_raw_string();
    parse_int_sci(&raw)
        .ok_or_else(|| EngineError::DomainError(format!("{label} must be a finite integer")))
}

fn parse_int_sci(raw: &str) -> Option<BigInt> {
    let trimmed = raw.trim();
    if trimmed == "0" || trimmed == "-0" {
        return Some(BigInt::from(0));
    }
    let (mantissa, exp) = match trimmed.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<isize>().ok()?),
        None => (trimmed, 0),
    };
    let (neg, unsigned) = match mantissa.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mantissa.strip_prefix('+').unwrap_or(mantissa)),
    };
    let (whole, frac) = match unsigned.split_once('.') {
        Some((w, f)) => (w, f.trim_end_matches('0')),
        None => (unsigned, ""),
    };
    let mut digits = String::with_capacity(whole.len() + frac.len());
    digits.push_str(whole);
    digits.push_str(frac);
    let shift = exp - (frac.len() as isize);
    if !(0..=20_000).contains(&shift) {
        return None;
    }
    for _ in 0..shift {
        digits.push('0');
    }
    let unsigned_int: BigInt = digits.parse().ok()?;
    Some(if neg { -unsigned_int } else { unsigned_int })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_precision_pi_and_trig() {
        let mut ctx = BigFloatContext::new(60);
        let pi = ctx.pi();
        let s = pi.to_raw_string();
        assert!(s.starts_with("3.14159265358979323846264338327950288419716939937510"));
        let sin_pi = ctx.sin(&pi, AngleMode::Rad).expect("sin(pi) ok");
        let f = sin_pi.to_f64().expect("f64 ok");
        assert!(f.abs() < 1e-50);
    }

    #[test]
    fn decimal_parsing_avoids_binary_float_drift() {
        let mut ctx = BigFloatContext::new(30);
        let a = ctx.parse("0.1").expect("parse 0.1");
        let b = ctx.parse("0.2").expect("parse 0.2");
        let c = ctx.parse("0.3").expect("parse 0.3");
        let sum = ctx.add(&a, &b).expect("add");
        let eps = ctx.sub(&sum, &c).expect("diff");
        assert!(eps.to_f64().expect("f64").abs() < 1e-30);
    }

    #[test]
    fn arbitrary_precision_factorial_past_f64_limit() {
        let mut ctx = BigFloatContext::new(40);
        let n = ctx.parse("200").expect("200");
        let f = ctx.factorial(&n).expect("200!");
        assert!(f.to_raw_string().contains("e+374"));
    }
}
