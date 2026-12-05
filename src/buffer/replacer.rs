//! Frame replacement policies.
//!
//! The [`Replacer`] trait is introduced with FIFO, so stage 5 adds LRU and 2Q as
//! implementations plus [`crate::buffer::pool::BufferPool::with_replacer`]; the
//! fetch path is untouched.

use std::collections::{HashSet, VecDeque};

// @stage 04
/// A frame replacement policy.
pub trait Replacer {
    /// Note that a frame was just used.
    fn record_access(&mut self, frame_id: usize);

    /// Choose a frame to evict, or `None` when every frame is pinned.
    fn pick_victim(&mut self) -> Option<usize>;

    /// Forget a frame that no longer exists.
    fn remove(&mut self, frame_id: usize);

    /// Mark a frame evictable or pinned.
    fn set_evictable(&mut self, frame_id: usize, evictable: bool);
}

// @stage 04
/// First in, first out. The default policy at stage 4.
pub struct Fifo {
    queue: VecDeque<usize>,
    evictable: HashSet<usize>,
}

// @stage 04
impl Fifo {
    /// An empty FIFO policy.
    pub fn new() -> Self {
        // @stage 04 solution begin
        Fifo {
            queue: VecDeque::new(),
            evictable: HashSet::new(),
        }
        // @stage 04 solution end
    }
}

// @stage 04
impl Replacer for Fifo {
    fn record_access(&mut self, frame_id: usize) {
        // @stage 04 solution begin
        if !self.queue.contains(&frame_id) {
            self.queue.push_back(frame_id);
        }
        // @stage 04 solution end
    }

    fn pick_victim(&mut self) -> Option<usize> {
        // @stage 04 solution begin
        let index = self
.queue
.iter()
.position(|frame| self.evictable.contains(frame))?;
        let frame_id = self.queue.remove(index)?;
        self.evictable.remove(&frame_id);
        Some(frame_id)
        // @stage 04 solution end
    }

    fn remove(&mut self, frame_id: usize) {
        // @stage 04 solution begin
        self.queue.retain(|frame| *frame != frame_id);
        self.evictable.remove(&frame_id);
        // @stage 04 solution end
    }

    fn set_evictable(&mut self, frame_id: usize, evictable: bool) {
        // @stage 04 solution begin
        if evictable {
            self.evictable.insert(frame_id);
        } else {
            self.evictable.remove(&frame_id);
        }
        // @stage 04 solution end
    }
}

// @stage 04
impl Default for Fifo {
    fn default() -> Self {
        // @stage 04 solution begin
        Fifo::new()
        // @stage 04 solution end
    }
}

// @stage 05
/// Least recently used. The hot page survives a scan.
pub struct Lru {
    order: VecDeque<usize>,
    evictable: HashSet<usize>,
}

// @stage 05
impl Lru {
    /// An empty LRU policy.
    pub fn new() -> Self {
        // @stage 05 solution begin
        Lru {
            order: VecDeque::new(),
            evictable: HashSet::new(),
        }
        // @stage 05 solution end
    }
}

// @stage 05
impl Replacer for Lru {
    fn record_access(&mut self, frame_id: usize) {
        // @stage 05 solution begin
        self.order.retain(|frame| *frame != frame_id);
        self.order.push_back(frame_id);
        // @stage 05 solution end
    }

    fn pick_victim(&mut self) -> Option<usize> {
        // @stage 05 solution begin
        let index = self
.order
.iter()
.position(|frame| self.evictable.contains(frame))?;
        let frame_id = self.order.remove(index)?;
        self.evictable.remove(&frame_id);
        Some(frame_id)
        // @stage 05 solution end
    }

    fn remove(&mut self, frame_id: usize) {
        // @stage 05 solution begin
        self.order.retain(|frame| *frame != frame_id);
        self.evictable.remove(&frame_id);
        // @stage 05 solution end
    }

    fn set_evictable(&mut self, frame_id: usize, evictable: bool) {
        // @stage 05 solution begin
        if evictable {
            self.evictable.insert(frame_id);
        } else {
            self.evictable.remove(&frame_id);
        }
        // @stage 05 solution end
    }
}

// @stage 05
impl Default for Lru {
    fn default() -> Self {
        // @stage 05 solution begin
        Lru::new()
        // @stage 05 solution end
    }
}

/// The pool size `TwoQ::new` assumes: a small pool for tests and lessons.
const TWO_Q_DEFAULT_CAPACITY: usize = 8;

// @stage 05
/// 2Q: a FIFO probation queue (A1) and an LRU protected queue (Am). A scan
/// churns A1 without evicting the hot Am pages.
pub struct TwoQ {
    a1: VecDeque<usize>,
    am: VecDeque<usize>,
    evictable: HashSet<usize>,
}

// @stage 05
impl TwoQ {
    /// An empty 2Q policy at the default capacity.
    pub fn new() -> Self {
        // @stage 05 solution begin
        TwoQ::with_capacity(TWO_Q_DEFAULT_CAPACITY)
        // @stage 05 solution end
    }

    /// An empty 2Q policy sized for `capacity` frames.
    pub fn with_capacity(capacity: usize) -> Self {
        // @stage 05 solution begin
        TwoQ {
            a1: VecDeque::with_capacity(capacity),
            am: VecDeque::with_capacity(capacity),
            evictable: HashSet::with_capacity(capacity),
        }
        // @stage 05 solution end
    }
}

// @stage 05
impl Replacer for TwoQ {
    fn record_access(&mut self, frame_id: usize) {
        // @stage 05 solution begin
        if self.am.contains(&frame_id) {
            self.am.retain(|frame| *frame != frame_id);
            self.am.push_back(frame_id);
        } else if self.a1.contains(&frame_id) {
            self.a1.retain(|frame| *frame != frame_id);
            self.am.push_back(frame_id);
        } else {
            self.a1.push_back(frame_id);
        }
        // @stage 05 solution end
    }

    fn pick_victim(&mut self) -> Option<usize> {
        // @stage 05 solution begin
        let frame_id = self
.a1
.iter()
.position(|frame| self.evictable.contains(frame))
.and_then(|index| self.a1.remove(index))
.or_else(|| {
                self.am
.iter()
.position(|frame| self.evictable.contains(frame))
.and_then(|index| self.am.remove(index))
            })?;
        self.evictable.remove(&frame_id);
        Some(frame_id)
        // @stage 05 solution end
    }

    fn remove(&mut self, frame_id: usize) {
        // @stage 05 solution begin
        self.a1.retain(|frame| *frame != frame_id);
        self.am.retain(|frame| *frame != frame_id);
        self.evictable.remove(&frame_id);
        // @stage 05 solution end
    }

    fn set_evictable(&mut self, frame_id: usize, evictable: bool) {
        // @stage 05 solution begin
        if evictable {
            self.evictable.insert(frame_id);
        } else {
            self.evictable.remove(&frame_id);
        }
        // @stage 05 solution end
    }
}

// @stage 05
impl Default for TwoQ {
    fn default() -> Self {
        // @stage 05 solution begin
        TwoQ::new()
        // @stage 05 solution end
    }
}
