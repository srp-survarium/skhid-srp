//! The missions that the rooms offer, on the lobby's wire (`docs/notes/rooms.md`): the movie asks for them and makes a
//! mission's room with the game's player search (`4E 06`, as the rooms' create), and chooses the difficulty of its room
//! with [`super::rooms::ROOM_LEVEL_BASE`]. A movie that asks nothing sees no mission.

use super::rooms::{LEVELS_MOST, ROOMS_VERSION, pin_of, row_name, rows_at};
use super::{ServerMessage, WireError, at_most};
use crate::v026g::dictionary::MapId;

/// The start of a mission ask's text: no player's name.
pub const ASK_TEXT: &str = "S1M;";
/// The place of the answer's first row ([`mission_list`]).
pub const ROOM_MISSIONS: u32 = super::rooms::ROOMS_FIRST + 60;

/// The place of the first row of whom the asker may invite ([`invitee_list`]).
pub const ROOM_INVITEE_ROWS: u32 = super::rooms::ROOMS_FIRST + 62;

/// Whom the asker may invite into its room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitee {
    pub account_id: u32,
    pub name: String,
    /// Invited by the asker a minute ago at the most.
    pub invited: bool,
}

/// `91` answering [`super::rooms::ROOM_INVITEES`] and [`MissionAsk::Invite`], `place = ROOM_INVITEE_ROWS + i`:
/// `S1;H;<count>`, then `H;<account>;<invited>;<name>` for each.
pub fn invitee_list(invitees: &[Invitee]) -> Result<ServerMessage, WireError> {
    let shown = invitees.iter().take(ROWS_MOST - 1);
    let mut rows = vec![format!("{ROOMS_VERSION};H;{}", shown.len())];
    rows.extend(shown.map(|each| format!("H;{};{};{}", each.account_id, u8::from(each.invited), row_name(&each.name))));
    rows_at(ROOM_INVITEE_ROWS, rows)
}

/// The rows the answer has at most.
const ROWS_MOST: usize = 255;
/// The bytes of a title's or story's piece: a row's name less its mark.
const PIECE: usize = super::limits::NAME - "T;".len();

/// What a mission ask says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MissionAsk {
    /// `S1M;L;<language>`: the missions offered, their words in `language` (the game's two letters).
    List { language: String },
    /// `S1M;N<pin or nothing>;<map>`: a room of the mission on `map`, behind `pin` or open. Answered with the state.
    Make { pin: Option<u16>, map: MapId },
    /// `S1M;I;<account>`: the asker invites `account` into its mission's room. Answered with whom it may invite
    /// ([`invitee_list`]).
    Invite { account: u32 },
}

/// A mission ask's text that is not one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadMissionAsk;

impl MissionAsk {
    /// A player search's text: `None` when it is one (no [`ASK_TEXT`] at its start).
    pub fn parse(text: &str) -> Option<Result<Self, BadMissionAsk>> {
        let rest = text.strip_prefix(ASK_TEXT)?;
        Some(Self::parse_fields(rest).ok_or(BadMissionAsk))
    }

    fn parse_fields(rest: &str) -> Option<Self> {
        let (what, rest) = rest.split_once(';')?;
        if what == "L" {
            let is_code = rest.len() == 2 && rest.bytes().all(|byte| byte.is_ascii_lowercase());
            return is_code.then(|| Self::List { language: rest.to_owned() });
        }
        if what == "I" {
            let digits = !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit());
            return digits.then(|| rest.parse().ok()).flatten().map(|account| Self::Invite { account });
        }
        let pin = pin_of(what.strip_prefix('N')?)?;
        let digits = !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit());
        let map = digits.then(|| rest.parse().ok()).flatten()?;
        Some(Self::Make { pin, map })
    }
}

/// A mission as a room's card shows it.
#[derive(Clone, Copy, Debug)]
pub struct MissionCard<'a> {
    pub map: MapId,
    /// The players it takes.
    pub least: u8,
    pub most: u8,
    /// Its time limit.
    pub minutes: u16,
    /// Its difficulties' names, in the order a room's level counts them: [`LEVELS_MOST`] at most.
    pub levels: &'a [String],
    pub title: &'a str,
    /// Its story.
    pub about: &'a str,
}

/// `91` answering [`MissionAsk::List`], `place = ROOM_MISSIONS + i`: `S1;Q;<pin needed>` (1: a mission's room needs a
/// PIN), then for each mission `M;<map>;<least>;<most>;<minutes>;<level>,<level>`, its title in `T;<piece>` rows and its
/// story in `A;<piece>` rows, the pieces to be put together as they are.
pub fn mission_list(pin_needed: bool, missions: &[MissionCard<'_>]) -> Result<ServerMessage, WireError> {
    let mut rows = vec![format!("{ROOMS_VERSION};Q;{}", u8::from(pin_needed))];
    for mission in missions {
        at_most("mission difficulties", mission.levels.len(), usize::from(LEVELS_MOST))?;
        rows.push(format!(
            "M;{};{};{};{};{}",
            mission.map.get(),
            mission.least,
            mission.most,
            mission.minutes,
            mission.levels.join(",")
        ));
        rows.extend(pieces(mission.title).map(|piece| format!("T;{piece}")));
        rows.extend(pieces(mission.about).map(|piece| format!("A;{piece}")));
    }
    at_most("mission rows", rows.len(), ROWS_MOST)?;
    rows_at(ROOM_MISSIONS, rows)
}

/// `text` in pieces of [`PIECE`] bytes at most, no character cut in two.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let mut left = text;
    std::iter::from_fn(move || {
        let end = left.floor_char_boundary(PIECE);
        let (piece, rest) = left.split_at(end);
        left = rest;
        (!piece.is_empty()).then_some(piece)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_is_read_whole_or_refused() {
        let ask = |text| MissionAsk::parse(text);
        assert_eq!(ask("S1M;L;uk"), Some(Ok(MissionAsk::List { language: "uk".to_owned() })));
        let made = |pin| Some(Ok(MissionAsk::Make { pin, map: MapId::new(117) }));
        assert_eq!(ask("S1M;N;117"), made(None));
        assert_eq!(ask("S1M;N0042;117"), made(Some(42)));
        assert_eq!(ask("S1M;I;9001"), Some(Ok(MissionAsk::Invite { account: 9001 })));
        for bad in ["S1M;", "S1M;L;u", "S1M;L;UK", "S1M;N42;117", "S1M;N;", "S1M;N;x", "S1M;X;117", "S1M;I;", "S1M;I;-1"] {
            assert_eq!(ask(bad), Some(Err(BadMissionAsk)), "{bad}");
        }
        assert_eq!(ask("Alice"), None);
    }

    /// A story of letters of two bytes is cut between them, and put together it is whole.
    #[test]
    fn a_long_story_goes_in_pieces_that_make_it_again() {
        let story = "щ".repeat(100);
        let cut: Vec<&str> = pieces(&story).collect();
        assert!(cut.iter().all(|piece| piece.len() <= PIECE), "{cut:?}");
        assert_eq!(cut.concat(), story);
        assert_eq!(cut.len(), 4);
    }
}
