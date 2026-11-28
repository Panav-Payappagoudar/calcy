use crate::engine::errors::EngineError;
use crate::engine::evaluator::{Environment, Evaluator};
use crate::engine::lexer::Lexer;
use crate::engine::parser::Parser;
use crate::engine::value::F64Backend;
use std::fmt;
use thiserror::Error;

/// Supported unit conversion categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnitCategory {
    Length,
    Weight,
    Temperature,
    Time,
    Speed,
    Area,
    Volume,
    DataStorage,
}

impl fmt::Display for UnitCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length => write!(f, "Length"),
            Self::Weight => write!(f, "Weight"),
            Self::Temperature => write!(f, "Temperature"),
            Self::Time => write!(f, "Time"),
            Self::Speed => write!(f, "Speed"),
            Self::Area => write!(f, "Area"),
            Self::Volume => write!(f, "Volume"),
            Self::DataStorage => write!(f, "Data Storage"),
        }
    }
}

/// Descriptive metadata for a unit category shown in help output.
#[derive(Debug, Clone, Copy)]
pub struct UnitCategorySummary {
    pub category: UnitCategory,
    pub units: &'static str,
}

const CATEGORY_SUMMARIES: &[UnitCategorySummary] = &[
    UnitCategorySummary {
        category: UnitCategory::Length,
        units: "nm, um, mm, cm, m, km, in, ft, yd, mi, nmi",
    },
    UnitCategorySummary {
        category: UnitCategory::Weight,
        units: "ug, mg, g, kg, tonne (t), oz, lb (lbs), st, short_ton, long_ton",
    },
    UnitCategorySummary {
        category: UnitCategory::Temperature,
        units: "celsius (c), fahrenheit (f), kelvin (k)",
    },
    UnitCategorySummary {
        category: UnitCategory::Time,
        units: "ns, us, ms, s, min, h (hr), d (day), wk, yr (365d)",
    },
    UnitCategorySummary {
        category: UnitCategory::Speed,
        units: "m/s (mps), km/h (kmh), mph (mi/h), knot (kn), ft/s (fps)",
    },
    UnitCategorySummary {
        category: UnitCategory::Area,
        units: "mm2, cm2, m2 (sqm), km2, ha, acre, in2, ft2 (sqft), yd2, mi2",
    },
    UnitCategorySummary {
        category: UnitCategory::Volume,
        units: "ml, l, cm3 (cc), m3, tsp, tbsp, floz, cup, pt, qt, gal (US), imp_gal",
    },
    UnitCategorySummary {
        category: UnitCategory::DataStorage,
        units: "bit, kbit..tbit, byte, kb..pb (1000^n), kib..pib (1024^n)",
    },
];

/// Returns summary information for every unit category.
#[must_use]
pub const fn category_summaries() -> &'static [UnitCategorySummary] {
    CATEGORY_SUMMARIES
}

/// Errors returned during unit parsing or conversion.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum UnitError {
    #[error("unknown unit '{0}'")]
    UnknownUnit(String),

    #[error("ambiguous unit '{unit}': {suggestion}")]
    AmbiguousUnit { unit: String, suggestion: String },

    #[error("cannot convert {from_cat} ('{from}') to {to_cat} ('{to}')")]
    IncompatibleCategories {
        from: String,
        from_cat: UnitCategory,
        to: String,
        to_cat: UnitCategory,
    },

    #[error("invalid conversion expression: {0}")]
    InvalidSyntax(String),

    #[error("domain error: {0}")]
    DomainError(String),

    #[error("{0}")]
    Engine(#[from] EngineError),
}

/// Output of a unit conversion operation.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversionResult {
    pub input_value: f64,
    pub value: f64,
    pub from_unit: &'static str,
    pub to_unit: &'static str,
    pub category: UnitCategory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TempScale {
    Celsius,
    Fahrenheit,
    Kelvin,
}

#[derive(Debug, Clone, Copy)]
enum UnitKind {
    Linear {
        category: UnitCategory,
        factor_to_base: f64,
    },
    Temperature(TempScale),
}

#[derive(Debug, Clone, Copy)]
struct UnitDef {
    canonical: &'static str,
    kind: UnitKind,
}

enum UnitLookup {
    Found(UnitDef),
    Ambiguous { suggestion: &'static str },
    NotFound,
}

/// Returns true if `input` looks like an explicit `<value> <unit> to <unit>` conversion.
#[must_use]
pub fn looks_like_conversion(input: &str) -> bool {
    split_conversion_separator(input).is_some()
}

/// Attempts to parse and evaluate a unit conversion of the form `<expr> <from_unit> to <to_unit>`.
///
/// Returns `None` if `input` does not contain a conversion separator (`to` or `->`).
/// On success, updates `env.ans` with the converted numerical value.
pub fn try_convert(
    input: &str,
    env: &mut Environment<f64>,
) -> Option<Result<ConversionResult, UnitError>> {
    let (lhs, rhs) = split_conversion_separator(input)?;
    Some(convert_parts(lhs, rhs, env))
}

/// Converts a concrete numeric `value` from `from_unit` to `to_unit`.
///
/// # Examples
///
/// ```
/// use calcy::convert_value;
///
/// assert_eq!(convert_value(25.0, "celsius", "fahrenheit").unwrap().value, 77.0);
/// assert_eq!(convert_value(1.0, "gb", "mb").unwrap().value, 1000.0);
/// ```
pub fn convert_value(
    value: f64,
    from_unit: &str,
    to_unit: &str,
) -> Result<ConversionResult, UnitError> {
    if !value.is_finite() {
        return Err(UnitError::DomainError(
            "cannot convert non-finite value".to_string(),
        ));
    }

    let from_def = resolve_unit_strict(from_unit)?;
    let to_def = resolve_unit_strict(to_unit)?;

    let converted = match (from_def.kind, to_def.kind) {
        (
            UnitKind::Linear {
                category: from_cat,
                factor_to_base: from_factor,
            },
            UnitKind::Linear {
                category: to_cat,
                factor_to_base: to_factor,
            },
        ) => {
            if from_cat != to_cat {
                return Err(UnitError::IncompatibleCategories {
                    from: from_def.canonical.to_string(),
                    from_cat,
                    to: to_def.canonical.to_string(),
                    to_cat,
                });
            }
            let result = (value * from_factor) / to_factor;
            if !result.is_finite() {
                return Err(UnitError::DomainError(
                    "unit conversion overflowed finite bounds".to_string(),
                ));
            }
            if result == 0.0 { 0.0 } else { result }
        }
        (UnitKind::Temperature(from_scale), UnitKind::Temperature(to_scale)) => {
            convert_temperature(value, from_scale, to_scale)?
        }
        (from_kind, to_kind) => {
            return Err(UnitError::IncompatibleCategories {
                from: from_def.canonical.to_string(),
                from_cat: unit_kind_category(from_kind),
                to: to_def.canonical.to_string(),
                to_cat: unit_kind_category(to_kind),
            });
        }
    };

    Ok(ConversionResult {
        input_value: value,
        value: converted,
        from_unit: from_def.canonical,
        to_unit: to_def.canonical,
        category: unit_kind_category(from_def.kind),
    })
}

fn convert_parts(
    lhs: &str,
    rhs: &str,
    env: &mut Environment<f64>,
) -> Result<ConversionResult, UnitError> {
    let to_unit_raw = rhs.trim();
    if to_unit_raw.is_empty() {
        return Err(UnitError::InvalidSyntax(
            "expected target unit after 'to'".to_string(),
        ));
    }

    let (expr_str, from_unit_raw) = split_expr_and_from_unit(lhs.trim())?;
    let from_def = resolve_unit_strict(from_unit_raw)?;
    let to_def = resolve_unit_strict(to_unit_raw)?;

    let tokens = Lexer::tokenize(expr_str)?;
    let ast = Parser::parse_tokens(tokens)?;
    let input_value = Evaluator::<F64Backend>::new().eval(&ast, env)?;

    let result = convert_value(input_value, from_def.canonical, to_def.canonical)?;
    env.set_ans(result.value);
    Ok(result)
}

fn split_conversion_separator(input: &str) -> Option<(&str, &str)> {
    // Prefer explicit `->` if present.
    if let Some((lhs, rhs)) = input.rsplit_once("->") {
        return Some((lhs, rhs));
    }

    // Search for whitespace-delimited `to` (case-insensitive), matching from the right.
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut last_match: Option<(&str, &str)> = None;
    while i < bytes.len() {
        if bytes[i..].len() >= 2
            && bytes[i].eq_ignore_ascii_case(&b't')
            && bytes[i + 1].eq_ignore_ascii_case(&b'o')
        {
            let before_ws = i > 0
                && input[..i]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace);
            let after_ws = i + 2 < bytes.len()
                && input[i + 2..]
                    .chars()
                    .next()
                    .is_some_and(char::is_whitespace);
            if before_ws && after_ws {
                last_match = Some((&input[..i], &input[i + 2..]));
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    last_match
}

fn split_expr_and_from_unit(lhs: &str) -> Result<(&str, &str), UnitError> {
    if lhs.is_empty() {
        return Err(UnitError::InvalidSyntax(
            "expected value and source unit before 'to'".to_string(),
        ));
    }

    // Try two-word unit suffix first (e.g. `10 fl oz`, `5 sq ft`, `2 metric ton`).
    let words: Vec<(usize, &str)> = collect_whitespace_tokens(lhs);
    if words.len() >= 3 {
        let two_word_start = words[words.len() - 2].0;
        let two_word = lhs[two_word_start..].trim();
        if !matches!(lookup_unit(two_word), UnitLookup::NotFound) {
            let expr = lhs[..two_word_start].trim();
            if !expr.is_empty() {
                return Ok((expr, two_word));
            }
        }
    }

    // Try single trailing whitespace-separated unit (e.g. `10 km`, `(2 + 3) m/s`).
    if words.len() >= 2 {
        let last_start = words[words.len() - 1].0;
        let unit = lhs[last_start..].trim();
        let expr = lhs[..last_start].trim();
        if !expr.is_empty() && unit.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Ok((expr, unit));
        }
    }

    // Handle attached unit suffix without whitespace: e.g. `10km`, `25C`, `1gb`.
    if let Some(split_idx) = find_attached_unit_boundary(lhs) {
        let expr = lhs[..split_idx].trim();
        let unit = lhs[split_idx..].trim();
        if !expr.is_empty() && !unit.is_empty() {
            return Ok((expr, unit));
        }
    }

    Err(UnitError::InvalidSyntax(
        "expected '<value> <from_unit> to <to_unit>' (e.g. '10 km to miles')".to_string(),
    ))
}

fn collect_whitespace_tokens(s: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut in_token = false;
    let mut start = 0;

    for (idx, ch) in s.char_indices() {
        if ch.is_whitespace() {
            if in_token {
                out.push((start, &s[start..idx]));
                in_token = false;
            }
        } else if !in_token {
            start = idx;
            in_token = true;
        }
    }
    if in_token {
        out.push((start, &s[start..]));
    }
    out
}

fn find_attached_unit_boundary(lhs: &str) -> Option<usize> {
    let bytes = lhs.as_bytes();
    let mut idx = bytes.len();

    // Optional trailing exponent digit in area/volume units such as `m2`, `cm3`.
    while idx > 0 && bytes[idx - 1].is_ascii_digit() {
        idx -= 1;
    }

    // Must have at least one unit letter before any trailing unit digits.
    let letter_end = idx;
    while idx > 0 {
        let prev = bytes[idx - 1];
        if prev.is_ascii_alphabetic() || prev == b'/' || prev == b'^' || prev == b'_' {
            idx -= 1;
        } else {
            break;
        }
    }

    if idx == letter_end || idx == 0 {
        return None;
    }

    let prefix = &lhs[..idx];
    let suffix = &lhs[idx..];
    if prefix.ends_with(|c: char| c.is_ascii_digit() || c == ')')
        && !matches!(lookup_unit(suffix), UnitLookup::NotFound)
    {
        Some(idx)
    } else {
        None
    }
}

const fn unit_kind_category(kind: UnitKind) -> UnitCategory {
    match kind {
        UnitKind::Linear { category, .. } => category,
        UnitKind::Temperature(_) => UnitCategory::Temperature,
    }
}

fn convert_temperature(value: f64, from: TempScale, to: TempScale) -> Result<f64, UnitError> {
    let kelvin = match from {
        TempScale::Celsius => value + 273.15,
        TempScale::Fahrenheit => (value - 32.0) * (5.0 / 9.0) + 273.15,
        TempScale::Kelvin => value,
    };
    if kelvin < -1e-9 {
        return Err(UnitError::DomainError(
            "temperature cannot be below absolute zero (0 K / -273.15 C / -459.67 F)".to_string(),
        ));
    }

    if from == to {
        return Ok(if value == 0.0 { 0.0 } else { value });
    }

    let out = match (from, to) {
        (TempScale::Celsius, TempScale::Fahrenheit) => value * (9.0 / 5.0) + 32.0,
        (TempScale::Fahrenheit, TempScale::Celsius) => (value - 32.0) * (5.0 / 9.0),
        (TempScale::Celsius, TempScale::Kelvin) => value + 273.15,
        (TempScale::Kelvin, TempScale::Celsius) => value - 273.15,
        (TempScale::Fahrenheit, TempScale::Kelvin) => (value - 32.0) * (5.0 / 9.0) + 273.15,
        (TempScale::Kelvin, TempScale::Fahrenheit) => (value - 273.15) * (9.0 / 5.0) + 32.0,
        _ => value,
    };
    Ok(if out == 0.0 { 0.0 } else { out })
}

fn resolve_unit_strict(raw: &str) -> Result<UnitDef, UnitError> {
    match lookup_unit(raw) {
        UnitLookup::Found(def) => Ok(def),
        UnitLookup::Ambiguous { suggestion } => Err(UnitError::AmbiguousUnit {
            unit: raw.trim().to_string(),
            suggestion: suggestion.to_string(),
        }),
        UnitLookup::NotFound => Err(UnitError::UnknownUnit(raw.trim().to_string())),
    }
}

/// Returns all canonical unit keywords suitable for REPL tab completion.
#[must_use]
pub const fn completion_unit_names() -> &'static [&'static str] {
    &[
        "nm",
        "um",
        "mm",
        "cm",
        "m",
        "km",
        "in",
        "ft",
        "yd",
        "mi",
        "nmi",
        "ug",
        "mg",
        "g",
        "kg",
        "tonne",
        "oz",
        "lb",
        "lbs",
        "st",
        "short_ton",
        "long_ton",
        "celsius",
        "fahrenheit",
        "kelvin",
        "ns",
        "us",
        "ms",
        "s",
        "min",
        "h",
        "d",
        "wk",
        "yr",
        "m/s",
        "km/h",
        "mph",
        "knot",
        "ft/s",
        "mm2",
        "cm2",
        "m2",
        "km2",
        "ha",
        "acre",
        "in2",
        "ft2",
        "yd2",
        "mi2",
        "ml",
        "l",
        "cm3",
        "m3",
        "tsp",
        "tbsp",
        "floz",
        "cup",
        "pt",
        "qt",
        "gal",
        "imp_gal",
        "bit",
        "byte",
        "kb",
        "mb",
        "gb",
        "tb",
        "pb",
        "kib",
        "mib",
        "gib",
        "tib",
        "pib",
    ]
}

fn lookup_unit(raw: &str) -> UnitLookup {
    let key = raw.trim().to_ascii_lowercase();
    let linear = |category: UnitCategory, factor_to_base: f64, canonical: &'static str| {
        UnitLookup::Found(UnitDef {
            canonical,
            kind: UnitKind::Linear {
                category,
                factor_to_base,
            },
        })
    };
    let temp = |scale: TempScale, canonical: &'static str| {
        UnitLookup::Found(UnitDef {
            canonical,
            kind: UnitKind::Temperature(scale),
        })
    };

    match key.as_str() {
        // Ambiguous units explicitly guarded against silent guessing
        "ton" | "tons" => UnitLookup::Ambiguous {
            suggestion: "specify 'tonne' (metric, 1000 kg), 'short_ton' (US, 2000 lb), or 'long_ton' (imperial, 2240 lb)",
        },
        "b" => UnitLookup::Ambiguous {
            suggestion: "specify 'bit' or 'byte'",
        },

        // Length (base: meter)
        "nm" | "nanometer" | "nanometers" | "nanometre" | "nanometres" => {
            linear(UnitCategory::Length, 1e-9, "nm")
        }
        "um" | "micrometer" | "micrometers" | "micrometre" | "micrometres" => {
            linear(UnitCategory::Length, 1e-6, "um")
        }
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => {
            linear(UnitCategory::Length, 1e-3, "mm")
        }
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => {
            linear(UnitCategory::Length, 1e-2, "cm")
        }
        "m" | "meter" | "meters" | "metre" | "metres" => linear(UnitCategory::Length, 1.0, "m"),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
            linear(UnitCategory::Length, 1_000.0, "km")
        }
        "in" | "inch" | "inches" => linear(UnitCategory::Length, 0.0254, "in"),
        "ft" | "foot" | "feet" => linear(UnitCategory::Length, 0.3048, "ft"),
        "yd" | "yard" | "yards" => linear(UnitCategory::Length, 0.9144, "yd"),
        "mi" | "mile" | "miles" => linear(UnitCategory::Length, 1_609.344, "mi"),
        "nmi" | "nautical_mile" | "nautical_miles" | "nautical mile" | "nautical miles" => {
            linear(UnitCategory::Length, 1_852.0, "nmi")
        }

        // Weight / Mass (base: kilogram)
        "ug" | "microgram" | "micrograms" => linear(UnitCategory::Weight, 1e-9, "ug"),
        "mg" | "milligram" | "milligrams" => linear(UnitCategory::Weight, 1e-6, "mg"),
        "g" | "gram" | "grams" => linear(UnitCategory::Weight, 1e-3, "g"),
        "kg" | "kilogram" | "kilograms" => linear(UnitCategory::Weight, 1.0, "kg"),
        "t" | "tonne" | "tonnes" | "metric_ton" | "metric_tons" | "metric ton" | "metric tons" => {
            linear(UnitCategory::Weight, 1_000.0, "tonne")
        }
        "oz" | "ounce" | "ounces" => linear(UnitCategory::Weight, 0.028_349_523_125, "oz"),
        "lb" | "lbs" | "pound" | "pounds" => linear(UnitCategory::Weight, 0.453_592_37, "lbs"),
        "st" | "stone" | "stones" => linear(UnitCategory::Weight, 6.350_293_18, "st"),
        "short_ton" | "short_tons" | "us_ton" | "us_tons" => {
            linear(UnitCategory::Weight, 907.184_74, "short_ton")
        }
        "long_ton" | "long_tons" | "imp_ton" | "imp_tons" => {
            linear(UnitCategory::Weight, 1_016.046_908_8, "long_ton")
        }

        // Temperature
        "c" | "celsius" | "degc" => temp(TempScale::Celsius, "C"),
        "f" | "fahrenheit" | "degf" => temp(TempScale::Fahrenheit, "F"),
        "k" | "kelvin" => temp(TempScale::Kelvin, "K"),

        // Time (base: second)
        "ns" | "nanosecond" | "nanoseconds" => linear(UnitCategory::Time, 1e-9, "ns"),
        "us" | "microsecond" | "microseconds" => linear(UnitCategory::Time, 1e-6, "us"),
        "ms" | "millisecond" | "milliseconds" => linear(UnitCategory::Time, 1e-3, "ms"),
        "s" | "sec" | "secs" | "second" | "seconds" => linear(UnitCategory::Time, 1.0, "s"),
        "min" | "mins" | "minute" | "minutes" => linear(UnitCategory::Time, 60.0, "min"),
        "h" | "hr" | "hrs" | "hour" | "hours" => linear(UnitCategory::Time, 3_600.0, "h"),
        "d" | "day" | "days" => linear(UnitCategory::Time, 86_400.0, "d"),
        "wk" | "wks" | "week" | "weeks" => linear(UnitCategory::Time, 604_800.0, "wk"),
        "yr" | "yrs" | "year" | "years" => linear(UnitCategory::Time, 31_536_000.0, "yr"),

        // Speed (base: m/s)
        "m/s" | "mps" => linear(UnitCategory::Speed, 1.0, "m/s"),
        "km/h" | "kmh" | "kph" => linear(UnitCategory::Speed, 1.0 / 3.6, "km/h"),
        "mph" | "mi/h" => linear(UnitCategory::Speed, 0.447_04, "mph"),
        "kn" | "knot" | "knots" => linear(UnitCategory::Speed, 1_852.0 / 3_600.0, "knot"),
        "ft/s" | "fps" => linear(UnitCategory::Speed, 0.3048, "ft/s"),

        // Area (base: m^2)
        "mm2" | "mm^2" | "sq mm" => linear(UnitCategory::Area, 1e-6, "mm^2"),
        "cm2" | "cm^2" | "sq cm" => linear(UnitCategory::Area, 1e-4, "cm^2"),
        "m2" | "m^2" | "sqm" | "sq_m" | "sq m" => linear(UnitCategory::Area, 1.0, "m^2"),
        "km2" | "km^2" | "sq km" => linear(UnitCategory::Area, 1_000_000.0, "km^2"),
        "ha" | "hectare" | "hectares" => linear(UnitCategory::Area, 10_000.0, "ha"),
        "acre" | "acres" => linear(UnitCategory::Area, 4_046.856_422_4, "acre"),
        "in2" | "in^2" | "sqin" | "sq_in" | "sq in" => {
            linear(UnitCategory::Area, 0.000_645_16, "in^2")
        }
        "ft2" | "ft^2" | "sqft" | "sq_ft" | "sq ft" => {
            linear(UnitCategory::Area, 0.092_903_04, "ft^2")
        }
        "yd2" | "yd^2" | "sqyd" | "sq_yd" | "sq yd" => {
            linear(UnitCategory::Area, 0.836_127_36, "yd^2")
        }
        "mi2" | "mi^2" | "sqmi" | "sq_mi" | "sq mi" => {
            linear(UnitCategory::Area, 2_589_988.110_336, "mi^2")
        }

        // Volume (base: liter)
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => {
            linear(UnitCategory::Volume, 1e-3, "ml")
        }
        "l" | "liter" | "liters" | "litre" | "litres" => linear(UnitCategory::Volume, 1.0, "l"),
        "cm3" | "cm^3" | "cc" | "cu cm" => linear(UnitCategory::Volume, 1e-3, "cm^3"),
        "m3" | "m^3" | "cum" | "cu_m" | "cu m" => linear(UnitCategory::Volume, 1_000.0, "m^3"),
        "tsp" | "teaspoon" | "teaspoons" => {
            linear(UnitCategory::Volume, 0.004_928_921_593_75, "tsp")
        }
        "tbsp" | "tablespoon" | "tablespoons" => {
            linear(UnitCategory::Volume, 0.014_786_764_781_25, "tbsp")
        }
        "floz" | "fl_oz" | "fl oz" => linear(UnitCategory::Volume, 0.029_573_529_562_5, "fl oz"),
        "cup" | "cups" => linear(UnitCategory::Volume, 0.236_588_236_5, "cup"),
        "pt" | "pint" | "pints" => linear(UnitCategory::Volume, 0.473_176_473, "pt"),
        "qt" | "quart" | "quarts" => linear(UnitCategory::Volume, 0.946_352_946, "qt"),
        "gal" | "gallon" | "gallons" | "us_gal" | "us_gallon" => {
            linear(UnitCategory::Volume, 3.785_411_784, "gal")
        }
        "imp_gal" | "imperial_gallon" | "imperial_gallons" => {
            linear(UnitCategory::Volume, 4.546_09, "imp_gal")
        }

        // Data storage (base: byte)
        "bit" | "bits" => linear(UnitCategory::DataStorage, 0.125, "bit"),
        "kbit" | "kilobit" | "kilobits" => linear(UnitCategory::DataStorage, 125.0, "kbit"),
        "mbit" | "megabit" | "megabits" => linear(UnitCategory::DataStorage, 125_000.0, "mbit"),
        "gbit" | "gigabit" | "gigabits" => linear(UnitCategory::DataStorage, 125_000_000.0, "gbit"),
        "tbit" | "terabit" | "terabits" => {
            linear(UnitCategory::DataStorage, 125_000_000_000.0, "tbit")
        }
        "byte" | "bytes" => linear(UnitCategory::DataStorage, 1.0, "byte"),
        "kb" | "kilobyte" | "kilobytes" => linear(UnitCategory::DataStorage, 1_000.0, "kb"),
        "mb" | "megabyte" | "megabytes" => linear(UnitCategory::DataStorage, 1_000_000.0, "mb"),
        "gb" | "gigabyte" | "gigabytes" => linear(UnitCategory::DataStorage, 1_000_000_000.0, "gb"),
        "tb" | "terabyte" | "terabytes" => {
            linear(UnitCategory::DataStorage, 1_000_000_000_000.0, "tb")
        }
        "pb" | "petabyte" | "petabytes" => {
            linear(UnitCategory::DataStorage, 1_000_000_000_000_000.0, "pb")
        }
        "kib" | "kibibyte" | "kibibytes" => linear(UnitCategory::DataStorage, 1_024.0, "kib"),
        "mib" | "mebibyte" | "mebibytes" => linear(UnitCategory::DataStorage, 1_048_576.0, "mib"),
        "gib" | "gibibyte" | "gibibytes" => {
            linear(UnitCategory::DataStorage, 1_073_741_824.0, "gib")
        }
        "tib" | "tebibyte" | "tebibytes" => {
            linear(UnitCategory::DataStorage, 1_099_511_627_776.0, "tib")
        }
        "pib" | "pebibyte" | "pebibytes" => {
            linear(UnitCategory::DataStorage, 1_125_899_906_842_624.0, "pib")
        }

        _ => UnitLookup::NotFound,
    }
}
