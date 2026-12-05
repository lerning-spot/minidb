//! Write-ahead logging: the log
//! record types, their LSNs and the in-memory log tail with a flushed LSN.
//! Stage 17 also makes the buffer pool honour the WAL rule through the page LSN
//! reserved in every page header.

use std::cell::{Cell, RefCell};

use crate::error::Result;
use crate::storage::page::PageId;
use crate::txn::TxnId;

// @stage 17
/// A log sequence number.
pub type Lsn = u64;

// @stage 17
/// One redo/undo record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogRecord {
    /// A transaction began.
    Begin {
        /// The transaction.
        txn: TxnId,
        /// The transaction's previous LSN.
        prev: Lsn,
    },
    /// A page changed.
    Update {
        /// The transaction.
        txn: TxnId,
        /// The transaction's previous LSN.
        prev: Lsn,
        /// The page that changed.
        page_id: PageId,
        /// The page's full image before the change.
        before: Vec<u8>,
        /// The page's full image after the change.
        after: Vec<u8>,
    },
    /// A transaction committed.
    Commit {
        /// The transaction.
        txn: TxnId,
        /// The transaction's previous LSN.
        prev: Lsn,
    },
    /// A transaction aborted.
    Abort {
        /// The transaction.
        txn: TxnId,
        /// The transaction's previous LSN.
        prev: Lsn,
    },
    /// A transaction ended (all its work is durable or undone).
    End {
        /// The transaction.
        txn: TxnId,
        /// The transaction's previous LSN.
        prev: Lsn,
    },
    /// A compensation log record written during undo.
    Clr {
        /// The transaction being undone.
        txn: TxnId,
        /// The transaction's previous LSN.
        prev: Lsn,
        /// The next record to undo.
        undo_next: Lsn,
        /// The page the undo changed.
        page_id: PageId,
        /// The bytes after the undo.
        after: Vec<u8>,
    },
    /// A (possibly fuzzy) checkpoint.
    Checkpoint {
        /// Transactions active at the checkpoint.
        active: Vec<TxnId>,
        /// Dirty pages at the checkpoint.
        dirty: Vec<PageId>,
    },
}

// @stage 17
/// A log record with its LSN.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// The record's LSN.
    pub lsn: Lsn,
    /// The record.
    pub record: LogRecord,
}

// @stage 17
/// The log tail and the flushed LSN.
pub struct LogManager {
    entries: RefCell<Vec<LogEntry>>,
    flushed: Cell<Lsn>,
    next_lsn: Cell<Lsn>,
}

// @stage 17
impl LogManager {
    /// An empty log, with no record flushed.
    pub fn new() -> Self {
        // @stage 17 solution begin
        LogManager {
            entries: RefCell::new(Vec::new()),
            flushed: Cell::new(0),
            next_lsn: Cell::new(1),
        }
        // @stage 17 solution end
    }

    /// Append a record and return its LSN.
    pub fn append(&self, record: LogRecord) -> Result<Lsn> {
        // @stage 17 solution begin
        let lsn = self.next_lsn.get();
        self.next_lsn.set(lsn + 1);
        self.entries.borrow_mut().push(LogEntry { lsn, record });
        Ok(lsn)
        // @stage 17 solution end
    }

    /// Flush the log through `upto`.
    pub fn flush(&self, upto: Lsn) -> Result<()> {
        // @stage 17 solution begin
        // The log tail is the whole log in this teaching crate, so "flush
        // through `upto`" means "make every appended record at or below
        // `upto` durable". An LSN past the tail (or 0) cannot advance it.
        let last = self.records().last().map_or(0, |entry| entry.lsn);
        let durable = upto.min(last);
        if durable > self.flushed.get() {
            self.flushed.set(durable);
        }
        Ok(())
        // @stage 17 solution end
    }

    /// The highest LSN that is durable.
    pub fn flushed_lsn(&self) -> Lsn {
        // @stage 17 solution begin
        self.flushed.get()
        // @stage 17 solution end
    }

    /// Every record in the log, in LSN order.
    pub fn records(&self) -> Vec<LogEntry> {
        // @stage 17 solution begin
        self.entries.borrow().clone()
        // @stage 17 solution end
    }

    /// One record by LSN.
    pub fn record(&self, lsn: Lsn) -> Option<LogEntry> {
        // @stage 17 solution begin
        // LSNs are assigned from 1 without gaps, so the entry is at index
        // `lsn - 1`. Check the stored LSN too, so a forged 0 is not found.
        let index = usize::try_from(lsn.checked_sub(1)?).ok()?;
        self.entries
.borrow()
.get(index)
.filter(|entry| entry.lsn == lsn)
.cloned()
        // @stage 17 solution end
    }
}

// @stage 17
impl Default for LogManager {
    fn default() -> Self {
        // @stage 17 solution begin
        LogManager::new()
        // @stage 17 solution end
    }
}
