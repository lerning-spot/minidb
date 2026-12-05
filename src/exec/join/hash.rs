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
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for HashJoin {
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
