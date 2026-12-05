//! Selinger-style dynamic programming over left-deep join orders
//!. Bushy plans and Cascades are
//! named in the lesson but not built.

use crate::catalog::TableId;
use crate::error::Result;
use crate::exec::expr::Expr;
use crate::optimizer::cost::CostModel;
use crate::optimizer::stats::TableStats;
use crate::plan::physical::PhysicalPlan;

// @stage 14
/// A base relation in the join-order search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinRelation {
    /// The table.
    pub table: TableId,
    /// The alias the query gave it.
    pub alias: String,
}

// @stage 14
/// Return the cheapest left-deep join order for `relations`.
///
/// The returned tree is a cost-search skeleton: join keys are placeholders, so
/// a caller that executes it must resolve the keys for each pair first.
pub fn dp_join_order(
    relations: &[JoinRelation],
    predicate: &Expr,
    cost: &CostModel,
    stats: &[TableStats],
) -> Result<PhysicalPlan> {
    // @stage 14 solution begin
        todo!("stage 14: cost plans and run the join-order dynamic program")
    // @stage 14 solution end
}
