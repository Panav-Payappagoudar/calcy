//! Deterministic formatting across scalar, BigFloat, rational, complex, vector, and matrix values.

use crate::matrix::MatrixData;
use crate::numeric::{
    BigFloatValue, DEFAULT_PRECISION, MAX_PRECISION, MAX_STANDARD_PRECISION, MIN_PRECISION,
    NumericMode, Value,
};
use num_complex::Complex64;
use num_rational::BigRational;
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fmt::Write as _;
use std::str::FromStr;

/// Output formatting style for numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumberFormat {
    /// Clean decimal when compact, scientific notation for extreme magnitudes.
    #[default]
    Auto,
    /// Fixed decimal places matching `precision`.
    Fixed,
    /// Normalized scientific notation (`a.bcdeN`).
    Scientific,
}

impl fmt::Display for NumberFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Auto => write!(f, "auto"),
            Self::Fixed => write!(f, "fixed"),
            Self::Scientific => write!(f, "scientific"),
        }
    }
}

impl FromStr for NumberFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "fixed" => Ok(Self::Fixed),
            "scientific" | "sci" => Ok(Self::Scientific),
            other => Err(format!(
                "invalid number format '{other}' (expected 'auto', 'fixed', or 'scientific')"
            )),
        }
    }
}

/// User display formatting options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatOptions {
    pub precision: usize,
    pub format: NumberFormat,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            precision: DEFAULT_PRECISION,
            format: NumberFormat::Auto,
        }
    }
}

/// Validates precision for general engine configuration (`1..=200`).
pub fn validate_precision(precision: usize) -> Result<usize, String> {
    if (MIN_PRECISION..=MAX_PRECISION).contains(&precision) {
        Ok(precision)
    } else {
        Err(format!(
            "precision must be between {MIN_PRECISION} and {MAX_PRECISION} (got {precision})"
        ))
    }
}

/// Validates precision according to the selected numeric mode.
pub fn validate_precision_for_mode(precision: usize, mode: NumericMode) -> Result<usize, String> {
    let max = match mode {
        NumericMode::BigFloat => MAX_PRECISION,
        NumericMode::Standard | NumericMode::Complex | NumericMode::Rational => {
            MAX_STANDARD_PRECISION
        }
    };
    if (MIN_PRECISION..=max).contains(&precision) {
        Ok(precision)
    } else {
        Err(format!(
            "precision for {mode} mode must be between {MIN_PRECISION} and {max} (got {precision})"
        ))
    }
}

/// Formats any `calcy-core` `Value` deterministically.
#[must_use]
pub fn format_value(value: &Value, opts: FormatOptions) -> String {
    match value {
        Value::Real(v) => format_number(*v, opts),
        Value::BigFloat(bf) => format_bigfloat(bf, opts),
        Value::Rational(r) => format_rational(r),
        Value::Complex(z) => format_complex(*z, opts),
        Value::Vector(v) => format_vector(v, opts),
        Value::Matrix(m) => format_matrix_inline(m, opts),
    }
}

/// Formats an IEEE 754 `f64` scalar with clean rounding and zero suppression for `-0`.
#[must_use]
pub fn format_number(value: f64, opts: FormatOptions) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }

    let normalized = if value == 0.0 { 0.0 } else { value };

    let prec = opts.precision.clamp(MIN_PRECISION, MAX_STANDARD_PRECISION);
    match opts.format {
        NumberFormat::Fixed => {
            let s = format!("{normalized:.prec$}");
            normalize_neg_zero(s)
        }
        NumberFormat::Scientific => format_f64_scientific(normalized, prec),
        NumberFormat::Auto => format_f64_auto(normalized, prec),
    }
}

fn format_f64_auto(value: f64, prec: usize) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let abs = value.abs();
    if abs >= 1e12 || abs < 1e-6 {
        return format_f64_scientific(value, prec);
    }

    let raw = format!("{value:.p$e}", p = prec.saturating_sub(1));
    let Some((mant, exp_str)) = raw.split_once('e') else {
        return normalize_neg_zero(value.to_string());
    };
    let Ok(exp) = exp_str.parse::<isize>() else {
        return normalize_neg_zero(value.to_string());
    };
    let neg = mant.starts_with('-');
    let unsigned = mant.trim_start_matches('-');
    let digits_only = unsigned.replace('.', "");
    let trimmed_end = digits_only.trim_end_matches('0');
    let sig_digits: Vec<u8> = if trimmed_end.is_empty() {
        vec![0]
    } else {
        trimmed_end.bytes().map(|b| b - b'0').collect()
    };
    format_auto_decimal(neg, &sig_digits, exp)
}

fn format_f64_scientific(value: f64, prec: usize) -> String {
    if value == 0.0 {
        return "0e0".to_string();
    }
    let raw = format!("{value:.p$e}", p = prec.saturating_sub(1));
    let Some((mant, exp)) = raw.split_once('e') else {
        return raw;
    };
    let mant_trimmed = if mant.contains('.') {
        mant.trim_end_matches('0').trim_end_matches('.')
    } else {
        mant
    };
    let exp_val: i32 = exp.parse().unwrap_or(0);
    format!("{mant_trimmed}e{exp_val}")
}

fn normalize_neg_zero(s: String) -> String {
    if s == "-0" || s == "-0.0" {
        return s.trim_start_matches('-').to_string();
    }
    if s.starts_with("-0.") && s[3..].bytes().all(|b| b == b'0') {
        return s[1..].to_string();
    }
    s
}

/// Formats an arbitrary-precision `BigFloatValue` rounded cleanly to `opts.precision`.
#[must_use]
pub fn format_bigfloat(bf: &BigFloatValue, opts: FormatOptions) -> String {
    let raw = bf.to_raw_string();
    if raw.eq_ignore_ascii_case("nan") {
        return "nan".to_string();
    }
    if raw.eq_ignore_ascii_case("inf") {
        return "inf".to_string();
    }
    if raw.eq_ignore_ascii_case("-inf") {
        return "-inf".to_string();
    }
    if raw == "0" || raw == "-0" {
        return if opts.format == NumberFormat::Fixed {
            let mut s = String::from("0.");
            s.extend(std::iter::repeat_n('0', opts.precision));
            s
        } else {
            "0".to_string()
        };
    }

    let Some((neg, digits, exp10)) = parse_decimal_sci(&raw) else {
        return raw;
    };
    if digits.iter().all(|&d| d == 0) {
        return "0".to_string();
    }

    let prec = opts.precision.clamp(MIN_PRECISION, MAX_PRECISION);
    match opts.format {
        NumberFormat::Scientific => {
            let (rounded, final_exp) = round_digits(digits, exp10, prec);
            format_sci_from_digits(neg, &rounded, final_exp)
        }
        NumberFormat::Fixed => format_fixed_from_digits(neg, &digits, exp10, prec),
        NumberFormat::Auto => {
            let (rounded, final_exp) = round_digits(digits, exp10, prec);
            if final_exp >= (prec as isize) || final_exp < -5 {
                format_sci_from_digits(neg, &rounded, final_exp)
            } else {
                format_auto_decimal(neg, &rounded, final_exp)
            }
        }
    }
}

fn parse_decimal_sci(raw: &str) -> Option<(bool, Vec<u8>, isize)> {
    let trimmed = raw.trim();
    let (mant, exp) = match trimmed.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<isize>().ok()?),
        None => (trimmed, 0),
    };
    let (neg, unsigned) = match mant.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mant.strip_prefix('+').unwrap_or(mant)),
    };
    let (whole, frac) = match unsigned.split_once('.') {
        Some((w, f)) => (w, f),
        None => (unsigned, ""),
    };
    let mut digits = Vec::with_capacity(whole.len() + frac.len());
    for ch in whole.bytes().chain(frac.bytes()) {
        if !ch.is_ascii_digit() {
            return None;
        }
        digits.push(ch - b'0');
    }
    let first_nonzero = digits.iter().position(|&d| d != 0)?;
    let leading_zeros_before_dot = whole.len().saturating_sub(0);
    let sig_exp = if first_nonzero < leading_zeros_before_dot {
        exp + (leading_zeros_before_dot - 1 - first_nonzero) as isize
    } else {
        exp - (first_nonzero + 1 - leading_zeros_before_dot) as isize
    };
    Some((neg, digits[first_nonzero..].to_vec(), sig_exp))
}

fn round_digits(mut digits: Vec<u8>, mut exp: isize, sig: usize) -> (Vec<u8>, isize) {
    if digits.len() <= sig {
        return (digits, exp);
    }
    let next = digits[sig];
    let rest_nonzero = digits[sig + 1..].iter().any(|&d| d != 0);
    digits.truncate(sig);
    let round_up = next > 5 || (next == 5 && (rest_nonzero || digits[sig - 1] % 2 == 1));
    if round_up {
        let mut carry = 1u8;
        for d in digits.iter_mut().rev() {
            let s = *d + carry;
            *d = s % 10;
            carry = s / 10;
            if carry == 0 {
                break;
            }
        }
        if carry > 0 {
            digits.insert(0, carry);
            digits.truncate(sig);
            exp += 1;
        }
    }
    (digits, exp)
}

fn format_sci_from_digits(neg: bool, digits: &[u8], exp: isize) -> String {
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    out.push(char::from(b'0' + digits[0]));
    let last_nonzero = digits.iter().rposition(|&d| d != 0).unwrap_or(0);
    if last_nonzero > 0 {
        out.push('.');
        for &d in &digits[1..=last_nonzero] {
            out.push(char::from(b'0' + d));
        }
    }
    let _ = write!(out, "e{exp}");
    out
}

fn format_auto_decimal(neg: bool, digits: &[u8], exp: isize) -> String {
    let mut trimmed_end = digits.iter().rposition(|&d| d != 0).map_or(1, |i| i + 1);
    let digits = &digits[..trimmed_end];
    trimmed_end = digits.len();

    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if exp < 0 {
        out.push_str("0.");
        for _ in 0..((-exp - 1) as usize) {
            out.push('0');
        }
        for &d in digits {
            out.push(char::from(b'0' + d));
        }
    } else {
        let int_len = (exp as usize) + 1;
        for i in 0..int_len {
            let d = digits.get(i).copied().unwrap_or(0);
            out.push(char::from(b'0' + d));
        }
        if trimmed_end > int_len {
            out.push('.');
            for &d in &digits[int_len..] {
                out.push(char::from(b'0' + d));
            }
        }
    }
    normalize_neg_zero(out)
}

fn format_fixed_from_digits(neg: bool, digits: &[u8], exp: isize, decimals: usize) -> String {
    let total_sig = (exp + 1 + decimals as isize).max(0) as usize;
    if total_sig == 0 {
        let mut s = String::from("0.");
        s.extend(std::iter::repeat_n('0', decimals));
        return s;
    }
    let (rounded, new_exp) = round_digits(digits.to_vec(), exp, total_sig);
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if new_exp < 0 {
        out.push_str("0.");
        let zeros = ((-new_exp - 1) as usize).min(decimals);
        out.extend(std::iter::repeat_n('0', zeros));
        for i in 0..decimals.saturating_sub(zeros) {
            out.push(char::from(b'0' + rounded.get(i).copied().unwrap_or(0)));
        }
    } else {
        let int_len = (new_exp as usize) + 1;
        for i in 0..int_len {
            out.push(char::from(b'0' + rounded.get(i).copied().unwrap_or(0)));
        }
        out.push('.');
        for i in 0..decimals {
            out.push(char::from(
                b'0' + rounded.get(int_len + i).copied().unwrap_or(0),
            ));
        }
    }
    normalize_neg_zero(out)
}

/// Formats an exact `BigRational` as `p` or `p/q`.
#[must_use]
pub fn format_rational(r: &BigRational) -> String {
    if r.is_integer() {
        r.numer().to_string()
    } else {
        format!("{}/{}", r.numer(), r.denom())
    }
}

/// Returns a decimal approximation hint for a `BigRational` (for display alongside exact fractions).
#[must_use]
pub fn format_rational_approx(r: &BigRational, opts: FormatOptions) -> Option<String> {
    if r.is_integer() {
        return None;
    }
    let f = r.to_f64()?;
    if f.is_finite() {
        Some(format_number(f, opts))
    } else {
        None
    }
}

/// Formats a complex number cleanly as `a + bi`, `a - bi`, `bi`, or `a`.
#[must_use]
pub fn format_complex(z: Complex64, opts: FormatOptions) -> String {
    let re = if z.re == 0.0 || (z.re.abs() < 1e-13 && z.im.abs() > 1e-6) {
        0.0
    } else {
        z.re
    };
    let im = if z.im == 0.0 || (z.im.abs() < 1e-13 && z.re.abs() > 1e-6) {
        0.0
    } else {
        z.im
    };

    if im == 0.0 {
        return format_number(re, opts);
    }

    let im_unit = |mag: f64| -> String {
        if (mag - 1.0).abs() < 1e-12 {
            "i".to_string()
        } else {
            format!("{}i", format_number(mag, opts))
        }
    };

    if re == 0.0 {
        if im < 0.0 {
            return format!("-{}", im_unit(-im));
        }
        return im_unit(im);
    }

    let re_str = format_number(re, opts);
    if im < 0.0 {
        format!("{re_str} - {}", im_unit(-im))
    } else {
        format!("{re_str} + {}", im_unit(im))
    }
}

/// Formats a vector in compact bracket form `[a, b, c]`.
#[must_use]
pub fn format_vector(vec: &[f64], opts: FormatOptions) -> String {
    let items: Vec<String> = vec.iter().map(|v| format_number(*v, opts)).collect();
    format!("[{}]", items.join(", "))
}

/// Formats a matrix in round-trippable bracket form `[a, b; c, d]`.
#[must_use]
pub fn format_matrix_inline(m: &MatrixData, opts: FormatOptions) -> String {
    let mut rows = Vec::with_capacity(m.rows);
    for r in 0..m.rows {
        let row: Vec<String> = (0..m.cols)
            .map(|c| format_number(m.get(r, c), opts))
            .collect();
        rows.push(row.join(", "));
    }
    format!("[{}]", rows.join("; "))
}

/// Formats a matrix with aligned multi-line rows for TUI/desktop panels.
#[must_use]
pub fn format_matrix_multiline(m: &MatrixData, opts: FormatOptions) -> String {
    let mut cells = Vec::with_capacity(m.rows * m.cols);
    let mut col_widths = vec![0usize; m.cols];
    for r in 0..m.rows {
        for (c, width) in col_widths.iter_mut().enumerate().take(m.cols) {
            let s = format_number(m.get(r, c), opts);
            *width = (*width).max(s.len());
            cells.push(s);
        }
    }

    let mut out = String::new();
    for r in 0..m.rows {
        out.push_str("[ ");
        for (c, width) in col_widths.iter().enumerate().take(m.cols) {
            if c > 0 {
                out.push_str("  ");
            }
            let s = &cells[r * m.cols + c];
            let _ = write!(out, "{s:>width$}");
        }
        out.push_str(" ]");
        if r + 1 < m.rows {
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_complex_and_matrix_cleanly() {
        let opts = FormatOptions::default();
        assert_eq!(format_complex(Complex64::new(0.0, 1.0), opts), "i");
        assert_eq!(format_complex(Complex64::new(3.0, -4.0), opts), "3 - 4i");
        let m = MatrixData::new(2, 2, vec![1.0, 2.0, 3.0, 4.0]).expect("2x2");
        assert_eq!(format_matrix_inline(&m, opts), "[1, 2; 3, 4]");
    }
}
