/// Built-in mathematical constants recognized by the parser and evaluator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Constant {
    Pi,
    E,
    Tau,
    Phi,
    Inf,
    Nan,
    I,
}

/// Descriptive metadata for a built-in constant.
#[derive(Debug, Clone, Copy)]
pub struct ConstantInfo {
    pub constant: Constant,
    pub name: &'static str,
    pub description: &'static str,
    pub value_display: &'static str,
}

/// Golden ratio `(1 + sqrt(5)) / 2`.
pub const PHI_F64: f64 = 1.618_033_988_749_895;

const CONSTANTS: &[ConstantInfo] = &[
    ConstantInfo {
        constant: Constant::Pi,
        name: "pi",
        description: "Archimedes' constant (ratio of circumference to diameter)",
        value_display: "3.14159265359",
    },
    ConstantInfo {
        constant: Constant::E,
        name: "e",
        description: "Euler's number (base of the natural logarithm)",
        value_display: "2.71828182846",
    },
    ConstantInfo {
        constant: Constant::Tau,
        name: "tau",
        description: "Circle constant equal to 2 * pi",
        value_display: "6.28318530718",
    },
    ConstantInfo {
        constant: Constant::Phi,
        name: "phi",
        description: "Golden ratio (1 + sqrt(5)) / 2",
        value_display: "1.61803398875",
    },
    ConstantInfo {
        constant: Constant::Inf,
        name: "inf",
        description: "IEEE-754 positive infinity (alias: infinity)",
        value_display: "inf",
    },
    ConstantInfo {
        constant: Constant::Nan,
        name: "nan",
        description: "IEEE-754 Not-a-Number sentinel",
        value_display: "nan",
    },
    ConstantInfo {
        constant: Constant::I,
        name: "i",
        description: "Imaginary unit sqrt(-1)",
        value_display: "i",
    },
];

impl Constant {
    /// Canonical lowercase identifier for this constant.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pi => "pi",
            Self::E => "e",
            Self::Tau => "tau",
            Self::Phi => "phi",
            Self::Inf => "inf",
            Self::Nan => "nan",
            Self::I => "i",
        }
    }

    /// Real `f64` value for real-valued constants (`None` for the imaginary unit `i`).
    #[must_use]
    pub const fn as_real_f64(self) -> Option<f64> {
        match self {
            Self::Pi => Some(std::f64::consts::PI),
            Self::E => Some(std::f64::consts::E),
            Self::Tau => Some(std::f64::consts::TAU),
            Self::Phi => Some(PHI_F64),
            Self::Inf => Some(f64::INFINITY),
            Self::Nan => Some(f64::NAN),
            Self::I => None,
        }
    }
}

/// Looks up a built-in constant by name.
///
/// `pi`, `e`, `tau`, `phi`, `inf`/`infinity`, and `nan` match case-insensitively.
/// Lowercase `i` matches the imaginary unit (leaving uppercase `I` free for user matrices).
#[must_use]
pub fn lookup(name: &str) -> Option<Constant> {
    if name.eq_ignore_ascii_case("pi") {
        Some(Constant::Pi)
    } else if name.eq_ignore_ascii_case("e") {
        Some(Constant::E)
    } else if name.eq_ignore_ascii_case("tau") {
        Some(Constant::Tau)
    } else if name.eq_ignore_ascii_case("phi") {
        Some(Constant::Phi)
    } else if name.eq_ignore_ascii_case("inf") || name.eq_ignore_ascii_case("infinity") {
        Some(Constant::Inf)
    } else if name.eq_ignore_ascii_case("nan") {
        Some(Constant::Nan)
    } else if name == "i" {
        Some(Constant::I)
    } else {
        None
    }
}

/// Returns true if `name` is reserved (`ans` or any built-in constant).
#[must_use]
pub fn is_reserved_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("ans") || lookup(name).is_some()
}

/// Returns metadata for all built-in constants.
#[must_use]
pub const fn all() -> &'static [ConstantInfo] {
    CONSTANTS
}
