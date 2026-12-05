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
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }
}

// @stage 09
impl Executor for SeqScan {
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
            todo!("stage 13: rewrite a logical plan and choose an access path")
        // @stage 13 solution end
    }
}

// @stage 13
impl Executor for IndexScan {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 13 solution begin
            todo!("stage 13: rewrite a logical plan and choose an access path")
        // @stage 13 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 13 solution begin
            todo!("stage 13: rewrite a logical plan and choose an access path")
        // @stage 13 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 13 solution begin
            todo!("stage 13: rewrite a logical plan and choose an access path")
        // @stage 13 solution end
    }
}
