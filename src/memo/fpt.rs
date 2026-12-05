use crate::errors::Error;
use crate::memo::MemoRead;
use byteorder::{BigEndian, ReadBytesExt};
use std::io::{Read, Seek, SeekFrom};

pub struct FptReader<R: Read + Seek> {
    reader: R,
    block_size: u32,
    next_block: u32,
}

impl<R: Read + Seek> FptReader<R> {
    pub fn from_reader(mut reader: R) -> Result<Self, Error> {
        let next_block = reader.read_u32::<BigEndian>()?;
        reader.seek(SeekFrom::Current(2))?;
        let block_size = reader.read_u16::<BigEndian>()? as u32;

        Ok(Self {
            reader,
            next_block,
            block_size,
        })
    }
}

// impl<R: Read + Seek> MemoRead for FptReader<R> {
//     fn read_memo(&mut self, index: u32) -> Result<Vec<u8>, Error> {
//         let position = (self.block_size as u64) * (index as u64);
//         self.reader.seek(SeekFrom::Start(position))?;
//
//         // for now we don't use record type, we will support different types later
//         let _record_type = self.reader.read_u32::<BigEndian>()?;
//         let record_length = self.reader.read_u32::<BigEndian>()? as u64;
//
//         let mut data = Vec::with_capacity(record_length as usize);
//
//         self.reader
//             .by_ref()
//             .take(record_length)
//             .read_to_end(&mut data)?;
//
//         Ok(data)
//     }
//
//     fn next_available_block(&self) -> u32 {
//         self.next_block
//     }
// }

// #[cfg(test)]
// mod tests {
//     use crate::memo::MemoRead;
//     use crate::memo::fpt::FptReader;
//     use crate::sample_file;
//
//     #[test]
//     fn test_fpt1_header() -> anyhow::Result<()> {
//         let mut file = sample_file("fox1memo.fpt")?;
//         let reader = FptReader::from_reader(&mut file)?;
//
//         assert_eq!(13, reader.next_available_block());
//         assert_eq!(64, reader.block_size);
//
//         Ok(())
//     }
//
//     #[test]
//     fn test_fpt2_header() -> anyhow::Result<()> {
//         let mut file = sample_file("fox2memo.fpt")?;
//         let reader = FptReader::from_reader(&mut file)?;
//
//         assert_eq!(13, reader.next_available_block());
//         assert_eq!(64, reader.block_size);
//
//         Ok(())
//     }
//
//     #[test]
//     fn test_fpt_vpf_header() -> anyhow::Result<()> {
//         let mut file = sample_file("vfpmemo.fpt")?;
//         let reader = FptReader::from_reader(&mut file)?;
//
//         assert_eq!(13, reader.next_available_block());
//         assert_eq!(64, reader.block_size);
//
//         Ok(())
//     }
// }
