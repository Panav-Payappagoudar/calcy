//! Built-in mathematical function catalog and scalar evaluation helpers.

use crate::errors::EngineError;
use crate::numeric::{AngleMode, NumberBackend, ensure_finite_f64};

const MAX_FACTORIAL_F64: u64 = 170;

/// High-level grouping for UI function browsers and help output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionCategory {
    Basic,
    Trigonometry,
    Exponential,
    Discrete,
    Complex,
    MatrixVector,
    Statistics,
    Calculus,
}

impl FunctionCategory {
    /// Human-readable category name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Basic => "Basic & Rounding",
            Self::Trigonometry => "Trigonometry & Hyperbolic",
            Self::Exponential => "Logarithms & Exponentials",
            Self::Discrete => "Discrete & Combinatorics",
            Self::Complex => "Complex Numbers",
            Self::MatrixVector => "Matrices & Vectors",
            Self::Statistics => "Statistics & Probability",
            Self::Calculus => "Numerical Calculus & Solvers",
        }
    }
}

/// Documentation metadata for a built-in mathematical function.
#[derive(Debug, Clone, Copy)]
pub struct FunctionMeta {
    pub name: &'static str,
    pub signature: &'static str,
    pub category: FunctionCategory,
    pub summary: &'static str,
}

/// Catalog of all built-in functions supported by `calcy-core`.
pub const FUNCTION_CATALOG: &[FunctionMeta] = &[
    FunctionMeta {
        name: "sqrt",
        signature: "sqrt(x)",
        category: FunctionCategory::Basic,
        summary: "Principal square root",
    },
    FunctionMeta {
        name: "cbrt",
        signature: "cbrt(x)",
        category: FunctionCategory::Basic,
        summary: "Real or principal cube root",
    },
    FunctionMeta {
        name: "abs",
        signature: "abs(x)",
        category: FunctionCategory::Basic,
        summary: "Absolute value or complex/vector magnitude",
    },
    FunctionMeta {
        name: "floor",
        signature: "floor(x)",
        category: FunctionCategory::Basic,
        summary: "Greatest integer <= x",
    },
    FunctionMeta {
        name: "ceil",
        signature: "ceil(x)",
        category: FunctionCategory::Basic,
        summary: "Smallest integer >= x",
    },
    FunctionMeta {
        name: "round",
        signature: "round(x)",
        category: FunctionCategory::Basic,
        summary: "Round to nearest integer",
    },
    FunctionMeta {
        name: "trunc",
        signature: "trunc(x)",
        category: FunctionCategory::Basic,
        summary: "Truncate fractional part toward zero",
    },
    FunctionMeta {
        name: "sign",
        signature: "sign(x)",
        category: FunctionCategory::Basic,
        summary: "Sign of x (-1, 0, or 1)",
    },
    FunctionMeta {
        name: "hypot",
        signature: "hypot(a, b)",
        category: FunctionCategory::Basic,
        summary: "Euclidean distance sqrt(a^2 + b^2)",
    },
    FunctionMeta {
        name: "deg",
        signature: "deg(rad)",
        category: FunctionCategory::Trigonometry,
        summary: "Convert radians to degrees",
    },
    FunctionMeta {
        name: "rad",
        signature: "rad(deg)",
        category: FunctionCategory::Trigonometry,
        summary: "Convert degrees to radians",
    },
    FunctionMeta {
        name: "min",
        signature: "min(a, b, ...)",
        category: FunctionCategory::Basic,
        summary: "Minimum of arguments or vector",
    },
    FunctionMeta {
        name: "max",
        signature: "max(a, b, ...)",
        category: FunctionCategory::Basic,
        summary: "Maximum of arguments or vector",
    },
    FunctionMeta {
        name: "sum",
        signature: "sum(a, b, ...)",
        category: FunctionCategory::Basic,
        summary: "Sum of arguments or vector",
    },
    FunctionMeta {
        name: "prod",
        signature: "prod(a, b, ...)",
        category: FunctionCategory::Basic,
        summary: "Product of arguments or vector",
    },
    FunctionMeta {
        name: "sin",
        signature: "sin(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Sine (respects RAD/DEG)",
    },
    FunctionMeta {
        name: "cos",
        signature: "cos(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Cosine (respects RAD/DEG)",
    },
    FunctionMeta {
        name: "tan",
        signature: "tan(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Tangent (respects RAD/DEG)",
    },
    FunctionMeta {
        name: "asin",
        signature: "asin(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Inverse sine (respects RAD/DEG)",
    },
    FunctionMeta {
        name: "acos",
        signature: "acos(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Inverse cosine (respects RAD/DEG)",
    },
    FunctionMeta {
        name: "atan",
        signature: "atan(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Inverse tangent (respects RAD/DEG)",
    },
    FunctionMeta {
        name: "atan2",
        signature: "atan2(y, x)",
        category: FunctionCategory::Trigonometry,
        summary: "Two-argument inverse tangent",
    },
    FunctionMeta {
        name: "sinh",
        signature: "sinh(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Hyperbolic sine",
    },
    FunctionMeta {
        name: "cosh",
        signature: "cosh(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Hyperbolic cosine",
    },
    FunctionMeta {
        name: "tanh",
        signature: "tanh(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Hyperbolic tangent",
    },
    FunctionMeta {
        name: "asinh",
        signature: "asinh(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Inverse hyperbolic sine",
    },
    FunctionMeta {
        name: "acosh",
        signature: "acosh(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Inverse hyperbolic cosine",
    },
    FunctionMeta {
        name: "atanh",
        signature: "atanh(x)",
        category: FunctionCategory::Trigonometry,
        summary: "Inverse hyperbolic tangent",
    },
    FunctionMeta {
        name: "ln",
        signature: "ln(x)",
        category: FunctionCategory::Exponential,
        summary: "Natural logarithm (base e)",
    },
    FunctionMeta {
        name: "log",
        signature: "log(x [, base])",
        category: FunctionCategory::Exponential,
        summary: "Base-10 log, or log in given base",
    },
    FunctionMeta {
        name: "log10",
        signature: "log10(x)",
        category: FunctionCategory::Exponential,
        summary: "Base-10 logarithm",
    },
    FunctionMeta {
        name: "log2",
        signature: "log2(x)",
        category: FunctionCategory::Exponential,
        summary: "Base-2 logarithm",
    },
    FunctionMeta {
        name: "exp",
        signature: "exp(x)",
        category: FunctionCategory::Exponential,
        summary: "Natural exponential e^x",
    },
    FunctionMeta {
        name: "exp2",
        signature: "exp2(x)",
        category: FunctionCategory::Exponential,
        summary: "Base-2 exponential 2^x",
    },
    FunctionMeta {
        name: "pow",
        signature: "pow(a, b)",
        category: FunctionCategory::Exponential,
        summary: "Raise a to power b",
    },
    FunctionMeta {
        name: "fact",
        signature: "fact(n)",
        category: FunctionCategory::Discrete,
        summary: "Factorial n! (also postfix n!)",
    },
    FunctionMeta {
        name: "gcd",
        signature: "gcd(a, b)",
        category: FunctionCategory::Discrete,
        summary: "Greatest common divisor",
    },
    FunctionMeta {
        name: "lcm",
        signature: "lcm(a, b)",
        category: FunctionCategory::Discrete,
        summary: "Least common multiple",
    },
    FunctionMeta {
        name: "nPr",
        signature: "nPr(n, r)",
        category: FunctionCategory::Discrete,
        summary: "Permutations P(n, r)",
    },
    FunctionMeta {
        name: "nCr",
        signature: "nCr(n, r)",
        category: FunctionCategory::Discrete,
        summary: "Combinations C(n, r)",
    },
    FunctionMeta {
        name: "complex",
        signature: "complex(re, im)",
        category: FunctionCategory::Complex,
        summary: "Construct complex number a + bi",
    },
    FunctionMeta {
        name: "re",
        signature: "re(z)",
        category: FunctionCategory::Complex,
        summary: "Real component of z",
    },
    FunctionMeta {
        name: "im",
        signature: "im(z)",
        category: FunctionCategory::Complex,
        summary: "Imaginary component of z",
    },
    FunctionMeta {
        name: "conj",
        signature: "conj(z)",
        category: FunctionCategory::Complex,
        summary: "Complex conjugate",
    },
    FunctionMeta {
        name: "arg",
        signature: "arg(z)",
        category: FunctionCategory::Complex,
        summary: "Phase angle (respects RAD/DEG)",
    },
    FunctionMeta {
        name: "modulus",
        signature: "modulus(z)",
        category: FunctionCategory::Complex,
        summary: "Complex modulus |z|",
    },
    FunctionMeta {
        name: "det",
        signature: "det(A)",
        category: FunctionCategory::MatrixVector,
        summary: "Matrix determinant",
    },
    FunctionMeta {
        name: "inv",
        signature: "inv(A)",
        category: FunctionCategory::MatrixVector,
        summary: "Matrix inverse",
    },
    FunctionMeta {
        name: "transpose",
        signature: "transpose(A)",
        category: FunctionCategory::MatrixVector,
        summary: "Matrix transpose",
    },
    FunctionMeta {
        name: "trace",
        signature: "trace(A)",
        category: FunctionCategory::MatrixVector,
        summary: "Matrix trace",
    },
    FunctionMeta {
        name: "eig",
        signature: "eig(A)",
        category: FunctionCategory::MatrixVector,
        summary: "Real eigenvalues (2x2 or symmetric n x n)",
    },
    FunctionMeta {
        name: "dot",
        signature: "dot(u, v)",
        category: FunctionCategory::MatrixVector,
        summary: "Vector dot product",
    },
    FunctionMeta {
        name: "cross",
        signature: "cross(u, v)",
        category: FunctionCategory::MatrixVector,
        summary: "3D vector cross product",
    },
    FunctionMeta {
        name: "norm",
        signature: "norm(x)",
        category: FunctionCategory::MatrixVector,
        summary: "Vector L2 norm or matrix Frobenius norm",
    },
    FunctionMeta {
        name: "eye",
        signature: "eye(n)",
        category: FunctionCategory::MatrixVector,
        summary: "n x n identity matrix",
    },
    FunctionMeta {
        name: "zeros",
        signature: "zeros(r, c)",
        category: FunctionCategory::MatrixVector,
        summary: "r x c zero matrix",
    },
    FunctionMeta {
        name: "mean",
        signature: "mean(data)",
        category: FunctionCategory::Statistics,
        summary: "Arithmetic mean of vector or variadic args",
    },
    FunctionMeta {
        name: "median",
        signature: "median(data)",
        category: FunctionCategory::Statistics,
        summary: "Median (50th percentile)",
    },
    FunctionMeta {
        name: "mode",
        signature: "mode(data)",
        category: FunctionCategory::Statistics,
        summary: "Most frequent value",
    },
    FunctionMeta {
        name: "variance",
        signature: "variance(data)",
        category: FunctionCategory::Statistics,
        summary: "Sample variance (N - 1)",
    },
    FunctionMeta {
        name: "pvariance",
        signature: "pvariance(data)",
        category: FunctionCategory::Statistics,
        summary: "Population variance (N)",
    },
    FunctionMeta {
        name: "stddev",
        signature: "stddev(data)",
        category: FunctionCategory::Statistics,
        summary: "Sample standard deviation",
    },
    FunctionMeta {
        name: "pstddev",
        signature: "pstddev(data)",
        category: FunctionCategory::Statistics,
        summary: "Population standard deviation",
    },
    FunctionMeta {
        name: "percentile",
        signature: "percentile(vec, p)",
        category: FunctionCategory::Statistics,
        summary: "Linearly interpolated p-th percentile (0..100)",
    },
    FunctionMeta {
        name: "summary",
        signature: "summary(data)",
        category: FunctionCategory::Statistics,
        summary: "Five-number summary [min, Q1, med, Q3, max]",
    },
    FunctionMeta {
        name: "normal_pdf",
        signature: "normal_pdf(x, mu, sigma)",
        category: FunctionCategory::Statistics,
        summary: "Normal distribution PDF",
    },
    FunctionMeta {
        name: "normal_cdf",
        signature: "normal_cdf(x, mu, sigma)",
        category: FunctionCategory::Statistics,
        summary: "Normal distribution CDF",
    },
    FunctionMeta {
        name: "binomial_pmf",
        signature: "binomial_pmf(k, n, p)",
        category: FunctionCategory::Statistics,
        summary: "Binomial distribution PMF",
    },
    FunctionMeta {
        name: "binomial_cdf",
        signature: "binomial_cdf(k, n, p)",
        category: FunctionCategory::Statistics,
        summary: "Binomial distribution CDF",
    },
    FunctionMeta {
        name: "diff",
        signature: "diff(expr, var, x)",
        category: FunctionCategory::Calculus,
        summary: "Numerical derivative df/dx at x",
    },
    FunctionMeta {
        name: "integrate",
        signature: "integrate(expr, var, a, b)",
        category: FunctionCategory::Calculus,
        summary: "Numerical definite integral over [a, b]",
    },
    FunctionMeta {
        name: "bisect",
        signature: "bisect(expr, var, a, b)",
        category: FunctionCategory::Calculus,
        summary: "Bisection root finder on [a, b]",
    },
    FunctionMeta {
        name: "newton",
        signature: "newton(expr, var, x0)",
        category: FunctionCategory::Calculus,
        summary: "Newton-Raphson root finder from x0",
    },
    FunctionMeta {
        name: "solve",
        signature: "solve(expr, var, x0 [, b])",
        category: FunctionCategory::Calculus,
        summary: "Numerical equation solver f(var) = 0",
    },
    FunctionMeta {
        name: "limit",
        signature: "limit(expr, var, x0)",
        category: FunctionCategory::Calculus,
        summary: "Two-sided numerical limit as var -> x0",
    },
];

/// Returns `true` if `name` matches any built-in function name or alias.
#[must_use]
pub fn exists(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    FUNCTION_CATALOG
        .iter()
        .any(|f| f.name.eq_ignore_ascii_case(&lower))
        || matches!(
            lower.as_str(),
            "fact"
                | "factorial"
                | "perm"
                | "comb"
                | "real"
                | "imag"
                | "trans"
                | "t"
                | "tr"
                | "identity"
                | "vec"
                | "rows"
                | "cols"
                | "len"
                | "ones"
                | "avg"
                | "var"
                | "pvar"
                | "std"
                | "pstd"
                | "signum"
        )
}

/// Verifies function call arity equals `expected`.
pub fn expect_exact_arity(name: &str, args_len: usize, expected: usize) -> Result<(), EngineError> {
    if args_len != expected {
        return Err(EngineError::InvalidArity {
            name: name.to_string(),
            expected: expected.to_string(),
            actual: args_len,
        });
    }
    Ok(())
}

/// Evaluates a real scalar built-in function using `NumberBackend`.
pub fn eval_scalar_f64(name: &str, args: &[f64], mode: AngleMode) -> Result<f64, EngineError> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "sin" => {
            expect_exact_arity(name, args.len(), 1)?;
            if mode == AngleMode::Deg
                && let Some(exact) = deg_exact_sin(args[0])
            {
                return Ok(exact);
            }
            NumberBackend::checked_sin(mode.to_radians(args[0]))
        }
        "cos" => {
            expect_exact_arity(name, args.len(), 1)?;
            if mode == AngleMode::Deg
                && let Some(exact) = deg_exact_sin(args[0] + 90.0)
            {
                return Ok(exact);
            }
            NumberBackend::checked_cos(mode.to_radians(args[0]))
        }
        "tan" => {
            expect_exact_arity(name, args.len(), 1)?;
            if mode == AngleMode::Deg {
                let norm = args[0].rem_euclid(180.0);
                if (norm - 90.0).abs() == 0.0 {
                    return Err(EngineError::DomainError(
                        "tan is undefined at odd multiples of 90 deg".to_string(),
                    ));
                }
                if norm == 0.0 {
                    return Ok(0.0);
                }
                if norm == 45.0 {
                    return Ok(1.0);
                }
                if norm == 135.0 {
                    return Ok(-1.0);
                }
            }
            NumberBackend::checked_tan(mode.to_radians(args[0]))
        }
        "asin" => {
            expect_exact_arity(name, args.len(), 1)?;
            let rad = NumberBackend::checked_asin(args[0])?;
            if mode == AngleMode::Deg {
                if args[0] == 0.5 {
                    return Ok(30.0);
                }
                if args[0] == -0.5 {
                    return Ok(-30.0);
                }
            }
            Ok(mode.from_radians(rad))
        }
        "acos" => {
            expect_exact_arity(name, args.len(), 1)?;
            let rad = NumberBackend::checked_acos(args[0])?;
            if mode == AngleMode::Deg {
                if args[0] == 0.5 {
                    return Ok(60.0);
                }
                if args[0] == -0.5 {
                    return Ok(120.0);
                }
            }
            Ok(mode.from_radians(rad))
        }
        "atan" => {
            expect_exact_arity(name, args.len(), 1)?;
            if mode == AngleMode::Deg {
                if args[0] == 1.0 {
                    return Ok(45.0);
                }
                if args[0] == -1.0 {
                    return Ok(-45.0);
                }
            }
            Ok(mode.from_radians(NumberBackend::checked_atan(args[0])?))
        }
        "atan2" => {
            expect_exact_arity(name, args.len(), 2)?;
            Ok(mode.from_radians(NumberBackend::checked_atan2(args[0], args[1])?))
        }
        "sinh" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_sinh(args[0])
        }
        "cosh" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_cosh(args[0])
        }
        "tanh" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_tanh(args[0])
        }
        "asinh" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_asinh(args[0])
        }
        "acosh" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_acosh(args[0])
        }
        "atanh" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_atanh(args[0])
        }
        "sqrt" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_sqrt(args[0])
        }
        "cbrt" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_cbrt(args[0])
        }
        "abs" | "modulus" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_abs(args[0])
        }
        "floor" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_floor(args[0])
        }
        "ceil" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_ceil(args[0])
        }
        "round" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_round(args[0])
        }
        "trunc" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_trunc(args[0])
        }
        "sign" | "signum" => {
            expect_exact_arity(name, args.len(), 1)?;
            if args[0] > 0.0 {
                Ok(1.0)
            } else if args[0] < 0.0 {
                Ok(-1.0)
            } else {
                Ok(0.0)
            }
        }
        "hypot" => {
            expect_exact_arity(name, args.len(), 2)?;
            ensure_finite_f64(args[0].hypot(args[1]))
        }
        "deg" => {
            expect_exact_arity(name, args.len(), 1)?;
            ensure_finite_f64(args[0].to_degrees())
        }
        "rad" => {
            expect_exact_arity(name, args.len(), 1)?;
            ensure_finite_f64(args[0].to_radians())
        }
        "min" => {
            expect_exact_arity(name, args.len(), 2)?;
            ensure_finite_f64(args[0].min(args[1]))
        }
        "max" => {
            expect_exact_arity(name, args.len(), 2)?;
            ensure_finite_f64(args[0].max(args[1]))
        }
        "ln" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_ln(args[0])
        }
        "log" => match args.len() {
            1 => NumberBackend::checked_log10(args[0]),
            2 => {
                if args[0] <= 0.0 || args[1] <= 0.0 || (args[1] - 1.0).abs() == 0.0 {
                    return Err(EngineError::DomainError(
                        "log(x, base) requires x > 0, base > 0, base != 1".to_string(),
                    ));
                }
                if (args[1] - 2.0).abs() == 0.0 {
                    return NumberBackend::checked_log2(args[0]);
                }
                if (args[1] - 10.0).abs() == 0.0 {
                    return NumberBackend::checked_log10(args[0]);
                }
                ensure_finite_f64(
                    NumberBackend::checked_ln(args[0])? / NumberBackend::checked_ln(args[1])?,
                )
            }
            n => Err(EngineError::InvalidArity {
                name: name.to_string(),
                expected: "1 or 2".to_string(),
                actual: n,
            }),
        },
        "log10" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_log10(args[0])
        }
        "log2" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_log2(args[0])
        }
        "exp" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_exp(args[0])
        }
        "exp2" => {
            expect_exact_arity(name, args.len(), 1)?;
            NumberBackend::checked_exp2(args[0])
        }
        "pow" => {
            expect_exact_arity(name, args.len(), 2)?;
            NumberBackend::checked_pow(args[0], args[1])
        }
        "fact" | "factorial" => {
            expect_exact_arity(name, args.len(), 1)?;
            factorial_f64(args[0])
        }
        "gcd" => {
            expect_exact_arity(name, args.len(), 2)?;
            let a = to_i64_exact(args[0], "gcd")?;
            let b = to_i64_exact(args[1], "gcd")?;
            Ok(gcd_u64(a.unsigned_abs(), b.unsigned_abs()) as f64)
        }
        "lcm" => {
            expect_exact_arity(name, args.len(), 2)?;
            let a = to_i64_exact(args[0], "lcm")?;
            let b = to_i64_exact(args[1], "lcm")?;
            if a == 0 || b == 0 {
                return Ok(0.0);
            }
            let ua = a.unsigned_abs();
            let ub = b.unsigned_abs();
            let g = gcd_u64(ua, ub);
            ensure_finite_f64(((ua / g) as f64) * (ub as f64))
        }
        "npr" | "perm" => {
            expect_exact_arity(name, args.len(), 2)?;
            let n = to_u64_exact(args[0], "nPr")?;
            let r = to_u64_exact(args[1], "nPr")?;
            if r > n {
                return Err(EngineError::DomainError(
                    "nPr requires 0 <= r <= n".to_string(),
                ));
            }
            let mut acc = 1.0_f64;
            for k in 0..r {
                acc *= (n - k) as f64;
                ensure_finite_f64(acc)?;
            }
            Ok(acc)
        }
        "ncr" | "comb" => {
            expect_exact_arity(name, args.len(), 2)?;
            let n = to_u64_exact(args[0], "nCr")?;
            let r = to_u64_exact(args[1], "nCr")?;
            if r > n {
                return Err(EngineError::DomainError(
                    "nCr requires 0 <= r <= n".to_string(),
                ));
            }
            let k_max = r.min(n - r);
            let mut acc = 1.0_f64;
            for k in 1..=k_max {
                acc = acc * ((n - k_max + k) as f64) / (k as f64);
                ensure_finite_f64(acc)?;
            }
            Ok(acc.round())
        }
        _ => Err(EngineError::UnknownFunction(name.to_string())),
    }
}

/// Computes $n!$ in IEEE 754 `f64` for $0 \le n \le 170$.
pub fn factorial_f64(value: f64) -> Result<f64, EngineError> {
    let n = to_u64_exact(value, "factorial")?;
    if n > MAX_FACTORIAL_F64 {
        return Err(EngineError::Overflow(format!(
            "factorial {n}! exceeds f64 range (max {MAX_FACTORIAL_F64}!)"
        )));
    }
    let mut acc = 1.0_f64;
    for k in 2..=n {
        acc *= k as f64;
    }
    ensure_finite_f64(acc)
}

fn deg_exact_sin(deg: f64) -> Option<f64> {
    let norm = deg.rem_euclid(360.0);
    if norm == 0.0 || norm == 180.0 {
        Some(0.0)
    } else if norm == 30.0 || norm == 150.0 {
        Some(0.5)
    } else if norm == 90.0 {
        Some(1.0)
    } else if norm == 210.0 || norm == 330.0 {
        Some(-0.5)
    } else if norm == 270.0 {
        Some(-1.0)
    } else {
        None
    }
}

fn to_u64_exact(v: f64, label: &str) -> Result<u64, EngineError> {
    if !v.is_finite() || v < 0.0 || v.fract() != 0.0 {
        return Err(EngineError::DomainError(format!(
            "{label} requires a non-negative integer"
        )));
    }
    if v > 1e15 {
        return Err(EngineError::Overflow(format!("{label} argument overflow")));
    }
    Ok(v as u64)
}

fn to_i64_exact(v: f64, label: &str) -> Result<i64, EngineError> {
    if !v.is_finite() || v.fract() != 0.0 {
        return Err(EngineError::DomainError(format!(
            "{label} requires integer arguments"
        )));
    }
    if v.abs() > 1e15 {
        return Err(EngineError::Overflow(format!("{label} argument overflow")));
    }
    Ok(v as i64)
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}
