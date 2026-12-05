use byteorder::{LittleEndian, ReadBytesExt};
use rust_decimal::Decimal;
use std::{io::Cursor, str::FromStr, sync::Arc};
use time::{Date, Month, PrimitiveDateTime, Time};

use crate::{
    Value,
    dbf::field::{Field, FieldType},
    errors::Error::{self, FieldNotFound, Fieldvalue, NotSupported},
};

pub struct Record {
    pub(crate) number: u32,
    pub(crate) fields: Arc<[Field]>,
    pub(crate) data: Vec<u8>,
}

impl Record {
    pub fn get(&self, column: &str) -> Result<Value, Error> {
        let field = self
            .fields
            .iter()
            .find(|field| field.name().eq_ignore_ascii_case(column))
            .ok_or(FieldNotFound(column.to_string()))?;

        let start = field.offset as usize;
        let end = (field.offset + field.size()) as usize;

        let value = match field.field_type() {
            FieldType::Character => {
                if self.data[start..end].iter().all(|char| *char == 0x20) {
                    return Ok(Value::Null);
                }
                let text = to_text(&self.data[start..end])?;
                let text = text.trim_ascii_end();
                Value::Character(text.to_owned())
            }
            FieldType::Numeric { decimal } => {
                if self.data[start..end].iter().all(|char| *char == 0x20) {
                    return Ok(Value::Null);
                }
                let text = to_text(&self.data[start..end])?;
                let text = text.trim_ascii_start();

                let mut number = Decimal::from_str(text)
                    .map_err(|_| Fieldvalue(format!("invalid decimal value: {text}")))?;
                number.rescale(decimal as u32);

                Value::Numeric(number)
            }
            FieldType::Logical => {
                let byte = &self.data[start];
                match byte {
                    0x46 | 0x4e => Value::Logical(false),
                    0x54 | 0x59 => Value::Logical(true),
                    0x3f => Value::Null,
                    _ => return Err(Fieldvalue(format!("invalid logical: 0x{byte}"))),
                }
            }
            FieldType::Date => {
                if self.data[start..end].iter().all(|char| *char == 0x20) {
                    return Ok(Value::Null);
                }
                let text = to_text(&self.data[start..end])?;

                let year = text[0..4]
                    .parse::<i32>()
                    .map_err(|_| Fieldvalue(format!("invalid date {}", &text[0..4])))?;
                let month = text[4..6]
                    .parse::<u8>()
                    .ok()
                    .and_then(|month| Month::try_from(month).ok())
                    .ok_or(Fieldvalue(format!("invalid date {}", &text[4..6])))?;
                let day = text[6..8]
                    .parse::<u8>()
                    .map_err(|_| Fieldvalue(format!("invalid date: {}", &text[6..8])))?;
                let date = Date::from_calendar_date(year, month, day)
                    .map_err(|_| Fieldvalue(format!("invalid date: {text}")))?;

                Value::Date(date)
            }
            FieldType::Memo => return Err(NotSupported),
            // DBF4...
            FieldType::Float { .. } => {
                if self.data[start..end].iter().all(|char| *char == 0x20) {
                    return Ok(Value::Null);
                }

                let text = to_text(&self.data[start..end])?;
                let text = text.trim_ascii_start();
                let value = text
                    .parse::<f64>()
                    .map_err(|_| Fieldvalue(format!("invalid float: {text}")))?;

                Value::Float(value)
            }
            // VFP
            FieldType::Integer => {
                let mut cursor = Cursor::new(&self.data[start..end]);
                let value = cursor.read_i32::<LittleEndian>()?;

                Value::Integer(value)
            }
            FieldType::Currency => {
                let mut cursor = Cursor::new(&self.data[start..end]);

                let value = cursor.read_i64::<LittleEndian>()?;
                let value = Decimal::new(value, 4);

                Value::Currency(value)
            }
            FieldType::DateTime => {
                let mut cursor = Cursor::new(&self.data[start..end]);
                let days = cursor.read_u32::<LittleEndian>()?;
                let millis = cursor.read_u32::<LittleEndian>()?;

                if days == 0 && millis == 0 {
                    return Ok(Value::Null);
                }

                let date = Date::from_julian_day(days as i32)
                    .map_err(|_| Fieldvalue(format!("invalid days in gregorian: {days}")))?;

                let hour = (millis / 3_600_000) as u8;
                let min = ((millis % 3_600_000) / 60_000) as u8;
                let sec = ((millis % 60_000) / 1_000) as u8;
                let ms = (millis % 1_000) as u16;

                let time = Time::from_hms_milli(hour, min, sec, ms)
                    .map_err(|_| Fieldvalue(format!("invalid time: {hour}:{min}:{sec}:{ms}")))?;

                Value::DateTime(PrimitiveDateTime::new(date, time))
            }
            FieldType::Double { .. } => {
                let mut cursor = Cursor::new(&self.data[start..end]);
                let value = cursor.read_f64::<LittleEndian>()?;

                Value::Double(value)
            }
        };

        Ok(value)
    }

    pub fn is_deleted(&self) -> bool {
        self.data[0] == b'*'
    }
}

#[inline]
fn to_text(bytes: &[u8]) -> Result<&str, Error> {
    std::str::from_utf8(bytes).map_err(|_| Fieldvalue("invalid field value for text".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_field() -> anyhow::Result<()> {
        let mut descriptor = [0u8; 32];

        descriptor[..4].copy_from_slice(b"NAME");
        descriptor[11] = b'C';
        descriptor[16] = 10;

        let field = Field::new(&mut Cursor::new(descriptor), 1)?;

        let record = Record {
            number: 1,
            fields: Arc::from([field]),
            data: b" Alice     ".to_vec(),
        };

        assert!(matches!(
            record.get("NAME")?,
            Value::Character(name) if name == "Alice"
        ));

        assert!(!record.is_deleted());

        Ok(())
    }

    fn make_field(
        name: &str,
        kind: u8,
        size: u8,
        decimal: u8,
        offset: u16,
    ) -> anyhow::Result<Field> {
        let mut descriptor = [0u8; 32];

        descriptor[..name.len()].copy_from_slice(name.as_bytes());
        descriptor[11] = kind;
        descriptor[16] = size;
        descriptor[17] = decimal;

        Ok(Field::new(&mut Cursor::new(descriptor), offset)?)
    }

    #[test]
    fn multiple_fields() -> anyhow::Result<()> {
        let fields = Arc::from([
            make_field("NAME", b'C', 10, 0, 1)?,
            make_field("AGE", b'N', 3, 0, 11)?,
            make_field("PRICE", b'N', 8, 2, 14)?,
            make_field("ACTIVE", b'L', 1, 0, 22)?,
            make_field("ADDED", b'D', 8, 0, 23)?,
            make_field("WEIGHT", b'F', 10, 4, 31)?,
        ]);

        let record = Record {
            number: 1,
            fields,
            data: concat!(
                " ",
                "Alice     ",
                " 32",
                "  -12.50",
                "T",
                "20261205",
                "   12.3456",
            )
            .as_bytes()
            .to_vec(),
        };

        assert!(!record.is_deleted());

        assert!(matches!(
            record.get("NAME")?,
            Value::Character(v) if v == "Alice"
        ));

        assert!(matches!(
            record.get("AGE")?,
            Value::Numeric(v) if v == Decimal::new(32, 0)
        ));

        assert!(matches!(
            record.get("PRICE")?,
            Value::Numeric(v) if v == Decimal::new(-1250, 2)
        ));

        assert!(matches!(record.get("ACTIVE")?, Value::Logical(true)));

        assert!(matches!(
            record.get("ADDED")?,
            Value::Date(v) if v == Date::from_calendar_date(
                2026, Month::December, 5
            )?
        ));

        assert!(matches!(
            record.get("WEIGHT")?,
            Value::Float(v) if (v - 12.3456).abs() < 1e-10
        ));

        Ok(())
    }

    #[test]
    fn deleted_record_with_blank_fields() -> anyhow::Result<()> {
        let fields = Arc::from([
            make_field("NAME", b'C', 10, 0, 1)?,
            make_field("PRICE", b'N', 8, 2, 11)?,
            make_field("ACTIVE", b'L', 1, 0, 19)?,
            make_field("ADDED", b'D', 8, 0, 20)?,
            make_field("WEIGHT", b'F', 10, 4, 28)?,
        ]);

        let record = Record {
            number: 2,
            fields,
            data: concat!("*", "          ", "        ", "?", "        ", "          ",)
                .as_bytes()
                .to_vec(),
        };

        assert!(record.is_deleted());

        for column in ["NAME", "PRICE", "ACTIVE", "ADDED", "WEIGHT"] {
            assert!(
                matches!(record.get(column)?, Value::Null),
                "Expected null for {column}"
            );
        }

        Ok(())
    }

    #[test]
    fn invalid_field_values() -> anyhow::Result<()> {
        let fields = Arc::from([
            make_field("PRICE", b'N', 8, 2, 1)?,
            make_field("ACTIVE", b'L', 1, 0, 9)?,
            make_field("ADDED", b'D', 8, 0, 10)?,
            make_field("WEIGHT", b'F', 10, 4, 18)?,
        ]);

        let record = Record {
            number: 3,
            fields,
            data: concat!(" ", "     ABC", "X", "20260230", "       ABC",)
                .as_bytes()
                .to_vec(),
        };

        assert!(!record.is_deleted());

        for column in ["PRICE", "ACTIVE", "ADDED", "WEIGHT"] {
            assert!(
                matches!(record.get(column), Err(Fieldvalue(_))),
                "Expected invalid field value for {column}"
            );
        }

        assert!(matches!(record.get("UNKNOWN"), Err(FieldNotFound(_))));

        Ok(())
    }
}
