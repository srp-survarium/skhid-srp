//! The 0.26g match server (`docs/notes/match.md`):
//! the sockets and the loop around
//! `survarium::v026g::match_msgs`, over the `udp-transport` crate.
//!
//! As for 0.21d, the clients simulate and the server does not: it takes
//! each client through the handshake, keeps the match clock, relays the
//! inputs, compares the clients' world hashes, gets world snapshots from
//! patched clients and starts or resyncs clients from them, and ends the
//! match. The 0.21d server (`srp-021d/servers/match-server`) is the model;
//! `game.rs` here says what was carried over and what was not.
//!
//! - [`MatchRegistry`]: the lobby makes a match ([`MatchSetup`]) and gets
//!   the address to send its players to ([`MatchTicket`]);
//! - [`run`]: the match server, on the configured UDP port;
//! - [`ResultsSink`]: where each finished match's [`MatchResult`] goes.
//!
//! ```no_run
//! use std::sync::Arc;
//! use match_server::v026g::{self, MatchRegistry, MatchResult};
//!
//! let store = Arc::new(session::SessionStore::new());
//! let registry = Arc::new(MatchRegistry::from_config());
//! let (results, finished) = std::sync::mpsc::channel::<MatchResult>();
//! let server = {
//!     let (registry, store) = (registry.clone(), store.clone());
//!     std::thread::spawn(move || v026g::run(registry, store, results))
//! };
//! // The lobby: `registry.create(setup)` and the ticket to each player;
//! // `finished.recv()` for the rewards.
//! # let _ = (server, finished);
//! ```
//!
//! Settings (environment, read once at start):
//! - `SRP_BIND_HOST`, `SRP_PUBLIC_HOST`, `SRP_MATCH_PORT` (default 1236):
//!   the address, as for 0.21d (`vostok::config`);
//! - `SRP_SNAPSHOT_DIR`: where uploaded worlds are saved (default
//!   `logs/snapshots`; `off` or empty for none), as for 0.21d;
//! - `SRP_CAPTURE_MAX_MB` (default 200): the desync captures kept in
//!   `<SRP_SNAPSHOT_DIR>/captures` together at most, the oldest deleted
//!   first (`game/desync_capture.rs`);
//! - `SRP_PACKET_LOG=<dir>`: the transport's raw datagram log;
//! - `SRP_LATE_INPUTS=relay|discard|move` (default `relay`): what becomes
//!   of an input that comes after its tick is final: relayed at its own
//!   tick, dropped (0xF1 / 0xF2, what 0.21d does), or moved to an open tick
//!   (0xEF / 0xF0, new in 0.26g); [`LateInputs`];
//! - `SRP_RESYNC_AFTER_AGREED_SECONDS` (default 5, 3 to 15; 15 = the old
//!   rule): the least time between two resyncs of a client when its last
//!   one was agreed with; after one that was not, it stays 15 s, and a
//!   client resynced 4 times within a minute waits 15 s too;
//! - `SRP_MATCH_CLIENT_TIMEOUT_SECONDS` (default 10): how long a playing
//!   client may send nothing before it is taken as gone. A game window
//!   out of focus can stall for long (another server saw 58 s under
//!   Wine): raise it for tests with two clients on one PC. A client that
//!   loads its level has 60 s, or this if it is longer;
//! - test bots: no setting here. The lobby marks a match's places
//!   (`MatchPlayer::bot`) from `SRP_BOT_ACCOUNTS` (testing only;
//!   `session::v026g::bots`), and `game.rs` ("Bots") says what a bot's
//!   place is and is not;
//! - `SRP_CLOCK_CORRECTION=on|off` (default `on`): whether client clocks
//!   are brought to the match clock with 0xE7 (off: a client keeps the
//!   lag it was started with, and its inputs come that much later);
//! - `SRP_CHECK_INITIAL_WORLD=on|off` (default `on`): whether the world
//!   that starts a match is refused when it already has kills or other
//!   statistics in it;
//! - `SRP_RECORD_DIR=<dir>` (default off): every datagram of a match in
//!   and out, one file per match, kept when `SRP_RECORD_MIN_PLAYERS`
//!   (default 6 for PvP; one human for PvE, late joiners counted) have entered it; kept files over
//!   `SRP_RECORD_MAX_MB` (default 5000) together go oldest first
//!   ([`record`]);
//! - `SRP_REPLAY_DIR=<dir>` (default off; needed, with
//!   `SRP_RECORD_DIR`): a kept recording is made into the
//!   game's replay file there when a player first asks for it in the
//!   lobby's "Watch replay", and a replay goes with its recording
//!   ([`replay`]). The replay folder must be a folder of its own (not
//!   `SRP_RECORD_DIR`, inside it or around it: then replays are off).
//!   `SRP_REPLAY_MAX_RECORDING_MB` (default 24): a larger recording is not
//!   converted (memory: `docs/notes/replay_watch.md`); `SRP_REPLAY_MAX_MB`
//!   (default 1000): replays over it together go, the oldest first.
//!   Read by srp, which hands the replays to [`run_on_with_replays`], the
//!   lobby and the web page;
//! - `SRP_RELAY_PACK_MS` (default 15, at most 50; 0 = off): how long a
//!   relay or a drop order may wait for others to share its datagram
//!   (`udp_transport::Config::gather`, transport.md section 11.1);
//! - `SRP_MAPDATA_DIR=<dir>` (default off): the `<project>.mapdata` files
//!   (`mapdata-dump`) the server's own bots path on ([`bots::maps`]); a
//!   map is built on a thread of its own the first time a match asks for
//!   it, and `SRP_MAPDATA_KEEP` (default 1) built maps are kept besides
//!   those running matches hold; `SRP_MAPDATA_AT_ONCE` (default 1) maps
//!   at most are in memory, and a match on another map waits for room
//!   with its bots on their script. Without it, or without the map's
//!   file, bots keep their script. `SRP_MAPDATA_BUILT=<dir>` (default
//!   `<SRP_MAPDATA_DIR>/built`; `off`: none): where the
//!   built grids, sight trees and tactics are kept and read back
//!   (`mapdata::built`). A map whose built files are not there is not
//!   built at load: its bots run the stage 0 script, with an ERROR line
//!   (`release/build-bot-maps` pre-builds them).
//!   `SRP_BOT_MAPS_BUILD_AT_LOAD=on` (local servers only) builds it at load
//!   and writes it there. With `SRP_PVB=on` ("Player vs Bots", the lobby's
//!   `pvb`) at least `SRP_PVB_MAX_MATCHES` (default 5) maps may be in
//!   memory at once, one for each match against bots that may run;
//! - `SRP_PVB_STALL_S` (default 60, 10 to 3600): a match against the
//!   server's bots whose only player has been asked for its world this
//!   long and uploaded none is over (as deserted): its bots see the world
//!   only through that player's uploads;
//! - `SRP_PVB_REJOIN_S` (default 30, 0 to 300; 0 is off): a match against
//!   the server's bots whose last player times out (its link went silent:
//!   not its own Leave, 0xE0, nor a removal as idle) goes on this long with
//!   that player's place held, so that its game, started anew, comes back
//!   to it (the lobby sends a player with a place back to it on Play);
//!   nobody back by then, it is over as before (deserted);
//! - `SRP_MISSION_REJOIN_S` (default 180, 0 to 600; 0 is off): the same for a
//!   mission, for each of its players. While none of them is there it stands
//!   still, for this long at most in the whole match;
//! - `SRP_PVB_WORLD_MS` (default 2000, 250 to 2000): while the server's
//!   bots play, a world is asked for this often (a client-test play sets
//!   it lower so its recording carries denser worlds for the drift lab).
//! - `SRP_ANTI_AFK` (default 180, at least 60; `off` or `0`): a player who gives
//!   no input for that many seconds of play is removed from a normal PvP match,
//!   as one who leaves; never in a non-bot private room's match ([`afk`],
//!   `docs/notes/anti-afk.md`);
//! - `SRP_PVB_ANTI_AFK` (default 130, at least 30; `off` or `0`): input
//!   anti-AFK timeout for matches against the server's bots (both solo PvB and
//!   private rooms with bots);
//! - `SRP_PVB_ZERO_ACTIVITY_S` (default 300, at least 60; `off` or `0`):
//!   mid-match kick in bot matches (both solo PvB and private rooms with bots)
//!   when a player spends that many seconds alive in play with zero kills,
//!   deaths, assists, batteries, and score;
//! - `SRP_RELEASED_EXE_SHA256` (default none; the release sets it): the
//!   SHA-256 of the game executable in the players' download. A game that
//!   reports it is not asked for its file; every other executable the
//!   server has not stored is collected ([`executable`],
//!   `docs/notes/module-report.md`).

/// Anti-AFK: a player without input for three minutes of play is removed.
mod afk;
/// A player's Artifact Hunt deliveries pay within a match's own and a
/// combat-adjusted allowance (`artefact_hunt.md`, "srp").
mod artefact_hunt_cap;
/// What a match is beyond its mode, made once when the match is made.
mod beyond;
/// A player's battery events pay at most N times per kind, N the map's
/// batteries (the owner's rule against farming them).
mod battery_cap;
mod catch_battery_cap;
mod client_report;
mod resource_checks;
mod executable;
/// The server's own bots (`MatchPlayer::driven`): their maps.
pub mod bots;
/// The upload check of a recorded match, for `examples/world_check_bench.rs`.
#[doc(hidden)]
pub mod check_bench;
/// The input script of a bot: the test bot's (`srp-bot --drive`) and the
/// server's own bot places' (`MatchPlayer::driven`).
pub mod drive;
/// How far each player is toward the goal where every player is alone.
mod race;
/// The bots' map files against the maps they are played on, for `srp-build-maps`.
pub mod file_objectives;
/// The shooting range's targets: stand, crouch and walk, and nothing else.
mod range_targets;
mod game;
/// Every upload checked before it is relayed; callable offline too.
pub mod world_validation;
/// Recorded and dumped worlds checked as uploads are (`srp-world-check`).
pub mod world_check;
/// What differs between two worlds of one tick (`world_diff::diff`): the
/// desync capture's summary and `srp-world-diff`.
pub mod world_diff;
/// A player's kills of one enemy pay at most 10 times a match.
mod kill_cap;
/// The missions against bots.
pub mod missions;
/// What the humans of a public match against the server's bots did to each
/// other, from the games' own record of who killed whom: the K/D and the
/// site count that of it alone.
mod against_humans;
/// Matches of before the history made again from their recordings
/// (`srp-history-backfill`).
pub mod backfill;
/// Match recordings (`SRP_RECORD_DIR`) and their reader.
pub mod record;
mod registry;
mod roster_language;
/// "Watch replay": kept recordings made into replay files (`SRP_REPLAY_DIR`).
pub mod replay;
/// A player's Research units pay at most 200 score a match.
mod research_cap;
mod reward_caps;
mod server;
mod shown;
pub mod sur;
pub mod sur_convert;
/// Voice chat: the team push-to-talk relay beside the match server
/// (`docs/notes/voice-chat.md`).
pub mod voice;

#[cfg(test)]
mod tests;

/// The scripted 0.26g match client: what this crate's tests, `servers/srp`'s
/// end-to-end test and the test bot (`srp-bot`, `servers/srp/src/bot.rs`)
/// talk to the match server with.
pub mod scripted;
/// The name the tests know it by.
pub use scripted as test_client;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use udp_transport::{Config, Table};

pub use registry::{
    CreateError, DRAW, GivenMatchId, IdleRemoved, JoinError, LiveMatch, LivePhase, LiveStanding, MatchEnd,
    MatchPlayer, MatchRegistry, MatchResult, MatchSetup, MatchTicket, PlayerResult, PutOut, RejoinHold,
    ResultsSink, Seat, VoiceSeat, pool_race_tier, static_id,
};
pub use replay::{replays_from_env, replays_of};
pub use bots::tuning::LiveTuning;
pub use bots::tuning::LoadedTuning;
pub use server::{bot_tuning_from_env, run, run_alone, run_on, run_on_with_replays};
pub use survarium::v026g::match_msgs::static_info::MatchProfile;

/// What becomes of an input that comes after its tick is final for the
/// others (`SRP_LATE_INPUTS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LateInputs {
    /// The owner is told to drop it (0xF1 / 0xF2), as 0.21d's 0x58. The
    /// player's keys then stay as its input before had them until its
    /// next input.
    Discard,
    /// It is moved to the first tick still open: the owner gets 0xEF /
    /// 0xF0, the others the input at the new tick, and all have the same
    /// list (PROVEN from the client's handler: `game.rs::place`). Dropped
    /// all the same where a move could not be told apart or would bring
    /// old keys back. LIKELY what the original server did (the messages
    /// exist for nothing else); not tried live, and not the default: the
    /// owner keeps 0.21d's discard, which is live-proven there.
    Move,
    /// The default (since 2026-10-15): relayed at its own tick, as one in
    /// time, while every other game gets it inside its event horizon
    /// (its tick 500 ms back, `RELAY_USEFUL_MS`) by its way there and back
    /// (`game.rs::late_relay_reach`); else discarded as with `Discard`.
    /// The owner then needs no answer: it keeps the input, as everyone
    /// does. Discarding it sent the owner a drop order that came past its
    /// own history on the very lines that made inputs late, and the owner
    /// kept the input nobody else had (live, 2026-10-15: 58 of 215
    /// desyncs had such a drop just before).
    Relay,
}

/// The waits a test may want shorter. The defaults are the 0.21d server's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Timing {
    /// A playing client that sends nothing for this long is gone.
    pub client_timeout: Duration,
    /// A client loading its level sends and acks nothing; it gets longer.
    pub loading_timeout: Duration,
    /// A made match no client has reached in this long is given up.
    pub unstarted: Duration,
    /// How often a running match asks for a fresh snapshot.
    pub refresh: Duration,
    /// Hash reports are judged once this old (match ms).
    pub hash_settle_ms: u32,
    /// A client is resynced once its hashes were wrong for this long
    /// (match ms, over its own reports) ...
    pub divergence_confirm_ms: u32,
    /// ... or for this long on the wall clock.
    pub divergence_confirm_max: Duration,
    /// The least time between two resyncs of one client.
    pub resync_interval: Duration,
    /// ... once its last resync has been agreed with
    /// (`SRP_RESYNC_AFTER_AGREED_SECONDS`): that world took, and a new
    /// disagreement is a new desync, not a loop. Never more than
    /// `resync_interval`, and back to it for a client resynced
    /// `game.rs::RESYNCS_PER_MINUTE` times within a minute.
    pub resync_after_agreed: Duration,
    /// A mode rule that has its end reports it this long after (match ms).
    pub end_delay_ms: u32,
    /// The same of a mission's end: its players read its verdict meanwhile ([`mission_run::tell::VERDICT_SECONDS`]).
    pub mission_end_delay_ms: u32,
    /// After the end the clients get this long to hear it.
    pub linger: Duration,
    /// At the time limit, how long a last agreed snapshot is waited for.
    pub final_wait: Duration,
    /// How long the world sent to a game that has none yet is kept on its
    /// way before the sync starts over (`SRP_ENTRY_STATE_SECONDS`). A game
    /// that plays is resynced within the 1.75 s of the client's own table.
    pub entry_state: Duration,
    /// A match against the server's bots ([`MatchSetup::kind`]) whose
    /// only player has been asked for its world this long and sent none
    /// is over (`SRP_PVB_STALL_S`): its bots see the world through that
    /// player's uploads alone.
    pub pvb_stall: Duration,
    /// A match against the server's bots whose last player timed out goes
    /// on this long with that place held for it (`SRP_PVB_REJOIN_S`;
    /// zero: over at once, as before). `game/rejoin_window.rs`.
    pub pvb_rejoin: Duration,
    /// So long a mission holds the place of each player who timed out, and so long it stands still at most
    /// (`SRP_MISSION_REJOIN_S`).
    pub mission_rejoin: Duration,
    /// While the server's bots play, a world is asked for this often (`SRP_PVB_WORLD_MS`, 250 to 2000 ms;
    /// `game/driven.rs`). A client-test play sets it lower so its recording carries denser worlds for the drift lab.
    pub pvb_world: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            client_timeout: Duration::from_secs(10),
            loading_timeout: Duration::from_secs(60),
            unstarted: Duration::from_secs(120),
            refresh: Duration::from_secs(5),
            hash_settle_ms: 2_500,
            divergence_confirm_ms: 1_000,
            divergence_confirm_max: Duration::from_secs(3),
            resync_interval: Duration::from_secs(15),
            resync_after_agreed: Duration::from_secs(5),
            end_delay_ms: survarium::v026g::match_msgs::rules::END_DELAY_MS,
            mission_end_delay_ms: mission_run::tell::VERDICT_SECONDS as u32 * 1000,
            linger: Duration::from_secs(5),
            final_wait: Duration::from_secs(7),
            entry_state: Duration::from_secs(4),
            pvb_stall: Duration::from_secs(DEFAULT_PVB_STALL_S),
            pvb_rejoin: Duration::from_secs(DEFAULT_PVB_REJOIN_S),
            mission_rejoin: Duration::from_secs(DEFAULT_MISSION_REJOIN_S),
            pvb_world: Duration::from_millis(u64::from(DEFAULT_PVB_WORLD_MS)),
        }
    }
}

/// `SRP_PVB_STALL_S` when unset.
pub(crate) const DEFAULT_PVB_STALL_S: u64 = 60;
/// `SRP_PVB_REJOIN_S` when unset: 30 s, as decided on 2026-12-05.
pub(crate) const DEFAULT_PVB_REJOIN_S: u64 = 30;
/// `SRP_MISSION_REJOIN_S` when unset.
pub(crate) const DEFAULT_MISSION_REJOIN_S: u64 = 180;
/// `SRP_PVB_WORLD_MS` when unset: the bots' world every 2 s, as before the setting.
pub(crate) const DEFAULT_PVB_WORLD_MS: u32 = 2_000;

/// How the match server behaves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    pub late_inputs: LateInputs,
    pub clock_correction: bool,
    pub check_initial_world: bool,
    /// The world goes to the clients as LZMA2 where that is smaller
    /// (`SRP_COMPRESS_STATE`).
    pub compress_state: bool,
    pub snapshot_dir: Option<PathBuf>,
    /// `SRP_CAPTURE_MAX_MB`: the desync captures kept under the snapshot
    /// folder (`game/desync_capture.rs`) together at most; the oldest go.
    pub capture_max_bytes: u64,
    /// `SRP_RECORD_DIR`: the match recordings, if any.
    pub record: Option<record::RecordSettings>,
    /// `SRP_RELAY_PACK_MS`: the match link's `Config::gather`.
    pub pack: Duration,
    /// `SRP_MAPDATA_DIR`: the bots' maps, shared by every match.
    pub maps: Option<Arc<bots::maps::Maps>>,
    /// `SRP_BOT_TUNING` and the admin page's changes: what each match's bots run on, taken when the match starts
    /// ([`bots::tuning::LiveTuning::for_match`]); the maps are made with the tuning the server started on.
    pub bot_tuning: Arc<bots::tuning::LiveTuning>,
    /// `SRP_ANTI_AFK`: when an idle player is removed in normal PvP, if ever.
    pub anti_afk: afk::Setting,
    /// `SRP_PVB_ANTI_AFK`: input anti-AFK timeout in bot matches (solo PvB and private rooms with bots).
    pub pvb_anti_afk: afk::Setting,
    /// `SRP_PVB_ZERO_ACTIVITY_S`: mid-match zero-activity kick timeout in bot matches.
    pub pvb_zero_activity: afk::Setting,
    /// `SRP_MISSION_ANTI_AFK`: input anti-AFK timeout in missions; off unless set.
    pub mission_anti_afk: afk::Setting,
    /// `SRP_RELEASED_EXE_SHA256`: the release's own game executable, which
    /// no game is asked for; `None`: every unknown one is collected.
    pub released_executable: Option<executable::Released>,
    /// `SRP_MATCH_THREADS`: threads used to poll concurrent bot matches (`1..=8`;
    /// unset defaults to `available_parallelism().clamp(1, 4)` in [`Settings::from_env`]).
    pub match_threads: usize,
    pub timing: Timing,
    /// The patch revision a game is taken to have when the session store does not know its session (what its clock is
    /// corrected by, `game_clock::factor`): 0 on a server whose lobby signs its games in; a shooting range's local host,
    /// which has no lobby, gives its own folder's ([`run_alone`]).
    pub unknown_revision: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            late_inputs: LateInputs::Relay,
            clock_correction: true,
            check_initial_world: true,
            compress_state: true,
            snapshot_dir: None,
            capture_max_bytes: DEFAULT_CAPTURE_MAX_MB << 20,
            record: None,
            pack: Config::for_table(Table::Match).gather,
            maps: None,
            bot_tuning: Arc::default(),
            anti_afk: afk::Setting::default(),
            pvb_anti_afk: afk::Setting::pvb_default(),
            pvb_zero_activity: afk::Setting::pvb_zero_activity_default(),
            mission_anti_afk: afk::Setting::Off,
            released_executable: None,
            match_threads: 1,
            timing: Timing::default(),
            unknown_revision: 0,
        }
    }
}

/// Default `SRP_MATCH_THREADS` when unset: available CPUs (respecting container cgroup quotas), capped at 4.
fn default_match_threads() -> u32 {
    std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
        .clamp(1, 4) as u32
}

/// `SRP_CAPTURE_MAX_MB` when unset: some 1000 captures of 0.1 to 0.2 MB.
const DEFAULT_CAPTURE_MAX_MB: u64 = 200;

/// Where accepted snapshots are kept unless `SRP_SNAPSHOT_DIR` says
/// otherwise: the 0.21d server's place.
const SNAPSHOT_DIR: &str = "logs/snapshots";

/// The folders the match server reads its bots' maps from and writes its snapshots and recordings in: read once,
/// by whoever starts it ([`Folders::from_env`]; `srp_offline` gives its own).
#[derive(Clone, Debug)]
pub struct Folders {
    /// `SRP_MAPDATA_DIR`, `SRP_MAPDATA_BUILT` ([`mapdata_folders`]).
    pub mapdata: Option<Mapdata>,
    /// `SRP_SNAPSHOT_DIR` (default `logs/snapshots`; empty or `off`: none).
    pub snapshots: Option<PathBuf>,
    /// `SRP_RECORD_DIR` and its settings (unset, empty or `off`: none).
    pub record: Option<record::RecordSettings>,
}

/// The bots' maps folder and their built folder (none: no map is built ahead).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mapdata {
    pub dir: PathBuf,
    pub built: Option<PathBuf>,
}

impl Folders {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok();
        Self {
            mapdata: mapdata_folders(var("SRP_MAPDATA_DIR").as_deref(), var("SRP_MAPDATA_BUILT").as_deref())
                .map(|(dir, built)| Mapdata { dir: dir.into(), built }),
            snapshots: parse_snapshot_dir(var("SRP_SNAPSHOT_DIR").as_deref()),
            record: record::RecordSettings::from_env(),
        }
    }
}

impl Settings {
    /// The environment's settings, with the bots' tuning parsed by the caller at the start
    /// ([`bots::tuning::LiveTuning::from_env`]).
    pub fn from_env(bot_tuning: Arc<bots::tuning::LiveTuning>) -> Self {
        Self::with_folders(bot_tuning, Folders::from_env())
    }

    /// [`Self::from_env`] in `folders`.
    pub fn with_folders(bot_tuning: Arc<bots::tuning::LiveTuning>, folders: Folders) -> Self {
        let var = |name: &str| std::env::var(name).ok();
        Self {
            late_inputs: parse_late_inputs(var("SRP_LATE_INPUTS").as_deref()),
            clock_correction: session::switch("SRP_CLOCK_CORRECTION", true),
            check_initial_world: session::switch("SRP_CHECK_INITIAL_WORLD", true),
            compress_state: session::switch("SRP_COMPRESS_STATE", true),
            snapshot_dir: folders.snapshots,
            capture_max_bytes: u64::from(parse_number(
                "SRP_CAPTURE_MAX_MB",
                var("SRP_CAPTURE_MAX_MB").as_deref(),
                DEFAULT_CAPTURE_MAX_MB as u32,
            )) << 20,
            record: folders.record,
            pack: match var("SRP_RELAY_PACK_MS") {
                Some(value) => Duration::from_millis(u64::from(
                    parse_number("SRP_RELAY_PACK_MS", Some(&value), 15).min(50),
                )),
                None => Config::for_table(Table::Match).gather,
            },
            maps: parse_mapdata_dir(
                folders.mapdata,
                parse_number(
                    "SRP_MAPDATA_KEEP",
                    var("SRP_MAPDATA_KEEP").as_deref(),
                    bots::maps::KEEP as u32,
                ),
                // With "Player vs Bots" on, one map for each match against
                // bots that may run at once (`SRP_PVB_MAX_MATCHES`).
                session::v026g::pvb::maps_at_once(
                    parse_number(
                        "SRP_MAPDATA_AT_ONCE",
                        var("SRP_MAPDATA_AT_ONCE").as_deref(),
                        bots::maps::AT_ONCE as u32,
                    ) as usize,
                    session::v026g::pvb::enabled(),
                    session::v026g::pvb::max_matches(),
                ) as u32,
                bot_tuning.at_start(),
                // [A197] A map with no built file is built at load only when asked (a local server); the server's default
                // builds nothing at load.
                bots::maps::AtLoad::parse(var(bots::maps::AtLoad::ENV).as_deref()).unwrap_or_else(|why| {
                    log::error!("{why}; no map is built at load");
                    bots::maps::AtLoad::Refuse
                }),
            ),
            bot_tuning,
            anti_afk: afk::Setting::parse(var("SRP_ANTI_AFK").as_deref()),
            pvb_anti_afk: afk::Setting::parse_pvb_anti_afk(var("SRP_PVB_ANTI_AFK").as_deref()),
            mission_anti_afk: afk::Setting::parse_mission_anti_afk(var("SRP_MISSION_ANTI_AFK").as_deref()),
            pvb_zero_activity: afk::Setting::parse_pvb_zero_activity(
                var("SRP_PVB_ZERO_ACTIVITY_S").as_deref(),
            ),
            released_executable: executable::Released::parse(
                var("SRP_RELEASED_EXE_SHA256").as_deref(),
            ),
            timing: {
                let client_timeout = Duration::from_secs(u64::from(
                    parse_number(
                        "SRP_MATCH_CLIENT_TIMEOUT_SECONDS",
                        var("SRP_MATCH_CLIENT_TIMEOUT_SECONDS").as_deref(),
                        10,
                    )
                    .max(2),
                ));
                Timing {
                    client_timeout,
                    // A client loading its level is never given less than
                    // a playing one.
                    loading_timeout: Timing::default().loading_timeout.max(client_timeout),
                    // Never under the client table's own 1.75 s. The game
                    // catches up 20 ticks for each second of it, and the
                    // ticks on the wire reach 6.35 s from the clock it
                    // waits at: a sync cuts this short where its snapshot
                    // is old (`game.rs`, `entry_lifetime`).
                    entry_state: Duration::from_secs(u64::from(
                        parse_number(
                            "SRP_ENTRY_STATE_SECONDS",
                            var("SRP_ENTRY_STATE_SECONDS").as_deref(),
                            4,
                        )
                        .clamp(2, 5),
                    )),
                    // 15 for the old rule: the interval after any resync.
                    resync_after_agreed: Duration::from_secs(u64::from(
                        parse_number(
                            "SRP_RESYNC_AFTER_AGREED_SECONDS",
                            var("SRP_RESYNC_AFTER_AGREED_SECONDS").as_deref(),
                            5,
                        )
                        .clamp(3, 15),
                    )),
                    // Never under 10 s: an upload asked for is taken for
                    // 6 s (`game.rs`, `ASKED_FOR`).
                    pvb_stall: Duration::from_secs(u64::from(
                        parse_number(
                            "SRP_PVB_STALL_S",
                            var("SRP_PVB_STALL_S").as_deref(),
                            DEFAULT_PVB_STALL_S as u32,
                        )
                        .clamp(10, 3600),
                    )),
                    // 0 turns it off; never past 5 minutes.
                    pvb_rejoin: Duration::from_secs(u64::from(
                        parse_number(
                            "SRP_PVB_REJOIN_S",
                            var("SRP_PVB_REJOIN_S").as_deref(),
                            DEFAULT_PVB_REJOIN_S as u32,
                        )
                        .min(300),
                    )),
                    mission_rejoin: Duration::from_secs(u64::from(
                        parse_number(
                            "SRP_MISSION_REJOIN_S",
                            var("SRP_MISSION_REJOIN_S").as_deref(),
                            DEFAULT_MISSION_REJOIN_S as u32,
                        )
                        .min(600),
                    )),
                    // Never under 250 ms (a world is 30 to 60 KB from the client) nor over the 2 s it was.
                    pvb_world: Duration::from_millis(u64::from(
                        parse_number(
                            "SRP_PVB_WORLD_MS",
                            var("SRP_PVB_WORLD_MS").as_deref(),
                            DEFAULT_PVB_WORLD_MS,
                        )
                        .clamp(250, DEFAULT_PVB_WORLD_MS),
                    )),
                    ..Timing::default()
                }
            },
            match_threads: parse_number(
                "SRP_MATCH_THREADS",
                var("SRP_MATCH_THREADS").as_deref(),
                default_match_threads(),
            )
            .clamp(1, 8) as usize,
            unknown_revision: 0,
        }
    }
}

fn parse_number(name: &str, value: Option<&str>, default: u32) -> u32 {
    match value.map(str::trim) {
        None | Some("") => default,
        Some(value) => value.parse().unwrap_or_else(|_| {
            log::error!("{name} is `{value}`; it must be a number");
            default
        }),
    }
}

fn parse_late_inputs(value: Option<&str>) -> LateInputs {
    match value
        .map(|value| value.trim().to_ascii_lowercase())
        .as_deref()
    {
        None | Some("") | Some("relay") => LateInputs::Relay,
        Some("discard") => LateInputs::Discard,
        Some("move") => LateInputs::Move,
        Some(other) => {
            log::error!(
                "SRP_LATE_INPUTS is `{other}`; it must be `relay`, `discard` or `move`. Using \
                 relay"
            );
            LateInputs::Relay
        }
    }
}

fn parse_snapshot_dir(value: Option<&str>) -> Option<PathBuf> {
    match value {
        Some(value) if value.trim().is_empty() || value.trim().eq_ignore_ascii_case("off") => None,
        Some(value) => Some(value.into()),
        None => Some(SNAPSHOT_DIR.into()),
    }
}

/// The bots' maps of `mapdata` ([`Folders::mapdata`]; none: none); `keep` built worlds kept (`SRP_MAPDATA_KEEP`),
/// `at_once` in memory at most (`SRP_MAPDATA_AT_ONCE`); the grids as the server's `tuning` says ([`bot_maps`]).
pub(crate) fn parse_mapdata_dir(
    mapdata: Option<Mapdata>,
    keep: u32,
    at_once: u32,
    tuning: &bots::tuning::Tuning,
    at_load: bots::maps::AtLoad,
) -> Option<Arc<bots::maps::Maps>> {
    let Mapdata { dir, built } = mapdata?;
    if dir.is_dir() {
        let files = match (&built, at_load) {
            (Some(built), _) => built.display().to_string(),
            (None, bots::maps::AtLoad::Build) => "none (built at each load)".into(),
            (None, bots::maps::AtLoad::Refuse) => "none (no map is built at load: every map's bots run the stage 0 script)".into(),
        };
        let at_load_word = match at_load {
            bots::maps::AtLoad::Build => "a map with no built file is built at load",
            bots::maps::AtLoad::Refuse => "a map with no built file is not built: its bots run the stage 0 script",
        };
        log::info!(
            "Bot maps from {}, {} kept built, {} in memory at most; built files in {files}; {at_load_word} ({}={})",
            dir.display(),
            keep.max(1),
            at_once.max(1),
            bots::maps::AtLoad::ENV,
            if at_load == bots::maps::AtLoad::Build { "on" } else { "off" }
        );
    } else {
        log::warn!("The mapdata folder {} is no directory; bots will have no maps", dir.display());
    }
    Some(bot_maps(dir, keep as usize, at_once as usize, built, tuning, at_load))
}

/// The bots' maps folder (`SRP_MAPDATA_DIR`: none when unset, empty or `off`) and their built folder
/// (`SRP_MAPDATA_BUILT`: unset or empty for `<dir>/built`, `off` for none).
fn mapdata_folders<'a>(value: Option<&'a str>, built: Option<&str>) -> Option<(&'a str, Option<std::path::PathBuf>)> {
    let dir = value
        .map(str::trim)
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("off"))?;
    let built = match built.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) if value.eq_ignore_ascii_case("off") => None,
        Some(value) => Some(std::path::PathBuf::from(value)),
        None => Some(std::path::Path::new(dir).join(bots::maps::BUILT_DIR)),
    };
    Some((dir, built))
}

/// [A197] Each map's project and the names of its grid, sight tree and tactics files, or why they could not be named.
pub type MapFileNames = Vec<(String, Result<[String; 3], String>)>;

/// [A197] The built folder and, for each of `projects`, the names of its grid, sight tree and tactics files at the keys
/// this server's store computes (its tuning at the start, `tuning`; the folders `mapdata`, [`Folders::mapdata`]),
/// or why they could not be named (no map file). Reads each map file once and builds nothing: what the lobby offers
/// against bots by (`lobby_server::v026g::pvb::BuiltMaps`), as `srp-build-maps --files` names them for a release. A map
/// whose leaves the bots' file does not have (`bots::leaves`, `SRP_BOT_LEAVES`) is not ready either: they would see
/// through every plant.
pub fn bot_map_files(
    mapdata: Option<&Mapdata>,
    projects: &[&str],
    tuning: &bots::tuning::Tuning,
) -> (Option<std::path::PathBuf>, MapFileNames) {
    let Some(Mapdata { dir, built }) = mapdata else {
        return (None, projects.iter().map(|&p| (p.to_owned(), Err("no mapdata folder (SRP_MAPDATA_DIR)".to_owned()))).collect());
    };
    let (built, mut files) = bot_map_files_in(dir.clone(), built.clone(), projects, tuning);
    if let Some(leaves) = bots::leaves::file(std::env::var_os("SRP_BOT_LEAVES").as_deref(), dir) {
        without_leaves(&mut files, &leaves);
    }
    (built, files)
}

/// The maps of `files` that the leaves file does not list, or all where it cannot be read, get that as their reason.
fn without_leaves(files: &mut MapFileNames, leaves: &std::path::Path) {
    let listed = bots::leaves::listed(leaves);
    for (project, names) in files.iter_mut().filter(|(_, names)| names.is_ok()) {
        match &listed {
            Ok(listed) if listed.contains(project) => {}
            Ok(_) => *names = Err(format!("{} does not list its leaves", leaves.display())),
            Err(why) => *names = Err(why.clone()),
        }
    }
}

/// [`bot_map_files`] in the folders given.
pub fn bot_map_files_in(
    dir: std::path::PathBuf,
    built: Option<std::path::PathBuf>,
    projects: &[&str],
    tuning: &bots::tuning::Tuning,
) -> (Option<std::path::PathBuf>, MapFileNames) {
    let store = bot_maps(dir, bots::maps::KEEP, bots::maps::AT_ONCE, built.clone(), tuning, bots::maps::AtLoad::Refuse);
    let files = projects.iter().map(|&p| (p.to_owned(), store.built_file_names(p))).collect();
    (built, files)
}

/// The bots' map store of a server whose tuning is `tuning` (`SRP_BOT_TUNING`, loaded once at its start): its grids'
/// body and off-mesh links, and their table of wall clearances when the tuning needs it. The one way a store is made for
/// the server ([`parse_mapdata_dir`]) and for the maps built ahead of a release (`srp-build-maps`), so the files the one
/// writes have the keys the other looks for.
pub fn bot_maps(
    dir: std::path::PathBuf,
    keep: usize,
    at_once: usize,
    built: Option<std::path::PathBuf>,
    tuning: &bots::tuning::Tuning,
    at_load: bots::maps::AtLoad,
) -> Arc<bots::maps::Maps> {
    bot_maps_with_memo(dir, keep, at_once, built, tuning, at_load, None)
}

/// [`bot_maps`] whose grid builds take their jobs from the job memo `grid_memo` where it has them
/// ([`bots::maps::GridMemo`]): the pre-build's store (`srp-build-maps`). The keys and the files are [`bot_maps`]'s.
pub fn bot_maps_with_memo(
    dir: std::path::PathBuf,
    keep: usize,
    at_once: usize,
    built: Option<std::path::PathBuf>,
    tuning: &bots::tuning::Tuning,
    at_load: bots::maps::AtLoad,
    grid_memo: Option<bots::maps::GridMemo>,
) -> Arc<bots::maps::Maps> {
    bots::maps::Maps::configured_with_memo(
        Some(dir),
        keep,
        at_once,
        built,
        bots::maps::GridRules::of(tuning),
        at_load,
        grid_memo,
    )
}
