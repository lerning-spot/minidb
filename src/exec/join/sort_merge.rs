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
        SortMergeJoin {
            left,
            right,
            left_key,
            right_key,
            rows: Vec::new(),
            position: 0,
            opened: false,
        }
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for SortMergeJoin {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        self.left.open(ctx)?;
        let mut left = Vec::new();
        while let Some(tuple) = self.left.next(ctx)? {
            left.push(tuple);
        }
        self.left.close(ctx)?;
        self.right.open(ctx)?;
        let mut right = Vec::new();
        while let Some(tuple) = self.right.next(ctx)? {
            right.push(tuple);
        }
        self.right.close(ctx)?;

        left.sort_by(|a, b| self.compare_on(a, b, self.left_key));
        right.sort_by(|a, b| self.compare_on(a, b, self.right_key));

        self.rows.clear();
        let mut i = 0;
        let mut j = 0;
        while i < left.len() && j < right.len() {
            let order = self.compare_keys(&left[i], &right[j]);
            match order {
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => {
                    let left_end = equal_run(&left, i, self.left_key);
                    let right_end = equal_run(&right, j, self.right_key);
                    for left_tuple in &left[i..left_end] {
                        for right_tuple in &right[j..right_end] {
                            self.rows.push(crate::exec::joined(left_tuple, right_tuple));
                        }
                    }
                    i = left_end;
                    j = right_end;
                }
            }
        }
        self.position = 0;
        self.opened = true;
        Ok(())
        // @stage 11 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 11 solution begin
        let _ = ctx;
        if !self.opened {
            return Err(Error::Invalid(
                "the sort-merge join must be opened before next".to_string(),
            ));
        }
        let tuple = self.rows.get(self.position).cloned();
        if tuple.is_some() {
            self.position += 1;
        }
        Ok(tuple)
        // @stage 11 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        let _ = ctx;
        self.rows.clear();
        self.position = 0;
        self.opened = false;
        Ok(())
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
