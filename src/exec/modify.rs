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
        Insert {
            table,
            child,
            inserted: 0,
            heap: None,
            schema: None,
        }
        // @stage 10 solution end
    }

    /// How many rows this operator has inserted.
    pub fn inserted(&self) -> usize {
        // @stage 10 solution begin
        self.inserted
        // @stage 10 solution end
    }
}

// @stage 10
impl Executor for Insert {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
        let info = ctx
.catalog()
.borrow()
.table_by_id(self.table)
.cloned()
.ok_or(Error::NotFound)?;
        let source: Rc<dyn PageSource> = ctx.pool().clone();
        self.heap = Some(HeapFile::open(source, info.root_page())?);
        self.schema = Some(info.schema().clone());
        self.inserted = 0;
        self.child.open(ctx)
        // @stage 10 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 10 solution begin
        let heap = self.heap.as_ref().ok_or(Error::NotFound)?;
        let schema = self.schema.as_ref().ok_or(Error::NotFound)?;
        while let Some(tuple) = self.child.next(ctx)? {
            let bytes = tuple.encode(schema)?;
            heap.insert(ctx.access(), &bytes)?;
            self.inserted += 1;
        }
        Ok(None)
        // @stage 10 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
        self.child.close(ctx)?;
        self.heap = None;
        self.schema = None;
        Ok(())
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
        Delete {
            table,
            child,
            deleted: 0,
            heap: None,
            schema: None,
        }
        // @stage 10 solution end
    }

    /// How many rows this operator has deleted.
    pub fn deleted(&self) -> usize {
        // @stage 10 solution begin
        self.deleted
        // @stage 10 solution end
    }
}

// @stage 10
impl Executor for Delete {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
        let info = ctx
.catalog()
.borrow()
.table_by_id(self.table)
.cloned()
.ok_or(Error::NotFound)?;
        let source: Rc<dyn PageSource> = ctx.pool().clone();
        self.heap = Some(HeapFile::open(source, info.root_page())?);
        self.schema = Some(info.schema().clone());
        self.deleted = 0;
        self.child.open(ctx)
        // @stage 10 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 10 solution begin
        let heap = self.heap.as_ref().ok_or(Error::NotFound)?;
        let schema = self.schema.as_ref().ok_or(Error::NotFound)?;
        while let Some(tuple) = self.child.next(ctx)? {
            let wanted = tuple.encode(schema)?;
            let mut target = None;
            for item in heap.scan(ctx.access())? {
                let (rid, bytes) = item?;
                if bytes == wanted {
                    target = Some(rid);
                    break;
                }
            }
            if let Some(rid) = target {
                if heap.delete(ctx.access(), rid)? {
                    self.deleted += 1;
                }
            }
        }
        Ok(None)
        // @stage 10 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 10 solution begin
        self.child.close(ctx)?;
        self.heap = None;
        self.schema = None;
        Ok(())
        // @stage 10 solution end
    }
}
