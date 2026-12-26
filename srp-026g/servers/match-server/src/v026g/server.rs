//! The 0.26g match server's socket: one UDP port for every match. A
//! datagram goes to the match of the client that sent it; a new client is
//! placed by the session in its 0xD8, through the registry the lobby made
//! the match in. (0.21d: `srp-021d/servers/match-server/src/server.rs`.)

use std::collections::hash_map::Entry;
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
use super::registry::{
    IdleRemoved, MatchEnd, MatchRegistry, MatchResult, PlayerResult, PutOut, ResultsSink,
};

// Compile-time check: `Game` must stay `Send` so concurrent bot matches can run
// on dedicated async worker threads without blocking the main PvP / UDP I/O loop.
const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<Game>();
};

/// How long a receive waits before the matches are advanced anyway.
const RECEIVE_WAIT: Duration = Duration::from_millis(5);
/// Shorter socket wait while async bot workers are active so outbound bot
/// datagrams queued by worker threads are flushed promptly.
const RECEIVE_WAIT_BOTS: Duration = Duration::from_millis(2);
/// Maximum number of queued UDP datagrams drained per loop before polling.
const MAX_RECV_BATCH: usize = 64;
/// How often an active async bot worker advances its matches when no inbound
/// datagram wakes it sooner.
const BOT_WORKER_TICK: Duration = Duration::from_millis(5);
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
///
/// The places a match against bots holds for its players who timed out
/// (`game/rejoin_window.rs`) are told to the registry here too, when they
/// changed: the lobby sends those players back.
fn release_quits(game: &mut Game, registry: &MatchRegistry, store: &SessionStore) {
    if let Some(holds) = game.take_rejoin_holds_change() {
        registry.set_rejoin_holds(game.id, holds);
    }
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
    let workers_mode = if settings.match_threads <= 1 {
        "inline".to_owned()
    } else {
        format!("{} async bot workers", settings.match_threads)
    };
    log::info!(
        "Match server (0.26g) on {}; late inputs: {:?}, clock correction: {}, initial world \
         check: {}, relays packed for {} ms, match threads: {} ({workers_mode})",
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
    run_on_with_replays(
        socket,
        registry,
        store,
        results,
        relays,
        stop,
        None,
        bot_tuning_from_env()?,
        super::Folders::from_env(),
    )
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
    folders: super::Folders,
) -> io::Result<()> {
    let mut settings = Settings::with_folders(bot_tuning, folders);
    if let Some(record) = settings.record.as_mut() {
        record.replays = replays.map(Desk);
    }
    let switch = |on: bool| if on { "on" } else { "off" };
    let workers_mode = if settings.match_threads <= 1 {
        "inline".to_owned()
    } else {
        format!("{} async bot workers", settings.match_threads)
    };
    log::info!(
        "Match server (0.26g) on UDP {}; late inputs: {:?}, clock correction: {}, initial world \
         check: {}, relays packed for {} ms, match threads: {} ({workers_mode})",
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

/// A match server for the matches of `registry` alone, on `socket`, until `stop` is set: a shooting range's local host
/// (`srp_offline range`, `docs/notes/shooting-range.md`), whose one match its caller made in `registry`. Nothing of the
/// environment's folders: no bots' maps, no snapshot, no recording; the bots' tuning is the default (the range's
/// targets read none), and its session store is its own, empty (no lobby signs a game in here). Its games are taken to
/// be of `game_revision` (the patch revision of the one game that connects). A made match no game reached within
/// `no_game` is given up (`MatchEnd::NoShow`); every match ends in `results` as any match does.
pub fn run_alone(
    socket: &UdpSocket,
    registry: Arc<MatchRegistry>,
    results: impl ResultsSink + 'static,
    stop: &AtomicBool,
    game_revision: u8,
    no_game: Duration,
) -> io::Result<()> {
    let folders = super::Folders {
        mapdata: None,
        snapshots: None,
        record: None,
    };
    let mut settings = Settings::with_folders(Arc::default(), folders);
    settings.timing.unstarted = no_game;
    settings.unknown_revision = game_revision;
    log::info!(
        "Match server (0.26g) alone on UDP {}, its games of patch revision {game_revision}; a match no game reached \
         in {} s is given up",
        socket.local_addr()?,
        no_game.as_secs()
    );
    let port = registry.port();
    serve(
        listen(socket, udp_transport::relay::Relays::default())?,
        port,
        registry,
        Arc::new(SessionStore::new()),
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
    let mut fast_wait = false;
    while !stop.load(Ordering::Relaxed) {
        let want_fast = server.has_async_bot_matches();
        if want_fast != fast_wait {
            let timeout = if want_fast {
                RECEIVE_WAIT_BOTS
            } else {
                RECEIVE_WAIT
            };
            if socket.set_read_timeout(Some(timeout)).is_ok() {
                fast_wait = want_fast;
            }
        }
        let mut received = 0usize;
        match socket.recv_from(&mut buffer) {
            Ok((len, peer)) => {
                server.receive(peer, &buffer[..len], Instant::now());
                received = 1;
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            // Windows reports a datagram to a closed port on the next receive.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
            Err(error) => return Err(error),
        }
        // Drain any additional queued UDP datagrams in a bounded non-blocking
        // batch before running `poll()` so bursts don't interleave one-by-one.
        if received > 0 && socket.set_nonblocking(true).is_ok() {
            while received < MAX_RECV_BATCH {
                match socket.recv_from(&mut buffer) {
                    Ok((len, peer)) => {
                        server.receive(peer, &buffer[..len], Instant::now());
                        received += 1;
                    }
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock
                                | io::ErrorKind::TimedOut
                                | io::ErrorKind::ConnectionReset
                        ) =>
                    {
                        break;
                    }
                    Err(error) => {
                        let _ = socket.set_nonblocking(false);
                        return Err(error);
                    }
                }
            }
            let _ = socket.set_nonblocking(false);
        }
        for (addr, datagram) in server.poll(Instant::now()) {
            if let Err(error) = socket.send_to(&datagram, addr) {
                log::debug!("Can't send to {addr}: {error}");
            }
        }
    }
    Ok(())
}

/// Lowers an async bot-worker thread's scheduling priority on Linux (nice 5) so
/// heavy bot ticks never starve the main `match` thread (PvP + UDP I/O) or
/// `lobby` / `voice` threads, while still using all available CPU when idle.
fn lower_bot_worker_priority() {
    #[cfg(all(target_os = "linux", not(test)))]
    {
        // SAFETY: `gettid` and `setpriority` take plain integer arguments; on Linux
        // `PRIO_PROCESS` with a thread id adjusts that thread's nice value alone.
        let set = unsafe {
            let thread = libc::syscall(libc::SYS_gettid);
            libc::setpriority(libc::PRIO_PROCESS, thread as libc::id_t, 5)
        };
        if set != 0 {
            log::warn!(
                "Match server: bot worker priority not lowered: {}",
                io::Error::last_os_error()
            );
        }
    }
}

/// Boxed payload for [`BotCmd::Connect`] so hot [`BotCmd::Datagram`] entries stay small.
struct BotConnect {
    /// The id alone: a game is made of what the registry holds when the worker takes this, never of what it held when
    /// this was queued.
    match_id: u32,
    index: usize,
    addr: Peer,
    session_id: u32,
    revision: u8,
    debug: u8,
    transport: Transport,
    connect_datagram: Vec<u8>,
    now: Instant,
}

/// Inbound command from the main `match` thread to an async bot-match worker.
enum BotCmd {
    Connect(Box<BotConnect>),
    Datagram {
        match_id: u32,
        index: usize,
        addr: Peer,
        bytes: Vec<u8>,
        now: Instant,
    },
    #[cfg(test)]
    Sync {
        now: Instant,
        reply: mpsc::SyncSender<()>,
    },
    Shutdown,
}

/// Non-blocking outbound event from an async bot-match worker back to `match`.
enum BotOut {
    Datagrams(Vec<(Peer, Vec<u8>)>),
    IdleRemoved(IdleRemoved),
    PutOut(PutOut),
    MatchEnded(MatchResult),
    /// A connect for a match that was over when the worker took it: the client, to be disconnected.
    TurnedAway(Peer, Box<Transport>),
    MatchOver {
        worker_idx: usize,
        match_id: u32,
        result: Option<MatchResult>,
    },
}

struct BotWorker {
    tx: mpsc::Sender<BotCmd>,
    load: usize,
    handle: Option<thread::JoinHandle<()>>,
}

/// Pool of dedicated async worker threads that own server-bot matches for their
/// entire lifecycle (`Game::new`, `receive`, `poll`, `close`, `drop`).
///
/// The main `match` thread never executes bot logic and never blocks waiting on
/// any bot worker: inbound datagrams are pushed non-blockingly and outbound
/// datagrams / match events are drained via `try_recv()`. When `total_threads <= 1`
/// (including `Settings::default()` for deterministic unit tests), no workers
/// are spawned and bot matches run inline on `Server`.
struct BotPool {
    workers: Vec<BotWorker>,
    out_rx: mpsc::Receiver<BotOut>,
}

/// What a caught panic says.
pub(in crate::v026g) fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.as_str()
    } else {
        "non-string panic payload"
    }
}

/// Does a piece of one match's work, and keeps a panic in it to that match. None: it panicked, and the match has to be
/// closed.
fn guarded<T>(match_id: u32, op: &str, work: impl FnOnce() -> T) -> Option<T> {
    let run = || {
        #[cfg(test)]
        tests::panic_if_asked(match_id, op);
        work()
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(done) => Some(done),
        Err(payload) => {
            // A panic that no test asked for is the failure of the test that met it.
            #[cfg(test)]
            if panic_message(&*payload) != tests::ASKED_PANIC {
                std::panic::resume_unwind(payload);
            }
            log::error!("Match {match_id:#x} panicked during {op} and will be closed: {}", panic_message(&*payload));
            None
        }
    }
}

struct BotWorkerCtx {
    worker_idx: usize,
    port: u16,
    registry: Arc<MatchRegistry>,
    store: Arc<SessionStore>,
    settings: Settings,
    recorder: Option<Recorder>,
    out_tx: mpsc::Sender<BotOut>,
}

fn close_panicked_bot_game(ctx: &BotWorkerCtx, games: &mut HashMap<u32, Game>, match_id: u32) {
    games.remove(&match_id);
    if let Some(formed) = ctx.registry.end(match_id) {
        for place in &formed.places {
            if place.account_id != 0 {
                ctx.store.leave_match(place.account_id);
            }
        }
    }
    mapdata::trim_freed_memory();
    let _ = ctx.out_tx.send(BotOut::MatchOver {
        worker_idx: ctx.worker_idx,
        match_id,
        result: None,
    });
}

/// Closes the worker's matches that are over: the registry lets each go, and the main thread hears of it, with the
/// result of one that had not given its own.
fn close_over_bot_games(ctx: &BotWorkerCtx, games: &mut HashMap<u32, Game>, now: Instant) {
    let over: Vec<u32> = games
        .iter()
        .filter(|(_, game)| game.is_over(now))
        .map(|(id, _)| *id)
        .collect();
    for match_id in over {
        let result = if let Some(mut game) = games.remove(&match_id) {
            let result = game.close(now);
            drop(game);
            result
        } else {
            None
        };
        ctx.registry.end(match_id);
        log::info!("Match {match_id:#x} is over");
        mapdata::trim_freed_memory();
        let _ = ctx.out_tx.send(BotOut::MatchOver {
            worker_idx: ctx.worker_idx,
            match_id,
            result,
        });
    }
}

fn handle_bot_cmd(
    ctx: &BotWorkerCtx,
    cmd: BotCmd,
    games: &mut HashMap<u32, Game>,
    last_now: &mut Instant,
    #[cfg(test)] sync_replies: &mut Vec<(Instant, mpsc::SyncSender<()>)>,
) -> bool {
    match cmd {
        BotCmd::Connect(connect) => {
            let BotConnect {
                match_id,
                index,
                addr,
                session_id,
                revision,
                debug,
                transport,
                connect_datagram,
                now,
            } = *connect;
            let now = now.max(*last_now);
            *last_now = now;
            let done = guarded(match_id, "connect", || {
                let game = match games.entry(match_id) {
                    Entry::Occupied(game) => game.into_mut(),
                    // A match that ended since the connect was queued: a game made of it would end a second time, with a
                    // second result and a second recording of the same name.
                    Entry::Vacant(place) => {
                        let Some(formed) = ctx.registry.formed(match_id) else {
                            return Err(Box::new(transport));
                        };
                        log::info!(
                            "Match {:#x}: map {} ({}), mode {}, {} players",
                            formed.match_id,
                            formed.played.map().id,
                            formed.played.map().name,
                            formed.played.lobby_number(),
                            formed.places.len()
                        );
                        let mut game = Game::new(formed, ctx.port, ctx.settings.clone(), now);
                        if let Some(recorder) = &ctx.recorder {
                            game.start_recording(recorder, now);
                        }
                        place.insert(game)
                    }
                };
                if let Some(latest) = ctx.registry.formed(match_id) {
                    game.sync_roster(latest, now);
                }
                game.attach(index, addr, session_id, revision, transport, now);
                if survarium::v026g::match_msgs::late_join::has_world_receipts(debug) {
                    game.enable_world_receipts(index);
                }
                if survarium::v026g::match_msgs::late_join::has_exact_worlds(debug) {
                    game.enable_exact_worlds(index);
                }
                if survarium::v026g::match_msgs::late_join::has_carried_replay(debug) {
                    game.enable_carried_replay(index);
                }
                game.record_in(index, &connect_datagram, now);
                Ok(())
            });
            match done {
                Some(Ok(())) => {}
                Some(Err(mut transport)) => {
                    log::info!("Match {match_id:#x} is over; {addr}, which connected to it, is turned away");
                    transport.disconnect(now);
                    let _ = ctx.out_tx.send(BotOut::TurnedAway(addr, transport));
                }
                None => close_panicked_bot_game(ctx, games, match_id),
            }
            false
        }
        BotCmd::Datagram {
            match_id,
            index,
            addr,
            bytes,
            now,
        } => {
            let now = now.max(*last_now);
            *last_now = now;
            let done = guarded(match_id, "receive", || {
                if let Some(game) = games.get_mut(&match_id)
                    && game.peer_index(addr) == Some(index)
                {
                    game.receive(index, &bytes, now);
                    release_quits(game, &ctx.registry, &ctx.store);
                }
            });
            if done.is_none() {
                close_panicked_bot_game(ctx, games, match_id);
            }
            false
        }
        #[cfg(test)]
        BotCmd::Sync { now, reply } => {
            sync_replies.push((now, reply));
            false
        }
        BotCmd::Shutdown => true,
    }
}

fn run_bot_worker(ctx: BotWorkerCtx, rx: mpsc::Receiver<BotCmd>) {
    lower_bot_worker_priority();
    let mut games: HashMap<u32, Game> = HashMap::new();
    let mut last_now = Instant::now();
    let mut next_live = last_now;
    let mut next_housekeeping = last_now;

    loop {
        let first = if games.is_empty() {
            match rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => break,
            }
        } else {
            match rx.recv_timeout(BOT_WORKER_TICK) {
                Ok(cmd) => Some(cmd),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        };

        let mut shutdown = false;
        #[cfg(test)]
        let mut sync_replies: Vec<(Instant, mpsc::SyncSender<()>)> = Vec::new();
        #[cfg(test)]
        let mut handle_cmd = |cmd: BotCmd, games: &mut HashMap<u32, Game>, last_now: &mut Instant| -> bool {
            handle_bot_cmd(&ctx, cmd, games, last_now, &mut sync_replies)
        };
        #[cfg(not(test))]
        let handle_cmd = |cmd: BotCmd, games: &mut HashMap<u32, Game>, last_now: &mut Instant| -> bool {
            handle_bot_cmd(&ctx, cmd, games, last_now)
        };

        if let Some(cmd) = first {
            shutdown = handle_cmd(cmd, &mut games, &mut last_now);
        }
        while !shutdown {
            match rx.try_recv() {
                Ok(cmd) => shutdown = handle_cmd(cmd, &mut games, &mut last_now),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    shutdown = true;
                    break;
                }
            }
        }
        if shutdown {
            break;
        }

        #[cfg(test)]
        let now = sync_replies
            .last()
            .map(|(t, _)| *t)
            .unwrap_or_else(Instant::now)
            .max(last_now);
        #[cfg(not(test))]
        let now = Instant::now().max(last_now);
        last_now = now;
        let tell_live = now >= next_live;
        if tell_live {
            next_live = now + LIVE_EVERY;
        }

        // What the datagrams just taken made, a human's input relayed to the
        // other humans above all, leaves now and not after the polls: a poll's
        // bots can take a few hundred ms, and an input that waited for the
        // poll under way and then the next reached the other games past their
        // event horizon (local, 2026-12-14: 465 ms after its tick, a resync).
        let mut panicked = Vec::new();
        for game in games.values_mut() {
            let Some(sent) = guarded(game.id, "transmit", || game.transmit(now)) else {
                panicked.push(game.id);
                continue;
            };
            if !sent.is_empty() && ctx.out_tx.send(BotOut::Datagrams(sent)).is_err() {
                shutdown = true;
                break;
            }
        }
        for match_id in panicked.drain(..) {
            close_panicked_bot_game(&ctx, &mut games, match_id);
        }
        if shutdown {
            break;
        }

        for game in games.values_mut() {
            if let Some(formed) = ctx.registry.formed(game.id) {
                game.sync_roster(formed, now);
            }
            game.refresh_held_places(&ctx.registry);
            game.hear_voices(&ctx.registry, now);
            for account_id in ctx.registry.take_removals(game.id) {
                game.remove_by_admin(account_id, now);
            }
            let Some(out) = guarded(game.id, "poll", || game.poll(now)) else {
                panicked.push(game.id);
                continue;
            };
            if !out.is_empty() && ctx.out_tx.send(BotOut::Datagrams(out)).is_err() {
                shutdown = true;
                break;
            }
            release_quits(game, &ctx.registry, &ctx.store);
            for removed in game.take_idle_removed() {
                let _ = ctx.out_tx.send(BotOut::IdleRemoved(removed));
            }
            for removed in game.take_put_out() {
                let _ = ctx.out_tx.send(BotOut::PutOut(removed));
            }
            for (place, account_id) in game.take_rejected_joins() {
                if ctx.registry.release_place(game.id, place) {
                    ctx.store.matchmaking().join_failed(account_id);
                }
            }
            ctx.registry.set_admitting(
                game.id,
                game.roster_size(),
                game.admission(now),
                game.live_phase(),
            );
            if tell_live {
                ctx.registry.set_live(game.id, game.live_now(now));
            }
            if let Some(result) = game.take_result() {
                ctx.registry.free_seats(result.match_id);
                let _ = ctx.out_tx.send(BotOut::MatchEnded(result));
            }
        }
        if shutdown {
            break;
        }
        for match_id in panicked {
            close_panicked_bot_game(&ctx, &mut games, match_id);
        }

        if now >= next_housekeeping {
            next_housekeeping = now + HOUSEKEEPING.min(ctx.settings.timing.linger);
            close_over_bot_games(&ctx, &mut games, now);
            for game in games.values() {
                for session_id in game.sessions() {
                    ctx.store.seen_in_match(session_id);
                }
            }
        }

        #[cfg(test)]
        for (_, reply) in sync_replies {
            let _ = reply.send(());
        }
    }

    drop(games);
    mapdata::trim_freed_memory();
}

impl BotPool {
    fn new(
        total_threads: usize,
        port: u16,
        registry: Arc<MatchRegistry>,
        store: Arc<SessionStore>,
        settings: Settings,
        recorder: Option<Recorder>,
    ) -> Self {
        let (out_tx, out_rx) = mpsc::channel();
        let worker_count = if total_threads <= 1 { 0 } else { total_threads };
        let mut workers = Vec::with_capacity(worker_count);
        for worker_idx in 0..worker_count {
            let (tx, rx) = mpsc::channel();
            let name = format!("bot-worker-{}", worker_idx + 1);
            let ctx = BotWorkerCtx {
                worker_idx,
                port,
                registry: registry.clone(),
                store: store.clone(),
                settings: settings.clone(),
                recorder: recorder.clone(),
                out_tx: out_tx.clone(),
            };
            match thread::Builder::new()
                .name(name.clone())
                .spawn(move || run_bot_worker(ctx, rx))
            {
                Ok(handle) => workers.push(BotWorker {
                    tx,
                    load: 0,
                    handle: Some(handle),
                }),
                Err(error) => {
                    log::error!("Match server: couldn't start {name}: {error}");
                }
            }
        }
        Self { workers, out_rx }
    }

    fn is_empty(&self) -> bool {
        self.workers.is_empty()
    }

    /// Picks the least-loaded worker index for a new bot match.
    fn pick_worker(&self) -> Option<usize> {
        self.workers
            .iter()
            .enumerate()
            .min_by_key(|(_, worker)| worker.load)
            .map(|(idx, _)| idx)
    }

    fn send(&self, worker_idx: usize, cmd: BotCmd) -> bool {
        self.workers
            .get(worker_idx)
            .is_some_and(|worker| worker.tx.send(cmd).is_ok())
    }

    fn try_send_connect(&self, worker_idx: usize, cmd: BotCmd) -> Result<(), BotCmd> {
        match self.workers.get(worker_idx) {
            Some(worker) => worker.tx.send(cmd).map_err(|err| err.0),
            None => Err(cmd),
        }
    }

    fn inc_load(&mut self, worker_idx: usize) {
        if let Some(worker) = self.workers.get_mut(worker_idx) {
            worker.load += 1;
        }
    }

    fn dec_load(&mut self, worker_idx: usize) {
        if let Some(worker) = self.workers.get_mut(worker_idx) {
            worker.load = worker.load.saturating_sub(1);
        }
    }

    #[cfg(test)]
    fn sync_all(&self, now: Instant) {
        let mut replies = Vec::with_capacity(self.workers.len());
        for worker in &self.workers {
            let (tx, rx) = mpsc::sync_channel(1);
            if worker.tx.send(BotCmd::Sync { now, reply: tx }).is_ok() {
                replies.push(rx);
            }
        }
        for rx in replies {
            let _ = rx.recv();
        }
    }
}

impl Drop for BotPool {
    fn drop(&mut self) {
        for worker in &self.workers {
            let _ = worker.tx.send(BotCmd::Shutdown);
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
    for removed in game.take_put_out() {
        results_sink.put_out(removed);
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

/// Where a placed client's UDP datagrams are routed.
#[derive(Clone, Copy)]
struct Route {
    match_id: u32,
    index: usize,
    session_id: u32,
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
    /// Matches polled inline on the main `match` thread (all PvP matches, plus
    /// bot matches when running single-threaded with `SRP_MATCH_THREADS=1`).
    pub(crate) games: HashMap<u32, Game>,
    /// Dedicated non-blocking async worker pool for server-bot matches.
    bot_pool: BotPool,
    /// Bot matches currently owned by an async worker (`match_id -> worker_idx`).
    bot_matches: HashMap<u32, usize>,
    /// Clients not yet placed: their 0xD8 hasn't come.
    pending: HashMap<Peer, Transport>,
    /// Each placed client's match, roster place, and session.
    routes: HashMap<Peer, Route>,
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
        let bot_pool = BotPool::new(
            settings.match_threads,
            port,
            registry.clone(),
            store.clone(),
            settings.clone(),
            recorder.clone(),
        );
        Self {
            port,
            registry,
            store,
            results,
            settings,
            packet_log: None,
            recorder,
            games: HashMap::new(),
            bot_pool,
            bot_matches: HashMap::new(),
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

    pub(crate) fn has_async_bot_matches(&self) -> bool {
        !self.bot_matches.is_empty()
    }

    pub fn receive(&mut self, addr: Peer, datagram: &[u8], now: Instant) {
        if let Some(&route) = self.routes.get(&addr) {
            if let Some(&worker_idx) = self.bot_matches.get(&route.match_id) {
                let reseated = self
                    .registry
                    .seat(route.session_id)
                    .is_some_and(|seat| {
                        (seat.match_id, usize::from(seat.place)) != (route.match_id, route.index)
                    });
                if !reseated
                    && self.bot_pool.send(
                        worker_idx,
                        BotCmd::Datagram {
                            match_id: route.match_id,
                            index: route.index,
                            addr,
                            bytes: datagram.to_vec(),
                            now,
                        },
                    )
                {
                    return;
                }
                self.routes.remove(&addr);
            } else if let Some(game) = self.games.get_mut(&route.match_id)
                && game.peer_index(addr) == Some(route.index)
                && !game
                    .gone_session(route.index)
                    .and_then(|session_id| self.registry.seat(session_id))
                    .is_some_and(|seat| {
                        (seat.match_id, usize::from(seat.place)) != (route.match_id, route.index)
                    })
            {
                let done = guarded(route.match_id, "receive", || {
                    game.receive(route.index, datagram, now);
                    release_quits(game, &self.registry, &self.store);
                });
                if done.is_none() {
                    self.cleanup_panicked(route.match_id);
                }
                return;
            } else {
                self.routes.remove(&addr);
            }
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
                // 0 is no match's id: a client without a seat is only turned away.
                let match_id = self.registry.seat(session).map_or(0, |seat| seat.match_id);
                if guarded(match_id, "connect", || self.connect(addr, session, debug, datagram, now)).is_none() {
                    self.cleanup_panicked(match_id);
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
    fn connect(
        &mut self,
        addr: Peer,
        session_id: u32,
        debug: u8,
        connect_datagram: &[u8],
        now: Instant,
    ) {
        let Some(mut transport) = self.pending.remove(&addr) else {
            return;
        };
        let Some(seat) = self.registry.seat(session_id) else {
            log::warn!("{addr} connected for session {session_id:#x}, which has no match seat");
            transport.disconnect(now);
            self.pending.insert(addr, transport);
            return;
        };
        let growing = survarium::v026g::match_msgs::late_join::has_connect_capability(debug);
        if (growing && debug & 1 != 0) || (!growing && debug != 0) {
            log::info!(
                "{addr} (session {session_id:#x}) runs with -debug_hash_mismatch: a stock client \
                 like it would read an upload request (0xF6) as a world to compare"
            );
        }
        let index = usize::from(seat.place);
        let revision = self.revision_of(session_id);

        // Route server-bot matches onto dedicated async worker threads when available so
        // `Game::new`, world decompression, bot AI, and teardown never block PvP matches.
        if !self.bot_pool.is_empty() && !self.games.contains_key(&seat.match_id) {
            let Some(formed) = self.registry.formed(seat.match_id) else {
                log::error!(
                    "Match {:#x} is not in the registry; {addr} is turned away",
                    seat.match_id
                );
                transport.disconnect(now);
                self.pending.insert(addr, transport);
                return;
            };
            if formed.places.iter().any(|place| place.driven) {
                if formed.growing_roster != growing {
                    transport.disconnect(now);
                    self.pending.insert(addr, transport);
                    return;
                }
                let (worker_idx, is_new) = match self.bot_matches.get(&seat.match_id).copied() {
                    Some(idx) => (idx, false),
                    None => match self.bot_pool.pick_worker() {
                        Some(idx) => (idx, true),
                        None => {
                            transport.disconnect(now);
                            self.pending.insert(addr, transport);
                            return;
                        }
                    },
                };
                match self.bot_pool.try_send_connect(
                    worker_idx,
                    BotCmd::Connect(Box::new(BotConnect {
                        match_id: seat.match_id,
                        index,
                        addr,
                        session_id,
                        revision,
                        debug,
                        transport,
                        connect_datagram: connect_datagram.to_vec(),
                        now,
                    })),
                ) {
                    Ok(()) => {
                        if is_new {
                            self.bot_matches.insert(seat.match_id, worker_idx);
                            self.bot_pool.inc_load(worker_idx);
                        }
                        self.routes
                            .retain(|_, route| (route.match_id, route.index) != (seat.match_id, index));
                        self.routes.insert(
                            addr,
                            Route {
                                match_id: seat.match_id,
                                index,
                                session_id,
                            },
                        );
                        self.registry.set_connection(seat, addr);
                        self.store.seen_in_match(session_id);
                        return;
                    }
                    Err(BotCmd::Connect(connect)) => {
                        log::error!(
                            "Match {:#x}: bot worker {} unavailable; falling back to inline polling",
                            seat.match_id,
                            worker_idx + 1
                        );
                        transport = connect.transport;
                    }
                    Err(_) => return,
                }
            }
        }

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
        if survarium::v026g::match_msgs::late_join::has_world_receipts(debug) {
            game.enable_world_receipts(index);
        }
        // It answers an upload request for a tick (patch 211): the desync
        // capture asks it for the split's own tick.
        if survarium::v026g::match_msgs::late_join::has_exact_worlds(debug) {
            game.enable_exact_worlds(index);
        }
        // It takes a resync's replay inside its world (patch 278): its
        // world goes as soon as its time is answered.
        if survarium::v026g::match_msgs::late_join::has_carried_replay(debug) {
            game.enable_carried_replay(index);
        }
        game.record_in(index, connect_datagram, now);
        self.routes.insert(
            addr,
            Route {
                match_id: seat.match_id,
                index,
                session_id,
            },
        );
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
        self.store
            .client_revision(session_id)
            .unwrap_or(self.settings.unknown_revision)
    }

    pub fn poll(&mut self, now: Instant) -> Vec<(Peer, Vec<u8>)> {
        let mut datagrams = Vec::new();
        let mut results = Vec::new();
        let tell_live = now >= self.next_live;
        if tell_live {
            self.next_live = now + LIVE_EVERY;
        }

        // 1. Poll inline matches (all PvP matches, plus bot matches only when
        //    `SRP_MATCH_THREADS=1`). Never blocks on async bot workers.
        let mut panicked = Vec::new();
        for game in self.games.values_mut() {
            if let Some(formed) = self.registry.formed(game.id) {
                game.sync_roster(formed, now);
            }
            game.refresh_held_places(&self.registry);
            game.hear_voices(&self.registry, now);
            for account_id in self.registry.take_removals(game.id) {
                game.remove_by_admin(account_id, now);
            }
            let Some(out) = guarded(game.id, "poll", || game.poll(now)) else {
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

        // 2. Drain outbound datagrams and lifecycle events produced by async
        //    bot-match workers (100% non-blocking `try_recv`).
        while let Ok(msg) = self.bot_pool.out_rx.try_recv() {
            match msg {
                BotOut::Datagrams(out) => datagrams.extend(out),
                BotOut::IdleRemoved(removed) => self.results.idle_removed(removed),
                BotOut::PutOut(removed) => self.results.put_out(removed),
                BotOut::MatchEnded(result) => results.push(result),
                BotOut::TurnedAway(addr, transport) => {
                    self.pending.insert(addr, *transport);
                }
                BotOut::MatchOver {
                    worker_idx,
                    match_id,
                    result,
                } => {
                    if self.bot_matches.remove(&match_id).is_some() {
                        self.bot_pool.dec_load(worker_idx);
                    }
                    self.routes.retain(|_, route| route.match_id != match_id);
                    if let Some(result) = result {
                        results.push(result);
                    }
                }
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

    /// Tears down a match of this thread whose work panicked, without taking down
    /// the other live matches on the server.
    fn cleanup_panicked(&mut self, match_id: u32) {
        self.games.remove(&match_id);
        self.routes.retain(|_, route| route.match_id != match_id);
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
        let mut dropped_bot_match = false;
        for match_id in over {
            if let Some(mut game) = self.games.remove(&match_id) {
                dropped_bot_match |= game.has_walkers();
                if let Some(result) = game.close(now) {
                    // It did not end by itself: everyone left.
                    self.results.match_ended(result);
                }
            }
            self.routes.retain(|_, route| route.match_id != match_id);
            self.registry.end(match_id);
            log::info!("Match {match_id:#x} is over");
        }
        if dropped_bot_match {
            mapdata::trim_freed_memory();
        }
        for game in self.games.values() {
            for session_id in game.sessions() {
                self.store.seen_in_match(session_id);
            }
        }
        for (match_id, formed_at) in self.registry.matches() {
            if !self.games.contains_key(&match_id)
                && !self.bot_matches.contains_key(&match_id)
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
                    duration_ms: 0,
                    played_ms: None,
                    trusted_snapshot_ms: None,
                    trusted_by: 0,
                    kind: formed.kind,
                    story_bonus: 0,
                    stashes_found: 0,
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
                            round_starts: 0,
                            supplies: None,
                            mission_page: None,
                            weapons: Vec::new(),
                            held: None,
                            climb: None,
                            against_humans: None,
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

    pub(super) const ASKED_PANIC: &str = "a panic that a test asked for";

    thread_local! {
        /// The match, and the piece of its work, at which [`guarded`] panics next on this thread.
        static ASKED: std::cell::Cell<Option<(u32, &'static str)>> = const { std::cell::Cell::new(None) };
    }

    pub(super) fn panic_if_asked(match_id: u32, op: &str) {
        if ASKED.get().is_some_and(|asked| asked == (match_id, op)) {
            ASKED.set(None);
            std::panic::panic_any(ASKED_PANIC);
        }
    }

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
        let made = if driven { harness::setup_vs_bots } else { harness::setup };
        let mut setup = made(4, harness::MAP_TDM);
        if driven {
            harness::seat_bots(&mut setup, &[1, 2, 3]);
        }
        for (i, player) in setup.players.iter_mut().enumerate().filter(|(_, player)| !player.driven) {
            player.session_id = base_session + i as u32;
            player.account_id = 10_000 + base_session + i as u32;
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
    fn with_one_match_thread_a_panic_closes_its_own_match_alone() {
        use crate::v026g::scripted::Client;

        let now = Instant::now();
        let registry = Arc::new(MatchRegistry::new("127.0.0.1", 1236).with_last_id(200));
        let settings = Settings {
            maps: Some(Maps::new(None)),
            match_threads: 1,
            ..Settings::default()
        };
        let mut server = Server::new(1236, registry.clone(), test_store(), Box::new(NullSink), settings, now);
        let [at_connect, at_receive, other] = [100, 200, 300].map(|session_id| {
            let mut setup = harness::setup(4, harness::MAP_TDM);
            for (place, player) in (0..).zip(&mut setup.players) {
                player.session_id = session_id + place;
                player.account_id = 10_000 + session_id + place;
            }
            let match_id = registry.create_with_dialect(setup, now, true).expect("match created").match_id;
            let port = 43_000 + u16::try_from(session_id).expect("a port");
            (match_id, session_id, Peer::direct(([127, 0, 0, 1], port).into()))
        });
        let connect = |server: &mut Server, (_, session_id, peer): (u32, u32, Peer)| {
            let mut client = Client::growing(session_id, 4, harness::MAP_TDM);
            client.connect();
            for datagram in client.poll(0) {
                server.receive(peer, &datagram, now);
            }
        };
        let is_on = |server: &Server, (match_id, _, peer): (u32, u32, Peer)| {
            let on = [server.games.contains_key(&match_id), server.routes.contains_key(&peer), registry.is_open(match_id)];
            assert!(on == [on[0]; 3], "half of match {match_id:#x} is left: {on:?}");
            on[0]
        };
        connect(&mut server, other);
        connect(&mut server, at_receive);

        ASKED.set(Some((at_connect.0, "connect")));
        connect(&mut server, at_connect);
        assert!(!is_on(&server, at_connect));
        assert!(is_on(&server, at_receive) && is_on(&server, other));

        ASKED.set(Some((at_receive.0, "receive")));
        server.receive(at_receive.2, &[0; 8], now);
        assert!(!is_on(&server, at_receive));
        assert!(is_on(&server, other));
    }

    #[test]
    fn bot_pool_worker_counts() {
        let registry = Arc::new(MatchRegistry::new("127.0.0.1", 1236));
        let store = test_store();
        let single = BotPool::new(1, 1236, registry.clone(), store.clone(), Settings::default(), None);
        assert!(single.is_empty());
        assert_eq!(single.workers.len(), 0);

        let multi = BotPool::new(2, 1236, registry, store, Settings::default(), None);
        assert!(!multi.is_empty());
        assert_eq!(multi.workers.len(), 2);
    }

    #[test]
    fn async_bot_workers_isolate_pvp_and_balance_bot_matches() {
        use crate::v026g::scripted::Client;

        let now = Instant::now();
        let registry = Arc::new(MatchRegistry::new("127.0.0.1", 1236).with_last_id(100));
        let store = test_store();
        let settings = Settings {
            maps: Some(Maps::new(None)),
            match_threads: 2,
            ..Settings::default()
        };
        let mut server = Server::new(
            1236,
            registry.clone(),
            store,
            Box::new(NullSink),
            settings,
            now,
        );

        let make_ticket = |base_session: u32, driven: bool| {
            let made = if driven { harness::setup_vs_bots } else { harness::setup };
            let mut setup = made(4, harness::MAP_TDM);
            if driven {
                harness::seat_bots(&mut setup, &[1, 2, 3]);
            }
            for (i, player) in setup.players.iter_mut().enumerate().filter(|(_, player)| !player.driven) {
                player.session_id = base_session + i as u32;
                player.account_id = 10_000 + base_session + i as u32;
            }
            registry
                .create_with_dialect(setup, now, true)
                .expect("match created")
                .match_id
        };

        let bot1 = make_ticket(100, true);
        let bot2 = make_ticket(200, true);
        let pvp = make_ticket(300, false);

        let connect = |server: &mut Server, peer: Peer, session_id: u32| {
            let mut client = Client::growing(session_id, 4, harness::MAP_TDM);
            client.connect();
            for dgram in client.poll(0) {
                server.receive(peer, &dgram, now);
            }
        };

        let p_bot1 = Peer::direct("127.0.0.1:42001".parse().expect("addr"));
        let p_bot2 = Peer::direct("127.0.0.1:42002".parse().expect("addr"));
        let p_pvp = Peer::direct("127.0.0.1:42003".parse().expect("addr"));

        connect(&mut server, p_bot1, 100);
        connect(&mut server, p_bot2, 200);
        connect(&mut server, p_pvp, 300);

        // PvP match lives inline in `server.games`; both bot matches live off-thread in `bot_pool`,
        // balanced 1 per worker across the 2 workers.
        assert!(server.games.contains_key(&pvp));
        assert!(!server.games.contains_key(&bot1));
        assert!(!server.games.contains_key(&bot2));
        assert_eq!(server.bot_matches.len(), 2);
        assert_ne!(server.bot_matches[&bot1], server.bot_matches[&bot2]);
        assert!(server.has_async_bot_matches());

        // Flush workers and verify outbound handshake datagrams reach `server.poll()` without blocking.
        server.bot_pool.sync_all(now + Duration::from_millis(20));
        let out = server.poll(now + Duration::from_millis(20));
        assert!(out.iter().any(|(peer, _)| *peer == p_pvp));
        assert!(out.iter().any(|(peer, _)| *peer == p_bot1));
        assert!(out.iter().any(|(peer, _)| *peer == p_bot2));

        // Advance past client timeout + abandoned + linger so bot matches end on their workers
        // and clean up `bot_matches`, worker load, routes, and registry seats.
        let t_timeout = now + Duration::from_secs(70);
        server.bot_pool.sync_all(t_timeout);
        let _ = server.poll(t_timeout);
        let t_over = t_timeout + Duration::from_secs(75);
        server.bot_pool.sync_all(t_over);
        let _ = server.poll(t_over);
        assert!(server.bot_matches.is_empty());
        assert!(!server.has_async_bot_matches());
        assert!(server.bot_pool.workers.iter().all(|w| w.load == 0));
        assert!(!server.routes.contains_key(&p_bot1));
        assert!(!server.routes.contains_key(&p_bot2));
        assert!(!registry.is_open(bot1));
        assert!(!registry.is_open(bot2));
    }

    #[test]
    fn cleanup_panicked_removes_game_routes_and_registry_seat() {
        let now = Instant::now();
        let registry = Arc::new(MatchRegistry::new("127.0.0.1", 1236).with_last_id(50));
        let settings = Settings {
            maps: Some(Maps::new(None)),
            match_threads: 1,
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
        server.routes.insert(
            peer1,
            Route {
                match_id: m1,
                index: 0,
                session_id: 500,
            },
        );
        server.routes.insert(
            peer2,
            Route {
                match_id: m2,
                index: 0,
                session_id: 600,
            },
        );

        server.cleanup_panicked(m1);

        assert!(!server.games.contains_key(&m1));
        assert!(server.games.contains_key(&m2));
        assert!(!server.routes.contains_key(&peer1));
        assert!(server.routes.contains_key(&peer2));
        assert!(!registry.is_open(m1));
        assert!(registry.is_open(m2));
    }

    /// The files in `dir`, once the writing thread has done all it was sent.
    fn recordings(recorder: &Recorder, dir: &std::path::Path) -> Vec<std::ffi::OsString> {
        recorder.settled();
        std::fs::read_dir(dir).expect("the recordings' folder").flatten().map(|entry| entry.file_name()).collect()
    }

    /// The test stands where a bot worker's thread does, so the connects wait till it takes them.
    #[test]
    fn a_connect_taken_after_its_match_ended_makes_no_game() {
        use crate::v026g::record::RecordSettings;
        use crate::v026g::scripted::Client;

        let now = Instant::now();
        let dir = std::env::temp_dir().join(format!("srp-ended-connect-{}", std::process::id()));
        let registry = Arc::new(MatchRegistry::new("127.0.0.1", 1236).with_last_id(400));
        let store = test_store();
        let settings = Settings {
            maps: Some(Maps::new(None)),
            match_threads: 1,
            record: Some(RecordSettings { dir: dir.clone(), min_players: 1, max_bytes: 1 << 20, replays: None }),
            ..Settings::default()
        };
        let (results, ended) = mpsc::channel::<MatchResult>();
        let mut server =
            Server::new(1236, registry.clone(), store.clone(), Box::new(results), settings.clone(), now);
        let recorder = server.recorder.clone().expect("a recorder");
        let (tx, queued) = mpsc::channel();
        let (out_tx, out_rx) = mpsc::channel();
        server.bot_pool = BotPool { workers: vec![BotWorker { tx, load: 0, handle: None }], out_rx };
        let ctx = BotWorkerCtx {
            worker_idx: 0,
            port: 1236,
            registry: registry.clone(),
            store,
            settings,
            recorder: Some(recorder.clone()),
            out_tx,
        };
        let mut games = HashMap::new();
        let mut sync_replies = Vec::new();
        let mut take_queued = |games: &mut HashMap<u32, Game>| {
            let cmd = queued.try_recv().expect("a command for the worker");
            handle_bot_cmd(&ctx, cmd, games, &mut Instant::now(), &mut sync_replies);
        };

        let mut setup = harness::setup_vs_bots(4, harness::MAP_TDM);
        harness::seat_bots(&mut setup, &[1, 2, 3]);
        (setup.players[0].session_id, setup.players[0].account_id) = (100, 10_100);
        let match_id = registry.create_with_dialect(setup, now, true).expect("match created").match_id;
        let connect = |server: &mut Server, port: u16| {
            let peer = Peer::direct(([127, 0, 0, 1], port).into());
            let mut client = Client::growing(100, 4, harness::MAP_TDM);
            client.connect();
            for datagram in client.poll(0) {
                server.receive(peer, &datagram, now);
            }
            peer
        };

        // The first connect makes the game, and one that comes back into the running match finds it.
        connect(&mut server, 44_001);
        take_queued(&mut games);
        let back = connect(&mut server, 44_002);
        take_queued(&mut games);
        assert!(games.len() == 1 && games.contains_key(&match_id));
        assert!(server.routes.contains_key(&back));

        // One more is queued, and the match ends before the worker takes it: everyone's game has gone silent.
        let late = connect(&mut server, 44_003);
        let silent = now + Duration::from_secs(70);
        games.values_mut().for_each(|game| drop(game.poll(silent)));
        let over = silent + Duration::from_secs(75);
        close_over_bot_games(&ctx, &mut games, over);
        assert!(games.is_empty());
        let left = recordings(&recorder, &dir);
        take_queued(&mut games);

        assert!(games.is_empty(), "a game of a match that has ended");
        assert_eq!(recordings(&recorder, &dir), left, "a second recording of the same name");
        close_over_bot_games(&ctx, &mut games, over + Duration::from_secs(150));
        server.poll(now);
        assert_eq!(ended.try_iter().map(|result| result.match_id).collect::<Vec<_>>(), [match_id]);
        assert!(!server.routes.contains_key(&late));
        assert!(server.pending.contains_key(&late), "turned away as a client with no match is");
        assert!(server.bot_matches.is_empty());
        std::fs::remove_dir_all(&dir).expect("the recordings' folder goes");
    }
}
