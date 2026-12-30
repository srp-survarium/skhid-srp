//! What the lobby asks of the game, a variant a part, and the one place
//! that makes the game's call of it: a name and arguments of the types the
//! game's reader takes, which are `METHODS` of the host.
//!
//! All are notices but two. The game answers `kits::Action::Move` and
//! `chat::Action::Say` with whether it took them.
use super::{
    cards, chat, clan, dialogs, friends, inventory, invitations, kits, matchmaking, missions,
    notifications, player_info, players, range, results, rooms, shell, shop, skills, squad,
    top_bar, workshop,
};
use crate::Value;

/// A call of the game as it leaves the movie.
#[derive(Clone, PartialEq)]
pub(crate) struct Call {
    pub name: &'static str,
    pub args: Vec<Value>,
}

/// A room's PIN and a new room's text are arguments, so none is shown.
impl std::fmt::Debug for Call {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}({} arguments)", self.name, self.args.len())
    }
}

impl Call {
    pub fn new(name: &'static str, args: impl IntoIterator<Item = Value>) -> Self {
        Self {
            name,
            args: args.into_iter().collect(),
        }
    }

    pub fn bare(name: &'static str) -> Self {
        Self::new(name, [])
    }

    /// A request of ours to our server, by its address.
    pub fn ask(address: u32) -> Self {
        Self::rows(address, 1)
    }

    /// Rows from a place on. The game sends the count in one byte.
    pub fn rows(from: u32, count: u8) -> Self {
        Self::new("request_players_range", [from.into(), count.into()])
    }
}

/// An array of rows the game reads member by member.
pub(crate) fn rows<T, const N: usize>(
    items: &[T],
    row: impl Fn(&T) -> [(&'static str, u32); N],
) -> Value {
    let object = |item| {
        Value::Object(
            row(item)
                .map(|(name, number)| (name.to_owned(), number.into()))
                .into(),
        )
    };
    Value::List(items.iter().map(object).collect())
}

/// As many as the game takes in one call.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Few<T, const LEAST: usize, const MOST: usize>(Vec<T>);

impl<T, const LEAST: usize, const MOST: usize> Few<T, LEAST, MOST> {
    pub fn new(items: Vec<T>) -> Option<Self> {
        (LEAST..=MOST).contains(&items.len()).then_some(Self(items))
    }

    pub fn as_slice(&self) -> &[T] {
        &self.0
    }

    /// As many, made of these, or the first failure.
    pub fn try_map<U, E>(
        &self,
        make: impl FnMut(&T) -> Result<U, E>,
    ) -> Result<Few<U, LEAST, MOST>, E> {
        self.0.iter().map(make).collect::<Result<_, _>>().map(Few)
    }
}

impl<T, const MOST: usize> Few<T, 1, MOST> {
    pub fn one(item: T) -> Self {
        Self(vec![item])
    }
}

/// A sound of the interface, by the game's number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sound {
    Click = 0,
    Hover = 1,
    PlayPressed = 2,
    PlayReleased = 3,
    Type = 4,
    ChatLine = 5,
    Invitation = 6,
    Erase = 8,
    DrawerOut = 9,
    DrawerIn = 10,
    Dialog = 13,
    PerkMoved = 14,
    MatchFound = 15,
    SquadPanel = 16,
    MissionsPanel = 17,
    SignedIn = 18,
}

/// The pointer's shape, by the game's number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cursor {
    Arrow = 1,
    Button = 2,
    OpenHand = 3,
    Grab = 4,
    Rotate = 5,
    Text = 6,
    Move = 7,
    ResizeRight = 8,
    ResizeLeft = 9,
    Add = 10,
    Remove = 11,
    Wait = 12,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Action {
    Sound(Sound),
    Cursor(Cursor),
    Shell(shell::action::Action),
    TopBar(top_bar::action::Action),
    Matchmaking(matchmaking::action::Action),
    Dialogs(dialogs::action::Action),
    Notifications(notifications::action::Action),
    Invitations(invitations::action::Action),
    Results(results::action::Action),
    Missions(missions::action::Action),
    Players(players::action::Action),
    PlayerInfo(player_info::action::Action),
    Cards(cards::action::Action),
    Chat(chat::action::Action),
    Friends(friends::action::Action),
    Squad(squad::action::Action),
    Clan(clan::action::Action),
    Rooms(rooms::action::Action),
    Range(range::action::Action),
    Inventory(inventory::action::Action),
    Shop(shop::action::Action),
    Kits(kits::action::Action),
    Workshop(workshop::action::Action),
    Skills(skills::action::Action),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Sound(sound) => Call::new("sound_play", [(*sound as u32).into()]),
            Self::Cursor(cursor) => Call::new("set_mouse_cursor", [(*cursor as u32).into()]),
            Self::Shell(action) => action.call(),
            Self::TopBar(action) => action.call(),
            Self::Matchmaking(action) => action.call(),
            Self::Dialogs(action) => action.call(),
            Self::Notifications(action) => action.call(),
            Self::Invitations(action) => action.call(),
            Self::Results(action) => action.call(),
            Self::Missions(action) => action.call(),
            Self::Players(action) => action.call(),
            Self::PlayerInfo(action) => action.call(),
            Self::Cards(action) => action.call(),
            Self::Chat(action) => action.call(),
            Self::Friends(action) => action.call(),
            Self::Squad(action) => action.call(),
            Self::Clan(action) => action.call(),
            Self::Rooms(action) => action.call(),
            Self::Range(action) => action.call(),
            Self::Inventory(action) => action.call(),
            Self::Shop(action) => action.call(),
            Self::Kits(action) => action.call(),
            Self::Workshop(action) => action.call(),
            Self::Skills(action) => action.call(),
        }
    }
}

#[cfg(test)]
mod tests;
