//! The 0.26g match server's socket: one UDP port for every match. A
//! datagram goes to the match of the client that sent it; a new client is
//! placed by the session in its 0xD8, through the registry the lobby made
//! the match in. (0.21d: `srp-021d/servers/match-server/src/server.rs`.)

use std::collections::{HashMap, HashSet};
use std::io;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use session::SessionStore;
use session::v026g::replays::Replays;
use survarium::v026g::match_msgs::{ClientMessage, id, parse_client};
use udp_transport::relay::Peer;
use udp_transport::{Config, Event, PacketLog, Table, Transport};

use super::Settings;
use super::bots::tuning::LiveTuning;
use super::game::Game;
use super::record::{Desk, Recorder};
use super::registry::{MatchEnd, MatchRegistry, MatchResult, PlayerResult, ResultsSink};

// Compile-time check: `Game` must stay `Send` so concurrent bot matches can be moved
// to worker threads for `Game::poll` and returned to the main thread for ownership & drop.
const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<Game>();
};

/// How long a receive waits before the matches are advanced anyway.
const RECEIVE_WAIT: Duration = Duration::from_millis(5);
const HOUSEKEEPING: Duration = Duration::from_secs(1);
/// How often the registry is told how each match stands
/// (`MatchRegistry::live_matches`).
const LIVE_EVERY: Duration = Duration::from_secs(1);
/// Larger than any client datagram (508 bytes).
const RECEIVE_BUFFER: usize = 2048;
/// How many stray addresses are remembered before the list starts over.
const STRAYS_KEPT: usize = 256;
/// An address that sent this many datagrams without connecting (0xD8), over
/// [`STRAY_PATIENCE`] or longer, is told to disconnect: a client of a match
/// that ended with a restart keeps sending, and what answers it (acks,
/// keep-alives) tells it the connection is fine.
const STRAY_LIMIT: u32 = 3;
/// How long an address is heard without its 0xD8 before it is told to
/// disconnect. A client that connects sends its 0xD8 in its first datagram
/// and again every 500 ms until it is acked, with no end (transport.md
/// section 4: D8, lifetime none, resend 500), and a keep-alive every 100 ms
/// in between (section 6). So one whose first datagram was lost on the way
/// has sent three datagrams with no 0xD8 after 300 ms; told to disconnect
/// then (0xFD: the client drops the connection at once, 0x3FDEED), it never
/// sent its second. Seen live on 2026-10-12: the player got into its match
/// 32 s later, through a new sign-in. Six of its 0xD8 fit in this.
const STRAY_PATIENCE: Duration = Duration::from_secs(3);

/// An address that sends without being placed or connecting.
struct Stray {
    since: Instant,
    datagrams: u32,
    /// Told to disconnect: once.
    told: bool,
}

/// The players who gave their place in `game` up: by their own word
/// (0xE0), not by a link or a game that broke, or removed as idle
/// (anti-AFK, as a player who leaves). Each session can be put in another
/// match, and the queue no longer sends it back to this one when it presses
/// Play. (Until 2026-10-12 it did, for as long as the match ran: live, a
/// player who left a match of two was sent back to it three times.) The
/// place stays in the roster, and the lobby takes the player out of its
/// room; joining it again while the match is played puts it in as a new
/// place (the owner's of 2026-10-19), and the result counts its latest
/// place only.
fn release_quits(game: &mut Game, registry: &MatchRegistry, store: &SessionStore) {
    for (session_id, account_id) in game.take_quits() {
        registry.release(session_id);
        store.leave_match(account_id);
        log::info!(
            "Match {:#x}: session {session_id:#x} gave its place up (it left by its own word, \
             0xE0, or was removed as idle), and its room if it was in one",
            game.id
        );
    }
}

/// The 0.26g match server: runs every match the lobby makes in `registry`
/// on the configured UDP port (`SRP_BIND_HOST`, `SRP_MATCH_PORT`), and
/// hands each finished one to `results`. Returns only on a socket error.
///
/// `store` is the sessions' store: a client seen in a match keeps its
/// session alive while its lobby connection is closed.
pub fn run(
    registry: Arc<MatchRegistry>,
    store: Arc<SessionStore>,
    results: impl ResultsSink + 'static,
) -> io::Result<()> {
    let config = vostok::config::get();
    let socket = UdpSocket::bind(config.match_server.bind_addr())?;
    let settings = Settings::from_env(bot_tuning_from_env()?);
    let switch = |on: bool| if on { "on" } else { "off" };
    log::info!(
        "Match server (0.26g) on {}; late inputs: {:?}, clock correction: {}, initial world \
         check: {}, relays packed for {} ms, match threads: {}",
        config.match_server.bind_addr(),
        settings.late_inputs,
        switch(settings.clock_correction),
        switch(settings.check_initial_world),
        settings.pack.as_millis(),
        settings.match_threads
    );
    serve(
        listen(&socket, udp_transport::relay::Relays::from_env()?)?,
        config.match_server.port,
        registry,
        store,
        Box::new(results),
        settings,
        &AtomicBool::new(false),
    )
}

/// [`run`] on a socket already bound, until `stop` is set: for a caller
/// that picks the address itself (`servers/srp`, and its tests on a free
/// port). The clients are told the port of `registry` ([`MatchRegistry::
/// port`]). The settings are the environment's, as [`run`]'s.
pub fn run_on(
    socket: &UdpSocket,
    registry: Arc<MatchRegistry>,
    store: Arc<SessionStore>,
    results: impl ResultsSink + 'static,
    stop: &AtomicBool,
) -> io::Result<()> {
    let relays = udp_transport::relay::Relays::from_env()?;
    run_on_with_replays(socket, registry, store, results, relays, stop, None, bot_tuning_from_env()?)
}

/// `SRP_BOT_TUNING`, parsed, with the admin page's changes (`SRP_BOT_ADMIN_TUNING`, [`LiveTuning`]): a file the server
/// cannot use is an error that says why, never the defaults. A caller that starts the server in a thread of a supervisor
/// parses it before that ([`run_on_with_replays`]), so that the error stops the program at its start; srp's admin page
/// shares the same store.
pub fn bot_tuning_from_env() -> io::Result<Arc<LiveTuning>> {
    // TEST ONLY: the client tests (`bots/client_tests`). A server that cannot run them, or that looks live, does not start with
    // `SRP_CLIENT_TEST` set.
    #[cfg(not(feature = "client-test"))]
    if std::env::var_os("SRP_CLIENT_TEST").is_some_and(|v| !v.is_empty()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "SRP_CLIENT_TEST is set, but this build has no client tests (cargo feature `client-test`): it is for a local server only",
        ));
    }
    let live = LiveTuning::from_env().map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why))?;
    #[cfg(feature = "client-test")]
    {
        let loaded = live.for_match();
        super::bots::client_tests::init(loaded.tuning().hash(), loaded.data_line()).map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why))?;
    }
    Ok(Arc::new(live))
}

/// [`run_on`] whose recordings' writer tells `replays` of every file it
/// keeps, drops or deletes (`SRP_REPLAY_DIR`, `super::replay`): srp's, one
/// for the process, which its lobby and web page share. `relays`: the
/// relays whose tunnel addresses may say a datagram's own address
/// (`SRP_RELAYS`, parsed once by the caller). `bot_tuning` is what the
/// matches' bots run on ([`bot_tuning_from_env`]): parsed by the caller, so that a
/// restart of this server keeps the store the admin page changes.
// main's `relays` beside the bots' `bot_tuning`: each parsed once by the caller, srp.
#[allow(clippy::too_many_arguments)]
pub fn run_on_with_replays(
    socket: &UdpSocket,
    registry: Arc<MatchRegistry>,
    store: Arc<SessionStore>,
    results: impl ResultsSink + 'static,
    relays: udp_transport::relay::Relays,
    stop: &AtomicBool,
    replays: Option<Arc<Replays>>,
    bot_tuning: Arc<LiveTuning>,
) -> io::Result<()> {
    let mut settings = Settings::from_env(bot_tuning);
    if let Some(record) = settings.record.as_mut() {
        record.replays = replays.map(Desk);
    }
    let switch = |on: bool| if on { "on" } else { "off" };
    log::info!(
        "Match server (0.26g) on UDP {}; late inputs: {:?}, clock correction: {}, initial world \
         check: {}, relays packed for {} ms, match threads: {}",
        socket.local_addr()?,
        settings.late_inputs,
        switch(settings.clock_correction),
        switch(settings.check_initial_world),
        settings.pack.as_millis(),
        settings.match_threads
    );
    let port = registry.port();
    serve(
        listen(socket, relays)?,
        port,
        registry,
        store,
        Box::new(results),
        settings,
        stop,
    )
}

/// `socket` as [`serve`] reads it: by peer, `relays`' tunnel addresses
/// saying their datagrams' own addresses, and a receive that returns in
/// time for the loop's timers.
pub(crate) fn listen(
    socket: &UdpSocket,
    relays: udp_transport::relay::Relays,
) -> io::Result<udp_transport::relay::Datagrams<'_>> {
    socket.set_read_timeout(Some(RECEIVE_WAIT))?;
    udp_transport::relay::Datagrams::new(socket, relays)
}

/// The loop of [`run`] on a socket already bound ([`listen`]), until `stop`
/// is set. `port` is the one the clients are told (0xE3).
pub(crate) fn serve(
    mut socket: udp_transport::relay::Datagrams<'_>,
    port: u16,
    registry: Arc<MatchRegistry>,
    store: Arc<SessionStore>,
    results: Box<dyn ResultsSink>,
    settings: Settings,
    stop: &AtomicBool,
) -> io::Result<()> {
    let mut server = Server::new(port, registry, store, results, settings, Instant::now());
    server.packet_log = PacketLog::from_env();
    let mut buffer = [0; RECEIVE_BUFFER];
    while !stop.load(Ordering::Relaxed) {
        match socket.recv_from(&mut buffer) {
            Ok((len, peer)) => server.receive(peer, &buffer[..len], Instant::now()),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            // Windows reports a datagram to a closed port on the next receive.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
            Err(error) => return Err(error),
        }
        for (addr, datagram) in server.poll(Instant::now()) {
            if let Err(error) = socket.send_to(&datagram, addr) {
                log::debug!("Can't send to {addr}: {error}");
            }
        }
    }
    Ok(())
}

/// Result of polling one match on a worker or main thread.
struct PolledGame {
    id: u32,
    game: Game,
    /// `None` if polling panicked in a non-test build (the match is isolated
    /// and closed on the main thread rather than taking down other live matches).
    datagrams: Option<Vec<(Peer, Vec<u8>)>>,
}

enum WorkerMsg {
    Poll {
        games: Vec<(u32, Game)>,
        now: Instant,
    },
    FreeMemory,
    Shutdown,
}

enum WorkerOut {
    Polled(Vec<PolledGame>),
    Freed,
}

struct PollWorker {
    tx: mpsc::SyncSender<WorkerMsg>,
    rx: mpsc::Receiver<WorkerOut>,
    handle: Option<thread::JoinHandle<()>>,
}

/// Persistent worker pool for polling concurrent bot matches (`SRP_MATCH_THREADS`).
///
/// The main thread stays thread 0 and retains ownership of every [`Game`] before
/// and after each poll (so `Game::new` and `Game::drop`, including `SearchMemory`'s
/// thread-local match count, always run on the main thread). When fewer than two
/// bot matches are active or `workers` is empty, polling stays inline on the main
/// thread with zero channel or allocation overhead.
struct PollPool {
    workers: Vec<PollWorker>,
}

#[cfg(not(test))]
fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.as_str()
    } else {
        "non-string panic payload"
    }
}

fn poll_game_owned(id: u32, mut game: Game, now: Instant) -> PolledGame {
    #[cfg(not(test))]
    let datagrams = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| game.poll(now)))
    {
        Ok(out) => Some(out),
        Err(payload) => {
            log::error!(
                "Match {id:#x} panicked during poll and will be closed: {}",
                panic_message(&*payload)
            );
            None
        }
    };
    #[cfg(test)]
    let datagrams = Some(game.poll(now));
    PolledGame {
        id,
        game,
        datagrams,
    }
}

fn poll_game_mut(game: &mut Game, now: Instant) -> Option<Vec<(Peer, Vec<u8>)>> {
    #[cfg(not(test))]
    {
        let id = game.id;
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| game.poll(now))) {
            Ok(out) => Some(out),
            Err(payload) => {
                log::error!(
                    "Match {id:#x} panicked during poll and will be closed: {}",
                    panic_message(&*payload)
                );
                None
            }
        }
    }
    #[cfg(test)]
    {
        Some(game.poll(now))
    }
}

impl PollPool {
    fn new(total_threads: usize) -> Self {
        let worker_count = total_threads.saturating_sub(1);
        let mut workers = Vec::with_capacity(worker_count);
        for index in 0..worker_count {
            let (tx, rx_in) = mpsc::sync_channel::<WorkerMsg>(1);
            let (tx_out, rx) = mpsc::sync_channel::<WorkerOut>(1);
            let name = format!("match-poll-{}", index + 1);
            match thread::Builder::new().name(name.clone()).spawn(move || {
                while let Ok(msg) = rx_in.recv() {
                    match msg {
                        WorkerMsg::Poll { games, now } => {
                            let polled = games
                                .into_iter()
                                .map(|(id, game)| poll_game_owned(id, game, now))
                                .collect();
                            if tx_out.send(WorkerOut::Polled(polled)).is_err() {
                                break;
                            }
                        }
                        WorkerMsg::FreeMemory => {
                            super::bots::free_worker_thread_memory();
                            if tx_out.send(WorkerOut::Freed).is_err() {
                                break;
                            }
                        }
                        WorkerMsg::Shutdown => break,
                    }
                }
            }) {
                Ok(handle) => workers.push(PollWorker {
                    tx,
                    rx,
                    handle: Some(handle),
                }),
                Err(error) => {
                    log::error!("Match server: couldn't start worker thread {name}: {error}");
                }
            }
        }
        Self { workers }
    }

    fn is_single_thread(&self) -> bool {
        self.workers.is_empty()
    }

    /// Polls `games` (expected sorted by match id for deterministic bucket split)
    /// across the main thread and persistent workers, returning all matches sorted
    /// by match id.
    fn poll_batch(&self, games: Vec<(u32, Game)>, now: Instant) -> Vec<PolledGame> {
        let count = games.len();
        let threads = (self.workers.len() + 1).min(count).max(1);
        if threads <= 1 {
            return games
                .into_iter()
                .map(|(id, game)| poll_game_owned(id, game, now))
                .collect();
        }
        let mut buckets: Vec<Vec<(u32, Game)>> = (0..threads)
            .map(|_| Vec::with_capacity(count.div_ceil(threads)))
            .collect();
        for (idx, item) in games.into_iter().enumerate() {
            buckets[idx % threads].push(item);
        }
        let mut buckets = buckets.into_iter();
        let main_bucket = buckets.next().unwrap_or_default();
        let mut dispatched = Vec::with_capacity(threads - 1);
        let mut fallback = Vec::new();
        for (worker_idx, bucket) in buckets.enumerate() {
            match self.workers[worker_idx]
                .tx
                .send(WorkerMsg::Poll { games: bucket, now })
            {
                Ok(()) => dispatched.push(worker_idx),
                Err(mpsc::SendError(WorkerMsg::Poll { games, .. })) => {
                    log::error!(
                        "Match poll worker {} channel closed; falling back to main thread",
                        worker_idx + 1
                    );
                    fallback.extend(games);
                }
                Err(_) => {}
            }
        }
        let mut polled = Vec::with_capacity(count);
        for (id, game) in main_bucket.into_iter().chain(fallback) {
            polled.push(poll_game_owned(id, game, now));
        }
        for worker_idx in dispatched {
            match self.workers[worker_idx].rx.recv() {
                Ok(WorkerOut::Polled(out)) => polled.extend(out),
                Ok(WorkerOut::Freed) => {
                    log::error!(
                        "Match poll worker {} returned unexpected Freed response",
                        worker_idx + 1
                    );
                }
                Err(error) => {
                    log::error!(
                        "Match poll worker {} failed while polling: {error}",
                        worker_idx + 1
                    );
                }
            }
        }
        polled.sort_by_key(|item| item.id);
        polled
    }

    /// Asks every idle worker thread to release its thread-local search scratch
    /// and caches once no bot matches remain on the server.
    fn free_worker_memory(&self) {
        let mut sent = Vec::with_capacity(self.workers.len());
        for (idx, worker) in self.workers.iter().enumerate() {
            if worker.tx.send(WorkerMsg::FreeMemory).is_ok() {
                sent.push(idx);
            }
        }
        for idx in sent {
            let _ = self.workers[idx].rx.recv();
        }
    }
}

impl Drop for PollPool {
    fn drop(&mut self) {
        for worker in &self.workers {
            let _ = worker.tx.send(WorkerMsg::Shutdown);
        }
        for worker in &mut self.workers {
            if let Some(handle) = worker.handle.take() {
                let _ = handle.join();
            }
        }
    }
}

fn finish_game_poll(
    game: &mut Game,
    registry: &MatchRegistry,
    store: &SessionStore,
    results_sink: &mut dyn ResultsSink,
    now: Instant,
    tell_live: bool,
    results: &mut Vec<MatchResult>,
) {
    // A player removed as idle (anti-AFK) gives its place up there,
    // and the chat says so (the lobby, through srp).
    release_quits(game, registry, store);
    for removed in game.take_idle_removed() {
        results_sink.idle_removed(removed);
    }
    for (place, account_id) in game.take_rejected_joins() {
        if registry.release_place(game.id, place) {
            store.matchmaking().join_failed(account_id);
        }
    }
    // The phase with the admission, in one record: a join reads both (Keeper's late joiner).
    registry.set_admitting(
        game.id,
        game.roster_size(),
        game.admission(now),
        game.live_phase(),
    );
    if tell_live {
        registry.set_live(game.id, game.live_now(now));
    }
    results.extend(game.take_result());
}

pub(crate) struct Server {
    port: u16,
    registry: Arc<MatchRegistry>,
    store: Arc<SessionStore>,
    results: Box<dyn ResultsSink>,
    settings: Settings,
    packet_log: Option<PacketLog>,
    /// `SRP_RECORD_DIR`: the match recordings' writer.
    recorder: Option<Recorder>,
    pub(crate) games: HashMap<u32, Game>,
    /// Persistent worker pool for polling concurrent bot matches.
    poll_pool: PollPool,
    /// Whether worker threads have polled bot matches since their last memory cleanup.
    workers_used_for_bots: bool,
    /// Clients not yet placed: their 0xD8 hasn't come.
    pending: HashMap<Peer, Transport>,
    /// Each placed client's match and roster place.
    routes: HashMap<Peer, (u32, usize)>,
    /// Addresses already logged as sending without being placed.
    strays_logged: HashSet<Peer>,
    /// The addresses that send without being placed or connecting, while
    /// each has a transport in `pending`.
    stray_datagrams: HashMap<Peer, Stray>,
    next_housekeeping: Instant,
    next_live: Instant,
    /// For tests: the patch revision of a session the store does not hold.
    #[cfg(test)]
    pub(crate) revisions: HashMap<u32, u8>,
}

impl Server {
    pub fn new(
        port: u16,
        registry: Arc<MatchRegistry>,
        store: Arc<SessionStore>,
        results: Box<dyn ResultsSink>,
        settings: Settings,
        now: Instant,
    ) -> Self {
        let recorder = settings.record.clone().and_then(|record| {
            let (dir, min, max) = (
                record.dir.clone(),
                record.min_players,
                record.max_bytes >> 20,
            );
            match Recorder::start(record) {
                Ok(recorder) => {
                    log::info!(
                        "Match recordings in {}: kept for a match {min} players or more have \
                         entered (late joiners counted), {max} MB at most together",
                        dir.display()
                    );
                    Some(recorder)
                }
                Err(error) => {
                    log::error!("Match recordings: can't use {}: {error}", dir.display());
                    None
                }
            }
        });
        let poll_pool = PollPool::new(settings.match_threads);
        Self {
            port,
            registry,
            store,
            results,
            settings,
            packet_log: None,
            recorder,
            games: HashMap::new(),
            poll_pool,
            workers_used_for_bots: false,
            pending: HashMap::new(),
            routes: HashMap::new(),
            strays_logged: HashSet::new(),
            stray_datagrams: HashMap::new(),
            next_housekeeping: now,
            next_live: now,
            #[cfg(test)]
            revisions: HashMap::new(),
        }
    }

    pub fn receive(&mut self, addr: Peer, datagram: &[u8], now: Instant) {
        if let Some(&(match_id, index)) = self.routes.get(&addr) {
            // A game that left its place and was given a new one (it left
            // by its own word and came again, the owner's of 2026-10-19)
            // may connect from the address it had: its new 0xD8 is no
            // datagram of the place it left.
            if let Some(game) = self.games.get_mut(&match_id)
                && game.peer_index(addr) == Some(index)
                && !game
                    .gone_session(index)
                    .and_then(|session_id| self.registry.seat(session_id))
                    .is_some_and(|seat| {
                        (seat.match_id, usize::from(seat.place)) != (match_id, index)
                    })
            {
                game.receive(index, datagram, now);
                release_quits(game, &self.registry, &self.store);
                return;
            }
            self.routes.remove(&addr);
        }
        let packet_log = &self.packet_log;
        let config = Config {
            gather: self.settings.pack,
            ..Config::for_table(Table::Match)
        };
        let transport = self.pending.entry(addr).or_insert_with(|| {
            let mut transport = Transport::with_config(Table::Match, config, now);
            if let Some(Ok(log)) = packet_log
                .as_ref()
                .map(|log| log.connection(Table::Match, addr))
            {
                transport.set_log(log);
            }
            transport
        });
        for event in transport.receive(datagram, now) {
            if let Event::Message {
                id: id::CONNECT,
                payload,
            } = event
                && let Ok(ClientMessage::Connect { session, debug }) =
                    parse_client(id::CONNECT, &payload)
            {
                self.stray_datagrams.remove(&addr);
                self.connect(addr, session, debug, now);
                // The datagram with its 0xD8, for the recording.
                if let Some(&(match_id, index)) = self.routes.get(&addr)
                    && let Some(game) = self.games.get_mut(&match_id)
                {
                    game.record_in(index, datagram, now);
                }
                return;
            }
        }
        if self.stray_datagrams.len() >= STRAYS_KEPT {
            self.stray_datagrams.clear();
        }
        let stray = self.stray_datagrams.entry(addr).or_insert(Stray {
            since: now,
            datagrams: 0,
            told: false,
        });
        stray.datagrams += 1;
        let heard = now.saturating_duration_since(stray.since);
        if !stray.told && stray.datagrams >= STRAY_LIMIT && heard >= STRAY_PATIENCE {
            // Answered until now, as any client is; now it hears that this
            // is not its match.
            stray.told = true;
            transport.disconnect(now);
            log::info!(
                "{addr} sent {} datagrams in {} ms without connecting and is not in a match here \
                 (its match ended?); told to disconnect",
                stray.datagrams,
                heard.as_millis()
            );
        }
        self.log_stray(addr, datagram.len());
    }

    /// A datagram from an address that is not placed and did not connect.
    /// If the same host is placed under another port, its client's port
    /// changed after the first datagram (a NAT), and nothing it sends gets
    /// through.
    fn log_stray(&mut self, addr: Peer, len: usize) {
        let placed = self.routes.keys().find(|other| other.ip() == addr.ip());
        let Some(placed) = placed.copied() else {
            return;
        };
        if self.strays_logged.len() >= STRAYS_KEPT {
            self.strays_logged.clear();
        }
        if self.strays_logged.insert(addr) {
            log::info!(
                "{addr} sent {len} bytes but is not a placed client; its host is placed as \
                 {placed}: the client's port may have changed"
            );
        }
    }

    /// A client's 0xD8: put it in its place in its match.
    fn connect(&mut self, addr: Peer, session_id: u32, debug: u8, now: Instant) {
        let Some(mut transport) = self.pending.remove(&addr) else {
            return;
        };
        let Some(seat) = self.registry.seat(session_id) else {
            log::warn!("{addr} connected for session {session_id:#x}, which has no match seat");
            transport.disconnect(now);
            self.pending.insert(addr, transport);
            return;
        };
        if !self.games.contains_key(&seat.match_id) {
            let Some(formed) = self.registry.formed(seat.match_id) else {
                log::error!(
                    "Match {:#x} is not in the registry; {addr} is turned away",
                    seat.match_id
                );
                transport.disconnect(now);
                self.pending.insert(addr, transport);
                return;
            };
            log::info!(
                "Match {:#x}: map {} ({}), mode {}, {} players",
                formed.match_id,
                formed.played.map().id,
                formed.played.map().name,
                formed.played.lobby_number(),
                formed.places.len()
            );
            let mut game = Game::new(formed, self.port, self.settings.clone(), now);
            if let Some(recorder) = &self.recorder {
                game.start_recording(recorder, now);
            }
            self.games.insert(seat.match_id, game);
        }
        let growing = survarium::v026g::match_msgs::late_join::has_connect_capability(debug);
        if (growing && debug & 1 != 0) || (!growing && debug != 0) {
            log::info!(
                "{addr} (session {session_id:#x}) runs with -debug_hash_mismatch: a stock client \
                 like it would read an upload request (0xF6) as a world to compare"
            );
        }
        let index = usize::from(seat.place);
        let revision = self.revision_of(session_id);
        let Some(game) = self.games.get_mut(&seat.match_id) else {
            return;
        };
        if game.growing_roster() != growing {
            transport.disconnect(now);
            self.pending.insert(addr, transport);
            return;
        }
        if let Some(formed) = self.registry.formed(seat.match_id) {
            game.sync_roster(formed, now);
        }
        game.attach(index, addr, session_id, revision, transport, now);
        if survarium::v026g::match_msgs::late_join::has_world_receipts(debug) { game.enable_world_receipts(index); }
        // It answers an upload request for a tick (patch 211): the desync
        // capture asks it for the split's own tick.
        if survarium::v026g::match_msgs::late_join::has_exact_worlds(debug) { game.enable_exact_worlds(index); }
        // It takes a resync's replay inside its world (patch 278): its
        // world goes as soon as its time is answered.
        if survarium::v026g::match_msgs::late_join::has_carried_replay(debug) { game.enable_carried_replay(index); }
        self.routes.insert(addr, (seat.match_id, index));
        // The voice relay takes the place's talk only from this IP's
        // network and by this route.
        self.registry.set_connection(seat, addr);
        self.store.seen_in_match(session_id);
    }

    /// The patch revision the game of this session signed in with; 0 for a
    /// session the store does not know. How fast a game's clock takes a
    /// correction goes by it (`match_msgs::clock`), so a game that comes
    /// back to its place after an update is asked anew.
    fn revision_of(&self, session_id: u32) -> u8 {
        #[cfg(test)]
        if let Some(revision) = self.revisions.get(&session_id) {
            return *revision;
        }
        self.store.client_revision(session_id).unwrap_or(0)
    }

    pub fn poll(&mut self, now: Instant) -> Vec<(Peer, Vec<u8>)> {
        let mut datagrams = Vec::new();
        let mut results = Vec::new();
        let tell_live = now >= self.next_live;
        if tell_live {
            self.next_live = now + LIVE_EVERY;
        }
        let bot_matches = self.games.values().filter(|game| game.has_walkers()).count();
        if bot_matches < 2 || self.poll_pool.is_single_thread() {
            let mut panicked = Vec::new();
            for game in self.games.values_mut() {
                if let Some(formed) = self.registry.formed(game.id) {
                    game.sync_roster(formed, now);
                }
                let Some(out) = poll_game_mut(game, now) else {
                    panicked.push(game.id);
                    continue;
                };
                datagrams.extend(out);
                finish_game_poll(
                    game,
                    &self.registry,
                    &self.store,
                    &mut *self.results,
                    now,
                    tell_live,
                    &mut results,
                );
            }
            for match_id in panicked {
                self.cleanup_panicked(match_id);
            }
        } else {
            for game in self.games.values_mut() {
                if let Some(formed) = self.registry.formed(game.id) {
                    game.sync_roster(formed, now);
                }
            }
            let bot_ids: Vec<u32> = self
                .games
                .iter()
                .filter(|(_, game)| game.has_walkers())
                .map(|(id, _)| *id)
                .collect();
            let mut bot_games = Vec::with_capacity(bot_ids.len());
            for id in bot_ids {
                if let Some(game) = self.games.remove(&id) {
                    bot_games.push((id, game));
                }
            }
            bot_games.sort_by_key(|(id, _)| *id);

            // Poll non-bot (PvP) matches inline on the main thread first.
            let mut panicked = Vec::new();
            for game in self.games.values_mut() {
                let Some(out) = poll_game_mut(game, now) else {
                    panicked.push(game.id);
                    continue;
                };
                datagrams.extend(out);
                finish_game_poll(
                    game,
                    &self.registry,
                    &self.store,
                    &mut *self.results,
                    now,
                    tell_live,
                    &mut results,
                );
            }
            for match_id in panicked {
                self.cleanup_panicked(match_id);
            }

            // Poll concurrent bot matches across the main thread and worker pool,
            // then return ownership of every `Game` to the main thread.
            self.workers_used_for_bots = true;
            for PolledGame {
                id,
                mut game,
                datagrams: out,
            } in self.poll_pool.poll_batch(bot_games, now)
            {
                let Some(out) = out else {
                    // Drop `game` on the main thread so `SearchMemory` stays balanced.
                    drop(game);
                    self.cleanup_panicked(id);
                    continue;
                };
                datagrams.extend(out);
                finish_game_poll(
                    &mut game,
                    &self.registry,
                    &self.store,
                    &mut *self.results,
                    now,
                    tell_live,
                    &mut results,
                );
                self.games.insert(id, game);
            }
        }
        // Before the clients hear the end: back in the lobby, they ask.
        for result in results {
            // And may press Play again while this match lingers.
            self.registry.free_seats(result.match_id);
            self.results.match_ended(result);
        }
        self.pending.retain(|addr, transport| {
            datagrams.extend(
                transport
                    .poll(now)
                    .into_iter()
                    .map(|datagram| (*addr, datagram)),
            );
            !transport.is_gone(now)
        });
        let pending = &self.pending;
        self.stray_datagrams
            .retain(|addr, _| pending.contains_key(addr));
        if now >= self.next_housekeeping {
            self.next_housekeeping = now + HOUSEKEEPING.min(self.settings.timing.linger);
            self.housekeeping(now);
        }
        datagrams
    }

    /// Tears down a match whose `Game::poll` panicked (non-test builds) without
    /// taking down the other live matches on the server.
    fn cleanup_panicked(&mut self, match_id: u32) {
        self.games.remove(&match_id);
        self.routes.retain(|_, (id, _)| *id != match_id);
        if let Some(formed) = self.registry.end(match_id) {
            for place in &formed.places {
                if place.account_id != 0 {
                    self.store.leave_match(place.account_id);
                }
            }
        }
    }

    /// Finished matches free their seats; the clients in a match count as
    /// seen; a made match nobody reached is given up.
    fn housekeeping(&mut self, now: Instant) {
        let over: Vec<u32> = self
            .games
            .iter()
            .filter(|(_, game)| game.is_over(now))
            .map(|(id, _)| *id)
            .collect();
        for match_id in over {
            if let Some(mut game) = self.games.remove(&match_id)
                && let Some(result) = game.close(now)
            {
                // It did not end by itself: everyone left.
                self.results.match_ended(result);
            }
            self.routes.retain(|_, (id, _)| *id != match_id);
            self.registry.end(match_id);
            log::info!("Match {match_id:#x} is over");
        }
        if self.workers_used_for_bots && !self.games.values().any(Game::has_walkers) {
            self.poll_pool.free_worker_memory();
            self.workers_used_for_bots = false;
        }
        for game in self.games.values() {
            for session_id in game.sessions() {
                self.store.seen_in_match(session_id);
            }
        }
        for (match_id, formed_at) in self.registry.matches() {
            if !self.games.contains_key(&match_id)
                && now.saturating_duration_since(formed_at) >= self.settings.timing.unstarted
                && let Some(formed) = self.registry.end(match_id)
            {
                log::info!("Match {match_id:#x}: no client came; given up");
                self.results.match_ended(MatchResult {
                    match_id,
                    replay_id: formed.replay_id.clone(),
                    map_id: formed.played.map().id,
                    mode: formed.played.mode(),
                    twist: formed.played.armed(),
                    match_level: formed.match_level,
                    // A room's: called off, as one everyone left before its
                    // countdown (`Game::called_off`).
                    end: if formed.room_minimum.is_some() {
                        MatchEnd::NotMade
                    } else {
                        MatchEnd::NoShow
                    },
                    winner: None,
                    team_points: [0, 0],
                    round_starts: 0,
                    duration_ms: 0,
                    played_ms: None,
                    trusted_snapshot_ms: None,
                    trusted_by: 0,
                    kind: formed.kind,
                    players: formed
                        .places
                        .iter()
                        .enumerate()
                        .map(|(index, place)| PlayerResult {
                            place: index as u8,
                            session_id: place.session_id,
                            account_id: place.account_id,
                            name: place.name.clone(),
                            team: place.team,
                            driven: place.driven,
                            entered: false,
                            present_at_end: false,
                            left: false,
                            time_in_match_ms: 0,
                            statistics: None,
                            pay_statistics: None,
                            score: 0,
                            kills: 0,
                            deaths: 0,
                            longest_killstreak: 0,
                            kit_changes: 0,
                            supplies: None,
                            weapons: Vec::new(),
                            held: None,
                        })
                        .collect(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::maps::Maps;
    use crate::v026g::tests as harness;
    use session::persist::MemoryRepository;

    struct NullSink;

    impl ResultsSink for NullSink {
        fn match_ended(&mut self, _result: MatchResult) {}
    }

    fn test_store() -> Arc<SessionStore> {
        Arc::new(
            SessionStore::with_repository(
                Duration::from_secs(60),
                Box::new(MemoryRepository::default()),
            )
            .expect("memory session store"),
        )
    }

    fn add_match(
        server: &mut Server,
        registry: &MatchRegistry,
        base_session: u32,
        driven: bool,
        now: Instant,
    ) -> u32 {
        let mut setup = harness::setup(4, harness::MAP_TDM);
        for (i, player) in setup.players.iter_mut().enumerate() {
            if driven && i > 0 {
                player.driven = true;
                player.session_id = 0;
                player.account_id = 0;
            } else {
                player.session_id = base_session + i as u32;
                player.account_id = 10_000 + base_session + i as u32;
            }
        }
        let ticket = registry
            .create_with_dialect(setup, now, true)
            .expect("match created");
        let formed = registry.formed(ticket.match_id).expect("formed match");
        let game = Game::new(formed, 1236, server.settings.clone(), now);
        assert_eq!(game.has_walkers(), driven);
        server.games.insert(ticket.match_id, game);
        ticket.match_id
    }

    #[test]
    fn poll_pool_thread_counts() {
        let single = PollPool::new(1);
        assert!(single.is_single_thread());
        assert_eq!(single.workers.len(), 0);

        let multi = PollPool::new(3);
        assert!(!multi.is_single_thread());
        assert_eq!(multi.workers.len(), 2);
        multi.free_worker_memory();
    }

    #[test]
    fn parallel_bot_match_polling_runs_on_workers_and_cleans_up() {
        let now = Instant::now();
        let registry = Arc::new(MatchRegistry::new("127.0.0.1", 1236).with_last_id(100));
        let settings = Settings {
            maps: Some(Maps::new(None)),
            match_threads: 3,
            ..Settings::default()
        };
        let mut server = Server::new(
            1236,
            registry.clone(),
            test_store(),
            Box::new(NullSink),
            settings,
            now,
        );
        let bot1 = add_match(&mut server, &registry, 100, true, now);
        let bot2 = add_match(&mut server, &registry, 200, true, now);
        let bot3 = add_match(&mut server, &registry, 300, true, now);
        let pvp = add_match(&mut server, &registry, 400, false, now);

        assert!(!server.workers_used_for_bots);
        for step in 1..=4 {
            let t = now + Duration::from_millis(50 * step);
            let _ = server.poll(t);
            assert!(server.workers_used_for_bots);
            assert_eq!(server.games.len(), 4);
            assert!(server.games[&bot1].has_walkers());
            assert!(server.games[&bot2].has_walkers());
            assert!(server.games[&bot3].has_walkers());
            assert!(!server.games[&pvp].has_walkers());
        }

        // Removing all bot matches triggers worker thread-local memory cleanup on housekeeping.
        server.games.remove(&bot1);
        server.games.remove(&bot2);
        server.games.remove(&bot3);
        let _ = server.poll(now + Duration::from_secs(2));
        assert!(!server.workers_used_for_bots);
        assert_eq!(server.games.len(), 1);
        assert!(server.games.contains_key(&pvp));
    }

    #[test]
    fn parallel_poll_matches_single_thread_determinism() {
        let now = Instant::now();
        let run_with_threads = |threads: usize| {
            let registry = Arc::new(MatchRegistry::new("127.0.0.1", 1236).with_last_id(777));
            let settings = Settings {
                maps: Some(Maps::new(None)),
                match_threads: threads,
                ..Settings::default()
            };
            let mut server = Server::new(
                1236,
                registry.clone(),
                test_store(),
                Box::new(NullSink),
                settings,
                now,
            );
            let m1 = add_match(&mut server, &registry, 1000, true, now);
            let m2 = add_match(&mut server, &registry, 2000, true, now);
            let mut all_datagrams = Vec::new();
            for step in 1..=5 {
                let t = now + Duration::from_millis(40 * step);
                all_datagrams.extend(server.poll(t));
            }
            let ids: Vec<u32> = {
                let mut v: Vec<u32> = server.games.keys().copied().collect();
                v.sort_unstable();
                v
            };
            (ids, (m1, m2), all_datagrams)
        };

        let one = run_with_threads(1);
        let two = run_with_threads(2);
        assert_eq!(one.0, two.0);
        assert_eq!(one.1, two.1);
        assert_eq!(one.2, two.2);
    }

    #[test]
    fn cleanup_panicked_removes_game_routes_and_registry_seat() {
        let now = Instant::now();
        let registry = Arc::new(MatchRegistry::new("127.0.0.1", 1236).with_last_id(50));
        let settings = Settings {
            maps: Some(Maps::new(None)),
            match_threads: 2,
            ..Settings::default()
        };
        let mut server = Server::new(
            1236,
            registry.clone(),
            test_store(),
            Box::new(NullSink),
            settings,
            now,
        );
        let m1 = add_match(&mut server, &registry, 500, true, now);
        let m2 = add_match(&mut server, &registry, 600, true, now);
        let peer1 = Peer::direct("127.0.0.1:41001".parse().expect("addr"));
        let peer2 = Peer::direct("127.0.0.1:41002".parse().expect("addr"));
        server.routes.insert(peer1, (m1, 0));
        server.routes.insert(peer2, (m2, 0));

        server.cleanup_panicked(m1);

        assert!(!server.games.contains_key(&m1));
        assert!(server.games.contains_key(&m2));
        assert!(!server.routes.contains_key(&peer1));
        assert!(server.routes.contains_key(&peer2));
        assert!(!registry.is_open(m1));
        assert!(registry.is_open(m2));
    }
}
