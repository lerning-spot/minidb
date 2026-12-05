//! Hash aggregation. One pass builds
//! the groups; the output order is unspecified.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::exec::{ExecCtx, Executor};
use crate::tuple::Tuple;
use crate::types::Value;

// @stage 10
/// The aggregate function a column computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AggregateFunc {
    /// Count of rows in the group.
    Count,
    /// Sum of an integer or real column.
    Sum,
    /// Smallest value in a column.
    Min,
    /// Largest value in a column.
    Max,
    /// Arithmetic mean of an integer or real column.
    Avg,
}

// @stage 10
/// One aggregate output column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AggregateExpr {
    /// The function.
    pub func: AggregateFunc,
    /// The input column, or `None` for `COUNT(*)`.
    pub column: Option<usize>,
    /// The output column name.
    pub alias: String,
}

// @stage 10
/// A hash aggregate over a child operator.
pub struct HashAggregate {
    child: Box<dyn Executor>,
    group_by: Vec<usize>,
    aggregates: Vec<AggregateExpr>,
    groups: Vec<Group>,
    position: usize,
    opened: bool,
}

struct Group {
    values: Vec<Value>,
    states: Vec<Accumulator>,
}

enum Accumulator {
    Count(i64),
    Sum { integer: i64, real: Option<f64> },
    Min(Option<Value>),
    Max(Option<Value>),
    Avg { sum: f64, count: i64 },
}

// @stage 10
impl HashAggregate {
    /// Group `child` by `group_by` and compute `aggregates` per group.
    pub fn new(
        child: Box<dyn Executor>,
        group_by: Vec<usize>,
        aggregates: Vec<AggregateExpr>,
    ) -> Self {
        // @stage 10 solution begin
        HashAggregate {
            child,
            group_by,
            aggregates,
            groups: Vec::new(),
            position: 0,
            opened: false,
        }
        // @stage 10 solution end
    }
}

// @stage 10
impl Executor for HashAggregate {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
        self.child.open(ctx)?;
        self.groups.clear();
        let mut index: BTreeMap<Vec<u8>, usize> = BTreeMap::new();
        // SQL aggregate without GROUP BY over an empty input still emits one
        // row (COUNT 0); seed that group now.
        if self.group_by.is_empty() {
            self.groups.push(Group {
                values: Vec::new(),
                states: self.new_states(),
            });
            index.insert(Vec::new(), 0);
        }
        while let Some(tuple) = self.child.next(ctx)? {
            let mut key = Vec::new();
            let mut values = Vec::with_capacity(self.group_by.len());
            for column in &self.group_by {
                let value = tuple.values.get(*column).ok_or_else(|| {
                    Error::Invalid(format!("group column {column} is outside the tuple"))
                })?;
                key.extend_from_slice(&crate::exec::value_key(value));
                values.push(value.clone());
            }
            let position = match index.get(&key) {
                Some(position) => *position,
                None => {
                    let position = self.groups.len();
                    index.insert(key, position);
                    self.groups.push(Group {
                        values,
                        states: self.new_states(),
                    });
                    position
                }
            };
            for (accumulator, aggregate) in self.groups[position]
.states
.iter_mut()
.zip(&self.aggregates)
            {
                accumulate(accumulator, aggregate, &tuple)?;
            }
        }
        self.child.close(ctx)?;
        self.position = 0;
        self.opened = true;
        Ok(())
        // @stage 10 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 10 solution begin
        let _ = ctx;
        if !self.opened {
            return Err(Error::Invalid(
                "the aggregate must be opened before next".to_string(),
            ));
        }
        let Some(group) = self.groups.get(self.position) else {
            return Ok(None);
        };
        let mut values = group.values.clone();
        for accumulator in &group.states {
            values.push(accumulator.finish());
        }
        self.position += 1;
        Ok(Some(Tuple::new(values)))
        // @stage 10 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
        let _ = ctx;
        self.groups.clear();
        self.position = 0;
        self.opened = false;
        Ok(())
        // @stage 10 solution end
    }
}

// @stage 10
impl HashAggregate {
    fn new_states(&self) -> Vec<Accumulator> {
        self.aggregates
.iter()
.map(|aggregate| match aggregate.func {
                AggregateFunc::Count => Accumulator::Count(0),
                AggregateFunc::Sum => Accumulator::Sum {
                    integer: 0,
                    real: None,
                },
                AggregateFunc::Min => Accumulator::Min(None),
                AggregateFunc::Max => Accumulator::Max(None),
                AggregateFunc::Avg => Accumulator::Avg { sum: 0.0, count: 0 },
            })
.collect()
    }
}

fn accumulate(
    accumulator: &mut Accumulator,
    aggregate: &AggregateExpr,
    tuple: &Tuple,
) -> Result<()> {
    let value = match aggregate.column {
        Some(column) => Some(tuple.values.get(column).cloned().ok_or_else(|| {
            Error::Invalid(format!("aggregate column {column} is outside the tuple"))
        })?),
        None => None,
    };
    match accumulator {
        Accumulator::Count(count) => {
            if value.as_ref().is_none_or(|value| !value.is_null()) {
                *count += 1;
            }
        }
        Accumulator::Sum { integer, real } => match value {
            Some(Value::Integer(value)) => {
                if real.is_some() {
                    *real = Some(real.unwrap_or(0.0) + value as f64);
                } else {
                    *integer = integer
.checked_add(value)
.ok_or_else(|| Error::Invalid("SUM overflowed".to_string()))?;
                }
            }
            Some(Value::Real(value)) => {
                let current = real.unwrap_or(*integer as f64);
                *real = Some(current + value);
            }
            Some(Value::Null) | None => {}
            Some(other) => {
                return Err(Error::TypeMismatch {
                    expected: "a number".to_string(),
                    found: format!("{other:?}"),
                });
            }
        },
        Accumulator::Min(current) => {
            if let Some(value) = value {
                if !value.is_null()
                    && current
.as_ref()
.is_none_or(|current| crate::exec::compare_values(&value, current).is_lt())
                {
                    *current = Some(value);
                }
            }
        }
        Accumulator::Max(current) => {
            if let Some(value) = value {
                if !value.is_null()
                    && current
.as_ref()
.is_none_or(|current| crate::exec::compare_values(&value, current).is_gt())
                {
                    *current = Some(value);
                }
            }
        }
        Accumulator::Avg { sum, count } => match value {
            Some(Value::Integer(value)) => {
                *sum += value as f64;
                *count += 1;
            }
            Some(Value::Real(value)) => {
                *sum += value;
                *count += 1;
            }
            Some(Value::Null) | None => {}
            Some(other) => {
                return Err(Error::TypeMismatch {
                    expected: "a number".to_string(),
                    found: format!("{other:?}"),
                });
            }
        },
    }
    Ok(())
}

// @stage 10
impl Accumulator {
    fn finish(&self) -> Value {
        match self {
            Accumulator::Count(count) => Value::Integer(*count),
            Accumulator::Sum { integer, real } => match real {
                Some(value) => Value::Real(*value),
                None => Value::Integer(*integer),
            },
            Accumulator::Min(value) | Accumulator::Max(value) => {
                value.clone().unwrap_or(Value::Null)
            }
            Accumulator::Avg { sum, count } => {
                if *count == 0 {
                    Value::Null
                } else {
                    Value::Real(*sum / *count as f64)
                }
            }
        }
    }
}
