//! A match recording ([`super::record`]) made into a `.sur` replay
//! ([`super::sur`]): by `srp-recording-to-sur`, and by the server itself for
//! the lobby's "Watch replay" ([`super::replay`], on a thread of its own,
//! from the file as it is read: [`convert_file`]).
//!
//! What goes where:
//! - the options (chunk 1): the stream of a 0xE4 the server sent, without
//!   its first byte, from the place that got the largest roster; and the
//!   places added after it, for which no game came to get one (a new bot's),
//!   by the message that prepared them in the match's games;
//! - the events (chunk 2): what the server relayed to the players (0xEB,
//!   0xEC, 0xED, 0xEE, 0xF3, 0xE9, 0xEA), every message of every place put
//!   together, a copy of an event dropped. Its tick byte is read against the
//!   match clock the recording's own times give, at the time the server sent
//!   the event: the first copy of the same message to any place (a copy to a
//!   place whose link is backed up goes out seconds later, and a tick byte
//!   read more than 6.35 s from its own time is read as another tick); an
//!   event the clock still puts in the future is dropped;
//! - the key frames (chunk 3): the worlds the clients uploaded (0xE0
//!   chunks), the same upload of several clients as one when they agree,
//!   thinned to what the client can hold. Only a world the match server
//!   took as the match's ([`record::AcceptedWorld`]), the first one as the
//!   server handed it out; in a recording from before those records, only
//!   an upload that passes the server's world check against the recording's
//!   own roster ([`WorldsFrom`]). Every
//!   watcher's game loads its key frames with no check of its own: an
//!   upload the server ignored or refused (one sent unasked, of a forged
//!   time) is never one;
//! - the config (chunk 4): given by the caller.
//!
//! Every choice is listed in [`Report`].

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use survarium::v026g::arms_race;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::item_params::item_params;
use survarium::v026g::lzma2;
use survarium::v026g::maps;
use survarium::v026g::match_msgs::late_join;
use survarium::v026g::match_msgs::snapshot;
use survarium::v026g::match_msgs::static_info;
use survarium::v026g::match_msgs::upload::{Chunk, Pushed, Reassembler};
use survarium::v026g::match_msgs::{mask_bytes, tick_time};
use survarium::v026g::twist::Played;
use udp_transport::table::{Direction, Table};
use udp_transport::wire;

use super::record::{
    self, ACCEPTED_INPUT, ACCEPTED_PROFILE, ACCEPTED_WORLD, AcceptedWorld, IN, NOTE, OUT, Record,
    RecordRef,
};
use super::sur::{
    self, Coding, Event, InputValue, KeyFrame, MAX_KEY_FRAMES, MAX_PLAYERS, Parts, Writer,
};
use super::world_validation::{self, Roster};

/// An event the clock puts this far ahead of the recording is dropped: the
/// server itself refuses inputs more than 2.5 s ahead.
const FUTURE_SLACK_MS: u32 = 1_000;
/// A copy of a relay is a sign that its place's link is backed up when no
/// other place got the same message (id and payload) within `BEHIND_MS`
/// before it (or `NEAR_AFTER_MS` after), but another place got it within
/// `LOOKBACK_MS` before. The server sends an event to every other place at
/// once, so on sound links the copies of one event are a few hundred ms
/// apart (a resend: under 1.1 s in every sample). The same bytes come back
/// 12.8 s later at the earliest; a copy that meets them then is read as
/// that later event, which has the same value: a copy of it.
const BEHIND_MS: u32 = 2_000;
const NEAR_AFTER_MS: u32 = 1_000;
const LOOKBACK_MS: u32 = 60_000;
/// Every copy a place gets this long before or after a sign that its link
/// is backed up is dropped: the copies of a backlog more than 6 s old are
/// read as other ticks, and match nothing in the window. The other places
/// got the same events on time.
const LAG_HOLD_MS: u32 = 15_000;
/// Bit 31 of a relayed actions mask is a flag the client splits off before
/// the input goes to the world (0xEB/0xEC 0x318479, 0xED/0xEE 0x27C501);
/// the replay passes the record's u64 as it is with the flag 0 (0x1EE2A1),
/// so left in, the bit would be an action.
const INPUT_FLAG: u32 = 1 << 31;
/// The least gap between two key frames, unless the caller gives one.
const DEFAULT_KEY_FRAME_EVERY_MS: u32 = 10_000;
/// The world kept for a late joiner is the first one this long after its
/// entry: the item must be later than the entry's tick.
const LATE_JOINER_WORLD_AFTER_MS: u32 = 300;
/// How long before its entry a late joiner's install is looked for when
/// no 0xE4 with its place was seen.
const INSTALL_WINDOW_MS: u32 = 60_000;
/// A late joiner's install is looked for from this long before the first
/// 0xE4 that had its place, the one that prepared it in the other games or
/// one with its roster (the recording's clock less the offset).
const OFFER_SLACK_MS: u32 = 1_000;
/// A world is the one before it with zero bytes put in front when, past
/// those bytes, at least this many bytes (or the whole of the world before)
/// agree with the world before, and more than without them.
const MIN_SHIFTED_PREFIX: usize = 8;

/// What the caller chooses.
#[derive(Clone, Debug)]
pub struct Settings {
    pub coding: Coding,
    /// The least gap between two key frames; larger if 128 would not do.
    pub key_frame_every_ms: u32,
    /// Key frames at these times are left out (for finding what the
    /// client chokes on).
    pub drop_key_frames: Vec<u32>,
    /// Only these key frames (and the first): for a replay that must reach
    /// one world without loading the worlds before it (a crash repro).
    pub keep_key_frames: Option<Vec<u32>>,
    /// Only the first world as a key frame (the replay is never put
    /// right).
    pub first_key_frame_only: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            coding: Coding::Packed,
            key_frame_every_ms: DEFAULT_KEY_FRAME_EVERY_MS,
            drop_key_frames: Vec::new(),
            keep_key_frames: None,
            first_key_frame_only: false,
        }
    }
}

/// What the conversion found and chose.
#[derive(Debug, Default)]
pub struct Report {
    pub match_id: String,
    pub map: String,
    pub mode: u64,
    pub places: usize,
    /// Recording ms less match ms.
    pub clock_offset_ms: i64,
    pub datagrams_out: usize,
    pub datagrams_in: usize,
    pub unparsed: usize,
    /// What the transport parser said, by direction, for those.
    pub unparsed_why: BTreeMap<String, usize>,
    pub inputs: usize,
    pub input_copies: usize,
    pub input_conflicts: usize,
    pub dropped_future: usize,
    /// Relay copies dropped because their place's link was backed up, by
    /// place; and the messages none of whose copies was kept.
    pub lagging_copies: BTreeMap<u8, usize>,
    pub messages_lost: usize,
    /// Inputs whose actions mask had the flag bit (cleared).
    pub flagged_inputs: usize,
    /// The match let players in late: the masks of 0xED/0xEE are of 20.
    pub growing_roster: bool,
    pub profiles: usize,
    pub entered: usize,
    pub left: usize,
    pub roster: u8,
    /// Places that entered beyond the roster the first 0xE4 had.
    pub late_joiners: usize,
    /// `(place, world time, objects)` of each late place with grenades or
    /// traps: how many its kits have (one game object each) and the first
    /// world that has them.
    pub installs: Vec<(u8, u32, usize)>,
    /// Late places whose install was not found in the worlds, or not for
    /// sure: the key frames from their first 0xE4 to their entry are left
    /// out.
    pub installs_unsure: Vec<u8>,
    /// Installs whose world is exactly the one before with zero bytes in
    /// front; each agrees with the count of its place(s).
    pub installs_exact: usize,
    /// Key frames left out because a joiner's install was not found.
    pub dropped_unsure_key_frames: usize,
    /// Key frames given zero bytes for joiners not installed yet.
    pub padded_key_frames: usize,
    pub worlds_complete: usize,
    pub world_times: usize,
    pub worlds_disagreeing: usize,
    /// Where the key frames' worlds come from.
    pub worlds_from: WorldsSource,
    /// Complete uploads no key frame is made of: not a world the server
    /// took, or (an older recording) refused by the world check.
    pub worlds_untaken: usize,
    /// The first [`MAX_REFUSALS`] uploads the world check refused: their
    /// time and why.
    pub refusals: Vec<(u32, String)>,
    pub first_world_ms: Option<u32>,
    pub start_ms: u32,
    pub end_ms: u32,
    pub key_frames: Vec<u32>,
    /// The size of each key frame's parts: players, bullets, statistics,
    /// objects, physics, rules, effects (`None`: the world did not walk).
    pub key_frame_parts: Vec<(u32, Option<[usize; 7]>)>,
    /// `(time, 'E' entered / 'L' left, place)`.
    pub roster_events: Vec<(u32, char, u8)>,
    /// Inputs in each minute of the match.
    pub inputs_per_minute: Vec<usize>,
    pub body_bytes: usize,
    pub decoded_bytes: usize,
    pub notes: Vec<String>,
}

/// Where a replay's key frames come from ([`WorldsFrom`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorldsSource {
    /// The worlds the server took as the match's.
    #[default]
    Accepted,
    /// A recording from before those records: the uploads that pass the
    /// world check against its own roster.
    Checked,
}

/// The refusals a [`Report`] lists; the others are counted.
pub const MAX_REFUSALS: usize = 8;

/// Why a recording cannot be converted.
#[derive(Debug)]
pub enum ConvertError {
    /// The recording file could not be read ([`convert_file`]).
    Read(std::io::Error),
    NoHeader,
    NoOptions,
    NoWorlds,
    Sur(sur::SurError),
    /// The file made fails its own check: a bug.
    Verify(String),
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(f, "the recording: {error}"),
            Self::NoHeader => write!(f, "no header note"),
            Self::NoOptions => write!(f, "no 0xE4 (static info) in the recording"),
            Self::NoWorlds => write!(
                f,
                "no uploaded world in the recording the match server took (or, in an older \
                 recording, that passes its world check)"
            ),
            Self::Sur(error) => write!(f, "{error}"),
            Self::Verify(why) => write!(f, "the file made does not check out: {why}"),
        }
    }
}

impl std::error::Error for ConvertError {}

impl From<sur::SurError> for ConvertError {
    fn from(error: sur::SurError) -> Self {
        Self::Sur(error)
    }
}

/// The name of the recording's mode config under `gameplay/game_modes/`
/// (`level_01_day_2.options`): the `maps_dict` row of its map id, while the
/// game data has that map's project. A map whose project was left out of the
/// players' base (`release/content.tsv`'s drop rows) has none: a game could
/// not load its replay. One retired with its files kept
/// (`maps::MapMode::retired`) has its own: the games load it.
pub fn config_name(records: &[Record]) -> Option<String> {
    let id = maps::MapId::new(u16::try_from(header(records)?.get("map_id")?.as_u64()?).ok()?);
    maps::MatchMap::recorded(id).map(|map| map.map().config.to_string())
}

/// The mode config `name` ([`config_name`]) of the game data: the file the
/// map's row was made of (`maps::derive`), so a known map has it.
pub fn config(name: &str) -> Option<&'static [u8]> {
    survarium::v026g::game_data::shared().file(&format!("{}{name}", maps::GAME_MODES_DIR))
}

/// A replay of `map` with nobody in it, `length_ms` long: the world the
/// game builds fresh from the options and the mode's config, no key frame,
/// no event (`srp-map-sur`, for captures that start straight in a map:
/// `scripts/capture`). One roster place, which never enters.
pub fn of_map(map: maps::MatchMap, length_ms: u32) -> Result<Vec<u8>, String> {
    let config = config(map.map().config)
        .ok_or_else(|| format!("the game data has no mode config {}", map.map().config))?;
    let mut nobody = static_info::MatchProfile {
        team: match map.mode().sides() {
            maps::Sides::Own => maps::free_for_all_team(0),
            maps::Sides::Teams => 0,
        },
        name: "capture".into(),
        clan_tag: String::new(),
        protection: static_info::NO_PROTECTION,
        kits: vec![static_info::MatchKit::empty(1, "kit")],
        items: vec![static_info::MatchItem::default()],
        squad: 0,
        face: survarium::v026g::faces::Face::DEFAULT,
        notice: survarium::v026g::match_msgs::static_info::Notice::Skipped,
    };
    // Even an empty Arms Race replay needs a ladder and the corresponding
    // profile. A fixed seed keeps repeated captures of this map identical.
    let played = Played::plain(map);
    let equipment = super::registry::Equipment::draw(played, 1, 1, arms_race::Tier::Full)
        .map_err(|error| error.to_string())?;
    equipment.arm(played, &mut nobody);
    let options = static_info::MatchOptions {
        players: vec![nobody],
        map,
        match_id: 1,
        match_level: 1,
        score_weights: static_info::score_weights(map.map().mode.rules()),
        privacy: static_info::Privacy::Public,
        ladder: equipment.ladder(),
        factions: equipment.factions(),
        start: static_info::Start::Countdown,
    };
    let info = static_info::StaticInfo::new(&options, Dictionary::shared())
        .map_err(|error| format!("the options: {error}"))?;
    let payload = info.payload(0).ok_or("no place 0")?;
    let start = sur::TICK_MS;
    let body = Writer::new(start).finish(start + length_ms);
    let parts = Parts { options_lzma2: &payload[1..], body: &body, key_frames: &[], config };
    let file = sur::write(&parts, info.options().len(), Coding::Packed).map_err(|e| e.to_string())?;
    sur::verify(&file)?;
    Ok(file)
}

fn header(records: &[Record]) -> Option<serde_json::Value> {
    records
        .iter()
        .find(|r| r.kind == NOTE)
        .and_then(|r| serde_json::from_slice(&r.bytes).ok())
}

/// A clock note is authoritative. Other time-bearing notes only estimate the offset.
fn noted_offset(record: RecordRef<'_>) -> Option<(i64, bool)> {
    let note: serde_json::Value = serde_json::from_slice(record.bytes).ok()?;
    let time = i64::try_from(note["match_ms"].as_u64()?).ok()?;
    Some((i64::from(record.at_ms) - time, note["note"] == "clock"))
}

/// Recording time less match time at the instant the server started the clock.
fn clock_offset(records: &[Record]) -> Option<i64> {
    let mut offsets = Vec::new();
    for record in records.iter().filter(|r| r.kind == NOTE) {
        if let Some((offset, authoritative)) = noted_offset(record.borrowed()) {
            if authoritative {
                return Some(offset);
            }
            // Older or incomplete recordings: use the former estimate. Roster
            // changes can name a future tick when they are scheduled.
            offsets.push(offset);
        }
    }
    offsets.sort_unstable();
    offsets.get(offsets.len() / 2).copied()
}

/// The world of an item time that most uploads agree on.
fn majority(bodies: &[&[u8]]) -> (usize, usize) {
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for (i, body) in bodies.iter().enumerate() {
        match counts.iter_mut().find(|(first, _)| bodies[*first] == *body) {
            Some((_, n)) => *n += 1,
            None => counts.push((i, 1)),
        }
    }
    let best = counts
        .iter()
        .max_by_key(|(_, n)| *n)
        .copied()
        .unwrap_or((0, 0));
    (best.0, counts.len())
}

/// Which uploads a key frame may be made of. A recording's header says
/// which: one with `accepted_worlds` has a record of each world the server
/// took ([`AcceptedWorld`]).
enum WorldsFrom {
    /// The worlds the server took, by time and hash, as recorded.
    Accepted(HashSet<AcceptedWorld>),
    /// A recording from before those records: an upload that passes the
    /// match server's world check (S6) against the recording's own roster
    /// ([`world_validation::check`]); the header's first roster, if it has
    /// one.
    Checked { initial_players: Option<usize> },
}

impl WorldsFrom {
    fn of_header(head: &serde_json::Value) -> Self {
        if head["accepted_worlds"].as_bool() == Some(true) {
            Self::Accepted(HashSet::new())
        } else {
            Self::Checked {
                initial_players: head["initial_players"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok()),
            }
        }
    }
}

/// How an upload is judged ([`WorldsFrom`]).
enum Judge<'a> {
    Accepted {
        taken: &'a HashSet<AcceptedWorld>,
        /// The largest roster's options and its worlds' places; `None` with no roster.
        roster: Option<(&'a static_info::MatchOptions, usize)>,
    },
    /// Against the recording's largest roster, as `world_check::Recording`
    /// checks it.
    Checked { roster: Roster<'a>, places: usize },
    /// An older recording with no roster to check against: nothing is
    /// known of any upload.
    Unchecked,
}

impl<'a> Judge<'a> {
    fn of(
        from: &'a WorldsFrom,
        rosters: &'a BTreeMap<u8, (u32, static_info::MatchOptions)>,
        growing_roster: bool,
    ) -> Self {
        let roster = rosters.last_key_value().map(|(_, (_, options))| {
            let places = if growing_roster { srp_validate::MAX_PLAYERS } else { options.players.len() };
            (options, places)
        });
        let initial_players = match from {
            WorldsFrom::Accepted(taken) => return Self::Accepted { taken, roster },
            WorldsFrom::Checked { initial_players } => *initial_players,
        };
        let (Some((&first, _)), Some((options, places))) = (rosters.first_key_value(), roster) else {
            return Self::Unchecked;
        };
        Self::Checked {
            roster: Roster {
                map: options.map,
                profiles: &options.players,
                initial_players: initial_players.unwrap_or(usize::from(first)),
                ladder: options.ladder,
                desk: &[],
            },
            places,
        }
    }

    fn source(&self) -> WorldsSource {
        match self {
            Self::Accepted { .. } => WorldsSource::Accepted,
            Self::Checked { .. } | Self::Unchecked => WorldsSource::Checked,
        }
    }

    /// The world a key frame may be made of, from `body`, an upload of
    /// `time`: the one the match's games had. A refusal of the check goes
    /// into the report.
    fn world<'b>(&self, time: u32, body: &'b [u8], report: &mut Report) -> Option<Cow<'b, [u8]>> {
        match self {
            Self::Accepted { taken, roster } => {
                if taken.contains(&AcceptedWorld::of(time, body)) {
                    return Some(Cow::Borrowed(body));
                }
                // The match's first world, when its game named the finders
                // of an earlier match in it: the record is of the world
                // the server made of it (`Game::forget_earlier_finders`).
                if taken.iter().any(|world| world.time < time) {
                    return None;
                }
                let (options, places) = (*roster)?;
                let map = options.map.map();
                let batteries = map.victory_items_count as usize;
                let handed_out = snapshot::decode(time, body, places, map.mode.rules(), batteries)?
                    .with_nothing_found()?;
                taken.contains(&AcceptedWorld::of(time, &handed_out)).then_some(Cow::Owned(handed_out))
            }
            Self::Checked { roster, places } => {
                match world_validation::check(body, time, *places, *roster) {
                    Ok(()) => Some(Cow::Borrowed(body)),
                    Err(refused) => {
                        if report.refusals.len() < MAX_REFUSALS {
                            report.refusals.push((time, refused.to_string()));
                        }
                        None
                    }
                }
            }
            Self::Unchecked => None,
        }
    }
}

/// An upload, and the world a key frame may be made of it ([`Judge::world`]).
type Judged<'a> = (&'a [u8], Option<Cow<'a, [u8]>>);

/// One world for each time that has one a key frame may be made of
/// ([`WorldsFrom`]): of those, the one most uploads agree on.
fn choose_worlds(
    worlds: BTreeMap<u32, Vec<Vec<u8>>>,
    from: &WorldsFrom,
    rosters: &BTreeMap<u8, (u32, static_info::MatchOptions)>,
    report: &mut Report,
) -> BTreeMap<u32, Vec<u8>> {
    let judge = Judge::of(from, rosters, report.growing_roster);
    report.worlds_from = judge.source();
    let mut chosen = BTreeMap::new();
    for (time, bodies) in worlds {
        // Each different body judged once.
        let mut judged: Vec<Judged> = Vec::new();
        for body in &bodies {
            if !judged.iter().any(|(seen, _)| *seen == body.as_slice()) {
                judged.push((body, judge.world(time, body, report)));
            }
        }
        let mut usable: Vec<&[u8]> = Vec::new();
        for body in &bodies {
            let world = judged.iter().find(|(seen, _)| *seen == body.as_slice());
            match world.and_then(|(_, world)| world.as_deref()) {
                Some(world) => usable.push(world),
                None => report.worlds_untaken += 1,
            }
        }
        if usable.is_empty() {
            continue;
        }
        let (best, kinds) = majority(&usable);
        if kinds > 1 {
            report.worlds_disagreeing += 1;
        }
        chosen.insert(time, usable[best].to_vec());
    }
    chosen
}

#[derive(Default)]
struct PlaceState {
    /// The roster of the 0xE4 this place got.
    roster: u8,
    options: OptionsParts,
    uploads: Reassembler,
}

/// The 0xE4s a place was sent, in parts by unique id.
#[derive(Default)]
pub(crate) struct OptionsParts(HashMap<u8, Gathering>);

/// One 0xE4's parts so far: the count (part 0 carries it), the parts by index.
type Gathering = (Option<u8>, BTreeMap<u8, Vec<u8>>);

impl OptionsParts {
    /// A 0xE4 message to the place: its whole payload once its last part
    /// is in. A part sent again after its message was whole is kept until
    /// its message's part 0 comes again, never taken for a whole message.
    pub(crate) fn push(&mut self, message: &wire::Message) -> Option<Vec<u8>> {
        let x = message.x?;
        let Some(part) = message.part else {
            return Some(message.payload.to_vec());
        };
        let (count, parts) = self.0.entry(x).or_default();
        if part.count.is_some() {
            *count = part.count;
        }
        parts.insert(part.index, message.payload.to_vec());
        if parts.len() < usize::from((*count)?) {
            return None;
        }
        let (_, parts) = self.0.remove(&x)?;
        Some(parts.into_values().flatten().collect())
    }
}

/// The mask bytes of the datagrams to a place: a match that lets players in
/// late sends its masks for 20 from the start (`Game::snapshot_players`),
/// any other for the roster of the 0xE4 the place got (none before it).
pub(crate) fn mask_len(growing_roster: bool, roster: u8) -> usize {
    if growing_roster {
        mask_bytes(MAX_PLAYERS as u8)
    } else if roster == 0 {
        0
    } else {
        mask_bytes(roster)
    }
}

/// `options`, the largest roster a recording's 0xE4s had, with the places
/// `prepared` after it; `None`: there are none. The match's games installed
/// them by their [`late_join::Prepare`], but no game came for a 0xE4 with
/// them: a server's bot has no game of its own, and a player's may never have
/// come.
pub(crate) fn with_prepared<'a>(
    options: &static_info::MatchOptions,
    prepared: impl Fn(u8) -> Option<&'a static_info::MatchProfile>,
) -> Option<static_info::MatchOptions> {
    let first = options.players.len();
    let mut options = options.clone();
    while let Some(profile) = prepared(options.players.len() as u8) {
        options.players.push(profile.clone());
    }
    (options.players.len() > first).then_some(options)
}

/// Makes the `.sur` of a recording. `config` is the mode's `.options` file.
pub fn convert(
    records: &[Record],
    config: &[u8],
    settings: Settings,
) -> Result<(Vec<u8>, Report), ConvertError> {
    let mut gather = Gather::new(records)?;
    for record in records {
        gather.push(record.borrowed());
    }
    gather.finish(config, settings)
}

/// [`convert`] of a recording file read as it goes ([`record::read_each`]):
/// the datagrams are never all in memory, only what is kept of them (the
/// relays once each, the uploaded worlds, the options). `notes` are the
/// file's notes ([`record::read_notes`]: the header, the clock).
///
/// Measured on the largest recording of 2026-10-14 (13.5 MB, 1.36 million
/// datagrams, 20 places): [`convert`] of the file read whole peaks at
/// 431 MiB, this at less than half of that (`docs/notes/replay_watch.md`).
pub fn convert_file(
    path: &Path,
    notes: &[Record],
    config: &[u8],
    settings: Settings,
) -> Result<(Vec<u8>, Report), ConvertError> {
    gather_file(path, notes, |_| {})?.finish(config, settings)
}

fn gather_file(
    path: &Path,
    clock_notes: &[Record],
    mut on_note: impl FnMut(RecordRef<'_>),
) -> Result<Gather, ConvertError> {
    let mut gather = Gather::new(clock_notes)?;
    record::read_each(path, |record| {
        if record.kind == NOTE {
            on_note(record);
        } else {
            gather.push(record);
        }
    }).map_err(ConvertError::Read)?;
    Ok(gather)
}

/// A replay and the recording notes used to determine its players and revisions.
pub struct ConvertedRecording {
    pub file: Vec<u8>,
    pub report: Report,
    pub notes: Vec<Record>,
}

/// Read only up to the authoritative clock before gathering the replay. Get all
/// the notes for its sidecar during the full pass over the datagrams. Old
/// recordings without a clock still use the median of all available estimates.
pub fn convert_recording(
    path: &Path,
    config: &[u8],
    settings: Settings,
) -> Result<ConvertedRecording, ConvertError> {
    let mut clock_notes = Vec::new();
    record::read_while(path, |record| {
        if record.kind != NOTE {
            return true;
        }
        let clock = noted_offset(record).is_some_and(|(_, authoritative)| authoritative);
        clock_notes.push(record.to_record());
        !clock
    }).map_err(ConvertError::Read)?;
    let mut notes = Vec::new();
    let gather = gather_file(path, &clock_notes, |note| notes.push(note.to_record()))?;
    let (file, report) = gather.finish(config, settings)?;
    Ok(ConvertedRecording { file, report, notes })
}

/// A list that grows a piece at a time: it is never copied whole, as a
/// `Vec` is when it outgrows its room (a 20-place match relays 4.4 million
/// copies; the copy would hold the old and the new list at once).
struct Pieces<T> {
    pieces: Vec<Vec<T>>,
}

impl<T> Default for Pieces<T> {
    fn default() -> Self {
        Self { pieces: Vec::new() }
    }
}

impl<T> Pieces<T> {
    const PIECE: usize = 1 << 16;

    fn push(&mut self, item: T) {
        match self.pieces.last_mut() {
            Some(piece) if piece.len() < Self::PIECE => piece.push(item),
            _ => {
                let mut piece = Vec::with_capacity(Self::PIECE);
                piece.push(item);
                self.pieces.push(piece);
            }
        }
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        self.pieces.iter().flatten()
    }
}

/// What [`convert`] keeps of the datagrams as it reads them, in order.
struct Gather {
    report: Report,
    /// Recording ms less match ms.
    offset: i64,
    places: HashMap<u8, PlaceState>,
    /// The relays, by message: (id, mask bytes, payload) -> id in `sent`;
    /// when and to which place each copy went, to read them once it is
    /// known which places' links were backed up.
    messages: HashMap<(u8, usize, Vec<u8>), usize>,
    /// The copies of each message.
    counts: Vec<u32>,
    /// Every copy in the recording's order: `(ms, place, message)`.
    copies: Pieces<(u32, u8, u32)>,
    worlds: BTreeMap<u32, Vec<Vec<u8>>>,
    /// Authoritative human actions for PvE, including actions with no relay.
    accepted_inputs: BTreeMap<(u32, u8), [u8; 8]>,
    accepted_profiles: BTreeMap<(u32, u8), u8>,
    /// The 0xE4 streams (without the index byte), by roster.
    options: BTreeMap<u8, Vec<u8>>,
    /// The options of each roster, and when a 0xE4 of it first went out.
    rosters: BTreeMap<u8, (u32, static_info::MatchOptions)>,
    /// Each late place's profile, and when it first went to the games of the
    /// match (the 0xE4 that prepares it, [`late_join::Prepare`]): they install
    /// it then, however long its own game takes to come for its 0xE4.
    prepared: BTreeMap<u8, (u32, static_info::MatchProfile)>,
    /// Which uploads a key frame may be made of; the worlds the server
    /// took, as they come.
    worlds_from: WorldsFrom,
}

impl Gather {
    /// `notes`: the recording's notes, or all of its records.
    fn new(notes: &[Record]) -> Result<Self, ConvertError> {
        let head = header(notes).ok_or(ConvertError::NoHeader)?;
        let mut report = Report {
            match_id: head["match_id"].as_str().unwrap_or("?").to_string(),
            map: head["map"].as_str().unwrap_or("?").to_string(),
            mode: head["mode"].as_u64().unwrap_or(0),
            places: head["places"].as_array().map_or(0, Vec::len),
            growing_roster: head["growing_roster"].as_bool().unwrap_or(false),
            ..Report::default()
        };
        let offset = clock_offset(notes).unwrap_or(0);
        report.clock_offset_ms = offset;
        Ok(Self {
            report,
            offset,
            places: HashMap::new(),
            messages: HashMap::new(),
            counts: Vec::new(),
            copies: Pieces::default(),
            worlds: BTreeMap::new(),
            accepted_inputs: BTreeMap::new(),
            accepted_profiles: BTreeMap::new(),
            options: BTreeMap::new(),
            rosters: BTreeMap::new(),
            prepared: BTreeMap::new(),
            worlds_from: WorldsFrom::of_header(&head),
        })
    }

    /// One record of the recording, in order.
    fn push(&mut self, record: RecordRef<'_>) {
        if record.kind == ACCEPTED_WORLD {
            match (&mut self.worlds_from, AcceptedWorld::parse(record.bytes)) {
                (WorldsFrom::Accepted(taken), Some(world)) => {
                    taken.insert(world);
                }
                _ => self.report.unparsed += 1,
            }
            return;
        }
        if matches!(record.kind, ACCEPTED_INPUT | ACCEPTED_PROFILE) {
            if record.place >= MAX_PLAYERS as u8 {
                self.report.unparsed += 1;
                return;
            }
            match (record.kind, record.bytes) {
                (ACCEPTED_INPUT, bytes) if bytes.len() == 12 => {
                    let time = u32::from_le_bytes(bytes[..4].try_into().unwrap());
                    self.accepted_inputs
                        .entry((time, record.place))
                        .or_insert(bytes[4..].try_into().unwrap());
                }
                (ACCEPTED_PROFILE, bytes) if bytes.len() == 5 => {
                    let time = u32::from_le_bytes(bytes[..4].try_into().unwrap());
                    self.accepted_profiles
                        .entry((time, record.place))
                        .or_insert(bytes[4]);
                }
                _ => self.report.unparsed += 1,
            }
            return;
        }
        if record.kind != IN && record.kind != OUT {
            return;
        }
        let dictionary = Dictionary::shared();
        let report = &mut self.report;
        let place = self.places.entry(record.place).or_default();
        if record.kind == IN {
            report.datagrams_in += 1;
            let Ok(datagram) = wire::parse(Table::Match, Direction::ToServer, record.bytes, 0)
            else {
                report.unparsed += 1;
                return;
            };
            for message in &datagram.messages {
                if message.id != wire::UPLOAD_CARRIER
                    || message.part.is_some()
                    || message.payload.is_empty()
                {
                    continue;
                }
                let Ok(chunk) = Chunk::parse(message.payload) else {
                    continue;
                };
                if let Pushed::Complete(upload) = place.uploads.push(&chunk) {
                    report.worlds_complete += 1;
                    self.worlds
                        .entry(upload.item_time)
                        .or_default()
                        .push(upload.body);
                }
            }
            return;
        }
        report.datagrams_out += 1;
        let mask_len = mask_len(report.growing_roster, place.roster);
        let parsed = wire::parse(Table::Match, Direction::ToClient, record.bytes, mask_len);
        let datagram = match parsed {
            Ok(datagram) => datagram,
            Err(error) => {
                report.unparsed += 1;
                *report.unparsed_why.entry(format!("{error:?}")).or_default() += 1;
                return;
            }
        };
        for message in &datagram.messages {
            let payload = message.payload;
            match message.id {
                0xE4 => {
                    let Some(whole) = place.options.push(message) else {
                        continue;
                    };
                    if whole.starts_with(&srp_validate::executable::REPLY_MAGIC) { continue; }
                    let clock = (i64::from(record.at_ms) - self.offset).max(0) as u32;
                    if let Ok(prepare) = late_join::Prepare::decode(&whole, dictionary) {
                        let first = self
                            .prepared
                            .entry(prepare.proposal.place)
                            .or_insert((clock, prepare.profile));
                        first.0 = first.0.min(clock);
                    } else if let Ok((_, parsed)) = static_info::parse_payload(&whole, dictionary) {
                        let roster = parsed.players.len() as u8;
                        place.roster = roster;
                        self.options
                            .entry(roster)
                            .or_insert_with(|| whole[1..].to_vec());
                        let first = self.rosters.entry(roster).or_insert((clock, parsed));
                        first.0 = first.0.min(clock);
                    }
                    continue;
                }
                // A 0xEA to the leaver itself is its farewell (match.md: the
                // server closes the game with it, at tick 0 when the game
                // never loaded); the others' copies are the leave.
                0xEA if payload.len() == 2 && payload[1] == record.place => continue,
                // The relays, read below.
                0xE9 | 0xEA if payload.len() == 2 => {}
                0xEB if payload.len() == 10 => {}
                0xEC if payload.len() == 11 => {}
                0xED | 0xEE => {}
                0xF3 if payload.len() == 3 => {}
                _ => continue,
            }
            let next = self.counts.len();
            let id = *self
                .messages
                .entry((message.id, mask_len, payload.to_vec()))
                .or_insert(next);
            if id == next {
                self.counts.push(0);
            }
            self.counts[id] += 1;
            self.copies.push((record.at_ms, record.place, id as u32));
        }
    }

    /// The options with the places prepared after them ([`with_prepared`]),
    /// made as the server makes the 0xE4 of the next game to come. Options it cannot make (a recording older than the
    /// kits sent packed may hold a player whose kit has a gap) stay as the last 0xE4 had them, and the report says so.
    fn add_prepared_places(&mut self) {
        let Some((&stored, (_, last))) = self.rosters.last_key_value() else {
            return;
        };
        let Some(options) = with_prepared(last, |place| Some(&self.prepared.get(&place)?.1)) else {
            return;
        };
        let newest = options.players.len() as u8 - 1;
        let at = self.prepared[&newest].0;
        let info = match static_info::StaticInfo::new(&options, Dictionary::shared()) {
            Ok(info) => info,
            Err(error) => {
                self.report.notes.push(format!(
                    "places {stored} to {newest} were prepared after the last 0xE4 and are left out: the options cannot be \
                     written with them ({error})"
                ));
                return;
            }
        };
        let payload = info.payload(0).expect("a roster has its first place");
        self.options.insert(info.roster(), payload[1..].to_vec());
        self.rosters.insert(info.roster(), (at, options));
    }

    /// The file, from what was gathered.
    fn finish(mut self, config: &[u8], settings: Settings) -> Result<(Vec<u8>, Report), ConvertError> {
        self.add_prepared_places();
        finish(self, config, settings)
    }
}

/// The second half of [`convert`]: the relays read, the events, the key
/// frames, the file.
fn finish(
    gathered: Gather,
    config: &[u8],
    settings: Settings,
) -> Result<(Vec<u8>, Report), ConvertError> {
    let Gather {
        mut report,
        offset,
        places,
        messages,
        counts,
        copies,
        worlds,
        accepted_inputs,
        accepted_profiles,
        options,
        rosters,
        prepared,
        worlds_from,
    } = gathered;
    // The places' half-read uploads and options are of no use now.
    drop(places);
    // When and to which place each copy of each message went: message
    // `id`'s are `sent[starts[id]..starts[id + 1]]`, in time order.
    let mut starts = Vec::with_capacity(counts.len() + 1);
    let mut total = 0usize;
    for &count in &counts {
        starts.push(total);
        total += count as usize;
    }
    starts.push(total);
    let mut sent = vec![(0u32, 0u8); total];
    {
        let mut fill = starts.clone();
        for &(at_ms, place, id) in copies.iter() {
            let at = &mut fill[id as usize];
            sent[*at] = (at_ms, place);
            *at += 1;
        }
    }
    for id in 0..counts.len() {
        sent[starts[id]..starts[id + 1]].sort_unstable();
    }
    let times_of = |id: usize| &sent[starts[id]..starts[id + 1]];
    // Events by (time, player), the first copy kept.
    let mut inputs: BTreeMap<(u32, u8), InputValue> = BTreeMap::new();
    let mut profiles = accepted_profiles;
    // Accepted actions take precedence over any relayed copy. Old files
    // have no such records and continue to use their network relays alone.
    for ((time, player), bytes) in accepted_inputs {
        keep_input(&mut inputs, &mut report, time, player, &bytes);
    }
    let mut entered: BTreeMap<(u32, u8), ()> = BTreeMap::new();
    let mut left: BTreeMap<(u32, u8), ()> = BTreeMap::new();

    // The signs of a backed-up link: a copy well behind the same message
    // to another place.
    let mut by_id: Vec<(u8, usize, &[u8])> = vec![(0, 0, &[]); counts.len()];
    for ((message_id, mask_len, payload), &id) in &messages {
        by_id[id] = (*message_id, *mask_len, payload);
    }
    let mut behind: BTreeMap<u8, Vec<u32>> = BTreeMap::new();
    for id in 0..counts.len() {
        let times = times_of(id);
        for &(at_ms, place) in times {
            let from = times.partition_point(|&(t, _)| t + LOOKBACK_MS < at_ms);
            let to = times.partition_point(|&(t, _)| t <= at_ms + NEAR_AFTER_MS);
            let others = || times[from..to].iter().filter(|&&(_, other)| other != place);
            if others().any(|&(t, _)| t + BEHIND_MS < at_ms)
                && !others().any(|&(t, _)| t + BEHIND_MS >= at_ms)
            {
                behind.entry(place).or_default().push(at_ms);
            }
        }
    }
    for signs in behind.values_mut() {
        signs.sort_unstable();
    }
    // The copies by message are read; what follows takes them in order.
    drop(sent);
    drop(starts);
    let lagging = |place: u8, at_ms: u32| {
        behind.get(&place).is_some_and(|signs| {
            let next = signs.partition_point(|&t| t + LAG_HOLD_MS < at_ms);
            signs.get(next).is_some_and(|&t| t <= at_ms + LAG_HOLD_MS)
        })
    };
    let mut kept = vec![false; counts.len()];
    for &(at_ms, place, id) in copies.iter() {
        let id = id as usize;
        if lagging(place, at_ms) {
            *report.lagging_copies.entry(place).or_default() += 1;
            continue;
        }
        kept[id] = true;
        let clock = (i64::from(at_ms) - offset).max(0) as u32;
        let (message_id, mask_len, payload) = by_id[id];
        match message_id {
            0xE9 | 0xEA => {
                let Some(time) = resolve(payload[0], 0, clock, &mut report) else {
                    continue;
                };
                let key = (time, payload[1]);
                if message_id == 0xE9 {
                    entered.entry(key).or_insert(());
                } else {
                    left.entry(key).or_insert(());
                }
            }
            0xEB => {
                let Some(time) = resolve(payload[0], 0, clock, &mut report) else {
                    continue;
                };
                keep_input(&mut inputs, &mut report, time, payload[1], &payload[2..10]);
            }
            0xEC => {
                let Some(time) = resolve(payload[0], payload[1], clock, &mut report) else {
                    continue;
                };
                keep_input(&mut inputs, &mut report, time, payload[2], &payload[3..11]);
            }
            0xED | 0xEE => {
                let precise = message_id == 0xEE;
                let head = if precise { 2 } else { 1 };
                if payload.len() < head + mask_len {
                    continue;
                }
                let ms = if precise { payload[1] } else { 0 };
                let Some(time) = resolve(payload[0], ms, clock, &mut report) else {
                    continue;
                };
                let mask = &payload[head..head + mask_len];
                let players: Vec<u8> = (0..(mask_len * 8) as u8)
                    .filter(|p| mask[usize::from(p / 8)] & (1 << (p % 8)) != 0)
                    .collect();
                let n = players.len();
                let rest = &payload[head + mask_len..];
                if rest.len() < 8 * n {
                    continue;
                }
                let (actions, rest) = rest.split_at(4 * n);
                let (rot_x, rot_y) = rest.split_at(2 * n);
                for (i, &player) in players.iter().enumerate() {
                    let mut bytes = [0u8; 8];
                    bytes[0..2].copy_from_slice(&rot_x[2 * i..2 * i + 2]);
                    bytes[2..4].copy_from_slice(&rot_y[2 * i..2 * i + 2]);
                    bytes[4..8].copy_from_slice(&actions[4 * i..4 * i + 4]);
                    keep_input(&mut inputs, &mut report, time, player, &bytes);
                }
            }
            0xF3 => {
                let Some(time) = resolve(payload[0], 0, clock, &mut report) else {
                    continue;
                };
                profiles.entry((time, payload[1])).or_insert(payload[2]);
            }
            _ => unreachable!("only relays are kept"),
        }
    }
    drop(copies);
    report.messages_lost = kept.iter().filter(|kept| !**kept).count();

    report.inputs = inputs.len();
    report.profiles = profiles.len();
    report.entered = entered.len();
    report.left = left.len();
    report.world_times = worlds.len();
    for &(time, player) in entered.keys() {
        report.roster_events.push((time, 'E', player));
    }
    for &(time, player) in left.keys() {
        report.roster_events.push((time, 'L', player));
    }
    report.roster_events.sort_unstable();
    for &(time, _) in inputs.keys() {
        let minute = (time / 60_000) as usize;
        if report.inputs_per_minute.len() <= minute {
            report.inputs_per_minute.resize(minute + 1, 0);
        }
        report.inputs_per_minute[minute] += 1;
    }

    let (&roster, options_stream) = options.iter().next_back().ok_or(ConvertError::NoOptions)?;
    report.roster = roster;
    let options_decoded = lzma2::unpack(options_stream, 0x578A0)
        .map(|bytes| bytes.len())
        .unwrap_or(0);
    if options.len() > 1 {
        report.notes.push(format!(
            "the roster was {:?} in the 0xE4s the places got and with those prepared after; used {roster}",
            options.keys().collect::<Vec<_>>()
        ));
    }

    // One world for each time, of those a key frame may be made of; none
    // is no replay, never one of worlds nobody vouched for.
    let chosen = choose_worlds(worlds, &worlds_from, &rosters, &mut report);
    let first_world = *chosen.keys().next().ok_or(ConvertError::NoWorlds)?;
    report.first_world_ms = Some(first_world);

    // Events by time.
    let mut events: BTreeMap<u32, Event> = BTreeMap::new();
    for (&(time, player), value) in &inputs {
        events
            .entry(time)
            .or_insert_with(|| Event::at(time))
            .inputs
            .push((player, *value));
    }
    for (&(time, player), &value) in &profiles {
        events
            .entry(time)
            .or_insert_with(|| Event::at(time))
            .profiles
            .push((player, value));
    }
    for &(time, player) in entered.keys() {
        events.entry(time).or_insert_with(|| Event::at(time)).enter |= 1 << player;
    }
    for &(time, player) in left.keys() {
        events.entry(time).or_insert_with(|| Event::at(time)).leave |= 1 << player;
    }

    // The replay starts with the first world (50 ms in every sample, the
    // time a fresh world core has, 0x2D0765), or with an event before it.
    let start = first_world.min(events.keys().next().copied().unwrap_or(first_world));
    report.start_ms = start;
    let last_event = events.keys().next_back().copied().unwrap_or(start);
    let last_world = *chosen.keys().next_back().expect("a world");
    let end = last_event.max(last_world);
    report.end_ms = end;

    // Key frames: the first world; one soon after each late joiner enters
    // (the client has no late join to run in a replay, so the world that
    // holds the newcomer is what puts it there); and one at least every
    // `every` ms in between, the gap raised until at most 128 do.
    let initial = options.keys().next().copied().unwrap_or(roster);
    let mut must: Vec<u32> = entered
        .keys()
        .filter(|&&(_, player)| player >= initial)
        .filter_map(|&(time, _)| {
            chosen
                .range(time + LATE_JOINER_WORLD_AFTER_MS..)
                .next()
                .map(|(&t, _)| t)
        })
        .collect();
    must.sort_unstable();
    must.dedup();
    report.late_joiners = entered.keys().filter(|&&(_, p)| p >= initial).count();
    let span = last_world.saturating_sub(first_world);
    let room = (MAX_KEY_FRAMES - 2).saturating_sub(must.len()).max(1) as u32;
    let every = settings.key_frame_every_ms.max(span / room);
    let mut times = vec![first_world];
    for &time in chosen.keys() {
        if time >= times[times.len() - 1] + every {
            times.push(time);
        }
    }
    times.extend(&must);
    times.sort_unstable();
    times.dedup();
    times.truncate(MAX_KEY_FRAMES);
    times.retain(|time| !settings.drop_key_frames.contains(time));
    if let Some(keep) = &settings.keep_key_frames {
        times.retain(|time| *time == first_world || keep.contains(time));
    }
    if settings.first_key_frame_only {
        times.truncate(1);
    }
    // The viewer binds every place of chunk 1 at its start, so its list of
    // game objects holds each late joiner's grenades and traps from the
    // first tick; the recorded games got them only at the install, as zero
    // bytes put in front of the saved objects (client_patch.md 3.14). A
    // world from before an install is given those bytes here, or every
    // object of the viewer reads out of step (docs/notes/replay_sur.md).
    let joiners = late_places(&rosters, &prepared, &entered, initial, &mut report);
    let (installs, unsure) = find_installs(&chosen, &joiners, &mut report);
    // A key frame from while a joiner's install is not known may lack its
    // objects' bytes or have them: it is left out.
    let before = times.len();
    times.retain(|&time| {
        time == first_world || !unsure.iter().any(|&(from, to)| from <= time && time <= to)
    });
    report.dropped_unsure_key_frames = before - times.len();
    let mut writer = Writer::new(start);
    let mut pending = times.iter().copied().peekable();
    let mut offsets = Vec::with_capacity(times.len());
    for mut event in events.into_values() {
        // The game resumes at the first record strictly after the saved world.
        while pending.next_if(|&time| time < event.time).is_some() {
            offsets.push(writer.offset());
        }
        event.inputs.retain(|&(player, _)| usize::from(player) < MAX_PLAYERS);
        writer.push(&event)?;
    }
    let end_offset = writer.offset();
    let end_time = writer.end_time(end);
    let body = writer.finish(end);
    offsets.extend(pending.map(|time| if time < end_time { end_offset } else { body.len() }));
    report.body_bytes = body.len();
    let mut frames = Vec::with_capacity(times.len());
    for (&time, offset) in times.iter().zip(offsets) {
        let missing: usize = installs
            .iter()
            .filter(|install| install.at > time)
            .map(|install| install.objects)
            .sum();
        let world = if missing == 0 {
            chosen[&time].clone()
        } else {
            pad_objects(&chosen[&time], missing).ok_or(ConvertError::Verify(format!(
                "the world at {time} ms does not split into its parts"
            )))?
        };
        if missing != 0 {
            report.padded_key_frames += 1;
        }
        frames.push(KeyFrame::new(time, &world, offset));
    }
    report.key_frame_parts = times
        .iter()
        .map(|time| {
            let parts = snapshot::Sections::walk(&chosen[time]).map(|s| {
                [
                    s.players.len(),
                    s.bullets.len(),
                    s.statistics.len(),
                    s.objects.len(),
                    s.physics.len(),
                    s.rules.len(),
                    s.effects.len(),
                ]
            });
            (*time, parts)
        })
        .collect();
    report.key_frames = times;

    let parts = Parts {
        options_lzma2: options_stream,
        body: &body,
        key_frames: &frames,
        config,
    };
    report.decoded_bytes = sur::decoded_size(options_decoded, &parts);
    let file = sur::write(&parts, options_decoded, settings.coding)?;
    sur::verify(&file).map_err(ConvertError::Verify)?;
    Ok((file, report))
}

/// The game objects a profile's kits put into the world core's list: one
/// for each grenade of a grenade stack and for each trap of a trap stack, in
/// every kit (the kit's bind 0x2D75B0 binds each of the slot's kits; the
/// grenade item's bind 0x309EC0 adds each grenade of its stack, the trap
/// item's 0x3067A0 each trap; client_patch.md 3.14). A stack's number is
/// the kit slot's count, as the client binds it.
pub fn kit_objects(profile: &static_info::MatchProfile) -> usize {
    profile
        .kits
        .iter()
        .flat_map(|kit| kit.slots.iter().flatten())
        .filter(|&&(index, _)| {
            profile
                .items
                .get(usize::from(index))
                .and_then(|item| item_params(item.dict_id))
                .is_some_and(|params| matches!(params.kind, "grenade" | "trap"))
        })
        .map(|&(_, count)| usize::from(count))
        .sum()
}

/// A place beyond the first roster, as the viewer binds it from chunk 1.
struct LatePlace {
    place: u8,
    /// Its kits' grenades and traps ([`kit_objects`]).
    objects: usize,
    /// The 0xE4s did not all give it the same number.
    count_unsure: bool,
    /// Its install is not before this: its first 0xE4, less a slack.
    from: u32,
    /// Its first entry; `None`: it never entered.
    entry: Option<u32>,
}

/// The places of the largest roster beyond the first one. A place's
/// profile never changes (appended places are never reused, `registry`),
/// so the largest roster's is the one the recorded games installed.
fn late_places(
    rosters: &BTreeMap<u8, (u32, static_info::MatchOptions)>,
    prepared: &BTreeMap<u8, (u32, static_info::MatchProfile)>,
    entered: &BTreeMap<(u32, u8), ()>,
    initial: u8,
    report: &mut Report,
) -> Vec<LatePlace> {
    let Some((_, (_, options))) = rosters.iter().next_back() else {
        return Vec::new();
    };
    let mut places = Vec::new();
    for (index, profile) in options
        .players
        .iter()
        .enumerate()
        .skip(usize::from(initial))
    {
        let place = index as u8;
        let objects = kit_objects(profile);
        let counts: Vec<usize> = rosters
            .values()
            .filter_map(|(_, other)| other.players.get(index))
            .map(kit_objects)
            .collect();
        let count_unsure = counts.iter().any(|&count| count != objects);
        if count_unsure {
            report.notes.push(format!(
                "place {place}: the 0xE4s give its kits {counts:?} grenades and traps"
            ));
        }
        let entry = entered
            .keys()
            .find(|&&(_, p)| p == place)
            .map(|&(time, _)| time);
        let offered = rosters
            .iter()
            .filter(|&(&roster, _)| roster > place)
            .map(|(_, (time, _))| *time)
            .chain(prepared.get(&place).map(|(time, _)| *time))
            .min()
            .map(|time| time.saturating_sub(OFFER_SLACK_MS));
        let from = match (offered, entry) {
            (Some(offered), Some(entry)) => offered.min(entry),
            (Some(offered), None) => offered,
            (None, Some(entry)) => entry.saturating_sub(INSTALL_WINDOW_MS),
            (None, None) => 0,
        };
        places.push(LatePlace {
            place,
            objects,
            count_unsure,
            from,
            entry,
        });
    }
    places
}

/// A late place's grenades and traps put into the recorded games.
struct Install {
    /// The first world that has them.
    at: u32,
    objects: usize,
}

/// How many zero bytes `after`'s game objects have in front of `before`'s,
/// and whether the rest is `before` exactly. The rest may differ further
/// on (a grenade thrown, a door opened in the same seconds), so it is
/// enough that past the zeros at least [`MIN_SHIFTED_PREFIX`] bytes agree,
/// and more than without them.
fn front_zeros(before: &[u8], after: &[u8]) -> Option<(usize, bool)> {
    let grown = after.len().checked_sub(before.len()).filter(|&n| n > 0);
    if let Some(n) = grown
        && after[..n].iter().all(|&b| b == 0)
        && after[n..] == *before
    {
        return Some((n, true));
    }
    let prefix = |a: &[u8], b: &[u8]| a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let unshifted = prefix(after, before);
    let leading = after.iter().take_while(|&&b| b == 0).count();
    let (zeros, shifted) = (1..=leading)
        .map(|n| (n, prefix(&after[n..], before)))
        .max_by_key(|&(n, agree)| (agree, std::cmp::Reverse(n)))?;
    (shifted > unshifted && shifted >= MIN_SHIFTED_PREFIX.min(before.len()))
        .then_some((zeros, false))
}

/// Where each late place's grenades and traps first are in the worlds:
/// between two worlds in a row whose game objects are the first one's with
/// as many zero bytes in front as the place's kits have objects, after its
/// first 0xE4 and by the first world after its entry. Two places installed
/// at once share one such step, with the sum of their objects.
///
/// Returns the installs and the spans `(from, to)` (both in) of the places
/// whose install is not known for sure: no such step or more than one, a
/// step back (a world without the bytes after one with them), or an exact
/// step no place's count explains (then the counts are wrong). Their key
/// frames in the span are to be left out; before it the bytes are missing,
/// after it (past the entry) they are there.
fn find_installs(
    chosen: &BTreeMap<u32, Vec<u8>>,
    places: &[LatePlace],
    report: &mut Report,
) -> (Vec<Install>, Vec<(u32, u32)>) {
    let worlds: Vec<(u32, &[u8])> = chosen
        .iter()
        .filter_map(|(&time, body)| Some((time, snapshot::Sections::walk(body)?.objects)))
        .collect();
    // (time of the later world, zeros, exact), and the steps back.
    let mut steps: Vec<(u32, usize, bool)> = Vec::new();
    let mut backs: Vec<u32> = Vec::new();
    for pair in worlds.windows(2) {
        let ((_, before), (at, after)) = (pair[0], pair[1]);
        if let Some((zeros, exact)) = front_zeros(before, after) {
            steps.push((at, zeros, exact));
        } else if front_zeros(after, before).is_some() {
            backs.push(at);
        }
    }
    // The span a place's step is looked for in.
    let span = |place: &LatePlace| {
        let to = place.entry.map_or(u32::MAX, |entry| {
            chosen.range(entry + 1..).next().map_or(entry, |(&t, _)| t)
        });
        (place.from, to)
    };
    let mut claimed = vec![false; steps.len()];
    let mut found: Vec<Option<u32>> = vec![None; places.len()];
    for (j, place) in places.iter().enumerate() {
        if place.objects == 0 || place.count_unsure {
            continue;
        }
        let (from, to) = span(place);
        let candidates: Vec<usize> = (0..steps.len())
            .filter(|&i| !claimed[i] && from < steps[i].0 && steps[i].0 <= to)
            .filter(|&i| steps[i].1 == place.objects)
            .collect();
        if let [i] = candidates[..] {
            claimed[i] = true;
            found[j] = Some(steps[i].0);
        }
    }
    // Places installed at once.
    for (i, &(at, zeros, _)) in steps.iter().enumerate() {
        if claimed[i] {
            continue;
        }
        let together: Vec<usize> = (0..places.len())
            .filter(|&j| found[j].is_none() && places[j].objects > 0 && !places[j].count_unsure)
            .filter(|&j| {
                let (from, to) = span(&places[j]);
                from < at && at <= to
            })
            .collect();
        let sum: usize = together.iter().map(|&j| places[j].objects).sum();
        if together.len() > 1 && sum == zeros {
            claimed[i] = true;
            for j in together {
                found[j] = Some(at);
            }
        }
    }
    let mut unsure: Vec<bool> = places
        .iter()
        .zip(&found)
        .map(|(place, found)| place.count_unsure || (place.objects > 0 && found.is_none()))
        .collect();
    // An exact step no count explains: the counts of the places it could
    // be are wrong.
    for (i, &(at, zeros, exact)) in steps.iter().enumerate() {
        if !exact {
            continue;
        }
        if claimed[i] {
            report.installs_exact += 1;
            continue;
        }
        let mut blamed = false;
        for (j, place) in places.iter().enumerate() {
            let (from, to) = span(place);
            if from < at && at <= to {
                unsure[j] = true;
                blamed = true;
            }
        }
        report.notes.push(format!(
            "the worlds got {zeros} zero bytes in front of the game objects at {at} ms, \
             which no late place's grenades and traps are{}",
            if blamed {
                ""
            } else {
                " (no late place was due then)"
            }
        ));
    }
    // A step back while a place's install is due: the worlds of games that
    // had installed it and of games that had not take turns.
    for (j, place) in places.iter().enumerate() {
        let (from, to) = span(place);
        if place.objects > 0 && backs.iter().any(|&at| from < at && at <= to) {
            unsure[j] = true;
        }
    }
    let mut installs = Vec::new();
    let mut spans = Vec::new();
    for (j, place) in places.iter().enumerate() {
        if unsure[j] {
            report.installs_unsure.push(place.place);
            let to = place.entry.unwrap_or(u32::MAX);
            spans.push((place.from, to));
            if place.objects > 0 {
                installs.push(Install {
                    at: to.saturating_add(1),
                    objects: place.objects,
                });
            }
        } else if let Some(at) = found[j] {
            report.installs.push((place.place, at, place.objects));
            installs.push(Install {
                at,
                objects: place.objects,
            });
        }
    }
    (installs, spans)
}

/// `body` with `count` zero bytes in front of its game objects.
fn pad_objects(body: &[u8], count: usize) -> Option<Vec<u8>> {
    let sections = snapshot::Sections::walk(body)?;
    let mut objects = vec![0u8; count];
    objects.extend_from_slice(sections.objects);
    snapshot::Sections {
        objects: &objects,
        ..sections
    }
    .to_body()
}

/// An input's time: the tick byte read against the match clock; an event
/// the clock puts well into the future is a late copy of an older one.
fn resolve(tick: u8, ms: u8, clock: u32, report: &mut Report) -> Option<u32> {
    let time = tick_time(tick, clock)? + u32::from(ms);
    if time > clock + FUTURE_SLACK_MS {
        report.dropped_future += 1;
        return None;
    }
    Some(time)
}

fn keep_input(
    inputs: &mut BTreeMap<(u32, u8), InputValue>,
    report: &mut Report,
    time: u32,
    player: u8,
    bytes: &[u8],
) {
    let actions = u32::from_le_bytes(bytes[4..8].try_into().expect("4 bytes"));
    let value = InputValue {
        rotation: bytes[0..4].try_into().expect("4 bytes"),
        actions: actions & !INPUT_FLAG,
    };
    match inputs.get(&(time, player)) {
        None => {
            if actions & INPUT_FLAG != 0 {
                report.flagged_inputs += 1;
            }
            inputs.insert((time, player), value);
        }
        Some(known) if *known == value => report.input_copies += 1,
        Some(_) => report.input_conflicts += 1,
    }
}

/// What a recording holds of the players, for tables (`srp-rec-table`, local analysis tool): every input the server
/// relayed or accepted, by (match ms, place), read as [`convert_file`] reads them; every world the clients uploaded, by its
/// item time (match ms), each upload's body; and the report.
pub struct Tables {
    pub inputs: BTreeMap<(u32, u8), InputValue>,
    pub worlds: BTreeMap<u32, Vec<Vec<u8>>>,
    pub report: Report,
    /// The 0xE4 options of each roster size, and when one first went out (fx-review's A314/A332 reading): the players'
    /// profiles; the largest with the places prepared after it.
    pub rosters: BTreeMap<u8, (u32, static_info::MatchOptions)>,
}

/// [`Tables`] of a recording, by the converter's own reading (the relays' copies resolved as [`finish`] does).
pub fn tables_of_file(path: &Path, notes: &[Record]) -> Result<Tables, ConvertError> {
    let mut gather = gather_file(path, notes, |_| {})?;
    gather.add_prepared_places();
    let Gather { mut report, offset, counts, copies, messages, worlds, accepted_inputs, rosters, .. } = gather;
    let mut starts = Vec::with_capacity(counts.len() + 1);
    let mut total = 0usize;
    for &count in &counts {
        starts.push(total);
        total += count as usize;
    }
    starts.push(total);
    let mut sent = vec![(0u32, 0u8); total];
    {
        let mut fill = starts.clone();
        for &(at_ms, place, id) in copies.iter() {
            let at = &mut fill[id as usize];
            sent[*at] = (at_ms, place);
            *at += 1;
        }
    }
    for id in 0..counts.len() {
        sent[starts[id]..starts[id + 1]].sort_unstable();
    }
    let times_of = |id: usize| &sent[starts[id]..starts[id + 1]];
    let mut inputs: BTreeMap<(u32, u8), InputValue> = BTreeMap::new();
    for ((time, player), bytes) in accepted_inputs {
        keep_input(&mut inputs, &mut report, time, player, &bytes);
    }
    let mut by_id: Vec<(u8, usize, &[u8])> = vec![(0, 0, &[]); counts.len()];
    for ((message_id, mask_len, payload), &id) in &messages {
        by_id[id] = (*message_id, *mask_len, payload);
    }
    let mut behind: BTreeMap<u8, Vec<u32>> = BTreeMap::new();
    for id in 0..counts.len() {
        let times = times_of(id);
        for &(at_ms, place) in times {
            let from = times.partition_point(|&(t, _)| t + LOOKBACK_MS < at_ms);
            let to = times.partition_point(|&(t, _)| t <= at_ms + NEAR_AFTER_MS);
            let others = || times[from..to].iter().filter(|&&(_, other)| other != place);
            if others().any(|&(t, _)| t + BEHIND_MS < at_ms) && !others().any(|&(t, _)| t + BEHIND_MS >= at_ms) {
                behind.entry(place).or_default().push(at_ms);
            }
        }
    }
    for signs in behind.values_mut() {
        signs.sort_unstable();
    }
    drop(sent);
    let lagging = |place: u8, at_ms: u32| {
        behind.get(&place).is_some_and(|signs| {
            let next = signs.partition_point(|&t| t + LAG_HOLD_MS < at_ms);
            signs.get(next).is_some_and(|&t| t <= at_ms + LAG_HOLD_MS)
        })
    };
    for &(at_ms, place, id) in copies.iter() {
        if lagging(place, at_ms) {
            continue;
        }
        let clock = (i64::from(at_ms) - offset).max(0) as u32;
        let (message_id, mask_len, payload) = by_id[id as usize];
        match message_id {
            0xEB => {
                if let Some(time) = resolve(payload[0], 0, clock, &mut report) {
                    keep_input(&mut inputs, &mut report, time, payload[1], &payload[2..10]);
                }
            }
            0xEC => {
                if let Some(time) = resolve(payload[0], payload[1], clock, &mut report) {
                    keep_input(&mut inputs, &mut report, time, payload[2], &payload[3..11]);
                }
            }
            0xED | 0xEE => {
                let precise = message_id == 0xEE;
                let head = if precise { 2 } else { 1 };
                if payload.len() < head + mask_len {
                    continue;
                }
                let ms = if precise { payload[1] } else { 0 };
                let Some(time) = resolve(payload[0], ms, clock, &mut report) else {
                    continue;
                };
                let mask = &payload[head..head + mask_len];
                let players: Vec<u8> = (0..(mask_len * 8) as u8).filter(|p| mask[usize::from(p / 8)] & (1 << (p % 8)) != 0).collect();
                let n = players.len();
                let rest = &payload[head + mask_len..];
                if rest.len() < 8 * n {
                    continue;
                }
                let (actions, rest) = rest.split_at(4 * n);
                let (rot_x, rot_y) = rest.split_at(2 * n);
                for (i, &player) in players.iter().enumerate() {
                    let mut bytes = [0u8; 8];
                    bytes[0..2].copy_from_slice(&rot_x[2 * i..2 * i + 2]);
                    bytes[2..4].copy_from_slice(&rot_y[2 * i..2 * i + 2]);
                    bytes[4..8].copy_from_slice(&actions[4 * i..4 * i + 4]);
                    keep_input(&mut inputs, &mut report, time, player, &bytes);
                }
            }
            _ => {}
        }
    }
    report.inputs = inputs.len();
    report.world_times = worlds.len();
    Ok(Tables { inputs, worlds, report, rosters })
}

/// The start of the tick a time is in; here for the CLI's summary.
pub fn tick_of(time: u32) -> u32 {
    time / super::sur::TICK_MS
}

#[cfg(test)]
mod tests {
    use super::*;
    use survarium::v026g::dictionary::PROFILE_SLOTS;
    use survarium::v026g::match_msgs::static_info::{
        MatchItem, MatchKit, MatchOptions, MatchProfile, NO_PROTECTION, SCORE_EVENTS, StaticInfo,
    };
    use survarium::v026g::match_msgs::upload;

    fn profile(name: &str, team: u8) -> MatchProfile {
        MatchProfile {
            team,
            name: name.into(),
            clan_tag: String::new(),
            protection: NO_PROTECTION,
            kits: vec![MatchKit::empty(1, "kit")],
            items: vec![MatchItem::default()],
            squad: 0,
            face: survarium::v026g::faces::Face::DEFAULT,
            notice: survarium::v026g::match_msgs::static_info::Notice::Skipped,
        }
    }

    fn note(at_ms: u32, json: &str) -> Record {
        Record {
            kind: NOTE,
            place: 0xFF,
            at_ms,
            bytes: json.as_bytes().to_vec(),
        }
    }

    /// `seq rseq ack0 id [x] payload`, a single datagram.
    fn datagram(kind: u8, place: u8, at_ms: u32, id: u8, x: Option<u8>, payload: &[u8]) -> Record {
        let mut bytes = vec![0, 0, 0, id];
        bytes.extend(x);
        bytes.extend_from_slice(payload);
        Record {
            kind,
            place,
            at_ms,
            bytes,
        }
    }

    fn relay(tick: u8, player: u8, rotation: [u8; 4], actions: u32) -> Vec<u8> {
        let mut payload = vec![tick, player];
        payload.extend(rotation);
        payload.extend(actions.to_le_bytes());
        payload
    }

    /// The map of the recordings here: a match of two teams (places on
    /// teams 0 and 1), the first battery map.
    fn battery_map() -> &'static survarium::v026g::maps::MapMode {
        survarium::v026g::maps::playable_in(survarium::v026g::maps::GameMode::Batteries)
            .next()
            .expect("the game has battery maps")
    }

    /// Two places, a match clock 1300 ms behind the recording.
    fn recording() -> Vec<Record> {
        let map = battery_map();
        let options = MatchOptions {
            players: vec![profile("a", 0), profile("b", 1)],
            map: survarium::v026g::maps::MatchMap::of(map.id).unwrap(),
            match_id: 1,
            match_level: 1,
            score_weights: [0.0; SCORE_EVENTS],
            privacy: static_info::Privacy::Public,
            ladder: None,
            factions: None,
            start: static_info::Start::Countdown,
        };
        let info = StaticInfo::new(&options, Dictionary::shared()).unwrap();
        let mut records = vec![
            note(
                0,
                &format!(
                    r#"{{"note":"header","map":"{}","map_id":{},"mode":{},"match_id":"0x1","accepted_worlds":true,"places":[{{"place":0}},{{"place":1}}]}}"#,
                    map.name, map.id, map.mode.rules()
                ),
            ),
            note(1350, r#"{"note":"clock","match_ms":50}"#),
        ];
        for place in 0..2u8 {
            records.push(datagram(
                OUT,
                place,
                1400,
                0xE4,
                Some(0),
                &info.payload(place).unwrap(),
            ));
        }
        // Both places hear of the entries; place 1 also hears the leave of 0.
        for place in 0..2u8 {
            records.push(datagram(OUT, place, 1700, 0xE9, None, &[8, 0]));
        }
        // Player 1's input at 1000 ms (tick 20), twice to place 0 (a copy),
        // player 0's at 1050 ms (tick 21) to place 1; one more of player 1
        // at 1000 ms + 7 ms through 0xEC.
        records.push(datagram(
            OUT,
            0,
            2400,
            0xEB,
            None,
            &relay(20, 1, [1, 2, 3, 4], 0x10),
        ));
        records.push(datagram(
            OUT,
            0,
            2450,
            0xEB,
            None,
            &relay(20, 1, [1, 2, 3, 4], 0x10),
        ));
        records.push(datagram(
            OUT,
            1,
            2420,
            0xEB,
            None,
            &relay(21, 0, [5, 6, 7, 8], 0x20),
        ));
        let mut precise = vec![20, 7, 1];
        precise.extend([9, 9, 9, 9]);
        precise.extend(0x30u32.to_le_bytes());
        records.push(datagram(OUT, 0, 2460, 0xEC, None, &precise));
        // A kit choice, and a leave at tick 40 (a farewell to the leaver
        // itself is not one).
        records.push(datagram(OUT, 0, 2500, 0xF3, None, &[22, 1, 3]));
        records.push(datagram(OUT, 0, 2600, 0xEA, None, &[40, 1]));
        records.push(datagram(OUT, 1, 2600, 0xEA, None, &[0, 1]));
        // Worlds at 50 ms and 1050 ms, uploaded by place 0 and taken.
        for (time, fill) in [(50u32, 1u8), (1050, 2)] {
            records.extend(taken_upload(0, 3000 + time, time, &vec![fill; 700]));
        }
        records
    }

    /// The chunks of `place`'s upload of `body`, a world at `time`, and the
    /// server's record that it took it as the match's world.
    fn taken_upload(place: u8, at_ms: u32, time: u32, body: &[u8]) -> Vec<Record> {
        let mut records = upload_chunks(place, at_ms, time, body);
        records.push(Record {
            kind: ACCEPTED_WORLD,
            place: record::NO_PLACE,
            at_ms,
            bytes: AcceptedWorld::of(time, body).to_bytes().to_vec(),
        });
        records
    }

    /// The chunks of `place`'s upload of `body`, a world at `time`.
    fn upload_chunks(place: u8, at_ms: u32, time: u32, body: &[u8]) -> Vec<Record> {
        upload::split(time, body)
            .unwrap()
            .iter()
            .map(|chunk| datagram(IN, place, at_ms, 0xE0, None, chunk))
            .collect()
    }

    #[test]
    fn a_maps_replay_is_its_options_and_config_with_nobody_in_it() {
        let map = survarium::v026g::maps::MatchMap::of(battery_map().id).unwrap();
        let file = of_map(map, 60_000).unwrap();
        let verified = sur::verify(&file).unwrap();
        assert_eq!((verified.start_ms, verified.end_ms, verified.records), (50, 60_050, 2));
        assert!(verified.key_frames.is_empty());
        let chunks = sur::chunks(&file).unwrap();
        let options = lzma2::unpack(chunks[1].1, 0x578A0).unwrap();
        let parsed = static_info::parse_options(&options, Dictionary::shared()).unwrap();
        assert_eq!(parsed.map, map);
        assert_eq!(parsed.players.len(), 1);
    }

    #[test]
    fn solo_pve_keeps_the_humans_accepted_actions_and_kit_without_another_client() {
        let mut records = recording();
        // Only place 0 has a client. Its own action at 1050 had only been
        // relayed to place 1; the bot's actions to place 0 remain available.
        records.retain(|r| r.kind != OUT || r.place == 0);
        let mut accepted = 1057u32.to_le_bytes().to_vec();
        accepted.extend([5, 6, 7, 8]);
        accepted.extend(0x8000_0020u32.to_le_bytes());
        records.push(Record {
            kind: ACCEPTED_INPUT,
            place: 0,
            at_ms: 2420,
            bytes: accepted,
        });
        let mut kit = 1100u32.to_le_bytes().to_vec();
        kit.push(2);
        records.push(Record {
            kind: ACCEPTED_PROFILE,
            place: 0,
            at_ms: 2500,
            bytes: kit,
        });
        // Raw incoming actions are not an acceptance record (may be late,
        // invalid or discarded). They must not manufacture replay actions.
        records.push(datagram(
            IN,
            0,
            2500,
            0xDB,
            None,
            &[22, 1, 2, 3, 4, 99, 0, 0, 0],
        ));
        let (file, report) = convert(&records, b"config", Settings::default()).unwrap();
        assert_eq!(report.inputs, 3);
        let chunks = sur::chunks(&file).unwrap();
        let events = sur::read_body(&lzma2::unpack(chunks[2].1, 1 << 20).unwrap()).unwrap();
        let inputs: Vec<_> = events
            .iter()
            .flat_map(|r| {
                r.event
                    .inputs
                    .iter()
                    .map(move |(place, input)| (r.event.time, *place, input.actions))
            })
            .collect();
        assert_eq!(inputs, [(1000, 1, 0x10), (1007, 1, 0x30), (1057, 0, 0x20)]);
        let kits: Vec<_> = events
            .iter()
            .flat_map(|r| r.event.profiles.clone())
            .collect();
        assert!(kits.contains(&(0, 2)));
    }

    #[test]
    fn accepted_actions_and_network_copies_become_one_replay_action() {
        let mut records = recording();
        let mut bytes = 1050u32.to_le_bytes().to_vec();
        bytes.extend([5, 6, 7, 8]);
        bytes.extend(0x20u32.to_le_bytes());
        records.push(Record {
            kind: ACCEPTED_INPUT,
            place: 0,
            at_ms: 2420,
            bytes,
        });
        let (_, report) = convert(&records, b"config", Settings::default()).unwrap();
        assert_eq!(report.inputs, 3);
        assert_eq!(report.input_conflicts, 0);
        assert_eq!(report.input_copies, 2);
    }

    #[test]
    fn malformed_accepted_actions_are_not_played() {
        let mut records = recording();
        records.extend([
            Record {
                kind: ACCEPTED_INPUT,
                place: 0,
                at_ms: 2420,
                bytes: vec![0; 11],
            },
            Record {
                kind: ACCEPTED_INPUT,
                place: 255,
                at_ms: 2420,
                bytes: vec![0; 12],
            },
            Record {
                kind: ACCEPTED_PROFILE,
                place: 0,
                at_ms: 2420,
                bytes: vec![0; 6],
            },
        ]);
        let (_, report) = convert(&records, b"config", Settings::default()).unwrap();
        assert_eq!(report.inputs, 3);
        assert_eq!(report.unparsed, 3);
    }

    #[test]
    fn scheduled_entries_do_not_shift_the_recorded_match_clock() {
        let entries = [
            note(3100, r#"{"note":"entered","match_ms":2100}"#),
            note(4100, r#"{"note":"entered","match_ms":3100}"#),
        ];
        assert_eq!(clock_offset(&entries), Some(1000));
        let mut records = entries.to_vec();
        records.push(note(1350, r#"{"note":"clock","match_ms":50}"#));
        assert_eq!(clock_offset(&records), Some(1300));
    }

    #[test]
    fn a_recording_becomes_a_checked_file() {
        let records = recording();
        let config = b"config bytes";
        for coding in [Coding::Stored, Coding::Packed] {
            let settings = Settings {
                coding,
                key_frame_every_ms: 10_000,
                drop_key_frames: Vec::new(),
                keep_key_frames: None,
                first_key_frame_only: false,
            };
            let (file, report) = convert(&records, config, settings).unwrap();
            assert_eq!(report.clock_offset_ms, 1300);
            assert_eq!(report.inputs, 3);
            assert_eq!(report.input_copies, 1);
            assert_eq!(report.unparsed, 0, "{:?}", report.unparsed_why);
            assert_eq!(report.roster, 2);
            assert_eq!(report.worlds_complete, 2);
            let verified = sur::verify(&file).unwrap();
            assert_eq!(verified.start_ms, 50);
            assert_eq!(
                verified.key_frames.iter().map(|k| k.0).collect::<Vec<_>>(),
                [50]
            );
            let chunks = sur::chunks(&file).unwrap();
            let body = lzma2::unpack(chunks[2].1, 1 << 20).unwrap();
            let events = sur::read_body(&body).unwrap();
            let seen: Vec<(u8, u32)> = events.iter().map(|r| (r.kind, r.event.time)).collect();
            // marker, enter at 400 (tick 8), input of 1 at 1000 and its
            // precise one at 1007, the kit choice at 1100, the input of 0
            // at 1050, the leave at 2000; each tick closed.
            assert_eq!(seen[0], (4, 50));
            assert_eq!(seen[1], (5 + 4, 400));
            let inputs: Vec<_> = events
                .iter()
                .flat_map(|r| {
                    r.event
                        .inputs
                        .iter()
                        .map(move |i| (r.event.time, i.0, i.1.actions))
                })
                .collect();
            assert_eq!(inputs, [(1000, 1, 0x10), (1007, 1, 0x30), (1050, 0, 0x20)]);
            let profiles: Vec<_> = events
                .iter()
                .flat_map(|r| r.event.profiles.clone())
                .collect();
            assert_eq!(profiles, [(1, 3)]);
            let leaves: Vec<_> = events
                .iter()
                .filter(|r| r.event.leave != 0)
                .map(|r| (r.event.time, r.event.leave))
                .collect();
            assert_eq!(leaves, [(2000, 2)]);
        }
    }

    /// `(time, player, actions)` of every input in a file.
    fn inputs_of(file: &[u8]) -> Vec<(u32, u8, u32)> {
        let chunks = sur::chunks(file).unwrap();
        let body = lzma2::unpack(chunks[2].1, 1 << 20).unwrap();
        sur::read_body(&body)
            .unwrap()
            .iter()
            .flat_map(|r| {
                r.event
                    .inputs
                    .iter()
                    .map(move |i| (r.event.time, i.0, i.1.actions))
            })
            .collect()
    }

    #[test]
    fn a_copy_from_a_backed_up_link_is_not_read_as_another_tick() {
        let mut records = recording();
        // Player 0's input of 1050 ms (tick 21) reaches place 0 18.6 s
        // after place 1 got it: read against that clock its tick byte is
        // 13 850 ms, a time the server never meant.
        records.push(datagram(
            OUT,
            0,
            21_000,
            0xEB,
            None,
            &relay(21, 0, [5, 6, 7, 8], 0x20),
        ));
        let (file, report) = convert(&records, b"config", Settings::default()).unwrap();
        assert_eq!(
            inputs_of(&file),
            [(1000, 1, 0x10), (1007, 1, 0x30), (1050, 0, 0x20)]
        );
        assert_eq!(report.lagging_copies, BTreeMap::from([(0, 1)]));
        assert_eq!(report.messages_lost, 0);
        assert_eq!(report.input_conflicts, 0);
    }

    #[test]
    fn the_flag_bit_of_an_input_is_not_an_action() {
        let mut records = recording();
        records.push(datagram(
            OUT,
            0,
            2470,
            0xEB,
            None,
            &relay(22, 1, [1, 2, 3, 4], 0x8000_0010),
        ));
        let (file, report) = convert(&records, b"config", Settings::default()).unwrap();
        assert!(inputs_of(&file).contains(&(1100, 1, 0x10)));
        assert_eq!(report.flagged_inputs, 1);
    }

    #[test]
    fn a_growing_roster_reads_masks_of_twenty() {
        let mut records = recording();
        let mut header: serde_json::Value = serde_json::from_slice(&records[0].bytes).unwrap();
        header["growing_roster"] = true.into();
        records[0].bytes = serde_json::to_vec(&header).unwrap();
        // 0xED at tick 23: players 0 and 1, a mask of three bytes, the
        // actions, then the first and the second halves of the rotations.
        let mut payload = vec![23, 0b11, 0, 0];
        payload.extend(0x40u32.to_le_bytes());
        payload.extend(0x41u32.to_le_bytes());
        payload.extend([1, 2, 5, 6]);
        payload.extend([3, 4, 7, 8]);
        records.push(datagram(OUT, 0, 2480, 0xED, None, &payload));
        let (file, report) = convert(&records, b"config", Settings::default()).unwrap();
        assert!(report.growing_roster);
        assert_eq!(report.unparsed, 0, "{:?}", report.unparsed_why);
        let inputs = inputs_of(&file);
        assert!(inputs.contains(&(1150, 0, 0x40)), "{inputs:?}");
        assert!(inputs.contains(&(1150, 1, 0x41)), "{inputs:?}");
    }

    fn item(name: &str) -> u16 {
        Dictionary::shared().item_named(name).unwrap().dict_id
    }

    /// A kit slot that takes `dict_id`, other than those `taken`.
    fn slot_for(dict_id: u16, taken: &[usize]) -> usize {
        (0..PROFILE_SLOTS)
            .find(|&slot| !taken.contains(&slot) && Dictionary::shared().fits(dict_id, slot as u8))
            .unwrap()
    }

    /// Two grenades and a trap in the first kit, the same two grenades in
    /// the second: five game objects, though the stacks hold 10 and 7.
    fn armed(name: &str, team: u8) -> MatchProfile {
        let (grenade, trap) = (item("rgd-5"), item("base_trap"));
        let stack = |dict_id: u16, count: u32| MatchItem {
            instance_id: 100 + u32::from(dict_id),
            dict_id,
            condition_or_stack: count,
            ..MatchItem::default()
        };
        let grenades = slot_for(grenade, &[]);
        let traps = slot_for(trap, &[grenades]);
        let mut first = MatchKit::empty(1, "a");
        first.slots[grenades] = Some((0, 2));
        first.slots[traps] = Some((1, 1));
        let mut second = MatchKit::empty(2, "b");
        second.slots[grenades] = Some((0, 2));
        MatchProfile {
            kits: vec![first, second],
            items: vec![stack(grenade, 10), stack(trap, 7)],
            ..profile(name, team)
        }
    }

    #[test]
    fn a_kit_has_a_game_object_for_each_grenade_and_trap_of_its_slots() {
        assert_eq!(kit_objects(&armed("c", 0)), 5);
        assert_eq!(kit_objects(&profile("a", 0)), 0);
    }

    #[test]
    fn zero_bytes_in_front_are_found_past_later_changes() {
        let before: Vec<u8> = [4, 0xFF].into_iter().chain(1..=20).collect();
        let with = |zeros: usize, rest: &[u8]| [vec![0; zeros], rest.to_vec()].concat();
        assert_eq!(front_zeros(&before, &with(3, &before)), Some((3, true)));
        // A grenade thrown further on: a byte changed, eight more.
        let mut changed = before.clone();
        changed[15] = 2;
        changed.splice(16..16, [9; 8]);
        assert_eq!(front_zeros(&before, &with(3, &changed)), Some((3, false)));
        assert_eq!(front_zeros(&before, &before), None);
        assert_eq!(front_zeros(&before, &changed), None);
        // Objects that begin with zero bytes already.
        let zeros_first = with(2, &before);
        assert_eq!(
            front_zeros(&zeros_first, &with(1, &zeros_first)),
            Some((1, true))
        );
        // Too little agrees past the zeros.
        let mut early = with(1, &before);
        early[5] = 0x55;
        assert_eq!(front_zeros(&before, &early), None);
    }

    /// A world with no player and `objects`.
    fn world(objects: &[u8]) -> Vec<u8> {
        snapshot::Sections {
            active_clients_mask: 0,
            players: &[],
            bullets: &[],
            statistics: &[],
            objects,
            physics: &[],
            rules: &[],
            effects: &[],
        }
        .to_body()
        .unwrap()
    }

    /// The first world's objects, before a late joiner's install.
    fn map_objects() -> Vec<u8> {
        [4, 0xFF].into_iter().chain(1..=20).collect()
    }

    /// [`recording`] whose roster grows: place 2 ([`armed`]) is offered at
    /// match time 18 700 ms and enters at 25 000 ms; the worlds every 5 s
    /// get `zeros` zero bytes in front of their objects at 20 050 ms, and a
    /// grenade of the map thrown at once unless `exact`.
    fn late_recording(zeros: usize, exact: bool) -> Vec<Record> {
        let mut records: Vec<Record> = recording()
            .into_iter()
            .filter(|r| r.kind != IN && r.kind != ACCEPTED_WORLD)
            .collect();
        let mut header: serde_json::Value = serde_json::from_slice(&records[0].bytes).unwrap();
        header["growing_roster"] = true.into();
        records[0].bytes = serde_json::to_vec(&header).unwrap();
        let map = battery_map();
        let options = MatchOptions {
            players: vec![profile("a", 0), profile("b", 1), armed("c", 0)],
            map: survarium::v026g::maps::MatchMap::of(map.id).unwrap(),
            match_id: 1,
            match_level: 1,
            score_weights: [0.0; SCORE_EVENTS],
            privacy: static_info::Privacy::Public,
            ladder: None,
            factions: None,
            start: static_info::Start::Countdown,
        };
        let info = StaticInfo::new(&options, Dictionary::shared()).unwrap();
        for place in 0..3u8 {
            records.push(datagram(
                OUT,
                place,
                20_000,
                0xE4,
                Some(1),
                &info.payload(place).unwrap(),
            ));
        }
        // Tick 500 is byte 244.
        for place in 0..2u8 {
            records.push(datagram(OUT, place, 26_400, 0xE9, None, &[244, 2]));
        }
        let before = map_objects();
        let mut after = vec![0; zeros];
        after.extend(&before);
        if !exact {
            let last = after.len() - 1;
            after[last] = 0x77;
        }
        for time in (50..=30_050u32).step_by(5_000) {
            let objects = if time < 20_050 { &before } else { &after };
            records.extend(taken_upload(0, 1_300 + time + 500, time, &world(objects)));
        }
        records
    }

    /// `(time, world)` of every key frame of a file.
    fn key_frame_worlds(file: &[u8]) -> Vec<(u32, Vec<u8>)> {
        let chunks = sur::chunks(file).unwrap();
        let frames = chunks
            .iter()
            .find(|(id, _)| *id == sur::chunk::KEY_FRAMES)
            .unwrap()
            .1;
        let table = lzma2::unpack(&frames[2..], 1 << 26).unwrap();
        let mut out = Vec::new();
        let mut at = 0;
        while at < table.len() {
            let len = usize::from(u16::from_le_bytes([table[at], table[at + 1]]));
            let data = &table[at + 6..at + 6 + len];
            let time = u32::from_le_bytes(data[..4].try_into().unwrap());
            out.push((time, data[4..].to_vec()));
            at += 6 + len;
        }
        out
    }

    /// `(time, game objects)` of every key frame of a file.
    fn key_frame_objects(file: &[u8]) -> Vec<(u32, Vec<u8>)> {
        key_frame_worlds(file)
            .into_iter()
            .map(|(time, world)| {
                let objects = snapshot::Sections::walk(&world).unwrap().objects.to_vec();
                (time, objects)
            })
            .collect()
    }

    /// A key frame wherever there is a world.
    fn every_world() -> Settings {
        Settings {
            key_frame_every_ms: 0,
            ..Settings::default()
        }
    }

    /// What a modified game uploads to put a world into the replay: one of
    /// a time no game is at, sent unasked (before the match's first, so it
    /// would be key frame 0), and three of a time the others uploaded, to
    /// outnumber their world; each upload of a time again after 16 others
    /// (a place's reassembler takes a time again once it forgot it). The
    /// live server ignores all of them (S5, S7). `FORGED` in all.
    fn forged_uploads(records: &mut Vec<Record>) {
        records.extend(upload_chunks(1, 2_000, 0, &[0xFF; 900]));
        let mut others = (0..).map(|n| 100_000 + 50 * n);
        for copy in 0..3 {
            if copy > 0 {
                for time in others.by_ref().take(16) {
                    records.extend(upload_chunks(1, 4_000, time, &[0xDD; 900]));
                }
            }
            records.extend(upload_chunks(1, 4_000, 1050, &[0xEE; 900]));
        }
    }

    /// The uploads [`forged_uploads`] adds.
    const FORGED: usize = 1 + 3 + 2 * 16;

    #[test]
    fn an_upload_the_server_did_not_take_is_no_key_frame() {
        let clean = recording();
        let mut forged = clean.clone();
        forged_uploads(&mut forged);
        let (clean_file, _) = convert(&clean, b"config", every_world()).unwrap();
        let (file, report) = convert(&forged, b"config", every_world()).unwrap();
        assert_eq!(report.worlds_from, WorldsSource::Accepted);
        assert_eq!(report.worlds_complete, 2 + FORGED);
        assert_eq!(report.worlds_untaken, FORGED);
        assert_eq!(report.first_world_ms, Some(50));
        assert_eq!(
            key_frame_worlds(&file),
            [(50, vec![1; 700]), (1050, vec![2; 700])]
        );
        assert_eq!(file, clean_file, "the forged uploads change nothing");
    }

    #[test]
    fn a_recording_with_no_world_the_server_took_is_no_replay() {
        let mut records = recording();
        records.retain(|r| r.kind != ACCEPTED_WORLD);
        forged_uploads(&mut records);
        assert!(matches!(
            convert(&records, b"config", Settings::default()),
            Err(ConvertError::NoWorlds)
        ));
    }

    /// [`recording`] as the server recorded before [`AcceptedWorld`]: no
    /// such records, a header without `accepted_worlds`, and worlds of the
    /// scripted games, which pass the world check.
    fn older_recording() -> (Vec<Record>, [Vec<u8>; 2]) {
        let mut records: Vec<Record> = recording()
            .into_iter()
            .filter(|r| r.kind != IN && r.kind != ACCEPTED_WORLD)
            .collect();
        let mut header: serde_json::Value = serde_json::from_slice(&records[0].bytes).unwrap();
        header.as_object_mut().unwrap().remove("accepted_worlds");
        records[0].bytes = serde_json::to_vec(&header).unwrap();
        let sim = super::super::scripted::Sim::new(2, battery_map().id);
        let worlds = [sim.world(50), sim.world(1050)];
        for (time, world) in [50, 1050].into_iter().zip(&worlds) {
            records.extend(upload_chunks(0, 3000 + time, time, world));
        }
        (records, worlds)
    }

    #[test]
    fn an_older_recordings_uploads_are_key_frames_only_past_the_world_check() {
        let (clean, [first, second]) = older_recording();
        let mut forged = clean.clone();
        forged_uploads(&mut forged);
        let (clean_file, clean_report) = convert(&clean, b"config", every_world()).unwrap();
        assert_eq!(clean_report.worlds_untaken, 0, "{:?}", clean_report.refusals);
        let (file, report) = convert(&forged, b"config", every_world()).unwrap();
        assert_eq!(report.worlds_from, WorldsSource::Checked);
        assert_eq!(report.worlds_untaken, FORGED);
        // Each different body of a time is checked once; the first few
        // refusals are listed.
        let refused: Vec<u32> = report.refusals.iter().map(|(time, _)| *time).collect();
        assert_eq!(refused[..3], [0, 1050, 100_000]);
        assert_eq!(refused.len(), MAX_REFUSALS);
        assert_eq!(key_frame_worlds(&file), [(50, first), (1050, second)]);
        assert_eq!(file, clean_file, "the forged uploads change nothing");
    }

    #[test]
    fn an_older_recording_with_no_world_past_the_check_is_no_replay() {
        let (mut records, _) = older_recording();
        records.retain(|r| r.kind != IN);
        forged_uploads(&mut records);
        assert!(matches!(
            convert(&records, b"config", Settings::default()),
            Err(ConvertError::NoWorlds)
        ));
    }

    /// A game that played a battery match before names its finders in the first world; the server
    /// hands out one where nobody found anything, and records that one (`Game::forget_earlier_finders`).
    /// The replay starts from the world the games had: that one, or, in a recording of a server that
    /// handed it out as it came, the uploaded one.
    #[test]
    fn a_replay_starts_from_the_first_world_as_the_server_handed_it_out() {
        let (mut records, [clean, second]) = older_recording();
        let mut game = super::super::scripted::Sim::new(2, battery_map().id);
        game.battery_book.finders = vec![1, 13, 0, 4, 4, 0, 7, 2, 0, 1];
        let uploaded = game.world(50);
        assert_ne!(uploaded, clean);
        let mut header: serde_json::Value = serde_json::from_slice(&records[0].bytes).unwrap();
        header["accepted_worlds"] = true.into();
        records[0].bytes = serde_json::to_vec(&header).unwrap();
        records.retain(|record| record.kind != IN);
        for (handed_out, first) in [(&clean, &clean), (&uploaded, &uploaded)] {
            let mut records = records.clone();
            records.extend(upload_chunks(0, 3050, 50, &uploaded));
            for (time, world) in [(50, handed_out), (1050, &second)] {
                records.push(Record {
                    kind: ACCEPTED_WORLD,
                    place: record::NO_PLACE,
                    at_ms: 3000 + time,
                    bytes: AcceptedWorld::of(time, world).to_bytes().to_vec(),
                });
            }
            records.extend(upload_chunks(0, 4050, 1050, &second));
            // Neither world is one the server took at another time.
            records.extend(upload_chunks(0, 5050, 2050, &uploaded));
            let (file, report) = convert(&records, b"config", every_world()).unwrap();
            assert_eq!(report.worlds_untaken, 1);
            assert_eq!(key_frame_worlds(&file), [(50, first.clone()), (1050, second.clone())]);
        }
    }

    /// Recorded battery matches (`SRP_BATTERY_RECORDINGS`: `.srprec` files, `:`-joined) of a server of before it forgot
    /// old finders: the replay of each, and of the same recording had the server forgotten them. They differ in the first
    /// key frame's finders alone. Prints the first one's hash, to compare with another converter's.
    #[test]
    #[ignore = "needs SRP_BATTERY_RECORDINGS (recorded battery matches) and SRP_GAME_DATA; run alone"]
    fn recorded_matches_replay_from_the_first_world_as_it_was_handed_out() {
        use sha2::Digest as _;
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
        for path in std::env::var("SRP_BATTERY_RECORDINGS").expect("SRP_BATTERY_RECORDINGS").split(':') {
            let mut records = record::read(Path::new(path)).unwrap();
            let map_id = header(&records).unwrap()["map_id"].as_u64().unwrap() as u16;
            let Some(map) = maps::MatchMap::of(maps::MapId::new(map_id)).map(maps::MatchMap::map) else {
                println!("{path}: this game data has no map {map_id} to play");
                continue;
            };
            let forgotten = |time: u32, body: &[u8]| {
                let batteries = map.victory_items_count as usize;
                snapshot::decode(time, body, MAX_PLAYERS, map.mode.rules(), batteries).unwrap().with_nothing_found()
            };
            let (file, report) = match convert(&records, b"config", Settings::default()) {
                Err(ConvertError::NoOptions) => {
                    println!("{path}: this game data does not read its players' kits");
                    continue;
                }
                converted => converted.unwrap(),
            };
            println!("{path} {:x}", sha2::Sha256::digest(&file));
            let played = key_frame_worlds(&file);
            let (time, first) = &played[0];
            let Some(handed_out) = forgotten(*time, first) else {
                println!("{path}: its first world names no finder");
                continue;
            };

            let mut changed = 0;
            let uploads: Vec<Vec<u8>> = tables_of_file(Path::new(path), &records).unwrap().worlds.remove(time).unwrap();
            for record in records.iter_mut().filter(|record| record.kind == ACCEPTED_WORLD) {
                let world = AcceptedWorld::parse(&record.bytes).unwrap();
                if let Some(taken) = uploads.iter().find(|body| AcceptedWorld::of(*time, body) == world) {
                    record.bytes = AcceptedWorld::of(*time, &forgotten(*time, taken).unwrap()).to_bytes().to_vec();
                    changed += 1;
                }
            }
            assert_eq!(changed, 1, "{path}");
            let (file, now) = convert(&records, b"config", Settings::default()).unwrap();
            sur::verify(&file).unwrap();
            let frames = key_frame_worlds(&file);
            assert_eq!(frames[0], (*time, handed_out), "{path}");
            assert_eq!(frames[1..], played[1..], "{path}");
            assert_eq!((now.inputs, now.roster_events), (report.inputs, report.roster_events), "{path}");
            println!("{path}: the same but for the first world's finders, {} key frames", frames.len());
        }
    }

    #[test]
    fn an_accepted_world_record_reads_back() {
        let world = AcceptedWorld::of(1050, &[2; 700]);
        assert_eq!(AcceptedWorld::parse(&world.to_bytes()), Some(world));
        assert_eq!(AcceptedWorld::parse(&world.to_bytes()[1..]), None);
    }

    #[test]
    fn key_frames_before_a_late_install_get_the_joiners_objects_counted_from_its_kits() {
        let (file, report) =
            convert(&late_recording(5, false), b"config", Settings::default()).unwrap();
        assert_eq!(report.roster_events.last(), Some(&(25_000, 'E', 2)));
        assert_eq!(report.installs, [(2, 20_050, 5)]);
        assert_eq!(report.installs_exact, 0);
        assert!(report.installs_unsure.is_empty());
        assert_eq!(report.dropped_unsure_key_frames, 0);
        assert_eq!(report.padded_key_frames, 2);
        let padded = [vec![0; 5], map_objects()].concat();
        let frames = key_frame_objects(&file);
        let times: Vec<u32> = frames.iter().map(|f| f.0).collect();
        assert_eq!(times, [50, 10_050, 20_050, 30_050]);
        for (time, objects) in &frames[..2] {
            assert_eq!(*objects, padded, "{time}");
        }
        for (time, objects) in &frames[2..] {
            assert_eq!(objects[..5], [0; 5], "{time}");
            assert_eq!(objects.len(), padded.len(), "{time}");
        }
    }

    #[test]
    fn an_install_no_kit_count_explains_leaves_out_the_key_frames_while_it_was_due() {
        let (file, report) =
            convert(&late_recording(4, true), b"config", Settings::default()).unwrap();
        assert!(report.installs.is_empty());
        assert_eq!(report.installs_unsure, [2]);
        assert!(
            report.notes.iter().any(|n| n.contains("4 zero bytes")),
            "{:?}",
            report.notes
        );
        // From the 0xE4 that offered place 2 (17 700 ms) to its entry.
        assert_eq!(report.dropped_unsure_key_frames, 1);
        let frames = key_frame_objects(&file);
        let times: Vec<u32> = frames.iter().map(|f| f.0).collect();
        assert_eq!(times, [50, 10_050, 30_050]);
        // Before the span the viewer's five objects are given; after the
        // entry the world is as the games had it.
        assert_eq!(frames[0].1, [vec![0; 5], map_objects()].concat());
        assert_eq!(frames[2].1, [vec![0; 4], map_objects()].concat());
    }

    /// [`late_recording`] whose games were told of place 2 by the 0xE4 that
    /// prepares it, and the 0xE4 with the grown roster, which is not in it.
    fn prepared_recording() -> (Vec<Record>, Record) {
        let mut records = late_recording(5, false);
        let options: Vec<usize> = (0..records.len())
            .filter(|&i| records[i].kind == OUT && records[i].at_ms == 20_000)
            .collect();
        assert_eq!(options.len(), 3);
        let own = records.remove(options[2]);
        let prepare = late_join::Prepare {
            proposal: late_join::Proposal {
                match_id: 1,
                serial: 1,
                place: 2,
            },
            profile: armed("c", 0),
        }
        .encode(Dictionary::shared())
        .unwrap();
        for (place, &at) in options[..2].iter().enumerate() {
            records[at] = datagram(OUT, place as u8, 20_000, 0xE4, Some(1), &prepare);
        }
        (records, own)
    }

    /// A new bot's place has no game that comes for a 0xE4: the file is the
    /// one a game of its own would have given, its place in the options and
    /// its objects in the key frames before its install.
    #[test]
    fn a_place_no_game_came_for_is_in_the_replay_by_its_prepare() {
        let (records, own) = prepared_recording();
        let (file, report) = convert(&records, b"config", Settings::default()).unwrap();
        assert_eq!((report.roster, report.late_joiners), (3, 1));
        assert_eq!(report.installs, [(2, 20_050, 5)]);
        assert_eq!(report.padded_key_frames, 2);
        let own_game = [records, vec![own]].concat();
        let (with_its_game, _) = convert(&own_game, b"config", Settings::default()).unwrap();
        assert_eq!(file, with_its_game);
    }

    /// Options no match could be sent now, a kit with a gap as recordings from before 2026-11-07 may hold: the recording
    /// is read as its games' 0xE4s had it.
    #[test]
    fn a_recording_whose_options_cannot_be_written_anew_converts_without_the_place() {
        let (records, _) = prepared_recording();
        let mut gather = Gather::new(&records).unwrap();
        for record in &records {
            gather.push(record.borrowed());
        }
        let mut gapped = armed("a", 0);
        gapped.kits[0].slots = [None; PROFILE_SLOTS];
        gapped.kits[0].slots[14] = Some((0, 2));
        gather.rosters.get_mut(&2).unwrap().1.players[0] = gapped;
        let (_, report) = gather.finish(b"config", Settings::default()).unwrap();
        assert_eq!(report.roster, 2);
        let gap = static_info::StaticInfoError::PocketGap { player: 0, kit: 0, slot: 13 }.to_string();
        let told = |note: &String| note.starts_with("places 2 to 2 were prepared") && note.contains(&gap);
        assert!(report.notes.iter().any(told), "{:?}", report.notes);
    }

    /// The check of recorded worlds has the place too: a world can name it.
    #[test]
    fn a_place_no_game_came_for_is_in_the_roster_worlds_are_checked_with() {
        let (records, _) = prepared_recording();
        let mut raw = Vec::new();
        for record in &records {
            raw.extend([record.kind, record.place]);
            raw.extend(record.at_ms.to_le_bytes());
            raw.extend((record.bytes.len() as u32).to_le_bytes());
            raw.extend(&record.bytes);
        }
        let packed = lzma2::packed(&raw);
        let mut file = record::MAGIC.to_vec();
        file.extend((packed.len() as u32).to_le_bytes());
        file.extend((raw.len() as u32).to_le_bytes());
        file.extend(&packed);
        let path = std::env::temp_dir().join(format!("srp-prepared-place-{}.srprec", std::process::id()));
        std::fs::write(&path, file).unwrap();
        let read = crate::v026g::world_check::read_recording(&path);
        std::fs::remove_file(&path).unwrap();
        let read = read.unwrap();
        assert_eq!((read.initial_players, read.unparsed_options), (Some(2), 0));
        assert_eq!(read.roster().unwrap().profiles.last(), Some(&armed("c", 0)));
    }

    /// The games of the match are told of a late place when it is taken
    /// (the 0xE4 that prepares it) and install it then; its own game got
    /// its 0xE4 here 4.5 s later, after the worlds had its objects.
    #[test]
    fn an_install_is_looked_for_from_the_places_prepare_not_its_own_games_options() {
        let (mut records, own) = prepared_recording();
        records.push(Record { at_ms: 24_500, ..own });
        let (file, report) = convert(&records, b"config", Settings::default()).unwrap();
        assert_eq!(report.installs, [(2, 20_050, 5)]);
        assert!(report.installs_unsure.is_empty());
        assert_eq!(report.dropped_unsure_key_frames, 0);
        let frames = key_frame_objects(&file);
        let times: Vec<u32> = frames.iter().map(|f| f.0).collect();
        assert_eq!(times, [50, 10_050, 20_050, 30_050]);
        for (time, objects) in &frames {
            assert_eq!(objects.len(), map_objects().len() + 5, "{time}");
        }
    }
}
