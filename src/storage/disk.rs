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
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let file = OpenOptions::new()
.read(true)
.write(true)
.create(true)
.truncate(false)
.open(path)?;
        let length = file.metadata()?.len();
        let length = usize::try_from(length)
.map_err(|_| Error::Corrupt("the page file is too large".to_string()))?;
        if length % PAGE_SIZE != 0 {
            return Err(Error::Corrupt(format!(
                "{path:?} is {length} bytes, not a whole number of {PAGE_SIZE}-byte pages"
            )));
        }
        let pages = u32::try_from(length / PAGE_SIZE)
.map_err(|_| Error::Corrupt("the page file has too many pages".to_string()))?;
        Ok(DiskManager {
            file: RefCell::new(file),
            path: path.to_path_buf(),
            pages: Cell::new(pages),
        })
        // @stage 03 solution end
    }

    /// Read one page into its byte array.
    pub fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        // @stage 03 solution begin
        if page_id.value() >= self.pages.get() {
            return Err(Error::NotFound);
        }
        let mut bytes = [0u8; PAGE_SIZE];
        let mut file = self.file.borrow_mut();
        file.seek(SeekFrom::Start(
            u64::from(page_id.value()) * PAGE_SIZE as u64,
        ))?;
        file.read_exact(&mut bytes)?;
        Ok(bytes)
        // @stage 03 solution end
    }

    /// Write one page at its offset.
    pub fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        // @stage 03 solution begin
        if page_id.value() >= self.pages.get() {
            return Err(Error::NotFound);
        }
        let mut file = self.file.borrow_mut();
        file.seek(SeekFrom::Start(
            u64::from(page_id.value()) * PAGE_SIZE as u64,
        ))?;
        file.write_all(data)?;
        Ok(())
        // @stage 03 solution end
    }

    /// Allocate the next page id.
    pub fn allocate(&self) -> Result<PageId> {
        // @stage 03 solution begin
        let page = self.pages.get();
        let next = page.checked_add(1).ok_or(Error::Full)?;
        let length = u64::from(next) * PAGE_SIZE as u64;
        let file = self.file.borrow();
        file.set_len(length)?;
        self.pages.set(next);
        Ok(PageId(page))
        // @stage 03 solution end
    }

    /// The number of pages in the file.
    pub fn page_count(&self) -> Result<u32> {
        // @stage 03 solution begin
        Ok(self.pages.get())
        // @stage 03 solution end
    }

    /// Force the file's contents to stable storage.
    pub fn sync(&self) -> Result<()> {
        // @stage 03 solution begin
        let mut file = self.file.borrow_mut();
        file.flush()?;
        file.sync_all()?;
        Ok(())
        // @stage 03 solution end
    }

    /// The file's path.
    pub fn path(&self) -> &Path {
        // @stage 03 solution begin
        &self.path
        // @stage 03 solution end
    }
}

// @stage 03
impl PageSource for DiskManager {
    fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        // @stage 03 solution begin
        DiskManager::read_page(self, page_id)
        // @stage 03 solution end
    }

    fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        // @stage 03 solution begin
        DiskManager::write_page(self, page_id, data)
        // @stage 03 solution end
    }

    fn allocate(&self) -> Result<PageId> {
        // @stage 03 solution begin
        DiskManager::allocate(self)
        // @stage 03 solution end
    }

    fn page_count(&self) -> Result<u32> {
        // @stage 03 solution begin
        DiskManager::page_count(self)
        // @stage 03 solution end
    }
}
