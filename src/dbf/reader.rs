use crate::dbf::field::Field;
use crate::dbf::header::Header;
use crate::dbf::record::Record;
use crate::dbf::rows::Rows;
use crate::errors::Error;
use byteorder::ReadBytesExt;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;

/// A DBF table reader
/// used to get fields and rows from a DBF
pub struct DbfReader<R: Read + Seek> {
    reader: R,
    header: Header,
    fields: Arc<[Field]>,
}

const FIELD_START: u64 = 32;
const FIELD_SIZE: u64 = 32;

impl<R: Read + Seek> DbfReader<R> {
    /// Creates a DBF parser from a reader
    pub fn from_reader(mut reader: R) -> Result<Self, Error> {
        let header = Header::new(&mut reader)?;

        let mut fields = Vec::new();
        let mut loc = 0;
        let mut offset = 1;

        reader.seek(SeekFrom::Start(32))?;

        loop {
            let pos = FIELD_START + FIELD_SIZE * loc;
            reader.seek(SeekFrom::Start(pos))?;

            // maybe there are no more fields?
            let terminator = reader.read_u8()?;
            if terminator == 0x0d {
                break;
            }

            reader.seek(SeekFrom::Start(pos))?;
            let field = Field::new(&mut reader, offset)?;
            offset += field.size();
            fields.push(field);

            loc += 1;
        }

        Ok(Self {
            reader,
            header,
            fields: fields.into(),
        })
    }

    /// Fields defined in this DBF table
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// Returns a given record from the DBF file
    pub fn read_record(&mut self, number: u32) -> Result<Record, Error> {
        if number > self.header.num_records || number == 0 {
            return Err(Error::RecordNotFound(number));
        }

        let start_offset = u64::from(self.header.record_start);

        // in xBase records start at 1 not 0
        let pos = u64::from(number - 1);
        let offset = start_offset + u64::from(self.header.record_length) * pos;

        // time to go to the record we want
        if let Err(err) = self.reader.seek(SeekFrom::Start(offset)) {
            return Err(err.into());
        }

        let mut data = vec![0u8; self.header.record_length as usize];
        if let Err(err) = self.reader.read_exact(&mut data) {
            return Err(err.into());
        }

        Ok(Record {
            number,
            fields: self.fields.clone(),
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::dbf::header::DbfVersion;
    use crate::dbf::reader::DbfReader;
    use crate::errors::Error;
    use crate::{Value, sample_file};
    use anyhow::Context;
    use rust_decimal::Decimal;
    use time::{Date, Month};

    #[test]
    fn dbase3_is_not_y2k_ready() -> anyhow::Result<()> {
        let mut reader = sample_file("db3.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;

        // dbase3 thinks is 1900!
        assert_eq!(
            dbf.header.last_update,
            Date::from_calendar_date(1926, Month::February, 23)?
        );

        // same with FoxPro 1.0, 2.0 and even Visual FoxPro, they are broken :(
        let mut reader = sample_file("fox1.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(
            dbf.header.last_update,
            Date::from_calendar_date(1926, Month::February, 18)?
        );

        let mut reader = sample_file("fox2.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(
            dbf.header.last_update,
            Date::from_calendar_date(1926, Month::February, 22)?
        );

        let mut reader = sample_file("vfp.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(
            dbf.header.last_update,
            Date::from_calendar_date(1926, Month::February, 23)?
        );

        // But with DB4 and after we are clean!
        let mut reader = sample_file("db4.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(
            dbf.header.last_update,
            Date::from_calendar_date(2026, Month::February, 16)?
        );

        let mut reader = sample_file("db5.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(
            dbf.header.last_update,
            Date::from_calendar_date(2026, Month::February, 17)?
        );

        Ok(())
    }

    #[test]
    fn dbase_are_all_dbase3() -> anyhow::Result<()> {
        let mut reader = sample_file("db3.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(DbfVersion::Dbase, dbf.header.version);

        let mut reader = sample_file("db4.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(DbfVersion::Dbase, dbf.header.version);

        let mut reader = sample_file("db5.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(DbfVersion::Dbase, dbf.header.version);

        // same as FoxPro 1.0
        let mut reader = sample_file("fox1.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(DbfVersion::Dbase, dbf.header.version);

        // and FoxPro 2.0
        let mut reader = sample_file("fox2.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(DbfVersion::Dbase, dbf.header.version);

        Ok(())
    }

    #[test]
    fn vfp_is_its_own_type() -> anyhow::Result<()> {
        let mut reader = sample_file("vfp.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(DbfVersion::VisualFoxPro, dbf.header.version);

        Ok(())
    }

    #[test]
    fn vfp_type_includes_memo() -> anyhow::Result<()> {
        let mut reader = sample_file("vfpmemo.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;
        assert_eq!(DbfVersion::VisualFoxPro, dbf.header.version);

        Ok(())
    }

    #[test]
    fn other_header_properties() -> anyhow::Result<()> {
        let mut reader = sample_file("db3.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;

        assert_eq!(8, dbf.header.num_records);
        assert_eq!(0xC1, dbf.header.record_start);
        assert_eq!(0x2E, dbf.header.record_length);

        Ok(())
    }

    #[test]
    fn read_field_types() -> anyhow::Result<()> {
        let mut reader = sample_file("db3.dbf")?;
        let dbf = DbfReader::from_reader(&mut reader)?;

        let fields = dbf.fields();
        assert_eq!(5, fields.len());

        Ok(())
    }

    #[test]
    fn random_record_access() -> anyhow::Result<()> {
        let mut data = vec![0u8; 32];

        // DBF header
        data[0] = 0x03;
        data[1..4].copy_from_slice(&[126, 12, 6]);
        data[4..8].copy_from_slice(&3u32.to_le_bytes());
        data[8..10].copy_from_slice(&97u16.to_le_bytes());
        data[10..12].copy_from_slice(&14u16.to_le_bytes());

        // NAME C(10)
        let mut field = [0u8; 32];
        field[..4].copy_from_slice(b"NAME");
        field[11] = b'C';
        field[16] = 10;
        data.extend_from_slice(&field);

        // AGE N(3, 0)
        let mut field = [0u8; 32];
        field[..3].copy_from_slice(b"AGE");
        field[11] = b'N';
        field[16] = 3;
        data.extend_from_slice(&field);

        // Header terminator
        data.push(0x0d);

        // Records
        data.extend_from_slice(b" Alice      32");
        data.extend_from_slice(b"*Bob        45");
        data.extend_from_slice(b" Charlie    28");

        // End of file
        data.push(0x1a);

        assert_eq!(b" Alice      32".len(), 14);
        assert_eq!(b"*Bob        45".len(), 14);
        assert_eq!(b" Charlie    28".len(), 14);

        assert_eq!(data.len(), 97 + 3 * 14 + 1);

        let mut reader =
            DbfReader::from_reader(Cursor::new(data)).context("Constructing reader")?;

        let third = reader.read_record(3).context("Reading record 3")?;

        let first = reader.read_record(1).context("Reading record 1")?;

        let second = reader.read_record(2).context("Reading record 2")?;

        assert!(!first.is_deleted());
        assert!(second.is_deleted());
        assert!(!third.is_deleted());

        for (record, name, age) in [
            (first, "Alice", 32),
            (second, "Bob", 45),
            (third, "Charlie", 28),
        ] {
            assert!(matches!(
                record.get("NAME")?,
                Value::Character(v) if v == name
            ));

            assert!(matches!(
                record.get("AGE")?,
                Value::Numeric(v) if v == Decimal::new(age, 0)
            ));
        }

        assert!(matches!(
            reader.read_record(0),
            Err(Error::RecordNotFound(0))
        ));

        assert!(matches!(
            reader.read_record(4),
            Err(Error::RecordNotFound(4))
        ));

        Ok(())
    }
}
