//! Stage 7: B+ tree lookup and range scans.

#![allow(clippy::type_complexity)]

mod common;

use std::rc::Rc;

use common::Fixture;
use minidb::index::btree::node::{Node, NodeKind};
use minidb::index::btree::tree::BTree;
use minidb::index::RangeIndex;
use minidb::storage::disk::{DiskManager, PageSource};
use minidb::storage::page::{PageId, RecordId, SlotId, PAGE_SIZE};
use minidb::Result;

fn rid(page: u32, slot: u16) -> RecordId {
    RecordId::new(PageId::new(page), SlotId::new(slot))
}

fn write(disk: &DiskManager, page_id: PageId, node: &Node) {
    disk.write_page(page_id, node.as_bytes())
.expect("write a node page");
}

/// A toy three-level tree:
///
/// ```text
///                    root [5]
///             ┌────────┴────────┐
///        inner [3]          inner [7]
///       ┌────┴────┐        ┌────┴────┐
///    [1|2]     [3|4]   [5|6]      [7|9]
/// ```
fn toy_tree(disk: &Rc<DiskManager>) -> PageId {
    let leaf_1 = disk.allocate().expect("allocate a leaf");
    let leaf_2 = disk.allocate().expect("allocate a leaf");
    let leaf_3 = disk.allocate().expect("allocate a leaf");
    let leaf_4 = disk.allocate().expect("allocate a leaf");
    let inner_3 = disk.allocate().expect("allocate an inner node");
    let inner_7 = disk.allocate().expect("allocate an inner node");
    let root = disk.allocate().expect("allocate the root");

    let mut leaf = Node::new(NodeKind::Leaf);
    leaf.push_leaf(b"1", rid(1, 0)).unwrap();
    leaf.push_leaf(b"2", rid(1, 1)).unwrap();
    leaf.set_next_leaf(Some(leaf_2));
    write(disk, leaf_1, &leaf);

    let mut leaf = Node::new(NodeKind::Leaf);
    leaf.push_leaf(b"3", rid(1, 2)).unwrap();
    leaf.push_leaf(b"4", rid(1, 3)).unwrap();
    leaf.set_next_leaf(Some(leaf_3));
    write(disk, leaf_2, &leaf);

    let mut leaf = Node::new(NodeKind::Leaf);
    leaf.push_leaf(b"5", rid(1, 4)).unwrap();
    leaf.push_leaf(b"6", rid(1, 5)).unwrap();
    leaf.set_next_leaf(Some(leaf_4));
    write(disk, leaf_3, &leaf);

    let mut leaf = Node::new(NodeKind::Leaf);
    leaf.push_leaf(b"7", rid(1, 6)).unwrap();
    leaf.push_leaf(b"9", rid(1, 7)).unwrap();
    write(disk, leaf_4, &leaf);

    let mut inner = Node::new(NodeKind::Internal);
    inner.set_leftmost(leaf_1);
    inner.push_internal(b"3", leaf_2).unwrap();
    write(disk, inner_3, &inner);

    let mut inner = Node::new(NodeKind::Internal);
    inner.set_leftmost(leaf_3);
    inner.push_internal(b"7", leaf_4).unwrap();
    write(disk, inner_7, &inner);

    let mut root_node = Node::new(NodeKind::Internal);
    root_node.set_leftmost(inner_3);
    root_node.push_internal(b"5", inner_7).unwrap();
    write(disk, root, &root_node);
    root
}

#[test]
fn stage_07_btree_lookup_surface_is_pinned() {
    let _: fn(NodeKind) -> Node = Node::new;
    let _: fn([u8; PAGE_SIZE]) -> Node = Node::from_bytes;
    let _: fn(&Node) -> NodeKind = Node::kind;
    let _: fn(&Node) -> usize = Node::key_count;
    let _: for<'a> fn(&'a Node, usize) -> Result<&'a [u8]> = Node::key;
    let _: fn(&Node, usize) -> Result<PageId> = Node::child;
    let _: fn(&Node, usize) -> Result<RecordId> = Node::rid;
    let _: fn(&Node) -> Option<PageId> = Node::next_leaf;
    let _: fn(&mut Node, Option<PageId>) = Node::set_next_leaf;
    let _: fn(&Node) -> Result<PageId> = Node::leftmost;
    let _: fn(&mut Node, PageId) = Node::set_leftmost;
    let _: fn(&mut Node, &[u8], RecordId) -> Result<()> = Node::push_leaf;
    let _: fn(&mut Node, &[u8], PageId) -> Result<()> = Node::push_internal;

    let _: fn(Rc<dyn PageSource>) -> Result<BTree> = BTree::create;
    let _: fn(Rc<dyn PageSource>, PageId) -> Result<BTree> = BTree::open;
    let _: fn(&BTree) -> PageId = BTree::root;
    let _: fn(&BTree, &[u8]) -> Result<Vec<RecordId>> = BTree::get;
    let _: fn(&BTree, Option<&[u8]>, Option<&[u8]>) -> Result<Vec<(Vec<u8>, RecordId)>> =
        BTree::range;
    let _: fn(&BTree, Option<&[u8]>, Option<&[u8]>) -> Result<Vec<(Vec<u8>, RecordId)>> =
        <BTree as RangeIndex>::range;
}

#[test]
fn node_layout_round_trips_through_bytes() {
    let mut leaf = Node::new(NodeKind::Leaf);
    assert_eq!(leaf.kind(), NodeKind::Leaf);
    leaf.push_leaf(b"10", rid(4, 2)).unwrap();
    leaf.push_leaf(b"20", rid(4, 3)).unwrap();
    leaf.set_next_leaf(Some(PageId::new(7)));
    assert_eq!(leaf.key_count(), 2);
    assert_eq!(leaf.key(0).unwrap(), b"10");
    assert_eq!(leaf.key(1).unwrap(), b"20");
    assert_eq!(leaf.rid(1).unwrap(), rid(4, 3));
    assert_eq!(leaf.next_leaf(), Some(PageId::new(7)));

    let parsed = Node::from_bytes(*leaf.as_bytes());
    assert_eq!(parsed.kind(), NodeKind::Leaf);
    assert_eq!(parsed.key_count(), 2);
    assert_eq!(parsed.key(0).unwrap(), b"10");
    assert_eq!(parsed.next_leaf(), Some(PageId::new(7)));

    let mut inner = Node::new(NodeKind::Internal);
    inner.set_leftmost(PageId::new(1));
    inner.push_internal(b"10", PageId::new(2)).unwrap();
    inner.push_internal(b"20", PageId::new(3)).unwrap();
    assert_eq!(inner.key_count(), 2);
    assert_eq!(inner.leftmost().unwrap(), PageId::new(1));
    assert_eq!(inner.child(0).unwrap(), PageId::new(1));
    assert_eq!(inner.child(1).unwrap(), PageId::new(2));
    assert_eq!(inner.child(2).unwrap(), PageId::new(3));
    assert!(inner.child(3).is_err());
}

#[test]
fn a_lookup_walks_root_to_leaf() {
    let fixture = Fixture::new("stage07-lookup");
    let disk = fixture.disk();
    let root = toy_tree(&disk);
    let tree = BTree::open(disk, root).expect("open the toy tree");
    assert_eq!(tree.root(), root);

    assert_eq!(tree.get(b"6").expect("look up 6"), vec![rid(1, 5)]);
    assert_eq!(tree.get(b"4").expect("look up 4"), vec![rid(1, 3)]);
    assert_eq!(tree.get(b"1").expect("look up 1"), vec![rid(1, 0)]);
    assert_eq!(tree.get(b"9").expect("look up 9"), vec![rid(1, 7)]);
    assert!(tree.get(b"8").expect("look up a missing key").is_empty());
}

#[test]
fn a_range_scan_follows_the_leaf_chain() {
    let fixture = Fixture::new("stage07-range");
    let disk = fixture.disk();
    let root = toy_tree(&disk);
    let tree = BTree::open(disk, root).expect("open the toy tree");

    let middle = tree.range(Some(b"3"), Some(b"7")).expect("range 3..7");
    assert_eq!(
        middle,
        vec![
            (b"3".to_vec(), rid(1, 2)),
            (b"4".to_vec(), rid(1, 3)),
            (b"5".to_vec(), rid(1, 4)),
            (b"6".to_vec(), rid(1, 5)),
            (b"7".to_vec(), rid(1, 6)),
        ]
    );
    let all = tree.range(None, None).expect("range all");
    assert_eq!(all.len(), 8);
    assert_eq!(all.first().unwrap().0, b"1");
    assert_eq!(all.last().unwrap().0, b"9");
    let low = tree.range(None, Some(b"2")).expect("range up to 2");
    assert_eq!(low.len(), 2);
    let high = tree.range(Some(b"8"), None).expect("range from 8");
    assert_eq!(high, vec![(b"9".to_vec(), rid(1, 7))]);
    let one = tree.range(Some(b"5"), Some(b"5")).expect("range one key");
    assert_eq!(one, vec![(b"5".to_vec(), rid(1, 4))]);
    let none = tree.range(Some(b"8"), Some(b"8")).expect("empty range");
    assert!(none.is_empty());
}

#[test]
fn the_range_index_trait_matches_the_inherent_scan() {
    let fixture = Fixture::new("stage07-trait");
    let disk = fixture.disk();
    let root = toy_tree(&disk);
    let tree = BTree::open(disk, root).expect("open the toy tree");
    assert_eq!(
        tree.range(Some(b"4"), Some(b"6")).unwrap(),
        RangeIndex::range(&tree, Some(b"4"), Some(b"6")).unwrap()
    );
}
