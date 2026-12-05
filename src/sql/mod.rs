//! The SQL front end: a lexer, a
//! parser and a binder for a tiny `SELECT` / `INSERT` / `DELETE` subset.

// @stage 19
pub mod binder;
// @stage 19
pub mod lexer;
// @stage 19
pub mod parser;
