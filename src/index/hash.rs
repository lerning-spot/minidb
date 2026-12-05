//! An extendible hash index over buffer-pool pages
//!. Equality only; a range query has
//! to scan.
//!
//! A *directory* maps a hash prefix to a bucket page. A bucket page holds a
//! sorted-by-nothing bag of `(key, RID)` entries and may chain overflow pages
//! when a collision cannot be split apart. When the bucket that overflows sits
//! at the directory's global depth, the directory doubles and that one bucket
//! splits on the next hash bit; rows move to the new bucket.

use std::collections::BTreeSet;
use std::rc::Rc;

use crate::error::{Error, Result};
use crate::index::Index;
use crate::storage::disk::PageSource;
use crate::storage::page::{PageId, RecordId, SlotId, PAGE_SIZE};

/// Page 0 of a bucket page is the digest; the header follows it.
const HASH_HEADER_SIZE: usize = 16;
/// key length (`u16`) + RID page (`u32`) + RID slot (`u16`).
const HASH_ENTRY_OVERHEAD: usize = 8;
/// The key size used for the published `load_factor` capacity. Real keys may
/// be longer or shorter; the metric is a planning figure, not a byte count.
const HASH_ASSUMED_KEY: usize = 8;
const NO_PAGE: u32 = u32::MAX;
const HASH_MAGIC: u8 = 0x48;

// @stage 06
/// A hash index: a directory of bucket pages, with overflow pages chained per
/// bucket.
pub struct HashIndex {
    source: Rc<dyn PageSource>,
    directory: Vec<PageId>,
    bucket_count: usize,
    global_depth: u8,
}

// @stage 06
impl HashIndex {
    /// Create a hash index with `bucket_count` buckets.
    ///
    /// `bucket_count` is rounded up to a power of two so a directory can double
    /// by one bit; [`HashIndex::bucket_count`] reports the rounded size.
    pub fn new(source: Rc<dyn PageSource>, bucket_count: usize) -> Result<Self> {
        // @stage 06 solution begin
        if bucket_count == 0 {
            return Err(Error::Invalid(
                "a hash index needs at least one bucket".to_string(),
            ));
        }
        let bucket_count = bucket_count.next_power_of_two();
        let global_depth = bucket_count.trailing_zeros() as u8;
        let mut directory = Vec::with_capacity(bucket_count);
        for _ in 0..bucket_count {
            let page_id = source.allocate()?;
            let mut page = new_bucket_page(global_depth);
            write_page(source.as_ref(), page_id, &mut page)?;
            directory.push(page_id);
        }
        Ok(HashIndex {
            source,
            directory,
            bucket_count,
            global_depth,
        })
        // @stage 06 solution end
    }

    /// The number of buckets in the directory.
    pub fn bucket_count(&self) -> usize {
        // @stage 06 solution begin
        self.bucket_count
        // @stage 06 solution end
    }

    /// Entries divided by the capacity of the bucket pages.
    ///
    /// The capacity counts one page per directory bucket at an assumed 8-byte
    /// key. Overflow pages are not counted, so a bucket that chained an
    /// overflow page pushes the figure above 1.0 — that is the signal to split.
    pub fn load_factor(&self) -> f64 {
        // @stage 06 solution begin
        let entries = self.total_entries().unwrap_or(0);
        let capacity = self.bucket_count
            * ((PAGE_SIZE - HASH_HEADER_SIZE) / (HASH_ENTRY_OVERHEAD + HASH_ASSUMED_KEY));
        if capacity == 0 {
            return 0.0;
        }
        entries as f64 / capacity as f64
        // @stage 06 solution end
    }

    fn mask(&self) -> usize {
        self.bucket_count - 1
    }

    fn bucket_of(&self, key: &[u8]) -> usize {
        (hash_key(key) as usize) & self.mask()
    }

    fn read_bucket(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        read_page(self.source.as_ref(), page_id)
    }

    fn write_bucket(&self, page_id: PageId, page: &mut [u8; PAGE_SIZE]) -> Result<()> {
        write_page(self.source.as_ref(), page_id, page)
    }

    /// Every page in one bucket's chain, first page first.
    fn chain(&self, first: PageId) -> Result<Vec<(PageId, [u8; PAGE_SIZE])>> {
        let mut pages = Vec::new();
        let mut current = Some(first);
        let mut seen = BTreeSet::new();
        while let Some(page_id) = current {
            if !seen.insert(page_id) {
                return Err(Error::Corrupt(format!(
                    "the hash bucket at page {} chains a cycle",
                    page_id.value()
                )));
            }
            let bytes = self.read_bucket(page_id)?;
            let next = next_page(&bytes);
            pages.push((page_id, bytes));
            current = next;
        }
        Ok(pages)
    }

    fn total_entries(&self) -> Result<usize> {
        let unique: BTreeSet<PageId> = self.directory.iter().copied().collect();
        let mut total = 0;
        for page_id in unique {
            for (_, page) in self.chain(page_id)? {
                total += entry_count(&page);
            }
        }
        Ok(total)
    }

    /// Double the directory, pointing both halves at the same buckets.
    fn double_directory(&mut self) {
        let old = self.directory.clone();
        self.directory.extend(old);
        self.bucket_count = self.directory.len();
        self.global_depth += 1;
    }

    /// Split one bucket in two on hash bit `local_depth`, moving its rows.
    ///
    /// The caller has already doubled the directory when the bucket was at the
    /// global depth.
    fn split_bucket(
        &mut self,
        first: PageId,
        local_depth: u8,
        entries: Vec<(Vec<u8>, RecordId)>,
    ) -> Result<()> {
        let bit = 1u64 << local_depth;
        let mut left = Vec::new();
        let mut right = Vec::new();
        for entry in entries {
            if hash_key(&entry.0) & bit == 0 {
                left.push(entry);
            } else {
                right.push(entry);
            }
        }
        debug_assert!(!left.is_empty() && !right.is_empty());
        let new_page = self.source.allocate()?;
        write_chain(self.source.as_ref(), first, local_depth + 1, &left, None)?;
        write_chain(
            self.source.as_ref(),
            new_page,
            local_depth + 1,
            &right,
            None,
        )?;
        for (index, page) in self.directory.iter_mut().enumerate() {
            if *page == first && (index as u64) & bit != 0 {
                *page = new_page;
            }
        }
        Ok(())
    }
}

// @stage 06
impl Index for HashIndex {
    fn insert(&mut self, key: &[u8], rid: RecordId) -> Result<()> {
        // @stage 06 solution begin
        validate_key(key)?;
        let index = self.bucket_of(key);
        let first = self.directory[index];
        let chain = self.chain(first)?;

        // First free slot in the chain wins.
        for (page_id, mut page) in chain {
            if entry_fits(&page, key.len()) {
                append_entry(&mut page, key, rid)?;
                self.write_bucket(page_id, &mut page)?;
                return Ok(());
            }
        }

        // The whole chain is full. Collect it plus the new entry and split.
        let mut entries = self.chain_entries(first)?;
        entries.push((key.to_vec(), rid));
        let depth = local_depth(&self.read_bucket(first)?);
        let bit = 1u64 << depth;
        let same_side = entries
.iter()
.all(|(entry, _)| hash_key(entry) & bit == (hash_key(key) & bit));
        if same_side {
            // Duplicate keys all hash to the same side: a split cannot help.
            // Chain an overflow page instead and keep the directory unchanged.
            write_chain(self.source.as_ref(), first, depth, &entries, None)?;
            return Ok(());
        }
        if depth >= self.global_depth {
            self.double_directory();
        }
        self.split_bucket(first, depth, entries)?;
        Ok(())
        // @stage 06 solution end
    }

    fn get(&self, key: &[u8]) -> Result<Vec<RecordId>> {
        // @stage 06 solution begin
        let index = self.bucket_of(key);
        let first = self.directory[index];
        let mut rids = Vec::new();
        for (_, page) in self.chain(first)? {
            for (stored, rid) in page_entries(&page)? {
                if stored == key {
                    rids.push(rid);
                }
            }
        }
        Ok(rids)
        // @stage 06 solution end
    }

    fn remove(&mut self, key: &[u8], rid: RecordId) -> Result<bool> {
        // @stage 06 solution begin
        let index = self.bucket_of(key);
        let first = self.directory[index];
        for (page_id, mut page) in self.chain(first)? {
            let mut entries = page_entries(&page)?;
            let Some(position) = entries
.iter()
.position(|(stored, stored_rid)| stored == key && *stored_rid == rid)
            else {
                continue;
            };
            entries.remove(position);
            write_entries(&mut page, &entries)?;
            self.write_bucket(page_id, &mut page)?;
            return Ok(true);
        }
        Ok(false)
        // @stage 06 solution end
    }
}

// @stage 06
impl HashIndex {
    fn chain_entries(&self, first: PageId) -> Result<Vec<(Vec<u8>, RecordId)>> {
        let mut entries = Vec::new();
        for (_, page) in self.chain(first)? {
            entries.extend(page_entries(&page)?);
        }
        Ok(entries)
    }
}

/// FNV-1a: a small, stable hash so a test's directory growth is reproducible.
fn hash_key(key: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in key {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn validate_key(key: &[u8]) -> Result<()> {
    if key.is_empty() {
        return Err(Error::Invalid(
            "a hash index key must not be empty".to_string(),
        ));
    }
    if key.len() > u16::MAX as usize {
        return Err(Error::Invalid("the hash index key is too long".to_string()));
    }
    if key.len() + HASH_ENTRY_OVERHEAD > PAGE_SIZE - HASH_HEADER_SIZE {
        return Err(Error::Invalid(
            "the hash index key does not fit a bucket page".to_string(),
        ));
    }
    Ok(())
}

fn new_bucket_page(local_depth: u8) -> [u8; PAGE_SIZE] {
    let mut page = [0u8; PAGE_SIZE];
    page[0] = HASH_MAGIC;
    page[1] = local_depth;
    page[4..8].copy_from_slice(&NO_PAGE.to_le_bytes());
    page
}

fn local_depth(page: &[u8; PAGE_SIZE]) -> u8 {
    page[1]
}

fn set_local_depth(page: &mut [u8; PAGE_SIZE], depth: u8) {
    page[1] = depth;
}

fn entry_count(page: &[u8; PAGE_SIZE]) -> usize {
    u16::from_le_bytes([page[2], page[3]]) as usize
}

fn set_entry_count(page: &mut [u8; PAGE_SIZE], count: usize) {
    page[2..4].copy_from_slice(&(count as u16).to_le_bytes());
}

fn next_page(page: &[u8; PAGE_SIZE]) -> Option<PageId> {
    let raw = u32::from_le_bytes([page[4], page[5], page[6], page[7]]);
    if raw == NO_PAGE {
        None
    } else {
        Some(PageId::new(raw))
    }
}

fn set_next_page(page: &mut [u8; PAGE_SIZE], next: Option<PageId>) {
    let raw = next.map_or(NO_PAGE, |page_id| page_id.value());
    page[4..8].copy_from_slice(&raw.to_le_bytes());
}

fn read_page(source: &dyn PageSource, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
    let page = source.read_page(page_id)?;
    if page[0] != HASH_MAGIC {
        return Err(Error::Corrupt(format!(
            "page {} is not a hash bucket",
            page_id.value()
        )));
    }
    Ok(page)
}

fn write_page(source: &dyn PageSource, page_id: PageId, page: &mut [u8; PAGE_SIZE]) -> Result<()> {
    page[0] = HASH_MAGIC;
    source.write_page(page_id, page)
}

/// Parse one entry header at `offset`, returning `(key length, entry bytes)`.
fn entry_header(page: &[u8; PAGE_SIZE], offset: usize) -> Result<(usize, usize)> {
    if offset + HASH_ENTRY_OVERHEAD > PAGE_SIZE {
        return Err(Error::Corrupt(
            "a hash bucket entry overruns the page".to_string(),
        ));
    }
    let key_len = u16::from_le_bytes([page[offset], page[offset + 1]]) as usize;
    let total = HASH_ENTRY_OVERHEAD + key_len;
    if offset + total > PAGE_SIZE {
        return Err(Error::Corrupt(
            "a hash bucket entry overruns the page".to_string(),
        ));
    }
    Ok((key_len, total))
}

fn page_entries(page: &[u8; PAGE_SIZE]) -> Result<Vec<(Vec<u8>, RecordId)>> {
    let mut entries = Vec::with_capacity(entry_count(page));
    let mut offset = HASH_HEADER_SIZE;
    for _ in 0..entry_count(page) {
        let (_key_len, total) = entry_header(page, offset)?;
        let key = page[offset + HASH_ENTRY_OVERHEAD..offset + total].to_vec();
        let page_id = PageId::new(u32::from_le_bytes([
            page[offset + 2],
            page[offset + 3],
            page[offset + 4],
            page[offset + 5],
        ]));
        let slot = SlotId::new(u16::from_le_bytes([page[offset + 6], page[offset + 7]]));
        entries.push((key, RecordId::new(page_id, slot)));
        offset += total;
    }
    Ok(entries)
}

fn used_bytes(page: &[u8; PAGE_SIZE]) -> Result<usize> {
    let mut offset = HASH_HEADER_SIZE;
    for _ in 0..entry_count(page) {
        let (_, total) = entry_header(page, offset)?;
        offset += total;
    }
    Ok(offset)
}

fn entry_fits(page: &[u8; PAGE_SIZE], key_len: usize) -> bool {
    let used = used_bytes(page).unwrap_or(PAGE_SIZE);
    used + HASH_ENTRY_OVERHEAD + key_len <= PAGE_SIZE
}

fn append_entry(page: &mut [u8; PAGE_SIZE], key: &[u8], rid: RecordId) -> Result<()> {
    let offset = used_bytes(page)?;
    let total = HASH_ENTRY_OVERHEAD + key.len();
    if offset + total > PAGE_SIZE {
        return Err(Error::Full);
    }
    page[offset..offset + 2].copy_from_slice(&(key.len() as u16).to_le_bytes());
    page[offset + 2..offset + 6].copy_from_slice(&rid.page.value().to_le_bytes());
    page[offset + 6..offset + 8].copy_from_slice(&rid.slot.value().to_le_bytes());
    page[offset + HASH_ENTRY_OVERHEAD..offset + total].copy_from_slice(key);
    set_entry_count(page, entry_count(page) + 1);
    Ok(())
}

/// Replace a page's entries, keeping its local depth and next pointer.
fn write_entries(page: &mut [u8; PAGE_SIZE], entries: &[(Vec<u8>, RecordId)]) -> Result<()> {
    let depth = local_depth(page);
    let next = next_page(page);
    for byte in page.iter_mut().skip(HASH_HEADER_SIZE) {
        *byte = 0;
    }
    set_entry_count(page, 0);
    set_local_depth(page, depth);
    set_next_page(page, next);
    for (key, rid) in entries {
        validate_key(key)?;
        if !entry_fits(page, key.len()) {
            return Err(Error::Full);
        }
        append_entry(page, key, *rid)?;
    }
    Ok(())
}

/// Write `entries` starting at `first`, allocating overflow pages as needed.
///
/// The final page's next pointer is `tail` (`None` ends the chain). Extra pages
/// left over from an older, longer chain are detached, not reused.
fn write_chain(
    source: &dyn PageSource,
    first: PageId,
    local_depth: u8,
    entries: &[(Vec<u8>, RecordId)],
    tail: Option<PageId>,
) -> Result<()> {
    let mut page_id = first;
    let mut offset = 0;
    loop {
        let mut page = new_bucket_page(local_depth);
        set_entry_count(&mut page, 0);
        while offset < entries.len() && entry_fits(&page, entries[offset].0.len()) {
            append_entry(&mut page, &entries[offset].0, entries[offset].1)?;
            offset += 1;
        }
        if offset < entries.len() {
            let next = source.allocate()?;
            set_next_page(&mut page, Some(next));
            write_page(source, page_id, &mut page)?;
            page_id = next;
            continue;
        }
        set_next_page(&mut page, tail);
        write_page(source, page_id, &mut page)?;
        return Ok(());
    }
}

#[cfg(test)]
mod lesson_trace {
    use super::hash_key;

    fn key(value: u64) -> [u8; 8] {
        value.to_be_bytes()
    }

    fn bucket(value: u64, bits: u32) -> usize {
        (hash_key(&key(value)) as usize) & ((1 << bits) - 1)
    }

    fn bit(value: u64, index: u32) -> u64 {
        (hash_key(&key(value)) >> index) & 1
    }

    /// The panel's rounded load factor, in hundredths.
    fn shown_load_factor(entries: usize, slots: usize) -> u32 {
        (entries as f64 / slots as f64 * 100.0).round() as u32
    }

    #[test]
    fn the_hash_lesson_trace_is_reachable_with_the_crate_hash() {
        // Steps 2 and 3: four buckets use the low two hash bits and both keys
        // land in bucket 2.
        assert_eq!(bucket(17, 2), 2);
        assert_eq!(bucket(1, 2), 2);

        // Step 4: key 5 also starts in bucket 2, but split bit 2 (value 4)
        // sends it to bucket 6; 17 and 1 stay on the old side.
        assert_eq!(bucket(5, 2), 2);
        assert_eq!(bucket(17, 3), 2);
        assert_eq!(bucket(1, 3), 2);
        assert_eq!(bucket(5, 3), 6);

        // Steps 5 and 6: the bucket 2 chain is 17, 1 and the duplicate 17s.
        // Every entry shares bit 3, so `same_side` holds and the insert chains.
        for value in [17, 1, 17, 17] {
            assert_eq!(bit(value, 3), 0);
        }

        // Steps 7 and 8: lookup 5 uses the three-bit directory row 6; removing
        // 1 leaves 17 on bucket 2.
        assert_eq!(bucket(5, 3), 6);
        assert_eq!(bucket(17, 3), 2);

        // The load factors the panel shows: four buckets hold eight slots, the
        // doubled directory holds sixteen, and an overflow page adds no slots.
        assert_eq!(shown_load_factor(1, 8), 13);
        assert_eq!(shown_load_factor(2, 8), 25);
        assert_eq!(shown_load_factor(3, 16), 19);
        assert_eq!(shown_load_factor(4, 16), 25);
        assert_eq!(shown_load_factor(5, 16), 31);
        assert_eq!(shown_load_factor(4, 16), 25);
    }
}
