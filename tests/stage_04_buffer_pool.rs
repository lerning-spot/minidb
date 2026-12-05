//! Stage 4: the buffer pool and FIFO replacement. The surface is pinned, then
//! fetch/pin/unpin, write-back on eviction and the `PageSource` seam are
//! exercised against a real page file.

#![allow(clippy::type_complexity)]

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{seeded_source, Fixture};
use minidb::buffer::pool::{BufferPool, PageGuard};
use minidb::buffer::replacer::{Fifo, Replacer};
use minidb::storage::disk::{DiskManager, PageSource};
use minidb::storage::page::{PageId, SlottedPage, PAGE_SIZE};
use minidb::{Error, Result};

#[test]
fn stage_04_buffer_pool_surface_is_pinned() {
    let _: fn(Rc<dyn PageSource>, usize) -> Result<BufferPool> = BufferPool::new;
    let _: for<'a> fn(&'a BufferPool, PageId) -> Result<PageGuard<'a>> = BufferPool::fetch;
    let _: for<'a> fn(&'a BufferPool) -> Result<PageGuard<'a>> = BufferPool::new_page;
    let _: fn(&BufferPool, PageId, bool) -> Result<()> = BufferPool::unpin;
    let _: fn(&BufferPool, PageId) -> Result<()> = BufferPool::flush;
    let _: fn(&BufferPool) -> Result<()> = BufferPool::flush_all;
    let _: fn(&BufferPool) -> usize = BufferPool::capacity;
    let _: fn(&BufferPool) -> usize = BufferPool::pinned_count;
    let _: fn(&BufferPool) -> f64 = BufferPool::hit_ratio;
    let _: fn(&BufferPool, PageId) -> Result<[u8; PAGE_SIZE]> =
        <BufferPool as PageSource>::read_page;

    let _ = PageGuard::page_id;
    let _ = PageGuard::frame_id;
    let _ = PageGuard::lsn;
    let _ = PageGuard::set_lsn;
    let _ = PageGuard::mark_dirty;

    let _: fn() -> Fifo = Fifo::new;
    let _: fn(&mut Fifo, usize) = <Fifo as Replacer>::record_access;
    let _: fn(&mut Fifo) -> Option<usize> = <Fifo as Replacer>::pick_victim;
    let _: fn(&mut Fifo, usize) = <Fifo as Replacer>::remove;
    let _: fn(&mut Fifo, usize, bool) = <Fifo as Replacer>::set_evictable;
}

#[test]
fn a_miss_reads_disk_once_and_a_hit_reads_never() {
    let fixture = Fixture::new("stage04-hit");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source.clone(), 4).unwrap();
    assert_eq!(pool.capacity(), 4);
    assert_eq!(pool.hit_ratio(), 0.0);

    let guard = pool.fetch(PageId(2)).unwrap();
    assert_eq!(guard.page_id(), PageId(2));
    assert_eq!(guard.data()[0], 2);
    assert_eq!(source.reads(), 1);
    assert_eq!(pool.pinned_count(), 1);
    drop(guard);
    assert_eq!(pool.pinned_count(), 0);

    let again = pool.fetch(PageId(2)).unwrap();
    assert_eq!(again.data()[0], 2);
    assert_eq!(source.reads(), 1, "a hit does not reach the disk");
    assert_eq!(pool.hit_ratio(), 0.5);
    drop(again);
}

#[test]
fn a_guard_unpins_its_frame_on_drop() {
    let fixture = Fixture::new("stage04-guard");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source, 4).unwrap();

    {
        let _guard = pool.fetch(PageId(0)).unwrap();
        assert_eq!(pool.pinned_count(), 1);
    }
    assert_eq!(pool.pinned_count(), 0, "the dropped guard unpins");

    // No pin leaks after a panic-free scope: the frame is evictable again.
    let first = pool.fetch(PageId(0)).unwrap();
    assert_eq!(first.frame_id(), 0);
    drop(first);

    // And a second guard on the same page stacks pins, not frames.
    let one = pool.fetch(PageId(1)).unwrap();
    let two = pool.fetch(PageId(1)).unwrap();
    assert_eq!(one.frame_id(), two.frame_id());
    assert_eq!(pool.pinned_count(), 1, "one pinned frame holds the page");
    drop(one);
    assert_eq!(pool.pinned_count(), 1, "the second guard still pins it");
    drop(two);
    assert_eq!(pool.pinned_count(), 0);
}

#[test]
fn one_guard_can_be_dropped_while_another_page_is_borrowed() {
    let fixture = Fixture::new("stage04-frame-local");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source, 4).unwrap();

    let first = pool.fetch(PageId(0)).unwrap();
    let second = pool.fetch(PageId(1)).unwrap();
    let mut bytes = first.data_mut();
    bytes[0] = 0x5a;

    // A different page can still be fetched while frame 0's bytes are borrowed.
    let third = pool.fetch(PageId(2)).unwrap();
    assert_eq!(third.page_id(), PageId(2));
    drop(third);

    // Dropping the other guard touches only its own frame, then unpins it.
    drop(second);
    assert_eq!(pool.pinned_count(), 1, "only the borrowed guard is pinned");
    drop(bytes);
    drop(first);
    assert_eq!(pool.pinned_count(), 0);
}

#[test]
fn one_of_two_same_page_guards_drops_during_a_read_borrow() {
    let fixture = Fixture::new("stage04-same-frame-read");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source, 4).unwrap();

    let first = pool.fetch(PageId(1)).unwrap();
    let second = pool.fetch(PageId(1)).unwrap();
    assert_eq!(first.frame_id(), second.frame_id());
    let bytes = first.data();
    assert_eq!(bytes[0], 1);

    // Both guards pin the same frame; dropping one only touches its pin count.
    drop(second);
    assert_eq!(
        pool.pinned_count(),
        1,
        "the guard still reading page 1 keeps the frame pinned"
    );
    assert_eq!(bytes[0], 1);
    drop(bytes);
    drop(first);
    assert_eq!(pool.pinned_count(), 0);
}

#[test]
fn one_of_two_same_page_guards_drops_during_a_write_borrow() {
    let fixture = Fixture::new("stage04-same-frame-write");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source.clone(), 4).unwrap();

    let first = pool.fetch(PageId(1)).unwrap();
    let second = pool.fetch(PageId(1)).unwrap();
    let mut bytes = first.data_mut();
    bytes[1] = 0x5a;

    drop(second);
    assert_eq!(pool.pinned_count(), 1);
    drop(bytes);
    drop(first);
    assert_eq!(pool.pinned_count(), 0);

    // The write survives: the dropped guard did not clear the dirty bit.
    pool.flush(PageId(1)).unwrap();
    assert_eq!(source.writes(), 1);
    assert_eq!(source.disk().read_page(PageId(1)).unwrap()[1], 0x5a);
}

#[test]
fn fetching_a_resident_page_while_its_bytes_are_borrowed_is_a_hit() {
    let fixture = Fixture::new("stage04-same-frame-refetch");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source, 4).unwrap();

    let first = pool.fetch(PageId(2)).unwrap();
    {
        let bytes = first.data();
        let again = pool.fetch(PageId(2)).unwrap();
        assert_eq!(again.frame_id(), first.frame_id());
        assert_eq!(bytes[0], 2);
        drop(again);
    }
    {
        let mut bytes = first.data_mut();
        bytes[2] = 0x33;
        let again = pool.fetch(PageId(2)).unwrap();
        assert_eq!(again.frame_id(), first.frame_id());
        assert_eq!(pool.pinned_count(), 1);
        drop(again);
    }
    drop(first);
    assert_eq!(pool.pinned_count(), 0);
}

#[test]
fn flush_all_skips_a_frame_with_a_live_write_borrow() {
    let fixture = Fixture::new("stage04-flush-all-borrowed");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source.clone(), 4).unwrap();

    let guard = pool.fetch(PageId(0)).unwrap();
    let mut bytes = guard.data_mut();
    bytes[0] = 0x42;

    // A checkpoint must not panic while a page is being written.
    pool.flush_all().unwrap();
    assert_eq!(source.writes(), 0, "the borrowed frame is skipped");
    assert_eq!(pool.pinned_count(), 1);

    drop(bytes);
    pool.flush_all().unwrap();
    assert_eq!(source.writes(), 1);
    assert_eq!(source.disk().read_page(PageId(0)).unwrap()[0], 0x42);
    drop(guard);
    assert_eq!(pool.pinned_count(), 0);
}

#[test]
fn flush_reports_a_live_write_borrow_instead_of_panicking() {
    let fixture = Fixture::new("stage04-flush-borrowed");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source.clone(), 4).unwrap();

    let guard = pool.fetch(PageId(0)).unwrap();
    let mut bytes = guard.data_mut();
    bytes[0] = 0x44;
    assert!(matches!(pool.flush(PageId(0)), Err(Error::Invalid(_))));
    assert_eq!(source.writes(), 0);

    drop(bytes);
    pool.flush(PageId(0)).unwrap();
    assert_eq!(source.writes(), 1);
    assert_eq!(source.disk().read_page(PageId(0)).unwrap()[0], 0x44);
    drop(guard);
}

#[test]
fn a_failed_write_back_keeps_the_victim_evictable() {
    let fixture = Fixture::new("stage04-write-fails");
    let disk = fixture.disk();
    for index in 0..4 {
        let page_id = disk.allocate().unwrap();
        let mut bytes = [0u8; PAGE_SIZE];
        bytes[0] = index as u8;
        disk.write_page(page_id, &bytes).unwrap();
    }
    let source = FailingSource::wrap(disk);
    let pool = BufferPool::new(source.clone(), 1).unwrap();

    {
        let guard = pool.fetch(PageId(0)).unwrap();
        guard.data_mut()[0] = 0x99;
    }

    source.fail_writes.set(true);
    assert!(matches!(pool.fetch(PageId(1)), Err(Error::Io(_))));
    assert_eq!(source.writes.get(), 0, "the write-back failed");

    // The victim is still resident and still in the replacer's books.
    let resident = pool.fetch(PageId(0)).unwrap();
    assert_eq!(resident.data()[0], 0x99);
    drop(resident);

    source.fail_writes.set(false);
    let next = pool.fetch(PageId(1)).unwrap();
    assert_eq!(
        next.data()[0],
        1,
        "the retry evicts page 0 instead of Error::Full"
    );
    assert_eq!(source.writes.get(), 1);
    drop(next);
    assert_eq!(source.disk.read_page(PageId(0)).unwrap()[0], 0x99);
}

/// A page source whose writes can be made to fail on demand.
struct FailingSource {
    disk: Rc<DiskManager>,
    fail_writes: Cell<bool>,
    writes: Cell<u64>,
}

impl FailingSource {
    fn wrap(disk: Rc<DiskManager>) -> Rc<Self> {
        Rc::new(FailingSource {
            disk,
            fail_writes: Cell::new(false),
            writes: Cell::new(0),
        })
    }
}

impl PageSource for FailingSource {
    fn read_page(&self, page_id: PageId) -> Result<[u8; PAGE_SIZE]> {
        self.disk.read_page(page_id)
    }

    fn write_page(&self, page_id: PageId, data: &[u8; PAGE_SIZE]) -> Result<()> {
        if self.fail_writes.get() {
            return Err(Error::Io(std::io::Error::other("injected write failure")));
        }
        self.writes.set(self.writes.get() + 1);
        self.disk.write_page(page_id, data)
    }

    fn allocate(&self) -> Result<PageId> {
        self.disk.allocate()
    }

    fn page_count(&self) -> Result<u32> {
        self.disk.page_count()
    }
}

#[test]
fn a_failed_new_page_does_not_allocate_a_page() {
    let fixture = Fixture::new("stage04-new-full");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source.clone(), 1).unwrap();

    let held = pool.fetch(PageId(0)).unwrap();
    assert!(matches!(pool.new_page(), Err(Error::Full)));
    assert_eq!(
        source.disk().page_count().unwrap(),
        8,
        "a failed new_page allocation leaves the file unchanged"
    );
    drop(held);

    let fresh = pool.new_page().unwrap();
    assert_eq!(fresh.page_id(), PageId(8));
}

#[test]
fn a_failed_fetch_does_not_count_as_a_miss() {
    let fixture = Fixture::new("stage04-failed-miss");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source, 1).unwrap();

    drop(pool.fetch(PageId(0)).unwrap());
    let hit = pool.fetch(PageId(0)).unwrap();
    let second_hit = pool.fetch(PageId(0)).unwrap();
    assert!((pool.hit_ratio() - 2.0 / 3.0).abs() < 1e-9);

    assert!(matches!(pool.fetch(PageId(1)), Err(Error::Full)));
    assert!(
        (pool.hit_ratio() - 2.0 / 3.0).abs() < 1e-9,
        "a fetch that cannot claim a frame is not a cache miss"
    );
    drop(second_hit);
    drop(hit);
}

#[test]
fn a_pinned_frame_cannot_be_evicted() {
    let fixture = Fixture::new("stage04-pinned");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source, 1).unwrap();

    let held = pool.fetch(PageId(0)).unwrap();
    assert!(matches!(pool.fetch(PageId(1)), Err(Error::Full)));
    drop(held);
    let next = pool.fetch(PageId(1)).unwrap();
    assert_eq!(next.data()[0], 1);
}

#[test]
fn unpin_requires_a_pinned_page() {
    let fixture = Fixture::new("stage04-unpin");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source, 4).unwrap();

    assert!(matches!(pool.unpin(PageId(9), false), Err(Error::NotFound)));
    {
        let _guard = pool.fetch(PageId(0)).unwrap();
    }
    // The guard's drop already released the pin; a second unpin is an error.
    assert!(matches!(
        pool.unpin(PageId(0), false),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn evicting_a_dirty_page_writes_it_back_first() {
    let fixture = Fixture::new("stage04-writeback");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source.clone(), 1).unwrap();

    {
        let guard = pool.fetch(PageId(0)).unwrap();
        guard.data_mut()[0] = 0xab;
    }
    assert_eq!(source.writes(), 0, "unpin does not write");

    let _next = pool.fetch(PageId(1)).unwrap();
    assert_eq!(
        source.writes(),
        1,
        "the dirty page is written back before reuse"
    );
    assert_eq!(source.disk().read_page(PageId(0)).unwrap()[0], 0xab);
}

#[test]
fn a_clean_page_is_evicted_without_a_write() {
    let fixture = Fixture::new("stage04-clean");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source.clone(), 1).unwrap();

    {
        let _guard = pool.fetch(PageId(0)).unwrap();
    }
    let _next = pool.fetch(PageId(1)).unwrap();
    assert_eq!(source.writes(), 0, "a clean victim needs no write-back");
}

#[test]
fn flush_writes_dirty_pages_and_clears_the_bit() {
    let fixture = Fixture::new("stage04-flush");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source.clone(), 4).unwrap();

    {
        let zero = pool.fetch(PageId(0)).unwrap();
        zero.data_mut()[0] = 0xcc;
        let one = pool.fetch(PageId(1)).unwrap();
        one.data_mut()[0] = 0xdd;
    }

    pool.flush(PageId(0)).unwrap();
    assert_eq!(source.writes(), 1);
    pool.flush(PageId(0)).unwrap();
    assert_eq!(source.writes(), 1, "a clean page is not rewritten");
    assert!(matches!(pool.flush(PageId(9)), Err(Error::NotFound)));

    pool.flush_all().unwrap();
    assert_eq!(source.writes(), 2);
    assert_eq!(source.disk().read_page(PageId(1)).unwrap()[0], 0xdd);
}

#[test]
fn new_page_allocates_and_pins_a_fresh_frame() {
    let fixture = Fixture::new("stage04-new");
    let source = seeded_source(&fixture, 2);
    let pool = BufferPool::new(source.clone(), 2).unwrap();

    let guard = pool.new_page().unwrap();
    assert_eq!(guard.page_id(), PageId(2));
    assert_eq!(source.disk().page_count().unwrap(), 3);
    assert_eq!(source.reads(), 0, "a fresh page is not read from disk");
    guard.data_mut()[0] = 0xee;
    assert_eq!(pool.pinned_count(), 1);
    drop(guard);

    let again = pool.fetch(PageId(2)).unwrap();
    assert_eq!(again.data()[0], 0xee);
}

#[test]
fn a_guard_reads_and_writes_the_page_lsn() {
    let fixture = Fixture::new("stage04-lsn");
    let source = seeded_source(&fixture, 8);
    let pool = BufferPool::new(source, 1).unwrap();

    {
        let guard = pool.fetch(PageId(0)).unwrap();
        assert_eq!(guard.lsn(), 0, "stage 2 writes the reserved LSN as 0");
        guard.set_lsn(9);
        assert_eq!(guard.lsn(), 9);
    }
    // The LSN lives in the page header, so it survives eviction and refetch.
    {
        let _evict = pool.fetch(PageId(1)).unwrap();
    }
    let back = pool.fetch(PageId(0)).unwrap();
    assert_eq!(back.lsn(), 9);
}

#[test]
fn the_pool_serves_the_page_source_seam() {
    let fixture = Fixture::new("stage04-source");
    let source = seeded_source(&fixture, 4);
    let pool = BufferPool::new(source, 4).unwrap();

    let mut page = SlottedPage::new();
    page.insert(b"through the pool").unwrap();
    pool.write_page(PageId(0), page.as_bytes()).unwrap();
    let bytes = pool.read_page(PageId(0)).unwrap();
    assert_eq!(
        SlottedPage::from_bytes(bytes)
.get(minidb::SlotId(0))
.unwrap(),
        b"through the pool"
    );

    let allocated = pool.allocate().unwrap();
    assert_eq!(allocated, PageId(4));
    assert_eq!(pool.page_count().unwrap(), 5);
}

#[test]
fn fifo_evicts_the_oldest_evictable_frame() {
    let mut fifo = Fifo::new();
    for frame in 0..3 {
        fifo.record_access(frame);
        fifo.set_evictable(frame, true);
    }
    assert_eq!(fifo.pick_victim(), Some(0));

    // A pinned frame is skipped, not chosen.
    let mut fifo = Fifo::new();
    for frame in 0..3 {
        fifo.record_access(frame);
    }
    fifo.set_evictable(0, true);
    fifo.set_evictable(2, true);
    assert_eq!(fifo.pick_victim(), Some(0));
    assert_eq!(fifo.pick_victim(), Some(2));
    assert_eq!(fifo.pick_victim(), None, "frame 1 is still pinned");

    // Re-access does not move a FIFO frame, and remove forgets it.
    let mut fifo = Fifo::new();
    fifo.record_access(0);
    fifo.record_access(1);
    fifo.record_access(0);
    fifo.set_evictable(0, true);
    fifo.set_evictable(1, true);
    assert_eq!(fifo.pick_victim(), Some(0));
    fifo.remove(1);
    assert_eq!(fifo.pick_victim(), None);
    let _ = Fifo::default();
}
