//! A B+ tree node inside one page: separators in inner nodes, key + RID pairs
//! in leaves.
//!
//! Page layout (all integers little-endian): a 16-byte header — kind (1 byte),
//! key count (`u16`), then the next-leaf link for a leaf or the leftmost child
//! for an inner node (`u32`) — followed by variable-length entries:
//!
//! * leaf: `key length u16 · RID page u32 · RID slot u16 · key bytes`
//! * inner: `key length u16 · child page u32 · key bytes`
//!
//! Keys are compared as byte strings, so the caller chooses the order (for
//! integers, a big-endian encoding). An inner node keeps `key_count + 1`
//! children; its extra child is the leftmost child stored in the header.

use crate::error::{Error, Result};
use crate::storage::page::{PageId, RecordId, SlotId, PAGE_SIZE};

const NODE_HEADER_SIZE: usize = 16;
const KIND_OFFSET: usize = 0;
const COUNT_OFFSET: usize = 1;
const LINK_OFFSET: usize = 3;
const LEAF_ENTRY_OVERHEAD: usize = 8;
const INTERNAL_ENTRY_OVERHEAD: usize = 6;
const NO_PAGE: u32 = u32::MAX;

/// `(leftmost child, separators with their right children)`.
pub(crate) type InnerEntries = (PageId, Vec<(Vec<u8>, PageId)>);

// @stage 07
/// The maximum number of keys in one node. The real fan-out for a 4,096-byte
/// page and a small key; lesson 7 computes it from the crate constants.
pub const BTREE_MAX_KEYS: usize = 254;

// @stage 07
/// The minimum number of keys in a non-root node before it needs a merge.
pub const BTREE_MIN_KEYS: usize = BTREE_MAX_KEYS / 2;

// @stage 07
/// Whether a node is an inner node or a leaf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// Separators plus child page ids; no record ids.
    Internal,
    /// Key + RID entries plus a link to the next leaf.
    Leaf,
}

// @stage 07
impl NodeKind {
    fn tag(self) -> u8 {
        match self {
            NodeKind::Internal => 1,
            NodeKind::Leaf => 0,
        }
    }
}

// @stage 07
/// One node, viewed through its page bytes.
pub struct Node {
    bytes: [u8; PAGE_SIZE],
}

// @stage 07
impl Node {
    /// An empty node of the given kind.
    pub fn new(kind: NodeKind) -> Self {
        // @stage 07 solution begin
        let mut bytes = [0u8; PAGE_SIZE];
        bytes[KIND_OFFSET] = kind.tag();
        bytes[LINK_OFFSET..LINK_OFFSET + 4].copy_from_slice(&NO_PAGE.to_le_bytes());
        Node { bytes }
        // @stage 07 solution end
    }

    /// Wrap existing node bytes.
    pub fn from_bytes(bytes: [u8; PAGE_SIZE]) -> Self {
        // @stage 07 solution begin
        Node { bytes }
        // @stage 07 solution end
    }

    /// The node bytes.
    pub fn as_bytes(&self) -> &[u8; PAGE_SIZE] {
        // @stage 07 solution begin
        &self.bytes
        // @stage 07 solution end
    }

    /// Whether this is a leaf or an inner node.
    pub fn kind(&self) -> NodeKind {
        // @stage 07 solution begin
        match self.bytes[KIND_OFFSET] {
            1 => NodeKind::Internal,
            _ => NodeKind::Leaf,
        }
        // @stage 07 solution end
    }

    /// The number of keys stored in the node.
    pub fn key_count(&self) -> usize {
        // @stage 07 solution begin
        u16::from_le_bytes([self.bytes[COUNT_OFFSET], self.bytes[COUNT_OFFSET + 1]]) as usize
        // @stage 07 solution end
    }

    /// The key at `index`.
    pub fn key(&self, index: usize) -> Result<&[u8]> {
        // @stage 07 solution begin
        let entry = self.entry(index)?;
        Ok(&self.bytes[entry.key_offset..entry.key_offset + entry.key_len])
        // @stage 07 solution end
    }

    /// The child page at `index` (inner nodes).
    ///
    /// Index 0 is the leftmost child; index `i + 1` is the child to the right of
    /// key `i`.
    pub fn child(&self, index: usize) -> Result<PageId> {
        // @stage 07 solution begin
        if self.kind() != NodeKind::Internal {
            return Err(Error::Invalid("a leaf has no child pages".to_string()));
        }
        if index == 0 {
            return self.leftmost();
        }
        if index > self.key_count() {
            return Err(Error::NotFound);
        }
        Ok(PageId::new(self.entry(index - 1)?.page))
        // @stage 07 solution end
    }

    /// The record id at `index` (leaves).
    pub fn rid(&self, index: usize) -> Result<RecordId> {
        // @stage 07 solution begin
        if self.kind() != NodeKind::Leaf {
            return Err(Error::Invalid("an inner node has no RIDs".to_string()));
        }
        let entry = self.entry(index)?;
        Ok(RecordId::new(
            PageId::new(entry.page),
            SlotId::new(entry.slot),
        ))
        // @stage 07 solution end
    }

    /// The next leaf in the chain, for range scans.
    pub fn next_leaf(&self) -> Option<PageId> {
        // @stage 07 solution begin
        if self.kind() != NodeKind::Leaf {
            return None;
        }
        let raw = self.link();
        if raw == NO_PAGE {
            None
        } else {
            Some(PageId::new(raw))
        }
        // @stage 07 solution end
    }

    /// Set the next-leaf link.
    pub fn set_next_leaf(&mut self, next: Option<PageId>) {
        // @stage 07 solution begin
        let raw = next.map_or(NO_PAGE, |page_id| page_id.value());
        self.set_link(raw);
        // @stage 07 solution end
    }

    /// The leftmost child of an inner node.
    pub fn leftmost(&self) -> Result<PageId> {
        // @stage 07 solution begin
        if self.kind() != NodeKind::Internal {
            return Err(Error::Invalid("a leaf has no leftmost child".to_string()));
        }
        let raw = self.link();
        if raw == NO_PAGE {
            return Err(Error::Corrupt(
                "an inner node has no leftmost child".to_string(),
            ));
        }
        Ok(PageId::new(raw))
        // @stage 07 solution end
    }

    /// Set the leftmost child of an inner node.
    pub fn set_leftmost(&mut self, child: PageId) {
        // @stage 07 solution begin
        self.set_link(child.value());
        // @stage 07 solution end
    }

    /// Append a leaf entry. The caller keeps the node in key order.
    pub fn push_leaf(&mut self, key: &[u8], rid: RecordId) -> Result<()> {
        // @stage 07 solution begin
        if self.kind() != NodeKind::Leaf {
            return Err(Error::Invalid(
                "cannot append a leaf entry to an inner node".to_string(),
            ));
        }
        self.check_key(key)?;
        if !self.fits(key.len()) {
            return Err(Error::Full);
        }
        let offset = NODE_HEADER_SIZE + self.used_bytes()?;
        self.bytes[offset..offset + 2].copy_from_slice(&(key.len() as u16).to_le_bytes());
        self.bytes[offset + 2..offset + 6].copy_from_slice(&rid.page.value().to_le_bytes());
        self.bytes[offset + 6..offset + 8].copy_from_slice(&rid.slot.value().to_le_bytes());
        self.bytes[offset + LEAF_ENTRY_OVERHEAD..offset + LEAF_ENTRY_OVERHEAD + key.len()]
.copy_from_slice(key);
        self.set_key_count(self.key_count() + 1);
        Ok(())
        // @stage 07 solution end
    }

    /// Append an inner entry `(separator, right child)`. The caller sets the
    /// leftmost child first and keeps separators in key order.
    pub fn push_internal(&mut self, key: &[u8], child: PageId) -> Result<()> {
        // @stage 07 solution begin
        if self.kind() != NodeKind::Internal {
            return Err(Error::Invalid(
                "cannot append an inner entry to a leaf".to_string(),
            ));
        }
        self.check_key(key)?;
        if !self.fits(key.len()) {
            return Err(Error::Full);
        }
        let offset = NODE_HEADER_SIZE + self.used_bytes()?;
        self.bytes[offset..offset + 2].copy_from_slice(&(key.len() as u16).to_le_bytes());
        self.bytes[offset + 2..offset + 6].copy_from_slice(&child.value().to_le_bytes());
        self.bytes[offset + INTERNAL_ENTRY_OVERHEAD..offset + INTERNAL_ENTRY_OVERHEAD + key.len()]
.copy_from_slice(key);
        self.set_key_count(self.key_count() + 1);
        Ok(())
        // @stage 07 solution end
    }

    pub(crate) fn fits(&self, key_len: usize) -> bool {
        let overhead = self.entry_overhead();
        let used = self.used_bytes().unwrap_or(PAGE_SIZE);
        NODE_HEADER_SIZE + used + overhead + key_len <= PAGE_SIZE
    }

    pub(crate) fn leaf_entries(&self) -> Result<Vec<(Vec<u8>, RecordId)>> {
        if self.kind() != NodeKind::Leaf {
            return Err(Error::Invalid("not a leaf".to_string()));
        }
        (0..self.key_count())
.map(|index| {
                let entry = self.entry(index)?;
                Ok((
                    self.bytes[entry.key_offset..entry.key_offset + entry.key_len].to_vec(),
                    RecordId::new(PageId::new(entry.page), SlotId::new(entry.slot)),
                ))
            })
.collect()
    }

    pub(crate) fn internal_entries(&self) -> Result<InnerEntries> {
        if self.kind() != NodeKind::Internal {
            return Err(Error::Invalid("not an inner node".to_string()));
        }
        let leftmost = self.leftmost()?;
        let entries = (0..self.key_count())
.map(|index| {
                let entry = self.entry(index)?;
                Ok((
                    self.bytes[entry.key_offset..entry.key_offset + entry.key_len].to_vec(),
                    PageId::new(entry.page),
                ))
            })
.collect::<Result<Vec<_>>>()?;
        Ok((leftmost, entries))
    }

    pub(crate) fn rebuild_leaf(
        &mut self,
        entries: &[(Vec<u8>, RecordId)],
        next: Option<PageId>,
    ) -> Result<()> {
        self.reset(NodeKind::Leaf);
        self.set_next_leaf(next);
        for (key, rid) in entries {
            self.push_leaf(key, *rid)?;
        }
        Ok(())
    }

    pub(crate) fn rebuild_internal(
        &mut self,
        leftmost: PageId,
        entries: &[(Vec<u8>, PageId)],
    ) -> Result<()> {
        self.reset(NodeKind::Internal);
        self.set_leftmost(leftmost);
        for (key, child) in entries {
            self.push_internal(key, *child)?;
        }
        Ok(())
    }

    pub(crate) fn insert_leaf_at(&mut self, index: usize, key: &[u8], rid: RecordId) -> Result<()> {
        let mut entries = self.leaf_entries()?;
        let next = self.next_leaf();
        let position = index.min(entries.len());
        entries.insert(position, (key.to_vec(), rid));
        self.rebuild_leaf(&entries, next)
    }

    pub(crate) fn insert_internal_at(
        &mut self,
        index: usize,
        key: &[u8],
        child: PageId,
    ) -> Result<()> {
        let (leftmost, mut entries) = self.internal_entries()?;
        let position = index.min(entries.len());
        entries.insert(position, (key.to_vec(), child));
        self.rebuild_internal(leftmost, &entries)
    }

    pub(crate) fn remove_at(&mut self, index: usize) -> Result<()> {
        match self.kind() {
            NodeKind::Leaf => {
                let mut entries = self.leaf_entries()?;
                if index >= entries.len() {
                    return Err(Error::NotFound);
                }
                let next = self.next_leaf();
                entries.remove(index);
                self.rebuild_leaf(&entries, next)
            }
            NodeKind::Internal => {
                let (leftmost, mut entries) = self.internal_entries()?;
                if index >= entries.len() {
                    return Err(Error::NotFound);
                }
                entries.remove(index);
                self.rebuild_internal(leftmost, &entries)
            }
        }
    }

    fn reset(&mut self, kind: NodeKind) {
        self.bytes = [0u8; PAGE_SIZE];
        self.bytes[KIND_OFFSET] = kind.tag();
        self.bytes[LINK_OFFSET..LINK_OFFSET + 4].copy_from_slice(&NO_PAGE.to_le_bytes());
    }

    fn check_key(&self, key: &[u8]) -> Result<()> {
        if key.is_empty() {
            return Err(Error::Invalid(
                "a B+ tree key must not be empty".to_string(),
            ));
        }
        if key.len() > u16::MAX as usize {
            return Err(Error::Invalid("the B+ tree key is too long".to_string()));
        }
        if self.entry_overhead() + key.len() > PAGE_SIZE - NODE_HEADER_SIZE {
            return Err(Error::Invalid(
                "the B+ tree key does not fit a node page".to_string(),
            ));
        }
        Ok(())
    }

    fn entry_overhead(&self) -> usize {
        match self.kind() {
            NodeKind::Leaf => LEAF_ENTRY_OVERHEAD,
            NodeKind::Internal => INTERNAL_ENTRY_OVERHEAD,
        }
    }

    fn entry(&self, index: usize) -> Result<Entry> {
        if index >= self.key_count() {
            return Err(Error::NotFound);
        }
        let mut offset = NODE_HEADER_SIZE;
        for _ in 0..index {
            offset += self.entry_size(offset)?;
        }
        let key_len = self.entry_size(offset)? - self.entry_overhead();
        let key_offset = offset + self.entry_overhead();
        Ok(Entry {
            key_offset,
            key_len,
            page: u32::from_le_bytes([
                self.bytes[offset + 2],
                self.bytes[offset + 3],
                self.bytes[offset + 4],
                self.bytes[offset + 5],
            ]),
            slot: match self.kind() {
                NodeKind::Leaf => {
                    u16::from_le_bytes([self.bytes[offset + 6], self.bytes[offset + 7]])
                }
                NodeKind::Internal => 0,
            },
        })
    }

    fn entry_size(&self, offset: usize) -> Result<usize> {
        if offset + self.entry_overhead() > PAGE_SIZE {
            return Err(Error::Corrupt(
                "a B+ tree entry overruns the page".to_string(),
            ));
        }
        let key_len = u16::from_le_bytes([self.bytes[offset], self.bytes[offset + 1]]) as usize;
        let total = self.entry_overhead() + key_len;
        if offset + total > PAGE_SIZE {
            return Err(Error::Corrupt(
                "a B+ tree entry overruns the page".to_string(),
            ));
        }
        Ok(total)
    }

    fn used_bytes(&self) -> Result<usize> {
        let mut offset = NODE_HEADER_SIZE;
        for _ in 0..self.key_count() {
            offset += self.entry_size(offset)?;
        }
        Ok(offset - NODE_HEADER_SIZE)
    }

    fn set_key_count(&mut self, count: usize) {
        self.bytes[COUNT_OFFSET..COUNT_OFFSET + 2].copy_from_slice(&(count as u16).to_le_bytes());
    }

    fn link(&self) -> u32 {
        u32::from_le_bytes([
            self.bytes[LINK_OFFSET],
            self.bytes[LINK_OFFSET + 1],
            self.bytes[LINK_OFFSET + 2],
            self.bytes[LINK_OFFSET + 3],
        ])
    }

    fn set_link(&mut self, value: u32) {
        self.bytes[LINK_OFFSET..LINK_OFFSET + 4].copy_from_slice(&value.to_le_bytes());
    }
}

struct Entry {
    key_offset: usize,
    key_len: usize,
    page: u32,
    slot: u16,
}
