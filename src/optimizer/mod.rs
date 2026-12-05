//! The optimizer: statistics at stage 12,
//! rewrites and access paths at 13, cost and join order at 14.

// @stage 13
pub mod access;
// @stage 14
pub mod cost;
// @stage 14
pub mod join_order;
// @stage 13
pub mod rewrite;
// @stage 12
pub mod stats;
