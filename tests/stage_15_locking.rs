//! Stage 15: transactions, locks and deadlock detection.
//!
//! The `Scheduler` half of this test exercises the deterministic harness that
//! the concurrency lessons use; the lock and deadlock cases run explicit
//! interleavings so the result never depends on thread timing.

#![allow(clippy::type_complexity)]

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use minidb::txn::deadlock::WaitsFor;
use minidb::txn::lock::{LockManager, LockMode};
use minidb::txn::{Txn, TxnId, TxnManager, TxnState};
use minidb::{Catalog, Database, Error, ExecCtx, HeapFile, PageSource, Result};

#[test]
fn stage_15_locking_surface_is_pinned() {
    let _: fn(TxnId) -> Txn = Txn::new;
    let _: fn(&Txn) -> TxnId = Txn::id;
    let _: fn(&Txn) -> TxnState = Txn::state;
    let _: fn() -> TxnManager = TxnManager::new;
    let _: fn(&TxnManager) -> TxnId = TxnManager::begin;
    let _: fn(&TxnManager, TxnId) -> Result<()> = TxnManager::commit;
    let _: fn(&TxnManager, TxnId) -> Result<()> = TxnManager::abort;
    let _: fn(&TxnManager, TxnId) -> Option<TxnState> = TxnManager::state;
    let _: fn(&TxnManager) -> Vec<TxnId> = TxnManager::active;
    let _: fn(&TxnManager) -> TxnId = TxnManager::clock;
    let _: fn(&Database, TxnId) -> Result<()> = Database::commit;
    let _: fn(&Database, TxnId) -> Result<()> = Database::abort;

    let _: fn() -> LockManager = LockManager::new;
    let _: fn(LockManager, Rc<TxnManager>) -> LockManager = LockManager::with_transactions;
    let _: fn(&LockManager, TxnId, &str, LockMode) -> Result<()> = LockManager::acquire;
    let _: fn(&LockManager, TxnId, &str) -> Result<()> = LockManager::release;
    let _: fn(&LockManager, TxnId) = LockManager::release_all;
    let _: fn(&LockManager, &str) -> Vec<(TxnId, LockMode)> = LockManager::holders;

    let _: fn() -> WaitsFor = WaitsFor::new;
    let _: fn(&mut WaitsFor, TxnId, TxnId) = WaitsFor::add_edge;
    let _: fn(&mut WaitsFor, TxnId) = WaitsFor::clear;
    let _: fn(&WaitsFor) -> Option<Vec<TxnId>> = WaitsFor::find_cycle;
    let _: fn(&WaitsFor) -> Option<TxnId> = WaitsFor::victim;
}

#[test]
fn deterministic_scheduler_runs_its_interleaving() {
    let mut scheduler = common::Scheduler::new(vec![0, 1, 0]);
    assert_eq!(scheduler.next_actor(), Some(0));
    assert_eq!(scheduler.next_actor(), Some(1));
    assert!(!scheduler.is_done());
    assert_eq!(scheduler.next_actor(), Some(0));
    assert_eq!(scheduler.next_actor(), None);
    assert!(scheduler.is_done());
}

#[test]
fn transaction_manager_tracks_the_lifecycle_and_clock() {
    let manager = TxnManager::new();
    assert_eq!(manager.clock(), 1);
    assert!(manager.active().is_empty());

    let first = manager.begin();
    let second = manager.begin();
    assert_eq!((first, second), (1, 2));
    assert_eq!(manager.clock(), 3);
    assert_eq!(manager.state(first), Some(TxnState::Active));
    assert_eq!(manager.active(), vec![first, second]);

    manager.commit(first).expect("commit the first transaction");
    assert_eq!(manager.state(first), Some(TxnState::Committed));
    assert_eq!(manager.active(), vec![second]);
    assert!(matches!(manager.commit(first), Err(Error::Transaction(_))));
    assert_eq!(manager.state(99), None);
    assert!(matches!(manager.abort(99), Err(Error::NotFound)));

    manager.abort(second).expect("abort the second transaction");
    assert_eq!(manager.state(second), Some(TxnState::Aborted));
    assert!(manager.active().is_empty());
}

#[test]
fn database_begin_returns_fresh_transaction_ids() {
    let fixture = common::Fixture::new("stage-15-db");
    let database = Database::open(fixture.path()).expect("open the database");
    let first = database.begin().expect("begin the first transaction");
    let second = database.begin().expect("begin the second transaction");
    assert_eq!(second, first + 1);
    database.commit(first).expect("commit through the database");
    database.abort(second).expect("abort through the database");
}

#[test]
fn shared_locks_share_and_exclusive_locks_exclude() {
    let locks = LockManager::new();
    locks
.acquire(1, "page-7", LockMode::Shared)
.expect("T1 takes S");
    locks
.acquire(2, "page-7", LockMode::Shared)
.expect("T2 takes S beside T1");
    assert_eq!(
        locks.holders("page-7"),
        vec![(1, LockMode::Shared), (2, LockMode::Shared)]
    );

    assert!(matches!(
        locks.acquire(3, "page-7", LockMode::Exclusive),
        Err(Error::Transaction(_))
    ));
    locks.release(1, "page-7").expect("T1 releases");
    assert_eq!(locks.holders("page-7"), vec![(2, LockMode::Shared)]);

    locks
.acquire(2, "page-7", LockMode::Exclusive)
.expect("the only holder upgrades to X");
    assert_eq!(locks.holders("page-7"), vec![(2, LockMode::Exclusive)]);
    assert!(matches!(
        locks.acquire(4, "page-7", LockMode::Shared),
        Err(Error::Transaction(_))
    ));

    locks.release_all(2);
    assert!(locks.holders("page-7").is_empty());
    assert!(matches!(locks.release(2, "page-7"), Err(Error::NotFound)));
}

#[test]
fn strict_two_phase_locking_prevents_a_lost_update() {
    let manager = TxnManager::new();
    let locks = LockManager::new();
    let total = Cell::new(100_i64);
    let first_read = Cell::new(0_i64);
    let second_read = Cell::new(0_i64);
    let t1 = manager.begin();
    let t2 = manager.begin();
    let mut t1_locked = false;
    let mut t1_finished = false;

    let mut scheduler = common::Scheduler::new(vec![0, 1, 0, 1]);
    while let Some(actor) = scheduler.next_actor() {
        if actor == 0 {
            if !t1_locked {
                locks
.acquire(t1, "total", LockMode::Exclusive)
.expect("T1 locks the total");
                first_read.set(total.get());
                total.set(total.get() + 10);
                t1_locked = true;
            } else if !t1_finished {
                manager.commit(t1).expect("T1 commits");
                locks.release_all(t1);
                t1_finished = true;
            }
        } else {
            if locks.acquire(t2, "total", LockMode::Exclusive).is_err() {
                continue;
            }
            second_read.set(total.get());
            total.set(total.get() + 5);
            manager.commit(t2).expect("T2 commits");
            locks.release_all(t2);
        }
    }

    assert_eq!(first_read.get(), 100);
    assert_eq!(second_read.get(), 110, "T2 reads T1's committed total");
    assert_eq!(total.get(), 115, "neither update is lost");
    assert_eq!(manager.state(t1), Some(TxnState::Committed));
    assert_eq!(manager.state(t2), Some(TxnState::Committed));
}

#[test]
fn waits_for_finds_the_cycle_and_picks_the_youngest_victim() {
    let mut graph = WaitsFor::new();
    graph.add_edge(1, 2);
    graph.add_edge(2, 3);
    assert_eq!(graph.find_cycle(), None);
    assert_eq!(graph.victim(), None);

    graph.add_edge(3, 1);
    assert_eq!(graph.find_cycle(), Some(vec![1, 2, 3]));
    assert_eq!(graph.victim(), Some(3));

    graph.clear(2);
    assert_eq!(graph.find_cycle(), None, "clear removes both directions");
}

#[test]
fn exec_ctx_carries_the_transaction_into_heap_lock_acquisition() {
    let fixture = common::Fixture::new("stage-15-seam");
    let manager = Rc::new(TxnManager::new());
    let t1 = manager.begin();
    let locks = Rc::new(LockManager::new().with_transactions(Rc::clone(&manager)));
    let pool = fixture.pool(8);
    let catalog = Rc::new(RefCell::new(Catalog::new()));
    let source: Rc<dyn PageSource> = pool.clone();
    let heap = HeapFile::create(source).expect("create the heap");
    let ctx = ExecCtx::new(pool, catalog)
.with_transaction(t1)
.with_locks(Rc::clone(&locks));

    assert_eq!(ctx.transaction(), Some(t1));
    assert_eq!(ctx.access().transaction(), Some(t1));
    let rid = heap
.insert(ctx.access(), b"row")
.expect("insert under the transaction");

    assert_eq!(
        locks.holders(&format!("page-{}", rid.page.value())),
        vec![(t1, LockMode::Exclusive)],
        "the heap write takes the row page's X lock"
    );
}

#[test]
fn lock_manager_keeps_a_wait_across_an_unrelated_acquire() {
    let locks = LockManager::new();
    locks
.acquire(1, "A", LockMode::Exclusive)
.expect("T1 locks A");
    locks
.acquire(2, "B", LockMode::Exclusive)
.expect("T2 locks B");
    assert!(matches!(
        locks.acquire(2, "A", LockMode::Exclusive),
        Err(Error::Transaction(_))
    ));

    // An unrelated acquire and an unrelated single release must not erase
    // T2's wait for A.
    locks
.acquire(1, "C", LockMode::Exclusive)
.expect("T1 locks free C");
    locks.release(1, "C").expect("T1 releases C");
    let error = locks.acquire(1, "B", LockMode::Exclusive).unwrap_err();
    match error {
        Error::Deadlock(cycle) => assert_eq!(cycle, vec![1, 2]),
        other => panic!("expected a deadlock, got {other:?}"),
    }
}

#[test]
fn lock_manager_detects_the_deadlock_and_aborts_a_victim() {
    let manager = Rc::new(TxnManager::new());
    let locks = LockManager::new().with_transactions(Rc::clone(&manager));
    let t1 = manager.begin();
    let t2 = manager.begin();
    locks
.acquire(t1, "account-A", LockMode::Exclusive)
.expect("T1 locks A");
    locks
.acquire(t2, "account-B", LockMode::Exclusive)
.expect("T2 locks B");

    assert!(matches!(
        locks.acquire(t1, "account-B", LockMode::Exclusive),
        Err(Error::Transaction(_))
    ));
    let error = locks
.acquire(t2, "account-A", LockMode::Exclusive)
.unwrap_err();
    match error {
        Error::Deadlock(cycle) => assert_eq!(cycle, vec![t1, t2]),
        other => panic!("expected a deadlock, got {other:?}"),
    }

    // The youngest transaction loses its locks and is moved to Aborted, so the
    // survivor can finish without a caller-side abort.
    assert!(locks.holders("account-B").is_empty());
    assert_eq!(locks.holders("account-A"), vec![(t1, LockMode::Exclusive)]);
    assert_eq!(manager.state(t2), Some(TxnState::Aborted));
    locks
.acquire(t1, "account-B", LockMode::Exclusive)
.expect("T1 proceeds after the victim aborts");
    assert_eq!(manager.state(t1), Some(TxnState::Active));
}
