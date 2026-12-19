//! The shooting range's ask and answers on the lobby's wire (`docs/notes/shooting-range.md`).
//!
//! - **The ask**: the game's player search, `4E 06` (Flash `find_players`, as a private room's
//!   create in one request, [`super::rooms::RoomCreate`]), whose text starts [`ASK_TEXT`]. ASCII,
//!   every field a decimal number, 0 "none" ([`RangeAsk::parse`]):
//!
//!   ```text
//!   SR1;<weapon dict>;<owned item>                                                  the account's own weapon, as it is
//!   SR1;<weapon dict>;<owned item>;<scope>;<muzzle>;<grip>;<second sight>;<side>;<ammo>;<parts>
//!   ```
//!
//!   `<parts>` is part dict ids joined by `,` (may be empty). A text starting [`ASK_TEXT`] is never
//!   a player search.
//! - **The answers**: the movie polls `3B 00 <RANGE_START> 01` once a second, as the replay button
//!   does; each poll gets one `91` row at [`RANGE_START`] ([`range_answer`]): `R1;none`,
//!   `R1;prepare`, `R1;starting` or `R1;no;<code>` ([`RangeCode`]).
//! - **The link**: just before the first `R1;prepare`, a `9E` with show off and the text
//!   `range <32 lower-case hex digits>` ([`link_text`]), as a replay's link is sent.

use super::push::elo_rows;
use super::{Ranked, ServerMessage, WireError};

/// The start of the ask's text: no player's name.
pub const ASK_TEXT: &str = "SR1;";

/// The `start` of a `3B` that polls for the asker's shooting range answer. srp's own
/// ([`super::RESERVED_START`]); apart from every other reserved start.
pub const RANGE_START: u32 = 2_099_000_000;

/// The first field of every answer's row (the replay answer's rows start so too, at their own
/// start, [`super::REPLAY_START`]).
pub const ANSWER_VERSION: &str = "R1";

/// The most bytes of the ask (`4E 06`'s text, as the movie sends it).
pub const ASK_MAX: usize = 255;

/// The most parts an ask may name (the slots a gun has for parts, `dictionary::BodySlot`).
pub const MAX_PARTS: usize = 7;

/// Why the range is refused or failed: `R1;no;<code>`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeCode {
    /// The ask is none (an id that does not exist, does not fit, or is not offered).
    BadAsk = 2,
    /// In a match, a room, a queue, a clan wait, a squad with others, or at the range already.
    Busy = 3,
    /// The game is too old for the range.
    OldGame = 4,
    /// The local host did not start (the updater said so).
    HostFailed = 5,
    /// The server has no range map.
    NoMap = 6,
    /// No "ready" in time.
    TimedOut = 7,
    /// The range is switched off on this server.
    Off = 8,
}

/// The second sight's side, as the workshop's panel has it: 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskSide {
    Left,
    Right,
}

/// A sandbox build: the modules, the ammunition and the parts asked for (dict ids).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskBuild {
    pub scope: Option<u16>,
    pub muzzle: Option<u16>,
    pub grip: Option<u16>,
    pub second_sight: Option<(u16, AskSide)>,
    /// None: the weapon's usual one.
    pub ammo: Option<u16>,
    /// At most [`MAX_PARTS`], each once.
    pub parts: Vec<u16>,
}

/// Which gun the range is asked with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskGun {
    /// The account's own weapon (its inventory item), as it is: the short form.
    Owned { item: u32 },
    /// A sandbox build, on the account's own weapon (its camouflage, decals and rolled
    /// modifications kept) or on a stock one (`item` none).
    Build { item: Option<u32>, build: AskBuild },
}

/// The ask, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeAsk {
    /// The weapon's dict id, never 0.
    pub weapon: u16,
    pub gun: AskGun,
}

/// A text that starts [`ASK_TEXT`] and is no ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadAsk;

impl RangeAsk {
    /// A player search's text: `None` when it is one (no [`ASK_TEXT`] at its start).
    pub fn parse(text: &str) -> Option<Result<Self, BadAsk>> {
        let rest = text.strip_prefix(ASK_TEXT)?;
        if text.len() > ASK_MAX || !text.is_ascii() {
            return Some(Err(BadAsk));
        }
        Some(Self::parse_fields(rest).ok_or(BadAsk))
    }

    fn parse_fields(rest: &str) -> Option<Self> {
        let fields: Vec<&str> = rest.split(';').collect();
        let weapon = u16::try_from(number(fields.first()?)?).ok().filter(|&id| id != 0)?;
        let item = number(fields.get(1)?)?;
        let gun = match fields.len() {
            2 => AskGun::Owned { item: (item != 0).then_some(item)? },
            9 => {
                let id = |at: usize| -> Option<Option<u16>> {
                    let id = u16::try_from(number(fields.get(at)?)?).ok()?;
                    Some((id != 0).then_some(id))
                };
                let (scope, muzzle, grip, second) = (id(2)?, id(3)?, id(4)?, id(5)?);
                let side = match (number(fields.get(6)?)?, second) {
                    (0, _) => AskSide::Left,
                    (1, Some(_)) => AskSide::Right,
                    _ => return None,
                };
                let ammo = id(7)?;
                let parts_text = fields.get(8)?;
                let mut parts = Vec::new();
                if !parts_text.is_empty() {
                    for part in parts_text.split(',') {
                        let part = u16::try_from(number(part)?).ok().filter(|&id| id != 0)?;
                        if parts.contains(&part) || parts.len() == MAX_PARTS {
                            return None;
                        }
                        parts.push(part);
                    }
                }
                AskGun::Build {
                    item: (item != 0).then_some(item),
                    build: AskBuild {
                        scope,
                        muzzle,
                        grip,
                        second_sight: second.map(|second| (second, side)),
                        ammo,
                        parts,
                    },
                }
            }
            _ => return None,
        };
        Some(Self { weapon, gun })
    }
}

/// A field: decimal digits only (no sign, no space), at most ten, a u32.
fn number(field: &str) -> Option<u32> {
    if field.is_empty() || field.len() > 10 || !field.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    field.parse().ok()
}

/// What a poll is answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeAnswer {
    /// No ask from this player.
    None,
    /// Accepted; the local host is being started.
    Prepare,
    /// The match is ready; `85` and `82` follow (or came).
    Starting,
    /// Refused or failed.
    No(RangeCode),
}

impl RangeAnswer {
    /// The row's name.
    pub fn row(self) -> String {
        match self {
            Self::None => format!("{ANSWER_VERSION};none"),
            Self::Prepare => format!("{ANSWER_VERSION};prepare"),
            Self::Starting => format!("{ANSWER_VERSION};starting"),
            Self::No(code) => format!("{ANSWER_VERSION};no;{}", code as u8),
        }
    }
}

/// `91` as the answer to a poll (`3B 00 <RANGE_START> <count>`): one row at [`RANGE_START`], both
/// numbers 0. **srp's own**.
pub fn range_answer(answer: RangeAnswer) -> Result<ServerMessage, WireError> {
    let row = Ranked {
        name: answer.row(),
        favourite: None,
    };
    elo_rows(&[(RANGE_START, &row)])
}

/// The link's text (`9E`, shown off): `range <token>`, the token 32 lower-case hex digits.
pub fn link_text(token: &str) -> String {
    format!("range {token}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare() -> AskBuild {
        AskBuild { scope: None, muzzle: None, grip: None, second_sight: None, ammo: None, parts: Vec::new() }
    }

    #[test]
    fn both_forms_are_read_and_a_bad_text_is_refused() {
        assert_eq!(
            RangeAsk::parse("SR1;106;42"),
            Some(Ok(RangeAsk { weapon: 106, gun: AskGun::Owned { item: 42 } }))
        );
        assert_eq!(
            RangeAsk::parse("SR1;106;0;69;0;12;300;1;90;2682,2683"),
            Some(Ok(RangeAsk {
                weapon: 106,
                gun: AskGun::Build {
                    item: None,
                    build: AskBuild {
                        scope: Some(69),
                        muzzle: None,
                        grip: Some(12),
                        second_sight: Some((300, AskSide::Right)),
                        ammo: Some(90),
                        parts: vec![2682, 2683],
                    },
                },
            }))
        );
        assert_eq!(
            RangeAsk::parse("SR1;106;42;0;0;0;0;0;0;"),
            Some(Ok(RangeAsk { weapon: 106, gun: AskGun::Build { item: Some(42), build: bare() } }))
        );
        // A player search is one.
        assert_eq!(RangeAsk::parse("SR"), None);
        assert_eq!(RangeAsk::parse("Bob"), None);
        assert_eq!(RangeAsk::parse("S1C;P1234;1"), None);
        for bad in [
            "SR1;",
            "SR1;106",
            "SR1;0;42",
            "SR1;106;0",
            "SR1;106;-1",
            "SR1;106; 42",
            "SR1;106;+42",
            "SR1;65536;42",
            "SR1;106;42;0",
            "SR1;106;0;0;0;0;0;1;0;",
            "SR1;106;0;0;0;0;300;2;0;",
            "SR1;106;0;0;0;0;0;0;0;5,5",
            "SR1;106;0;0;0;0;0;0;0;5,",
            "SR1;106;0;0;0;0;0;0;0;0",
            "SR1;106;0;0;0;0;0;0;0;1,2,3,4,5,6,7,8",
            "SR1;106;0;0;0;0;0;0;0;;",
            "SR1;106;0;0;0;0;0;0;0;99999999999",
            "SR1;106;42;x",
            "SR1;１０６;42",
        ] {
            assert_eq!(RangeAsk::parse(bad), Some(Err(BadAsk)), "{bad}");
        }
        let long = format!("SR1;106;0;0;0;0;0;0;0;{}", "1,".repeat(200));
        assert_eq!(RangeAsk::parse(&long), Some(Err(BadAsk)));
    }

    #[test]
    fn the_answers_are_one_row_at_the_ranges_start() {
        use super::super::client_model::{Client, Decoded};
        for (answer, row) in [
            (RangeAnswer::None, "R1;none"),
            (RangeAnswer::Prepare, "R1;prepare"),
            (RangeAnswer::Starting, "R1;starting"),
            (RangeAnswer::No(RangeCode::Busy), "R1;no;3"),
            (RangeAnswer::No(RangeCode::Off), "R1;no;8"),
        ] {
            let message = range_answer(answer).unwrap();
            let mut client = Client::signed_in();
            match client.receive(&message).unwrap() {
                Decoded::EloList(rows) => assert_eq!(rows, vec![(row.to_owned(), RANGE_START, 0, 0)]),
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(link_text(&"a".repeat(32)), format!("range {}", "a".repeat(32)));
    }

    /// The range's start is apart from every other start srp answers but one: it lies in the quick keys' span
    /// (`presets::QUICK_KEYS_BASE`, three kits of 14^6 orders), where it names kit 0's order of code 1 000 000. The
    /// lobby takes it as the range's poll first; that one order of kit 0 cannot be saved by its start.
    #[test]
    fn the_ranges_start_is_its_own_but_for_one_quick_key_order() {
        use super::super::presets::{PresetRequest, QUICK_KEYS_BASE, preset_request};
        use super::super::{ACTION_MARK_START, PLAYER_SKILLS_PLACE, PVB_CHOOSE_LAST, REPLAY_START, RESERVED_START};
        const {
            assert!(RANGE_START > RESERVED_START);
            assert!(RANGE_START > PVB_CHOOSE_LAST && RANGE_START > ACTION_MARK_START && RANGE_START > PLAYER_SKILLS_PLACE);
            assert!(RANGE_START < REPLAY_START);
        }
        assert!(super::super::rooms::room_request(RANGE_START, 1).is_none());
        assert!(super::super::lobby_pick::LobbyPick::of_start(RANGE_START).is_none());
        assert!(super::super::shop_filter::shop_filter_request(RANGE_START).is_none());
        assert!(matches!(
            preset_request(RANGE_START),
            Some(PresetRequest::QuickKeys { kit: 0, order }) if order.code() == RANGE_START - QUICK_KEYS_BASE
        ));
    }
}
