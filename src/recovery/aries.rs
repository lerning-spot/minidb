//! ARIES: analysis, redo, undo with CLRs, and fuzzy checkpoints
//!
//! The log records carry a full before/after image of the page they change.
//! That keeps the teaching model small: redo copies the after image and undo
//! copies the before image, and the page LSN in the header says whether that
//! image is already on disk. Recovery is restartable because every undo step
//! writes a CLR first and flushes it before it writes the page.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::recovery::log::{LogEntry, LogManager, LogRecord, Lsn};
use crate::storage::disk::PageSource;
use crate::storage::page::{PageId, SlottedPage, PAGE_SIZE};
use crate::txn::{TxnId, TxnState};

// @stage 18
/// One entry of the active-transaction table rebuilt by analysis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveTxn {
    /// The transaction.
    pub txn: TxnId,
    /// Its last log record.
    pub last_lsn: Lsn,
    /// Whether it committed or is still a loser.
    pub state: TxnState,
}

// @stage 18
/// One entry of the dirty-page table rebuilt by analysis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirtyPage {
    /// The page.
    pub page_id: PageId,
    /// The first LSN that dirtied it since it was last written.
    pub rec_lsn: Lsn,
}

// @stage 18
/// The two tables analysis rebuilds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Analysis {
    /// Transactions without an `End`, with committed ones marked.
    pub active: Vec<ActiveTxn>,
    /// Pages that may be dirty on disk.
    pub dirty: Vec<DirtyPage>,
}

// @stage 18
/// A checkpoint record's contents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checkpoint {
    /// The checkpoint's LSN.
    pub lsn: Lsn,
    /// Transactions active at the checkpoint.
    pub active: Vec<TxnId>,
    /// Dirty pages at the checkpoint.
    pub dirty: Vec<PageId>,
}

// @stage 18
/// Rebuild the active-transaction and dirty-page tables from the last
/// checkpoint.
///
/// A checkpoint record stores only the active transactions and the dirty page
/// ids, not each page's recLSN. Analysis therefore recovers a listed page's
/// recLSN from the first update or CLR for that page at or before the
/// checkpoint. If the page has no such record in the available log, the
/// checkpoint's own LSN is the safe fallback.
pub fn analysis(records: &[LogEntry], checkpoint: Option<&Checkpoint>) -> Analysis {
    // @stage 18 solution begin
        todo!("stage 18: analyse, redo and undo with ARIES")
    // @stage 18 solution end
}

// @stage 18
/// Repeat history from the minimum recLSN, skipping pages whose page LSN is
/// already newer.
pub fn redo(source: &dyn PageSource, records: &[LogEntry], analysis: &Analysis) -> Result<()> {
    // @stage 18 solution begin
        todo!("stage 18: analyse, redo and undo with ARIES")
    // @stage 18 solution end
}

// @stage 18
/// Undo the losers backwards, writing a CLR for each undo step.
///
/// Records written here are flushed before the page they describe, so a crash
/// in the middle of undo leaves a CLR that the next redo can replay and an
/// `undo_next` that skips the update already undone.
pub fn undo(
    source: &dyn PageSource,
    records: &[LogEntry],
    analysis: &Analysis,
    log: &LogManager,
) -> Result<Vec<Lsn>> {
    // @stage 18 solution begin
        todo!("stage 18: analyse, redo and undo with ARIES")
    // @stage 18 solution end
}

// @stage 18
/// Write a fuzzy checkpoint and return its LSN.
pub fn checkpoint(log: &LogManager, active: Vec<TxnId>, dirty: Vec<PageId>) -> Result<Lsn> {
    // @stage 18 solution begin
        todo!("stage 18: analyse, redo and undo with ARIES")
    // @stage 18 solution end
}

/// The transaction a record belongs to, if it belongs to one.
fn record_txn(record: &LogRecord) -> Option<TxnId> {
    match record {
        LogRecord::Begin { txn,.. }
        | LogRecord::Update { txn,.. }
        | LogRecord::Commit { txn,.. }
        | LogRecord::Abort { txn,.. }
        | LogRecord::End { txn,.. }
        | LogRecord::Clr { txn,.. } => Some(*txn),
        LogRecord::Checkpoint {.. } => None,
    }
}

/// Update a transaction's last LSN, inserting it if the log started before the
/// table saw its `Begin` (for example a hand-built test log).
fn touch(active: &mut BTreeMap<TxnId, ActiveTxn>, txn: TxnId, lsn: Lsn, state: TxnState) {
    active
.entry(txn)
.and_modify(|entry| {
            entry.last_lsn = lsn;
            entry.state = state;
        })
.or_insert(ActiveTxn {
            txn,
            last_lsn: lsn,
            state,
        });
}

/// The two tables as they stood at `lsn`, given a checkpoint's active and
/// dirty lists.
fn tables_at(
    records: &[LogEntry],
    lsn: Lsn,
    active: &[TxnId],
    dirty: &[PageId],
) -> (BTreeMap<TxnId, ActiveTxn>, BTreeMap<PageId, Lsn>) {
    // The checkpoint stores the active set but not every transaction's last
    // LSN, so recover each last LSN from the records it wrote before the
    // checkpoint. Without this, undo from a checkpoint would start at the
    // checkpoint record and miss the updates that still need undoing.
    let mut found: BTreeMap<TxnId, (Lsn, Option<TxnState>)> = active
.iter()
.map(|txn| (*txn, (lsn, Some(TxnState::Active))))
.collect();
    for entry in records.iter().filter(|entry| entry.lsn <= lsn) {
        let Some(txn) = record_txn(&entry.record) else {
            continue;
        };
        let Some(slot) = found.get_mut(&txn) else {
            continue;
        };
        slot.0 = entry.lsn;
        slot.1 = match entry.record {
            LogRecord::Commit {.. } => Some(TxnState::Committed),
            LogRecord::Abort {.. } => Some(TxnState::Aborted),
            LogRecord::End {.. } => None,
            _ => Some(TxnState::Active),
        };
    }
    let active = found
.into_iter()
.filter_map(|(txn, (last_lsn, state))| {
            state.map(|state| {
                (
                    txn,
                    ActiveTxn {
                        txn,
                        last_lsn,
                        state,
                    },
                )
            })
        })
.collect();
    let dirty = dirty
.iter()
.map(|page_id| {
            let rec_lsn = records
.iter()
.filter(|entry| entry.lsn <= lsn)
.find_map(|entry| match &entry.record {
                    LogRecord::Update {
                        page_id: changed,..
                    }
                    | LogRecord::Clr {
                        page_id: changed,..
                    } if changed == page_id => Some(entry.lsn),
                    _ => None,
                })
.unwrap_or(lsn);
            (*page_id, rec_lsn)
        })
.collect();
    (active, dirty)
}
