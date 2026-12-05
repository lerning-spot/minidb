//! Rule-based rewrites: push
//! filters below joins and prune unused columns.

use crate::plan::logical::LogicalPlan;

// @stage 13
/// Push every filter as far down the plan as its columns allow.
pub fn pushdown(plan: LogicalPlan) -> LogicalPlan {
    // @stage 13 solution begin
    match plan {
        LogicalPlan::Filter { input, predicate } => push_filter(*input, predicate),
        LogicalPlan::Project {
            input,
            exprs,
            schema,
        } => LogicalPlan::Project {
            input: Box::new(pushdown(*input)),
            exprs,
            schema,
        },
        LogicalPlan::Join {
            left,
            right,
            kind,
            predicate,
        } => LogicalPlan::Join {
            left: Box::new(pushdown(*left)),
            right: Box::new(pushdown(*right)),
            kind,
            predicate,
        },
        LogicalPlan::Aggregate {
            input,
            group_by,
            aggregates,
        } => LogicalPlan::Aggregate {
            input: Box::new(pushdown(*input)),
            group_by,
            aggregates,
        },
        LogicalPlan::Sort { input, keys } => LogicalPlan::Sort {
            input: Box::new(pushdown(*input)),
            keys,
        },
        LogicalPlan::Insert { table, input } => LogicalPlan::Insert {
            table,
            input: Box::new(pushdown(*input)),
        },
        LogicalPlan::Delete { table, input } => LogicalPlan::Delete {
            table,
            input: Box::new(pushdown(*input)),
        },
        LogicalPlan::Scan { table } => LogicalPlan::Scan { table },
    }
    // @stage 13 solution end
}

fn push_filter(input: LogicalPlan, predicate: crate::exec::expr::Expr) -> LogicalPlan {
    // @stage 13 solution begin
    use crate::exec::expr::BinaryOp;

    let LogicalPlan::Join {
        left,
        right,
        kind,
        predicate: join_predicate,
    } = input
    else {
        return LogicalPlan::Filter {
            input: Box::new(input),
            predicate,
        };
    };

    let (Some(left_width), Some(_right_width)) = (output_width(&left), output_width(&right)) else {
        return LogicalPlan::Filter {
            input: Box::new(LogicalPlan::Join {
                left,
                right,
                kind,
                predicate: join_predicate,
            }),
            predicate,
        };
    };

    let mut left = left;
    let mut right = right;
    let mut remaining = Vec::new();
    for term in conjuncts(predicate) {
        let mut columns = Vec::new();
        collect_columns(&term, &mut columns);
        if columns.iter().all(|column| *column < left_width) {
            left = Box::new(pushdown(LogicalPlan::Filter {
                input: left,
                predicate: term,
            }));
        } else if columns.iter().all(|column| *column >= left_width) {
            right = Box::new(pushdown(LogicalPlan::Filter {
                input: right,
                predicate: shift_columns(&term, left_width),
            }));
        } else {
            remaining.push(term);
        }
    }

    let mut plan = LogicalPlan::Join {
        left,
        right,
        kind,
        predicate: join_predicate,
    };
    if !remaining.is_empty() {
        let predicate =
            remaining
.into_iter()
.reduce(|left, right| crate::exec::expr::Expr::Binary {
                    left: Box::new(left),
                    op: BinaryOp::And,
                    right: Box::new(right),
                });
        if let Some(predicate) = predicate {
            plan = LogicalPlan::Filter {
                input: Box::new(plan),
                predicate,
            };
        }
    }
    plan
    // @stage 13 solution end
}

// @stage 13
/// Drop projections and scans that no ancestor needs.
pub fn prune_columns(plan: LogicalPlan, needed: &[usize]) -> LogicalPlan {
    // @stage 13 solution begin
    use crate::types::Schema;

    match plan {
        LogicalPlan::Project {
            input,
            exprs,
            schema,
        } => {
            let keep: Vec<usize> = if needed.is_empty() {
                (0..exprs.len()).collect()
            } else {
                needed
.iter()
.copied()
.filter(|index| *index < exprs.len())
.collect()
            };
            let mut child_needed = Vec::new();
            for index in &keep {
                collect_columns(&exprs[*index], &mut child_needed);
            }
            let pruned_exprs: Vec<_> = keep.iter().map(|index| exprs[*index].clone()).collect();
            let pruned_schema = Schema::new(
                keep.iter()
.filter_map(|index| schema.columns.get(*index).cloned())
.collect(),
            );
            LogicalPlan::Project {
                input: Box::new(prune_columns(*input, &child_needed)),
                exprs: pruned_exprs,
                schema: pruned_schema,
            }
        }
        LogicalPlan::Filter { input, predicate } => {
            let mut child_needed = needed.to_vec();
            collect_columns(&predicate, &mut child_needed);
            LogicalPlan::Filter {
                input: Box::new(prune_columns(*input, &child_needed)),
                predicate,
            }
        }
        LogicalPlan::Join {
            left,
            right,
            kind,
            predicate,
        } => {
            let left_width = output_width(&left);
            let mut left_needed = Vec::new();
            let mut right_needed = Vec::new();
            if let Some(left_width) = left_width {
                for column in needed {
                    if *column < left_width {
                        left_needed.push(*column);
                    } else {
                        right_needed.push(*column - left_width);
                    }
                }
                let mut predicate_columns = Vec::new();
                collect_columns(&predicate, &mut predicate_columns);
                for column in predicate_columns {
                    if column < left_width {
                        left_needed.push(column);
                    } else {
                        right_needed.push(column - left_width);
                    }
                }
            }
            LogicalPlan::Join {
                left: Box::new(prune_columns(*left, &left_needed)),
                right: Box::new(prune_columns(*right, &right_needed)),
                kind,
                predicate,
            }
        }
        LogicalPlan::Aggregate {
            input,
            group_by,
            aggregates,
        } => {
            let mut child_needed = group_by.clone();
            for aggregate in &aggregates {
                if let Some(column) = aggregate.column {
                    child_needed.push(column);
                }
            }
            LogicalPlan::Aggregate {
                input: Box::new(prune_columns(*input, &child_needed)),
                group_by,
                aggregates,
            }
        }
        LogicalPlan::Sort { input, keys } => {
            let mut child_needed = needed.to_vec();
            child_needed.extend(keys.iter().map(|key| key.column));
            LogicalPlan::Sort {
                input: Box::new(prune_columns(*input, &child_needed)),
                keys,
            }
        }
        LogicalPlan::Insert { table, input } => LogicalPlan::Insert {
            table,
            input: Box::new(prune_columns(*input, needed)),
        },
        LogicalPlan::Delete { table, input } => LogicalPlan::Delete {
            table,
            input: Box::new(prune_columns(*input, needed)),
        },
        LogicalPlan::Scan { table } => LogicalPlan::Scan { table },
    }
    // @stage 13 solution end
}

fn conjuncts(expr: crate::exec::expr::Expr) -> Vec<crate::exec::expr::Expr> {
    // @stage 13 solution begin
    use crate::exec::expr::{BinaryOp, Expr};
    match expr {
        Expr::Binary {
            left,
            op: BinaryOp::And,
            right,
        } => {
            let mut terms = conjuncts(*left);
            terms.extend(conjuncts(*right));
            terms
        }
        other => vec![other],
    }
    // @stage 13 solution end
}

fn collect_columns(expr: &crate::exec::expr::Expr, out: &mut Vec<usize>) {
    // @stage 13 solution begin
    use crate::exec::expr::Expr;
    match expr {
        Expr::Column(column) => out.push(*column),
        Expr::Binary { left, right,.. } => {
            collect_columns(left, out);
            collect_columns(right, out);
        }
        Expr::IsNull(inner) | Expr::Not(inner) => collect_columns(inner, out),
        Expr::Literal(_) => {}
    }
    // @stage 13 solution end
}

fn shift_columns(expr: &crate::exec::expr::Expr, offset: usize) -> crate::exec::expr::Expr {
    // @stage 13 solution begin
    use crate::exec::expr::Expr;
    match expr {
        Expr::Column(column) => Expr::Column(column.saturating_sub(offset)),
        Expr::Literal(value) => Expr::Literal(value.clone()),
        Expr::Binary { left, op, right } => Expr::Binary {
            left: Box::new(shift_columns(left, offset)),
            op: *op,
            right: Box::new(shift_columns(right, offset)),
        },
        Expr::IsNull(inner) => Expr::IsNull(Box::new(shift_columns(inner, offset))),
        Expr::Not(inner) => Expr::Not(Box::new(shift_columns(inner, offset))),
    }
    // @stage 13 solution end
}

fn output_width(plan: &LogicalPlan) -> Option<usize> {
    // @stage 13 solution begin
    use crate::plan::logical::LogicalPlan;
    match plan {
        LogicalPlan::Project { schema,.. } => Some(schema.len()),
        LogicalPlan::Filter { input,.. } | LogicalPlan::Sort { input,.. } => output_width(input),
        LogicalPlan::Join { left, right,.. } => Some(output_width(left)? + output_width(right)?),
        LogicalPlan::Aggregate {
            group_by,
            aggregates,
..
        } => Some(group_by.len() + aggregates.len()),
        LogicalPlan::Insert { input,.. } | LogicalPlan::Delete { input,.. } => {
            output_width(input)
        }
        LogicalPlan::Scan {.. } => None,
    }
    // @stage 13 solution end
}
