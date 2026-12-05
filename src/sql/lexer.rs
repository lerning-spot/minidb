//! The SQL lexer.
//!
//! The subset lexes a single `SELECT` / `INSERT` / `DELETE` statement.
//! Keywords are matched case-insensitively and are listed in [`KEYWORDS`];
//! `--` starts a line comment, `''` escapes a quote inside a string literal.

use crate::error::{Error, Result};

/// The reserved words the lexer emits as [`TokenKind::Keyword`].
const KEYWORDS: &[&str] = &[
    "select", "from", "where", "insert", "into", "values", "delete", "order", "by", "asc", "desc",
    "and", "or", "not", "is", "null", "true", "false",
];

// @stage 19
/// The kind of one token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// A reserved word such as `SELECT` or `WHERE`.
    Keyword,
    /// A table or column name.
    Identifier,
    /// An integer or real literal.
    Number,
    /// A quoted string literal.
    String,
    /// A punctuation mark or operator.
    Punctuation,
    /// End of input.
    Eof,
}

// @stage 19
/// One token, with its byte offset for error messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// The token's kind.
    pub kind: TokenKind,
    /// Its source text.
    pub text: String,
    /// Its byte offset in the statement.
    pub position: usize,
}

// @stage 19
/// A lexer over one SQL statement.
pub struct Lexer<'a> {
    input: &'a str,
    offset: usize,
}

// @stage 19
impl<'a> Lexer<'a> {
    /// A lexer positioned at the start of `input`.
    pub fn new(input: &'a str) -> Self {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Consume the whole statement into tokens, ending with [`TokenKind::Eof`].
    pub fn tokenize(self) -> Result<Vec<Token>> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Produce the next token, or `None` at end of input.
    pub fn next_token(&mut self) -> Result<Option<Token>> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// The next byte as a char, without consuming it.
    fn peek_char(&self) -> Option<char> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// Skip whitespace and `--` line comments.
    fn skip_trivia(&mut self) {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// A keyword or identifier token starting at `start`.
    fn lex_word(&mut self, start: usize) -> Token {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// An integer or real literal token starting at `start`.
    fn lex_number(&mut self, start: usize) -> Result<Token> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// A quoted string token starting at `start`; `''` escapes one quote.
    fn lex_string(&mut self, start: usize) -> Result<Token> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }

    /// A comparison operator starting at `start`: `<`, `<=`, `<>`, `>`, `>=`
    /// or `!=`.
    fn lex_comparison(&mut self, start: usize) -> Result<Token> {
        // @stage 19 solution begin
            todo!("stage 19: parse, bind, optimize and execute one SQL statement")
        // @stage 19 solution end
    }
}
