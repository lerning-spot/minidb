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
        Lexer { input, offset: 0 }
        // @stage 19 solution end
    }

    /// Consume the whole statement into tokens, ending with [`TokenKind::Eof`].
    pub fn tokenize(self) -> Result<Vec<Token>> {
        // @stage 19 solution begin
        let mut lexer = self;
        let mut tokens = Vec::new();
        while let Some(token) = lexer.next_token()? {
            tokens.push(token);
        }
        tokens.push(Token {
            kind: TokenKind::Eof,
            text: String::new(),
            position: lexer.input.len(),
        });
        Ok(tokens)
        // @stage 19 solution end
    }

    /// Produce the next token, or `None` at end of input.
    pub fn next_token(&mut self) -> Result<Option<Token>> {
        // @stage 19 solution begin
        self.skip_trivia();
        let start = self.offset;
        let Some(char) = self.peek_char() else {
            return Ok(None);
        };
        let token = match char {
            c if c.is_ascii_alphabetic() || c == '_' => self.lex_word(start),
            c if c.is_ascii_digit() => self.lex_number(start)?,
            '\'' => self.lex_string(start)?,
            '(' | ')' | ',' | ';' | '*' | '+' | '-' | '/' | '=' => {
                self.offset += char.len_utf8();
                Token {
                    kind: TokenKind::Punctuation,
                    text: char.to_string(),
                    position: start,
                }
            }
            '<' | '>' | '!' => self.lex_comparison(start)?,
            _ => {
                return Err(Error::Invalid(format!(
                    "unexpected character {char:?} at byte {start}"
                )))
            }
        };
        Ok(Some(token))
        // @stage 19 solution end
    }

    /// The next byte as a char, without consuming it.
    fn peek_char(&self) -> Option<char> {
        // @stage 19 solution begin
        self.input[self.offset..].chars().next()
        // @stage 19 solution end
    }

    /// Skip whitespace and `--` line comments.
    fn skip_trivia(&mut self) {
        // @stage 19 solution begin
        loop {
            let rest = &self.input[self.offset..];
            let advance = rest.len() - rest.trim_start().len();
            self.offset += advance;
            if self.input[self.offset..].starts_with("--") {
                match self.input[self.offset..].find('\n') {
                    Some(newline) => self.offset += newline + 1,
                    None => self.offset = self.input.len(),
                }
            } else {
                return;
            }
        }
        // @stage 19 solution end
    }

    /// A keyword or identifier token starting at `start`.
    fn lex_word(&mut self, start: usize) -> Token {
        // @stage 19 solution begin
        let rest = &self.input[self.offset..];
        let len = rest
.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
.unwrap_or(rest.len());
        self.offset += len;
        let text = self.input[start..self.offset].to_string();
        let kind = if KEYWORDS.contains(&text.to_ascii_lowercase().as_str()) {
            TokenKind::Keyword
        } else {
            TokenKind::Identifier
        };
        Token {
            kind,
            text,
            position: start,
        }
        // @stage 19 solution end
    }

    /// An integer or real literal token starting at `start`.
    fn lex_number(&mut self, start: usize) -> Result<Token> {
        // @stage 19 solution begin
        let rest = &self.input[self.offset..];
        let len = rest
.find(|c: char| !c.is_ascii_digit())
.unwrap_or(rest.len());
        self.offset += len;
        let tail = &self.input[self.offset..];
        if tail.starts_with('.') && tail[1..].chars().next().is_some_and(|c| c.is_ascii_digit()) {
            self.offset += 1;
            let tail = &self.input[self.offset..];
            let frac = tail
.find(|c: char| !c.is_ascii_digit())
.unwrap_or(tail.len());
            self.offset += frac;
        }
        Ok(Token {
            kind: TokenKind::Number,
            text: self.input[start..self.offset].to_string(),
            position: start,
        })
        // @stage 19 solution end
    }

    /// A quoted string token starting at `start`; `''` escapes one quote.
    fn lex_string(&mut self, start: usize) -> Result<Token> {
        // @stage 19 solution begin
        self.offset += 1;
        loop {
            let rest = &self.input[self.offset..];
            match rest.find('\'') {
                None => {
                    return Err(Error::Invalid(format!(
                        "unterminated string literal at byte {start}"
                    )))
                }
                Some(end) => {
                    self.offset += end + 1;
                    if self.input[self.offset..].starts_with('\'') {
                        self.offset += 1;
                    } else {
                        break;
                    }
                }
            }
        }
        Ok(Token {
            kind: TokenKind::String,
            text: self.input[start..self.offset].to_string(),
            position: start,
        })
        // @stage 19 solution end
    }

    /// A comparison operator starting at `start`: `<`, `<=`, `<>`, `>`, `>=`
    /// or `!=`.
    fn lex_comparison(&mut self, start: usize) -> Result<Token> {
        // @stage 19 solution begin
        let rest = &self.input[self.offset..];
        let len = if rest.starts_with("<=")
            || rest.starts_with("<>")
            || rest.starts_with(">=")
            || rest.starts_with("!=")
        {
            2
        } else if rest.starts_with('<') || rest.starts_with('>') {
            1
        } else {
            return Err(Error::Invalid(format!(
                "unexpected character '!' at byte {start}; did you mean \"!=\"?"
            )));
        };
        self.offset += len;
        Ok(Token {
            kind: TokenKind::Punctuation,
            text: self.input[start..self.offset].to_string(),
            position: start,
        })
        // @stage 19 solution end
    }
}
