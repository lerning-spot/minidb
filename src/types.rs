//! Values, column types and schemas.

// @stage 01
/// One typed value stored in a tuple.
///
/// `Null` is a value of its own; a nullable column stores it in the null
/// bitmap as well as in the value stream.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// SQL `NULL`.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A 64-bit signed integer.
    Integer(i64),
    /// A 64-bit floating-point number.
    Real(f64),
    /// A UTF-8 string of variable length.
    Text(String),
}

// @stage 01
impl Value {
    /// The column type this value belongs to, or `None` for `Null`.
    pub fn data_type(&self) -> Option<DataType> {
        // @stage 01 solution begin
        match self {
            Value::Null => None,
            Value::Boolean(_) => Some(DataType::Boolean),
            Value::Integer(_) => Some(DataType::Integer),
            Value::Real(_) => Some(DataType::Real),
            Value::Text(_) => Some(DataType::Text),
        }
        // @stage 01 solution end
    }

    /// Whether this value is `Null`.
    pub fn is_null(&self) -> bool {
        // @stage 01 solution begin
        matches!(self, Value::Null)
        // @stage 01 solution end
    }
}

// @stage 01
/// The type of a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DataType {
    /// `BOOLEAN`.
    Boolean,
    /// `BIGINT`.
    Integer,
    /// `DOUBLE`.
    Real,
    /// `TEXT`.
    Text,
}

// @stage 01
impl DataType {
    /// The on-disk width in bytes, or `None` for a variable-length type.
    pub fn fixed_width(self) -> Option<usize> {
        // @stage 01 solution begin
        match self {
            DataType::Boolean => Some(1),
            DataType::Integer | DataType::Real => Some(8),
            DataType::Text => None,
        }
        // @stage 01 solution end
    }
}

// @stage 01
/// A named, typed column in a [`Schema`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    /// The column name as the catalog knows it.
    pub name: String,
    /// The stored type.
    pub data_type: DataType,
    /// Whether the column may hold `Value::Null`.
    pub nullable: bool,
}

// @stage 01
impl Column {
    /// Build a column definition.
    pub fn new(name: &str, data_type: DataType, nullable: bool) -> Self {
        // @stage 01 solution begin
        Column {
            name: name.to_string(),
            data_type,
            nullable,
        }
        // @stage 01 solution end
    }
}

// @stage 01
/// An ordered list of columns; the shape of a tuple.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schema {
    /// The columns, in tuple order.
    pub columns: Vec<Column>,
}

// @stage 01
impl Schema {
    /// Build a schema from its columns.
    pub fn new(columns: Vec<Column>) -> Self {
        // @stage 01 solution begin
        Schema { columns }
        // @stage 01 solution end
    }

    /// The position of a column by name, or `None`.
    pub fn column(&self, name: &str) -> Option<usize> {
        // @stage 01 solution begin
        self.columns.iter().position(|column| column.name == name)
        // @stage 01 solution end
    }

    /// The number of columns.
    pub fn len(&self) -> usize {
        // @stage 01 solution begin
        self.columns.len()
        // @stage 01 solution end
    }

    /// Whether the schema has no columns.
    pub fn is_empty(&self) -> bool {
        // @stage 01 solution begin
        self.columns.is_empty()
        // @stage 01 solution end
    }
}
