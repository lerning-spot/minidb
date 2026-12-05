//! The SQL parser. It produces the
//! small statement and expression ASTs the binder consumes.
//!
//! In a parsed predicate a bare identifier becomes
//! `Expr::Literal(Value::Text(name))` — a name the binder resolves to a column
//! position. `ORDER BY` keys are positional: an ordinal or a name that must
//! appear in the select list.

use crate::error::{Error, Result};
use crate::exec::expr::{BinaryOp, Expr};
use crate::exec::sort::SortKey;
use crate::sql::lexer::{Lexer, Token, TokenKind};
use crate::types::Value;

// @stage 19
/// A parsed `SELECT`.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectStatement {
    /// The table name.
    pub table: String,
    /// The projected column names (`*` is represented by an empty vector).
    pub columns: Vec<String>,
    /// The optional `WHERE` predicate.
    pub filter: Option<Expr>,
    /// The `ORDER BY` keys.
    pub order_by: Vec<SortKey>,
}

// @stage 19
/// A parsed `INSERT`.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertStatement {
    /// The table name.
    pub table: String,
    /// The target columns, in value order.
    pub columns: Vec<String>,
    /// The row to insert.
    pub values: Vec<Value>,
}

// @stage 19
/// A parsed `DELETE`.
#[derive(Clone, Debug, PartialEq)]
pub struct DeleteStatement {
    /// The table name.
    pub table: String,
    /// The optional `WHERE` predicate; `None` deletes every row.
    pub filter: Option<Expr>,
}

// @stage 19
/// One parsed statement.
#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    /// A `SELECT`.
    Select(SelectStatement),
    /// An `INSERT`.
    Insert(InsertStatement),
    /// A `DELETE`.
    Delete(DeleteStatement),
}

// @stage 19
/// A recursive-descent parser over a token list.
pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

// @stage 19
impl Parser {
    /// Parse `sql` into a parser, failing on a lexer error.
    pub fn new(sql: &str) -> Result<Self> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Parse one statement.
    pub fn parse_statement(&mut self) -> Result<Statement> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// The token at the cursor.
    fn peek(&self) -> &Token {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Take the token at the cursor.
    fn take(&mut self) -> Token {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Whether the next token is the keyword `word` (case-insensitive).
    fn at_keyword(&self, word: &str) -> bool {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Whether the next token is the punctuation `text`.
    fn at_punct(&self, text: &str) -> bool {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Consume the keyword `word` if it is next.
    fn eat_keyword(&mut self, word: &str) -> bool {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Consume the punctuation `text` if it is next.
    fn eat_punct(&mut self, text: &str) -> bool {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Consume the keyword `word`, or fail.
    fn expect_keyword(&mut self, word: &str) -> Result<()> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Consume the punctuation `text`, or fail.
    fn expect_punct(&mut self, text: &str) -> Result<()> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Consume an identifier token.
    fn expect_identifier(&mut self) -> Result<String> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// An error positioned at the next token.
    fn error(&self, message: &str) -> Error {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `SELECT <columns> FROM <table> [WHERE <expr>] [ORDER BY <keys>]`.
    fn parse_select(&mut self) -> Result<SelectStatement> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `INSERT INTO <table> [(<columns>)] VALUES (<values>)`.
    fn parse_insert(&mut self) -> Result<InsertStatement> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `DELETE FROM <table> [WHERE <expr>]`.
    fn parse_delete(&mut self) -> Result<DeleteStatement> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// One literal in a `VALUES` list.
    fn parse_value(&mut self) -> Result<Value> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `expr:= or_expr`.
    fn parse_expr(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `or_expr:= and_expr (OR and_expr)*`.
    fn parse_or(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `and_expr:= not_expr (AND not_expr)*`.
    fn parse_and(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `not_expr:= NOT not_expr | predicate`.
    fn parse_not(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `predicate:= operand (comp operand | IS [NOT] NULL)?`.
    fn parse_predicate(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `operand:= term (('+' | '-') term)*`.
    fn parse_operand(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `term:= primary (('*' | '/') primary)*`.
    fn parse_term(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// `primary:= number | string | TRUE | FALSE | NULL | name | '-' number
    /// | '(' expr ')'`. An identifier becomes `Literal(Text)` — a name the
    /// binder resolves against the catalog.
    fn parse_primary(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }
}

/// Strip the quotes from a string token and fold `''` escapes.
fn unquote(text: &str) -> String {
    // @stage 19 solution begin
        todo!("stage 19: parse, bind, optimize and execute one SQL statement")
    // @stage 19 solution end
}
