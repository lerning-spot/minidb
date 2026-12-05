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
        WaitsFor {
            edges: BTreeMap::new(),
        }
        // @stage 15 solution end
    }

    /// Record that `waiter` is waiting for `holder`.
    pub fn add_edge(&mut self, waiter: TxnId, holder: TxnId) {
        // @stage 15 solution begin
        if waiter == holder {
            return;
        }
        self.edges.entry(waiter).or_default().insert(holder);
        // @stage 15 solution end
    }

    /// Forget every edge into or out of `txn` (it committed or aborted).
    pub fn clear(&mut self, txn: TxnId) {
        // @stage 15 solution begin
        self.edges.remove(&txn);
        for holders in self.edges.values_mut() {
            holders.remove(&txn);
        }
        self.edges.retain(|_, holders| !holders.is_empty());
        // @stage 15 solution end
    }

    /// A cycle in the graph, as the transaction ids on it.
    pub fn find_cycle(&self) -> Option<Vec<TxnId>> {
        // @stage 15 solution begin
        // Depth-first search with three colours. The explicit path stack is
        // what turns a back edge into the cycle the lesson draws.
        const WHITE: u8 = 0;
        const GREY: u8 = 1;
        const BLACK: u8 = 2;
        let mut colour: BTreeMap<TxnId, u8> = BTreeMap::new();
        let mut path = Vec::new();

        fn visit(
            node: TxnId,
            graph: &BTreeMap<TxnId, BTreeSet<TxnId>>,
            colour: &mut BTreeMap<TxnId, u8>,
            path: &mut Vec<TxnId>,
        ) -> Option<Vec<TxnId>> {
            colour.insert(node, GREY);
            path.push(node);
            if let Some(neighbours) = graph.get(&node) {
                for next in neighbours {
                    match colour.get(next).copied().unwrap_or(WHITE) {
                        WHITE => {
                            if let Some(cycle) = visit(*next, graph, colour, path) {
                                return Some(cycle);
                            }
                        }
                        GREY => {
                            if let Some(start) = path.iter().position(|id| id == next) {
                                return Some(path[start..].to_vec());
                            }
                        }
                        _ => {}
                    }
                }
            }
            path.pop();
            colour.insert(node, BLACK);
            None
        }

        for node in self.edges.keys() {
            if colour.get(node).copied().unwrap_or(WHITE) == WHITE {
                if let Some(cycle) = visit(*node, &self.edges, &mut colour, &mut path) {
                    return Some(cycle);
                }
            }
        }
        None
        // @stage 15 solution end
    }

    /// The victim the detector would abort, or `None` without a cycle.
    pub fn victim(&self) -> Option<TxnId> {
        // @stage 15 solution begin
        // Youngest transaction first: it has the largest id and usually the
        // least work to redo, so aborting it costs the least.
        self.find_cycle()?.into_iter().max()
        // @stage 15 solution end
    }
}

// @stage 15
impl Default for WaitsFor {
    fn default() -> Self {
        // @stage 15 solution begin
        WaitsFor::new()
        // @stage 15 solution end
    }
}
