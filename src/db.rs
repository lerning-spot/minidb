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
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }
}

/// The heap root a statement writes to: `None` for a read.
fn write_target(statement: &Statement, catalog: &Catalog) -> Option<PageId> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// Every page on the heap chain rooted at `root`, walking `next_page` links
/// through the pool. The walk caps at the file's page count so a corrupt
/// chain errors instead of looping.
fn heap_pages(pool: &BufferPool, root: PageId) -> Result<Vec<PageId>> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}

/// The before-image of every page on the heap chain rooted at `root`.
fn heap_snapshot(
    pool: &BufferPool,
    root: PageId,
) -> Result<std::collections::BTreeMap<PageId, [u8; PAGE_SIZE]>> {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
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
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}
