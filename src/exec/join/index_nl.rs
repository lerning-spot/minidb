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
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }
}

// @stage 11
impl Executor for IndexNestedLoopJoin {
    fn open(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }

    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>> {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }

    fn close(&mut self, ctx: &ExecCtx) -> Result<()> {
        // @stage 11 solution begin
            todo!("stage 11: join two inputs with five algorithms")
        // @stage 11 solution end
    }
}
