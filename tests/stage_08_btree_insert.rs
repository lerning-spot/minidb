//! Stage 8: B+ tree inserts, splits and deletes.

#![allow(clippy::type_complexity)]

mod common;

use std::rc::Rc;

use common::Fixture;
use minidb::index::btree::node::{Node, NodeKind};
use minidb::index::btree::tree::BTree;
use minidb::index::Index;
use minidb::storage::disk::{DiskManager, PageSource};
use minidb::storage::page::{PageId, RecordId, SlotId};
use minidb::Result;

fn rid(page: u32, slot: u16) -> RecordId {
    RecordId::new(PageId::new(page), SlotId::new(slot))
}

/// A big-endian integer key: byte order equals numeric order.
fn key(value: i64) -> [u8; 8] {
    value.to_be_bytes()
}

fn height(disk: &DiskManager, root: PageId) -> usize {
    let mut page_id = root;
    let mut levels = 0;
    loop {
        let node = Node::from_bytes(disk.read_page(page_id).expect("read a node"));
        levels += 1;
        match node.kind() {
            NodeKind::Leaf => return levels,
            NodeKind::Internal => page_id = node.child(0).expect("leftmost child"),
        }
    }
}

fn leaf_chain(disk: &DiskManager, root: PageId) -> Vec<PageId> {
    let mut page_id = root;
    loop {
        let node = Node::from_bytes(disk.read_page(page_id).expect("read a node"));
        match node.kind() {
            NodeKind::Leaf => break,
            NodeKind::Internal => page_id = node.child(0).expect("leftmost child"),
        }
    }
    let mut leaves = vec![page_id];
    loop {
        let node = Node::from_bytes(disk.read_page(page_id).expect("read a leaf"));
        match node.next_leaf() {
            Some(next) => {
                leaves.push(next);
                page_id = next;
            }
            None => return leaves,
        }
    }
}

fn internal_below_root(disk: &DiskManager, root: PageId) -> Vec<PageId> {
    let mut found = Vec::new();
    let mut stack = vec![(0usize, root)];
    while let Some((depth, page_id)) = stack.pop() {
        let node = Node::from_bytes(disk.read_page(page_id).expect("read a node"));
        if node.kind() == NodeKind::Internal {
            if depth > 0 {
                found.push(page_id);
            }
            for index in 0..=node.key_count() {
                stack.push((depth + 1, node.child(index).expect("child")));
            }
        }
    }
    found
}

#[test]
fn stage_08_btree_insert_surface_is_pinned() {
    let _: fn(&mut BTree, &[u8], RecordId) -> Result<()> = BTree::insert;
    let _: fn(&mut BTree, &[u8], RecordId) -> Result<bool> = BTree::remove;
    let _: fn(&mut BTree, &[u8], RecordId) -> Result<()> = <BTree as Index>::insert;
    let _: fn(&BTree, &[u8]) -> Result<Vec<RecordId>> = <BTree as Index>::get;
    let _: fn(&mut BTree, &[u8], RecordId) -> Result<bool> = <BTree as Index>::remove;
    let _: fn(Rc<dyn PageSource>, usize) -> Result<BTree> = BTree::with_max_keys;
}

#[test]
fn insert_get_and_remove_round_trip() {
    let fixture = Fixture::new("stage08-round-trip");
    let disk = fixture.disk();
    let mut tree = BTree::create(disk).expect("create a tree");
    let mut values: Vec<i64> = (0..100).collect();
    values.rotate_left(37);

    for value in &values {
        tree.insert(&key(*value), rid(*value as u32, 0))
.expect("insert a key");
    }
    for value in 0..100 {
        assert_eq!(
            tree.get(&key(value)).expect("look up a key"),
            vec![rid(value as u32, 0)]
        );
    }
    assert!(tree.get(&key(1_000)).expect("missing key").is_empty());

    for value in (0..100).step_by(2) {
        assert!(tree
.remove(&key(value), rid(value as u32, 0))
.expect("remove a present key"));
        assert!(!tree
.remove(&key(value), rid(value as u32, 0))
.expect("remove an absent key"));
    }
    for value in (0..100).step_by(2) {
        assert!(tree
.get(&key(value))
.expect("look up a removed key")
.is_empty());
    }
    for value in (1..100).step_by(2) {
        assert_eq!(
            tree.get(&key(value)).expect("look up a live key"),
            vec![rid(value as u32, 0)]
        );
    }
}

#[test]
fn a_leaf_split_copies_the_separator_up() {
    let fixture = Fixture::new("stage08-leaf-split");
    let disk = fixture.disk();
    let mut tree = BTree::with_max_keys(disk.clone(), 2).expect("create a toy tree");
    assert_eq!(height(&disk, tree.root()), 1);

    tree.insert(&key(10), rid(10, 0)).unwrap();
    tree.insert(&key(20), rid(20, 0)).unwrap();
    assert_eq!(height(&disk, tree.root()), 1);
    tree.insert(&key(30), rid(30, 0)).unwrap();

    let root = Node::from_bytes(disk.read_page(tree.root()).expect("read the root"));
    assert_eq!(root.kind(), NodeKind::Internal);
    assert_eq!(root.key_count(), 1);
    assert_eq!(root.key(0).unwrap(), &key(20));
    assert_eq!(height(&disk, tree.root()), 2);
    assert_eq!(leaf_chain(&disk, tree.root()).len(), 2);
    for value in [10, 20, 30] {
        assert_eq!(tree.get(&key(value)).unwrap(), vec![rid(value as u32, 0)]);
    }
}

#[test]
fn an_inner_split_can_happen_below_the_root() {
    let fixture = Fixture::new("stage08-inner-split");
    let disk = fixture.disk();
    let mut tree = BTree::with_max_keys(disk.clone(), 2).expect("create a toy tree");
    for value in 0..64 {
        tree.insert(&key(value), rid(value as u32, 0)).unwrap();
    }

    // A non-root inner node only exists once the tree is four levels deep.
    assert!(height(&disk, tree.root()) >= 4);
    assert!(!internal_below_root(&disk, tree.root()).is_empty());
    for value in 0..64 {
        assert_eq!(tree.get(&key(value)).unwrap(), vec![rid(value as u32, 0)]);
    }
}

#[test]
fn a_root_split_grows_the_height() {
    let fixture = Fixture::new("stage08-root-split");
    let disk = fixture.disk();
    let mut tree = BTree::with_max_keys(disk.clone(), 2).expect("create a toy tree");
    let mut roots = Vec::new();
    let mut heights = Vec::new();
    for value in 0..16 {
        tree.insert(&key(value), rid(value as u32, 0)).unwrap();
        roots.push(tree.root());
        heights.push(height(&disk, tree.root()));
    }

    let root_changes = roots.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!(root_changes >= 2, "root splits: {root_changes}");
    assert!(heights.iter().any(|levels| *levels >= 3));
    assert!(heights.windows(2).any(|pair| pair[0] < pair[1]));
    for value in 0..16 {
        assert_eq!(tree.get(&key(value)).unwrap(), vec![rid(value as u32, 0)]);
    }
}

#[test]
fn remove_leaves_an_underfull_leaf_in_place() {
    let fixture = Fixture::new("stage08-no-merge");
    let disk = fixture.disk();
    let mut tree = BTree::with_max_keys(disk.clone(), 2).expect("create a toy tree");
    for value in [10, 20, 30] {
        tree.insert(&key(value), rid(value as u32, 0)).unwrap();
    }
    let leaves_before = leaf_chain(&disk, tree.root()).len();
    let height_before = height(&disk, tree.root());

    assert!(tree.remove(&key(20), rid(20, 0)).unwrap());
    assert!(tree.remove(&key(30), rid(30, 0)).unwrap());

    // Lazy deletion: the right leaf is now empty but is not merged away.
    assert_eq!(leaf_chain(&disk, tree.root()).len(), leaves_before);
    assert_eq!(height(&disk, tree.root()), height_before);
    assert_eq!(tree.get(&key(10)).unwrap(), vec![rid(10, 0)]);
    assert!(tree.get(&key(20)).unwrap().is_empty());
    assert!(tree.get(&key(30)).unwrap().is_empty());
}

#[test]
fn duplicate_keys_keep_every_rid() {
    let fixture = Fixture::new("stage08-duplicates");
    let disk = fixture.disk();
    let mut tree = BTree::create(disk).expect("create a tree");
    for slot in 0..100u16 {
        tree.insert(&key(7), rid(7, slot))
.expect("insert a duplicate");
    }
    assert_eq!(tree.get(&key(7)).unwrap().len(), 100);
    assert!(tree.remove(&key(7), rid(7, 42)).unwrap());
    assert!(!tree.remove(&key(7), rid(7, 42)).unwrap());
    assert_eq!(tree.get(&key(7)).unwrap().len(), 99);
}

#[test]
fn a_range_scan_returns_sorted_keys_across_leaves() {
    let fixture = Fixture::new("stage08-range");
    let disk = fixture.disk();
    let mut tree = BTree::create(disk).expect("create a tree");
    let mut values: Vec<i64> = (0..500).collect();
    values.rotate_left(211);
    for value in &values {
        tree.insert(&key(*value), rid(*value as u32, 0)).unwrap();
    }

    let pairs = tree.range(Some(&key(100)), Some(&key(199))).unwrap();
    assert_eq!(pairs.len(), 100);
    for (index, (stored, _)) in pairs.iter().enumerate() {
        assert_eq!(stored.as_slice(), &key(100 + index as i64));
    }
    let all = tree.range(None, None).unwrap();
    assert_eq!(all.len(), 500);
    assert!(all.windows(2).all(|pair| pair[0].0 <= pair[1].0));
}

#[test]
fn ten_thousand_key_insert_lookup_and_range_property() {
    let fixture = Fixture::new("stage08-property");
    let disk = fixture.disk();
    let mut tree = BTree::create(disk).expect("create a tree");

    // A seeded LCG drives a Fisher-Yates shuffle: deterministic, no dependency.
    let mut values: Vec<i64> = (0..10_000).collect();
    let mut state = 0x5eed_1234_abcd_ef01u64;
    for index in (1..values.len()).rev() {
        state = state
.wrapping_mul(6_364_136_223_846_793_005)
.wrapping_add(1);
        let swap = (state as usize) % (index + 1);
        values.swap(index, swap);
    }

    for value in &values {
        tree.insert(&key(*value), rid(*value as u32, 0))
.expect("insert one of 10,000 keys");
    }
    for value in 0..10_000i64 {
        assert_eq!(
            tree.get(&key(value)).expect("look up one of 10,000 keys"),
            vec![rid(value as u32, 0)]
        );
    }

    let all = tree.range(None, None).expect("full range");
    assert_eq!(all.len(), 10_000);
    assert!(all.windows(2).all(|pair| pair[0].0 <= pair[1].0));
    assert_eq!(all.first().unwrap().0.as_slice(), &key(0));
    assert_eq!(all.last().unwrap().0.as_slice(), &key(9_999));

    let window = tree
.range(Some(&key(2_500)), Some(&key(7_499)))
.expect("range window");
    assert_eq!(window.len(), 5_000);
    assert_eq!(window.first().unwrap().0.as_slice(), &key(2_500));
    assert_eq!(window.last().unwrap().0.as_slice(), &key(7_499));

    for value in (0..10_000i64).step_by(10) {
        assert!(tree
.remove(&key(value), rid(value as u32, 0))
.expect("remove one key in ten"));
    }
    for value in 0..10_000i64 {
        let found = tree.get(&key(value)).expect("look up after removals");
        if value % 10 == 0 {
            assert!(found.is_empty(), "key {value} should be gone");
        } else {
            assert_eq!(
                found,
                vec![rid(value as u32, 0)],
                "key {value} should remain"
            );
        }
    }
}

#[test]
fn a_toy_tree_needs_at_least_two_keys_per_node() {
    let fixture = Fixture::new("stage08-tiny");
    let disk = fixture.disk();
    assert!(BTree::with_max_keys(disk, 1).is_err());
}
