//! Multi-version concurrency: version chains, snapshots and visibility
//!. Readers do not block writers;
//! write–write conflicts resolve first-committer-wins.

use std::collections::BTreeMap;

use crate::storage::page::RecordId;
use crate::txn::TxnId;

// @stage 16
/// One version of a row.
#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    /// The transaction that wrote this version.
    pub writer: TxnId,
    /// The logical timestamp at which the version became visible, supplied by
    /// the caller.
    pub begin: u64,
    /// The logical timestamp at which it stopped being visible, or `u64::MAX`.
    pub end: u64,
    /// The encoded row.
    pub value: Vec<u8>,
}

// @stage 16
/// A row's versions, newest first.
#[derive(Clone, Debug, PartialEq)]
pub struct VersionChain {
    /// The versions, newest first.
    pub versions: Vec<Version>,
}

// @stage 16
impl VersionChain {
    /// An empty chain.
    pub fn new() -> Self {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// Add a version written at `begin`.
    ///
    /// Callers write in timestamp order. A new version closes the previous
    /// current version at `begin`, so the visibility rule never sees two open
    /// versions of the same row.
    pub fn insert(&mut self, writer: TxnId, begin: u64, value: Vec<u8>) {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// The newest version visible to `snapshot`.
    pub fn visible(&self, snapshot: &Snapshot) -> Option<&Version> {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// Whether a write by the snapshot's transaction conflicts with a version
    /// that committed after the snapshot began (first committer wins).
    ///
    /// The check is conservative for a version left open by a writer that was
    /// active when the snapshot began: it counts as a conflict before that
    /// writer commits. Callers insert committed versions, so the rule stays
    /// first-committer-wins for committed history.
    pub fn write_conflict(&self, snapshot: &Snapshot) -> bool {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// Drop versions that ended before `oldest` can still be read.
    pub fn gc(&mut self, oldest: u64) {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }
}

// @stage 16
impl Default for VersionChain {
    fn default() -> Self {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }
}

// @stage 16
/// The version chains one database keeps, keyed by the row's RID.
#[derive(Clone, Debug, PartialEq)]
pub struct VersionStore {
    chains: BTreeMap<RecordId, VersionChain>,
}

// @stage 16
impl VersionStore {
    /// An empty store.
    pub fn new() -> Self {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// Record a version of `rid` written by `writer` at `begin`.
    pub fn insert(&mut self, rid: RecordId, writer: TxnId, begin: u64, value: Vec<u8>) {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// The chain for `rid`, if the store has seen it.
    pub fn chain(&self, rid: RecordId) -> Option<&VersionChain> {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// The version of `rid` visible to `snapshot`.
    pub fn visible(&self, rid: RecordId, snapshot: &Snapshot) -> Option<&Version> {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// How many rows have a version chain.
    pub fn len(&self) -> usize {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// Whether no row has a version chain.
    pub fn is_empty(&self) -> bool {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }
}

// @stage 16
impl Default for VersionStore {
    fn default() -> Self {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }
}

// @stage 16
/// A transaction's read snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The reading transaction.
    pub txn: TxnId,
    /// The timestamp at which the snapshot began.
    pub begin_ts: u64,
    /// Transactions active when the snapshot was taken.
    pub active: Vec<TxnId>,
}

// @stage 16
impl Snapshot {
    /// Take a snapshot for `txn` at `begin_ts`.
    pub fn new(txn: TxnId, begin_ts: u64, active: Vec<TxnId>) -> Self {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }

    /// Whether a version is visible to this snapshot.
    pub fn is_visible(&self, version: &Version) -> bool {
        // @stage 16 solution begin
            todo!("stage 16: keep versions and read a consistent snapshot")
        // @stage 16 solution end
    }
}

// @stage 16
/// The snapshot-isolation visibility rule.
///
/// A transaction sees its own current write, and a version written by another
/// transaction is visible exactly when the snapshot began at or after the
/// version's `begin` and before its `end`. A writer that was still active when
/// the snapshot was taken is hidden.
pub fn visibility(version: &Version, snapshot: &Snapshot) -> bool {
    // @stage 16 solution begin
        todo!("stage 16: keep versions and read a consistent snapshot")
    // @stage 16 solution end
}
