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
    let seq_pages = stats.pages.max(1) as f64;
    let Some(term) = sargable(predicate) else {
        return AccessPath {
            kind: AccessKind::SeqScan,
            estimated_pages: seq_pages,
        };
    };
    let Some(index) = table
.indexes()
.iter()
.find(|index| index.column == term.column)
    else {
        return AccessPath {
            kind: AccessKind::SeqScan,
            estimated_pages: seq_pages,
        };
    };

    let matched_rows = match term.op {
        BinaryOp::Eq => stats.estimate_eq(term.column, term.value),
        _ => {
            let (low, high) = bounds(term.op, term.value);
            stats
.columns
.get(term.column)
.map(|column| column.histogram.estimate_range(low, high) * stats.rows as f64)
.unwrap_or(0.0)
        }
    };
    // A B+ tree walk reads one path of index pages; an unclustered index then
    // fetches one heap page per matching row. One index page is the planning
    // constant the lesson states.
    let index_pages = 1.0 + matched_rows.max(0.0);
    if index_pages < seq_pages {
        AccessPath {
            kind: AccessKind::IndexScan {
                index: index.name.clone(),
            },
            estimated_pages: index_pages,
        }
    } else {
        AccessPath {
            kind: AccessKind::SeqScan,
            estimated_pages: seq_pages,
        }
    }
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
    match predicate {
        Expr::Binary {
            left,
            op: op @ (BinaryOp::Eq | BinaryOp::Lt | BinaryOp::LtEq | BinaryOp::Gt | BinaryOp::GtEq),
            right,
        } => match (left.as_ref(), right.as_ref()) {
            (Expr::Column(column), Expr::Literal(value)) => Some(Sargable {
                column: *column,
                op: *op,
                value,
            }),
            (Expr::Literal(value), Expr::Column(column)) => Some(Sargable {
                column: *column,
                op: reverse(*op),
                value,
            }),
            _ => None,
        },
        Expr::Binary {
            left,
            op: BinaryOp::And,
            right,
        } => sargable(left).or_else(|| sargable(right)),
        _ => None,
    }
    // @stage 13 solution end
}

fn reverse(op: BinaryOp) -> BinaryOp {
    // @stage 13 solution begin
    match op {
        BinaryOp::Lt => BinaryOp::Gt,
        BinaryOp::LtEq => BinaryOp::GtEq,
        BinaryOp::Gt => BinaryOp::Lt,
        BinaryOp::GtEq => BinaryOp::LtEq,
        other => other,
    }
    // @stage 13 solution end
}

/// The inclusive lower and upper bound a range term implies.
fn bounds(op: BinaryOp, value: &Value) -> (Option<&Value>, Option<&Value>) {
    // @stage 13 solution begin
    match op {
        BinaryOp::Lt | BinaryOp::LtEq => (None, Some(value)),
        BinaryOp::Gt | BinaryOp::GtEq => (Some(value), None),
        BinaryOp::Eq => (Some(value), Some(value)),
        _ => (None, None),
    }
    // @stage 13 solution end
}
