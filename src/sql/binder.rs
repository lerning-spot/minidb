//! The binder: resolve names against
//! the catalog and produce the [`LogicalPlan`] the optimizer consumes.
//!
//! The parser emits a bare identifier as `Expr::Literal(Value::Text(name))`.
//! The binder resolves every `Literal(Text)` that names a column to
//! `Expr::Column`; a surviving text literal is legal only as the right
//! operand of a comparison — anywhere else it is reported as an unknown
//! column. A resolved column may only appear inside a comparison, so a
//! quoted string that happens to spell a column name can never stand alone
//! as a truthiness test: `WHERE 'flag'` is a bind error, not a filter.

use std::cell::RefCell;
use std::rc::Rc;

use crate::catalog::{Catalog, TableInfo};
use crate::error::{Error, Result};
use crate::exec::expr::{BinaryOp, Expr};
use crate::plan::logical::LogicalPlan;
use crate::sql::parser::{DeleteStatement, InsertStatement, SelectStatement, Statement};
use crate::types::{DataType, Schema, Value};

// @stage 19
/// Resolves a parsed statement against the catalog.
pub struct Binder {
    catalog: Rc<RefCell<Catalog>>,
}

// @stage 19
impl Binder {
    /// Bind against `catalog`.
    pub fn new(catalog: Rc<RefCell<Catalog>>) -> Self {
        // @stage 19 solution begin
        Binder { catalog }
        // @stage 19 solution end
    }

    /// Turn a parsed statement into a logical plan.
    pub fn bind(&self, statement: &Statement) -> Result<LogicalPlan> {
        // @stage 19 solution begin
        let catalog = self.catalog.borrow();
        match statement {
            Statement::Select(statement) => bind_select(&catalog, statement),
            Statement::Insert(statement) => bind_insert(&catalog, statement),
            Statement::Delete(statement) => bind_delete(&catalog, statement),
        }
        // @stage 19 solution end
    }
}

/// The catalog row for `name`, or `NotFound`.
fn table_info<'a>(catalog: &'a Catalog, name: &str) -> Result<&'a TableInfo> {
    // @stage 19 solution begin
    catalog.table(name).ok_or(Error::NotFound)
    // @stage 19 solution end
}

/// `Scan → Filter? → Project → Sort?` for a `SELECT`.
fn bind_select(catalog: &Catalog, statement: &SelectStatement) -> Result<LogicalPlan> {
    // @stage 19 solution begin
    let info = table_info(catalog, &statement.table)?;
    let schema = info.schema();
    let mut plan = LogicalPlan::Scan { table: info.id() };
    if let Some(filter) = &statement.filter {
        let predicate = bind_expr(filter, schema);
        check_predicate(&predicate, schema, &statement.table)?;
        plan = LogicalPlan::Filter {
            input: Box::new(plan),
            predicate,
        };
    }
    let (exprs, output_schema) = if statement.columns.is_empty() {
        (
            (0..schema.len()).map(Expr::Column).collect::<Vec<_>>(),
            schema.clone(),
        )
    } else {
        let mut exprs = Vec::with_capacity(statement.columns.len());
        let mut columns = Vec::with_capacity(statement.columns.len());
        for name in &statement.columns {
            let position = column_position(schema, name, &statement.table)?;
            exprs.push(Expr::Column(position));
            columns.push(schema.columns[position].clone());
        }
        (exprs, Schema::new(columns))
    };
    plan = LogicalPlan::Project {
        input: Box::new(plan),
        exprs,
        schema: output_schema,
    };
    if !statement.order_by.is_empty() {
        let width = plan.schema(catalog)?.len();
        for key in &statement.order_by {
            if key.column >= width {
                return Err(Error::Invalid(format!(
                    "ORDER BY position {} is outside the select list",
                    key.column + 1
                )));
            }
        }
        plan = LogicalPlan::Sort {
            input: Box::new(plan),
            keys: statement.order_by.clone(),
        };
    }
    Ok(plan)
    // @stage 19 solution end
}

/// `Insert` over a one-row `Project` for an `INSERT`. The empty `GROUP BY`
/// aggregate emits exactly one tuple, so the input reads
/// `Scan → Aggregate → Project(literals)`.
fn bind_insert(catalog: &Catalog, statement: &InsertStatement) -> Result<LogicalPlan> {
    // @stage 19 solution begin
    let info = table_info(catalog, &statement.table)?;
    let schema = info.schema();
    let targets = if statement.columns.is_empty() {
        (0..schema.len()).collect::<Vec<_>>()
    } else {
        let mut targets = Vec::with_capacity(statement.columns.len());
        for name in &statement.columns {
            let position = column_position(schema, name, &statement.table)?;
            if targets.contains(&position) {
                return Err(Error::Invalid(format!(
                    "column {name:?} is listed twice in the INSERT"
                )));
            }
            targets.push(position);
        }
        targets
    };
    if targets.len() != statement.values.len() {
        return Err(Error::Invalid(format!(
            "INSERT into {:?} lists {} values for {} columns",
            statement.table,
            statement.values.len(),
            targets.len()
        )));
    }
    let mut exprs = vec![Expr::Literal(Value::Null); schema.len()];
    for (value, target) in statement.values.iter().zip(&targets) {
        exprs[*target] = Expr::Literal(coerce(&schema.columns[*target], value)?);
    }
    for (position, expr) in exprs.iter().enumerate() {
        if let Expr::Literal(Value::Null) = expr {
            if !schema.columns[position].nullable {
                return Err(Error::Invalid(format!(
                    "column {:?} is not nullable",
                    schema.columns[position].name
                )));
            }
        }
    }
    let input = LogicalPlan::Project {
        input: Box::new(LogicalPlan::Aggregate {
            input: Box::new(LogicalPlan::Scan { table: info.id() }),
            group_by: Vec::new(),
            aggregates: Vec::new(),
        }),
        exprs,
        schema: schema.clone(),
    };
    Ok(LogicalPlan::Insert {
        table: info.id(),
        input: Box::new(input),
    })
    // @stage 19 solution end
}

/// `Delete` over `Scan → Filter?` for a `DELETE`.
fn bind_delete(catalog: &Catalog, statement: &DeleteStatement) -> Result<LogicalPlan> {
    // @stage 19 solution begin
    let info = table_info(catalog, &statement.table)?;
    let mut plan = LogicalPlan::Scan { table: info.id() };
    if let Some(filter) = &statement.filter {
        let predicate = bind_expr(filter, info.schema());
        check_predicate(&predicate, info.schema(), &statement.table)?;
        plan = LogicalPlan::Filter {
            input: Box::new(plan),
            predicate,
        };
    }
    Ok(LogicalPlan::Delete {
        table: info.id(),
        input: Box::new(plan),
    })
    // @stage 19 solution end
}

/// A column's position in `schema` by name.
fn column_position(schema: &Schema, name: &str, table: &str) -> Result<usize> {
    // @stage 19 solution begin
    schema
.column(name)
.ok_or_else(|| Error::Invalid(format!("unknown column {name:?} on table {table:?}")))
    // @stage 19 solution end
}

/// Resolve every `Literal(Text)` that names a column to `Expr::Column`.
fn bind_expr(expr: &Expr, schema: &Schema) -> Expr {
    // @stage 19 solution begin
    match expr {
        Expr::Literal(Value::Text(name)) => match schema.column(name) {
            Some(position) => Expr::Column(position),
            None => expr.clone(),
        },
        Expr::Binary { left, op, right } => Expr::Binary {
            left: Box::new(bind_expr(left, schema)),
            op: *op,
            right: Box::new(bind_expr(right, schema)),
        },
        Expr::IsNull(inner) => Expr::IsNull(Box::new(bind_expr(inner, schema))),
        Expr::Not(inner) => Expr::Not(Box::new(bind_expr(inner, schema))),
        Expr::Column(_) | Expr::Literal(_) => expr.clone(),
    }
    // @stage 19 solution end
}

/// Check that a bound predicate is a comparison tree: `AND`/`OR` joining two
/// predicates, `NOT` over a predicate, `IS NULL` over a value, or one of the
/// six comparisons over two operands. A bare column or literal is never a
/// predicate, so neither a bare name nor a quoted string that spelled one
/// can serve as a truthiness test — `WHERE flag` and `WHERE 'flag'` both
/// fail at bind time.
fn check_predicate(expr: &Expr, schema: &Schema, table: &str) -> Result<()> {
    // @stage 19 solution begin
    match expr {
        Expr::Literal(Value::Text(name)) => Err(Error::Invalid(format!(
            "unknown column {name:?} on table {table:?}"
        ))),
        Expr::Not(inner) => check_predicate(inner, schema, table),
        Expr::IsNull(inner) => check_operand(inner, table),
        Expr::Binary {
            left,
            op: BinaryOp::And | BinaryOp::Or,
            right,
        } => {
            check_predicate(left, schema, table)?;
            check_predicate(right, schema, table)
        }
        Expr::Binary { left, op, right } if is_comparison(*op) => {
            check_operand(left, table)?;
            // A text literal is a string value only as the right operand of
            // a comparison; anywhere else it was meant to be a column name.
            if !matches!(right.as_ref(), Expr::Literal(Value::Text(_))) {
                check_operand(right, table)?;
            }
            check_comparison(left, *op, right, schema)
        }
        _ => Err(Error::Invalid(
            "a WHERE clause needs a comparison, not a bare value".to_string(),
        )),
    }
    // @stage 19 solution end
}

/// A comparison operand: a column, a non-text literal, or arithmetic over
/// operands. Anything else — a surviving text literal, a nested predicate —
/// is a bind error.
fn check_operand(expr: &Expr, table: &str) -> Result<()> {
    // @stage 19 solution begin
    match expr {
        Expr::Literal(Value::Text(name)) => Err(Error::Invalid(format!(
            "unknown column {name:?} on table {table:?}"
        ))),
        Expr::Literal(_) | Expr::Column(_) => Ok(()),
        Expr::Binary { left, op, right } if is_arithmetic(*op) => {
            check_operand(left, table)?;
            check_operand(right, table)
        }
        _ => Err(Error::Invalid(format!(
            "a comparison operand must be a column, a literal or arithmetic on table {table:?}"
        ))),
    }
    // @stage 19 solution end
}

/// Whether `op` is one of the six comparisons.
fn is_comparison(op: BinaryOp) -> bool {
    // @stage 19 solution begin
    matches!(
        op,
        BinaryOp::Eq
            | BinaryOp::NotEq
            | BinaryOp::Lt
            | BinaryOp::LtEq
            | BinaryOp::Gt
            | BinaryOp::GtEq
    )
    // @stage 19 solution end
}

/// Whether `op` is arithmetic.
fn is_arithmetic(op: BinaryOp) -> bool {
    // @stage 19 solution begin
    matches!(
        op,
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div
    )
    // @stage 19 solution end
}

/// The data type an operand is statically known to produce, if any.
fn known_type(expr: &Expr, schema: &Schema) -> Option<DataType> {
    // @stage 19 solution begin
    match expr {
        Expr::Column(position) => schema.columns.get(*position).map(|column| column.data_type),
        Expr::Literal(value) => value.data_type(),
        _ => None,
    }
    // @stage 19 solution end
}

/// Both sides of a comparison must be the same type or both numeric.
fn check_comparison(left: &Expr, op: BinaryOp, right: &Expr, schema: &Schema) -> Result<()> {
    // @stage 19 solution begin
    if !is_comparison(op) {
        return Ok(());
    }
    let Some(left_type) = known_type(left, schema) else {
        return Ok(());
    };
    let Some(right_type) = known_type(right, schema) else {
        return Ok(());
    };
    let numeric = |data_type: DataType| matches!(data_type, DataType::Integer | DataType::Real);
    if left_type != right_type && !(numeric(left_type) && numeric(right_type)) {
        return Err(Error::TypeMismatch {
            expected: format!("{left_type:?}"),
            found: format!("{right_type:?}"),
        });
    }
    Ok(())
    // @stage 19 solution end
}

/// Check a `VALUES` value against its target column, widening integers into
/// real columns.
fn coerce(column: &crate::types::Column, value: &Value) -> Result<Value> {
    // @stage 19 solution begin
    match (column.data_type, value) {
        (_, Value::Null) => Ok(Value::Null),
        (DataType::Real, Value::Integer(number)) => Ok(Value::Real(*number as f64)),
        (data_type, _) if value.data_type() == Some(data_type) => Ok(value.clone()),
        (data_type, _) => Err(Error::TypeMismatch {
            expected: format!("{data_type:?}"),
            found: format!("{value:?}"),
        }),
    }
    // @stage 19 solution end
}
