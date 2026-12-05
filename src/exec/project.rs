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
        Project {
            child,
            exprs,
            schema,
        }
        // @stage 09 solution end
    }
}

// @stage 09
impl Executor for Project {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 09 solution begin
        self.child.open(ctx)
        // @stage 09 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 09 solution begin
        let Some(tuple) = self.child.next(ctx)? else {
            return Ok(None);
        };
        let mut values = Vec::with_capacity(self.exprs.len());
        for expr in &self.exprs {
            values.push(expr.eval(&tuple, &self.schema)?);
        }
        Ok(Some(Tuple::new(values)))
        // @stage 09 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 09 solution begin
        self.child.close(ctx)
        // @stage 09 solution end
    }
}
