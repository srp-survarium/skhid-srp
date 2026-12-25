//! Rooms ("servers" in the players' words): srp's own wire, on the ranking
//! page's request (`3B`) at reserved starts and its reply (`91`), as
//! "Player vs Bots" is (`lobby.md` §2.16.3). Only srp's
//! changed lobby movie asks; a stock game never does.
//!
//! Every start of this module is from [`ROOMS_FIRST`] to [`ROOMS_LAST`]:
//! above "Player vs Bots", and within an `int`, which is how
//! the movie passes them. Each answer is one `91` whose first row's place is
//! the start the movie tells it by; no favourite weapon in any row (both numbers 0).
//! The rows' names are ASCII fields with `;` between them, the first the
//! version [`ROOMS_VERSION`] and the second the kind of the answer.

use std::ops::RangeInclusive;
use std::sync::OnceLock;
use std::time::Duration;

use binary_config_parser::tree::ConfigValue;

use super::push::{Ranked, elo_rows};
use super::{ServerMessage, WireError, at_most};
use crate::v026g::dictionary::MapId;
use crate::v026g::maps::Sides;
use crate::v026g::twist::{LobbyMode, Pick};

/// The first start of a room request: the list of the rooms.
pub const ROOMS_FIRST: u32 = 2_060_000_000;
/// `3B 00 <ROOMS_LIST> <count>`: the rooms, at most `count` of them
/// ([`room_list`]).
pub const ROOMS_LIST: u32 = ROOMS_FIRST;
/// The asker's own room ([`room_state`]).
pub const ROOM_STATE: u32 = ROOMS_FIRST + 1;
/// Leave the asker's room (the window's cross). Answered with its state.
pub const ROOM_LEAVE: u32 = ROOMS_FIRST + 2;
/// `ROOM_VOTE_BASE + card`, card 0 to [`CARDS_MOST`] − 1: a vote. Answered with
/// the state. Past the room with bots since the fourth card (the owner's
/// of 2026-11-26); 2 060 000 003 to 2 060 000 005, the three cards' before
/// it, are no request now.
pub const ROOM_VOTE_BASE: u32 = ROOMS_FIRST + 50;
/// Play: into an open room, or a new one (the movie's Play button with
/// rooms on: no search, no queue). Answered with the state.
pub const ROOM_PLAY: u32 = ROOMS_FIRST + 6;
/// `ROOM_POOL_BASE + page`: the maps a room's pool may hold
/// ([`room_pool`]), [`POOL_PAGE_ROWS`] a page.
pub const ROOM_POOL_BASE: u32 = ROOMS_FIRST + 10;
/// The rooms the asker's friends are members of ([`friend_rooms`]): a
/// friend's right-click menu offers "Join room" by it (the owner's of
/// 2026-10-20).
pub const ROOM_FRIENDS: u32 = ROOMS_FIRST + 40;
/// The owner of a private room (a PIN) starts its match now, with whoever
/// is in (the owner's of 2026-10-26: no countdown in a private room).
/// Nothing is done for anyone else, an open room, or a room playing its
/// match. Answered with the state.
pub const ROOM_START: u32 = ROOMS_FIRST + 41;
/// Make a private room with bots (the owner's of 2026-11-05): as a
/// create of a private room ([`create_start`] with a PIN), its pool only the
/// maps the server's bots play ([`PoolEntry::bots`]), its matches filled with
/// them. Answered with the state.
pub const ROOM_CREATE_BOTS: u32 = ROOMS_FIRST + 42;
/// The owner of a mission's room chooses its difficulty ([`super::missions`]): `ROOM_LEVEL_BASE + level`.
pub const ROOM_LEVEL_BASE: u32 = ROOMS_FIRST + 43;
/// Whom the asker may invite into its room (answered with their rows, [`super::missions`]).
pub const ROOM_INVITEES: u32 = ROOMS_FIRST + 61;
/// The answers to an invitation, by its number: `ROOM_ACCEPT_BASE + number` takes it, `ROOM_DECLINE_BASE + number`
/// does not.
pub const ROOM_ACCEPT_BASE: u32 = ROOMS_FIRST + 30_000;
pub const ROOM_DECLINE_BASE: u32 = ROOMS_FIRST + 31_000;
/// An invitation's number is below this.
pub const INVITATION_NUMBERS: u16 = 1000;
/// The most difficulties a mission offers in a room.
pub const LEVELS_MOST: u8 = 6;
/// `ROOM_MOVE_BASE + place + 20 × check` ([`move_start`]): the owner of a
/// private room moves the member at that place of the state's list (itself
/// too) to the other team (the owner's of 2026-10-26: "a button to move the
/// player into any team"); `check` as a kick's. Nothing is done for anyone
/// else, an open room, a room playing its match, or onto a team of 10.
/// Answered with the state.
pub const ROOM_MOVE_BASE: u32 = ROOMS_FIRST + 20_000;
/// `ROOM_KICK_BASE + place + 20 × check` ([`kick_start`]): the owner takes
/// the member at that place of the state's list out of the room; `check` is
/// that state's serial modulo [`KICK_CHECKS`], so a kick made from an older
/// list does nothing. Answered with the state.
pub const ROOM_KICK_BASE: u32 = ROOMS_FIRST + 100;
/// The values of a kick's check.
pub const KICK_CHECKS: u32 = 495;
/// `ROOM_PIN_BASE + pin`, pin 0 to 9999: the PIN the asker's next join
/// gives, or its next room asks for ([`pin_answer`]).
pub const ROOM_PIN_BASE: u32 = ROOMS_FIRST + 10_000;
/// `ROOM_JOIN_BASE + key`, key 1 to [`ROOM_KEY_MAX`]: join that room.
/// Answered with the state.
pub const ROOM_JOIN_BASE: u32 = ROOMS_FIRST + 100_000;
/// `ROOM_MEMBERS_BASE + key`, key 1 to [`ROOM_KEY_MAX`]: who is in that
/// room, for anyone looking at the list ([`room_members`]; since
/// 2026-10-20, a movie before it never asks).
pub const ROOM_MEMBERS_BASE: u32 = ROOMS_FIRST + 300_000;
/// `ROOM_OFFER_BASE + key`, key 1 to [`ROOM_KEY_MAX`]: whether joining that
/// room offers one of the asker's kit presets ([`room_offer`]); key 0: the
/// room Play would take now. Asked before the join (`presets.md`, since
/// 2026-10-23; a movie before it never asks).
pub const ROOM_OFFER_BASE: u32 = ROOMS_FIRST + 400_000;
/// `ROOM_PRESET_BASE + (preset − 1) × 100 000 + key`, preset 1 to
/// [`PRESET_COUNT`], key 1 to [`ROOM_KEY_MAX`]: put that preset on the kits,
/// then join that room ("Switch and enter"); key 0: then Play. Answered with
/// the state.
pub const ROOM_PRESET_BASE: u32 = ROOMS_FIRST + 500_000;
/// An account's kit presets.
pub const PRESET_COUNT: u8 = 5;
/// Leave the queue the asker waits in. Answered with the state.
pub const ROOM_UNQUEUE: u32 = ROOMS_FIRST + 7;
/// Go into the asker's room's match being played now, without waiting for
/// [`RoomView::join_in`]. Answered with the state.
pub const ROOM_JOIN_MATCH: u32 = ROOMS_FIRST + 8;
/// What the asker's create window starts with: the settings of the last
/// room it made by hand, fitted to the pool and the rules now
/// ([`room_form`]; the owner's of 2026-10-20).
pub const ROOM_FORM: u32 = ROOMS_FIRST + 9;
/// The asker's room chat: its last lines (`session::v026g::rooms::CHAT_KEPT`) as
/// chat lines on [`super::channel::ROOM`], and from now on the room's new ones;
/// the movie asks when it puts up its "Room Chat" tab (`social.md` §9.8).
/// Answered with the state.
pub const ROOM_CHAT: u32 = ROOMS_FIRST + 30;
/// `ROOM_QUEUE_BASE + key`, key 1 to [`ROOM_KEY_MAX`]: wait in that full
/// room's queue (its PIN, if it asks one, given just before), or join it if
/// a place is free. Answered with the state.
pub const ROOM_QUEUE_BASE: u32 = ROOMS_FIRST + 200_000;
/// `ROOM_BITS_BASE + chunk × 2^16 + bits`: 16 entries of the pool of the
/// room the asker creates next, entry `chunk × 16 + b` in by bit `b`
/// ([`bits_answer`]); [`CHUNKS`] of them end below [`ROOM_CREATE_BASE`].
pub const ROOM_BITS_BASE: u32 = ROOMS_FIRST + 1_000_000;
/// `ROOM_CREATE_BASE + code` ([`create_start`]): make a room. Answered with
/// the state.
pub const ROOM_CREATE_BASE: u32 = ROOMS_FIRST + 10_000_000;
/// The last start of a room request.
pub const ROOMS_LAST: u32 = ROOMS_FIRST + 19_999_999;

/// The first field of every row's name.
pub const ROOMS_VERSION: &str = "S1";
/// The largest room key, the number the room is joined by (and its code).
pub const ROOM_KEY_MAX: u32 = 99_999;
/// The largest PIN.
pub const PIN_MAX: u16 = 9999;
/// The pool entries one bits request carries.
pub const BITS_PER_CHUNK: u32 = 16;
/// The most chunks: a pool of 512 entries at the most (every playable map:
/// 333 on 2026-11-22 with both Artifact Hunt and Freeze Tag on every team map,
/// whose 256 cut off every map after the 0.21 ones, the Londons among them;
/// 167 with the free-for-alls, 142 before them; 20 a chunk and 8 chunks, 160,
/// until then).
pub const CHUNKS: u32 = 32;
/// The most pool entries a create can name: one bit each.
pub const POOL_BITS: usize = (CHUNKS * BITS_PER_CHUNK) as usize;
/// The pool's entries a page of [`room_pool`] lists: all one `91` holds beside its header, so the whole pool is a page or
/// two, each a tick of the game's lobby (500 ms). A movie counts the rows it gets, whatever it asked for, and asks for
/// the next page while some are missing (30 a page until 2026-12-23: 16 pages, 8 s).
pub const POOL_PAGE_ROWS: usize = u8::MAX as usize - 1;
/// The most pages of the pool: every entry a create can name.
pub const POOL_PAGES: u32 = POOL_BITS.div_ceil(POOL_PAGE_ROWS) as u32;
/// The most rooms one [`room_list`] lists, whatever the `3B` asks for.
pub const LIST_ROWS: usize = 31;
/// The most members a room has: two sides of 10.
pub const MEMBERS_MAX: usize = 20;
/// Maximum ballot size for public matchmaking and the dedicated FFA room.
/// Private rooms (including those with bots) deal at most four.
pub const CARDS_MOST: usize = 8;
/// The most rows of [`friend_rooms`] after its header: all a `91` holds
/// (a friend list has 200 at most).
pub const FRIEND_ROWS: usize = u8::MAX as usize - 1;
/// The most bytes of a name in a row: a player's name is at most this long
/// in the game (`limits::NAME` is the buffer's).
const ROW_NAME: usize = 32;

/// The rooms' settings in the game's files, made by
/// `scripts/content-edit/rooms.tsv` (its header says each key); the lobby
/// movie is told what it shows in srp's messages.
pub const RULES_PATH: &str = "gameplay/srp/rooms.options";

/// The rooms' and Player vs Bots' settings ([`RULES_PATH`]): [`rules`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRules {
    /// Each side's players a room may have.
    pub sizes: RangeInclusive<u8>,
    /// The players a side a room may need before its vote begins: 1 v 1 up.
    pub min_sides: RangeInclusive<u8>,
    /// The highest max level a room may have: the highest equipment level.
    pub level_most: u8,
    /// The waits before a match a room may have, seconds, ascending.
    pub waits: Vec<u8>,
    /// The create window's settings before a player has made a room, and
    /// the room Play makes.
    pub default: RoomSpecDefault,
    /// The vote's own time before each match, whatever the room's wait.
    pub vote: Duration,
    /// What the vote after a match has more: its players come back from
    /// the results screen first.
    pub after_match: Duration,
    /// How long a member who comes while its room's match is played sees
    /// the room before it is put into the match, unless it asks first.
    pub late_join_wait: Duration,
    /// This many ready Play users waiting in one equipment bracket open
    /// another room.
    pub scale_players: usize,
    /// The most rooms at once.
    pub rooms_most: usize,
    /// With no countdown this long after a match's first entry (match ms),
    /// it starts with who is in.
    pub match_start_wait_ms: u32,
    pub pvb: PvbRules,
}

/// What the create window starts with, and Play makes a room with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomSpecDefault {
    pub size: u8,
    pub min_side: u8,
    /// 0: any.
    pub max_level: u8,
    pub wait: u8,
}

/// "Player vs Bots" in the lobby.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PvbRules {
    /// The team sizes offered, each side's players.
    pub sizes: Vec<u8>,
    /// The one the window shows first.
    pub default_size: u8,
    /// Free for All's sizes, players in all. None: game data made before them
    /// (`pvb/ffa_sizes`), which then offers no Free for All size.
    pub ffa: Option<FfaSizes>,
    /// The highest equipment level let in (the bots wear the player's).
    pub max_gear: u8,
}

impl PvbRules {
    /// The team sizes whose match takes players who come while it is played: it starts with its teams full, of the
    /// [`MEMBERS_MAX`] places it ever gives.
    pub fn sizes_taking_newcomers(&self) -> impl Iterator<Item = u8> {
        self.sizes.iter().copied().filter(|&size| 2 * usize::from(size) < MEMBERS_MAX)
    }
}

/// The fewest players a Free for All with bots may have: the player and one bot.
pub const FFA_SIZE_LEAST: u8 = 2;

/// Free for All's sizes offered against the server's bots, players in all, and the one a
/// window shows first. Made only by [`FfaSizes::new`]: never empty, each size from
/// [`FFA_SIZE_LEAST`] to [`MEMBERS_MAX`], the default one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FfaSizes {
    sizes: Vec<u8>,
    default: u8,
}

impl FfaSizes {
    /// `sizes` with `default` shown first; else why not.
    pub fn new(sizes: Vec<u8>, default: u8) -> Result<Self, String> {
        let most = MEMBERS_MAX as u8;
        if sizes.is_empty() {
            return Err("no size".to_owned());
        }
        if let Some(size) = sizes.iter().find(|&&size| !(FFA_SIZE_LEAST..=most).contains(&size)) {
            return Err(format!("{size} is not {FFA_SIZE_LEAST} to {most} players"));
        }
        if !sizes.contains(&default) {
            return Err(format!("the default {default} is none of {sizes:?}"));
        }
        Ok(Self { sizes, default })
    }

    pub fn sizes(&self) -> &[u8] {
        &self.sizes
    }

    pub fn default(&self) -> u8 {
        self.default
    }
}

/// The sizes a match against the server's bots may be chosen with now, for each kind of sides,
/// and the one each window shows first: what the lobby offers (its cap on a side's players
/// applied) and what a choice is read against ([`RoomSize::parse`]), one value for both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SizeOffer {
    /// Two teams: each side's players.
    pub team_sizes: Vec<u8>,
    pub team_default: u8,
    /// Each player alone: players in all. None: no Free for All size is offered.
    pub ffa: Option<FfaSizes>,
}

/// How big a match against the server's bots is, in the unit of its sides. A number alone is
/// no size: 8 a side is 16 places, 8 in all is 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomSize {
    /// Two teams of this many players each, humans and bots.
    ASide(u8),
    /// Each player a side of its own: this many players in all, humans and bots.
    InAll(u8),
}

impl RoomSize {
    /// `n` chosen for a match of `sides`: a size `offer` has for those sides, else none.
    pub fn parse(sides: Sides, n: u8, offer: &SizeOffer) -> Option<Self> {
        match sides {
            Sides::Teams => offer.team_sizes.contains(&n).then_some(Self::ASide(n)),
            Sides::Own => offer
                .ffa
                .as_ref()
                .is_some_and(|ffa| ffa.sizes.contains(&n))
                .then_some(Self::InAll(n)),
        }
    }

    /// The match's places, humans and bots.
    pub fn places(self) -> usize {
        match self {
            Self::ASide(n) => 2 * usize::from(n),
            Self::InAll(n) => usize::from(n),
        }
    }

    /// The number the wire carries (a choice's start, its `B2;ok` row), in its sides' unit.
    pub fn number(self) -> u8 {
        match self {
            Self::ASide(n) | Self::InAll(n) => n,
        }
    }

    pub fn sides(self) -> Sides {
        match self {
            Self::ASide(_) => Sides::Teams,
            Self::InAll(_) => Sides::Own,
        }
    }
}

/// As the logs write it: `8 v 8`, `10 in all`.
impl std::fmt::Display for RoomSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ASide(n) => write!(f, "{n} v {n}"),
            Self::InAll(n) => write!(f, "{n} in all"),
        }
    }
}

impl RoomRules {
    /// The settings of `config` ([`RULES_PATH`]); a key missing, or a value
    /// out of what the rooms can take, is an error naming it.
    pub fn parse(config: &[u8]) -> Result<Self, String> {
        let root =
            ConfigValue::parse(config).map_err(|cause| format!("{RULES_PATH}: {}", cause.0))?;
        let at = |path: &str| -> Result<&ConfigValue, String> {
            path.split('/').try_fold(&root, |table, key| {
                table
                    .get(key)
                    .ok_or_else(|| format!("{RULES_PATH}: no `{path}`"))
            })
        };
        let int = |path: &str| -> Result<i64, String> {
            match at(path)? {
                ConfigValue::Integer(n) => Ok(i64::from(*n)),
                other => Err(format!(
                    "{RULES_PATH}: `{path}` is {other:?}, not a whole number"
                )),
            }
        };
        fn fit<T: TryFrom<i64>>(path: &str, n: i64) -> Result<T, String> {
            T::try_from(n).map_err(|_| format!("{RULES_PATH}: `{path}` is {n}, out of range"))
        }
        let byte = |path: &str| int(path).and_then(|n| fit::<u8>(path, n));
        let bytes = |path: &str| -> Result<Vec<u8>, String> {
            match at(path)? {
                ConfigValue::Indexed(items) => items
                    .iter()
                    .map(|item| match item {
                        ConfigValue::Integer(n) => fit(path, i64::from(*n)),
                        other => Err(format!("{RULES_PATH}: `{path}` holds {other:?}")),
                    })
                    .collect(),
                other => Err(format!("{RULES_PATH}: `{path}` is {other:?}, not a list")),
            }
        };
        let seconds = |path: &str| {
            int(path)
                .and_then(|n| fit::<u64>(path, n))
                .map(Duration::from_secs)
        };
        // Both keys or neither: game data made before them offers no Free for All size.
        let ffa = match (at("pvb/ffa_sizes").is_ok(), at("pvb/ffa_default_size").is_ok()) {
            (false, false) => None,
            (true, true) => Some(
                FfaSizes::new(bytes("pvb/ffa_sizes")?, byte("pvb/ffa_default_size")?)
                    .map_err(|why| format!("{RULES_PATH}: `pvb/ffa_sizes`: {why}"))?,
            ),
            (true, false) | (false, true) => {
                return Err(format!(
                    "{RULES_PATH}: `pvb/ffa_sizes` and `pvb/ffa_default_size` come together"
                ));
            }
        };
        Ok(RoomRules {
            sizes: byte("size_least")?..=byte("size_most")?,
            min_sides: 1..=byte("min_side_most")?,
            level_most: byte("level_most")?,
            waits: bytes("waits")?,
            default: RoomSpecDefault {
                size: byte("default_size")?,
                min_side: byte("default_min_side")?,
                max_level: byte("default_max_level")?,
                wait: byte("default_wait")?,
            },
            vote: seconds("vote_s")?,
            after_match: seconds("after_match_s")?,
            late_join_wait: seconds("late_join_wait_s")?,
            scale_players: int("scale_players").and_then(|n| fit("scale_players", n))?,
            rooms_most: int("rooms_most").and_then(|n| fit("rooms_most", n))?,
            match_start_wait_ms: int("match_start_wait_ms")
                .and_then(|n| fit("match_start_wait_ms", n))?,
            pvb: PvbRules {
                sizes: bytes("pvb/sizes")?,
                default_size: byte("pvb/default_size")?,
                ffa,
                max_gear: byte("pvb/max_gear")?,
            },
        })
    }
}

/// The rooms' settings of the game's files ([`super::super::game_data::shared`]),
/// read when first used; `srp` reads them at start (`tables::check`).
pub fn rules() -> &'static RoomRules {
    static RULES: OnceLock<RoomRules> = OnceLock::new();
    RULES.get_or_init(|| {
        RoomRules::parse(super::super::game_data::file(RULES_PATH))
            .unwrap_or_else(|why| panic!("{why}"))
    })
}

/// What a room is made with (the create window).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomSpec {
    /// Each side's players, one of [`RoomRules::sizes`].
    pub size: u8,
    /// The highest equipment level let in, 1 to [`RoomRules::level_most`]; 0: any. A
    /// private room has none: its window's is kept for the next open room.
    pub max_level: u8,
    /// Seconds from the second player to the match, one of [`RoomRules::waits`].
    pub wait: u8,
    /// The players a side it needs before its vote begins, one of
    /// [`RoomRules::min_sides`].
    pub min_side: u8,
}

/// A room request, by its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomRequest {
    List {
        count: u8,
    },
    State,
    Leave,
    Play,
    Vote {
        card: u8,
    },
    Pool {
        page: u8,
    },
    Kick {
        place: u8,
        check: u32,
    },
    Pin {
        pin: u16,
    },
    Join {
        key: u32,
    },
    Queue {
        key: u32,
    },
    Members {
        key: u32,
    },
    /// Key 0: the room Play would take.
    Offer {
        key: u32,
    },
    /// Preset 1 to [`PRESET_COUNT`]; key 0: Play.
    PresetJoin {
        preset: u8,
        key: u32,
    },
    Unqueue,
    JoinMatch,
    Form,
    Chat,
    Friends,
    /// [`ROOM_START`].
    Start,
    /// [`ROOM_MOVE_BASE`].
    Move {
        place: u8,
        check: u32,
    },
    Bits {
        chunk: u8,
        bits: u32,
    },
    /// `entry` [`Entry::Pin`] when joining asks for a PIN: the one the creator gave with its PIN
    /// request just before ([`ROOM_PIN_BASE`]) (a room with bots is [`Self::CreateWithBots`]).
    Create { spec: RoomSpec, entry: Entry },
    /// [`ROOM_CREATE_BOTS`].
    CreateWithBots,
    /// [`ROOM_LEVEL_BASE`].
    Level {
        level: u8,
    },
    /// [`ROOM_INVITEES`].
    Invitees,
    /// [`ROOM_ACCEPT_BASE`] or [`ROOM_DECLINE_BASE`].
    Invitation {
        number: u16,
        accept: bool,
    },
}

/// An invitation as the asked one's state says it (`V;<number>;<secs>;<map>;<name>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    /// Names it in the answer.
    pub number: u16,
    /// Seconds until it ends.
    pub secs: u32,
    /// The map of the mission it asks into.
    pub map: MapId,
    /// The asker's.
    pub name: String,
}

/// The code of a create: `((((size − least size) × 16 + max level) × 10 + wait index)
/// × 2 + PIN) × 3 + (min side − 1)`, PIN 1 when joining asks for one (the lobby movies before
/// the create in one request, [`RoomCreate`], sent one code, RoomsWire.CREATE_PIN: a private room
/// has no size, level, wait or minimum of its own). A room has no level of its own to make: the
/// server works it out from its players. A room with bots has a request of its own
/// ([`ROOM_CREATE_BOTS`]).
pub fn create_start(spec: RoomSpec, entry: Entry) -> u32 {
    let rules = rules();
    let wait = rules
        .waits
        .iter()
        .position(|&wait| wait == spec.wait)
        .unwrap_or(3) as u32;
    let size =
        u32::from(spec.size.clamp(*rules.sizes.start(), *rules.sizes.end()) - rules.sizes.start());
    let max_level = u32::from(spec.max_level.min(rules.level_most));
    let min_side = u32::from(
        spec.min_side
            .clamp(*rules.min_sides.start(), *rules.min_sides.end())
            - rules.min_sides.start(),
    );
    let pin = match entry {
        Entry::Open => 0,
        Entry::Pin => 1,
    };
    let code = (((size * 16 + max_level) * 10 + wait) * 2 + pin) * 3 + min_side;
    ROOM_CREATE_BASE + code
}

/// The start of a kick of the member at `place` of a state of `serial`.
pub fn kick_start(place: u8, serial: u32) -> u32 {
    ROOM_KICK_BASE + u32::from(place) + MEMBERS_MAX as u32 * (serial % KICK_CHECKS)
}

/// The start of a move of the member at `place` of a state of `serial` to
/// the other team ([`ROOM_MOVE_BASE`]).
pub fn move_start(place: u8, serial: u32) -> u32 {
    ROOM_MOVE_BASE + u32::from(place) + MEMBERS_MAX as u32 * (serial % KICK_CHECKS)
}

/// The `match` of a `3D 00 <GEAR_IN_ROOM> <match>` for the member at `place`
/// of a room state of that `serial` (`lobby::GEAR_IN_ROOM`), and back:
/// `(place, check)`.
pub fn member_gear(place: u8, serial: u32) -> u32 {
    u32::from(place) + MEMBERS_MAX as u32 * (serial % KICK_CHECKS)
}

pub fn member_gear_place(value: u32) -> Option<(u8, u32)> {
    let check = value / MEMBERS_MAX as u32;
    (check < KICK_CHECKS).then(|| ((value % MEMBERS_MAX as u32) as u8, check))
}

/// The start of 16 entries of a pool: `chunk` 0 to [`CHUNKS`] − 1, `bits`
/// below 2^16.
pub fn bits_start(chunk: u8, bits: u32) -> u32 {
    ROOM_BITS_BASE + u32::from(chunk) * (1 << BITS_PER_CHUNK) + (bits & ((1 << BITS_PER_CHUNK) - 1))
}

/// The room request a reserved start is, if it is one.
pub fn room_request(start: u32, count: u8) -> Option<RoomRequest> {
    use RoomRequest as R;
    if !(ROOMS_FIRST..=ROOMS_LAST).contains(&start) {
        return None;
    }
    let request = match start {
        ROOMS_LIST => R::List { count },
        ROOM_STATE => R::State,
        ROOM_LEAVE => R::Leave,
        ROOM_PLAY => R::Play,
        ROOM_UNQUEUE => R::Unqueue,
        ROOM_JOIN_MATCH => R::JoinMatch,
        ROOM_FORM => R::Form,
        ROOM_CHAT => R::Chat,
        ROOM_FRIENDS => R::Friends,
        ROOM_START => R::Start,
        ROOM_CREATE_BOTS => R::CreateWithBots,
        ROOM_INVITEES => R::Invitees,
        _ if (ROOM_ACCEPT_BASE..ROOM_ACCEPT_BASE + u32::from(INVITATION_NUMBERS)).contains(&start) => R::Invitation {
            number: (start - ROOM_ACCEPT_BASE) as u16,
            accept: true,
        },
        _ if (ROOM_DECLINE_BASE..ROOM_DECLINE_BASE + u32::from(INVITATION_NUMBERS)).contains(&start) => R::Invitation {
            number: (start - ROOM_DECLINE_BASE) as u16,
            accept: false,
        },
        _ if (ROOM_LEVEL_BASE..ROOM_LEVEL_BASE + u32::from(LEVELS_MOST)).contains(&start) => R::Level {
            level: (start - ROOM_LEVEL_BASE) as u8,
        },
        _ if (ROOM_VOTE_BASE..ROOM_VOTE_BASE + CARDS_MOST as u32).contains(&start) => R::Vote {
            card: (start - ROOM_VOTE_BASE) as u8,
        },
        _ if (ROOM_POOL_BASE..ROOM_POOL_BASE + POOL_PAGES).contains(&start) => R::Pool {
            page: (start - ROOM_POOL_BASE) as u8,
        },
        _ if (ROOM_KICK_BASE..ROOM_KICK_BASE + MEMBERS_MAX as u32 * KICK_CHECKS)
            .contains(&start) =>
        {
            R::Kick {
                place: ((start - ROOM_KICK_BASE) % MEMBERS_MAX as u32) as u8,
                check: (start - ROOM_KICK_BASE) / MEMBERS_MAX as u32,
            }
        }
        _ if (ROOM_MOVE_BASE..ROOM_MOVE_BASE + MEMBERS_MAX as u32 * KICK_CHECKS)
            .contains(&start) =>
        {
            R::Move {
                place: ((start - ROOM_MOVE_BASE) % MEMBERS_MAX as u32) as u8,
                check: (start - ROOM_MOVE_BASE) / MEMBERS_MAX as u32,
            }
        }
        _ if (ROOM_PIN_BASE..=ROOM_PIN_BASE + u32::from(PIN_MAX)).contains(&start) => R::Pin {
            pin: (start - ROOM_PIN_BASE) as u16,
        },
        _ if (ROOM_JOIN_BASE + 1..=ROOM_JOIN_BASE + ROOM_KEY_MAX).contains(&start) => R::Join {
            key: start - ROOM_JOIN_BASE,
        },
        _ if (ROOM_QUEUE_BASE + 1..=ROOM_QUEUE_BASE + ROOM_KEY_MAX).contains(&start) => R::Queue {
            key: start - ROOM_QUEUE_BASE,
        },
        _ if (ROOM_MEMBERS_BASE + 1..=ROOM_MEMBERS_BASE + ROOM_KEY_MAX).contains(&start) => {
            R::Members {
                key: start - ROOM_MEMBERS_BASE,
            }
        }
        _ if (ROOM_OFFER_BASE..=ROOM_OFFER_BASE + ROOM_KEY_MAX).contains(&start) => R::Offer {
            key: start - ROOM_OFFER_BASE,
        },
        _ if (ROOM_PRESET_BASE..ROOM_PRESET_BASE + u32::from(PRESET_COUNT) * 100_000)
            .contains(&start) =>
        {
            let offset = start - ROOM_PRESET_BASE;
            R::PresetJoin {
                preset: (offset / 100_000) as u8 + 1,
                key: offset % 100_000,
            }
        }
        _ if (ROOM_BITS_BASE..ROOM_BITS_BASE + CHUNKS * (1 << BITS_PER_CHUNK)).contains(&start) => {
            let offset = start - ROOM_BITS_BASE;
            R::Bits {
                chunk: (offset >> BITS_PER_CHUNK) as u8,
                bits: offset & ((1 << BITS_PER_CHUNK) - 1),
            }
        }
        _ if start >= ROOM_CREATE_BASE => {
            let rules = rules();
            let code = start - ROOM_CREATE_BASE;
            let min_side = rules.min_sides.start() + (code % 3) as u8;
            let code = code / 3;
            let entry = if code % 2 == 1 { Entry::Pin } else { Entry::Open };
            let rest = code / 2;
            let wait = rules.waits.get((rest % 10) as usize).copied()?;
            let max_level = rest / 10 % 16;
            let size = rest / 160;
            if size > u32::from(rules.sizes.end() - rules.sizes.start()) {
                return None;
            }
            R::Create {
                spec: RoomSpec {
                    size: rules.sizes.start() + size as u8,
                    max_level: max_level as u8,
                    wait,
                    min_side,
                },
                entry,
            }
        }
        _ => return None,
    };
    Some(request)
}

/// The start of a create's text ([`RoomCreate`]): no player's name.
pub const CREATE_TEXT: &str = "S1C;";

/// A private room made in one request (since 2026-11-20; the owner's: "this is still awful
/// experience for something which should be a single very fast request"): the game's player
/// search, `4E 06` (Flash `find_players`, which sends the movie's text as it is, 3 bytes or
/// more, `lobby.md` §2.16.3), whose text is `S1C;<door>;<pool>`, with bots
/// `S1C;<door>;<pool>;<size>`, and with its free-for-all's version chosen
/// `S1C;<door>;<pool>;<size>;<version>` (since 2026-12-23). `door` is `P` (players) or `B` (with bots) and the 4-digit PIN,
/// or nothing after it for a room without one (since 2026-12-07 a room with bots may have none;
/// the server refuses a room of players alone without one, [`RoomCode::PublicCreate`]); `pool` the entries chosen, in hex: character `k` the entries `4k` to `4k + 3`, entry `4k + b`
/// in by bit `b`, [`POOL_BITS`] / 4 characters at most; `size` a team's players and bots
/// together, one of [`PvbRules::sizes`] (the room refuses any other); `version` the number the
/// lobby names the version by ([`LobbyMode::number`]; any of Roulette's three is Roulette), no
/// field for any version, as the movies before it send none.
/// Before it the movie sent the PIN, the pool in bits requests and the create one after
/// another, each on the game's 500 ms lobby tick (4 to 8 s for 219 entries).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomCreate {
    /// Its PIN; none: anyone joins it from the list.
    pub pin: Option<u16>,
    pub kind: PrivateKind,
    pub pool: PoolPick,
}

/// Who plays a private room's matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivateKind {
    /// Its members alone.
    Players,
    /// Its members, and bots to `size` a team. Its free-for-all cards play `version`; `None`:
    /// each one the server deals it.
    WithBots { size: u8, version: Option<Pick> },
}

/// A free-for-all's version by its number in the lobby; `None`: no version's.
pub fn version_of(number: u8) -> Option<Pick> {
    LobbyMode::of_number(number)?.pick()
}

/// The number of a version chosen ([`version_of`]'s other way).
pub fn version_number(version: Pick) -> Option<u8> {
    version.lobby_mode(ANY_LEVEL).map(LobbyMode::number)
}

/// A private room's max level: none.
const ANY_LEVEL: u8 = 0;

/// Pool entries chosen by their place in the pool offered (the index of [`room_pool`]'s rows),
/// below [`POOL_BITS`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PoolPick([u64; POOL_BITS / 64]);

impl PoolPick {
    /// Entry `index` in; one past [`POOL_BITS`] is no entry.
    pub fn with(mut self, index: usize) -> Self {
        if let Some(word) = self.0.get_mut(index / 64) {
            *word |= 1 << (index % 64);
        }
        self
    }

    pub fn has(self, index: usize) -> bool {
        self.0
            .get(index / 64)
            .is_some_and(|word| word >> (index % 64) & 1 == 1)
    }

    /// The entries of `entries` (the pool offered, in its order) chosen.
    pub fn of<T: Copy>(self, entries: &[T]) -> Vec<T> {
        entries
            .iter()
            .enumerate()
            .filter(|&(index, _)| self.has(index))
            .map(|(_, &entry)| entry)
            .collect()
    }
}

/// The PIN of a text: none, or 4 digits; `None` when it is neither.
pub(super) fn pin_of(text: &str) -> Option<Option<u16>> {
    match text {
        "" => Some(None),
        pin if pin.len() == 4 && pin.bytes().all(|byte| byte.is_ascii_digit()) => Some(Some(pin.parse().ok()?)),
        _ => None,
    }
}

/// A create's text that is not one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadCreate;

impl RoomCreate {
    /// A player search's text: `None` when it is one (no [`CREATE_TEXT`] at its start).
    pub fn parse(text: &str) -> Option<Result<Self, BadCreate>> {
        let rest = text.strip_prefix(CREATE_TEXT)?;
        Some(Self::parse_fields(rest).ok_or(BadCreate))
    }

    fn parse_fields(rest: &str) -> Option<Self> {
        let (door, rest) = rest.split_once(';')?;
        let number = |text: &str| {
            let short = (1..=2).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit());
            short.then(|| text.parse::<u8>().ok()).flatten()
        };
        let (kind, pool) = match (door.get(..1)?, rest.split_once(';')) {
            ("P", None) => (PrivateKind::Players, rest),
            ("B", Some((pool, rest))) => {
                let (size, version) = match rest.split_once(';') {
                    None => (rest, None),
                    Some((size, version)) => (size, Some(version_of(number(version)?)?)),
                };
                (PrivateKind::WithBots { size: number(size)?, version }, pool)
            }
            _ => return None,
        };
        let pin = pin_of(door.get(1..)?)?;
        if pool.is_empty() || pool.len() > POOL_BITS / 4 {
            return None;
        }
        let mut pick = PoolPick::default();
        for (k, digit) in pool.chars().enumerate() {
            let nibble = digit.to_digit(16)?;
            for b in 0..4 {
                if nibble >> b & 1 == 1 {
                    pick = pick.with(4 * k + b);
                }
            }
        }
        Some(Self {
            pin,
            kind,
            pool: pick,
        })
    }

    /// Its text, as the movie writes it (`RoomsWire.createText`).
    pub fn text(&self) -> String {
        let (door, bots) = match self.kind {
            PrivateKind::Players => ('P', String::new()),
            PrivateKind::WithBots { size, version } => {
                let version = version.and_then(version_number).map_or(String::new(), |version| format!(";{version}"));
                ('B', format!(";{size}{version}"))
            }
        };
        let last = (0..POOL_BITS).rev().find(|&index| self.pool.has(index));
        let pool: String = (0..=last.map_or(0, |last| last / 4))
            .map(|k| {
                let nibble = (0..4).fold(0, |nibble, b| {
                    nibble | u32::from(self.pool.has(4 * k + b)) << b
                });
                char::from_digit(nibble, 16).unwrap_or('0')
            })
            .collect();
        let pin = self.pin.map_or(String::new(), |pin| format!("{pin:04}"));
        format!("{CREATE_TEXT}{door}{pin};{pool}{bots}")
    }
}

/// Where a room is.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomPhase {
    /// Fewer than two who can play: nothing runs.
    Waiting = 0,
    /// Not sent since 2026-10-19 (the vote runs until the match starts);
    /// kept so the lobby movies of revision 24 and before read the wire.
    /// It was: the vote chose the map; the room's wait runs.
    Countdown = 1,
    /// Its match is being played; `secs` is how long it has been.
    InMatch = 2,
    /// The vote, open until the match starts: its 15 s and the room's wait
    /// together; `secs` is what is left.
    Vote = 3,
}

/// Why the asker is in no room, what came of its last request, or why its
/// room's match did not start: a field of the state ([`room_state`]), and
/// the numbers that go with it in a row of their own. A movie before a code
/// says nothing of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomCode {
    /// Nothing went wrong: the asker is in no room.
    None,
    /// No room has that key.
    Unknown,
    /// The room asks for a PIN, and the one given is not it (or none was).
    WrongPin,
    /// The room is full.
    Full,
    /// The asker is in a match, sent to one, or has a place in one.
    InMatch,
    /// As many rooms are open as the server allows.
    TooMany,
    /// The asker's game does not play in matches that take players.
    Outdated,
    /// A room asked for with no map of the pool, or out of range.
    Bad,
    /// A planned maintenance is 30 minutes away or less.
    Maintenance,
    /// The owner took the asker out of this room.
    Kicked,
    /// The asker is in its clan's team.
    ClanTeam,
    /// The asker's equipment level is over the room's max level (at the
    /// door, or at its match's start: then it was taken out of the room).
    GearTooHigh,
    /// The asker's kit could not play (no weapon, too little ammo) when its
    /// room's match started: it was taken out of the room.
    KitUnfit,
    /// "Switch and enter": the preset could not be chosen (the asker is in a
    /// match or on its way to one, or a kit rule refused): nothing changed,
    /// no room joined (`presets.md`). An empty preset is no refusal: it
    /// starts empty.
    PresetRefused,
    /// The kit a match would take can not play (no weapon, too little
    /// ammo): Play, Join, a queue and a friend's room refuse it at the door
    /// (`presets.md`, the owner's of 2026-10-23). The movie greys those by
    /// the same rule and says nothing of this code.
    KitCantPlay,
    /// Public rooms are created by Play as demand grows, never by a client.
    PublicCreate,
    /// A squad member that is not its commander goes into no room on its
    /// own: its commander's Play, Join or Queue takes it (the owner's of
    /// 2026-10-31, `squads.md`). The movie greys those by the same rule.
    SquadLeader,
    /// The room's match would be with the server's bots, and as many such
    /// matches run (or are held for a player) as the server allows.
    BotsAtLimit { running: u32, most: u32 },
    /// The server's bots do not play the room's map now: they are off, or
    /// their files of that map are not ready.
    BotsNotReady,
    /// No room with bots made for so long yet: the asker was taken out of a
    /// match with bots for doing nothing.
    BotsPause { secs: u32 },
    /// The room's match could not be made at the match server.
    NotMade,
    /// Fewer of the room's members can play its match now (in the lobby,
    /// with a kit that can) than it takes.
    TooFew { ready: u32, needed: u32 },
    /// More of the room's members can play its match now than its mission takes.
    TooManyForMission { ready: u32, most: u32 },
}

impl RoomCode {
    /// The state's field.
    fn number(self) -> u8 {
        match self {
            Self::None => 0,
            // 1, "the server has no rooms now", went with `SRP_ROOMS`: rooms
            // are always on (the owner's of 2026-10-17).
            Self::Unknown => 2,
            Self::WrongPin => 3,
            Self::Full => 4,
            Self::InMatch => 5,
            Self::TooMany => 6,
            Self::Outdated => 7,
            Self::Bad => 8,
            Self::Maintenance => 9,
            Self::Kicked => 10,
            Self::ClanTeam => 11,
            Self::GearTooHigh => 12,
            Self::KitUnfit => 13,
            Self::PresetRefused => 14,
            Self::KitCantPlay => 15,
            Self::PublicCreate => 16,
            Self::SquadLeader => 17,
            Self::BotsAtLimit { .. } => 18,
            Self::BotsNotReady => 19,
            Self::BotsPause { .. } => 20,
            Self::NotMade => 21,
            Self::TooFew { .. } => 22,
            Self::TooManyForMission { .. } => 23,
        }
    }

    /// The state's row `X;<a>;<b>`: its numbers, if it has any.
    fn numbers_row(self) -> Option<String> {
        let (a, b) = match self {
            Self::BotsAtLimit { running, most } => (running, most),
            Self::BotsPause { secs } => (secs, 0),
            Self::TooFew { ready, needed } => (ready, needed),
            Self::TooManyForMission { ready, most } => (ready, most),
            _ => return None,
        };
        Some(format!("X;{a};{b}"))
    }
}

/// A room in [`room_list`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRow {
    pub key: u32,
    /// Its level: worked out from its players (the level its match would
    /// have now).
    pub level: u8,
    /// The highest equipment level let in; 0: any, and a private room (it
    /// has none: the movie shows none).
    pub max_level: u8,
    pub size: u8,
    /// Its members: humans alone.
    pub players: u8,
    pub phase: RoomPhase,
    pub secs: u32,
    /// The map being played, or the one ahead in the vote (the row's 0: none).
    pub map_id: Option<MapId>,
    pub kind: RoomKind,
    /// The owner's name: the room's.
    pub name: String,
    /// The server's bots in its match being played (since 2026-12-23 in a player's own room
    /// too); before it, in a mixed room, those of the match its bot vote leads to (0 in any
    /// other).
    pub bots: u8,
    /// The places a join takes now (`Room::free_places`): its size less its members (a bot
    /// holds no seat), in an open room no more than its match's list of 20 has left (a running
    /// match's: leavers and bots counted; before it: its members and the bots it would start
    /// with).
    pub free: u8,
    /// As [`RoomView::own_players`].
    pub own_players: Option<u8>,
    /// The players who would play if they came now (`Room::places_to_play`): as many as its
    /// match being played still takes, or its free seats before one. 0 with `free` places: who
    /// joins waits for the next match.
    pub to_play: u8,
}

/// What a room is, two facts apart (the owner's of 2026-12-07: "allow with bots rooms without
/// pins"): whether joining asks for a PIN, and whether bots fill its matches. The `pin` field
/// of its row in [`room_list`] ([`Self::number`]); in [`room_state`] its head's `pin` (0 or 1)
/// and the `B` row of a room with bots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomKind {
    pub entry: Entry,
    pub players: Players,
}

/// Whether joining a room asks for its PIN.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Open,
    Pin,
}

/// Who plays a room's matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Players {
    /// Its members alone.
    Humans,
    /// Its members, each team filled with the server's bots (since 2026-11-05: the list says
    /// "BOT").
    WithBots,
    /// Its members in a mission, at its difficulty `level` ([`MissionCard::levels`]).
    Mission { level: u8 },
}

impl RoomKind {
    /// An open room of players: Play's and the lobby's own.
    pub const OPEN: Self = Self {
        entry: Entry::Open,
        players: Players::Humans,
    };

    /// Joining asks for its PIN.
    pub fn has_pin(self) -> bool {
        self.entry == Entry::Pin
    }

    /// The list row's `pin` field: bit 2 a mission, else bit 0 a PIN, bit 1 bots (0 open, 1 a PIN, 2 bots without a
    /// PIN, 3 bots and a PIN; until 2026-12-07 a room with bots always had a PIN, sent as 2).
    pub fn number(self) -> u8 {
        let pin = match self.entry {
            Entry::Open => 0,
            Entry::Pin => 1,
        };
        let bots = match self.players {
            Players::Humans => 0,
            Players::WithBots => 2,
            Players::Mission { .. } => 4,
        };
        pin | bots
    }
}

/// A friend of the asker who is a member of a room, in [`friend_rooms`]:
/// what joining it from the friend's menu needs (as the list's Join: a PIN
/// asked first, Queue for a full room).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FriendRoom {
    /// The friend's account, as its row of the friend list (`A3 07`) has it.
    pub account_id: u32,
    pub key: u32,
    pub players: u8,
    /// Players a side.
    pub size: u8,
    pub pin: bool,
}

/// A card of the vote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub shown: Shown,
    pub votes: u8,
    /// The asker voted for it.
    pub mine: bool,
}

/// A map as a room shows it: its `maps_dict` id and the mode its match
/// plays, a twist's own (`twist::Played::lobby_number`): what the movie
/// names on a card and on the banner of a match being played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub map_id: MapId,
    pub mode: u8,
    matchup: Option<crate::v026g::faction_wars::Matchup>,
}

impl From<crate::v026g::twist::Played> for Shown {
    fn from(played: crate::v026g::twist::Played) -> Self {
        Self {
            map_id: played.map().id,
            mode: played.lobby_number(),
            matchup: played.matchup(),
        }
    }
}

/// A member of the asker's room, in the order of the room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// The equipment level the game shows for it.
    pub gear: u8,
    pub owner: bool,
    pub me: bool,
    /// In the room's match now.
    pub in_match: bool,
    /// Whether it can play the room's next match as it is now: its active
    /// kit and its equipment level ([`Fit`]).
    pub fit: Fit,
    /// Its game is gone for now (its link silent): it keeps its place for
    /// about 90 s, shown grey (the owner's of 2026-10-18).
    pub away: bool,
    /// Its squad's mark in this room: the pairs whose two members are both
    /// in it numbered 1, 2, ... in the list's order ([`SQUAD_MARKS`] at
    /// most); `None` for one in no pair there (the owner's of 2026-10-31:
    /// squads seen in the room). The wire says none as 0.
    pub squad: Option<u8>,
    pub name: String,
}

/// The most squad marks a room shows: a room's 20 members are 10 pairs.
pub const SQUAD_MARKS: u8 = (MEMBERS_MAX / 2) as u8;

/// A squad mark as one character of the state's `S` row: `0` none, then
/// `1`..`9`, `a` (base 36).
fn squad_mark(squad: Option<u8>) -> char {
    char::from_digit(u32::from(squad_number(squad)), 36).unwrap_or('0')
}

/// A squad mark as the wire's number: 0 none.
fn squad_number(squad: Option<u8>) -> u8 {
    squad.map_or(0, |mark| mark.clamp(1, SQUAD_MARKS))
}

/// A member's kit as its room's next match would take it. One that is not
/// [`Fit::Yes`] counts for no start and is taken out of the room when the
/// match starts without it (the owner's of 2026-10-17: a red mark in the
/// room until then).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Fit {
    #[default]
    Yes = 0,
    /// Its active kit cannot play: no weapon, or too little ammo.
    Kit = 1,
    /// Its equipment level is over the room's max level.
    Gear = 2,
}

/// Only mixed public votes need the boundary between the two rows.
/// A server can have fewer than four ready bot maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MixedBallot {
    pub bots: u8,
    pub bot_cards: u8,
}

/// The asker's room as [`room_state`] tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomView {
    pub mixed: Option<MixedBallot>,
    pub key: u32,
    /// Its level: worked out from its players.
    pub level: u8,
    /// The highest equipment level let in; 0: any, and a private room (it
    /// has none: the movie shows none).
    pub max_level: u8,
    pub size: u8,
    pub wait: u8,
    pub phase: RoomPhase,
    pub secs: u32,
    /// The asker owns it.
    pub owner: bool,
    /// The maps of its pool.
    pub pool: u16,
    /// Changes whenever a member comes or goes: a kick names a place of the
    /// list it was made from.
    pub serial: u32,
    pub kind: RoomKind,
    pub cards: Vec<Card>,
    pub members: Vec<Member>,
    /// What its last match played; none yet.
    pub last: Option<Shown>,
    /// Always 0 since 2026-10-19 (no map is fixed before the start); kept
    /// so the lobby movies of revision 24 and before read the wire.
    pub next_map: u8,
    /// The players it needs before its vote begins (2, 4 or 6; 1 in a
    /// private room (a PIN): its owner starts its match with whoever is in).
    pub min_players: u8,
    /// A room with a lower max level the asker may join now, offered as a
    /// one-click switch.
    pub switch: Option<RoomSwitch>,
    /// The asker came while its room's match is played: seconds until it is
    /// put into it, unless it asks first ([`ROOM_JOIN_MATCH`]); none when it
    /// is in it, or the match takes nobody now.
    pub join_in: Option<u32>,
    /// The asker waits in its room while the match is played and the match
    /// takes nobody now: why (none with [`Self::join_in`]).
    pub join_hold: Option<JoinHold>,
    /// A private room's teams as its owner arranged them: each member's
    /// side (0, 1), in the order of [`Self::members`]; none for an open
    /// room (its sides are drawn at the start).
    pub teams: Option<Vec<u8>>,
    /// A room with bots whose match, being played or the one its vote leads to, has each
    /// player on a side of its own: that match's players in all, humans and bots (the
    /// window shows them as one list of places, not two sides of [`Self::size`]). None: the
    /// room's size a side says its places.
    pub own_players: Option<u8>,
}

/// Why a member waiting in its room cannot go into the room's match being
/// played now (the owner's of 2026-10-20: players are told why). The third
/// field of `J;-1;<why>` in [`room_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum JoinHold {
    /// Another player is on its way into the match: one at a time.
    Joining = 1,
    /// A game of the match is loading; joining opens when it has loaded,
    /// or within 30 s.
    Loading = 2,
    /// 30 s or less are left of it: the member plays the next match.
    LastSeconds = 3,
    /// Its side is full (the room's size a side), or the match takes no
    /// more places.
    Full = 4,
    /// A maintenance is within 30 min: nobody goes into a match.
    Maintenance = 5,
    /// The match is ending (its mode's rule, or its result).
    Ending = 6,
    /// All lifetime roster places were used; leaving cannot free one.
    PlayerLimit = 7,
    /// No game of the match can give a joiner a world now: their last
    /// worlds were refused by the match server's check (since 2026-11-07;
    /// a movie before it shows the row with no reason). The member plays
    /// the room's next match, as for [`Self::PlayerLimit`], or goes in
    /// sooner once an upload passes.
    NoWorld = 8,
    /// The leader of a match with bots where every player is alone has two
    /// thirds of its goal: the member plays the room's next match (a movie
    /// before it shows the row with no reason).
    RaceLate = 9,
}

/// A room to switch to (`W` row of [`room_state`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomSwitch {
    pub key: u32,
    /// Its max level, never 0 (any).
    pub max_level: u8,
    pub players: u8,
    /// Players a side.
    pub size: u8,
    /// Its maker's name.
    pub name: String,
}

/// What the create window starts with ([`room_form`]): the settings of the
/// asker's last room made by hand, or the defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomForm {
    /// The settings are the asker's own (false: the defaults).
    pub saved: bool,
    /// One of [`RoomRules::sizes`].
    pub size: u8,
    /// One of [`RoomRules::min_sides`].
    pub min_side: u8,
    /// 0 (any) to [`RoomRules::level_most`].
    pub max_level: u8,
    /// One of [`RoomRules::waits`].
    pub wait: u8,
    /// By the pool's entries ([`room_pool`]'s order): the entry's map and
    /// weather (its tile in the window) are in. An entry is in the pool made
    /// when its tile is in and its mode is not in [`Self::modes_off`].
    pub tiles_on: Vec<bool>,
    /// The modes left out (`maps::MapMode::mode`).
    pub modes_off: Vec<u8>,
    /// The PIN the window starts with typed, 0 to [`PIN_MAX`]: the last
    /// room's (none: an empty field).
    pub pin: Option<u16>,
    /// Who played the last room's matches.
    pub kind: PrivateKind,
}

/// A map a pool may hold, in [`room_pool`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolEntry {
    pub map_id: MapId,
    /// Of its `maps_dict` entry (`maps::MapMode`).
    pub level: u8,
    pub weather: u8,
    pub mode: u8,
    /// One of the server's experimental maps (`SRP_ROOMS_EXTRA_MAPS`): not
    /// in a room's pool unless its creator adds it.
    pub extra: bool,
    /// The server's bots play it: a room with bots may hold it.
    pub bots: bool,
}

fn row(name: String) -> Ranked {
    Ranked {
        name,
        favourite: None,
    }
}

/// A name fit for a row: no `;`, at most [`ROW_NAME`] bytes; one longer is
/// cut and ends with "…" (the owner's of 2026-10-20: long names shown as
/// cut, not as other names).
pub(super) fn row_name(name: &str) -> String {
    row_name_within(name, ROW_NAME)
}

/// [`row_name`] of at most `most` bytes.
fn row_name_within(name: &str, most: usize) -> String {
    let name = name.replace(';', "_");
    if name.len() <= most {
        return name;
    }
    let mut cut = String::new();
    for c in name.chars() {
        if cut.len() + c.len_utf8() + '…'.len_utf8() > most {
            break;
        }
        cut.push(c);
    }
    cut.push('…');
    cut
}

pub(super) fn rows_at(start: u32, names: Vec<String>) -> Result<ServerMessage, WireError> {
    let rows: Vec<(u32, Ranked)> = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| (start + index as u32, row(name)))
        .collect();
    let rows: Vec<(u32, &Ranked)> = rows.iter().map(|(place, row)| (*place, row)).collect();
    elo_rows(&rows)
}

/// `91` as the answer to `3B 00 <ROOMS_LIST> <count>`:
///
/// - row 0, the header, always there, `place = ROOMS_LIST`: `S1;L;<total>;
///   <my key>`, `my key` the asker's room's (0: none);
/// - row `i` from 1, `place = ROOMS_LIST + i`, a room: `<key>;<level>;<max level>;
///   <size>;<players>;<phase>;<secs>;<map_id>;<pin>;<name>;<bots>;<free>;<own players>;
///   <to play>` (`pin`: [`RoomKind::number`]; `players` humans, `bots`, `free` and `to play`
///   as [`RoomRow`]'s; `own players` empty but in a room that has them,
///   [`RoomRow::own_players`]: a movie before `to play` reads the empty field as none, and each
///   field it knows by its place). The name is cut to what the row's 63 bytes leave it.
///
/// At most `count − 1` rooms and [`LIST_ROWS`]; `total` counts them all.
pub fn room_list(
    rooms: &[RoomRow],
    total: usize,
    my_key: u32,
    count: u8,
) -> Result<ServerMessage, WireError> {
    let most = usize::from(count).saturating_sub(1).min(LIST_ROWS);
    let mut names = vec![format!("{ROOMS_VERSION};L;{total};{my_key}")];
    names.extend(rooms.iter().take(most).map(list_row));
    rows_at(ROOMS_LIST, names)
}

/// A room's row of [`room_list`].
fn list_row(room: &RoomRow) -> String {
    let head = format!(
        "{};{};{};{};{};{};{};{};{};",
        room.key,
        room.level,
        room.max_level,
        room.size,
        room.players,
        room.phase as u8,
        room.secs,
        room.map_id.map_or(0, MapId::get),
        room.kind.number(),
    );
    let own_players = room.own_players.map_or(String::new(), |players| players.to_string());
    let tail = format!(";{};{};{own_players};{}", room.bots, room.free, room.to_play);
    // The counts are never cut: a row past its bytes would lose them.
    let left = super::limits::NAME.saturating_sub(head.len() + tail.len());
    format!("{head}{}{tail}", row_name_within(&room.name, left.min(ROW_NAME)))
}

/// `91` with the asker's room, the answer to its state and to every action
/// on rooms (leave, vote, kick, join, create), `place = ROOM_STATE + i`:
///
/// - in no room: one row, `S1;N;<code>;<queue key>;<place>` ([`RoomCode`];
///   the full room whose queue it waits in and its place there, 1 the
///   first; 0 and 0 when it waits in none);
/// - behind either's first row, with a code that has numbers (since
///   2026-12-23), `X;<a>;<b>`: 18 how many matches with bots run and the
///   most, 20 the seconds left and 0, 22 the members who can play and those
///   the match takes. A movie before it skips the row;
/// - in one: `S1;R;<key>;<level>;<max level>;<size>;<wait>;<phase>;<secs>;<owner>;
///   <pool>;<members>;<serial>;<pin>;<next map>;<min players>;<code>` (`code`
///   as above: why a join of another room, or a room made, left it in this
///   one, or why the room's match did not start), then a row a card, `C;<i>;<map_id>;
///   <votes>;<mine>;<mode>` ([`Card::shown`]: the mode a twist's own), a row a member, `P;<i>;<gear>;<owner>;<me>;
///   <in match>;<fit>;<away>;<name>` (`fit`: [`Fit`]; `away` 1: its game is
///   gone for now), in a private room a row `A;<sides>`, a digit a member
///   in the list's order, its team as the owner arranged it (0, 1;
///   [`RoomView::teams`]), a row `B` in a room made with bots
///   ([`RoomView::bots`]), a row `S;<marks>` when two members of one squad
///   are in it, a character a member in the list's order, its squad's mark
///   ([`Member::squad`]: `0` none, `1`..`9`, `a`), a row
///   `W;<key>;<max level>;<players>;<size>;<name>` when
///   a room of a lower max level would take the asker now ([`RoomSwitch`]),
///   a row `J;<seconds>` when the asker waits to go into its room's match
///   being played ([`RoomView::join_in`]), or `J;-1;<why>` when it waits
///   and the match takes nobody now ([`JoinHold`]; a movie that reads only
///   the seconds takes -1 as no row), `L;<map_id>;<mode>`, the last
///   match's map and the mode it played (`L;0`: none), and `Z;<players>` in a room
///   whose match has each player on a side of its own ([`RoomView::own_players`]; a
///   movie before it skips the row and shows two sides of the room's size).
pub fn room_state(
    room: Option<&RoomView>,
    code: RoomCode,
    queued: Option<(u32, usize)>,
    invitation: Option<&Invitation>,
) -> Result<ServerMessage, WireError> {
    let invited = invitation.map(|invitation| {
        let Invitation { number, secs, map, name } = invitation;
        format!("V;{number};{secs};{};{}", map.get(), row_name(name))
    });
    let Some(room) = room else {
        let (key, place) = queued.unwrap_or((0, 0));
        return rows_at(
            ROOM_STATE,
            std::iter::once(format!("{ROOMS_VERSION};N;{};{key};{place}", code.number()))
                .chain(code.numbers_row())
                .chain(invited)
                .collect(),
        );
    };
    at_most("room cards", room.cards.len(), CARDS_MOST)?;
    at_most("room members", room.members.len(), MEMBERS_MAX)?;
    let mut names = vec![format!(
        "{ROOMS_VERSION};R;{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}",
        room.key,
        room.level,
        room.max_level,
        room.size,
        room.wait,
        room.phase as u8,
        room.secs,
        u8::from(room.owner),
        room.pool,
        room.members.len(),
        room.serial,
        u8::from(room.kind.has_pin()),
        room.next_map,
        room.min_players,
        code.number()
    )];
    if let Some(mixed) = room.mixed {
        names[0].push_str(&format!(";{};{}", mixed.bots, mixed.bot_cards));
    }
    names.extend(code.numbers_row());
    names.extend(room.cards.iter().enumerate().map(|(index, card)| {
        let mut row = format!(
            "C;{index};{};{};{};{}",
            card.shown.map_id,
            card.votes,
            u8::from(card.mine),
            card.shown.mode
        );
        if let Some(matchup) = card.shown.matchup {
            let [left, right] = matchup.factions();
            row.push_str(&format!(";{left};{right}"));
        }
        row
    }));
    names.extend(room.members.iter().enumerate().map(|(index, member)| {
        format!(
            "P;{index};{};{};{};{};{};{};{}",
            member.gear,
            u8::from(member.owner),
            u8::from(member.me),
            u8::from(member.in_match),
            member.fit as u8,
            u8::from(member.away),
            row_name(&member.name)
        )
    }));
    if let Some(teams) = &room.teams {
        let sides: String = teams
            .iter()
            .map(|&side| if side == 0 { '0' } else { '1' })
            .collect();
        names.push(format!("A;{sides}"));
    }
    match room.kind.players {
        Players::WithBots => names.push("B".to_owned()),
        Players::Humans => {}
        // Its map is the one of its card.
        Players::Mission { level } => names.push(format!("M;{level}")),
    }
    if room.members.iter().any(|member| member.squad.is_some()) {
        let marks: String = room
            .members
            .iter()
            .map(|member| squad_mark(member.squad))
            .collect();
        names.push(format!("S;{marks}"));
    }
    if let Some(secs) = room.join_in {
        names.push(format!("J;{secs}"));
    } else if let Some(why) = room.join_hold {
        names.push(format!("J;-1;{}", why as u8));
    }
    if let Some(switch) = &room.switch {
        names.push(format!(
            "W;{};{};{};{};{}",
            switch.key,
            switch.max_level,
            switch.players,
            switch.size,
            row_name(&switch.name)
        ));
    }
    names.push(match room.last {
        Some(last) => format!("L;{};{}", last.map_id, last.mode),
        None => "L;0".to_owned(),
    });
    if let Some(players) = room.own_players {
        names.push(format!("Z;{players}"));
    }
    names.extend(invited);
    rows_at(ROOM_STATE, names)
}

/// A member of a room as the Rooms list's side panel shows it
/// ([`room_members`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListMember {
    pub member: Member,
    /// Its account: a right-click on it asks for its kits by it
    /// (`3D 00 <GEAR_BY_ACCOUNT> <account>`).
    pub account_id: u32,
}

/// `91` as the answer to `3B 00 <ROOM_MEMBERS_BASE + key> 1`, `place =
/// ROOM_MEMBERS_BASE + i`, to anyone (the room chosen in the Rooms list; a
/// room with a PIN too: names are no secret): `S1;G;<key>;<members>`, then
/// two rows a member in the order of the room: `P;<i>;<gear>;<owner>;<me>;
/// <in match>;<fit>;<away>;0;<account>;<squad>` (the state's fields; `0`
/// where its side was, none told since 2026-11-13: the list never shows who
/// plays on which side; `squad` its squad's mark, [`Member::squad`], 0 none),
/// and its whole name alone (up to the 63 bytes a row holds, `;`
/// and all: a name is never cut here). A room gone: `S1;G;<key>;0`, no
/// member.
pub fn room_members(key: u32, members: &[ListMember]) -> Result<ServerMessage, WireError> {
    at_most("room members", members.len(), MEMBERS_MAX)?;
    rows_at(ROOM_MEMBERS_BASE, members_names(key, members))
}

fn members_names(key: u32, members: &[ListMember]) -> Vec<String> {
    let mut names = vec![format!("{ROOMS_VERSION};G;{key};{}", members.len())];
    for (index, seen) in members.iter().enumerate() {
        let member = &seen.member;
        names.push(format!(
            "P;{index};{};{};{};{};{};{};0;{};{}",
            member.gear,
            u8::from(member.owner),
            u8::from(member.me),
            u8::from(member.in_match),
            member.fit as u8,
            u8::from(member.away),
            seen.account_id,
            squad_number(member.squad)
        ));
        names.push(member.name.clone());
    }
    names
}

/// `91` as the answer to `3B 00 <ROOM_POOL_BASE + page> <count>`, `place =
/// that start + i`: `S1;M;<total>;<page>;<bot sizes>;<bot size>;<taking newcomers>;<free for all>`, then a
/// row an entry of that page, `<index>;<map_id>;<level>;<weather>;<mode>;<extra>;<bots>;<offered>`
/// (`bots` 1: [`PoolEntry::bots`]). The entries `offered` (1) first, the maps
/// a private room's pool may hold, which the create window lists: an entry's
/// index is the bit a pool names it by ([`bits_start`]). Then the maps no
/// create window lists (`shown`, `offered` 0: Catch the Battery's and Arms Race's,
/// which a free-for-all card may draw), their indices after the offered ones, a bit of none:
/// the movie names and draws every card, room and match by this list, and
/// a card on a map not in it was empty (Military Warehouses, 2026-11-27).
/// A movie of before reads the first seven fields, and lists the shown ones
/// in its create window too. `bot sizes` are the team sizes a room with bots may have
/// ([`PvbRules::sizes`], `.` between them), `bot size` the one its create window shows first,
/// and since 2026-12-23 `taking newcomers` those whose match takes players who come while it is
/// played ([`PvbRules::sizes_taking_newcomers`], empty for none), `free for all` the players in
/// all its free-for-all is filled to, whatever the team size (empty: the server has no such match
/// with bots).
pub fn room_pool(
    offered: &[PoolEntry],
    shown: &[PoolEntry],
    page: u8,
) -> Result<ServerMessage, WireError> {
    rows_at(
        ROOM_POOL_BASE + u32::from(page),
        pool_names(offered, shown, page),
    )
}

fn pool_names(offered: &[PoolEntry], shown: &[PoolEntry], page: u8) -> Vec<String> {
    let first = usize::from(page) * POOL_PAGE_ROWS;
    let total = offered.len() + shown.len();
    let pvb = &rules().pvb;
    let dotted = |sizes: &mut dyn Iterator<Item = u8>| sizes.map(|size| size.to_string()).collect::<Vec<_>>().join(".");
    let mut names = vec![format!(
        "{ROOMS_VERSION};M;{total};{page};{};{};{};{}",
        dotted(&mut pvb.sizes.iter().copied()),
        pvb.default_size,
        dotted(&mut pvb.sizes_taking_newcomers()),
        pvb.ffa.as_ref().map_or(String::new(), |ffa| ffa.default().to_string())
    )];
    names.extend(
        offered
            .iter()
            .map(|entry| (entry, true))
            .chain(shown.iter().map(|entry| (entry, false)))
            .enumerate()
            .skip(first)
            .take(POOL_PAGE_ROWS)
            .map(|(index, (entry, offered))| {
                format!(
                    "{index};{};{};{};{};{};{};{}",
                    entry.map_id,
                    entry.level,
                    entry.weather,
                    entry.mode,
                    u8::from(entry.extra),
                    u8::from(entry.bots),
                    u8::from(offered)
                )
            }),
    );
    names
}

/// `91` as the answer to `3B 00 <ROOM_FORM> 1`, `place = ROOM_FORM + i`:
/// `S1;F;<saved>;<size>;<min side>;<max level>;<wait>;<modes off>;<pin>;<bots>;<version>`
/// (`saved` 1: the asker's own settings, 0: the defaults; `modes off` the
/// modes left out, `,` between them, empty for none; `pin` its 4 digits,
/// empty for none; since 2026-12-23 `bots` the team size of a last room with
/// bots, 0 for one of players alone, and `version` the free-for-all's
/// chosen in it, as [`RoomCreate`] names it, 0 for any; each new field
/// last, so a movie of before reads the row as it did), then
/// a row a chunk of 16 entries
/// of the pool, `E;<chunk>;<bits>`: entry `chunk × 16 + b`'s tile is in by
/// bit `b` ([`RoomForm::tiles_on`]), every chunk the pool has (one at least).
pub fn room_form(form: &RoomForm) -> Result<ServerMessage, WireError> {
    at_most("room form entries", form.tiles_on.len(), POOL_BITS)?;
    rows_at(ROOM_FORM, form_names(form))
}

fn form_names(form: &RoomForm) -> Vec<String> {
    let modes: Vec<String> = form.modes_off.iter().map(u8::to_string).collect();
    let (bots, version) = match form.kind {
        PrivateKind::Players => (0, 0),
        PrivateKind::WithBots { size, version } => (size, version.and_then(version_number).unwrap_or(0)),
    };
    let mut names = vec![format!(
        "{ROOMS_VERSION};F;{};{};{};{};{};{};{};{bots};{version}",
        u8::from(form.saved),
        form.size,
        form.min_side,
        form.max_level,
        form.wait,
        modes.join(","),
        form.pin.map_or(String::new(), |pin| format!("{pin:04}"))
    )];
    let chunk = BITS_PER_CHUNK as usize;
    let chunks = form.tiles_on.len().div_ceil(chunk).max(1);
    names.extend((0..chunks).map(|index| {
        let bits = form
            .tiles_on
            .iter()
            .skip(index * chunk)
            .take(chunk)
            .enumerate()
            .filter(|&(_, &on)| on)
            .fold(0_u32, |bits, (b, _)| bits | 1 << b);
        format!("E;{index};{bits}")
    }));
    names
}

/// `91` as the answer to `3B 00 <ROOM_FRIENDS> 1`, `place = ROOM_FRIENDS +
/// i`: `S1;Y;<count>`, then a row a friend of the asker who is a member of
/// a room (not one waiting in its queue; not of the asker's own room),
/// `<account id>;<key>;<players>;<size>;<pin>`. At most [`FRIEND_ROWS`].
pub fn friend_rooms(friends: &[FriendRoom]) -> Result<ServerMessage, WireError> {
    at_most("friends in rooms", friends.len(), FRIEND_ROWS)?;
    rows_at(ROOM_FRIENDS, friend_names(friends))
}

fn friend_names(friends: &[FriendRoom]) -> Vec<String> {
    let mut names = vec![format!("{ROOMS_VERSION};Y;{}", friends.len())];
    names.extend(friends.iter().map(|friend| {
        format!(
            "{};{};{};{};{}",
            friend.account_id,
            friend.key,
            friend.players,
            friend.size,
            u8::from(friend.pin)
        )
    }));
    names
}

/// `91` as the answer to a bits request: `S1;B;<chunk>;<entries in>`, at
/// [`ROOM_BITS_BASE`].
pub fn bits_answer(chunk: u8, entries: u32) -> Result<ServerMessage, WireError> {
    rows_at(
        ROOM_BITS_BASE,
        vec![format!("{ROOMS_VERSION};B;{chunk};{entries}")],
    )
}

/// `91` as the answer to a PIN request: `S1;K;1`, at [`ROOM_PIN_BASE`].
pub fn pin_answer() -> Result<ServerMessage, WireError> {
    rows_at(ROOM_PIN_BASE, vec![format!("{ROOMS_VERSION};K;1")])
}

/// What [`room_offer`] says of a join (`presets.md`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferKind {
    /// No popup: join as it is (a room of any max level, no preset that
    /// fits higher, or no room).
    None = 0,
    /// The room allows more than the kits: a preset higher than the gear
    /// fits ("Enter anyway" or "Switch and enter").
    Higher = 1,
    /// The gear is over the room's max level and a preset fits ("Exit" or
    /// "Switch and enter").
    Fits = 2,
    /// The kit a match would take can not play, and another preset that
    /// can fits ("Exit" or "Switch and enter").
    Unfit = 3,
    /// Another room is busy but the player has no suitable saved preset.
    /// They can change gear in the lobby or enter the empty room.
    Manual = 4,
}

/// What the room of an offer is to the request ([`RoomOffer::about`]).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferRoom {
    /// The room the join goes into (for Play, the one it takes): "Enter
    /// anyway" or "Exit" beside "Switch and enter".
    Entered = 0,
    /// Play would queue in its own bracket; the room is of the other one,
    /// with a place for the preset offered (the owner's of 2026-10-30):
    /// "Queue" (Play as it is) beside "Switch and enter".
    InsteadOfQueue = 1,
    /// Play would put the party in an empty room. A different preset can
    /// take the named room directly or wait in its queue.
    InsteadOfEmpty { players: u8 } = 2,
    QueueInsteadOfEmpty { players: u8 } = 3,
}

/// What [`room_offer`] says of a join (or Play).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomOffer {
    /// The proposed room, or zero when there is no offer.
    pub key: u32,
    pub kind: OfferKind,
    /// 1 to [`PRESET_COUNT`] and its gear level; 0 and 0 for none.
    pub preset: u8,
    pub level: u8,
    /// The asker's gear now.
    pub gear: u8,
    /// The room's max level.
    pub max_level: u8,
    pub about: OfferRoom,
}

/// The answer to `3B 00 <ROOM_OFFER_BASE + asked>`, one row at that start:
/// `S1;O;<key>;<kind>;<preset>;<level>;<gear>;<max level>;<about>` (the
/// fields of [`RoomOffer`]). Alternatives to an empty room append the
/// proposed room's human count after `about` (2 to join, 3 to queue).
pub fn room_offer(asked: u32, offer: &RoomOffer) -> Result<ServerMessage, WireError> {
    rows_at(
        ROOM_OFFER_BASE + asked.min(ROOM_KEY_MAX),
        vec![offer_name(offer)],
    )
}

fn offer_name(offer: &RoomOffer) -> String {
    let about = match offer.about {
        OfferRoom::Entered => "0".to_owned(),
        OfferRoom::InsteadOfQueue => "1".to_owned(),
        OfferRoom::InsteadOfEmpty { players } => format!("2;{players}"),
        OfferRoom::QueueInsteadOfEmpty { players } => format!("3;{players}"),
    };
    format!(
        "{ROOMS_VERSION};O;{};{};{};{};{};{};{}",
        offer.key,
        offer.kind as u8,
        offer.preset,
        offer.level,
        offer.gear,
        offer.max_level,
        about
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::cowboy::Variation;

    /// A create in one text: its PIN, its kind and exactly the entries chosen, read back as
    /// written; a player's search is none; anything else after its start is refused.
    #[test]
    fn a_create_text_is_read_back_and_a_search_is_none() {
        let pool = (0..219)
            .filter(|index| index % 3 != 0)
            .fold(PoolPick::default(), PoolPick::with);
        let create = RoomCreate {
            pin: Some(42),
            kind: PrivateKind::WithBots { size: 10, version: None },
            pool,
        };
        let text = create.text();
        assert!(text.starts_with("S1C;B0042;6b"), "{text}");
        assert!(text.ends_with(";10"), "{text}");
        assert_eq!(text.len(), CREATE_TEXT.len() + 6 + 55 + 3);
        assert_eq!(RoomCreate::parse(&text), Some(Ok(create)));
        let read = RoomCreate::parse(&text).unwrap().unwrap().pool;
        assert!((0..POOL_BITS).all(|index| read.has(index) == (index < 219 && index % 3 != 0)));
        assert_eq!(
            RoomCreate::parse("S1C;P9999;1"),
            Some(Ok(RoomCreate {
                pin: Some(9999),
                kind: PrivateKind::Players,
                pool: PoolPick::default().with(0),
            }))
        );
        // A room with bots without a PIN (the owner's of 2026-12-07), and back.
        let open_bots = RoomCreate {
            pin: None,
            kind: PrivateKind::WithBots { size: 8, version: None },
            pool: PoolPick::default().with(0).with(5),
        };
        assert_eq!(open_bots.text(), "S1C;B;12;8");
        assert_eq!(RoomCreate::parse("S1C;B;12;8"), Some(Ok(open_bots)));
        // Its free-for-all's version by its number in the lobby, Roulette's three one.
        let of = |version| RoomCreate { kind: PrivateKind::WithBots { size: 8, version: Some(version) }, ..open_bots };
        for (version, number) in [
            (Pick::Plain, 8),
            (Pick::Racket, 9),
            (Pick::Cowboy(Variation::Colt), 10),
            (Pick::Cowboy(Variation::WinchesterAndColt), 11),
            (Pick::Roulette, 16),
            (Pick::Pistols, 18),
            (Pick::CatchTheBattery, 19),
            (Pick::ArmsRace, 20),
        ] {
            let text = format!("S1C;B;12;8;{number}");
            assert_eq!(of(version).text(), text);
            assert_eq!(RoomCreate::parse(&text), Some(Ok(of(version))), "{text}");
        }
        for text in ["S1C;B;12;8;14", "S1C;B;12;8;15"] {
            assert_eq!(RoomCreate::parse(text), Some(Ok(of(Pick::Roulette))), "{text}");
        }
        // Read as it is: the server refuses a room of players alone without one.
        assert_eq!(
            RoomCreate::parse("S1C;P;1").map(|create| create.map(|create| create.pin)),
            Some(Ok(None))
        );
        assert_eq!(
            RoomCreate::parse("S1C;P0000;8F")
                .unwrap()
                .unwrap()
                .pool
                .of(&[0, 1, 2, 3, 4, 5, 6, 7]),
            [3, 4, 5, 6, 7]
        );
        assert_eq!(RoomCreate::parse("Bob"), None);
        assert_eq!(RoomCreate::parse("S1;R"), None);
        let too_long = format!("S1C;P1234;{}", "f".repeat(POOL_BITS / 4 + 1));
        for bad in [
            "S1C;",
            "S1C;P1234",
            "S1C;P1234;",
            "S1C;X1234;1",
            "S1C;P123;1",
            "S1C;P12345;1",
            "S1C;P12a4;1",
            "S1C;-;1",
            "S1C;P1234;1g",
            "S1C;P1234;1;2",
            "S1C;B1234;1",
            "S1C;B1234;1;",
            "S1C;B1234;1;100",
            "S1C;B1234;1;+8",
            "S1C;B1234;1;8;",
            "S1C;B1234;1;8;2",
            "S1C;B1234;1;8;17",
            "S1C;B1234;1;8;100",
            "S1C;B1234;1;8;8;8",
            "S1C;P1234;1;8",
            &too_long,
        ] {
            assert_eq!(RoomCreate::parse(bad), Some(Err(BadCreate)), "{bad}");
        }
    }

    /// The lobby movie votes at these starts and draws as many cards
    /// (`RoomsWire.VOTE`, `RoomsWire.CARDS_MOST`): the two ship together.
    #[test]
    fn the_movie_votes_on_the_cards_the_server_deals() {
        let wire = include_str!("../../../../../flash/lobby_menu/src/survarium/rooms/RoomsWire.as");
        assert!(wire.contains("public static const FIRST:int = 2060000000;"));
        let vote = format!("public static const VOTE:int = FIRST + {};", ROOM_VOTE_BASE - ROOMS_FIRST);
        assert!(wire.contains(&vote), "{vote}");
        let cards = format!("public static const CARDS_MOST:int = {CARDS_MOST};");
        assert!(wire.contains(&cards), "{cards}");
        let level = format!("public static const LEVEL:int = FIRST + {};", ROOM_LEVEL_BASE - ROOMS_FIRST);
        assert!(wire.contains(&level), "{level}");
        for (name, start) in [("INVITEES", ROOM_INVITEES), ("ACCEPT", ROOM_ACCEPT_BASE), ("DECLINE", ROOM_DECLINE_BASE)] {
            let line = format!("public static const {name}:int = FIRST + {};", start - ROOMS_FIRST);
            assert!(wire.contains(&line), "{line}");
        }
    }

    #[test]
    fn every_start_is_one_request_and_inside_an_int() {
        const {
            assert!(ROOMS_FIRST > super::super::PVB_CHOOSE_LAST);
            assert!(ROOMS_LAST <= i32::MAX as u32);
        }
        assert_eq!(
            room_request(ROOMS_LIST, 31),
            Some(RoomRequest::List { count: 31 })
        );
        assert_eq!(room_request(ROOM_STATE, 1), Some(RoomRequest::State));
        assert_eq!(room_request(ROOM_LEAVE, 1), Some(RoomRequest::Leave));
        assert_eq!(room_request(ROOM_PLAY, 1), Some(RoomRequest::Play));
        // The cards' votes past the room with bots, before the kicks;
        // where the three cards' were (3 to 5) nothing, then Play.
        const {
            assert!(ROOM_CREATE_BOTS < ROOM_VOTE_BASE);
            assert!(ROOM_VOTE_BASE + (CARDS_MOST as u32) <= ROOM_KICK_BASE);
        }
        for card in 0..CARDS_MOST as u8 {
            assert_eq!(
                room_request(ROOM_VOTE_BASE + u32::from(card), 1),
                Some(RoomRequest::Vote { card })
            );
        }
        assert_eq!(room_request(ROOM_VOTE_BASE - 1, 1), None);
        assert_eq!(room_request(ROOM_VOTE_BASE + CARDS_MOST as u32, 1), None);
        for retired in ROOM_LEAVE + 1..ROOM_PLAY {
            assert_eq!(room_request(retired, 1), None);
        }
        // Play and leaving a queue; then nothing up to the pool.
        assert_eq!(ROOM_LEAVE + 4, ROOM_PLAY);
        assert_eq!(ROOM_PLAY + 1, ROOM_UNQUEUE);
        assert_eq!(ROOM_UNQUEUE + 1, ROOM_JOIN_MATCH);
        assert_eq!(
            room_request(ROOM_JOIN_MATCH, 1),
            Some(RoomRequest::JoinMatch)
        );
        // The create window's settings, then the pool.
        assert_eq!(ROOM_JOIN_MATCH + 1, ROOM_FORM);
        assert_eq!(room_request(ROOM_FORM, 1), Some(RoomRequest::Form));
        assert_eq!(ROOM_FORM + 1, ROOM_POOL_BASE);
        assert_eq!(
            room_request(ROOM_POOL_BASE + POOL_PAGES - 1, 31),
            Some(RoomRequest::Pool { page: POOL_PAGES as u8 - 1 })
        );
        // The room chat past the pool's pages, before the kicks.
        const {
            assert!(ROOM_POOL_BASE + POOL_PAGES <= ROOM_CHAT);
            assert!(ROOM_CHAT < ROOM_KICK_BASE);
        }
        assert_eq!(room_request(ROOM_CHAT, 1), Some(RoomRequest::Chat));
        assert_eq!(room_request(ROOM_CHAT + 1, 1), None);
        // The friends' rooms: after the pool's last page, before the kicks.
        const { assert!(ROOM_POOL_BASE + POOL_PAGES <= ROOM_FRIENDS && ROOM_FRIENDS < ROOM_KICK_BASE) };
        assert_eq!(room_request(ROOM_FRIENDS, 1), Some(RoomRequest::Friends));
        assert_eq!(room_request(ROOM_FRIENDS - 1, 1), None);
        assert_eq!(ROOM_FRIENDS + 1, ROOM_START);
        assert_eq!(room_request(ROOM_START, 1), Some(RoomRequest::Start));
        // A private room with bots, next.
        assert_eq!(ROOM_START + 1, ROOM_CREATE_BOTS);
        assert_eq!(
            room_request(ROOM_CREATE_BOTS, 1),
            Some(RoomRequest::CreateWithBots)
        );
        // A mission room's difficulties, before the votes.
        assert_eq!(ROOM_CREATE_BOTS + 1, ROOM_LEVEL_BASE);
        const { assert!(ROOM_LEVEL_BASE + (LEVELS_MOST as u32) <= ROOM_VOTE_BASE) };
        for level in 0..LEVELS_MOST {
            assert_eq!(room_request(ROOM_LEVEL_BASE + u32::from(level), 1), Some(RoomRequest::Level { level }));
        }
        assert_eq!(room_request(ROOM_LEVEL_BASE + u32::from(LEVELS_MOST), 1), None);
        // The moves: after the PINs, before the joins.
        const {
            assert!(ROOM_PIN_BASE + (PIN_MAX as u32) < ROOM_MOVE_BASE);
            assert!(ROOM_MOVE_BASE + MEMBERS_MAX as u32 * KICK_CHECKS <= ROOM_JOIN_BASE);
        }
        assert_eq!(
            room_request(move_start(19, 1000), 1),
            Some(RoomRequest::Move {
                place: 19,
                check: 1000 % KICK_CHECKS
            })
        );
        assert_eq!(
            room_request(move_start(0, 0), 1),
            Some(RoomRequest::Move { place: 0, check: 0 })
        );
        assert_eq!(room_request(move_start(19, KICK_CHECKS - 1) + 1, 1), None);
        assert_eq!(
            room_request(kick_start(19, 1000), 1),
            Some(RoomRequest::Kick {
                place: 19,
                check: 1000 % KICK_CHECKS
            })
        );
        // The kicks end where the PINs begin.
        assert_eq!(kick_start(19, KICK_CHECKS - 1) + 1, ROOM_PIN_BASE);
        assert_eq!(
            room_request(ROOM_PIN_BASE, 1),
            Some(RoomRequest::Pin { pin: 0 })
        );
        assert_eq!(
            room_request(ROOM_PIN_BASE + 9999, 1),
            Some(RoomRequest::Pin { pin: 9999 })
        );
        assert_eq!(room_request(ROOM_JOIN_BASE, 1), None);
        assert_eq!(
            room_request(ROOM_JOIN_BASE + ROOM_KEY_MAX, 1),
            Some(RoomRequest::Join { key: ROOM_KEY_MAX })
        );
        assert_eq!(room_request(ROOM_UNQUEUE, 1), Some(RoomRequest::Unqueue));
        assert_eq!(
            room_request(ROOM_QUEUE_BASE + 7, 1),
            Some(RoomRequest::Queue { key: 7 })
        );
        assert_eq!(room_request(ROOM_QUEUE_BASE, 1), None);
        // Who is in a room: after the queues, below the pool's bits.
        assert_eq!(ROOM_QUEUE_BASE + ROOM_KEY_MAX + 1, ROOM_MEMBERS_BASE);
        const { assert!(ROOM_MEMBERS_BASE + ROOM_KEY_MAX < ROOM_BITS_BASE) };
        assert_eq!(room_request(ROOM_MEMBERS_BASE, 1), None);
        assert_eq!(
            room_request(ROOM_MEMBERS_BASE + ROOM_KEY_MAX, 1),
            Some(RoomRequest::Members { key: ROOM_KEY_MAX })
        );
        assert_eq!(
            room_request(bits_start(15, 0xFFFF), 1),
            Some(RoomRequest::Bits {
                chunk: 15,
                bits: 0xFFFF
            })
        );
        // 512 entries, and the chunks' starts end below the create's.
        assert_eq!(POOL_BITS, 512);
        const { assert!(ROOM_BITS_BASE + CHUNKS * (1 << BITS_PER_CHUNK) <= ROOM_CREATE_BASE) };
        assert_eq!(room_request(bits_start(CHUNKS as u8 - 1, 0xFFFF) + 1, 1), None);
        assert_eq!(room_request(ROOMS_LAST, 1), None);
        assert_eq!(room_request(ROOMS_FIRST - 1, 1), None);
    }

    #[test]
    fn a_create_code_carries_its_spec_and_back() {
        let rules = rules();
        for size in rules.sizes.clone() {
            for max_level in [0, 5, rules.level_most] {
                for wait in rules.waits.iter().copied() {
                    for entry in [Entry::Open, Entry::Pin] {
                        for min_side in rules.min_sides.clone() {
                            let spec = RoomSpec {
                                size,
                                max_level,
                                wait,
                                min_side,
                            };
                            let start = create_start(spec, entry);
                            assert!(start <= ROOMS_LAST);
                            let request = RoomRequest::Create { spec, entry };
                            assert_eq!(room_request(start, 1), Some(request));
                        }
                    }
                }
            }
        }
        // The one code of the movies before the create in one request (their RoomsWire.CREATE_PIN):
        // the defaults and a PIN.
        let spec = RoomSpec {
            size: 8,
            max_level: 0,
            wait: 30,
            min_side: 1,
        };
        assert_eq!(
            create_start(spec, Entry::Pin),
            ROOM_CREATE_BASE + ((2 * 16 * 10 + 3) * 2 + 1) * 3
        );
    }

    #[test]
    fn the_rules_name_a_missing_key() {
        let config = super::super::super::game_data::file(RULES_PATH);
        let Ok(ConfigValue::Named(mut entries)) = ConfigValue::parse(config) else {
            panic!("a table")
        };
        entries.retain(|(key, _)| key != "vote_s");
        let config = ConfigValue::Named(entries).to_bytes().expect("a config");
        assert_eq!(
            RoomRules::parse(&config),
            Err(format!("{RULES_PATH}: no `vote_s`"))
        );
    }

    /// The rules' `pvb` table of the test data (`rooms.tsv`), its entries changed by `edit`, read.
    fn pvb_rules_with(edit: impl FnOnce(&mut Vec<(String, ConfigValue)>)) -> Result<RoomRules, String> {
        let config = super::super::super::game_data::file(RULES_PATH);
        let Ok(ConfigValue::Named(mut entries)) = ConfigValue::parse(config) else {
            panic!("a table")
        };
        let Some((_, ConfigValue::Named(pvb))) = entries.iter_mut().find(|(key, _)| key == "pvb") else {
            panic!("a pvb table")
        };
        edit(pvb);
        RoomRules::parse(&ConfigValue::Named(entries).to_bytes().expect("a config"))
    }

    fn sizes(list: &[i32]) -> ConfigValue {
        ConfigValue::Indexed(list.iter().map(|&n| ConfigValue::Integer(n)).collect())
    }

    /// Free for All's two keys: both, read into one value; neither, as game data made before them
    /// is, reads as no Free for All size with every other rule as it was; one alone, an empty
    /// list, a size outside 2 to 20 or a default none of them is refused at load, naming the key.
    #[test]
    fn free_for_alls_sizes_come_together_or_not_at_all() {
        let ffa = rules().pvb.ffa.clone().expect("the test data's Free for All sizes");
        assert_eq!((ffa.sizes(), ffa.default()), (&[8, 10][..], 10));
        // Today's team sizes. 10 a side was one until 2026-12-23: such a match gives its 20 places at its start and takes
        // no newcomer.
        assert_eq!((rules().pvb.sizes.as_slice(), rules().pvb.default_size), (&[6, 8][..], 8));
        let without = pvb_rules_with(|pvb| pvb.retain(|(key, _)| !key.starts_with("ffa_"))).expect("older data loads");
        assert_eq!(without.pvb.ffa, None);
        assert_eq!(RoomRules { pvb: PvbRules { ffa: Some(ffa), ..without.pvb.clone() }, ..without }, *rules());
        let together = format!("{RULES_PATH}: `pvb/ffa_sizes` and `pvb/ffa_default_size` come together");
        for alone in ["ffa_sizes", "ffa_default_size"] {
            assert_eq!(pvb_rules_with(|pvb| pvb.retain(|(key, _)| key != alone)), Err(together.clone()), "{alone}");
        }
        let refused = |list: &[i32], default: i32| {
            pvb_rules_with(|pvb| {
                for (key, value) in pvb.iter_mut() {
                    match key.as_str() {
                        "ffa_sizes" => *value = sizes(list),
                        "ffa_default_size" => *value = ConfigValue::Integer(default),
                        _ => {}
                    }
                }
            })
            .err()
        };
        let why = |what: &str| Some(format!("{RULES_PATH}: `pvb/ffa_sizes`: {what}"));
        assert_eq!(refused(&[], 10), why("no size"));
        assert_eq!(refused(&[1, 10], 10), why("1 is not 2 to 20 players"));
        assert_eq!(refused(&[8, 21], 8), why("21 is not 2 to 20 players"));
        assert_eq!(refused(&[8, 10], 6), why("the default 6 is none of [8, 10]"));
        assert_eq!(refused(&[2, 20], 20), None);
    }

    /// The lobby movie's sides of each mode (`Modes.tsv`, the size menu and the rooms window
    /// read them) are the server's: the sides of the mode each lobby number plays.
    #[test]
    fn the_movies_modes_have_the_servers_sides() {
        use crate::v026g::twist::LobbyMode;
        let table = include_str!("../../../../../flash/lobby_menu/tables/survarium/rooms/Modes.tsv");
        let mut rows = 0;
        for line in table.lines().filter_map(|line| line.strip_prefix("MODES\t")) {
            let cells: Vec<&str> = line.split('\t').collect();
            let number: u8 = cells[0].parse().unwrap();
            let mode = LobbyMode::of_number(number).unwrap_or_else(|| panic!("mode {number}"));
            let sides = match mode.mode().sides() {
                Sides::Teams => "teams",
                Sides::Own => "own",
            };
            assert_eq!(cells.get(3).copied(), Some(sides), "mode {number}");
            rows += 1;
        }
        assert_eq!(rows, LobbyMode::ALL.len());
    }

    /// A room's state without an own-sides match is the rows of before, which every movie reads
    /// as it did; with one, a last row `Z;<players>` that a movie before it skips.
    #[test]
    fn an_own_sides_match_adds_its_players_as_a_last_row() {
        use crate::v026g::lobby::client_model::{Client, Decoded};
        let view = RoomView {
            mixed: None,
            key: 7,
            level: 3,
            max_level: 0,
            size: 8,
            wait: 30,
            phase: RoomPhase::Waiting,
            secs: 0,
            owner: true,
            pool: 12,
            serial: 5,
            kind: RoomKind { entry: Entry::Pin, players: Players::WithBots },
            cards: vec![Card {
                shown: Shown { map_id: MapId::new(61), mode: 2, matchup: None },
                votes: 0,
                mine: false,
            }],
            members: vec![Member {
                gear: 3,
                owner: true,
                me: true,
                in_match: false,
                fit: Fit::Yes,
                away: false,
                squad: None,
                name: "Alice".to_owned(),
            }],
            last: None,
            next_map: 0,
            min_players: 1,
            switch: None,
            join_in: None,
            join_hold: None,
            teams: Some(vec![0]),
            own_players: None,
        };
        let mut client = Client::signed_in();
        let mut names = |view: &RoomView| match client.receive(&room_state(Some(view), RoomCode::None, None, None).unwrap()).unwrap() {
            Decoded::EloList(rows) => rows.into_iter().map(|row| row.0).collect::<Vec<String>>(),
            other => panic!("not a ranking list: {other:?}"),
        };
        let before = ["S1;R;7;3;0;8;30;0;0;1;12;1;5;1;0;1;0", "C;0;61;0;0;2", "P;0;3;1;1;0;0;0;Alice", "A;0", "B", "L;0"];
        assert_eq!(names(&view), before);
        let own = names(&RoomView { own_players: Some(10), ..view });
        assert_eq!(own[..before.len()], before);
        assert_eq!(own[before.len()..], ["Z;10"]);
    }

    /// The rows the rooms window is checked on (`scripts/rooms-start/server_rows.tsv`, read by RoomsHarness's
    /// `checkServerRows` and `checkAsks`) are the server's own: `<case>\t<place>\t<row>`, as a game is handed them.
    /// The last case goes the other way, the window's create as the server reads it. A row changed on purpose:
    /// `SRP_WRITE_GOLDEN=<that file> cargo test -p survarium --lib the_rows_the_rooms_window_is_checked_on`.
    #[test]
    fn the_rows_the_rooms_window_is_checked_on_are_the_servers() {
        use crate::v026g::lobby::client_model::{Client, Decoded};
        let mut client = Client::signed_in();
        let mut text = String::from("case\tplace\trow\n");
        let mut told = |case: &str, message: Result<ServerMessage, WireError>| match client.receive(&message.unwrap()).unwrap() {
            Decoded::EloList(rows) => {
                for (row, place, ..) in rows {
                    text.push_str(&format!("{case}\t{place}\t{row}\n"));
                }
            }
            other => panic!("not a ranking list: {other:?}"),
        };

        // Rudnya's Batteries by day and in the evening, Team Deathmatch, Freeze Tag, which the bots do not play, and the
        // free-for-all; then a map only shown.
        let entry = |id: u16, weather: u8, mode: u8, bots: bool| PoolEntry {
            map_id: MapId::new(id),
            level: 1,
            weather,
            mode,
            extra: false,
            bots,
        };
        let offered =
            [entry(61, 1, 2, true), entry(63, 3, 2, true), entry(117, 1, 4, true), entry(114, 1, 12, false), entry(46, 1, 8, true)];
        told("pool", room_pool(&offered, &[entry(600, 1, 19, false)], 0));

        // The last room: with bots, without the evening and Team Deathmatch; of players alone.
        let form = RoomForm {
            saved: true,
            size: 8,
            min_side: 1,
            max_level: 0,
            wait: 30,
            tiles_on: vec![true, false, true, true, true],
            modes_off: vec![4],
            pin: Some(42),
            kind: PrivateKind::WithBots { size: 6, version: Some(Pick::Pistols) },
        };
        told("form.bots", room_form(&form));
        let players =
            RoomForm { tiles_on: vec![true; 5], modes_off: Vec::new(), pin: None, kind: PrivateKind::Players, ..form };
        told("form.players", room_form(&players));

        // Nothing wrong, and each reason a match does not start or a room with bots is not made, out of a room and in one.
        let member = |name: &str, owner: bool| Member {
            gear: 3,
            owner,
            me: owner,
            in_match: false,
            fit: Fit::Yes,
            away: false,
            squad: None,
            name: name.to_owned(),
        };
        let view = RoomView {
            mixed: None,
            key: 1001,
            level: 3,
            max_level: 0,
            size: 8,
            wait: 30,
            phase: RoomPhase::Waiting,
            secs: 0,
            owner: true,
            pool: 5,
            serial: 1,
            kind: RoomKind { entry: Entry::Open, players: Players::WithBots },
            cards: [(61, 2), (63, 2), (117, 4), (46, 18)]
                .map(|(id, mode)| Card { shown: Shown { map_id: MapId::new(id), mode, matchup: None }, votes: 0, mine: false })
                .into(),
            members: vec![member("Alice", true), member("Bob", false), member("Carol", false)],
            last: None,
            next_map: 0,
            min_players: 1,
            switch: None,
            join_in: None,
            join_hold: None,
            teams: Some(vec![0, 1, 0]),
            own_players: None,
        };
        for code in [
            RoomCode::None,
            RoomCode::BotsAtLimit { running: 5, most: 5 },
            RoomCode::BotsNotReady,
            RoomCode::BotsPause { secs: 245 },
            RoomCode::NotMade,
            RoomCode::TooFew { ready: 1, needed: 2 },
            RoomCode::TooManyForMission { ready: 4, most: 3 },
        ] {
            told(&format!("out.{}", code.number()), room_state(None, code, None, None));
            told(&format!("in.{}", code.number()), room_state(Some(&view), code, None, None));
        }

        // Two rooms with bots in their matches: one a newcomer plays in, one where they wait for the next.
        let row = RoomRow {
            key: 1001,
            level: 3,
            max_level: 0,
            size: 8,
            players: 3,
            phase: RoomPhase::InMatch,
            secs: 65,
            map_id: Some(MapId::new(61)),
            kind: view.kind,
            name: "Alice".to_owned(),
            bots: 13,
            free: 13,
            own_players: None,
            to_play: 4,
        };
        let next = RoomRow { key: 1002, name: "Dave".to_owned(), to_play: 0, ..row.clone() };
        told("list", room_list(&[row, next], 2, 0, 32));

        // Arms Race on the first map of the pool, 8 a side, anyone may join.
        let create = "S1C;B;1;8;20";
        let made = RoomCreate {
            pin: None,
            kind: PrivateKind::WithBots { size: 8, version: Some(Pick::ArmsRace) },
            pool: PoolPick::default().with(0),
        };
        assert_eq!(RoomCreate::parse(create), Some(Ok(made)));
        text.push_str(&format!("create\t0\t{create}\n"));

        if let Some(path) = std::env::var_os("SRP_WRITE_GOLDEN") {
            std::fs::write(path, &text).unwrap();
            return;
        }
        assert!(
            text == include_str!("../../../../../scripts/rooms-start/server_rows.tsv"),
            "the server writes other rows than the rooms window is checked on (scripts/rooms-start/server_rows.tsv):\n{text}"
        );
    }

    /// The list's row of a room keeps each field at its place: an own sides' match's players, empty in any other, then how
    /// many would play. A long name gives way to the counts after it.
    #[test]
    fn a_list_row_ends_with_who_would_play_and_never_loses_its_counts() {
        let row = RoomRow {
            key: 1234,
            level: 3,
            max_level: 15,
            size: 8,
            players: 3,
            phase: RoomPhase::InMatch,
            secs: 65,
            map_id: Some(MapId::new(61)),
            kind: RoomKind::OPEN,
            name: "Level 3".to_owned(),
            bots: 7,
            free: 10,
            own_players: None,
            to_play: 4,
        };
        let phase = RoomPhase::InMatch as u8;
        assert_eq!(list_row(&row), format!("1234;3;15;8;3;{phase};65;61;0;Level 3;7;10;;4"));
        let own = RoomRow { own_players: Some(10), ..row };
        assert_eq!(list_row(&own), format!("1234;3;15;8;3;{phase};65;61;0;Level 3;7;10;10;4"));
        let widest = RoomRow {
            key: ROOM_KEY_MAX,
            level: 15,
            players: 20,
            secs: 86_399,
            map_id: Some(MapId::new(9999)),
            kind: RoomKind { entry: Entry::Pin, players: Players::WithBots },
            name: "Ш".repeat(31),
            bots: 19,
            free: 20,
            own_players: Some(20),
            to_play: 20,
            ..own
        };
        let line = list_row(&widest);
        assert!(line.len() <= crate::v026g::lobby::limits::NAME, "{line}");
        assert!(line.ends_with("…;19;20;20;20"), "{line}");
    }

    /// A size is read in its sides' unit against the sizes offered for them, never another's: a
    /// team size is no Free for All size and the other way round, whatever the number.
    #[test]
    fn a_room_size_is_read_by_its_sides() {
        let offer = SizeOffer {
            team_sizes: vec![6, 8],
            team_default: 8,
            ffa: Some(FfaSizes::new(vec![8, 10], 10).unwrap()),
        };
        for n in 0..=u8::MAX {
            let team = RoomSize::parse(Sides::Teams, n, &offer);
            let own = RoomSize::parse(Sides::Own, n, &offer);
            assert_eq!(team, [6, 8].contains(&n).then_some(RoomSize::ASide(n)), "{n}");
            assert_eq!(own, [8, 10].contains(&n).then_some(RoomSize::InAll(n)), "{n}");
            for size in team.into_iter().chain(own) {
                assert_eq!(size.number(), n);
            }
        }
        assert_eq!(RoomSize::parse(Sides::Own, 8, &SizeOffer { ffa: None, ..offer.clone() }), None);
        for (size, places, sides, shown) in [
            (RoomSize::ASide(8), 16, Sides::Teams, "8 v 8"),
            (RoomSize::ASide(6), 12, Sides::Teams, "6 v 6"),
            (RoomSize::InAll(8), 8, Sides::Own, "8 in all"),
            (RoomSize::InAll(10), 10, Sides::Own, "10 in all"),
        ] {
            assert_eq!((size.places(), size.sides(), size.to_string()), (places, sides, shown.to_owned()));
        }
    }

    #[test]
    fn a_form_says_its_settings_and_its_tiles_by_chunk() {
        let mut tiles_on = vec![false; 23];
        for index in [0, 2, 19, 20, 22] {
            tiles_on[index] = true;
        }
        let form = RoomForm {
            saved: true,
            size: 9,
            min_side: 2,
            max_level: 7,
            wait: 45,
            tiles_on,
            modes_off: vec![3, 4],
            pin: Some(42),
            kind: PrivateKind::Players,
        };
        assert_eq!(
            form_names(&form),
            ["S1;F;1;9;2;7;45;3,4;0042;0;0", "E;0;5", "E;1;88"]
        );
        // A last room with bots: its size and the version chosen, or any.
        for (version, row) in [(Some(Pick::Pistols), "10;18"), (None, "10;0")] {
            let bots = RoomForm { kind: PrivateKind::WithBots { size: 10, version }, ..form.clone() };
            assert_eq!(form_names(&bots)[0], format!("S1;F;1;9;2;7;45;3,4;0042;{row}"));
        }
        assert!(room_form(&form).is_ok());
        // No pool: one chunk all the same; no mode out, no PIN: empty fields.
        let form = RoomForm {
            saved: false,
            tiles_on: Vec::new(),
            modes_off: Vec::new(),
            pin: None,
            ..form
        };
        assert_eq!(form_names(&form), ["S1;F;0;9;2;7;45;;;0;0", "E;0;0"]);
        // A big pool (the free-for-alls' maps too): a row each 16, POOL_BITS at most.
        let big = RoomForm {
            tiles_on: (0..POOL_BITS).map(|index| index % 3 != 0).collect(),
            ..form.clone()
        };
        let names = form_names(&big);
        assert_eq!(names.len(), 1 + 32);
        assert_eq!(names[16], format!("E;15;{}", 0x6DB6_u32));
        assert!(room_form(&big).is_ok());
        // More entries than a create can name: refused.
        let form = RoomForm {
            tiles_on: vec![true; POOL_BITS + 1],
            ..form
        };
        assert!(room_form(&form).is_err());
    }

    /// The pool's rows: the offered entries by their bits, then the maps only shown (Military
    /// Warehouses' free-for-all, maps_dict 43, level 16), `offered` 0, on as many pages as both.
    #[test]
    fn the_pool_lists_the_offered_entries_then_the_shown_ones() {
        let entry = |id: u16, level: u8| PoolEntry {
            map_id: MapId::new(id),
            level,
            weather: 1,
            mode: 8,
            extra: false,
            bots: id == 100,
        };
        let offered: Vec<PoolEntry> = (0..POOL_PAGE_ROWS as u16)
            .map(|i| entry(100 + i, 1))
            .collect();
        let shown = [entry(43, 16)];
        // A room with bots' team sizes, and the one shown first, after the page.
        let pvb = &rules().pvb;
        let sizes: Vec<String> = pvb.sizes.iter().map(u8::to_string).collect();
        // Then the sizes whose match takes newcomers, all but one of 10 a side, and the players of its free-for-all.
        assert_eq!((sizes.join("."), pvb.sizes_taking_newcomers().collect()), ("6.8".to_owned(), vec![6, 8]));
        let with_ten = PvbRules { sizes: vec![6, 8, 10], ..pvb.clone() };
        assert_eq!(with_ten.sizes_taking_newcomers().collect::<Vec<_>>(), [6, 8]);
        let ffa = pvb.ffa.as_ref().expect("the test data's sizes").default();
        let bots = format!("6.8;{};6.8;{ffa}", pvb.default_size);
        let first = pool_names(&offered, &shown, 0);
        assert_eq!(first.len(), 1 + POOL_PAGE_ROWS);
        assert_eq!(first[0], format!("S1;M;{};0;{bots}", POOL_PAGE_ROWS + 1));
        assert_eq!(first[1], "0;100;1;1;8;0;1;1");
        assert_eq!(first[POOL_PAGE_ROWS], "253;353;1;1;8;0;0;1");
        assert_eq!(
            pool_names(&offered, &shown, 1),
            [format!("S1;M;{};1;{bots}", POOL_PAGE_ROWS + 1), "254;43;16;1;8;0;0;0".into()]
        );
        assert_eq!(pool_names(&offered, &[], 1), [format!("S1;M;254;1;{bots}")]);
        assert!((0..2).all(|page| room_pool(&offered, &shown, page).is_ok()));
    }

    #[test]
    fn a_member_list_gives_each_account_and_whole_name_and_no_side() {
        let member = Member {
            gear: 7,
            owner: true,
            me: false,
            in_match: true,
            fit: Fit::Gear,
            away: true,
            squad: Some(2),
            name: "a;b".into(),
        };
        let other = Member {
            owner: false,
            in_match: false,
            fit: Fit::Yes,
            away: false,
            squad: None,
            name: "Bob".into(),
            ..member.clone()
        };
        let seen = |member: &Member, account_id| ListMember {
            member: member.clone(),
            account_id,
        };
        assert_eq!(
            members_names(42, &[seen(&member, 5), seen(&other, 6)]),
            [
                "S1;G;42;2",
                "P;0;7;1;0;1;2;1;0;5;2",
                "a;b",
                "P;1;7;0;0;0;0;0;0;6;0",
                "Bob"
            ]
        );
        assert_eq!(members_names(42, &[]), ["S1;G;42;0"]);
        assert!(room_members(42, &vec![seen(&member, 1); MEMBERS_MAX + 1]).is_err());
    }

    /// The longest names the game takes (63 bytes: wide Latin, Cyrillic,
    /// mixed) come whole, and the widest member row fits a row.
    #[test]
    fn a_member_list_never_cuts_a_name() {
        let names = [
            "W".repeat(63),
            format!("{}W", "Ш".repeat(31)),
            format!("Ж{}", "m".repeat(61)),
        ];
        let members: Vec<ListMember> = (0..MEMBERS_MAX)
            .map(|i| ListMember {
                member: Member {
                    gear: 15,
                    owner: true,
                    me: true,
                    in_match: true,
                    fit: Fit::Gear,
                    away: true,
                    squad: Some(SQUAD_MARKS),
                    name: names[i % names.len()].clone(),
                },
                account_id: i32::MAX as u32,
            })
            .collect();
        let rows = members_names(99_999, &members);
        assert_eq!(rows.len(), 1 + 2 * MEMBERS_MAX);
        for row in &rows {
            assert!(row.len() <= crate::v026g::lobby::limits::NAME, "{row}");
        }
        for (i, name) in rows[1..].chunks(2).map(|pair| &pair[1]).enumerate() {
            assert_eq!(name, &names[i % names.len()]);
            assert_eq!(name.len(), 63);
        }
        let message = room_members(99_999, &members).unwrap();
        let mut client = crate::v026g::lobby::client_model::Client::signed_in();
        match client.receive(&message).unwrap() {
            crate::v026g::lobby::client_model::Decoded::EloList(decoded) => {
                assert_eq!(decoded.len(), rows.len());
                for (decoded, row) in decoded.iter().zip(&rows) {
                    assert_eq!(&decoded.0, row);
                }
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_room_members_kits_are_asked_by_place_and_check() {
        assert_eq!(
            member_gear_place(member_gear(19, 1234)),
            Some((19, 1234 % KICK_CHECKS))
        );
        assert_eq!(member_gear_place(member_gear(0, 0)), Some((0, 0)));
        assert_eq!(member_gear_place(MEMBERS_MAX as u32 * KICK_CHECKS), None);
        assert_eq!(member_gear_place(u32::MAX), None);
    }

    #[test]
    fn the_friends_rooms_say_how_to_join_each() {
        let friends = [
            FriendRoom {
                account_id: 4_000_000_001,
                key: 99_999,
                players: 20,
                size: 10,
                pin: true,
            },
            FriendRoom {
                account_id: 7,
                key: 12,
                players: 1,
                size: 8,
                pin: false,
            },
        ];
        assert_eq!(
            friend_names(&friends),
            ["S1;Y;2", "4000000001;99999;20;10;1", "7;12;1;8;0"]
        );
        assert_eq!(friend_names(&[]), ["S1;Y;0"]);
        assert!(friend_rooms(&vec![friends[1]; FRIEND_ROWS]).is_ok());
        assert!(friend_rooms(&vec![friends[1]; FRIEND_ROWS + 1]).is_err());
    }

    #[test]
    fn a_preset_offer_and_a_preset_join_have_starts_of_their_own() {
        const {
            assert!(ROOM_MEMBERS_BASE + ROOM_KEY_MAX < ROOM_OFFER_BASE);
            assert!(ROOM_OFFER_BASE + ROOM_KEY_MAX < ROOM_PRESET_BASE);
            assert!(ROOM_PRESET_BASE + PRESET_COUNT as u32 * 100_000 <= ROOM_BITS_BASE);
        }
        assert_eq!(
            room_request(ROOM_OFFER_BASE, 1),
            Some(RoomRequest::Offer { key: 0 })
        );
        assert_eq!(
            room_request(ROOM_OFFER_BASE + ROOM_KEY_MAX, 1),
            Some(RoomRequest::Offer { key: ROOM_KEY_MAX })
        );
        // The presets' joins right after.
        assert_eq!(ROOM_OFFER_BASE + ROOM_KEY_MAX + 1, ROOM_PRESET_BASE);
        assert_eq!(
            room_request(ROOM_PRESET_BASE, 1),
            Some(RoomRequest::PresetJoin { preset: 1, key: 0 })
        );
        assert_eq!(
            room_request(ROOM_PRESET_BASE + 4 * 100_000 + ROOM_KEY_MAX, 1),
            Some(RoomRequest::PresetJoin {
                preset: 5,
                key: ROOM_KEY_MAX
            })
        );
        // The pool's bits right after the fifth preset.
        assert_eq!(ROOM_PRESET_BASE + 5 * 100_000, ROOM_BITS_BASE);
        let offer = RoomOffer {
            key: 12,
            kind: OfferKind::Fits,
            preset: 3,
            level: 7,
            gear: 11,
            max_level: 8,
            about: OfferRoom::InsteadOfQueue,
        };
        assert_eq!(offer_name(&offer), "S1;O;12;2;3;7;11;8;1");
        assert!(room_offer(12, &offer).is_ok());
    }

    #[test]
    fn a_name_loses_its_separators_and_its_tail() {
        assert_eq!(row_name("a;b"), "a_b");
        // Cut, it says so.
        let cut = row_name(&"x".repeat(40));
        assert_eq!(cut, format!("{}…", "x".repeat(ROW_NAME - 3)));
        assert_eq!(cut.len(), ROW_NAME);
        assert_eq!(row_name(&"x".repeat(ROW_NAME)), "x".repeat(ROW_NAME));
        assert_eq!(row_name("Сич").len(), 6);
        let wide = row_name(&"Ш".repeat(20));
        assert_eq!(wide, format!("{}…", "Ш".repeat(14)));
        assert!(wide.len() <= ROW_NAME);
    }
}
