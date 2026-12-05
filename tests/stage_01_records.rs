//! Stage 1: records. The public surface is pinned, then exercised: a typed row
//! encodes to bytes and decodes back, including nulls and variable-length text.

#![allow(clippy::type_complexity)]

mod common;

use minidb::types::{Column, DataType, Schema, Value};
use minidb::{Error, Result, Tuple};

#[test]
fn stage_01_records_surface_is_pinned() {
    let _: fn(Vec<Value>) -> Tuple = Tuple::new;
    let _: fn(&Tuple, &Schema) -> Result<Vec<u8>> = Tuple::encode;
    let _: fn(&Schema, &[u8]) -> Result<Tuple> = Tuple::decode;
    let _: fn(&Value) -> Option<DataType> = Value::data_type;
    let _: fn(&Value) -> bool = Value::is_null;
    let _: fn(DataType) -> Option<usize> = DataType::fixed_width;
    let _: fn(&str, DataType, bool) -> Column = Column::new;
    let _: fn(Vec<Column>) -> Schema = Schema::new;
    let _: fn(&Schema, &str) -> Option<usize> = Schema::column;
    let _: fn(&Schema) -> usize = Schema::len;
    let _: fn(&Schema) -> bool = Schema::is_empty;
}

fn schema() -> Schema {
    Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("active", DataType::Boolean, false),
        Column::new("score", DataType::Real, true),
        Column::new("name", DataType::Text, true),
        Column::new("note", DataType::Text, true),
    ])
}

#[test]
fn fixed_and_variable_values_round_trip() {
    let schema = schema();
    let tuple = Tuple::new(vec![
        Value::Integer(42),
        Value::Boolean(true),
        Value::Real(1.5),
        Value::Text("Ada".to_string()),
        Value::Text("".to_string()),
    ]);

    let bytes = tuple.encode(&schema).expect("encode a tuple");
    let decoded = Tuple::decode(&schema, &bytes).expect("decode the same bytes");
    assert_eq!(decoded, tuple);
    assert_eq!(bytes[0], 0, "no null bit is set");
}

#[test]
fn nulls_use_the_bitmap_and_keep_fixed_widths() {
    let schema = schema();
    let tuple = Tuple::new(vec![
        Value::Integer(-7),
        Value::Boolean(false),
        Value::Null,
        Value::Null,
        Value::Null,
    ]);

    let bytes = tuple.encode(&schema).expect("encode nulls");
    assert_eq!(bytes[0], 0b0001_1100, "the three nullable columns are null");
    assert_eq!(
        bytes.len(),
        1 + 8 + 1 + 8 + 2 * 4,
        "fixed widths stay, and each text column keeps its directory entry"
    );

    let decoded = Tuple::decode(&schema, &bytes).expect("decode nulls");
    assert_eq!(decoded, tuple);
}

#[test]
fn text_offsets_and_multibyte_values_survive() {
    let schema = Schema::new(vec![
        Column::new("first", DataType::Text, true),
        Column::new("second", DataType::Text, true),
    ]);
    let tuple = Tuple::new(vec![
        Value::Text("héllo".to_string()),
        Value::Text("".to_string()),
    ]);

    let bytes = tuple.encode(&schema).expect("encode text");
    // The directory is the last eight bytes: two (offset, length) pairs.
    let directory = &bytes[bytes.len() - 8..];
    let first_offset = u16::from_le_bytes(directory[0..2].try_into().unwrap()) as usize;
    let first_len = u16::from_le_bytes(directory[2..4].try_into().unwrap()) as usize;
    let second_len = u16::from_le_bytes(directory[6..8].try_into().unwrap()) as usize;
    assert_eq!(
        &bytes[first_offset..first_offset + first_len],
        "héllo".as_bytes()
    );
    assert_eq!(second_len, 0, "the empty string is not null");

    assert_eq!(Tuple::decode(&schema, &bytes).unwrap(), tuple);
}

#[test]
fn an_empty_schema_encodes_to_an_empty_row() {
    let schema = Schema::default();
    assert!(schema.is_empty());
    assert_eq!(schema.len(), 0);
    let tuple = Tuple::new(Vec::new());
    let bytes = tuple.encode(&schema).unwrap();
    assert!(bytes.is_empty());
    assert_eq!(Tuple::decode(&schema, &bytes).unwrap(), tuple);
}

#[test]
fn a_value_must_match_its_column_and_nullability() {
    let schema = Schema::new(vec![Column::new("id", DataType::Integer, false)]);
    let wrong_type = Tuple::new(vec![Value::Text("42".to_string())]);
    assert!(matches!(
        wrong_type.encode(&schema),
        Err(Error::TypeMismatch {.. })
    ));

    let null = Tuple::new(vec![Value::Null]);
    assert!(matches!(
        null.encode(&schema),
        Err(Error::TypeMismatch {.. })
    ));

    let wrong_arity = Tuple::new(vec![Value::Integer(1), Value::Integer(2)]);
    assert!(matches!(
        wrong_arity.encode(&schema),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn a_cut_or_inconsistent_row_is_corrupt_not_a_panic() {
    let schema = schema();
    assert!(matches!(
        Tuple::decode(&schema, &[]),
        Err(Error::Corrupt(_))
    ));

    let tuple = Tuple::new(vec![
        Value::Integer(1),
        Value::Boolean(true),
        Value::Real(2.0),
        Value::Text("a".to_string()),
        Value::Text("b".to_string()),
    ]);
    let mut bytes = tuple.encode(&schema).unwrap();
    let last = bytes.len() - 1;
    bytes[last] = 0xff;
    assert!(matches!(
        Tuple::decode(&schema, &bytes),
        Err(Error::Corrupt(_))
    ));
}

#[test]
fn types_schemas_and_errors_are_usable() {
    assert_eq!(Value::Boolean(true).data_type(), Some(DataType::Boolean));
    assert_eq!(Value::Integer(1).data_type(), Some(DataType::Integer));
    assert_eq!(Value::Real(1.0).data_type(), Some(DataType::Real));
    assert_eq!(Value::Text(String::new()).data_type(), Some(DataType::Text));
    assert_eq!(Value::Null.data_type(), None);
    assert!(Value::Null.is_null());
    assert!(!Value::Integer(0).is_null());

    assert_eq!(DataType::Boolean.fixed_width(), Some(1));
    assert_eq!(DataType::Integer.fixed_width(), Some(8));
    assert_eq!(DataType::Real.fixed_width(), Some(8));
    assert_eq!(DataType::Text.fixed_width(), None);

    let schema = Schema::new(vec![
        Column::new("id", DataType::Integer, false),
        Column::new("name", DataType::Text, true),
    ]);
    assert_eq!(schema.column("name"), Some(1));
    assert_eq!(schema.column("missing"), None);

    let message = Error::NotFound.to_string();
    assert!(message.contains("not found"));
    let io = std::io::Error::other("boom");
    assert!(matches!(Error::from(io), Error::Io(_)));
}
