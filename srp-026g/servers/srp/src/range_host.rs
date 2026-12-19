//! The shooting range's local host (`srp_offline range`, `docs/notes/shooting-range.md`, "The local host"): one range
//! match on the player's own PC, made of the setup the real server handed it, for the one game that was told of it.
//!
//! - The match is the lobby's own (`lobby_server::v026g::range_match`, moved over by [`crate::v026g::match_setup`]),
//!   made under the setup's match id ([`GivenMatchId`]): the id the real lobby's `82` gave the game, so the static info
//!   carries [`match_server::v026g::static_id`] of it, as any match's. Its one human place is the setup's match
//!   session's: a game that connects with another session has no seat.
//! - The match server alone ([`match_server::v026g::run_alone`]) on a UDP port of 127.0.0.1 the system gives: no login
//!   server, no lobby, no web page, no account, no bots' maps, no recording.
//! - [`Host::serve`] writes `ready <port>\n` once the match is made and its server runs, and nothing else, then returns
//!   when the match is over: by its player's leave, 45 s after its game went silent, or when no game reached it within
//!   [`NO_GAME`].

#![forbid(unsafe_code)]

use std::io::Write;
use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use match_server::v026g::{self as matches, GivenMatchId, MatchEnd, MatchRegistry, MatchResult};
use session::v026g::range_setup::RangeSetup;

/// Where it listens, and the host its games are told: this PC only.
pub const HOST: &str = "127.0.0.1";

/// A range no game reached in this long after it was made is over (docs/notes/shooting-range.md: 120 s after `ready`; the match is made
/// a moment before).
pub const NO_GAME: Duration = Duration::from_secs(120);

/// The account the match's player is put under: the local host has no accounts, and nothing it pays or records
/// reads one; any but 0 (the targets') will do.
const ACCOUNT: u32 = 1;

/// How long an ended match is given to leave the match server (its clients hear the end: `Timing::linger`, 5 s)
/// before the server is stopped all the same.
const LINGER_AT_MOST: Duration = Duration::from_secs(15);

/// Why a range could not be hosted.
#[derive(Debug, PartialEq, Eq)]
pub enum Failed {
    /// Before `ready`: nothing was announced (`srp_offline` exits with 2).
    Start(String),
    /// After `ready`: the match server stopped before its match was over.
    Run(String),
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Start(why) => write!(f, "could not start: {why}"),
            Self::Run(why) => write!(f, "stopped before its match was over: {why}"),
        }
    }
}

/// The range match made and its port bound; not served yet.
pub struct Host {
    socket: UdpSocket,
    registry: Arc<MatchRegistry>,
    match_id: u32,
    port: u16,
}

impl Host {
    /// The match of `setup`, made in a registry of its own on a free port of [`HOST`].
    pub fn bind(setup: &RangeSetup) -> Result<Self, String> {
        Self::bind_with(setup, |registry| registry)
    }

    /// [`Self::bind`] whose registry is changed by `change` before the match is made: for the tests, whose game data
    /// has no range map (`MatchRegistry::with_range_stations`).
    pub fn bind_with(
        setup: &RangeSetup,
        change: impl FnOnce(MatchRegistry) -> MatchRegistry,
    ) -> Result<Self, String> {
        let match_id = GivenMatchId::new(setup.match_id)
            .ok_or_else(|| format!("the setup's match id {:#x} is none a match may have", setup.match_id))?;
        let (pool, made) = crate::v026g::match_setup(lobby_server::v026g::range_match(setup, ACCOUNT)?);
        if pool != session::QueuePool::GrowingRoster {
            return Err(format!("the range match is of the pool {pool:?}, not the growing roster's"));
        }
        let socket = UdpSocket::bind((HOST, 0)).map_err(|error| format!("a UDP port on {HOST}: {error}"))?;
        let port = socket
            .local_addr()
            .map_err(|error| format!("the UDP port's address: {error}"))?
            .port();
        let registry = Arc::new(change(MatchRegistry::new(HOST, port)));
        let ticket = registry
            .create_growing_as(match_id, made)
            .map_err(|error| format!("the range match: {error}"))?;
        log::info!(
            "srp_offline range: match {:#x} made on map {} for session {:#x}, at {HOST}:{port}",
            ticket.match_id,
            setup.map,
            setup.match_session
        );
        Ok(Self {
            socket,
            registry,
            match_id: ticket.match_id,
            port,
        })
    }

    /// The UDP port its game connects to.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Runs the match server, writes `ready <port>\n` to `ready` (flushed; the one thing ever written there), and
    /// returns how the match ended once it is over. Its games are taken to be of `game_revision`; a match no game
    /// reached within `no_game` ends as [`MatchEnd::NoShow`].
    pub fn serve(self, mut ready: impl Write, game_revision: u8, no_game: Duration) -> Result<MatchEnd, Failed> {
        let Self {
            socket,
            registry,
            match_id,
            port,
        } = self;
        let (results, ended) = mpsc::channel::<MatchResult>();
        let stop = Arc::new(AtomicBool::new(false));
        let server = {
            let (registry, stop) = (registry.clone(), stop.clone());
            thread::Builder::new()
                .name("match".to_owned())
                .spawn(move || matches::run_alone(&socket, registry, results, &stop, game_revision, no_game))
                .map_err(|error| Failed::Start(format!("the match server's thread: {error}")))?
        };
        let stop_server = || {
            stop.store(true, Ordering::Relaxed);
            server.join()
        };
        if let Err(error) = writeln!(ready, "ready {port}").and_then(|()| ready.flush()) {
            let _ = stop_server();
            return Err(Failed::Start(format!("the ready line: {error}")));
        }
        drop(ready);
        log::info!("srp_offline range: ready on port {port}");
        log::logger().flush();
        // Its one match: the server sends nothing else (a match is made here only by `bind`).
        let end = loop {
            match ended.recv() {
                Ok(result) if result.match_id == match_id => break Some(result.end),
                Ok(result) => log::warn!("srp_offline range: match {:#x} ended, not ours", result.match_id),
                // The server's loop returned (a socket error) and dropped its sink.
                Err(mpsc::RecvError) => break None,
            }
        };
        if let Some(end) = end {
            log::info!("srp_offline range: match {match_id:#x} is over ({end:?})");
            // Its clients hear the end while it lingers; it leaves the registry after.
            let since = Instant::now();
            while registry.match_count() > 0 && since.elapsed() < LINGER_AT_MOST {
                match ended.recv_timeout(Duration::from_millis(100)) {
                    Err(RecvTimeoutError::Disconnected) => break,
                    Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                }
            }
        }
        let stopped = stop_server();
        match (end, stopped) {
            (Some(end), _) => Ok(end),
            (None, Ok(Err(error))) => Err(Failed::Run(format!("the match server: {error}"))),
            (None, Ok(Ok(()))) => Err(Failed::Run("the match server stopped".to_owned())),
            (None, Err(_)) => Err(Failed::Run("the match server panicked".to_owned())),
        }
    }
}
