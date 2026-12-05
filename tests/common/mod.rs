//! Shared test harness: temporary
//! directories, fixtures and the deterministic scheduler used from stage 15.
//!
//! The crate has no dev-dependencies, so the
//! temporary directory is built from `std` and removed on drop. The scheduler
//! is deterministic on purpose: concurrency lessons run fixed interleavings
//! instead of threads.

#![allow(dead_code)]

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use minidb::catalog::{Catalog, TableId};
use minidb::storage::disk::PageSource;
use minidb::storage::heap::{AccessCtx, HeapFile};
use minidb::storage::page::{PageId, RecordId, PAGE_SIZE};
use minidb::types::Schema;
use minidb::{BufferPool, DiskManager, Result, Tuple};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

/// A temporary directory that removes itself on drop.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Create a fresh, uniquely named directory under the system temp dir.
    pub fn new(label: &str) -> Self {
        let unique = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("minidb-{label}-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&path).expect("create the temporary directory");
        TempDir { path }
    }

    /// The directory's path.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// A temporary database directory plus the handles a stage test usually needs.
pub struct Fixture {
    dir: TempDir,
}

impl Fixture {
    /// Create a fixture labelled `name`.
    pub fn new(name: &str) -> Self {
        Fixture {
            dir: TempDir::new(name),
        }
    }

    /// The directory a test may write into.
    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// A disk manager over `data.db` in the fixture directory.
    pub fn disk(&self) -> Rc<DiskManager> {
        let disk = DiskManager::open(&self.path().join("data.db")).expect("open the page file");
        Rc::new(disk)
    }

    /// A buffer pool over the fixture's disk manager.
    pub fn pool(&self, capacity: usize) -> Rc<BufferPool> {
        let pool = BufferPool::new(self.disk(), capacity).expect("create the buffer pool");
        Rc::new(pool)
    }
}

/// A `PageSource` wrapper that counts the reads and writes reaching disk.
pub struct CountingSource {
    disk: Rc<DiskManager>,
    reads: Cell<u64>,
    writes: Cell<u64>,
}

impl CountingSource {
    /// Wrap the fixture's disk manager.
    pub fn wrap(disk: Rc<DiskManager>) -> Rc<Self> {
        Rc::new(CountingSource {
            disk,
            reads: Cell::new(0),
            writes: Cell::new(0),
        })
    }

    /// Page reads that reached the wrapped disk (one per pool miss).
    pub fn reads(&self) -> u64 {
        self.reads.get()
    }

    /// Page writes that reached the wrapped disk (write-backs and flushes).
    pub fn writes(&self) -> u64 {
        self.writes.get()
    }

    /// The wrapped disk manager.
    pub fn disk(&self) -> &Rc<DiskManager> {
        &self.disk
    }
}

impl PageSource for CountingSource {
    fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        self.reads.set(self.reads.get() + 1);
        self.disk.read_page(page_id)
    }

    fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        self.writes.set(self.writes.get() + 1);
        self.disk.write_page(page_id, data)
    }

    fn allocate(&self) -> Result<PageId> {
        self.disk.allocate()
    }

    fn page_count(&self) -> Result<u32> {
        self.disk.page_count()
    }
}

/// A disk with `pages` allocated pages; each page's first byte is its page id.
pub fn seeded_source(fixture: &Fixture, pages: u32) -> Rc<CountingSource> {
    let disk = fixture.disk();
    for index in 0..pages {
        let page_id = disk.allocate().expect("allocate a page");
        let mut bytes = [0u8; PAGE_SIZE];
        bytes[0] = index as u8;
        disk.write_page(page_id, &bytes).expect("write a page");
    }
    CountingSource::wrap(disk)
}

/// A deterministic interleaving: the actor to run at each step.
#[derive(Clone, Debug, Default)]
pub struct Scheduler {
    schedule: Vec<usize>,
    position: usize,
}

impl Scheduler {
    /// Build a scheduler from an explicit actor sequence.
    pub fn new(schedule: Vec<usize>) -> Self {
        Scheduler {
            schedule,
            position: 0,
        }
    }

    /// The next actor to run, or `None` when the schedule is exhausted.
    pub fn next_actor(&mut self) -> Option<usize> {
        let actor = self.schedule.get(self.position).copied();
        if actor.is_some() {
            self.position += 1;
        }
        actor
    }

    /// Whether every scheduled step has run.
    pub fn is_done(&self) -> bool {
        self.position >= self.schedule.len()
    }
}

/// A table seeded through one buffer pool: the handles a query test needs.
pub struct SeededTable {
    /// The pool every operator shares.
    pub pool: Rc<BufferPool>,
    /// The catalog that knows the table.
    pub catalog: Rc<std::cell::RefCell<Catalog>>,
    /// The table id.
    pub table: TableId,
    /// The heap, inserted through the same pool as the scans.
    pub heap: HeapFile,
    /// The RID of each inserted row, in input order.
    pub rids: Vec<RecordId>,
}

/// Create a table and insert `rows`, using `capacity` pool frames.
pub fn seeded_table(
    fixture: &Fixture,
    capacity: usize,
    name: &str,
    schema: Schema,
    rows: &[Tuple],
) -> SeededTable {
    let pool = fixture.pool(capacity);
    let source: Rc<dyn PageSource> = pool.clone();
    let heap = HeapFile::create(source).expect("create the heap");
    let access = AccessCtx::new();
    let mut rids = Vec::new();
    for row in rows {
        let bytes = row.encode(&schema).expect("encode a row");
        rids.push(heap.insert(&access, &bytes).expect("insert a row"));
    }
    let catalog = Rc::new(std::cell::RefCell::new(Catalog::new()));
    let table = catalog
.borrow_mut()
.create_table(name, schema, heap.first_page())
.expect("register the table");
    SeededTable {
        pool,
        catalog,
        table,
        heap,
        rids,
    }
}
