//! The hand-off between the lobby and the match server: the lobby makes a
//! match here ([`MatchRegistry::create`]) and tells its players the address;
//! the match server finds each connecting client's place by its session and
//! hands the finished match back as a [`MatchResult`] ([`ResultsSink`]).
//!
//! The 0.21d server reads the same from `session::Matchmaking`
//! (`seat`, `formed_match`, `end_match`); this is its 0.26g counterpart, and
//! it depends on no lobby code.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use srp_validate::Team;
use udp_transport::relay::{Peer, Route};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use session::matchmaking_policy::{BotRefill, BotSeats, Closed};
use session::v026g::level_stats::AgainstHumans;
use session::v026g::match_kind::MatchKind;
use session::v026g::pvb::{self, MatchBots};
use session::v026g::replays::ReplayId;
use survarium::v026g::{arms_race, faction_wars};
use survarium::v026g::keeper;
use survarium::v026g::twist::{Armed, Played};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::catch_battery::HeldMs;
use survarium::v026g::loadouts::{BotEquipment, BotPocketKit, BotRole, bot_equipment_of};
use survarium::v026g::maps::{self, GameMode, Sides};
use survarium::v026g::shooting_range::{MapStations, Stations, StationsError};
use survarium::v026g::match_msgs::MAX_PLAYERS;
use survarium::v026g::match_msgs::players::Supplies;
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, Standing, WeaponCounts};
use survarium::v026g::match_msgs::static_info::score_weights as static_info_weights;
use survarium::v026g::match_msgs::static_info::{
    MatchOptions, MatchProfile, Privacy, SCORE_EVENTS, Start, StaticInfo, StaticInfoError,
};

/// Set in every [`static_id`], clear in every match id.
const STATIC_ID_BIT: u32 = 0x8000_0000;

/// The id the static info of match `match_id` carries: what the client logs
/// as `Match id` and seeds the match with (the anomalies, the victory
/// items, each player's object: `static_info.md`). The same for every
/// client of the match, and never a match id.
///
/// It must differ from the id the lobby's `82` gives. The client keeps the
/// id of the last static info it took for as long as it runs (cleared only
/// by the constructor, 0x3183D2), and `network_client::connect_to_match`
/// 0x21BEB0 returns at once when `82` names that id (0x21BEBC..0x21BED5,
/// PROVEN). With the two equal, as they were until 2026-10-12, a client
/// whose match connection broke took the `82` back to its match and did
/// nothing: it stayed on "waiting for the server" until it was started
/// again (seen live that day).
pub fn static_id(match_id: u32) -> u32 {
    match_id | STATIC_ID_BIT
}

/// A match id chosen before the match is made, by a lobby that already told its game (its `82`): a shooting range's
/// setup's, which the range's local host makes its one match under ([`MatchRegistry::create_growing_as`]). Never 0 and
/// never a [`static_id`], as the ids the registry picks itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GivenMatchId(u32);

impl GivenMatchId {
    /// `None` for 0 or an id with the static info's bit.
    pub fn new(match_id: u32) -> Option<Self> {
        (match_id != 0 && match_id & STATIC_ID_BIT == 0).then_some(Self(match_id))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// What a match of `kind` tells its games of its room (the static info's
/// private room entry, `collision-view.md`): a room's with a PIN, with bots
/// or without, is private; any other match is not. Its first players and
/// every late joiner are told the same.
pub fn privacy(kind: MatchKind) -> Privacy {
    if kind.pin_room() { Privacy::PrivateRoom } else { Privacy::Public }
}

/// One player of a match to be made. The roster place is the player's
/// position in [`MatchSetup::players`].
#[derive(Clone, Debug, PartialEq)]
pub struct MatchPlayer {
    /// The session the client signs its match connection with (0xD8).
    pub session_id: u32,
    pub account_id: u32,
    /// What the others see and play against. Its `team` (0 or 1) and
    /// `squad` (0 for none) are the player's team and squad in the match.
    pub profile: MatchProfile,
    /// **Testing only** (`SRP_BOT_ACCOUNTS`; false for every player
    /// otherwise): the place is a scripted client's (`srp-bot`), which
    /// cannot simulate the game. It is a player for the others (roster,
    /// 0xE9, relays), and no witness of the world: its hash reports and
    /// uploads are not taken, it is never asked for a world, and the
    /// trust and resync rules count the other clients only (`game.rs`,
    /// "Bots").
    pub bot: bool,
    /// The place is the match server's own bot (`SRP_SERVER_BOTS`; false
    /// for every player otherwise): no account, no session, no client. Its
    /// player enters once a real client simulates, and its inputs are made
    /// by the match server (`super::drive`) and relayed as a player's are.
    /// Like a test bot it is no witness of the world. Its `session_id` and
    /// `account_id` are 0 and mean nothing: it has no seat, nobody can
    /// connect for it, and its result pays nobody.
    pub driven: bool,
}

/// A match the lobby formed.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchSetup {
    /// The map, the mode and its timings (`survarium::v026g::maps`), and
    /// a free-for-all's twist (`survarium::v026g::twist`).
    pub played: Played,
    /// Logged by the client only.
    pub match_level: u16,
    /// The players who will really come: the roster's size is the N of the
    /// clients' start rule (the countdown starts once `floor(0.8 × N)` of
    /// them, and at least one, are in). 1 to 20.
    pub players: Vec<MatchPlayer>,
    /// The clients' score weights; `None` for srp's own of the map's mode
    /// (`static_info::score_weights`: Research weighs its captures).
    pub score_weights: Option<[f32; SCORE_EVENTS]>,
    /// Who the match is for, as the lobby made it. Against the server's own
    /// bots ("Player vs Bots", the lobby's `pvb`, or a room's with bots): it
    /// ends when its only player stops uploading worlds it is
    /// asked for (`Timing::pvb_stall`), and its result says so
    /// ([`MatchResult::kind`]: the rewards pay less). A room's with a
    /// PIN: its result says so (the rewards pay nothing). Anti-AFK removes nobody from either.
    pub kind: MatchKind,
    /// The server's bots of a room's match with bots: the fill, which the lobby sends newcomers by (a room's
    /// `Room::bot_fill`) and the bots make room by, and what they wear. `None`: no bot comes or goes while it is played
    /// (no bots, Player vs Bots, the shooting range).
    pub bots: Option<MatchBots>,
    /// A room's match: the room's own minimum of players to start (2 for
    /// 1 v 1, 4, 6; 1 for a private room, which its owner starts with whoever
    /// is in, 1 v 0 too: no side needs a player; `docs/notes/rooms.md`). With it, a match the clients'
    /// own rule cannot start starts with the players who are in, and one
    /// that not even that many can play is called off
    /// ([`MatchEnd::NotMade`]; `docs/notes/match.md` section 34). `None`
    /// (clan matches, against bots): the clients' rule alone.
    pub room_minimum: Option<u8>,
}

/// Where the players of a made match connect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchTicket {
    /// What the lobby's `82` names. The static info carries
    /// [`static_id`] of it.
    pub match_id: u32,
    /// The match server's public host, as configured (`SRP_PUBLIC_HOST`).
    pub host: String,
    pub port: u16,
}

impl MatchTicket {
    /// `host:port`.
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Why a match could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreateError {
    /// No players, or more than 20.
    Roster(usize),
    /// Not a map and mode the client can play; with the server's bots in
    /// the match, nothing they play where it was made (`session::v026g::pvb::plays`),
    /// or no match against them.
    Map(maps::MapId),
    /// Two places have the same session.
    DuplicateSession(u32),
    /// A session still has a place in a match that is not over.
    AlreadySeated { session_id: u32, match_id: u32 },
    /// The clients could not hold these options (too long a name, an item
    /// their dictionary lacks, ...).
    StaticInfo(StaticInfoError),
    /// An Arms Race map, and the game data has no ladder to draw (srp refuses such data at start).
    NoLadder,
    NoFactions,
    /// A shooting range that cannot be played ([`RangeError`]).
    Range(RangeError),
    /// The id it was to be made under ([`GivenMatchId`]) is a match's here already.
    IdInUse(u32),
}

impl std::fmt::Display for CreateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Roster(players) => write!(f, "a roster of {players}"),
            Self::Map(id) => write!(f, "map id {id} cannot be played"),
            Self::NoLadder => f.write_str("no Arms Race ladder or kit in the game data"),
            Self::NoFactions => f.write_str("no playable pair of factions in the game data"),
            Self::DuplicateSession(session) => {
                write!(f, "session {session:#x} has two places")
            }
            Self::AlreadySeated {
                session_id,
                match_id,
            } => write!(
                f,
                "session {session_id:#x} still has a place in match {match_id:#x}"
            ),
            Self::StaticInfo(error) => write!(f, "the match options: {error}"),
            Self::Range(why) => write!(f, "a shooting range: {why}"),
            Self::IdInUse(match_id) => write!(f, "match id {match_id:#x} is in use"),
        }
    }
}

impl std::error::Error for CreateError {}

/// A place in a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    pub match_id: u32,
    /// The roster place: the index in [`MatchSetup::players`].
    pub place: u8,
}

/// A roster place as the match server keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub session_id: u32,
    pub account_id: u32,
    pub name: String,
    pub team: u8,
    /// [`MatchPlayer::bot`].
    pub bot: bool,
    /// [`MatchPlayer::driven`].
    pub driven: bool,
    /// Who the server's own bot here is ([`BotIdentity`]); `None` for a player and for a shooting range's target.
    pub bot_identity: Option<BotIdentity>,
}

impl Place {
    /// A test bot's (`SRP_BOT_ACCOUNTS`) or the server's own.
    pub fn is_bot(&self) -> bool {
        self.bot || self.driven
    }
}

/// Whether places `a` and `b` of a roster are enemies in a match of `sides`: of different teams,
/// or, where every player is alone, any two. A place the roster has not, or whose team byte is
/// neither team's in a match of two, is nobody's enemy. The bots ask their own `Side`.
pub(crate) fn enemies(sides: Sides, places: &[Place], a: usize, b: usize) -> bool {
    let (Some(of_a), Some(of_b)) = (places.get(a), places.get(b)) else {
        return false;
    };
    match sides {
        Sides::Teams => {
            matches!((Team::of(of_a.team), Team::of(of_b.team)), (Some(a), Some(b)) if a != b)
        }
        Sides::Own => a != b,
    }
}

#[cfg(test)]
impl Place {
    /// A player's place with the team byte `team`, for the tests that ask no more of a roster.
    pub fn on_team(team: u8) -> Self {
        Self {
            session_id: 1,
            account_id: 1,
            name: String::new(),
            team,
            bot: false,
            driven: false,
            bot_identity: None,
        }
    }
}

/// A made match, until it is over.
#[derive(Clone)]
pub(crate) struct Formed {
    pub match_id: u32,
    /// The map, the mode and a free-for-all's twist.
    pub played: Played,
    pub match_level: u16,
    pub places: Vec<Place>,
    /// The profiles the clients were given, by place: what a snapshot's
    /// player blocks are read against.
    pub profiles: Vec<MatchProfile>,
    pub score_weights: [f32; SCORE_EVENTS],
    pub info: StaticInfo,
    pub formed_at: Instant,
    /// The match for good: its id with when it was made, its recording's
    /// name and the history's key.
    pub replay_id: ReplayId,
    /// Experimental dialect: fixed twenty-slot histories/statistics/masks.
    /// Every connecting client must advertise the matching capability.
    pub growing_roster: bool,
    pub initial_players: usize,
    /// [`MatchSetup::kind`].
    pub kind: MatchKind,
    /// [`MatchSetup::bots`]; a fill of nobody is none.
    pub bots: Option<MatchBots>,
    /// [`MatchSetup::room_minimum`].
    pub room_minimum: Option<u8>,
    /// Keeper of the Artifacts' kind, drawn once when the match is made and written into every
    /// kit of every profile, a late joiner's too (`survarium::v026g::keeper`).
    pub keeper: keeper::Kind,
    /// A match's equipment draw, kept for all later admissions.
    pub equipment: Equipment,
    /// The stations its targets play: Some exactly for a [`MatchKind::ShootingRange`] match (the map's, checked when it
    /// is made: [`range_stations`]).
    pub range: Option<&'static Stations>,
}

/// Who one of the server's bots is: its equipment (with the tier) and its role, read once from the profile the lobby gave
/// it, before the match arms that profile ([`Equipment::arm`]): an armed profile no longer says who wears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BotIdentity {
    pub equipment: BotEquipment,
    pub role: BotRole,
}

impl BotIdentity {
    /// `player`'s, its profile not armed yet. `None` for whoever is no bot of the server's, whatever it wears, and for a
    /// bot whose weapon 1 is no role's (the lobby makes none), which plays with no role.
    fn before_arming(player: &MatchPlayer) -> Option<Self> {
        let (equipment, role) = player.driven.then(|| bot_equipment_of(&player.profile)).flatten()?;
        Some(Self { equipment, role })
    }
}

#[derive(Clone)]
pub(crate) enum Equipment {
    AsPlayed,
    ArmsRace(Box<arms_race::Race>),
    FactionWars { teams: faction_wars::Teams },
}

impl Equipment {
    pub fn draw(
        played: Played,
        level: u16,
        seed: u32,
        tier: arms_race::Tier,
    ) -> Result<Self, CreateError> {
        match played.mode() {
            GameMode::FactionWars => Ok(Self::FactionWars {
                teams: faction_wars::Teams::for_match(level, seed, played.matchup()).ok_or(CreateError::NoFactions)?,
            }),
            GameMode::ArmsRace => race_of(played, seed, tier).map(|race| Self::ArmsRace(Box::new(race))),
            _ => Ok(Self::AsPlayed),
        }
    }

    pub fn ladder(&self) -> Option<arms_race::Ladder> {
        match self {
            Self::ArmsRace(race) => Some(*race.ladder()),
            Self::AsPlayed | Self::FactionWars { .. } => None,
        }
    }

    /// A Faction Wars match's two factions, which its options carry to every game.
    pub fn factions(&self) -> Option<[u8; 2]> {
        match self {
            Self::FactionWars { teams } => Some(teams.factions()),
            Self::AsPlayed | Self::ArmsRace(_) => None,
        }
    }

    pub fn arm(&self, played: Played, profile: &mut MatchProfile) {
        match self {
            Self::AsPlayed => played.arm(profile),
            Self::ArmsRace(race) => arms_race::arm(profile, race),
            Self::FactionWars { teams } => teams.arm(profile),
        }
    }
}

impl Formed {
    /// When its play begins: decided by its kind and the places it was made with, whoever joined later.
    pub fn start(&self) -> Start {
        start_of(self.kind, self.initial_players)
    }

    /// Whether it has the server's bots now, or by `refill` may get some while it is played: what needs their map, and a
    /// worker of theirs where the server has them.
    pub fn has_or_may_get_bots(&self, refill: BotRefill) -> bool {
        // A fixed roster takes no place for a new bot.
        refill != BotRefill::Off && self.growing_roster && self.bots.is_some()
            || self.places.iter().any(|place| place.driven)
    }
}

/// When a match of `kind` made with `places` roster places begins: a shooting range at once, whatever its roster (its
/// player waits for no one: its targets are the server's); any other at once for one place
/// ([`Start::of_roster`]).
pub fn start_of(kind: MatchKind, places: usize) -> Start {
    match kind {
        MatchKind::ShootingRange => Start::AtOnce,
        MatchKind::Normal | MatchKind::PrivateRoom | MatchKind::WithBots(_) => Start::of_roster(places),
    }
}

/// Whether the server's bots may be in a match of `kind` that plays `played`: only in a match against them, and only in
/// what they are offered in where it was made ([`pvb::plays`]).
fn bots_may_play(kind: MatchKind, played: &Played) -> bool {
    match kind {
        MatchKind::WithBots(from) => pvb::plays(played, from),
        // Players alone; and a shooting range's targets do not fight.
        MatchKind::Normal | MatchKind::PrivateRoom | MatchKind::ShootingRange => false,
    }
}

/// Why a shooting range match cannot be made ([`CreateError::Range`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RangeError {
    /// Its map's project has no patrol graphs.
    NoStations,
    /// Its map's patrol graphs are no stations.
    Stations(StationsError),
    /// Its roster is not one player on team 0 and the server's targets on team 1.
    Roster,
}

impl std::fmt::Display for RangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoStations => f.write_str("its map has no stations (no patrol graphs)"),
            Self::Stations(why) => write!(f, "its map's stations: {why}"),
            Self::Roster => f.write_str("its roster is not one player on team 0 and the server's targets on team 1"),
        }
    }
}

/// The stations a shooting range match plays on `map` (`MapMode::shooting_range`), or why it cannot be played there.
fn range_stations(map: &maps::MapMode) -> Result<&'static Stations, RangeError> {
    match map.shooting_range {
        MapStations::Read(stations) => Ok(stations),
        MapStations::None => Err(RangeError::NoStations),
        MapStations::Refused(why) => Err(RangeError::Stations(why.clone())),
    }
}

/// Whether a shooting range's roster is one player (a game's: neither a test bot nor the server's) on team 0 and only
/// the server's places, its targets, on team 1.
fn range_roster(players: &[MatchPlayer]) -> bool {
    let human = |player: &&MatchPlayer| !player.driven && !player.bot;
    players.iter().filter(human).count() == 1
        && players.iter().all(|player| match (player.driven, player.bot) {
            (true, false) => player.profile.team == 1,
            (false, false) => player.profile.team == 0,
            (_, true) => false,
        })
}

/// The race of a match `played`: its ladder and its kit drawn from `seed` on an Arms Race map, of
/// its room's tier (`arms_race::Tier::of_room`; a pool's mode-20 map, a local test's: `pool_tier`,
/// [`pool_race_tier`]).
fn race_of(played: Played, seed: u32, pool_tier: arms_race::Tier) -> Result<arms_race::Race, CreateError> {
    let mut state = u64::from(seed) | 1;
    let mut below = |n: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((state >> 33) as usize) % n.max(1)
    };
    let tier = played.race_tier().unwrap_or(pool_tier);
    arms_race::Race::draw(tier, &mut below).ok_or(CreateError::NoLadder)
}

/// The tier a pool's mode-20 match draws (only a local test's `SRP_MATCH_MODES=20` plays one; a
/// room's card carries its own tier): `SRP_ARMS_RACE_TIER`, read once at srp's start, 15 or unset
/// the full tier, 10 the level-10 tier, 6 the level-6 tier; anything else starts nothing.
pub fn pool_race_tier(value: Option<&str>) -> Result<arms_race::Tier, String> {
    match value.map(str::trim) {
        None | Some("" | "15") => Ok(arms_race::Tier::Full),
        Some("10") => Ok(arms_race::Tier::Ten),
        Some("6") => Ok(arms_race::Tier::Six),
        Some(other) => Err(format!("SRP_ARMS_RACE_TIER={other}: 6, 10 or 15")),
    }
}


/// How far a match is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LivePhase {
    /// Made: its players load the level, and the countdown has not begun.
    Gathering,
    /// "Match begins in … seconds".
    Countdown,
    /// In play.
    Playing,
    /// It has its result, and lingers for its clients to hear the end.
    Over,
}

/// What the match loop says of a match it runs ([`MatchRegistry::set_live`]):
/// the registry is all that the lobby and the web page see of a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Live {
    /// When this was true. The times below are counted from it.
    pub at: Instant,
    pub phase: LivePhase,
    /// Each team's players who have not left: before the countdown the
    /// ones still to come count too.
    pub players: [u8; 2],
    /// The same by roster place: bit `i` is place `i`.
    pub present: u32,
    /// Each team's kills in the newest trusted snapshot.
    pub kills: [u16; 2],
    /// Since play began.
    pub played: Option<Duration>,
    /// Until the time limit, known from the countdown on.
    pub time_left: Option<Duration>,
    /// The newest trusted snapshot's standing, and how old that world is.
    pub standing: Option<(Standing, Duration)>,
}

/// The score of a match in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveStanding {
    /// Batteries brought (modes 2, 3), tickets left (mode 4) or Research's
    /// points (mode 5), by team.
    pub points: [u16; 2],
    /// The team that leads: 0, 1, or [`DRAW`].
    pub winner: u8,
    /// How old the world is that said so. The standing is the newest
    /// trusted snapshot's: it stays behind while the clients disagree.
    pub age: Duration,
}

/// A match made and not over, as it is now: for whoever shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveMatch {
    /// What the lobby knows the match by ([`MatchTicket::match_id`]). Not
    /// for the players' eyes.
    pub match_id: u32,
    /// The `maps_dict` id: the map and the mode.
    pub map_id: maps::MapId,
    /// [`MatchSetup::kind`].
    pub kind: MatchKind,
    pub phase: LivePhase,
    /// Each team's players who have not left: before the countdown the
    /// ones still to come count too.
    pub players: [u8; 2],
    /// The same by roster place: bit `i` is place `i`.
    pub present: u32,
    /// Each team's kills in the newest trusted snapshot.
    pub kills: [u16; 2],
    /// Since play began.
    pub played: Option<Duration>,
    /// Until the time limit ends it, known from the countdown on. The
    /// mode's own rule, or everyone leaving, ends it sooner.
    pub time_left: Option<Duration>,
    /// `None` until a world was trusted.
    pub standing: Option<LiveStanding>,
}

#[derive(Default)]
struct Inner {
    matches: HashMap<u32, std::sync::Arc<Formed>>,
    seats: HashMap<u32, Seat>,
    last_id: u32,
    /// A growing roster's admission as the match last said it.
    admitting: HashMap<u32, Admitting>,
    live: HashMap<u32, Live>,
    /// Where each place's game connected to the match from (its latest
    /// 0xD8): what the voice relay checks a talker's datagrams against
    /// (`super::voice`).
    connections: HashMap<(u32, u8), Connection>,
    /// By match: the place held for its player who timed out, a match
    /// against bots that goes on for it to come back
    /// (`game/rejoin_window.rs`).
    rejoin_holds: HashMap<u32, RejoinHold>,
    /// By match: the accounts the admin takes out of it, until its game
    /// does ([`MatchRegistry::take_removals`]).
    removals: HashMap<u32, Vec<u32>>,
}

/// The place of a match against bots held for its last player, who timed
/// out (`Timing::pvb_rejoin`, `SRP_PVB_REJOIN_S`): the match goes on until
/// `until` for its game to come back to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RejoinHold {
    pub place: u8,
    /// When the server saw it time out.
    pub since: Instant,
    pub until: Instant,
}

/// Whose radio a seat talks and listens on: two seats of a match hear each
/// other's radio when theirs is the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioChannel {
    /// Its team's (every mode with teams; the owner, 2026-11-16: "radio is
    /// team only").
    Team(u8),
    /// The whole match's: a free-for-all, whose places are each a side of
    /// their own ("or in ffa for everyone").
    Match,
}

impl RadioChannel {
    /// The radio of a place of `team` in a match of `mode`: the one place
    /// the relay's radio routing is decided.
    pub fn of(mode: GameMode, team: u8) -> RadioChannel {
        match mode.sides() {
            Sides::Own => RadioChannel::Match,
            Sides::Teams => RadioChannel::Team(team),
        }
    }
}

/// A session's place as the voice relay needs it (`super::voice`). Its
/// 10 m voice reaches the whole match, whatever its team (each game plays
/// it only near the speaker); its radio only the seats of its
/// [`RadioChannel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceSeat {
    pub match_id: u32,
    /// The roster place: the speaker's slot on the voice wire.
    pub place: u8,
    pub radio: RadioChannel,
    /// The place's match connection; `None` before its 0xD8.
    pub connection: Option<Connection>,
}

/// Where a place's game connected to its match from: the client's IP and the
/// route its datagrams came by. Its voice is taken only by that route and
/// from that IP's network ([`Connection::admits`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Connection {
    ip: IpAddr,
    route: Route,
}

impl Connection {
    pub fn of(peer: Peer) -> Self {
        Self {
            ip: peer.ip().to_canonical(),
            route: peer.route(),
        }
    }

    /// Whether a voice datagram from `peer` may be this connection's game's:
    /// by the same route, and from the same network
    /// ([`super::voice::same_network`]). A datagram by another route is
    /// another peer's, whatever address it names.
    pub fn admits(self, peer: Peer) -> bool {
        self.route == peer.route() && super::voice::same_network(self.ip, peer.ip())
    }
}

/// A growing roster's admission while it takes someone (`Game::admission`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Open {
    /// Until when it takes a joiner.
    pub until: Instant,
    /// The server's bots it asks for now, by side ([`MatchRegistry::add_bot`]); as a rule none.
    pub wants: BotSeats,
}

/// A growing roster's admission as the match loop last said it
/// ([`MatchRegistry::set_admitting`]), and the phase it was in when it said
/// so: one record, so a join reads both from the same word.
#[derive(Clone, Copy, Debug)]
struct Admitting {
    /// While it takes someone, until when and which bots it asks for; else why it takes none. An ask cannot outlive an
    /// open admission.
    admission: Result<Open, Closed>,
    /// Keeper of the Artifacts' late joiner is one taken in this phase.
    phase: LivePhase,
}

/// A new account could not be appended to a running match. Appended slots
/// are never reused, including after failed preparation: some clients may
/// already own resources for that immutable profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinError {
    EmptyGroup,
    Unavailable,
    Full,
    AlreadyPlaying,
    StaticInfo(StaticInfoError),
}

impl std::fmt::Display for JoinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyGroup => write!(f, "the joining group is empty"),
            Self::Unavailable => write!(f, "the match is not accepting a new player"),
            Self::Full => write!(f, "all twenty roster places have been assigned"),
            Self::AlreadyPlaying => write!(f, "the account or session already has a match place"),
            Self::StaticInfo(error) => write!(f, "the new player's profile: {error}"),
        }
    }
}

impl std::error::Error for JoinError {}

/// The matches made and not yet over, shared by the lobby (which makes
/// them) and the match server (which runs them).
pub struct MatchRegistry {
    host: String,
    port: u16,
    inner: Mutex<Inner>,
    /// The pockets the server's own bots' kits are made with (`kit` of the bots' tuning: the store and the smoke).
    bot_pockets: BotPocketKit,
    /// The tier a pool's mode-20 match draws ([`pool_race_tier`]).
    pool_race_tier: arms_race::Tier,
    /// TEST ONLY: the stations every shooting range of this registry plays, whatever its map (the test data has no
    /// range map). Also in the tests of the crates that enable `test-support`.
    #[cfg(any(test, feature = "test-support"))]
    test_range_stations: Option<&'static Stations>,
}

impl MatchRegistry {
    /// The stations a shooting range plays on `map` ([`range_stations`]).
    fn range_stations_of(&self, map: &maps::MapMode) -> Result<&'static Stations, RangeError> {
        #[cfg(any(test, feature = "test-support"))]
        if let Some(stations) = self.test_range_stations {
            return Ok(stations);
        }
        range_stations(map)
    }

    /// TEST ONLY: every shooting range of this registry plays `stations` ([`Self::range_stations_of`]): in this crate's
    /// tests, and in those of a crate that enables the feature `test-support` (the test data has no range map).
    #[cfg(any(test, feature = "test-support"))]
    pub fn with_range_stations(mut self, stations: &'static Stations) -> Self {
        self.test_range_stations = Some(stations);
        self
    }

    /// A registry for a match server the clients reach at `host:port`.
    pub fn new(host: &str, port: u16) -> Self {
        Self {
            host: host.to_owned(),
            port,
            inner: Mutex::new(Inner {
                last_id: random() | 1,
                ..Inner::default()
            }),
            bot_pockets: BotPocketKit::default(),
            pool_race_tier: arms_race::Tier::Full,
            #[cfg(any(test, feature = "test-support"))]
            test_range_stations: None,
        }
    }

    /// The tier a pool's mode-20 match draws ([`pool_race_tier`]; the full tier unless set).
    pub fn with_pool_race_tier(mut self, tier: arms_race::Tier) -> Self {
        self.pool_race_tier = tier;
        self
    }

    /// TEST ONLY: the match ids follow from `last_id` instead of a [`random`] one, so a test whose bots' draws are seeded by
    /// the match id plays the same each run.
    #[cfg(test)]
    pub(crate) fn with_last_id(self, last_id: u32) -> Self {
        if let Ok(mut inner) = self.inner.lock() {
            inner.last_id = last_id;
        }
        self
    }

    /// The pockets of the server's own bots: the lobby builds their profiles with the default
    /// ([`BotPocketKit::default`]) and a match made here has them built again with these. The bots' tuning is not the
    /// lobby's, so the match server is where `kit` (`pocket_store`, `smoke`) is applied.
    pub fn with_bot_pockets(mut self, pockets: BotPocketKit) -> Self {
        self.bot_pockets = pockets;
        self
    }

    /// The registry of the configured match server (`SRP_PUBLIC_HOST`,
    /// `SRP_MATCH_PORT`: the settings the 0.21d server has).
    pub fn from_config() -> Self {
        let config = &vostok::config::get().match_server;
        Self::new(&config.public_host, config.port)
    }

    /// The port the clients are told.
    pub fn port(&self) -> u16 {
        self.port
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        // A panic elsewhere must not stop every match.
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Makes a match: the static info is built here, once, so what the
    /// clients cannot hold is refused before anyone is told to connect.
    /// The players then connect to the ticket's address with their
    /// sessions; a match no client reaches within two minutes is given up
    /// (its result says so).
    pub fn create(&self, setup: MatchSetup) -> Result<MatchTicket, CreateError> {
        self.create_at(setup, Instant::now())
    }

    /// Opt into the experimental growing-roster dialect. Release clients
    /// cannot play this match. The lobby does not select this mode yet.
    pub fn create_growing(&self, setup: MatchSetup) -> Result<MatchTicket, CreateError> {
        self.create_with_dialect(setup, Instant::now(), true)
    }

    pub(crate) fn create_at(
        &self,
        setup: MatchSetup,
        now: Instant,
    ) -> Result<MatchTicket, CreateError> {
        self.create_with_dialect(setup, now, false)
    }

    pub(crate) fn create_with_dialect(
        &self,
        setup: MatchSetup,
        now: Instant,
        growing_roster: bool,
    ) -> Result<MatchTicket, CreateError> {
        self.create_under(setup, now, growing_roster, None)
    }

    /// [`Self::create_growing`] under the id `match_id`, which a lobby chose and already told its game: a shooting
    /// range's local host makes its one match so (`srp_offline range`), and its game's static info carries
    /// [`static_id`] of it, as any match's. An id that is a match's here already is refused
    /// ([`CreateError::IdInUse`]); the ids the registry picks itself go on as before.
    pub fn create_growing_as(&self, match_id: GivenMatchId, setup: MatchSetup) -> Result<MatchTicket, CreateError> {
        self.create_under(setup, Instant::now(), true, Some(match_id))
    }

    /// The one maker of a match: under `given`, or under an id of the registry's own when `None`.
    fn create_under(
        &self,
        mut setup: MatchSetup,
        now: Instant,
        growing_roster: bool,
        given: Option<GivenMatchId>,
    ) -> Result<MatchTicket, CreateError> {
        if setup.players.is_empty() || setup.players.len() > MAX_PLAYERS {
            return Err(CreateError::Roster(setup.players.len()));
        }
        let played = setup.played;
        let map = played.map();
        // A shooting range: one player and the server's targets, on a map with stations; no fighting bot plays it.
        let range = match setup.kind {
            MatchKind::ShootingRange => {
                if !range_roster(&setup.players) {
                    return Err(CreateError::Range(RangeError::Roster));
                }
                Some(self.range_stations_of(map).map_err(CreateError::Range)?)
            }
            MatchKind::Normal | MatchKind::PrivateRoom | MatchKind::WithBots(_) => None,
        };
        // A fill of nobody is no fill: no bot of it comes or goes.
        let mut bots = setup.bots.filter(|bots| bots.fill.start_places() > 0);
        // The server's bots play only what they are offered in (`bots_may_play`), and only where their mode rules hold
        // (`ModeRules::of`): checked independently, so a port keeps its own map id while the bots play its source's
        // project. A match with a bot of theirs elsewhere is refused; one that would get bots only later is made without.
        let unplayable = range.is_none()
            && (!bots_may_play(setup.kind, &played) || crate::v026g::bots::objective::ModeRules::of(map).is_err());
        if unplayable && setup.players.iter().any(|player| player.driven) {
            return Err(CreateError::Map(map.id));
        }
        if unplayable && bots.take().is_some() {
            log::warn!("A match on map {}: the server's bots cannot play it, so it is made without them", map.id);
        }
        // A range's targets keep the kits they were given: they never use a pocket.
        if range.is_none() {
            for player in setup.players.iter_mut().filter(|player| player.driven) {
                self.give_pockets(player);
            }
        }
        for (place, player) in setup.players.iter_mut().enumerate() {
            own_side(map, place, &mut player.profile);
        }
        let places: Vec<Place> = setup
            .players
            .iter()
            .map(|player| Place {
                session_id: player.session_id,
                account_id: player.account_id,
                name: player.profile.name.clone(),
                team: player.profile.team,
                bot: player.bot,
                driven: player.driven,
                // A range's targets are no fighting bots: they have no identity to read.
                bot_identity: if range.is_some() { None } else { BotIdentity::before_arming(player) },
            })
            .collect();
        let mut inner = self.inner();
        for (place, player) in setup.players.iter().enumerate() {
            // The server's own bots have no session to clash.
            if player.driven {
                continue;
            }
            if setup.players[..place]
                .iter()
                .any(|other| !other.driven && other.session_id == player.session_id)
            {
                return Err(CreateError::DuplicateSession(player.session_id));
            }
            if let Some(seat) = inner.seats.get(&player.session_id) {
                return Err(CreateError::AlreadySeated {
                    session_id: player.session_id,
                    match_id: seat.match_id,
                });
            }
        }
        let match_id = match given {
            Some(given) if inner.matches.contains_key(&given.get()) => {
                return Err(CreateError::IdInUse(given.get()));
            }
            Some(given) => given.get(),
            None => {
                let mut match_id = inner.last_id;
                loop {
                    // Never 0, never one in use, never a [`static_id`].
                    match_id = match_id.wrapping_mul(0x9E37_79B1).wrapping_add(0x7F4A_7C15);
                    if match_id != 0
                        && match_id & STATIC_ID_BIT == 0
                        && !inner.matches.contains_key(&match_id)
                    {
                        break;
                    }
                }
                inner.last_id = match_id;
                match_id
            }
        };
        let score_weights = setup
            .score_weights
            .unwrap_or_else(|| static_info_weights(map.mode.rules()));
        // A server bot's place has no seat: no client connects for it.
        let sessions: Vec<Option<u32>> = setup
            .players
            .iter()
            .map(|player| (!player.driven).then_some(player.session_id))
            .collect();
        let keeper = keeper::draw(random());
        let equipment = Equipment::draw(played, setup.match_level, random(), self.pool_race_tier)?;
        let ladder = equipment.ladder();
        let options = MatchOptions {
            players: setup
                .players
                .into_iter()
                .map(|player| {
                    let mut profile = player.profile;
                    equipment.arm(played, &mut profile);
                    keeper::give(&mut profile, keeper);
                    profile
                })
                .collect(),
            map: played.match_map(),
            match_id: static_id(match_id),
            match_level: setup.match_level,
            score_weights,
            privacy: privacy(setup.kind),
            ladder,
            factions: equipment.factions(),
            start: start_of(setup.kind, places.len()),
        };
        let info =
            StaticInfo::new(&options, Dictionary::shared()).map_err(CreateError::StaticInfo)?;
        let profiles = options.players.clone();
        for (place, session_id) in sessions.into_iter().enumerate() {
            let Some(session_id) = session_id else {
                continue;
            };
            inner.seats.insert(
                session_id,
                Seat {
                    match_id,
                    place: place as u8,
                },
            );
        }
        inner.matches.insert(
            match_id,
            std::sync::Arc::new(Formed {
                match_id,
                played,
                match_level: setup.match_level,
                places,
                profiles,
                score_weights,
                info,
                formed_at: now,
                replay_id: ReplayId::new(match_id, std::time::SystemTime::now()),
                growing_roster,
                initial_players: options.players.len(),
                kind: setup.kind,
                bots,
                room_minimum: setup.room_minimum,
                keeper,
                equipment,
                range,
            }),
        );
        let count = |which: fn(&Place) -> bool| {
            inner.matches[&match_id]
                .places
                .iter()
                .filter(|place| which(place))
                .count()
        };
        let (bots, driven) = (count(|place| place.bot), count(|place| place.driven));
        log::info!(
            "Match {match_id:#x} made: map {} ({}, mode {}), {} players{}{}{}",
            map.id,
            map.name,
            played.lobby_number(),
            options.players.len(),
            match setup.kind {
                MatchKind::ShootingRange => ", a shooting range: one player and the server's targets",
                MatchKind::WithBots(_) => ", against the server's bots",
                MatchKind::Normal | MatchKind::PrivateRoom => "",
            },
            if bots == 0 {
                String::new()
            } else {
                format!(", {bots} of them test bots (SRP_BOT_ACCOUNTS): no witnesses of the world")
            },
            if driven == 0 {
                String::new()
            } else {
                format!(", {driven} of them the server's own bots (SRP_SERVER_BOTS)")
            }
        );
        log::info!("Match {match_id:#x} keeper draw: {}", keeper.name());
        Ok(MatchTicket {
            match_id,
            host: self.host.clone(),
            port: self.port,
        })
    }

    /// Reserve a genuinely new player's append-only place. The game loop
    /// opens admission only during play and closes it while a previous
    /// addition is being prepared. Reserving does not emit a player-entry
    /// event; the resource barrier and snapshot catch-up happen first.
    pub fn join_running(
        &self,
        match_id: u32,
        player: MatchPlayer,
    ) -> Result<MatchTicket, JoinError> {
        self.join_running_group(match_id, vec![player])
    }

    /// Reserve a whole party atomically. No profile or seat changes on failure.
    pub fn join_running_group(
        &self,
        match_id: u32,
        players: Vec<MatchPlayer>,
    ) -> Result<MatchTicket, JoinError> {
        if players.is_empty() {
            return Err(JoinError::EmptyGroup);
        }
        // A bot of the server's comes by its own door, which asks what the match wants ([`Self::add_bot`]).
        if players.iter().any(|player| player.driven) {
            return Err(JoinError::Unavailable);
        }
        let mut inner = self.inner();
        let formed = inner.matches.get(&match_id).ok_or(JoinError::Unavailable)?.clone();
        // A shooting range is its one player's: nobody joins it, whatever its roster's dialect.
        if formed.kind == MatchKind::ShootingRange || !formed.growing_roster {
            return Err(JoinError::Unavailable);
        }
        if players.len() > MAX_PLAYERS.saturating_sub(formed.places.len()) {
            return Err(JoinError::Full);
        }
        let Some((_, phase)) = open_at(inner.admitting.get(&match_id), Instant::now()) else {
            return Err(JoinError::Unavailable);
        };
        // An account whose place in this match has no seat any more (it
        // left by its own word) comes as a new place, its old one gone for
        // good (the owner's of 2026-10-19); one with a seat anywhere, never.
        let mut sessions = HashSet::new();
        let mut accounts = HashSet::new();
        for player in &players {
            if !sessions.insert(player.session_id)
                || !accounts.insert(player.account_id)
                || inner.seats.contains_key(&player.session_id)
                || inner.seats.values().any(|seat| {
                    inner
                        .matches
                        .get(&seat.match_id)
                        .and_then(|formed| formed.places.get(usize::from(seat.place)))
                        .is_some_and(|place| place.account_id == player.account_id)
                })
            {
                return Err(JoinError::AlreadyPlaying);
            }
        }
        append(&mut inner, &formed, Appended::Players(players), phase)?;
        Ok(self.ticket(match_id))
    }

    /// Add one of the server's bots to the match being played, on a place after its last: only one the match asks for
    /// now ([`Self::wanted_bots`]), and one ask gives one place, for the append closes the admission. It has no seat: no
    /// client connects for it. Every game installs the place before the bot is made (`game/late_join`).
    pub fn add_bot(&self, match_id: u32, mut bot: MatchPlayer) -> Result<MatchTicket, JoinError> {
        if !bot.driven {
            return Err(JoinError::Unavailable);
        }
        self.give_pockets(&mut bot);
        let mut inner = self.inner();
        let formed = inner.matches.get(&match_id).ok_or(JoinError::Unavailable)?.clone();
        if formed.bots.is_none() || !formed.growing_roster {
            return Err(JoinError::Unavailable);
        }
        if formed.places.len() >= MAX_PLAYERS {
            return Err(JoinError::Full);
        }
        let Some((open, phase)) = open_at(inner.admitting.get(&match_id), Instant::now()) else {
            return Err(JoinError::Unavailable);
        };
        // The side as the lobby gives it; where every player is alone its own is set as it is appended.
        if !open.wants.has_one_for(bot.profile.team) {
            return Err(JoinError::Unavailable);
        }
        append(&mut inner, &formed, Appended::Bot(bot), phase)?;
        Ok(self.ticket(match_id))
    }

    /// The server's bots the match asks for at `now`, by side, as it last said; `None`: it takes nobody now.
    pub fn wanted_bots(&self, match_id: u32, now: Instant) -> Option<BotSeats> {
        open_at(self.inner().admitting.get(&match_id), now).map(|(open, _)| open.wants)
    }

    fn ticket(&self, match_id: u32) -> MatchTicket {
        MatchTicket {
            match_id,
            host: self.host.clone(),
            port: self.port,
        }
    }

    /// The pockets the server gives its own bots (`SRP_BOT_POCKETS`), before the match arms them.
    fn give_pockets(&self, bot: &mut MatchPlayer) {
        if self.bot_pockets != BotPocketKit::default() {
            survarium::v026g::loadouts::with_bot_pockets(&mut bot.profile, self.bot_pockets);
        }
    }

    /// Do not let an observation of an older roster reopen admission after
    /// the lobby has concurrently reserved the next place.
    /// `admission`: what it takes and until when, or why it takes nobody
    /// (`Game::admission`); `phase`: how far the match is as it says so
    /// (`Game::live_phase`), which decides a joiner's Keeper gift.
    pub(crate) fn set_admitting(
        &self,
        match_id: u32,
        roster: usize,
        admission: Result<Open, Closed>,
        phase: LivePhase,
    ) {
        let mut inner = self.inner();
        if inner
            .matches
            .get(&match_id)
            .is_some_and(|m| m.growing_roster && m.places.len() == roster)
        {
            inner.admitting.insert(match_id, Admitting { admission, phase });
        }
    }

    /// Whether new reservations are allowed at `now`. The absolute deadline
    /// also closes admission if the match thread stops publishing updates.
    pub fn admits(&self, match_id: u32, now: Instant) -> bool {
        open_at(self.inner().admitting.get(&match_id), now).is_some()
    }

    /// Why the match takes no new reservation at `now`, as it last said;
    /// past its deadline, [`Closed::LastSeconds`]. `None`: it takes one, or
    /// it has said nothing (not a growing roster, not polled yet, or over).
    pub fn closed(&self, match_id: u32, now: Instant) -> Option<Closed> {
        match self.inner().admitting.get(&match_id)?.admission {
            Ok(open) if now < open.until => None,
            Ok(_) => Some(Closed::LastSeconds),
            Err(closed) => Some(closed),
        }
    }

    /// The place a session has in a match that is not over.
    pub fn seat(&self, session_id: u32) -> Option<Seat> {
        self.inner().seats.get(&session_id).copied()
    }

    /// The place's game connected to its match from `peer` (its 0xD8).
    pub(crate) fn set_connection(&self, seat: Seat, peer: Peer) {
        let mut inner = self.inner();
        if inner.matches.contains_key(&seat.match_id) {
            inner
                .connections
                .insert((seat.match_id, seat.place), Connection::of(peer));
        }
    }

    /// The places of a match that a game plays (not a bot's), of every
    /// team: each place and its account, for the voice relay's ROSTER.
    pub fn voice_roster(&self, match_id: u32) -> Vec<(u8, u32)> {
        let inner = self.inner();
        let Some(formed) = inner.matches.get(&match_id) else {
            return Vec::new();
        };
        formed
            .places
            .iter()
            .enumerate()
            .filter(|(_, place)| !place.bot && !place.driven)
            .map(|(index, place)| (index as u8, place.account_id))
            .collect()
    }

    /// The seat of a session with its radio (by the match's mode) and its
    /// match connection's IP, for the voice relay. `None` for a
    /// session with no place, and for a bot's place (no game talks for it).
    pub fn voice_seat(&self, session_id: u32) -> Option<VoiceSeat> {
        let inner = self.inner();
        let seat = *inner.seats.get(&session_id)?;
        let formed = inner.matches.get(&seat.match_id)?;
        let place = formed.places.get(usize::from(seat.place))?;
        if place.bot || place.driven {
            return None;
        }
        Some(VoiceSeat {
            match_id: seat.match_id,
            place: seat.place,
            radio: RadioChannel::of(formed.played.mode(), place.team),
            connection: inner.connections.get(&(seat.match_id, seat.place)).copied(),
        })
    }

    /// Gives up a session's place (the player will not come, or left for
    /// good): it can be put in another match. A client of it that still
    /// connects is turned away.
    pub fn release(&self, session_id: u32) -> Option<Seat> {
        self.inner().seats.remove(&session_id)
    }

    pub(crate) fn release_place(&self, match_id: u32, place: usize) -> bool {
        let mut inner = self.inner();
        let before = inner.seats.len();
        inner
            .seats
            .retain(|_, seat| seat.match_id != match_id || usize::from(seat.place) != place);
        inner.seats.len() != before
    }

    /// The account's place in the match is now `session_id`'s: the player
    /// signed in again while the match goes on, and its client signs its
    /// match connection (0xD8) with the new session. The session it was
    /// seated under has no place any more. Of an account's places in the
    /// match (it left one and came again) its latest: the others are gone
    /// for good. `None`, and nothing changed, when the match is not open,
    /// the account has no place in it, or the session is seated elsewhere.
    pub fn reseat(&self, match_id: u32, account_id: u32, session_id: u32) -> Option<Seat> {
        let mut inner = self.inner();
        let place = inner
            .matches
            .get(&match_id)?
            .places
            .iter()
            .rposition(|place| place.account_id == account_id)?;
        let seat = Seat {
            match_id,
            place: place as u8,
        };
        if inner
            .seats
            .get(&session_id)
            .is_some_and(|held| *held != seat)
        {
            return None;
        }
        inner.seats.retain(|_, held| *held != seat);
        inner.seats.insert(session_id, seat);
        Some(seat)
    }

    /// The match has its result: its players are free for another match
    /// while it lingers for its clients to hear the end.
    pub(crate) fn free_seats(&self, match_id: u32) {
        let mut inner = self.inner();
        if let Some(admitting) = inner.admitting.get_mut(&match_id) {
            admitting.admission = Err(Closed::Ending);
        }
        inner.seats.retain(|_, seat| seat.match_id != match_id);
        inner.removals.remove(&match_id);
    }

    /// The admin takes the account out of the match it has a seat in: its
    /// game is removed at the match's next poll and its place given up, as
    /// when it leaves. The match, or `None` if the account has no seat.
    pub fn remove_player(&self, account_id: u32) -> Option<u32> {
        let mut inner = self.inner();
        let state = &*inner;
        let match_id = state
            .seats
            .values()
            .find(|seat| {
                state
                    .matches
                    .get(&seat.match_id)
                    .and_then(|formed| formed.places.get(usize::from(seat.place)))
                    .is_some_and(|place| place.account_id == account_id && !place.bot)
            })?
            .match_id;
        inner.removals.entry(match_id).or_default().push(account_id);
        Some(match_id)
    }

    /// The accounts the admin took out of the match since the last call.
    pub(crate) fn take_removals(&self, match_id: u32) -> Vec<u32> {
        self.inner().removals.remove(&match_id).unwrap_or_default()
    }

    /// The match holds a place for its player who timed out (`Some`), or
    /// no longer does (`None`: it came back, or the hold ran out).
    pub(crate) fn set_rejoin_hold(&self, match_id: u32, hold: Option<RejoinHold>) {
        let mut inner = self.inner();
        match hold {
            Some(hold) if inner.matches.contains_key(&match_id) => {
                inner.rejoin_holds.insert(match_id, hold);
            }
            _ => {
                inner.rejoin_holds.remove(&match_id);
            }
        }
    }

    /// The place the match holds for its player who timed out, while it
    /// does ([`RejoinHold`]).
    pub fn rejoin_hold(&self, match_id: u32) -> Option<RejoinHold> {
        self.inner().rejoin_holds.get(&match_id).copied()
    }

    /// Whether the match is made and not over.
    pub fn is_open(&self, match_id: u32) -> bool {
        self.inner().matches.contains_key(&match_id)
    }

    /// The matches made and not over.
    pub fn match_count(&self) -> usize {
        self.inner().matches.len()
    }

    pub(crate) fn held_places(&self, match_id: u32) -> u32 {
        self.inner()
            .seats
            .values()
            .filter(|seat| seat.match_id == match_id)
            .fold(0, |mask, seat| mask | (1 << seat.place))
    }

    pub(crate) fn formed(&self, match_id: u32) -> Option<std::sync::Arc<Formed>> {
        self.inner().matches.get(&match_id).cloned()
    }

    /// The match loop's word on a match that is open.
    pub(crate) fn set_live(&self, match_id: u32, live: Live) {
        let mut inner = self.inner();
        if inner.matches.contains_key(&match_id) {
            inner.live.insert(match_id, live);
        }
    }

    /// The matches made and not over as they are at `now`, the oldest
    /// first. One no client has reached yet is gathering its whole roster.
    pub fn live_matches(&self, now: Instant) -> Vec<LiveMatch> {
        let inner = self.inner();
        let mut formed: Vec<_> = inner.matches.values().collect();
        formed.sort_by_key(|formed| (formed.formed_at, formed.match_id));
        formed
            .into_iter()
            .map(|formed| Self::live_of(formed, inner.live.get(&formed.match_id), now))
            .collect()
    }

    /// One match of [`Self::live_matches`]; `None` once it is over.
    pub fn live_match(&self, match_id: u32, now: Instant) -> Option<LiveMatch> {
        let inner = self.inner();
        let formed = inner.matches.get(&match_id)?;
        Some(Self::live_of(formed, inner.live.get(&match_id), now))
    }

    fn live_of(formed: &Formed, live: Option<&Live>, now: Instant) -> LiveMatch {
        let Some(live) = live else {
            let mut players = [0; 2];
            for place in &formed.places {
                players[usize::from(place.team.min(1))] += 1;
            }
            return LiveMatch {
                match_id: formed.match_id,
                map_id: formed.played.map().id,
                kind: formed.kind,
                phase: LivePhase::Gathering,
                players,
                present: (1_u32 << formed.places.len().min(31)) - 1,
                kills: [0; 2],
                played: None,
                time_left: None,
                standing: None,
            };
        };
        let since = now.saturating_duration_since(live.at);
        LiveMatch {
            match_id: formed.match_id,
            map_id: formed.played.map().id,
            kind: formed.kind,
            phase: live.phase,
            players: live.players,
            present: live.present,
            kills: live.kills,
            played: live.played.map(|played| played + since),
            time_left: live.time_left.map(|left| left.saturating_sub(since)),
            standing: live.standing.map(|(standing, age)| LiveStanding {
                points: standing.points,
                winner: standing.winner,
                age: age + since,
            }),
        }
    }

    /// Every open match and when it was made.
    pub(crate) fn matches(&self) -> Vec<(u32, Instant)> {
        self.inner()
            .matches
            .values()
            .map(|formed| (formed.match_id, formed.formed_at))
            .collect()
    }

    /// The match is over: its seats are free.
    pub(crate) fn end(&self, match_id: u32) -> Option<std::sync::Arc<Formed>> {
        let mut inner = self.inner();
        inner.admitting.remove(&match_id);
        inner.live.remove(&match_id);
        inner.seats.retain(|_, seat| seat.match_id != match_id);
        inner.connections.retain(|(id, _), _| *id != match_id);
        inner.rejoin_holds.remove(&match_id);
        inner.removals.remove(&match_id);
        inner.matches.remove(&match_id)
    }
}

/// The admission as the match said it and the phase it said it in, if it takes someone at `now`.
fn open_at(admitting: Option<&Admitting>, now: Instant) -> Option<(Open, LivePhase)> {
    match admitting {
        Some(&Admitting { admission: Ok(open), phase }) if now < open.until => Some((open, phase)),
        _ => None,
    }
}

/// Who the places added to a match being played are for ([`append`]).
enum Appended {
    /// Players: each has a seat.
    Players(Vec<MatchPlayer>),
    /// One of the server's bots: no client connects for it, so it has no seat.
    Bot(MatchPlayer),
}

/// The one maker of a place in a match being played: `appended`'s places after `formed`'s last, their profiles armed as
/// the match's, and the admission closed until the match says otherwise of the grown roster.
fn append(inner: &mut Inner, formed: &Formed, appended: Appended, phase: LivePhase) -> Result<(), JoinError> {
    let match_id = formed.match_id;
    let (mut players, seated) = match appended {
        Appended::Players(players) => (players, true),
        Appended::Bot(bot) => (vec![bot], false),
    };
    // Keeper of the Artifacts (artefact-skills.md): a joiner taken before the match is in
    // process still chooses its kit, so it gets the gift at the start as everyone; one taken
    // after it is late (its gift after its first death). The phase is the one the match was
    // in when it opened this admission, from the same record.
    let gift: fn(&mut MatchProfile, keeper::Kind) = match phase {
        LivePhase::Gathering | LivePhase::Countdown => keeper::give,
        LivePhase::Playing | LivePhase::Over => keeper::give_late,
    };
    let mut next = formed.clone();
    let first = next.places.len();
    for (offset, player) in players.iter_mut().enumerate() {
        own_side(next.played.map(), first + offset, &mut player.profile);
    }
    // Before the profiles are armed: an armed one no longer says who wears it. `None` for a player.
    let identities: Vec<Option<BotIdentity>> = players.iter().map(BotIdentity::before_arming).collect();
    next.profiles.extend(players.iter().map(|player| {
        let mut profile = player.profile.clone();
        next.equipment.arm(next.played, &mut profile);
        gift(&mut profile, next.keeper);
        profile
    }));
    next.info = StaticInfo::new(
        &MatchOptions {
            players: next.profiles.clone(),
            map: next.played.match_map(),
            match_id: static_id(match_id),
            match_level: next.match_level,
            score_weights: next.score_weights,
            privacy: privacy(next.kind),
            ladder: next.equipment.ladder(),
            factions: next.equipment.factions(),
            start: next.start(),
        },
        Dictionary::shared(),
    )
    .map_err(JoinError::StaticInfo)?;
    for (offset, (player, bot_identity)) in players.into_iter().zip(identities).enumerate() {
        next.places.push(Place {
            session_id: player.session_id,
            account_id: player.account_id,
            name: player.profile.name,
            team: player.profile.team,
            bot: player.bot,
            driven: player.driven,
            bot_identity,
        });
        if seated {
            inner.seats.insert(
                player.session_id,
                Seat {
                    match_id,
                    place: (first + offset) as u8,
                },
            );
        }
    }
    let count = next.places.len() - first;
    inner.matches.insert(match_id, std::sync::Arc::new(next));
    // Closed until the match says otherwise of the grown roster.
    if let Some(admitting) = inner.admitting.get_mut(&match_id) {
        admitting.admission = Err(Closed::Joining);
    }
    let whose = if seated { "new players" } else { "a bot of the server's" };
    log::info!(
        "Match {match_id:#x}: reserved {count} new places from {first} for {whose}; waiting for resource preparation"
    );
    Ok(())
}

/// A number that differs from run to run and call to call, for the first match id and each
/// match's Keeper draw: SipHash of the clock's nanoseconds under a fresh `RandomState` (keys
/// from the OS once a thread, the first one stepped at each call).
fn random() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
    );
    hasher.finish() as u32
}

/// Why a match was over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchEnd {
    /// The mode's own rule: a team brought every battery home (modes 2 and
    /// 3), or has no tickets and nobody alive (mode 4).
    ModeRule,
    /// The match's time ran out, or it waited its whole waiting time for
    /// players without starting ([`MatchResult::played_ms`] is then
    /// `None`).
    TimeLimit,
    /// Everyone who was in it left.
    Deserted,
    /// No client ever connected.
    NoShow,
    /// A room's match called off before its countdown: fewer than the
    /// room's minimum can play it ([`MatchSetup::room_minimum`]). Nothing
    /// of it counts, and its room makes another.
    NotMade,
}

/// A place of a mode of each for himself (a free-for-all, Catch the Battery) plays on a side of
/// its own and in no squad (`maps::free_for_all_team`); in any other mode the lobby's team and
/// squad stand.
fn own_side(map: &maps::MapMode, place: usize, profile: &mut MatchProfile) {
    if map.mode.sides() == Sides::Own {
        profile.team = maps::free_for_all_team(place);
        profile.squad = 0;
    }
}

/// The standing value for "no team": a draw.
pub const DRAW: u8 = survarium::v026g::match_msgs::rules::DRAW;

/// One roster place of a finished match.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerResult {
    /// The roster place.
    pub place: u8,
    pub session_id: u32,
    pub account_id: u32,
    pub name: String,
    pub team: u8,
    /// [`MatchPlayer::driven`]: the server's own bot. Its session and
    /// account are 0; nobody is to be paid or told for it.
    pub driven: bool,
    /// Whether the player was ever in the match (0xE9 went out for it).
    /// One whose game never got that far neither won nor lost.
    pub entered: bool,
    /// Whether it was in the match when it ended.
    pub present_at_end: bool,
    /// Whether it left (0xE0, a timeout or a disconnect) at least once.
    pub left: bool,
    /// Whether its last change of the roster was an entry. It says whether one
    /// of the server's bots, which has no game to be linked at the end, was in
    /// then: one may leave and come back.
    pub on_roster_at_end: bool,
    /// How long it was in the match, in match ms, over all its stays.
    pub time_in_match_ms: u32,
    /// Its counters in the last trusted snapshot, by event and kit
    /// (`survarium::v026g::match_msgs::snapshot::event`). `None`: no
    /// trusted snapshot had statistics.
    pub statistics: Option<PlayerStatistics>,
    /// Payment-only counters after anti-farming limits. `None` pays the
    /// ordinary statistics; scores and quests never use this copy.
    pub pay_statistics: Option<PlayerStatistics>,
    /// The scoreboard's score from those counters and the match's weights;
    /// the client rounds each event as it happens, so its own last digit
    /// can differ [LIKELY].
    pub score: u32,
    /// From the kd-stats rule of that snapshot when it read, else from the
    /// counters.
    pub kills: u16,
    pub deaths: u16,
    /// The longest killstreak any trusted snapshot showed.
    pub longest_killstreak: u16,
    /// The kit choices it made for a tick before play began. A patched
    /// game (patch 31) respawns a live player who has no statistics yet in
    /// the chosen kit where it stands, with no death: each may be a life
    /// more than its deaths, with a kit's supplies of its own.
    pub kit_changes: u16,
    /// The rounds started again since it came in, each a new life of it
    /// (Artifact Hunt, Freeze Tag): a late joiner's are not the match's. 0
    /// in the modes without rounds.
    pub round_starts: u16,
    /// What the player had left in the last trusted snapshot: alive or
    /// not, the kit in use, and of every item of its profile what is in
    /// store, in its slots and in its weapons
    /// (`survarium::v026g::match_msgs::players`). `None`: no trusted
    /// snapshot, the player was not in it, or its block did not read.
    pub supplies: Option<Supplies>,
    /// What it did with each weapon, as the games counted it in the last
    /// trusted snapshot (exe patch 165; `snapshot::WeaponCounts`): an entry
    /// a dict id, rising, `dict_id` 0 no weapon known. Empty: no snapshot
    /// was trusted, or its games count none.
    pub weapons: Vec<WeaponCounts>,
    /// Catch the Battery: its held time in the last trusted snapshot whose rule read
    /// (`catch_battery::read_back`). `None`: another mode, or no such snapshot.
    pub held: Option<HeldMs>,
    /// Arms Race: how far it climbed in the last trusted snapshot whose rule read
    /// (`arms_race::read_back`). `None`: another mode, or no such snapshot.
    pub climb: Option<survarium::v026g::arms_race::Climb>,
    /// A human's of a public match against the server's bots (not a room
    /// with a PIN's, whose sides are its owner's): what it did to the other
    /// humans, from the last trusted world's table of who killed whom
    /// (`against_humans`). `None` in any other match, and for a place that
    /// killed no human and died at no human's hand.
    pub against_humans: Option<AgainstHumans>,
}

/// How a match ended, for the results screen and the rewards. Every match
/// made gives exactly one.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchResult {
    pub match_id: u32,
    /// [`Formed::replay_id`]: the same match.
    pub replay_id: ReplayId,
    pub map_id: maps::MapId,
    /// [`Formed::played`]'s: Blackout's scores pay twice.
    pub mode: GameMode,
    /// [`Formed::played`]'s twist: the kits it armed.
    pub twist: Option<Armed>,
    pub match_level: u16,
    pub end: MatchEnd,
    /// 0 or 1, [`DRAW`], or `None` when no trusted snapshot gave a
    /// standing (nobody is to be paid as a winner then).
    pub winner: Option<u8>,
    /// Batteries home (modes 2, 3), tickets left (mode 4) or Research's
    /// points (mode 5), from the last trusted snapshot.
    pub team_points: [u16; 2],
    /// The match clock when it ended, in ms.
    pub duration_ms: u32,
    /// How long it was played after the countdown; `None` if play never
    /// began.
    pub played_ms: Option<u32>,
    /// The match time of the snapshot the standing and the statistics are
    /// from. A snapshot is trusted when its CRC is what the clients
    /// reported for its tick (two of them, or the only one in the match)
    /// and its numbers are possible.
    pub trusted_snapshot_ms: Option<u32>,
    /// How many clients vouched for that snapshot: 2 or more, or 1 when
    /// only one client was in the match then (it could claim anything
    /// within what is possible; the rewards code may want to pay less).
    /// 0 with no trusted snapshot. A test bot ([`MatchPlayer::bot`]) is
    /// never one of them, nor one of the clients "in the match" here.
    pub trusted_by: u8,
    /// By roster place.
    pub players: Vec<PlayerResult>,
    /// [`MatchSetup::kind`].
    pub kind: MatchKind,
}

/// Where finished matches go: the lobby's results and rewards code.
///
/// Called on the match server's thread, once for every match made, before
/// the clients hear that the match is over (they are back in the lobby a
/// moment later and ask for the results). Keep it short, or hand the result
/// to another thread: a `std::sync::mpsc::Sender<MatchResult>` is a sink.
pub trait ResultsSink: Send {
    fn match_ended(&mut self, result: MatchResult);

    /// A player was removed from a match in play for being idle (anti-AFK,
    /// `docs/notes/anti-afk.md`): srp has the lobby say so in the match's
    /// chat and the general chat. Called once a removal, on the match
    /// server's thread. A sink of results alone takes no notice.
    fn idle_removed(&mut self, _removed: IdleRemoved) {}
}

/// A player the anti-AFK rule removed from a match in play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdleRemoved {
    /// The match's id ([`MatchTicket::match_id`]).
    pub match_id: u32,
    pub account_id: u32,
    /// Its character's name, as the match shows it.
    pub name: String,
    /// Whether the match was against the server's bots (solo PvB or a private room with bots).
    pub vs_bots: bool,
}

impl ResultsSink for std::sync::mpsc::Sender<MatchResult> {
    fn match_ended(&mut self, result: MatchResult) {
        // Nobody listening is the listener's choice.
        let _ = self.send(result);
    }
}

impl<F: FnMut(MatchResult) + Send> ResultsSink for F {
    fn match_ended(&mut self, result: MatchResult) {
        self(result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::objective::ModeRules;
    use session::matchmaking_policy::{BotFill, OwnFill};
    use session::v026g::match_kind::{BotsFrom, Entry};
    use survarium::v026g::loadouts::{
        BotMask, BotTier, KitFrags, KitMedkit, KitSmoke, KitSwitches, PocketStore, RusherKits, bot_profile,
    };

    /// The draws of matches made one after another, from the registry's own random numbers:
    /// each kind near its share (Onyx 5 %: now and then, not every match).
    #[test]
    fn keeper_draws_of_successive_matches_land_near_their_shares() {
        const MATCHES: u32 = 20_000;
        let mut seen = [0u32; keeper::KINDS.len()];
        for _ in 0..MATCHES {
            seen[usize::from(keeper::draw(random()).draw() - 1)] += 1;
        }
        for (n, &(kind, share)) in keeper::SHARES.iter().enumerate() {
            let (name, percent) = (kind.name(), f64::from(seen[n]) * 100.0 / f64::from(MATCHES));
            // The largest standard deviation over 20 000 matches (a 19 % kind) is 0.28 points.
            let near = (percent - f64::from(share)).abs() < 2.0;
            assert!(near, "{name}: {percent} %");
        }
    }

    /// A bot added to an Arms Race is armed with the match's ladder. The tests' data has no map of the mode, so a match
    /// made on another map is given a made-up one and its draw by hand; the bot goes in by [`MatchRegistry::add_bot`] as
    /// any does.
    #[test]
    fn a_bot_added_to_an_arms_race_is_armed_with_the_ladder() {
        let registry = MatchRegistry::new("127.0.0.1", 1236);
        let map = maps::playable_in(GameMode::FreeForAll).next().expect("a free-for-all");
        let fill = BotFill::Own(OwnFill { start_in_all: 2, cap_in_all: MAX_PLAYERS });
        let mut setup = crate::v026g::tests::setup(2, map.id);
        setup.kind = MatchKind::WithBots(BotsFrom::Standing);
        setup.bots = Some(crate::v026g::tests::match_bots(fill));
        let id = registry.create_growing(setup).expect("a match").match_id;
        let race = arms_race::Race::draw(arms_race::Tier::Full, &mut |_| 0).expect("a race");
        {
            let mut inner = registry.inner();
            let mut formed = Formed::clone(&inner.matches[&id]);
            let arms_race_map = maps::MapMode { mode: GameMode::ArmsRace, ..*map };
            formed.played = Played::plain(maps::fixtures::match_map(arms_race_map));
            formed.equipment = Equipment::ArmsRace(Box::new(race));
            inner.matches.insert(id, std::sync::Arc::new(formed));
        }
        let wanting = Ok(Open { until: Instant::now() + Duration::from_secs(60), wants: BotSeats::Own(1) });
        registry.set_admitting(id, 2, wanting, LivePhase::Playing);
        let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
        let profile = bot_profile(2, 0, BotRole::nth(2), equipment);
        let bot = MatchPlayer { session_id: 0, account_id: 0, profile, bot: false, driven: true };
        registry.add_bot(id, bot).expect("asked for");
        let formed = registry.formed(id).expect("the roster");
        let held = &formed.profiles[2].items;
        for (_, rung) in race.ladder().guns() {
            let item = held.get(usize::from(rung.gun_item)).map(|item| item.dict_id);
            assert_eq!(item, Some(rung.gun), "a gun of the ladder");
        }
    }

    /// Two teams: the other team's places. Every player alone, 2 to 10 of them: every other place. Never
    /// itself, a place the roster has not, or one of no team in a match of two.
    #[test]
    fn a_places_enemies_are_the_other_teams_or_everyone_else() {
        let foes = |sides, teams: &[u8], a: usize| -> Vec<usize> {
            let places: Vec<Place> = teams.iter().map(|&team| Place::on_team(team)).collect();
            let foes: Vec<usize> = (0..=teams.len()).filter(|&b| enemies(sides, &places, a, b)).collect();
            assert!(foes.iter().all(|&b| enemies(sides, &places, b, a)), "{sides:?} {teams:?}: both ways");
            foes
        };
        let teams = [0, 0, 1, 1, 255, maps::free_for_all_team(5)];
        assert_eq!([0, 1, 2, 3].map(|a| foes(Sides::Teams, &teams, a)), [[2, 3], [2, 3], [0, 1], [0, 1]]);
        assert!([4, 5, 6].iter().all(|&a| foes(Sides::Teams, &teams, a).is_empty()));
        for n in 2..=10 {
            let alone: Vec<u8> = (0..n).map(maps::free_for_all_team).collect();
            for a in 0..n {
                assert_eq!(foes(Sides::Own, &alone, a), (0..n).filter(|&b| b != a).collect::<Vec<_>>(), "{n} players");
            }
            assert!(foes(Sides::Own, &alone, n).is_empty(), "{n} players");
        }
    }

    #[test]
    fn a_pin_rooms_match_with_bots_or_without_is_private_to_its_games() {
        for (kind, privacy) in [
            (MatchKind::Normal, Privacy::Public),
            (MatchKind::WithBots(BotsFrom::Play), Privacy::Public),
            (MatchKind::PrivateRoom, Privacy::PrivateRoom),
            (MatchKind::WithBots(BotsFrom::Room(Entry::Pin)), Privacy::PrivateRoom),
        ] {
            assert_eq!(super::privacy(kind), privacy, "{kind:?}");
        }
    }

    /// One Player vs Bots map of each mode the bots play: the repo's test data has none of Research, the live data does.
    fn a_map_of_each_mode() -> Vec<&'static maps::MapMode> {
        let mut found: Vec<&'static maps::MapMode> = Vec::new();
        for map in session::v026g::pvb::MAPS.iter().filter_map(|&id| maps::map_mode(id)) {
            if ModeRules::of(map).is_ok() && found.iter().all(|other| other.mode != map.mode) {
                found.push(map);
            }
        }
        let modes: Vec<GameMode> = found.iter().map(|map| map.mode).collect();
        for mode in [
            GameMode::Batteries,
            GameMode::TimedBatteries,
            GameMode::TeamDeathmatch,
            GameMode::Blackout,
            GameMode::FactionWars,
        ] {
            assert!(modes.contains(&mode), "no map of {mode:?}: {modes:?}");
        }
        found
    }

    /// Every bot there can be: each tier and role, with each rusher's kit the tier's data makes and each mask.
    fn every_bot() -> Vec<BotIdentity> {
        let mut bots = Vec::new();
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                for &rusher in tier.rusher_kits().iter().filter(|kit| kit.worn_in(tier) == **kit) {
                    for mask in BotMask::ALL {
                        bots.push(BotIdentity { equipment: BotEquipment { tier, rusher, mask }, role });
                    }
                }
            }
        }
        bots
    }

    /// A match of `registry` on `map`: a player in `human`'s kit (a plain one's for `None`) at place 0, then `bots` as the
    /// lobby makes them.
    fn a_match(
        registry: &MatchRegistry,
        map: &maps::MapMode,
        human: Option<MatchProfile>,
        bots: &[BotIdentity],
    ) -> std::sync::Arc<Formed> {
        let mut setup = crate::v026g::tests::setup(1 + bots.len(), map.id);
        setup.kind = MatchKind::WithBots(BotsFrom::Play);
        if let Some(human) = human {
            setup.players[0].profile = human;
        }
        for (n, (player, bot)) in setup.players[1..].iter_mut().zip(bots).enumerate() {
            (player.driven, player.session_id, player.account_id) = (true, 0, 0);
            player.profile = bot_profile(n + 1, (n % 2) as u8, bot.role, bot.equipment);
        }
        let ticket = registry.create(setup).expect("a match with bots");
        let formed = registry.formed(ticket.match_id).expect("it is formed");
        registry.end(ticket.match_id);
        formed
    }

    /// Makes matches of `registry` on `map` with every bot there can be: each has the tier, the role and the very kits the
    /// lobby gave it, and the player has no identity.
    fn every_bot_is_who_the_lobby_made(registry: &MatchRegistry, map: &maps::MapMode) {
        for bots in every_bot().chunks(MAX_PLAYERS - 1) {
            let formed = a_match(registry, map, None, bots);
            assert_eq!(formed.places[0].bot_identity, None, "{:?}: a player", map.mode);
            for (place, bot) in formed.places[1..].iter().zip(bots) {
                let is = place.bot_identity.unwrap_or_else(|| panic!("{:?}: no identity of {bot:?}", map.mode));
                assert_eq!((is.equipment.tier, is.role), (bot.equipment.tier, bot.role), "{:?}", map.mode);
                // Two equipments can make the same bot (the kit of a rusher no role of it wears): its kits are the same.
                let kits = |bot: &BotIdentity| bot_profile(1, 0, bot.role, bot.equipment);
                assert_eq!(kits(&is), kits(bot), "{:?}: {bot:?} is kept as {is:?}", map.mode);
            }
        }
    }

    /// Whatever the match arms its profiles with, and with the owner's kit on and off.
    #[test]
    fn a_bots_identity_is_the_one_the_lobby_gave_in_every_mode() {
        for switches in [KitSwitches::ON, KitSwitches::OFF] {
            let _kit = switches.scope();
            for map in a_map_of_each_mode() {
                every_bot_is_who_the_lobby_made(&MatchRegistry::new("127.0.0.1", 1236), map);
            }
        }
    }

    /// Every choice of the bots' pockets, which the registry makes again from its tuning.
    fn every_pocket_kit() -> Vec<BotPocketKit> {
        let mut kits = Vec::new();
        for store in PocketStore::ALL {
            for smoke in KitSmoke::ALL {
                for frags in KitFrags::ALL {
                    kits.extend(KitMedkit::ALL.map(|medkit| BotPocketKit { store, smoke, frags, medkit }));
                }
            }
        }
        kits
    }

    #[test]
    fn a_bots_identity_is_the_one_the_lobby_gave_whatever_its_pockets() {
        let map = maps::map_mode(crate::v026g::tests::MAP_TDM).expect("a Team Deathmatch map");
        for pockets in every_pocket_kit() {
            every_bot_is_who_the_lobby_made(&MatchRegistry::new("127.0.0.1", 1236).with_bot_pockets(pockets), map);
        }
    }

    /// The bot of a support in `tier`'s kits, and a player's profile of the same kits.
    fn support_and_its_double(tier: BotTier) -> (BotIdentity, MatchProfile) {
        let bot = BotIdentity {
            equipment: BotEquipment::of(tier, RusherKits::default()),
            role: BotRole::Support,
        };
        (bot, bot_profile(1, 0, bot.role, bot.equipment))
    }

    #[test]
    fn a_player_in_a_bots_kit_is_no_bot() {
        let registry = MatchRegistry::new("127.0.0.1", 1236);
        let (low, _) = support_and_its_double(BotTier::Low);
        let (_, player) = support_and_its_double(BotTier::High);
        for map in a_map_of_each_mode() {
            let formed = a_match(&registry, map, Some(player.clone()), &[low]);
            let identities: Vec<_> = formed.places.iter().map(|place| place.bot_identity).collect();
            assert_eq!(identities, [None, Some(low)], "{:?}", map.mode);
        }
    }

    /// These rules on the live game data (`SRP_GAME_DATA`, the server's file), which has Research's maps and the live gear.
    /// Run alone: `SRP_GAME_DATA=<server-game-data.db> cargo test -p match-server --lib
    /// -- --ignored on_the_live_data_a_bots_identity_is_the_one_the_lobby_gave`
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn on_the_live_data_a_bots_identity_is_the_one_the_lobby_gave() {
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
        assert!(a_map_of_each_mode().iter().any(|map| map.mode == GameMode::Research));
        a_bots_identity_is_the_one_the_lobby_gave_in_every_mode();
        a_bots_identity_is_the_one_the_lobby_gave_whatever_its_pockets();
        a_player_in_a_bots_kit_is_no_bot();
    }
}
