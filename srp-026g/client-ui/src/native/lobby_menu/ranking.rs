//! `ranking_set_data` is a page of the Players window, and the way every
//! answer of our server to a request of ours reaches the movie: rows whose
//! first `place` is an address past any ranking. This is the one place that
//! says whose each address is.
use super::message::Message;
use super::players::message::{self as players, Favourite, Place};
use super::wire::{Fields, one, rows};
use super::{cards, inventory, kits, notifications, player_info, range, rooms, shop, workshop};
use crate::Value;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

/// A row of one of our answers: a line in place of the name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Row {
    pub place: u32,
    pub line: String,
}

impl Row {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            place: row.uint("place")?,
            line: row.text("nickname")?,
        })
    }

    #[cfg(test)]
    pub fn line(place: u32, line: &str) -> Self {
        Self {
            place,
            line: line.to_owned(),
        }
    }
}

/// Whose answer an address is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owner {
    /// A page of the ranking.
    Players,
    Rooms,
    Range,
    /// The loadouts and the skill builds.
    Loadouts,
    ItemNames,
    /// Names in the kits of the player asked next.
    KitNames,
    LoadoutNames,
    HideOwned,
    Faces,
    Mark,
    Rolls,
    /// The skills of the player asked next.
    PlayerSkills,
    Replay,
}

/// The server's `RESERVED_START`: no ranking is this long.
const RESERVED: u32 = 2_000_000_000;
pub(crate) const LOADOUTS: u32 = 2_090_000_000;
const ITEM_NAMES: u32 = 2_094_000_000;
const KIT_NAMES: u32 = ITEM_NAMES + 1;
const LOADOUT_NAMES: u32 = ITEM_NAMES + 2;
pub(crate) const HIDE_OWNED: u32 = 2_096_000_000;
pub(crate) const FACES: u32 = 2_097_000_000;
pub(crate) const MARK: u32 = 2_097_500_000;
pub(crate) const ROLLS: u32 = MARK + 1;
const PLAYER_SKILLS: u32 = 2_097_600_000;
pub(crate) const REPLAY: u32 = 2_200_000_000;

impl Owner {
    /// `None` for an address nobody answers at. The list of matches at
    /// 2,000,000,000, the joins at 2,100,000,000 and the matches against
    /// bots at 2,050,000,000 went with their windows.
    pub fn of(place: u32) -> Option<Self> {
        use ui_model::{range, rooms};
        Some(match place {
            1..RESERVED => Self::Players,
            rooms::FIRST..=rooms::LAST => Self::Rooms,
            range::PAGE => Self::Range,
            LOADOUTS => Self::Loadouts,
            ITEM_NAMES => Self::ItemNames,
            KIT_NAMES => Self::KitNames,
            LOADOUT_NAMES => Self::LoadoutNames,
            HIDE_OWNED => Self::HideOwned,
            FACES => Self::Faces,
            MARK => Self::Mark,
            ROLLS => Self::Rolls,
            PLAYER_SKILLS => Self::PlayerSkills,
            REPLAY => Self::Replay,
            _ => return None,
        })
    }
}

fn player(row: &Fields<'_>) -> Reply<players::Player> {
    Ok(players::Player {
        place: Place(NonZeroU32::new(row.uint("place")?).ok_or(Fault::Argument)?),
        name: row.text("nickname")?,
        favourite: Favourite::read(row)?,
    })
}

/// The rows to the part that reads them, by the first row's address.
pub(crate) fn route(args: &[Value]) -> Reply<Message> {
    let value = one(args)?;
    let all = rows(value, Row::read)?;
    let Some((first, rest)) = all.split_first() else {
        return Ok(Message::Players(players::Message::Page(Vec::new())));
    };
    // An answer of one row has no other.
    let alone = || match rest {
        [] => Ok(first.line.as_str()),
        _ => Err(Fault::Argument),
    };
    let head = &first.line;
    match Owner::of(first.place).ok_or(Fault::Argument)? {
        Owner::Players => rows(value, player)
            .map(players::Message::Page)
            .map(Message::Players),
        Owner::Rooms => {
            rooms::message::Message::answer(first.place, head, rest).map(Message::Rooms)
        }
        Owner::Range => range::message::Message::answer(alone()?).map(Message::Range),
        Owner::Loadouts => kits::loadouts::Loadouts::answer(head, rest)
            .map(|list| kits::message::Message::Loadouts(Box::new(list)))
            .map(Message::Kits),
        Owner::ItemNames => inventory::message::Message::names(head, rest).map(Message::Inventory),
        Owner::KitNames => {
            player_info::message::Message::names(head, rest).map(Message::PlayerInfo)
        }
        Owner::LoadoutNames => kits::message::Message::loadout_names(head, rest).map(Message::Kits),
        Owner::HideOwned => shop::message::Message::hide_owned(alone()?).map(Message::Shop),
        Owner::Faces => cards::message::Message::answer(alone()?).map(Message::Cards),
        Owner::Mark => kits::message::Message::mark(alone()?).map(Message::Kits),
        Owner::Rolls => workshop::message::Message::rolls(&all).map(Message::Workshop),
        Owner::PlayerSkills => {
            player_info::message::Message::skills(head, rest).map(Message::PlayerInfo)
        }
        Owner::Replay => {
            notifications::message::Message::replay(alone()?).map(Message::Notifications)
        }
    }
}
