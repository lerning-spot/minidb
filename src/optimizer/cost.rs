//! A simple page-and-CPU cost model, used by the join-order DP.

use crate::optimizer::stats::TableStats;
use crate::plan::physical::PhysicalPlan;

/// The default buffer size the cost model assumes for a sort or block join.
const BUFFER_PAGES: f64 = 64.0;
/// The equality-join selectivity the model assumes when no column NDV is
/// carried into the DP's cost call.
const JOIN_SELECTIVITY: f64 = 0.1;
/// Rows per page used to turn a row estimate into a page estimate.
const ROWS_PER_PAGE: f64 = 100.0;

// @stage 14
/// Weights for the cost of a physical plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CostModel {
    /// Cost of reading one page.
    pub page_read_cost: f64,
    /// Cost of writing one page.
    pub page_write_cost: f64,
    /// Cost of processing one tuple.
    pub cpu_tuple_cost: f64,
}

// @stage 14
impl Default for CostModel {
    fn default() -> Self {
        // @stage 14 solution begin
            todo!("stage 14: cost plans and run the join-order dynamic program")
        // @stage 14 solution end
    }
}

// @stage 14
impl CostModel {
    /// Estimate a plan's cost from table statistics.
    pub fn cost(&self, plan: &PhysicalPlan, stats: &[TableStats]) -> f64 {
        // @stage 14 solution begin
            todo!("stage 14: cost plans and run the join-order dynamic program")
        // @stage 14 solution end
    }

    fn estimate(&self, plan: &PhysicalPlan, stats: &[TableStats]) -> Estimate {
        // @stage 14 solution begin
            todo!("stage 14: cost plans and run the join-order dynamic program")
        // @stage 14 solution end
    }
}

#[derive(Clone, Copy)]
struct Estimate {
    cost: f64,
    rows: f64,
    pages: f64,
}

fn table_stats(stats: &[TableStats], table: crate::catalog::TableId) -> TableStats {
    // @stage 14 solution begin
        todo!("stage 14: cost plans and run the join-order dynamic program")
    // @stage 14 solution end
}

fn pages_for(rows: f64) -> f64 {
    // @stage 14 solution begin
        todo!("stage 14: cost plans and run the join-order dynamic program")
    // @stage 14 solution end
}

fn sort_passes(pages: f64, buffer_pages: f64) -> f64 {
    // @stage 14 solution begin
        todo!("stage 14: cost plans and run the join-order dynamic program")
    // @stage 14 solution end
}
