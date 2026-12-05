//! Sequential and index scans. Stage 13 adds [`IndexScan`] beside [`SeqScan`].

use std::rc::Rc;

use crate::catalog::TableId;
use crate::error::{Error, Result};
use crate::exec::{ExecCtx, Executor};
use crate::storage::disk::PageSource;
use crate::storage::heap::{HeapFile, HeapScan};
use crate::storage::page::RecordId;
use crate::tuple::Tuple;
use crate::types::Schema;

// @stage 09
/// A full heap scan, started at `open`.
pub struct SeqScan {
    table: TableId,
    heap: Option<HeapFile>,
    scan: Option<HeapScan>,
    schema: Option<Schema>,
    done: bool,
}

// @stage 09
impl SeqScan {
    /// Scan `table`.
    pub fn new(table: TableId) -> Self {
        // @stage 09 solution begin
        SeqScan {
            table,
            heap: None,
            scan: None,
            schema: None,
            done: false,
        }
        // @stage 09 solution end
    }
}

// @stage 09
impl Executor for SeqScan {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 09 solution begin
        let info = ctx
.catalog()
.borrow()
.table_by_id(self.table)
.cloned()
.ok_or(Error::NotFound)?;
        let source: Rc<dyn PageSource> = ctx.pool().clone();
        let heap = HeapFile::open(source, info.root_page())?;
        self.scan = Some(heap.scan(ctx.access())?);
        self.schema = Some(info.schema().clone());
        self.heap = Some(heap);
        self.done = false;
        Ok(())
        // @stage 09 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 09 solution begin
        let _ = ctx;
        if self.done {
            return Ok(None);
        }
        let schema = self.schema.as_ref().ok_or(Error::NotFound)?;
        let Some(scan) = self.scan.as_mut() else {
            return Ok(None);
        };
        match scan.next() {
            Some(Ok((_, bytes))) => Ok(Some(Tuple::decode(schema, &bytes)?)),
            Some(Err(error)) => {
                self.done = true;
                Err(error)
            }
            None => {
                self.done = true;
                Ok(None)
            }
        }
        // @stage 09 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 09 solution begin
        let _ = ctx;
        self.scan = None;
        self.heap = None;
        self.schema = None;
        self.done = true;
        Ok(())
        // @stage 09 solution end
    }
}

// @stage 13
/// A range scan through an index on one table.
pub struct IndexScan {
    table: TableId,
    index_name: String,
    start: Option<Vec<u8>>,
    end: Option<Vec<u8>>,
    rows: Vec<(Vec<u8>, RecordId)>,
    position: usize,
    heap: Option<HeapFile>,
    schema: Option<Schema>,
}

// @stage 13
impl IndexScan {
    /// Scan `table` through the index named `index_name`.
    pub fn new(
        table: TableId,
        index_name: &str,
        start: Option<Vec<u8>>,
        end: Option<Vec<u8>>,
    ) -> Self {
        // @stage 13 solution begin
        IndexScan {
            table,
            index_name: index_name.to_string(),
            start,
            end,
            rows: Vec::new(),
            position: 0,
            heap: None,
            schema: None,
        }
        // @stage 13 solution end
    }
}

// @stage 13
impl Executor for IndexScan {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 13 solution begin
        use crate::index::btree::tree::BTree;

        let info = ctx
.catalog()
.borrow()
.table_by_id(self.table)
.cloned()
.ok_or(Error::NotFound)?;
        let index = ctx
.catalog()
.borrow()
.index(self.table, &self.index_name)
.cloned()
.ok_or(Error::NotFound)?;
        // An index scan is an ordered scan: the catalog stores the root page,
        // and the B+ tree is the ordered index that can answer a range.
        let tree = BTree::open(ctx.pool().clone(), index.root_page)?;
        self.rows = tree.range(self.start.as_deref(), self.end.as_deref())?;
        self.position = 0;
        self.heap = Some(HeapFile::open(ctx.pool().clone(), info.root_page())?);
        self.schema = Some(info.schema().clone());
        Ok(())
        // @stage 13 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 13 solution begin
        let _ = ctx;
        let Some((_, rid)) = self.rows.get(self.position).cloned() else {
            return Ok(None);
        };
        self.position += 1;
        let heap = self.heap.as_ref().ok_or(Error::NotFound)?;
        let schema = self.schema.as_ref().ok_or(Error::NotFound)?;
        let bytes = heap.get(ctx.access(), rid)?;
        Ok(Some(Tuple::decode(schema, &bytes)?))
        // @stage 13 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 13 solution begin
        let _ = ctx;
        self.rows.clear();
        self.position = 0;
        self.heap = None;
        self.schema = None;
        Ok(())
        // @stage 13 solution end
    }
}
