//! Page-granular file I/O.
//!
//! [`PageSource`] is the seam that lets [`crate::storage::heap::HeapFile`] be
//! written at stage 3 against the disk manager and then run at stage 4 and
//! later through the buffer pool without changing a signature: the buffer pool
//! implements the same trait.

use std::cell::{Cell, RefCell};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::storage::page::{PageId, PAGE_SIZE};

// @stage 03
/// A page-granular store: a raw file, or the buffer pool above it.
pub trait PageSource {
    /// Read one page.
    fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]>;

    /// Write one page.
    fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()>;

    /// Allocate the next page id.
    fn allocate(&self) -> Result<PageId>;

    /// The page id one past the highest allocated page.
    fn page_count(&self) -> Result<u32>;
}

// @stage 03
/// A file of fixed-size pages. Page id N is bytes `N * PAGE_SIZE..`.
pub struct DiskManager {
    file: RefCell<File>,
    path: PathBuf,
    pages: Cell<u32>,
}

// @stage 03
impl DiskManager {
    /// Open (or create) the file at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    /// Read one page into its byte array.
    pub fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    /// Write one page at its offset.
    pub fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    /// Allocate the next page id.
    pub fn allocate(&self) -> Result<PageId> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    /// The number of pages in the file.
    pub fn page_count(&self) -> Result<u32> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    /// Force the file's contents to stable storage.
    pub fn sync(&self) -> Result<()> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    /// The file's path.
    pub fn path(&self) -> &Path {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }
}

// @stage 03
impl PageSource for DiskManager {
    fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    fn allocate(&self) -> Result<PageId> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }

    fn page_count(&self) -> Result<u32> {
        // @stage 03 solution begin
            todo!("stage 03: read pages from disk, heap them, and record them in the catalog")
        // @stage 03 solution end
    }
}
