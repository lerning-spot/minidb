//! The filter operator: drop tuples whose predicate is not true

use crate::error::Result;
use crate::exec::expr::Expr;
use crate::exec::{ExecCtx, Executor};
use crate::tuple::Tuple;

// @stage 09
/// A filter over a child operator.
pub struct Filter {
    child: Box<dyn Executor>,
    predicate: Expr,
}

// @stage 09
impl Filter {
    /// Keep only the child's tuples that satisfy `predicate`.
    pub fn new(child: Box<dyn Executor>, predicate: Expr) -> Self {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }
}

// @stage 09
impl Executor for Filter {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }
}
