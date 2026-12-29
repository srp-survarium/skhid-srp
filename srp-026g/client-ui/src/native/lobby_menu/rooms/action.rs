use super::super::action::Call;
use std::fmt::Write;
use ui_model::rooms::{FIRST, FORM, Key, MEMBERS, POOL, Pin, STATE};

/// Members a room can have.
const SEATS: u8 = 20;

/// A member of the player's own room, by the place in the list. The list's
/// serial goes along, so that a member who came since is not meant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Seat {
    place: u8,
    serial: u32,
}

impl Seat {
    pub fn new(place: u8, serial: u32) -> Option<Self> {
        (place < SEATS).then_some(Self { place, serial })
    }

    pub fn code(self) -> u32 {
        u32::from(self.place) + u32::from(SEATS) * (self.serial % 495)
    }
}

/// A card of the vote for the next map.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Card(u8);

impl Card {
    pub fn new(index: u8) -> Option<Self> {
        (index < 8).then_some(Self(index))
    }
}

/// A page of the maps a room may play.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PoolPage(u8);

impl PoolPage {
    pub fn new(page: u8) -> Option<Self> {
        (page < 20).then_some(Self(page))
    }
}

/// An address a step of `ui_model::rooms::Requests` sends to. It may hold
/// a PIN, so it is not shown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Address(u32);

impl std::fmt::Debug for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Address")
    }
}

/// Who plays in a private room.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Crowd {
    Players(Pin),
    /// Without a PIN anyone may join.
    WithBots {
        pin: Option<Pin>,
        /// Of a team, players and bots.
        size: u8,
        /// The one version of the free-for-all to be played, if not any.
        version: Option<u8>,
    },
}

/// A new private room.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct NewRoom {
    pub crowd: Crowd,
    /// The maps chosen, by their index in the pool, up to 511.
    pub maps: Vec<u16>,
}

impl std::fmt::Debug for NewRoom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NewRoom({} maps)", self.maps.len())
    }
}

impl NewRoom {
    /// `S1C;<P or B><PIN>;<maps>[;<size>[;<version>]]`, the maps as bits,
    /// four to a hex digit, the first lowest.
    fn text(&self) -> String {
        let mut digits = Vec::new();
        for map in &self.maps {
            let at = usize::from(map / 4);
            if digits.len() <= at {
                digits.resize(at + 1, 0u32);
            }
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
                let mut text = format!("S1C;B{pin};{maps};{size}");
                if let Some(version) = version {
                    let _ = write!(text, ";{version}");
                }
                text
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    AskList,
    AskState,
    /// The settings of the last room made.
    AskForm,
    AskPool(PoolPage),
    AskMembers(Key),
    AskFriendRooms,
    /// The room's chat is up: its last lines, and the new ones.
    ListenToChat,
    Vote(Card),
    Remove(Seat),
    MoveToOtherTeam(Seat),
    /// What `Requests::dispatch` answered with `Send`: join, play, leave,
    /// start, the PIN, whether a loadout is offered.
    Step(Address),
    Create(NewRoom),
}

impl Action {
    /// The step of the requests' machine as an action, `None` for one that
    /// asks nothing of the game. A `Create` carries the form with it.
    pub fn step(step: ui_model::rooms::Action) -> Option<Self> {
        match step {
            ui_model::rooms::Action::Send(address) => Some(Self::Step(Address(address))),
            _ => None,
        }
    }

    pub fn call(&self) -> Call {
        match self {
            // The header and the 31 rooms the server lists.
            Self::AskList => Call::rows(FIRST, 32),
            Self::AskState => Call::ask(STATE),
            Self::AskForm => Call::ask(FORM),
            Self::AskPool(page) => Call::rows(POOL + u32::from(page.0), 255),
            Self::AskMembers(room) => Call::ask(MEMBERS + room.get()),
            Self::AskFriendRooms => Call::ask(FIRST + 40),
            Self::ListenToChat => Call::ask(FIRST + 30),
            Self::Vote(card) => Call::ask(FIRST + 50 + u32::from(card.0)),
            Self::Remove(seat) => Call::ask(FIRST + 100 + seat.code()),
            Self::MoveToOtherTeam(seat) => Call::ask(FIRST + 20_000 + seat.code()),
            Self::Step(address) => Call::ask(address.0),
            Self::Create(room) => Call::new("find_players", [room.text().into()]),
        }
    }
}
