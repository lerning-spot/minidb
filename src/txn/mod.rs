//! Transactions. No threads:
//! concurrency lessons run deterministic interleaved schedules.

// @stage 15
pub mod deadlock;
// @stage 15
pub mod lock;
// @stage 16
pub mod mvcc;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use crate::error::Result;

// @stage 15
/// A transaction id, also the logical clock value the transaction started at.
pub type TxnId = u64;

// @stage 15
/// The lifecycle state of a transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxnState {
    /// Running; may still read and write.
    Active,
    /// Committed; its writes are durable.
    Committed,
    /// Aborted; its writes are undone.
    Aborted,
}

// @stage 15
/// One transaction.
pub struct Txn {
    id: TxnId,
    state: TxnState,
}

// @stage 15
impl Txn {
    /// A new active transaction.
    pub fn new(id: TxnId) -> Self {
        // @stage 15 solution begin
        Txn {
            id,
            state: TxnState::Active,
        }
        // @stage 15 solution end
    }

    /// The transaction id.
    pub fn id(&self) -> TxnId {
        // @stage 15 solution begin
        self.id
        // @stage 15 solution end
    }

    /// The current state.
    pub fn state(&self) -> TxnState {
        // @stage 15 solution begin
        self.state
        // @stage 15 solution end
    }
}

// @stage 15
/// Begins, commits and aborts transactions, and owns the logical clock.
pub struct TxnManager {
    next_id: Cell<TxnId>,
    transactions: RefCell<BTreeMap<TxnId, Txn>>,
}

// @stage 15
impl TxnManager {
    /// A manager with no transactions.
    pub fn new() -> Self {
        // @stage 15 solution begin
        TxnManager {
            next_id: Cell::new(1),
            transactions: RefCell::new(BTreeMap::new()),
        }
        // @stage 15 solution end
    }

    /// Begin a transaction and return its id.
    pub fn begin(&self) -> TxnId {
        // @stage 15 solution begin
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        self.transactions.borrow_mut().insert(id, Txn::new(id));
        id
        // @stage 15 solution end
    }

    /// Commit a transaction.
    pub fn commit(&self, id: TxnId) -> Result<()> {
        // @stage 15 solution begin
        self.finish(id, TxnState::Committed, "commit")
        // @stage 15 solution end
    }

    /// Abort a transaction.
    pub fn abort(&self, id: TxnId) -> Result<()> {
        // @stage 15 solution begin
        self.finish(id, TxnState::Aborted, "abort")
        // @stage 15 solution end
    }

    /// The state of one transaction.
    pub fn state(&self, id: TxnId) -> Option<TxnState> {
        // @stage 15 solution begin
        self.transactions.borrow().get(&id).map(Txn::state)
        // @stage 15 solution end
    }

    /// Every active transaction, in id order.
    pub fn active(&self) -> Vec<TxnId> {
        // @stage 15 solution begin
        self.transactions
.borrow()
.iter()
.filter(|(_, txn)| txn.state() == TxnState::Active)
.map(|(id, _)| *id)
.collect()
        // @stage 15 solution end
    }

    /// The next transaction id, which is also the logical clock value a new
    /// transaction starts at.
    ///
    /// It is not a commit timestamp: MVCC callers supply a version's `begin`
    /// from their own order.
    pub fn clock(&self) -> TxnId {
        // @stage 15 solution begin
        self.next_id.get()
        // @stage 15 solution end
    }

    // @stage 15
    /// Move an active transaction to `state`, or explain why it cannot move.
    fn finish(&self, id: TxnId, state: TxnState, action: &str) -> Result<()> {
        // @stage 15 solution begin
        let mut transactions = self.transactions.borrow_mut();
        let txn = transactions
.get_mut(&id)
.ok_or(crate::error::Error::NotFound)?;
        if txn.state != TxnState::Active {
            return Err(crate::error::Error::Transaction(format!(
                "cannot {action} transaction {id} in state {:?}",
                txn.state
            )));
        }
        txn.state = state;
        Ok(())
        // @stage 15 solution end
    }
}

// @stage 15
impl Default for TxnManager {
    fn default() -> Self {
        // @stage 15 solution begin
        TxnManager::new()
        // @stage 15 solution end
    }
}
