//! Stage 10: external sort, hash aggregation, insert and delete.

#![allow(clippy::type_complexity)]

mod common;

use minidb::exec::aggregate::{AggregateExpr, AggregateFunc, HashAggregate};
use minidb::exec::modify::{Delete, Insert};
use minidb::exec::sort::{ExternalSort, SortKey};
use minidb::exec::Executor;
use minidb::TableId;

fn sort_key() -> SortKey {
    SortKey {
        column: 0,
        descending: false,
    }
}

fn aggregate_expr() -> AggregateExpr {
    AggregateExpr {
        func: AggregateFunc::Count,
        column: None,
        alias: String::new(),
    }
}

#[test]
fn stage_10_sort_aggregate_surface_is_pinned() {
    let _: fn(Box<dyn Executor>, Vec<SortKey>, usize) -> ExternalSort = ExternalSort::new;
    let _: fn(&ExternalSort, usize) -> usize = ExternalSort::passes;
    let _: fn(Box<dyn Executor>, Vec<usize>, Vec<AggregateExpr>) -> HashAggregate =
        HashAggregate::new;
    let _: fn(TableId, Box<dyn Executor>) -> Insert = Insert::new;
    let _: fn(&Insert) -> usize = Insert::inserted;
    let _: fn(TableId, Box<dyn Executor>) -> Delete = Delete::new;
    let _: fn(&Delete) -> usize = Delete::deleted;

    let _ = sort_key();
    let _ = aggregate_expr();
}

use common::{seeded_table, Fixture};
use minidb::exec::expr::{BinaryOp, Expr};
use minidb::exec::filter::Filter;
use minidb::exec::scan::SeqScan;
use minidb::exec::ExecCtx;
use minidb::types::{Column, DataType, Schema, Value};
use minidb::Tuple;

fn scores_schema() -> Schema {
    Schema::new(vec![
        Column::new("score", DataType::Integer, false),
        Column::new("label", DataType::Text, true),
    ])
}

fn score_rows() -> Vec<Tuple> {
    [7, 2, 9, 1, 5, 3, 8, 4, 6, 0]
.into_iter()
.map(|score| {
            Tuple::new(vec![
                Value::Integer(score),
                Value::Text(format!("row-{score}")),
            ])
        })
.collect()
}

fn group_schema() -> Schema {
    Schema::new(vec![
        Column::new("dept", DataType::Text, false),
        Column::new("amount", DataType::Integer, false),
    ])
}

fn group_rows() -> Vec<Tuple> {
    vec![
        Tuple::new(vec![Value::Text("A".to_string()), Value::Integer(10)]),
        Tuple::new(vec![Value::Text("B".to_string()), Value::Integer(5)]),
        Tuple::new(vec![Value::Text("A".to_string()), Value::Integer(20)]),
        Tuple::new(vec![Value::Text("B".to_string()), Value::Integer(15)]),
        Tuple::new(vec![Value::Text("A".to_string()), Value::Integer(5)]),
    ]
}

#[test]
fn external_sort_reports_the_passes_the_lesson_states() {
    let fixture = Fixture::new("stage10-passes");
    let seeded = seeded_table(&fixture, 8, "scores", scores_schema(), &score_rows());
    let sort = ExternalSort::new(Box::new(SeqScan::new(seeded.table)), vec![sort_key()], 3);

    // Ten rows with three buffer pages make four runs. Merging two runs at a
    // time needs two merge passes, so the lesson's formula gives 1 + 2 = 3.
    assert_eq!(sort.passes(4), 3);
    // One hundred rows and five pages make twenty runs; four-way merging takes
    // three passes, so 1 + 3 = 4. The fan-in comes from the sort's own B.
    let five_page_sort =
        ExternalSort::new(Box::new(SeqScan::new(seeded.table)), vec![sort_key()], 5);
    assert_eq!(five_page_sort.passes(20), 4);
    assert_eq!(sort.passes(1), 1);
}

#[test]
fn external_sort_orders_more_rows_than_its_buffer_holds() {
    let fixture = Fixture::new("stage10-sort");
    let seeded = seeded_table(&fixture, 8, "scores", scores_schema(), &score_rows());
    let ctx = ExecCtx::new(seeded.pool.clone(), seeded.catalog.clone());
    let mut sort = ExternalSort::new(Box::new(SeqScan::new(seeded.table)), vec![sort_key()], 3);

    sort.open(&ctx).expect("open the sort");
    let mut scores = Vec::new();
    while let Some(tuple) = sort.next(&ctx).expect("pull a sorted tuple") {
        scores.push(tuple.values[0].clone());
    }
    sort.close(&ctx).expect("close the sort");
    assert_eq!(
        scores,
        (0..10).map(Value::Integer).collect::<Vec<_>>(),
        "the merge pass emits every row in ascending order"
    );
}

#[test]
fn hash_aggregation_builds_one_group_per_key_in_one_pass() {
    let fixture = Fixture::new("stage10-aggregate");
    let seeded = seeded_table(&fixture, 8, "sales", group_schema(), &group_rows());
    let ctx = ExecCtx::new(seeded.pool.clone(), seeded.catalog.clone());
    let aggregates = vec![
        AggregateExpr {
            func: AggregateFunc::Count,
            column: None,
            alias: "rows".to_string(),
        },
        AggregateExpr {
            func: AggregateFunc::Sum,
            column: Some(1),
            alias: "total".to_string(),
        },
        AggregateExpr {
            func: AggregateFunc::Min,
            column: Some(1),
            alias: "least".to_string(),
        },
        AggregateExpr {
            func: AggregateFunc::Max,
            column: Some(1),
            alias: "greatest".to_string(),
        },
        AggregateExpr {
            func: AggregateFunc::Avg,
            column: Some(1),
            alias: "mean".to_string(),
        },
    ];
    let mut aggregate =
        HashAggregate::new(Box::new(SeqScan::new(seeded.table)), vec![0], aggregates);

    aggregate.open(&ctx).expect("open the aggregate");
    let mut rows = Vec::new();
    while let Some(tuple) = aggregate.next(&ctx).expect("pull a group") {
        rows.push(tuple);
    }
    aggregate.close(&ctx).expect("close the aggregate");

    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0],
        Tuple::new(vec![
            Value::Text("A".to_string()),
            Value::Integer(3),
            Value::Integer(35),
            Value::Integer(5),
            Value::Integer(20),
            Value::Real(35.0 / 3.0),
        ])
    );
    assert_eq!(
        rows[1],
        Tuple::new(vec![
            Value::Text("B".to_string()),
            Value::Integer(2),
            Value::Integer(20),
            Value::Integer(5),
            Value::Integer(15),
            Value::Real(10.0),
        ])
    );
}

#[test]
fn insert_then_delete_round_trips_through_the_heap() {
    let fixture = Fixture::new("stage10-modify");
    let pool = fixture.pool(16);
    let source_heap = minidb::storage::heap::HeapFile::create(pool.clone()).expect("source heap");
    let target_heap = minidb::storage::heap::HeapFile::create(pool.clone()).expect("target heap");
    let access = minidb::storage::heap::AccessCtx::new();
    for row in score_rows() {
        let bytes = row.encode(&scores_schema()).unwrap();
        source_heap.insert(&access, &bytes).unwrap();
    }
    let catalog = std::rc::Rc::new(std::cell::RefCell::new(minidb::catalog::Catalog::new()));
    let source_table = catalog
.borrow_mut()
.create_table("source", scores_schema(), source_heap.first_page())
.unwrap();
    let target_table = catalog
.borrow_mut()
.create_table("target", scores_schema(), target_heap.first_page())
.unwrap();
    let ctx = ExecCtx::new(pool, catalog);

    let mut insert = Insert::new(target_table, Box::new(SeqScan::new(source_table)));
    insert.open(&ctx).expect("open the insert");
    assert!(insert.next(&ctx).expect("run the insert").is_none());
    assert_eq!(insert.inserted(), 10);
    insert.close(&ctx).expect("close the insert");

    let mut scan = SeqScan::new(target_table);
    scan.open(&ctx).expect("open the target scan");
    let mut copied = 0;
    while scan.next(&ctx).expect("pull the copied row").is_some() {
        copied += 1;
    }
    scan.close(&ctx).expect("close the target scan");
    assert_eq!(copied, 10);

    let predicate = Expr::Binary {
        left: Box::new(Expr::Column(0)),
        op: BinaryOp::Eq,
        right: Box::new(Expr::Literal(Value::Integer(2))),
    };
    let child = Filter::new(Box::new(SeqScan::new(target_table)), predicate);
    let mut delete = Delete::new(target_table, Box::new(child));
    delete.open(&ctx).expect("open the delete");
    assert!(delete.next(&ctx).expect("run the delete").is_none());
    assert_eq!(delete.deleted(), 1);
    delete.close(&ctx).expect("close the delete");

    let mut scan = SeqScan::new(target_table);
    scan.open(&ctx).expect("open the remaining scan");
    let mut remaining = 0;
    while scan.next(&ctx).expect("pull a remaining row").is_some() {
        remaining += 1;
    }
    scan.close(&ctx).expect("close the remaining scan");
    assert_eq!(remaining, 9);
}
