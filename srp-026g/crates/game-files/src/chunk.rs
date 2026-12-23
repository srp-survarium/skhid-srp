// SPDX-License-Identifier: GPL-3.0-or-later
//! The container of the game's geometry: chunks one after another, each `u32` kind, `u32` size, body.

use crate::fault::Fault;

/// The chunks of a file, or of a chunk's body. Ends with the error where one does not fit.
#[derive(Clone, Debug)]
pub struct Chunks<'bytes> {
    rest: &'bytes [u8],
    at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk<'bytes> {
    pub kind: u32,
    pub body: &'bytes [u8],
}

impl<'bytes> Chunks<'bytes> {
    pub fn of(bytes: &'bytes [u8]) -> Self {
        Self { rest: bytes, at: 0 }
    }
}

impl<'bytes> Iterator for Chunks<'bytes> {
    type Item = Result<Chunk<'bytes>, Fault>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let past_end = |length| Fault::PastEnd {
            offset: self.at as u64,
            length,
        };
        let (header, rest) = self.rest.split_at(self.rest.len().min(8));
        let Ok([a, b, c, d, e, f, g, h]) = <[u8; 8]>::try_from(header) else {
            self.rest = &[];
            return Some(Err(past_end(8)));
        };
        let size = u32::from_le_bytes([e, f, g, h]) as usize;
        let Some((body, rest)) = rest.split_at_checked(size) else {
            self.rest = &[];
            return Some(Err(past_end(size.saturating_add(8))));
        };
        self.rest = rest;
        self.at += 8 + size;
        Some(Ok(Chunk {
            kind: u32::from_le_bytes([a, b, c, d]),
            body,
        }))
    }
}

/// A chunk that is a `u32` count and as many elements of `N` bytes, and nothing after them.
pub fn elements<'bytes, const N: usize>(
    body: &'bytes [u8],
    what: &'static str,
) -> Result<&'bytes [[u8; N]], Fault> {
    let Some((count, body)) = body.split_first_chunk::<4>() else {
        return Err(Fault::PastEnd {
            offset: 0,
            length: 4,
        });
    };
    let wanted = u32::from_le_bytes(*count) as usize;
    let (elements, rest) = body.as_chunks::<N>();
    if elements.len() == wanted && rest.is_empty() {
        Ok(elements)
    } else {
        Err(Fault::Count {
            what,
            found: elements.len(),
            wanted,
        })
    }
}
