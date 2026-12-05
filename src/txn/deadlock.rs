//! Waits-for graph and deadlock detection. An edge `waiter -> holder` means the waiter is blocked.

use std::collections::{BTreeMap, BTreeSet};

use crate::txn::TxnId;

// @stage 15
/// The waits-for graph.
#[derive(Clone, Debug)]
pub struct WaitsFor {
    edges: BTreeMap<TxnId, BTreeSet<TxnId>>,
}

// @stage 15
impl WaitsFor {
    /// An empty graph.
    pub fn new() -> Self {
        // @stage 15 solution begin
            todo!("stage 15: manage transactions, locks and deadlocks")
        // @stage 15 solution end
    }

    /// Record that `waiter` is waiting for `holder`.
    pub fn add_edge(&mut self, waiter: TxnId, holder: TxnId) {
        // @stage 15 solution begin
            todo!("stage 15: manage transactions, locks and deadlocks")
        // @stage 15 solution end
    }

    /// Forget every edge into or out of `txn` (it committed or aborted).
    pub fn clear(&mut self, txn: TxnId) {
        // @stage 15 solution begin
            todo!("stage 15: manage transactions, locks and deadlocks")
        // @stage 15 solution end
    }

    /// A cycle in the graph, as the transaction ids on it.
    pub fn find_cycle(&self) -> Option<Vec<TxnId>> {
        // @stage 15 solution begin
            todo!("stage 15: manage transactions, locks and deadlocks")
        // @stage 15 solution end
    }

    /// The victim the detector would abort, or `None` without a cycle.
    pub fn victim(&self) -> Option<TxnId> {
        // @stage 15 solution begin
            todo!("stage 15: manage transactions, locks and deadlocks")
        // @stage 15 solution end
    }
}

// @stage 15
impl Default for WaitsFor {
    fn default() -> Self {
        // @stage 15 solution begin
            todo!("stage 15: manage transactions, locks and deadlocks")
        // @stage 15 solution end
    }
}
