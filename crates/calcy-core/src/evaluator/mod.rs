//! Mode-aware AST evaluator, variable environment, and recursion/step guards.

use crate::ast::{BinaryOp, Expr, PostfixOp, UnaryOp};
use crate::calculus;
use crate::complex;
use crate::constants::{Constant, is_reserved_name};
use crate::errors::EngineError;
use crate::functions::{eval_scalar_f64, expect_exact_arity, factorial_f64};
use crate::matrix::{
    MatrixData, mat_add, mat_det, mat_eigenvalues, mat_inv, mat_mul, mat_norm, mat_pow, mat_scale,
    mat_sub, mat_trace, mat_transpose, mat_vec_mul, validate_vector, vec_add, vec_cross, vec_dot,
    vec_norm, vec_scale, vec_sub,
};
use crate::numeric::bigfloat::BigFloatContext;
use crate::numeric::rational;
use crate::numeric::{
    AngleMode, DEFAULT_PRECISION, EvalResult, NumberBackend, NumericMode, Value, ensure_finite_f64,
};
use crate::parse;
use crate::stats;
use num_complex::Complex64;
use std::collections::BTreeMap;
use std::f64::consts::{E, PI, TAU};

const MAX_EVAL_DEPTH: usize = 128;
const MAX_EVAL_STEPS: usize = 1_000_000;
const PHI: f64 = 1.618_033_988_749_895;

/// Runtime configuration passed into evaluation entry points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvalConfig {
    pub angle_mode: AngleMode,
    pub numeric_mode: NumericMode,
    pub precision: usize,
}

impl Default for EvalConfig {
    fn default() -> Self {
        Self {
            angle_mode: AngleMode::Rad,
            numeric_mode: NumericMode::Standard,
            precision: DEFAULT_PRECISION,
        }
    }
}

/// Persistent session variable environment shared across CLI, Desktop, and Android.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    variables: BTreeMap<String, Value>,
    last_ans: Option<Value>,
}

impl Environment {
    /// Creates an empty variable environment.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks up a variable by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.variables.get(name)
    }

    /// Assigns a user variable, rejecting reserved built-in constant names.
    pub fn set(&mut self, name: impl Into<String>, value: Value) -> Result<(), EngineError> {
        let name = name.into();
        if is_reserved_name(&name) {
            return Err(EngineError::DomainError(format!(
                "cannot reassign reserved constant or keyword '{name}'"
            )));
        }
        self.variables.insert(name, value);
        Ok(())
    }

    /// Removes a user variable, returning `true` if it existed.
    pub fn remove(&mut self, name: &str) -> bool {
        self.variables.remove(name).is_some()
    }

    /// Clears all user variables and `ans`.
    pub fn clear(&mut self) {
        self.variables.clear();
        self.last_ans = None;
    }

    /// Iterates over defined user variables in deterministic alphabetical order.
    pub fn variables(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.variables.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Returns the most recent evaluated value (`ans`).
    #[must_use]
    pub const fn ans(&self) -> Option<&Value> {
        self.last_ans.as_ref()
    }

    /// Records the most recent evaluated value (`ans`).
    pub fn set_ans(&mut self, value: Value) {
        self.last_ans = Some(value);
    }
}

/// Evaluates an expression string using the full configuration and updates `env.ans()`.
pub fn evaluate(
    input: &str,
    env: &mut Environment,
    config: EvalConfig,
) -> Result<EvalResult, EngineError> {
    let ast = parse(input)?;
    let mut state = EvalState::new(env, config);
    let value = state.eval(&ast, 0)?;
    let is_exact = matches!(value, Value::Rational(_)) && !state.used_approx;
    env.set_ans(value.clone());
    Ok(EvalResult::new(value, config.numeric_mode, is_exact))
}

/// Convenience entry point for scalar real `f64` evaluation.
pub fn evaluate_f64(
    input: &str,
    env: &mut Environment,
    angle_mode: AngleMode,
) -> Result<f64, EngineError> {
    let res = evaluate(
        input,
        env,
        EvalConfig {
            angle_mode,
            numeric_mode: NumericMode::Standard,
            precision: DEFAULT_PRECISION,
        },
    )?;
    res.value.as_f64()
}

struct EvalState<'a> {
    env: &'a mut Environment,
    config: EvalConfig,
    bf_ctx: Option<BigFloatContext>,
    steps: usize,
    used_approx: bool,
}

impl<'a> EvalState<'a> {
    fn new(env: &'a mut Environment, config: EvalConfig) -> Self {
        let bf_ctx = if config.numeric_mode == NumericMode::BigFloat {
            Some(BigFloatContext::new(config.precision))
        } else {
            None
        };
        Self {
            env,
            config,
            bf_ctx,
            steps: 0,
            used_approx: config.numeric_mode != NumericMode::Rational,
        }
    }

    fn bf_ctx_mut(&mut self) -> &mut BigFloatContext {
        self.bf_ctx
            .get_or_insert_with(|| BigFloatContext::new(self.config.precision))
    }

    fn tick(&mut self, depth: usize) -> Result<(), EngineError> {
        if depth > MAX_EVAL_DEPTH {
            return Err(EngineError::LimitExceeded(format!(
                "expression evaluation depth exceeds limit ({MAX_EVAL_DEPTH})"
            )));
        }
        self.steps += 1;
        if self.steps > MAX_EVAL_STEPS {
            return Err(EngineError::LimitExceeded(
                "expression evaluation step budget exceeded".to_string(),
            ));
        }
        Ok(())
    }

    fn eval(&mut self, expr: &Expr, depth: usize) -> Result<Value, EngineError> {
        self.tick(depth)?;
        match expr {
            Expr::Number(raw) => self.eval_number(raw),
            Expr::Constant(c) => self.eval_constant(*c),
            Expr::Variable(name) => self.eval_variable(name),
            Expr::Unary { op, expr } => {
                let inner = self.eval(expr, depth + 1)?;
                match op {
                    UnaryOp::Plus => Ok(inner),
                    UnaryOp::Minus => self.eval_neg(inner),
                }
            }
            Expr::Binary { left, op, right } => {
                let l = self.eval(left, depth + 1)?;
                let r = self.eval(right, depth + 1)?;
                self.eval_binary(l, *op, r)
            }
            Expr::Postfix { expr, op } => {
                let inner = self.eval(expr, depth + 1)?;
                match op {
                    PostfixOp::Factorial => self.eval_factorial(inner),
                }
            }
            Expr::Call { name, args } => self.eval_call(name, args, depth + 1),
            Expr::Assign { name, value } => {
                let v = self.eval(value, depth + 1)?;
                self.env.set(name.clone(), v.clone())?;
                Ok(v)
            }
            Expr::Vector(items) => {
                let mut vec = Vec::with_capacity(items.len());
                for item in items {
                    let val = self.eval(item, depth + 1)?;
                    vec.push(val.as_f64()?);
                }
                Ok(Value::Vector(validate_vector(vec)?))
            }
            Expr::Matrix(rows) => {
                if rows.is_empty() {
                    return Err(EngineError::MatrixError(
                        "matrix cannot be empty".to_string(),
                    ));
                }
                let expected_cols = rows[0].len();
                if expected_cols == 0 {
                    return Err(EngineError::MatrixError(
                        "matrix rows cannot be empty".to_string(),
                    ));
                }
                let mut flat = Vec::with_capacity(rows.len() * expected_cols);
                for row in rows {
                    if row.len() != expected_cols {
                        return Err(EngineError::DimensionMismatch(format!(
                            "inconsistent matrix row length: expected {expected_cols}, got {}",
                            row.len()
                        )));
                    }
                    for item in row {
                        let val = self.eval(item, depth + 1)?;
                        flat.push(val.as_f64()?);
                    }
                }
                Ok(Value::Matrix(MatrixData::new(
                    rows.len(),
                    expected_cols,
                    flat,
                )?))
            }
            Expr::Complex { real, imag } => {
                let re = self.eval(real, depth + 1)?.as_f64()?;
                let im = self.eval(imag, depth + 1)?.as_f64()?;
                Ok(Value::Complex(complex::check_complex(Complex64::new(
                    re, im,
                ))?))
            }
        }
    }

    fn eval_number(&mut self, raw: &str) -> Result<Value, EngineError> {
        match self.config.numeric_mode {
            NumericMode::Standard => Ok(Value::Real(f64::from_literal(raw)?)),
            NumericMode::BigFloat => Ok(Value::BigFloat(self.bf_ctx_mut().parse(raw)?)),
            NumericMode::Rational => Ok(Value::Rational(rational::parse_decimal(raw)?)),
            NumericMode::Complex => {
                Ok(Value::Complex(Complex64::new(f64::from_literal(raw)?, 0.0)))
            }
        }
    }

    fn eval_constant(&mut self, c: Constant) -> Result<Value, EngineError> {
        if c == Constant::I {
            if self.config.numeric_mode == NumericMode::Rational {
                return Err(EngineError::NonExactRational(
                    "imaginary unit i is not supported in rational mode".to_string(),
                ));
            }
            return Ok(Value::Complex(Complex64::new(0.0, 1.0)));
        }

        match self.config.numeric_mode {
            NumericMode::Rational => Err(EngineError::NonExactRational(format!(
                "constant '{}' is not an exact rational",
                c.name()
            ))),
            NumericMode::BigFloat => match c {
                Constant::Pi => Ok(Value::BigFloat(self.bf_ctx_mut().pi())),
                Constant::E => Ok(Value::BigFloat(self.bf_ctx_mut().e())),
                Constant::Tau => Ok(Value::BigFloat(self.bf_ctx_mut().tau())),
                Constant::Phi => Ok(Value::BigFloat(self.bf_ctx_mut().phi())),
                Constant::Inf => Err(EngineError::Overflow(
                    "constant inf is non-finite".to_string(),
                )),
                Constant::Nan => Err(EngineError::DomainError(
                    "constant nan is non-finite".to_string(),
                )),
                Constant::I => unreachable!(),
            },
            NumericMode::Standard | NumericMode::Complex => {
                let real = match c {
                    Constant::Pi => PI,
                    Constant::E => E,
                    Constant::Tau => TAU,
                    Constant::Phi => PHI,
                    Constant::Inf => {
                        return Err(EngineError::Overflow(
                            "constant inf is non-finite".to_string(),
                        ));
                    }
                    Constant::Nan => {
                        return Err(EngineError::DomainError(
                            "constant nan is non-finite".to_string(),
                        ));
                    }
                    Constant::I => unreachable!(),
                };
                if self.config.numeric_mode == NumericMode::Complex {
                    Ok(Value::Complex(Complex64::new(real, 0.0)))
                } else {
                    Ok(Value::Real(real))
                }
            }
        }
    }

    fn eval_variable(&self, name: &str) -> Result<Value, EngineError> {
        if name.eq_ignore_ascii_case("ans") {
            return self
                .env
                .ans()
                .cloned()
                .ok_or_else(|| EngineError::UndefinedVariable("ans".to_string()));
        }
        self.env
            .get(name)
            .cloned()
            .ok_or_else(|| EngineError::UndefinedVariable(name.to_string()))
    }

    fn eval_neg(&mut self, value: Value) -> Result<Value, EngineError> {
        match value {
            Value::Real(v) => Ok(Value::Real(v.checked_neg()?)),
            Value::BigFloat(bf) => Ok(Value::BigFloat(self.bf_ctx_mut().neg(&bf)?)),
            Value::Rational(r) => Ok(Value::Rational(rational::neg(&r))),
            Value::Complex(z) => Ok(Value::Complex(complex::neg(z)?)),
            Value::Vector(v) => Ok(Value::Vector(vec_scale(&v, -1.0)?)),
            Value::Matrix(m) => Ok(Value::Matrix(mat_scale(&m, -1.0)?)),
        }
    }

    fn eval_binary(&mut self, l: Value, op: BinaryOp, r: Value) -> Result<Value, EngineError> {
        match (&l, &r) {
            (Value::Matrix(lm), Value::Matrix(rm)) => match op {
                BinaryOp::Add => Ok(Value::Matrix(mat_add(lm, rm)?)),
                BinaryOp::Sub => Ok(Value::Matrix(mat_sub(lm, rm)?)),
                BinaryOp::Mul => Ok(Value::Matrix(mat_mul(lm, rm)?)),
                _ => Err(EngineError::DomainError(format!(
                    "operator '{op:?}' is not supported between two matrices"
                ))),
            },
            (Value::Matrix(m), _) if !matches!(r, Value::Vector(_)) => {
                let scalar = r.as_f64()?;
                match op {
                    BinaryOp::Mul => Ok(Value::Matrix(mat_scale(m, scalar)?)),
                    BinaryOp::Div => {
                        if scalar == 0.0 {
                            return Err(EngineError::DivisionByZero);
                        }
                        Ok(Value::Matrix(mat_scale(m, 1.0 / scalar)?))
                    }
                    BinaryOp::Pow => {
                        if scalar.fract() != 0.0 || scalar.abs() > 1e9 {
                            return Err(EngineError::DomainError(
                                "matrix exponent must be an integer".to_string(),
                            ));
                        }
                        Ok(Value::Matrix(mat_pow(m, scalar as i64)?))
                    }
                    _ => Err(EngineError::DomainError(
                        "unsupported matrix-scalar operator".to_string(),
                    )),
                }
            }
            (_, Value::Matrix(m)) if !matches!(l, Value::Vector(_)) => {
                let scalar = l.as_f64()?;
                match op {
                    BinaryOp::Mul => Ok(Value::Matrix(mat_scale(m, scalar)?)),
                    _ => Err(EngineError::DomainError(
                        "unsupported scalar-matrix operator".to_string(),
                    )),
                }
            }
            (Value::Matrix(m), Value::Vector(v)) => match op {
                BinaryOp::Mul => Ok(Value::Vector(mat_vec_mul(m, v)?)),
                _ => Err(EngineError::DomainError(
                    "only matrix * vector multiplication is supported".to_string(),
                )),
            },
            (Value::Vector(lv), Value::Vector(rv)) => match op {
                BinaryOp::Add => Ok(Value::Vector(vec_add(lv, rv)?)),
                BinaryOp::Sub => Ok(Value::Vector(vec_sub(lv, rv)?)),
                BinaryOp::Mul => Err(EngineError::DomainError(
                    "use dot(u, v) or cross(u, v) to multiply vectors".to_string(),
                )),
                _ => Err(EngineError::DomainError(
                    "unsupported vector-vector operator".to_string(),
                )),
            },
            (Value::Vector(v), _) => {
                let scalar = r.as_f64()?;
                match op {
                    BinaryOp::Mul => Ok(Value::Vector(vec_scale(v, scalar)?)),
                    BinaryOp::Div => {
                        if scalar == 0.0 {
                            return Err(EngineError::DivisionByZero);
                        }
                        Ok(Value::Vector(vec_scale(v, 1.0 / scalar)?))
                    }
                    _ => Err(EngineError::DomainError(
                        "unsupported vector-scalar operator".to_string(),
                    )),
                }
            }
            (_, Value::Vector(v)) => {
                let scalar = l.as_f64()?;
                match op {
                    BinaryOp::Mul => Ok(Value::Vector(vec_scale(v, scalar)?)),
                    _ => Err(EngineError::DomainError(
                        "unsupported scalar-vector operator".to_string(),
                    )),
                }
            }
            (Value::Complex(_), _) | (_, Value::Complex(_)) => {
                let lc = l.as_complex()?;
                let rc = r.as_complex()?;
                let out = match op {
                    BinaryOp::Add => complex::add(lc, rc)?,
                    BinaryOp::Sub => complex::sub(lc, rc)?,
                    BinaryOp::Mul => complex::mul(lc, rc)?,
                    BinaryOp::Div => complex::div(lc, rc)?,
                    BinaryOp::Pow => complex::pow(lc, rc)?,
                    BinaryOp::Mod => {
                        return Err(EngineError::DomainError(
                            "modulo operator % is not defined for complex numbers".to_string(),
                        ));
                    }
                };
                Ok(Value::Complex(out))
            }
            (Value::BigFloat(la), Value::BigFloat(rb)) => {
                let ctx = self.bf_ctx_mut();
                let out = match op {
                    BinaryOp::Add => ctx.add(la, rb)?,
                    BinaryOp::Sub => ctx.sub(la, rb)?,
                    BinaryOp::Mul => ctx.mul(la, rb)?,
                    BinaryOp::Div => ctx.div(la, rb)?,
                    BinaryOp::Mod => ctx.rem(la, rb)?,
                    BinaryOp::Pow => ctx.pow(la, rb)?,
                };
                Ok(Value::BigFloat(out))
            }
            (Value::BigFloat(la), _) => {
                let rb = self.bf_ctx_mut().from_f64(r.as_f64()?)?;
                self.eval_binary(Value::BigFloat(la.clone()), op, Value::BigFloat(rb))
            }
            (_, Value::BigFloat(rb)) => {
                let la = self.bf_ctx_mut().from_f64(l.as_f64()?)?;
                self.eval_binary(Value::BigFloat(la), op, Value::BigFloat(rb.clone()))
            }
            (Value::Rational(la), Value::Rational(rb))
                if self.config.numeric_mode == NumericMode::Rational =>
            {
                let out = match op {
                    BinaryOp::Add => rational::add(la, rb)?,
                    BinaryOp::Sub => rational::sub(la, rb)?,
                    BinaryOp::Mul => rational::mul(la, rb)?,
                    BinaryOp::Div => rational::div(la, rb)?,
                    BinaryOp::Mod => rational::rem(la, rb)?,
                    BinaryOp::Pow => rational::pow(la, rb)?,
                };
                Ok(Value::Rational(out))
            }
            (Value::Rational(_), _) | (_, Value::Rational(_))
                if self.config.numeric_mode == NumericMode::Rational =>
            {
                let la = l.as_rational()?;
                let rb = r.as_rational()?;
                self.eval_binary(Value::Rational(la), op, Value::Rational(rb))
            }
            _ => {
                let a = l.as_f64()?;
                let b = r.as_f64()?;
                let out = match op {
                    BinaryOp::Add => a.checked_add(b)?,
                    BinaryOp::Sub => a.checked_sub(b)?,
                    BinaryOp::Mul => a.checked_mul(b)?,
                    BinaryOp::Div => a.checked_div(b)?,
                    BinaryOp::Mod => a.checked_rem(b)?,
                    BinaryOp::Pow => a.checked_pow(b)?,
                };
                Ok(Value::Real(out))
            }
        }
    }

    fn eval_factorial(&mut self, value: Value) -> Result<Value, EngineError> {
        match value {
            Value::Real(v) => Ok(Value::Real(factorial_f64(v)?)),
            Value::BigFloat(bf) => Ok(Value::BigFloat(self.bf_ctx_mut().factorial(&bf)?)),
            Value::Rational(r) => Ok(Value::Rational(rational::factorial(&r)?)),
            _ => Err(EngineError::DomainError(
                "factorial requires a non-negative integer scalar".to_string(),
            )),
        }
    }

    fn eval_call(
        &mut self,
        name: &str,
        arg_exprs: &[Expr],
        depth: usize,
    ) -> Result<Value, EngineError> {
        let lower = name.to_ascii_lowercase();

        if matches!(
            lower.as_str(),
            "diff" | "integrate" | "bisect" | "newton" | "solve" | "limit"
        ) {
            return self.eval_calculus_call(name, &lower, arg_exprs, depth);
        }

        let mut args = Vec::with_capacity(arg_exprs.len());
        for expr in arg_exprs {
            args.push(self.eval(expr, depth + 1)?);
        }

        match lower.as_str() {
            "complex" => {
                expect_exact_arity(name, args.len(), 2)?;
                let re = args[0].as_f64()?;
                let im = args[1].as_f64()?;
                return Ok(Value::Complex(complex::check_complex(Complex64::new(
                    re, im,
                ))?));
            }
            "re" | "real" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Real(complex::real(args[0].as_complex()?)));
            }
            "im" | "imag" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Real(complex::imag(args[0].as_complex()?)));
            }
            "conj" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Complex(complex::conj(args[0].as_complex()?)));
            }
            "arg" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Real(complex::arg(
                    args[0].as_complex()?,
                    self.config.angle_mode,
                )?));
            }
            "modulus" => {
                expect_exact_arity(name, args.len(), 1)?;
                if let Value::Complex(z) = &args[0] {
                    return Ok(Value::Real(complex::modulus(*z)?));
                }
            }
            _ => {}
        }

        match lower.as_str() {
            "det" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Real(mat_det(args[0].as_matrix()?)?));
            }
            "inv" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Matrix(mat_inv(args[0].as_matrix()?)?));
            }
            "transpose" | "trans" | "t" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Matrix(mat_transpose(args[0].as_matrix()?)));
            }
            "trace" | "tr" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Real(mat_trace(args[0].as_matrix()?)?));
            }
            "eig" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Vector(mat_eigenvalues(args[0].as_matrix()?)?));
            }
            "dot" => {
                expect_exact_arity(name, args.len(), 2)?;
                return Ok(Value::Real(vec_dot(
                    args[0].as_vector()?,
                    args[1].as_vector()?,
                )?));
            }
            "cross" => {
                expect_exact_arity(name, args.len(), 2)?;
                return Ok(Value::Vector(vec_cross(
                    args[0].as_vector()?,
                    args[1].as_vector()?,
                )?));
            }
            "norm" => {
                expect_exact_arity(name, args.len(), 1)?;
                return match &args[0] {
                    Value::Vector(v) => Ok(Value::Real(vec_norm(v)?)),
                    Value::Matrix(m) => Ok(Value::Real(mat_norm(m)?)),
                    Value::Complex(z) => Ok(Value::Real(complex::modulus(*z)?)),
                    other => Ok(Value::Real(other.as_f64()?.abs())),
                };
            }
            "eye" | "identity" => {
                expect_exact_arity(name, args.len(), 1)?;
                let n = extract_positive_dim(args[0].as_f64()?, name)?;
                return Ok(Value::Matrix(MatrixData::identity(n)?));
            }
            "zeros" => {
                expect_exact_arity(name, args.len(), 2)?;
                let r = extract_positive_dim(args[0].as_f64()?, name)?;
                let c = extract_positive_dim(args[1].as_f64()?, name)?;
                return Ok(Value::Matrix(MatrixData::new(r, c, vec![0.0; r * c])?));
            }
            "ones" => {
                expect_exact_arity(name, args.len(), 2)?;
                let r = extract_positive_dim(args[0].as_f64()?, name)?;
                let c = extract_positive_dim(args[1].as_f64()?, name)?;
                return Ok(Value::Matrix(MatrixData::new(r, c, vec![1.0; r * c])?));
            }
            "rows" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Real(args[0].as_matrix()?.rows as f64));
            }
            "cols" => {
                expect_exact_arity(name, args.len(), 1)?;
                return Ok(Value::Real(args[0].as_matrix()?.cols as f64));
            }
            "len" => {
                expect_exact_arity(name, args.len(), 1)?;
                return match &args[0] {
                    Value::Vector(v) => Ok(Value::Real(v.len() as f64)),
                    Value::Matrix(m) => Ok(Value::Real(m.data.len() as f64)),
                    _ => Err(EngineError::DomainError(
                        "len() expects a vector or matrix".to_string(),
                    )),
                };
            }
            "vec" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Vector(validate_vector(data)?));
            }
            _ => {}
        }

        match lower.as_str() {
            "mean" | "avg" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Real(stats::mean(&data)?));
            }
            "median" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Real(stats::median(&data)?));
            }
            "mode" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Real(stats::mode(&data)?));
            }
            "variance" | "var" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Real(stats::sample_variance(&data)?));
            }
            "pvariance" | "pvar" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Real(stats::population_variance(&data)?));
            }
            "stddev" | "std" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Real(stats::sample_stddev(&data)?));
            }
            "pstddev" | "pstd" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Real(stats::population_stddev(&data)?));
            }
            "percentile" => {
                expect_exact_arity(name, args.len(), 2)?;
                let data = args[0].as_vector()?;
                let p = args[1].as_f64()?;
                return Ok(Value::Real(stats::percentile(data, p)?));
            }
            "summary" => {
                let data = collect_numeric_series(name, &args)?;
                return Ok(Value::Vector(stats::five_number_summary(&data)?));
            }
            "normal_pdf" => {
                expect_exact_arity(name, args.len(), 3)?;
                return Ok(Value::Real(stats::normal_pdf(
                    args[0].as_f64()?,
                    args[1].as_f64()?,
                    args[2].as_f64()?,
                )?));
            }
            "normal_cdf" => {
                expect_exact_arity(name, args.len(), 3)?;
                return Ok(Value::Real(stats::normal_cdf(
                    args[0].as_f64()?,
                    args[1].as_f64()?,
                    args[2].as_f64()?,
                )?));
            }
            "binomial_pmf" => {
                expect_exact_arity(name, args.len(), 3)?;
                return Ok(Value::Real(stats::binomial_pmf(
                    args[0].as_f64()?,
                    args[1].as_f64()?,
                    args[2].as_f64()?,
                )?));
            }
            "binomial_cdf" => {
                expect_exact_arity(name, args.len(), 3)?;
                return Ok(Value::Real(stats::binomial_cdf(
                    args[0].as_f64()?,
                    args[1].as_f64()?,
                    args[2].as_f64()?,
                )?));
            }
            "sum" => {
                let data = collect_numeric_series(name, &args)?;
                let sum: f64 = data.iter().sum();
                return Ok(Value::Real(ensure_finite_f64(sum)?));
            }
            "prod" => {
                let data = collect_numeric_series(name, &args)?;
                let prod: f64 = data.iter().product();
                return Ok(Value::Real(ensure_finite_f64(prod)?));
            }
            _ => {}
        }

        let has_vector = args.iter().any(|v| matches!(v, Value::Vector(_)));
        let preserve_multi_arg_mode = !has_vector
            && (matches!(
                self.config.numeric_mode,
                NumericMode::BigFloat | NumericMode::Rational
            ) || args.iter().any(|v| matches!(v, Value::BigFloat(_))));
        if (lower == "min" || lower == "max")
            && (has_vector || (!preserve_multi_arg_mode && args.len() != 2))
        {
            let data = collect_numeric_series(name, &args)?;
            let best = if lower == "min" {
                data.into_iter().fold(f64::INFINITY, f64::min)
            } else {
                data.into_iter().fold(f64::NEG_INFINITY, f64::max)
            };
            return Ok(Value::Real(ensure_finite_f64(best)?));
        }

        if lower == "abs"
            && args.len() == 1
            && let Value::Vector(v) = &args[0]
        {
            return Ok(Value::Real(vec_norm(v)?));
        }

        if self.config.numeric_mode == NumericMode::Complex
            || args.iter().any(|v| matches!(v, Value::Complex(_)))
        {
            return self.eval_complex_call(name, &lower, &args);
        }

        if self.config.numeric_mode == NumericMode::BigFloat
            || args.iter().any(|v| matches!(v, Value::BigFloat(_)))
        {
            return self.eval_bigfloat_call(name, &lower, &args);
        }

        if self.config.numeric_mode == NumericMode::Rational {
            return self.eval_rational_call(name, &lower, &args);
        }

        let mut scalar_args = Vec::with_capacity(args.len());
        for arg in args {
            scalar_args.push(arg.as_f64()?);
        }
        Ok(Value::Real(eval_scalar_f64(
            name,
            &scalar_args,
            self.config.angle_mode,
        )?))
    }

    fn eval_complex_call(
        &self,
        name: &str,
        lower: &str,
        args: &[Value],
    ) -> Result<Value, EngineError> {
        let mut zs = Vec::with_capacity(args.len());
        for arg in args {
            zs.push(arg.as_complex()?);
        }
        let mode = self.config.angle_mode;
        let out = match lower {
            "abs" | "modulus" => {
                expect_exact_arity(name, zs.len(), 1)?;
                return Ok(Value::Real(complex::modulus(zs[0])?));
            }
            "sqrt" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::sqrt(zs[0])?
            }
            "cbrt" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::cbrt(zs[0])?
            }
            "exp" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::exp(zs[0])?
            }
            "exp2" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::exp2(zs[0])?
            }
            "ln" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::ln(zs[0])?
            }
            "log" => match zs.len() {
                1 => complex::log10(zs[0])?,
                2 => complex::log_base(zs[0], zs[1])?,
                n => {
                    return Err(EngineError::InvalidArity {
                        name: name.to_string(),
                        expected: "1 or 2".to_string(),
                        actual: n,
                    });
                }
            },
            "log10" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::log10(zs[0])?
            }
            "log2" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::log2(zs[0])?
            }
            "pow" => {
                expect_exact_arity(name, zs.len(), 2)?;
                complex::pow(zs[0], zs[1])?
            }
            "sin" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::sin(zs[0], mode)?
            }
            "cos" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::cos(zs[0], mode)?
            }
            "tan" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::tan(zs[0], mode)?
            }
            "asin" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::asin(zs[0], mode)?
            }
            "acos" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::acos(zs[0], mode)?
            }
            "atan" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::atan(zs[0], mode)?
            }
            "sinh" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::sinh(zs[0])?
            }
            "cosh" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::cosh(zs[0])?
            }
            "tanh" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::tanh(zs[0])?
            }
            "asinh" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::asinh(zs[0])?
            }
            "acosh" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::acosh(zs[0])?
            }
            "atanh" => {
                expect_exact_arity(name, zs.len(), 1)?;
                complex::atanh(zs[0])?
            }
            _ => {
                let mut reals = Vec::with_capacity(zs.len());
                for arg in args {
                    reals.push(arg.as_f64()?);
                }
                return Ok(Value::Real(eval_scalar_f64(name, &reals, mode)?));
            }
        };
        Ok(Value::Complex(out))
    }

    fn eval_bigfloat_call(
        &mut self,
        name: &str,
        lower: &str,
        args: &[Value],
    ) -> Result<Value, EngineError> {
        let mut bfs = Vec::with_capacity(args.len());
        for arg in args {
            let val = match arg {
                Value::BigFloat(b) => b.clone(),
                other => self.bf_ctx_mut().from_f64(other.as_f64()?)?,
            };
            bfs.push(val);
        }
        let mode = self.config.angle_mode;
        let ctx = self.bf_ctx_mut();
        let res = match lower {
            "sqrt" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.sqrt(&bfs[0])?
            }
            "cbrt" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.cbrt(&bfs[0])?
            }
            "abs" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.abs(&bfs[0])?
            }
            "floor" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.floor(&bfs[0])?
            }
            "ceil" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.ceil(&bfs[0])?
            }
            "round" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.round(&bfs[0])?
            }
            "trunc" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.trunc(&bfs[0])?
            }
            "ln" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.ln(&bfs[0])?
            }
            "log" => match bfs.len() {
                1 => ctx.log10(&bfs[0])?,
                2 => ctx.log_base(&bfs[0], &bfs[1])?,
                n => {
                    return Err(EngineError::InvalidArity {
                        name: name.to_string(),
                        expected: "1 or 2".to_string(),
                        actual: n,
                    });
                }
            },
            "log10" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.log10(&bfs[0])?
            }
            "log2" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.log2(&bfs[0])?
            }
            "exp" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.exp(&bfs[0])?
            }
            "exp2" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.exp2(&bfs[0])?
            }
            "pow" => {
                expect_exact_arity(name, bfs.len(), 2)?;
                ctx.pow(&bfs[0], &bfs[1])?
            }
            "sin" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.sin(&bfs[0], mode)?
            }
            "cos" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.cos(&bfs[0], mode)?
            }
            "tan" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.tan(&bfs[0], mode)?
            }
            "asin" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.asin(&bfs[0], mode)?
            }
            "acos" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.acos(&bfs[0], mode)?
            }
            "atan" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.atan(&bfs[0], mode)?
            }
            "atan2" => {
                expect_exact_arity(name, bfs.len(), 2)?;
                ctx.atan2(&bfs[0], &bfs[1], mode)?
            }
            "sinh" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.sinh(&bfs[0])?
            }
            "cosh" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.cosh(&bfs[0])?
            }
            "tanh" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.tanh(&bfs[0])?
            }
            "asinh" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.asinh(&bfs[0])?
            }
            "acosh" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.acosh(&bfs[0])?
            }
            "atanh" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.atanh(&bfs[0])?
            }
            "min" => {
                if bfs.is_empty() {
                    return Err(EngineError::InvalidArity {
                        name: name.to_string(),
                        expected: "at least 1".to_string(),
                        actual: 0,
                    });
                }
                let mut acc = bfs[0].clone();
                for item in &bfs[1..] {
                    acc = ctx.min(&acc, item)?;
                }
                acc
            }
            "max" => {
                if bfs.is_empty() {
                    return Err(EngineError::InvalidArity {
                        name: name.to_string(),
                        expected: "at least 1".to_string(),
                        actual: 0,
                    });
                }
                let mut acc = bfs[0].clone();
                for item in &bfs[1..] {
                    acc = ctx.max(&acc, item)?;
                }
                acc
            }
            "fact" | "factorial" => {
                expect_exact_arity(name, bfs.len(), 1)?;
                ctx.factorial(&bfs[0])?
            }
            "gcd" => {
                expect_exact_arity(name, bfs.len(), 2)?;
                ctx.gcd(&bfs[0], &bfs[1])?
            }
            "lcm" => {
                expect_exact_arity(name, bfs.len(), 2)?;
                ctx.lcm(&bfs[0], &bfs[1])?
            }
            "npr" | "perm" => {
                expect_exact_arity(name, bfs.len(), 2)?;
                ctx.npr(&bfs[0], &bfs[1])?
            }
            "ncr" | "comb" => {
                expect_exact_arity(name, bfs.len(), 2)?;
                ctx.ncr(&bfs[0], &bfs[1])?
            }
            _ => return Err(EngineError::UnknownFunction(name.to_string())),
        };
        Ok(Value::BigFloat(res))
    }

    fn eval_rational_call(
        &self,
        name: &str,
        lower: &str,
        args: &[Value],
    ) -> Result<Value, EngineError> {
        let mut rs = Vec::with_capacity(args.len());
        for arg in args {
            rs.push(arg.as_rational()?);
        }
        let out = match lower {
            "abs" => {
                expect_exact_arity(name, rs.len(), 1)?;
                rational::abs(&rs[0])
            }
            "floor" => {
                expect_exact_arity(name, rs.len(), 1)?;
                rational::floor(&rs[0])
            }
            "ceil" => {
                expect_exact_arity(name, rs.len(), 1)?;
                rational::ceil(&rs[0])
            }
            "round" => {
                expect_exact_arity(name, rs.len(), 1)?;
                rational::round(&rs[0])
            }
            "trunc" => {
                expect_exact_arity(name, rs.len(), 1)?;
                rational::trunc(&rs[0])
            }
            "sqrt" => {
                expect_exact_arity(name, rs.len(), 1)?;
                rational::sqrt(&rs[0])?
            }
            "cbrt" => {
                expect_exact_arity(name, rs.len(), 1)?;
                rational::cbrt(&rs[0])?
            }
            "pow" => {
                expect_exact_arity(name, rs.len(), 2)?;
                rational::pow(&rs[0], &rs[1])?
            }
            "min" => {
                if rs.is_empty() {
                    return Err(EngineError::InvalidArity {
                        name: name.to_string(),
                        expected: "at least 1".to_string(),
                        actual: 0,
                    });
                }
                let mut acc = rs[0].clone();
                for item in &rs[1..] {
                    acc = rational::min(&acc, item);
                }
                acc
            }
            "max" => {
                if rs.is_empty() {
                    return Err(EngineError::InvalidArity {
                        name: name.to_string(),
                        expected: "at least 1".to_string(),
                        actual: 0,
                    });
                }
                let mut acc = rs[0].clone();
                for item in &rs[1..] {
                    acc = rational::max(&acc, item);
                }
                acc
            }
            "fact" | "factorial" => {
                expect_exact_arity(name, rs.len(), 1)?;
                rational::factorial(&rs[0])?
            }
            "gcd" => {
                expect_exact_arity(name, rs.len(), 2)?;
                rational::gcd(&rs[0], &rs[1])?
            }
            "lcm" => {
                expect_exact_arity(name, rs.len(), 2)?;
                rational::lcm(&rs[0], &rs[1])?
            }
            "npr" | "perm" => {
                expect_exact_arity(name, rs.len(), 2)?;
                rational::npr(&rs[0], &rs[1])?
            }
            "ncr" | "comb" => {
                expect_exact_arity(name, rs.len(), 2)?;
                rational::ncr(&rs[0], &rs[1])?
            }
            "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "atan2" | "sinh" | "cosh"
            | "tanh" | "asinh" | "acosh" | "atanh" | "ln" | "log" | "log10" | "log2" | "exp"
            | "exp2" => {
                return Err(EngineError::NonExactRational(format!(
                    "{name}() produces irrational values and is unavailable in rational mode; switch to standard or bigfloat mode"
                )));
            }
            _ => return Err(EngineError::UnknownFunction(name.to_string())),
        };
        Ok(Value::Rational(out))
    }

    fn eval_calculus_call(
        &mut self,
        name: &str,
        lower: &str,
        arg_exprs: &[Expr],
        depth: usize,
    ) -> Result<Value, EngineError> {
        self.used_approx = true;
        let expected = match lower {
            "diff" | "newton" | "limit" => 3,
            "integrate" | "bisect" => 4,
            "solve" if arg_exprs.len() == 3 || arg_exprs.len() == 4 => arg_exprs.len(),
            "solve" => {
                return Err(EngineError::InvalidArity {
                    name: name.to_string(),
                    expected: "3 or 4".to_string(),
                    actual: arg_exprs.len(),
                });
            }
            _ => unreachable!(),
        };
        if arg_exprs.len() != expected {
            return Err(EngineError::InvalidArity {
                name: name.to_string(),
                expected: expected.to_string(),
                actual: arg_exprs.len(),
            });
        }

        let var_name = match &arg_exprs[1] {
            Expr::Variable(v) => v.clone(),
            _ => {
                return Err(EngineError::DomainError(format!(
                    "{name}() second argument must be a variable name such as x"
                )));
            }
        };
        if is_reserved_name(&var_name) {
            return Err(EngineError::DomainError(format!(
                "{name}() cannot bind reserved constant '{var_name}'"
            )));
        }

        let target_expr = &arg_exprs[0];
        let arg2 = self.eval(&arg_exprs[2], depth + 1)?.as_f64()?;
        let arg3 = if arg_exprs.len() == 4 {
            Some(self.eval(&arg_exprs[3], depth + 1)?.as_f64()?)
        } else {
            None
        };

        let angle_mode = self.config.angle_mode;
        let mut scoped_env = self.env.clone();

        let mut eval_fn = |x: f64| -> Result<f64, EngineError> {
            scoped_env.set(var_name.clone(), Value::Real(x))?;
            let mut inner = EvalState::new(
                &mut scoped_env,
                EvalConfig {
                    angle_mode,
                    numeric_mode: NumericMode::Standard,
                    precision: DEFAULT_PRECISION,
                },
            );
            inner.eval(target_expr, depth + 1)?.as_f64()
        };

        let out = match lower {
            "diff" => calculus::differentiate(&mut eval_fn, arg2)?,
            "integrate" => {
                calculus::integrate(&mut eval_fn, arg2, arg3.expect("4-arg arity checked"))?
            }
            "bisect" => calculus::bisect(&mut eval_fn, arg2, arg3.expect("4-arg arity checked"))?,
            "newton" => calculus::newton(&mut eval_fn, arg2)?,
            "solve" => match arg3 {
                Some(b) => calculus::bisect(&mut eval_fn, arg2, b)?,
                None => calculus::newton(&mut eval_fn, arg2)?,
            },
            "limit" => calculus::numerical_limit(&mut eval_fn, arg2)?,
            _ => unreachable!(),
        };
        Ok(Value::Real(out))
    }
}

fn collect_numeric_series(name: &str, args: &[Value]) -> Result<Vec<f64>, EngineError> {
    if args.is_empty() {
        return Err(EngineError::InvalidArity {
            name: name.to_string(),
            expected: "at least 1".to_string(),
            actual: 0,
        });
    }
    if args.len() == 1
        && let Value::Vector(v) = &args[0]
    {
        return Ok(v.clone());
    }
    let mut data = Vec::with_capacity(args.len());
    for arg in args {
        match arg {
            Value::Vector(v) => data.extend_from_slice(v),
            other => data.push(other.as_f64()?),
        }
    }
    Ok(data)
}

fn extract_positive_dim(val: f64, name: &str) -> Result<usize, EngineError> {
    if !val.is_finite() || val < 1.0 || val.fract() != 0.0 || val > 256.0 {
        return Err(EngineError::DomainError(format!(
            "{name}() dimension must be an integer in 1..=256"
        )));
    }
    Ok(val as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_negative_exponentiation_and_implicit_mul() {
        let mut env = Environment::new();
        assert_eq!(
            evaluate_f64("-5^2", &mut env, AngleMode::Rad).expect("-5^2"),
            -25.0
        );
        assert_eq!(
            evaluate_f64("2^3^2", &mut env, AngleMode::Rad).expect("2^3^2"),
            512.0
        );
        assert!((evaluate_f64("2pi", &mut env, AngleMode::Rad).expect("2pi") - TAU).abs() < 1e-12);
    }

    #[test]
    fn calculus_scoping_does_not_overwrite_outer_x() {
        let mut env = Environment::new();
        evaluate_f64("x = 42", &mut env, AngleMode::Rad).expect("assign x");
        let area = evaluate_f64("integrate(x^2, x, 0, 3)", &mut env, AngleMode::Rad).expect("int");
        assert!((area - 9.0).abs() < 1e-10);
        assert_eq!(env.get("x").and_then(|v| v.as_f64().ok()), Some(42.0));
    }

    #[test]
    fn rational_bigfloat_complex_and_matrix_modes() {
        let mut env = Environment::new();
        let rat = evaluate(
            "0.1 + 0.2",
            &mut env,
            EvalConfig {
                angle_mode: AngleMode::Rad,
                numeric_mode: NumericMode::Rational,
                precision: 12,
            },
        )
        .expect("rational");
        assert!(rat.is_exact);

        let cmp = evaluate(
            "sqrt(-9) + 4",
            &mut env,
            EvalConfig {
                angle_mode: AngleMode::Rad,
                numeric_mode: NumericMode::Complex,
                precision: 12,
            },
        )
        .expect("complex");
        assert_eq!(cmp.value, Value::Complex(Complex64::new(4.0, 3.0)));

        let det = evaluate_f64("det([1, 2; 3, 4])", &mut env, AngleMode::Rad).expect("det");
        assert!((det + 2.0).abs() < 1e-12);
    }
}
