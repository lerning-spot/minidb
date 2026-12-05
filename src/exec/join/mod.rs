//! Join operators. Each one returns
//! the same rows; the lesson compares their page I/O.

// @stage 11
pub mod block_nl;
// @stage 11
pub mod hash;
// @stage 11
pub mod index_nl;
// @stage 11
pub mod nested_loop;
// @stage 11
pub mod sort_merge;
