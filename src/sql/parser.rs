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
        Ok(Parser {
            tokens: Lexer::new(sql).tokenize()?,
            position: 0,
        })
        // @stage 19 solution end
    }

    /// Parse one statement.
    pub fn parse_statement(&mut self) -> Result<Statement> {
        // @stage 19 solution begin
        let statement = if self.eat_keyword("select") {
            Statement::Select(self.parse_select()?)
        } else if self.eat_keyword("insert") {
            Statement::Insert(self.parse_insert()?)
        } else if self.eat_keyword("delete") {
            Statement::Delete(self.parse_delete()?)
        } else {
            return Err(self.error("expected SELECT, INSERT or DELETE"));
        };
        self.eat_punct(";");
        if self.peek().kind != TokenKind::Eof {
            return Err(self.error("unexpected input after the statement"));
        }
        Ok(statement)
        // @stage 19 solution end
    }

    /// The token at the cursor.
    fn peek(&self) -> &Token {
        // @stage 19 solution begin
        &self.tokens[self.position]
        // @stage 19 solution end
    }

    /// Take the token at the cursor.
    fn take(&mut self) -> Token {
        // @stage 19 solution begin
        let token = self.tokens[self.position].clone();
        if token.kind != TokenKind::Eof {
            self.position += 1;
        }
        token
        // @stage 19 solution end
    }

    /// Whether the next token is the keyword `word` (case-insensitive).
    fn at_keyword(&self, word: &str) -> bool {
        // @stage 19 solution begin
        let token = self.peek();
        token.kind == TokenKind::Keyword && token.text.eq_ignore_ascii_case(word)
        // @stage 19 solution end
    }

    /// Whether the next token is the punctuation `text`.
    fn at_punct(&self, text: &str) -> bool {
        // @stage 19 solution begin
        let token = self.peek();
        token.kind == TokenKind::Punctuation && token.text == text
        // @stage 19 solution end
    }

    /// Consume the keyword `word` if it is next.
    fn eat_keyword(&mut self, word: &str) -> bool {
        // @stage 19 solution begin
        if self.at_keyword(word) {
            self.take();
            true
        } else {
            false
        }
        // @stage 19 solution end
    }

    /// Consume the punctuation `text` if it is next.
    fn eat_punct(&mut self, text: &str) -> bool {
        // @stage 19 solution begin
        if self.at_punct(text) {
            self.take();
            true
        } else {
            false
        }
        // @stage 19 solution end
    }

    /// Consume the keyword `word`, or fail.
    fn expect_keyword(&mut self, word: &str) -> Result<()> {
        // @stage 19 solution begin
        if self.eat_keyword(word) {
            Ok(())
        } else {
            Err(self.error(&format!("expected {word}")))
        }
        // @stage 19 solution end
    }

    /// Consume the punctuation `text`, or fail.
    fn expect_punct(&mut self, text: &str) -> Result<()> {
        // @stage 19 solution begin
        if self.eat_punct(text) {
            Ok(())
        } else {
            Err(self.error(&format!("expected \"{text}\"")))
        }
        // @stage 19 solution end
    }

    /// Consume an identifier token.
    fn expect_identifier(&mut self) -> Result<String> {
        // @stage 19 solution begin
        let token = self.take();
        if token.kind == TokenKind::Identifier {
            Ok(token.text)
        } else {
            Err(Error::Invalid(format!(
                "expected a name at byte {}, found {:?}",
                token.position, token.text
            )))
        }
        // @stage 19 solution end
    }

    /// An error positioned at the next token.
    fn error(&self, message: &str) -> Error {
        // @stage 19 solution begin
        let token = self.peek();
        let text = if token.kind == TokenKind::Eof {
            "end of statement".to_string()
        } else {
            format!("{:?}", token.text)
        };
        Error::Invalid(format!(
            "{message} at byte {}, found {text}",
            token.position
        ))
        // @stage 19 solution end
    }

    /// `SELECT <columns> FROM <table> [WHERE <expr>] [ORDER BY <keys>]`.
    fn parse_select(&mut self) -> Result<SelectStatement> {
        // @stage 19 solution begin
        let mut columns = Vec::new();
        if !self.eat_punct("*") {
            columns.push(self.expect_identifier()?);
            while self.eat_punct(",") {
                columns.push(self.expect_identifier()?);
            }
        }
        self.expect_keyword("from")?;
        let table = self.expect_identifier()?;
        let filter = if self.eat_keyword("where") {
            Some(self.parse_expr()?)
        } else {
            None
        };
        let mut order_by = Vec::new();
        if self.eat_keyword("order") {
            self.expect_keyword("by")?;
            loop {
                let token = self.take();
                let column = match token.kind {
                    TokenKind::Number => {
                        let ordinal = token.text.parse::<usize>().map_err(|_| {
                            Error::Invalid(format!(
                                "bad ORDER BY ordinal {:?} at byte {}",
                                token.text, token.position
                            ))
                        })?;
                        ordinal.checked_sub(1).ok_or_else(|| {
                            Error::Invalid("ORDER BY ordinals start at 1".to_string())
                        })?
                    }
                    TokenKind::Identifier => {
                        let position = columns.iter().position(|name| name == &token.text);
                        position.ok_or_else(|| {
                            Error::Invalid(format!(
                                "ORDER BY column {:?} is not in the select list at byte {}",
                                token.text, token.position
                            ))
                        })?
                    }
                    _ => {
                        return Err(Error::Invalid(format!(
                            "expected a column or ordinal at byte {}, found {:?}",
                            token.position, token.text
                        )))
                    }
                };
                let descending = if self.eat_keyword("desc") {
                    true
                } else {
                    self.eat_keyword("asc");
                    false
                };
                order_by.push(SortKey { column, descending });
                if !self.eat_punct(",") {
                    break;
                }
            }
        }
        Ok(SelectStatement {
            table,
            columns,
            filter,
            order_by,
        })
        // @stage 19 solution end
    }

    /// `INSERT INTO <table> [(<columns>)] VALUES (<values>)`.
    fn parse_insert(&mut self) -> Result<InsertStatement> {
        // @stage 19 solution begin
        self.expect_keyword("into")?;
        let table = self.expect_identifier()?;
        let mut columns = Vec::new();
        if self.eat_punct("(") {
            columns.push(self.expect_identifier()?);
            while self.eat_punct(",") {
                columns.push(self.expect_identifier()?);
            }
            self.expect_punct(")")?;
        }
        self.expect_keyword("values")?;
        self.expect_punct("(")?;
        let mut values = vec![self.parse_value()?];
        while self.eat_punct(",") {
            values.push(self.parse_value()?);
        }
        self.expect_punct(")")?;
        Ok(InsertStatement {
            table,
            columns,
            values,
        })
        // @stage 19 solution end
    }

    /// `DELETE FROM <table> [WHERE <expr>]`.
    fn parse_delete(&mut self) -> Result<DeleteStatement> {
        // @stage 19 solution begin
        self.expect_keyword("from")?;
        let table = self.expect_identifier()?;
        let filter = if self.eat_keyword("where") {
            Some(self.parse_expr()?)
        } else {
            None
        };
        Ok(DeleteStatement { table, filter })
        // @stage 19 solution end
    }

    /// One literal in a `VALUES` list.
    fn parse_value(&mut self) -> Result<Value> {
        // @stage 19 solution begin
        let negative = self.eat_punct("-");
        let token = self.take();
        let value = match token.kind {
            TokenKind::Number => {
                if token.text.contains('.') {
                    let number = token.text.parse::<f64>().map_err(|_| {
                        Error::Invalid(format!(
                            "bad number {:?} at byte {}",
                            token.text, token.position
                        ))
                    })?;
                    Value::Real(if negative { -number } else { number })
                } else {
                    let number = token.text.parse::<i64>().map_err(|_| {
                        Error::Invalid(format!(
                            "bad number {:?} at byte {}",
                            token.text, token.position
                        ))
                    })?;
                    Value::Integer(if negative { -number } else { number })
                }
            }
            TokenKind::String => {
                if negative {
                    return Err(Error::Invalid(format!(
                        "'-' needs a number at byte {}",
                        token.position
                    )));
                }
                Value::Text(unquote(&token.text))
            }
            TokenKind::Keyword if token.text.eq_ignore_ascii_case("null") && !negative => {
                Value::Null
            }
            TokenKind::Keyword if token.text.eq_ignore_ascii_case("true") && !negative => {
                Value::Boolean(true)
            }
            TokenKind::Keyword if token.text.eq_ignore_ascii_case("false") && !negative => {
                Value::Boolean(false)
            }
            _ => {
                return Err(Error::Invalid(format!(
                    "expected a value at byte {}, found {:?}",
                    token.position, token.text
                )))
            }
        };
        Ok(value)
        // @stage 19 solution end
    }

    /// `expr:= or_expr`.
    fn parse_expr(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
        self.parse_or()
        // @stage 19 solution end
    }

    /// `or_expr:= and_expr (OR and_expr)*`.
    fn parse_or(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
        let mut left = self.parse_and()?;
        while self.eat_keyword("or") {
            let right = self.parse_and()?;
            left = Expr::Binary {
                left: Box::new(left),
                op: BinaryOp::Or,
                right: Box::new(right),
            };
        }
        Ok(left)
        // @stage 19 solution end
    }

    /// `and_expr:= not_expr (AND not_expr)*`.
    fn parse_and(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
        let mut left = self.parse_not()?;
        while self.eat_keyword("and") {
            let right = self.parse_not()?;
            left = Expr::Binary {
                left: Box::new(left),
                op: BinaryOp::And,
                right: Box::new(right),
            };
        }
        Ok(left)
        // @stage 19 solution end
    }

    /// `not_expr:= NOT not_expr | predicate`.
    fn parse_not(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
        if self.eat_keyword("not") {
            Ok(Expr::Not(Box::new(self.parse_not()?)))
        } else {
            self.parse_predicate()
        }
        // @stage 19 solution end
    }

    /// `predicate:= operand (comp operand | IS [NOT] NULL)?`.
    fn parse_predicate(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
        let left = self.parse_operand()?;
        if self.eat_keyword("is") {
            let expr = Expr::IsNull(Box::new(left));
            if self.eat_keyword("not") {
                self.expect_keyword("null")?;
                return Ok(Expr::Not(Box::new(expr)));
            }
            self.expect_keyword("null")?;
            return Ok(expr);
        }
        let op = if self.at_punct("=") {
            Some(BinaryOp::Eq)
        } else if self.at_punct("<>") || self.at_punct("!=") {
            Some(BinaryOp::NotEq)
        } else if self.at_punct("<=") {
            Some(BinaryOp::LtEq)
        } else if self.at_punct(">=") {
            Some(BinaryOp::GtEq)
        } else if self.at_punct("<") {
            Some(BinaryOp::Lt)
        } else if self.at_punct(">") {
            Some(BinaryOp::Gt)
        } else {
            None
        };
        match op {
            Some(op) => {
                self.take();
                Ok(Expr::Binary {
                    left: Box::new(left),
                    op,
                    right: Box::new(self.parse_operand()?),
                })
            }
            None => Ok(left),
        }
        // @stage 19 solution end
    }

    /// `operand:= term (('+' | '-') term)*`.
    fn parse_operand(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
        let mut left = self.parse_term()?;
        loop {
            let op = if self.at_punct("+") {
                BinaryOp::Add
            } else if self.at_punct("-") {
                BinaryOp::Sub
            } else {
                break;
            };
            self.take();
            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(self.parse_term()?),
            };
        }
        Ok(left)
        // @stage 19 solution end
    }

    /// `term:= primary (('*' | '/') primary)*`.
    fn parse_term(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
        let mut left = self.parse_primary()?;
        loop {
            let op = if self.at_punct("*") {
                BinaryOp::Mul
            } else if self.at_punct("/") {
                BinaryOp::Div
            } else {
                break;
            };
            self.take();
            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(self.parse_primary()?),
            };
        }
        Ok(left)
        // @stage 19 solution end
    }

    /// `primary:= number | string | TRUE | FALSE | NULL | name | '-' number
    /// | '(' expr ')'`. An identifier becomes `Literal(Text)` — a name the
    /// binder resolves against the catalog.
    fn parse_primary(&mut self) -> Result<Expr> {
        // @stage 19 solution begin
        if self.eat_punct("(") {
            let expr = self.parse_expr()?;
            self.expect_punct(")")?;
            return Ok(expr);
        }
        let negative = self.eat_punct("-");
        let token = self.take();
        let literal = |value| {
            if negative {
                Err(Error::Invalid(format!(
                    "'-' needs a number at byte {}",
                    token.position
                )))
            } else {
                Ok(Expr::Literal(value))
            }
        };
        match token.kind {
            TokenKind::Number => {
                if token.text.contains('.') {
                    let number = token.text.parse::<f64>().map_err(|_| {
                        Error::Invalid(format!(
                            "bad number {:?} at byte {}",
                            token.text, token.position
                        ))
                    })?;
                    Ok(Expr::Literal(Value::Real(if negative {
                        -number
                    } else {
                        number
                    })))
                } else {
                    let number = token.text.parse::<i64>().map_err(|_| {
                        Error::Invalid(format!(
                            "bad number {:?} at byte {}",
                            token.text, token.position
                        ))
                    })?;
                    Ok(Expr::Literal(Value::Integer(if negative {
                        -number
                    } else {
                        number
                    })))
                }
            }
            TokenKind::String => literal(Value::Text(unquote(&token.text))),
            TokenKind::Identifier => literal(Value::Text(token.text)),
            TokenKind::Keyword if token.text.eq_ignore_ascii_case("null") => literal(Value::Null),
            TokenKind::Keyword if token.text.eq_ignore_ascii_case("true") => {
                literal(Value::Boolean(true))
            }
            TokenKind::Keyword if token.text.eq_ignore_ascii_case("false") => {
                literal(Value::Boolean(false))
            }
            _ => Err(Error::Invalid(format!(
                "expected a value or column at byte {}, found {:?}",
                token.position, token.text
            ))),
        }
        // @stage 19 solution end
    }
}

/// Strip the quotes from a string token and fold `''` escapes.
fn unquote(text: &str) -> String {
    // @stage 19 solution begin
    text[1..text.len() - 1].replace("''", "'")
    // @stage 19 solution end
}
