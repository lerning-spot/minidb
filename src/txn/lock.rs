//! Shared/exclusive lock manager.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::error::Result;
use crate::txn::deadlock::WaitsFor;
use crate::txn::{TxnId, TxnManager};

// @stage 15
/// The mode a transaction holds a resource in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockMode {
    /// Shared: other readers may hold it too.
    Shared,
    /// Exclusive: no other transaction may hold it.
    Exclusive,
}

/// What one transaction is waiting for on one resource.
#[derive(Clone, Debug)]
struct WaitState {
    mode: LockMode,
    blockers: BTreeSet<TxnId>,
}

// @stage 15
/// A lock table keyed by resource name.
pub struct LockManager {
    holders: RefCell<BTreeMap<String, Vec<(TxnId, LockMode)>>>,
    /// Edges rebuilt from `waits` after every grant, release or abort.
    waits_for: RefCell<WaitsFor>,
    /// The waits-for source of truth, per transaction and resource, so an
    /// unrelated grant never erases another transaction's still-valid wait.
    waits: RefCell<BTreeMap<TxnId, BTreeMap<String, WaitState>>>,
    /// When attached, a deadlock victim is also moved to `Aborted`.
    transactions: Option<Rc<TxnManager>>,
}

// @stage 15
impl LockManager {
    /// An empty lock table.
    pub fn new() -> Self {
        // @stage 15 solution begin
        LockManager {
            holders: RefCell::new(BTreeMap::new()),
            waits_for: RefCell::new(WaitsFor::new()),
            waits: RefCell::new(BTreeMap::new()),
            transactions: None,
        }
        // @stage 15 solution end
    }

    /// Attach the transaction manager that owns the transactions this table
    /// locks, so the detector can move a victim to [`TxnState::Aborted`] when
    /// it releases the victim's locks. [`LockManager::new`] stays available
    /// for a table that only reports the cycle.
    ///
    /// [`TxnState::Aborted`]: crate::txn::TxnState::Aborted
    pub fn with_transactions(self, transactions: Rc<TxnManager>) -> Self {
        // @stage 15 solution begin
        LockManager {
            transactions: Some(transactions),
..self
        }
        // @stage 15 solution end
    }

    /// Acquire `mode` on `resource` for `txn`, waiting or failing on conflict.
    ///
    /// The call is non-blocking: a compatible request is granted, an
    /// incompatible one returns [`crate::error::Error::Transaction`] and
    /// records who the transaction is waiting for. If that edge closes a cycle
    /// the detector picks the youngest transaction on the cycle, releases its
    /// locks, and returns [`crate::error::Error::Deadlock`] with the cycle.
    /// When the manager was attached with [`LockManager::with_transactions`],
    /// the victim also moves to `Aborted`; otherwise the caller must abort it.
    pub fn acquire(&self, txn: TxnId, resource: &str, mode: LockMode) -> Result<()> {
        // @stage 15 solution begin
        enum Outcome {
            Granted,
            Conflict(Vec<(TxnId, LockMode)>),
        }

        let outcome = {
            let mut holders = self.holders.borrow_mut();
            let entry = holders.entry(resource.to_string()).or_default();
            if entry.is_empty() {
                entry.push((txn, mode));
                Outcome::Granted
            } else if let Some(position) = entry.iter().position(|(holder, _)| *holder == txn) {
                let held = entry[position].1;
                if held == mode || held == LockMode::Exclusive {
                    Outcome::Granted
                } else if mode == LockMode::Exclusive && entry.len() == 1 {
                    entry[position].1 = LockMode::Exclusive;
                    Outcome::Granted
                } else {
                    Outcome::Conflict(
                        entry
.iter()
.copied()
.filter(|(holder, _)| *holder != txn)
.collect(),
                    )
                }
            } else if mode == LockMode::Shared
                && entry.iter().all(|(_, held)| *held == LockMode::Shared)
            {
                entry.push((txn, mode));
                Outcome::Granted
            } else {
                Outcome::Conflict(entry.clone())
            }
        };

        match outcome {
            Outcome::Granted => {
                self.clear_wait_for(txn, resource);
                self.refresh_resource(resource);
                Ok(())
            }
            Outcome::Conflict(blockers) => {
                self.record_wait(txn, resource, mode, &blockers);
                let cycle = self.waits_for.borrow().find_cycle();
                if let Some(cycle) = cycle {
                    let victim = cycle.iter().copied().max().unwrap_or(txn);
                    self.abort_locks(victim);
                    return Err(crate::error::Error::Deadlock(cycle));
                }
                Err(crate::error::Error::Transaction(format!(
                    "transaction {txn} is waiting for {resource}"
                )))
            }
        }
        // @stage 15 solution end
    }

    /// Release one lock.
    pub fn release(&self, txn: TxnId, resource: &str) -> Result<()> {
        // @stage 15 solution begin
        let mut holders = self.holders.borrow_mut();
        let entry = holders
.get_mut(resource)
.ok_or(crate::error::Error::NotFound)?;
        let position = entry
.iter()
.position(|(holder, _)| *holder == txn)
.ok_or(crate::error::Error::NotFound)?;
        entry.remove(position);
        if entry.is_empty() {
            holders.remove(resource);
        }
        drop(holders);
        self.refresh_resource(resource);
        Ok(())
        // @stage 15 solution end
    }

    /// Release every lock the transaction holds (commit or abort).
    pub fn release_all(&self, txn: TxnId) {
        // @stage 15 solution begin
        self.holders.borrow_mut().retain(|_, entry| {
            entry.retain(|(holder, _)| *holder != txn);
            !entry.is_empty()
        });
        self.waits.borrow_mut().remove(&txn);
        self.refresh_all();
        // @stage 15 solution end
    }

    /// The transactions currently holding a resource.
    pub fn holders(&self, resource: &str) -> Vec<(TxnId, LockMode)> {
        // @stage 15 solution begin
        self.holders
.borrow()
.get(resource)
.cloned()
.unwrap_or_default()
        // @stage 15 solution end
    }

    /// Record that `txn` waits on `resource` for `blockers`.
    fn record_wait(
        &self,
        txn: TxnId,
        resource: &str,
        mode: LockMode,
        blockers: &[(TxnId, LockMode)],
    ) {
        let mut waits = self.waits.borrow_mut();
        let by_resource = waits.entry(txn).or_default();
        let empty = {
            let state = by_resource
.entry(resource.to_string())
.or_insert_with(|| WaitState {
                    mode,
                    blockers: BTreeSet::new(),
                });
            state.mode = mode;
            state.blockers.clear();
            for (holder, _) in blockers {
                if *holder != txn {
                    state.blockers.insert(*holder);
                }
            }
            state.blockers.is_empty()
        };
        if empty {
            by_resource.remove(resource);
        }
        if by_resource.is_empty() {
            waits.remove(&txn);
        }
        drop(waits);
        self.rebuild_waits();
    }

    /// Forget that `txn` waits on one resource (a request was granted).
    fn clear_wait_for(&self, txn: TxnId, resource: &str) {
        let mut waits = self.waits.borrow_mut();
        let empty = if let Some(by_resource) = waits.get_mut(&txn) {
            by_resource.remove(resource);
            by_resource.is_empty()
        } else {
            false
        };
        if empty {
            waits.remove(&txn);
        }
        drop(waits);
        self.rebuild_waits();
    }

    /// Recompute the waiters on one resource after its holder set changed.
    fn refresh_resource(&self, resource: &str) {
        let current: Vec<(TxnId, LockMode)> = self
.holders
.borrow()
.get(resource)
.cloned()
.unwrap_or_default();
        let mut waits = self.waits.borrow_mut();
        for (txn, by_resource) in waits.iter_mut() {
            if let Some(state) = by_resource.get_mut(resource) {
                let mode = state.mode;
                state.blockers = current
.iter()
.filter(|(holder, held)| {
                        holder != txn
                            && (mode == LockMode::Exclusive || *held == LockMode::Exclusive)
                    })
.map(|(holder, _)| *holder)
.collect();
            }
        }
        waits.retain(|_, by_resource| {
            by_resource.retain(|_, state| !state.blockers.is_empty());
            !by_resource.is_empty()
        });
        drop(waits);
        self.rebuild_waits();
    }

    /// Recompute every waiter after a transaction released all its locks.
    fn refresh_all(&self) {
        let resources: BTreeSet<String> = self
.waits
.borrow()
.values()
.flat_map(|by_resource| by_resource.keys().cloned())
.collect();
        for resource in resources {
            self.refresh_resource(&resource);
        }
        self.rebuild_waits();
    }

    /// Rebuild the public waits-for graph from the per-resource wait map.
    fn rebuild_waits(&self) {
        let waits = self.waits.borrow();
        let mut graph = self.waits_for.borrow_mut();
        *graph = WaitsFor::new();
        for (waiter, by_resource) in waits.iter() {
            for state in by_resource.values() {
                for holder in &state.blockers {
                    graph.add_edge(*waiter, *holder);
                }
            }
        }
    }

    /// Drop every lock and waiting edge of an aborted victim.
    fn abort_locks(&self, victim: TxnId) {
        // @stage 15 solution begin
        self.release_all(victim);
        if let Some(transactions) = &self.transactions {
            let _ = transactions.abort(victim);
        }
        // @stage 15 solution end
    }
}

// @stage 15
impl Default for LockManager {
    fn default() -> Self {
        // @stage 15 solution begin
        LockManager::new()
        // @stage 15 solution end
    }
}
