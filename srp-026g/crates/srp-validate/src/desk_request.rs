//! Client-report kind 9: a player's request at the shooting range's weapon desk
//! (`shooting-range-desk.md`, 2.4): its number (each request of a connection one more, so a copy
//! resent until acked is told from the next request), then the build's bytes
//! (`range_desk::Build`). The match server checks it and makes the commit; nothing else reads it.

pub(crate) const SIZE: usize = 2 + range_desk::Build::BYTES;

/// A desk request as its carrier holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// The connection's request count, wrapping.
    pub number: u16,
    pub build: range_desk::Build,
}

impl Request {
    pub(crate) fn write(self, body: &mut [u8]) -> Option<usize> {
        let (number, build) = body.get_mut(..SIZE)?.split_first_chunk_mut::<2>()?;
        *number = self.number.to_le_bytes();
        build.copy_from_slice(&self.build.encode());
        Some(SIZE)
    }

    pub(crate) fn parse(body: &[u8]) -> Option<Request> {
        let body: &[u8; SIZE] = body.try_into().ok()?;
        let (number, build) = body.split_first_chunk::<2>()?;
        Some(Request { number: u16::from_le_bytes(*number), build: range_desk::Build::decode(build.try_into().ok()?)? })
    }
}
