//! Heap files: unordered collections of slotted pages, plus the free-space map
//! that decides where the next tuple goes.
//!
//! Mutations take an [`AccessCtx`]. The type is empty at stage 3; stage 15 adds
//! transaction fields and stage 16 versions, so lock acquisition and version
//! creation hook in without changing these signatures. The log is attached on
//! `ExecCtx` and enforced by the buffer pool's write path, not here.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::error::{Error, Result};
use crate::storage::disk::PageSource;
use crate::storage::page::{PageId, RecordId, SlotId, SlottedPage};
use crate::txn::lock::{LockManager, LockMode};
use crate::txn::mvcc::VersionStore;
use crate::txn::TxnId;

// @stage 03
/// Per-page free-space accounting, used to choose an insert target.
#[derive(Clone, Debug)]
pub struct FreeSpaceMap {
    /// Free bytes by page id.
    pub pages: BTreeMap<PageId, usize>,
}

// @stage 03
impl FreeSpaceMap {
    /// An empty map.
    pub fn new() -> Self {
        // @stage 03 solution begin
        FreeSpaceMap {
            pages: BTreeMap::new(),
        }
        // @stage 03 solution end
    }

    /// The last recorded free space for a page.
    pub fn free_space(&self, page_id: PageId) -> Option<usize> {
        // @stage 03 solution begin
        self.pages.get(&page_id).copied()
        // @stage 03 solution end
    }

    /// Record a page's free space after an insert or delete.
    pub fn update(&mut self, page_id: PageId, free: usize) {
        // @stage 03 solution begin
        self.pages.insert(page_id, free);
        // @stage 03 solution end
    }

    /// Forget a page that has been retired.
    pub fn remove(&mut self, page_id: PageId) {
        // @stage 03 solution begin
        self.pages.remove(&page_id);
        // @stage 03 solution end
    }
}

// @stage 03
impl Default for FreeSpaceMap {
    fn default() -> Self {
        // @stage 03 solution begin
        FreeSpaceMap::new()
        // @stage 03 solution end
    }
}

// @stage 03
/// The context a heap access runs under.
///
/// It is empty until stage 15, then carries the transaction id the `ExecCtx`
/// seam supplies plus optional lock and version handles. The heap consults it
/// at every mutation, so lock acquisition (stage 15) and version creation
/// (stage 16) need no signature change.
#[derive(Clone)]
#[non_exhaustive]
pub struct AccessCtx {
    txn: Option<TxnId>,
    locks: Option<Rc<LockManager>>,
    versions: Option<Rc<RefCell<VersionStore>>>,
}

// @stage 03
impl AccessCtx {
    /// The empty stage-3 context.
    pub fn new() -> Self {
        // @stage 03 solution begin
        AccessCtx {
            txn: None,
            locks: None,
            versions: None,
        }
        // @stage 03 solution end
    }

    // Seam plumbing, not an exercise: these bodies stay out of `solution`
    // regions so every skeleton from stage 3 can call them. The `@stage`
    // markers below still place the signatures in the API snapshots.
    // @stage 15
    /// Attach the transaction that owns this access.
    pub fn with_transaction(self, txn: TxnId) -> Self {
        AccessCtx {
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
        AccessCtx {
            locks: Some(locks),
..self
        }
    }

    // @stage 15
    /// The attached lock manager, if any.
    pub fn locks(&self) -> Option<&Rc<LockManager>> {
        self.locks.as_ref()
    }

    // @stage 16
    /// Attach the version store a write records into.
    pub fn with_versions(self, versions: Rc<RefCell<VersionStore>>) -> Self {
        AccessCtx {
            versions: Some(versions),
..self
        }
    }

    // @stage 16
    /// The attached version store, if any.
    pub fn versions(&self) -> Option<&Rc<RefCell<VersionStore>>> {
        self.versions.as_ref()
    }
}

// @stage 03
impl Default for AccessCtx {
    fn default() -> Self {
        // @stage 03 solution begin
        AccessCtx::new()
        // @stage 03 solution end
    }
}

/// The name a lock uses for one heap page. Page ids are unique inside a
/// database, so the page alone names the resource.
fn page_resource(page: PageId) -> String {
    format!("page-{}", page.value())
}

/// Acquire `mode` on one page when the context carries a transaction and a
/// lock manager. A context without either is the stage-3 behaviour: no locking.
fn acquire_page_lock(access: &AccessCtx, page: PageId, mode: LockMode) -> Result<()> {
    match (access.locks(), access.transaction()) {
        (Some(locks), Some(txn)) => locks.acquire(txn, &page_resource(page), mode),
        _ => Ok(()),
    }
}

// @stage 03
/// A heap file: insert, fetch by RID, delete, and scan.
pub struct HeapFile {
    source: Rc<dyn PageSource>,
    first_page: PageId,
    free_space: RefCell<FreeSpaceMap>,
}

// @stage 03
impl HeapFile {
    /// Create a heap file with its first page.
    pub fn create(source: Rc<dyn PageSource>) -> Result<Self> {
        // @stage 03 solution begin
        let first_page = source.allocate()?;
        let page = SlottedPage::new();
        source.write_page(first_page, page.as_bytes())?;
        let mut free_space = FreeSpaceMap::new();
        free_space.update(first_page, page.free_space());
        Ok(HeapFile {
            source,
            first_page,
            free_space: RefCell::new(free_space),
        })
        // @stage 03 solution end
    }

    /// Open an existing heap file whose first page is `first_page`.
    pub fn open(source: Rc<dyn PageSource>, first_page: PageId) -> Result<Self> {
        // @stage 03 solution begin
        let free_space = collect_free_space(source.as_ref(), first_page)?;
        Ok(HeapFile {
            source,
            first_page,
            free_space: RefCell::new(free_space),
        })
        // @stage 03 solution end
    }

    /// The first page of the heap.
    pub fn first_page(&self) -> PageId {
        // @stage 03 solution begin
        self.first_page
        // @stage 03 solution end
    }

    /// The number of pages the heap spans, including retired ones.
    pub(crate) fn page_count(&self) -> usize {
        // @stage 12 solution begin
            todo!("stage 12: build table statistics and equi-depth histograms")
        // @stage 12 solution end
    }

    /// Insert one encoded tuple and return its stable RID.
    pub fn insert(&self, ctx: &AccessCtx, tuple: &[u8]) -> Result<RecordId> {
        // @stage 03 solution begin
        let needed = 4 + tuple.len();
        let target = self
.free_space
.borrow()
.pages
.iter()
.find(|(_, free)| **free >= needed)
.map(|(page, _)| *page);

        let page_id = match target {
            Some(page_id) => page_id,
            None => self.allocate_page()?,
        };
        acquire_page_lock(ctx, page_id, LockMode::Exclusive)?;

        let mut page = SlottedPage::from_bytes(self.source.read_page(page_id)?);
        let slot = page.insert(tuple)?;
        self.source.write_page(page_id, page.as_bytes())?;
        self.free_space
.borrow_mut()
.update(page_id, page.free_space());

        let rid = RecordId::new(page_id, slot);
        if let (Some(versions), Some(writer)) = (ctx.versions(), ctx.transaction()) {
            versions
.borrow_mut()
.insert(rid, writer, writer, tuple.to_vec());
        }
        Ok(rid)
        // @stage 03 solution end
    }

    /// Fetch one tuple by RID.
    pub fn get(&self, ctx: &AccessCtx, rid: RecordId) -> Result<Vec<u8>> {
        // @stage 03 solution begin
        acquire_page_lock(ctx, rid.page, LockMode::Shared)?;
        let page = SlottedPage::from_bytes(self.source.read_page(rid.page)?);
        Ok(page.get(rid.slot)?.to_vec())
        // @stage 03 solution end
    }

    /// Delete one tuple by RID.
    pub fn delete(&self, ctx: &AccessCtx, rid: RecordId) -> Result<bool> {
        // @stage 03 solution begin
        acquire_page_lock(ctx, rid.page, LockMode::Exclusive)?;
        let mut page = SlottedPage::from_bytes(self.source.read_page(rid.page)?);
        let deleted = page.delete(rid.slot)?;
        if deleted {
            self.source.write_page(rid.page, page.as_bytes())?;
            self.free_space
.borrow_mut()
.update(rid.page, page.free_space());
        }
        Ok(deleted)
        // @stage 03 solution end
    }

    /// Scan every live tuple in the heap.
    pub fn scan(&self, ctx: &AccessCtx) -> Result<HeapScan> {
        // @stage 03 solution begin
        acquire_page_lock(ctx, self.first_page, LockMode::Shared)?;
        Ok(HeapScan {
            source: Rc::clone(&self.source),
            access: ctx.clone(),
            page: Some(self.first_page),
            slot: SlotId(0),
            visited: 0,
            visited_limit: self.source.page_count()?,
        })
        // @stage 03 solution end
    }
}

// @stage 03
impl HeapFile {
    fn allocate_page(&self) -> Result<PageId> {
        let last_page = self
.free_space
.borrow()
.pages
.keys()
.next_back()
.copied()
.unwrap_or(self.first_page);
        let page_id = self.source.allocate()?;

        let mut last = SlottedPage::from_bytes(self.source.read_page(last_page)?);
        last.set_next_page(Some(page_id));
        self.source.write_page(last_page, last.as_bytes())?;
        self.free_space
.borrow_mut()
.update(last_page, last.free_space());

        let page = SlottedPage::new();
        self.source.write_page(page_id, page.as_bytes())?;
        self.free_space
.borrow_mut()
.update(page_id, page.free_space());
        Ok(page_id)
    }
}

fn collect_free_space(source: &dyn PageSource, first_page: PageId) -> Result<FreeSpaceMap> {
    let mut free_space = FreeSpaceMap::new();
    let mut current = Some(first_page);
    let mut seen = BTreeSet::new();
    while let Some(page_id) = current {
        if !seen.insert(page_id) {
            return Err(Error::Corrupt(format!(
                "the heap page chain loops back to {}",
                page_id.value()
            )));
        }
        let page = SlottedPage::from_bytes(source.read_page(page_id)?);
        free_space.update(page_id, page.free_space());
        current = page.next_page();
    }
    Ok(free_space)
}

// @stage 03
/// A full heap scan: `(RID, encoded tuple)` pairs.
pub struct HeapScan {
    source: Rc<dyn PageSource>,
    access: AccessCtx,
    page: Option<PageId>,
    slot: SlotId,
    visited: u32,
    visited_limit: u32,
}

// @stage 03
impl Iterator for HeapScan {
    type Item = Result<(RecordId, Vec<u8>)>;

    fn next(&mut self) -> Option<Self::Item> {
        // @stage 03 solution begin
        loop {
            let page_id = self.page?;
            let page = match self.source.read_page(page_id) {
                Ok(bytes) => SlottedPage::from_bytes(bytes),
                Err(error) => {
                    self.page = None;
                    return Some(Err(error));
                }
            };

            if usize::from(self.slot.value()) >= usize::from(page.slot_count_for_scan()) {
                self.slot = SlotId(0);
                let next = page.next_page();
                if let Some(next_page) = next {
                    if let Err(error) = acquire_page_lock(&self.access, next_page, LockMode::Shared)
                    {
                        self.page = None;
                        return Some(Err(error));
                    }
                }
                self.page = next;
                self.visited += 1;
                if self.visited > self.visited_limit.saturating_add(1) {
                    self.page = None;
                    return Some(Err(Error::Corrupt(
                        "the heap page chain does not end".to_string(),
                    )));
                }
                continue;
            }

            let slot = self.slot;
            self.slot = SlotId(slot.value().saturating_add(1));
            match page.get(slot) {
                Ok(tuple) => return Some(Ok((RecordId::new(page_id, slot), tuple.to_vec()))),
                Err(Error::NotFound) => continue,
                Err(error) => {
                    self.page = None;
                    return Some(Err(error));
                }
            }
        }
        // @stage 03 solution end
    }
}
