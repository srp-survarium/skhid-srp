//! The 0.26g stack of srp: the login server (TLS sign-in), the lobby (one
//! UDP link a client) and the match server (UDP), sharing one
//! [`SessionStore`], the 0.26g accounts ([`GameAccounts`]) and the finished
//! matches' [`Results`].
//!
//! The servers know nothing of each other; what joins them is here:
//!
//! - [`RegistryHost`]: the lobby's [`MatchHost`] over the match server's
//!   [`MatchRegistry`]. The lobby makes a match there and tells its players
//!   the ticket's address.
//! - [`Settler`]: the match server's results sink. A finished match's
//!   [`match_server::v026g::MatchResult`] is settled by
//!   `session::v026g::rewards` (the accounts are changed) and the lobby is
//!   told it is over (the players get `85 00`); a thread of its own
//!   ([`settling`]) writes it, and then the players are told what the match
//!   changed and shown the results screen.
//! - [`WebLink`]: what the web page tells the lobby (`web_server::LobbyLink`
//!   over the lobby's [`Inbox`]): an account it changed, the operator's
//!   text. [`Stack::web_game`] is what `web_server::run_026g` is given.
//! - [`Stack`]: the three servers and the session collector, each on a
//!   thread that is started again if it fails.
//!
//! The retained 0.21d servers (login, presence, lobby,
//! match) are not started with it: the two lobbies share the store's queue
//! and squads, and the two login servers one port.

pub mod settling;

use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use lobby_server::v026g::missions::Offered;
use lobby_server::v026g::{self as lobby, HeldPlace, Inbox, Lobby, MatchFinished, MatchHost};
use login_server::sealed::ServerKey;
use login_server::offline_sync::Profile;
use login_server::v026g::{self as login, Endpoint, RevisionGate};
use match_server::v026g::{self as matches, MatchRegistry};
use session::SessionStore;
use session::v026g::range_desk::RangeDesk;
use session::v026g::replays::{ReplaySettings, Replays};
use session::v026g::match_kind::PaidAs;
use session::v026g::rewards::{self, Results, Terms};
use session::v026g::offline::{self, Journal};
use session::v026g::{GameAccounts, quests};
use settling::Settling;
use survarium::v026g::drops::Rng;
use survarium::v026g::maps;

/// Delay before restarting a server that exited, to avoid a hot crash loop.
const RESTART_DELAY: Duration = Duration::from_secs(1);

/// The match server's registry as the lobby's match host: each struct is
/// moved over field for field.
pub struct RegistryHost(pub Arc<MatchRegistry>);

/// The patches of `resources.db` the web page offers the players' updater
/// (`GET /patches`): those the server's game data of this process was made
/// of (`survarium::v026g::game_data`), in the game's order.
pub fn offered_patches() -> Vec<web_server::OfferedPatch> {
    survarium::v026g::game_data::shared()
        .provenance
        .patches
        .iter()
        .map(|patch| web_server::OfferedPatch {
            name: patch.key(),
            sha256: patch.input.sha256.clone(),
            size: patch.input.size,
            urls: patch.urls.clone(),
        })
        .collect()
}

/// The base the offered patches go over, by its revision: the server's
/// game data was made of `resources.db.base_<n>` (`release/build-base`);
/// `None`: of the game's own `resources.db`.
pub fn offered_base() -> Option<u32> {
    survarium::v026g::game_data::shared().base_revision()
}

/// The game's archive the web page offers the players' updater (`GET
/// /game`): the one the server's game data names, if it names one.
pub fn offered_game() -> Option<web_server::OfferedPatch> {
    let game = survarium::v026g::game_data::shared()
        .provenance
        .game
        .as_ref()?;
    Some(web_server::OfferedPatch {
        name: game.input.name.clone(),
        sha256: game.input.sha256.clone(),
        size: game.input.size,
        urls: game.urls.clone(),
    })
}

/// More URLs of the offered files, after the release's: `mirrors.tsv` in
/// srp's data folder (`SRP_DATA_DIR`), read again when it changes
/// (`web_server::Downloads`; `release/add-mirror` writes it).
pub const MIRRORS_FILE: &str = "mirrors.tsv";

/// What srp checks of the server's game data `data` once it is read
/// (`game_data::init`), before it loads an account: every item, id and
/// award the lobby's code names is in it (`session::v026g::known::
/// check_code`), and `min_patch_revision` (`SRP_MIN_PATCH_REVISION`) keeps
/// out every game without its newest patch
/// (`lobby_server::v026g::check_min_patch_revision`). An error stops srp.
pub fn check_game_data(
    min_patch_revision: u8,
    data: &survarium::v026g::game_data::GameData,
) -> Result<(), String> {
    session::v026g::known::check_code().map_err(|error| error.to_string())?;
    lobby::check_min_patch_revision(min_patch_revision, data)
}

/// How far a match is, as the launcher's page has it
/// (`session::v026g::matches_now`).
fn phase(phase: matches::LivePhase) -> session::v026g::matches_now::Phase {
    use session::v026g::matches_now::Phase;
    match phase {
        matches::LivePhase::Gathering => Phase::Gathering,
        matches::LivePhase::Countdown => Phase::Countdown,
        matches::LivePhase::Playing => Phase::Playing,
        matches::LivePhase::Over => Phase::Over,
    }
}

impl web_server::MatchCounter for RegistryHost {
    fn active_matches(&self) -> usize {
        self.0.match_count()
    }

    fn remove_player(&self, account_id: u32) -> Option<u32> {
        self.0.remove_player(account_id)
    }

    fn live_matches(&self) -> Vec<web_server::LiveMatch> {
        self.0
            .live_matches(std::time::Instant::now())
            .into_iter()
            .map(|live| web_server::LiveMatch {
                map_id: live.map_id,
                kind: live.kind,
                phase: phase(live.phase),
                players: live.players,
                played: live.played,
                time_left: live.time_left,
                standing: live.standing.map(|standing| web_server::LiveStanding {
                    points: standing.points,
                    leader: (standing.winner != matches::DRAW)
                        .then_some(usize::from(standing.winner)),
                    age: standing.age,
                }),
            })
            .collect()
    }
}

/// The lobby's match as the match server takes it, and the pool (the dialect) it is made in: each
/// field moved over. What [`RegistryHost`] makes, and what a shooting range's local host makes of
/// `lobby_server::v026g::range_match` (`docs/notes/shooting-range.md`).
pub fn match_setup(setup: lobby::MatchSetup) -> (session::QueuePool, matches::MatchSetup) {
    let pool = setup.pool;
    let setup = matches::MatchSetup {
        played: setup.played,
        match_level: setup.match_level,
        players: setup
            .players
            .into_iter()
            .map(|player| matches::MatchPlayer {
                session_id: player.session_id,
                account_id: player.account_id,
                profile: player.profile,
                bot: player.bot,
                driven: player.driven,
                language: player.language,
                called: player.called,
            })
            .collect(),
        // The game's own weights: the ones the rewards are counted
        // with (`rewards::Terms::at`).
        score_weights: None,
        kind: setup.kind,
        bot_fill: setup.bot_fill,
        room_minimum: setup.room_minimum,
    };
    (pool, setup)
}

impl MatchHost for RegistryHost {
    fn create(&self, setup: lobby::MatchSetup) -> Result<lobby::MatchTicket, String> {
        let (pool, setup) = match_setup(setup);
        let ticket = match pool {
            session::QueuePool::Standard => self.0.create(setup),
            session::QueuePool::GrowingRoster => self.0.create_growing(setup),
        }
        .map_err(|error| error.to_string())?;
        Ok(lobby::MatchTicket {
            match_id: ticket.match_id,
            host: ticket.host,
            port: ticket.port,
        })
    }

    fn join_running(&self, match_id: u32, players: Vec<lobby::MatchPlayer>) -> bool {
        let players = players
            .into_iter()
            .map(|player| matches::MatchPlayer {
                session_id: player.session_id,
                account_id: player.account_id,
                profile: player.profile,
                bot: player.bot,
                driven: player.driven,
                language: player.language,
                called: player.called,
            })
            .collect();
        self.0.join_running_group(match_id, players).is_ok()
    }

    fn admits(&self, match_id: u32, now: std::time::Instant) -> bool {
        self.0.admits(match_id, now)
    }

    fn closed(
        &self,
        match_id: u32,
        now: std::time::Instant,
    ) -> Option<session::matchmaking_policy::Closed> {
        self.0.closed(match_id, now)
    }

    fn live(&self, match_id: u32, now: std::time::Instant) -> Option<lobby::LiveView> {
        let live = self.0.live_match(match_id, now)?;
        Some(lobby::LiveView {
            present: live.present,
            points: live.standing.map(|standing| standing.points),
            kills: live.kills,
            played: live
                .played
                .filter(|_| live.phase == matches::LivePhase::Playing),
            // Nothing is left of a match that has its result.
            time_left: if live.phase == matches::LivePhase::Over {
                Some(Duration::ZERO)
            } else {
                live.time_left
            },
        })
    }

    fn is_open(&self, match_id: u32) -> bool {
        self.0.is_open(match_id)
    }

    fn reseat(&self, match_id: u32, account_id: u32, session_id: u32) -> bool {
        self.0.reseat(match_id, account_id, session_id).is_some()
    }

    fn held_place(&self, match_id: u32, place: usize) -> Option<HeldPlace> {
        let hold = self.0.rejoin_hold(match_id, place)?;
        Some(HeldPlace { since: hold.since, until: hold.until })
    }
}

/// The match server's result as the rewards take it: the same fields, but a
/// mission's people are no players of it.
/// `None` for a match whose kind settles nothing (the shooting range): no
/// field of it reaches the rewards.
pub fn match_result(result: matches::MatchResult) -> Option<rewards::MatchResult> {
    let paid_as = result.kind.paid_as()?;
    Some(rewards::MatchResult {
        match_id: result.match_id,
        replay_id: result.replay_id,
        map_id: result.map_id,
        mode: result.mode,
        twist: result.twist,
        match_level: result.match_level,
        end: match result.end {
            matches::MatchEnd::ModeRule => rewards::MatchEnd::ModeRule,
            matches::MatchEnd::TimeLimit => rewards::MatchEnd::TimeLimit,
            matches::MatchEnd::Deserted => rewards::MatchEnd::Deserted,
            matches::MatchEnd::NoShow => rewards::MatchEnd::NoShow,
            matches::MatchEnd::NotMade => rewards::MatchEnd::NotMade,
        },
        winner: result.winner,
        team_points: result.team_points,
        duration_ms: result.duration_ms,
        played_ms: result.played_ms,
        trusted_snapshot_ms: result.trusted_snapshot_ms,
        trusted_by: result.trusted_by,
        paid_as,
        story_bonus: result.story_bonus,
        stashes_found: result.stashes_found,
        players: result
            .players
            .into_iter()
            // The server's bots are rows of a match's screen; the bodies of a mission's people are not.
            .filter(|player| match paid_as {
                PaidAs::Normal | PaidAs::PrivateRoom | PaidAs::WithBots => true,
                PaidAs::Mission => !player.driven,
            })
            .map(|player| rewards::PlayerResult {
                place: player.place,
                session_id: player.session_id,
                account_id: player.account_id,
                name: player.name,
                team: player.team,
                driven: player.driven,
                entered: player.entered,
                present_at_end: player.present_at_end,
                left: player.left,
                time_in_match_ms: player.time_in_match_ms,
                statistics: player.statistics,
                pay_statistics: player.pay_statistics,
                score: player.score,
                kills: player.kills,
                deaths: player.deaths,
                longest_killstreak: player.longest_killstreak,
                kit_changes: player.kit_changes,
                round_starts: player.round_starts,
                supplies: player.supplies,
                weapons: player.weapons,
                held: player.held,
                climb: player.climb,
                against_humans: player.against_humans,
                mission_page: player.mission_page,
            })
            .collect(),
    })
}

/// Releases a match's held results when dropped: however its writing ends, a panic included, its players are not left
/// without them till a restart.
struct ReleasedAtTheEnd {
    results: Arc<Results>,
    match_id: u32,
}

impl Drop for ReleasedAtTheEnd {
    fn drop(&mut self) {
        self.results.release(self.match_id);
    }
}

/// Where the match server's finished matches go: the rewards, the
/// database, and the lobby.
pub struct Settler {
    store: Arc<SessionStore>,
    accounts: Arc<GameAccounts>,
    results: Arc<Results>,
    inbox: Arc<Inbox>,
    rng: Rng,
    /// `srp_offline`'s: where each bot match's rewards wait for the real
    /// server (`docs/notes/offline-mode.md`); none on the real server.
    journal: Option<Arc<Journal>>,
    /// Writes and tells what [`Settler`] settles.
    settling: Arc<Settling>,
}

impl Settler {
    pub fn new(
        store: Arc<SessionStore>,
        accounts: Arc<GameAccounts>,
        results: Arc<Results>,
        inbox: Arc<Inbox>,
        settling: Arc<Settling>,
    ) -> Self {
        Self {
            store,
            accounts,
            results,
            inbox,
            rng: Rng::from_time(),
            journal: None,
            settling,
        }
    }

    /// `srp_offline`'s: each settled bot match's rewards go into `journal`.
    pub fn journaling(self, journal: Option<Arc<Journal>>) -> Self {
        Self { journal, ..self }
    }
}

/// Into the journal of a server that keeps one: what a match against bots
/// that ended at `end` paid each account in it (no match history row is
/// made offline: the offline server's repository keeps none).
fn keep_for_the_real_server(
    journal: &Journal,
    result: &rewards::MatchResult,
    report: &rewards::MatchReport,
    end: u64,
) {
    match result.paid_as {
        PaidAs::WithBots => {}
        PaidAs::Normal | PaidAs::PrivateRoom | PaidAs::Mission => return,
    }
    let start = end.saturating_sub(u64::from(result.duration_ms.div_ceil(1000)));
    for player in report.players.iter().filter(|player| player.account_id != 0) {
        let reward = &player.reward;
        let played = offline::BotMatch {
            start: offline::UnixTime(start),
            end: offline::UnixTime(end),
            map: result.map_id,
            silver: reward.money,
            experience: reward.experience,
            reputation: offline::Faction::new(reward.reputation_faction)
                .filter(|_| reward.reputation > 0)
                .map(|faction| offline::Reputation {
                    faction,
                    points: reward.reputation,
                }),
            drop: reward.drop.map(|dropped| survarium::v026g::drops::Drop {
                dict_id: dropped.dict_id,
                count: dropped.count,
                rarity: dropped.rolled_rarity,
            }),
        };
        if played.silver == 0
            && played.experience == 0
            && played.reputation.is_none()
            && played.drop.is_none()
        {
            continue;
        }
        journal
            .record(player.account_id, &played.record())
            .expect("the journal keeps the match's rewards");
        log::info!(
            "Offline: match {:#x}'s rewards of account {:#x} wait for the real server: {played:?}",
            result.match_id,
            player.account_id
        );
    }
}

impl matches::ResultsSink for Settler {
    /// One finished match: called on the match server's thread, before its clients hear the end. The rewards are settled
    /// here, in memory, and the lobby is told at once that the match is over: its players are back from this moment, and
    /// Play must not send them into it. Writing is [`Settling`]'s; what a player is shown of the match waits for it.
    fn match_ended(&mut self, result: matches::MatchResult) {
        let match_id = result.match_id;
        let not_made = result.end == matches::MatchEnd::NotMade;
        let kind = result.kind;
        // A kind that settles nothing (the shooting range): no rewards, no
        // history; the lobby is still told the match is finished.
        let Some(result) = match_result(result) else {
            log::info!("Match {match_id:#x}: {kind:?}; nothing to settle");
            self.inbox.match_finished(MatchFinished { match_id, not_made });
            let accounts = self.accounts.clone();
            self.settling.then(move || {
                accounts.flush();
            });
            return;
        };
        // Each account's latest place: one it left and came back from is
        // nobody's (the rewards take the same, `settle`, but count the time
        // in every one).
        let every_place = result;
        let result = every_place.latest_places();
        let terms = Terms::at(quests::now());
        // `srp_offline` alone has a journal: its matches pay and count for nothing else.
        let terms = if self.journal.is_some() { terms.offline() } else { terms };
        // Its players are shown it once it is written.
        self.results.hold(match_id);
        let report = self.results.settle(&every_place, &self.accounts, &terms, &mut self.rng);
        match &report {
            Some(report) => log::info!(
                "Match {match_id:#x} settled ({:?}, winner {:?}, {} players): {}",
                result.end,
                result.winner,
                report.players.len(),
                report
                    .players
                    .iter()
                    .zip(&result.players)
                    .map(|(player, place)| {
                        let reward = &player.reward;
                        let bonus = match reward.story_bonus {
                            0 => String::new(),
                            silver => format!(" +{silver} story bonus"),
                        };
                        format!("{} +{} exp +{} silver{bonus}", place.name, reward.experience, reward.money)
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            None if result.end == rewards::MatchEnd::NotMade => log::info!(
                "Match {match_id:#x}: called off before its countdown; nothing to settle"
            ),
            None if result.end == rewards::MatchEnd::NoShow => log::info!("Match {match_id:#x}: nobody came; nothing to settle"),
            // Settled already: `settle` has said so.
            None => {}
        }
        // Seats only, nothing written: the results stay held.
        self.inbox.match_finished(MatchFinished {
            match_id,
            not_made: result.end == rewards::MatchEnd::NotMade,
        });
        let (store, accounts) = (self.store.clone(), self.accounts.clone());
        let (results, inbox, journal) = (self.results.clone(), self.inbox.clone(), self.journal.clone());
        self.settling.then(move || {
            let held = ReleasedAtTheEnd { results, match_id };
            if let (Some(journal), Some(report)) = (&journal, &report) {
                keep_for_the_real_server(journal, &result, report, terms.now);
            }
            // Written before anyone is shown it: what a player is shown is kept.
            accounts.flush();
            drop(held);
            for player in &result.players {
                if store.is_online(player.account_id) {
                    inbox.account_changed(player.account_id);
                }
            }
        });
    }

    /// A player removed as idle (anti-AFK or PvB zero-activity): for normal
    /// PvP, the lobby says so in the match's chat and general chat and the
    /// account counts the kick toward its daily bans; for bot matches, the
    /// lobby applies the per-account PvB re-queue cooldown instead of a PvP
    /// account ban.
    fn idle_removed(&mut self, removed: matches::IdleRemoved) {
        if !removed.vs_bots {
            self.store.record_afk_kick(removed.account_id);
        }
        self.inbox.idle_removed(
            removed.match_id,
            removed.account_id,
            &removed.name,
            removed.vs_bots,
        );
    }

    fn put_out(&mut self, removed: matches::PutOut) {
        self.inbox.put_out(removed.account_id);
    }
}

/// The web page's word to the lobby.
pub struct WebLink {
    inbox: Arc<Inbox>,
}

impl web_server::LobbyLink for WebLink {
    /// The client is sent its account again (`Inbox::account_changed`:
    /// inventory, account, money, level and skills, reputations, quests).
    fn account_changed(&self, account_id: u32) {
        self.inbox.account_changed(account_id);
    }

    fn set_admin_text(&self, first: &str, second: &str) {
        self.inbox.set_admin_text(first, second);
    }

    fn clear_admin_text(&self) {
        self.inbox.clear_admin_text();
    }

    fn admin_text(&self) -> Option<(String, String)> {
        self.inbox.admin_text()
    }
}

/// What the stack is started with.
#[derive(Clone, Debug)]
pub struct Options {
    /// `host:port` of the login server's TCP listener.
    pub login_bind: String,
    /// The login server's public host (see [`Endpoint::public_host`]).
    pub login_public_host: String,
    /// The lobby: its UDP address, its public host and the rest.
    pub lobby: lobby::Settings,
    /// `host:port` of the match server's UDP socket, and the host its
    /// clients are told.
    pub match_bind: String,
    pub match_public_host: String,
    /// The folders the match server reads its bots' maps from and writes its snapshots and recordings in
    /// (`SRP_MAPDATA_DIR`, `SRP_MAPDATA_BUILT`, `SRP_SNAPSHOT_DIR`, `SRP_RECORD_DIR`).
    pub match_folders: matches::Folders,
    /// The login server's key of the sign-in cipher, or why there is none
    /// (`SRP_SIGN_IN_KEY`): without one the servers do not start.
    pub sign_in_key: Result<ServerKey, String>,
    /// **Testing only** (`SRP_BOT_ACCOUNTS`, `session::v026g::bots`): the
    /// names of the accounts that are test bots (`srp-bot`). Empty, the
    /// default: nothing about bots is on.
    pub bots: Vec<String>,
    /// "Watch replay" (`SRP_REPLAY_DIR`; `None`:
    /// off): the folders the match server converts recordings into, the
    /// lobby gives tokens for and the web page serves from.
    pub replays: Option<ReplaySettings>,
    /// Voice chat (`SRP_VOICE`, default on): the relay on the match port + 1
    /// (`match_server::v026g::voice`).
    pub voice: bool,
    /// The regional relays (`SRP_RELAYS`), or why the setting is wrong: then
    /// the servers do not start (fail closed). The login server, the lobby,
    /// the match server and voice take a peer's address from a PROXY header
    /// only when it comes from one of these tunnel addresses.
    pub relays: Result<udp_transport::relay::Relays, String>,
    /// The real server (the default), or `srp_offline` (`docs/notes/offline-mode.md`).
    pub profile: Arc<Profile>,
}

impl Options {
    /// What the environment asks for (`vostok::config` and the lobby's own
    /// settings). By default everything is on 127.0.0.1: the login server
    /// on TCP 1234, the lobby on UDP 1235, the match server on UDP 1236.
    pub fn from_env() -> Self {
        let config = vostok::config::get();
        Self {
            login_bind: config.login_server.bind_addr(),
            login_public_host: config.login_server.public_host.clone(),
            lobby: lobby::Settings::from_env(),
            match_bind: config.match_server.bind_addr(),
            match_public_host: config.match_server.public_host.clone(),
            match_folders: matches::Folders::from_env(),
            sign_in_key: login_server::sealed::key_from_env(),
            bots: session::v026g::bots::from_env(),
            replays: ReplaySettings::from_env(),
            voice: matches::voice::enabled_from_env(),
            relays: udp_transport::relay::Relays::from_env()
                .map_err(|error| format!("SRP_RELAYS: {error}")),
            profile: Arc::new(Profile::Online),
        }
    }

    /// Everything on 127.0.0.1, on free ports: for the tests.
    pub fn local() -> Self {
        Self {
            login_bind: "127.0.0.1:0".to_owned(),
            login_public_host: "127.0.0.1".to_owned(),
            lobby: lobby::Settings::local("127.0.0.1:0"),
            match_bind: "127.0.0.1:0".to_owned(),
            match_public_host: "127.0.0.1".to_owned(),
            match_folders: matches::Folders::from_env(),
            sign_in_key: Ok(login_server::sealed::test_key()),
            bots: Vec::new(),
            replays: None,
            voice: false,
            relays: Ok(udp_transport::relay::Relays::default()),
            profile: Arc::new(Profile::Online),
        }
    }
}

/// The running 0.26g servers.
pub struct Stack {
    pub store: Arc<SessionStore>,
    pub accounts: Arc<GameAccounts>,
    pub results: Arc<Results>,
    pub registry: Arc<MatchRegistry>,
    pub inbox: Arc<Inbox>,
    /// "Watch replay": what the match server's conversions, the lobby's
    /// asks and the web page's downloads share (off when not set).
    pub replays: Arc<Replays>,
    /// The shooting range's tokens: what the lobby gives and the web page takes.
    pub ranges: Arc<RangeDesk>,
    /// Where each server listens (the ports given, for a port of 0).
    pub login_addr: SocketAddr,
    pub lobby_addr: SocketAddr,
    pub match_addr: SocketAddr,
    /// The voice relay's, when it runs: the match port + 1.
    pub voice_addr: Option<SocketAddr>,
    /// `SRP_MIN_PATCH_REVISION`, which the web page says to the updater.
    pub min_patch_revision: u8,
    /// The bots' tuning: what each match runs on, which the admin page's Bots section changes.
    pub bot_tuning: Arc<matches::LiveTuning>,
    /// The lobby's pools (`SRP_MATCH_MAPS`, `SRP_ROOMS_EXTRA_MAPS`), which
    /// the wiki's modes page says the rooms offer.
    pools: web_server::Pools,
    /// The bots' data files the web page offers (`GET /bot-data`).
    bot_data: Arc<web_server::BotData>,
    /// Writes and tells the ends of matches; a server that stops waits for it.
    pub settling: Arc<Settling>,
    /// The missions of `SRP_MISSIONS` that are not offered, each with why: the admin page's.
    missions_left_out: Arc<[String]>,
    stop: Arc<AtomicBool>,
    /// The lobby's and the match server's threads: the ones [`Stack::stop`]
    /// waits for.
    threads: Vec<JoinHandle<()>>,
}

/// Without its map's files no match could play a mission: nobody would come in unseen, and nobody could use anything.
fn have_map_files(id: maps::MapId, mission: &matches::missions::Mission, files: &lobby::pvb::MapFiles) -> Result<(), String> {
    let map = maps::map_mode(id).ok_or("the game data has no such map".to_owned());
    map.and_then(|map| files.ready(map))
        .map_err(|why| format!("the mission '{}' cannot be played on map {id}: {why}", mission.head.name))
}

impl Stack {
    /// Bind the three servers and start them, with the collector that ends
    /// sessions nothing was seen of. An address that cannot be bound is an
    /// error here; a server that fails later is logged and started again.
    pub fn start(
        store: Arc<SessionStore>,
        accounts: Arc<GameAccounts>,
        mut options: Options,
    ) -> io::Result<Self> {
        // The bots' tuning file, read here: one the server cannot use stops srp here, with the reason, and never
        // starts the matches on the defaults. Each match takes it again, with the admin page's changes.
        let bot_tuning = matches::bot_tuning_from_env()?;
        // [A197] The maps the lobby offers against bots: those whose built files are there at the match server's keys (its
        // store, its tuning at the start). The match server builds no map at load.
        // A lobby left `Unchecked` (`Options::local`, the end-to-end tests: no match files) stays so.
        if options.lobby.pvb.enabled && options.lobby.pvb.map_files != lobby::pvb::MapFiles::Unchecked {
            let projects = session::v026g::pvb::kept_projects();
            let started = std::time::Instant::now();
            let (dir, files) = matches::bot_map_files(options.match_folders.mapdata.as_ref(), &projects, bot_tuning.at_start());
            log::info!("srp: the bots' maps' built files of {} maps named in {:.1} s", projects.len(), started.elapsed().as_secs_f32());
            options.lobby.pvb = options.lobby.pvb.clone().with_built(lobby::pvb::BuiltMaps { dir, files });
        }
        let bot_files = match &options.lobby.pvb.map_files {
            lobby::pvb::MapFiles::Checked(built) if options.lobby.pvb.enabled => {
                bot_data_files(built, options.match_folders.mapdata.as_ref())
            }
            _ => Vec::new(),
        };
        let every_map = [matches::bots::leaves::DEFAULT_FILE, matches::bots::grass::DEFAULT_FILE];
        let bot_data = Arc::new(web_server::BotData::new(bot_files, &every_map));
        // Kept in the accounts' repository: a restart forgets neither a
        // results screen not shown yet nor an account's play period.
        let results = Results::attached(&accounts);
        let inbox = Inbox::new();
        // TEST ONLY: the client tests tell the owner in the game's chat (channel 2, the system's), through the lobby link he
        // keeps in a match (`docs/notes/client_tests.md`).
        #[cfg(feature = "client-test")]
        matches::bots::client_tests::set_say({
            let inbox = inbox.clone();
            Box::new(move |account_id, text| {
                use survarium::v026g::lobby::{channel, chat_text, sender};
                inbox.push(account_id, vec![chat_text(sender::ACCOUNT, 0, "", "", channel::SYSTEM, text)]);
            })
        });
        // TEST ONLY: the client tests choose the roles of a Player vs Bots match's server bots (`lobby_server::v026g::client_test`).
        #[cfg(feature = "client-test")]
        if let Err(error) = lobby_server::v026g::client_test::set_roles_hook(Box::new(|roster| {
            let Some(map) = survarium::v026g::maps::map_mode(roster.map_id) else {
                return roster.defaults;
            };
            matches::bots::client_tests::bot_roles(map.level, map.mode.rules().number(), roster.per_team, roster.bot_teams, roster.defaults)
        })) {
            log::error!("CLIENT_TEST: the roles hook is not set: {error:?}");
        }
        let stop = Arc::new(AtomicBool::new(false));
        // The lobby (who is a bot when a match is made), the rewards and
        // the ranking read it from the accounts.
        accounts.set_bots(&options.bots);
        if !options.bots.is_empty() {
            log::warn!(
                "srp: SRP_BOT_ACCOUNTS is set: the accounts named {} are test bots. A match of \
                 one real client and bots trusts that client's world on its word alone. For \
                 testing only: never on a public server",
                options.bots.join(", ")
            );
        }

        // A wrong SRP_RELAYS starts nothing (fail closed).
        let relays = options.relays.clone().map_err(io::Error::other)?;
        // A local test's Arms Race tier (docs/notes/arms-race.md): a wrong value starts nothing.
        let pool_race_tier =
            matches::pool_race_tier(std::env::var("SRP_ARMS_RACE_TIER").ok().as_deref())
                .map_err(io::Error::other)?;
        // A local test's room that plays by itself (docs/notes/test_room.md): a wrong value starts nothing, and none is on a
        // server that looks live.
        options.lobby = options.lobby.with_test_room(std::env::var("SRP_TEST_ROOM").ok().as_deref()).map_err(io::Error::other)?;
        #[cfg(feature = "client-test")]
        if options.lobby.test_room.is_some()
            && let Some(why) = matches::bots::client_tests::looks_live()
        {
            return Err(io::Error::other(format!("SRP_TEST_ROOM is set on what looks like a live server: {why}")));
        }
        // A mission with a fault is not offered, and never keeps srp from starting: what the lobby asks of one is asked
        // with all else that decides it.
        let rushers = options.lobby.pvb.rusher_kits;
        let map_files = options.lobby.pvb.map_files.clone();
        let mut offered = BTreeMap::new();
        let folder = matches::missions::Folder::from_env(|map, mission| {
            have_map_files(map, mission, &map_files)?;
            offered.insert(map, Offered::of(mission, rushers).map_err(|why| why.to_string())?);
            Ok(())
        });
        options.lobby.rooms.missions = offered.clone();
        let missions_left_out: Arc<[String]> = folder.faults.iter().map(ToString::to_string).collect();
        // A trial's server reads the folder again for each match. The rooms keep what they were told at the start, so a
        // new file may not change that.
        let shelf = matches::missions::Shelf::of(folder, move |map, mission| {
            have_map_files(map, mission, &map_files)?;
            let now = Offered::of(mission, rushers).map_err(|why| why.to_string())?;
            if offered.get(&map) == Some(&now) {
                return Ok(());
            }
            Err(format!(
                "the mission '{}' changes what the rooms offer (its card or its people): start the server again",
                mission.head.name
            ))
        });
        // The match server first: the registry tells the port it got.
        let match_socket = UdpSocket::bind(&options.match_bind)?;
        let match_addr = match_socket.local_addr()?;
        let registry = Arc::new(
            MatchRegistry::new(&options.match_public_host, match_addr.port())
                .with_bot_pockets(bot_tuning.at_start().kit.pockets())
                .with_pool_race_tier(pool_race_tier)
                .with_missions(shelf),
        );
        // Voice beside it, on the next port: the games send there.
        let voice_socket = if options.voice {
            let port = matches::voice::port_for(match_addr.port()).ok_or_else(|| {
                io::Error::other("the match port is 65535: no port after it for voice")
            })?;
            Some(UdpSocket::bind(SocketAddr::new(match_addr.ip(), port)).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("the voice relay's UDP port {port} (the match port + 1; SRP_VOICE=off for none): {error}"),
                )
            })?)
        } else {
            log::info!("Voice chat is off (SRP_VOICE)");
            None
        };
        let voice_addr = voice_socket
            .as_ref()
            .map(UdpSocket::local_addr)
            .transpose()?;

        // One for the process: the match server converts, the lobby gives
        // tokens, the web page takes them.
        let replays = Arc::new(matches::replays_of(options.replays.clone()));
        // The shooting range's tokens: the lobby gives them, the web page takes them.
        let ranges = Arc::new(RangeDesk::new());

        let host: Arc<dyn MatchHost> = Arc::new(RegistryHost(registry.clone()));
        let bind_lobby = {
            let (store, accounts, results, inbox, replays, relays, ranges) = (
                store.clone(),
                accounts.clone(),
                results.clone(),
                inbox.clone(),
                replays.clone(),
                relays.clone(),
                ranges.clone(),
            );
            move |settings: lobby::Settings| {
                Lobby::bind(
                    settings,
                    relays.clone(),
                    store.clone(),
                    accounts.clone(),
                    results.clone(),
                    host.clone(),
                    inbox.clone(),
                )
                .map(|lobby| lobby.with_replays(replays.clone()).with_range_desk(ranges.clone()))
            }
        };
        // The lobby runs as srp does (`Options::profile`, its one setting).
        options.lobby.profile = match options.profile.as_ref() {
            Profile::Online => lobby::Profile::Online,
            Profile::Offline(_) => lobby::Profile::Offline,
        };
        let first_lobby = bind_lobby(options.lobby.clone())?;
        let lobby_addr = first_lobby.local_addr()?;
        // Started again, it is on the address it got.
        let lobby_settings = lobby::Settings {
            bind: lobby_addr.to_string(),
            ..options.lobby.clone()
        };

        let listener = TcpListener::bind(&options.login_bind)?;
        let login_addr = listener.local_addr()?;
        // Here, not on every sign-in: srp started from another folder
        // would refuse them all.
        let key = options.sign_in_key.clone().map_err(io::Error::other)?;
        let endpoint = Endpoint {
            public_host: options.login_public_host.clone(),
            lobby_host: options.lobby.public_host.clone(),
            lobby_port: lobby_addr.port(),
            local_peers: options.lobby.local_peers,
            key,
            // Older games are kept out from their sign-in on; the lobby
            // refuses the sessions they had before (`patch_check`).
            revision_gate: RevisionGate {
                min: options.lobby.min_patch_revision,
                exempt: options.bots.clone(),
            },
            relays: relays.clone(),
            profile: options.profile.clone(),
        };

        let mut threads = Vec::new();
        match matches::replay::start(replays.clone()) {
            Some(Ok(thread)) => threads.push(thread),
            Some(Err(error)) => log::error!("Replays: the conversion thread failed: {error}"),
            None => log::info!("Replays are off (SRP_REPLAY_DIR)"),
        }
        let journal = match options.profile.as_ref() {
            Profile::Online => None,
            Profile::Offline(real) => Some(real.journal.clone()),
        };
        let settling = Settling::start()?;
        {
            let (registry, store, accounts, results, inbox, stop, replays, relays, bot_tuning) = (
                registry.clone(),
                store.clone(),
                accounts.clone(),
                results.clone(),
                inbox.clone(),
                stop.clone(),
                replays.clone(),
                relays.clone(),
                bot_tuning.clone(),
            );
            let settling = settling.clone();
            let folders = options.match_folders.clone();
            let mut socket = Some(match_socket);
            let flag = stop.clone();
            threads.push(supervise("match", stop, move || {
                let socket = match socket.take() {
                    Some(socket) => socket,
                    None => UdpSocket::bind(match_addr)?,
                };
                let settler = Settler::new(
                    store.clone(),
                    accounts.clone(),
                    results.clone(),
                    inbox.clone(),
                    settling.clone(),
                )
                .journaling(journal.clone());
                matches::run_on_with_replays(
                    &socket,
                    registry.clone(),
                    store.clone(),
                    settler,
                    relays.clone(),
                    &flag,
                    Some(replays.clone()),
                    bot_tuning.clone(),
                    folders.clone(),
                )
            }));
        }
        // Mutes are kept by the voice ids: the key outlives a restart, and
        // without it there is no voice (never a key of the moment, which
        // would lose every player's mutes).
        let id_key = match voice_socket
            .as_ref()
            .map(|_| matches::voice::id_key_from_env())
        {
            Some(Err(error)) => {
                log::error!("srp: voice chat is OFF: its voice ids' key: {error}");
                None
            }
            Some(Ok(key)) => Some(key),
            None => None,
        };
        if let (Some(socket), Some(voice_addr), Some(id_key)) = (voice_socket, voice_addr, id_key) {
            let (registry, flag, relays) = (registry.clone(), stop.clone(), relays.clone());
            let mut socket = Some(socket);
            threads.push(supervise("voice", stop.clone(), move || {
                let socket = match socket.take() {
                    Some(socket) => socket,
                    None => UdpSocket::bind(voice_addr)?,
                };
                matches::voice::run(&socket, registry.clone(), id_key, relays.clone(), &flag)
            }));
        }
        {
            let mut first = Some(first_lobby);
            threads.push(supervise("lobby", stop.clone(), move || {
                match first.take() {
                    Some(lobby) => lobby,
                    None => bind_lobby(lobby_settings.clone())?,
                }
                .run()
            }));
        }
        {
            let (store, accounts) = (store.clone(), accounts.clone());
            let mut first = Some(listener);
            // Never joined: it waits in `accept`.
            supervise("login", stop.clone(), move || {
                let listener = match first.take() {
                    Some(listener) => listener,
                    None => TcpListener::bind(login_addr)?,
                };
                login::serve(&listener, store.clone(), accounts.clone(), &endpoint)
            });
        }
        {
            let store = store.clone();
            supervise("collector", stop.clone(), move || {
                login::run_collector(store.clone());
                Ok(())
            });
        }
        log::info!(
            "srp: 0.26g servers started: login TCP {login_addr}, lobby UDP {lobby_addr}, match \
             UDP {match_addr}, voice {}",
            voice_addr.map_or("off".to_owned(), |addr| format!("UDP {addr}"))
        );
        Ok(Self {
            store,
            accounts,
            results,
            registry,
            inbox,
            replays,
            ranges,
            login_addr,
            lobby_addr,
            match_addr,
            voice_addr,
            min_patch_revision: options.lobby.min_patch_revision,
            bot_tuning,
            pools: web_server::Pools::new(
                &options.lobby.maps,
                &options.lobby.rooms.extra_maps,
            ),
            bot_data,
            settling,
            missions_left_out,
            stop,
            threads,
        })
    }

    /// What makes the web page a 0.26g one (`web_server::run_026g`): these
    /// accounts, and the lobby told of what the page changes.
    pub fn web_game(&self) -> web_server::Game {
        web_server::Game {
            accounts: self.accounts.clone(),
            matches: Arc::new(RegistryHost(self.registry.clone())),
            lobby: Arc::new(WebLink {
                inbox: self.inbox.clone(),
            }),
            downloads: Arc::new(web_server::Downloads::over(
                offered_base(),
                offered_patches(),
                offered_game(),
                Some(session::persist::data_dir().join(MIRRORS_FILE)),
            )),
            min_patch_revision: self.min_patch_revision,
            replays: Some(self.replays.clone()),
            ranges: Some(self.ranges.clone()),
            bots: Some(self.bot_tuning.clone()),
            results: self.results.clone(),
            pools: self.pools.clone(),
            bot_data: self.bot_data.clone(),
            missions_left_out: self.missions_left_out.clone(),
        }
    }

    /// Stop the lobby and the match server and wait for them; what the
    /// accounts and the store hold is written. (The login server's thread
    /// waits in `accept` and ends with the process.)
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.inbox.stop();
        // A conversion under way ends first (about two seconds at most).
        self.replays.stop();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
        self.settling.finish_to_stop();
        self.accounts.flush();
        self.store.flush();
    }
}

/// Run one server on a thread of its own, starting it again (after a short
/// delay) if it returns or panics, until `stop` is set: a failing server
/// must not take the others down.
fn supervise(
    name: &'static str,
    stop: Arc<AtomicBool>,
    mut run: impl FnMut() -> io::Result<()> + Send + 'static,
) -> JoinHandle<()> {
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            loop {
                let outcome = std::panic::catch_unwind(AssertUnwindSafe(&mut run));
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                match outcome {
                    Ok(Ok(())) => log::warn!("{name} server exited; restarting"),
                    Ok(Err(error)) => log::error!("{name} server failed: {error}; restarting"),
                    Err(_) => log::error!("{name} server panicked; restarting"),
                }
                thread::sleep(RESTART_DELAY);
            }
        })
        .expect("failed to spawn server thread")
}

/// `GET /bot-data`'s files (`web_server::BotData`), each under its path in the mapdata folder, where `srp_offline` reads
/// it: of each map offered against bots, and each retired one they played (`kept_projects`), whose built files are there,
/// its map file and its three built files (`built/<name>`), then the routes, leaves and grass files the bots read (under their default names).
fn bot_data_files(
    built: &lobby::pvb::BuiltMaps,
    mapdata: Option<&matches::Mapdata>,
) -> Vec<(String, std::path::PathBuf)> {
    use matches::bots::{grass, leaves, routes};
    let Some(matches::Mapdata { dir, .. }) = mapdata else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for source in session::v026g::pvb::kept_projects().into_iter().filter(|source| built.ready(source).is_ok()) {
        let name = mapdata::format::file_name(source);
        files.push((name.clone(), dir.join(&name)));
        if let (Some(built_dir), Some((_, Ok(names)))) =
            (&built.dir, built.files.iter().find(|(project, _)| project == source))
        {
            files.extend(names.iter().map(|name| (format!("built/{name}"), built_dir.join(name))));
        }
    }
    let var_os = |name: &str| std::env::var_os(name);
    if let routes::Source::Set(path) | routes::Source::Default(path) =
        routes::Source::choose(var_os("SRP_BOT_ROUTES").as_deref(), Some(dir))
    {
        files.push((routes::DEFAULT_FILE.to_owned(), path));
    }
    for (variable, name) in [("SRP_BOT_LEAVES", leaves::DEFAULT_FILE), ("SRP_BOT_GRASS", grass::DEFAULT_FILE)] {
        if let leaves::Source::Set(path) | leaves::Source::Default(path) =
            leaves::Source::choose_file(var_os(variable).as_deref(), Some(dir), name)
        {
            files.push((name.to_owned(), path));
        }
    }
    files.sort();
    files.dedup();
    files
}
