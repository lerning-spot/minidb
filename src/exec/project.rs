//! The projection operator: evaluate expressions into a new tuple shape

use crate::error::Result;
use crate::exec::expr::Expr;
use crate::exec::{ExecCtx, Executor};
use crate::tuple::Tuple;
use crate::types::Schema;

// @stage 09
/// A projection over a child operator.
pub struct Project {
    child: Box<dyn Executor>,
    exprs: Vec<Expr>,
    schema: Schema,
}

// @stage 09
impl Project {
    /// Produce one output tuple per child tuple, with `schema` as its shape.
    pub fn new(child: Box<dyn Executor>, exprs: Vec<Expr>, schema: Schema) -> Self {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }
}

// @stage 09
impl Executor for Project {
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
