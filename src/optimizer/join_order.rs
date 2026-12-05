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
    use crate::error::Error;
    use crate::plan::physical::JoinKind;

    if relations.is_empty() {
        return Err(Error::Invalid(
            "join ordering needs at least one relation".to_string(),
        ));
    }
    if relations.len() > 16 {
        return Err(Error::NotSupported(
            "join ordering is limited to 16 relations".to_string(),
        ));
    }
    if relations.len() == 1 {
        return Ok(PhysicalPlan::SeqScan {
            table: relations[0].table,
        });
    }

    let count = 1usize << relations.len();
    // One best plan per subset: with a left-deep tree and a cost that depends
    // only on the subset's rows and pages, a dominated plan for a subset can
    // never become useful later.
    let mut best: Vec<Option<PhysicalPlan>> = vec![None; count];
    for (index, relation) in relations.iter().enumerate() {
        best[1 << index] = Some(PhysicalPlan::SeqScan {
            table: relation.table,
        });
    }
    let mut best_cost: Vec<f64> = vec![f64::INFINITY; count];
    for (index, relation) in relations.iter().enumerate() {
        best_cost[1 << index] = cost.cost(
            &PhysicalPlan::SeqScan {
                table: relation.table,
            },
            stats,
        );
    }

    for subset in 1..count {
        if best[subset].is_none() {
            continue;
        }
        for (index, relation) in relations.iter().enumerate() {
            let bit = 1usize << index;
            if subset & bit != 0 {
                continue;
            }
            let next = subset | bit;
            let candidate = PhysicalPlan::Join {
                left: Box::new(best[subset].clone().expect("the subset has a plan")),
                right: Box::new(PhysicalPlan::SeqScan {
                    table: relation.table,
                }),
                kind: JoinKind::Hash,
                left_key: 0,
                right_key: 0,
                predicate: predicate.clone(),
            };
            let candidate_cost = cost.cost(&candidate, stats);
            if candidate_cost < best_cost[next] {
                best_cost[next] = candidate_cost;
                best[next] = Some(candidate);
            }
        }
    }

    best[count - 1]
.clone()
.ok_or_else(|| Error::Invalid("join ordering did not produce a complete plan".to_string()))
    // @stage 14 solution end
}
