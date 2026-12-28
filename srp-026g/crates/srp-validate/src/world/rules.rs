//! The rules section (snapshot_rules.md section 2), read into [`Rules`]:
//! the rules in the order of the mode's config (the timelimit, the respawn
//! rule, the mode's rule, the kd stats), then the blackboard's two flags.
//! Each rule reads its own bytes; the section has no inner lengths.
//!
//! The rules and their fields (the names are the members the notes give,
//! PROVEN in the readers and writers there):
//!
//! - [`Timelimit`] (`timelimit_rule_core` 0x317F30, 13 bytes): u32
//!   `m_state_start_time_ms` (0xFFFFFFFF until the match is ready), u32
//!   `m_current_time_in_ms` (the world's time), u32 `m_players_mask`, u8
//!   `m_current_state`. Read as one [`Phase`]: the inactive rule has no
//!   start, every other state its start (`on_match_ready` 0x317EE0 sets
//!   the state and the start together; nothing returns to inactive).
//! - [`Respawn`] (`player_respawn_rule_core` 0x316F10): a mask of the
//!   places that wait, `m_player_respawn_times[i]` for each (a time is
//!   written only when it is not 0xFFFFFFFF, 0x316D50: so never that),
//!   `m_respawn_random.seed()`, two `m_inside_objects_count` bytes for each
//!   respawn point of the map (open).
//! - The mode's rule ([`ModeRule`]): [`Gather`] (modes 2 and 3,
//!   `gather_victory_items_rule_core` 0x313CA0, `match_time_vi_spawn_rule_
//!   core` 0x3149B0), [`Tdm`] (`tdm_rule_core` 0x316340), [`Research`]
//!   (exe patch 53); a free-for-all has none, but exe patch 142's
//!   [`SpawnHistory`] (40 bytes) in its place, and a mission its own rule's
//!   state (`mission_rule::State`, 371 bytes); a shooting range's tdm rule
//!   has the weapon desk's state before it ([`Range`]: `range_desk::State`,
//!   926 bytes, `shooting-range-desk.md`).
//! - [`KillsDeaths`] for each place (`kd_stats_rule` 0x323870): u16
//!   kills, u16 deaths, bool online.
//! - The blackboard's `team_1_respawn`, `team_2_respawn` (0x323D60).
//!
//! The domains, each read once:
//!
//! - every bool is 0x00 or 0xFF: what the bool writer 0x80FA0 puts
//!   (`online` 0x3238E7, the two flags 0x323D8A / 0x323DB2, mode 3's
//!   `m_match_started` 0x314B80) (PROVEN). 0x01, which the server's tests
//!   wrote until 2026-10-12, is no longer taken;
//! - the timelimit's state is one of the four, with its start as above;
//! - every place mask names the 20 places (the match's, by the rules);
//! - a battery: no carrier (0xFF: the rule writes no carried one,
//!   0x313D84), a container of the two or 0xFF, then (lying) its two
//!   transforms, velocities and `deactivation_time` numbers, its users
//!   places;
//! - mode 3's `m_available_victory_items_count` at most the map's
//!   batteries (LIKELY: the spawner stops there);
//! - a spawn history: each place none, one or two points (never a second
//!   without a first), each under the map's team-2 points (the group it
//!   indexes);
//! - Research: 1 to 3 units, a progress and every mark at most a whole
//!   capture (a mark is the progress or its rest at entry, 0x324350:
//!   research_mode.md; LIKELY), the taking and owning team a team or 2
//!   (nobody), the inside counts their masks' bits.
//!
//! Open: the seeds, the tickets, the shown scores and points (bounded by
//! the map's resources, not in the context), the respawn points' counts,
//! `m_spotted_mask`, the spawn times, and a lying battery's
//! `activation_state`. That is the body's `[+0xE4]`, the dword before
//! `deactivation_time` `[+0xE8]` (0x30162C..0x301644): Bullet's
//! `btCollisionObject::m_activationState1`, whose states are 1 to 5
//! (LIKELY, by the layout). Every game's world has one of them, but the
//! server's own writer of a lying battery (`snapshot::Battery::write`, the
//! scripted client's) puts 0, and it stays as it is in this step: the
//! domain closes when the server's decoders move onto these views.
//!
//! The server's own decoder of this section, for the match's phase and
//! standing, is `snapshot::Rules` (crates/survarium).

use super::{Context, WorldBeyond, Section, battery_records};
use crate::reader::{Reader, Short};
use crate::{
    Finite, MAX_PLAYERS, Part, Place, Places, Reason, Refusal, Team, mode, timelimit, wire_bool,
};

/// `timelimit_rule_core`'s bytes (0x317F30): start, current time, players
/// mask, state.
const TIMELIMIT: usize = 13;
/// A roster place in `kd_stats_rule` (0x323870): kills, deaths, online.
const KILLS_DEATHS: usize = 5;
/// `tdm_rule_core`'s bytes (0x316340): the tickets, two masks.
const TDM: usize = 12;
/// `items_mask` is a u16.
pub(super) const MAX_BATTERIES: usize = 16;
/// Every map has a container for each team.
const CONTAINERS: usize = 2;

/// Where the match is (`m_current_state`), with when the state began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// 0: before the match is ready.
    Inactive,
    /// 1.
    WaitingForPlayers { since_ms: u32 },
    /// 2.
    Countdown { since_ms: u32 },
    /// 3: play.
    InProcess { since_ms: u32 },
}

/// `timelimit_rule_core`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timelimit {
    phase: Phase,
    current_time_ms: u32,
    players: Places,
}

impl Timelimit {
    fn read(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader::new(bytes, 0);
        let start = reader.u32().ok()?;
        let current_time_ms = reader.u32().ok()?;
        let players = Places::new(reader.u32().ok()?)?;
        let state = reader.u8().ok()?;
        let start = (start != u32::MAX).then_some(start);
        let phase = match (state, start) {
            (0, None) => Phase::Inactive,
            (1, Some(since_ms)) => Phase::WaitingForPlayers { since_ms },
            (2, Some(since_ms)) => Phase::Countdown { since_ms },
            (timelimit::IN_PROCESS, Some(since_ms)) => Phase::InProcess { since_ms },
            _ => return None,
        };
        Some(Self {
            phase,
            current_time_ms,
            players,
        })
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// `m_current_time_in_ms`: the world's own time.
    pub fn current_time_ms(&self) -> u32 {
        self.current_time_ms
    }

    /// `m_players_mask`: the places that entered and have not left.
    pub fn players(&self) -> Places {
        self.players
    }
}

/// `player_respawn_rule_core`, its points borrowed from the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Respawn<'a> {
    waiting: Places,
    times: [Option<u32>; MAX_PLAYERS],
    seed: u32,
    points: &'a [[u8; 2]],
}

impl<'a> Respawn<'a> {
    /// The mask, the times and the seed (what comes before the points),
    /// and their length; `None` if they do not read.
    fn read_head(bytes: &[u8]) -> Option<(Self, usize)> {
        let mut reader = Reader::new(bytes, 0);
        let waiting = Places::new(reader.u32().ok()?)?;
        let mut times = [None; MAX_PLAYERS];
        let mut never = false;
        for place in waiting.iter() {
            let time = reader.u32().ok()?;
            never |= time == u32::MAX;
            *times.get_mut(place.index())? = Some(time);
        }
        let seed = reader.u32().ok()?;
        // A waiting place's time is not 0xFFFFFFFF; as no read, so that the
        // section's split is found as before.
        if never {
            return None;
        }
        Some((
            Self {
                waiting,
                times,
                seed,
                points: &[],
            },
            reader.at(),
        ))
    }

    /// The places that wait for a respawn.
    pub fn waiting(&self) -> Places {
        self.waiting
    }

    /// `m_player_respawn_times[place]`: when a waiting place respawns.
    pub fn time_ms(&self, place: Place) -> Option<u32> {
        self.times.get(place.index()).copied().flatten()
    }

    /// `m_respawn_random.seed()`.
    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// Each respawn point's two `m_inside_objects_count` (team 0's points,
    /// then team 1's, then team 2's).
    pub fn points(&self) -> &'a [[u8; 2]] {
        self.points
    }
}

/// Team Deathmatch's rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tdm {
    team_tickets: [u16; 2],
    alive_players: Places,
    active_players: Places,
}

impl Tdm {
    fn read(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader::new(bytes, 0);
        let team_tickets = [reader.u16().ok()?, reader.u16().ok()?];
        let alive = reader.u32().ok()?;
        let active = reader.u32().ok()?;
        Some(Self {
            team_tickets,
            alive_players: Places::new(alive)?,
            active_players: Places::new(active)?,
        })
    }

    /// `m_team_tickets`.
    pub fn team_tickets(&self) -> [u16; 2] {
        self.team_tickets
    }

    /// `m_alive_players_mask`.
    pub fn alive_players(&self) -> Places {
        self.alive_players
    }

    /// `m_active_players_mask`.
    pub fn active_players(&self) -> Places {
        self.active_players
    }
}

/// A team-2 respawn point a place spawned at in a free-for-all, by its
/// index in the map's team-2 group (exe patch 142, ffa.md "Choice"):
/// 0 to 254; 0xFF on the wire is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnPoint(u8);

impl SpawnPoint {
    /// The point of index `index` of the team-2 group, if a byte holds it.
    pub const fn new(index: usize) -> Option<Self> {
        if index < u8::MAX as usize {
            Some(Self(index as u8))
        } else {
            None
        }
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// The points a place last spawned at in a free-for-all, the latest
/// first: none before its first spawn of the match (or after it entered
/// again), at most two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LastSpawns {
    #[default]
    None,
    One(SpawnPoint),
    Two(SpawnPoint, SpawnPoint),
}

impl LastSpawns {
    /// After a spawn at `point`: it, then the latest before it.
    pub const fn after(self, point: SpawnPoint) -> Self {
        match self {
            Self::None => Self::One(point),
            Self::One(last) | Self::Two(last, _) => Self::Two(point, last),
        }
    }

    /// Whether the point of index `index` is one of them.
    pub fn has(self, index: usize) -> bool {
        self.points().any(|point| point.index() == index)
    }

    pub fn points(self) -> impl Iterator<Item = SpawnPoint> {
        let (last, before) = match self {
            Self::None => (None, None),
            Self::One(last) => (Some(last), None),
            Self::Two(last, before) => (Some(last), Some(before)),
        };
        last.into_iter().chain(before)
    }

    /// `[latest, the one before]`, 0xFF for none; a second without a first
    /// is no history.
    fn read(bytes: [u8; 2]) -> Option<Self> {
        match bytes {
            [u8::MAX, u8::MAX] => Some(Self::None),
            [u8::MAX, _] => None,
            [last, u8::MAX] => Some(Self::One(SpawnPoint(last))),
            [last, before] => Some(Self::Two(SpawnPoint(last), SpawnPoint(before))),
        }
    }

    fn bytes(self) -> [u8; 2] {
        match self {
            Self::None => [u8::MAX; 2],
            Self::One(last) => [last.0, u8::MAX],
            Self::Two(last, before) => [last.0, before.0],
        }
    }
}

/// Exe patch 142's spawn history: each place's [`LastSpawns`], two bytes a
/// place for the 20, written in a free-for-all after the respawn rule's own
/// bytes (at `player_respawn_rule_core::serialize`'s end, 0x316FB8; read
/// at its deserialize's, 0x317038). It is the world's, so a late joiner,
/// a resync, a rollback and a replay's seek have it as every game does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnHistory([LastSpawns; MAX_PLAYERS]);

impl SpawnHistory {
    pub const LEN: usize = 2 * MAX_PLAYERS;
    /// A match's start: nobody spawned yet.
    pub const EMPTY: Self = Self([LastSpawns::None; MAX_PLAYERS]);

    /// Its [`SpawnHistory::LEN`] bytes, or `None`.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let (pairs, rest) = bytes.as_chunks::<2>();
        if !rest.is_empty() || pairs.len() != MAX_PLAYERS {
            return None;
        }
        let mut history = Self::EMPTY;
        for (place, &pair) in history.0.iter_mut().zip(pairs) {
            *place = LastSpawns::read(pair)?;
        }
        Some(history)
    }

    pub fn bytes(&self) -> [u8; Self::LEN] {
        let mut out = [u8::MAX; Self::LEN];
        for (pair, place) in out.as_chunks_mut::<2>().0.iter_mut().zip(self.0) {
            *pair = place.bytes();
        }
        out
    }

    pub fn of(&self, place: Place) -> LastSpawns {
        self.0.get(place.index()).copied().unwrap_or_default()
    }

    /// `place` spawned at `point`.
    pub fn spawned(&mut self, place: Place, point: SpawnPoint) {
        if let Some(last) = self.0.get_mut(place.index()) {
            *last = last.after(point);
        }
    }

    /// `place` entered the match: whoever has it starts with none.
    pub fn entered(&mut self, place: Place) {
        if let Some(last) = self.0.get_mut(place.index()) {
            *last = LastSpawns::None;
        }
    }

    /// Every place's points, in place order.
    pub fn points(&self) -> impl Iterator<Item = (Place, SpawnPoint)> + '_ {
        (0..MAX_PLAYERS as u8).filter_map(Place::new).zip(self.0).flat_map(|(place, last)| last.points().map(move |point| (place, point)))
    }
}

/// A research unit (`research_rule::write`): 96 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResearchUnit {
    progress: u32,
    taking: Option<Team>,
    owner: Option<Team>,
    inside: [Places; 2],
    marks: [u32; MAX_PLAYERS],
}

impl ResearchUnit {
    const LEN: usize = 16 + 4 * MAX_PLAYERS;
    const NONE: Self = Self {
        progress: 0,
        taking: None,
        owner: None,
        inside: [Places::EMPTY; 2],
        marks: [0; MAX_PLAYERS],
    };

    /// The capture of `taking`, 0 to [`Research::FULL`].
    pub fn progress(&self) -> u32 {
        self.progress
    }

    /// Whose progress it is (`None`: nobody).
    pub fn taking(&self) -> Option<Team> {
        self.taking
    }

    /// Whose unit it is (`None`: nobody).
    pub fn owner(&self) -> Option<Team> {
        self.owner
    }

    /// Each team's places inside.
    pub fn inside(&self) -> [Places; 2] {
        self.inside
    }

    /// Each place's mark: its share of the capture when it went in.
    pub fn marks(&self) -> &[u32; MAX_PLAYERS] {
        &self.marks
    }
}

/// Research's rule (exe patch 53, `research_rule::write` / `research_rule::read`):
/// two points, two shown scores, the end, the entered places, the unit count, the units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Research {
    points: [u32; 2],
    scores: [u16; 2],
    end_ms: Option<u32>,
    entered: Places,
    units: [ResearchUnit; Research::MAX_UNITS],
    unit_count: usize,
}

impl Research {
    const HEAD: usize = 21;
    /// `RR_MAX_ZONES`.
    const MAX_UNITS: usize = 3;
    /// `RR_FULL`: a unit's whole capture.
    pub const FULL: u32 = 1_000_000_000;

    /// The rule that ends `bytes`: the length its unit count gives, the most
    /// units first. Where it starts, and the rule.
    fn read_back(bytes: &[u8]) -> Option<(usize, Self)> {
        (1..=Self::MAX_UNITS).rev().find_map(|units| {
            let len = ResearchUnit::LEN
                .checked_mul(units)?
                .checked_add(Self::HEAD)?;
            let at = bytes.len().checked_sub(len)?;
            Self::read(bytes.get(at..)?, units).map(|rule| (at, rule))
        })
    }

    /// A rule of `units` units that fills `bytes`, as `research_rule::read` takes it.
    fn read(bytes: &[u8], units: usize) -> Option<Self> {
        let mut reader = Reader::new(bytes, 0);
        let points = [reader.u32().ok()?, reader.u32().ok()?];
        let scores = [reader.u16().ok()?, reader.u16().ok()?];
        let end = reader.u32().ok()?;
        let entered = Places::new(reader.u32().ok()?)?;
        if usize::from(reader.u8().ok()?) != units {
            return None;
        }
        let mut read = [ResearchUnit::NONE; Self::MAX_UNITS];
        for unit in read.iter_mut().take(units) {
            let progress = reader.u32().ok()?;
            let [taking, owner, first, second] = reader.array::<4>().ok()?;
            let inside = [
                Places::new(reader.u32().ok()?)?,
                Places::new(reader.u32().ok()?)?,
            ];
            let mut marks = [0; MAX_PLAYERS];
            for mark in &mut marks {
                *mark = reader.u32().ok()?;
            }
            if progress > Self::FULL
                || marks.iter().any(|&mark| mark > Self::FULL)
                || u32::from(first) != inside[0].count()
                || u32::from(second) != inside[1].count()
            {
                return None;
            }
            *unit = ResearchUnit {
                progress,
                taking: Team::or_neither(taking)?,
                owner: Team::or_neither(owner)?,
                inside,
                marks,
            };
        }
        reader.is_done().then_some(Self {
            points,
            scores,
            end_ms: (end != u32::MAX).then_some(end),
            entered,
            units: read,
            unit_count: units,
        })
    }

    /// Each team's points, millionths.
    pub fn points(&self) -> [u32; 2] {
        self.points
    }

    /// The points shown, whole.
    pub fn scores(&self) -> [u16; 2] {
        self.scores
    }

    /// When the match ends, once a team has the goal.
    pub fn end_ms(&self) -> Option<u32> {
        self.end_ms
    }

    /// The places that entered and have not left.
    pub fn entered(&self) -> Places {
        self.entered
    }

    /// The units, by `cp_id`.
    pub fn units(&self) -> &[ResearchUnit] {
        self.units.get(..self.unit_count).unwrap_or_default()
    }

    /// Every place the rule names: the entered and each unit's inside.
    pub fn places(&self) -> Places {
        let bits = self.units().iter().fold(self.entered.bits(), |bits, unit| {
            bits | unit.inside[0].bits() | unit.inside[1].bits()
        });
        Places::new(bits).unwrap_or_default()
    }
}

/// A container's id in the rule's vector (`victory_items_containers[..].id`
/// of the map; its team is the map's, `MapMode::container_teams`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerId(u8);

impl ContainerId {
    fn new(id: u8) -> Option<Self> {
        (usize::from(id) < CONTAINERS).then_some(Self(id))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// Up to twenty places in their order, as a container or a battery lists
/// its users (`u8 count`, then each `owner.id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceList {
    places: [Place; MAX_PLAYERS],
    len: usize,
}

impl PlaceList {
    fn read(reader: &mut Reader) -> Option<Self> {
        let len = usize::from(reader.u8().ok()?);
        let bytes = reader.take(len).ok()?;
        let mut places = [Place::FIRST; MAX_PLAYERS];
        if len > MAX_PLAYERS {
            return None;
        }
        for (place, byte) in places.iter_mut().zip(bytes) {
            *place = Place::new(*byte)?;
        }
        Some(Self { places, len })
    }

    pub fn as_slice(&self) -> &[Place] {
        self.places.get(..self.len).unwrap_or_default()
    }
}

/// A battery lying in the world (`victory_item_core::serialize` 0x301470).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeBattery {
    spotted_mask: u32,
    last_safe_transform: [Finite; 16],
    transform: [Finite; 16],
    linear_velocity: [Finite; 3],
    angular_velocity: [Finite; 3],
    deactivation_time: Finite,
    activation_state: u32,
    users: PlaceList,
}

impl FreeBattery {
    /// `m_spotted_mask`.
    pub fn spotted_mask(&self) -> u32 {
        self.spotted_mask
    }

    /// `m_last_safe_transform`: a 4x4 matrix, rows.
    pub fn last_safe_transform(&self) -> [Finite; 16] {
        self.last_safe_transform
    }

    /// `m_transform`.
    pub fn transform(&self) -> [Finite; 16] {
        self.transform
    }

    /// Where it lies: `m_transform`'s translation [LIKELY: its floats
    /// 12..15].
    pub fn position(&self) -> [Finite; 3] {
        let [.., x, y, z, _] = self.transform;
        [x, y, z]
    }

    pub fn linear_velocity(&self) -> [Finite; 3] {
        self.linear_velocity
    }

    pub fn angular_velocity(&self) -> [Finite; 3] {
        self.angular_velocity
    }

    pub fn deactivation_time(&self) -> Finite {
        self.deactivation_time
    }

    /// The body's `m_activationState1` [LIKELY], open (the module doc).
    pub fn activation_state(&self) -> u32 {
        self.activation_state
    }

    /// `m_usable_object_users`.
    pub fn users(&self) -> &[Place] {
        self.users.as_slice()
    }
}

/// A battery as the gather rule has it (reader 0x301660).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Battery {
    /// A player has it: the rule writes nothing of it.
    Carried,
    InContainer(ContainerId),
    Free(FreeBattery),
}

/// A team's container (`victory_items_container_core::serialize`
/// 0x31CE40, reader 0x31CEE0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Container {
    users: PlaceList,
    items: [u8; MAX_BATTERIES],
    item_count: usize,
}

impl Container {
    const NONE: Self = Self {
        users: PlaceList {
            places: [Place::FIRST; MAX_PLAYERS],
            len: 0,
        },
        items: [0; MAX_BATTERIES],
        item_count: 0,
    };

    fn read(reader: &mut Reader) -> Option<Self> {
        let users = PlaceList::read(reader)?;
        let count = reader.u32().ok()? as usize;
        let bytes = reader.take(count).ok()?;
        if count > MAX_BATTERIES || bytes.iter().any(|id| usize::from(*id) >= MAX_BATTERIES) {
            return None;
        }
        let mut items = [0; MAX_BATTERIES];
        for (item, byte) in items.iter_mut().zip(bytes) {
            *item = *byte;
        }
        Some(Self {
            users,
            items,
            item_count: count,
        })
    }

    /// The places using it.
    pub fn users(&self) -> &[Place] {
        self.users.as_slice()
    }

    /// `m_victory_items`: the batteries in it, by number (each under 16).
    pub fn items(&self) -> &[u8] {
        self.items.get(..self.item_count).unwrap_or_default()
    }
}

/// Mode 3's own fields (`match_time_vi_spawn_rule_core`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timed {
    available: u32,
    match_start_ms: u32,
    next_spawn_ms: u32,
    spawn_time_ms: u32,
    spawn_variation_ms: u32,
    started: bool,
}

impl Timed {
    /// `m_available_victory_items_count`: the batteries placed so far.
    pub fn available(&self) -> u32 {
        self.available
    }

    /// `m_match_start_time_ms`.
    pub fn match_start_ms(&self) -> u32 {
        self.match_start_ms
    }

    /// `m_next_spawn_time_ms`.
    pub fn next_spawn_ms(&self) -> u32 {
        self.next_spawn_ms
    }

    /// `m_victory_items_spawn_time_ms`.
    pub fn spawn_time_ms(&self) -> u32 {
        self.spawn_time_ms
    }

    /// `m_victory_items_spawn_variation_ms`.
    pub fn spawn_variation_ms(&self) -> u32 {
        self.spawn_variation_ms
    }

    /// `m_match_started`.
    pub fn started(&self) -> bool {
        self.started
    }
}

/// The gather rule of modes 2 and 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gather {
    seed: u32,
    team_points: [u8; 2],
    batteries: [Battery; MAX_BATTERIES],
    battery_count: usize,
    containers: [Container; CONTAINERS],
    timed: Option<Timed>,
}

/// Why bytes are no gather rule: they do not read as one (the split is
/// elsewhere), or they do and a field is out of its domain.
enum GatherFault {
    Shape,
    Domain(Reason),
}

impl From<Short> for GatherFault {
    fn from(_: Short) -> Self {
        GatherFault::Shape
    }
}

impl Gather {
    /// `m_spawner_random.seed()`.
    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// `m_team_points`: the batteries in each team's container.
    pub fn team_points(&self) -> [u8; 2] {
        self.team_points
    }

    /// By battery number: the map's batteries, in mode 3 the ones placed.
    pub fn batteries(&self) -> &[Battery] {
        self.batteries.get(..self.battery_count).unwrap_or_default()
    }

    /// By container id.
    pub fn containers(&self) -> &[Container; CONTAINERS] {
        &self.containers
    }

    /// Mode 3's fields.
    pub fn timed(&self) -> Option<Timed> {
        self.timed
    }

    /// A gather rule that fills `bytes` exactly. `batteries` is how many
    /// the mask covers at most (the mode's count).
    fn read(bytes: &[u8], game_mode: u8, batteries: usize) -> Result<Self, GatherFault> {
        let mut reader = Reader::new(bytes, 0);
        let seed = reader.u32()?;
        let team_points = reader.array::<2>()?;
        let available = if game_mode == mode::TIMED_BATTERIES {
            Some(reader.u32()?)
        } else {
            None
        };
        let count = match available {
            Some(available) => (available as usize).min(batteries),
            None => batteries,
        };
        let mask = reader.u16()?;
        if count > MAX_BATTERIES || crate::high(u32::from(mask), count as u32) != 0 {
            return Err(GatherFault::Shape);
        }
        let mut read = [Battery::Carried; MAX_BATTERIES];
        for (number, battery) in read.iter_mut().take(count).enumerate() {
            if crate::bit(u32::from(mask), number as u32) {
                *battery = read_battery(&mut reader, number)?;
            }
        }
        let mut containers = [Container::NONE; CONTAINERS];
        for container in &mut containers {
            *container = Container::read(&mut reader).ok_or(GatherFault::Shape)?;
        }
        // Mode 3: the four times and `m_match_started`.
        let timed = match available {
            Some(available) => Some((
                available,
                [reader.u32()?, reader.u32()?, reader.u32()?, reader.u32()?],
                reader.u8()?,
            )),
            None => None,
        };
        // The teams have no more points than the containers hold, and the
        // batteries in a container say so of themselves. The containers can
        // hold one more than the points: live mode 3 worlds of five matches
        // that ended on time at 9 to 0 (2026-10-22) have all 10 batteries in
        // the winner's container and points of 9, in every game's world (two
        // vouched for them). Why the tenth is in and not counted was not traced
        // [LIKELY the rule's completion, match.md section 26: once `+0x15C` is
        // set the handler counts no put]. The points are not used to index
        // anything; the batteries and containers are, and they are still
        // checked one by one.
        let held = containers.iter().fold(0usize, |held, container| {
            held.saturating_add(container.items().len())
        });
        let [first, second] = team_points;
        let read_batteries = read.get(..count).unwrap_or_default();
        let consistent = usize::from(first).saturating_add(usize::from(second)) <= held
            && containers.iter().enumerate().all(|(id, container)| {
                container.items().iter().all(|item| {
                    matches!(read_batteries.get(usize::from(*item)),
                        Some(Battery::InContainer(container)) if usize::from(container.get()) == id)
                })
            });
        if !reader.is_done() || !consistent {
            return Err(GatherFault::Shape);
        }
        let timed = match timed {
            Some((available, times, started)) => {
                if available as usize > batteries {
                    return Err(GatherFault::Domain(Reason::Batteries {
                        found: available as usize,
                        map: batteries,
                    }));
                }
                let [
                    match_start_ms,
                    next_spawn_ms,
                    spawn_time_ms,
                    spawn_variation_ms,
                ] = times;
                Some(Timed {
                    available,
                    match_start_ms,
                    next_spawn_ms,
                    spawn_time_ms,
                    spawn_variation_ms,
                    started: wire_bool(started).ok_or(GatherFault::Domain(Reason::RulesField {
                        field: "m_match_started",
                    }))?,
                })
            }
            None => None,
        };
        Ok(Self {
            seed,
            team_points,
            batteries: read,
            battery_count: count,
            containers,
            timed,
        })
    }
}

/// A battery the rule's mask names: not carried, so its carrier byte is
/// 0xFF; in a container, or lying with its transforms and users.
fn read_battery(reader: &mut Reader, number: usize) -> Result<Battery, GatherFault> {
    let spotted_mask = reader.u32()?;
    // No carrier, or the rule would not have written it (0x313D84).
    if reader.u8()? != 0xFF {
        return Err(GatherFault::Shape);
    }
    let container = reader.u8()?;
    if container != 0xFF {
        return ContainerId::new(container)
            .map(Battery::InContainer)
            .ok_or(GatherFault::Shape);
    }
    // Two 4x4 transforms, two velocities, `deactivation_time`.
    let mut floats = [0u32; FREE_FLOATS];
    for float in &mut floats {
        *float = reader.u32()?;
    }
    let activation = reader.u32()?;
    let users = PlaceList::read(reader).ok_or(GatherFault::Shape)?;
    let not_number = GatherFault::Domain(Reason::BatteryNotNumber { battery: number });
    let mut numbers = [Finite::ZERO; FREE_FLOATS];
    for (number_of, bits) in numbers.iter_mut().zip(floats) {
        *number_of =
            Finite::of_bits(bits).ok_or(GatherFault::Domain(Reason::BatteryNotNumber {
                battery: number,
            }))?;
    }
    let (last_safe_transform, rest) = numbers
        .split_first_chunk::<16>()
        .ok_or(GatherFault::Shape)?;
    let (transform, rest) = rest.split_first_chunk::<16>().ok_or(GatherFault::Shape)?;
    let (linear_velocity, rest) = rest.split_first_chunk::<3>().ok_or(GatherFault::Shape)?;
    let (angular_velocity, rest) = rest.split_first_chunk::<3>().ok_or(GatherFault::Shape)?;
    let deactivation_time = *rest.first().ok_or(not_number)?;
    Ok(Battery::Free(FreeBattery {
        spotted_mask,
        last_safe_transform: *last_safe_transform,
        transform: *transform,
        linear_velocity: *linear_velocity,
        angular_velocity: *angular_velocity,
        deactivation_time,
        activation_state: activation,
        users,
    }))
}

/// A lying battery's floats: two 4x4 transforms, two float3 velocities,
/// `deactivation_time`.
const FREE_FLOATS: usize = 16 + 16 + 3 + 3 + 1;

/// The mode's own rule, between the respawn rule and the kd stats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeRule {
    FreezeTag(super::freeze::FreezeTag),
    /// Modes 2 and 3.
    Gather(Gather),
    /// Mode 4.
    Tdm(Tdm),
    /// Mode 5.
    Research(Research),
    /// A free-for-all (mode 8): no rule of its own; exe patch 142's spawn
    /// history follows the respawn rule, then the kd stats.
    FreeForAll(SpawnHistory),
    /// Mode 13: Artifact Hunt's rule, read by its own crate
    /// (`artefact_hunt_rule::Rule::read_back`, the one definition of its
    /// bytes) with the map's parameters.
    ArtefactHunt(artefact_hunt_rule::Rule),
    /// Mode 19: Catch the Artifact's rule after exe patch 142's spawn
    /// history, read by its own crate (`catch_battery_rule::Rule::read_back`,
    /// the one definition of its bytes) with the map's limits.
    CatchTheBattery(CatchTheBattery),
    /// Mode 20: Arms Race's rule after exe patch 142's spawn history, read by its own file
    /// (`arms_race_rule::Rule::read_back`, the one definition of its bytes).
    ArmsRace(ArmsRace),
    /// A shooting range (mode 4 with the desk, `shooting-range-desk.md`): the desk's state after
    /// the respawn rule, then the tdm rule.
    Range(Range),
    /// A mission's rule, read by its own crate (`mission_rule::State`, the one definition of its bytes).
    Mission(mission_rule::State, Option<FreeBattery>),
}

/// A shooting range's rules after the respawn rule: the weapon desk's state
/// (`range_desk::State`, the one definition of its bytes) and the tdm rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    desk: range_desk::State,
    tdm: Tdm,
}

impl Range {
    /// The match's desk builds, each place's choice and the build each place is being sent.
    pub fn desk(&self) -> &range_desk::State {
        &self.desk
    }

    pub fn tdm(&self) -> &Tdm {
        &self.tdm
    }

    /// The desk and the tdm rule from the end of `middle`: where the desk starts, or why not.
    fn read_back(middle: &[u8]) -> Result<(usize, Self), Reason> {
        let tdm_at = middle.len().checked_sub(TDM).ok_or(Reason::NoTdmRule)?;
        let tdm = middle.get(tdm_at..).and_then(Tdm::read).ok_or(Reason::NoTdmRule)?;
        let at = tdm_at.checked_sub(range_desk::State::BYTES).ok_or(Reason::NoRangeDesk)?;
        let desk = middle
            .get(at..tdm_at)
            .and_then(|bytes| bytes.try_into().ok())
            .and_then(range_desk::State::decode)
            .ok_or(Reason::NoRangeDesk)?;
        Ok((at, Self { desk, tdm }))
    }
}

/// A mission's rule from the end of `middle`, in a match of `tables`: where it starts, or why not.
fn mission_rule_back(middle: &[u8], tables: &mission_rule::Tables) -> Result<(usize, mission_rule::State), Reason> {
    let layout = tables.layout();
    let at = middle.len().checked_sub(layout.bytes()).ok_or(Reason::NoMissionRule)?;
    let bytes = middle.get(at..).unwrap_or_default();
    let rule = mission_rule::State::decode(layout, bytes).ok_or(Reason::NoMissionRule)?;
    let places = (0..mission_rule::PLACES).filter_map(mission_rule::Place::new);
    for place in places {
        if rule.life(place).is_some_and(|life| tables.rows(life).is_none()) {
            return Err(Reason::MissionLife { place: usize::from(place.get()) });
        }
        if rule.told(place).is_some_and(|motion| tables.motion(motion).is_none()) {
            return Err(Reason::MissionMotion { place: usize::from(place.get()) });
        }
    }
    for trap in (0..mission_rule::TRAPS).filter_map(mission_rule::TrapRow::new) {
        if rule.laid(trap) && tables.trap(trap).is_none() {
            return Err(Reason::MissionTrap { trap: trap.get() });
        }
    }
    for sound in mission_rule::sounds() {
        if rule.sound(sound).is_some() && tables.sound(sound).is_none() {
            return Err(Reason::MissionSound { sound: sound.get() });
        }
    }
    if rule.view().is_some_and(|(view, _)| !view.fits(tables)) {
        return Err(Reason::MissionShot);
    }
    if rule.thing_lies().is_some_and(|point| tables.point(point).is_none()) {
        return Err(Reason::MissionThing);
    }
    Ok((at, rule))
}

/// What a mission's world holds of the thing that is carried, at the end of `middle`, after the mission's rule: the rule of
/// class 482 writes a byte that says whether the thing lies in the world, its battery's record if so, and the length of
/// the two (u16). Gives what is before it, and the two.
pub fn split_mission_thing(middle: &[u8]) -> Option<(&[u8], &[u8])> {
    let (rest, length) = middle.split_last_chunk::<2>()?;
    let at = rest.len().checked_sub(usize::from(u16::from_le_bytes(*length)))?;
    rest.split_at_checked(at)
}

/// The battery that lies in a mission's world, from what [`split_mission_thing`] gave.
fn lying_thing(thing: &[u8]) -> Result<Option<FreeBattery>, Reason> {
    match thing.split_first() {
        Some((0, [])) => Ok(None),
        Some((1, record)) => {
            let mut reader = Reader::new(record, 0);
            match read_battery(&mut reader, 0) {
                Ok(Battery::Free(battery)) if reader.at() == record.len() => Ok(Some(battery)),
                Err(GatherFault::Domain(reason)) => Err(reason),
                _ => Err(Reason::MissionThingRecord),
            }
        }
        _ => Err(Reason::MissionThingRecord),
    }
}

/// Where the carried thing lies, from what [`split_mission_thing`] gave. None: it is out of the world, or somebody has it.
pub fn mission_thing_position(thing: &[u8]) -> Option<[Finite; 3]> {
    lying_thing(thing).ok().flatten().map(|battery| battery.position())
}

/// Arms Race's rule as a world has it: each place's rung and the outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmsRace {
    history: SpawnHistory,
    rule: crate::arms_race_rule::Rule,
}

impl ArmsRace {
    /// Exe patch 142's spawn history, before the rule.
    pub fn history(&self) -> &SpawnHistory {
        &self.history
    }

    pub fn rule(&self) -> &crate::arms_race_rule::Rule {
        &self.rule
    }

    /// The rule from the end of `middle`: where the spawn history before it starts, or the
    /// rule's refusal.
    fn read_back(middle: &[u8]) -> Result<(usize, Self), Reason> {
        let back = crate::arms_race_rule::Rule::read_back(middle).map_err(|error| Reason::ArmsRaceRule { error })?;
        let at = back.at.checked_sub(SpawnHistory::LEN).ok_or(Reason::NoSpawnHistory)?;
        let history = middle.get(at..back.at).and_then(SpawnHistory::read).ok_or(Reason::NoSpawnHistory)?;
        Ok((at, Self { history, rule: back.rule }))
    }
}

/// Catch the Artifact's rule as a world has it: its artefacts are the
/// rule's own (lying at a position, or carried by a place), as Artifact
/// Hunt's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatchTheBattery {
    history: SpawnHistory,
    rule: catch_battery_rule::Rule,
}

impl CatchTheBattery {
    /// Exe patch 142's spawn history, before the rule.
    pub fn history(&self) -> &SpawnHistory {
        &self.history
    }

    pub fn rule(&self) -> &catch_battery_rule::Rule {
        &self.rule
    }

    /// The rule from the end of `middle`: where the spawn history before it
    /// starts, or the crate's refusal.
    fn read_back(middle: &[u8], limits: catch_battery_rule::Limits) -> Result<(usize, Self), Reason> {
        let back = catch_battery_rule::Rule::read_back(limits, middle)
            .map_err(|error| Reason::CatchTheBatteryRule { error })?;
        let at = back.at.checked_sub(SpawnHistory::LEN).ok_or(Reason::NoSpawnHistory)?;
        let history = middle.get(at..back.at).and_then(SpawnHistory::read).ok_or(Reason::NoSpawnHistory)?;
        Ok((at, Self { history, rule: back.rule }))
    }
}

/// A roster place in `kd_stats_rule`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KillsDeaths {
    kills: u16,
    deaths: u16,
    online: bool,
}

impl KillsDeaths {
    pub fn kills(&self) -> u16 {
        self.kills
    }

    pub fn deaths(&self) -> u16 {
        self.deaths
    }

    pub fn online(&self) -> bool {
        self.online
    }
}

/// The rules section, read into its rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules<'a> {
    timelimit: Timelimit,
    respawn: Respawn<'a>,
    mode_rule: ModeRule,
    kills_deaths: [KillsDeaths; MAX_PLAYERS],
    places: usize,
    team_respawn: [bool; 2],
}

/// The parts of the section found from its two ends: the timelimit, the
/// kd stats, the two flags, and the bytes between.
struct Ends<'a> {
    timelimit: Timelimit,
    kills_deaths: [KillsDeaths; MAX_PLAYERS],
    team_respawn: [bool; 2],
    middle: &'a [u8],
}

impl<'a> Rules<'a> {
    /// The rules of a world of `context`'s match, or why not.
    ///
    /// The section must start with a timelimit rule of the world's time
    /// and end in kd stats and two flags. The respawn rule has two bytes
    /// for each respawn point of the map, and nothing says how many: in
    /// mode 4 the rest is the tdm rule's 12 bytes; in mode 5 Research's 21
    /// plus 96 a unit (its unit count is its byte 20); in a free-for-all
    /// (mode 8) the spawn history's 40; in a mission its rule's 162; in modes 2 and 3 it
    /// is the number with which the gather rule after it reads to the kd
    /// stats exactly (the map's when known, else the smallest that does).
    pub fn read(section: &Section<'a>, context: &Context) -> Result<Self, Refusal> {
        let refuse = |reason| Refusal::new(Part::Rules, section.at, reason);
        let places = context.places;
        let bytes = section.bytes;
        let unread = || {
            refuse(Reason::RulesUnread {
                len: bytes.len(),
                time: context.time,
                places,
            })
        };
        let Ends {
            timelimit,
            kills_deaths,
            team_respawn,
            middle,
        } = Self::ends(bytes, context).ok_or_else(unread)?;
        let head = Respawn::read_head(middle);
        // The respawn rule's points end where the mode's rule starts.
        let respawn_to = |end: usize| {
            let (respawn, head_len) = head?;
            let points = middle.get(head_len..end)?;
            let (points, rest) = points.as_chunks::<2>();
            rest.is_empty().then_some(Respawn { points, ..respawn })
        };
        let (respawn, mode_rule) = match context.game_mode {
            // Version 3's rule or version 4's (FreezeTag::read_back); none read, the respawn
            // rule before a version 4 rule's length and the rule refused.
            mode::FREEZE_TAG => match super::freeze::FreezeTag::read_back(middle) {
                Some((at, rule)) => (
                    respawn_to(at),
                    Some(rule).filter(|rule| rule.fits(places)).map(ModeRule::FreezeTag),
                ),
                None => (
                    middle.len().checked_sub(super::freeze::FreezeTag::LEN).and_then(respawn_to),
                    None,
                ),
            },
            mode::TEAM_DEATHMATCH => match context.kind {
                WorldBeyond::Plain => match middle.len().checked_sub(TDM) {
                    Some(at) => (
                        respawn_to(at),
                        middle.get(at..).and_then(Tdm::read).map(ModeRule::Tdm),
                    ),
                    None => (None, None),
                },
                WorldBeyond::Range => match Range::read_back(middle) {
                    Ok((at, range)) => (respawn_to(at), Some(ModeRule::Range(range))),
                    Err(reason) => return Err(refuse(reason)),
                },
                WorldBeyond::Mission(_) => return Err(refuse(Reason::NoTdmRule)),
            },
            // The match's options say too that it is a mission.
            mode::MISSION => match context.kind {
                WorldBeyond::Mission(tables) => {
                    let (before, thing) = split_mission_thing(middle).ok_or_else(|| refuse(Reason::MissionThingRecord))?;
                    let lying = lying_thing(thing).map_err(refuse)?;
                    let (at, rule) = mission_rule_back(before, tables).map_err(refuse)?;
                    (respawn_to(at), Some(ModeRule::Mission(rule, lying)))
                }
                WorldBeyond::Plain | WorldBeyond::Range => return Err(refuse(Reason::NoMissionRule)),
            },
            mode::RESEARCH => match Research::read_back(middle) {
                Some((at, research)) => (respawn_to(at), Some(ModeRule::Research(research))),
                None => (None, None),
            },
            mode::FREE_FOR_ALL => match middle.len().checked_sub(SpawnHistory::LEN) {
                Some(at) => (
                    respawn_to(at),
                    middle
                        .get(at..)
                        .and_then(SpawnHistory::read)
                        .map(ModeRule::FreeForAll),
                ),
                None => (None, None),
            },
            // Its last field says where it starts, the spawn history before
            // it: what does not read is the rule's own refusal.
            mode::CATCH_THE_BATTERY => {
                // The map's goal and batteries: what the game's own reader
                // takes (patch 270's slot 16).
                let limits = context
                    .catch_the_battery
                    .ok_or_else(|| refuse(Reason::NoCatchTheBatteryLimits))?;
                match CatchTheBattery::read_back(middle, limits) {
                    Ok((at, rule)) => (respawn_to(at), Some(ModeRule::CatchTheBattery(rule))),
                    Err(reason) => return Err(refuse(reason)),
                }
            }
            // Its last field says where it starts, the spawn history before it.
            mode::ARMS_RACE => match ArmsRace::read_back(middle) {
                Ok((at, rule)) => (respawn_to(at), Some(ModeRule::ArmsRace(rule))),
                Err(reason) => return Err(refuse(reason)),
            },
            // Its last byte says where it starts: no other split, so what
            // does not read is the rule's own refusal.
            mode::ARTEFACT_HUNT => {
                let params = context
                    .artefact_hunt
                    .ok_or_else(|| refuse(Reason::NoArtefactHuntParams))?;
                match artefact_hunt_rule::Rule::read_back(params, middle) {
                    Ok((rule, at)) => (respawn_to(at), Some(ModeRule::ArtefactHunt(rule))),
                    Err(error) => return Err(refuse(Reason::ArtefactHuntRule { error })),
                }
            }
            _ => {
                let batteries = battery_records(context);
                let read = |at: usize| {
                    let bytes = middle.get(at..).ok_or(GatherFault::Shape)?;
                    Gather::read(bytes, context.game_mode, batteries).map(|gather| (at, gather))
                };
                // With the map's respawn points known, the gather rule
                // starts after them: one read, not one at every even offset
                // (which is quadratic in the section's length).
                let found = match head {
                    None => Err(GatherFault::Shape),
                    Some((_, head_len)) => match context.respawn_points {
                        Some(points) => points
                            .checked_mul(2)
                            .and_then(|len| len.checked_add(head_len))
                            .ok_or(GatherFault::Shape)
                            .and_then(read),
                        None => (head_len..=middle.len())
                            .step_by(2)
                            .map(read)
                            .find(|found| !matches!(found, Err(GatherFault::Shape)))
                            .unwrap_or(Err(GatherFault::Shape)),
                    },
                };
                match found {
                    Ok((at, gather)) => (respawn_to(at), Some(ModeRule::Gather(gather))),
                    Err(GatherFault::Domain(reason)) => return Err(refuse(reason)),
                    Err(GatherFault::Shape) => (None, None),
                }
            }
        };
        let Some(respawn) = respawn else {
            return Err(refuse(Reason::NoRespawnAndModeRule));
        };
        let mode_rule = mode_rule.ok_or_else(|| {
            refuse(match context.game_mode {
                mode::TEAM_DEATHMATCH => Reason::NoTdmRule,
                mode::RESEARCH => Reason::NoResearchRule,
                mode::FREE_FOR_ALL => Reason::NoSpawnHistory,
                mode::FREEZE_TAG => Reason::NoFreezeTagRule,
                mode::MISSION => Reason::NoMissionRule,
                mode::ARTEFACT_HUNT | mode::CATCH_THE_BATTERY => Reason::NoRespawnAndModeRule,
                _ => Reason::NoGatherRule,
            })
        })?;
        Ok(Self {
            timelimit,
            respawn,
            mode_rule,
            kills_deaths,
            places,
            team_respawn,
        })
    }

    /// The timelimit of the world's time (a state it can have, no player
    /// outside the roster), the kd stats and the two flags at the end; the
    /// bytes between.
    fn ends(bytes: &'a [u8], context: &Context) -> Option<Ends<'a>> {
        let places = context.places;
        if places > MAX_PLAYERS {
            return None;
        }
        let kd_len = KILLS_DEATHS.checked_mul(places)?;
        let flags_at = bytes.len().checked_sub(2)?;
        let kd_at = flags_at.checked_sub(kd_len)?;
        if kd_at < TIMELIMIT + 8 {
            return None;
        }
        let [first, second] = *bytes.get(flags_at..)?.first_chunk::<2>()?;
        let team_respawn = [wire_bool(first)?, wire_bool(second)?];
        let mut kills_deaths = [KillsDeaths::default(); MAX_PLAYERS];
        let (records, _) = bytes.get(kd_at..flags_at)?.as_chunks::<KILLS_DEATHS>();
        for (record, kd) in records.iter().zip(&mut kills_deaths) {
            let [k0, k1, d0, d1, online] = *record;
            *kd = KillsDeaths {
                kills: u16::from_le_bytes([k0, k1]),
                deaths: u16::from_le_bytes([d0, d1]),
                online: wire_bool(online)?,
            };
        }
        let timelimit = Timelimit::read(bytes.get(..TIMELIMIT)?)?;
        if timelimit.current_time_ms != context.time || timelimit.players.past(places).is_some() {
            return None;
        }
        Some(Ends {
            timelimit,
            kills_deaths,
            team_respawn,
            middle: bytes.get(TIMELIMIT..kd_at)?,
        })
    }

    pub fn timelimit(&self) -> Timelimit {
        self.timelimit
    }

    pub fn respawn(&self) -> Respawn<'a> {
        self.respawn
    }

    pub fn mode_rule(&self) -> &ModeRule {
        &self.mode_rule
    }

    /// By roster place.
    pub fn kills_deaths(&self) -> &[KillsDeaths] {
        self.kills_deaths.get(..self.places).unwrap_or_default()
    }

    /// The blackboard's `team_1_respawn`, `team_2_respawn`: whether each
    /// team may still respawn.
    pub fn team_respawn(&self) -> [bool; 2] {
        self.team_respawn
    }
}

/// The rules read ([`Rules::read`]); the map's respawn points, every place
/// and battery they name within the match.
pub fn rules(section: &Section, context: &Context) -> Result<(), Refusal> {
    let refuse = |reason| Err(Refusal::new(Part::Rules, section.at, reason));
    let places = context.places;
    let read = Rules::read(section, context)?;
    let respawn = read.respawn();
    if let Some(map) = context.respawn_points
        && respawn.points().len() != map
    {
        return refuse(Reason::RespawnPoints {
            found: respawn.points().len(),
            map,
        });
    }
    if let Some(place) = respawn.waiting().past(places) {
        return refuse(Reason::RespawnTimePast { place, places });
    }
    match read.mode_rule() {
        ModeRule::FreezeTag(rule) => match freeze_tag_fault(rule, read.timelimit().current_time_ms()) {
            Some(reason) => refuse(reason),
            None => Ok(()),
        },
        ModeRule::Tdm(tdm) => tdm_fault(tdm, places).map_or(Ok(()), refuse),
        // No place past the match's has a desk build chosen or one coming.
        ModeRule::Range(range) => match tdm_fault(range.tdm(), places) {
            Some(reason) => refuse(reason),
            None if !range.desk().untouched_from(u8::try_from(places).unwrap_or(u8::MAX)) => {
                refuse(Reason::NoRangeDesk)
            }
            None => Ok(()),
        },
        // Whom its state names is one of the match's twenty places by its own reading.
        ModeRule::Mission(..) => Ok(()),
        ModeRule::Research(research) => match research.places().past(places) {
            Some(_) => refuse(Reason::ResearchMaskPast { places }),
            None => Ok(()),
        },
        ModeRule::ArtefactHunt(rule) => match artefact_hunt_fault(rule, &read, places) {
            Some(reason) => refuse(reason),
            None => Ok(()),
        },
        ModeRule::Gather(gather) => match gather_fault(gather, context) {
            Some(reason) => refuse(reason),
            None => Ok(()),
        },
        ModeRule::CatchTheBattery(ctb) => match catch_the_battery_fault(ctb, &read, places) {
            Some(reason) => refuse(reason),
            None => spawn_history_fault(ctb.history(), context, section.at),
        },
        ModeRule::ArmsRace(race) => match arms_race_fault(race, &read, places) {
            Some(reason) => refuse(reason),
            None => spawn_history_fault(race.history(), context, section.at),
        },
        ModeRule::FreeForAll(history) => spawn_history_fault(history, context, section.at),
    }
}

/// A tdm rule's masks naming a place past the match's.
fn tdm_fault(tdm: &Tdm, places: usize) -> Option<Reason> {
    (tdm.alive_players().past(places).is_some() || tdm.active_players().past(places).is_some())
        .then_some(Reason::TdmMaskPast { places })
}

/// What in Arms Race's rule its own bytes cannot say against the rest of the rules
/// (`arms-race.md`, "srp-validate"): no place past the match's has climbed, and nobody before
/// play.
fn arms_race_fault(race: &ArmsRace, read: &Rules, places: usize) -> Option<Reason> {
    let rule = race.rule();
    let places = u8::try_from(places).unwrap_or(u8::MAX);
    if !rule.untouched_from(places) {
        return Some(Reason::ArmsRacePast { places: usize::from(places) });
    }
    let playing = matches!(read.timelimit().phase(), Phase::InProcess { .. });
    (!playing && !rule.untouched_from(0)).then_some(Reason::ArmsRaceStage)
}

/// A spawn history naming a point past the map's team-2 group.
fn spawn_history_fault(history: &SpawnHistory, context: &Context, at: usize) -> Result<(), Refusal> {
    let past = context.team_2_points.and_then(|points| {
        history
            .points()
            .find(|(_, point)| point.index() >= points)
            .map(|(place, point)| (place, point, points))
    });
    match past {
        Some((place, point, points)) => Err(Refusal::new(
            Part::Rules,
            at,
            Reason::SpawnPointPast {
                place: place.index(),
                point: point.index(),
                points,
            },
        )),
        None => Ok(()),
    }
}

/// What in Catch the Artifact's rule its own bytes cannot say against the
/// rest of the rules (`catch-the-battery.md`, "Wire"): artefacts in play only
/// in play (the rule's first step in play puts them in); held time only with
/// artefacts in play, none for a place past the match's and none longer than
/// play has lasted; no carrier past the match's places; each lying
/// artefact's clock at the world's time or before it.
fn catch_the_battery_fault(ctb: &CatchTheBattery, read: &Rules, places: usize) -> Option<Reason> {
    use catch_battery_rule::Artefact;
    let rule = ctb.rule();
    let in_play = rule.artefacts();
    let playing = matches!(read.timelimit().phase(), Phase::InProcess { .. });
    if (!in_play.is_empty() && !playing) || (in_play.is_empty() && rule.top().ms() > 0) {
        return Some(Reason::CatchTheBatteryStage);
    }
    if (places..catch_battery_rule::PLACES).any(|place| rule.held(place).ms() > 0) {
        return Some(Reason::CatchTheBatteryHeldPast { places });
    }
    if rule.carriers().any(|by| by.index() >= places) {
        return Some(Reason::CatchTheBatteryCarrierPast { places });
    }
    let now = read.timelimit().current_time_ms();
    let played = match read.timelimit().phase() {
        Phase::InProcess { since_ms } => now.wrapping_sub(since_ms),
        _ => 0,
    };
    if rule.top().ms() > played {
        return Some(Reason::CatchTheBatteryHeld);
    }
    let past = in_play.iter().any(|artefact| match artefact {
        Artefact::Lying { since, .. } => now.wrapping_sub(since.ms()) >= 1 << 31,
        Artefact::Carried { .. } => false,
    });
    past.then_some(Reason::CatchTheBatteryTime)
}

/// What in Freeze Tag's rule its own bytes cannot say against the world's
/// time `now` (the timelimit's): a round's restart part ends after it, by the
/// part's whole length at most (each part is timed from the step that entered
/// it, the world's last at the latest); the match ended at it or before; in
/// play, a team's down-to-one step is at it or before.
fn freeze_tag_fault(rule: &super::freeze::FreezeTag, now: u32) -> Option<Reason> {
    use super::freeze::{Phase, TIMING};
    use crate::Team;
    let now = artefact_hunt_rule::Time::from_ms(now);
    let fits = match rule.phase() {
        Phase::Playing => [Team::First, Team::Second]
            .into_iter()
            .filter_map(|team| rule.last_fighter(team))
            .all(|last| now.since(last.since).is_some()),
        Phase::Restart { restart, .. } => restart
            .until()
            .since(now)
            .is_some_and(|left| left > 0 && left <= restart.length(TIMING).get()),
        Phase::Finished { at, .. } => now.since(at).is_some(),
    };
    (!fits).then_some(Reason::FreezeTagTime)
}

/// What in Artifact Hunt's rule its own bytes cannot say against the rest of
/// the rules (`artefact_hunt.md`, "Wire"): its sides within the match's
/// places; its stage idle exactly while the timelimit is not in play, and in
/// play from the timelimit's start (the native clock's start is the rule's
/// `Start`); the blackboard's two flags, which only the rule sets in this mode:
/// the constructor's true before play, both `Rule::respawns()` in play (the
/// rule's tick sets them, and nothing after it in a step changes whether
/// deaths respawn but an end), and equal once over (a delivery in sudden
/// death ends it with them false).
fn artefact_hunt_fault(
    rule: &artefact_hunt_rule::Rule,
    read: &Rules,
    places: usize,
) -> Option<Reason> {
    let sides = Places::new(rule.sides().all().bits()).unwrap_or_default();
    if sides.past(places).is_some() {
        return Some(Reason::ArtefactHuntSidesPast { places });
    }
    let started = match read.timelimit().phase() {
        Phase::InProcess { since_ms } => Some(since_ms),
        Phase::Inactive | Phase::WaitingForPlayers { .. } | Phase::Countdown { .. } => None,
    };
    let flags = read.team_respawn();
    let flags_fit = match (rule.stage(), started) {
        (artefact_hunt_rule::Stage::Idle, None) => flags == [true; 2],
        (artefact_hunt_rule::Stage::Play(play), Some(start)) if play.start().ms() == start => {
            flags == [rule.respawns(); 2]
        }
        (artefact_hunt_rule::Stage::Over(_), Some(_)) => flags[0] == flags[1],
        _ => return Some(Reason::ArtefactHuntStage),
    };
    (!flags_fit).then_some(Reason::ArtefactHuntFlags { flags })
}

/// Whether the statistics' tail is Artifact Hunt's standing: the rule writes
/// its scores into `m_team_points` and its leader into `m_winner_team` after
/// every transition, at its start and after a load. Before play the scores
/// are 0 and the leader is the start's draw or not yet written (3, or 0xFF
/// before the handler's match init).
pub fn artefact_hunt_standing(rule: &artefact_hunt_rule::Rule, tail: &super::Tail) -> bool {
    use super::Winner;
    let leader = match rule.leader() {
        artefact_hunt_rule::Outcome::Winner(artefact_hunt_rule::Team::Zero) => Winner::Team(Team::First),
        artefact_hunt_rule::Outcome::Winner(artefact_hunt_rule::Team::One) => Winner::Team(Team::Second),
        artefact_hunt_rule::Outcome::Draw => Winner::Draw,
    };
    let score = rule.score().map(u16::from);
    if tail.team_points() != score {
        return false;
    }
    match rule.stage() {
        artefact_hunt_rule::Stage::Idle => {
            matches!(tail.winner_team(), Winner::Draw | Winner::Undecided | Winner::Unset)
        }
        artefact_hunt_rule::Stage::Play(_) | artefact_hunt_rule::Stage::Over(_) => {
            tail.winner_team() == leader
        }
    }
}

/// What in a gather rule names a battery or a place the match does not
/// have.
fn gather_fault(gather: &Gather, context: &Context) -> Option<Reason> {
    let places = context.places;
    let batteries = context.batteries;
    let expected = match gather.timed() {
        Some(timed) => (timed.available() as usize).min(batteries),
        None => batteries,
    };
    if gather.batteries().len() != expected {
        return Some(Reason::Batteries {
            found: gather.batteries().len(),
            map: expected,
        });
    }
    for (container, held) in gather.containers().iter().enumerate() {
        if let Some(user) = held.users().iter().find(|user| user.index() >= places) {
            return Some(Reason::ContainerUserPast {
                container,
                user: user.get(),
                places,
            });
        }
        if let Some(&battery) = held
            .items()
            .iter()
            .find(|item| usize::from(**item) >= batteries)
        {
            return Some(Reason::ContainerBatteryPast {
                container,
                battery,
                batteries,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// A timelimit at 539 650 ms with places 0 and 1 in the match.
    const TIMELIMIT: [u8; 13] = [
        0x08, 0x52, 0x00, 0x00, 0x02, 0x3C, 0x08, 0x00, 0x03, 0x00, 0x00, 0x00, 0x03,
    ];
    const TIME: u32 = 539_650;
    /// No one waiting, a seed, three respawn points.
    const RESPAWN: [u8; 14] = [0, 0, 0, 0, 0x44, 0x33, 0x22, 0x11, 0, 0, 0, 0, 0, 0];
    /// Kills, deaths, online for two places, then the two flags.
    const KD_AND_FLAGS: [u8; 12] = [3, 0, 0, 0, 0xFF, 0, 0, 3, 0, 0xFF, 0xFF, 0xFF];

    fn context(game_mode: u8, respawn_points: Option<usize>) -> Context<'static> {
        Context {
            time: TIME,
            places: 2,
            game_mode,
            batteries: 0,
            respawn_points,
            // Every point of these maps is a team-2 one.
            team_2_points: respawn_points,
            profiles: None,
            artefacts: None,
            objects: None,
            inventory: None,
            dict_ids: None,
            artefact_hunt: None,
            catch_the_battery: None,
            kind: crate::world::WorldBeyond::Plain,
            clips: None,
        }
    }

    /// Research's rule as `research_rule::write` puts it: team 0 owns unit A, team 1
    /// takes unit B with the places of `inside_b`, unit C is nobody's.
    fn research(units: usize, inside_b: u32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(64_400_000u32.to_le_bytes());
        out.extend(37_500_000u32.to_le_bytes());
        out.extend([64, 0, 38, 0]);
        out.extend(u32::MAX.to_le_bytes());
        out.extend(0b11u32.to_le_bytes());
        out.push(units as u8);
        for unit in 0..units {
            let (progress, taking, owner, inside) = match unit {
                0 => (Research::FULL, 0, 0, [0, 0]),
                1 => (500_000_000, 1, 2, [0, inside_b]),
                _ => (0, 2, 2, [0, 0]),
            };
            out.extend(progress.to_le_bytes());
            out.extend([
                taking,
                owner,
                inside[0].count_ones() as u8,
                inside[1].count_ones() as u8,
            ]);
            out.extend(inside[0].to_le_bytes());
            out.extend(inside[1].to_le_bytes());
            out.extend([0; 4 * MAX_PLAYERS]);
        }
        out
    }

    /// What a mission's world holds of a thing that does not lie in it.
    const NO_THING: [u8; 3] = [0, 1, 0];

    fn bytes(rule: &[u8]) -> Vec<u8> {
        [&TIMELIMIT[..], &RESPAWN, rule, &KD_AND_FLAGS].concat()
    }

    fn check(rule: &[u8], game_mode: u8, respawn_points: Option<usize>) -> Result<(), Refusal> {
        let bytes = bytes(rule);
        rules(
            &Section {
                at: 0,
                bytes: &bytes,
            },
            &context(game_mode, respawn_points),
        )
    }

    fn reason(result: Result<(), Refusal>) -> Option<Reason> {
        result.err().map(|refusal| refusal.reason)
    }

    fn point(index: usize) -> SpawnPoint {
        SpawnPoint::new(index).unwrap()
    }

    #[test]
    fn a_free_for_all_has_its_spawn_history_between_the_respawn_points_and_the_kd_stats() {
        let mut history = SpawnHistory::EMPTY;
        let place = |n| Place::new(n).unwrap();
        history.spawned(place(0), point(2));
        history.spawned(place(0), point(0));
        history.spawned(place(1), point(1));
        let block = history.bytes();
        assert_eq!(block[..4], [0, 2, 1, 0xFF]);
        assert!(block[4..].iter().all(|&byte| byte == 0xFF));
        assert_eq!(check(&block, mode::FREE_FOR_ALL, Some(3)), Ok(()));
        assert_eq!(check(&block, mode::FREE_FOR_ALL, None), Ok(()));
        let bytes = bytes(&block);
        let section = Section {
            at: 0,
            bytes: &bytes,
        };
        let read = Rules::read(&section, &context(mode::FREE_FOR_ALL, Some(3))).unwrap();
        assert_eq!(read.mode_rule(), &ModeRule::FreeForAll(history));
        assert_eq!(read.respawn().points(), &[[0, 0]; 3]);
        assert_eq!(read.kills_deaths()[0].kills(), 3);
        // Another count of points than the map's, or half a point.
        let more = [&[0, 0][..], &block].concat();
        assert_eq!(
            reason(check(&more, mode::FREE_FOR_ALL, Some(3))),
            Some(Reason::RespawnPoints { found: 4, map: 3 })
        );
        let half = [&[0][..], &block].concat();
        assert_eq!(
            reason(check(&half, mode::FREE_FOR_ALL, Some(3))),
            Some(Reason::NoRespawnAndModeRule)
        );
        // A world of before the history (its points end at the kd stats),
        // or Team Deathmatch's tdm rule: too short for one.
        assert_eq!(
            reason(check(&[], mode::FREE_FOR_ALL, Some(3))),
            Some(Reason::NoRespawnAndModeRule)
        );
        assert_eq!(
            reason(check(&[97, 0, 100, 0, 3, 0, 0, 0, 3, 0, 0, 0], mode::FREE_FOR_ALL, Some(3))),
            Some(Reason::NoRespawnAndModeRule)
        );
        // A second spawn without a first, or a point past the map's.
        let mut broken = block;
        broken[38] = 0xFF;
        broken[39] = 1;
        assert_eq!(
            reason(check(&broken, mode::FREE_FOR_ALL, Some(3))),
            Some(Reason::NoSpawnHistory)
        );
        let mut past = block;
        past[39] = 3;
        past[38] = 1;
        assert_eq!(
            reason(check(&past, mode::FREE_FOR_ALL, Some(3))),
            Some(Reason::SpawnPointPast {
                place: 19,
                point: 3,
                points: 3
            })
        );
        // The map unknown: no bound.
        assert_eq!(check(&past, mode::FREE_FOR_ALL, None), Ok(()));
        // The history indexes the team-2 group only: a point within all
        // the map's points but past its team-2 ones is refused.
        let mut within = block;
        within[38] = 1;
        within[39] = 0xFF;
        let within = [&TIMELIMIT[..], &RESPAWN, &within, &KD_AND_FLAGS].concat();
        let section = Section {
            at: 0,
            bytes: &within,
        };
        let teams = Context {
            team_2_points: Some(1),
            ..context(mode::FREE_FOR_ALL, Some(3))
        };
        assert_eq!(
            rules(&section, &teams).err().map(|refusal| refusal.reason),
            Some(Reason::SpawnPointPast {
                place: 0,
                point: 2,
                points: 1
            })
        );
        let teams = Context {
            team_2_points: Some(3),
            ..context(mode::FREE_FOR_ALL, Some(3))
        };
        assert_eq!(rules(&section, &teams), Ok(()));
    }

    #[test]
    fn freeze_tag_rounds_are_parsed_in_the_native_rule_envelope() {
        use super::super::freeze::{Body, Condition, FreezeTag, PLAYERS};
        use crate::Team;
        let mut freeze = FreezeTag::EMPTY;
        let mut bodies = [Body::Absent; PLAYERS];
        bodies[0] = Body::Present { team: Team::First, position: [0.0; 3], condition: Condition::Fighting };
        bodies[1] = Body::Present { team: Team::Second, position: [10.0; 3], condition: Condition::Lethal };
        freeze.step(artefact_hunt_rule::Time::from_ms(TIME), &bodies, &[[false; PLAYERS]; PLAYERS], 50);
        let block = freeze.bytes();
        assert_eq!(check(&block, mode::FREEZE_TAG, Some(3)), Ok(()));
        // The round's 3 s from the world's time: a deadline past them, or
        // reached, is no world's.
        for (until, ok) in [(TIME + 3000, true), (TIME + 1, true), (TIME + 3001, false), (TIME, false)] {
            let mut moved = block;
            moved[5..9].copy_from_slice(&until.to_le_bytes());
            assert_eq!(check(&moved, mode::FREEZE_TAG, Some(3)).is_ok(), ok, "{until}");
        }
        let bytes = bytes(&block);
        let read = Rules::read(&Section { at: 0, bytes: &bytes }, &context(mode::FREEZE_TAG, Some(3))).unwrap();
        assert_eq!(read.mode_rule(), &ModeRule::FreezeTag(freeze));
        let mut broken = block;
        broken[2] = 4; // More round wins than a best-of-five permits.
        assert_eq!(reason(check(&broken, mode::FREEZE_TAG, Some(3))), Some(Reason::NoFreezeTagRule));
        // A third participant outside this match's two-place roster.
        bodies[2] = bodies[0];
        freeze = FreezeTag::EMPTY;
        freeze.step(artefact_hunt_rule::Time::from_ms(TIME), &bodies, &[[false; PLAYERS]; PLAYERS], 50);
        assert_eq!(reason(check(&freeze.bytes(), mode::FREEZE_TAG, Some(3))), Some(Reason::NoFreezeTagRule));
    }

    #[test]
    fn a_places_last_spawns_are_the_latest_two_and_start_again_when_it_enters() {
        let place = Place::new(5).unwrap();
        let mut history = SpawnHistory::EMPTY;
        assert_eq!(history.of(place), LastSpawns::None);
        history.spawned(place, point(7));
        assert_eq!(history.of(place), LastSpawns::One(point(7)));
        history.spawned(place, point(3));
        history.spawned(place, point(9));
        assert_eq!(history.of(place), LastSpawns::Two(point(9), point(3)));
        assert!(history.of(place).has(9) && history.of(place).has(3) && !history.of(place).has(7));
        assert_eq!(SpawnHistory::read(&history.bytes()), Some(history));
        history.entered(place);
        assert_eq!(history, SpawnHistory::EMPTY);
        assert_eq!(SpawnHistory::read(&[0xFF; 39]), None);
        assert_eq!(SpawnHistory::read(&[0xFF; 41]), None);
        assert_eq!(SpawnPoint::new(254).map(SpawnPoint::index), Some(254));
        assert_eq!(SpawnPoint::new(255), None);
    }

    /// The proof of the range desk's bytes (`shooting-range-desk.md`): a desk with a build listed
    /// and chosen, as the exe's `respawn.save` writes it (`State::encode`), reads back whole
    /// before the tdm rule in a range match; a range world without it, and the same bytes in
    /// another match (they are no respawn points of its map), are refused.
    #[test]
    fn a_range_world_has_its_desk_before_the_tdm_rule() {
        let build = range_desk::Build {
            gun: range_desk::Item::new(2296).unwrap(),
            scope: range_desk::Item::new(640),
            muzzle: None,
            grip: None,
            second_sight: None,
            parts: range_desk::Parts(0b1),
            round: range_desk::Item::new(7).unwrap(),
        };
        let mut desk = range_desk::State::EMPTY;
        for value in range_desk::Commit::New(build).values() {
            desk.step(range_desk::Place::new(1).unwrap(), value);
        }
        let tdm = [97, 0, 100, 0, 3, 0, 0, 0, 3, 0, 0, 0];
        let initial = bytes(&[&desk.encode()[..], &tdm].concat());
        let section = Section { at: 0, bytes: &initial };
        let range = Context { kind: crate::world::WorldBeyond::Range, ..context(mode::TEAM_DEATHMATCH, Some(3)) };
        let read = Rules::read(&section, &range).unwrap();
        let ModeRule::Range(read_range) = read.mode_rule() else { panic!("no range rule") };
        assert_eq!(read_range.desk(), &desk);
        assert_eq!(read_range.tdm().team_tickets(), [97, 100]);
        assert_eq!(read.respawn().points(), &[[0, 0]; 3]);
        assert_eq!(rules(&section, &range), Ok(()));
        // A target's gun taken into the primary slot leaves the build listed but unchosen.
        desk.picked_primary(range_desk::Place::new(1).unwrap());
        let picked = bytes(&[&desk.encode()[..], &tdm].concat());
        let after = Rules::read(&Section { at: 0, bytes: &picked }, &range).unwrap();
        let ModeRule::Range(after) = after.mode_rule() else { panic!("no range rule after pickup") };
        assert_eq!(after.desk(), &desk);
        assert_eq!(after.desk().count(), 1);
        assert!(after.desk().untouched_from(0));

        let plain = bytes(&tdm);
        assert_eq!(reason(rules(&Section { at: 0, bytes: &plain }, &range)), Some(Reason::NoRangeDesk));
        assert!(rules(&section, &context(mode::TEAM_DEATHMATCH, Some(3))).is_err(), "the desk in another match");
    }

    /// A mission's rule as the exe writes it after the respawn rule (`State::encode`), in the middle
    /// of a command and with a body held dead, reads back whole as the mode's rule and is written
    /// again as it was; a mission's world without it, with another version of it, with Team
    /// Deathmatch's rule after it or with a life, a laid trap, a sound, a motion or a shot that is in no table is refused, and so
    /// are its bytes in any other match.
    #[test]
    fn a_mission_world_has_its_rule_as_the_modes() {
        let place = |n| mission_rule::Place::new(n).unwrap();
        let spawn = |at| mission_rule::Command::Spawn {
            place: place(at),
            life: mission_rule::Life {
                point: mission_rule::PointRow::new(300).unwrap(),
                character: mission_rule::CharacterRow::new(9).unwrap(),
            },
            comes: mission_rule::Comes::Again,
        };
        let tables = |points: usize, characters: usize, traps: usize| {
            let (all_points, all_characters) = ([Default::default(); 301], [Default::default(); 10]);
            let all_traps = [Default::default(); 6];
            let points = &all_points[..points];
            mission_rule::Tables::of(Default::default(), points, &all_characters[..characters], &all_traps[..traps]).unwrap()
        };
        let with_sound = |tables: mission_rule::Tables| tables.with_sounds(&[Default::default()]).unwrap();
        let with_motion = |tables: mission_rule::Tables| tables.with_motions(&[Default::default()]).unwrap();
        let with_shot = |tables: mission_rule::Tables| tables.with_shots(&[Default::default()]).unwrap();
        let a_body = Reason::MissionLife { place: 7 };
        let short_tables = [
            (with_motion(tables(300, 10, 6)), a_body),
            (with_motion(tables(301, 9, 6)), a_body),
            (with_motion(tables(301, 10, 5)), Reason::MissionTrap { trap: 5 }),
            (with_motion(tables(301, 10, 6)), Reason::MissionSound { sound: 0 }),
            (with_sound(tables(301, 10, 6)), Reason::MissionMotion { place: 10 }),
            (with_motion(with_sound(tables(301, 10, 6))), Reason::MissionShot),
        ];
        let whole_tables = with_shot(with_motion(with_sound(tables(301, 10, 6))));
        let of_three_bodies = whole_tables.clone().of_bodies([7, 8, 10].map(place).into_iter().collect());
        let mut rule = mission_rule::State::EMPTY;
        let trap = mission_rule::Command::LayTrap(mission_rule::TrapRow::new(5).unwrap());
        let sound = mission_rule::Command::BeginSound(mission_rule::SoundRow::new(0).unwrap());
        let calm = mission_rule::Command::Calm { place: place(10), calm: Some(mission_rule::CalmPace::Walk) };
        let motion = mission_rule::Command::Motion { place: place(10), motion: mission_rule::MotionRow::new(0) };
        let showing = mission_rule::Showing {
            shot: mission_rule::ShotRow::new(0).unwrap(),
            lasts: mission_rule::Lasts::of_ms(1_000).unwrap(),
            men: Default::default(),
        };
        let shot = mission_rule::Command::Hold(mission_rule::View { shot: Some(showing), ..mission_rule::View::OWN });
        let commands = [spawn(7), spawn(10), trap, sound, calm, motion, shot].into_iter().flat_map(mission_rule::Command::values);
        for value in commands.chain(spawn(8).values().take(2)) {
            rule.step(&of_three_bodies, 0, place(0), value);
        }
        rule.died(place(7));
        let in_a_mission = |rule: &mission_rule::State| bytes(&[&rule.encode()[..], &NO_THING].concat());
        let whole = in_a_mission(&rule);
        let section = Section { at: 0, bytes: &whole };
        let of = |game_mode, kind| Context { kind, ..context(game_mode, Some(3)) };
        let mission = of(mode::MISSION, WorldBeyond::Mission(&whole_tables));
        let read = Rules::read(&section, &mission).unwrap();
        assert_eq!(read.mode_rule(), &ModeRule::Mission(rule, None));
        assert_eq!(read.respawn().points(), &[[0, 0]; 3]);
        assert_eq!(rules(&section, &mission), Ok(()));
        for (short, why) in &short_tables {
            let refused = reason(rules(&section, &of(mode::MISSION, WorldBeyond::Mission(short))));
            assert_eq!(refused, Some(*why));
        }
        let to = mission_rule::ThingTo::Point(mission_rule::PointRow::new(1).unwrap());
        let laid = mission_rule::Command::Thing(mission_rule::Moved { to, turn: false });
        let mut with_a_thing = mission_rule::State::EMPTY;
        for value in laid.values() {
            with_a_thing.step(&tables(2, 1, 0), 0, place(0), value);
        }
        let of_a_thing = in_a_mission(&with_a_thing);
        let [one_point, two_points] = [1, 2].map(|points| tables(points, 1, 0));
        let in_a_match_of = |tables| {
            reason(rules(&Section { at: 0, bytes: &of_a_thing }, &of(mode::MISSION, WorldBeyond::Mission(tables))))
        };
        assert_eq!([&one_point, &two_points].map(in_a_match_of), [Some(Reason::MissionThing), None]);
        // The world of these rules, with nobody in it, is asked for no range's desk.
        let length = u16::try_from(whole.len()).unwrap().to_le_bytes();
        let world = [&[0; 12][..], &length, &whole, &[0; 2]].concat();
        let frame = crate::world::frame(&world, 2).unwrap();
        assert_eq!(crate::world::desk(&frame, &mission), Ok(()));

        // Whoever is in the match: a player needs no life of the rule's, a body one, and the next life of the one
        // at place 8 is still coming.
        let mission = of(mode::MISSION, WorldBeyond::Mission(&of_three_bodies));
        let bodies_of = |mask: u32| {
            let blocks = [1, 0, 0, 0].repeat(mask.count_ones() as usize);
            let world = [&mask.to_le_bytes()[..], &blocks, &[0; 8], &length, &whole, &[0; 2]].concat();
            crate::world::bodies(&crate::world::frame(&world, 20).unwrap(), &mission).map_err(|refusal| refusal.reason)
        };
        assert_eq!([0, 1 << 7, 1 << 7 | 1 << 9].map(bodies_of), [Ok(()); 3]);
        assert_eq!(bodies_of(1 << 7 | 1 << 8), Err(Reason::MissionBody { place: 8 }));

        let tdm = [97, 0, 100, 0, 3, 0, 0, 0, 3, 0, 0, 0];
        let mut no_state = rule.encode();
        no_state[0] = u8::MAX;
        let no_state = bytes(&[&no_state[..], &NO_THING].concat());
        let behind = bytes(&[&rule.encode()[..], &tdm, &NO_THING].concat());
        for not_ours in [bytes(&NO_THING), bytes(&[&tdm[..], &NO_THING].concat()), no_state, behind] {
            let section = Section { at: 0, bytes: &not_ours };
            assert_eq!(reason(rules(&section, &mission)), Some(Reason::NoMissionRule));
        }
        // What lies is a whole battery's record, and the length is the record's.
        for thing in [&[][..], &[1, 1, 0], &[2, 1, 0], &[0, 7, 1, 0], &[0, 2, 0]] {
            let section = bytes(&[&rule.encode()[..], thing].concat());
            assert!(rules(&Section { at: 0, bytes: &section }, &mission).is_err(), "{thing:?}");
        }
        // The mode and the options' kind say it together.
        for (game_mode, kind) in [
            (mode::MISSION, WorldBeyond::Plain),
            (mode::MISSION, WorldBeyond::Range),
            (mode::TEAM_DEATHMATCH, WorldBeyond::Mission(&whole_tables)),
            (mode::TEAM_DEATHMATCH, WorldBeyond::Plain),
        ] {
            assert!(rules(&section, &of(game_mode, kind)).is_err(), "a mission's rule in mode {game_mode}, {kind:?}");
        }
    }

    #[test]
    fn every_field_reads_by_name() {
        let bytes = bytes(&[97, 0, 100, 0, 3, 0, 0, 0, 3, 0, 0, 0]);
        let section = Section {
            at: 0,
            bytes: &bytes,
        };
        let read = Rules::read(&section, &context(mode::TEAM_DEATHMATCH, Some(3))).unwrap();
        let timelimit = read.timelimit();
        assert_eq!(timelimit.phase(), Phase::InProcess { since_ms: 0x5208 });
        assert_eq!(timelimit.current_time_ms(), TIME);
        assert_eq!(timelimit.players().bits(), 0b11);
        assert_eq!(read.respawn().seed(), 0x1122_3344);
        assert_eq!(read.respawn().points(), &[[0, 0]; 3]);
        let ModeRule::Tdm(tdm) = read.mode_rule() else {
            panic!("no tdm rule")
        };
        assert_eq!(tdm.team_tickets(), [97, 100]);
        assert_eq!(tdm.alive_players().bits(), 3);
        let kd = read.kills_deaths();
        assert_eq!(
            (kd[0].kills(), kd[0].deaths(), kd[0].online()),
            (3, 0, true)
        );
        assert_eq!(
            (kd[1].kills(), kd[1].deaths(), kd[1].online()),
            (0, 3, true)
        );
        assert_eq!(read.team_respawn(), [true, true]);
    }

    #[test]
    fn the_bools_and_the_phase_are_held() {
        let tdm = [97, 0, 100, 0, 3, 0, 0, 0, 3, 0, 0, 0];
        assert_eq!(check(&tdm, mode::TEAM_DEATHMATCH, Some(3)), Ok(()));
        let good = bytes(&tdm);
        let last = good.len() - 1;
        // An online of 0x01, a flag of 0x01, a state of 4, the inactive
        // state with a start.
        for (at, value) in [(last - 2, 0x01), (last, 0x01), (12, 4), (12, 0)] {
            let mut bad = good.clone();
            bad[at] = value;
            let refused = rules(
                &Section { at: 0, bytes: &bad },
                &context(mode::TEAM_DEATHMATCH, Some(3)),
            );
            assert!(refused.is_err(), "{at}");
        }
    }

    #[test]
    fn a_research_rule_reads_with_its_units_and_the_respawn_points() {
        for units in 1..=3 {
            let rule = research(units, 0b10);
            assert_eq!(rule.len(), 21 + 96 * units);
            assert_eq!(check(&rule, mode::RESEARCH, Some(3)), Ok(()), "{units}");
        }
        assert_eq!(
            reason(check(&research(3, 0b10), mode::RESEARCH, Some(4))),
            Some(Reason::RespawnPoints { found: 3, map: 4 })
        );
    }

    #[test]
    fn a_wrong_research_rule_is_refused() {
        // A place past the two of the match inside a unit.
        assert_eq!(
            reason(check(&research(3, 0b100), mode::RESEARCH, None)),
            Some(Reason::ResearchMaskPast { places: 2 })
        );
        // A place past the 20: no rule `research_rule::read` takes.
        let past = research(3, 1 << 20);
        assert_eq!(
            reason(check(&past, mode::RESEARCH, None)),
            Some(Reason::NoRespawnAndModeRule)
        );
        // A count that is not the places inside, an owner 3, a progress over
        // a whole capture, a mark over a whole capture.
        for (at, value) in [
            (21 + 96 + 7, 2u8),
            (21 + 5, 3),
            (21 + 3, 0x40),
            (21 + 16 + 3, 0x40),
        ] {
            let mut wrong = research(3, 0b10);
            wrong[at] = value;
            assert_eq!(
                reason(check(&wrong, mode::RESEARCH, None)),
                Some(Reason::NoRespawnAndModeRule),
                "{at}"
            );
        }
        // A byte short of its unit count.
        let mut short = research(3, 0b10);
        short.pop();
        assert!(check(&short, mode::RESEARCH, None).is_err());
    }

    #[test]
    fn a_research_rule_is_no_other_modes_rule() {
        let rule = research(3, 0b10);
        assert_eq!(
            reason(check(&rule, mode::BATTERIES, None)),
            Some(Reason::NoRespawnAndModeRule)
        );
        let tdm = [97, 0, 100, 0, 3, 0, 0, 0, 3, 0, 0, 0];
        assert_eq!(check(&tdm, mode::TEAM_DEATHMATCH, Some(3)), Ok(()));
        assert!(check(&tdm, mode::RESEARCH, None).is_err());
    }

    mod artefact_hunt {
        use super::*;
        use artefact_hunt_rule::{
            BaseDef, Event, Params, Place as HuntPlace, Position, RawParams, RawShape, Rule,
            Spawner, Team as HuntTeam, Time,
        };

        /// 0.46c2's parameters, the goal 1: a delivery ends the match.
        fn params() -> Params {
            let raw = RawParams {
                match_time: 900,
                time_needed_to_continue_match: 90,
                draw_additional_time: 180,
                time_before_new_round: 3,
                round_countdown_time: 5,
                score: 1,
                respawn_time: 15,
                vi_spawn_time: 60,
                vi_spawn_variation: 10,
                vi_not_picked_ttl: 120,
                vi_dropped_ttl: 60,
                drop_lift: 0.13,
                usable_radius: 0.3,
            };
            let shape = |x: f32| RawShape {
                kind: 1,
                position: [x, 0.5, 0.0],
                axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                half: [0.5; 3],
            };
            let (zero, one) = ([shape(-30.0)], [shape(30.0)]);
            let bases = [
                BaseDef { team: 0, position: [-30.0, 0.0, 0.0], shapes: &zero },
                BaseDef { team: 1, position: [30.0, 0.0, 0.0], shapes: &one },
            ];
            Params::parse(&raw, &[Spawner { position: [0.0, 0.0, 0.0] }], &bases).unwrap()
        }

        /// The timelimit's start (TIMELIMIT: in play since 21 000 ms).
        const START: u32 = 0x5208;

        fn t(ms: u32) -> Time {
            Time::from_ms(ms)
        }

        /// Play from the timelimit's start, places 0 and 1 of the two teams.
        fn playing(params: &Params) -> Rule {
            let place = |n| HuntPlace::new(n).unwrap();
            let mut rule = Rule::new(7);
            for event in [
                Event::Entered { place: place(0), team: HuntTeam::Zero, now: t(START - 1000) },
                Event::Entered { place: place(1), team: HuntTeam::One, now: t(START - 1000) },
                Event::Start { now: t(START) },
            ] {
                rule = rule.step(params, event).0;
            }
            rule
        }

        /// Ticks the rule from `from` until `until` says it is done.
        fn ticked(params: &Params, mut rule: Rule, from: u32, until: impl Fn(&Rule) -> bool) -> (Rule, u32) {
            let mut now = from;
            while !until(&rule) {
                now += 50;
                assert!(now < START + 1_000_000, "the rule never got there");
                rule = rule.step(params, Event::Tick { now: t(now) }).0;
            }
            (rule, now)
        }

        /// A delivery by place 0: the match over, team 0 its winner.
        fn over(params: &Params) -> Rule {
            let place = HuntPlace::new(0).unwrap();
            let (rule, now) = ticked(params, playing(params), START, |rule| {
                matches!(rule.artefact(params), artefact_hunt_rule::ArtefactView::Lying { .. })
            });
            let rule = rule.step(params, Event::Take { place, now: t(now) }).0;
            let ground = Position::from_metres([-30.0, 0.0, 0.0]).unwrap();
            let rule = rule.step(params, Event::Deliver { place, now: t(now), ground }).0;
            ticked(params, rule, now, |rule| rule.result().is_some()).0
        }

        fn bytes_of(rule: &Rule) -> Vec<u8> {
            let mut out = [0; artefact_hunt_rule::MAX_BYTES];
            let len = rule.write(&mut out).unwrap();
            out[..len].to_vec()
        }

        /// The section with `rule` and the two flags `flags`.
        fn section(rule: &[u8], flags: [u8; 2]) -> Vec<u8> {
            let mut bytes = bytes(rule);
            let at = bytes.len() - 2;
            bytes[at..].copy_from_slice(&flags);
            bytes
        }

        fn checked(section: &[u8], params: Option<&Params>) -> Result<(), Refusal> {
            let context = Context {
            catch_the_battery: None,
            kind: crate::world::WorldBeyond::Plain,
                artefact_hunt: params,
                ..context(mode::ARTEFACT_HUNT, Some(3))
            };
            rules(&Section { at: 0, bytes: section }, &context)
        }

        #[test]
        fn its_rule_reads_through_its_crate_with_the_maps_parameters() {
            let params = params();
            for rule in [playing(&params), over(&params)] {
                let section = section(&bytes_of(&rule), [0xFF; 2]);
                assert_eq!(checked(&section, Some(&params)), Ok(()));
                let read = Rules::read(&Section { at: 0, bytes: &section }, &context(mode::ARTEFACT_HUNT, Some(3)));
                assert_eq!(read.map(|_| ()).unwrap_err().reason, Reason::NoArtefactHuntParams);
                let context = Context { artefact_hunt: Some(&params), ..context(mode::ARTEFACT_HUNT, Some(3)) };
                let read = Rules::read(&Section { at: 0, bytes: &section }, &context).unwrap();
                assert_eq!(read.mode_rule(), &ModeRule::ArtefactHunt(rule));
                assert_eq!(read.respawn().points().len(), 3);
            }
            assert_eq!(over(&params).score(), [1, 0]);
        }

        #[test]
        fn a_wrong_rule_is_refused_by_its_crate() {
            let params = params();
            let good = bytes_of(&playing(&params));
            // The stage byte (after the seed, the scores, the round starts, the sides).
            let mut stage = good.clone();
            stage[18] = 3;
            assert!(matches!(
                reason(checked(&section(&stage, [0xFF; 2]), Some(&params))),
                Some(Reason::ArtefactHuntRule { .. })
            ));
            // A size that is not the bytes before it.
            let mut size = good.clone();
            *size.last_mut().unwrap() += 1;
            assert!(checked(&section(&size, [0xFF; 2]), Some(&params)).is_err());
            // A score past the goal.
            let mut score = bytes_of(&over(&params));
            score[4] = 2;
            assert!(matches!(
                reason(checked(&section(&score, [0xFF; 2]), Some(&params))),
                Some(Reason::ArtefactHuntRule { error: artefact_hunt_rule::WireError::Score })
            ));
            // More round starts than the points could have begun.
            let mut rounds = bytes_of(&over(&params));
            rounds[6] = 9;
            assert!(matches!(
                reason(checked(&section(&rounds, [0xFF; 2]), Some(&params))),
                Some(Reason::ArtefactHuntRule { error: artefact_hunt_rule::WireError::RoundStarts })
            ));
            // Any bytes, any length: refused, never a panic.
            for len in 0..=good.len() + 3 {
                for fill in [0x00, 0x01, 0x7F, 0xFF] {
                    let mut noise = std::vec![fill; len];
                    if let Some(last) = noise.last_mut() {
                        *last = (len.saturating_sub(1)) as u8;
                    }
                    let _ = checked(&section(&noise, [0xFF; 2]), Some(&params));
                }
            }
        }

        #[test]
        fn its_stage_is_the_timelimits_and_its_sides_the_matchs() {
            let params = params();
            // Idle while the timelimit is in play: the rule missed its start.
            let idle = bytes_of(&Rule::new(7));
            assert_eq!(
                reason(checked(&section(&idle, [0xFF; 2]), Some(&params))),
                Some(Reason::ArtefactHuntStage)
            );
            // Idle before play.
            let mut waiting = section(&idle, [0xFF; 2]);
            waiting[12] = 2;
            assert_eq!(checked(&waiting, Some(&params)), Ok(()));
            // In play from another time than the timelimit's start.
            let mut late = Rule::new(7);
            late = late.step(&params, Event::Start { now: t(START + 50) }).0;
            assert_eq!(
                reason(checked(&section(&bytes_of(&late), [0xFF; 2]), Some(&params))),
                Some(Reason::ArtefactHuntStage)
            );
            // A side past the match's two places.
            let far = HuntPlace::new(5).unwrap();
            let wide = playing(&params).step(&params, Event::Entered { place: far, team: HuntTeam::One, now: t(START + 50) }).0;
            assert_eq!(
                reason(checked(&section(&bytes_of(&wide), [0xFF; 2]), Some(&params))),
                Some(Reason::ArtefactHuntSidesPast { places: 2 })
            );
        }

        #[test]
        fn the_respawn_flags_are_the_rules() {
            let params = params();
            let play = bytes_of(&playing(&params));
            // In regular play both may respawn; one or both cleared is no
            // world of this mode.
            for flags in [[0x00, 0xFF], [0xFF, 0x00], [0x00, 0x00]] {
                assert_eq!(
                    reason(checked(&section(&play, flags), Some(&params))),
                    Some(Reason::ArtefactHuntFlags { flags: flags.map(|flag| flag == 0xFF) })
                );
            }
            // Over: as the last tick of play left them, the two alike.
            let over = bytes_of(&over(&params));
            for flags in [[0xFF; 2], [0x00; 2]] {
                assert_eq!(checked(&section(&over, flags), Some(&params)), Ok(()));
            }
            assert!(checked(&section(&over, [0x00, 0xFF]), Some(&params)).is_err());
        }

        #[test]
        fn the_statistics_standing_is_the_rules() {
            let params = params();
            let tail = |points: [u16; 2], winner: u8| {
                let winner = match winner {
                    0 => super::super::super::Winner::Team(Team::First),
                    2 => super::super::super::Winner::Draw,
                    3 => super::super::super::Winner::Undecided,
                    _ => super::super::super::Winner::Unset,
                };
                super::super::super::Tail::of(points, winner)
            };
            let over = over(&params);
            assert!(artefact_hunt_standing(&over, &tail([1, 0], 0)));
            assert!(!artefact_hunt_standing(&over, &tail([1, 0], 2)));
            assert!(!artefact_hunt_standing(&over, &tail([0, 0], 0)));
            let play = playing(&params);
            assert!(artefact_hunt_standing(&play, &tail([0, 0], 2)));
            assert!(!artefact_hunt_standing(&play, &tail([0, 0], 3)));
            // Before play the rule has written nothing yet, or the draw.
            let idle = Rule::new(7);
            for winner in [2, 3, 0xFF] {
                assert!(artefact_hunt_standing(&idle, &tail([0, 0], winner)));
            }
            assert!(!artefact_hunt_standing(&idle, &tail([0, 0], 0)));
        }
    }

    /// Mode 19, Catch the Artifact: its rule after the spawn history, read
    /// through its crate with the map's limits.
    mod catch_the_artifact {
        use super::*;
        use catch_battery_rule::{Artefact, Event, Params, Place as CtbPlace, Play, RawItem, RawParams, Rule, Tick, Time};

        fn params() -> Params {
            let raw = RawParams { seconds_to_win: 120, victory_items_count: 3, players_per_battery: 6, return_after_s: 60 };
            let places = [[0.0, 0.5, 0.0], [100.0, 0.5, 0.0], [0.0, 0.5, 100.0]];
            Params::new(raw, RawItem { usable_radius: 0.3, drop_lift: 0.13 }, &places).unwrap()
        }

        /// The timelimit's start (TIMELIMIT: in play since 21 000 ms).
        const START: u32 = 0x5208;

        /// Play's first step with seven places wanting two artefacts, then `carrier` takes artefact 0 and
        /// holds it 10 s.
        fn playing(carrier: u8) -> Rule {
            let params = params();
            let mut rule = Rule::NEW;
            let tick = |now: u32| {
                Event::Tick(Tick {
                    now: Time::from_ms(now),
                    dt: 50,
                    play: Play::Playing,
                    players: 7,
                    seed: 7,
                    living: [None; catch_battery_rule::PLACES],
                    fallen: [None; catch_battery_rule::PLACES],
                })
            };
            rule.step(&params, tick(START + 50));
            rule.step(&params, Event::Take { place: CtbPlace::new(carrier).unwrap(), artefact: 0 });
            let mut living = [None; catch_battery_rule::PLACES];
            living[usize::from(carrier)] = catch_battery_rule::Position::from_metres([5.0, 0.0, 5.0]);
            for step in 1..=200 {
                let Event::Tick(mut held) = tick(START + 50 + 50 * step) else { unreachable!() };
                held.living = living;
                rule.step(&params, Event::Tick(held));
            }
            rule
        }

        /// The rule's bytes, `m_size` last.
        fn bytes_of(rule: &Rule) -> Vec<u8> {
            let mut out = Vec::new();
            rule.fields(&mut |field| match field.value {
                catch_battery_rule::Value::U8(v) => out.push(v),
                catch_battery_rule::Value::U16(v) => out.extend(v.to_le_bytes()),
                catch_battery_rule::Value::U32(v) => out.extend(v.to_le_bytes()),
            });
            let size = out.len() as u16;
            out.extend(size.to_le_bytes());
            out
        }

        fn checked(rule: &[u8]) -> Result<(), Refusal> {
            let section = [&SpawnHistory::EMPTY.bytes()[..], rule].concat();
            let bytes = bytes(&section);
            let context = Context { catch_the_battery: Some(params().limits()), ..context(mode::CATCH_THE_BATTERY, Some(3)) };
            rules(&Section { at: 0, bytes: &bytes }, &context)
        }

        #[test]
        fn its_rule_reads_through_its_crate_after_the_spawn_history() {
            let rule = playing(1);
            assert_eq!(rule.artefact(0), Some(Artefact::Carried { by: CtbPlace::new(1).unwrap() }));
            assert_eq!(rule.held(1).ms(), 10_000);
            let section = [&SpawnHistory::EMPTY.bytes()[..], &bytes_of(&rule)].concat();
            let bytes = bytes(&section);
            let limited = Context { catch_the_battery: Some(params().limits()), ..context(mode::CATCH_THE_BATTERY, Some(3)) };
            let read = Rules::read(&Section { at: 0, bytes: &bytes }, &limited).unwrap();
            let ModeRule::CatchTheBattery(read) = read.mode_rule() else { panic!("not mode 19's rule") };
            assert_eq!(read.rule(), &rule);
            assert_eq!(checked(&bytes_of(&rule)), Ok(()));
            let without = Rules::read(&Section { at: 0, bytes: &bytes }, &context(mode::CATCH_THE_BATTERY, Some(3)));
            assert_eq!(without.map(|_| ()).unwrap_err().reason, Reason::NoCatchTheBatteryLimits);
        }

        #[test]
        fn a_wrong_rule_is_refused() {
            // A carrier past the match's two places (the first artefact's carrier byte).
            let mut past = bytes_of(&playing(1));
            past[2] = 5;
            assert_eq!(reason(checked(&past)), Some(Reason::CatchTheBatteryCarrierPast { places: 2 }));
            // An artefact's kind neither lying nor carried (the first artefact's kind byte).
            let mut kind = bytes_of(&playing(1));
            kind[1] = 2;
            assert!(matches!(
                reason(checked(&kind)),
                Some(Reason::CatchTheBatteryRule { error: catch_battery_rule::WireError::Kind })
            ));
            // A lying artefact's clock past the world's time (the second artefact lies: its since).
            let mut late = bytes_of(&playing(1));
            let since = 1 + 2 + 1 + 12;
            late[since..since + 4].copy_from_slice(&(TIME + 1000).to_le_bytes());
            assert_eq!(reason(checked(&late)), Some(Reason::CatchTheBatteryTime));
            // Any bytes, any length: refused, never a panic.
            let good = bytes_of(&playing(1));
            for len in 0..=good.len() + 3 {
                for fill in [0x00, 0x01, 0x7F, 0xFF] {
                    let mut noise = std::vec![fill; len];
                    if let Some(last) = noise.last_mut() {
                        *last = (len.saturating_sub(1)) as u8;
                    }
                    let _ = checked(&noise);
                }
            }
        }
    }
}
