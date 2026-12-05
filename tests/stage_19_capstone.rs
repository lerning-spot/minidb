//! Stage 19: the SQL front end and `Database::execute`.
//!
//! The capstone test traces one statement through every layer — tokens, AST,
//! bound plan, physical plan, executed tuples — and pins the plan shape as an
//! EXPLAIN-style string. `explain_physical` renders the same plan
//! `Database::execute` runs, so the string is the check the lesson's trace
//! must match.

#![allow(clippy::type_complexity)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use minidb::catalog::Catalog;
use minidb::exec::expr::{BinaryOp, Expr};
use minidb::exec::sort::SortKey;
use minidb::optimizer::rewrite::pushdown;
use minidb::plan::logical::{build, LogicalPlan};
use minidb::plan::physical::{JoinKind, PhysicalPlan};
use minidb::sql::binder::Binder;
use minidb::sql::lexer::{Lexer, Token, TokenKind};
use minidb::sql::parser::{DeleteStatement, InsertStatement, Parser, SelectStatement, Statement};
use minidb::types::{Column, DataType, Schema, Value};
use minidb::{Database, Error, Result, Tuple};

#[test]
fn stage_19_capstone_surface_is_pinned() {
    let _ = Lexer::new;
    let _ = Lexer::tokenize;
    let _ = Lexer::next_token;
    let _: fn(&str) -> Result<Parser> = Parser::new;
    let _: fn(&mut Parser) -> Result<Statement> = Parser::parse_statement;
    let _: fn(Rc<RefCell<Catalog>>) -> Binder = Binder::new;
    let _: fn(&Binder, &Statement) -> Result<minidb::LogicalPlan> = Binder::bind;
    let _: fn(&Database, &str) -> Result<Vec<minidb::Tuple>> = Database::execute;
}

/// The capstone query: a `WHERE` and an `ORDER BY` over named columns.
const CAPSTONE_SQL: &str = "SELECT name, city FROM users WHERE city = 'Berlin' ORDER BY name";

/// The users table every SQL test seeds: three rows, `city` selects two and
/// `ORDER BY name` reorders them.
fn users_schema() -> Schema {
    Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("name", DataType::Text, false),
        Column::new("city", DataType::Text, true),
    ])
}

fn users_database() -> (common::TempDir, Database) {
    let dir = common::TempDir::new("capstone");
    let db = Database::open(dir.path()).unwrap();
    db.create_table("users", users_schema()).unwrap();
    (dir, db)
}

fn seed_users(db: &Database) {
    for sql in [
        "INSERT INTO users (id, name, city) VALUES (1, 'max', 'Rome')",
        "INSERT INTO users (id, name, city) VALUES (2, 'sam', 'Berlin')",
        "INSERT INTO users (id, name, city) VALUES (3, 'ada', 'Berlin')",
    ] {
        db.execute(sql).unwrap();
    }
}

fn parse(sql: &str) -> Statement {
    Parser::new(sql).unwrap().parse_statement().unwrap()
}

fn text(value: &str) -> Expr {
    Expr::Literal(Value::Text(value.to_string()))
}

// ---------------------------------------------------------------------------
// Lexer

#[test]
fn lexer_splits_keywords_names_and_operators() {
    let tokens = Lexer::new("select id, name from users where id >= 5;")
.tokenize()
.unwrap();
    let kinds: Vec<(TokenKind, &str)> = tokens
.iter()
.map(|token| (token.kind, token.text.as_str()))
.collect();
    assert_eq!(
        kinds,
        vec![
            (TokenKind::Keyword, "select"),
            (TokenKind::Identifier, "id"),
            (TokenKind::Punctuation, ","),
            (TokenKind::Identifier, "name"),
            (TokenKind::Keyword, "from"),
            (TokenKind::Identifier, "users"),
            (TokenKind::Keyword, "where"),
            (TokenKind::Identifier, "id"),
            (TokenKind::Punctuation, ">="),
            (TokenKind::Number, "5"),
            (TokenKind::Punctuation, ";"),
            (TokenKind::Eof, ""),
        ]
    );
}

#[test]
fn lexer_tracks_positions_strings_and_comments() {
    let tokens = Lexer::new("x = 'it''s' -- a comment\ny < 2.5")
.tokenize()
.unwrap();
    assert_eq!(tokens[1].position, 2);
    assert_eq!(
        tokens[2],
        Token {
            kind: TokenKind::String,
            text: "'it''s'".to_string(),
            position: 4,
        }
    );
    assert_eq!(
        tokens[3],
        Token {
            kind: TokenKind::Identifier,
            text: "y".to_string(),
            position: 25,
        }
    );
    assert_eq!(tokens[5].text, "2.5");
    let mut lexer = Lexer::new("1");
    assert_eq!(lexer.next_token().unwrap().unwrap().kind, TokenKind::Number);
    assert!(lexer.next_token().unwrap().is_none());
}

#[test]
fn lexer_rejects_bad_input() {
    assert!(matches!(
        Lexer::new("where x = 'oops").tokenize(),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        Lexer::new("a @ b").tokenize(),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        Lexer::new("a ! b").tokenize(),
        Err(Error::Invalid(_))
    ));
}

// ---------------------------------------------------------------------------
// Parser

#[test]
fn parser_builds_the_select_statement() {
    let Statement::Select(select) = parse(CAPSTONE_SQL) else {
        panic!("a SELECT statement")
    };
    assert_eq!(
        select,
        SelectStatement {
            table: "users".to_string(),
            columns: vec!["name".to_string(), "city".to_string()],
            filter: Some(Expr::Binary {
                left: Box::new(text("city")),
                op: BinaryOp::Eq,
                right: Box::new(text("Berlin")),
            }),
            order_by: vec![SortKey {
                column: 0,
                descending: false,
            }],
        }
    );
}

#[test]
fn parser_handles_star_where_and_order_variants() {
    let Statement::Select(select) =
        parse("select * from users where id > 1 and id < 9 order by 2 desc")
    else {
        panic!("a SELECT statement")
    };
    assert!(select.columns.is_empty());
    assert_eq!(
        select.order_by,
        vec![SortKey {
            column: 1,
            descending: true
        }]
    );
    let Expr::Binary {
        op: BinaryOp::And,..
    } = select.filter.unwrap()
    else {
        panic!("an AND predicate")
    };
    let Statement::Select(select) = parse("SELECT * FROM users WHERE name IS NOT NULL") else {
        panic!("a SELECT statement")
    };
    assert_eq!(
        select.filter,
        Some(Expr::Not(Box::new(Expr::IsNull(Box::new(text("name"))))))
    );
}

#[test]
fn parser_builds_insert_and_delete() {
    let Statement::Insert(insert) =
        parse("insert into users (id, name, city) values (1, 'ada', null)")
    else {
        panic!("an INSERT statement")
    };
    assert_eq!(
        insert,
        InsertStatement {
            table: "users".to_string(),
            columns: vec!["id".to_string(), "name".to_string(), "city".to_string()],
            values: vec![
                Value::Integer(1),
                Value::Text("ada".to_string()),
                Value::Null,
            ],
        }
    );
    let Statement::Delete(delete) = parse("delete from users where id = -1") else {
        panic!("a DELETE statement")
    };
    assert_eq!(
        delete,
        DeleteStatement {
            table: "users".to_string(),
            filter: Some(Expr::Binary {
                left: Box::new(text("id")),
                op: BinaryOp::Eq,
                right: Box::new(Expr::Literal(Value::Integer(-1))),
            }),
        }
    );
}

#[test]
fn parser_reports_errors() {
    let bad = [
        "selec x",
        "select id users",
        "select id from",
        "select * from users where id =",
        "select * from users trailing",
        "insert into users values (",
        "select * from users order by name",
    ];
    for sql in bad {
        assert!(
            Parser::new(sql)
.and_then(|mut parser| parser.parse_statement().map(|_| ()))
.is_err(),
            "{sql:?} should not parse"
        );
    }
}

// ---------------------------------------------------------------------------
// Binder

fn bound(sql: &str, catalog: &Rc<RefCell<Catalog>>) -> Result<LogicalPlan> {
    let statement = parse(sql);
    Binder::new(Rc::clone(catalog)).bind(&statement)
}

#[test]
fn binder_resolves_names_to_positions() {
    let catalog = Rc::new(RefCell::new(Catalog::new()));
    catalog
.borrow_mut()
.create_table("users", users_schema(), minidb::storage::page::PageId(0))
.unwrap();
    let table = catalog.borrow().table("users").unwrap().id();

    let plan = bound(CAPSTONE_SQL, &catalog).unwrap();
    let LogicalPlan::Sort { input, keys } = plan else {
        panic!("ORDER BY should produce a Sort")
    };
    assert_eq!(
        keys,
        vec![SortKey {
            column: 0,
            descending: false
        }]
    );
    let LogicalPlan::Project { input, exprs,.. } = *input else {
        panic!("a SELECT should end in a Project")
    };
    assert_eq!(exprs, vec![Expr::Column(1), Expr::Column(2)]);
    let LogicalPlan::Filter { input, predicate } = *input else {
        panic!("a WHERE should produce a Filter")
    };
    assert_eq!(
        predicate,
        Expr::Binary {
            left: Box::new(Expr::Column(2)),
            op: BinaryOp::Eq,
            right: Box::new(text("Berlin")),
        }
    );
    assert_eq!(*input, LogicalPlan::Scan { table });
}

#[test]
fn binder_wraps_inserts_and_deletes() {
    let catalog = Rc::new(RefCell::new(Catalog::new()));
    catalog
.borrow_mut()
.create_table("users", users_schema(), minidb::storage::page::PageId(0))
.unwrap();
    let table = catalog.borrow().table("users").unwrap().id();

    let plan = bound("INSERT INTO users (id, name) VALUES (1, 'ada')", &catalog).unwrap();
    let LogicalPlan::Insert {
        table: target,
        input,
    } = plan
    else {
        panic!("an INSERT should produce an Insert plan")
    };
    assert_eq!(target, table);
    let LogicalPlan::Project { exprs,.. } = *input else {
        panic!("the INSERT input should be a projection")
    };
    assert_eq!(
        exprs,
        vec![
            Expr::Literal(Value::Integer(1)),
            Expr::Literal(Value::Text("ada".to_string())),
            Expr::Literal(Value::Null),
        ]
    );

    let plan = bound("DELETE FROM users WHERE id = 1", &catalog).unwrap();
    let LogicalPlan::Delete { input,.. } = plan else {
        panic!("a DELETE should produce a Delete plan")
    };
    let LogicalPlan::Filter { predicate,.. } = *input else {
        panic!("a DELETE WHERE should filter the scan")
    };
    assert_eq!(
        predicate,
        Expr::Binary {
            left: Box::new(Expr::Column(0)),
            op: BinaryOp::Eq,
            right: Box::new(Expr::Literal(Value::Integer(1))),
        }
    );
}

#[test]
fn binder_rejects_what_it_cannot_resolve() {
    let catalog = Rc::new(RefCell::new(Catalog::new()));
    catalog
.borrow_mut()
.create_table("users", users_schema(), minidb::storage::page::PageId(0))
.unwrap();
    assert!(matches!(
        bound("SELECT id FROM missing", &catalog),
        Err(Error::NotFound)
    ));
    assert!(matches!(
        bound("SELECT bogus FROM users", &catalog),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        bound("SELECT id FROM users WHERE bogus = 1", &catalog),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        bound("SELECT id FROM users WHERE id = 'x'", &catalog),
        Err(Error::TypeMismatch {.. })
    ));
    // A bare column is not a predicate: neither a name nor a quoted string
    // that spells one can stand alone in WHERE.
    assert!(matches!(
        bound("SELECT id FROM users WHERE name", &catalog),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        bound("SELECT id FROM users WHERE 'name'", &catalog),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        bound("INSERT INTO users (id) VALUES (1, 2)", &catalog),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        bound("INSERT INTO users (id) VALUES ('x')", &catalog),
        Err(Error::TypeMismatch {.. })
    ));
    assert!(matches!(
        bound("SELECT id FROM users ORDER BY 4", &catalog),
        Err(Error::Invalid(_))
    ));
}

// ---------------------------------------------------------------------------
// The plan trace pinned by `explain_physical`

/// Render a physical plan the way `EXPLAIN` would: operators outermost first,
/// indented two spaces per level, leaves naming their table.
fn explain_physical(plan: &PhysicalPlan, catalog: &Catalog) -> String {
    fn name(catalog: &Catalog, id: minidb::catalog::TableId) -> String {
        catalog
.table_by_id(id)
.map(|info| info.name().to_string())
.unwrap_or_else(|| format!("?{}", id.value()))
    }
    fn walk(plan: &PhysicalPlan, catalog: &Catalog, depth: usize, out: &mut Vec<String>) {
        let pad = "  ".repeat(depth);
        let (line, children): (String, Vec<&PhysicalPlan>) = match plan {
            PhysicalPlan::SeqScan { table } => {
                (format!("SeqScan {}", name(catalog, *table)), Vec::new())
            }
            PhysicalPlan::IndexScan { table, index,.. } => (
                format!("IndexScan {} [{}]", name(catalog, *table), index),
                Vec::new(),
            ),
            PhysicalPlan::Filter { input,.. } => ("Filter".to_string(), vec![input]),
            PhysicalPlan::Project { input,.. } => ("Project".to_string(), vec![input]),
            PhysicalPlan::Join {
                left, right, kind,..
            } => {
                let kind = match kind {
                    JoinKind::NestedLoop => "NestedLoop",
                    JoinKind::BlockNestedLoop => "BlockNestedLoop",
                    JoinKind::IndexNestedLoop => "IndexNestedLoop",
                    JoinKind::Hash => "Hash",
                    JoinKind::SortMerge => "SortMerge",
                };
                (format!("Join {kind}"), vec![left, right])
            }
            PhysicalPlan::Aggregate { input,.. } => ("Aggregate".to_string(), vec![input]),
            PhysicalPlan::Sort { input,.. } => ("Sort".to_string(), vec![input]),
            PhysicalPlan::Insert { table, input } => {
                (format!("Insert {}", name(catalog, *table)), vec![input])
            }
            PhysicalPlan::Delete { table, input } => {
                (format!("Delete {}", name(catalog, *table)), vec![input])
            }
        };
        out.push(format!("{pad}{line}"));
        for child in children {
            walk(child, catalog, depth + 1, out);
        }
    }
    let mut lines = Vec::new();
    walk(plan, catalog, 0, &mut lines);
    lines.join("\n")
}

/// The physical plan `Database::execute` runs for `sql`, rebuilt through the
/// same parse → bind → pushdown → build calls `execute` makes (the pinned
/// API returns only rows, so the test reproduces the plan pipeline).
fn plan_of(db: &Database, sql: &str) -> PhysicalPlan {
    let mut parser = Parser::new(sql).unwrap();
    let statement = parser.parse_statement().unwrap();
    let binder = Binder::new(Rc::clone(db.catalog()));
    let bound = binder.bind(&statement).unwrap();
    build(&pushdown(bound), &db.catalog().borrow()).unwrap()
}

#[test]
fn capstone_query_plan_is_the_pinned_trace() {
    let (_dir, db) = users_database();
    let explain = explain_physical(&plan_of(&db, CAPSTONE_SQL), &db.catalog().borrow());
    assert_eq!(explain, "Sort\n  Project\n    Filter\n      SeqScan users");
}

#[test]
fn write_plans_show_their_shapes() {
    let (_dir, db) = users_database();
    let insert = plan_of(
        &db,
        "INSERT INTO users (id, name, city) VALUES (4, 'kim', 'Rome')",
    );
    assert_eq!(
        explain_physical(&insert, &db.catalog().borrow()),
        "Insert users\n  Project\n    Aggregate\n      SeqScan users"
    );
    let delete = plan_of(&db, "DELETE FROM users WHERE city = 'Rome'");
    assert_eq!(
        explain_physical(&delete, &db.catalog().borrow()),
        "Delete users\n  Filter\n    SeqScan users"
    );
}

// ---------------------------------------------------------------------------
// Database::execute end to end

#[test]
fn execute_runs_the_capstone_query() {
    let (_dir, db) = users_database();
    seed_users(&db);
    let rows = db.execute(CAPSTONE_SQL).unwrap();
    assert_eq!(
        rows,
        vec![
            Tuple::new(vec![
                Value::Text("ada".to_string()),
                Value::Text("Berlin".to_string()),
            ]),
            Tuple::new(vec![
                Value::Text("sam".to_string()),
                Value::Text("Berlin".to_string()),
            ]),
        ]
    );
}

#[test]
fn execute_writes_and_deletes_inside_transactions() {
    let (_dir, db) = users_database();
    assert_eq!(
        db.execute("INSERT INTO users VALUES (1, 'ada', 'Rome')")
.unwrap(),
        vec![]
    );
    assert_eq!(
        db.execute("INSERT INTO users VALUES (2, 'sam', 'Berlin')")
.unwrap(),
        vec![]
    );

    // Each execute is its own transaction: the next manual begin gets id 3.
    let manual = db.begin().unwrap();
    assert_eq!(manual, 3);
    db.commit(manual).unwrap();

    let rows = db
.execute("DELETE FROM users WHERE city = 'Berlin'")
.unwrap();
    assert_eq!(rows, vec![]);
    let rows = db.execute("SELECT id, name FROM users").unwrap();
    assert_eq!(
        rows,
        vec![Tuple::new(vec![
            Value::Integer(1),
            Value::Text("ada".to_string()),
        ])]
    );
    // The transactions execute used are already committed.
    assert!(matches!(db.commit(1), Err(Error::Transaction(_))));
}

#[test]
fn execute_rejects_bad_sql_and_unknown_names() {
    let (_dir, db) = users_database();
    // The transaction begins before parsing, so even a front-end failure
    // consumes an id and aborts its transaction.
    assert!(matches!(db.execute("SELEC x"), Err(Error::Invalid(_))));
    assert!(matches!(
        db.execute("SELECT id FROM missing"),
        Err(Error::NotFound)
    ));
    assert!(matches!(
        db.execute("SELECT id FROM users WHERE bogus = 1"),
        Err(Error::Invalid(_))
    ));
    // A statement that fails mid-run aborts its transaction, but the clock
    // still moved: five statements used ids 1–5, so the next begin gets 6.
    db.execute("INSERT INTO users VALUES (1, 'ada', 'Rome')")
.unwrap();
    assert!(db.execute("SELECT id FROM users WHERE id = 1 / 0").is_err());
    let txn = db.begin().unwrap();
    assert_eq!(txn, 6);
}

#[test]
fn execute_rejects_a_quoted_column_predicate() {
    let (dir, db) = users_database();
    db.create_table(
        "flags",
        Schema::new(vec![
            Column::new("id", DataType::Integer, false),
            Column::new("flag", DataType::Boolean, false),
        ]),
    )
.unwrap();
    db.execute("INSERT INTO flags VALUES (1, true)").unwrap();
    // 'flag' is a string literal, not a reference to the Boolean column: the
    // binder must reject the bare predicate, not truthiness-test it.
    assert!(matches!(
        db.execute("SELECT id FROM flags WHERE 'flag'"),
        Err(Error::Invalid(_))
    ));
    // The same holds for a Text column: 'name' never becomes a truthy read
    // of `name`, and the failure is at bind time, not mid-scan.
    seed_users(&db);
    assert!(matches!(
        db.execute("SELECT id FROM users WHERE 'name'"),
        Err(Error::Invalid(_))
    ));
    drop(dir);
}

#[test]
fn execute_undoes_a_partial_delete() {
    let (_dir, db) = users_database();
    seed_users(&db);
    // The filter deletes id 1, then id 2 raises division by zero: the
    // statement aborts and the page's before image is restored by undo.
    assert!(db
.execute("DELETE FROM users WHERE id = 1 OR 1 / (id - 2) = 1")
.is_err());
    let rows = db.execute("SELECT id FROM users ORDER BY id").unwrap();
    assert_eq!(
        rows,
        vec![
            Tuple::new(vec![Value::Integer(1)]),
            Tuple::new(vec![Value::Integer(2)]),
            Tuple::new(vec![Value::Integer(3)]),
        ]
    );
    // The failed statement is aborted: ids 1–4 went to the three inserts and
    // the failed delete, and the read above was 5.
    assert_eq!(db.begin().unwrap(), 6);
}

#[test]
fn execute_survives_or_nulls_and_sorts() {
    let (_dir, db) = users_database();
    seed_users(&db);
    let rows = db
.execute("SELECT id FROM users WHERE city = 'Rome' OR id < 2 ORDER BY id DESC")
.unwrap();
    assert_eq!(rows, vec![Tuple::new(vec![Value::Integer(1)])]);
}
