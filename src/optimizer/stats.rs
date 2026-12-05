//! Table and column statistics, equi-depth histograms and `ANALYZE`
//!. The optimizer's estimates come
//! from these numbers, not from guesses.

use crate::error::Result;
use crate::storage::heap::{AccessCtx, HeapFile};
use crate::types::{Schema, Value};

// @stage 12
/// One equi-depth histogram bucket.
#[derive(Clone, Debug, PartialEq)]
pub struct Bucket {
    /// Inclusive lower bound.
    pub lower: Value,
    /// Inclusive upper bound.
    pub upper: Value,
    /// Rows estimated to fall in the bucket.
    pub count: usize,
}

// @stage 12
/// An equi-depth histogram for one column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Histogram {
    /// The buckets, in key order.
    pub buckets: Vec<Bucket>,
}

// @stage 12
impl Histogram {
    /// Build an equi-depth histogram from the column's values.
    pub fn equi_depth(values: &[Value], bucket_count: usize) -> Histogram {
        // @stage 12 solution begin
            todo!("stage 12: build table statistics and equi-depth histograms")
        // @stage 12 solution end
    }

    /// Estimated rows matching `column = value`, as a fraction of the table.
    ///
    /// A numeric bucket divides its share across its integer points. Text and
    /// boolean values have no arithmetic width, so the whole bucket share is
    /// the estimate; `TableStats::estimate_eq` uses NDV instead when it has it.
    pub fn estimate_eq(&self, value: &Value) -> f64 {
        // @stage 12 solution begin
            todo!("stage 12: build table statistics and equi-depth histograms")
        // @stage 12 solution end
    }

    /// Estimated rows matching `low <= column <= high`, as a fraction.
    pub fn estimate_range(&self, low: Option<&Value>, high: Option<&Value>) -> f64 {
        // @stage 12 solution begin
            todo!("stage 12: build table statistics and equi-depth histograms")
        // @stage 12 solution end
    }

    fn total_count(&self) -> usize {
        // @stage 12 solution begin
            todo!("stage 12: build table statistics and equi-depth histograms")
        // @stage 12 solution end
    }
}

/// The number of integer points a numeric bucket spans; `None` for text and
/// booleans, which have no arithmetic distance.
fn numeric_width(lower: &Value, upper: &Value) -> Option<f64> {
    // @stage 12 solution begin
        todo!("stage 12: build table statistics and equi-depth histograms")
    // @stage 12 solution end
}

/// Where `value` sits between two numeric bounds, as a fraction in `0..=1`.
/// Non-numeric bounds fall back to the bucket midpoint.
fn position_in_bucket(value: &Value, lower: &Value, upper: &Value) -> f64 {
    // @stage 12 solution begin
        todo!("stage 12: build table statistics and equi-depth histograms")
    // @stage 12 solution end
}

fn numeric(value: &Value) -> Option<f64> {
    // @stage 12 solution begin
        todo!("stage 12: build table statistics and equi-depth histograms")
    // @stage 12 solution end
}

// @stage 12
/// Statistics for one column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnStats {
    /// The number of distinct values (`NDV`).
    pub distinct: usize,
    /// The number of nulls.
    pub nulls: usize,
    /// The smallest non-null value.
    pub min: Option<Value>,
    /// The largest non-null value.
    pub max: Option<Value>,
    /// The column's histogram.
    pub histogram: Histogram,
}

// @stage 12
/// Statistics for one table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableStats {
    /// The number of rows.
    pub rows: usize,
    /// The number of heap pages.
    pub pages: usize,
    /// One entry per schema column.
    pub columns: Vec<ColumnStats>,
}

// @stage 12
impl TableStats {
    /// Estimated matching rows for `column = value`.
    pub fn estimate_eq(&self, column: usize, value: &Value) -> f64 {
        // @stage 12 solution begin
            todo!("stage 12: build table statistics and equi-depth histograms")
        // @stage 12 solution end
    }
}

// @stage 12
/// Scan a heap and build its statistics (`ANALYZE`).
pub fn analyze(heap: &HeapFile, schema: &Schema, ctx: &AccessCtx) -> Result<TableStats> {
    // @stage 12 solution begin
        todo!("stage 12: build table statistics and equi-depth histograms")
    // @stage 12 solution end
}
