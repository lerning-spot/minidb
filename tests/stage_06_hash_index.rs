//! Stage 6: the hash index and index metadata in the catalog.

#![allow(clippy::type_complexity)]

mod common;

use std::rc::Rc;

use common::Fixture;
use minidb::catalog::{Catalog, IndexInfo, TableId};
use minidb::index::hash::HashIndex;
use minidb::index::Index;
use minidb::storage::disk::PageSource;
use minidb::storage::page::{PageId, RecordId, SlotId};
use minidb::types::{Column, DataType, Schema};
use minidb::Result;

fn rid(page: u32, slot: u16) -> RecordId {
    RecordId::new(PageId::new(page), SlotId::new(slot))
}

fn key(value: u64) -> [u8; 8] {
    value.to_be_bytes()
}

#[test]
fn stage_06_hash_index_surface_is_pinned() {
    let _: fn(Rc<dyn PageSource>, usize) -> Result<HashIndex> = HashIndex::new;
    let _: fn(&HashIndex) -> usize = HashIndex::bucket_count;
    let _: fn(&HashIndex) -> f64 = HashIndex::load_factor;
    let _: fn(&mut HashIndex, &[u8], RecordId) -> Result<()> = <HashIndex as Index>::insert;
    let _: fn(&HashIndex, &[u8]) -> Result<Vec<RecordId>> = <HashIndex as Index>::get;
    let _: fn(&mut HashIndex, &[u8], RecordId) -> Result<bool> = <HashIndex as Index>::remove;

    let _: fn(&str, TableId, usize, PageId) -> IndexInfo = IndexInfo::new;
    let _: fn(&mut Catalog, TableId, &str, usize, PageId) -> Result<()> = Catalog::create_index;
    let _: for<'a> fn(&'a Catalog, TableId, &str) -> Option<&'a IndexInfo> = Catalog::index;
}

#[test]
fn insert_get_and_remove_round_trip() {
    let fixture = Fixture::new("stage06-round-trip");
    let disk = fixture.disk();
    let mut index = HashIndex::new(disk, 4).expect("create the hash index");
    assert_eq!(index.bucket_count(), 4);

    for value in 0..64u64 {
        index
.insert(&key(value), rid(value as u32, value as u16))
.expect("insert a key");
    }
    for value in 0..64u64 {
        assert_eq!(
            index.get(&key(value)).expect("look up a key"),
            vec![rid(value as u32, value as u16)]
        );
    }
    assert!(index.get(&key(999)).expect("missing key").is_empty());

    assert!(index
.remove(&key(7), rid(7, 7))
.expect("remove a present key"));
    assert!(!index
.remove(&key(7), rid(7, 7))
.expect("remove an absent key"));
    assert!(index
.get(&key(7))
.expect("look up the removed key")
.is_empty());
    assert_eq!(index.get(&key(8)).expect("neighbour key"), vec![rid(8, 8)]);
}

#[test]
fn a_full_bucket_chains_overflow_pages_before_it_splits() {
    let fixture = Fixture::new("stage06-overflow");
    let disk = fixture.disk();
    let mut index = HashIndex::new(disk, 4).expect("create the hash index");

    // One key, many RIDs: every entry hashes to the same side, so a split
    // cannot separate them and the bucket must chain overflow pages.
    let same_key = key(42);
    for slot in 0..400u16 {
        index
.insert(&same_key, rid(1, slot))
.expect("insert a duplicate key");
    }
    assert_eq!(index.bucket_count(), 4);
    assert_eq!(index.get(&same_key).expect("look up duplicates").len(), 400);

    assert!(index
.remove(&same_key, rid(1, 200))
.expect("remove one duplicate"));
    assert_eq!(index.get(&same_key).expect("look up duplicates").len(), 399);
}

#[test]
fn the_directory_doubles_under_load() {
    let fixture = Fixture::new("stage06-growth");
    let disk = fixture.disk();
    let mut index = HashIndex::new(disk, 4).expect("create the hash index");
    let start = index.bucket_count();

    for value in 0..2_000u64 {
        index
.insert(&key(value), rid(value as u32, 0))
.expect("insert a key");
    }
    assert!(
        index.bucket_count() > start,
        "the directory should double, got {}",
        index.bucket_count()
    );
    assert!(index.bucket_count().is_power_of_two());
    assert!(index.load_factor() > 0.0);
    assert!(index.load_factor() < 2.0);
    for value in 0..2_000u64 {
        assert_eq!(
            index.get(&key(value)).expect("look up a key"),
            vec![rid(value as u32, 0)]
        );
    }
}

#[test]
fn the_index_works_over_a_buffer_pool() {
    let fixture = Fixture::new("stage06-pool");
    let pool: Rc<dyn PageSource> = fixture.pool(16);
    let mut index = HashIndex::new(pool, 4).expect("create the hash index");
    for value in 0..128u64 {
        index
.insert(&key(value), rid(value as u32, 0))
.expect("insert through the pool");
    }
    for value in 0..128u64 {
        assert_eq!(
            index.get(&key(value)).expect("look up through the pool"),
            vec![rid(value as u32, 0)]
        );
    }
}

#[test]
fn the_catalog_records_index_metadata() {
    let schema = Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("name", DataType::Text, true),
    ]);
    let mut catalog = Catalog::new();
    let table = catalog
.create_table("users", schema, PageId::new(0))
.expect("create a table");
    catalog
.create_index(table, "users_id", 0, PageId::new(9))
.expect("create an index");

    let index = catalog.index(table, "users_id").expect("find the index");
    assert_eq!(index.name, "users_id");
    assert_eq!(index.table, table);
    assert_eq!(index.column, 0);
    assert_eq!(index.root_page, PageId::new(9));
    let stored = &catalog.table("users").expect("find the table").indexes()[0];
    assert_eq!(stored.name, "users_id");
    assert_eq!(stored.root_page, PageId::new(9));
    assert!(catalog.index(table, "missing").is_none());
    assert!(catalog
.create_index(table, "users_id", 1, PageId::new(10))
.is_err());
    assert!(catalog
.create_index(table, "bad_column", 2, PageId::new(10))
.is_err());
}
