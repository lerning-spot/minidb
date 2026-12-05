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
    let mut active: BTreeMap<TxnId, ActiveTxn> = BTreeMap::new();
    let mut dirty: BTreeMap<PageId, Lsn> = BTreeMap::new();
    let mut resume_after = None;

    if let Some(checkpoint) = checkpoint {
        let tables = tables_at(
            records,
            checkpoint.lsn,
            &checkpoint.active,
            &checkpoint.dirty,
        );
        active = tables.0;
        dirty = tables.1;
        resume_after = Some(checkpoint.lsn);
    }

    for entry in records {
        if resume_after.is_some_and(|lsn| entry.lsn <= lsn) {
            continue;
        }
        match &entry.record {
            LogRecord::Begin { txn,.. } => {
                active.insert(
                    *txn,
                    ActiveTxn {
                        txn: *txn,
                        last_lsn: entry.lsn,
                        state: TxnState::Active,
                    },
                );
            }
            LogRecord::Update { txn, page_id,.. } => {
                touch(&mut active, *txn, entry.lsn, TxnState::Active);
                dirty.entry(*page_id).or_insert(entry.lsn);
            }
            LogRecord::Commit { txn,.. } => {
                touch(&mut active, *txn, entry.lsn, TxnState::Committed);
            }
            LogRecord::Abort { txn,.. } => {
                touch(&mut active, *txn, entry.lsn, TxnState::Aborted);
            }
            LogRecord::End { txn,.. } => {
                active.remove(txn);
            }
            LogRecord::Clr { txn, page_id,.. } => {
                touch(&mut active, *txn, entry.lsn, TxnState::Active);
                dirty.entry(*page_id).or_insert(entry.lsn);
            }
            LogRecord::Checkpoint {
                active: checkpoint_active,
                dirty: checkpoint_dirty,
            } => {
                let tables = tables_at(records, entry.lsn, checkpoint_active, checkpoint_dirty);
                active = tables.0;
                dirty = tables.1;
            }
        }
    }

    Analysis {
        active: active.into_values().collect(),
        dirty: dirty
.into_iter()
.map(|(page_id, rec_lsn)| DirtyPage { page_id, rec_lsn })
.collect(),
    }
    // @stage 18 solution end
}

// @stage 18
/// Repeat history from the minimum recLSN, skipping pages whose page LSN is
/// already newer.
pub fn redo(source: &dyn PageSource, records: &[LogEntry], analysis: &Analysis) -> Result<()> {
    // @stage 18 solution begin
    let Some(start) = analysis.dirty.iter().map(|page| page.rec_lsn).min() else {
        return Ok(());
    };
    let dirty: BTreeSet<PageId> = analysis.dirty.iter().map(|page| page.page_id).collect();

    for entry in records.iter().filter(|entry| entry.lsn >= start) {
        let (page_id, after) = match &entry.record {
            LogRecord::Update { page_id, after,.. } | LogRecord::Clr { page_id, after,.. } => {
                (*page_id, after)
            }
            _ => continue,
        };
        if !dirty.contains(&page_id) {
            continue;
        }
        let mut page = source.read_page(page_id)?;
        let page_lsn = SlottedPage::from_bytes(page).page_lsn();
        if page_lsn >= entry.lsn {
            // The page already has this change (or a later one): redo is
            // idempotent.
            continue;
        }
        if after.len() != PAGE_SIZE {
            return Err(Error::Invalid(format!(
                "log record {} has a {}-byte before/after image, not {PAGE_SIZE}",
                entry.lsn,
                after.len()
            )));
        }
        page.copy_from_slice(after);
        let mut slotted = SlottedPage::from_bytes(page);
        slotted.set_page_lsn(entry.lsn);
        source.write_page(page_id, slotted.as_bytes())?;
    }
    Ok(())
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
    let by_lsn: BTreeMap<Lsn, &LogEntry> = records.iter().map(|entry| (entry.lsn, entry)).collect();
    let mut next: BTreeMap<TxnId, Lsn> = analysis
.active
.iter()
.filter(|txn| txn.state != TxnState::Committed)
.map(|txn| (txn.txn, txn.last_lsn))
.collect();
    let mut last: BTreeMap<TxnId, Lsn> = next.clone();
    let mut visited: BTreeSet<(TxnId, Lsn)> = BTreeSet::new();
    let mut clrs = Vec::new();

    while let Some((txn, lsn)) = next
.iter()
.filter(|(_, lsn)| **lsn > 0)
.max_by_key(|(txn, lsn)| (**lsn, **txn))
.map(|(txn, lsn)| (*txn, *lsn))
    {
        if !visited.insert((txn, lsn)) {
            // A malformed chain must not loop forever; stop at this
            // transaction.
            next.insert(txn, 0);
            continue;
        }

        let Some(entry) = by_lsn.get(&lsn) else {
            next.insert(txn, 0);
            continue;
        };

        let previous = match &entry.record {
            LogRecord::Begin { prev,.. }
            | LogRecord::Update { prev,.. }
            | LogRecord::Commit { prev,.. }
            | LogRecord::Abort { prev,.. }
            | LogRecord::End { prev,.. } => *prev,
            LogRecord::Clr { undo_next,.. } => *undo_next,
            LogRecord::Checkpoint {.. } => 0,
        };

        if let LogRecord::Update {
            txn: writer,
            page_id,
            before,
..
        } = &entry.record
        {
            if *writer == txn {
                if before.len() != PAGE_SIZE {
                    return Err(Error::Invalid(format!(
                        "log record {lsn} has a {}-byte before image, not {PAGE_SIZE}",
                        before.len()
                    )));
                }
                let prev = last.get(&txn).copied().unwrap_or(0);
                let clr = log.append(LogRecord::Clr {
                    txn,
                    prev,
                    undo_next: previous,
                    page_id: *page_id,
                    after: before.clone(),
                })?;
                // WAL: the CLR is durable before the page it undoes.
                log.flush(clr)?;
                let mut page: [u8; PAGE_SIZE] = before
.as_slice()
.try_into()
.map_err(|_| Error::Invalid("the before image is not one page".to_string()))?;
                let mut slotted = SlottedPage::from_bytes(page);
                slotted.set_page_lsn(clr);
                page = *slotted.as_bytes();
                source.write_page(*page_id, &page)?;
                clrs.push(clr);
                last.insert(txn, clr);
            }
        }

        next.insert(txn, previous);

        if previous == 0 {
            let prev = last.get(&txn).copied().unwrap_or(0);
            let end = log.append(LogRecord::End { txn, prev })?;
            log.flush(end)?;
            next.insert(txn, 0);
        }
    }

    Ok(clrs)
    // @stage 18 solution end
}

// @stage 18
/// Write a fuzzy checkpoint and return its LSN.
pub fn checkpoint(log: &LogManager, active: Vec<TxnId>, dirty: Vec<PageId>) -> Result<Lsn> {
    // @stage 18 solution begin
    // Fuzzy: the checkpoint records the two tables without stopping the
    // running transactions. Flushing the checkpoint makes it a recovery
    // starting point.
    let lsn = log.append(LogRecord::Checkpoint { active, dirty })?;
    log.flush(lsn)?;
    Ok(lsn)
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
