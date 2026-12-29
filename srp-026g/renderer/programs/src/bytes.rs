//! Reading little-endian numbers and names out of one part of a file.

use thiserror::Error;

/// Which part of a program file a read fell into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum Part {
    #[error("the game's list of included files")]
    Includes,
    #[error("the container")]
    Container,
    #[error("the input signature")]
    Inputs,
    #[error("the output signature")]
    Outputs,
    #[error("the resource definitions")]
    Resources,
    #[error("the code")]
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("{part} has no {wanted} at byte {at}")]
pub struct Misread {
    pub part: Part,
    pub at: usize,
    pub wanted: Wanted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum Wanted {
    #[error("number")]
    Number,
    #[error("name")]
    Name,
    #[error("run of bytes")]
    Bytes,
}

/// The bytes of one part.
#[derive(Clone, Copy)]
pub struct Bytes<'f> {
    pub part: Part,
    pub all: &'f [u8],
}

impl<'f> Bytes<'f> {
    fn misread(self, at: usize, wanted: Wanted) -> Misread {
        Misread {
            part: self.part,
            at,
            wanted,
        }
    }

    pub fn u32(self, at: usize) -> Result<u32, Misread> {
        let bytes = self.all.get(at..).and_then(|rest| rest.first_chunk());
        bytes
            .map(|bytes| u32::from_le_bytes(*bytes))
            .ok_or(self.misread(at, Wanted::Number))
    }

    pub fn u16(self, at: usize) -> Result<u16, Misread> {
        let bytes = self.all.get(at..).and_then(|rest| rest.first_chunk());
        bytes
            .map(|bytes| u16::from_le_bytes(*bytes))
            .ok_or(self.misread(at, Wanted::Number))
    }

    /// An offset or a count, stored as 32 bits.
    pub fn size(self, at: usize) -> Result<usize, Misread> {
        self.u32(at).map(|n| n as usize)
    }

    /// The text at `at`, up to its zero.
    pub fn name(self, at: usize) -> Result<&'f str, Misread> {
        let text = self
            .all
            .get(at..)
            .and_then(|rest| rest.split(|b| *b == 0).next());
        text.and_then(|text| std::str::from_utf8(text).ok())
            .ok_or(self.misread(at, Wanted::Name))
    }

    pub fn run(self, at: usize, length: usize) -> Result<&'f [u8], Misread> {
        let run = at.checked_add(length).and_then(|end| self.all.get(at..end));
        run.ok_or(self.misread(at, Wanted::Bytes))
    }
}
