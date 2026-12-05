//! Stage 18: ARIES analysis, redo and undo.

#![allow(clippy::type_complexity)]

mod common;

use std::cell::Cell;
use std::rc::Rc;

use minidb::recovery::aries::{
    analysis, checkpoint, redo, undo, ActiveTxn, Analysis, Checkpoint, DirtyPage,
};
use minidb::recovery::log::{LogEntry, LogManager, LogRecord, Lsn};
use minidb::storage::disk::{DiskManager, PageSource};
use minidb::storage::page::{PageId, SlottedPage, PAGE_SIZE};
use minidb::{Error, Result, TxnId, TxnState};

fn active() -> ActiveTxn {
    ActiveTxn {
        txn: 1 as TxnId,
        last_lsn: 1,
        state: TxnState::Active,
    }
}

fn dirty() -> DirtyPage {
    DirtyPage {
        page_id: PageId(0),
        rec_lsn: 1,
    }
}

#[test]
fn stage_18_aries_surface_is_pinned() {
    let _: fn(&[LogEntry], Option<&Checkpoint>) -> Analysis = analysis;
    let _: fn(&dyn PageSource, &[LogEntry], &Analysis) -> Result<()> = redo;
    let _: fn(&dyn PageSource, &[LogEntry], &Analysis, &LogManager) -> Result<Vec<Lsn>> = undo;
    let _: fn(&LogManager, Vec<TxnId>, Vec<PageId>) -> Result<Lsn> = checkpoint;

    let _ = active();
    let _ = dirty();
}

/// A page image whose byte 8 and last byte both carry `marker`.
fn image(marker: u8) -> [u8; PAGE_SIZE] {
    let mut page = [0u8; PAGE_SIZE];
    page[8] = marker;
    page[PAGE_SIZE - 1] = marker;
    page
}

fn marker(page: &[u8; PAGE_SIZE]) -> u8 {
    page[8]
}

fn update(
    txn: TxnId,
    prev: Lsn,
    page_id: PageId,
    before: [u8; PAGE_SIZE],
    after: [u8; PAGE_SIZE],
) -> LogRecord {
    LogRecord::Update {
        txn,
        prev,
        page_id,
        before: before.to_vec(),
        after: after.to_vec(),
    }
}

/// The worked example lesson 18 draws:
///
/// | LSN | Record |
/// | ---: | --- |
/// | 1 | begin T1 |
/// | 2 | T1 writes P1: 10 → 20 |
/// | 3 | begin T2 |
/// | 4 | T2 writes P2: 30 → 40 |
/// | 5 | commit T2 |
/// | 6 | T1 writes P1: 20 → 60 |
/// | 7 | begin T3 |
/// | 8 | T3 writes P3: 50 → 70 |
/// | 9 | end T2 |
///
/// T1 and T3 are the losers; T2 committed. The minimum recLSN is 2, so redo
/// repeats history from LSN 2.
fn seed_log() -> (LogManager, Rc<DiskManager>, common::Fixture) {
    let fixture = common::Fixture::new("stage-18-aries");
    let disk = fixture.disk();
    for (index, marker_value) in [10u8, 30, 50].into_iter().enumerate() {
        let page = disk.allocate().expect("allocate a page");
        assert_eq!(page, PageId(index as u32));
        disk.write_page(page, &image(marker_value))
.expect("seed a page");
    }

    let log = LogManager::new();
    let begin1 = log.append(LogRecord::Begin { txn: 1, prev: 0 }).unwrap();
    let update2 = log
.append(update(1, begin1, PageId(0), image(10), image(20)))
.unwrap();
    let begin3 = log.append(LogRecord::Begin { txn: 2, prev: 0 }).unwrap();
    let update4 = log
.append(update(2, begin3, PageId(1), image(30), image(40)))
.unwrap();
    let commit5 = log
.append(LogRecord::Commit {
            txn: 2,
            prev: update4,
        })
.unwrap();
    let update6 = log
.append(update(1, update2, PageId(0), image(20), image(60)))
.unwrap();
    let begin7 = log.append(LogRecord::Begin { txn: 3, prev: 0 }).unwrap();
    let update8 = log
.append(update(3, begin7, PageId(2), image(50), image(70)))
.unwrap();
    log.append(LogRecord::End {
        txn: 2,
        prev: commit5,
    })
.unwrap();
    assert_eq!(
        (begin1, update2, begin3, update4, update6, begin7, update8),
        (1, 2, 3, 4, 6, 7, 8)
    );
    (log, disk, fixture)
}

fn recover(fixture: &common::Fixture, log: &LogManager) -> Result<Vec<Lsn>> {
    let disk = fixture.disk();
    let records = log.records();
    let analysis = analysis(&records, None);
    redo(&*disk, &records, &analysis)?;
    undo(&*disk, &records, &analysis, log)
}

fn markers(fixture: &common::Fixture) -> Vec<u8> {
    let disk = fixture.disk();
    (0..disk.page_count().expect("page count"))
.map(|index| marker(&disk.read_page(PageId(index)).expect("read a page")))
.collect()
}

#[test]
fn analysis_rebuilds_the_losers_and_the_minimum_reclsn() {
    let (log, _disk, _fixture) = seed_log();
    let analysis = analysis(&log.records(), None);

    assert_eq!(
        analysis.active,
        vec![
            ActiveTxn {
                txn: 1,
                last_lsn: 6,
                state: TxnState::Active,
            },
            ActiveTxn {
                txn: 3,
                last_lsn: 8,
                state: TxnState::Active,
            },
        ],
        "T2 ended at LSN 9; T1 and T3 are the losers"
    );
    assert_eq!(
        analysis.dirty,
        vec![
            DirtyPage {
                page_id: PageId(0),
                rec_lsn: 2,
            },
            DirtyPage {
                page_id: PageId(1),
                rec_lsn: 4,
            },
            DirtyPage {
                page_id: PageId(2),
                rec_lsn: 8,
            },
        ]
    );
    assert_eq!(
        analysis.dirty.iter().map(|page| page.rec_lsn).min(),
        Some(2),
        "redo starts at the minimum recLSN, exactly as the lesson table says"
    );
}

#[test]
fn redo_repeats_history_and_skips_a_page_that_is_already_newer() {
    let (log, disk, _fixture) = seed_log();
    let records = log.records();
    let analysis = analysis(&records, None);
    redo(&*disk, &records, &analysis).expect("redo");

    assert_eq!(markers(&_fixture), vec![60, 40, 70]);
    let page0 = disk.read_page(PageId(0)).expect("read P1");
    assert_eq!(SlottedPage::from_bytes(page0).page_lsn(), 6);
    let page2 = disk.read_page(PageId(2)).expect("read P3");
    assert_eq!(SlottedPage::from_bytes(page2).page_lsn(), 8);
}

#[test]
fn undo_writes_a_clr_per_step_and_restarts_from_the_clr() {
    let (log, _disk, fixture) = seed_log();
    let disk = fixture.disk();
    let records = log.records();
    let analysis = analysis(&records, None);
    redo(&*disk, &records, &analysis).expect("redo");
    let clrs = undo(&*disk, &records, &analysis, &log).expect("undo");

    assert_eq!(clrs, vec![10, 12, 13]);
    assert_eq!(
        markers(&fixture),
        vec![10, 40, 50],
        "P1 is back to 10, committed T2 keeps 40, P3 is back to 50"
    );
    let after = log.records();
    assert_eq!(after.len(), 14);
    assert_eq!(
        after[9].record,
        LogRecord::Clr {
            txn: 3,
            prev: 8,
            undo_next: 7,
            page_id: PageId(2),
            after: image(50).to_vec(),
        }
    );
    assert_eq!(
        after[10].record,
        LogRecord::End { txn: 3, prev: 10 },
        "the loser ends only after its chain is undone"
    );
    assert_eq!(
        after[11].record,
        LogRecord::Clr {
            txn: 1,
            prev: 6,
            undo_next: 2,
            page_id: PageId(0),
            after: image(20).to_vec(),
        },
        "CLR 12's prev is T1's last record, update 6"
    );
    assert_eq!(
        after[12].record,
        LogRecord::Clr {
            txn: 1,
            prev: 12,
            undo_next: 1,
            page_id: PageId(0),
            after: image(10).to_vec(),
        },
        "CLR 13's prev is CLR 12, the transaction's previous record"
    );
    assert_eq!(
        after[13].record,
        LogRecord::End { txn: 1, prev: 13 },
        "T1 ends at 14 after CLR 13"
    );
}

#[test]
fn recovery_is_idempotent() {
    let (log, _disk, fixture) = seed_log();
    let first = recover(&fixture, &log).expect("first recovery");
    let records_after_first = log.records();
    let markers_after_first = markers(&fixture);
    let second = recover(&fixture, &log).expect("second recovery");

    assert_eq!(first, vec![10, 12, 13]);
    assert!(second.is_empty(), "no loser is left to undo");
    assert_eq!(log.records(), records_after_first);
    assert_eq!(markers(&fixture), markers_after_first);
}

#[test]
fn a_checkpoint_keeps_the_reclsn_of_a_page_dirtied_before_it() {
    let (log, _disk, fixture) = seed_log();
    let lsn = checkpoint(&log, vec![1], vec![PageId(0)]).expect("checkpoint");
    assert_eq!(lsn, 10);
    assert_eq!(log.flushed_lsn(), lsn);
    assert_eq!(
        log.record(lsn).map(|entry| entry.record),
        Some(LogRecord::Checkpoint {
            active: vec![1],
            dirty: vec![PageId(0)],
        })
    );
    // T1 writes P1 once more after the checkpoint.
    log.append(update(1, 6, PageId(0), image(60), image(80)))
.expect("append after the checkpoint");

    let record = Checkpoint {
        lsn,
        active: vec![1],
        dirty: vec![PageId(0)],
    };
    let from_checkpoint = analysis(&log.records(), Some(&record));
    assert_eq!(
        from_checkpoint.active,
        vec![ActiveTxn {
            txn: 1,
            last_lsn: 11,
            state: TxnState::Active,
        }]
    );
    assert_eq!(
        from_checkpoint.dirty,
        vec![DirtyPage {
            page_id: PageId(0),
            rec_lsn: 2,
        }],
        "the checkpoint lists the dirty page, and analysis recovers its recLSN"
    );
    assert_eq!(
        analysis(&log.records(), None),
        from_checkpoint,
        "a checkpoint record in the log gives the same tables"
    );

    // Undo must start from T1's update at 11, not from the checkpoint record
    // at 10: the checkpoint stores the active set, not each last LSN.
    let disk = fixture.disk();
    let records = log.records();
    redo(&*disk, &records, &from_checkpoint).expect("redo from the checkpoint");
    let clrs = undo(&*disk, &records, &from_checkpoint, &log).expect("undo from the checkpoint");
    assert_eq!(clrs, vec![12, 13, 14]);
    let page0 = disk.read_page(PageId(0)).expect("read P1");
    assert_eq!(marker(&page0), 10);
    assert_eq!(SlottedPage::from_bytes(page0).page_lsn(), 14);
}

/// A page source that simulates a crash once a budget of page writes is spent.
struct CrashSource {
    disk: Rc<DiskManager>,
    writes_left: Cell<usize>,
}

impl CrashSource {
    fn new(disk: Rc<DiskManager>, writes_left: usize) -> Self {
        CrashSource {
            disk,
            writes_left: Cell::new(writes_left),
        }
    }
}

impl PageSource for CrashSource {
    fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        self.disk.read_page(page_id)
    }

    fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        if self.writes_left.get() == 0 {
            return Err(Error::Invalid(
                "simulated crash before the page write".to_string(),
            ));
        }
        self.writes_left.set(self.writes_left.get() - 1);
        self.disk.write_page(page_id, data)
    }

    fn allocate(&self) -> Result<PageId> {
        self.disk.allocate()
    }

    fn page_count(&self) -> Result<u32> {
        self.disk.page_count()
    }
}

#[test]
fn a_crash_at_each_recovery_phase_is_safe_to_restart() {
    // The clean run writes P1 twice, P2 once and P3 once in redo, then one
    // page per undo step. These kill points fall before redo, inside redo,
    // after redo and inside undo.
    for kill in [0, 1, 2, 3, 4, 5, 6] {
        let (log, _disk, fixture) = seed_log();
        let records = log.records();
        let analysis = analysis(&records, None);
        let crashing = CrashSource::new(Rc::clone(&_disk), kill);
        let failed = redo(&crashing, &records, &analysis)
.and_then(|()| undo(&crashing, &records, &analysis, &log));
        assert!(failed.is_err(), "kill point {kill} must stop recovery");

        // Restart: a fresh disk handle and the log the crash left behind.
        recover(&fixture, &log).expect("recovery restarts");
        assert_eq!(markers(&fixture), vec![10, 40, 50], "kill point {kill}");
        assert_eq!(
            log.records().len(),
            14,
            "kill point {kill}: the CLR already written is not written twice"
        );
    }
}
