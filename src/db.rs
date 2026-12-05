//! The database handle. It opens the file,
//! owns the buffer pool, the catalog and the transaction manager, and grows:
//! stage 9 adds `run`, stage 15 `begin`, stage 19 `execute`.

use std::cell::{OnceCell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use crate::buffer::pool::BufferPool;
use crate::catalog::{Catalog, TableId, TableInfo};
use crate::error::Result;
use crate::exec::ExecCtx;
use crate::optimizer::rewrite::pushdown;
use crate::plan::logical::build;
use crate::plan::physical::PhysicalPlan;
use crate::recovery::aries;
use crate::recovery::log::{LogManager, LogRecord};
use crate::sql::binder::Binder;
use crate::sql::parser::{Parser, Statement};
use crate::storage::disk::{DiskManager, PageSource};
use crate::storage::page::{PageId, SlottedPage, PAGE_SIZE};
use crate::tuple::Tuple;
use crate::txn::{TxnId, TxnManager};
use crate::types::Schema;

// @stage 03
/// One open `minidb` database.
pub struct Database {
    /// Where the database lives; nothing reads it yet, but a file-backed log
    /// or checkpoint would go under it.
    #[allow(dead_code)]
    path: PathBuf,
    disk: Rc<DiskManager>,
    /// The buffer pool arrives with stage 4; stages 1–3 work page by page.
    pool: RefCell<Option<Rc<BufferPool>>>,
    catalog: Rc<RefCell<Catalog>>,
    /// Transactions arrive with stage 15; first `begin` creates the manager.
    transactions: OnceCell<TxnManager>,
    /// The log arrives with stage 19; first `execute` creates the manager.
    log: OnceCell<Rc<LogManager>>,
}

// @stage 03
impl Database {
    /// Open (or create) the database at `path`.
    pub fn open(path: &std::path::Path) -> Result<Self> {
        // @stage 03 solution begin
        std::fs::create_dir_all(path)?;
        let disk = Rc::new(DiskManager::open(&path.join("data.db"))?);
        Ok(Database {
            path: path.to_path_buf(),
            disk,
            pool: RefCell::new(None),
            catalog: Rc::new(RefCell::new(Catalog::new())),
            transactions: OnceCell::new(),
            log: OnceCell::new(),
        })
        // @stage 03 solution end
    }

    /// Create a table and return its id.
    pub fn create_table(&self, name: &str, schema: Schema) -> Result<TableId> {
        // @stage 03 solution begin
        if self.catalog.borrow().table(name).is_some() {
            return Err(crate::error::Error::Invalid(format!(
                "table {name:?} already exists"
            )));
        }
        let root_page = self.disk.allocate()?;
        let page = SlottedPage::new();
        self.disk.write_page(root_page, page.as_bytes())?;
        self.catalog
.borrow_mut()
.create_table(name, schema, root_page)
        // @stage 03 solution end
    }

    /// The database's catalog.
    pub fn catalog(&self) -> &Rc<RefCell<Catalog>> {
        // @stage 03 solution begin
        &self.catalog
        // @stage 03 solution end
    }

    /// Look a table up by name.
    pub fn table(&self, name: &str) -> Option<TableInfo> {
        // @stage 03 solution begin
        self.catalog.borrow().table(name).cloned()
        // @stage 03 solution end
    }

    // @stage 09
    /// Run a physical plan and collect its tuples.
    pub fn run(&self, plan: &PhysicalPlan) -> Result<Vec<Tuple>> {
        // @stage 09 solution begin
        let existing = self.pool.borrow().as_ref().map(Rc::clone);
        let pool = match existing {
            Some(pool) => pool,
            None => {
                let pool = Rc::new(BufferPool::new(self.disk.clone(), 64)?);
                *self.pool.borrow_mut() = Some(Rc::clone(&pool));
                pool
            }
        };
        let ctx = ExecCtx::new(pool, Rc::clone(&self.catalog));
        let mut executor = plan.execute(&ctx)?;
        executor.open(&ctx)?;
        let mut rows = Vec::new();
        while let Some(tuple) = executor.next(&ctx)? {
            rows.push(tuple);
        }
        executor.close(&ctx)?;
        Ok(rows)
        // @stage 09 solution end
    }

    // @stage 15
    /// Begin a transaction.
    pub fn begin(&self) -> Result<TxnId> {
        // @stage 15 solution begin
        Ok(self.transactions.get_or_init(TxnManager::new).begin())
        // @stage 15 solution end
    }

    // @stage 15
    /// Commit a transaction begun through this database.
    pub fn commit(&self, id: TxnId) -> Result<()> {
        // @stage 15 solution begin
        self.transactions
.get()
.ok_or(crate::error::Error::NotFound)?
.commit(id)
        // @stage 15 solution end
    }

    // @stage 15
    /// Abort a transaction begun through this database.
    pub fn abort(&self, id: TxnId) -> Result<()> {
        // @stage 15 solution begin
        self.transactions
.get()
.ok_or(crate::error::Error::NotFound)?
.abort(id)
        // @stage 15 solution end
    }

    // @stage 19
    /// Parse, bind, optimize and run one SQL statement.
    ///
    /// The statement flows through every layer the track built: [`Lexer`]
    /// (inside [`Parser::new`]) → [`Parser::parse_statement`] →
    /// [`Binder::bind`] → [`pushdown`] → [`build`] → the executors — all of it
    /// inside one transaction. `Begin` lands before parsing starts; a writing
    /// statement appends an `Update` record per changed heap page before its
    /// `Commit`, and any failure appends `Abort` and runs the stage-18 undo
    /// path over those updates, so a failed statement leaves no partial write.
    ///
    /// [`Lexer`]: crate::sql::lexer::Lexer
    pub fn execute(&self, sql: &str) -> Result<Vec<Tuple>> {
        // @stage 19 solution begin
        // The transaction covers the whole pipeline: Begin lands before the
        // front end runs, and every later failure aborts.
        let txn = self.begin()?;
        let log = self.log.get_or_init(|| Rc::new(LogManager::new()));
        let mut last_lsn = match log.append(LogRecord::Begin { txn, prev: 0 }) {
            Ok(lsn) => lsn,
            Err(error) => {
                let _ = self.abort(txn);
                return Err(error);
            }
        };
        // Before-images of the heap a writing statement touches, plus the
        // heap's root page. The error branch turns the differences into
        // Update records and lets undo restore them.
        let mut before: std::collections::BTreeMap<PageId, [u8; PAGE_SIZE]> =
            std::collections::BTreeMap::new();
        let mut target = None;
        let outcome = (|| -> Result<Vec<Tuple>> {
            // Parse the text into a statement, then bind its names through the
            // catalog: table ids, column positions, literal types.
            let mut parser = Parser::new(sql)?;
            let statement = parser.parse_statement()?;
            let bound = Binder::new(Rc::clone(&self.catalog)).bind(&statement)?;
            // Rewrite the bound plan and choose the physical operators.
            let rewritten = pushdown(bound);
            let physical = build(&rewritten, &self.catalog.borrow())?;
            let existing = self.pool.borrow().as_ref().map(Rc::clone);
            let pool = match existing {
                Some(pool) => pool,
                None => {
                    let pool = Rc::new(BufferPool::new(self.disk.clone(), 64)?);
                    *self.pool.borrow_mut() = Some(Rc::clone(&pool));
                    pool
                }
            };
            pool.set_log_manager(Rc::clone(log));
            target = write_target(&statement, &self.catalog.borrow());
            if let Some(root) = target {
                before = heap_snapshot(&pool, root)?;
            }
            let ctx = ExecCtx::new(Rc::clone(&pool), Rc::clone(&self.catalog))
.with_transaction(txn)
.with_log(Rc::clone(log));
            let mut executor = physical.execute(&ctx)?;
            executor.open(&ctx)?;
            let mut rows = Vec::new();
            while let Some(tuple) = executor.next(&ctx)? {
                rows.push(tuple);
            }
            executor.close(&ctx)?;
            if let Some(root) = target {
                for (page_id, prior, after) in changed_pages(&pool, root, &before)? {
                    last_lsn = log.append(LogRecord::Update {
                        txn,
                        prev: last_lsn,
                        page_id,
                        before: prior,
                        after,
                    })?;
                }
            }
            let commit_lsn = log.append(LogRecord::Commit {
                txn,
                prev: last_lsn,
            })?;
            log.flush(commit_lsn)?;
            Ok(rows)
        })();
        match outcome {
            Ok(rows) => {
                self.commit(txn)?;
                Ok(rows)
            }
            Err(error) => {
                // Log the changes the statement already made so undo can
                // restore each page's before image as a CLR, then append
                // Abort — every failure after Begin leaves the log a chain
                // the stage-18 analysis can read.
                let pool = self.pool.borrow().as_ref().map(Rc::clone);
                if let (Some(root), Some(pool)) = (target, pool.as_deref()) {
                    if let Ok(changed) = changed_pages(pool, root, &before) {
                        for (page_id, prior, after) in changed {
                            match log.append(LogRecord::Update {
                                txn,
                                prev: last_lsn,
                                page_id,
                                before: prior,
                                after,
                            }) {
                                Ok(lsn) => last_lsn = lsn,
                                Err(_) => break,
                            }
                        }
                    }
                }
                if let Ok(lsn) = log.append(LogRecord::Abort {
                    txn,
                    prev: last_lsn,
                }) {
                    let _ = log.flush(lsn);
                }
                if let Some(pool) = pool.as_deref() {
                    let records = log.records();
                    let analysis = aries::analysis(&records, None);
                    let _ = aries::undo(pool, &records, &analysis, log);
                }
                let _ = self.abort(txn);
                Err(error)
            }
        }
        // @stage 19 solution end
    }
}

/// The heap root a statement writes to: `None` for a read.
fn write_target(statement: &Statement, catalog: &Catalog) -> Option<PageId> {
    // @stage 19 solution begin
    let name = match statement {
        Statement::Insert(insert) => &insert.table,
        Statement::Delete(delete) => &delete.table,
        Statement::Select(_) => return None,
    };
    catalog.table(name).map(TableInfo::root_page)
    // @stage 19 solution end
}

/// Every page on the heap chain rooted at `root`, walking `next_page` links
/// through the pool. The walk caps at the file's page count so a corrupt
/// chain errors instead of looping.
fn heap_pages(pool: &BufferPool, root: PageId) -> Result<Vec<PageId>> {
    // @stage 19 solution begin
    let mut pages = Vec::new();
    let limit = pool.page_count()?.saturating_add(1) as usize;
    let mut current = Some(root);
    while let Some(page_id) = current {
        if pages.len() > limit {
            return Err(crate::error::Error::Corrupt(
                "the heap page chain does not end".to_string(),
            ));
        }
        let guard = pool.fetch(page_id)?;
        let next = SlottedPage::from_bytes(*guard.data()).next_page();
        drop(guard);
        pages.push(page_id);
        current = next;
    }
    Ok(pages)
    // @stage 19 solution end
}

/// The before-image of every page on the heap chain rooted at `root`.
fn heap_snapshot(
    pool: &BufferPool,
    root: PageId,
) -> Result<std::collections::BTreeMap<PageId, [u8; PAGE_SIZE]>> {
    // @stage 19 solution begin
    let mut before = std::collections::BTreeMap::new();
    for page_id in heap_pages(pool, root)? {
        before.insert(page_id, *pool.fetch(page_id)?.data());
    }
    Ok(before)
    // @stage 19 solution end
}

/// A `(page, before image, after image)` triple for one `Update` record.
type PageChange = (PageId, Vec<u8>, Vec<u8>);

/// The changes the statement made: every chain page whose bytes differ from
/// `before`, plus pages it appended (whose before image is the empty page
/// `HeapFile` would have written).
fn changed_pages(
    pool: &BufferPool,
    root: PageId,
    before: &std::collections::BTreeMap<PageId, [u8; PAGE_SIZE]>,
) -> Result<Vec<PageChange>> {
    // @stage 19 solution begin
    let mut changed = Vec::new();
    for page_id in heap_pages(pool, root)? {
        let after = *pool.fetch(page_id)?.data();
        let prior = before
.get(&page_id)
.copied()
.unwrap_or_else(|| *SlottedPage::new().as_bytes());
        if after != prior {
            changed.push((page_id, prior.to_vec(), after.to_vec()));
        }
    }
    Ok(changed)
    // @stage 19 solution end
}
