//! Stage 2: slotted pages. The surface is pinned, then exercised: insert,
//! lookup, delete, compaction with stable RIDs, and the reserved page LSN.

#![allow(clippy::type_complexity)]

mod common;

use minidb::storage::page::{PageId, RecordId, SlotId, SlottedPage, PAGE_HEADER_SIZE, PAGE_SIZE};
use minidb::Error;

#[test]
fn stage_02_slotted_pages_surface_is_pinned() {
    let _: usize = PAGE_SIZE;
    let _: usize = PAGE_HEADER_SIZE;
    let _: fn(u32) -> PageId = PageId::new;
    let _: fn(PageId) -> u32 = PageId::value;
    let _: fn(u16) -> SlotId = SlotId::new;
    let _: fn(SlotId) -> u16 = SlotId::value;
    let _: fn(PageId, SlotId) -> RecordId = RecordId::new;
    let _: fn() -> SlottedPage = SlottedPage::new;
    let _: fn() -> SlottedPage = SlottedPage::default;
    let _: fn([u8; PAGE_SIZE]) -> SlottedPage = SlottedPage::from_bytes;
    let _: for<'a> fn(&'a SlottedPage) -> &'a [u8; PAGE_SIZE] = SlottedPage::as_bytes;
    let _: for<'a> fn(&'a mut SlottedPage) -> &'a mut [u8; PAGE_SIZE] = SlottedPage::as_bytes_mut;
    let _: fn(&SlottedPage) -> u64 = SlottedPage::page_lsn;
    let _: fn(&mut SlottedPage, u64) = SlottedPage::set_page_lsn;
    let _: fn(&SlottedPage) -> usize = SlottedPage::free_space;
    let _: fn(&SlottedPage) -> usize = SlottedPage::live_count;
    let _: fn(&mut SlottedPage, &[u8]) -> minidb::Result<SlotId> = SlottedPage::insert;
    let _: for<'a> fn(&'a SlottedPage, SlotId) -> minidb::Result<&'a [u8]> = SlottedPage::get;
    let _: fn(&mut SlottedPage, SlotId) -> minidb::Result<bool> = SlottedPage::delete;
    let _: fn(&mut SlottedPage) -> minidb::Result<()> = SlottedPage::compact;
}

#[test]
fn a_new_page_reserves_its_header_and_page_lsn() {
    let mut page = SlottedPage::new();
    assert_eq!(page.page_lsn(), 0, "the WAL seam starts at zero");
    assert_eq!(page.live_count(), 0);
    assert_eq!(page.free_space(), PAGE_SIZE - PAGE_HEADER_SIZE);

    page.set_page_lsn(0);
    assert_eq!(page.page_lsn(), 0, "zero round-trips through the header");
    page.set_page_lsn(99);
    assert_eq!(page.page_lsn(), 99);

    let copied = SlottedPage::from_bytes(*page.as_bytes());
    assert_eq!(copied.page_lsn(), 99);
    assert_eq!(copied.as_bytes(), page.as_bytes());
}

#[test]
fn insert_and_get_round_trip_three_records() {
    let mut page = SlottedPage::new();
    let tuples = [b"Ada".as_slice(), b"Grace".as_slice(), b"Edsger".as_slice()];
    let mut slots = Vec::new();
    for tuple in tuples {
        slots.push(page.insert(tuple).expect("insert a tuple"));
    }

    assert_eq!(slots, vec![SlotId(0), SlotId(1), SlotId(2)]);
    for (slot, tuple) in slots.iter().zip(tuples) {
        assert_eq!(page.get(*slot).unwrap(), tuple);
    }
    assert_eq!(page.live_count(), 3);
    assert_eq!(
        page.free_space(),
        PAGE_SIZE - PAGE_HEADER_SIZE - 3 * 4 - tuples.iter().map(|t| t.len()).sum::<usize>()
    );
    assert_eq!(RecordId::new(PageId(3), SlotId(1)).page.value(), 3);
}

#[test]
fn compaction_keeps_every_live_rid_readable() {
    let mut page = SlottedPage::new();
    let keep = [
        (SlotId(0), b"first record".to_vec()),
        (SlotId(1), b"second record".to_vec()),
        (SlotId(2), b"third record".to_vec()),
    ];
    for (_, tuple) in &keep {
        page.insert(tuple).unwrap();
    }

    assert!(page.delete(SlotId(1)).unwrap(), "the middle record is live");
    assert!(
        !page.delete(SlotId(1)).unwrap(),
        "a tombstone stays deleted"
    );
    assert_eq!(page.live_count(), 2);
    let before = page.free_space();

    page.compact().expect("compact the tuple area");
    assert_eq!(page.live_count(), 2);
    assert!(
        page.free_space() > before,
        "compaction reclaims the hole left by the delete"
    );

    assert!(matches!(page.get(SlotId(1)), Err(Error::NotFound)));
    assert_eq!(page.get(SlotId(0)).unwrap(), b"first record");
    assert_eq!(page.get(SlotId(2)).unwrap(), b"third record");

    // Compaction is idempotent and does not renumber slots.
    let free = page.free_space();
    page.compact().expect("compact twice");
    assert_eq!(page.free_space(), free);
    assert_eq!(page.get(SlotId(0)).unwrap(), b"first record");
    assert_eq!(page.get(SlotId(2)).unwrap(), b"third record");
}

#[test]
fn a_full_page_refuses_an_insert_and_keeps_its_bytes() {
    let mut page = SlottedPage::new();
    let first = vec![b'a'; 1000];
    page.insert(&first).unwrap();

    let free = page.free_space();
    let too_big = vec![b'b'; free - 4 + 1];
    assert!(matches!(page.insert(&too_big), Err(Error::Full)));
    assert_eq!(page.live_count(), 1);
    assert_eq!(page.get(SlotId(0)).unwrap(), first);

    let exact = vec![b'c'; free - 4];
    let slot = page.insert(&exact).expect("the exact fit goes in");
    assert_eq!(page.get(slot).unwrap(), exact);
    assert_eq!(page.free_space(), 0);
}

#[test]
fn a_bad_slot_is_reported_not_dereferenced() {
    let mut page = SlottedPage::new();
    assert!(matches!(page.get(SlotId(0)), Err(Error::NotFound)));
    assert!(matches!(page.delete(SlotId(0)), Err(Error::NotFound)));
    page.insert(b"x").unwrap();
    assert!(matches!(page.delete(SlotId(7)), Err(Error::NotFound)));
}

#[test]
fn page_and_slot_ids_are_small_values() {
    assert_eq!(PageId::new(42).value(), 42);
    assert_eq!(SlotId::new(7).value(), 7);
    assert_eq!(RecordId::new(PageId(42), SlotId(7)).slot, SlotId(7));
    let _ = SlottedPage::default();
}
