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
        BlockNestedLoopJoin {
            left,
            right,
            predicate,
            block_pages,
            block: Vec::new(),
            left_position: 0,
            current_right: None,
            right_ready: false,
            finished: false,
        }
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for BlockNestedLoopJoin {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        self.left.open(ctx)?;
        self.right.open(ctx)?;
        self.block.clear();
        self.left_position = 0;
        self.current_right = None;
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
            if self.block.is_empty() {
                // The block buffers `block_pages` outer tuples: this operator
                // sees tuples, not pages, so one tuple stands for one page.
                let block_size = self.block_pages.max(1);
                while self.block.len() < block_size {
                    match self.left.next(ctx)? {
                        Some(tuple) => self.block.push(tuple),
                        None => break,
                    }
                }
                if self.block.is_empty() {
                    self.finished = true;
                    return Ok(None);
                }
                self.left_position = 0;
                self.current_right = None;
                if !self.right_ready {
                    self.right.open(ctx)?;
                    self.right_ready = true;
                }
            }

            if self.current_right.is_none() {
                match self.right.next(ctx)? {
                    Some(tuple) => {
                        self.current_right = Some(tuple);
                        self.left_position = 0;
                    }
                    None => {
                        self.block.clear();
                        self.current_right = None;
                        self.right_ready = false;
                        continue;
                    }
                }
            }

            let right = self.current_right.as_ref().expect("a right tuple is set");
            while self.left_position < self.block.len() {
                let left = &self.block[self.left_position];
                self.left_position += 1;
                let tuple = crate::exec::joined(left, right);
                if crate::exec::predicate_holds(&self.predicate, &tuple)? {
                    return Ok(Some(tuple));
                }
            }
            self.current_right = None;
        }
        // @stage 11 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        self.left.close(ctx)?;
        self.right.close(ctx)?;
        self.block.clear();
        self.current_right = None;
        self.right_ready = false;
        self.finished = true;
        Ok(())
        // @stage 11 solution end
    }
}
