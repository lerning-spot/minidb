//! Tuples: typed values encoded to a byte string.

use crate::error::{Error, Result};
use crate::types::{DataType, Schema, Value};

// @stage 01
/// One row: values in schema order.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuple {
    /// The row's values, one per schema column.
    pub values: Vec<Value>,
}

// @stage 01
impl Tuple {
    /// Build a tuple from its values.
    pub fn new(values: Vec<Value>) -> Self {
        // @stage 01 solution begin
            todo!("stage 01: encode and decode a typed tuple")
        // @stage 01 solution end
    }

    /// Encode the tuple for the given schema.
    ///
    /// The layout is the fixed-width fields followed by the variable-length
    /// fields and their offset array, with a null bitmap in front.
    pub fn encode(&self, schema: &Schema) -> Result<Vec<u8>> {
        // @stage 01 solution begin
            todo!("stage 01: encode and decode a typed tuple")
        // @stage 01 solution end
    }

    /// Decode a tuple previously written by [`Tuple::encode`].
    pub fn decode(schema: &Schema, bytes: &[u8]) -> Result<Tuple> {
        // @stage 01 solution begin
            todo!("stage 01: encode and decode a typed tuple")
        // @stage 01 solution end
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16> {
    let end = offset + 2;
    let field = bytes
.get(offset..end)
.ok_or_else(|| Error::Corrupt("a tuple field offset is cut short".to_string()))?;
    Ok(u16::from_le_bytes(
        field.try_into().expect("a two-byte slice"),
    ))
}
