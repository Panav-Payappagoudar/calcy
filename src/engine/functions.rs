use crate::engine::errors::EngineError;
use crate::engine::value::{
    AngleMode, check_binary_result, check_unary_result, eval_factorial, eval_pow, normalize_zero,
};

/// Descriptive metadata for a built-in mathematical function.
#[derive(Debug, Clone, Copy)]
pub struct FunctionInfo {
    pub name: &'static str,
    pub signature: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
}

const FUNCTIONS: &[FunctionInfo] = &[
    FunctionInfo {
        name: "sin",
        signature: "sin(x)",
        category: "Trigonometry",
        summary: "Sine of x (uses current angle mode: RAD or DEG)",
    },
    FunctionInfo {
        name: "cos",
        signature: "cos(x)",
        category: "Trigonometry",
        summary: "Cosine of x (uses current angle mode: RAD or DEG)",
    },
    FunctionInfo {
        name: "tan",
        signature: "tan(x)",
        category: "Trigonometry",
        summary: "Tangent of x (uses current angle mode: RAD or DEG)",
    },
    FunctionInfo {
        name: "asin",
        signature: "asin(x)",
        category: "Trigonometry",
        summary: "Inverse sine of x in [-1, 1] (returns RAD or DEG)",
    },
    FunctionInfo {
        name: "acos",
        signature: "acos(x)",
        category: "Trigonometry",
        summary: "Inverse cosine of x in [-1, 1] (returns RAD or DEG)",
    },
    FunctionInfo {
        name: "atan",
        signature: "atan(x)",
        category: "Trigonometry",
        summary: "Inverse tangent of x (returns RAD or DEG)",
    },
    FunctionInfo {
        name: "atan2",
        signature: "atan2(y, x)",
        category: "Trigonometry",
        summary: "Four-quadrant inverse tangent of y/x (returns RAD or DEG)",
    },
    FunctionInfo {
        name: "deg",
        signature: "deg(rad)",
        category: "Trigonometry",
        summary: "Converts radians to degrees",
    },
    FunctionInfo {
        name: "rad",
        signature: "rad(deg)",
        category: "Trigonometry",
        summary: "Converts degrees to radians",
    },
    FunctionInfo {
        name: "sinh",
        signature: "sinh(x)",
        category: "Hyperbolic",
        summary: "Hyperbolic sine of x",
    },
    FunctionInfo {
        name: "cosh",
        signature: "cosh(x)",
        category: "Hyperbolic",
        summary: "Hyperbolic cosine of x",
    },
    FunctionInfo {
        name: "tanh",
        signature: "tanh(x)",
        category: "Hyperbolic",
        summary: "Hyperbolic tangent of x",
    },
    FunctionInfo {
        name: "asinh",
        signature: "asinh(x)",
        category: "Hyperbolic",
        summary: "Inverse hyperbolic sine of x",
    },
    FunctionInfo {
        name: "acosh",
        signature: "acosh(x)",
        category: "Hyperbolic",
        summary: "Inverse hyperbolic cosine of x for x >= 1",
    },
    FunctionInfo {
        name: "atanh",
        signature: "atanh(x)",
        category: "Hyperbolic",
        summary: "Inverse hyperbolic tangent of x for |x| < 1",
    },
    FunctionInfo {
        name: "ln",
        signature: "ln(x)",
        category: "Logarithms",
        summary: "Natural logarithm (base e) for x > 0",
    },
    FunctionInfo {
        name: "log10",
        signature: "log10(x)",
        category: "Logarithms",
        summary: "Common logarithm (base 10) for x > 0",
    },
    FunctionInfo {
        name: "log2",
        signature: "log2(x)",
        category: "Logarithms",
        summary: "Binary logarithm (base 2) for x > 0",
    },
    FunctionInfo {
        name: "log",
        signature: "log(x[, base])",
        category: "Logarithms",
        summary: "Logarithm base 10, or base `base` when two arguments are provided",
    },
    FunctionInfo {
        name: "exp",
        signature: "exp(x)",
        category: "Exponential & Roots",
        summary: "Exponential function e^x",
    },
    FunctionInfo {
        name: "pow",
        signature: "pow(base, exp)",
        category: "Exponential & Roots",
        summary: "Raises base to exponent exp",
    },
    FunctionInfo {
        name: "sqrt",
        signature: "sqrt(x)",
        category: "Exponential & Roots",
        summary: "Principal square root for x >= 0",
    },
    FunctionInfo {
        name: "cbrt",
        signature: "cbrt(x)",
        category: "Exponential & Roots",
        summary: "Real cube root of x",
    },
    FunctionInfo {
        name: "hypot",
        signature: "hypot(x, y)",
        category: "Exponential & Roots",
        summary: "Euclidean hypotenuse sqrt(x^2 + y^2) without intermediate overflow",
    },
    FunctionInfo {
        name: "abs",
        signature: "abs(x)",
        category: "Rounding & Utility",
        summary: "Absolute value |x|",
    },
    FunctionInfo {
        name: "sign",
        signature: "sign(x)",
        category: "Rounding & Utility",
        summary: "Sign of x (-1 for negative, 0 for zero, 1 for positive)",
    },
    FunctionInfo {
        name: "floor",
        signature: "floor(x)",
        category: "Rounding & Utility",
        summary: "Largest integer <= x",
    },
    FunctionInfo {
        name: "ceil",
        signature: "ceil(x)",
        category: "Rounding & Utility",
        summary: "Smallest integer >= x",
    },
    FunctionInfo {
        name: "round",
        signature: "round(x)",
        category: "Rounding & Utility",
        summary: "Nearest integer (half away from zero)",
    },
    FunctionInfo {
        name: "trunc",
        signature: "trunc(x)",
        category: "Rounding & Utility",
        summary: "Integer part of x (rounded toward zero)",
    },
    FunctionInfo {
        name: "min",
        signature: "min(a, ...)",
        category: "Aggregation & Combinatorics",
        summary: "Minimum value among one or more arguments",
    },
    FunctionInfo {
        name: "max",
        signature: "max(a, ...)",
        category: "Aggregation & Combinatorics",
        summary: "Maximum value among one or more arguments",
    },
    FunctionInfo {
        name: "factorial",
        signature: "factorial(n)",
        category: "Aggregation & Combinatorics",
        summary: "Factorial n! for non-negative integers up to 170",
    },
    FunctionInfo {
        name: "ncr",
        signature: "ncr(n, r)",
        category: "Aggregation & Combinatorics",
        summary: "Binomial coefficient C(n, r) for integers 0 <= r <= n",
    },
    FunctionInfo {
        name: "npr",
        signature: "npr(n, r)",
        category: "Aggregation & Combinatorics",
        summary: "Permutations P(n, r) for integers 0 <= r <= n",
    },
    FunctionInfo {
        name: "gcd",
        signature: "gcd(a, b)",
        category: "Number Theory",
        summary: "Greatest common divisor of two integers",
    },
    FunctionInfo {
        name: "lcm",
        signature: "lcm(a, b)",
        category: "Number Theory",
        summary: "Least common multiple of two integers",
    },
];

/// Returns metadata for all built-in functions.
#[must_use]
pub const fn all() -> &'static [FunctionInfo] {
    FUNCTIONS
}

/// Looks up metadata for a built-in function (case-insensitive).
#[must_use]
pub fn lookup(name: &str) -> Option<&'static FunctionInfo> {
    FUNCTIONS
        .iter()
        .find(|info| info.name.eq_ignore_ascii_case(name))
}

/// Returns true if `name` matches a built-in function (case-insensitive).
#[must_use]
pub fn exists(name: &str) -> bool {
    lookup(name).is_some()
}

/// Evaluates a built-in function call on `f64` arguments.
pub fn evaluate(name: &str, args: &[f64], angle_mode: AngleMode) -> Result<f64, EngineError> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        // Trigonometry
        "sin" => {
            let x = expect_one(name, args)?;
            trig_sin(x, angle_mode)
        }
        "cos" => {
            let x = expect_one(name, args)?;
            trig_cos(x, angle_mode)
        }
        "tan" => {
            let x = expect_one(name, args)?;
            trig_tan(x, angle_mode)
        }
        "asin" => {
            let x = expect_one(name, args)?;
            trig_asin(x, angle_mode)
        }
        "acos" => {
            let x = expect_one(name, args)?;
            trig_acos(x, angle_mode)
        }
        "atan" => {
            let x = expect_one(name, args)?;
            trig_atan(x, angle_mode)
        }
        "atan2" => {
            let (y, x) = expect_two(name, args)?;
            trig_atan2(y, x, angle_mode)
        }
        "deg" => {
            let x = expect_one(name, args)?;
            check_unary_result(x, x.to_degrees(), "deg")
        }
        "rad" => {
            let x = expect_one(name, args)?;
            check_unary_result(x, x.to_radians(), "rad")
        }

        // Hyperbolic
        "sinh" => {
            let x = expect_one(name, args)?;
            check_unary_result(x, x.sinh(), "sinh")
        }
        "cosh" => {
            let x = expect_one(name, args)?;
            check_unary_result(x, x.cosh(), "cosh")
        }
        "tanh" => {
            let x = expect_one(name, args)?;
            Ok(normalize_zero(x.tanh()))
        }
        "asinh" => {
            let x = expect_one(name, args)?;
            check_unary_result(x, x.asinh(), "asinh")
        }
        "acosh" => {
            let x = expect_one(name, args)?;
            if x.is_nan() {
                return Ok(f64::NAN);
            }
            if x < 1.0 {
                return Err(EngineError::DomainError(
                    "acosh requires argument >= 1".to_string(),
                ));
            }
            check_unary_result(x, x.acosh(), "acosh")
        }
        "atanh" => {
            let x = expect_one(name, args)?;
            if x.is_nan() {
                return Ok(f64::NAN);
            }
            if !(-1.0 < x && x < 1.0) {
                return Err(EngineError::DomainError(
                    "atanh requires argument strictly inside (-1, 1)".to_string(),
                ));
            }
            Ok(normalize_zero(x.atanh()))
        }

        // Logarithms
        "ln" => {
            let x = expect_one(name, args)?;
            eval_log_base(x, std::f64::consts::E, "ln")
        }
        "log10" => {
            let x = expect_one(name, args)?;
            eval_log_base(x, 10.0, "log10")
        }
        "log2" => {
            let x = expect_one(name, args)?;
            eval_log_base(x, 2.0, "log2")
        }
        "log" => match args.len() {
            1 => eval_log_base(args[0], 10.0, "log"),
            2 => eval_log_base(args[0], args[1], "log"),
            actual => Err(EngineError::InvalidArity {
                name: name.to_string(),
                expected: "1 or 2".to_string(),
                actual,
            }),
        },

        // Exponential & roots
        "exp" => {
            let x = expect_one(name, args)?;
            check_unary_result(x, x.exp(), "exp")
        }
        "pow" => {
            let (base, exp) = expect_two(name, args)?;
            eval_pow(base, exp)
        }
        "sqrt" => {
            let x = expect_one(name, args)?;
            if x < 0.0 {
                return Err(EngineError::DomainError(
                    "square root of negative number".to_string(),
                ));
            }
            Ok(normalize_zero(x.sqrt()))
        }
        "cbrt" => {
            let x = expect_one(name, args)?;
            Ok(normalize_zero(x.cbrt()))
        }
        "hypot" => {
            let (x, y) = expect_two(name, args)?;
            check_binary_result(x, y, x.hypot(y), "hypot")
        }

        // Rounding & utility
        "abs" => {
            let x = expect_one(name, args)?;
            Ok(normalize_zero(x.abs()))
        }
        "sign" => {
            let x = expect_one(name, args)?;
            if x.is_nan() {
                Ok(f64::NAN)
            } else if x > 0.0 {
                Ok(1.0)
            } else if x < 0.0 {
                Ok(-1.0)
            } else {
                Ok(0.0)
            }
        }
        "floor" => {
            let x = expect_one(name, args)?;
            Ok(normalize_zero(x.floor()))
        }
        "ceil" => {
            let x = expect_one(name, args)?;
            Ok(normalize_zero(x.ceil()))
        }
        "round" => {
            let x = expect_one(name, args)?;
            Ok(normalize_zero(x.round()))
        }
        "trunc" => {
            let x = expect_one(name, args)?;
            Ok(normalize_zero(x.trunc()))
        }

        // Aggregation, combinatorics & number theory
        "min" => eval_variadic_extreme(name, args, true),
        "max" => eval_variadic_extreme(name, args, false),
        "factorial" => {
            let x = expect_one(name, args)?;
            eval_factorial(x)
        }
        "ncr" => {
            let (n, r) = expect_two(name, args)?;
            eval_ncr(n, r)
        }
        "npr" => {
            let (n, r) = expect_two(name, args)?;
            eval_npr(n, r)
        }
        "gcd" => {
            let (a, b) = expect_two(name, args)?;
            eval_gcd(a, b)
        }
        "lcm" => {
            let (a, b) = expect_two(name, args)?;
            eval_lcm(a, b)
        }

        _ => Err(EngineError::UnknownFunction(name.to_string())),
    }
}

fn expect_one(name: &str, args: &[f64]) -> Result<f64, EngineError> {
    if args.len() != 1 {
        return Err(EngineError::InvalidArity {
            name: name.to_string(),
            expected: "1".to_string(),
            actual: args.len(),
        });
    }
    Ok(args[0])
}

fn expect_two(name: &str, args: &[f64]) -> Result<(f64, f64), EngineError> {
    if args.len() != 2 {
        return Err(EngineError::InvalidArity {
            name: name.to_string(),
            expected: "2".to_string(),
            actual: args.len(),
        });
    }
    Ok((args[0], args[1]))
}

fn require_exact_i64(val: f64, fn_name: &str) -> Result<i64, EngineError> {
    // IEEE-754 f64 represents every integer up to 2^53 exactly.
    const MAX_EXACT_INT: f64 = 9_007_199_254_740_992.0;
    if !val.is_finite() || val.fract() != 0.0 {
        return Err(EngineError::DomainError(format!(
            "{fn_name} requires finite integer arguments"
        )));
    }
    if val.abs() > MAX_EXACT_INT {
        return Err(EngineError::Overflow(format!(
            "{fn_name} integer argument exceeds exact 53-bit f64 precision"
        )));
    }
    #[allow(clippy::cast_possible_truncation)]
    Ok(val as i64)
}

fn eval_ncr(n_f: f64, r_f: f64) -> Result<f64, EngineError> {
    let n = require_exact_i64(n_f, "ncr")?;
    let r = require_exact_i64(r_f, "ncr")?;
    if n < 0 || r < 0 || r > n {
        return Err(EngineError::DomainError(
            "ncr(n, r) requires integers 0 <= r <= n".to_string(),
        ));
    }
    let k = r.min(n - r);
    #[allow(clippy::cast_sign_loss)]
    let k_u = k as u64;
    #[allow(clippy::cast_sign_loss)]
    let n_u = n as u64;

    let mut acc = 1.0_f64;
    for i in 1..=k_u {
        #[allow(clippy::cast_precision_loss)]
        {
            acc = (acc * (n_u - k_u + i) as f64) / (i as f64);
        }
        if !acc.is_finite() {
            return Err(EngineError::Overflow("ncr overflow".to_string()));
        }
    }
    Ok(acc.round())
}

fn eval_npr(n_f: f64, r_f: f64) -> Result<f64, EngineError> {
    let n = require_exact_i64(n_f, "npr")?;
    let r = require_exact_i64(r_f, "npr")?;
    if n < 0 || r < 0 || r > n {
        return Err(EngineError::DomainError(
            "npr(n, r) requires integers 0 <= r <= n".to_string(),
        ));
    }
    #[allow(clippy::cast_sign_loss)]
    let n_u = n as u64;
    #[allow(clippy::cast_sign_loss)]
    let r_u = r as u64;

    let mut acc = 1.0_f64;
    for i in 0..r_u {
        #[allow(clippy::cast_precision_loss)]
        {
            acc *= (n_u - i) as f64;
        }
        if !acc.is_finite() {
            return Err(EngineError::Overflow("npr overflow".to_string()));
        }
    }
    Ok(acc)
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn eval_gcd(a_f: f64, b_f: f64) -> Result<f64, EngineError> {
    let a = require_exact_i64(a_f, "gcd")?.unsigned_abs();
    let b = require_exact_i64(b_f, "gcd")?.unsigned_abs();
    #[allow(clippy::cast_precision_loss)]
    Ok(gcd_u64(a, b) as f64)
}

fn eval_lcm(a_f: f64, b_f: f64) -> Result<f64, EngineError> {
    let a = require_exact_i64(a_f, "lcm")?.unsigned_abs();
    let b = require_exact_i64(b_f, "lcm")?.unsigned_abs();
    if a == 0 || b == 0 {
        return Ok(0.0);
    }
    let g = gcd_u64(a, b);
    let prod = (a / g)
        .checked_mul(b)
        .ok_or_else(|| EngineError::Overflow("lcm overflow".to_string()))?;
    #[allow(clippy::cast_precision_loss)]
    Ok(prod as f64)
}

fn eval_log_base(x: f64, base: f64, fn_name: &str) -> Result<f64, EngineError> {
    if x.is_nan() || base.is_nan() {
        return Ok(f64::NAN);
    }
    if x <= 0.0 {
        return Err(EngineError::DomainError(format!(
            "{fn_name} requires a strictly positive argument"
        )));
    }
    if base <= 0.0 || base == 1.0 {
        return Err(EngineError::DomainError(format!(
            "{fn_name} base must be positive and not equal to 1"
        )));
    }
    let result = if (base - 10.0).abs() == 0.0 {
        x.log10()
    } else if (base - 2.0).abs() == 0.0 {
        x.log2()
    } else if (base - std::f64::consts::E).abs() == 0.0 {
        x.ln()
    } else {
        x.log(base)
    };
    check_binary_result(x, base, result, fn_name)
}

fn eval_variadic_extreme(name: &str, args: &[f64], is_min: bool) -> Result<f64, EngineError> {
    if args.is_empty() {
        return Err(EngineError::InvalidArity {
            name: name.to_string(),
            expected: "at least 1".to_string(),
            actual: 0,
        });
    }
    let mut best = args[0];
    if best.is_nan() {
        return Ok(f64::NAN);
    }
    for &val in &args[1..] {
        if val.is_nan() {
            return Ok(f64::NAN);
        }
        if (is_min && val < best) || (!is_min && val > best) {
            best = val;
        }
    }
    Ok(normalize_zero(best))
}

fn deg_reduce_quadrant(deg: f64) -> (i32, f64) {
    let rem = deg.rem_euclid(360.0);
    #[allow(clippy::cast_possible_truncation)]
    let raw_q = ((rem + 45.0) / 90.0).floor() as i32;
    let delta = rem - f64::from(raw_q) * 90.0;
    let q = raw_q.rem_euclid(4);
    (q, delta)
}

fn sin_small_deg(delta: f64) -> f64 {
    if delta == 0.0 {
        0.0
    } else if delta == 30.0 {
        0.5
    } else if delta == -30.0 {
        -0.5
    } else {
        delta.to_radians().sin()
    }
}

fn cos_small_deg(delta: f64) -> f64 {
    if delta == 0.0 {
        1.0
    } else {
        delta.to_radians().cos()
    }
}

fn trig_sin(x: f64, mode: AngleMode) -> Result<f64, EngineError> {
    if x.is_nan() {
        return Ok(f64::NAN);
    }
    if x.is_infinite() {
        return Err(EngineError::DomainError(
            "sin is undefined for infinite angles".to_string(),
        ));
    }
    let res = match mode {
        AngleMode::Rad => x.sin(),
        AngleMode::Deg => {
            let (q, delta) = deg_reduce_quadrant(x);
            match q {
                0 => sin_small_deg(delta),
                1 => cos_small_deg(delta),
                2 => -sin_small_deg(delta),
                3 => -cos_small_deg(delta),
                _ => unreachable!(),
            }
        }
    };
    Ok(normalize_zero(res))
}

fn trig_cos(x: f64, mode: AngleMode) -> Result<f64, EngineError> {
    if x.is_nan() {
        return Ok(f64::NAN);
    }
    if x.is_infinite() {
        return Err(EngineError::DomainError(
            "cos is undefined for infinite angles".to_string(),
        ));
    }
    let res = match mode {
        AngleMode::Rad => x.cos(),
        AngleMode::Deg => {
            let (q, delta) = deg_reduce_quadrant(x);
            match q {
                0 => cos_small_deg(delta),
                1 => -sin_small_deg(delta),
                2 => -cos_small_deg(delta),
                3 => sin_small_deg(delta),
                _ => unreachable!(),
            }
        }
    };
    Ok(normalize_zero(res))
}

fn trig_tan(x: f64, mode: AngleMode) -> Result<f64, EngineError> {
    if x.is_nan() {
        return Ok(f64::NAN);
    }
    if x.is_infinite() {
        return Err(EngineError::DomainError(
            "tan is undefined for infinite angles".to_string(),
        ));
    }
    match mode {
        AngleMode::Rad => check_unary_result(x, x.tan(), "tan"),
        AngleMode::Deg => {
            let (q, delta) = deg_reduce_quadrant(x);
            if delta == 0.0 && (q == 1 || q == 3) {
                return Err(EngineError::DomainError(
                    "tan is undefined at odd multiples of 90 degrees".to_string(),
                ));
            }
            if delta == 45.0 {
                return Ok(if q == 0 || q == 2 { 1.0 } else { -1.0 });
            }
            if delta == -45.0 {
                return Ok(if q == 0 || q == 2 { -1.0 } else { 1.0 });
            }
            let s = trig_sin(x, AngleMode::Deg)?;
            let c = trig_cos(x, AngleMode::Deg)?;
            if c == 0.0 {
                return Err(EngineError::DomainError(
                    "tan is undefined at odd multiples of 90 degrees".to_string(),
                ));
            }
            Ok(normalize_zero(s / c))
        }
    }
}

fn trig_asin(x: f64, mode: AngleMode) -> Result<f64, EngineError> {
    if x.is_nan() {
        return Ok(f64::NAN);
    }
    if !(-1.0..=1.0).contains(&x) {
        return Err(EngineError::DomainError(
            "asin argument must be in [-1, 1]".to_string(),
        ));
    }
    let out = match mode {
        AngleMode::Rad => x.asin(),
        AngleMode::Deg => {
            if x == 0.0 {
                0.0
            } else if x == 0.5 {
                30.0
            } else if x == -0.5 {
                -30.0
            } else if x == 1.0 {
                90.0
            } else if x == -1.0 {
                -90.0
            } else {
                x.asin().to_degrees()
            }
        }
    };
    Ok(normalize_zero(out))
}

fn trig_acos(x: f64, mode: AngleMode) -> Result<f64, EngineError> {
    if x.is_nan() {
        return Ok(f64::NAN);
    }
    if !(-1.0..=1.0).contains(&x) {
        return Err(EngineError::DomainError(
            "acos argument must be in [-1, 1]".to_string(),
        ));
    }
    let out = match mode {
        AngleMode::Rad => x.acos(),
        AngleMode::Deg => {
            if x == 1.0 {
                0.0
            } else if x == 0.5 {
                60.0
            } else if x == 0.0 {
                90.0
            } else if x == -0.5 {
                120.0
            } else if x == -1.0 {
                180.0
            } else {
                x.acos().to_degrees()
            }
        }
    };
    Ok(normalize_zero(out))
}

fn trig_atan(x: f64, mode: AngleMode) -> Result<f64, EngineError> {
    if x.is_nan() {
        return Ok(f64::NAN);
    }
    let out = match mode {
        AngleMode::Rad => x.atan(),
        AngleMode::Deg => {
            if x == 0.0 {
                0.0
            } else if x == 1.0 {
                45.0
            } else if x == -1.0 {
                -45.0
            } else {
                x.atan().to_degrees()
            }
        }
    };
    Ok(normalize_zero(out))
}

fn trig_atan2(y: f64, x: f64, mode: AngleMode) -> Result<f64, EngineError> {
    if y.is_nan() || x.is_nan() {
        return Ok(f64::NAN);
    }
    let rad = y.atan2(x);
    let out = match mode {
        AngleMode::Rad => rad,
        AngleMode::Deg => rad.to_degrees(),
    };
    Ok(normalize_zero(out))
}
