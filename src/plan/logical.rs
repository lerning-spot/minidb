//! The logical plan.
//! The SQL binder produces it; the optimizer rewrites it and chooses a physical
//! plan from it.

use crate::catalog::{Catalog, TableId};
use crate::error::Result;
use crate::exec::aggregate::AggregateExpr;
use crate::exec::expr::Expr;
use crate::exec::sort::SortKey;
use crate::plan::physical::{JoinKind, PhysicalPlan};
use crate::types::{Column, Schema, Value};

// @stage 13
/// A logical plan: what to compute, before access paths and algorithms are
/// chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum LogicalPlan {
    /// Read a table.
    Scan {
        /// The table to read.
        table: TableId,
    },
    /// Drop rows that fail a predicate.
    Filter {
        /// The input plan.
        input: Box<LogicalPlan>,
        /// The predicate.
        predicate: Expr,
    },
    /// Project expressions into a new shape.
    Project {
        /// The input plan.
        input: Box<LogicalPlan>,
        /// The output expressions.
        exprs: Vec<Expr>,
        /// The output schema.
        schema: Schema,
    },
    /// Join two inputs.
    Join {
        /// The left input.
        left: Box<LogicalPlan>,
        /// The right input.
        right: Box<LogicalPlan>,
        /// The join algorithm the optimizer should consider.
        kind: JoinKind,
        /// The predicate over the joined tuple.
        predicate: Expr,
    },
    /// Group and aggregate.
    Aggregate {
        /// The input plan.
        input: Box<LogicalPlan>,
        /// Grouping columns.
        group_by: Vec<usize>,
        /// Aggregate output columns.
        aggregates: Vec<AggregateExpr>,
    },
    /// Sort.
    Sort {
        /// The input plan.
        input: Box<LogicalPlan>,
        /// The sort keys.
        keys: Vec<SortKey>,
    },
    /// Insert a child plan's rows into a table.
    Insert {
        /// The target table.
        table: TableId,
        /// The input plan.
        input: Box<LogicalPlan>,
    },
    /// Delete a child plan's rows from a table.
    Delete {
        /// The target table.
        table: TableId,
        /// The input plan.
        input: Box<LogicalPlan>,
    },
}

// @stage 13
impl LogicalPlan {
    /// The plan's output schema, resolved through the catalog.
    pub fn schema(&self, catalog: &Catalog) -> Result<Schema> {
        // @stage 13 solution begin
        use crate::error::Error;

        match self {
            LogicalPlan::Scan { table } => catalog
.table_by_id(*table)
.map(|info| info.schema().clone())
.ok_or(Error::NotFound),
            LogicalPlan::Filter { input,.. }
            | LogicalPlan::Sort { input,.. }
            | LogicalPlan::Insert { input,.. }
            | LogicalPlan::Delete { input,.. } => input.schema(catalog),
            LogicalPlan::Project { schema,.. } => Ok(schema.clone()),
            LogicalPlan::Join { left, right,.. } => {
                let left_schema = left.schema(catalog)?;
                let right_schema = right.schema(catalog)?;
                let mut columns = left_schema.columns;
                columns.extend(right_schema.columns);
                Ok(Schema::new(columns))
            }
            LogicalPlan::Aggregate {
                input,
                group_by,
                aggregates,
            } => {
                let input_schema = input.schema(catalog)?;
                let mut columns = Vec::with_capacity(group_by.len() + aggregates.len());
                for column in group_by {
                    let source = input_schema.columns.get(*column).ok_or_else(|| {
                        Error::Invalid(format!("group column {column} is missing"))
                    })?;
                    columns.push(source.clone());
                }
                for aggregate in aggregates {
                    columns.push(aggregate_column(&input_schema, aggregate));
                }
                Ok(Schema::new(columns))
            }
        }
        // @stage 13 solution end
    }
}

fn aggregate_column(input: &Schema, aggregate: &AggregateExpr) -> Column {
    // @stage 13 solution begin
    use crate::exec::aggregate::AggregateFunc;
    use crate::types::DataType;

    let data_type = match aggregate.func {
        AggregateFunc::Count => DataType::Integer,
        AggregateFunc::Avg => DataType::Real,
        AggregateFunc::Sum | AggregateFunc::Min | AggregateFunc::Max => aggregate
.column
.and_then(|column| input.columns.get(column))
.map(|column| column.data_type)
.unwrap_or(DataType::Integer),
    };
    Column::new(&aggregate.alias, data_type, true)
    // @stage 13 solution end
}

// @stage 13
/// Choose the physical operators for a logical plan.
pub fn build(plan: &LogicalPlan, catalog: &Catalog) -> Result<PhysicalPlan> {
    // @stage 13 solution begin
    use crate::error::Error;
    use crate::optimizer::access::{choose_access_path, AccessKind};
    use crate::optimizer::stats::TableStats;

    match plan {
        LogicalPlan::Scan { table } => {
            if catalog.table_by_id(*table).is_none() {
                return Err(Error::NotFound);
            }
            Ok(PhysicalPlan::SeqScan { table: *table })
        }
        LogicalPlan::Filter { input, predicate } => {
            if let LogicalPlan::Scan { table } = input.as_ref() {
                if let Some(info) = catalog.table_by_id(*table) {
                    let stats = info.stats().cloned().unwrap_or_else(|| TableStats {
                        rows: 0,
                        pages: 1,
                        columns: Vec::new(),
                    });
                    if let AccessKind::IndexScan { index } =
                        choose_access_path(info, predicate, &stats).kind
                    {
                        let (start, end) = index_bounds(predicate);
                        let scan = PhysicalPlan::IndexScan {
                            table: *table,
                            index,
                            start,
                            end,
                        };
                        return Ok(PhysicalPlan::Filter {
                            input: Box::new(scan),
                            predicate: predicate.clone(),
                        });
                    }
                }
            }
            Ok(PhysicalPlan::Filter {
                input: Box::new(build(input, catalog)?),
                predicate: predicate.clone(),
            })
        }
        LogicalPlan::Project {
            input,
            exprs,
            schema,
        } => Ok(PhysicalPlan::Project {
            input: Box::new(build(input, catalog)?),
            exprs: exprs.clone(),
            schema: schema.clone(),
        }),
        LogicalPlan::Sort { input, keys } => Ok(PhysicalPlan::Sort {
            input: Box::new(build(input, catalog)?),
            keys: keys.clone(),
            buffer_pages: 64,
        }),
        LogicalPlan::Aggregate {
            input,
            group_by,
            aggregates,
        } => Ok(PhysicalPlan::Aggregate {
            input: Box::new(build(input, catalog)?),
            group_by: group_by.clone(),
            aggregates: aggregates.clone(),
        }),
        LogicalPlan::Join {
            left,
            right,
            kind,
            predicate,
        } => {
            let left_width = left.schema(catalog)?.len();
            let right_width = right.schema(catalog)?.len();
            let (left_key, right_key) = join_keys(predicate, left_width, right_width);
            Ok(PhysicalPlan::Join {
                left: Box::new(build(left, catalog)?),
                right: Box::new(build(right, catalog)?),
                kind: *kind,
                left_key,
                right_key,
                predicate: predicate.clone(),
            })
        }
        LogicalPlan::Insert { table, input } => Ok(PhysicalPlan::Insert {
            table: *table,
            input: Box::new(build(input, catalog)?),
        }),
        LogicalPlan::Delete { table, input } => Ok(PhysicalPlan::Delete {
            table: *table,
            input: Box::new(build(input, catalog)?),
        }),
    }
    // @stage 13 solution end
}

/// The raw index key for a value, matching the keys the B+ tree stores.
fn index_key(value: &Value) -> Vec<u8> {
    // @stage 13 solution begin
    match value {
        Value::Null => Vec::new(),
        Value::Boolean(value) => vec![u8::from(*value)],
        Value::Integer(value) => value.to_be_bytes().to_vec(),
        Value::Real(value) => value.to_bits().to_be_bytes().to_vec(),
        Value::Text(value) => value.as_bytes().to_vec(),
    }
    // @stage 13 solution end
}

/// The inclusive index bounds implied by the first sargable predicate term.
fn index_bounds(predicate: &Expr) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    // @stage 13 solution begin
    use crate::exec::expr::BinaryOp;
    use crate::optimizer::access::sargable;

    let Some(term) = sargable(predicate) else {
        return (None, None);
    };
    let key = index_key(term.value);
    match term.op {
        BinaryOp::Eq => (Some(key.clone()), Some(key)),
        BinaryOp::Lt | BinaryOp::LtEq => (None, Some(key)),
        BinaryOp::Gt | BinaryOp::GtEq => (Some(key), None),
        _ => (None, None),
    }
    // @stage 13 solution end
}

/// Find an equality between one left and one right column.
fn join_keys(predicate: &Expr, left_width: usize, right_width: usize) -> (usize, usize) {
    // @stage 13 solution begin
    use crate::exec::expr::BinaryOp;

    match predicate {
        Expr::Binary {
            left,
            op: BinaryOp::Eq,
            right,
        } => match (left.as_ref(), right.as_ref()) {
            (Expr::Column(left_column), Expr::Column(right_column)) => {
                if *left_column < left_width && *right_column >= left_width {
                    (*left_column, *right_column - left_width)
                } else if *right_column < left_width && *left_column >= left_width {
                    (*right_column, *left_column - left_width)
                } else {
                    default_join_keys(left_width, right_width)
                }
            }
            _ => default_join_keys(left_width, right_width),
        },
        Expr::Binary {
            left,
            op: BinaryOp::And,
            right,
        } => {
            let keys = join_keys(left, left_width, right_width);
            if keys != default_join_keys(left_width, right_width) {
                keys
            } else {
                join_keys(right, left_width, right_width)
            }
        }
        _ => default_join_keys(left_width, right_width),
    }
    // @stage 13 solution end
}

fn default_join_keys(left_width: usize, right_width: usize) -> (usize, usize) {
    // @stage 13 solution begin
    (left_width.saturating_sub(1), right_width.saturating_sub(1))
    // @stage 13 solution end
}
