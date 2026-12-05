//! Indexes: a hash index at stage 6, a B+
//! tree at stages 7–8.
//!
//! Stage 11's index nested-loop join and stage 13's index scan depend on the
//! traits, not on a concrete index.

// @stage 07
pub mod btree;
// @stage 06
pub mod hash;

use crate::error::Result;
use crate::storage::page::RecordId;

// @stage 06
/// An equality index: key bytes to record ids.
pub trait Index {
    /// Insert a key/record-id pair.
    fn insert(&mut self, key: &[u8], rid: RecordId) -> Result<()>;

    /// Every record id stored under a key.
    fn get(&self, key: &[u8]) -> Result<Vec<RecordId>>;

    /// Remove one key/record-id pair. Returns `true` when it was present.
    fn remove(&mut self, key: &[u8], rid: RecordId) -> Result<bool>;
}

// @stage 07
/// An ordered index: ranges over the key order. Separate from [`Index`] so a
/// stage-7 B+ tree can offer range scans before stage 8 adds `insert`/`remove`.
pub trait RangeIndex {
    /// Every `(key, record id)` pair with `start <= key <= end`; `None` is
    /// unbounded.
    fn range(&self, start: Option<&[u8]>, end: Option<&[u8]>) -> Result<Vec<(Vec<u8>, RecordId)>>;
}
