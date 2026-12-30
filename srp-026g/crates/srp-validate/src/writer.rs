//! A bounds-checked cursor that writes little-endian bytes: [`Reader`](crate::reader::Reader)'s
//! mirror. Each view's writer stands beside its reader and writes through this, so a record's
//! layout is said in one module.

use crate::Finite;

/// The room ended: at `at` (an offset of the part being written) `wanted` more bytes were needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoRoom {
    pub at: usize,
    pub wanted: usize,
}

/// A cursor over the room a part of a world is written into.
#[derive(Debug)]
pub struct Writer<'a> {
    bytes: &'a mut [u8],
    at: usize,
}

impl<'a> Writer<'a> {
    pub fn new(bytes: &'a mut [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    /// How many bytes were written.
    pub fn at(&self) -> usize {
        self.at
    }

    /// The bytes written so far.
    pub fn written(&self) -> &[u8] {
        self.bytes.get(..self.at).unwrap_or_default()
    }

    pub fn bytes(&mut self, bytes: &[u8]) -> Result<(), NoRoom> {
        let short = NoRoom { at: self.at, wanted: bytes.len() };
        let end = self.at.checked_add(bytes.len()).ok_or(short)?;
        self.bytes.get_mut(self.at..end).ok_or(short)?.copy_from_slice(bytes);
        self.at = end;
        Ok(())
    }

    pub fn u8(&mut self, value: u8) -> Result<(), NoRoom> {
        self.bytes(&[value])
    }

    pub fn u16(&mut self, value: u16) -> Result<(), NoRoom> {
        self.bytes(&value.to_le_bytes())
    }

    pub fn u32(&mut self, value: u32) -> Result<(), NoRoom> {
        self.bytes(&value.to_le_bytes())
    }

    /// An f32 by its bits: what the game's writer copies.
    pub fn f32(&mut self, value: f32) -> Result<(), NoRoom> {
        self.u32(value.to_bits())
    }

    pub fn f32s(&mut self, values: &[f32]) -> Result<(), NoRoom> {
        values.iter().try_for_each(|value| self.f32(*value))
    }

    pub fn finite(&mut self, value: Finite) -> Result<(), NoRoom> {
        self.u32(value.bits())
    }

    /// A bool as the game's writer puts it, 0x00 or 0xFF (0x80FA0).
    pub fn bool(&mut self, value: bool) -> Result<(), NoRoom> {
        self.u8(if value { 0xFF } else { 0x00 })
    }

    /// A byte that is 0xFF for none (`value` is never 0xFF itself: its type bounds it).
    pub fn u8_or_none(&mut self, value: Option<u8>) -> Result<(), NoRoom> {
        self.u8(value.unwrap_or(u8::MAX))
    }

    /// A u32 that is 0xFFFFFFFF for none.
    pub fn u32_or_none(&mut self, value: Option<u32>) -> Result<(), NoRoom> {
        self.u32(value.unwrap_or(u32::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Reader;

    #[test]
    fn what_is_written_reads_back() {
        let mut room = [0u8; 12];
        let mut writer = Writer::new(&mut room);
        writer.u32(0x0403_0201).unwrap();
        writer.bool(true).unwrap();
        writer.u16(7).unwrap();
        writer.f32(1.5).unwrap();
        assert_eq!(writer.at(), 11);
        assert_eq!(writer.u16(1), Err(NoRoom { at: 11, wanted: 2 }));
        let mut reader = Reader::new(writer.written(), 0);
        assert_eq!(reader.u32(), Ok(0x0403_0201));
        assert_eq!(reader.bool(), Ok(Some(true)));
        assert_eq!(reader.u16(), Ok(7));
        assert_eq!(reader.f32_bits(), Ok(1.5f32.to_bits()));
    }
}
