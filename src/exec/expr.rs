//! Predicates and scalar expressions. A predicate is an [`Expr`] that evaluates to a boolean value.

use crate::error::Result;
use crate::tuple::Tuple;
use crate::types::{Schema, Value};

// @stage 09
/// A binary operator in an expression tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    /// Arithmetic `+`.
    Add,
    /// Arithmetic `-`.
    Sub,
    /// Arithmetic `*`.
    Mul,
    /// Arithmetic `/`.
    Div,
    /// `=`.
    Eq,
    /// `<>`.
    NotEq,
    /// `<`.
    Lt,
    /// `<=`.
    LtEq,
    /// `>`.
    Gt,
    /// `>=`.
    GtEq,
    /// `AND`.
    And,
    /// `OR`.
    Or,
}

// @stage 09
/// A scalar expression over one tuple.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// The value at a schema column position.
    Column(usize),
    /// A constant value.
    Literal(Value),
    /// A binary operation over two expressions.
    Binary {
        /// The left operand.
        left: Box<Expr>,
        /// The operator.
        op: BinaryOp,
        /// The right operand.
        right: Box<Expr>,
    },
    /// `expr IS NULL`.
    IsNull(Box<Expr>),
    /// Boolean negation.
    Not(Box<Expr>),
}

// @stage 09
impl Expr {
    /// Evaluate the expression against one tuple.
    pub fn eval(&self, tuple: &Tuple, schema: &Schema) -> Result<Value> {
        // @stage 09 solution begin
        match self {
            Expr::Column(index) => {
                if *index >= tuple.values.len() {
                    return Err(crate::error::Error::Invalid(format!(
                        "column {index} is outside a tuple of {} values",
                        tuple.values.len()
                    )));
                }
                let _ = schema;
                Ok(tuple.values[*index].clone())
            }
            Expr::Literal(value) => Ok(value.clone()),
            Expr::IsNull(inner) => Ok(Value::Boolean(inner.eval(tuple, schema)?.is_null())),
            Expr::Not(inner) => match inner.eval(tuple, schema)? {
                Value::Null => Ok(Value::Null),
                Value::Boolean(value) => Ok(Value::Boolean(!value)),
                other => Err(crate::error::Error::TypeMismatch {
                    expected: "Boolean".to_string(),
                    found: format!("{other:?}"),
                }),
            },
            Expr::Binary { left, op, right } => {
                let left = left.eval(tuple, schema)?;
                let right = right.eval(tuple, schema)?;
                eval_binary(&left, *op, &right)
            }
        }
        // @stage 09 solution end
    }
}

fn eval_binary(left: &Value, op: BinaryOp, right: &Value) -> Result<Value> {
    use crate::error::Error;
    use std::cmp::Ordering;

    // Three-valued logic: a comparison with NULL is NULL, except that AND and
    // OR can still settle from the other side.
    match op {
        BinaryOp::And => {
            return match (left, right) {
                (Value::Boolean(false), _) | (_, Value::Boolean(false)) => {
                    Ok(Value::Boolean(false))
                }
                (Value::Boolean(true), Value::Boolean(true)) => Ok(Value::Boolean(true)),
                (Value::Null, _) | (_, Value::Null) => Ok(Value::Null),
                _ => Err(Error::TypeMismatch {
                    expected: "Boolean".to_string(),
                    found: format!("{left:?} and {right:?}"),
                }),
            };
        }
        BinaryOp::Or => {
            return match (left, right) {
                (Value::Boolean(true), _) | (_, Value::Boolean(true)) => Ok(Value::Boolean(true)),
                (Value::Boolean(false), Value::Boolean(false)) => Ok(Value::Boolean(false)),
                (Value::Null, _) | (_, Value::Null) => Ok(Value::Null),
                _ => Err(Error::TypeMismatch {
                    expected: "Boolean".to_string(),
                    found: format!("{left:?} and {right:?}"),
                }),
            };
        }
        _ => {}
    }

    if left.is_null() || right.is_null() {
        return Ok(Value::Null);
    }

    let order = crate::exec::compare_values(left, right);
    match op {
        BinaryOp::Eq => Ok(Value::Boolean(order == Ordering::Equal)),
        BinaryOp::NotEq => Ok(Value::Boolean(order != Ordering::Equal)),
        BinaryOp::Lt => Ok(Value::Boolean(order == Ordering::Less)),
        BinaryOp::LtEq => Ok(Value::Boolean(order != Ordering::Greater)),
        BinaryOp::Gt => Ok(Value::Boolean(order == Ordering::Greater)),
        BinaryOp::GtEq => Ok(Value::Boolean(order != Ordering::Less)),
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
            arithmetic(left, op, right)
        }
        BinaryOp::And | BinaryOp::Or => unreachable!("handled above"),
    }
}

fn arithmetic(left: &Value, op: BinaryOp, right: &Value) -> Result<Value> {
    use crate::error::Error;
    match (left, right) {
        (Value::Integer(a), Value::Integer(b)) => {
            let value = match op {
                BinaryOp::Add => a.checked_add(*b),
                BinaryOp::Sub => a.checked_sub(*b),
                BinaryOp::Mul => a.checked_mul(*b),
                BinaryOp::Div => {
                    if *b == 0 {
                        return Err(Error::Invalid("division by zero".to_string()));
                    }
                    a.checked_div(*b)
                }
                _ => unreachable!("only arithmetic reaches here"),
            }
.ok_or_else(|| Error::Invalid("integer arithmetic overflowed".to_string()))?;
            Ok(Value::Integer(value))
        }
        (Value::Integer(a), Value::Real(b)) => arithmetic_real(*a as f64, op, *b),
        (Value::Real(a), Value::Integer(b)) => arithmetic_real(*a, op, *b as f64),
        (Value::Real(a), Value::Real(b)) => arithmetic_real(*a, op, *b),
        _ => Err(Error::TypeMismatch {
            expected: "a number".to_string(),
            found: format!("{left:?} and {right:?}"),
        }),
    }
}

fn arithmetic_real(left: f64, op: BinaryOp, right: f64) -> Result<Value> {
    use crate::error::Error;
    if op == BinaryOp::Div && right == 0.0 {
        return Err(Error::Invalid("division by zero".to_string()));
    }
    let value = match op {
        BinaryOp::Add => left + right,
        BinaryOp::Sub => left - right,
        BinaryOp::Mul => left * right,
        BinaryOp::Div => left / right,
        _ => unreachable!("only arithmetic reaches here"),
    };
    if !value.is_finite() {
        return Err(Error::Invalid(
            "real arithmetic left the finite range".to_string(),
        ));
    }
    Ok(Value::Real(value))
}
