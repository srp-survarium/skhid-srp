//! The rooms' requests: the game's own for a page of players, at a start in
//! the rooms' range (`docs/notes/lobby.md` 2.16.3).
use super::members::Place;
use super::own::{CardPlace, Serial};
use crate::Value;
use std::fmt;
use ui_model::rooms::{FIRST, FORM, Key, MEMBERS, POOL, STATE};

const CHAT: u32 = FIRST + 30;
pub(super) const FRIENDS: u32 = FIRST + 40;
const VOTE: u32 = FIRST + 50;
const KICK: u32 = FIRST + 100;
const PIN: u32 = FIRST + 10_000;
const MOVE: u32 = FIRST + 20_000;

/// One request: `request_players_range(start, count)`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ask {
    start: u32,
    count: u8,
}

/// A PIN's start is the PIN.
impl fmt::Debug for Ask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if (PIN..MOVE).contains(&self.start) {
            f.write_str("Ask(PIN)")
        } else {
            write!(f, "Ask({}, {})", self.start - FIRST, self.count)
        }
    }
}

impl Ask {
    /// 31 rooms, the most the server lists, and the head.
    pub(super) const LIST: Self = Self {
        start: FIRST,
        count: 32,
    };
    pub(super) const STATE: Self = Self::one(STATE);
    pub(super) const LAST_ROOM: Self = Self::one(FORM);
    /// The room's chat is up: its last lines, and its new ones from now on.
    pub(super) const CHAT: Self = Self::one(CHAT);
    pub(super) const FRIENDS: Self = Self::one(FRIENDS);

    /// The request at an address the request machine worked out.
    pub(super) const fn one(start: u32) -> Self {
        Self { start, count: 1 }
    }

    /// As many rows as an answer holds.
    pub(super) fn pool(page: u8) -> Self {
        Self {
            start: POOL + u32::from(page),
            count: 255,
        }
    }

    pub(super) fn members(key: Key) -> Self {
        Self::one(MEMBERS + key.get())
    }

    pub(super) fn vote(card: CardPlace) -> Self {
        Self::one(VOTE + u32::from(card.0))
    }

    pub(super) fn kick(serial: Serial, place: Place) -> Self {
        Self::one(KICK + serial.of(place))
    }

    pub(super) fn change_team(serial: Serial, place: Place) -> Self {
        Self::one(MOVE + serial.of(place))
    }

    pub(super) fn start(self) -> u32 {
        self.start
    }

    pub fn call(self) -> (&'static str, Vec<Value>) {
        let args = vec![self.start.into(), u32::from(self.count).into()];
        ("request_players_range", args)
    }
}

/// A room made in one request: `find_players`, whose text the server reads
/// (`RoomCreate`).
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Create(pub(super) String);

/// It holds the PIN.
impl fmt::Debug for Create {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Create")
    }
}

impl Create {
    pub fn call(&self) -> (&'static str, Vec<Value>) {
        ("find_players", vec![self.0.as_str().into()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_a_call_the_host_knows() {
        let (name, args) = Ask::LIST.call();
        assert_eq!(
            (name, &args[..]),
            ("request_players_range", &[FIRST.into(), 32u32.into()][..])
        );
        assert_eq!(Ask::vote(CardPlace(7)).start(), FIRST + 57);
        assert_eq!(format!("{:?}", Ask::one(PIN + 42)), "Ask(PIN)");
        assert_eq!(format!("{:?}", Ask::pool(1)), "Ask(11, 255)");
        assert_eq!(format!("{:?}", Create("S1C;P0042;1".to_owned())), "Create");
    }
}
