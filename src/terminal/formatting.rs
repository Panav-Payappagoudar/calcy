use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Minimum configurable display precision.
pub const MIN_PRECISION: usize = 1;
/// Maximum configurable display precision for `f64` output.
pub const MAX_PRECISION: usize = 17;
/// Default display precision.
pub const DEFAULT_PRECISION: usize = 12;

/// Number display formatting mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumberFormat {
    /// Decimal for human-scale values, switching to scientific notation for very large/small magnitudes.
    #[default]
    Auto,
    /// Fixed number of digits after the decimal point.
    Fixed,
    /// Normalized scientific notation (`m * 10^e`).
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
            "sci" | "scientific" => Ok(Self::Scientific),
            other => Err(format!(
                "invalid number format '{other}' (expected 'auto', 'fixed', or 'scientific')"
            )),
        }
    }
}

/// Configuration for rendering evaluated numerical results.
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

/// Validates a requested precision value against supported `f64` bounds (`1..=17`).
pub fn validate_precision(precision: usize) -> Result<usize, String> {
    if (MIN_PRECISION..=MAX_PRECISION).contains(&precision) {
        Ok(precision)
    } else {
        Err(format!(
            "precision must be between {MIN_PRECISION} and {MAX_PRECISION}, got {precision}"
        ))
    }
}

/// Formats an `f64` according to [`FormatOptions`], normalizing `-0` and trimming trailing zeros where appropriate.
///
/// # Examples
///
/// ```
/// use calcy::{FormatOptions, NumberFormat, format_number};
///
/// let auto = FormatOptions { precision: 12, format: NumberFormat::Auto };
/// assert_eq!(format_number(0.1 + 0.2, auto), "0.3");
/// assert_eq!(format_number(-0.0, auto), "0");
///
/// let fixed = FormatOptions { precision: 2, format: NumberFormat::Fixed };
/// assert_eq!(format_number(3.1, fixed), "3.10");
/// ```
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

    let precision = opts.precision.clamp(MIN_PRECISION, MAX_PRECISION);
    let normalized = if value == 0.0 { 0.0 } else { value };

    match opts.format {
        NumberFormat::Auto => format_significant(normalized, precision, false),
        NumberFormat::Scientific => format_significant(normalized, precision, true),
        NumberFormat::Fixed => format_fixed(normalized, precision),
    }
}

fn format_fixed(value: f64, decimals: usize) -> String {
    if value == 0.0 {
        return format!("{:.decimals$}", 0.0);
    }
    if value.abs() >= 1e21 {
        return format_significant(value, decimals, true);
    }
    let rendered = format!("{value:.decimals$}");
    if let Some(unsigned) = rendered.strip_prefix('-')
        && unsigned.chars().all(|c| c == '0' || c == '.')
    {
        return unsigned.to_string();
    }
    rendered
}

fn format_significant(value: f64, sig_figs: usize, force_scientific: bool) -> String {
    if value == 0.0 {
        return "0".to_string();
    }

    let negative = value.is_sign_negative();
    let sci = format!("{:.*e}", sig_figs - 1, value.abs());
    let Some((mantissa, exp_str)) = sci.split_once('e') else {
        return value.to_string();
    };
    let Ok(exp) = exp_str.parse::<i32>() else {
        return value.to_string();
    };
    let digits: String = mantissa.chars().filter(|&c| c != '.').collect();

    let body = if force_scientific || !(-6..12).contains(&exp) {
        let trimmed = digits.trim_end_matches('0');
        let mant = if trimmed.is_empty() {
            "0".to_string()
        } else if trimmed.len() == 1 {
            trimmed.to_string()
        } else {
            format!("{}.{}", &trimmed[..1], &trimmed[1..])
        };
        format!("{mant}e{exp}")
    } else if exp >= 0 {
        #[allow(clippy::cast_sign_loss)]
        let int_len = (exp as usize) + 1;
        if int_len >= digits.len() {
            let zeros = "0".repeat(int_len - digits.len());
            format!("{digits}{zeros}")
        } else {
            let int_part = &digits[..int_len];
            let frac_part = digits[int_len..].trim_end_matches('0');
            if frac_part.is_empty() {
                int_part.to_string()
            } else {
                format!("{int_part}.{frac_part}")
            }
        }
    } else {
        #[allow(clippy::cast_sign_loss)]
        let leading_zeros = (-exp - 1) as usize;
        let combined = format!("{}{digits}", "0".repeat(leading_zeros));
        let frac_part = combined.trim_end_matches('0');
        if frac_part.is_empty() {
            "0".to_string()
        } else {
            format!("0.{frac_part}")
        }
    };

    if negative && body != "0" {
        format!("-{body}")
    } else {
        body
    }
}
