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
        Tuple { values }
        // @stage 01 solution end
    }

    /// Encode the tuple for the given schema.
    ///
    /// The layout is the fixed-width fields followed by the variable-length
    /// fields and their offset array, with a null bitmap in front.
    pub fn encode(&self, schema: &Schema) -> Result<Vec<u8>> {
        // @stage 01 solution begin
        if self.values.len() != schema.len() {
            return Err(Error::Invalid(format!(
                "tuple has {} values but the schema has {} columns",
                self.values.len(),
                schema.len()
            )));
        }

        // One bit per column, set when the value is Null.
        let bitmap_len = schema.len().div_ceil(8);
        let mut bitmap = vec![0u8; bitmap_len];
        let mut fixed = Vec::new();
        let mut variable = Vec::new();
        let mut entries = Vec::new();

        for (index, column) in schema.columns.iter().enumerate() {
            let value = &self.values[index];
            if value.is_null() {
                if !column.nullable {
                    return Err(Error::TypeMismatch {
                        expected: format!("{:?}", column.data_type),
                        found: "NULL".to_string(),
                    });
                }
                bitmap[index / 8] |= 1 << (index % 8);
                if let Some(width) = column.data_type.fixed_width() {
                    fixed.resize(fixed.len() + width, 0);
                } else {
                    entries.push((0u16, 0u16));
                }
                continue;
            }

            match (column.data_type, value) {
                (DataType::Boolean, Value::Boolean(value)) => {
                    fixed.push(u8::from(*value));
                }
                (DataType::Integer, Value::Integer(value)) => {
                    fixed.extend_from_slice(&value.to_le_bytes());
                }
                (DataType::Real, Value::Real(value)) => {
                    fixed.extend_from_slice(&value.to_le_bytes());
                }
                (DataType::Text, Value::Text(value)) => {
                    let start = variable.len();
                    variable.extend_from_slice(value.as_bytes());
                    let start = u16::try_from(start).map_err(|_| Error::Full)?;
                    let length = u16::try_from(value.len()).map_err(|_| Error::Full)?;
                    entries.push((start, length));
                }
                (data_type, found) => {
                    return Err(Error::TypeMismatch {
                        expected: format!("{data_type:?}"),
                        found: format!("{found:?}"),
                    });
                }
            }
        }

        let payload_start = u16::try_from(bitmap.len() + fixed.len()).map_err(|_| Error::Full)?;
        let mut directory = Vec::with_capacity(entries.len() * 4);
        for (offset, length) in entries {
            let offset = offset.checked_add(payload_start).ok_or(Error::Full)?;
            directory.extend_from_slice(&offset.to_le_bytes());
            directory.extend_from_slice(&length.to_le_bytes());
        }

        let mut bytes = bitmap;
        bytes.extend_from_slice(&fixed);
        bytes.extend_from_slice(&variable);
        bytes.extend_from_slice(&directory);
        Ok(bytes)
        // @stage 01 solution end
    }

    /// Decode a tuple previously written by [`Tuple::encode`].
    pub fn decode(schema: &Schema, bytes: &[u8]) -> Result<Tuple> {
        // @stage 01 solution begin
        let bitmap_len = schema.len().div_ceil(8);
        let fixed_len = schema
.columns
.iter()
.filter_map(|column| column.data_type.fixed_width())
.sum::<usize>();
        let variable_columns = schema
.columns
.iter()
.filter(|column| column.data_type.fixed_width().is_none())
.count();
        let directory_len = variable_columns * 4;

        if bytes.len() < bitmap_len + fixed_len + directory_len {
            return Err(Error::Corrupt(format!(
                "a tuple of {} bytes is too short for this schema",
                bytes.len()
            )));
        }
        let bitmap = &bytes[..bitmap_len];
        let payload_start = bitmap_len + fixed_len;
        let payload_end = bytes.len() - directory_len;

        let mut values = Vec::with_capacity(schema.len());
        let mut fixed_pos = bitmap_len;
        let mut variable_index = 0usize;
        for (index, column) in schema.columns.iter().enumerate() {
            let is_null = bitmap[index / 8] & (1 << (index % 8)) != 0;
            if is_null {
                if !column.nullable {
                    return Err(Error::Corrupt(format!(
                        "column {} is null but not nullable",
                        column.name
                    )));
                }
                if let Some(width) = column.data_type.fixed_width() {
                    fixed_pos += width;
                } else {
                    variable_index += 1;
                }
                values.push(Value::Null);
                continue;
            }

            let value = match column.data_type {
                DataType::Boolean => {
                    let byte = *bytes.get(fixed_pos).ok_or_else(|| {
                        Error::Corrupt("a boolean field is cut short".to_string())
                    })?;
                    fixed_pos += 1;
                    match byte {
                        0 => Value::Boolean(false),
                        1 => Value::Boolean(true),
                        other => {
                            return Err(Error::Corrupt(format!(
                                "a boolean field holds {other}, not 0 or 1"
                            )));
                        }
                    }
                }
                DataType::Integer => {
                    let end = fixed_pos + 8;
                    let field = bytes.get(fixed_pos..end).ok_or_else(|| {
                        Error::Corrupt("an integer field is cut short".to_string())
                    })?;
                    fixed_pos = end;
                    Value::Integer(i64::from_le_bytes(field.try_into().expect("8 bytes")))
                }
                DataType::Real => {
                    let end = fixed_pos + 8;
                    let field = bytes
.get(fixed_pos..end)
.ok_or_else(|| Error::Corrupt("a real field is cut short".to_string()))?;
                    fixed_pos = end;
                    Value::Real(f64::from_le_bytes(field.try_into().expect("8 bytes")))
                }
                DataType::Text => {
                    let entry = payload_end + variable_index * 4;
                    let offset = read_u16(bytes, entry)? as usize;
                    let length = read_u16(bytes, entry + 2)? as usize;
                    variable_index += 1;
                    let end = offset.checked_add(length).ok_or_else(|| {
                        Error::Corrupt("a text field overflows the page".to_string())
                    })?;
                    if offset < payload_start || end > payload_end {
                        return Err(Error::Corrupt(format!(
                            "a text field at {offset}..{end} lies outside the value bytes"
                        )));
                    }
                    let text = std::str::from_utf8(&bytes[offset..end]).map_err(|error| {
                        Error::Corrupt(format!("a text field is not UTF-8: {error}"))
                    })?;
                    Value::Text(text.to_string())
                }
            };
            values.push(value);
        }

        Ok(Tuple { values })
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
