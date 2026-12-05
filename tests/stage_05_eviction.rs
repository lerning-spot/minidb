//! Stage 5: LRU and 2Q eviction. The surface is pinned, then each policy is
//! exercised on its own and on one shared sequential-flooding trace — the same
//! trace the `dbms-eviction` lesson animates, with the same hit ratios.

#![allow(clippy::type_complexity)]

mod common;

use std::rc::Rc;

use common::{seeded_source, CountingSource, Fixture};
use minidb::buffer::pool::BufferPool;
use minidb::buffer::replacer::{Fifo, Lru, Replacer, TwoQ};
use minidb::storage::disk::PageSource;
use minidb::storage::page::PageId;
use minidb::Result;

#[test]
fn stage_05_eviction_surface_is_pinned() {
    let _: fn(Rc<dyn PageSource>, usize, Box<dyn Replacer>) -> Result<BufferPool> =
        BufferPool::with_replacer;

    let _: fn() -> Lru = Lru::new;
    let _: fn(&mut Lru, usize) = <Lru as Replacer>::record_access;
    let _: fn(&mut Lru) -> Option<usize> = <Lru as Replacer>::pick_victim;
    let _: fn(&mut Lru, usize) = <Lru as Replacer>::remove;
    let _: fn(&mut Lru, usize, bool) = <Lru as Replacer>::set_evictable;

    let _: fn() -> TwoQ = TwoQ::new;
    let _: fn(usize) -> TwoQ = TwoQ::with_capacity;
    let _: fn(&mut TwoQ, usize) = <TwoQ as Replacer>::record_access;
    let _: fn(&mut TwoQ) -> Option<usize> = <TwoQ as Replacer>::pick_victim;
    let _: fn(&mut TwoQ, usize) = <TwoQ as Replacer>::remove;
    let _: fn(&mut TwoQ, usize, bool) = <TwoQ as Replacer>::set_evictable;
}

#[test]
fn lru_moves_an_accessed_frame_to_the_tail() {
    let mut lru = Lru::new();
    for frame in 0..3 {
        lru.record_access(frame);
        lru.set_evictable(frame, true);
    }
    lru.record_access(0);
    lru.set_evictable(0, true);
    assert_eq!(
        lru.pick_victim(),
        Some(1),
        "0 was just used, so 1 is oldest"
    );
    assert_eq!(lru.pick_victim(), Some(2));
    assert_eq!(lru.pick_victim(), Some(0));

    // A pinned frame keeps its order but cannot be picked.
    let mut lru = Lru::new();
    lru.record_access(0);
    lru.record_access(1);
    lru.set_evictable(1, true);
    assert_eq!(lru.pick_victim(), Some(1));
    assert_eq!(lru.pick_victim(), None, "frame 0 is pinned");
    let _ = Lru::default();
}

#[test]
fn two_q_promotes_a_second_touch_to_the_protected_queue() {
    let mut two_q = TwoQ::with_capacity(4);
    // Frames 0 and 1 are touched twice; 2 is a single-touch scan page.
    for frame in 0..3 {
        two_q.record_access(frame);
        two_q.set_evictable(frame, true);
    }
    two_q.record_access(0);
    two_q.record_access(1);
    two_q.set_evictable(0, true);
    two_q.set_evictable(1, true);

    // The A1 frame 2 is the preferred victim, so the single-touch page loses
    // its frame while Am's promoted pages stay.
    assert_eq!(two_q.pick_victim(), Some(2));
    // With A1 empty, the LRU end of Am is next.
    assert_eq!(two_q.pick_victim(), Some(0));
    assert_eq!(two_q.pick_victim(), Some(1));
    assert_eq!(two_q.pick_victim(), None);

    let _ = TwoQ::default();
}

/// The sequential-flooding trace `dbms-eviction` animates: a warm working set
/// (pages 0–2), a second touch of two hot pages (0, 1), a four-page scan
/// (3–6), then the working set again. Twelve fetches in all.
const FLOOD_TRACE: [u32; 12] = [0, 1, 2, 0, 1, 3, 4, 5, 6, 0, 1, 2];

/// Run `FLOOD_TRACE` against a four-frame pool with the given policy; return
/// the counting source (misses = reads) and the pool's final hit ratio.
fn run_flood(replacer: Box<dyn Replacer>) -> (Rc<CountingSource>, f64) {
    let fixture = Fixture::new("stage05-flood");
    let source = seeded_source(&fixture, 7);
    let pool = BufferPool::with_replacer(source.clone(), 4, replacer).unwrap();
    for page in FLOOD_TRACE {
        let _guard = pool.fetch(PageId(page)).unwrap();
    }
    (source, pool.hit_ratio())
}

#[test]
fn sequential_flooding_hits_the_same_trace_under_every_policy() {
    let (fifo_source, fifo_ratio) = run_flood(Box::new(Fifo::new()));
    assert_eq!(fifo_source.reads(), 10, "FIFO misses 10 of 12 fetches");
    assert!((fifo_ratio - 2.0 / 12.0).abs() < 1e-9);

    let (lru_source, lru_ratio) = run_flood(Box::new(Lru::new()));
    assert_eq!(lru_source.reads(), 10, "LRU is flooded the same way");
    assert!((lru_ratio - 2.0 / 12.0).abs() < 1e-9);

    let (two_q_source, two_q_ratio) = run_flood(Box::new(TwoQ::with_capacity(4)));
    assert_eq!(
        two_q_source.reads(),
        8,
        "2Q protects the twice-touched pages 0 and 1"
    );
    assert!((two_q_ratio - 4.0 / 12.0).abs() < 1e-9);
}

#[test]
fn fifo_evicts_the_hot_page_that_lru_keeps() {
    // Three frames, the working set 0–2 touched twice, then page 3 forces one
    // eviction. FIFO's queue is [0, 1, 2]: it evicts hot page 0. LRU's order
    // is [2, 0, 1]: the second touch protected 0 and 1, so cold page 2 goes.
    let fixture = Fixture::new("stage05-fifo-order");
    let source = seeded_source(&fixture, 7);
    let pool = BufferPool::with_replacer(source.clone(), 3, Box::new(Fifo::new())).unwrap();
    for page in [0, 1, 2, 0, 1, 3] {
        let _guard = pool.fetch(PageId(page)).unwrap();
    }
    assert_eq!(source.reads(), 4);
    let _guard = pool.fetch(PageId(0)).unwrap();
    assert_eq!(source.reads(), 5, "FIFO evicted hot page 0 first");

    let fixture = Fixture::new("stage05-lru-order");
    let source = seeded_source(&fixture, 7);
    let pool = BufferPool::with_replacer(source.clone(), 3, Box::new(Lru::new())).unwrap();
    for page in [0, 1, 2, 0, 1, 3] {
        let _guard = pool.fetch(PageId(page)).unwrap();
    }
    assert_eq!(source.reads(), 4);
    let _guard = pool.fetch(PageId(0)).unwrap();
    assert_eq!(source.reads(), 4, "LRU kept the twice-touched page 0");
    let _guard = pool.fetch(PageId(2)).unwrap();
    assert_eq!(source.reads(), 5, "cold page 2 was the LRU victim");
}

#[test]
fn a_pinned_page_survives_under_every_policy() {
    for replacer in [
        Box::new(Fifo::new()) as Box<dyn Replacer>,
        Box::new(Lru::new()),
        Box::new(TwoQ::with_capacity(4)),
    ] {
        let fixture = Fixture::new("stage05-pinned");
        let source = seeded_source(&fixture, 8);
        let pool = BufferPool::with_replacer(source.clone(), 3, replacer).unwrap();
        let held = pool.fetch(PageId(0)).unwrap();
        for page in [1, 2, 3, 4] {
            let _guard = pool.fetch(PageId(page)).unwrap();
        }
        let reads = source.reads();
        let _guard = pool.fetch(PageId(0)).unwrap();
        assert_eq!(source.reads(), reads, "a pinned page is never evicted");
        drop(held);
    }
}
