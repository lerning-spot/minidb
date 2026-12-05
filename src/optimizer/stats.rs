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
        let mut values: Vec<Value> = values
.iter()
.filter(|value| !value.is_null())
.cloned()
.collect();
        if values.is_empty() || bucket_count == 0 {
            return Histogram::default();
        }
        values.sort_by(crate::exec::compare_values);
        // A histogram never has more buckets than values: an empty bucket would
        // have no bounds to hold.
        let buckets = bucket_count.min(values.len());
        let base = values.len() / buckets;
        let extra = values.len() % buckets;
        let mut histogram = Histogram {
            buckets: Vec::with_capacity(buckets),
        };
        let mut start = 0usize;
        for index in 0..buckets {
            let size = base + usize::from(index < extra);
            let end = start + size;
            let slice = &values[start..end];
            histogram.buckets.push(Bucket {
                lower: slice[0].clone(),
                upper: slice[size - 1].clone(),
                count: size,
            });
            start = end;
        }
        histogram
        // @stage 12 solution end
    }

    /// Estimated rows matching `column = value`, as a fraction of the table.
    ///
    /// A numeric bucket divides its share across its integer points. Text and
    /// boolean values have no arithmetic width, so the whole bucket share is
    /// the estimate; `TableStats::estimate_eq` uses NDV instead when it has it.
    pub fn estimate_eq(&self, value: &Value) -> f64 {
        // @stage 12 solution begin
        let total = self.total_count();
        if total == 0 || value.is_null() {
            return 0.0;
        }
        let Some(bucket) = self.buckets.iter().find(|bucket| {
            crate::exec::compare_values(value, &bucket.lower).is_ge()
                && crate::exec::compare_values(value, &bucket.upper).is_le()
        }) else {
            return 0.0;
        };
        // One distinct value in the bucket is exact. A wider bucket is spread
        // over its integer points; text has no width, so its bucket share is
        // the fallback. `TableStats::estimate_eq` uses NDV instead when it has
        // the column count.
        let share = bucket.count as f64 / total as f64;
        let width = numeric_width(&bucket.lower, &bucket.upper).unwrap_or(1.0);
        (share / width).clamp(0.0, 1.0)
        // @stage 12 solution end
    }

    /// Estimated rows matching `low <= column <= high`, as a fraction.
    pub fn estimate_range(&self, low: Option<&Value>, high: Option<&Value>) -> f64 {
        // @stage 12 solution begin
        let total = self.total_count();
        if total == 0 {
            return 0.0;
        }
        let mut matched = 0.0;
        for bucket in &self.buckets {
            if low.is_some_and(|low| crate::exec::compare_values(low, &bucket.upper).is_gt())
                || high.is_some_and(|high| crate::exec::compare_values(high, &bucket.lower).is_lt())
            {
                continue;
            }
            let lower_fraction = match low {
                Some(low) if crate::exec::compare_values(low, &bucket.lower).is_gt() => {
                    position_in_bucket(low, &bucket.lower, &bucket.upper)
                }
                _ => 0.0,
            };
            let upper_fraction = match high {
                Some(high) if crate::exec::compare_values(high, &bucket.upper).is_lt() => {
                    position_in_bucket(high, &bucket.lower, &bucket.upper)
                }
                _ => 1.0,
            };
            let fraction = (upper_fraction - lower_fraction).clamp(0.0, 1.0);
            matched += bucket.count as f64 * fraction;
        }
        (matched / total as f64).clamp(0.0, 1.0)
        // @stage 12 solution end
    }

    fn total_count(&self) -> usize {
        // @stage 12 solution begin
        self.buckets.iter().map(|bucket| bucket.count).sum()
        // @stage 12 solution end
    }
}

/// The number of integer points a numeric bucket spans; `None` for text and
/// booleans, which have no arithmetic distance.
fn numeric_width(lower: &Value, upper: &Value) -> Option<f64> {
    // @stage 12 solution begin
    let lower = numeric(lower)?;
    let upper = numeric(upper)?;
    Some((upper - lower + 1.0).max(1.0))
    // @stage 12 solution end
}

/// Where `value` sits between two numeric bounds, as a fraction in `0..=1`.
/// Non-numeric bounds fall back to the bucket midpoint.
fn position_in_bucket(value: &Value, lower: &Value, upper: &Value) -> f64 {
    // @stage 12 solution begin
    let (Some(value), Some(lower), Some(upper)) = (numeric(value), numeric(lower), numeric(upper))
    else {
        return 0.5;
    };
    if upper <= lower {
        return if value < lower { 0.0 } else { 1.0 };
    }
    ((value - lower) / (upper - lower)).clamp(0.0, 1.0)
    // @stage 12 solution end
}

fn numeric(value: &Value) -> Option<f64> {
    // @stage 12 solution begin
    match value {
        Value::Integer(value) => Some(*value as f64),
        Value::Real(value) => Some(*value),
        _ => None,
    }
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
        let Some(stats) = self.columns.get(column) else {
            return 0.0;
        };
        if value.is_null() || self.rows == 0 || stats.distinct == 0 {
            return 0.0;
        }
        if stats
.min
.as_ref()
.is_some_and(|min| crate::exec::compare_values(value, min).is_lt())
            || stats
.max
.as_ref()
.is_some_and(|max| crate::exec::compare_values(value, max).is_gt())
        {
            return 0.0;
        }
        // The textbook equality selectivity: one of the distinct values.
        self.rows as f64 / stats.distinct as f64
        // @stage 12 solution end
    }
}

// @stage 12
/// Scan a heap and build its statistics (`ANALYZE`).
pub fn analyze(heap: &HeapFile, schema: &Schema, ctx: &AccessCtx) -> Result<TableStats> {
    // @stage 12 solution begin
    use crate::error::Error;

    let mut all: Vec<Vec<Value>> = vec![Vec::new(); schema.len()];
    let mut rows = 0usize;
    for item in heap.scan(ctx)? {
        let (_, bytes) = item?;
        let tuple = crate::tuple::Tuple::decode(schema, &bytes)?;
        if tuple.values.len() != schema.len() {
            return Err(Error::Corrupt(
                "a heap tuple does not match the table schema".to_string(),
            ));
        }
        rows += 1;
        for (column, value) in tuple.values.into_iter().enumerate() {
            all[column].push(value);
        }
    }

    let mut columns = Vec::with_capacity(schema.len());
    for values in all {
        let nulls = values.iter().filter(|value| value.is_null()).count();
        let mut non_null: Vec<Value> = values
.into_iter()
.filter(|value| !value.is_null())
.collect();
        non_null.sort_by(crate::exec::compare_values);
        let distinct = non_null
.windows(2)
.filter(|pair| crate::exec::compare_values(&pair[0], &pair[1]).is_ne())
.count()
            + usize::from(!non_null.is_empty());
        let min = non_null.first().cloned();
        let max = non_null.last().cloned();
        columns.push(ColumnStats {
            distinct,
            nulls,
            min,
            max,
            histogram: Histogram::equi_depth(&non_null, 4),
        });
    }

    Ok(TableStats {
        rows,
        pages: heap.page_count(),
        columns,
    })
    // @stage 12 solution end
}
