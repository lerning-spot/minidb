//! Stage 13: logical plans, rewrites and access-path choice.

#![allow(clippy::type_complexity)]

mod common;

use minidb::catalog::{Catalog, TableInfo};
use minidb::exec::expr::Expr;
use minidb::exec::scan::IndexScan;
use minidb::optimizer::access::{choose_access_path, AccessKind, AccessPath};
use minidb::optimizer::rewrite::{prune_columns, pushdown};
use minidb::optimizer::stats::TableStats;
use minidb::plan::logical::{build, LogicalPlan};
use minidb::types::Schema;
use minidb::Result;

fn access_path() -> AccessPath {
    AccessPath {
        kind: AccessKind::SeqScan,
        estimated_pages: 1.0,
    }
}

#[test]
fn stage_13_access_paths_surface_is_pinned() {
    let _: fn(&LogicalPlan, &Catalog) -> Result<Schema> = LogicalPlan::schema;
    let _: fn(&LogicalPlan, &Catalog) -> Result<minidb::PhysicalPlan> = build;
    let _: fn(LogicalPlan) -> LogicalPlan = pushdown;
    let _: fn(LogicalPlan, &[usize]) -> LogicalPlan = prune_columns;
    let _: fn(&TableInfo, &Expr, &TableStats) -> AccessPath = choose_access_path;
    let _: fn(minidb::TableId, &str, Option<Vec<u8>>, Option<Vec<u8>>) -> IndexScan =
        IndexScan::new;

    let _ = access_path();
}

use common::{seeded_table, Fixture};
use minidb::exec::expr::BinaryOp;
use minidb::exec::{ExecCtx, Executor};
use minidb::index::btree::tree::BTree;
use minidb::plan::physical::{JoinKind, PhysicalPlan};
use minidb::types::{Column, DataType, Value};
use minidb::Tuple;

fn access_schema() -> Schema {
    Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("region", DataType::Text, true),
    ])
}

fn access_rows() -> Vec<Tuple> {
    (0..1000)
.map(|id| {
            let region = if id % 10 == 0 { "EU" } else { "US" };
            Tuple::new(vec![Value::Integer(id), Value::Text(region.to_string())])
        })
.collect()
}

fn eq_id(id: i64) -> Expr {
    Expr::Binary {
        left: Box::new(Expr::Column(0)),
        op: BinaryOp::Eq,
        right: Box::new(Expr::Literal(Value::Integer(id))),
    }
}

fn project(table: minidb::TableId, schema: Schema) -> LogicalPlan {
    LogicalPlan::Project {
        input: Box::new(LogicalPlan::Scan { table }),
        exprs: (0..schema.len()).map(Expr::Column).collect(),
        schema,
    }
}

#[test]
fn equality_on_an_indexed_column_beats_a_sequential_scan() {
    let fixture = Fixture::new("stage13-access");
    let table = seeded_table(&fixture, 64, "users", access_schema(), &access_rows());
    let stats = minidb::optimizer::stats::analyze(
        &table.heap,
        &access_schema(),
        &minidb::storage::heap::AccessCtx::new(),
    )
.expect("analyze");
    let mut index = BTree::create(table.pool.clone()).expect("create the index");
    for (id, rid) in (0i64..1000).zip(table.rids.iter().copied()) {
        index.insert(&id.to_be_bytes(), rid).expect("index a row");
    }
    table
.catalog
.borrow_mut()
.create_index(table.table, "users_id", 0, index.root())
.expect("register the index");
    table
.catalog
.borrow_mut()
.set_stats(table.table, stats.clone())
.expect("store stats");

    let info = table.catalog.borrow();
    let info = info.table_by_id(table.table).expect("table metadata");
    let path = choose_access_path(info, &eq_id(500), &stats);
    assert!(matches!(path.kind, AccessKind::IndexScan {.. }));
    assert!(path.estimated_pages < stats.pages as f64);

    // A range that matches almost every row is cheaper as a scan.
    let range = Expr::Binary {
        left: Box::new(Expr::Column(0)),
        op: BinaryOp::Gt,
        right: Box::new(Expr::Literal(Value::Integer(5))),
    };
    let path = choose_access_path(info, &range, &stats);
    assert!(matches!(path.kind, AccessKind::SeqScan));
}

#[test]
fn build_chooses_an_index_scan_and_executes_it() {
    let fixture = Fixture::new("stage13-build");
    let table = seeded_table(&fixture, 64, "users", access_schema(), &access_rows());
    let stats = minidb::optimizer::stats::analyze(
        &table.heap,
        &access_schema(),
        &minidb::storage::heap::AccessCtx::new(),
    )
.expect("analyze");
    let mut index = BTree::create(table.pool.clone()).expect("create the index");
    for (id, rid) in (0i64..1000).zip(table.rids.iter().copied()) {
        index.insert(&id.to_be_bytes(), rid).expect("index a row");
    }
    table
.catalog
.borrow_mut()
.create_index(table.table, "users_id", 0, index.root())
.expect("register the index");
    table
.catalog
.borrow_mut()
.set_stats(table.table, stats)
.expect("store stats");

    let logical = LogicalPlan::Filter {
        input: Box::new(LogicalPlan::Scan { table: table.table }),
        predicate: eq_id(500),
    };
    let physical = build(&logical, &table.catalog.borrow()).expect("build");
    match &physical {
        PhysicalPlan::Filter { input,.. } => {
            assert!(matches!(input.as_ref(), PhysicalPlan::IndexScan {.. }));
        }
        other => panic!("expected a filter over an index scan, got {other:?}"),
    }

    let ctx = ExecCtx::new(table.pool.clone(), table.catalog.clone());
    let mut executor = physical.execute(&ctx).expect("execute the plan");
    executor.open(&ctx).expect("open");
    let mut rows = Vec::new();
    while let Some(row) = executor.next(&ctx).expect("next") {
        rows.push(row);
    }
    executor.close(&ctx).expect("close");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].values[0], Value::Integer(500));
}

#[test]
fn an_index_scan_reads_an_inclusive_range() {
    let fixture = Fixture::new("stage13-range");
    let table = seeded_table(&fixture, 64, "users", access_schema(), &access_rows());
    let mut index = BTree::create(table.pool.clone()).expect("create the index");
    for (id, rid) in (0i64..1000).zip(table.rids.iter().copied()) {
        index.insert(&id.to_be_bytes(), rid).expect("index a row");
    }
    table
.catalog
.borrow_mut()
.create_index(table.table, "users_id", 0, index.root())
.expect("register the index");

    let mut scan = IndexScan::new(
        table.table,
        "users_id",
        Some(100i64.to_be_bytes().to_vec()),
        Some(102i64.to_be_bytes().to_vec()),
    );
    let ctx = ExecCtx::new(table.pool.clone(), table.catalog.clone());
    scan.open(&ctx).expect("open");
    let mut ids = Vec::new();
    while let Some(row) = scan.next(&ctx).expect("next") {
        ids.push(row.values[0].clone());
    }
    scan.close(&ctx).expect("close");
    assert_eq!(
        ids,
        vec![
            Value::Integer(100),
            Value::Integer(101),
            Value::Integer(102)
        ]
    );
}

#[test]
fn pushdown_moves_a_one_side_filter_below_the_join() {
    let left_schema = Schema::new(vec![
        Column::new("a", DataType::Integer, false),
        Column::new("b", DataType::Integer, false),
    ]);
    let plan = LogicalPlan::Filter {
        input: Box::new(LogicalPlan::Join {
            left: Box::new(project(minidb::TableId(0), left_schema.clone())),
            right: Box::new(project(minidb::TableId(1), left_schema)),
            kind: JoinKind::NestedLoop,
            predicate: Expr::Literal(Value::Boolean(true)),
        }),
        predicate: Expr::Binary {
            left: Box::new(Expr::Column(0)),
            op: BinaryOp::Eq,
            right: Box::new(Expr::Literal(Value::Integer(7))),
        },
    };
    match pushdown(plan) {
        LogicalPlan::Join { left,.. } => {
            assert!(matches!(left.as_ref(), LogicalPlan::Filter {.. }));
        }
        other => panic!("the filter did not move below the join: {other:?}"),
    }

    // A right-side predicate is shifted into the right child's column space.
    let plan = LogicalPlan::Filter {
        input: Box::new(LogicalPlan::Join {
            left: Box::new(project(
                minidb::TableId(0),
                Schema::new(vec![
                    Column::new("a", DataType::Integer, false),
                    Column::new("b", DataType::Integer, false),
                ]),
            )),
            right: Box::new(project(
                minidb::TableId(1),
                Schema::new(vec![
                    Column::new("c", DataType::Integer, false),
                    Column::new("d", DataType::Integer, false),
                ]),
            )),
            kind: JoinKind::NestedLoop,
            predicate: Expr::Literal(Value::Boolean(true)),
        }),
        predicate: Expr::Binary {
            left: Box::new(Expr::Column(3)),
            op: BinaryOp::Eq,
            right: Box::new(Expr::Literal(Value::Integer(9))),
        },
    };
    match pushdown(plan) {
        LogicalPlan::Join { right,.. } => match right.as_ref() {
            LogicalPlan::Filter { predicate,.. } => assert_eq!(
                predicate,
                &Expr::Binary {
                    left: Box::new(Expr::Column(1)),
                    op: BinaryOp::Eq,
                    right: Box::new(Expr::Literal(Value::Integer(9))),
                }
            ),
            other => panic!("the filter did not move to the right child: {other:?}"),
        },
        other => panic!("the join disappeared: {other:?}"),
    }
}

#[test]
fn prune_columns_keeps_only_the_requested_projection() {
    let schema = Schema::new(vec![
        Column::new("a", DataType::Integer, false),
        Column::new("b", DataType::Integer, false),
        Column::new("c", DataType::Integer, false),
    ]);
    let plan = project(minidb::TableId(0), schema);
    let pruned = prune_columns(plan, &[1]);
    match pruned {
        LogicalPlan::Project { exprs, schema,.. } => {
            assert_eq!(exprs, vec![Expr::Column(1)]);
            assert_eq!(schema.len(), 1);
            assert_eq!(schema.columns[0].name, "b");
        }
        other => panic!("expected a projection, got {other:?}"),
    }
}

#[test]
fn logical_join_and_aggregate_schemas_are_resolved_through_the_catalog() {
    let fixture = Fixture::new("stage13-schema");
    let table = seeded_table(&fixture, 16, "users", access_schema(), &access_rows());
    let join = LogicalPlan::Join {
        left: Box::new(LogicalPlan::Scan { table: table.table }),
        right: Box::new(LogicalPlan::Scan { table: table.table }),
        kind: JoinKind::NestedLoop,
        predicate: Expr::Literal(Value::Boolean(true)),
    };
    assert_eq!(join.schema(&table.catalog.borrow()).unwrap().len(), 4);

    let aggregate = LogicalPlan::Aggregate {
        input: Box::new(LogicalPlan::Scan { table: table.table }),
        group_by: vec![1],
        aggregates: vec![minidb::exec::aggregate::AggregateExpr {
            func: minidb::exec::aggregate::AggregateFunc::Count,
            column: None,
            alias: "n".to_string(),
        }],
    };
    let schema = aggregate.schema(&table.catalog.borrow()).unwrap();
    assert_eq!(schema.len(), 2);
    assert_eq!(schema.columns[1].name, "n");
    assert_eq!(schema.columns[1].data_type, DataType::Integer);
}

#[test]
fn a_project_scan_still_builds_a_physical_plan() {
    let fixture = Fixture::new("stage13-project");
    let table = seeded_table(&fixture, 16, "users", access_schema(), &access_rows());
    let plan = project(table.table, access_schema());
    let physical = build(&plan, &table.catalog.borrow()).expect("build");
    assert!(matches!(physical, PhysicalPlan::Project {.. }));
}
