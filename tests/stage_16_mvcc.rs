//! Stage 16: MVCC version chains and snapshot visibility.
//!
//! The two anomaly tests run the same two-doctor interleaving through the
//! deterministic `Scheduler`: snapshot isolation commits both writes and loses
//! the invariant, while strict 2PL makes the second transaction read the first
//! one's committed value and lets the application abort it.

#![allow(clippy::type_complexity)]

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use minidb::txn::lock::{LockManager, LockMode};
use minidb::txn::mvcc::{visibility, Snapshot, Version, VersionChain, VersionStore};
use minidb::txn::{TxnId, TxnManager, TxnState};
use minidb::{Catalog, Error, ExecCtx, HeapFile, PageSource};

fn version(writer: TxnId, begin: u64, end: u64, value: &str) -> Version {
    Version {
        writer,
        begin,
        end,
        value: value.as_bytes().to_vec(),
    }
}

fn chain(writer: TxnId, value: &str) -> VersionChain {
    let mut chain = VersionChain::new();
    chain.insert(writer, 1, value.as_bytes().to_vec());
    chain
}

fn text(chain: &VersionChain, snapshot: &Snapshot) -> String {
    chain
.visible(snapshot)
.map(|version| String::from_utf8_lossy(&version.value).into_owned())
.unwrap_or_default()
}

fn on_call(alice: &VersionChain, bob: &VersionChain, snapshot: &Snapshot) -> usize {
    usize::from(text(alice, snapshot) == "on") + usize::from(text(bob, snapshot) == "on")
}

#[test]
fn stage_16_mvcc_surface_is_pinned() {
    let _: fn() -> VersionChain = VersionChain::new;
    let _: fn(&mut VersionChain, TxnId, u64, Vec<u8>) = VersionChain::insert;
    let _: for<'a> fn(&'a VersionChain, &Snapshot) -> Option<&'a Version> = VersionChain::visible;
    let _: fn(&VersionChain, &Snapshot) -> bool = VersionChain::write_conflict;
    let _: fn(&mut VersionChain, u64) = VersionChain::gc;
    let _: fn(TxnId, u64, Vec<TxnId>) -> Snapshot = Snapshot::new;
    let _: fn(&Snapshot, &Version) -> bool = Snapshot::is_visible;
    let _: fn(&Version, &Snapshot) -> bool = visibility;

    let _: fn() -> VersionStore = VersionStore::new;
    let _: fn(&mut VersionStore, minidb::RecordId, TxnId, u64, Vec<u8>) = VersionStore::insert;
    let _: fn(&VersionStore, minidb::RecordId) -> Option<&VersionChain> = VersionStore::chain;
    let _: for<'a, 'b> fn(&'a VersionStore, minidb::RecordId, &'b Snapshot) -> Option<&'a Version> =
        VersionStore::visible;
    let _: fn(&VersionStore) -> usize = VersionStore::len;
    let _: fn(&VersionStore) -> bool = VersionStore::is_empty;

    let _ = version(1, 1, u64::MAX, "");
}

#[test]
fn a_committed_heap_write_creates_a_visible_version() {
    let fixture = common::Fixture::new("stage-16-seam");
    let manager = Rc::new(TxnManager::new());
    let txn = manager.begin();
    let locks = Rc::new(LockManager::new().with_transactions(Rc::clone(&manager)));
    let versions = Rc::new(RefCell::new(VersionStore::new()));
    let pool = fixture.pool(8);
    let catalog = Rc::new(RefCell::new(Catalog::new()));
    let source: Rc<dyn PageSource> = pool.clone();
    let heap = HeapFile::create(source).expect("create the heap");
    let ctx = ExecCtx::new(pool, catalog)
.with_transaction(txn)
.with_locks(Rc::clone(&locks))
.with_versions(Rc::clone(&versions));

    let rid = heap
.insert(ctx.access(), b"row")
.expect("insert under the transaction");
    manager.commit(txn).expect("commit the writer");
    locks.release_all(txn);

    let store = versions.borrow();
    let chain = store.chain(rid).expect("the write created a version chain");
    assert_eq!(chain.versions.len(), 1);
    assert_eq!(chain.versions[0].writer, txn);
    assert_eq!(chain.versions[0].begin, txn);
    assert_eq!(chain.versions[0].value, b"row");
    assert!(
        store
.visible(rid, &Snapshot::new(99, 100, Vec::new()))
.is_some(),
        "a later snapshot reads the committed version"
    );
}

#[test]
fn insert_closes_the_previous_version_and_keeps_newest_first() {
    let mut chain = VersionChain::new();
    chain.insert(1, 10, b"ten".to_vec());
    chain.insert(2, 20, b"twenty".to_vec());

    assert_eq!(chain.versions.len(), 2);
    assert_eq!(chain.versions[0].value, b"twenty");
    assert_eq!(chain.versions[0].end, u64::MAX);
    assert_eq!(chain.versions[1].value, b"ten");
    assert_eq!(
        chain.versions[1].end, 20,
        "the new version closes the old one"
    );
}

#[test]
fn visibility_follows_the_snapshot_rule() {
    let committed = version(2, 4, u64::MAX, "v");
    let snapshot = Snapshot::new(1, 10, Vec::new());
    assert!(snapshot.is_visible(&committed));
    assert!(visibility(&committed, &snapshot));

    let future = Snapshot::new(1, 3, Vec::new());
    assert!(!visibility(&committed, &future), "the version began later");

    let hidden = Snapshot::new(1, 10, vec![2]);
    assert!(!visibility(&committed, &hidden), "the writer was active");

    let closed = version(2, 4, 10, "v");
    assert!(!visibility(&closed, &snapshot), "the version already ended");

    let own = Snapshot::new(2, 3, Vec::new());
    assert!(
        visibility(&committed, &own),
        "a transaction sees its own write"
    );
    let old_own = Version {
        end: 9,
..committed.clone()
    };
    assert!(
        !visibility(&old_own, &own),
        "only its current write is visible"
    );
}

#[test]
fn visible_returns_the_newest_version_the_snapshot_can_see() {
    let mut chain = VersionChain::new();
    chain.insert(1, 10, b"old".to_vec());
    chain.insert(2, 20, b"new".to_vec());

    assert_eq!(text(&chain, &Snapshot::new(9, 15, Vec::new())), "old");
    assert_eq!(text(&chain, &Snapshot::new(9, 20, Vec::new())), "new");
    assert_eq!(text(&chain, &Snapshot::new(9, 5, Vec::new())), "");
}

#[test]
fn gc_drops_versions_no_snapshot_can_still_read() {
    let mut chain = VersionChain::new();
    chain.insert(1, 10, b"one".to_vec());
    chain.insert(2, 20, b"two".to_vec());
    chain.insert(3, 30, b"three".to_vec());
    assert_eq!(chain.versions.len(), 3);

    chain.gc(20);
    assert_eq!(chain.versions.len(), 2);
    assert_eq!(chain.versions[1].value, b"two");
    assert_eq!(chain.versions[1].end, 30);

    chain.gc(30);
    assert_eq!(chain.versions.len(), 1);
    assert_eq!(chain.versions[0].value, b"three");
    assert_eq!(chain.versions[0].end, u64::MAX);
}

#[test]
fn first_committer_wins_a_write_write_conflict() {
    let mut chain = chain(0, "ten");
    let first = Snapshot::new(1, 10, vec![2]);
    let second = Snapshot::new(2, 10, vec![1]);
    assert_eq!(text(&chain, &first), "ten");
    assert_eq!(text(&chain, &second), "ten");

    chain.insert(1, 11, b"twenty".to_vec());
    assert!(
        !chain.write_conflict(&first),
        "the winner is this transaction"
    );
    assert!(
        chain.write_conflict(&second),
        "the second writer sees a version that committed after its snapshot"
    );

    // The loser aborts, so its write never enters the chain.
    assert_eq!(text(&chain, &Snapshot::new(3, 20, Vec::new())), "twenty");
}

#[test]
fn write_skew_commits_both_writers_under_snapshot_isolation() {
    let manager = TxnManager::new();
    let first_txn = manager.begin();
    let second_txn = manager.begin();
    let alice = RefCell::new(chain(0, "on"));
    let bob = RefCell::new(chain(0, "on"));
    let first = Snapshot::new(first_txn, 10, vec![second_txn]);
    let second = Snapshot::new(second_txn, 10, vec![first_txn]);
    let saw_bob_on = Cell::new(false);
    let saw_alice_on = Cell::new(false);

    let mut scheduler = common::Scheduler::new(vec![0, 1, 0, 1]);
    while let Some(actor) = scheduler.next_actor() {
        let (other, seen) = if actor == 0 {
            (&bob, &saw_bob_on)
        } else {
            (&alice, &saw_alice_on)
        };
        let (snapshot, writer) = if actor == 0 {
            (&first, first_txn)
        } else {
            (&second, second_txn)
        };
        if seen.get() {
            // Write after the read, in the same scheduled transaction.
            let mut chain = if actor == 0 {
                alice.borrow_mut()
            } else {
                bob.borrow_mut()
            };
            chain.insert(writer, 11, b"off".to_vec());
        } else {
            seen.set(text(&other.borrow(), snapshot) == "on");
        }
    }

    manager.commit(first_txn).expect("T1 commits");
    manager.commit(second_txn).expect("T2 commits");
    assert!(
        saw_alice_on.get() && saw_bob_on.get(),
        "both read two on call"
    );
    assert!(
        !alice.borrow().write_conflict(&first),
        "T1 does not conflict with its own write"
    );
    assert!(
        !bob.borrow().write_conflict(&second),
        "T2 does not conflict with its own write"
    );
    let later = Snapshot::new(3, 20, Vec::new());
    assert_eq!(on_call(&alice.borrow(), &bob.borrow(), &later), 0);
}

#[test]
fn strict_two_phase_locking_exposes_write_skew() {
    let manager = TxnManager::new();
    let locks = LockManager::new();
    let mut alice = chain(0, "on");
    let bob = chain(0, "on");
    let first = manager.begin();
    let second = manager.begin();
    let mut first_locked = false;
    let mut first_finished = false;
    let mut second_aborted = false;

    let mut scheduler = common::Scheduler::new(vec![0, 1, 0, 1]);
    while let Some(actor) = scheduler.next_actor() {
        if actor == 0 {
            if !first_locked {
                locks
.acquire(first, "alice", LockMode::Exclusive)
.expect("T1 locks Alice");
                locks
.acquire(first, "bob", LockMode::Exclusive)
.expect("T1 locks Bob");
                assert_eq!(text(&alice, &Snapshot::new(first, 100, Vec::new())), "on");
                assert_eq!(text(&bob, &Snapshot::new(first, 100, Vec::new())), "on");
                alice.insert(first, 11, b"off".to_vec());
                first_locked = true;
            } else if !first_finished {
                manager.commit(first).expect("T1 commits");
                locks.release_all(first);
                first_finished = true;
            }
        } else {
            if second_aborted {
                continue;
            }
            if !first_finished {
                assert!(matches!(
                    locks.acquire(second, "alice", LockMode::Exclusive),
                    Err(Error::Transaction(_))
                ));
                continue;
            }
            locks
.acquire(second, "alice", LockMode::Exclusive)
.expect("T2 locks Alice after T1 commits");
            locks
.acquire(second, "bob", LockMode::Exclusive)
.expect("T2 locks Bob after T1 commits");
            let now = Snapshot::new(second, 100, Vec::new());
            assert_eq!(text(&alice, &now), "off");
            assert_eq!(text(&bob, &now), "on");
            // Taking Bob off would leave nobody on call, so T2 refuses to write.
            manager.abort(second).expect("T2 aborts");
            locks.release_all(second);
            second_aborted = true;
        }
    }

    assert!(second_aborted);
    assert_eq!(manager.state(second), Some(TxnState::Aborted));
    let later = Snapshot::new(3, 100, Vec::new());
    assert_eq!(on_call(&alice, &bob, &later), 1);
}
