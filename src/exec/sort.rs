//! External merge sort. A sort is a
//! pipeline breaker: it consumes all of its child before it yields the first
//! tuple.

use crate::error::{Error, Result};
use crate::exec::{ExecCtx, Executor};
use crate::tuple::Tuple;

// @stage 10
/// One sort key: a column and a direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortKey {
    /// The column position in the child's schema.
    pub column: usize,
    /// Descending when true, ascending otherwise.
    pub descending: bool,
}

// @stage 10
/// An external merge sort with a bounded number of buffer pages.
pub struct ExternalSort {
    child: Box<dyn Executor>,
    keys: Vec<SortKey>,
    buffer_pages: usize,
    rows: Vec<Tuple>,
    position: usize,
    opened: bool,
}

// @stage 10
impl ExternalSort {
    /// Sort `child` using at most `buffer_pages` pages.
    pub fn new(child: Box<dyn Executor>, keys: Vec<SortKey>, buffer_pages: usize) -> Self {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    /// The number of passes needed for `runs` sorted runs with `B` buffer
    /// pages: `1 + ceil(log_{B-1}(runs))`.
    pub fn passes(&self, runs: usize) -> usize {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }
}

// @stage 10
impl Executor for ExternalSort {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }
}

// @stage 10
impl ExternalSort {
    fn sort_run(&self, run: &mut [Tuple]) {
        run.sort_by(|left, right| self.compare(left, right));
    }

    fn compare(&self, left: &Tuple, right: &Tuple) -> std::cmp::Ordering {
        for key in &self.keys {
            let left_value = left.values.get(key.column);
            let right_value = right.values.get(key.column);
            let order = match (left_value, right_value) {
                (Some(left), Some(right)) => crate::exec::compare_values(left, right),
                (None, None) => std::cmp::Ordering::Equal,
                (None, _) => std::cmp::Ordering::Less,
                (_, None) => std::cmp::Ordering::Greater,
            };
            let order = if key.descending {
                order.reverse()
            } else {
                order
            };
            if order != std::cmp::Ordering::Equal {
                return order;
            }
        }
        std::cmp::Ordering::Equal
    }

    fn merge_runs(&self, runs: Vec<Vec<Tuple>>) -> Vec<Tuple> {
        let mut positions = vec![0usize; runs.len()];
        let total: usize = runs.iter().map(Vec::len).sum();
        let mut merged = Vec::with_capacity(total);
        loop {
            let mut best: Option<usize> = None;
            for (run, position) in positions.iter().enumerate() {
                let Some(candidate) = runs[run].get(*position) else {
                    continue;
                };
                best = match best {
                    None => Some(run),
                    Some(current) => {
                        let incumbent = &runs[current][positions[current]];
                        if self.compare(candidate, incumbent) == std::cmp::Ordering::Less {
                            Some(run)
                        } else {
                            Some(current)
                        }
                    }
                };
            }
            let Some(run) = best else {
                break;
            };
            let tuple = runs[run][positions[run]].clone();
            positions[run] += 1;
            merged.push(tuple);
        }
        merged
    }
}
