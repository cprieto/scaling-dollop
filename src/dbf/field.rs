use crate::SliceUntilTerminator;
use crate::errors::Error;
use crate::errors::Error::FileFormat;
use byteorder::ReadBytesExt;
use std::io::{Read, Seek, SeekFrom};

/// The field (column) type and its constraints
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldType {
    Character,
    Numeric { decimal: u8 },
    Float { decimal: u8 },
    Date,
    Logical,
    Memo,
    // Visual FoxPro
    Integer,
    Currency,
    DateTime,
    Double { decimal: u8 },
}

/// A field (column) defined in a given DBF table
pub struct Field {
    pub(crate) name: String,
    pub(crate) offset: u16,
    pub(crate) field_type: FieldType,
    pub(crate) length: u8,
}

impl Field {
    pub(crate) fn new<R: Read + Seek>(reader: &mut R, offset: u16) -> Result<Self, Error> {
        let mut name = [0u8; 11];
        reader.read_exact(&mut name)?;
        let name = name.until_terminator(&[0]);
        let name = String::from_utf8_lossy(name);
        let field_type = reader.read_u8()?;

        // What do we do with this?
        reader.seek(SeekFrom::Current(4))?;
        let length = reader.read_u8()?;
        let decimal = reader.read_u8()?;

        let field_type = match field_type {
            0x43 => FieldType::Character,
            0x42 => FieldType::Double { decimal },
            0x44 => FieldType::Date,
            0x46 => FieldType::Float { decimal },
            0x49 => FieldType::Integer,
            0x4c => FieldType::Logical,
            0x4d => FieldType::Memo,
            0x4e => FieldType::Numeric { decimal },
            0x59 => FieldType::Currency,
            0x54 => FieldType::DateTime,
            _ => return Err(FileFormat(format!("invalid field type: {field_type}"))),
        };

        // While Field info is 32 bytes, we don't have much
        // to read for now, it has more info like autoincrement,
        // indices, etc...

        Ok(Self {
            name: name.into_owned(),
            offset,
            field_type,
            length,
        })
    }

    /// Returns the name for this field (column)
    /// names are limited to 11 ASCII characters
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the field type for this field (column)
    pub fn field_type(&self) -> FieldType {
        self.field_type
    }

    pub fn size(&self) -> u16 {
        u16::from(self.length)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::dbf::field::{Field, FieldType};

    #[test]
    fn test_read_character_field() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x4e, 0x41, 0x4d, 0x45, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x43, 0x0b, 0x00,
            0x9a, 0x40, 0x14, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert_eq!(field.field_type, FieldType::Character);
        assert_eq!(field.length, 20);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "NAME");

        Ok(())
    }

    #[test]
    fn test_read_numeric() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x50, 0x52, 0x49, 0x43, 0x45, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4e, 0x1f, 0x00,
            0x9a, 0x40, 0x0a, 0x02, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Numeric { decimal } if decimal == 2));
        assert_eq!(field.length, 10);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "PRICE");

        Ok(())
    }

    #[test]
    fn test_read_numeric_without_decimals() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x51, 0x54, 0x59, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4e, 0x29, 0x00,
            0x9a, 0x40, 0x06, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Numeric { decimal } if decimal == 0));
        assert_eq!(field.length, 6);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "QTY");

        Ok(())
    }

    #[test]
    fn test_read_logical() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x41, 0x43, 0x54, 0x49, 0x56, 0x45, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4c, 0x2f, 0x00,
            0x9a, 0x40, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Logical));
        assert_eq!(field.length, 1);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "ACTIVE");

        Ok(())
    }

    #[test]
    fn test_read_date() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x41, 0x44, 0x44, 0x45, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x44, 0x30, 0x00,
            0x9a, 0x40, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Date));
        assert_eq!(field.length, 8);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "ADDED");

        Ok(())
    }

    #[test]
    fn test_read_memo() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x4e, 0x4f, 0x54, 0x45, 0x53, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4d, 0x17, 0x00,
            0x96, 0x40, 0x0a, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Memo));
        assert_eq!(field.length, 10);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "NOTES");

        Ok(())
    }

    #[test]
    fn test_read_float() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x57, 0x45, 0x49, 0x47, 0x48, 0x54, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46, 0xe5, 0x01,
            0x10, 0x19, 0x0a, 0x04, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Float { decimal } if decimal == 4));
        assert_eq!(field.length, 10);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "WEIGHT");

        Ok(())
    }

    #[test]
    fn test_read_visual_foxpro_memo() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x4d, 0x45, 0x4d, 0x4f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4d, 0x15, 0x00,
            0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Memo));
        assert_eq!(field.length, 4);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "MEMO");

        Ok(())
    }

    #[test]
    fn test_read_integer() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x49, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x49, 0x01, 0x00,
            0x00, 0x00, 0x04, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Integer));
        assert_eq!(field.length, 4);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "ID");

        Ok(())
    }

    #[test]
    fn test_read_currency() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x43, 0x4f, 0x53, 0x54, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x59, 0x23, 0x00,
            0x00, 0x00, 0x08, 0x04, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Currency));
        assert_eq!(field.length, 8);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "COST");

        Ok(())
    }

    #[test]
    fn test_read_double() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x4d, 0x41, 0x52, 0x47, 0x49, 0x4e, 0x00, 0x00, 0x00, 0x00, 0x00, 0x42, 0x3b, 0x00,
            0x00, 0x00, 0x08, 0x04, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::Double { decimal } if decimal == 4));
        assert_eq!(field.length, 8);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "MARGIN");

        Ok(())
    }

    #[test]
    fn test_read_datetime() -> anyhow::Result<()> {
        let bytes: &[u8] = &[
            0x55, 0x50, 0x44, 0x41, 0x54, 0x45, 0x44, 0x00, 0x00, 0x00, 0x00, 0x54, 0x4c, 0x00,
            0x00, 0x00, 0x08, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
        ];

        let mut reader = Cursor::new(bytes);
        let field = Field::new(&mut reader, 0)?;

        assert!(matches!(field.field_type(), FieldType::DateTime));
        assert_eq!(field.length, 8);
        assert_eq!(field.offset, 0);
        assert_eq!(field.name(), "UPDATED");

        Ok(())
    }
}
