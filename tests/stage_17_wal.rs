//! Stage 17: write-ahead logging and the page-LSN seam.

#![allow(clippy::type_complexity)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use minidb::buffer::pool::BufferPool;
use minidb::catalog::Catalog;
use minidb::exec::ExecCtx;
use minidb::recovery::log::{LogEntry, LogManager, LogRecord, Lsn};
use minidb::storage::page::{PageId, SlottedPage, PAGE_SIZE};
use minidb::{Error, Result, TxnId};

fn entry() -> LogEntry {
    LogEntry {
        lsn: 1,
        record: LogRecord::Commit { txn: 1, prev: 0 },
    }
}

#[test]
fn stage_17_wal_surface_is_pinned() {
    let _: fn() -> LogManager = LogManager::new;
    let _: fn(&LogManager, LogRecord) -> Result<Lsn> = LogManager::append;
    let _: fn(&LogManager, Lsn) -> Result<()> = LogManager::flush;
    let _: fn(&LogManager) -> Lsn = LogManager::flushed_lsn;
    let _: fn(&LogManager) -> Vec<LogEntry> = LogManager::records;
    let _: fn(&LogManager, Lsn) -> Option<LogEntry> = LogManager::record;
    let _: fn(&BufferPool, Rc<LogManager>) = BufferPool::set_log_manager;
    let _: fn(ExecCtx, Rc<LogManager>) -> ExecCtx = ExecCtx::with_log;
    let _: for<'a> fn(&'a ExecCtx) -> Option<&'a Rc<LogManager>> = ExecCtx::log;

    let _ = entry();
}

#[test]
fn exec_ctx_attaches_and_reads_the_log() {
    let fixture = common::Fixture::new("stage-17-exec-log");
    let pool = fixture.pool(1);
    let catalog = Rc::new(RefCell::new(Catalog::new()));
    let ctx = ExecCtx::new(pool, catalog);
    assert!(ctx.log().is_none(), "a fresh context has no log");

    let log = Rc::new(LogManager::new());
    let ctx = ctx.with_log(Rc::clone(&log));
    let attached = ctx.log().expect("the attached log is readable");
    assert!(
        Rc::ptr_eq(attached, &log),
        "the context returns the log it was given"
    );
}

#[test]
fn log_record_variants_are_reachable() {
    let _ = LogRecord::Begin {
        txn: 1 as TxnId,
        prev: 0,
    };
    let _ = LogRecord::Update {
        txn: 1,
        prev: 0,
        page_id: PageId(0),
        before: Vec::new(),
        after: Vec::new(),
    };
    let _ = LogRecord::Checkpoint {
        active: Vec::new(),
        dirty: Vec::new(),
    };
}

#[test]
fn append_assigns_consecutive_lsns_and_keeps_the_records() {
    let log = LogManager::new();
    assert_eq!(log.flushed_lsn(), 0);
    assert!(log.records().is_empty());
    assert!(log.record(0).is_none());

    let begin = log
.append(LogRecord::Begin { txn: 1, prev: 0 })
.expect("append a begin");
    let update = log
.append(LogRecord::Update {
            txn: 1,
            prev: begin,
            page_id: PageId(0),
            before: vec![0; PAGE_SIZE],
            after: vec![0; PAGE_SIZE],
        })
.expect("append an update");
    let commit = log
.append(LogRecord::Commit {
            txn: 1,
            prev: update,
        })
.expect("append a commit");

    assert_eq!((begin, update, commit), (1, 2, 3));
    assert_eq!(log.records().len(), 3);
    assert_eq!(
        log.record(1),
        Some(LogEntry {
            lsn: 1,
            record: LogRecord::Begin { txn: 1, prev: 0 },
        })
    );
    assert_eq!(log.record(2).map(|entry| entry.lsn), Some(2));
    assert_eq!(log.record(3).map(|entry| entry.lsn), Some(3));
    assert!(log.record(4).is_none(), "past the tail");
}

#[test]
fn flush_advances_the_durable_lsn_and_never_moves_it_back() {
    let log = LogManager::new();
    let first = log
.append(LogRecord::Begin { txn: 1, prev: 0 })
.expect("append a begin");
    assert_eq!(log.flushed_lsn(), 0, "an append is not a flush");

    log.flush(first).expect("flush the first record");
    assert_eq!(log.flushed_lsn(), first);

    let second = log
.append(LogRecord::Commit {
            txn: 1,
            prev: first,
        })
.expect("append a commit");
    log.flush(first).expect("an older flush is a no-op");
    assert_eq!(log.flushed_lsn(), first);

    // A flush past the tail cannot claim durability for records that do not
    // exist.
    log.flush(second + 10).expect("clamp to the tail");
    assert_eq!(log.flushed_lsn(), second);
    log.flush(1).expect("an older flush is a no-op");
    assert_eq!(log.flushed_lsn(), second);
}

#[test]
fn wal_rule_blocks_a_page_write_until_its_log_is_flushed() {
    let fixture = common::Fixture::new("stage-17-wal-rule");
    let disk = fixture.disk();
    let pool = BufferPool::new(Rc::clone(&disk) as Rc<dyn minidb::PageSource>, 2)
.expect("create the pool");
    let log = Rc::new(LogManager::new());
    pool.set_log_manager(Rc::clone(&log));

    let begin = log
.append(LogRecord::Begin { txn: 1, prev: 0 })
.expect("append a begin");
    let page = pool.new_page().expect("allocate a page");
    let page_id = page.page_id();
    page.set_lsn(2);
    let update = log
.append(LogRecord::Update {
            txn: 1,
            prev: begin,
            page_id,
            before: vec![0; PAGE_SIZE],
            after: vec![0; PAGE_SIZE],
        })
.expect("append an update");
    assert_eq!(update, 2);
    page.data_mut()[8] = 7;
    drop(page);

    let refused = pool.flush(page_id).expect_err("pageLSN 2 is not durable");
    assert!(matches!(refused, Error::Invalid(_)));
    assert_eq!(
        disk.read_page(page_id).expect("read the page")[8],
        0,
        "the refused write must not reach the file"
    );

    log.flush(update).expect("flush through the update");
    pool.flush(page_id).expect("the write is allowed now");
    let on_disk = disk.read_page(page_id).expect("read the page back");
    assert_eq!(on_disk[8], 7);
    assert_eq!(
        SlottedPage::from_bytes(on_disk).page_lsn(),
        update,
        "the page keeps the LSN its log record wrote"
    );
}

#[test]
fn eviction_cannot_write_a_page_ahead_of_the_flushed_lsn() {
    let fixture = common::Fixture::new("stage-17-wal-evict");
    let disk = fixture.disk();
    let pool = BufferPool::new(Rc::clone(&disk) as Rc<dyn minidb::PageSource>, 1)
.expect("create a one-frame pool");
    let log = Rc::new(LogManager::new());
    pool.set_log_manager(Rc::clone(&log));

    let first = log
.append(LogRecord::Begin { txn: 1, prev: 0 })
.expect("append a begin");
    let page = pool.new_page().expect("allocate a page");
    page.set_lsn(first);
    page.data_mut()[8] = 9;
    drop(page);
    // Reserve a second page on disk so the eviction has somewhere to go once
    // the log is durable.
    let second = disk.allocate().expect("allocate a second page");
    assert_eq!(second, PageId(1));

    assert!(
        pool.fetch(second).is_err(),
        "evicting a dirty page must first make its log durable"
    );
    log.flush(first).expect("flush the log");
    let replacement = pool.fetch(second).expect("evict after the flush");
    drop(replacement);
    assert_eq!(disk.read_page(PageId(0)).expect("read page 0")[8], 9);
}
