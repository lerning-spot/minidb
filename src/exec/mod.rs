//! Query execution: the Volcano iterator model.
//!
//! [`ExecCtx`] is the execution seam: its fields are private and it grows
//! by builder methods, so `Executor::next` never changes. Stage 13 adds
//! statistics, stage 15 a transaction and stage 17 the log.

// @stage 10
pub mod aggregate;
// @stage 09
pub mod expr;
// @stage 09
pub mod filter;
// @stage 11
pub mod join;
// @stage 10
pub mod modify;
// @stage 09
pub mod project;
// @stage 09
pub mod scan;
// @stage 10
pub mod sort;

use std::cell::RefCell;
use std::rc::Rc;

use crate::buffer::pool::BufferPool;
use crate::catalog::Catalog;
use crate::error::Result;
use crate::recovery::log::LogManager;
use crate::storage::heap::AccessCtx;
use crate::tuple::Tuple;
use crate::txn::lock::LockManager;
use crate::txn::mvcc::VersionStore;
use crate::txn::TxnId;

// @stage 09
/// The context every operator gets on `open`, `next` and `close`.
pub struct ExecCtx {
    pool: Rc<BufferPool>,
    catalog: Rc<RefCell<Catalog>>,
    access: AccessCtx,
    txn: Option<TxnId>,
    log: Option<Rc<LogManager>>,
}

// @stage 09
impl ExecCtx {
    /// Build a context over a pool and a catalog.
    pub fn new(pool: Rc<BufferPool>, catalog: Rc<RefCell<Catalog>>) -> Self {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }

    /// The buffer pool.
    pub fn pool(&self) -> &Rc<BufferPool> {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }

    /// The catalog.
    pub fn catalog(&self) -> &Rc<RefCell<Catalog>> {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }

    /// The heap access context: locks and versions hook in here.
    pub fn access(&self) -> &AccessCtx {
        // @stage 09 solution begin
            todo!("stage 09: open, pull and close operators as iterators")
        // @stage 09 solution end
    }

    // Seam plumbing, not an exercise: these bodies stay out of `solution`
    // regions so every skeleton from stage 9 can call them. The `@stage`
    // markers below still place the signatures in the API snapshots.
    // @stage 15
    /// Attach the transaction that owns this execution.
    pub fn with_transaction(self, txn: TxnId) -> Self {
        ExecCtx {
            access: self.access.with_transaction(txn),
            txn: Some(txn),
..self
        }
    }

    // @stage 15
    /// The attached transaction, if any.
    pub fn transaction(&self) -> Option<TxnId> {
        self.txn
    }

    // @stage 15
    /// Attach the lock manager the heap acquires through.
    pub fn with_locks(self, locks: Rc<LockManager>) -> Self {
        ExecCtx {
            access: self.access.with_locks(locks),
..self
        }
    }

    // @stage 16
    /// Attach the version store a write records into.
    pub fn with_versions(self, versions: Rc<RefCell<VersionStore>>) -> Self {
        ExecCtx {
            access: self.access.with_versions(versions),
..self
        }
    }

    // @stage 17
    /// Attach the write-ahead log.
    pub fn with_log(self, log: Rc<LogManager>) -> Self {
        // @stage 17 solution begin
            todo!("stage 17: append and flush log records before page writes")
        // @stage 17 solution end
    }

    // @stage 17
    /// The attached log, if any.
    pub fn log(&self) -> Option<&Rc<LogManager>> {
        // @stage 17 solution begin
            todo!("stage 17: append and flush log records before page writes")
        // @stage 17 solution end
    }
}

// @stage 09
/// A pull-based operator: the Volcano `open` / `next` / `close` protocol.
pub trait Executor {
    /// Prepare the operator and its children.
    fn open(&mut self, ctx: &ExecCtx) -> Result<()>;

    /// Produce the next tuple, or `None` at end of stream.
    fn next(&mut self, ctx: &ExecCtx) -> Result<Option<Tuple>>;

    /// Release the operator's resources.
    fn close(&mut self, ctx: &ExecCtx) -> Result<()>;
}

// Execution helpers shared by the operators. They are crate-private: the
// public surface a lesson names stays the trait and the operator types.

use std::cmp::Ordering;

/// Compare two values for sorting and range logic.
///
/// `Null` sorts before every value. Numbers compare numerically across
/// `Integer` and `Real`; text compares by its UTF-8 bytes.
pub(crate) fn compare_values(left: &crate::types::Value, right: &crate::types::Value) -> Ordering {
    use crate::types::Value;
    match (left, right) {
        (Value::Null, Value::Null) => Ordering::Equal,
        (Value::Null, _) => Ordering::Less,
        (_, Value::Null) => Ordering::Greater,
        (Value::Boolean(a), Value::Boolean(b)) => a.cmp(b),
        (Value::Integer(a), Value::Integer(b)) => a.cmp(b),
        (Value::Real(a), Value::Real(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
        (Value::Integer(a), Value::Real(b)) => {
            (*a as f64).partial_cmp(b).unwrap_or(Ordering::Equal)
        }
        (Value::Real(a), Value::Integer(b)) => {
            a.partial_cmp(&(*b as f64)).unwrap_or(Ordering::Equal)
        }
        (Value::Text(a), Value::Text(b)) => a.as_bytes().cmp(b.as_bytes()),
        (Value::Boolean(_), _) => Ordering::Less,
        (Value::Integer(_) | Value::Real(_), Value::Boolean(_)) => Ordering::Greater,
        (Value::Text(_), _) => Ordering::Greater,
        (_, Value::Text(_)) => Ordering::Less,
    }
}

/// A byte key for a value, used by the hash operators.
pub(crate) fn value_key(value: &crate::types::Value) -> Vec<u8> {
    use crate::types::Value;
    let mut key = Vec::new();
    match value {
        Value::Null => key.push(0),
        Value::Boolean(value) => {
            key.push(1);
            key.push(u8::from(*value));
        }
        Value::Integer(value) => {
            key.push(2);
            key.extend_from_slice(&value.to_be_bytes());
        }
        Value::Real(value) => {
            key.push(3);
            key.extend_from_slice(&value.to_bits().to_be_bytes());
        }
        Value::Text(value) => {
            key.push(4);
            key.extend_from_slice(&(value.len() as u32).to_be_bytes());
            key.extend_from_slice(value.as_bytes());
        }
    }
    key
}

/// The join key of one tuple column as bytes, tagged by type for the hash
/// operators.
pub(crate) fn key_bytes(tuple: &Tuple, column: usize) -> crate::error::Result<Vec<u8>> {
    let value = tuple
.values
.get(column)
.ok_or_else(|| crate::error::Error::Invalid(format!("join column {column} is missing")))?;
    Ok(value_key(value))
}

/// A bare index key: the bytes the stage-6 and stage-7 indexes are built with.
pub(crate) fn index_key_bytes(tuple: &Tuple, column: usize) -> crate::error::Result<Vec<u8>> {
    use crate::types::Value;
    let value = tuple
.values
.get(column)
.ok_or_else(|| crate::error::Error::Invalid(format!("join column {column} is missing")))?;
    let key = match value {
        Value::Null => Vec::new(),
        Value::Boolean(value) => vec![u8::from(*value)],
        Value::Integer(value) => value.to_be_bytes().to_vec(),
        Value::Real(value) => value.to_bits().to_be_bytes().to_vec(),
        Value::Text(value) => value.as_bytes().to_vec(),
    };
    Ok(key)
}

/// Concatenate two tuples, left columns first, as a join produces them.
pub(crate) fn joined(left: &Tuple, right: &Tuple) -> Tuple {
    let mut values = Vec::with_capacity(left.values.len() + right.values.len());
    values.extend(left.values.iter().cloned());
    values.extend(right.values.iter().cloned());
    Tuple::new(values)
}

/// Evaluate a predicate over a joined tuple. A predicate that is not literally
/// `true` (including `NULL`) rejects the pair.
pub(crate) fn predicate_holds(
    predicate: &crate::exec::expr::Expr,
    tuple: &Tuple,
) -> crate::error::Result<bool> {
    use crate::types::Value;
    match predicate.eval(tuple, &crate::types::Schema::default())? {
        Value::Boolean(value) => Ok(value),
        Value::Null => Ok(false),
        other => Err(crate::error::Error::Invalid(format!(
            "a join predicate returned {other:?}, not a boolean"
        ))),
    }
}
