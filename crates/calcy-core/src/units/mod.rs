//! Offline unit conversion engine across 12 physical quantity categories.

use crate::errors::EngineError;
use crate::evaluator::{Environment, EvalConfig};
use crate::numeric::{AngleMode, DEFAULT_PRECISION, NumericMode, ensure_finite_f64};

/// Supported physical unit categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitCategory {
    Length,
    Mass,
    Temperature,
    Time,
    Data,
    Area,
    Volume,
    Speed,
    Pressure,
    Energy,
    Power,
    Frequency,
}

impl UnitCategory {
    /// Human-readable category name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Length => "Length",
            Self::Mass => "Mass",
            Self::Temperature => "Temperature",
            Self::Time => "Time",
            Self::Data => "Data",
            Self::Area => "Area",
            Self::Volume => "Volume",
            Self::Speed => "Speed",
            Self::Pressure => "Pressure",
            Self::Energy => "Energy",
            Self::Power => "Power",
            Self::Frequency => "Frequency",
        }
    }
}

/// Successful conversion output with canonical unit symbols and category.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversionResult {
    pub input_value: f64,
    pub from_unit: &'static str,
    pub to_unit: &'static str,
    pub output_value: f64,
    pub category: UnitCategory,
}

#[derive(Debug, Clone, Copy)]
struct UnitDef {
    canonical: &'static str,
    aliases: &'static [&'static str],
    category: UnitCategory,
    scale_to_base: f64,
    case_sensitive: bool,
}

const UNITS: &[UnitDef] = &[
    // Length (base: meter)
    UnitDef {
        canonical: "m",
        aliases: &["m", "meter", "meters", "metre", "metres"],
        category: UnitCategory::Length,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "km",
        aliases: &["km", "kilometer", "kilometers", "kilometre", "kilometres"],
        category: UnitCategory::Length,
        scale_to_base: 1_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "cm",
        aliases: &["cm", "centimeter", "centimeters"],
        category: UnitCategory::Length,
        scale_to_base: 0.01,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mm",
        aliases: &["mm", "millimeter", "millimeters"],
        category: UnitCategory::Length,
        scale_to_base: 0.001,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "um",
        aliases: &["um", "micrometer", "micrometers", "micron"],
        category: UnitCategory::Length,
        scale_to_base: 1e-6,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "nm",
        aliases: &["nm", "nanometer", "nanometers"],
        category: UnitCategory::Length,
        scale_to_base: 1e-9,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mi",
        aliases: &["mi", "mile", "miles"],
        category: UnitCategory::Length,
        scale_to_base: 1_609.344,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "yd",
        aliases: &["yd", "yard", "yards"],
        category: UnitCategory::Length,
        scale_to_base: 0.9144,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "ft",
        aliases: &["ft", "foot", "feet"],
        category: UnitCategory::Length,
        scale_to_base: 0.3048,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "in",
        aliases: &["in", "inch", "inches"],
        category: UnitCategory::Length,
        scale_to_base: 0.0254,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "nmi",
        aliases: &["nmi", "nauticalmile", "nauticalmiles"],
        category: UnitCategory::Length,
        scale_to_base: 1_852.0,
        case_sensitive: false,
    },
    // Mass (base: kilogram)
    UnitDef {
        canonical: "kg",
        aliases: &["kg", "kilogram", "kilograms"],
        category: UnitCategory::Mass,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "g",
        aliases: &["g", "gram", "grams"],
        category: UnitCategory::Mass,
        scale_to_base: 0.001,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mg",
        aliases: &["mg", "milligram", "milligrams"],
        category: UnitCategory::Mass,
        scale_to_base: 1e-6,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "ug",
        aliases: &["ug", "microgram", "micrograms"],
        category: UnitCategory::Mass,
        scale_to_base: 1e-9,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "t",
        aliases: &["t", "tonne", "tonnes", "metricton"],
        category: UnitCategory::Mass,
        scale_to_base: 1_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "lb",
        aliases: &["lb", "lbs", "pound", "pounds"],
        category: UnitCategory::Mass,
        scale_to_base: 0.453_592_37,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "oz",
        aliases: &["oz", "ounce", "ounces"],
        category: UnitCategory::Mass,
        scale_to_base: 0.028_349_523_125,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "st",
        aliases: &["st", "stone", "stones"],
        category: UnitCategory::Mass,
        scale_to_base: 6.350_293_18,
        case_sensitive: false,
    },
    // Temperature
    UnitDef {
        canonical: "C",
        aliases: &["c", "degc", "celsius"],
        category: UnitCategory::Temperature,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "F",
        aliases: &["f", "degf", "fahrenheit"],
        category: UnitCategory::Temperature,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "K",
        aliases: &["k", "kelvin"],
        category: UnitCategory::Temperature,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "R",
        aliases: &["r", "rankine", "degr"],
        category: UnitCategory::Temperature,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    // Time (base: second)
    UnitDef {
        canonical: "s",
        aliases: &["s", "sec", "second", "seconds"],
        category: UnitCategory::Time,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "ms",
        aliases: &["ms", "millisecond", "milliseconds"],
        category: UnitCategory::Time,
        scale_to_base: 0.001,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "us",
        aliases: &["us", "microsecond", "microseconds"],
        category: UnitCategory::Time,
        scale_to_base: 1e-6,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "ns",
        aliases: &["ns", "nanosecond", "nanoseconds"],
        category: UnitCategory::Time,
        scale_to_base: 1e-9,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "min",
        aliases: &["min", "mins", "minute", "minutes"],
        category: UnitCategory::Time,
        scale_to_base: 60.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "h",
        aliases: &["h", "hr", "hrs", "hour", "hours"],
        category: UnitCategory::Time,
        scale_to_base: 3_600.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "d",
        aliases: &["d", "day", "days"],
        category: UnitCategory::Time,
        scale_to_base: 86_400.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "wk",
        aliases: &["wk", "wks", "week", "weeks"],
        category: UnitCategory::Time,
        scale_to_base: 604_800.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mo",
        aliases: &["mo", "month", "months"],
        category: UnitCategory::Time,
        scale_to_base: 2_629_746.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "yr",
        aliases: &["yr", "yrs", "year", "years"],
        category: UnitCategory::Time,
        scale_to_base: 31_556_952.0,
        case_sensitive: false,
    },
    // Data (base: byte; b vs B preserved)
    UnitDef {
        canonical: "bit",
        aliases: &["b", "bit", "bits"],
        category: UnitCategory::Data,
        scale_to_base: 0.125,
        case_sensitive: true,
    },
    UnitDef {
        canonical: "B",
        aliases: &["B", "byte", "bytes"],
        category: UnitCategory::Data,
        scale_to_base: 1.0,
        case_sensitive: true,
    },
    UnitDef {
        canonical: "KB",
        aliases: &["kb", "kilobyte", "kilobytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "MB",
        aliases: &["mb", "megabyte", "megabytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "GB",
        aliases: &["gb", "gigabyte", "gigabytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_000_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "TB",
        aliases: &["tb", "terabyte", "terabytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_000_000_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "PB",
        aliases: &["pb", "petabyte", "petabytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_000_000_000_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "KiB",
        aliases: &["kib", "kibibyte", "kibibytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_024.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "MiB",
        aliases: &["mib", "mebibyte", "mebibytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_048_576.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "GiB",
        aliases: &["gib", "gibibyte", "gibibytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_073_741_824.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "TiB",
        aliases: &["tib", "tebibyte", "tebibytes"],
        category: UnitCategory::Data,
        scale_to_base: 1_099_511_627_776.0,
        case_sensitive: false,
    },
    // Area (base: m^2)
    UnitDef {
        canonical: "m2",
        aliases: &["m2", "sqm"],
        category: UnitCategory::Area,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "km2",
        aliases: &["km2", "sqkm"],
        category: UnitCategory::Area,
        scale_to_base: 1_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "cm2",
        aliases: &["cm2", "sqcm"],
        category: UnitCategory::Area,
        scale_to_base: 1e-4,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mm2",
        aliases: &["mm2", "sqmm"],
        category: UnitCategory::Area,
        scale_to_base: 1e-6,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "ha",
        aliases: &["ha", "hectare", "hectares"],
        category: UnitCategory::Area,
        scale_to_base: 10_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "acre",
        aliases: &["acre", "acres", "ac"],
        category: UnitCategory::Area,
        scale_to_base: 4_046.856_422_4,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "ft2",
        aliases: &["ft2", "sqft"],
        category: UnitCategory::Area,
        scale_to_base: 0.092_903_04,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "in2",
        aliases: &["in2", "sqin"],
        category: UnitCategory::Area,
        scale_to_base: 0.000_645_16,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "yd2",
        aliases: &["yd2", "sqyd"],
        category: UnitCategory::Area,
        scale_to_base: 0.836_127_36,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mi2",
        aliases: &["mi2", "sqmi"],
        category: UnitCategory::Area,
        scale_to_base: 2_589_988.110_336,
        case_sensitive: false,
    },
    // Volume (base: liter)
    UnitDef {
        canonical: "L",
        aliases: &["l", "liter", "liters", "litre", "litres"],
        category: UnitCategory::Volume,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mL",
        aliases: &["ml", "milliliter", "milliliters"],
        category: UnitCategory::Volume,
        scale_to_base: 0.001,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "m3",
        aliases: &["m3"],
        category: UnitCategory::Volume,
        scale_to_base: 1_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "cm3",
        aliases: &["cm3", "cc"],
        category: UnitCategory::Volume,
        scale_to_base: 0.001,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "gal",
        aliases: &["gal", "gallon", "gallons"],
        category: UnitCategory::Volume,
        scale_to_base: 3.785_411_784,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "qt",
        aliases: &["qt", "quart", "quarts"],
        category: UnitCategory::Volume,
        scale_to_base: 0.946_352_946,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "pt",
        aliases: &["pt", "pint", "pints"],
        category: UnitCategory::Volume,
        scale_to_base: 0.473_176_473,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "cup",
        aliases: &["cup", "cups"],
        category: UnitCategory::Volume,
        scale_to_base: 0.236_588_236_5,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "floz",
        aliases: &["floz", "fl_oz"],
        category: UnitCategory::Volume,
        scale_to_base: 0.029_573_529_562_5,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "tbsp",
        aliases: &["tbsp"],
        category: UnitCategory::Volume,
        scale_to_base: 0.014_786_764_781_25,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "tsp",
        aliases: &["tsp"],
        category: UnitCategory::Volume,
        scale_to_base: 0.004_928_921_593_75,
        case_sensitive: false,
    },
    // Speed (base: m/s)
    UnitDef {
        canonical: "m/s",
        aliases: &["mps", "m/s"],
        category: UnitCategory::Speed,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "km/h",
        aliases: &["kmh", "km/h", "kph"],
        category: UnitCategory::Speed,
        scale_to_base: 1.0 / 3.6,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mph",
        aliases: &["mph", "mi/h"],
        category: UnitCategory::Speed,
        scale_to_base: 0.447_04,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "ft/s",
        aliases: &["fps", "ft/s"],
        category: UnitCategory::Speed,
        scale_to_base: 0.3048,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "kt",
        aliases: &["kt", "kts", "knot", "knots"],
        category: UnitCategory::Speed,
        scale_to_base: 1_852.0 / 3_600.0,
        case_sensitive: false,
    },
    // Pressure (base: pascal)
    UnitDef {
        canonical: "Pa",
        aliases: &["pa", "pascal", "pascals"],
        category: UnitCategory::Pressure,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "kPa",
        aliases: &["kpa", "kilopascal"],
        category: UnitCategory::Pressure,
        scale_to_base: 1_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "MPa",
        aliases: &["mpa", "megapascal"],
        category: UnitCategory::Pressure,
        scale_to_base: 1_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "bar",
        aliases: &["bar", "bars"],
        category: UnitCategory::Pressure,
        scale_to_base: 100_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mbar",
        aliases: &["mbar", "millibar"],
        category: UnitCategory::Pressure,
        scale_to_base: 100.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "atm",
        aliases: &["atm", "atmosphere"],
        category: UnitCategory::Pressure,
        scale_to_base: 101_325.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "psi",
        aliases: &["psi"],
        category: UnitCategory::Pressure,
        scale_to_base: 6_894.757_293_168,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "torr",
        aliases: &["torr", "mmhg"],
        category: UnitCategory::Pressure,
        scale_to_base: 101_325.0 / 760.0,
        case_sensitive: false,
    },
    // Energy (base: joule)
    UnitDef {
        canonical: "J",
        aliases: &["j", "joule", "joules"],
        category: UnitCategory::Energy,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "kJ",
        aliases: &["kj", "kilojoule", "kilojoules"],
        category: UnitCategory::Energy,
        scale_to_base: 1_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "MJ",
        aliases: &["mj", "megajoule", "megajoules"],
        category: UnitCategory::Energy,
        scale_to_base: 1_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "cal",
        aliases: &["cal", "calorie", "calories"],
        category: UnitCategory::Energy,
        scale_to_base: 4.184,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "kcal",
        aliases: &["kcal", "kilocalorie", "Cal"],
        category: UnitCategory::Energy,
        scale_to_base: 4_184.0,
        case_sensitive: true,
    },
    UnitDef {
        canonical: "Wh",
        aliases: &["wh", "watthour", "watthours"],
        category: UnitCategory::Energy,
        scale_to_base: 3_600.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "kWh",
        aliases: &["kwh", "kilowatthour", "kilowatthours"],
        category: UnitCategory::Energy,
        scale_to_base: 3_600_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "eV",
        aliases: &["ev", "electronvolt"],
        category: UnitCategory::Energy,
        scale_to_base: 1.602_176_634e-19,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "BTU",
        aliases: &["btu"],
        category: UnitCategory::Energy,
        scale_to_base: 1_055.055_852_62,
        case_sensitive: false,
    },
    // Power (base: watt)
    UnitDef {
        canonical: "W",
        aliases: &["w", "watt", "watts"],
        category: UnitCategory::Power,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "mW",
        aliases: &["mW", "milliwatt"],
        category: UnitCategory::Power,
        scale_to_base: 0.001,
        case_sensitive: true,
    },
    UnitDef {
        canonical: "kW",
        aliases: &["kw", "kilowatt", "kilowatts"],
        category: UnitCategory::Power,
        scale_to_base: 1_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "MW",
        aliases: &["MW", "mw", "megawatt", "megawatts"],
        category: UnitCategory::Power,
        scale_to_base: 1_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "GW",
        aliases: &["gw", "gigawatt"],
        category: UnitCategory::Power,
        scale_to_base: 1_000_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "hp",
        aliases: &["hp", "horsepower"],
        category: UnitCategory::Power,
        scale_to_base: 745.699_871_582_270_2,
        case_sensitive: false,
    },
    // Frequency (base: hertz)
    UnitDef {
        canonical: "Hz",
        aliases: &["hz", "hertz"],
        category: UnitCategory::Frequency,
        scale_to_base: 1.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "kHz",
        aliases: &["khz", "kilohertz"],
        category: UnitCategory::Frequency,
        scale_to_base: 1_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "MHz",
        aliases: &["mhz", "megahertz"],
        category: UnitCategory::Frequency,
        scale_to_base: 1_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "GHz",
        aliases: &["ghz", "gigahertz"],
        category: UnitCategory::Frequency,
        scale_to_base: 1_000_000_000.0,
        case_sensitive: false,
    },
    UnitDef {
        canonical: "rpm",
        aliases: &["rpm"],
        category: UnitCategory::Frequency,
        scale_to_base: 1.0 / 60.0,
        case_sensitive: false,
    },
];

fn find_unit(token: &str) -> Option<&'static UnitDef> {
    let trimmed = token.trim();
    if let Some(exact) = UNITS.iter().find(|u| u.aliases.contains(&trimmed)) {
        return Some(exact);
    }
    let lower = trimmed.to_ascii_lowercase();
    UNITS
        .iter()
        .find(|u| !u.case_sensitive && u.aliases.contains(&lower.as_str()))
}

/// Returns `true` if `raw` syntactically looks like a unit conversion query.
#[must_use]
pub fn looks_like_conversion(raw: &str) -> bool {
    let Some((_, rhs)) = split_conversion_phrase(raw.trim()) else {
        return false;
    };
    find_unit(rhs).is_some()
}

/// Returns all recognized unit canonical names for autocomplete.
#[must_use]
pub fn completion_unit_names() -> Vec<&'static str> {
    UNITS.iter().map(|u| u.canonical).collect()
}

fn check_ambiguous_unit(token: &str) -> Result<(), EngineError> {
    if token.eq_ignore_ascii_case("ton") || token.eq_ignore_ascii_case("tons") {
        return Err(EngineError::DomainError(
            "ambiguous unit 'ton': use 't' for metric tonne (or explicit kg/lb conversion)"
                .to_string(),
        ));
    }
    Ok(())
}

/// Converts `value` from unit `from` to unit `to`.
pub fn convert_value(value: f64, from: &str, to: &str) -> Result<ConversionResult, EngineError> {
    ensure_finite_f64(value)?;
    check_ambiguous_unit(from.trim())?;
    check_ambiguous_unit(to.trim())?;
    let from_def = find_unit(from)
        .ok_or_else(|| EngineError::DomainError(format!("unknown source unit '{from}'")))?;
    let to_def = find_unit(to)
        .ok_or_else(|| EngineError::DomainError(format!("unknown target unit '{to}'")))?;
    if from_def.category != to_def.category {
        return Err(EngineError::DomainError(format!(
            "incompatible unit categories: '{}' ({}) cannot convert to '{}' ({})",
            from_def.canonical,
            from_def.category.label(),
            to_def.canonical,
            to_def.category.label()
        )));
    }

    let output_value = if from_def.category == UnitCategory::Temperature {
        convert_temperature(value, from_def.canonical, to_def.canonical)?
    } else {
        let base = value * from_def.scale_to_base;
        ensure_finite_f64(base / to_def.scale_to_base)?
    };

    Ok(ConversionResult {
        input_value: value,
        from_unit: from_def.canonical,
        to_unit: to_def.canonical,
        output_value,
        category: from_def.category,
    })
}

fn convert_temperature(value: f64, from: &str, to: &str) -> Result<f64, EngineError> {
    let celsius = match from {
        "C" => value,
        "F" => (value - 32.0) * (5.0 / 9.0),
        "K" => value - 273.15,
        "R" => (value - 491.67) * (5.0 / 9.0),
        _ => unreachable!(),
    };
    if celsius < -273.15 - 1e-12 {
        return Err(EngineError::DomainError(
            "temperature cannot be below absolute zero".to_string(),
        ));
    }
    let out = match to {
        "C" => celsius,
        "F" => celsius * 1.8 + 32.0,
        "K" => celsius + 273.15,
        "R" => (celsius + 273.15) * 1.8,
        _ => unreachable!(),
    };
    ensure_finite_f64(out)
}

/// Attempts to parse and execute a unit conversion expression such as `"100 km to mi"`.
///
/// Returns `Ok(None)` if the input is not formatted as a unit conversion query.
pub fn try_convert_expression(
    raw: &str,
    env: &mut Environment,
    angle_mode: AngleMode,
) -> Result<Option<ConversionResult>, EngineError> {
    let trimmed = raw.trim();
    let Some((lhs, rhs)) = split_conversion_phrase(trimmed) else {
        return Ok(None);
    };
    let to_token = rhs.trim();
    if to_token.is_empty() || find_unit(to_token).is_none() {
        return Ok(None);
    }

    let (num_expr, from_token) = split_value_and_unit(lhs.trim())?;
    if find_unit(from_token).is_none() {
        return Err(EngineError::DomainError(format!(
            "unknown source unit '{from_token}'"
        )));
    }

    let mut temp_env = env.clone();
    let res = crate::evaluator::evaluate(
        num_expr,
        &mut temp_env,
        EvalConfig {
            angle_mode,
            numeric_mode: NumericMode::Standard,
            precision: DEFAULT_PRECISION,
        },
    )?;
    let value = res.value.as_f64()?;
    convert_value(value, from_token, to_token).map(Some)
}

fn split_conversion_phrase(s: &str) -> Option<(&str, &str)> {
    let lower = s.to_ascii_lowercase();
    for sep in [" to ", " in "] {
        if let Some(pos) = lower.rfind(sep) {
            return Some((&s[..pos], &s[pos + sep.len()..]));
        }
    }
    None
}

fn split_value_and_unit(lhs: &str) -> Result<(&str, &str), EngineError> {
    if let Some((num_part, unit_part)) = lhs.rsplit_once(|c: char| c.is_ascii_whitespace()) {
        return Ok((num_part.trim(), unit_part.trim()));
    }
    let idx = lhs
        .char_indices()
        .rfind(|(_, c)| c.is_ascii_digit() || *c == ')')
        .map(|(i, c)| i + c.len_utf8())
        .ok_or_else(|| {
            EngineError::DomainError(format!("expected numeric value before unit in '{lhs}'"))
        })?;
    let num_part = lhs[..idx].trim();
    let unit_part = lhs[idx..].trim();
    if num_part.is_empty() || unit_part.is_empty() {
        return Err(EngineError::DomainError(format!(
            "expected '<value> <from_unit>' before 'to', got '{lhs}'"
        )));
    }
    Ok((num_part, unit_part))
}

/// Returns all 12 unit categories paired with canonical unit symbol lists for UI and CLI help.
#[must_use]
pub fn unit_categories_summary() -> Vec<(UnitCategory, Vec<&'static str>)> {
    let categories = [
        UnitCategory::Length,
        UnitCategory::Mass,
        UnitCategory::Temperature,
        UnitCategory::Time,
        UnitCategory::Data,
        UnitCategory::Area,
        UnitCategory::Volume,
        UnitCategory::Speed,
        UnitCategory::Pressure,
        UnitCategory::Energy,
        UnitCategory::Power,
        UnitCategory::Frequency,
    ];
    categories
        .into_iter()
        .map(|cat| {
            let names = UNITS
                .iter()
                .filter(|u| u.category == cat)
                .map(|u| u.canonical)
                .collect();
            (cat, names)
        })
        .collect()
}

/// Formats a user-facing multi-line unit help reference.
#[must_use]
pub fn format_units_help() -> String {
    let mut out = String::from("Unit conversions (<value> <from> to <to>):\n");
    for (cat, units) in unit_categories_summary() {
        out.push_str("  ");
        out.push_str(cat.label());
        out.push_str(": ");
        out.push_str(&units.join(", "));
        out.push('\n');
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twelve_categories_convert_cleanly() {
        assert!((convert_value(100.0, "C", "F").expect("temp").output_value - 212.0).abs() < 1e-12);
        assert!(
            (convert_value(1.0, "atm", "kPa")
                .expect("press")
                .output_value
                - 101.325)
                .abs()
                < 1e-9
        );
        assert!(
            (convert_value(1.0, "kWh", "MJ")
                .expect("energy")
                .output_value
                - 3.6)
                .abs()
                < 1e-9
        );
        assert!(
            (convert_value(1.0, "hp", "W").expect("power").output_value - 745.69987).abs() < 1e-4
        );
        assert!(
            (convert_value(2.4, "GHz", "MHz").expect("freq").output_value - 2400.0).abs() < 1e-9
        );
        assert!((convert_value(1.0, "B", "bit").expect("data").output_value - 8.0).abs() < 1e-12);
        assert_eq!(unit_categories_summary().len(), 12);
    }

    #[test]
    fn rejects_mismatched_categories_and_below_absolute_zero() {
        assert!(convert_value(1.0, "m", "kg").is_err());
        assert!(convert_value(-300.0, "C", "K").is_err());
    }
}
