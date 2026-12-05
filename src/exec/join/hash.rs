//! Hash join: build a hash table on the right input and probe it with the left
//!. The planner puts the smaller
//! input on the right, so the build side is the one that fits memory.

use std::collections::BTreeMap;

use crate::error::Result;
use crate::exec::expr::Expr;
use crate::exec::{ExecCtx, Executor};
use crate::tuple::Tuple;

// @stage 11
/// A build/probe hash join over two key columns, building on the right input.
pub struct HashJoin {
    left: Box<dyn Executor>,
    right: Box<dyn Executor>,
    left_key: usize,
    right_key: usize,
    predicate: Expr,
    buckets: BTreeMap<Vec<u8>, Vec<Tuple>>,
    current_left: Option<Tuple>,
    candidates: Vec<Tuple>,
    position: usize,
    finished: bool,
}

// @stage 11
impl HashJoin {
    /// Join on `left_key == right_key`, then test `predicate`.
    pub fn new(
        left: Box<dyn Executor>,
        right: Box<dyn Executor>,
        left_key: usize,
        right_key: usize,
        predicate: Expr,
    ) -> Self {
        // @stage 11 solution begin
        HashJoin {
            left,
            right,
            left_key,
            right_key,
            predicate,
            buckets: BTreeMap::new(),
            current_left: None,
            candidates: Vec::new(),
            position: 0,
            finished: false,
        }
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for HashJoin {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        self.left.open(ctx)?;
        self.right.open(ctx)?;
        self.buckets.clear();
        while let Some(tuple) = self.right.next(ctx)? {
            let key = crate::exec::key_bytes(&tuple, self.right_key)?;
            self.buckets.entry(key).or_default().push(tuple);
        }
        self.right.close(ctx)?;
        self.current_left = None;
        self.candidates.clear();
        self.position = 0;
        self.finished = false;
        Ok(())
        // @stage 11 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 11 solution begin
        if self.finished {
            return Ok(None);
        }
        loop {
            if self.current_left.is_none() {
                match self.left.next(ctx)? {
                    Some(tuple) => {
                        let key = crate::exec::key_bytes(&tuple, self.left_key)?;
                        self.candidates = self.buckets.get(&key).cloned().unwrap_or_default();
                        self.position = 0;
                        self.current_left = Some(tuple);
                    }
                    None => {
                        self.finished = true;
                        return Ok(None);
                    }
                }
            }

            if self.position >= self.candidates.len() {
                self.current_left = None;
                self.candidates.clear();
                continue;
            }
            let right = &self.candidates[self.position];
            self.position += 1;
            let left = self.current_left.as_ref().expect("a left tuple is set");
            let tuple = crate::exec::joined(left, right);
            if crate::exec::predicate_holds(&self.predicate, &tuple)? {
                return Ok(Some(tuple));
            }
        }
        // @stage 11 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        self.left.close(ctx)?;
        self.right.close(ctx)?;
        self.buckets.clear();
        self.candidates.clear();
        self.current_left = None;
        self.finished = true;
        Ok(())
        // @stage 11 solution end
    }
}
