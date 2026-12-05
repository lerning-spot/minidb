//! B+ tree lookup and range scans (stage 7), inserts and splits (stage 8)
//!
//! Inner nodes hold separator keys and child page ids; leaves hold key + RID
//! entries and a link to the next leaf. A search follows one child per level,
//! and a range scan finds the first leaf and then follows the chain. Inserts
//! split full nodes on the way down; a delete leaves under-full nodes for a
//! later merge pass.

use std::rc::Rc;

use crate::error::{Error, Result};
use crate::index::btree::node::{Node, NodeKind, BTREE_MAX_KEYS};
use crate::index::{Index, RangeIndex};
use crate::storage::disk::PageSource;
use crate::storage::page::{PageId, RecordId};

type LeafSplit = (Vec<(Vec<u8>, RecordId)>, Vec<(Vec<u8>, RecordId)>, Vec<u8>);
type InnerSplit = (
    Vec<(Vec<u8>, PageId)>,
    Vec<u8>,
    Vec<(Vec<u8>, PageId)>,
    PageId,
);

// @stage 07
/// A B+ tree: a root page and the pages below it.
pub struct BTree {
    source: Rc<dyn PageSource>,
    root: PageId,
    max_keys: usize,
}

// @stage 07
impl BTree {
    /// Create an empty tree with a fresh leaf root.
    pub fn create(source: Rc<dyn PageSource>) -> Result<Self> {
        // @stage 07 solution begin
        Self::build(source, BTREE_MAX_KEYS)
        // @stage 07 solution end
    }

    /// Open a tree whose root page is `root`.
    ///
    /// The reopened tree uses [`BTREE_MAX_KEYS`], so it does not preserve a
    /// smaller cap set through [`BTree::with_max_keys`]; a caller that needs the
    /// toy cap must keep it across the reopen.
    pub fn open(source: Rc<dyn PageSource>, root: PageId) -> Result<Self> {
        // @stage 07 solution begin
        let node = Node::from_bytes(source.read_page(root)?);
        if node.key_count() > BTREE_MAX_KEYS {
            return Err(Error::Corrupt(format!(
                "the B+ tree root at page {} has too many keys",
                root.value()
            )));
        }
        Ok(BTree {
            source,
            root,
            max_keys: BTREE_MAX_KEYS,
        })
        // @stage 07 solution end
    }

    /// The tree's root page.
    pub fn root(&self) -> PageId {
        // @stage 07 solution begin
        self.root
        // @stage 07 solution end
    }

    /// Look one key up.
    pub fn get(&self, key: &[u8]) -> Result<Vec<RecordId>> {
        // @stage 07 solution begin
        let (_, node) = self.find_leaf(key)?;
        let mut rids = Vec::new();
        let mut index = lower_bound(&node, key)?;
        while index < node.key_count() && node.key(index)? == key {
            rids.push(node.rid(index)?);
            index += 1;
        }
        // Duplicate keys are kept in one leaf by the split rule, but walking
        // the chain costs one check and makes a hand-built tree safer.
        let mut next = node.next_leaf();
        while let Some(page_id) = next {
            let leaf = self.read_node(page_id)?;
            if leaf.key_count() == 0 || leaf.key(0)? != key {
                break;
            }
            for index in 0..leaf.key_count() {
                if leaf.key(index)? == key {
                    rids.push(leaf.rid(index)?);
                }
            }
            next = leaf.next_leaf();
        }
        Ok(rids)
        // @stage 07 solution end
    }

    /// Walk the leaf chain between two keys.
    pub fn range(
        &self,
        start: Option<&[u8]>,
        end: Option<&[u8]>,
    ) -> Result<Vec<(Vec<u8>, RecordId)>> {
        // @stage 07 solution begin
        let mut page_id = match start {
            Some(start) => self.find_leaf(start)?.0,
            None => self.first_leaf()?,
        };
        let mut pairs = Vec::new();
        loop {
            let leaf = self.read_node(page_id)?;
            for index in 0..leaf.key_count() {
                let key = leaf.key(index)?;
                if start.is_some_and(|start| key < start) {
                    continue;
                }
                if end.is_some_and(|end| key > end) {
                    return Ok(pairs);
                }
                pairs.push((key.to_vec(), leaf.rid(index)?));
            }
            match leaf.next_leaf() {
                Some(next) => page_id = next,
                None => return Ok(pairs),
            }
        }
        // @stage 07 solution end
    }

    // @stage 08
    /// Create a tree whose nodes split above `max_keys` keys.
    ///
    /// The default is [`BTREE_MAX_KEYS`]. Tests and the lesson's toy tree use a
    /// small value so a split happens after a handful of inserts; the bytes of a
    /// node still cap what fits.
    pub fn with_max_keys(source: Rc<dyn PageSource>, max_keys: usize) -> Result<Self> {
        // @stage 08 solution begin
        Self::build(source, max_keys)
        // @stage 08 solution end
    }

    // @stage 08
    /// Insert a key/record-id pair, splitting full nodes on the way down.
    ///
    /// Duplicate keys are allowed and are kept together where a split permits.
    /// A leaf whose entries are all one key cannot be split, so an insert that
    /// no longer fits returns [`Error::Full`]; the duplicate bound is the page
    /// capacity, not a separate rule.
    pub fn insert(&mut self, key: &[u8], rid: RecordId) -> Result<()> {
        // @stage 08 solution begin
        if key.is_empty() {
            return Err(Error::Invalid(
                "a B+ tree key must not be empty".to_string(),
            ));
        }
        if let Some((separator, right)) = self.insert_at(self.root, key, rid)? {
            let left_root = self.root;
            let root_page = self.source.allocate()?;
            let mut root = Node::new(NodeKind::Internal);
            root.set_leftmost(left_root);
            root.push_internal(&separator, right)?;
            self.write_node(root_page, &root)?;
            self.root = root_page;
        }
        Ok(())
        // @stage 08 solution end
    }

    // @stage 08
    /// Remove one key/record-id pair; under-full pages are left for a later
    /// merge pass.
    pub fn remove(&mut self, key: &[u8], rid: RecordId) -> Result<bool> {
        // @stage 08 solution begin
        let (page_id, mut node) = self.find_leaf(key)?;
        let mut index = lower_bound(&node, key)?;
        while index < node.key_count() && node.key(index)? == key {
            if node.rid(index)? == rid {
                node.remove_at(index)?;
                self.write_node(page_id, &node)?;
                return Ok(true);
            }
            index += 1;
        }
        // The same key may continue in the next leaf.
        let mut next = node.next_leaf();
        while let Some(next_page) = next {
            let mut leaf = self.read_node(next_page)?;
            if leaf.key_count() == 0 || leaf.key(0)? != key {
                break;
            }
            if let Some(position) = (0..leaf.key_count()).find(|index| {
                leaf.rid(*index)
.map(|stored| stored == rid)
.unwrap_or(false)
            }) {
                leaf.remove_at(position)?;
                self.write_node(next_page, &leaf)?;
                return Ok(true);
            }
            next = leaf.next_leaf();
        }
        Ok(false)
        // @stage 08 solution end
    }

    fn build(source: Rc<dyn PageSource>, max_keys: usize) -> Result<Self> {
        if max_keys < 2 {
            return Err(Error::Invalid(
                "a B+ tree node needs room for at least two keys".to_string(),
            ));
        }
        let root = source.allocate()?;
        let node = Node::new(NodeKind::Leaf);
        source.write_page(root, node.as_bytes())?;
        Ok(BTree {
            source,
            root,
            max_keys,
        })
    }

    fn read_node(&self, page_id: PageId) -> Result<Node> {
        Ok(Node::from_bytes(self.source.read_page(page_id)?))
    }

    fn write_node(&self, page_id: PageId, node: &Node) -> Result<()> {
        self.source.write_page(page_id, node.as_bytes())
    }

    /// The leaf that should hold `key`, plus its parsed node.
    fn find_leaf(&self, key: &[u8]) -> Result<(PageId, Node)> {
        let mut page_id = self.root;
        loop {
            let node = self.read_node(page_id)?;
            match node.kind() {
                NodeKind::Leaf => return Ok((page_id, node)),
                NodeKind::Internal => {
                    page_id = node.child(child_index(&node, key)?)?;
                }
            }
        }
    }

    fn first_leaf(&self) -> Result<PageId> {
        let mut page_id = self.root;
        loop {
            let node = self.read_node(page_id)?;
            match node.kind() {
                NodeKind::Leaf => return Ok(page_id),
                NodeKind::Internal => page_id = node.child(0)?,
            }
        }
    }

    /// Insert below `page_id`; a split returns `(separator, right page)`.
    fn insert_at(
        &mut self,
        page_id: PageId,
        key: &[u8],
        rid: RecordId,
    ) -> Result<Option<(Vec<u8>, PageId)>> {
        let mut node = self.read_node(page_id)?;
        match node.kind() {
            NodeKind::Leaf => {
                let index = upper_bound(&node, key)?;
                if node.key_count() < self.max_keys && node.fits(key.len()) {
                    node.insert_leaf_at(index, key, rid)?;
                    self.write_node(page_id, &node)?;
                    return Ok(None);
                }
                let mut entries = node.leaf_entries()?;
                let position = index.min(entries.len());
                entries.insert(position, (key.to_vec(), rid));
                let (left, right, separator) = split_leaf(entries)?;
                let old_next = node.next_leaf();
                let right_page = self.source.allocate()?;
                let mut left_node = Node::new(NodeKind::Leaf);
                left_node.rebuild_leaf(&left, Some(right_page))?;
                let mut right_node = Node::new(NodeKind::Leaf);
                right_node.rebuild_leaf(&right, old_next)?;
                self.write_node(page_id, &left_node)?;
                self.write_node(right_page, &right_node)?;
                Ok(Some((separator, right_page)))
            }
            NodeKind::Internal => {
                let index = child_index(&node, key)?;
                let child_page = node.child(index)?;
                let Some((separator, right)) = self.insert_at(child_page, key, rid)? else {
                    return Ok(None);
                };
                if node.key_count() < self.max_keys && node.fits(separator.len()) {
                    node.insert_internal_at(index, &separator, right)?;
                    self.write_node(page_id, &node)?;
                    return Ok(None);
                }
                let (leftmost, mut entries) = node.internal_entries()?;
                let position = index.min(entries.len());
                entries.insert(position, (separator, right));
                let (left, push, right_entries, right_leftmost) = split_internal(entries)?;
                let right_page = self.source.allocate()?;
                let mut left_node = Node::new(NodeKind::Internal);
                left_node.rebuild_internal(leftmost, &left)?;
                let mut right_node = Node::new(NodeKind::Internal);
                right_node.rebuild_internal(right_leftmost, &right_entries)?;
                self.write_node(page_id, &left_node)?;
                self.write_node(right_page, &right_node)?;
                Ok(Some((push, right_page)))
            }
        }
    }
}

// @stage 07
impl RangeIndex for BTree {
    fn range(&self, start: Option<&[u8]>, end: Option<&[u8]>) -> Result<Vec<(Vec<u8>, RecordId)>> {
        // @stage 07 solution begin
        BTree::range(self, start, end)
        // @stage 07 solution end
    }
}

// @stage 08
impl Index for BTree {
    fn insert(&mut self, key: &[u8], rid: RecordId) -> Result<()> {
        // @stage 08 solution begin
        BTree::insert(self, key, rid)
        // @stage 08 solution end
    }

    fn get(&self, key: &[u8]) -> Result<Vec<RecordId>> {
        // @stage 08 solution begin
        BTree::get(self, key)
        // @stage 08 solution end
    }

    fn remove(&mut self, key: &[u8], rid: RecordId) -> Result<bool> {
        // @stage 08 solution begin
        BTree::remove(self, key, rid)
        // @stage 08 solution end
    }
}

/// The first key `> target`, which is the child to take.
fn child_index(node: &Node, key: &[u8]) -> Result<usize> {
    let mut low = 0;
    let mut high = node.key_count();
    while low < high {
        let middle = (low + high) / 2;
        if node.key(middle)? <= key {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    Ok(low)
}

/// The first entry `>= key`.
fn lower_bound(node: &Node, key: &[u8]) -> Result<usize> {
    let mut low = 0;
    let mut high = node.key_count();
    while low < high {
        let middle = (low + high) / 2;
        if node.key(middle)? < key {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    Ok(low)
}

/// The first entry `> key`, so a duplicate is inserted after its equals.
fn upper_bound(node: &Node, key: &[u8]) -> Result<usize> {
    let mut low = 0;
    let mut high = node.key_count();
    while low < high {
        let middle = (low + high) / 2;
        if node.key(middle)? <= key {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    Ok(low)
}

/// Split leaf entries into `(left, right, separator)`.
///
/// The split point never separates equal keys, so a lookup for a duplicate key
/// still finds every RID in one leaf chain link.
fn split_leaf(mut entries: Vec<(Vec<u8>, RecordId)>) -> Result<LeafSplit> {
    let mut middle = entries.len() / 2;
    while middle < entries.len() && entries[middle - 1].0 == entries[middle].0 {
        middle += 1;
    }
    if middle >= entries.len() {
        middle = entries.len() / 2;
        while middle > 0 && entries[middle - 1].0 == entries[middle].0 {
            middle -= 1;
        }
    }
    if middle == 0 || middle >= entries.len() {
        return Err(Error::Full);
    }
    let separator = entries[middle].0.clone();
    let right = entries.split_off(middle);
    Ok((entries, right, separator))
}

/// Split inner entries into `(left, push-up key, right, right leftmost)`.
fn split_internal(entries: Vec<(Vec<u8>, PageId)>) -> Result<InnerSplit> {
    if entries.len() < 3 {
        return Err(Error::Full);
    }
    let middle = entries.len() / 2;
    let push = entries[middle].0.clone();
    let right_leftmost = entries[middle].1;
    let mut entries = entries;
    let right_entries = entries.split_off(middle + 1);
    entries.truncate(middle);
    Ok((entries, push, right_entries, right_leftmost))
}
