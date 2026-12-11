//! The replay a resync's world carries (match.md section 30): the others'
//! inputs and the roster changes after the world's time, after the world's
//! effects in the same 0xE8 state.
//!
//! The game reads a world from its front and stops after the effects
//! (`game_state_history_item::deserialize` 0x324D80 never looks at the
//! reader's end), so a game without patch 278 loads such a world as it is
//! and never sees the rest; srp sends one only to a game that says
//! [`crate::messages::CARRIED_REPLAY`] in its 0xD8. Patch 278 hands each
//! message to its own native handler before the load, as if it had come
//! just before the world: the input lists and events outlive the load (mode
//! 1), and the load's catch-up plays them. One message, so the world never
//! comes without its replay, and a copy of a relay sent before it that
//! comes after the load is a duplicate by time.
//!
//! ```text
//! "SRPR"          the magic
//! u16 count
//! count times:    u8 id (0xE9, 0xEA, 0xEB, 0xEC or 0xF3), its payload
//!                 (`messages::fixed_length`, as the message's own)
//! ```
//!
//! Each payload passes the dispatch's check of its message
//! ([`crate::messages::check`]); nothing follows the last.

use crate::messages::{self, id};
use crate::reader::Reader;
use crate::{Part, Reason, Refusal};

/// The tail's first bytes.
pub const MAGIC: [u8; 4] = *b"SRPR";
/// The magic and the count.
pub const HEADER: usize = 6;

/// A message a world carries: the ones a replay is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 0xE9.
    Entered,
    /// 0xEA: a game in play has the match's view its handler reads
    /// (0x27C776), as the separate replay's leaves always had.
    Left,
    /// 0xEB.
    Input,
    /// 0xEC.
    PreciseInput,
    /// 0xF3.
    ProfileInput,
}

impl Kind {
    pub const fn of(message: u8) -> Option<Kind> {
        match message {
            id::PLAYER_ENTERED => Some(Kind::Entered),
            id::PLAYER_LEFT => Some(Kind::Left),
            id::INPUT_RELAY => Some(Kind::Input),
            id::INPUT_RELAY_PRECISE => Some(Kind::PreciseInput),
            id::PROFILE_INPUT_RELAY => Some(Kind::ProfileInput),
            _ => None,
        }
    }

    /// Its message id.
    pub const fn id(self) -> u8 {
        match self {
            Kind::Entered => id::PLAYER_ENTERED,
            Kind::Left => id::PLAYER_LEFT,
            Kind::Input => id::INPUT_RELAY,
            Kind::PreciseInput => id::INPUT_RELAY_PRECISE,
            Kind::ProfileInput => id::PROFILE_INPUT_RELAY,
        }
    }
}

/// The game a world goes to, as its tail is checked: a world's replay is
/// only for a game that plays (srp never carries one in a first world: a
/// 0xEA's handler reads the local player, 0x27C776, which a game has only
/// once its world is loaded, and crashed on one, live 2026-10-14), and never
/// holds its own leave (the handler closes the match at once, 0x27C736).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receiver {
    /// No world loaded yet (no local player).
    FirstWorld,
    /// It plays; `local` is its own place (`network_client` +1F1C44h).
    Playing { local: u8 },
}

/// One carried message: its kind and its payload, checked as the dispatch
/// checks the message's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message<'a> {
    pub kind: Kind,
    pub payload: &'a [u8],
}

/// A checked tail. Its messages in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carried<'a> {
    entries: &'a [u8],
    count: u16,
}

impl<'a> Carried<'a> {
    /// `tail`, the bytes after a world's effects, `at` their offset in the
    /// state (for a refusal's), for the game `receiver`.
    pub fn parse(tail: &'a [u8], at: usize, receiver: Receiver) -> Result<Carried<'a>, Refusal> {
        let refuse = |offset: usize, reason| Refusal::new(Part::Message(id::SNAPSHOT), offset, reason);
        let short = |offset| {
            refuse(
                offset,
                Reason::MessageShort {
                    len: tail.len(),
                    least: HEADER,
                },
            )
        };
        let mut reader = Reader::new(tail, at);
        if reader.take(MAGIC.len()).map_err(|s| short(s.at))? != MAGIC {
            return Err(refuse(at, Reason::CarriedMagic));
        }
        let count = reader.u16().map_err(|s| short(s.at))?;
        let local = match receiver {
            Receiver::FirstWorld => return Err(refuse(at, Reason::CarriedInFirstWorld)),
            Receiver::Playing { local } => local,
        };
        let entries = reader.rest();
        for _ in 0..count {
            let start = reader.at();
            let message = reader.u8().map_err(|s| short(s.at))?;
            let kind = Kind::of(message).ok_or(refuse(start, Reason::CarriedMessage { id: message }))?;
            let len = messages::fixed_length(kind.id()).unwrap_or(0);
            let payload = reader.take(len).map_err(|s| short(s.at))?;
            messages::check(message, payload).map_err(|refusal| {
                Refusal::new(refusal.part, refusal.offset.saturating_add(start).saturating_add(1), refusal.reason)
            })?;
            if kind == Kind::Left && payload.get(1) == Some(&local) {
                return Err(refuse(start, Reason::CarriedOwnLeave));
            }
        }
        match reader.rest().len() {
            0 => Ok(Carried { entries, count }),
            len => Err(refuse(reader.at(), Reason::CarriedTrailing { len })),
        }
    }

    /// How many messages it carries.
    pub fn len(&self) -> usize {
        usize::from(self.count)
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Its messages, in the order they go to their handlers.
    pub fn messages(&self) -> impl Iterator<Item = Message<'a>> + '_ {
        let mut reader = Reader::new(self.entries, 0);
        (0..self.count).map_while(move |_| {
            let kind = Kind::of(reader.u8().ok()?)?;
            let payload = reader.take(messages::fixed_length(kind.id())?).ok()?;
            Some(Message { kind, payload })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    const PLAYING: Receiver = Receiver::Playing { local: 5 };

    fn tail(entries: &[(u8, &[u8])]) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend((entries.len() as u16).to_le_bytes());
        for (message, payload) in entries {
            out.push(*message);
            out.extend_from_slice(payload);
        }
        out
    }

    #[test]
    fn a_tail_gives_its_messages_in_order() {
        let input = [7, 3, 0, 0x3c, 0, 0x3c, 1, 0, 0, 0];
        let bytes = tail(&[(id::PLAYER_ENTERED, &[9, 4]), (id::INPUT_RELAY, &input)]);
        let carried = Carried::parse(&bytes, 100, PLAYING).unwrap();
        let got: Vec<_> = carried.messages().collect();
        assert_eq!(
            got,
            [
                Message { kind: Kind::Entered, payload: &[9, 4] },
                Message { kind: Kind::Input, payload: &input },
            ]
        );
    }

    #[test]
    fn a_tail_of_another_message_more_bytes_or_a_bad_place_is_refused() {
        assert_eq!(Carried::parse(b"SRPX\0\0", 0, PLAYING).unwrap_err().reason, Reason::CarriedMagic);
        let move_input = tail(&[(id::MOVE_INPUT, &[1, 2])]);
        assert_eq!(
            Carried::parse(&move_input, 0, PLAYING).unwrap_err().reason,
            Reason::CarriedMessage { id: id::MOVE_INPUT }
        );
        let mut more = tail(&[]);
        more.push(0);
        assert_eq!(Carried::parse(&more, 0, PLAYING).unwrap_err().reason, Reason::CarriedTrailing { len: 1 });
        let place = tail(&[(id::PLAYER_ENTERED, &[9, 20])]);
        assert_eq!(Carried::parse(&place, 0, PLAYING).unwrap_err().reason, Reason::PlacePast { place: 20 });
    }

    #[test]
    fn a_first_world_carries_nothing_and_no_game_its_own_leave() {
        let empty = tail(&[]);
        assert_eq!(
            Carried::parse(&empty, 0, Receiver::FirstWorld).unwrap_err().reason,
            Reason::CarriedInFirstWorld
        );
        let own = tail(&[(id::PLAYER_LEFT, &[9, 5])]);
        assert_eq!(Carried::parse(&own, 0, PLAYING).unwrap_err().reason, Reason::CarriedOwnLeave);
        let other = tail(&[(id::PLAYER_LEFT, &[9, 4])]);
        assert!(Carried::parse(&other, 0, PLAYING).is_ok());
    }
}
