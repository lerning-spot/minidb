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
        Filter { child, predicate }
        // @stage 09 solution end
    }
}

// @stage 09
impl Executor for Filter {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 09 solution begin
        self.child.open(ctx)
        // @stage 09 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 09 solution begin
        while let Some(tuple) = self.child.next(ctx)? {
            match self
.predicate
.eval(&tuple, &crate::types::Schema::default())?
            {
                crate::types::Value::Boolean(true) => return Ok(Some(tuple)),
                crate::types::Value::Boolean(false) | crate::types::Value::Null => continue,
                other => {
                    return Err(crate::error::Error::Invalid(format!(
                        "a filter predicate returned {other:?}, not a boolean"
                    )));
                }
            }
        }
        Ok(None)
        // @stage 09 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 09 solution begin
        self.child.close(ctx)
        // @stage 09 solution end
    }
}
