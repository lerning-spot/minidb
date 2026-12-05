//! The physical plan enum. Stage 9
//! tests build it by hand; stages 13–14 and the SQL binder at 19 produce the
//! same enum.

use crate::catalog::TableId;
use crate::error::{Error, Result};
use crate::exec::aggregate::{AggregateExpr, HashAggregate};
use crate::exec::expr::Expr;
use crate::exec::filter::Filter;
use crate::exec::join::block_nl::BlockNestedLoopJoin;
use crate::exec::join::hash::HashJoin;
use crate::exec::join::nested_loop::NestedLoopJoin;
use crate::exec::join::sort_merge::SortMergeJoin;
use crate::exec::modify::{Delete, Insert};
use crate::exec::project::Project;
use crate::exec::scan::{IndexScan, SeqScan};
use crate::exec::sort::{ExternalSort, SortKey};
use crate::exec::{ExecCtx, Executor};
use crate::types::Schema;

// @stage 09
/// The join algorithm a [`PhysicalPlan::Join`] node names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinKind {
    /// Tuple-at-a-time nested loop.
    NestedLoop,
    /// One block of the outer input at a time.
    BlockNestedLoop,
    /// Probe an index for each outer tuple.
    IndexNestedLoop,
    /// Build a hash table, then probe it.
    Hash,
    /// Sort both inputs and merge.
    SortMerge,
}

// @stage 09
/// A physical plan: a tree of operators with their algorithms chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum PhysicalPlan {
    /// Scan a table's heap.
    SeqScan {
        /// The table to scan.
        table: TableId,
    },
    /// Range-scan a table through an index.
    IndexScan {
        /// The table to fetch rows from.
        table: TableId,
        /// The index to use.
        index: String,
        /// Inclusive lower key bound.
        start: Option<Vec<u8>>,
        /// Inclusive upper key bound.
        end: Option<Vec<u8>>,
    },
    /// Drop tuples that fail a predicate.
    Filter {
        /// The input plan.
        input: Box<PhysicalPlan>,
        /// The predicate.
        predicate: Expr,
    },
    /// Evaluate expressions into a new tuple shape.
    Project {
        /// The input plan.
        input: Box<PhysicalPlan>,
        /// The output expressions.
        exprs: Vec<Expr>,
        /// The output schema.
        schema: Schema,
    },
    /// Sort the input.
    Sort {
        /// The input plan.
        input: Box<PhysicalPlan>,
        /// The sort keys.
        keys: Vec<SortKey>,
        /// Buffer pages the sort may use.
        buffer_pages: usize,
    },
    /// Group and aggregate the input.
    Aggregate {
        /// The input plan.
        input: Box<PhysicalPlan>,
        /// Grouping columns.
        group_by: Vec<usize>,
        /// Aggregate output columns.
        aggregates: Vec<AggregateExpr>,
    },
    /// Join two inputs.
    Join {
        /// The left (outer) input.
        left: Box<PhysicalPlan>,
        /// The right (inner) input.
        right: Box<PhysicalPlan>,
        /// The chosen algorithm.
        kind: JoinKind,
        /// The left join-key column.
        left_key: usize,
        /// The right join-key column.
        right_key: usize,
        /// An extra predicate over the joined tuple.
        predicate: Expr,
    },
    /// Insert the input's tuples into a table.
    Insert {
        /// The target table.
        table: TableId,
        /// The input plan.
        input: Box<PhysicalPlan>,
    },
    /// Delete the input's tuples from a table.
    Delete {
        /// The target table.
        table: TableId,
        /// The input plan.
        input: Box<PhysicalPlan>,
    },
}

// @stage 09
impl PhysicalPlan {
    /// Build the executor tree for this plan.
    pub fn execute(&self, ctx: &ExecCtx) -> Result<Box<dyn Executor>> {
        // @stage 09 solution begin
        let executor: Box<dyn Executor> = match self {
            PhysicalPlan::SeqScan { table } => {
                if ctx.catalog().borrow().table_by_id(*table).is_none() {
                    return Err(Error::NotFound);
                }
                Box::new(SeqScan::new(*table))
            }
            PhysicalPlan::IndexScan {
                table,
                index,
                start,
                end,
            } => {
                if ctx.catalog().borrow().table_by_id(*table).is_none() {
                    return Err(Error::NotFound);
                }
                Box::new(IndexScan::new(*table, index, start.clone(), end.clone()))
            }
            PhysicalPlan::Filter { input, predicate } => {
                Box::new(Filter::new(input.execute(ctx)?, predicate.clone()))
            }
            PhysicalPlan::Project {
                input,
                exprs,
                schema,
            } => Box::new(Project::new(
                input.execute(ctx)?,
                exprs.clone(),
                schema.clone(),
            )),
            PhysicalPlan::Sort {
                input,
                keys,
                buffer_pages,
            } => Box::new(ExternalSort::new(
                input.execute(ctx)?,
                keys.clone(),
                *buffer_pages,
            )),
            PhysicalPlan::Aggregate {
                input,
                group_by,
                aggregates,
            } => Box::new(HashAggregate::new(
                input.execute(ctx)?,
                group_by.clone(),
                aggregates.clone(),
            )),
            PhysicalPlan::Join {
                left,
                right,
                kind,
                left_key,
                right_key,
                predicate,
            } => match kind {
                JoinKind::NestedLoop => Box::new(NestedLoopJoin::new(
                    left.execute(ctx)?,
                    right.execute(ctx)?,
                    predicate.clone(),
                )),
                JoinKind::BlockNestedLoop => Box::new(BlockNestedLoopJoin::new(
                    left.execute(ctx)?,
                    right.execute(ctx)?,
                    predicate.clone(),
                    1,
                )),
                JoinKind::Hash => Box::new(HashJoin::new(
                    left.execute(ctx)?,
                    right.execute(ctx)?,
                    *left_key,
                    *right_key,
                    predicate.clone(),
                )),
                JoinKind::SortMerge => Box::new(SortMergeJoin::new(
                    left.execute(ctx)?,
                    right.execute(ctx)?,
                    *left_key,
                    *right_key,
                )),
                JoinKind::IndexNestedLoop => {
                    return Err(Error::NotSupported(
                        "an index nested-loop plan needs the index handle: build the operator directly"
.to_string(),
                    ));
                }
            },
            PhysicalPlan::Insert { table, input } => {
                Box::new(Insert::new(*table, input.execute(ctx)?))
            }
            PhysicalPlan::Delete { table, input } => {
                Box::new(Delete::new(*table, input.execute(ctx)?))
            }
        };
        Ok(executor)
        // @stage 09 solution end
    }
}
