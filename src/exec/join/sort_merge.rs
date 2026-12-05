//! Sort-merge join: sort both inputs, then advance two cursors together

use crate::error::{Error, Result};
use crate::exec::{ExecCtx, Executor};
use crate::tuple::Tuple;

// @stage 11
/// A sort-merge join over two key columns.
pub struct SortMergeJoin {
    left: Box<dyn Executor>,
    right: Box<dyn Executor>,
    left_key: usize,
    right_key: usize,
    rows: Vec<Tuple>,
    position: usize,
    opened: bool,
}

// @stage 11
impl SortMergeJoin {
    /// Join on `left_key == right_key` after sorting both inputs.
    pub fn new(
        left: Box<dyn Executor>,
        right: Box<dyn Executor>,
        left_key: usize,
        right_key: usize,
    ) -> Self {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for SortMergeJoin {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }
}

// @stage 11
impl SortMergeJoin {
    fn compare_on(&self, left: &Tuple, right: &Tuple, key: usize) -> std::cmp::Ordering {
        match (left.values.get(key), right.values.get(key)) {
            (Some(left), Some(right)) => crate::exec::compare_values(left, right),
            (None, None) => std::cmp::Ordering::Equal,
            (None, _) => std::cmp::Ordering::Less,
            (_, None) => std::cmp::Ordering::Greater,
        }
    }

    fn compare_keys(&self, left: &Tuple, right: &Tuple) -> std::cmp::Ordering {
        match (
            left.values.get(self.left_key),
            right.values.get(self.right_key),
        ) {
            (Some(left), Some(right)) => crate::exec::compare_values(left, right),
            (None, None) => std::cmp::Ordering::Equal,
            (None, _) => std::cmp::Ordering::Less,
            (_, None) => std::cmp::Ordering::Greater,
        }
    }
}

fn equal_run(rows: &[Tuple], start: usize, key: usize) -> usize {
    let mut end = start + 1;
    while end < rows.len()
        && rows[start]
.values
.get(key)
.zip(rows[end].values.get(key))
.is_some_and(|(left, right)| crate::exec::compare_values(left, right).is_eq())
    {
        end += 1;
    }
    end
}
