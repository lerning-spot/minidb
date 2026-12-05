//! Fixed-size slotted pages.
//!
//! Every page is `[u8; PAGE_SIZE]` with a 4,096-byte page size. The header
//! reserves a `page_lsn: u64` from stage 2 so stage 17's write-ahead logging
//! never has to change the page layout; the scaffold writes it as 0.

use crate::error::Result;

// @stage 02
/// The fixed page size in bytes.
pub const PAGE_SIZE: usize = 4096;

// @stage 02
/// Bytes reserved before the slot directory and tuple area.
pub const PAGE_HEADER_SIZE: usize = 24;

// Header layout. The first eight bytes are the reserved page LSN; the rest is
// private to this module (and to the heap file, which stores its page chain in
// the header through the crate-private helpers at the bottom of the file).
const LSN_OFFSET: usize = 0;
const SLOT_COUNT_OFFSET: usize = 8;
const LIVE_COUNT_OFFSET: usize = 10;
const FREE_START_OFFSET: usize = 12;
const NEXT_PAGE_OFFSET: usize = 14;
const SLOT_SIZE: usize = 4;
const NO_NEXT_PAGE: u32 = u32::MAX;

// @stage 02
/// The identity of a page in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(pub u32);

// @stage 02
impl PageId {
    /// Build a page id.
    pub fn new(value: u32) -> Self {
        // @stage 02 solution begin
        PageId(value)
        // @stage 02 solution end
    }

    /// The id as a number.
    pub fn value(self) -> u32 {
        // @stage 02 solution begin
        self.0
        // @stage 02 solution end
    }
}

// @stage 02
/// A slot index inside one page's slot directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlotId(pub u16);

// @stage 02
impl SlotId {
    /// Build a slot id.
    pub fn new(value: u16) -> Self {
        // @stage 02 solution begin
        SlotId(value)
        // @stage 02 solution end
    }

    /// The slot as a number.
    pub fn value(self) -> u16 {
        // @stage 02 solution begin
        self.0
        // @stage 02 solution end
    }
}

// @stage 02
/// A record id: the (page, slot) pair that stays stable under compaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecordId {
    /// The page holding the record.
    pub page: PageId,
    /// The slot naming the record inside that page.
    pub slot: SlotId,
}

// @stage 02
impl RecordId {
    /// Build a record id.
    pub fn new(page: PageId, slot: SlotId) -> Self {
        // @stage 02 solution begin
        RecordId { page, slot }
        // @stage 02 solution end
    }
}

// @stage 02
/// A page with a header, a slot directory growing from the front and tuples
/// growing from the back.
pub struct SlottedPage {
    bytes: [u8; PAGE_SIZE],
}

// @stage 02
impl SlottedPage {
    /// An empty page, with the reserved page LSN written as 0.
    pub fn new() -> Self {
        // @stage 02 solution begin
        let mut page = SlottedPage {
            bytes: [0u8; PAGE_SIZE],
        };
        page.write_u16(SLOT_COUNT_OFFSET, 0);
        page.write_u16(LIVE_COUNT_OFFSET, 0);
        page.write_u16(FREE_START_OFFSET, PAGE_SIZE as u16);
        page.write_u32(NEXT_PAGE_OFFSET, NO_NEXT_PAGE);
        page
        // @stage 02 solution end
    }

    /// Wrap existing page bytes.
    pub fn from_bytes(bytes: [u8; PAGE_SIZE]) -> Self {
        // @stage 02 solution begin
        SlottedPage { bytes }
        // @stage 02 solution end
    }

    /// The page bytes, for the disk manager and the buffer pool.
    pub fn as_bytes(&self) -> &[u8; PAGE_SIZE] {
        // @stage 02 solution begin
        &self.bytes
        // @stage 02 solution end
    }

    /// The page bytes, mutably.
    pub fn as_bytes_mut(&mut self) -> &mut [u8; PAGE_SIZE] {
        // @stage 02 solution begin
        &mut self.bytes
        // @stage 02 solution end
    }

    /// The page LSN reserved in the header (0 until stage 17 writes it).
    pub fn page_lsn(&self) -> u64 {
        // @stage 02 solution begin
        let mut lsn = [0u8; 8];
        lsn.copy_from_slice(&self.bytes[LSN_OFFSET..LSN_OFFSET + 8]);
        u64::from_le_bytes(lsn)
        // @stage 02 solution end
    }

    /// Set the reserved page LSN.
    pub fn set_page_lsn(&mut self, lsn: u64) {
        // @stage 02 solution begin
        self.bytes[LSN_OFFSET..LSN_OFFSET + 8].copy_from_slice(&lsn.to_le_bytes());
        // @stage 02 solution end
    }

    /// The number of free bytes between the slot directory and the tuple area.
    pub fn free_space(&self) -> usize {
        // @stage 02 solution begin
        let slot_count = usize::from(self.slot_count());
        let free_start = usize::from(self.free_start());
        free_start.saturating_sub(PAGE_HEADER_SIZE + slot_count * SLOT_SIZE)
        // @stage 02 solution end
    }

    /// The number of slots that still hold a live tuple.
    pub fn live_count(&self) -> usize {
        // @stage 02 solution begin
        usize::from(self.read_u16(LIVE_COUNT_OFFSET))
        // @stage 02 solution end
    }

    /// Insert a tuple and return its slot. The record's RID does not move when
    /// [`SlottedPage::compact`] runs.
    pub fn insert(&mut self, tuple: &[u8]) -> Result<SlotId> {
        // @stage 02 solution begin
        let length = u16::try_from(tuple.len()).map_err(|_| crate::error::Error::Full)?;
        let slot_count = self.slot_count();
        let free_start = self.free_start();
        let needed = SLOT_SIZE + tuple.len();
        if self.free_space() < needed {
            return Err(crate::error::Error::Full);
        }
        let tuple_start = usize::from(free_start).saturating_sub(tuple.len());
        self.bytes[tuple_start..tuple_start + tuple.len()].copy_from_slice(tuple);

        let slot = SlotId(slot_count);
        self.write_slot(slot, tuple_start as u16, length);
        self.write_u16(SLOT_COUNT_OFFSET, slot_count + 1);
        self.write_u16(LIVE_COUNT_OFFSET, self.read_u16(LIVE_COUNT_OFFSET) + 1);
        self.write_u16(FREE_START_OFFSET, tuple_start as u16);
        Ok(slot)
        // @stage 02 solution end
    }

    /// Read the tuple behind a slot.
    pub fn get(&self, slot: SlotId) -> Result<&[u8]> {
        // @stage 02 solution begin
        let (offset, length) = self.slot_entry(slot)?;
        if length == 0 {
            return Err(crate::error::Error::NotFound);
        }
        let end = offset
.checked_add(length)
.ok_or_else(|| crate::error::Error::Corrupt("slot points past the page".to_string()))?;
        if end > PAGE_SIZE || offset < PAGE_HEADER_SIZE + self.slot_count() as usize * SLOT_SIZE {
            return Err(crate::error::Error::Corrupt(
                "slot points outside the tuple area".to_string(),
            ));
        }
        Ok(&self.bytes[offset..end])
        // @stage 02 solution end
    }

    /// Mark a slot as a tombstone. Returns `true` when it was live.
    pub fn delete(&mut self, slot: SlotId) -> Result<bool> {
        // @stage 02 solution begin
        let (_, length) = self.slot_entry(slot)?;
        if length == 0 {
            return Ok(false);
        }
        self.write_slot(slot, 0, 0);
        self.write_u16(LIVE_COUNT_OFFSET, self.read_u16(LIVE_COUNT_OFFSET) - 1);
        Ok(true)
        // @stage 02 solution end
    }

    /// Reclaim the holes left by deletes without changing any live RID.
    pub fn compact(&mut self) -> Result<()> {
        // @stage 02 solution begin
        let slot_count = self.slot_count();
        let mut live = Vec::new();
        for index in 0..slot_count {
            let slot = SlotId(index);
            let (offset, length) = self.slot_entry(slot)?;
            if length == 0 {
                live.push(None);
            } else {
                let end = offset.checked_add(length).ok_or_else(|| {
                    crate::error::Error::Corrupt("slot points past the page".to_string())
                })?;
                if end > PAGE_SIZE {
                    return Err(crate::error::Error::Corrupt(
                        "slot points past the page".to_string(),
                    ));
                }
                live.push(Some(self.bytes[offset..end].to_vec()));
            }
        }

        let total: usize = live.iter().flatten().map(Vec::len).sum();
        let mut cursor = PAGE_SIZE - total;
        for (index, tuple) in live.iter().enumerate() {
            if let Some(tuple) = tuple {
                self.bytes[cursor..cursor + tuple.len()].copy_from_slice(tuple);
                self.write_slot(SlotId(index as u16), cursor as u16, tuple.len() as u16);
                cursor += tuple.len();
            }
        }
        self.write_u16(FREE_START_OFFSET, (PAGE_SIZE - total) as u16);
        Ok(())
        // @stage 02 solution end
    }
}

// @stage 02
impl SlottedPage {
    fn read_u16(&self, offset: usize) -> u16 {
        u16::from_le_bytes(
            self.bytes[offset..offset + 2]
.try_into()
.expect("a two-byte header field"),
        )
    }

    fn write_u16(&mut self, offset: usize, value: u16) {
        self.bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn write_u32(&mut self, offset: usize, value: u32) {
        self.bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn slot_count(&self) -> u16 {
        self.read_u16(SLOT_COUNT_OFFSET)
    }

    fn free_start(&self) -> u16 {
        self.read_u16(FREE_START_OFFSET)
    }

    fn slot_offset(slot: SlotId) -> usize {
        PAGE_HEADER_SIZE + usize::from(slot.0) * SLOT_SIZE
    }

    fn slot_entry(&self, slot: SlotId) -> Result<(usize, usize)> {
        if slot.0 >= self.slot_count() {
            return Err(crate::error::Error::NotFound);
        }
        let base = Self::slot_offset(slot);
        Ok((
            usize::from(self.read_u16(base)),
            usize::from(self.read_u16(base + 2)),
        ))
    }

    fn write_slot(&mut self, slot: SlotId, offset: u16, length: u16) {
        let base = Self::slot_offset(slot);
        self.write_u16(base, offset);
        self.write_u16(base + 2, length);
    }

    /// The slot count, for the heap scan's private iteration.
    pub(crate) fn slot_count_for_scan(&self) -> u16 {
        self.slot_count()
    }

    /// The next page in a heap file, or `None` for the last page.
    pub(crate) fn next_page(&self) -> Option<PageId> {
        let value = u32::from_le_bytes(
            self.bytes[NEXT_PAGE_OFFSET..NEXT_PAGE_OFFSET + 4]
.try_into()
.expect("a four-byte header field"),
        );
        (value != NO_NEXT_PAGE).then_some(PageId(value))
    }

    /// Link this page to the next page in a heap file.
    pub(crate) fn set_next_page(&mut self, page: Option<PageId>) {
        self.write_u32(NEXT_PAGE_OFFSET, page.map_or(NO_NEXT_PAGE, |id| id.0));
    }
}

// @stage 02
impl Default for SlottedPage {
    fn default() -> Self {
        // @stage 02 solution begin
        SlottedPage::new()
        // @stage 02 solution end
    }
}
