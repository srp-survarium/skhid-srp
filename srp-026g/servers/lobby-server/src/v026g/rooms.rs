//! Rooms (the players' "servers"): the lobby's side of
//! `session::v026g::rooms`, whose rules are the owner's of 2026-10-16, and
//! of its wire (`survarium::v026g::lobby::rooms`, `lobby.md` §2.16.3).
//! Every PvP match is a room's (the owner's of 2026-10-17: the queue, the
//! "matches now" list and its JOIN went).
//!
//! srp's changed lobby movie asks with the ranking page's request at the
//! rooms' reserved starts, as "Player vs Bots" does: the
//! list of the rooms, the asker's own room, the maps a pool may hold, and
//! the actions (create, join, leave, vote, kick, start). Every action is answered
//! with the asker's room as it is after it ([`lobby::rooms::room_state`]).
//!
//! What the lobby does for a room:
//!
//! - **Its match.** When its countdown is over (`Rooms::tick`), the members
//!   who are in the lobby and free, each with its active kit if Play would
//!   take it, are put on two sides (`rooms::sides`: squads together, the
//!   sides as even as they can be by what their players count for) and
//!   seated in a match of teams that are not fixed
//!   (`Matchmaking::seat_sides_in_pool`), on the map the vote chose and
//!   with bots and PvB rewards only for a bot card. A private room (a PIN)
//!   counts nothing down: its owner's Start makes the match at once with
//!   whoever is in, 1 v 0 too (`room_start_pressed`; the owner's of
//!   2026-10-26).
//! - **Late.** A member in the lobby while the room's match is played sees
//!   the room first and goes into it `RoomRules::late_join_wait` later (or at once on
//!   its ask) if the match admits players (from its countdown until
//!   `LOAD_MARGIN` is left), on the side with fewer players in it; of two
//!   alike in that, the side it played on in that match before, then the
//!   one that counts for less (`matchmaking_policy::place_joiner`); in an
//!   open room a joiner with a strong player to the side with fewer strong
//!   players, never more than two players ahead, waiting while that side
//!   is full (`place_open_joiner`, `place_open_joiner_beside`); where every
//!   player is alone and bots play, whatever the sides (`place_alone`), a bot
//!   leaving for it;
//!   otherwise it waits for the next match. While it waits it is told why it
//!   cannot go in now (`late_hold`: a joiner on its way, a game loading,
//!   the last 30 s, the end, full, a maintenance; the owner's of 2026-10-20).
//!   A member whose place in the match is kept (its game started anew, or
//!   back from it) goes back to it the same way, as Play does, whatever
//!   the match takes now (the owner's of 2026-11-01).
//! - **After.** The match over, its players are in the lobby again and in
//!   the room, whose next vote and wait begin: every member alike, however
//!   it came in (Play or a join; the owner's of 2026-10-31).
//! - **Play.** The busiest compatible public room gets the party. Queues
//!   can open more rooms. Only private rooms may be created by a client.
//! - **Standing rooms.** The public rooms at levels 6, 10 and 15 offer four
//!   bot maps and four human maps. A lone player or squad needs a bot vote,
//!   and then counts down 5 s (`Rooms::tick`).
//!   The fourth room offers the FFA variants and is entered by Join or Queue.
//! - **Squads** (two at most; the owner's of 2026-10-31,
//!   `docs/notes/squads.md`): Play, Join and a queue take the mate along
//!   when it is free in the lobby ([`Core::room_mate`]), into the same room
//!   or queue, or neither moves; Play of one whose mate is in a room goes
//!   into that room (its queue if full). A queue lets a pair in at two
//!   places. The sides keep a squad together; late, the second goes on its
//!   mate's side. The room's lists mark each pair (`Member::squad`).
//! - **Remembered.** A room made by hand (a create, not Play) is its maker's
//!   next create window, kept with the account (`room_remember`; its PIN
//!   too, pretyped; the owner's of 2026-10-20, 2026-11-19); the movie asks
//!   for it fitted to the pool and the maker's equipment now
//!   (`room_settings::form`) once, as its lobby comes up, so the window
//!   opens filled (the owner's of 2026-10-25).
//! - A member whose game is gone (crashed, killed, its link silent) keeps
//!   its place while its session is kept: the link's 30 s and the session's
//!   60 s, about 90 s in all (the owner's of 2026-10-18); then it leaves the
//!   room and its queue, and may join again as a new member. Its game
//!   started anew within that keeps the place; a game quit from its menu
//!   (`FA`) leaves the room at once.
//! - A game started anew (a new session) is not seated in a match, nor
//!   sent "match found", until it has been told its room (`room_unseen`:
//!   its movie asks the state, Play, Join match); one not told within
//!   about 90 s loses the place. Live, 2026-10-20: a game that did not know
//!   it was in a room was pulled into its matches.
//! - A member that leaves the room's match by its own word (0xE0) leaves
//!   the room (`room_left_matches`); joining it again while that match is
//!   played, it goes into it late as a new place (the owner's of
//!   2026-10-19).
//!
//! # Settings (environment, read once at start)
//!
//! | variable | default | meaning |
//! |---|---|---|
//! | `SRP_ROOMS_EXTRA_MAPS` | (none) | `maps_dict` ids a creator may add to a pool besides the match pool (`SRP_MATCH_MAPS`): the experimental maps (one the game data cannot play is left out, with a warning) |

use survarium::v026g::equipment_level::EquipmentLevel;
use std::collections::{BTreeMap, HashMap, HashSet};
use udp_transport::relay::Peer;
use std::time::{Duration, Instant};

use session::matchmaking_policy::{self as policy, BotFill, BotSeats, Closed, GoesTo, Worth};
use session::v026g::match_kind::{BotsFrom, MissionLevel};
use session::v026g::presets::{self, Offer};
use session::v026g::room_settings::{self, RoomSettings};
use session::v026g::rooms::{
    self as model, Door, Due, Host, PrivatePlayers, QueueChoice, Refused, Row, Spec, Stage, Waiting,
};
use session::v026g::{matchmaking, quests, rules};
use session::{LockExt, QueuePool, Strength};
use mission::Language;
use survarium::v026g::lobby::missions::{self as wire_missions, BadMissionAsk, MissionAsk};
use survarium::v026g::lobby::presets::PresetDone;
use survarium::v026g::lobby::rooms::{
    self as wire, Card, Fit, FriendRoom, JoinHold, ListMember, Member, OfferKind, OfferRoom,
    Players, PoolEntry, RoomCode, RoomOffer, RoomPhase, RoomRequest, RoomRow, RoomSpec,
    RoomSwitch, RoomView,
};
use survarium::v026g::lobby::{self, ClientState};
use survarium::v026g::twist::{self, Played};
use survarium::v026g::maps;
use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::{MAINTENANCE_WINDOW, Profile};
use super::core::{Core, Who};
use super::missions::{Offered, Roster};
use super::play::{MatchPlayer, Running, match_profile};


pub mod invite;
#[cfg(feature = "client-test")]
pub mod test_room;

/// The name of the lobby's own room in the list, where a player's has its
/// maker's (the owner's of 2026-12-01: "it should be named FFA-only").
const STANDING_NAME: &str = "FFA-only";

/// What Play fills, decided by the settings alone ([`Core::public_rooms`]): never by which rooms
/// are there now (a maintenance near disbands them, the tick makes them again).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PublicRooms {
    /// The permanent level rooms (6, 10, 15) with their BOTS and PvP rows, and their overflow.
    Levels,
    /// Rooms Play makes on demand, by gear bracket (up to 10, up to 15): no server bots.
    Brackets,
}

impl PublicRooms {
    /// The bracket Play takes `gear` to.
    fn bracket(self, gear: u8) -> PublicBracket {
        match self {
            Self::Levels if gear <= 6 => PublicBracket::UpTo6,
            Self::Levels | Self::Brackets => PublicBracket::of(gear),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PublicBracket {
    UpTo6,
    UpTo10,
    UpTo15,
}

impl PublicBracket {
    const ALL: [Self; 3] = [Self::UpTo6, Self::UpTo10, Self::UpTo15];

    fn of(gear: u8) -> Self {
        if gear <= 10 {
            Self::UpTo10
        } else {
            Self::UpTo15
        }
    }

    fn max_level(self) -> u8 {
        match self {
            Self::UpTo6 => 6,
            Self::UpTo10 => 10,
            Self::UpTo15 => 15,
        }
    }

    fn other(self) -> Self {
        match self {
            Self::UpTo6 | Self::UpTo10 => Self::UpTo15,
            Self::UpTo15 => Self::UpTo10,
        }
    }

    fn contains(self, room: &model::Room) -> bool {
        room.is_public() && room.max_level() == self.max_level()
    }
}

/// A room's place in the list, the groups in this order (the owner's of
/// 2026-12-06: "First lvl15 rooms, then lvl10 rooms, then FFA only, then
/// BOT rooms, then PIN rooms"; of 2026-12-07: "BOT * PIN or just BOT
/// (properly sorted BOT comes first) so others could join in when there is
/// free space"); within a group, by key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ListGroup {
    UpTo15,
    UpTo10,
    UpTo6,
    /// An open room whose every map is a free-for-all (the lobby's own).
    FreeForAll,
    /// Another open room: another max level, or any.
    OtherOpen,
    /// A room with bots anyone may join ("BOT").
    WithBots,
    /// A room with bots and a PIN ("BOT · PIN").
    WithBotsPin,
    Pin,
    /// A mission's room, with a PIN or without.
    Mission,
}

impl ListGroup {
    fn of(room: &model::Room) -> Self {
        let free_for_all = |id| {
            maps::map_mode(id).is_some_and(|map| map.mode == maps::GameMode::FreeForAll)
        };
        match room.spec.door {
            Door::Private {
                players: PrivatePlayers::WithBots { .. },
                pin: None,
            } => Self::WithBots,
            Door::Private {
                players: PrivatePlayers::WithBots { .. },
                pin: Some(_),
            } => Self::WithBotsPin,
            Door::Private {
                players: PrivatePlayers::Humans,
                ..
            } => Self::Pin,
            Door::Private {
                players: PrivatePlayers::Mission { .. },
                ..
            } => Self::Mission,
            Door::Open { .. } if room.pool.iter().copied().all(free_for_all) => Self::FreeForAll,
            Door::Open { .. } if PublicBracket::UpTo15.contains(room) => Self::UpTo15,
            Door::Open { .. } if PublicBracket::UpTo10.contains(room) => Self::UpTo10,
            Door::Open { .. } if PublicBracket::UpTo6.contains(room) => Self::UpTo6,
            Door::Open { .. } => Self::OtherOpen,
        }
    }
}
/// The rooms' settings in the lobby.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The most rooms at once (`RoomRules::rooms_most`).
    pub max_rooms: usize,
    /// `SRP_ROOMS_EXTRA_MAPS`: playable ids a pool may hold besides the
    /// match pool.
    pub extra_maps: Vec<maps::MapId>,
    /// The missions that the match server has, by their maps: what a mission's room plays. None in the
    /// environment: whoever starts both servers sets them.
    pub missions: BTreeMap<maps::MapId, Offered>,
    /// `SRP_ROOMS_MISSION_PIN=1`: a mission's room needs a PIN. For a server's first days with missions.
    pub mission_needs_pin: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_rooms: wire::rules().rooms_most,
            extra_maps: Vec::new(),
            missions: BTreeMap::new(),
            mission_needs_pin: false,
        }
    }
}

impl Config {
    /// The environment's.
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok();
        let max_rooms = wire::rules().rooms_most;
        let extra_maps = match var("SRP_ROOMS_EXTRA_MAPS") {
            Some(value) => parse_extra(&value).unwrap_or_else(|| {
                log::error!(
                    "SRP_ROOMS_EXTRA_MAPS is `{value}`; it must list maps_dict ids. Using \
                     none"
                );
                Vec::new()
            }),
            None => Vec::new(),
        };
        let mission_needs_pin = var("SRP_ROOMS_MISSION_PIN").is_some_and(|value| value == "1");
        log::info!("Rooms: {max_rooms} at most, {} experimental maps", extra_maps.len());
        Self {
            max_rooms,
            extra_maps,
            mission_needs_pin,
            ..Self::default()
        }
    }
}

/// `SRP_ROOMS_EXTRA_MAPS`: ids, comma-separated; empty is none. An id the game data cannot play
/// (a retired map, whose files the base leaves out, or no map) is left out with a warning, as
/// `SRP_MATCH_MAPS` leaves it out; a word that is no id refuses the whole value.
fn parse_extra(value: &str) -> Option<Vec<maps::MapId>> {
    let ids: Vec<maps::MapId> = value
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(|id| id.parse().ok())
        .collect::<Option<_>>()?;
    Some(
        ids.into_iter()
            .filter(|&id| {
                // `maps::playable`: never a shooting range's map.
                let playable = maps::playable().any(|map| map.id == id);
                if !playable {
                    log::warn!("SRP_ROOMS_EXTRA_MAPS: map {id} cannot be played with this game data: left out");
                }
                playable
            })
            .collect(),
    )
}

/// Where a new room's PIN and pool come from.
enum Made {
    /// Given before its create: the PIN and bits requests of the lobby movies before the create
    /// in one request (kept for one release), none for Play's (the default pool).
    Before { kind: wire::RoomKind },
    /// In the create itself ([`wire::RoomCreate`]).
    InRequest { door: Door, pool: Vec<maps::MapId> },
}

/// The wire's code for a refusal of the model's.
fn code_of(refused: Refused) -> RoomCode {
    match refused {
        Refused::Unknown => RoomCode::Unknown,
        Refused::WrongPin => RoomCode::WrongPin,
        Refused::Full => RoomCode::Full,
        Refused::TooMany => RoomCode::TooMany,
        Refused::Bad => RoomCode::Bad,
        Refused::Kicked => RoomCode::Kicked,
        Refused::GearTooHigh => RoomCode::GearTooHigh,
    }
}

/// What a player is told of its rooms once, with its next state ([`Core::send_room_state`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RoomNote {
    /// Why its last request or Play left it in no room, or it was taken out of one.
    Outside(RoomCode),
    /// Why the match of the room `key` it is in did not start.
    NotStarted { key: u32, why: RoomCode },
}

impl RoomNote {
    /// The code said to its player, now in `room` or in none: nothing of what no longer holds.
    fn said_in(self, room: Option<u32>) -> RoomCode {
        match (self, room) {
            (Self::Outside(code), None) => code,
            (Self::NotStarted { key, why }, Some(room)) if key == room => why,
            (Self::Outside(_) | Self::NotStarted { .. }, _) => RoomCode::None,
        }
    }
}

/// A room's match being made (`play::launch`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RoomLaunch {
    /// What its vote chose.
    pub played: Played,
    /// The room's minimum of players (`MatchSetup::room_minimum`).
    pub minimum: u8,
    /// The room's equipment limit at launch, including for a bot vote.
    pub max_level: u8,
    pub kind: RoomKind,
}

/// What a room's match is, for its bots and its pay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RoomKind {
    /// Paid as any match.
    Open,
    /// A PIN: it pays nothing (`MatchKind::PrivateRoom`).
    Private,
    /// A public bot round, or a room's made with bots, with this many of the
    /// server's bots beside its players at the `start`; paid as against bots
    /// (`MatchKind::WithBots`, the owner's of 2026-11-05: "this should still
    /// give bot rewards").
    WithBots { bots: RoomBots, start: BotSeats },
    /// A mission (`MatchKind::Mission`).
    Mission(Roster),
}

impl RoomKind {
    /// The places the server's have at its start.
    pub(super) fn server_seats(&self) -> BotSeats {
        match self {
            Self::Open | Self::Private => BotSeats::Teams([0, 0]),
            Self::WithBots { start, .. } => *start,
            Self::Mission(roster) => BotSeats::Teams(roster.beside_and_against()),
        }
    }
}

/// Who of the server's plays beside a room's players in its next match ([`Core::room_beside`]).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Beside {
    Nobody,
    Bots(RoomBots),
    /// The people of its map's mission.
    Mission(Roster),
}

/// The server's bots a room's match is made with: whose they are, and how
/// they fill it ([`model::Room::bot_fill`]). Made where it is asked whether
/// they may play now ([`Core::room_beside`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RoomBots {
    pub(super) from: BotsFrom,
    pub(super) fill: BotFill,
}

/// A free member of a room, ready for its match, and the gear level it
/// would bring (`matchmaking::gear_level`): a match's equipment level is
/// the highest of its players' (`docs/notes/kd-balance.md`).
struct Ready {
    player: session::Player,
    gear: u8,
}

/// A map a room may be made on ([`Core::room_maps`]).
#[derive(Clone, Copy)]
struct RoomMap {
    map: &'static maps::MapMode,
    /// One of the experimental maps ([`PoolEntry::extra`]).
    extra: bool,
}

/// The maps no create window lists, shown only by the cards of a room that deals versions
/// ([`Door::deals_versions`]; `offered` 0 in the
/// pool sent, [`wire::room_pool`]): the Catch the Battery and Arms Race maps of each free-for-all of
/// `entries` that has them, which its card may draw as it draws a twist (`twist::Played::catch_the_battery`;
/// the owner, 2026-12-02: "it should be ffa: catch the battery"), and `entries` do not hold. The
/// movie names and draws every card, room and match by the pool it is sent.
fn shown_entries<'a>(entries: &[PoolEntry], missions: impl Iterator<Item = &'a maps::MapId>) -> Vec<PoolEntry> {
    let mut shown: Vec<PoolEntry> = Vec::new();
    let versions = entries.iter().filter_map(|entry| maps::MatchMap::of(entry.map_id)).flat_map(|map| {
        [twist::catch_the_battery_map(map), twist::arms_race_map(map)].into_iter().flatten()
    });
    let versions: Vec<&maps::MapMode> = versions.map(|version| version.map()).collect();
    for map in versions.into_iter().chain(missions.filter_map(|&id| maps::map_mode(id))) {
        if entries.iter().chain(&shown).any(|each| each.map_id == map.id) {
            continue;
        }
        shown.push(PoolEntry {
            map_id: map.id,
            level: map.level,
            weather: map.weather,
            mode: map.mode.lobby_number(),
            extra: false,
            bots: false,
        });
    }
    shown
}

/// How many maps more the list of the create window ([`Core::room_maps`]) takes, with `offered` in it and `shown` after
/// them ([`shown_entries`]): a create names an offered one by a bit ([`wire::POOL_BITS`]), and the movie asks for the
/// two together by pages ([`wire::POOL_PAGES`] of them): past the last page it waits for good for the rest.
fn pool_room(offered: usize, shown: usize) -> usize {
    let paged = wire::POOL_PAGES as usize * wire::POOL_PAGE_ROWS;
    wire::POOL_BITS.saturating_sub(offered).min(paged.saturating_sub(offered + shown))
}

/// The log warns once the list has room for this many maps or fewer.
const POOL_NEARLY_FULL: usize = 32;

/// What the log says at the start of a list of `offered` maps and `shown` after them. `None`: it has room.
fn pool_note(offered: usize, shown: usize) -> Option<(log::Level, String)> {
    let level = match pool_room(offered, shown) {
        0 => log::Level::Error,
        1..=POOL_NEARLY_FULL => log::Level::Warn,
        _ => return None,
    };
    let note = format!(
        "The rooms' map list has {offered} maps to choose and {shown} only shown: room for {} more (it takes {} to \
         choose and {} in all; more are left out)",
        pool_room(offered, shown),
        wire::POOL_BITS,
        wire::POOL_PAGES as usize * wire::POOL_PAGE_ROWS
    );
    Some((level, note))
}

impl Core<'_> {
    /// Says at the lobby's start when the create window's list of maps is full or nearly so ([`pool_note`]).
    pub(super) fn log_room_maps(&self) {
        let shown = shown_entries(&self.room_entries(), self.settings.rooms.missions.keys()).len();
        if let Some((level, note)) = pool_note(self.every_room_map().len(), shown) {
            log::log!(level, "{note}");
        }
    }

    /// [`Self::every_room_map`], as many as a create can name by their bits.
    fn room_maps(&self) -> Vec<RoomMap> {
        let mut listed = self.every_room_map();
        listed.truncate(wire::POOL_BITS);
        listed
    }

    /// The maps a pool may hold, in the order their bits name them and the
    /// create window lists them: the match pool (Blackout's maps too, mode
    /// 6), then the experimental maps, the STALKER maps of both after every
    /// other (the owner's of 2026-11-15: "also when creating private rooms,
    /// stalker maps should be at the bottom of the list"), each part in its
    /// order. A map's weathers come day, evening, rain whatever their ids
    /// (the owner's of 2026-11-18: "it should be day, evening, rain like in
    /// others"; the 0.21 School's rain is id 1, its day 174): [`maps::in_room_order`], which the
    /// site's stats list maps in too.
    fn every_room_map(&self) -> Vec<RoomMap> {
        let pool = &self.settings.maps;
        let rooms = &self.settings.rooms;
        let extra = rooms.extra_maps.iter().filter(|id| !pool.contains(id));
        let listed: Vec<RoomMap> = pool
            .iter()
            .map(|id| (*id, false))
            .chain(extra.map(|id| (*id, true)))
            .filter_map(|(id, extra)| Some(RoomMap { map: maps::map_mode(id)?, extra }))
            .collect();
        maps::in_room_order(listed, |RoomMap { map, .. }| (map.build, map.level, map.weather))
    }

    /// [`Self::room_maps`] as the create window is sent them, each marked when a room with bots may hold it now: a
    /// look for the bots' built files.
    pub(super) fn room_entries(&self) -> Vec<PoolEntry> {
        // The create window marks one list of bots' maps, with a PIN or without: its create keeps those of its own
        // kind ([`Self::bot_maps_behind`]).
        let made_with_bots = [BotsFrom::Room(wire::Entry::Pin), BotsFrom::Room(wire::Entry::Open)];
        let bot_maps = self.settings.pvb.bot_maps_ready(&made_with_bots);
        self.room_maps()
            .into_iter()
            .map(|RoomMap { map, extra }| PoolEntry {
                map_id: map.id,
                level: map.level,
                weather: map.weather,
                mode: map.mode.lobby_number(),
                extra,
                bots: bot_maps.contains(&map.id),
            })
            .collect()
    }

    /// The ids of [`Self::room_maps`]: a create names them by bit.
    fn room_map_ids(&self) -> Vec<maps::MapId> {
        self.room_maps().iter().map(|listed| listed.map.id).collect()
    }

    /// The whole pool but the experimental maps: the match pool, Blackout's maps with it (the owner's of 2026-10-25:
    /// Blackout is part of the standard pool). What the lobby's own level rooms are made with, and a room whose maker
    /// ticked nothing.
    fn standard_pool(&self) -> Vec<maps::MapId> {
        self.room_maps().iter().filter(|listed| !listed.extra).map(|listed| listed.map.id).collect()
    }

    /// The mate a squad's action takes along (the owner's of 2026-10-31:
    /// only its commander acts for the squad: Play, Join, Queue, Switch),
    /// with its equipment level: the commander's mate while it is free in
    /// the lobby as [`Self::room_fit_of`] says (in a room too, while it plays
    /// no match), its game told its room, its kit able to play, and waiting
    /// in no queue but its commander's. `None` for anyone but a commander.
    /// The one rule of who comes along: Play, Join, Queue, the queue's turn,
    /// the scale-out and the late join all ask it.
    pub(super) fn room_mate(&self, account_id: u32) -> Option<(u32, u8)> {
        let squad = self.store.squads().of(account_id)?;
        if squad.commander() != account_id {
            return None;
        }
        let mate = squad.mate_of(account_id)?;
        if self.room_unseen.contains_key(&mate)
            || self.room_fit_of(mate).is_err()
            || self
                .rooms
                .waiting_of(mate)
                .is_some_and(|waiting| waiting.lead() != account_id)
        {
            return None;
        }
        let account = self.accounts.get(mate)?;
        let account = account.locked();
        let unix = quests::now();
        rules::kits_can_play(&account, unix)
            .then(|| (mate, matchmaking::gear_level(&account, unix)))
    }

    /// A squad just made (`2A 02`) by a commander that is in a room: its new
    /// mate, while free ([`Self::room_mate`]), comes in beside it, as into a
    /// room the commander makes, and into the room's match by the late join
    /// when one is played. Nothing else would take it there: the soldier
    /// joins no room on its own, and the commander, in its room already,
    /// presses no Play or Join.
    pub(super) fn room_squad_made(&mut self, who: &Who) {
        let Some(key) = self.rooms.key_of(who.account_id) else {
            return;
        };
        let Some(mate) = self.room_mate(who.account_id) else {
            return;
        };
        match self.rooms.bring_mate(who.account_id, mate, key) {
            Ok(()) => log::info!("{}: its new squad mate comes into its room {key}", who.name),
            Err(refused) => log::info!(
                "{}: its new squad mate stays out of room {key} ({refused:?})",
                who.name
            ),
        }
    }

    /// A squad member that is not its commander: it goes into no room on
    /// its own (no Play, Join, Queue, room made or switch; code 17), only
    /// with its commander's (the owner's of 2026-10-31). Leaving its room,
    /// its queue or the squad stays its own.
    pub(super) fn squad_soldier(&self, account_id: u32) -> bool {
        self.store
            .squads()
            .of(account_id)
            .is_some_and(|squad| squad.commander() != account_id)
    }

    /// The commander of a soldier that waits in `room` to go into its match:
    /// the soldier goes in with it, by the commander's turn
    /// (`late_placement`), never alone.
    fn waiting_commander(&self, account_id: u32, room: &model::Room) -> Option<u32> {
        let commander = self.store.squads().of(account_id)?.commander();
        (commander != account_id
            && room.members.contains(&commander)
            && !room.in_match.contains(&commander)
            && self.room_ready(commander).is_some())
        .then_some(commander)
    }

    /// The mate a commander's Play takes ([`Self::room_mate`]), and the
    /// equipment level Play picks a room by: the higher of the two, so the
    /// room's max level lets both in.
    fn play_party(&self, account_id: u32, gear: u8) -> (Option<(u32, u8)>, u8) {
        let mate = self.room_mate(account_id);
        let party_gear = mate.map_or(gear, |(_, mate_gear)| gear.max(mate_gear));
        (mate, party_gear)
    }

    /// The squad info's "ready" for a member (`social.md` §2.2, the game's
    /// Play gating): the commander always (its Play is the squad's: the
    /// game greys a soldier's Play while its commander is ready); a
    /// soldier while its commander's actions take it ([`Self::room_mate`]).
    pub(super) fn squad_ready(&self, account_id: u32) -> bool {
        let Some(squad) = self.store.squads().of(account_id) else {
            return false;
        };
        let commander = squad.commander();
        commander == account_id
            || self
                .room_mate(commander)
                .is_some_and(|(mate, _)| mate == account_id)
    }

    /// The commander and its mate (`room_mate`: the one a Join with places
    /// would take, from another room too) wait in room `key`'s queue as one
    /// entry, its place. The place, or why not.
    fn room_enqueue_party(
        &mut self,
        who: &Who,
        gear: u8,
        mate: Option<(u32, u8)>,
        key: u32,
        choice: QueueChoice,
        now: Instant,
    ) -> Result<usize, Refused> {
        self.rooms
            .enqueue_party(who.account_id, gear, mate, key, now, choice)
    }

    /// Whether `who` may make or join a room now.
    /// A squad's soldier may not: its commander acts for it.
    fn room_fit(&self, who: &Who) -> Result<(), RoomCode> {
        if self.squad_soldier(who.account_id) {
            return Err(RoomCode::SquadLeader);
        }
        self.room_fit_of(who.account_id)
    }

    /// Whether the account may be put in a room now: its game in the lobby
    /// and free (no match, no search), not in a clan team, no maintenance
    /// near.
    fn room_fit_of(&self, account_id: u32) -> Result<(), RoomCode> {
        let Some(&addr) = self.by_account.get(&account_id) else {
            return Err(RoomCode::InMatch);
        };
        let Some(player) = self.player(addr) else {
            return Err(RoomCode::InMatch);
        };
        if self.pool_for_sessions([player.session_id]) != Some(QueuePool::GrowingRoster) {
            return Err(RoomCode::Outdated);
        }
        if player.in_match.is_some()
            || player.connect.is_some()
            || player.queued_since.is_some()
            || self.at_range(player.session_id)
            || self
                .store
                .matchmaking()
                .pool_of_account(account_id)
                .is_some()
        {
            return Err(RoomCode::InMatch);
        }
        if self.accounts.clans().team_of(account_id).is_some() {
            return Err(RoomCode::ClanTeam);
        }
        if self.maintenance_is_near() {
            return Err(RoomCode::Maintenance);
        }
        Ok(())
    }

    /// [`room_fit`], and the kit a match would take can play
    /// ([`rules::kits_can_play`]): Play, Join (a PIN's too), a queue and a
    /// friend's room refuse it at the door (the owner's of 2026-10-23); the
    /// movie greys them by the same rule. Making a room by hand does not ask
    /// it (the member check warns, `member_fit`).
    fn room_enter_fit(&self, who: &Who) -> Result<(), RoomCode> {
        self.room_fit(who)?;
        if !rules::kits_can_play(&who.account.locked(), quests::now()) {
            return Err(RoomCode::KitCantPlay);
        }
        Ok(())
    }

    /// The maintenance rule ([`MAINTENANCE_WINDOW`]): no room made, no
    /// match started, no entry; the presets list's reasons say it too.
    pub(super) fn maintenance_is_near(&self) -> bool {
        self.store
            .minutes_to_maintenance()
            .is_some_and(|minutes| minutes <= MAINTENANCE_WINDOW)
    }

    /// A room request (`3B` at a rooms' start).
    pub(super) fn room_request(&mut self, who: &Who, request: RoomRequest, now: Instant) {
        // Every request but the list's, the create window's steps, a room's
        // members and the friends' rooms is answered with the asker's room:
        // its game knows it from then on.
        if !matches!(
            request,
            RoomRequest::List { .. }
                | RoomRequest::Pool { .. }
                | RoomRequest::Form
                | RoomRequest::Bits { .. }
                | RoomRequest::Pin { .. }
                | RoomRequest::Members { .. }
                | RoomRequest::Friends
                | RoomRequest::Offer { .. }
                | RoomRequest::Invitees
        ) {
            self.room_shown(who.account_id);
        }
        match request {
            RoomRequest::List { count } => {
                let list = self.room_list(who, count, now);
                self.send_made(who.addr, list);
            }
            RoomRequest::State => self.send_room_state(who, RoomCode::None, now),
            // Every entry a private room may hold (a map played with a twist
            // only is a private room's plain free-for-all: the owner,
            // 2026-11-27, "which is fine for pub lobbies, not for private
            // ones"), then the maps no create window lists: Catch the Battery's
            // and Arms Race's, which a free-for-all card may draw ([`shown_entries`]).
            RoomRequest::Pool { page } => {
                let entries = self.room_entries();
                let shown = shown_entries(&entries, self.settings.rooms.missions.keys());
                self.send_made(who.addr, wire::room_pool(&entries, &shown, page));
            }
            // The movie put up its "Room Chat" tab: the room's last lines,
            // and its new ones from now on (`room_chat`).
            RoomRequest::Chat => {
                self.room_chat_listen(who, now);
                self.send_room_state(who, RoomCode::None, now);
            }
            // The create window's start: the asker's last room made by hand,
            // fitted to the pool and its equipment now.
            RoomRequest::Form => {
                let entries = self.room_entries();
                let form = {
                    let account = who.account.locked();
                    let gear = matchmaking::gear_level(&account, quests::now());
                    room_settings::form(account.room_settings.as_ref(), &entries, &self.settings.pvb.sizes(), gear)
                };
                self.send_made(who.addr, wire::room_form(&form));
            }
            // A friend's right-click menu: which friends' rooms it may offer.
            RoomRequest::Friends => {
                let friends = self.friend_rooms(who);
                self.send_made(who.addr, wire::friend_rooms(&friends));
            }
            RoomRequest::Bits { chunk, bits } => {
                let entries = self.rooms.draft(who.account_id, chunk, bits, now);
                self.send_made(who.addr, wire::bits_answer(chunk, entries));
            }
            RoomRequest::Pin { pin } => {
                self.rooms.give_pin(who.account_id, pin, now);
                self.send_made(who.addr, wire::pin_answer());
            }
            RoomRequest::Play => self.room_play_pressed(who, now),
            RoomRequest::Invitees => self.send_invitees(who, now),
            RoomRequest::Invitation { number, accept } => self.answer_invitation(who, number, accept, now),
            RoomRequest::Level { level } => {
                self.room_level_pressed(who, MissionLevel(level));
                self.send_room_state(who, RoomCode::None, now);
            }
            RoomRequest::Start => {
                self.room_start_pressed(who, now);
                self.send_room_state(who, RoomCode::None, now);
            }
            RoomRequest::Move { place, check } => {
                // A move made from an older list does nothing, as a kick's.
                let fresh = self
                    .rooms
                    .of(who.account_id)
                    .is_some_and(|room| room.serial % wire::KICK_CHECKS == check);
                let moved = if fresh {
                    self.rooms.move_member(who.account_id, usize::from(place))
                } else {
                    Err(model::MoveRefused::NoMember)
                };
                match moved {
                    Ok(side) => log::info!(
                        "{}: moved the member at place {place} of its room to team {side}",
                        who.name
                    ),
                    Err(refused) => {
                        log::info!("{}: move in a room: refused ({refused:?})", who.name)
                    }
                }
                self.send_room_state(who, RoomCode::None, now);
            }
            RoomRequest::Leave => {
                if let Some(key) = self.rooms.leave(who.account_id) {
                    log::info!("{}: left room {key}", who.name);
                }
                self.send_room_state(who, RoomCode::None, now);
            }
            RoomRequest::Vote { card } => {
                if self.rooms.vote(who.account_id, card) {
                    log::debug!("{}: votes for card {card}", who.name);
                }
                self.send_room_state(who, RoomCode::None, now);
            }
            RoomRequest::Kick { place, check } => {
                // A kick made from an older list (a member came or went since)
                // does nothing: its place may be another member now.
                let fresh = self
                    .rooms
                    .of(who.account_id)
                    .is_some_and(|room| room.serial % wire::KICK_CHECKS == check);
                let kicked = if fresh {
                    self.rooms.kick(who.account_id, usize::from(place))
                } else {
                    None
                };
                if let Some(member) = kicked {
                    let name = self.name_of(member).unwrap_or_default();
                    log::info!("{}: took {name} out of its room", who.name);
                    self.room_notes.insert(member, RoomNote::Outside(RoomCode::Kicked));
                }
                self.send_room_state(who, RoomCode::None, now);
            }
            RoomRequest::Join { key } => self.room_join(who, key, now),
            RoomRequest::Offer { key } => self.room_offer(who, key),
            RoomRequest::PresetJoin { preset, key } => self.room_preset_join(who, preset, key, now),
            RoomRequest::Queue { key } => self.room_queue(who, key, now),
            RoomRequest::JoinMatch => {
                // The member does not wait: into its room's match now.
                self.room_join_at.insert(who.account_id, now);
                self.room_late_join(who.account_id, now);
                self.send_room_state(who, RoomCode::None, now);
            }
            // Who is in a room the asker looks at in the list: anyone may
            // ask, of any room (a PIN keeps the door, not the names).
            RoomRequest::Members { key } => {
                let members = self.room_members(who, key);
                self.send_made(who.addr, wire::room_members(key, &members));
            }
            // A commander takes its pair's place out whole; its mate leaves
            // it alone (`Rooms::dequeue`).
            RoomRequest::Unqueue => {
                if let Some(key) = self.rooms.dequeue(who.account_id) {
                    log::info!("{}: left room {key}'s queue", who.name);
                }
                self.send_room_state(who, RoomCode::None, now);
            }
            RoomRequest::Create { spec, entry } => {
                // Players make only private rooms; one with bots has its own request.
                let private = match entry {
                    wire::Entry::Pin => Ok(()),
                    wire::Entry::Open => Err(RoomCode::PublicCreate),
                };
                let kind = wire::RoomKind {
                    entry,
                    players: Players::Humans,
                };
                let code = match self.room_fit(who).and(private) {
                    Err(code) => code,
                    Ok(()) => {
                        match self.room_create(who, spec, Made::Before { kind }, now) {
                            Ok(key) => {
                                self.room_remember(who, key, spec);
                                RoomCode::None
                            }
                            Err(refused) => code_of(refused),
                        }
                    }
                };
                if code != RoomCode::None {
                    log::info!("{}: create a room: refused ({code:?})", who.name);
                }
                self.send_room_state(who, code, now);
            }
            // A private room with bots (the owner's of 2026-11-05), from a movie
            // of before the size chosen: Play vs Bots' first size. None while the
            // server's bots play no map. Its settings are not kept: its pool is
            // the bots' maps only.
            RoomRequest::CreateWithBots => {
                let default = wire::rules().default;
                let spec = RoomSpec {
                    size: self.settings.pvb.default_size(),
                    max_level: 0,
                    wait: default.wait,
                    min_side: default.min_side,
                };
                let cooldown = self.pvb_cooldown_remaining(who.account_id, now);
                let entry = wire::Entry::Pin;
                let no_maps = self.settings.pvb.bot_maps_ready(&[BotsFrom::Room(entry)]).is_empty();
                let code = match self.room_fit(who).and(match cooldown {
                    Some(remaining) => Err(bots_pause(remaining)),
                    None if no_maps => Err(RoomCode::Bad),
                    None => Ok(()),
                }) {
                    Err(code) => code,
                    Ok(()) => self
                        .room_create(
                            who,
                            spec,
                            Made::Before {
                                kind: wire::RoomKind {
                                    entry,
                                    players: Players::WithBots,
                                },
                            },
                            now,
                        )
                        .err()
                        .map_or(RoomCode::None, code_of),
                };
                if code != RoomCode::None {
                    log::info!("{}: create a room with bots: refused ({code:?})", who.name);
                }
                if let Some(remaining) = cooldown {
                    self.pvb_send_cooldown_notice(who.addr, remaining);
                }
                self.send_room_state(who, code, now);
            }
        }
    }

    /// The movie's Play with rooms on: straight into a room, no search
    /// shown; the state answers it.
    fn room_play_pressed(&mut self, who: &Who, now: Instant) {
        // A place in a match (closed early, or signed in again): back to it,
        // as the game's own Play does (`play`).
        if self.back_to_seat(who.addr, now) {
            log::info!("{} pressed Play: back to its seat", who.name);
        } else {
            self.room_quick_or_offline(who, now);
        }
        self.send_room_state(who, RoomCode::None, now);
    }

    /// The owner's Start in its private room (the owner's of 2026-10-26):
    /// its match now, on the vote's winner, with whoever can play
    /// (`room_start`; one is enough). Anyone else's, an open room's, or one
    /// while its match is played does nothing. A match that may not be made
    /// now (`room_start`) tells every member why.
    fn room_start_pressed(&mut self, who: &Who, now: Instant) {
        let rng = &mut self.rng;
        match self.rooms.start(who.account_id, &mut |bound| {
            rng.below(bound as u32) as usize
        }) {
            Ok(Due::Start { key, card }) => {
                log::info!("{}: started its room {key}'s match", who.name);
                self.room_start(key, card, now);
            }
            Err(refused) => log::info!("{}: Start in a room: refused ({refused:?})", who.name),
        }
    }

    /// A full room's queue (the owner's of 2026-10-17): from the lobby
    /// only, one at a time; a room with a place is joined at once
    /// ([`Self::room_join`]). A squad mate free in the lobby waits with it
    /// (`room_mate`). The state answers it.
    fn room_queue(&mut self, who: &Who, key: u32, now: Instant) {
        let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
        let mate = self.room_mate(who.account_id);
        let free = self.rooms.get(key).is_some_and(|room| {
            let comes = mate.is_some_and(|(mate, _)| !room.members.contains(&mate));
            let beside = self
                .store
                .squads()
                .mate_of(who.account_id)
                .filter(|mate| room.members.contains(mate));
            room.has_places(1 + usize::from(comes), beside)
        });
        if free && self.room_enter_fit(who).is_ok() {
            // Places for all: a join (`room_join` answers it).
            self.room_join(who, key, now);
            return;
        }
        let code = match self.room_enter_fit(who) {
            Err(code) => code,
            Ok(()) => {
                let before = self.rooms.queue_place(who.account_id);
                match self.room_enqueue_party(who, gear, mate, key, QueueChoice::Chosen, now) {
                    Ok(place) => {
                        // Queue stays lit while queued: a press again
                        // is logged only when the place moved.
                        if before != Some((key, place)) {
                            log::info!("{}: waits in room {key}'s queue, place {place}", who.name);
                        }
                        RoomCode::None
                    }
                    Err(refused) => code_of(refused),
                }
            }
        };
        self.send_room_state(who, code, now);
    }

    /// Join the room with that key, a commander's mate along (`room_mate`);
    /// one in no room that finds no place (the room full, its match with
    /// none left, or a squad's two not on one side) waits in its queue, its
    /// mate with it. The state answers it.
    fn room_join(&mut self, who: &Who, key: u32, now: Instant) {
        let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
        let mate = self.room_mate(who.account_id);
        let code = match self.room_enter_fit(who) {
            Err(code) => code,
            Ok(()) => match self.rooms.join_with(who.account_id, gear, mate, key, now) {
                Ok(()) => {
                    log::info!("{}: joined room {key}", who.name);
                    RoomCode::None
                }
                Err(Refused::Full) if self.rooms.key_of(who.account_id).is_none() => {
                    match self.room_enqueue_party(who, gear, mate, key, QueueChoice::Chosen, now) {
                        Ok(place) => {
                            log::info!(
                                "{}: room {key} has no place for it: it waits in its queue, \
                                 place {place}",
                                who.name
                            );
                            RoomCode::None
                        }
                        Err(refused) => code_of(refused),
                    }
                }
                Err(refused) => code_of(refused),
            },
        };
        if code != RoomCode::None {
            log::info!("{}: join room {key}: refused ({code:?})", who.name);
        }
        // Into the room first: its match, if one is played, after
        // `RoomRules::late_join_wait` or on the member's ask (the tick).
        self.send_room_state(who, code, now);
    }

    /// Whether joining the room with `key` (0: the room Play would take
    /// now) offers one of the asker's kit presets (`presets.md`): the one
    /// with the highest gear level the room's max level allows. Nothing for
    /// a room of any max level or a private one (unless the kits cannot
    /// play: `presets::offer`), for no room, or while the asker may join
    /// none (the join then says why). Play that would queue is offered,
    /// instead, the Join offer of a room of the other bracket with a place
    /// ([`Self::room_instead_of_queue`], the owner's of 2026-10-30).
    fn room_offer(&mut self, who: &Who, key: u32) {
        let unix = quests::now();
        let (gear, levels, kits_play, active) = {
            let account = who.account.locked();
            (
                matchmaking::gear_level(&account, unix),
                presets::levels(&account, unix),
                rules::kits_can_play(&account, unix),
                account.active_preset,
            )
        };
        // Play picks a room for the squad's gear and places (`play_party`).
        let (mate, party_gear) = self.play_party(who.account_id, gear);
        let places = 1 + usize::from(mate.is_some());
        let (target, about) = match key {
            0 if self.rooms.of(who.account_id).is_none() => {
                let filled = self.public_rooms();
                match self.room_for_play(filled, who.account_id, party_gear, places) {
                    Some(key)
                        if kits_play && self.rooms.get(key).is_some_and(|room| {
                            room.host.mixed() && room.members.is_empty()
                        }) =>
                    {
                        self.room_instead_of_empty(who.account_id, gear, mate, |max| {
                            presets::offer(gear, max, &levels, kits_play, active)
                        })
                        .map_or((None, OfferRoom::Entered), |(key, about)| (Some(key), about))
                    }
                    Some(key) => (Some(key), OfferRoom::Entered),
                    // A pair's queue offers no room of the other bracket:
                    // a preset changes the asker's gear, not its mate's.
                    None if mate.is_some() => (None, OfferRoom::Entered),
                    None => match self.room_instead_of_queue(
                        filled,
                        who.account_id,
                        gear,
                        &levels,
                        kits_play,
                        active,
                    ) {
                        Some(key) => (Some(key), OfferRoom::InsteadOfQueue),
                        None => (None, OfferRoom::Entered),
                    },
                }
            }
            0 => (None, OfferRoom::Entered),
            key => (Some(key), OfferRoom::Entered),
        };
        let room = match self.room_fit(who) {
            Ok(()) => target.and_then(|key| self.rooms.get(key)),
            Err(_) => None,
        };
        // A join refused at the door (the join then says why) is about no
        // room Play goes to instead.
        let about = room.map_or(OfferRoom::Entered, |_| about);
        let max_level = room.map_or(0, model::Room::max_level);
        let offered = match room {
            Some(_) => presets::offer(gear, max_level, &levels, kits_play, active),
            None => Offer::None,
        };
        let (kind, preset, level) = match offered {
            Offer::None if matches!(
                about, OfferRoom::InsteadOfEmpty { .. } | OfferRoom::QueueInsteadOfEmpty { .. }
            ) => (OfferKind::Manual, 0, 0),
            Offer::None => (OfferKind::None, 0, 0),
            Offer::Higher { preset, level } => (OfferKind::Higher, preset, level),
            Offer::Fits { preset, level } => (OfferKind::Fits, preset, level),
            Offer::Unfit { preset, level } => (OfferKind::Unfit, preset, level),
        };
        if preset != 0 {
            log::info!(
                "{}: room {} (max level {max_level}) offers preset {preset} (level {level}; gear {gear}){}",
                who.name,
                target.unwrap_or(0),
                match about {
                    OfferRoom::Entered => "",
                    OfferRoom::InsteadOfQueue => ", instead of Play's queue",
                    OfferRoom::InsteadOfEmpty { .. } => ", instead of an empty room",
                    OfferRoom::QueueInsteadOfEmpty { .. } => ", queue instead of an empty room",
                }
            );
        }
        let answer = wire::room_offer(
            key,
            &RoomOffer {
                key: target.unwrap_or(0),
                kind,
                preset,
                level,
                gear,
                max_level,
                about,
            },
        );
        self.send_made(who.addr, answer);
    }

    /// "Switch and enter": preset `preset` the active one (its kits put on),
    /// then the room with `key` as its Queue takes it (a join with places,
    /// else its queue: a Join's or a full room's Queue's offer), or Play
    /// (`key` 0). A preset that could not be chosen joins nothing (code 14).
    fn room_preset_join(&mut self, who: &Who, preset: u8, key: u32, now: Instant) {
        // A soldier's join is its commander's: its loadout stays.
        if self.squad_soldier(who.account_id) {
            self.send_room_state(who, RoomCode::SquadLeader, now);
            return;
        }
        match self.preset_choose(who, preset) {
            Ok(_) => {
                self.send_presets(who, PresetDone::Chosen, preset);
                if key == 0 {
                    self.room_play_pressed(who, now);
                } else {
                    self.room_queue(who, key, now);
                }
            }
            Err(_) => self.send_room_state(who, RoomCode::PresetRefused, now),
        }
    }

    /// The create in one request (`wire::RoomCreate`, the movie's since 2026-11-20): a private
    /// room, its PIN and pool in it. Its settings are kept as the rules' defaults, as for the
    /// chain's create (the window has no size, level or wait of a private room). Answered with
    /// the state.
    pub(super) fn room_create_text(
        &mut self,
        who: &Who,
        create: Result<wire::RoomCreate, wire::BadCreate>,
        now: Instant,
    ) {
        self.room_shown(who.account_id);
        let code = match create {
            Err(wire::BadCreate) => RoomCode::Bad,
            Ok(create) => match self.room_fit(who) {
                Err(code) => code,
                Ok(()) => {
                    let default = wire::rules().default;
                    // A room with bots its maker's size (the room refuses one
                    // Play vs Bots does not offer); without, a private room's,
                    // and a PIN (a room of players open to anyone is Play's).
                    let (players, size) = match create.kind {
                        wire::PrivateKind::Players if create.pin.is_none() => {
                            self.send_room_state(who, RoomCode::PublicCreate, now);
                            log::info!(
                                "{}: create a room in one request: refused (players alone, no PIN)",
                                who.name
                            );
                            return;
                        }
                        wire::PrivateKind::Players => (PrivatePlayers::Humans, default.size),
                        wire::PrivateKind::WithBots { size, version } => {
                            if !self.settings.pvb.sizes().contains(&size) {
                                log::info!(
                                    "{}: create a room with bots in one request: refused (size {size} not offered; allowed {:?})",
                                    who.name,
                                    self.settings.pvb.sizes()
                                );
                                self.send_room_state(who, RoomCode::Bad, now);
                                return;
                            }
                            if let Some(remaining) = self.pvb_cooldown_remaining(who.account_id, now) {
                                self.pvb_send_cooldown_notice(who.addr, remaining);
                                log::info!(
                                    "{}: create a room with bots in one request: refused (PvB AFK cooldown {} s left)",
                                    who.name,
                                    remaining.as_secs()
                                );
                                self.send_room_state(who, bots_pause(remaining), now);
                                return;
                            }
                            (PrivatePlayers::WithBots { version }, size)
                        }
                    };
                    let door = Door::Private {
                        pin: create.pin,
                        players,
                    };
                    let spec = RoomSpec {
                        size,
                        max_level: default.max_level,
                        wait: default.wait,
                        min_side: default.min_side,
                    };
                    let made = Made::InRequest {
                        door,
                        pool: create.pool.of(&self.room_map_ids()),
                    };
                    match self.room_create(who, spec, made, now) {
                        Ok(key) => {
                            self.room_remember(who, key, spec);
                            RoomCode::None
                        }
                        Err(refused) => code_of(refused),
                    }
                }
            },
        };
        if code != RoomCode::None {
            log::info!(
                "{}: create a room in one request: refused ({code:?})",
                who.name
            );
        }
        self.send_room_state(who, code, now);
    }

    /// What the movie asks of the missions (`wire_missions::MissionAsk`): the ones offered, or a room of one.
    pub(super) fn mission_ask(&mut self, who: &Who, ask: Result<MissionAsk, BadMissionAsk>, now: Instant) {
        let made = match ask {
            Ok(MissionAsk::List { language }) => return self.send_mission_list(who, &language),
            Ok(MissionAsk::Invite { account }) => return self.room_invite(who, account, now),
            Ok(MissionAsk::Make { pin, map }) => self.make_mission_room(who, pin, map, now),
            Err(BadMissionAsk) => Err(RoomCode::Bad),
        };
        self.room_shown(who.account_id);
        let code = made.err().unwrap_or(RoomCode::None);
        if code != RoomCode::None {
            log::info!("{}: create a mission's room: refused ({code:?})", who.name);
        }
        self.send_room_state(who, code, now);
    }

    fn send_mission_list(&mut self, who: &Who, language: &str) {
        let language = Language::of(language);
        if let Some(player) = self.player_mut(who.addr) {
            player.mission_language = language;
        }
        let missions = &self.settings.rooms.missions;
        let cards: Vec<_> = missions.iter().map(|(&map, offered)| offered.card(map, language)).collect();
        let list = wire_missions::mission_list(self.settings.rooms.mission_needs_pin, &cards);
        self.send_made(who.addr, list);
    }

    fn make_mission_room(&mut self, who: &Who, pin: Option<u16>, map: maps::MapId, now: Instant) -> Result<(), RoomCode> {
        self.room_fit(who)?;
        let most = self.settings.rooms.missions.get(&map).ok_or(RoomCode::Bad)?.most();
        if pin.is_none() && self.settings.rooms.mission_needs_pin {
            return Err(RoomCode::PublicCreate);
        }
        let default = wire::rules().default;
        let spec = RoomSpec {
            size: most,
            max_level: default.max_level,
            wait: default.wait,
            min_side: default.min_side,
        };
        let players = PrivatePlayers::Mission { level: MissionLevel::default() };
        let made = Made::InRequest { door: Door::Private { pin, players }, pool: vec![map] };
        self.room_create(who, spec, made, now).map(drop).map_err(code_of)
    }

    /// The owner of a mission's room chooses one of its mission's difficulties.
    fn room_level_pressed(&mut self, who: &Who, level: MissionLevel) {
        let offered = self.rooms.of(who.account_id).and_then(|room| {
            self.settings.rooms.missions.get(room.pool.first()?)
        });
        if !offered.is_some_and(|offered| offered.offers(level)) || !self.rooms.set_level(who.account_id, level) {
            log::info!("{}: choose difficulty {}: refused", who.name, level.0);
        }
    }

    /// A room made by hand or by Play.
    fn room_create(
        &mut self,
        who: &Who,
        spec: RoomSpec,
        made: Made,
        now: Instant,
    ) -> Result<u32, Refused> {
        let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
        let key = match made {
            Made::Before { kind } => {
                // A draft names the create window's entries.
                let entries = self.room_map_ids();
                let default = self.standard_pool();
                // A room with a PIN asks for the one its maker gave just before; it
                // has no max level (the owner's of 2026-10-26), the window's is
                // only kept for the next open room (`room_remember`).
                let mut taken_pin =
                    || self.rooms.take_pin(who.account_id, now).ok_or(Refused::Bad);
                let door = match kind {
                    wire::RoomKind::OPEN => Door::Open {
                        max_level: spec.max_level,
                    },
                    wire::RoomKind { entry, players } => Door::Private {
                        pin: match entry {
                            wire::Entry::Open => None,
                            wire::Entry::Pin => Some(taken_pin()?),
                        },
                        players: match players {
                            Players::Humans => PrivatePlayers::Humans,
                            Players::WithBots => PrivatePlayers::WithBots { version: None },
                            // No create of this form is of a mission.
                            Players::Mission { .. } => return Err(Refused::Bad),
                        },
                    },
                };
                let bot_maps = self.bot_maps_behind(door);
                let rng = &mut self.rng;
                self.rooms.create(
                    who.account_id,
                    gear,
                    Spec {
                        size: spec.size,
                        wait: spec.wait,
                        door,
                        min_players: 2 * spec.min_side,
                    },
                    &entries,
                    &default,
                    &bot_maps,
                    self.settings.rooms.max_rooms,
                    now,
                    &mut |bound| rng.below(bound as u32) as usize,
                )?
            }
            Made::InRequest { door, pool } => {
                let bot_maps = self.bot_maps_behind(door);
                let rng = &mut self.rng;
                self.rooms.create_with_pool(
                    who.account_id,
                    gear,
                    Spec {
                        size: spec.size,
                        wait: spec.wait,
                        door,
                        min_players: 2 * spec.min_side,
                    },
                    pool,
                    &bot_maps,
                    self.settings.rooms.max_rooms,
                    &mut |bound| rng.below(bound as u32) as usize,
                )?
            }
        };
        let (pool, size, door) = match self.rooms.get(key) {
            Some(room) => (room.pool.len(), room.spec.size, room.spec.door),
            None => return Ok(key),
        };
        let private = match door {
            Door::Open { .. } => None,
            Door::Private { pin, players } => Some(format!(
                "{}{}",
                pin.map_or("no PIN", |_| "PIN"),
                match players {
                    PrivatePlayers::Humans => String::new(),
                    PrivatePlayers::WithBots { version: None } => ", with bots".to_owned(),
                    PrivatePlayers::WithBots { version: Some(version) } => format!(", with bots, free for all {version:?}"),
                    PrivatePlayers::Mission { .. } => ", of a mission".to_owned(),
                }
            )),
        };
        match private {
            Some(private) => log::info!(
                "{}: made room {key}: private ({private}), {} v {}, started by its owner, any \
                 equipment, {pool} maps",
                who.name,
                size,
                size,
            ),
            None => log::info!(
                "{}: made room {key}: {} v {}, from {} v {}, max level {}, wait {} s, no PIN, \
                 {pool} maps",
                who.name,
                spec.size,
                spec.size,
                spec.min_side,
                spec.min_side,
                spec.max_level,
                spec.wait
            ),
        }
        // A commander's mate comes in with it (`room_mate`), no PIN typed:
        // a room made by hand, by Play or by the scale-out alike (the
        // owner's of 2026-10-31).
        if let Some(mate) = self.room_mate(who.account_id)
            && let Err(refused) = self.rooms.bring_mate(who.account_id, mate, key)
        {
            log::info!(
                "{}: its squad mate stays out of room {key} ({refused:?})",
                who.name
            );
        }
        Ok(key)
    }

    /// A room made by hand: its settings are its maker's create window's
    /// start from now on, kept with the account (the owner's of
    /// 2026-10-20), its PIN too (2026-11-19: pretyped). A room Play makes
    /// keeps nothing. The settings as the window sent them (`spec`): a
    /// private room's size and players to start are not its own (it has
    /// none), but the window's, kept for its next open room; one with bots
    /// has its size, kept beside them (since 2026-12-23).
    fn room_remember(&self, who: &Who, key: u32, spec: RoomSpec) {
        let Some(room) = self.rooms.get(key) else {
            return;
        };
        let (kind, spec) = match room.spec.door {
            Door::Private { players: PrivatePlayers::WithBots { version }, .. } => (
                wire::PrivateKind::WithBots { size: room.spec.size, version },
                RoomSpec { size: wire::rules().default.size, ..spec },
            ),
            Door::Private { players: PrivatePlayers::Humans, .. } | Door::Open { .. } => (wire::PrivateKind::Players, spec),
            // The create window makes none, so it starts with none.
            Door::Private { players: PrivatePlayers::Mission { .. }, .. } => return,
        };
        let settings = RoomSettings::of_room(spec, kind, room.spec.door.pin(), &room.pool, &self.room_entries());
        let mut account = who.account.locked();
        if account.room_settings.as_ref() != Some(&settings) {
            account.room_settings = Some(settings);
            self.accounts.mark_dirty(who.account_id);
        }
    }

    /// Play for a game whose movie has rooms: into an open room, or a
    /// new one; the lobby state, so the movie shows it. Its own room if it
    /// has one.
    pub(super) fn room_play(&mut self, who: &Who, now: Instant) {
        self.room_shown(who.account_id);
        self.room_quick_or_offline(who, now);
        self.send(who.addr, lobby::client_state(&ClientState::Lobby, None));
    }

    /// Play pressed: [`Self::room_quick`]; offline, where no public room is played, the chat says so instead.
    fn room_quick_or_offline(&mut self, who: &Who, now: Instant) {
        match self.settings.profile {
            Profile::Online => self.room_quick(who, now),
            Profile::Offline => {
                log::info!("{} pressed Play: offline, no public room", who.name);
                self.offline_send_notice(who.addr);
            }
        }
    }

    /// Play fills public rooms first. When all compatible rooms are full,
    /// players queue together by gear bracket.
    /// A squad goes together: into the mate's room when it is in one (its
    /// queue when that is full), else the mate free in the lobby comes along
    /// (`play_party`): a room with places for both, by the higher gear of
    /// the two, or the queue together, or a new room.
    fn room_quick(&mut self, who: &Who, now: Instant) {
        if self.rooms.of(who.account_id).is_some() {
            return;
        }
        if let Err(code) = self.room_enter_fit(who) {
            self.room_notes.insert(who.account_id, RoomNote::Outside(code));
            return;
        }
        let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
        if self.room_quick_to_mate(who, gear, now) {
            self.room_notes.remove(&who.account_id);
            return;
        }
        let (mate, party_gear) = self.play_party(who.account_id, gear);
        let places = 1 + usize::from(mate.is_some());
        let filled = self.public_rooms();
        let result = if let Some(key) = self.room_for_play(filled, who.account_id, party_gear, places) {
            self.rooms.join_with(who.account_id, gear, mate, key, now)
        } else if let Some(key) = self.play_queue(filled, who.account_id, party_gear) {
            self.room_enqueue_party(who, gear, mate, key, QueueChoice::Play, now)
                .map(|_| ())
        } else {
            // Its mate comes in with it (`room_create`).
            self.room_create_public(who, filled.bracket(party_gear), now)
                .map(|_| ())
        };
        match result {
            Ok(()) => {
                self.room_notes.remove(&who.account_id);
            }
            Err(refused) => {
                self.room_notes.insert(who.account_id, RoomNote::Outside(code_of(refused)));
            }
        }
    }

    /// Play of one whose squad mate is in a room: into that room beside it,
    /// or its queue when the room is full. False when that room does not
    /// take it (its PIN, its max level, turned out of it): Play goes on as
    /// for anyone.
    fn room_quick_to_mate(&mut self, who: &Who, gear: u8, now: Instant) -> bool {
        let Some(mate) = self.store.squads().mate_of(who.account_id) else {
            return false;
        };
        let Some(key) = self.rooms.key_of(mate) else {
            return false;
        };
        if self.rooms.get(key).is_some_and(|room| room.host == Host::Lobby) {
            return false;
        }
        match self
            .rooms
            .join_with(who.account_id, gear, Some((mate, gear)), key, now)
        {
            Ok(()) => {
                log::info!("{}: Play: into its squad mate's room {key}", who.name);
                true
            }
            Err(Refused::Full) => match self.rooms.enqueue(who.account_id, gear, key, now) {
                Ok(place) => {
                    log::info!(
                        "{}: Play: its squad mate's room {key} is full; waits in its queue, \
                         place {place}",
                        who.name
                    );
                    true
                }
                Err(_) => false,
            },
            Err(_) => false,
        }
    }

    /// The queue Play puts the account in when no room of its bracket takes
    /// it now: the one it waits in, if of its bracket, else a shortest.
    /// None: Play makes the bracket's first room.
    fn play_queue(&self, filled: PublicRooms, account_id: u32, gear: u8) -> Option<u32> {
        self.rooms
            .queue_place(account_id)
            .map(|(key, _)| key)
            .filter(|key| {
                self.rooms
                    .get(*key)
                    .is_some_and(|room| filled.bracket(gear).contains(room))
            })
            .or_else(|| self.room_queue_for_play(filled, gear))
    }

    /// Only the commander changes gear. Keep both places together and
    /// skip any room whose cap would still exclude the mate. Only a switch
    /// of gear the popup can take: a room whose cap the gear is over, or
    /// one it is let into with a higher preset to switch to (never a popup
    /// of no preset to a room it may already enter or queue for).
    fn room_instead_of_empty(
        &self,
        account: u32,
        gear: u8,
        mate: Option<(u32, u8)>,
        offer: impl Fn(u8) -> Offer,
    ) -> Option<(u32, OfferRoom)> {
        let places = 1 + usize::from(mate.is_some());
        let room = self.rooms
            .all()
            .filter(|room| room.is_public() && !room.members.is_empty())
            .filter(|room| !room.kicked.contains(&account))
            .filter(|room| mate.is_none_or(|(id, level)| {
                room.lets_in(level) && !room.kicked.contains(&id)
            }))
            .filter(|room| !room.lets_in(gear) || offer(room.max_level()) != Offer::None)
            // Prefer a switch the player can accept immediately. If none
            // fits, the popup still explains how to change gear manually.
            .min_by_key(|room| (
                matches!(offer(room.max_level()), Offer::None),
                std::cmp::Reverse(room.members.len()),
                room.free_places() < places,
                room.max_level(),
                room.key,
            ))?;
        let players = room.members.len() as u8;
        let about = if room.free_places() < places {
            OfferRoom::QueueInsteadOfEmpty { players }
        } else {
            OfferRoom::InsteadOfEmpty { players }
        };
        Some((room.key, about))
    }

    /// When Play would queue, a preset may open a room with a free place.
    fn room_instead_of_queue(
        &self,
        filled: PublicRooms,
        account_id: u32,
        gear: u8,
        levels: &[Option<u8>; presets::PRESETS],
        kits_play: bool,
        active: u8,
    ) -> Option<u32> {
        self.play_queue(filled, account_id, gear)?;
        if filled == PublicRooms::Levels {
            return self.rooms
                .all()
                .filter(|room| room.is_public() && room.free_places() > 0)
                .filter(|room| self.rooms.queue_len(room.key) == 0 && !room.kicked.contains(&account_id))
                .filter(|room| matches!(
                    presets::offer(gear, room.max_level(), levels, kits_play, active),
                    Offer::Fits { .. }
                ))
                .min_by_key(|room| (std::cmp::Reverse(room.members.len()), room.max_level(), room.key))
                .map(|room| room.key);
        }
        let other = PublicBracket::of(gear).other();
        let level = match presets::offer(gear, other.max_level(), levels, kits_play, active) {
            Offer::Higher { level, .. } | Offer::Fits { level, .. } => level,
            Offer::None | Offer::Unfit { .. } => return None,
        };
        if PublicBracket::of(level) != other {
            return None;
        }
        self.room_in_bracket(account_id, level, other, 1)
    }

    /// Queue in the same bracket. Counts for expansion are across all
    /// these queues, not per room.
    fn room_queue_for_play(&self, filled: PublicRooms, gear: u8) -> Option<u32> {
        self.rooms
            .all()
            .filter(|room| filled.bracket(gear).contains(room))
            .min_by_key(|room| (self.rooms.queue_len(room.key), room.key))
            .map(|room| room.key)
    }

    fn room_create_public(
        &mut self,
        who: &Who,
        bracket: PublicBracket,
        now: Instant,
    ) -> Result<u32, Refused> {
        // A previous visit to the private-room form must not change Play's
        // map pool or remembered settings.
        self.rooms.forget_draft(who.account_id);
        let key = self.room_create(
            who,
            RoomSpec {
                size: wire::rules().default.size,
                max_level: bracket.max_level(),
                wait: wire::rules().default.wait,
                min_side: wire::rules().default.min_side,
            },
            Made::Before {
                kind: wire::RoomKind::OPEN,
            },
            now,
        )?;
        Ok(key)
    }

    /// Only connected, ready waiters count toward demand: Play's and a
    /// public room's Queue alike. A changed loadout of Play's is routed again
    /// before counting.
    fn room_scale_queues(&mut self, now: Instant) {
        if self.maintenance_is_near() {
            return;
        }
        for (waiting, key) in self.rooms.play_queue() {
            let account_id = waiting.lead();
            let Some(who) = self.who_is(account_id) else {
                continue;
            };
            if self.room_unseen.contains_key(&account_id) || self.room_enter_fit(&who).is_err() {
                continue;
            }
            let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
            let (mate, gear) = self.play_party(account_id, gear);
            let filled = self.public_rooms();
            let same_bracket = self
                .rooms
                .get(key)
                .is_some_and(|room| filled.bracket(gear).contains(room));
            let places = 1 + usize::from(mate.is_some());
            if !same_bracket || self.room_for_play(filled, account_id, gear, places).is_some() {
                self.room_quick(&who, now);
            }
        }
        // Routing changed equipment can put players into another room's
        // queue. Fill its free places before counting remaining demand.
        self.room_admit_queues(now);
        // Every tick comes here: with nobody waiting it looks for no files.
        if self.rooms.public_queue().is_empty() {
            return;
        }
        let filled = self.public_rooms();
        for bracket in PublicBracket::ALL {
            loop {
                // Each entry's lead (one alone, or a commander with the mate
                // its Play takes, `play_party`), by the pair's gear.
                let waiting: Vec<_> = self
                    .rooms
                    .public_queue()
                    .into_iter()
                    .filter_map(|(waiting, _)| {
                        let account_id = waiting.lead();
                        let who = self.who_is(account_id)?;
                        if self.room_unseen.contains_key(&account_id)
                            || self.room_enter_fit(&who).is_err()
                        {
                            return None;
                        }
                        let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
                        let (mate, party_gear) = self.play_party(account_id, gear);
                        (filled.bracket(party_gear) == bracket).then_some((who, gear, mate))
                    })
                    .collect();
                let players: usize = waiting
                    .iter()
                    .map(|(_, _, mate)| 1 + usize::from(mate.is_some()))
                    .sum();
                if players < wire::rules().scale_players {
                    break;
                }
                let Ok(key) = self.room_create_public(&waiting[0].0, bracket, now) else {
                    // Capacity or map configuration failure: keep everyone
                    // queued, including the player who would make the room.
                    break;
                };
                // In the queue's order, a pair together or neither (one place
                // left for it: both stay queued); its maker's mate came with
                // it (`room_create`).
                for (who, gear, mate) in waiting.iter().skip(1) {
                    let _ = self.rooms.join_with(who.account_id, *gear, *mate, key, now);
                }
                log::info!(
                    "Room {key}: opened for queued players, max level {}",
                    bracket.max_level()
                );
            }
        }
    }

    /// A member of a room as the asker is told it.
    /// Each squad of `room` whose two members are both in it, numbered 1,
    /// 2, ... in the list's order: its mark (`Member::squad`).
    fn room_squad_marks(&self, room: &model::Room) -> HashMap<u32, u8> {
        let squads = self.store.squads();
        let mut marks = HashMap::new();
        let mut next = 0_u8;
        for &member in &room.members {
            if marks.contains_key(&member) {
                continue;
            }
            if let Some(mate) = squads
                .mate_of(member)
                .filter(|mate| room.members.contains(mate))
            {
                next = next.saturating_add(1).min(wire::SQUAD_MARKS);
                marks.insert(member, next);
                marks.insert(mate, next);
            }
        }
        marks
    }

    fn room_member(
        &self,
        who: &Who,
        room: &model::Room,
        account_id: u32,
        marks: &HashMap<u32, u8>,
        unix: u64,
    ) -> Member {
        let gear = self.accounts.get(account_id).map_or(0, |account| {
            matchmaking::gear_level(&account.locked(), unix)
        });
        Member {
            gear,
            owner: room.owner() == Some(account_id),
            me: account_id == who.account_id,
            in_match: room.in_match.contains(&account_id),
            fit: self.member_fit(account_id),
            away: !self.by_account.contains_key(&account_id)
                || self.room_unseen.contains_key(&account_id),
            squad: marks.get(&account_id).copied(),
            name: self.name_of(account_id).unwrap_or_default(),
        }
    }

    /// `3D 00 <GEAR_BY_ACCOUNT> <account>`: the kits of a member of a room
    /// now, as the list's side panel shows them to anyone (`S1;G`, a PIN
    /// room's too). Any other account (in no room, or none at all) gets no
    /// answer: account ids cannot be walked for anyone's kits.
    pub(super) fn listed_member_gear(&mut self, who: &Who, account_id: u32) {
        if self
            .rooms
            .all()
            .any(|room| room.members.contains(&account_id))
        {
            self.send_gear(who, account_id, account_id);
        } else {
            log::info!(
                "{} asked for the kits of account {account_id}: in no room",
                who.name
            );
        }
    }

    /// `3D 00 <GEAR_IN_ROOM> <place + 20 × check>`: the kits of the member
    /// at that place of the asker's room, if the check is its serial's now
    /// (a member came or went since its list was drawn: no answer).
    pub(super) fn room_member_gear(&mut self, who: &Who, value: u32) {
        let member = wire::member_gear_place(value).and_then(|(place, check)| {
            let room = self.rooms.of(who.account_id)?;
            (room.serial % wire::KICK_CHECKS == check)
                .then(|| room.members.get(usize::from(place)).copied())
                .flatten()
        });
        match member {
            Some(account_id) => self.send_gear(who, account_id, account_id),
            None => log::info!(
                "{} asked for the kits of a member of its room: not in it now",
                who.name
            ),
        }
    }

    /// Who is in the room of that key, for anyone looking at the list (the
    /// owner's of 2026-10-20), never by side: in every mode and state the
    /// room's players as at its vote, those in its match marked (the owner's
    /// of 2026-11-13: "always like at voting", "just what players are in the
    /// game"). Nobody: the room is gone.
    fn room_members(&self, who: &Who, key: u32) -> Vec<ListMember> {
        let Some(room) = self.rooms.get(key) else {
            return Vec::new();
        };
        let unix = quests::now();
        let marks = self.room_squad_marks(room);
        room.members
            .iter()
            .map(|&account_id| ListMember {
                member: self.room_member(who, room, account_id, &marks, unix),
                account_id,
            })
            .collect()
    }

    /// The asker's room as the movie is told it.
    fn room_view(&self, who: &Who, now: Instant) -> Option<RoomView> {
        let room = self.rooms.of(who.account_id)?;
        let tally = room.tally();
        let mine = room.votes.get(&who.account_id).copied();
        let unix = quests::now();
        let marks = self.room_squad_marks(room);
        let members = room
            .members
            .iter()
            .map(|&account_id| self.room_member(who, room, account_id, &marks, unix))
            .collect();
        let (phase, secs) = phase_of(room, now);
        let (join_in, join_hold) = match self.room_join_in(who, room, now) {
            Ok(secs) => (secs, None),
            Err(hold) => (None, Some(hold)),
        };
        Some(RoomView {
            mixed: room.host.mixed().then(|| wire::MixedBallot {
                bots: self.standing_bots(room, now),
                bot_cards: room.cards.iter().filter(|card| card.bots()).count() as u8,
            }),
            key: room.key,
            level: self.room_level(room),
            max_level: room.max_level(),
            size: room.spec.size,
            wait: room.spec.wait,
            phase,
            secs,
            owner: room.owner() == Some(who.account_id),
            pool: room.pool.len() as u16,
            serial: room.serial,
            kind: room.spec.door.kind(),
            cards: room
                .cards
                .iter()
                .enumerate()
                .map(|(index, &card)| Card {
                    shown: card.played.into(),
                    votes: tally[index],
                    mine: mine == Some(index as u8),
                })
                .collect(),
            members,
            last: room.last.map(|card| card.played.into()),
            min_players: room.needs() as u8,
            // The vote is open until the match starts: no map is fixed
            // before (the cards show the votes).
            next_map: 0,
            switch: self.room_switch(who, room),
            join_in,
            join_hold,
            // A private room's teams as its owner arranged them.
            teams: (!room.is_open() && !room.is_mission()).then(|| {
                room.members
                    .iter()
                    .map(|member| room.sides.get(member).copied().unwrap_or(0))
                    .collect()
            }),
            own_players: self.own_players(room, now),
        })
    }

    /// Whether a room's match being played takes a member of the room now
    /// (`room_late_join` would put one in), and why not: a maintenance
    /// near; its sides full; or what the match server says (a joiner on its
    /// way in, a game loading, its last 30 s, its end, every place taken).
    /// `Err(None)`: it takes nobody, and nobody says why.
    fn late_hold(
        &self,
        match_id: u32,
        running: &Running,
        room: &model::Room,
        now: Instant,
    ) -> Result<(), Option<JoinHold>> {
        // Nobody comes into a mission under way.
        if room.is_mission() {
            return Err(None);
        }
        if self.maintenance_is_near() {
            return Err(Some(JoinHold::Maintenance));
        }
        // The side a joiner would go to is full (the room's size), or the
        // match has no place left: the side does not depend on who comes.
        let live = self.host.live(running.ticket.match_id, now);
        let (sides, rule) =
            self.late_rule(match_id, running, live.as_ref(), usize::from(room.spec.size));
        if rule.room == 0 {
            return Err(Some(JoinHold::PlayerLimit));
        }
        // Anyone not strong: a strong one's side is `room_join_in`'s.
        let anyone = Worth::of([Strength::ZERO]);
        let bots = running.live_bots(live.as_ref());
        if late_side(room, sides, bots, anyone, None, GoesTo::Either, &rule).is_none() {
            return Err(Some(JoinHold::Full));
        }
        if self.late_admission(running, now) {
            return Ok(());
        }
        Err(self
            .host
            .closed(running.ticket.match_id, now)
            .map(join_hold))
    }

    /// The member came while its room's match is played: seconds until it
    /// goes into it (the tick puts it in), or why it cannot now (the
    /// owner's of 2026-10-20: players are told). `Ok(None)`: it is in it,
    /// cannot play as it is (its kit or gear: the movie has its own text
    /// for that, from `fit`), or the match takes nobody and nobody says
    /// why.
    fn room_join_in(
        &self,
        who: &Who,
        room: &model::Room,
        now: Instant,
    ) -> Result<Option<u32>, JoinHold> {
        let Stage::InMatch { match_id, .. } = room.stage else {
            return Ok(None);
        };
        let Some(running) = self.matches.get(&match_id) else {
            return Ok(None);
        };
        let left = || {
            let at = self
                .room_join_at
                .get(&who.account_id)
                .copied()
                .unwrap_or(now + wire::rules().late_join_wait);
            at.saturating_duration_since(now).as_millis().div_ceil(1000) as u32
        };
        // Its place in the match is kept (its game started anew, or came
        // back from it): free in the lobby, it goes back to it as Play
        // takes it, whatever the match takes now (`room_late_join`).
        if room.in_match.contains(&who.account_id) {
            return Ok(self.room_free(who.account_id).map(|_| if self.room_is_to_take_back(who.account_id) { left() } else { 0 }));
        }
        if self.member_fit(who.account_id) != Fit::Yes {
            return Ok(None);
        }
        match self.late_hold(match_id, running, room, now) {
            Ok(()) => {}
            Err(Some(hold)) => return Err(hold),
            Err(None) => return Ok(None),
        }
        // A squad's side has no place for it (beside its mate, or two
        // together), or a strong player's (the side with fewer strong
        // players): it waits, told the match is full. A soldier whose
        // commander waits is told what the pair is: its commander's check.
        let whose = self
            .waiting_commander(who.account_id, room)
            .unwrap_or(who.account_id);
        if let Some(ready) = self.room_ready(whose) {
            let late = self.late_placement(whose, room, match_id, running, &ready, now);
            if late.placement.is_none() {
                return Err(JoinHold::Full);
            }
        }
        Ok(Some(left()))
    }

    /// Offer a busier lower cap the party can join. Empty permanent
    /// rooms would otherwise be suggested after almost every Play.
    fn room_switch(&self, who: &Who, room: &model::Room) -> Option<RoomSwitch> {
        // Only what a Join would take (no maintenance near, no clan team, a
        // kit that can play).
        self.room_enter_fit(who).ok()?;
        let playing = room.in_match.contains(&who.account_id)
            || self
                .player(who.addr)
                .is_some_and(|player| player.in_match.is_some() || player.connect.is_some());
        if playing {
            return None;
        }
        if !room.host.mixed() && !PublicBracket::UpTo15.contains(room) {
            return None;
        }
        let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
        let (mate, gear) = self.play_party(who.account_id, gear);
        let places = 1 + usize::from(mate.is_some());
        let best = self
            .rooms
            .open_rooms(who.account_id, gear, places)
            .filter(|other| {
                if room.host.mixed() {
                    other.is_public() && !other.members.is_empty()
                        && (1..room.max_level()).contains(&other.max_level())
                } else {
                    PublicBracket::UpTo10.contains(other)
                }
            })
            .min_by_key(|other| (std::cmp::Reverse(other.members.len()), other.max_level(), other.key))?;
        Some(RoomSwitch {
            key: best.key,
            max_level: best.max_level(),
            players: best.members.len() as u8,
            size: best.spec.size,
            name: self.room_name(best),
        })
    }

    fn send_room_state(&mut self, who: &Who, code: RoomCode, now: Instant) {
        let view = self.room_view(who, now);
        let note = self.room_notes.remove(&who.account_id);
        let code = match (code, note) {
            (RoomCode::None, Some(note)) => note.said_in(view.as_ref().map(|room| room.key)),
            (code, _) => code,
        };
        let queued = self.rooms.queue_place(who.account_id);
        let invitation = self.invitation_to(who, now);
        self.send_made(who.addr, wire::room_state(view.as_ref(), code, queued, invitation.as_ref()));
    }

    /// The asker's friends who are members of a room (not waiting in a
    /// queue), but of the asker's own room: a friend's menu offers "Join
    /// room" for these (the owner's of 2026-10-20). Any friend may see its
    /// friend's room; friendship is both ways.
    fn friend_rooms(&self, who: &Who) -> Vec<FriendRoom> {
        let friends = self
            .store
            .account(who.account_id)
            .map(|account| account.locked().friends.clone())
            .unwrap_or_default();
        let mine = self.rooms.key_of(who.account_id);
        friends
            .into_iter()
            .filter_map(|account_id| {
                let room = self.rooms.of(account_id)?;
                (Some(room.key) != mine).then(|| FriendRoom {
                    account_id,
                    key: room.key,
                    players: room.members.len() as u8,
                    size: room.spec.size,
                    pin: room.spec.door.pin().is_some(),
                })
            })
            .take(wire::FRIEND_ROWS)
            .collect()
    }

    /// A room's bots. A mixed room's before the vote ends: those its match would start
    /// with ([`model::Room::bots_to_start`], the places they hold in its match's
    /// list). Once the match starts only bots still present, leaving the
    /// room's member list human.
    fn standing_bots(&self, room: &model::Room, now: Instant) -> u8 {
        // A mission's people are no bots of its room.
        if room.is_mission() {
            return 0;
        }
        let count = match room.stage {
            Stage::Waiting | Stage::Vote { .. } => room.bots_to_start(),
            Stage::InMatch { match_id, .. } => self.bots_playing(match_id, now),
        };
        count as u8
    }

    /// The server's bots still in a room's match being played.
    fn bots_playing(&self, match_id: u32, now: Instant) -> usize {
        // Made before the room is in it, ended with the room out of it (`end_running`).
        let running = self.matches.get(&match_id).expect("a room's match runs while the room is in it");
        let live = self.host.live(running.ticket.match_id, now);
        running.live_bots(live.as_ref()).iter().sum()
    }

    /// The players in all, the room's members and the server's bots, of a match with bots where every player is alone:
    /// the one being played, or the one its vote leads to. `None`: any other match, which its size a side counts.
    fn own_players(&self, room: &model::Room, now: Instant) -> Option<u8> {
        let card = room.shown()?;
        room.own_fill(card)?;
        let bots = match room.stage {
            Stage::Waiting | Stage::Vote { .. } => room.bots_beside(card),
            Stage::InMatch { match_id, .. } => self.bots_playing(match_id, now),
        };
        Some((room.members.len() + bots) as u8)
    }

    fn room_list(
        &self,
        who: &Who,
        count: u8,
        now: Instant,
    ) -> Result<lobby::ServerMessage, lobby::WireError> {
        let mut rooms: Vec<&model::Room> = self.rooms.all().collect();
        rooms.sort_by_key(|room| ListGroup::of(room));
        let rows: Vec<RoomRow> = rooms
            .into_iter()
            .map(|room| {
                let (phase, secs) = phase_of(room, now);
                let map_id = room.shown().map(|card| card.played.map().id);
                RoomRow {
                    key: room.key,
                    level: self.room_level(room),
                    max_level: room.max_level(),
                    size: room.spec.size,
                    players: room.members.len() as u8,
                    phase,
                    secs,
                    map_id,
                    kind: room.spec.door.kind(),
                    name: self.room_name(room),
                    bots: self.standing_bots(room, now),
                    free: room.free_places() as u8,
                    own_players: self.own_players(room, now),
                    to_play: room.places_to_play() as u8,
                }
            })
            .collect();
        let my_key = self.rooms.key_of(who.account_id).unwrap_or(0);
        wire::room_list(&rows, rows.len(), my_key, count)
    }

    /// The creator's name or a fixed label for each standing room.
    fn room_name(&self, room: &model::Room) -> String {
        match room.host {
            Host::Player(maker) | Host::Overflow(maker) => self.name_of(maker).unwrap_or_default(),
            Host::Lobby => STANDING_NAME.to_owned(),
            Host::Level => format!("Level {}", EquipmentLevel::from_grade(room.max_level()).number()),
        }
    }

    /// The public rooms Play fills: the level rooms where the server's bots may play a public
    /// round (online, Player vs Bots on, a match at once, their size a side, a map of the pool whose
    /// bots' files are ready), else the brackets. It looks for those files: whoever acts on it more
    /// than once asks once and hands the answer on.
    fn public_rooms(&self) -> PublicRooms {
        let pvb = &self.settings.pvb;
        if self.settings.profile == Profile::Online
            && pvb.enabled
            && pvb.max_matches > 0
            && pvb.max_team_size >= model::level_size()
            && !self.standing_bot_pool(&self.standard_pool()).is_empty()
        {
            PublicRooms::Levels
        } else {
            PublicRooms::Brackets
        }
    }

    /// Those of `pool` a level room's BOTS row is drawn from now.
    fn standing_bot_pool(&self, pool: &[maps::MapId]) -> Vec<maps::MapId> {
        let ready = self.settings.pvb.bot_maps_ready(&[BotsFrom::Standing]);
        pool.iter().copied().filter(|id| ready.contains(id)).collect()
    }

    /// The maps the server's bots play now in a room made behind `door`: a private room's own bots, or an open room's
    /// BOTS row, which it has when it is one of the mixed rooms. None in a private room of players alone, or a
    /// mission's.
    fn bot_maps_behind(&self, door: Door) -> Vec<maps::MapId> {
        let row = match door {
            Door::Open { .. } => Row::Bots,
            Door::Private { .. } => Row::Room,
        };
        let Some(from) = row.bots_from(door) else {
            return Vec::new();
        };
        self.settings.pvb.bot_maps_ready(&[from])
    }

    /// Restore the permanent rooms at startup or after cancelled maintenance:
    /// the room tick's ([`Self::room_tick`]), its only maker.
    fn room_stand(&mut self) {
        if self.maintenance_is_near() || self.settings.profile == Profile::Offline {
            return;
        }
        self.stand_ffa();
        if PublicBracket::ALL.iter().all(|b| self.rooms.level_room(b.max_level()).is_some())
            || self.public_rooms() == PublicRooms::Brackets
        {
            return;
        }
        // PvP from every map of the pool, BOTS from those whose bots' files are ready: a day map
        // on either row (the owner's of 2026-12-13: "Let the day maps be both").
        let pool = self.standard_pool();
        let bot_pool = self.standing_bot_pool(&pool);
        let rng = &mut self.rng;
        for bracket in PublicBracket::ALL {
            if self.rooms.len() >= self.settings.rooms.max_rooms {
                break;
            }
            let cap = bracket.max_level();
            if self.rooms.level_room(cap).is_none()
                && let Ok(key) = self.rooms.stand_level(cap, pool.clone(), bot_pool.clone(), &mut |bound| {
                    rng.below(bound as u32) as usize
                })
            {
                log::info!("Room {key}: permanent level {cap} room, BOT / PvP");
            }
        }
    }

    fn stand_ffa(&mut self) {
        if self.rooms.standing().is_some() {
            return;
        }
        let pool: Vec<maps::MapId> = self
            .room_maps()
            .iter()
            .filter(|listed| !listed.extra && listed.map.mode == maps::GameMode::FreeForAll)
            .map(|listed| listed.map.id)
            .collect();
        let rules = wire::rules();
        let spec = Spec {
            size: rules.default.size,
            wait: rules.default.wait,
            door: Door::Open {
                max_level: rules.level_most,
            },
            min_players: 2 * rules.default.min_side,
        };
        let maps = pool.len();
        let rng = &mut self.rng;
        if let Ok(key) = self
            .rooms
            .stand(spec, pool, &mut |bound| rng.below(bound as u32) as usize)
        {
            log::info!(
                "Room {key}: the lobby's own, \"{STANDING_NAME}\": {} v {}, max level {}, wait {} s, \
                 {maps} Free for All maps",
                spec.size,
                spec.size,
                rules.level_most,
                spec.wait
            );
        }
    }

    /// Prefer the most humans, then the lowest compatible cap. Bots never
    /// count as members. The brackets where the server's bots play no public round.
    fn room_for_play(&self, filled: PublicRooms, account_id: u32, gear: u8, places: usize) -> Option<u32> {
        if filled == PublicRooms::Brackets {
            return self.room_in_bracket(account_id, gear, PublicBracket::of(gear), places);
        }
        self.rooms
            .open_rooms(account_id, gear, places)
            .filter(|room| room.is_public() && self.rooms.queue_len(room.key) == 0)
            .min_by_key(|room| (std::cmp::Reverse(room.members.len()), room.max_level(), room.key))
            .map(|room| room.key)
    }

    /// The room Play would take for `gear` in `bracket`
    /// ([`Self::room_for_play`]).
    fn room_in_bracket(
        &self,
        account_id: u32,
        gear: u8,
        bracket: PublicBracket,
        places: usize,
    ) -> Option<u32> {
        let mine = i32::from(EquipmentLevel::from_grade(self.level_of(account_id, quests::now()).min).number());
        self.rooms
            .open_rooms(account_id, gear, places)
            .filter(|room| bracket.contains(room))
            .filter(|room| self.rooms.queue_len(room.key) == 0)
            .min_by_key(|room| {
                (
                    (i32::from(EquipmentLevel::from_grade(self.room_level(room)).number()) - mine).abs(),
                    std::cmp::Reverse(room.members.len()),
                    room.key,
                )
            })
            .map(|room| room.key)
    }

    fn room_level(&self, room: &model::Room) -> u8 {
        let unix = quests::now();
        let levels: Vec<u8> = room
            .members
            .iter()
            .map(|&account_id| self.level_of(account_id, unix).min)
            .collect();
        matchmaking::match_level(&levels).min(u16::from(u8::MAX)) as u8
    }

    /// The rooms with a place free take the first of their queues, who
    /// still may come: in the lobby (its game there, in no room, not in a
    /// match), its equipment within the max level. Straight into a match
    /// being played. One who may not is out of the queue.
    fn room_admit_queues(&mut self, now: Instant) {
        // Near a maintenance nobody may come: the queues wait, to be told
        // (code 9) when their rooms are disbanded.
        if self.maintenance_is_near() {
            return;
        }
        for key in self.rooms.with_queue_and_place() {
            while let Some(room) = self.rooms.get(key) {
                // Who of each entry would go now, the one rule: its lead
                // (one alone, or the commander) while it may (online, its
                // game told, a kit that plays; else it keeps its place,
                // passed over: it may switch back while it waits), with its
                // mate while the commander's actions take it (`room_mate`)
                // and the room lets it in; else the commander alone, its
                // mate staying where it is (squads.md). Then whether it may
                // come in (in the lobby, its max level, Play's bracket the
                // pair's): one that may not leaves the queue.
                let unix = quests::now();
                let gear_of = |account_id: u32| {
                    self.accounts.get(account_id).map_or(0, |account| {
                        matchmaking::gear_level(&account.locked(), unix)
                    })
                };
                let can_play = |account_id: u32| {
                    self.by_account.contains_key(&account_id)
                        && !self.room_unseen.contains_key(&account_id)
                        && self
                            .accounts
                            .get(account_id)
                            .is_some_and(|account| rules::kits_can_play(&account.locked(), unix))
                };
                let squads = self.store.squads();
                let goes: HashMap<u32, (Waiting, Option<u32>)> = self
                    .rooms
                    .queue_of(key)
                    .into_iter()
                    .filter(|waiting| can_play(waiting.lead()))
                    .map(|waiting| {
                        let lead = waiting.lead();
                        let going = match waiting {
                            Waiting::Pair { mate, .. }
                                if self.room_mate(lead).is_some_and(|(free, gear)| {
                                    free == mate && room.lets_in(gear)
                                }) =>
                            {
                                waiting
                            }
                            _ => Waiting::One(lead),
                        };
                        let beside = squads
                            .mate_of(lead)
                            .filter(|mate| room.members.contains(mate));
                        (lead, (going, beside))
                    })
                    .collect();
                let Some((going, choice)) = self
                    .rooms
                    .take_from_queue(key, &|waiting| goes.get(&waiting.lead()).copied())
                else {
                    break;
                };
                let accounts = going.accounts();
                let lead = going.lead();
                let party_gear = accounts
                    .iter()
                    .map(|&account| gear_of(account))
                    .max()
                    .unwrap_or(0);
                let fits = self.room_fit_of(lead).is_ok()
                    && self.rooms.get(key).is_some_and(|room| {
                        room.lets_in(gear_of(lead))
                            && (choice == QueueChoice::Chosen
                                || self.public_rooms().bracket(party_gear).contains(room))
                    });
                let beside = goes.get(&lead).and_then(|(_, beside)| *beside);
                if fits && self.rooms.admit_party(&accounts, key, beside) {
                    for account_id in accounts {
                        log::info!("Account {account_id}: from room {key}'s queue into it");
                    }
                    continue;
                }
                // Out of the queue; Play's lead goes where Play takes it
                // (its mate along, `room_mate`).
                if choice == QueueChoice::Play
                    && let Some(who) = self.who_is(lead)
                {
                    self.room_quick(&who, now);
                }
                log::info!("Account {lead}: out of room {key}'s queue (may not come now)");
            }
        }
    }

    /// The account signed in from a game started anew (closed or crashed,
    /// not from its menu). Its room and its queue keep it, but that game
    /// may not know of them (live, 2026-10-20: one in a room it did not
    /// know of was pulled into its matches twice): it is seated in no
    /// match until the room is shown in it (`room_shown`), and loses its
    /// place if that is not within the 90 s a lost game has.
    pub(super) fn room_restarted(&mut self, account_id: u32, now: Instant) {
        if self.rooms.of(account_id).is_none() && self.rooms.queue_place(account_id).is_none() {
            return;
        }
        let wait = self.settings.link_timeout + self.settings.session_grace;
        log::info!(
            "Account {account_id}: signed in from a game started anew; in no match of its room              until its game is told the room"
        );
        self.room_unseen.insert(account_id, now + wait);
    }

    /// The account's game was told its room (a request answered with its
    /// state, or Play): the room plays with it again. One that comes while
    /// its room's match is played sees the room first (`RoomRules::late_join_wait`).
    fn room_shown(&mut self, account_id: u32) {
        if self.room_unseen.remove(&account_id).is_some() {
            self.room_join_at.remove(&account_id);
            log::info!("Account {account_id}: its game started anew was told its room");
        }
    }

    /// Who signed in anew and was not told its room in time is out of it.
    fn room_unseen_gone(&mut self, now: Instant) {
        let late: Vec<u32> = self
            .room_unseen
            .iter()
            .filter(|(_, until)| **until <= now)
            .map(|(account_id, _)| *account_id)
            .collect();
        for account_id in late {
            self.room_unseen.remove(&account_id);
            if self.rooms.of(account_id).is_some() || self.rooms.queue_place(account_id).is_some() {
                log::info!(
                    "Account {account_id}: its game started anew was never told its room; out of it"
                );
                self.room_gone(account_id);
            }
        }
    }

    /// A member of a room whose session ended.
    pub(super) fn room_gone(&mut self, account_id: u32) {
        if let Some(key) = self.rooms.leave(account_id) {
            log::info!("Account {account_id} left room {key} with its session");
        }
        if let Some(key) = self.rooms.dequeue(account_id) {
            log::info!("Account {account_id} left room {key}'s queue with its session");
        }
        self.rooms.forget_draft(account_id);
        self.rooms.forget_pin(account_id);
        self.room_notes.remove(&account_id);
        self.room_unseen.remove(&account_id);
    }

    /// Who left its room's match by its own word (its game's 0xE0, which
    /// the match server passes on: `Matchmaking::leave_match`) is out of
    /// the room, as by Leave: it may join again, and while the match is
    /// played it goes into it again as a new place (the owner's of
    /// 2026-10-19).
    pub(super) fn room_left_matches(&mut self) {
        for (match_id, account_id) in self.store.matchmaking().take_left() {
            let left = self.rooms.of(account_id).is_some_and(|room| {
                matches!(room.stage, Stage::InMatch { match_id: id, .. } if id == match_id)
                    && room.in_match.contains(&account_id)
            });
            if left && let Some(key) = self.rooms.leave(account_id) {
                log::info!(
                    "{}: left match {match_id:#x} by its own word, and with it room {key}",
                    self.name_of(account_id).unwrap_or_default()
                );
            }
        }
    }

    /// A member that went into its room's match late and was let go before
    /// it entered (`Matchmaking::join_failed`: its game never came, left,
    /// or did not catch up) waits in the room again: it is told when it
    /// goes in, and goes in at its next turn. Live, 2026-10-19 (room 2168):
    /// one such member stayed marked in the match and waited out all of it.
    fn room_failed_joins(&mut self) {
        for (match_id, account_id) in self.store.matchmaking().take_failed_joins() {
            let Some(key) = self.rooms.of(account_id).and_then(|room| {
                (matches!(room.stage, Stage::InMatch { match_id: id, .. } if id == match_id)
                    && room.in_match.contains(&account_id))
                .then_some(room.key)
            }) else {
                continue;
            };
            self.rooms.join_failed(key, account_id);
            // Its next turn: `RoomRules::late_join_wait` from now.
            self.room_join_at.remove(&account_id);
            log::info!(
                "{}: did not get into match {match_id:#x}; it waits in room {key} again",
                self.name_of(account_id).unwrap_or_default()
            );
        }
    }

    /// The room's match is over: its players are back in the room, every
    /// member alike, however it came in (`Rooms::match_over`, the owner's of
    /// 2026-10-31); their results are sent after this (`end_running`).
    pub(super) fn room_match_over(&mut self, match_id: u32) {
        self.room_launching.remove(&match_id);
        if let Some(key) = self.rooms.match_over(match_id) {
            log::info!("Room {key}: its match {match_id:#x} is over; back in the room");
            if self.maintenance_is_near() {
                // A maintenance is near: the match was played out, and the
                // room ends with it.
                self.room_disband(key);
            }
        }
    }

    /// The room's match was called off before its countdown (fewer than
    /// its minimum could play it, `match.md` section 34): the room goes on
    /// as for a match that could not be made, its vote and wait whole.
    pub(super) fn room_match_not_made(&mut self, match_id: u32) {
        self.room_launching.remove(&match_id);
        if let Some(key) = self.rooms.match_not_made(match_id) {
            log::info!(
                "Room {key}: its match {match_id:#x} was called off before its countdown; the \
                 room votes and waits again"
            );
            if self.maintenance_is_near() {
                self.room_disband(key);
            }
        }
    }

    /// The room is gone (a maintenance is near): its members are told so
    /// at their next state request.
    fn room_disband(&mut self, key: u32) {
        let members = self.rooms.disband(key);
        log::info!(
            "Room {key}: disbanded for the maintenance ({} members)",
            members.len()
        );
        for member in members {
            self.room_notes.insert(member, RoomNote::Outside(RoomCode::Maintenance));
        }
    }

    /// The member's link if it is free in the lobby: its game told its
    /// room, in no match, not on its way to one.
    fn room_free(&self, account_id: u32) -> Option<Peer> {
        // Its game started anew and does not know of the room yet.
        if self.room_unseen.contains_key(&account_id) {
            return None;
        }
        let addr = *self.by_account.get(&account_id)?;
        let player = self.player(addr)?;
        (player.in_match.is_none()
            && player.connect.is_none()
            && player.queued_since.is_none()
            && !self.at_range(player.session_id))
        .then_some(addr)
    }

    /// Whether the member is free and its room takes it back to its place in
    /// the match by itself.
    fn room_is_to_take_back(&self, account_id: u32) -> bool {
        self.room_free(account_id).is_some() && !self.was_sent_in_vain(account_id)
    }

    /// Whether the member was sent back to its match and did not get there
    /// (`dead_line`): it goes when it asks.
    fn was_sent_in_vain(&self, account_id: u32) -> bool {
        let seat = self.store.matchmaking().seat_of_account(account_id);
        let player = self.by_account.get(&account_id).and_then(|&addr| self.player(addr));
        seat.zip(player).is_some_and(|((match_id, _), player)| player.line.has_not_reached(match_id))
    }

    /// Whether the account's room plays this match with it and takes it back
    /// there by itself once it is free.
    pub(super) fn room_sends_back(&self, account_id: u32, match_id: u32) -> bool {
        self.rooms.of(account_id).is_some_and(|room| {
            matches!(room.stage, Stage::InMatch { match_id: played, .. } if played == match_id)
                && room.in_match.contains(&account_id)
                && !self.was_sent_in_vain(account_id)
        })
    }

    /// The member as its room's match takes it as a new place: free in the
    /// lobby, with no place kept in a match, its active kit one Play would
    /// take, its game of the pool. The PvB cooldown only limits starting
    /// solo PvB and creating a bot room. An existing room uses these same
    /// admission rules for Join, Play, the countdown and late entry (#4222).
    fn room_ready(&self, account_id: u32) -> Option<Ready> {
        let player = self.player(self.room_free(account_id)?)?;
        if self
            .store
            .matchmaking()
            .pool_of_account(account_id)
            .is_some()
        {
            return None;
        }
        let session_id = player.session_id;
        // Its game plays in matches that take players (a member's game
        // started anew may be an older one): counted for the room's vote
        // as it is seated, or a match is made with fewer than the room's
        // minimum and called off at once (`room_start`).
        if self.pool_for_sessions([session_id]) != Some(QueuePool::GrowingRoster) {
            return None;
        }
        let unix = quests::now();
        if self.member_fit(account_id) != Fit::Yes {
            return None;
        }
        let (kit_id, gear) = {
            let account = player.account.locked();
            (account.active_kit, matchmaking::gear_level(&account, unix))
        };
        Some(Ready {
            player: session::Player {
                session_id,
                account_id,
                profile_id: kit_id,
            },
            gear,
        })
    }

    /// The rooms' pass of the lobby's tick: matches whose countdown is
    /// over start, and members free in the lobby while their room's match
    /// is played go into it.
    pub(super) fn room_tick(&mut self, now: Instant) {
        self.room_stand();
        // What the site shows of the rooms.
        self.store.set_room_counts(session::RoomCounts {
            rooms: self.rooms.len(),
            in_rooms: self.rooms.all().map(|room| room.members.len()).sum(),
            queued: self.rooms.queued_total(),
        });
        self.room_left_matches();
        self.room_failed_joins();
        self.room_unseen_gone(now);
        // A queued pair whose squad broke, or that another commands now,
        // waits as two at its place, the commander first (nobody loses its
        // place; each is its own from then on).
        let squads = self.store.squads();
        self.rooms.split_pairs(&|commander, mate| {
            squads.of(commander).is_some_and(|squad| {
                squad.commander() == commander && squad.mate_of(commander) == Some(mate)
            })
        });
        // A squad's "ready" follows its members' rooms, queues and matches
        // (`squad_ready`): the infos are compared and sent when they differ.
        if !self.store.squads().is_empty() {
            self.squads_dirty = true;
        }
        if self.rooms.is_empty() {
            return;
        }
        self.room_admit_queues(now);
        self.room_scale_queues(now);
        // A maintenance is near: no room plays another match. A room not
        // playing ends now; one playing plays its match out and ends with it
        // (`room_match_over`), the owner's of 2026-10-17.
        if self.maintenance_is_near() {
            let idle: Vec<u32> = self
                .rooms
                .all()
                .filter(|room| !matches!(room.stage, Stage::InMatch { .. }))
                .map(|room| room.key)
                .collect();
            for key in idle {
                self.room_disband(key);
            }
        }
        // Who counts for a start: a member the match would take now (in the
        // lobby, free, a kit that can play, within the max level).
        let counted: HashSet<u32> = if self.maintenance_is_near() {
            HashSet::new()
        } else {
            self.rooms
                .all()
                .filter(|room| !matches!(room.stage, Stage::InMatch { .. }))
                .flat_map(|room| room.members.iter().copied())
                .filter(|&member| self.room_ready(member).is_some())
                .collect()
        };
        let squads = self.store.squads();
        let rng = &mut self.rng;
        let due = self.rooms.tick(
            now,
            &mut |bound| rng.below(bound as u32) as usize,
            |member| counted.contains(&member),
            |member| squads.mate_of(member),
        );
        for Due::Start { key, card } in due {
            self.room_start(key, card, now);
        }
        let waiting: Vec<u32> = self
            .rooms
            .all()
            .filter(|room| matches!(room.stage, Stage::InMatch { .. }))
            .flat_map(|room| {
                room.members
                    .iter()
                    .filter(|&&member| {
                        !room.in_match.contains(&member) || self.room_is_to_take_back(member)
                    })
                    .copied()
                    .collect::<Vec<_>>()
            })
            .collect();
        // Each goes into the match `RoomRules::late_join_wait` after it came (or at
        // once on its ask), back to its place if the match keeps one: the
        // room shows first (the owner's of 2026-10-19).
        self.room_join_at
            .retain(|account_id, _| waiting.contains(account_id));
        for account_id in waiting {
            let at = *self
                .room_join_at
                .entry(account_id)
                .or_insert(now + wire::rules().late_join_wait);
            if at <= now {
                self.room_late_join(account_id, now);
            }
        }
    }

    /// Whether the member can play its room's next match as it is now: its
    /// active kit as Play takes it (a weapon and its ammo), and its
    /// equipment level within an open room's max level (which holds for its
    /// matches, not only its door: equipment changes in the room; a private
    /// room has none).
    pub(super) fn member_fit(&self, account_id: u32) -> Fit {
        let Some(account) = self.accounts.get(account_id) else {
            return Fit::Kit;
        };
        let unix = quests::now();
        let account = account.locked();
        // The kit the match would take (`settle_active_kit`, without
        // changing the account: this is read on every answer and tick).
        if !rules::kits_can_play(&account, unix) {
            return Fit::Kit;
        }
        let gear = matchmaking::gear_level(&account, unix);
        if self
            .rooms
            .of(account_id)
            .is_some_and(|room| !room.lets_in(gear))
        {
            return Fit::Gear;
        }
        Fit::Yes
    }

    /// The room's match is not made now: the room waits again, and each of its members is told `why` once.
    fn room_not_started(&mut self, key: u32, why: RoomCode, now: Instant) {
        self.rooms.not_started(key, now);
        let Some(room) = self.rooms.get(key) else {
            return;
        };
        let notes = room.members.iter().map(|&member| (member, RoomNote::NotStarted { key, why }));
        self.room_notes.extend(notes);
    }

    /// Start the room's match, to play `card`: a public bot round if it is
    /// a BOTS card. If it may not be made now, the room waits again.
    fn room_start(&mut self, key: u32, card: model::Card, now: Instant) {
        if self.rooms.get(key).is_none() {
            return;
        }
        if self.maintenance_is_near() {
            log::info!("Room {key}: no match now, a maintenance is near");
            self.room_not_started(key, RoomCode::Maintenance, now);
            return;
        }
        match self.room_beside(key, card, now) {
            Ok(beside) => self.room_make_match(key, card, beside, now),
            Err(why) => self.room_not_started(key, why, now),
        }
    }

    /// Whether the server's bots may play one more match, room `key`'s; why not, and logged (`pvb`: the
    /// mode on, under its most at once).
    fn one_more_with_bots(&self, key: u32, now: Instant) -> Result<(), RoomCode> {
        if !self.settings.pvb.enabled {
            log::info!("Room {key}: no match now, the server's bots play none");
            return Err(RoomCode::BotsNotReady);
        }
        let (running, most) = (self.pvb_running() + self.pvb_held(0, now), self.settings.pvb.max_matches);
        if running >= most {
            log::info!("Room {key}: no match now, as many bot matches run as the server allows ({running} of {most})");
            return Err(RoomCode::BotsAtLimit { running: running as u32, most: most as u32 });
        }
        Ok(())
    }

    /// Who of the server's plays beside the players of room `key` on `card`;
    /// why not, and logged, if they may not play it now: they play only while
    /// the server's bots may play one more match
    /// ([`Self::one_more_with_bots`]), only what they play from this kind of
    /// room, and only on a map whose bots' built files are still ready. A
    /// mission's room plays its mission with its people, if the players are as
    /// many as it takes.
    fn room_beside(&self, key: u32, card: model::Card, now: Instant) -> Result<Beside, RoomCode> {
        let map = card.played.map();
        let mission = self.rooms.get(key).and_then(|room| match room.spec.door {
            Door::Private { players: PrivatePlayers::Mission { level }, .. } => Some((room, level)),
            _ => None,
        });
        if let Some((room, level)) = mission {
            let offered = self.settings.rooms.missions.get(&map.id).ok_or(RoomCode::NotMade)?;
            self.one_more_with_bots(key, now)?;
            let ready = room.members.iter().filter(|&&member| self.room_ready(member).is_some()).count() as u32;
            let roster = offered.with(level, ready).inspect_err(|_| {
                log::info!("Room {key}: no match of its mission for {ready} players");
            })?;
            return Ok(Beside::Mission(roster.clone()));
        }
        let room = self.rooms.get(key).and_then(|room| Some((room, card.row.bots_from(room.spec.door)?)));
        let Some((room, from)) = room else {
            return Ok(Beside::Nobody);
        };
        self.one_more_with_bots(key, now)?;
        if !session::v026g::pvb::plays(&card.played, from) {
            log::error!(
                "Room {key}: refusing to start with bots on unsupported map {} ({}, {:?})",
                map.id,
                map.project,
                map.mode
            );
            return Err(RoomCode::BotsNotReady);
        }
        if let Err(why) = self.settings.pvb.map_files.ready(map) {
            log::error!(
                "Room {key}: no match with bots on map {} ({}): its bots' built files are not ready ({why})",
                map.id,
                map.project
            );
            return Err(RoomCode::BotsNotReady);
        }
        if !self.settings.pvb.bot_maps_ready(&[from]).contains(&map.id) {
            log::error!(
                "Room {key}: refusing to start with bots on map {} ({}): not in bot_maps_ready",
                map.id,
                map.project
            );
            return Err(RoomCode::BotsNotReady);
        }
        let Some(fill) = room.bot_fill(card) else {
            log::error!(
                "Room {key}: refusing to start with bots on map {} ({}): the game data has no Free for All size (pvb/ffa_sizes)",
                map.id,
                map.project
            );
            return Err(RoomCode::BotsNotReady);
        };
        Ok(Beside::Bots(RoomBots { from, fill }))
    }

    /// Make the room's match on `card`, its players and who plays `beside` them.
    fn room_make_match(
        &mut self,
        key: u32,
        card: model::Card,
        beside: Beside,
        now: Instant,
    ) {
        let Some(room) = self.rooms.get(key) else {
            return;
        };
        let played = card.played;
        let size = usize::from(room.spec.size);
        let public_bots = card.bots();
        let max_level = room.max_level();
        let room_minimum = if room.host.mixed() && !public_bots {
            2
        } else {
            u8::try_from(room.needs()).unwrap_or(u8::MAX)
        };
        // A PIN is the room's for its whole life, and so are its bots.
        let door = room.spec.door;
        // A private room plays its owner's arrangement as it is (the
        // owner's of 2026-10-26): no sides drawn.
        let arranged = match (door, &beside) {
            // They go into a mission together, whatever sides the room had.
            (_, Beside::Mission(_)) => Some([room.members.clone(), Vec::new()]),
            (Door::Open { .. }, _) => None,
            (Door::Private { .. }, _) => Some(room.arranged()),
        };
        let members = room.members.clone();
        let unfit: Vec<(u32, Fit)> = members
            .iter()
            .map(|&member| (member, self.member_fit(member)))
            .filter(|(_, fit)| *fit != Fit::Yes)
            .collect();
        // A free-for-all (`docs/notes/ffa.md`) and every mode of each for himself (Catch the
        // Battery) takes the room's members as a match of two teams does: no most players of its
        // own (the room's size, 20 at the most). Each plays on his own, squads too: the two
        // sides made below are only its seating (the match server gives each place a team of
        // its own and no squad).
        let free_for_all = played.mode().sides() == maps::Sides::Own;
        let ready: Vec<Ready> = members
            .iter()
            .filter_map(|&account_id| self.room_ready(account_id))
            .collect();
        // The match's equipment level: the highest gear level of the
        // players placed (the owner's of 2026-11-01); each counts for its
        // K/D there.
        let match_gear = ready.iter().map(|each| each.gear).max().unwrap_or(0);
        let strength = |account_id: u32| self.strength_of(account_id, match_gear, false);
        // Squads of the room's members, each a party; any other member alone.
        let mut seen = HashSet::new();
        let mut parties: Vec<model::Party> = Vec::new();
        for each in &ready {
            if !seen.insert(each.player.account_id) {
                continue;
            }
            let mates: Vec<u32> = self
                .store
                .squads()
                .of(each.player.account_id)
                .map(|squad| squad.members())
                .unwrap_or_default()
                .into_iter()
                .filter(|mate| {
                    !free_for_all
                        && *mate != each.player.account_id
                        && ready.iter().any(|other| other.player.account_id == *mate)
                })
                .collect();
            let mut party = vec![(each.player.account_id, strength(each.player.account_id))];
            for mate in mates {
                if seen.insert(mate) && ready.iter().any(|other| other.player.account_id == mate) {
                    party.push((mate, strength(mate)));
                }
            }
            parties.push(model::Party::new(party));
        }
        // A squad alone plays no match against itself (the owner's of
        // 2026-10-31): the room waits for a third.
        if !public_bots && arranged.is_none() && parties.len() == 1 && parties[0].is_squad() {
            log::info!("Room {key}: no match yet: only a squad can play");
            let ready = ready.len() as u32;
            self.room_not_started(key, RoomCode::TooFew { ready, needed: ready + 1 }, now);
            return;
        }
        // The strengths are shaken a little by a seed of this start (the
        // owner's "small noise"), so the same players do not always play
        // together.
        let seed = self.rng.below(u32::MAX);
        let player_value = self.settings.balance.player_value();
        let sides = match &arranged {
            Some(arranged) => arranged.clone(),
            None if public_bots && parties.len() == 1 => {
                [parties[0].members().collect(), Vec::new()]
            }
            None => model::sides(&parties, size, player_value, seed),
        };
        let player_of = |account_id: &u32| {
            ready
                .iter()
                .find(|each| each.player.account_id == *account_id)
                .map(|each| each.player)
        };
        let teams: [Vec<session::Player>; 2] = sides
            .each_ref()
            .map(|side| side.iter().filter_map(player_of).collect());
        // Never fewer than the room's minimum: the match server would call
        // such a match off at once (`MatchSetup::room_minimum`), and the room
        // make it again. A side empty only in a match of one's minimum (a
        // private room's 1 v 0).
        let seated = teams.iter().map(Vec::len).sum::<usize>();
        if seated < usize::from(room_minimum)
            || (room_minimum > 1 && teams.iter().any(Vec::is_empty))
        {
            log::info!(
                "Room {key}: no match yet: {} of {} members are free with a kit Play takes, \
                 {seated} seated, the room needs {room_minimum}",
                ready.len(),
                members.len()
            );
            let (ready, needed) = (seated as u32, u32::from(room_minimum));
            self.room_not_started(key, RoomCode::TooFew { ready, needed }, now);
            return;
        }
        // Each squad of two or more is a squad in the match too.
        let mut squad_ids: std::collections::HashMap<u32, u8> = std::collections::HashMap::new();
        let mut next_squad = 0_u8;
        for party in parties
            .iter()
            .filter(|party| party.is_squad())
            .map(|party| party.members().collect::<Vec<u32>>())
        {
            // In a private room a squad may be on both teams: a squad in the
            // match is its members on one team, two at least.
            let groups: Vec<Vec<u32>> = match arranged {
                Some(_) => sides
                    .iter()
                    .map(|side| {
                        party
                            .iter()
                            .copied()
                            .filter(|member| side.contains(member))
                            .collect()
                    })
                    .collect(),
                None => vec![party.to_vec()],
            };
            for group in groups.iter().filter(|group| group.len() > 1) {
                next_squad = next_squad.saturating_add(1);
                for &member in group {
                    squad_ids.insert(member, next_squad);
                }
            }
        }
        // One of a lobby squad whose mate is not in the match: a squad of
        // its own, which its mate, coming in later, takes
        // (`Matchmaking::append_players`). A free-for-all has no squads.
        let in_match = |account_id: u32| {
            teams
                .iter()
                .flatten()
                .any(|player| player.account_id == account_id)
        };
        let squads = self.store.squads();
        let alone: Vec<u32> = teams
            .iter()
            .flatten()
            .map(|player| player.account_id)
            .filter(|&account_id| {
                !free_for_all
                    && !squad_ids.contains_key(&account_id)
                    && squads
                        .mate_of(account_id)
                        .is_some_and(|mate| !in_match(mate))
            })
            .collect();
        for account_id in alone {
            next_squad = next_squad.saturating_add(1);
            squad_ids.insert(account_id, next_squad);
        }
        let squad_of = |account_id: u32| squad_ids.get(&account_id).copied().unwrap_or(0);
        let kind = match (beside, door.kind().entry) {
            (Beside::Bots(bots), _) => {
                RoomKind::WithBots { bots, start: bots.fill.bots_to_start([teams[0].len(), teams[1].len()]) }
            }
            (Beside::Mission(roster), _) => RoomKind::Mission(roster),
            (Beside::Nobody, wire::Entry::Pin) => RoomKind::Private,
            (Beside::Nobody, wire::Entry::Open) => RoomKind::Open,
        };
        let server_seats = kind.server_seats();
        // Players who come while it is played go behind the bots.
        let reserved = server_seats.count();
        let Some(match_id) = self.store.matchmaking().seat_room(
            [&teams[0], &teams[1]],
            now,
            QueuePool::GrowingRoster,
            &squad_of,
            reserved,
        ) else {
            log::warn!("Room {key}: its match could not be seated");
            self.room_not_started(key, RoomCode::NotMade, now);
            return;
        };
        self.room_launching.insert(
            match_id,
            RoomLaunch {
                played,
                minimum: room_minimum,
                max_level,
                kind,
            },
        );
        // Made at the match server before anyone is told: if it fails, its
        // players are back in the lobby (`launch`) and the room waits again,
        // nobody left marked as searching.
        if !self.launch(match_id) {
            log::warn!("Room {key}: its match could not be made; the countdown runs again");
            self.room_launching.remove(&match_id);
            self.room_not_started(key, RoomCode::NotMade, now);
            return;
        }
        let seated: Vec<u32> = teams
            .iter()
            .flatten()
            .map(|player| player.account_id)
            .collect();
        let line_up = match server_seats {
            BotSeats::Teams([first, second]) => format!(
                "{} v {} with {first} and {second} of the server's bots",
                teams[0].len(),
                teams[1].len()
            ),
            BotSeats::Own(bots) => format!("{} with {bots} of the server's bots, each alone", seated.len()),
        };
        log::info!(
            "Room {key}: match {match_id:#x} on map {}{}, {line_up}",
            played.map().id,
            played.armed().map_or(String::new(), |twist| format!(" ({twist:?})")),
        );
        // `launch` made the match (it is in `matches` from here on).
        self.rooms
            .started_with_bots(key, match_id, card, &seated, reserved, now);
        for player in teams.iter().flatten() {
            // The room's state first, its `L` row this match's mode: the movie's loading screen
            // shows a free-for-all twist's own icon from its first frame (`LobbyGameLoad.twist`).
            if let Some(who) = self.who_is(player.account_id) {
                self.send_room_state(&who, RoomCode::None, now);
            }
            self.room_send_to_match(*player, now);
        }
        // The match started without who could not play it: out of the room,
        // told why (they may come back with a kit that can).
        for (member, fit) in unfit {
            log::info!(
                "Room {key}: account {member} taken out: {}",
                if fit == Fit::Gear {
                    "equipment over the max level"
                } else {
                    "its kit cannot play"
                }
            );
            self.rooms.leave(member);
            let code = if fit == Fit::Gear { RoomCode::GearTooHigh } else { RoomCode::KitUnfit };
            self.room_notes.insert(member, RoomNote::Outside(code));
        }
    }

    /// "Match found" and where it is, for a member seated in its room's
    /// match, as for any Play.
    fn room_send_to_match(&mut self, player: session::Player, now: Instant) {
        if let Some(account) = self.store.account(player.account_id) {
            account.locked().play = Some(player);
        }
        let order_id = self.next_order_id;
        // 0xFFFFFFFF is the client's "not queued".
        self.next_order_id = (self.next_order_id + 1) % 0x7FFF_FFFF + 1;
        let Some(addr) = self.by_account.get(&player.account_id).copied() else {
            return;
        };
        if let Some(state) = self.player_mut(addr) {
            state.queued_since = Some(now);
            state.order_id = order_id;
        }
        self.queue_status(addr, now);
    }

    /// The member goes into its room's match being played, if it is free:
    /// back to its place if the match keeps one (its game started anew, or
    /// came back from it), as Play does (`back_to_seat`); else as a new
    /// place if the match admits it now, or it waits for the next one.
    fn room_late_join(&mut self, account_id: u32, now: Instant) {
        let Some(room) = self.rooms.of(account_id) else {
            return;
        };
        let Stage::InMatch { match_id, .. } = room.stage else {
            return;
        };
        let key = room.key;
        let Some(ticket) = self
            .matches
            .get(&match_id)
            .map(|running| running.ticket.match_id)
        else {
            return;
        };
        if room.in_match.contains(&account_id) {
            if let Some(addr) = self.room_free(account_id)
                && self.back_to_seat(addr, now)
            {
                self.room_join_at.remove(&account_id);
                log::info!(
                    "Room {key}: {} went back to its place in its match {ticket:#x}",
                    self.name_of(account_id).unwrap_or_default()
                );
            }
            return;
        }
        // Nobody comes into a mission under way; who was in it went back above.
        let running = &self.matches[&match_id];
        if room.is_mission() || !self.late_admission(running, now) || self.maintenance_is_near() {
            return;
        }
        // One that left this match by its own word comes again as a new
        // place, its state fresh; the place it left is gone for good
        // (`room_left_matches`). A place is never taken twice.
        let Some(ready) = self.room_ready(account_id) else {
            return;
        };
        // A soldier whose commander waits in the room to go in goes with
        // it, by its commander's turn (`late_placement`).
        if self.waiting_commander(account_id, room).is_some() {
            return;
        }
        let Late {
            placement,
            lead,
            party,
        } = self.late_placement(account_id, room, match_id, running, &ready, now);
        let Some(placement) = placement else {
            return;
        };
        let team = placement.assignments.first().map_or(0, |(_, team)| *team);
        let unix = quests::now();
        let mode = running.map.mode();
        let profiles: Option<Vec<MatchPlayer>> = party
            .iter()
            .map(|each| {
                let account = self.accounts.get(each.player.account_id)?;
                let mut account = account.locked();
                account.settle_active_kit(unix);
                Some(MatchPlayer {
                    session_id: each.player.session_id,
                    account_id: each.player.account_id,
                    // Its mode notice as at a match's start: a late joiner's
                    // match counts too (`play::seated_late`).
                    profile: MatchProfile {
                        notice: account.mode_introductions.notice(mode),
                        ..match_profile(&account, team, 0, unix)
                    },
                    bot: self.accounts.is_bot_name(&account.name),
                    driven: false,
                    language: self.mission_language_of(each.player.session_id),
                    called: Default::default(),
                })
            })
            .collect();
        let Some(profiles) = profiles else {
            return;
        };
        // A squad goes in together: its places reserved at once, or none,
        // each in the squad its seat has (`Matchmaking::append_players`):
        // one alone in a lobby squad plays in its mate's, or one of its own.
        let players: Vec<(session::Player, u8)> =
            party.iter().map(|each| (each.player, team)).collect();
        let first = running.seats.len();
        let host = self.host;
        let admitted = self.store.matchmaking().append_players(
            match_id,
            &players,
            self.store.squads().mate_of(account_id),
            |actual, seats| {
                let profiles = profiles
                    .into_iter()
                    .zip(seats)
                    .map(|(mut each, seat)| {
                        each.profile.squad = seat.squad;
                        each
                    })
                    .collect();
                actual == first && host.join_running(ticket, profiles)
            },
        );
        if !admitted {
            return;
        }
        let joined: Vec<(session::Player, u8, Strength)> = party
            .iter()
            .map(|each| (each.player, team, each.strength))
            .collect();
        self.seated_late(match_id, &joined, &placement, lead);
        for each in &party {
            let account_id = each.player.account_id;
            self.rooms.seated_late(key, account_id, team);
            self.room_join_at.remove(&account_id);
            log::info!(
                "Room {key}: {} went into its match {ticket:#x} late, team {team}",
                self.name_of(account_id).unwrap_or_default()
            );
            self.room_send_to_match(each.player, now);
        }
    }

    /// Where the room's match being played (`running`, `match_id`) would
    /// take the member (`ready`) now (`room_late_join`): a private room's
    /// member back on the team its owner put it on; a squad on one side
    /// (the owner's of 2026-10-31): beside its mate in the match, or
    /// nowhere (it waits for the next match); with its mate waiting to go
    /// in too, both together on a side with places for both, or neither.
    /// A side's places are its players in the match and those whose place
    /// is kept (`late_rule`).
    fn late_placement(
        &self,
        account_id: u32,
        room: &model::Room,
        match_id: u32,
        running: &Running,
        ready: &Ready,
        now: Instant,
    ) -> Late {
        let live = self.host.live(running.ticket.match_id, now);
        let (sides, rule) = self.late_rule(
            match_id,
            running,
            live.as_ref(),
            usize::from(room.spec.size),
        );
        let formed = self.store.matchmaking().formed_match(match_id);
        let side_in_match = |account: u32| {
            formed.as_ref().and_then(|formed| {
                formed
                    .seats
                    .iter()
                    .rev()
                    .find(|seat| seat.player.account_id == account)
                    .map(|seat| seat.team)
            })
        };
        let mate_in_match = self
            .store
            .squads()
            .mate_of(account_id)
            .filter(|mate| room.in_match.contains(mate));
        let mate_side = mate_in_match.and_then(side_in_match);
        // A commander takes its mate waiting in the room with it
        // (`room_mate`): both in on one side, or neither.
        let waiting_mate = self
            .room_mate(account_id)
            .map(|(mate, _)| mate)
            .filter(|mate| {
                mate_side.is_none() && room.members.contains(mate) && !room.in_match.contains(mate)
            })
            .and_then(|mate| self.room_ready(mate));
        let going: Vec<(session::Player, u8)> = std::iter::once((ready.player, ready.gear))
            .chain(waiting_mate.map(|mate| (mate.player, mate.gear)))
            .collect();
        // Each counts for its K/D at the match's equipment level,
        // which a joiner of higher gear raises (the owner's of 2026-11-01);
        // a squad's members 1.3 times.
        let squad = mate_side.is_some() || going.len() > 1;
        let match_gear = going.iter().map(|(_, gear)| *gear).fold(
            self.results
                .match_gear(running.ticket.match_id)
                .unwrap_or(0),
            u8::max,
        );
        let party: Vec<Joiner> = going
            .into_iter()
            .map(|(player, _)| Joiner {
                player,
                strength: self.strength_of(player.account_id, match_gear, squad),
            })
            .collect();
        let worth = Worth::of(party.iter().map(|each| each.strength));
        // One who played this match before (left it, or its game was gone
        // for good) goes back to its side when the sides have as many
        // players: the side of its latest place in the roster, which keeps
        // every place, given up or not.
        let previous = side_in_match(account_id);
        let bots = running.live_bots(live.as_ref());
        let to = match (room.arranged_side(account_id), mate_side) {
            (Some(side), _) => GoesTo::Arranged(side),
            (None, Some(side)) => GoesTo::Beside(side),
            (None, None) => GoesTo::Either,
        };
        Late {
            placement: late_side(room, sides, bots, worth, previous, to, &rule),
            lead: rule.lead,
            party,
        }
    }
}

/// Where `room`'s match being played takes `joiner` now, its `sides` with `bots` of the server's: as the match's bots make
/// room ([`model::Room::bot_fill`]), or in one of players alone by the places its sides have.
fn late_side(
    room: &model::Room,
    sides: [Worth; 2],
    bots: [usize; 2],
    joiner: Worth,
    previous: Option<u8>,
    to: GoesTo,
    rule: &policy::LateRule,
) -> Option<policy::LatePlacement> {
    match (room.bot_fill_played(), to) {
        (Some(BotFill::Own(fill)), _) => policy::place_alone(sides, bots.iter().sum(), joiner, fill, rule),
        (Some(BotFill::Teams(fill)), to) => policy::place_with_bots(sides, bots, joiner, previous, to, fill, rule),
        (None, GoesTo::Arranged(side)) => policy::place_joiner_on(sides, joiner, side, rule),
        // The strong dealt evenly in an open room; a private room's owner
        // arranges its sides.
        (None, GoesTo::Beside(side)) if room.is_open() => {
            policy::place_open_joiner_beside(sides, joiner, side, rule)
        }
        (None, GoesTo::Beside(side)) => policy::place_joiner_beside(sides, joiner, side, rule),
        (None, GoesTo::Either) if room.is_open() => policy::place_open_joiner(sides, joiner, previous, rule),
        (None, GoesTo::Either) => policy::place_joiner(sides, joiner, previous, rule),
    }
}

/// No room with bots for `remaining` yet, to its player in whole seconds, 1 at least.
fn bots_pause(remaining: Duration) -> RoomCode {
    RoomCode::BotsPause { secs: remaining.as_secs().max(1) as u32 }
}

/// What a member who waits in its room is told of a match that takes nobody
/// now.
fn join_hold(closed: Closed) -> JoinHold {
    match closed {
        Closed::Joining => JoinHold::Joining,
        Closed::Loading => JoinHold::Loading,
        Closed::LastSeconds => JoinHold::LastSeconds,
        Closed::Ending => JoinHold::Ending,
        Closed::Full => JoinHold::Full,
        Closed::NoWorld => JoinHold::NoWorld,
        Closed::RaceLate => JoinHold::RaceLate,
    }
}

/// One who goes into a match being played, and what it counts for there.
struct Joiner {
    player: session::Player,
    strength: Strength,
}

/// [`Core::late_placement`]'s answer.
struct Late {
    /// The side, or none now.
    placement: Option<policy::LatePlacement>,
    lead: [Strength; 2],
    /// Who goes in: the member, and its squad mate waiting with it.
    party: Vec<Joiner>,
}

/// The phase and its seconds: left of a countdown, played of a match.
fn phase_of(room: &model::Room, now: Instant) -> (RoomPhase, u32) {
    match room.stage {
        Stage::Waiting => (RoomPhase::Waiting, 0),
        Stage::Vote { until, .. } => (
            RoomPhase::Vote,
            until.saturating_duration_since(now).as_secs() as u32,
        ),
        Stage::InMatch { since, .. } => (
            RoomPhase::InMatch,
            now.saturating_duration_since(since).as_secs() as u32,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_brackets_include_level_ten_in_the_lower_one() {
        assert_eq!(PublicBracket::of(0), PublicBracket::UpTo10);
        assert_eq!(PublicBracket::of(10), PublicBracket::UpTo10);
        assert_eq!(PublicBracket::of(11), PublicBracket::UpTo15);
        assert_eq!(PublicBracket::of(15), PublicBracket::UpTo15);
    }

    #[test]
    fn the_log_says_when_the_rooms_map_list_is_nearly_full_and_when_it_is_full() {
        let level = |offered, shown| pool_note(offered, shown).map(|(level, _)| level);
        // By the bits a create names its maps by.
        assert_eq!([level(479, 0), level(480, 0)], [None, Some(log::Level::Warn)]);
        assert_eq!([level(511, 0), level(512, 0), level(513, 0)], [
            Some(log::Level::Warn),
            Some(log::Level::Error),
            Some(log::Level::Error)
        ]);
        // By the pages the movie asks for, which hold the maps only shown too.
        assert_eq!([level(400, 329), level(400, 330)], [None, Some(log::Level::Warn)]);
        assert_eq!([level(400, 361), level(400, 362)], [Some(log::Level::Warn), Some(log::Level::Error)]);
        let (_, note) = pool_note(500, 250).unwrap();
        assert!(note.contains("500 maps to choose and 250 only shown: room for 12 more"), "{note}");
    }

    #[test]
    fn the_settings_read_as_documented() {
        let config = Config::default();
        assert_eq!(config.max_rooms, wire::rules().rooms_most);
        assert_eq!(parse_extra(""), Some(vec![]));
        assert_eq!(parse_extra("61, 117"), Some(vec![maps::MapId::new(61), maps::MapId::new(117)]));
        // 107: level_08 night, which has no project (as a retired map has none): left out alone.
        assert_eq!(parse_extra("107"), Some(vec![]));
        assert_eq!(parse_extra("61, 107, 117"), Some(vec![maps::MapId::new(61), maps::MapId::new(117)]));
        assert_eq!(parse_extra("x"), None);
    }
}
