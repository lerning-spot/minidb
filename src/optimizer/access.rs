//! Access-path choice: a sequential
//! scan or an index scan, by estimated pages.

use crate::catalog::TableInfo;
use crate::exec::expr::{BinaryOp, Expr};
use crate::optimizer::stats::TableStats;
use crate::types::Value;

// @stage 13
/// The access path chosen for one table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessKind {
    /// Read every heap page.
    SeqScan,
    /// Read the index entries and fetch their rows.
    IndexScan {
        /// The chosen index.
        index: String,
    },
}

// @stage 13
/// A chosen access path with its estimated page I/O.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessPath {
    /// The kind of scan.
    pub kind: AccessKind,
    /// Estimated pages read.
    pub estimated_pages: f64,
}

// @stage 13
/// Choose a scan for `table` given a predicate and its statistics.
pub fn choose_access_path(table: &TableInfo, predicate: &Expr, stats: &TableStats) -> AccessPath {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

/// One usable predicate term: a column compared with a literal.
pub(crate) struct Sargable<'a> {
    pub(crate) column: usize,
    pub(crate) op: BinaryOp,
    pub(crate) value: &'a Value,
}

/// Find the first sargable equality or range term in a conjunction.
pub(crate) fn sargable(predicate: &Expr) -> Option<Sargable<'_>> {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

fn reverse(op: BinaryOp) -> BinaryOp {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}

/// The inclusive lower and upper bound a range term implies.
fn bounds(op: BinaryOp, value: &Value) -> (Option<&Value>, Option<&Value>) {
    // @stage 13 solution begin
        todo!("stage 13: rewrite a logical plan and choose an access path")
    // @stage 13 solution end
}
