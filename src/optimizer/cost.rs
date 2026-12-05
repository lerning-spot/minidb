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
        CostModel {
            page_read_cost: 1.0,
            page_write_cost: 2.0,
            cpu_tuple_cost: 0.01,
        }
        // @stage 14 solution end
    }
}

// @stage 14
impl CostModel {
    /// Estimate a plan's cost from table statistics.
    pub fn cost(&self, plan: &PhysicalPlan, stats: &[TableStats]) -> f64 {
        // @stage 14 solution begin
        self.estimate(plan, stats).cost
        // @stage 14 solution end
    }

    fn estimate(&self, plan: &PhysicalPlan, stats: &[TableStats]) -> Estimate {
        // @stage 14 solution begin
        use crate::plan::physical::JoinKind;

        match plan {
            PhysicalPlan::SeqScan { table } => {
                let stats = table_stats(stats, *table);
                let pages = stats.pages.max(1) as f64;
                let rows = stats.rows as f64;
                Estimate {
                    cost: self.page_read_cost * pages + self.cpu_tuple_cost * rows,
                    rows,
                    pages,
                }
            }
            PhysicalPlan::IndexScan { table,.. } => {
                let stats = table_stats(stats, *table);
                let rows = (stats.rows as f64 * JOIN_SELECTIVITY).max(1.0);
                let pages = 1.0 + rows;
                Estimate {
                    cost: self.page_read_cost * pages + self.cpu_tuple_cost * rows,
                    rows,
                    pages,
                }
            }
            PhysicalPlan::Filter { input,.. } => {
                let child = self.estimate(input, stats);
                let rows = (child.rows * JOIN_SELECTIVITY).max(1.0);
                Estimate {
                    cost: child.cost + self.cpu_tuple_cost * child.rows,
                    rows,
                    pages: child.pages,
                }
            }
            PhysicalPlan::Project { input,.. } => {
                let child = self.estimate(input, stats);
                Estimate {
                    cost: child.cost + self.cpu_tuple_cost * child.rows,
                    rows: child.rows,
                    pages: child.pages,
                }
            }
            PhysicalPlan::Sort {
                input,
                buffer_pages,
..
            } => {
                let child = self.estimate(input, stats);
                let passes = sort_passes(child.pages, *buffer_pages as f64);
                Estimate {
                    cost: child.cost
                        + self.page_read_cost * child.pages
                        + self.page_write_cost * child.pages * passes,
                    rows: child.rows,
                    pages: child.pages,
                }
            }
            PhysicalPlan::Aggregate {
                input, group_by,..
            } => {
                let child = self.estimate(input, stats);
                let groups = if group_by.is_empty() {
                    1.0
                } else {
                    (child.rows * JOIN_SELECTIVITY).max(1.0)
                };
                Estimate {
                    cost: child.cost + self.cpu_tuple_cost * child.rows,
                    rows: groups,
                    pages: pages_for(groups),
                }
            }
            PhysicalPlan::Join {
                left, right, kind,..
            } => {
                let left = self.estimate(left, stats);
                let right = self.estimate(right, stats);
                let rows = (left.rows * right.rows * JOIN_SELECTIVITY).max(1.0);
                let product = left.rows * right.rows;
                let join_cost = match kind {
                    JoinKind::NestedLoop => {
                        self.page_read_cost * left.pages
                            + self.page_read_cost * left.rows * right.pages
                            + self.cpu_tuple_cost * product
                    }
                    JoinKind::BlockNestedLoop => {
                        self.page_read_cost * left.pages
                            + self.page_read_cost * (left.pages / BUFFER_PAGES).ceil() * right.pages
                            + self.cpu_tuple_cost * product
                    }
                    JoinKind::IndexNestedLoop => {
                        self.page_read_cost * left.rows * (1.0 + right.rows / right.pages.max(1.0))
                            + self.cpu_tuple_cost * product
                    }
                    JoinKind::Hash => {
                        self.page_read_cost * (left.pages + right.pages)
                            + self.cpu_tuple_cost * (left.rows + right.rows)
                    }
                    JoinKind::SortMerge => {
                        let left_passes = sort_passes(left.pages, BUFFER_PAGES);
                        let right_passes = sort_passes(right.pages, BUFFER_PAGES);
                        self.page_read_cost * (left.pages + right.pages)
                            + self.page_write_cost
                                * (left.pages * left_passes + right.pages * right_passes)
                            + self.cpu_tuple_cost * product
                    }
                };
                Estimate {
                    cost: left.cost + right.cost + join_cost,
                    rows,
                    pages: pages_for(rows),
                }
            }
            PhysicalPlan::Insert { input,.. } => {
                let child = self.estimate(input, stats);
                Estimate {
                    cost: child.cost
                        + self.page_write_cost * child.pages
                        + self.cpu_tuple_cost * child.rows,
                    rows: child.rows,
                    pages: child.pages,
                }
            }
            PhysicalPlan::Delete { input,.. } => {
                let child = self.estimate(input, stats);
                Estimate {
                    cost: child.cost
                        + self.page_write_cost * child.pages
                        + self.cpu_tuple_cost * child.rows,
                    rows: child.rows,
                    pages: child.pages,
                }
            }
        }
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
    stats
.get(table.value() as usize)
.cloned()
.unwrap_or_default()
    // @stage 14 solution end
}

fn pages_for(rows: f64) -> f64 {
    // @stage 14 solution begin
    (rows / ROWS_PER_PAGE).ceil().max(1.0)
    // @stage 14 solution end
}

fn sort_passes(pages: f64, buffer_pages: f64) -> f64 {
    // @stage 14 solution begin
    if pages <= buffer_pages {
        return 1.0;
    }
    let fan_in = (buffer_pages - 1.0).max(2.0);
    let mut runs = (pages / buffer_pages).ceil();
    let mut passes = 1.0;
    while runs > 1.0 {
        runs = (runs / fan_in).ceil();
        passes += 1.0;
    }
    passes
    // @stage 14 solution end
}
