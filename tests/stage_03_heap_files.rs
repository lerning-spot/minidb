//! Stage 3: heap files, the disk manager and the catalog. The surface is
//! pinned, then the page file, the heap chain and the catalog are exercised.

#![allow(clippy::type_complexity)]

mod common;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use common::Fixture;
use minidb::catalog::{Catalog, TableId, TableInfo};
use minidb::storage::disk::{DiskManager, PageSource};
use minidb::storage::heap::{AccessCtx, FreeSpaceMap, HeapFile, HeapScan};
use minidb::storage::page::{PageId, RecordId, SlottedPage, PAGE_SIZE};
use minidb::types::{Column, DataType, Schema};
use minidb::{Database, Error, Result};

#[test]
fn stage_03_heap_files_surface_is_pinned() {
    let _: fn(&Path) -> Result<DiskManager> = DiskManager::open;
    let _: fn(&DiskManager, PageId) -> Result<[u8; PAGE_SIZE]> = DiskManager::read_page;
    let _: fn(&DiskManager, PageId, &[u8; PAGE_SIZE]) -> Result<()> = DiskManager::write_page;
    let _: fn(&DiskManager) -> Result<PageId> = DiskManager::allocate;
    let _: fn(&DiskManager) -> Result<u32> = DiskManager::page_count;
    let _: fn(&DiskManager) -> Result<()> = DiskManager::sync;
    let _: for<'a> fn(&'a DiskManager) -> &'a Path = DiskManager::path;
    let _: fn(&DiskManager, PageId) -> Result<[u8; PAGE_SIZE]> =
        <DiskManager as PageSource>::read_page;

    let _: fn() -> FreeSpaceMap = FreeSpaceMap::new;
    let _: fn(&FreeSpaceMap, PageId) -> Option<usize> = FreeSpaceMap::free_space;
    let _: fn(&mut FreeSpaceMap, PageId, usize) = FreeSpaceMap::update;
    let _: fn(&mut FreeSpaceMap, PageId) = FreeSpaceMap::remove;
    let _: fn() -> AccessCtx = AccessCtx::new;

    let _: fn(Rc<dyn PageSource>) -> Result<HeapFile> = HeapFile::create;
    let _: fn(Rc<dyn PageSource>, PageId) -> Result<HeapFile> = HeapFile::open;
    let _: fn(&HeapFile) -> PageId = HeapFile::first_page;
    let _: fn(&HeapFile, &AccessCtx, &[u8]) -> Result<RecordId> = HeapFile::insert;
    let _: fn(&HeapFile, &AccessCtx, RecordId) -> Result<Vec<u8>> = HeapFile::get;
    let _: fn(&HeapFile, &AccessCtx, RecordId) -> Result<bool> = HeapFile::delete;
    let _: fn(&HeapFile, &AccessCtx) -> Result<HeapScan> = HeapFile::scan;
    let _: fn(&mut HeapScan) -> Option<Result<(RecordId, Vec<u8>)>> = <HeapScan as Iterator>::next;

    let _: fn() -> Catalog = Catalog::new;
    let _: fn(&mut Catalog, &str, Schema, PageId) -> Result<TableId> = Catalog::create_table;
    let _: for<'a> fn(&'a Catalog, &str) -> Option<&'a TableInfo> = Catalog::table;
    let _: for<'a> fn(&'a Catalog, TableId) -> Option<&'a TableInfo> = Catalog::table_by_id;
    let _: for<'a> fn(&'a Catalog) -> Vec<&'a TableInfo> = Catalog::tables;
    let _: fn(&mut Catalog, TableId, PageId) -> Result<()> = Catalog::set_root_page;

    let _: fn(TableId, &str, Schema, PageId) -> TableInfo = TableInfo::new;
    let _: fn(&TableInfo) -> TableId = TableInfo::id;
    let _: for<'a> fn(&'a TableInfo) -> &'a str = TableInfo::name;
    let _: for<'a> fn(&'a TableInfo) -> &'a Schema = TableInfo::schema;
    let _: fn(&TableInfo) -> PageId = TableInfo::root_page;

    let _: fn(&Path) -> Result<Database> = Database::open;
    let _: fn(&Database, &str, Schema) -> Result<TableId> = Database::create_table;
    let _: fn(&Database) -> &Rc<RefCell<Catalog>> = Database::catalog;
    let _: fn(&Database, &str) -> Option<TableInfo> = Database::table;
}

fn schema() -> Schema {
    Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("name", DataType::Text, true),
    ])
}

#[test]
fn a_page_file_reads_back_the_page_it_wrote() {
    let fixture = Fixture::new("stage03-disk");
    let disk = DiskManager::open(&fixture.path().join("pages.db")).expect("open the page file");
    assert_eq!(disk.page_count().unwrap(), 0);
    assert!(matches!(disk.read_page(PageId(0)), Err(Error::NotFound)));

    let first = disk.allocate().expect("allocate page 0");
    let second = disk.allocate().expect("allocate page 1");
    assert_eq!((first.value(), second.value()), (0, 1));
    assert_eq!(disk.page_count().unwrap(), 2);

    let mut page = SlottedPage::new();
    page.insert(b"hello").unwrap();
    disk.write_page(first, page.as_bytes()).unwrap();
    disk.sync().unwrap();

    let mut zero = [0u8; PAGE_SIZE];
    zero[0] = 0xab;
    let mut other = [0u8; PAGE_SIZE];
    other[0] = 0xcd;
    disk.write_page(second, &zero).unwrap();
    disk.write_page(second, &other).unwrap();
    assert_eq!(disk.read_page(second).unwrap()[0], 0xcd);
    assert_eq!(disk.read_page(first).unwrap(), *page.as_bytes());
    assert_eq!(disk.path(), fixture.path().join("pages.db"));
}

#[test]
fn a_page_file_is_reopened_with_its_page_count() {
    let fixture = Fixture::new("stage03-reopen");
    let path = fixture.path().join("pages.db");
    {
        let disk = DiskManager::open(&path).unwrap();
        disk.allocate().unwrap();
        let page_id = disk.allocate().unwrap();
        let mut page = SlottedPage::new();
        page.set_page_lsn(0);
        page.insert(b"durable").unwrap();
        disk.write_page(page_id, page.as_bytes()).unwrap();
        disk.sync().unwrap();
    }
    let disk = DiskManager::open(&path).unwrap();
    assert_eq!(disk.page_count().unwrap(), 2);
    let page = SlottedPage::from_bytes(disk.read_page(PageId(1)).unwrap());
    assert_eq!(page.get(minidb::SlotId(0)).unwrap(), b"durable");
}

#[test]
fn a_file_that_is_not_whole_pages_is_corrupt() {
    let fixture = Fixture::new("stage03-corrupt");
    let path = fixture.path().join("bad.db");
    std::fs::write(&path, b"not a page").unwrap();
    assert!(matches!(DiskManager::open(&path), Err(Error::Corrupt(_))));
}

#[test]
fn a_heap_grows_across_pages_and_scans_every_live_record() {
    let fixture = Fixture::new("stage03-heap");
    let source = Rc::new(DiskManager::open(&fixture.path().join("heap.db")).unwrap());
    let heap = HeapFile::create(source.clone()).expect("create the heap");
    let ctx = AccessCtx::new();
    assert_eq!(heap.first_page(), PageId(0));
    assert_eq!(heap.first_page().value(), 0);

    let record = vec![b'x'; 900];
    let mut rids = Vec::new();
    for index in 0..10u8 {
        let mut tuple = record.clone();
        tuple[0] = index;
        rids.push(heap.insert(&ctx, &tuple).expect("insert"));
    }
    assert!(
        source.page_count().unwrap() >= 3,
        "ten 900-byte records need several pages"
    );
    assert_eq!(rids[0].page, PageId(0));
    assert!(
        rids.iter().any(|rid| rid.page != PageId(0)),
        "the heap allocated another page"
    );

    for (index, rid) in rids.iter().enumerate() {
        let tuple = heap.get(&ctx, *rid).unwrap();
        assert_eq!(tuple[0], index as u8);
    }

    let scanned: Vec<_> = heap
.scan(&ctx)
.unwrap()
.collect::<Result<Vec<_>>>()
.unwrap();
    assert_eq!(scanned.len(), 10);
    assert_eq!(
        scanned.iter().map(|(rid, _)| *rid).collect::<Vec<_>>(),
        rids
    );
}

#[test]
fn compaction_and_reopen_keep_live_rids_readable() {
    let fixture = Fixture::new("stage03-compact");
    let path = fixture.path().join("heap.db");
    let first_page;
    let kept_rid;
    let deleted_rid;
    {
        let source = Rc::new(DiskManager::open(&path).unwrap());
        let heap = HeapFile::create(source).unwrap();
        let ctx = AccessCtx::new();
        let records: Vec<Vec<u8>> = (0..8u8).map(|index| vec![index; 600]).collect();
        let mut rids = Vec::new();
        for record in &records {
            rids.push(heap.insert(&ctx, record).unwrap());
        }
        first_page = heap.first_page();
        kept_rid = rids[7];
        deleted_rid = rids[3];
        assert!(heap.delete(&ctx, deleted_rid).unwrap());
        assert!(!heap.delete(&ctx, deleted_rid).unwrap());
        assert!(matches!(heap.get(&ctx, deleted_rid), Err(Error::NotFound)));
        assert_eq!(heap.get(&ctx, kept_rid).unwrap(), records[7]);
    }

    let source = Rc::new(DiskManager::open(&path).unwrap());
    let heap = HeapFile::open(source, first_page).expect("reopen the heap");
    let ctx = AccessCtx::new();
    assert_eq!(heap.get(&ctx, kept_rid).unwrap(), vec![7u8; 600]);
    assert!(matches!(heap.get(&ctx, deleted_rid), Err(Error::NotFound)));
    assert_eq!(heap.first_page(), first_page);
    assert!(
        heap.scan(&ctx).unwrap().count() == 7,
        "seven records remain after the delete"
    );
}

#[test]
fn the_free_space_map_tracks_pages() {
    let mut map = FreeSpaceMap::new();
    map.update(PageId(3), 100);
    assert_eq!(map.free_space(PageId(3)), Some(100));
    map.update(PageId(3), 50);
    assert_eq!(map.free_space(PageId(3)), Some(50));
    map.remove(PageId(3));
    assert_eq!(map.free_space(PageId(3)), None);
    let _ = FreeSpaceMap::default();
    let _ = AccessCtx::default();
}

#[test]
fn the_catalog_maps_names_to_table_metadata() {
    let mut catalog = Catalog::new();
    let first = catalog
.create_table("users", schema(), PageId(0))
.expect("create users");
    let second = catalog
.create_table("orders", schema(), PageId(1))
.expect("create orders");
    assert_eq!(first, TableId(0));
    assert_eq!(second, TableId(1));

    assert_eq!(catalog.table("users").unwrap().id(), first);
    assert_eq!(catalog.tables().len(), 2);
    assert_eq!(catalog.table_by_id(second).unwrap().name(), "orders");
    assert_eq!(catalog.table("orders").unwrap().root_page(), PageId(1));

    assert!(matches!(
        catalog.create_table("users", schema(), PageId(2)),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        catalog.set_root_page(TableId(9), PageId(3)),
        Err(Error::NotFound)
    ));
    catalog.set_root_page(first, PageId(4)).unwrap();
    assert_eq!(catalog.table("users").unwrap().root_page(), PageId(4));

    let info = TableInfo::new(first, "users", schema(), PageId(4));
    assert_eq!(info.schema().len(), 2);
    assert_eq!(info.name(), "users");
    let _ = Catalog::default();
}

#[test]
fn a_database_opens_a_directory_and_registers_a_table() {
    let fixture = Fixture::new("stage03-db");
    let path = fixture.path().join("database");
    let database = Database::open(&path).expect("open the database");
    assert_eq!(database.catalog().borrow().tables().len(), 0);

    let id = database
.create_table("people", schema())
.expect("create a table");
    assert_eq!(id, TableId(0));
    let table = database.table("people").expect("look the table up");
    assert_eq!(table.schema().len(), 2);
    assert!(path.join("data.db").exists());
    assert!(matches!(
        database.create_table("people", schema()),
        Err(Error::Invalid(_))
    ));
}
