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
        ExternalSort {
            child,
            keys,
            buffer_pages,
            rows: Vec::new(),
            position: 0,
            opened: false,
        }
        // @stage 10 solution end
    }

    /// The number of passes needed for `runs` sorted runs with `B` buffer
    /// pages: `1 + ceil(log_{B-1}(runs))`.
    pub fn passes(&self, runs: usize) -> usize {
        // @stage 10 solution begin
        if runs <= 1 {
            return 1;
        }
        // One buffer page is the output, so a pass merges at most B - 1 runs.
        let fan_in = self.buffer_pages.saturating_sub(1);
        if fan_in <= 1 {
            return runs;
        }
        let mut passes = 1;
        let mut current = runs;
        while current > 1 {
            current = current.div_ceil(fan_in);
            passes += 1;
        }
        passes
        // @stage 10 solution end
    }
}

// @stage 10
impl Executor for ExternalSort {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
        if self.buffer_pages < 3 {
            return Err(Error::Invalid(
                "an external merge sort needs at least three buffer pages: two inputs and one output"
.to_string(),
            ));
        }
        self.child.open(ctx)?;
        let mut run = Vec::with_capacity(self.buffer_pages);
        let mut runs: Vec<Vec<Tuple>> = Vec::new();
        while let Some(tuple) = self.child.next(ctx)? {
            run.push(tuple);
            if run.len() == self.buffer_pages {
                self.sort_run(&mut run);
                runs.push(std::mem::take(&mut run));
            }
        }
        if !run.is_empty() {
            self.sort_run(&mut run);
            runs.push(run);
        }
        self.child.close(ctx)?;

        // Merge passes until one run remains. With B pages, one page is the
        // output and B - 1 pages are inputs, so each pass is B - 1 way.
        let fan_in = self.buffer_pages.saturating_sub(1).max(1);
        while runs.len() > 1 {
            let mut merged: Vec<Vec<Tuple>> = Vec::new();
            let mut batch = std::mem::take(&mut runs).into_iter();
            loop {
                let group: Vec<Vec<Tuple>> = batch.by_ref().take(fan_in).collect();
                if group.is_empty() {
                    break;
                }
                merged.push(self.merge_runs(group));
            }
            runs = merged;
        }
        self.rows = runs.pop().unwrap_or_default();
        self.position = 0;
        self.opened = true;
        Ok(())
        // @stage 10 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 10 solution begin
        let _ = ctx;
        if !self.opened {
            return Err(Error::Invalid(
                "the sort must be opened before next".to_string(),
            ));
        }
        let tuple = self.rows.get(self.position).cloned();
        if tuple.is_some() {
            self.position += 1;
        }
        Ok(tuple)
        // @stage 10 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
        let _ = ctx;
        self.rows.clear();
        self.position = 0;
        self.opened = false;
        Ok(())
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
