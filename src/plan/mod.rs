//! Plans: stage 9's hand-built physical plan
//! and stage 13's logical plan. The same `PhysicalPlan` enum is what the
//! optimizer produces and what the learner's executors already run.

// @stage 13
pub mod logical;
// @stage 09
pub mod physical;
