//! Tuple-at-a-time nested-loop join.

use crate::error::Result;
use crate::exec::expr::Expr;
use crate::exec::{ExecCtx, Executor};
use crate::tuple::Tuple;

// @stage 11
/// For each left tuple, scan the whole right input.
pub struct NestedLoopJoin {
    left: Box<dyn Executor>,
    right: Box<dyn Executor>,
    predicate: Expr,
    current_left: Option<Tuple>,
    right_ready: bool,
    finished: bool,
}

// @stage 11
impl NestedLoopJoin {
    /// Join `left` and `right`, keeping pairs that satisfy `predicate`.
    pub fn new(left: Box<dyn Executor>, right: Box<dyn Executor>, predicate: Expr) -> Self {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for NestedLoopJoin {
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
