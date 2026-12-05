//! Stage 14: cost model and Selinger-style join ordering.

#![allow(clippy::type_complexity)]

mod common;

use minidb::exec::expr::Expr;
use minidb::optimizer::cost::CostModel;
use minidb::optimizer::join_order::{dp_join_order, JoinRelation};
use minidb::optimizer::stats::TableStats;
use minidb::plan::physical::PhysicalPlan;
use minidb::Result;

fn relation() -> JoinRelation {
    JoinRelation {
        table: minidb::TableId(0),
        alias: String::from("r"),
    }
}

fn model() -> CostModel {
    CostModel {
        page_read_cost: 1.0,
        page_write_cost: 1.0,
        cpu_tuple_cost: 0.01,
    }
}

#[test]
fn stage_14_join_order_surface_is_pinned() {
    let _: fn() -> CostModel = CostModel::default;
    let _: fn(&CostModel, &PhysicalPlan, &[TableStats]) -> f64 = CostModel::cost;
    let _: fn(&[JoinRelation], &Expr, &CostModel, &[TableStats]) -> Result<PhysicalPlan> =
        dp_join_order;

    let _ = relation();
    let _ = model();
}

use minidb::plan::physical::JoinKind;

fn stats(rows: usize, pages: usize) -> TableStats {
    TableStats {
        rows,
        pages,
        columns: Vec::new(),
    }
}

fn relations(count: usize) -> Vec<JoinRelation> {
    (0..count)
.map(|index| JoinRelation {
            table: minidb::TableId(index as u32),
            alias: format!("r{index}"),
        })
.collect()
}

fn plan_for_order(order: &[usize], relations: &[JoinRelation], predicate: &Expr) -> PhysicalPlan {
    let mut plan = PhysicalPlan::SeqScan {
        table: relations[order[0]].table,
    };
    for index in &order[1..] {
        plan = PhysicalPlan::Join {
            left: Box::new(plan),
            right: Box::new(PhysicalPlan::SeqScan {
                table: relations[*index].table,
            }),
            kind: JoinKind::Hash,
            left_key: 0,
            right_key: 0,
            predicate: predicate.clone(),
        };
    }
    plan
}

fn permutations(count: usize) -> Vec<Vec<usize>> {
    fn walk(prefix: &mut Vec<usize>, remaining: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if remaining.is_empty() {
            out.push(prefix.clone());
            return;
        }
        for index in 0..remaining.len() {
            let value = remaining.remove(index);
            prefix.push(value);
            walk(prefix, remaining, out);
            prefix.pop();
            remaining.insert(index, value);
        }
    }
    let mut out = Vec::new();
    walk(&mut Vec::new(), &mut (0..count).collect(), &mut out);
    out
}

#[test]
fn dp_returns_the_optimum_found_by_exhaustive_enumeration() {
    let relations = relations(3);
    let predicate = Expr::Literal(minidb::Value::Boolean(true));
    let cost = CostModel::default();
    let stats = vec![stats(1000, 10), stats(200, 2), stats(50, 1)];

    let plan = dp_join_order(&relations, &predicate, &cost, &stats).expect("order three relations");
    let optimum = permutations(3)
.iter()
.map(|order| cost.cost(&plan_for_order(order, &relations, &predicate), &stats))
.fold(f64::INFINITY, f64::min);
    assert!(
        (cost.cost(&plan, &stats) - optimum).abs() < 1e-9,
        "DP cost {} is not the exhaustive optimum {optimum}",
        cost.cost(&plan, &stats)
    );
}

#[test]
fn dp_handles_four_relations_and_beats_a_bad_order() {
    let relations = relations(4);
    let predicate = Expr::Literal(minidb::Value::Boolean(true));
    let cost = CostModel::default();
    let stats = vec![stats(2000, 20), stats(400, 4), stats(80, 1), stats(10, 1)];
    let plan = dp_join_order(&relations, &predicate, &cost, &stats).expect("order four relations");
    let optimum = permutations(4)
.iter()
.map(|order| cost.cost(&plan_for_order(order, &relations, &predicate), &stats))
.fold(f64::INFINITY, f64::min);
    assert!((cost.cost(&plan, &stats) - optimum).abs() < 1e-9);

    let bad = plan_for_order(&[0, 1, 2, 3], &relations, &predicate);
    assert!(cost.cost(&plan, &stats) <= cost.cost(&bad, &stats));
}

#[test]
fn dp_returns_a_single_scan_without_work() {
    let relations = relations(1);
    let plan = dp_join_order(
        &relations,
        &Expr::Literal(minidb::Value::Boolean(true)),
        &CostModel::default(),
        &[stats(10, 1)],
    )
.expect("one relation");
    assert_eq!(
        plan,
        PhysicalPlan::SeqScan {
            table: relations[0].table
        }
    );

    assert!(dp_join_order(
        &[],
        &Expr::Literal(minidb::Value::Boolean(true)),
        &CostModel::default(),
        &[]
    )
.is_err());
}

#[test]
fn default_cost_weights_and_scan_costs_are_stable() {
    let model = CostModel::default();
    assert_eq!(model.page_read_cost, 1.0);
    assert_eq!(model.page_write_cost, 2.0);
    assert_eq!(model.cpu_tuple_cost, 0.01);

    let small = model.cost(
        &PhysicalPlan::SeqScan {
            table: minidb::TableId(0),
        },
        &[stats(10, 1)],
    );
    let large = model.cost(
        &PhysicalPlan::SeqScan {
            table: minidb::TableId(0),
        },
        &[stats(1000, 10)],
    );
    assert!(large > small);
    assert!((small - 1.1).abs() < 1e-9, "small scan cost was {small}");
}
