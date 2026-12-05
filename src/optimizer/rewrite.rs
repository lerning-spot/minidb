//! Rule-based rewrites: push
//! filters below joins and prune unused columns.

use crate::plan::logical::LogicalPlan;

// @stage 13
/// Push every filter as far down the plan as its columns allow.
pub fn pushdown(plan: LogicalPlan) -> LogicalPlan {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

fn push_filter(input: LogicalPlan, predicate: crate::exec::expr::Expr) -> LogicalPlan {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

// @stage 13
/// Drop projections and scans that no ancestor needs.
pub fn prune_columns(plan: LogicalPlan, needed: &[usize]) -> LogicalPlan {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

fn conjuncts(expr: crate::exec::expr::Expr) -> Vec<crate::exec::expr::Expr> {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

fn collect_columns(expr: &crate::exec::expr::Expr, out: &mut Vec<usize>) {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

fn shift_columns(expr: &crate::exec::expr::Expr, offset: usize) -> crate::exec::expr::Expr {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

fn output_width(plan: &LogicalPlan) -> Option<usize> {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}
