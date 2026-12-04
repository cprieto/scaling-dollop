use rust_decimal::Decimal;

/// A value contained in a field for a row
#[derive(PartialEq, Debug)]
pub enum Value {
    Character(String),
    Numeric(Decimal),
    Float(f64),
    Date(time::Date),
    Logical(bool),
    Memo(String),
    Integer(i32),
    Currency(Decimal),
    DateTime(time::PrimitiveDateTime),
    Double(f64),
    Null,
}