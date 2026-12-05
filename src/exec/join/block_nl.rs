//! Block nested-loop join: buffer a block of the outer input, then scan the
//! inner input once per block.
//!
//! The operator receives tuples, not pages, so `block_pages` bounds the number
//! of outer tuples buffered; the stage tests give one tuple per page.

use crate::error::Result;
use crate::exec::expr::Expr;
use crate::exec::{ExecCtx, Executor};
use crate::tuple::Tuple;

// @stage 11
/// A nested-loop join that buffers `block_pages` of the outer input.
pub struct BlockNestedLoopJoin {
    left: Box<dyn Executor>,
    right: Box<dyn Executor>,
    predicate: Expr,
    block_pages: usize,
    block: Vec<Tuple>,
    left_position: usize,
    current_right: Option<Tuple>,
    right_ready: bool,
    finished: bool,
}

// @stage 11
impl BlockNestedLoopJoin {
    /// Join `left` and `right`, buffering `block_pages` outer pages.
    pub fn new(
        left: Box<dyn Executor>,
        right: Box<dyn Executor>,
        predicate: Expr,
        block_pages: usize,
    ) -> Self {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for BlockNestedLoopJoin {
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
