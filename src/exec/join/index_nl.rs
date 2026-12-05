//! Index nested-loop join: probe an index per outer tuple

use std::rc::Rc;

use crate::catalog::TableId;
use crate::error::{Error, Result};
use crate::exec::expr::Expr;
use crate::exec::{ExecCtx, Executor};
use crate::index::Index;
use crate::storage::disk::PageSource;
use crate::storage::heap::HeapFile;
use crate::storage::page::RecordId;
use crate::tuple::Tuple;
use crate::types::Schema;

// @stage 11
/// For each left tuple, look the join key up in an index on the right table.
pub struct IndexNestedLoopJoin {
    left: Box<dyn Executor>,
    index: Box<dyn Index>,
    right_table: TableId,
    left_key: usize,
    predicate: Expr,
    heap: Option<HeapFile>,
    schema: Option<Schema>,
    current_left: Option<Tuple>,
    rids: Vec<RecordId>,
    position: usize,
    finished: bool,
}

// @stage 11
impl IndexNestedLoopJoin {
    /// Probe `index` (on `right_table`) with column `left_key` of each left
    /// tuple.
    pub fn new(
        left: Box<dyn Executor>,
        index: Box<dyn Index>,
        right_table: TableId,
        left_key: usize,
        predicate: Expr,
    ) -> Self {
        // @stage 11 solution begin
        IndexNestedLoopJoin {
            left,
            index,
            right_table,
            left_key,
            predicate,
            heap: None,
            schema: None,
            current_left: None,
            rids: Vec::new(),
            position: 0,
            finished: false,
        }
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for IndexNestedLoopJoin {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        let info = ctx
.catalog()
.borrow()
.table_by_id(self.right_table)
.cloned()
.ok_or(Error::NotFound)?;
        let source: Rc<dyn PageSource> = ctx.pool().clone();
        self.heap = Some(HeapFile::open(source, info.root_page())?);
        self.schema = Some(info.schema().clone());
        self.left.open(ctx)?;
        self.current_left = None;
        self.rids.clear();
        self.position = 0;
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
                        let key = crate::exec::index_key_bytes(&tuple, self.left_key)?;
                        self.rids = self.index.get(&key)?;
                        self.position = 0;
                        self.current_left = Some(tuple);
                    }
                    None => {
                        self.finished = true;
                        return Ok(None);
                    }
                }
            }

            if self.position >= self.rids.len() {
                self.current_left = None;
                self.rids.clear();
                continue;
            }
            let rid = self.rids[self.position];
            self.position += 1;
            let bytes = self
.heap
.as_ref()
.ok_or(Error::NotFound)?
.get(ctx.access(), rid)?;
            let schema = self.schema.as_ref().ok_or(Error::NotFound)?;
            let right = Tuple::decode(schema, &bytes)?;
            let left = self.current_left.as_ref().expect("a left tuple is set");
            let tuple = crate::exec::joined(left, &right);
            if crate::exec::predicate_holds(&self.predicate, &tuple)? {
                return Ok(Some(tuple));
            }
        }
        // @stage 11 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
        self.left.close(ctx)?;
        self.heap = None;
        self.schema = None;
        self.current_left = None;
        self.rids.clear();
        self.finished = true;
        Ok(())
        // @stage 11 solution end
    }
}
