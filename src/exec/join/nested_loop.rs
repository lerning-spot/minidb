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
        NestedLoopJoin {
            left,
            right,
            predicate,
            current_left: None,
            right_ready: false,
            finished: false,
        }
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for NestedLoopJoin {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        self.left.open(ctx)?;
        self.right.open(ctx)?;
        self.current_left = None;
        self.right_ready = true;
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
                        self.current_left = Some(tuple);
                        if !self.right_ready {
                            self.right.open(ctx)?;
                            self.right_ready = true;
                        }
                    }
                    None => {
                        self.finished = true;
                        return Ok(None);
                    }
                }
            }

            let left = self.current_left.as_ref().expect("a left tuple is set");
            match self.right.next(ctx)? {
                Some(right) => {
                    let tuple = crate::exec::joined(left, &right);
                    if crate::exec::predicate_holds(&self.predicate, &tuple)? {
                        return Ok(Some(tuple));
                    }
                }
                None => {
                    self.current_left = None;
                    self.right_ready = false;
                }
            }
        }
        // @stage 11 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        self.left.close(ctx)?;
        self.right.close(ctx)?;
        self.current_left = None;
        self.right_ready = false;
        self.finished = true;
        Ok(())
        // @stage 11 solution end
    }
}
