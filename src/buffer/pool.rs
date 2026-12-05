//! The buffer pool: frames, a page table, pin counts and dirty bits
//!
//! Methods take `&self` and use interior mutability, so indexes, executors and
//! recovery share one pool through `&BufferPool`. [`PageGuard`]
//! unpins on `Drop`, so pin discipline lives in one place.

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::rc::Rc;

use crate::buffer::replacer::Replacer;
use crate::error::{Error, Result};
use crate::recovery::log::LogManager;
use crate::storage::disk::PageSource;
use crate::storage::page::{PageId, SlottedPage, PAGE_SIZE};

struct Frame {
    // Pin and dirty metadata live in `Cell`s, apart from the page bytes. A
    // guard drop or a re-fetch therefore never borrows bytes another guard on
    // the same frame is reading or writing.
    page_id: Cell<Option<PageId>>,
    pin_count: Cell<usize>,
    dirty: Cell<bool>,
    data: RefCell<[u8; PAGE_SIZE]>,
}

struct PoolInner {
    page_table: std::collections::BTreeMap<PageId, usize>,
    replacer: Box<dyn Replacer>,
    hits: u64,
    misses: u64,
    log: Option<Rc<LogManager>>,
}

// @stage 04
/// A fixed-size cache of pages above a [`PageSource`].
pub struct BufferPool {
    inner: RefCell<PoolInner>,
    // Frame metadata is separate from the page bytes, and each frame's bytes
    // have their own `RefCell`: dropping a guard only touches `Cell`s, so it
    // can never collide with a `data()`/`data_mut()` borrow on the same frame.
    frames: Vec<Frame>,
    source: Rc<dyn PageSource>,
    capacity: usize,
}

// @stage 04
impl BufferPool {
    /// Create a pool of `capacity` frames using FIFO replacement.
    pub fn new(source: Rc<dyn PageSource>, capacity: usize) -> Result<Self> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// Fetch a page, pinning its frame.
    pub fn fetch(&self, page_id: PageId) -> Result<PageGuard<'_>> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// Allocate a fresh page and pin its frame.
    pub fn new_page(&self) -> Result<PageGuard<'_>> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// Unpin a page; `dirty` records whether its bytes changed.
    pub fn unpin(&self, page_id: PageId, dirty: bool) -> Result<()> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// Write one page back to its source and clear its dirty bit.
    ///
    /// Fails with [`Error::Invalid`] while a guard holds a mutable borrow of
    /// the page: the bytes are changing under us, so there is no stable image
    /// to write.
    pub fn flush(&self, page_id: PageId) -> Result<()> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// Write every dirty page back to its source.
    ///
    /// A frame whose bytes a guard holds mutably is skipped: the write would
    /// race a page that is still being modified. It stays dirty, so a later
    /// flush writes it.
    pub fn flush_all(&self) -> Result<()> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// The number of frames.
    pub fn capacity(&self) -> usize {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// The number of currently pinned frames.
    pub fn pinned_count(&self) -> usize {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// Hits divided by total fetches, or 0 before the first fetch.
    pub fn hit_ratio(&self) -> f64 {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    // @stage 05
    /// Create a pool with a chosen replacement policy.
    pub fn with_replacer(
        source: Rc<dyn PageSource>,
        capacity: usize,
        replacer: Box<dyn Replacer>,
    ) -> Result<Self> {
        // @stage 05 solution begin
            todo!("stage 05: add LRU and 2Q and choose a victim")
        // @stage 05 solution end
    }

    // @stage 17
    /// Attach the write-ahead log so a page write checks `page_lsn` first.
    pub fn set_log_manager(&self, log: Rc<LogManager>) {
        // @stage 17 solution begin
            todo!("stage 17: append and flush log records before page writes")
        // @stage 17 solution end
    }
}

// @stage 04
impl BufferPool {
    fn build(
        source: Rc<dyn PageSource>,
        capacity: usize,
        replacer: Box<dyn Replacer>,
    ) -> Result<Self> {
        if capacity == 0 {
            return Err(Error::Invalid(
                "a buffer pool needs at least one frame".to_string(),
            ));
        }
        let frames = (0..capacity)
.map(|_| Frame {
                page_id: Cell::new(None),
                pin_count: Cell::new(0),
                dirty: Cell::new(false),
                data: RefCell::new([0u8; PAGE_SIZE]),
            })
.collect();
        Ok(BufferPool {
            inner: RefCell::new(PoolInner {
                page_table: std::collections::BTreeMap::new(),
                replacer,
                hits: 0,
                misses: 0,
                log: None,
            }),
            frames,
            source,
            capacity,
        })
    }

    /// A free frame, or the replacer's victim when the pool is full.
    fn claim_frame(&self, inner: &mut PoolInner) -> Result<usize> {
        if let Some(frame_id) = self
.frames
.iter()
.position(|frame| frame.page_id.get().is_none())
        {
            return Ok(frame_id);
        }
        inner.replacer.pick_victim().ok_or(Error::Full)
    }

    /// Write a dirty victim back and detach its old page from the frame.
    fn evict_frame(&self, inner: &mut PoolInner, frame_id: usize) -> Result<()> {
        let frame = &self.frames[frame_id];
        let Some(old_page) = frame.page_id.get() else {
            return Ok(());
        };
        let written = match frame.data.try_borrow() {
            Ok(data) if frame.dirty.get() => self.write_back(inner, old_page, &data),
            Ok(_) => Ok(()),
            Err(_) => Err(Error::Invalid(format!(
                "page {} has a live write borrow",
                old_page.value()
            ))),
        };
        if let Err(error) = written {
            // The victim is still resident (its page table row was not
            // touched), but `pick_victim` already removed it from the
            // replacer. Put it back so a later fetch can retry the eviction
            // instead of failing with `Error::Full`.
            inner.replacer.record_access(frame_id);
            inner.replacer.set_evictable(frame_id, true);
            return Err(error);
        }
        inner.page_table.remove(&old_page);
        inner.replacer.remove(frame_id);
        frame.page_id.set(None);
        frame.pin_count.set(0);
        frame.dirty.set(false);
        Ok(())
    }

    /// Write a page to its source, honouring the WAL rule once a log is
    /// attached: a page may not be written while its `page_lsn` is newer than
    /// the log's flushed LSN (stage 17).
    fn write_back(&self, inner: &PoolInner, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        if let Some(log) = &inner.log {
            let page_lsn = SlottedPage::from_bytes(*data).page_lsn();
            let flushed = log.flushed_lsn();
            if page_lsn > flushed {
                return Err(Error::Invalid(format!(
                    "page {} may not be written: page_lsn {page_lsn} is beyond flushed LSN {flushed}",
                    page_id.value()
                )));
            }
        }
        self.source.write_page(page_id, data)
    }

    /// Decrement a frame's pin count and make it evictable at zero.
    fn unpin_frame(&self, frame_id: usize, dirty: bool) -> Result<()> {
        let frame = &self.frames[frame_id];
        if frame.pin_count.get() == 0 {
            return Err(Error::Invalid("the frame is not pinned".to_string()));
        }
        frame.pin_count.set(frame.pin_count.get() - 1);
        frame.dirty.set(frame.dirty.get() || dirty);
        if frame.pin_count.get() == 0 {
            self.inner
.borrow_mut()
.replacer
.set_evictable(frame_id, true);
        }
        Ok(())
    }
}

// @stage 04
impl PageSource for BufferPool {
    fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    fn allocate(&self) -> Result<PageId> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    fn page_count(&self) -> Result<u32> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }
}

// @stage 04
/// A pinned page frame. Dropping the guard unpins the frame.
pub struct PageGuard<'a> {
    pool: &'a BufferPool,
    page_id: PageId,
    frame_id: usize,
    dirty: Cell<bool>,
}

// @stage 04
impl PageGuard<'_> {
    /// The page this guard pins.
    pub fn page_id(&self) -> PageId {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// The frame holding the page.
    pub fn frame_id(&self) -> usize {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// The page bytes.
    pub fn data(&self) -> Ref<'_, [u8; PAGE_SIZE]> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// The page bytes, mutably. Marks the frame dirty.
    pub fn data_mut(&self) -> RefMut<'_, [u8; PAGE_SIZE]> {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// The page's reserved LSN.
    pub fn lsn(&self) -> u64 {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// Set the page's reserved LSN.
    pub fn set_lsn(&self, lsn: u64) {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }

    /// Mark the frame dirty without changing it.
    pub fn mark_dirty(&self) {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }
}

// @stage 04
impl Drop for PageGuard<'_> {
    fn drop(&mut self) {
        // @stage 04 solution begin
            todo!("stage 04: fetch pages into frames and unpin them safely")
        // @stage 04 solution end
    }
}
