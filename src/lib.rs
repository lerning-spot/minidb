//! `minidb` — the cumulative teaching crate for the DBMS track.
//!
//! One crate, nineteen stages, an append-only public API. Stage N adds modules
//! and signatures; it never changes one from an earlier stage. The whole seam
//! contract is committed as `todo!()` stubs so the lessons and the code can be
//! written against a fixed surface.
//!
//! The crate is std only and has its own CI job. Every public item carries a
//! `// @stage NN` marker;
//! `scripts/api_snapshot.py` reads those markers to write `api/stage-NN.txt`.
//! Every function body carries a `// @stage NN solution begin` … `// @stage NN
//! solution end` region; `scripts/make_skeleton.py` replaces the regions of the
//! target stage and later with `todo!()`.
//!
//! All nineteen stages are implemented. See README.md for
//! the stage map.

// @stage 01
pub mod error;
// @stage 01
pub mod tuple;
// @stage 01
pub mod types;

// @stage 02
pub mod storage;

// @stage 03
pub mod catalog;
// @stage 03
pub mod db;

// @stage 04
pub mod buffer;

// @stage 06
pub mod index;

// @stage 09
pub mod exec;
// @stage 09
pub mod plan;

// @stage 12
pub mod optimizer;

// @stage 15
pub mod txn;

// @stage 17
pub mod recovery;

// @stage 19
pub mod sql;

// @stage 01
pub use error::{Error, Result};
// @stage 01
pub use tuple::Tuple;
// @stage 01
pub use types::{Column, DataType, Schema, Value};

// @stage 02
pub use storage::page::{PageId, RecordId, SlotId, SlottedPage, PAGE_SIZE};
// @stage 03
pub use storage::disk::{DiskManager, PageSource};
// @stage 03
pub use storage::heap::{AccessCtx, FreeSpaceMap, HeapFile};
// @stage 03
pub use catalog::{Catalog, TableId, TableInfo};
// @stage 03
pub use db::Database;

// @stage 04
pub use buffer::pool::{BufferPool, PageGuard};
// @stage 04
pub use buffer::replacer::{Fifo, Replacer};
// @stage 05
pub use buffer::replacer::{Lru, TwoQ};

// @stage 06
pub use index::hash::HashIndex;
// @stage 06
pub use index::Index;
// @stage 06
pub use catalog::IndexInfo;
// @stage 07
pub use index::btree::node::{Node, NodeKind};
// @stage 07
pub use index::btree::tree::BTree;
// @stage 07
pub use index::RangeIndex;

// @stage 09
pub use exec::expr::{BinaryOp, Expr};
// @stage 09
pub use exec::filter::Filter;
// @stage 09
pub use exec::project::Project;
// @stage 09
pub use exec::scan::SeqScan;
// @stage 09
pub use exec::{ExecCtx, Executor};
// @stage 09
pub use plan::physical::{JoinKind, PhysicalPlan};

// @stage 10
pub use exec::aggregate::{AggregateExpr, AggregateFunc, HashAggregate};
// @stage 10
pub use exec::modify::{Delete, Insert};
// @stage 10
pub use exec::sort::{ExternalSort, SortKey};

// @stage 11
pub use exec::join::block_nl::BlockNestedLoopJoin;
// @stage 11
pub use exec::join::hash::HashJoin;
// @stage 11
pub use exec::join::index_nl::IndexNestedLoopJoin;
// @stage 11
pub use exec::join::nested_loop::NestedLoopJoin;
// @stage 11
pub use exec::join::sort_merge::SortMergeJoin;

// @stage 12
pub use optimizer::stats::{analyze, Bucket, ColumnStats, Histogram, TableStats};

// @stage 13
pub use exec::scan::IndexScan;
// @stage 13
pub use optimizer::access::{choose_access_path, AccessKind, AccessPath};
// @stage 13
pub use optimizer::rewrite::{prune_columns, pushdown};
// @stage 13
pub use plan::logical::LogicalPlan;

// @stage 14
pub use optimizer::cost::CostModel;
// @stage 14
pub use optimizer::join_order::{dp_join_order, JoinRelation};

// @stage 15
pub use txn::deadlock::WaitsFor;
// @stage 15
pub use txn::lock::{LockManager, LockMode};
// @stage 15
pub use txn::{Txn, TxnId, TxnManager, TxnState};

// @stage 16
pub use txn::mvcc::{visibility, Snapshot, Version, VersionChain};

// @stage 17
pub use recovery::log::{LogEntry, LogManager, LogRecord, Lsn};

// @stage 18
pub use recovery::aries::{
    analysis, checkpoint, redo, undo, ActiveTxn, Analysis, Checkpoint, DirtyPage,
};

// @stage 19
pub use sql::binder::Binder;
// @stage 19
pub use sql::lexer::{Lexer, Token, TokenKind};
// @stage 19
pub use sql::parser::{DeleteStatement, InsertStatement, Parser, SelectStatement, Statement};
