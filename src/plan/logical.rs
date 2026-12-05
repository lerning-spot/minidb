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
            todo!("stage 13: rewrite a logical plan and choose an access path")
        // @stage 13 solution end
    }
}

fn aggregate_column(input: &Schema, aggregate: &AggregateExpr) -> Column {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

// @stage 13
/// Choose the physical operators for a logical plan.
pub fn build(plan: &LogicalPlan, catalog: &Catalog) -> Result<PhysicalPlan> {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

/// The raw index key for a value, matching the keys the B+ tree stores.
fn index_key(value: &Value) -> Vec<u8> {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

/// The inclusive index bounds implied by the first sargable predicate term.
fn index_bounds(predicate: &Expr) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

/// Find an equality between one left and one right column.
fn join_keys(predicate: &Expr, left_width: usize, right_width: usize) -> (usize, usize) {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

fn default_join_keys(left_width: usize, right_width: usize) -> (usize, usize) {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}
