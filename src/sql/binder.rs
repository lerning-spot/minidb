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
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Turn a parsed statement into a logical plan.
    pub fn bind(&self, statement: &Statement) -> Result<LogicalPlan> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }
}

/// The catalog row for `name`, or `NotFound`.
fn table_info<'a>(catalog: &'a Catalog, name: &str) -> Result<&'a TableInfo> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// `Scan → Filter? → Project → Sort?` for a `SELECT`.
fn bind_select(catalog: &Catalog, statement: &SelectStatement) -> Result<LogicalPlan> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// `Insert` over a one-row `Project` for an `INSERT`. The empty `GROUP BY`
/// aggregate emits exactly one tuple, so the input reads
/// `Scan → Aggregate → Project(literals)`.
fn bind_insert(catalog: &Catalog, statement: &InsertStatement) -> Result<LogicalPlan> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// `Delete` over `Scan → Filter?` for a `DELETE`.
fn bind_delete(catalog: &Catalog, statement: &DeleteStatement) -> Result<LogicalPlan> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// A column's position in `schema` by name.
fn column_position(schema: &Schema, name: &str, table: &str) -> Result<usize> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// Resolve every `Literal(Text)` that names a column to `Expr::Column`.
fn bind_expr(expr: &Expr, schema: &Schema) -> Expr {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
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
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// A comparison operand: a column, a non-text literal, or arithmetic over
/// operands. Anything else — a surviving text literal, a nested predicate —
/// is a bind error.
fn check_operand(expr: &Expr, table: &str) -> Result<()> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// Whether `op` is one of the six comparisons.
fn is_comparison(op: BinaryOp) -> bool {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// Whether `op` is arithmetic.
fn is_arithmetic(op: BinaryOp) -> bool {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// The data type an operand is statically known to produce, if any.
fn known_type(expr: &Expr, schema: &Schema) -> Option<DataType> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// Both sides of a comparison must be the same type or both numeric.
fn check_comparison(left: &Expr, op: BinaryOp, right: &Expr, schema: &Schema) -> Result<()> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// Check a `VALUES` value against its target column, widening integers into
/// real columns.
fn coerce(column: &crate::types::Column, value: &Value) -> Result<Value> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}
