//! What the rooms ask of the server. A request is the game's own for a page
//! of players, at a start in the rooms' range (`docs/notes/lobby.md`
//! 2.16.3). A new room is the text of the game's player search.
use super::super::action::Call;
use super::own::CardPlace;
use super::terms::{TeamSize, Version};
use std::fmt::{self, Write};
use ui_model::rooms::{FIRST, FORM, Key, MEMBERS, POOL, Pin, STATE};

const CHAT: u32 = FIRST + 30;
pub(super) const FRIENDS: u32 = FIRST + 40;
const VOTE: u32 = FIRST + 50;
const KICK: u32 = FIRST + 100;
const PIN: u32 = FIRST + 10_000;
const MOVE: u32 = FIRST + 20_000;

/// A member of the player's own room: its place, and a check of the list the
/// place is in, so that a member who came since is not meant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Seat(pub(super) u32);

impl Seat {
    pub fn code(self) -> u32 {
        self.0
    }
}

/// One request, by where its answer begins and the most rows it has.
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

    pub(super) fn kick(seat: Seat) -> Self {
        Self::one(KICK + seat.0)
    }

    pub(super) fn change_team(seat: Seat) -> Self {
        Self::one(MOVE + seat.0)
    }

    pub(super) fn start(self) -> u32 {
        self.start
    }
}

/// Who plays in a private room.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Crowd {
    Players(Pin),
    /// Without a PIN anyone may join.
    WithBots {
        pin: Option<Pin>,
        size: TeamSize,
        /// What its free-for-alls are played as, `None` for any.
        version: Option<Version>,
    },
}

/// A new private room, which the server reads as its `RoomCreate`.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct NewRoom {
    pub(super) crowd: Crowd,
    /// The maps chosen, by their index in the pool, up to 511.
    pub(super) maps: Vec<u16>,
}

/// Its PIN is not written out.
impl fmt::Debug for NewRoom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NewRoom({} maps)", self.maps.len())
    }
}

impl NewRoom {
    /// `S1C;<P or B><PIN>;<maps>`, and with bots `;<size>[;<version>]`. A map
    /// is a bit, four to a hex digit, the first the lowest.
    pub(super) fn text(&self) -> String {
        let mut digits = Vec::new();
        for map in &self.maps {
            let at = usize::from(map / 4);
            digits.resize(digits.len().max(at + 1), 0u32);
            digits[at] |= 1 << (map % 4);
        }
        let maps: String = digits
            .into_iter()
            .filter_map(|digit| char::from_digit(digit, 16))
            .collect();
        match self.crowd {
            Crowd::Players(pin) => format!("S1C;P{};{maps}", pin.digits()),
            Crowd::WithBots { pin, size, version } => {
                let pin = pin.map(Pin::digits).unwrap_or_default();
                let mut text = format!("S1C;B{pin};{maps};{}", size.get());
                if let Some(version) = version {
                    let _ = write!(text, ";{}", version.mode().number());
                }
                text
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Ask(Ask),
    Create(NewRoom),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Ask(ask) => Call::rows(ask.start, ask.count),
            Self::Create(room) => Call::new("find_players", [room.text().into()]),
        }
    }
}

#[cfg(test)]
pub(in super::super) mod tests {
    use super::super::super::{action::Action as LobbyAction, player_info::action as player};
    use super::super::message::tests::rows_of;
    use super::*;
    use crate::Value;

    /// Every request with the call it is, for the lobby's own table. The
    /// addresses are the constants of the server's `lobby/rooms.rs`.
    pub fn table() -> Vec<(LobbyAction, &'static str, Vec<Value>)> {
        let seat = Seat(43);
        let pin = |digits| Pin::parse(digits).unwrap();
        let bots = |pin, version| Crowd::WithBots {
            pin,
            size: TeamSize::new(8),
            version,
        };
        let asks = [
            (Ask::LIST, 0, 32u32),
            (Ask::STATE, 1, 1),
            (Ask::LAST_ROOM, 9, 1),
            (Ask::pool(1), 11, 255),
            (Ask::CHAT, 30, 1),
            (Ask::FRIENDS, 40, 1),
            (Ask::vote(CardPlace(7)), 57, 1),
            (Ask::kick(seat), 143, 1),
            (Ask::change_team(seat), 20_043, 1),
            (Ask::members(Key::new(13).unwrap()), 300_013, 1),
        ]
        .map(|(ask, offset, count)| {
            let args = vec![(2_060_000_000u32 + offset).into(), count.into()];
            (Action::Ask(ask), "request_players_range", args)
        });
        let maps = std::iter::once(0).chain(5..=16).collect();
        let creates = [
            (Crowd::Players(pin("1234")), maps, "S1C;P1234;1eff1"),
            (bots(Some(pin("0042")), None), vec![1], "S1C;B0042;2;8"),
            (
                bots(None, Version::of(20)),
                vec![0],
                &*rows_of("create")[0].line,
            ),
        ]
        .map(|(crowd, maps, text)| {
            let create = Action::Create(NewRoom { crowd, maps });
            (create, "find_players", vec![text.into()])
        });
        let mate = (
            LobbyAction::PlayerInfo(player::Action::RoomMate(seat)),
            "victory_screen_request_player_data",
            vec![0xFFFF_FF04u32.into(), 43u32.into()],
        );
        asks.into_iter()
            .chain(creates)
            .map(|(action, name, args)| (LobbyAction::Rooms(action), name, args))
            .chain([mate])
            .collect()
    }

    #[test]
    fn a_trace_of_a_request_holds_no_pin() {
        assert_eq!(format!("{:?}", Ask::one(PIN + 42)), "Ask(PIN)");
        assert_eq!(format!("{:?}", Ask::pool(1)), "Ask(11, 255)");
        let room = NewRoom {
            crowd: Crowd::Players(Pin::parse("0042").unwrap()),
            maps: vec![0],
        };
        let shown = format!("{:?}", Action::Create(room));
        assert_eq!(shown, "Create(NewRoom(1 maps))");
    }
}
