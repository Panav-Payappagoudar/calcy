use crate::engine::ast::{BinaryOp, Expr, PostfixOp, UnaryOp};
use crate::engine::constants;
use crate::engine::errors::EngineError;
use crate::engine::functions;
use crate::engine::parser::MAX_AST_DEPTH;
use crate::engine::value::{AngleMode, F64Backend, NumericBackend};
use std::collections::BTreeMap;
use std::marker::PhantomData;

/// Mutable evaluation state holding session variables, previous answer (`ans`), and angle mode.
#[derive(Debug, Clone)]
pub struct Environment<V = f64> {
    variables: BTreeMap<String, V>,
    ans: Option<V>,
    pub angle_mode: AngleMode,
}

impl<V> Default for Environment<V> {
    fn default() -> Self {
        Self::new(AngleMode::default())
    }
}

impl<V> Environment<V> {
    /// Creates an empty evaluation environment with the specified angle mode.
    #[must_use]
    pub fn new(angle_mode: AngleMode) -> Self {
        Self {
            variables: BTreeMap::new(),
            ans: None,
            angle_mode,
        }
    }

    /// Returns the previous evaluated result (`ans`), if one exists.
    #[must_use]
    pub const fn ans(&self) -> Option<&V> {
        self.ans.as_ref()
    }

    /// Updates the stored previous result (`ans`).
    pub fn set_ans(&mut self, value: V) {
        self.ans = Some(value);
    }

    /// Returns an iterator over all user-defined session variables in sorted order.
    pub fn variables(&self) -> impl Iterator<Item = (&str, &V)> {
        self.variables.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Retrieves a user-defined variable by name.
    #[must_use]
    pub fn get_variable(&self, name: &str) -> Option<&V> {
        self.variables.get(name)
    }

    /// Inserts or updates a user-defined variable, rejecting reserved names.
    pub fn set_variable(&mut self, name: impl Into<String>, value: V) -> Result<(), EngineError> {
        let name = name.into();
        if constants::is_reserved_name(&name) || functions::exists(&name) {
            return Err(EngineError::ReservedIdentifier(name));
        }
        self.variables.insert(name, value);
        Ok(())
    }

    /// Removes a user-defined variable by name, returning its previous value if present.
    pub fn remove_variable(&mut self, name: &str) -> Option<V> {
        self.variables.remove(name)
    }

    /// Clears all user-defined variables and `ans` while preserving `angle_mode`.
    pub fn reset(&mut self) {
        self.variables.clear();
        self.ans = None;
    }
}

/// AST evaluator parameterized over a [`NumericBackend`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Evaluator<B: NumericBackend = F64Backend> {
    _backend: PhantomData<B>,
}

impl<B: NumericBackend> Evaluator<B> {
    /// Creates a new evaluator instance.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            _backend: PhantomData,
        }
    }

    /// Evaluates an AST node without updating `env.ans`.
    pub fn eval(
        &self,
        expr: &Expr,
        env: &mut Environment<B::Value>,
    ) -> Result<B::Value, EngineError> {
        self.eval_inner(expr, env, 0)
    }

    /// Evaluates an AST node and stores the resulting value in `env.ans`.
    pub fn eval_and_record(
        &self,
        expr: &Expr,
        env: &mut Environment<B::Value>,
    ) -> Result<B::Value, EngineError> {
        let value = self.eval_inner(expr, env, 0)?;
        env.set_ans(value.clone());
        Ok(value)
    }

    fn eval_inner(
        &self,
        expr: &Expr,
        env: &mut Environment<B::Value>,
        depth: usize,
    ) -> Result<B::Value, EngineError> {
        if depth >= MAX_AST_DEPTH {
            return Err(EngineError::MaxDepthExceeded {
                max_depth: MAX_AST_DEPTH,
            });
        }

        match expr {
            Expr::Number(raw) => B::parse_literal(raw),
            Expr::Constant(c) => Ok(B::constant(*c)),
            Expr::Variable(name) => {
                if name.eq_ignore_ascii_case("ans") {
                    return env
                        .ans()
                        .cloned()
                        .ok_or_else(|| EngineError::UndefinedVariable("ans".to_string()));
                }
                env.get_variable(name)
                    .cloned()
                    .ok_or_else(|| EngineError::UndefinedVariable(name.clone()))
            }
            Expr::Unary { op, expr } => {
                let val = self.eval_inner(expr, env, depth + 1)?;
                match op {
                    UnaryOp::Plus => Ok(val),
                    UnaryOp::Minus => B::neg(&val),
                }
            }
            Expr::Binary { left, op, right } => {
                let lhs = self.eval_inner(left, env, depth + 1)?;
                let rhs = self.eval_inner(right, env, depth + 1)?;
                match op {
                    BinaryOp::Add => B::add(&lhs, &rhs),
                    BinaryOp::Sub => B::sub(&lhs, &rhs),
                    BinaryOp::Mul => B::mul(&lhs, &rhs),
                    BinaryOp::Div => B::div(&lhs, &rhs),
                    BinaryOp::Mod => B::rem(&lhs, &rhs),
                    BinaryOp::Pow => B::pow(&lhs, &rhs),
                }
            }
            Expr::Postfix { expr, op } => {
                let val = self.eval_inner(expr, env, depth + 1)?;
                match op {
                    PostfixOp::Factorial => B::factorial(&val),
                }
            }
            Expr::Call { name, args } => {
                let mut evaluated = Vec::with_capacity(args.len());
                for arg in args {
                    evaluated.push(self.eval_inner(arg, env, depth + 1)?);
                }
                B::call_function(name, &evaluated, env.angle_mode)
            }
            Expr::Assign { name, value } => {
                let evaluated = self.eval_inner(value, env, depth + 1)?;
                env.set_variable(name.clone(), evaluated.clone())?;
                Ok(evaluated)
            }
        }
    }
}
