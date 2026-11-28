/// Built-in mathematical constants recognized by the parser and evaluator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Constant {
    Pi,
    E,
    Tau,
    Phi,
    Inf,
    Nan,
}

/// Descriptive metadata for a built-in constant.
#[derive(Debug, Clone, Copy)]
pub struct ConstantInfo {
    pub constant: Constant,
    pub name: &'static str,
    pub description: &'static str,
    pub value: f64,
}

/// Golden ratio `(1 + sqrt(5)) / 2`.
const PHI: f64 = 1.618_033_988_749_895;

const CONSTANTS: &[ConstantInfo] = &[
    ConstantInfo {
        constant: Constant::Pi,
        name: "pi",
        description: "Archimedes' constant (ratio of circumference to diameter)",
        value: std::f64::consts::PI,
    },
    ConstantInfo {
        constant: Constant::E,
        name: "e",
        description: "Euler's number (base of the natural logarithm)",
        value: std::f64::consts::E,
    },
    ConstantInfo {
        constant: Constant::Tau,
        name: "tau",
        description: "Circle constant equal to 2 * pi",
        value: std::f64::consts::TAU,
    },
    ConstantInfo {
        constant: Constant::Phi,
        name: "phi",
        description: "Golden ratio (1 + sqrt(5)) / 2",
        value: PHI,
    },
    ConstantInfo {
        constant: Constant::Inf,
        name: "inf",
        description: "IEEE-754 positive infinity",
        value: f64::INFINITY,
    },
    ConstantInfo {
        constant: Constant::Nan,
        name: "nan",
        description: "IEEE-754 Not-a-Number sentinel",
        value: f64::NAN,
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
        }
    }

    /// IEEE-754 `f64` value of the constant.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        match self {
            Self::Pi => std::f64::consts::PI,
            Self::E => std::f64::consts::E,
            Self::Tau => std::f64::consts::TAU,
            Self::Phi => PHI,
            Self::Inf => f64::INFINITY,
            Self::Nan => f64::NAN,
        }
    }
}

/// Looks up a built-in constant by name (case-insensitive).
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
    } else if name.eq_ignore_ascii_case("inf") {
        Some(Constant::Inf)
    } else if name.eq_ignore_ascii_case("nan") {
        Some(Constant::Nan)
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
