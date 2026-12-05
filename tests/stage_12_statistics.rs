//! Stage 12: statistics and equi-depth histograms.

#![allow(clippy::type_complexity)]

mod common;

use minidb::optimizer::stats::{analyze, Bucket, ColumnStats, Histogram, TableStats};
use minidb::storage::heap::{AccessCtx, HeapFile};
use minidb::types::{Column, DataType, Schema, Value};

fn bucket() -> Bucket {
    Bucket {
        lower: Value::Integer(0),
        upper: Value::Integer(1),
        count: 1,
    }
}

fn column_stats() -> ColumnStats {
    ColumnStats {
        distinct: 1,
        nulls: 0,
        min: None,
        max: None,
        histogram: Histogram::default(),
    }
}

#[test]
fn stage_12_statistics_surface_is_pinned() {
    let _: fn(&[Value], usize) -> Histogram = Histogram::equi_depth;
    let _: fn(&Histogram, &Value) -> f64 = Histogram::estimate_eq;
    let _: fn(&TableStats, usize, &Value) -> f64 = TableStats::estimate_eq;
    let _: fn(&HeapFile, &Schema, &AccessCtx) -> minidb::Result<TableStats> = analyze;
    let _ = Histogram::estimate_range;
    let _ = Histogram::default;
    let _ = TableStats::default;

    let _ = bucket();
    let _ = column_stats();
}

use common::{seeded_table, Fixture};
use minidb::Tuple;

fn stats_schema() -> Schema {
    Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("category", DataType::Text, true),
        Column::new("score", DataType::Integer, true),
    ])
}

fn stats_rows() -> Vec<Tuple> {
    (1..=12)
.map(|id| {
            let category = if id <= 6 {
                "A"
            } else if id <= 9 {
                "B"
            } else {
                "C"
            };
            let score = if id == 12 {
                Value::Null
            } else {
                Value::Integer(id)
            };
            Tuple::new(vec![
                Value::Integer(id),
                Value::Text(category.to_string()),
                score,
            ])
        })
.collect()
}

#[test]
fn analyze_reports_rows_pages_ndv_nulls_and_bounds() {
    let fixture = Fixture::new("stage12-analyze");
    let table = seeded_table(&fixture, 16, "measurements", stats_schema(), &stats_rows());
    let stats = analyze(&table.heap, &stats_schema(), &AccessCtx::new()).expect("analyze");

    assert_eq!(stats.rows, 12);
    assert!(stats.pages >= 1);
    assert_eq!(stats.columns.len(), 3);
    assert_eq!(stats.columns[0].distinct, 12);
    assert_eq!(stats.columns[0].nulls, 0);
    assert_eq!(stats.columns[0].min, Some(Value::Integer(1)));
    assert_eq!(stats.columns[0].max, Some(Value::Integer(12)));
    assert_eq!(stats.columns[1].distinct, 3);
    assert_eq!(stats.columns[1].nulls, 0);
    assert_eq!(stats.columns[2].nulls, 1);
    assert_eq!(stats.columns[2].min, Some(Value::Integer(1)));
    assert_eq!(stats.columns[2].max, Some(Value::Integer(11)));
}

#[test]
fn equi_depth_buckets_hold_every_row_once() {
    let values: Vec<Value> = (1..=12).map(Value::Integer).collect();
    let histogram = Histogram::equi_depth(&values, 4);
    assert_eq!(histogram.buckets.len(), 4);
    assert_eq!(
        histogram
.buckets
.iter()
.map(|bucket| bucket.count)
.sum::<usize>(),
        12
    );
    assert_eq!(histogram.buckets[0].lower, Value::Integer(1));
    assert_eq!(histogram.buckets[3].upper, Value::Integer(12));
    // 4..=6 lies wholly inside the second bucket and half of the third.
    let fraction = histogram.estimate_range(Some(&Value::Integer(4)), Some(&Value::Integer(6)));
    assert!((fraction - 0.25).abs() < 1e-9, "fraction was {fraction}");
}

#[test]
fn table_estimates_use_ndv_for_equality_and_buckets_for_ranges() {
    let fixture = Fixture::new("stage12-estimates");
    let table = seeded_table(&fixture, 16, "measurements", stats_schema(), &stats_rows());
    let stats = analyze(&table.heap, &stats_schema(), &AccessCtx::new()).expect("analyze");

    // 12 rows over 12 distinct ids: one row per id.
    assert!((stats.estimate_eq(0, &Value::Integer(5)) - 1.0).abs() < 1e-9);
    // 12 rows over 3 categories: the textbook 1/NDV estimate is four rows,
    // even though category A is skew.
    assert!((stats.estimate_eq(1, &Value::Text("A".to_string())) - 4.0).abs() < 1e-9);
    assert_eq!(stats.estimate_eq(0, &Value::Integer(99)), 0.0);
    assert_eq!(stats.estimate_eq(1, &Value::Null), 0.0);

    let column = &stats.columns[1];
    let all = column.histogram.estimate_range(None, None);
    assert!((all - 1.0).abs() < 1e-9);
}

#[test]
fn catalog_stores_the_last_analyze_result() {
    let fixture = Fixture::new("stage12-catalog");
    let table = seeded_table(&fixture, 16, "measurements", stats_schema(), &stats_rows());
    let stats = analyze(&table.heap, &stats_schema(), &AccessCtx::new()).expect("analyze");
    assert!(table
.catalog
.borrow()
.table_by_id(table.table)
.unwrap()
.stats()
.is_none());
    table
.catalog
.borrow_mut()
.set_stats(table.table, stats.clone())
.expect("store stats");
    assert_eq!(
        table
.catalog
.borrow()
.table_by_id(table.table)
.unwrap()
.stats(),
        Some(&stats)
    );
}
