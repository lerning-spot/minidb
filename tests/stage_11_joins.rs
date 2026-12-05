//! Stage 11: five join algorithms.

#![allow(clippy::type_complexity)]

mod common;

use minidb::exec::expr::Expr;
use minidb::exec::join::block_nl::BlockNestedLoopJoin;
use minidb::exec::join::hash::HashJoin;
use minidb::exec::join::index_nl::IndexNestedLoopJoin;
use minidb::exec::join::nested_loop::NestedLoopJoin;
use minidb::exec::join::sort_merge::SortMergeJoin;
use minidb::exec::Executor;
use minidb::index::Index;
use minidb::TableId;

fn predicate() -> Expr {
    Expr::Literal(minidb::Value::Boolean(true))
}

#[test]
fn stage_11_joins_surface_is_pinned() {
    let _: fn(Box<dyn Executor>, Box<dyn Executor>, Expr) -> NestedLoopJoin = NestedLoopJoin::new;
    let _: fn(Box<dyn Executor>, Box<dyn Executor>, Expr, usize) -> BlockNestedLoopJoin =
        BlockNestedLoopJoin::new;
    let _: fn(Box<dyn Executor>, Box<dyn Index>, TableId, usize, Expr) -> IndexNestedLoopJoin =
        IndexNestedLoopJoin::new;
    let _: fn(Box<dyn Executor>, Box<dyn Executor>, usize, usize, Expr) -> HashJoin = HashJoin::new;
    let _: fn(Box<dyn Executor>, Box<dyn Executor>, usize, usize) -> SortMergeJoin =
        SortMergeJoin::new;

    let _ = predicate();
}

use std::cell::RefCell;
use std::rc::Rc;

use common::Fixture;
use minidb::catalog::Catalog;
use minidb::exec::expr::BinaryOp;
use minidb::exec::scan::SeqScan;
use minidb::exec::ExecCtx;
use minidb::index::hash::HashIndex;
use minidb::storage::heap::{AccessCtx, HeapFile};
use minidb::types::{Column, DataType, Schema, Value};
use minidb::Tuple;

fn left_schema() -> Schema {
    Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("r", DataType::Text, true),
    ])
}

fn right_schema() -> Schema {
    Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("s", DataType::Text, true),
    ])
}

fn left_rows() -> Vec<Tuple> {
    [1, 2, 3, 4]
.into_iter()
.map(|id| Tuple::new(vec![Value::Integer(id), Value::Text(format!("r{id}"))]))
.collect()
}

fn right_rows() -> Vec<Tuple> {
    [2, 3, 3, 5]
.into_iter()
.map(|id| Tuple::new(vec![Value::Integer(id), Value::Text(format!("s{id}"))]))
.collect()
}

struct Tables {
    pool: Rc<minidb::BufferPool>,
    catalog: Rc<RefCell<Catalog>>,
    left: minidb::TableId,
    right: minidb::TableId,
    right_rids: Vec<minidb::RecordId>,
}

fn tables(fixture: &Fixture) -> Tables {
    let pool = fixture.pool(16);
    let access = AccessCtx::new();
    let left_heap = HeapFile::create(pool.clone()).expect("left heap");
    let right_heap = HeapFile::create(pool.clone()).expect("right heap");
    for row in left_rows() {
        left_heap
.insert(&access, &row.encode(&left_schema()).unwrap())
.unwrap();
    }
    let mut right_rids = Vec::new();
    for row in right_rows() {
        right_rids.push(
            right_heap
.insert(&access, &row.encode(&right_schema()).unwrap())
.unwrap(),
        );
    }
    let catalog = Rc::new(RefCell::new(Catalog::new()));
    let left = catalog
.borrow_mut()
.create_table("r", left_schema(), left_heap.first_page())
.unwrap();
    let right = catalog
.borrow_mut()
.create_table("s", right_schema(), right_heap.first_page())
.unwrap();
    Tables {
        pool,
        catalog,
        left,
        right,
        right_rids,
    }
}

fn key_predicate() -> Expr {
    Expr::Binary {
        left: Box::new(Expr::Column(0)),
        op: BinaryOp::Eq,
        right: Box::new(Expr::Column(2)),
    }
}

fn drain(executor: &mut dyn Executor, ctx: &ExecCtx) -> Vec<Tuple> {
    executor.open(ctx).expect("open a join");
    let mut rows = Vec::new();
    while let Some(tuple) = executor.next(ctx).expect("pull a joined tuple") {
        rows.push(tuple);
    }
    executor.close(ctx).expect("close a join");
    rows
}

fn key_of(tuple: &Tuple, column: usize) -> i64 {
    match tuple.values[column] {
        Value::Integer(value) => value,
        _ => panic!("the join key is not an integer"),
    }
}

#[test]
fn all_five_join_algorithms_return_the_same_pairs() {
    let fixture = Fixture::new("stage11-five-joins");
    let tables = tables(&fixture);
    let ctx = ExecCtx::new(tables.pool.clone(), tables.catalog.clone());

    let mut nested = NestedLoopJoin::new(
        Box::new(SeqScan::new(tables.left)),
        Box::new(SeqScan::new(tables.right)),
        key_predicate(),
    );
    let mut block = BlockNestedLoopJoin::new(
        Box::new(SeqScan::new(tables.left)),
        Box::new(SeqScan::new(tables.right)),
        key_predicate(),
        2,
    );
    let mut hash = HashJoin::new(
        Box::new(SeqScan::new(tables.left)),
        Box::new(SeqScan::new(tables.right)),
        0,
        0,
        key_predicate(),
    );
    let mut merge = SortMergeJoin::new(
        Box::new(SeqScan::new(tables.left)),
        Box::new(SeqScan::new(tables.right)),
        0,
        0,
    );

    let mut index = HashIndex::new(tables.pool.clone(), 8).expect("build the right index");
    for (rid, row) in tables.right_rids.iter().zip(right_rows()) {
        let key = key_of(&row, 0).to_be_bytes();
        index.insert(&key, *rid).expect("index a right row");
    }
    let mut index_join = IndexNestedLoopJoin::new(
        Box::new(SeqScan::new(tables.left)),
        Box::new(index),
        tables.right,
        0,
        key_predicate(),
    );

    let expected = vec![(2, 2), (3, 3), (3, 3)];
    let mut results = Vec::new();
    for (name, rows) in [
        ("nested", drain(&mut nested, &ctx)),
        ("block", drain(&mut block, &ctx)),
        ("hash", drain(&mut hash, &ctx)),
        ("merge", drain(&mut merge, &ctx)),
        ("index", drain(&mut index_join, &ctx)),
    ] {
        assert_eq!(rows.len(), expected.len(), "{name} produced {rows:?}");
        assert_eq!(
            rows.iter()
.map(|row| (key_of(row, 0), key_of(row, 2)))
.collect::<Vec<_>>(),
            expected
        );
        assert!(rows.iter().all(|row| row.values.len() == 4));
        results.push(rows);
    }
    assert_eq!(results[0], results[1]);
    assert_eq!(results[0], results[2]);
    assert_eq!(results[0], results[3]);
    assert_eq!(results[0], results[4]);
}

#[test]
fn a_predicate_can_filter_the_matched_pairs() {
    let fixture = Fixture::new("stage11-predicate");
    let tables = tables(&fixture);
    let ctx = ExecCtx::new(tables.pool.clone(), tables.catalog.clone());
    let predicate = Expr::Binary {
        left: Box::new(key_predicate()),
        op: BinaryOp::And,
        right: Box::new(Expr::Binary {
            left: Box::new(Expr::Column(1)),
            op: BinaryOp::Eq,
            right: Box::new(Expr::Literal(Value::Text("r3".to_string()))),
        }),
    };
    let mut join = HashJoin::new(
        Box::new(SeqScan::new(tables.left)),
        Box::new(SeqScan::new(tables.right)),
        0,
        0,
        predicate,
    );
    let rows = drain(&mut join, &ctx);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| key_of(row, 0) == 3));
}

#[test]
fn nested_loop_rescans_the_inner_input_for_each_outer_tuple() {
    let fixture = Fixture::new("stage11-rescan");
    let tables = tables(&fixture);
    let ctx = ExecCtx::new(tables.pool.clone(), tables.catalog.clone());
    let mut join = NestedLoopJoin::new(
        Box::new(SeqScan::new(tables.left)),
        Box::new(SeqScan::new(tables.right)),
        predicate(),
    );
    assert_eq!(drain(&mut join, &ctx).len(), 16);
}
