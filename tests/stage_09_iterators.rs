//! Stage 9: operators as iterators.

#![allow(clippy::type_complexity)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use minidb::buffer::pool::BufferPool;
use minidb::catalog::Catalog;
use minidb::exec::expr::Expr;
use minidb::exec::filter::Filter;
use minidb::exec::project::Project;
use minidb::exec::scan::SeqScan;
use minidb::exec::{ExecCtx, Executor};
use minidb::plan::physical::PhysicalPlan;
use minidb::storage::heap::AccessCtx;
use minidb::types::Schema;
use minidb::{Result, TableId, Tuple};

#[test]
fn stage_09_iterators_surface_is_pinned() {
    let _: fn(Rc<BufferPool>, Rc<RefCell<Catalog>>) -> ExecCtx = ExecCtx::new;
    let _: for<'a> fn(&'a ExecCtx) -> &'a Rc<BufferPool> = ExecCtx::pool;
    let _: for<'a> fn(&'a ExecCtx) -> &'a Rc<RefCell<Catalog>> = ExecCtx::catalog;
    let _: for<'a> fn(&'a ExecCtx) -> &'a AccessCtx = ExecCtx::access;

    let _: fn(TableId) -> SeqScan = SeqScan::new;
    let _: fn(&mut SeqScan, &ExecCtx) -> Result<()> = <SeqScan as Executor>::open;
    let _: fn(&mut SeqScan, &ExecCtx) -> Result<Option<Tuple>> = <SeqScan as Executor>::next;
    let _: fn(&mut SeqScan, &ExecCtx) -> Result<()> = <SeqScan as Executor>::close;

    let _: fn(Box<dyn Executor>, Expr) -> Filter = Filter::new;
    let _: fn(Box<dyn Executor>, Vec<Expr>, Schema) -> Project = Project::new;
    let _: fn(&Expr, &Tuple, &Schema) -> Result<minidb::Value> = Expr::eval;
    let _: fn(&PhysicalPlan, &ExecCtx) -> Result<Box<dyn Executor>> = PhysicalPlan::execute;
}

use common::seeded_table;
use minidb::exec::expr::BinaryOp;
use minidb::types::{Column, DataType, Value};
use minidb::Database;

fn people_schema() -> Schema {
    Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("name", DataType::Text, true),
    ])
}

fn people() -> Vec<Tuple> {
    vec![
        Tuple::new(vec![Value::Integer(1), Value::Text("Ada".to_string())]),
        Tuple::new(vec![Value::Integer(2), Value::Text("Grace".to_string())]),
        Tuple::new(vec![Value::Integer(3), Value::Text("Linus".to_string())]),
        Tuple::new(vec![Value::Integer(4), Value::Text("Margaret".to_string())]),
    ]
}

#[test]
fn a_filter_and_a_projection_pipeline_pull_one_tuple_at_a_time() {
    let fixture = common::Fixture::new("stage09-pipeline");
    let seeded = seeded_table(&fixture, 8, "people", people_schema(), &people());
    let ctx = ExecCtx::new(seeded.pool.clone(), seeded.catalog.clone());

    let scan = SeqScan::new(seeded.table);
    let predicate = Expr::Binary {
        left: Box::new(Expr::Column(0)),
        op: BinaryOp::GtEq,
        right: Box::new(Expr::Literal(Value::Integer(2))),
    };
    let filter = Filter::new(Box::new(scan), predicate);
    let output_schema = Schema::new(vec![Column::new("name", DataType::Text, true)]);
    let mut project = Project::new(
        Box::new(filter),
        vec![Expr::Column(1)],
        output_schema.clone(),
    );

    project.open(&ctx).expect("open the pipeline");
    let mut names = Vec::new();
    while let Some(tuple) = project.next(&ctx).expect("pull a tuple") {
        assert_eq!(tuple.values.len(), 1);
        names.push(tuple.values[0].clone());
    }
    project.close(&ctx).expect("close the pipeline");
    assert_eq!(
        names,
        vec![
            Value::Text("Grace".to_string()),
            Value::Text("Linus".to_string()),
            Value::Text("Margaret".to_string())
        ]
    );
}

#[test]
fn a_plan_tree_executes_without_an_intermediate_table() {
    let fixture = common::Fixture::new("stage09-plan");
    let seeded = seeded_table(&fixture, 8, "people", people_schema(), &people());
    let ctx = ExecCtx::new(seeded.pool.clone(), seeded.catalog.clone());

    let output_schema = Schema::new(vec![Column::new("name", DataType::Text, true)]);
    let plan = PhysicalPlan::Project {
        input: Box::new(PhysicalPlan::Filter {
            input: Box::new(PhysicalPlan::SeqScan {
                table: seeded.table,
            }),
            predicate: Expr::Binary {
                left: Box::new(Expr::Column(0)),
                op: BinaryOp::Lt,
                right: Box::new(Expr::Literal(Value::Integer(3))),
            },
        }),
        exprs: vec![Expr::Column(1)],
        schema: output_schema,
    };
    let mut executor = plan.execute(&ctx).expect("build the executor tree");
    executor.open(&ctx).expect("open the plan");
    let mut names = Vec::new();
    while let Some(tuple) = executor.next(&ctx).expect("pull a plan tuple") {
        names.push(tuple.values[0].clone());
    }
    executor.close(&ctx).expect("close the plan");
    assert_eq!(
        names,
        vec![
            Value::Text("Ada".to_string()),
            Value::Text("Grace".to_string())
        ]
    );
}

#[test]
fn a_predicate_keeps_null_out_of_the_true_set() {
    let schema = people_schema();
    let tuple = Tuple::new(vec![Value::Integer(1), Value::Null]);
    let predicate = Expr::Binary {
        left: Box::new(Expr::Column(1)),
        op: BinaryOp::Eq,
        right: Box::new(Expr::Literal(Value::Text("Ada".to_string()))),
    };
    assert_eq!(predicate.eval(&tuple, &schema).unwrap(), Value::Null);
    let is_null = Expr::IsNull(Box::new(Expr::Column(1)));
    assert_eq!(is_null.eval(&tuple, &schema).unwrap(), Value::Boolean(true));
}

#[test]
fn the_database_runs_a_plan_over_its_own_pool() {
    let fixture = common::Fixture::new("stage09-database");
    let database = Database::open(&fixture.path().join("database")).expect("open the database");
    let table = database
.create_table("empty", people_schema())
.expect("create the table");
    let plan = PhysicalPlan::Filter {
        input: Box::new(PhysicalPlan::SeqScan { table }),
        predicate: Expr::Literal(Value::Boolean(true)),
    };
    let rows = database.run(&plan).expect("run the plan");
    assert!(rows.is_empty());
}
