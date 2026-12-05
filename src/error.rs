//! The single error type and result alias. `Error` is `#[non_exhaustive]`: a later stage adds a variant
//! without breaking a learner's `match`.

use std::fmt;

// @stage 01
/// Every fallible operation in `minidb` returns this error.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The underlying file or directory could not be read or written.
    Io(std::io::Error),
    /// A page, tuple or log record did not match its on-disk layout.
    Corrupt(String),
    /// The requested page, slot, table or record does not exist.
    NotFound,
    /// A page or buffer frame has no room for the requested bytes.
    Full,
    /// A caller passed an argument that cannot be used.
    Invalid(String),
    /// A value's type does not match the schema column it was written for.
    TypeMismatch {
        /// The column type the schema declares.
        expected: String,
        /// The value's actual type.
        found: String,
    },
    /// An index already holds this key and record id.
    DuplicateKey,
    /// The transaction is not in a state that allows the operation.
    Transaction(String),
    /// Lock acquisition would deadlock.
    Deadlock(Vec<u64>),
    /// The feature is named in the lessons but not built in this stage.
    NotSupported(String),
}

// @stage 01
/// The result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

// @stage 01
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // @stage 01 solution begin
        match self {
            Error::Io(error) => write!(f, "I/O error: {error}"),
            Error::Corrupt(message) => write!(f, "corrupt data: {message}"),
            Error::NotFound => write!(f, "not found"),
            Error::Full => write!(f, "the page has no room"),
            Error::Invalid(message) => write!(f, "invalid argument: {message}"),
            Error::TypeMismatch { expected, found } => {
                write!(f, "type mismatch: expected {expected}, found {found}")
            }
            Error::DuplicateKey => write!(f, "duplicate key"),
            Error::Transaction(message) => write!(f, "transaction error: {message}"),
            Error::Deadlock(cycle) => {
                write!(f, "deadlock between transactions {cycle:?}")
            }
            Error::NotSupported(message) => write!(f, "not supported: {message}"),
        }
        // @stage 01 solution end
    }
}

// @stage 01
impl std::error::Error for Error {}

// @stage 01
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        // @stage 01 solution begin
        Error::Io(error)
        // @stage 01 solution end
    }
}
