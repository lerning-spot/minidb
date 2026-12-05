//! Insert and delete operators.

use std::rc::Rc;

use crate::catalog::TableId;
use crate::error::{Error, Result};
use crate::exec::{ExecCtx, Executor};
use crate::storage::disk::PageSource;
use crate::storage::heap::HeapFile;
use crate::tuple::Tuple;
use crate::types::Schema;

// @stage 10
/// Insert every child tuple into a table.
pub struct Insert {
    table: TableId,
    child: Box<dyn Executor>,
    inserted: usize,
    heap: Option<HeapFile>,
    schema: Option<Schema>,
}

// @stage 10
impl Insert {
    /// Insert the child's tuples into `table`.
    pub fn new(table: TableId, child: Box<dyn Executor>) -> Self {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    /// How many rows this operator has inserted.
    pub fn inserted(&self) -> usize {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }
}

// @stage 10
impl Executor for Insert {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }
}

// @stage 10
/// Delete every child tuple from a table.
pub struct Delete {
    table: TableId,
    child: Box<dyn Executor>,
    deleted: usize,
    heap: Option<HeapFile>,
    schema: Option<Schema>,
}

// @stage 10
impl Delete {
    /// Delete the child's tuples from `table`.
    pub fn new(table: TableId, child: Box<dyn Executor>) -> Self {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    /// How many rows this operator has deleted.
    pub fn deleted(&self) -> usize {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }
}

// @stage 10
impl Executor for Delete {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
            todo!("stage 10: external-sort and hash-aggregate a stream")
        // @stage 10 solution end
    }
}
