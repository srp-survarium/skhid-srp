//! What a link has for the game until the game takes it: its messages and the link's own news, in the
//! order they came. A host whose game may call back into the link while it is handed a message keeps
//! them here over the link's call and hands them on after it.
//!
//! One block of 256 KiB, written forwards and read forwards once a frame: a letter is a kind, an id
//! and a length, then its bytes.

use super::Closed;
use alloc::boxed::Box;
use alloc::vec;

/// The bytes a letter takes before its payload.
const HEAD: usize = 6;
/// What one datagram can bring at most: a split message made whole by its last part, or 252 messages
/// that share its 505 bytes; and the link's own news beside them.
const A_DATAGRAMS_WORTH: usize = 255 * 501 + 252 * HEAD + 505 + 4 * HEAD;

/// One thing for the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letter<'a> {
    /// The server's greeting came: the connection stands.
    Greeted,
    /// A message came before the greeting and was dropped.
    Refused(u8),
    Message { id: u8, payload: &'a [u8] },
    /// The link closed, not by the game's own leave.
    Closed(Closed),
}

pub struct Mail {
    bytes: Box<[u8]>,
    len: usize,
}

impl Mail {
    pub const CAPACITY: usize = 256 * 1024;

    pub fn new() -> Self {
        Self {
            bytes: vec![0; Self::CAPACITY].into_boxed_slice(),
            len: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Whether everything one more datagram can bring fits. A host reads no datagram without it: what
    /// does not fit here waits in the socket, and nothing is dropped.
    pub fn has_room(&self) -> bool {
        Self::CAPACITY - self.len >= A_DATAGRAMS_WORTH
    }

    /// Adds a letter. False: it did not fit, which a host that asks [`Mail::has_room`] before each
    /// datagram never sees.
    #[must_use]
    pub fn push(&mut self, letter: Letter<'_>) -> bool {
        let (kind, id, payload): (u8, u8, &[u8]) = match letter {
            Letter::Greeted => (0, 0, &[]),
            Letter::Refused(id) => (1, id, &[]),
            Letter::Message { id, payload } => (2, id, payload),
            Letter::Closed(why) => (
                3,
                match why {
                    Closed::Never => 0,
                    Closed::Timeout => 1,
                    Closed::Lost => 2,
                    Closed::Left => 3,
                    Closed::ByServer => 4,
                    Closed::Kicked => 5,
                },
                &[],
            ),
        };
        let end = self.len + HEAD + payload.len();
        if end > Self::CAPACITY {
            return false;
        }
        let head = &mut self.bytes[self.len..self.len + HEAD];
        head[0] = kind;
        head[1] = id;
        head[2..].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        self.bytes[self.len + HEAD..end].copy_from_slice(payload);
        self.len = end;
        true
    }

    /// The letters, the oldest first.
    pub fn letters(&self) -> impl Iterator<Item = Letter<'_>> {
        let mut at = 0;
        core::iter::from_fn(move || {
            let head = self.bytes[..self.len].get(at..at + HEAD)?;
            let len = u32::from_le_bytes([head[2], head[3], head[4], head[5]]) as usize;
            let payload = &self.bytes[at + HEAD..at + HEAD + len];
            at += HEAD + len;
            Some(match (head[0], head[1]) {
                (0, _) => Letter::Greeted,
                (1, id) => Letter::Refused(id),
                (2, id) => Letter::Message { id, payload },
                (_, why) => Letter::Closed(match why {
                    1 => Closed::Timeout,
                    2 => Closed::Lost,
                    3 => Closed::Left,
                    4 => Closed::ByServer,
                    5 => Closed::Kicked,
                    _ => Closed::Never,
                }),
            })
        })
    }
}

impl Default for Mail {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    #[test]
    fn letters_come_back_in_order_and_a_full_mail_says_so() {
        let mut mail = Mail::new();
        let whole = [7u8; 255 * 501];
        let letters = [
            Letter::Greeted,
            Letter::Message { id: 0xE3, payload: &[1, 2, 3, 4] },
            Letter::Refused(0xF3),
            Letter::Message { id: 0xE8, payload: &whole },
            Letter::Message { id: 0xF5, payload: &[] },
            Letter::Closed(Closed::Kicked),
        ];
        for letter in letters {
            assert!(mail.has_room());
            assert!(mail.push(letter));
        }
        assert_eq!(mail.letters().collect::<Vec<_>>(), letters);
        // A second whole message still fits; after it a datagram's worth does not.
        assert!(mail.push(letters[3]));
        assert!(!mail.has_room());
        assert!(mail.push(Letter::Greeted));
        assert!(!mail.push(letters[3]));
        assert_eq!(mail.letters().count(), 8);
        mail.clear();
        assert!(mail.is_empty() && mail.has_room() && mail.letters().next().is_none());
    }
}
