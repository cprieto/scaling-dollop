use std::io::{Read, Seek, SeekFrom};

use crate::errors::Error::{self, FileFormat};
use byteorder::{LittleEndian, ReadBytesExt};
use strum::{Display, FromRepr};
use time::{Date, Month};

#[derive(Debug, PartialEq, FromRepr, Display)]
#[repr(u8)]
pub(crate) enum DbfVersion {
    #[strum(to_string = "DBase file without memo")]
    Dbase = 0x03,
    #[strum(to_string = "DBase 3 file with memo")]
    Dbase3WithMemo = 0x83,
    #[strum(to_string = "DBase 4/5 file with memo")]
    Dbase4WithMemo = 0x8b,
    #[strum(to_string = "FoxPro file with memo")]
    FoxProWithMemo = 0xf5,
    #[strum(to_string = "Visual FoxPro without memo")]
    VisualFoxPro = 0x30,
}

#[cfg_attr(not(test), expect(dead_code))]
pub(crate) struct Header {
    pub(crate) version: DbfVersion,
    pub(crate) last_update: Date,
    pub(crate) num_records: u32,
    pub(crate) record_start: u16,
    pub(crate) record_length: u16,
}

impl Header {
    pub fn new<R: Read + Seek>(reader: &mut R) -> Result<Self, Error> {
        reader.seek(SeekFrom::Start(0))?;
        let version = reader.read_u8()?;
        let version = DbfVersion::from_repr(version)
            .ok_or(FileFormat(format!("invalid file version: {version}")))?;

        let year = reader.read_u8()?;
        let year = 1900 + (year as i32);

        let month = reader.read_u8()?;
        let month = Month::try_from(month)
            .map_err(|_| FileFormat(format!("invalid month in file header: {month}")))?;

        let day = reader.read_u8()?;

        let last_update = Date::from_calendar_date(year, month, day)
            .map_err(|_| FileFormat(format!("invalid date in header: {year}.{month}.{day}")))?;

        let num_records = reader.read_u32::<LittleEndian>()?;

        let record_start = reader.read_u16::<LittleEndian>()?;

        let record_length = reader.read_u16::<LittleEndian>()?;

        Ok(Self {
            version,
            last_update,
            num_records,
            record_start,
            record_length,
        })
    }
}
