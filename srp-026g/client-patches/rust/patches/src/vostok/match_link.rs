//! The match connection's host in the exe: the game's match client calls `client_runtime::link`
//! here instead of the engine's own transport (`docs/notes/match-link.md`).
//!
//! Who owns what:
//! - The **logic thread** owns the link and what came for the game. It takes the datagrams, sends, and hands the
//!   messages on, all inside the game's own calls (the match client's send of its queue, and the engine's hand-over
//!   of what came). Nothing of that is written or read by another thread, and nothing waits: [`LIVE`] is a lock only
//!   to be a `static` and to stop, loudly, a call that comes back in while one is at work.
//! - The **network thread** owns the socket ([`wire`]): every call of the system's on it is made there.
//! - Between them are two rings of datagrams, one each way, and the time of the logic thread's last turn.

mod meter;
mod wire;

use self::meter::{Call, Meter, Part};
pub(crate) use self::wire::network_turn;
use self::wire::{Came, Orders, Socket, Winsock, resolve};
use super::world::read;
use super::{Context, Lock, Thread, ThreadId, clock::cycles, log, log::Piece, ui::c_string};
use crate::raw;
use alloc::boxed::Box;
use client_runtime::link::ring;
use client_runtime::link::{
    Closed, Config, Host, Letter, Life, Link, Mail, Millis, Outgoing, Policy, Ports, Route, SLOTS, SendError, Slot,
    State,
};
use core::ffi::c_void;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// What a connection is run by.
const NOBODY: u32 = 0;
const OURS: u32 = 1;
const THE_GAMES: u32 = 2;
/// Who runs the match connection now: decided at each connect, read by every other hook.
static RUN_BY: AtomicU32 = AtomicU32::new(NOBODY);
/// What the getters answer with, kept by the logic thread after each of its calls: the link's
/// state ([`SEEN_CLOSED`] ...), and the game time of the last datagram.
static SEEN: AtomicU32 = AtomicU32::new(SEEN_CLOSED);
static HEARD_AT: AtomicU32 = AtomicU32::new(0);
const SEEN_CLOSED: u32 = 0;
const SEEN_CONNECTED: u32 = 1;
const SEEN_ENDING: u32 = 2;
/// The connection's number: a message is handed on only while its connection is the one that
/// stands, whatever the game did in the handler before it.
static EPOCH: AtomicU32 = AtomicU32::new(0);

/// The engine client inside the game's match client, known from the game's match client's own
/// connect. The lobby's link is another engine client that calls the same `connect` and
/// `disconnect` (0x26F886, 0x26F94E): it is never the link's. 0: the match client has not connected yet.
static MATCH_CLIENT: AtomicU32 = AtomicU32::new(0);

/// `match_link.connecting`: the game's match client is in its connect.
pub(crate) fn connecting(ctx: &Context<'_>) {
    // SAFETY: the context is this site's: ESI the game's match client, alive with the game.
    let client = unsafe { raw::site::match_link_connecting::holder(ctx).map(|holder| holder.transport()) };
    if let Some(client) = client {
        MATCH_CLIENT.store(client.address(), Relaxed);
    }
}

/// Whether an engine client is the match's.
fn of_the_match(client: raw::MatchClient) -> bool {
    MATCH_CLIENT.load(Relaxed) == client.address()
}

/// The low 32 bits of `n / d`, `d` not 0, by the processor's own division of 64 bits by 32 (the
/// arena links no `__udivdi3`, and the clock is read several times a frame).
fn divided(n: u64, d: u32) -> u32 {
    let rest = ((n >> 32) as u32) % d;
    let quotient: u32;
    // SAFETY: `div` of rest:low by d. rest < d, so the quotient fits 32 bits and it cannot fault.
    unsafe {
        core::arch::asm!("div {d:e}", d = in(reg) d, inout("eax") n as u32 => quotient, inout("edx") rest => _,
            options(pure, nomem, nostack));
    }
    quotient
}

/// The machine's clock in milliseconds, the same for both threads.
fn now(thread: &Thread) -> Millis {
    /// The counter's ticks a millisecond, once it was asked.
    static PER_MS: AtomicU32 = AtomicU32::new(0);
    let mut per_ms = PER_MS.load(Relaxed);
    if per_ms == 0 {
        // The same value whoever asks first, so two first askers write the same.
        per_ms = super::clock::divide(super::clock::frequency(thread), 1000).clamp(1, u64::from(u32::MAX)) as u32;
        PER_MS.store(per_ms, Relaxed);
    }
    Millis::new(divided(super::clock::counter(thread), per_ms))
}

/// Everything of the match connection. The logic thread's.
struct Live {
    link: Link,
    /// What came for the game; out of here while it is handed on.
    mail: Option<Mail>,
    /// This thread's ends of the two rings.
    orders: Orders,
    came: ring::Reader<Came>,
    /// The engine's match client inside the game's, which lives as long as the game: its pool, and
    /// the functions the game set for what comes.
    client: raw::MatchClient,
    /// The game's match client, known from its first call after the connect: the mask's size.
    holder: Option<raw::MatchOptionsHolder>,
    /// The game's packet of each slot: it stays out of the game's pool as long as its message is
    /// the link's, as the game's own transport keeps it (the pool's count is what the game's other
    /// senders ask before they send).
    packets: [Option<raw::MatchPacket>; SLOTS],
    /// The link's state when it was last looked at.
    seen: State,
    /// A close the game has not been told yet.
    unsaid: Option<Closed>,
    epoch: u32,
    owner: ThreadId,
    /// The game's time at its last send of the queue, and ours then.
    game_time: Option<(u32, Millis)>,
    meter: Meter,
}

// SAFETY: the handles are of objects that live as long as the game, and `with_live` lets only
// the thread that connected use them.
unsafe impl Send for Live {}

static LIVE: Lock<Option<Box<Live>>> = Lock::new(None);

/// The link's hands while it works: the orders, the mail, the packets.
struct Hands<'a> {
    orders: &'a mut Orders,
    mail: Option<&'a mut Mail>,
    packets: &'a mut [Option<raw::MatchPacket>; SLOTS],
    pool: Option<raw::MatchPacketPool>,
    meter: &'a mut Meter,
}

impl Host for Hands<'_> {
    fn datagram(&mut self, port: u16, bytes: &[u8]) {
        self.orders.send(port, bytes);
        self.meter.datagrams_out += 1;
    }

    fn greeted(&mut self) {
        self.post(Letter::Greeted);
    }

    fn refused(&mut self, id: u8) {
        self.post(Letter::Refused(id));
    }

    fn deliver(&mut self, id: u8, payload: &[u8]) {
        self.post(Letter::Message { id, payload });
    }

    fn released(&mut self, slot: Slot) {
        if let Some(packet) = self.packets[slot.index()].take() {
            free(packet, self.pool);
        }
    }
}

impl Hands<'_> {
    fn post(&mut self, letter: Letter<'_>) {
        // A datagram is read only while the mail has room for all it can bring, and the link takes
        // datagrams only then.
        let posted = self.mail.as_mut().is_some_and(|mail| mail.push(letter));
        assert!(posted, "match link: a message with no room in the mail");
    }
}

/// Gives a packet back to the game's pool (as the enqueue order's end does, 0x378350).
fn free(packet: raw::MatchPacket, pool: Option<raw::MatchPacketPool>) {
    let mut place = packet.address() as usize as *mut c_void;
    // SAFETY: a packet the game handed to the link and nobody else holds; its pool is the match
    // client's own, alive with the game. The pool's list takes frees from any thread (its policy).
    unsafe {
        raw::engine_packet_destroy(Some(packet));
        raw::engine_packet_free((&raw mut place).cast(), pool);
    }
}

impl Live {
    fn new(thread: &Thread, client: raw::MatchClient) -> Self {
        let (orders, came) = wire::rings(thread);
        Self {
            link: Link::new(Config::MATCH),
            mail: Some(Mail::new()),
            orders,
            came,
            client,
            holder: None,
            packets: [None; SLOTS],
            seen: State::Closed(Closed::Never),
            unsaid: None,
            epoch: 0,
            owner: ThreadId::current(thread),
            game_time: None,
            meter: Meter::default(),
        }
    }

    /// Runs `f` with the link and its hands.
    fn work<R>(&mut self, f: impl FnOnce(&mut Link, &mut Hands<'_>) -> R) -> R {
        // SAFETY: the engine's match client is alive with the game.
        let pool = unsafe { self.client.pool() };
        let mut hands = Hands {
            orders: &mut self.orders,
            mail: self.mail.as_mut(),
            packets: &mut self.packets,
            pool,
            meter: &mut self.meter,
        };
        f(&mut self.link, &mut hands)
    }

    /// Takes what the network thread read into the link, and says how many of the server's datagrams that were. Not
    /// while the mail is out (the game is being handed a message) or has no room: what waits in the ring waits.
    fn read(&mut self, now: Millis) -> u32 {
        // SAFETY: the engine's match client is alive with the game.
        let pool = unsafe { self.client.pool() };
        let Live { link, mail, orders, came, packets, meter, holder, epoch, .. } = self;
        let mut taken = 0;
        while mail.as_ref().is_some_and(Mail::has_room)
            && let Some(entry) = came.front()
        {
            let Came { connection, port, len } = entry.head;
            // What an earlier connection's socket still read is nobody's.
            if connection == *epoch && link.ports().contains(port) {
                if taken == 0
                    && let Some(holder) = holder
                {
                    // SAFETY: a byte of the game's match client, alive with the game.
                    link.set_mask_bytes(unsafe { read(holder.mask_bytes()) });
                }
                taken += 1;
                let mut hands = Hands { orders, mail: mail.as_mut(), packets, pool, meter };
                link.receive(now, &entry.bytes[..usize::from(len)], &mut hands);
            }
            came.release();
        }
        meter.datagrams_in += taken;
        taken
    }

    /// After the link worked: what its state is now goes where the getters read it, and a link that
    /// closed says so to the game and gives its socket up.
    fn settle(&mut self, thread: &Thread) {
        let state = self.link.state();
        if state != self.seen {
            if let State::Closed(why) = state {
                if !matches!(why, Closed::Left | Closed::Never) {
                    self.unsaid = Some(why);
                }
                self.report(thread, why);
                self.orders.close();
            }
            self.seen = state;
        }
        // The game is told of a close through the mail; while the mail is out (the game is being
        // handed a message, and sent its queue from there) the word waits for it to be back.
        if let Some(why) = self.unsaid
            && self.mail.as_mut().is_some_and(|mail| mail.push(Letter::Closed(why)))
        {
            self.unsaid = None;
        }
        SEEN.store(
            match state {
                State::Greeting | State::Open => SEEN_CONNECTED,
                State::Leaving | State::Confirming { .. } => SEEN_ENDING,
                State::Closed(_) => SEEN_CLOSED,
            },
            Relaxed,
        );
        if let (Some(heard), Some((game, ours))) = (self.link.last_received(), self.game_time) {
            HEARD_AT.store(game.wrapping_sub(ours.get().wrapping_sub(heard.get())), Relaxed);
        }
    }

    /// The log's lines when a connection ends: why, what it was like, what it cost.
    fn report(&self, thread: &Thread, why: Closed) {
        let faults = self.link.faults();
        log::line(&[
            Piece::Text("match link: closed, "),
            Piece::Text(match why {
                Closed::Never => "never opened",
                Closed::Timeout => "the server fell silent",
                Closed::Lost => "256 messages unacked",
                Closed::Left => "left",
                Closed::ByServer => "the server left",
                Closed::Kicked => "the server closed it",
            }),
            Piece::Text("; datagrams in "),
            Piece::Dec(self.meter.datagrams_in),
            Piece::Text(" out "),
            Piece::Dec(self.meter.datagrams_out),
            Piece::Text("; refused datagrams "),
            Piece::Dec(faults.malformed + faults.from_ahead),
            Piece::Text(" acks "),
            Piece::Dec(faults.acks_refused),
            Piece::Text(" parts "),
            Piece::Dec(faults.parts_refused + faults.assemblies_dropped),
            Piece::Text(" before the greeting "),
            Piece::Dec(faults.refused),
        ]);
        self.meter.report(thread);
    }
}

/// Runs `f` on the connection, on the thread that owns it. None: there is none yet.
fn with_live<R>(thread: &Thread, f: impl FnOnce(&mut Live) -> R) -> Option<R> {
    LIVE.with(thread, |live| {
        let live = live.as_mut()?;
        assert!(live.owner == ThreadId::current(thread), "match link: called from a thread that is not the connection's");
        Some(f(live))
    })
}

/// Whether this connection is the link's: decided by the environment at each connect. The game's
/// own transport is the default until the link has carried a played match; `SKHID_MATCH_LINK=rust`
/// gives a connection to the link.
fn wanted(thread: &Thread) -> bool {
    let mut value = [0u8; 16];
    super::memory_profile::environment(thread, b"SKHID_MATCH_LINK\0", &mut value) == Some(&b"rust"[..])
}

/// `match_link.connect`: an engine client connects. True: it is the match's and the link took the
/// connection (the game's own connect is not run); false: the game's own transport has it (the
/// lobby's link always).
pub(crate) fn connect(ctx: &Context<'_>) -> bool {
    let thread = ctx.thread();
    // SAFETY: the context is this site's: match_client::connect's arguments at its start, the
    // host a C string its caller keeps for the call, on the game's thread.
    let arguments = unsafe {
        let frame = raw::site::match_link_connect::frame(ctx);
        let callback = raw::site::match_link_connect::callback(ctx);
        frame.zip(callback).and_then(|(frame, callback)| {
            Some((frame.client()?, c_string(frame.host(), 0x100)?, *frame.port(), frame.packet(), callback))
        })
    };
    // The lobby's link: nothing of the match's connection is touched.
    let Some(arguments) = arguments.filter(|(client, ..)| of_the_match(*client)) else { return false };
    let now = now(thread);
    // Whoever had the match's connection before: a link of ours still open or leaving is dropped.
    with_live(thread, |live| {
        live.work(|link, hands| link.abandon(hands));
        live.settle(thread);
    });
    let opened = Some(arguments).filter(|_| wanted(thread)).and_then(|(client, host, port, packet, callback)| {
        let api = Winsock::get()?;
        let ip = resolve(&api, host)?;
        let socket = Socket::open(api)?;
        Some((client, ip, port, packet, callback, socket))
    });
    let Some((client, ip, port, packet, callback, socket)) = opened else {
        RUN_BY.store(THE_GAMES, Relaxed);
        return false;
    };
    // SAFETY: both are boost functions of one type, the engine client's own and its caller's.
    unsafe { raw::engine_function_assign(client.on_connected().address() as usize as *mut c_void, callback.address() as usize as *const c_void) };
    let epoch = EPOCH.fetch_add(1, Relaxed).wrapping_add(1);
    LIVE.with(thread, |live| {
        let live = live.get_or_insert_with(|| Box::new(Live::new(thread, client)));
        live.owner = ThreadId::current(thread);
        live.client = client;
        live.holder = None;
        live.orders.open(socket, ip, epoch);
        live.epoch = epoch;
        live.unsaid = None;
        live.game_time = None;
        live.meter = Meter::start(thread);
        if let Some(mail) = live.mail.as_mut() {
            mail.clear();
        }
        live.work(|link, hands| link.connect(now, port, epoch ^ now.get(), hands));
        if let Some(packet) = packet {
            live.send(packet);
        }
        live.settle(thread);
        wire::turned(now);
    });
    RUN_BY.store(OURS, Relaxed);
    log::line(&[Piece::Text("match link: connected to port "), Piece::Dec(u32::from(port))]);
    true
}

impl Live {
    /// Takes the message of a packet of the game's. The packet is the link's until its message is
    /// acked, ended or sent its one time.
    fn send(&mut self, packet: raw::MatchPacket) {
        // SAFETY: a packet the game built and handed over: its bytes are `used` long, three of a
        // datagram's header first, and its fields are its id's row's or what a patch wrote there.
        let (bytes, policy, joins) = unsafe {
            let used = read(packet.used()) as usize;
            let data = packet.data();
            assert!(!data.is_null() && (4..=3 + client_runtime::link::MAX_MESSAGE).contains(&used), "match link: a packet of no message");
            let bytes = core::slice::from_raw_parts(data.add(3), used - 3);
            let life = match read(packet.lifetime()) {
                0 => Life::Once,
                u32::MAX => Life::Forever,
                ms => Life::For(ms),
            };
            (bytes, Policy { life, resend_ms: read(packet.resend()) }, read(packet.flags()) & 0x40 != 0)
        };
        // SAFETY: the pool of the engine's match client, alive with the game.
        let pool = unsafe { self.client.pool() };
        match self.link.send(Outgoing { bytes, policy, route: Route::Any, joins }) {
            Ok(slot) => self.packets[slot.index()] = Some(packet),
            // As the game's own transport: a message for a connection that is not there is dropped.
            Err(SendError::NotOpen) => free(packet, pool),
            Err(SendError::Full) => panic!("match link: a 257th message while 256 wait, more than the game's pool has packets"),
            Err(SendError::Size(_)) => panic!("match link: a message longer than a datagram"),
        }
    }
}

/// `match_link.enqueue`: a message of the match is queued. False: the connection is the game's own.
pub(crate) fn enqueue(ctx: &Context<'_>) -> bool {
    if RUN_BY.load(Relaxed) != OURS {
        return false;
    }
    // SAFETY: the context is this site's: ECX the game's match client, its argument the packet.
    let arguments = unsafe {
        let holder = raw::site::match_link_enqueue::holder(ctx);
        let packet = raw::site::match_link_enqueue::frame(ctx).and_then(|frame| frame.packet());
        holder.zip(packet)
    };
    let Some((holder, packet)) = arguments else { return true };
    // SAFETY: the match client's own byte, as its wrapper writes it (0x27A2A4).
    unsafe { holder.queued().write_volatile(1) };
    with_live(ctx.thread(), |live| {
        live.holder = Some(holder);
        live.send(packet);
    });
    true
}

/// `match_link.flush`: the game sends its queue: when a message waits in it, else every 100 ms
/// (0x27CF2E). False: the connection is the game's own.
pub(crate) fn flush(ctx: &Context<'_>) -> bool {
    if RUN_BY.load(Relaxed) != OURS {
        return false;
    }
    let thread = ctx.thread();
    // SAFETY: the context is this site's: ECX the game's match client, its argument the game time.
    let arguments = unsafe {
        let holder = raw::site::match_link_flush::holder(ctx);
        let time = raw::site::match_link_flush::frame(ctx).map(|frame| *frame.time());
        holder.zip(time)
    };
    let Some((holder, time)) = arguments else { return true };
    // SAFETY: the match client's own fields, as its wrapper writes them (0x27A2C4, 0x27A2C7).
    unsafe {
        holder.flushed_at().write_volatile(time);
        holder.queued().write_volatile(0);
    }
    let began = cycles(thread);
    let now = now(thread);
    with_live(thread, |live| {
        live.meter.enter(began, live.mail.is_none());
        live.holder = Some(holder);
        live.game_time = Some((time, now));
        // What came is taken at the hand-over, once a turn of the logic thread, not here.
        live.work(|link, hands| link.flush(now, hands));
        live.meter.lap(thread, Part::Queueing);
        // A send that left the link's state as it was changed nothing the getters read.
        if live.link.state() != live.seen {
            live.settle(thread);
        }
        live.meter.lap(thread, Part::Keeping);
        live.meter.leave(Call::Send);
    });
    true
}

/// `match_link.disconnect`: an engine client leaves. False: it is not the link's connection (the
/// game's own transport has the match, or it is the lobby's link that leaves).
pub(crate) fn disconnect(ctx: &Context<'_>) -> bool {
    if RUN_BY.load(Relaxed) != OURS {
        return false;
    }
    // SAFETY: the context is this site's: disconnect's argument at its start.
    let client = unsafe { raw::site::match_link_disconnect::frame(ctx).and_then(|frame| frame.client()) };
    if !client.is_some_and(of_the_match) {
        return false;
    }
    let thread = ctx.thread();
    let began = cycles(thread);
    let now = now(thread);
    with_live(thread, |live| {
        live.meter.enter(began, live.mail.is_none());
        live.work(|link, hands| {
            link.leave(hands);
            link.flush(now, hands);
        });
        live.meter.lap(thread, Part::Queueing);
        live.meter.leave(Call::Other);
        live.settle(thread);
    });
    true
}

/// `match_link.ports`: the server named its ports; each gets a probe, which the link keeps until
/// it is acked. False: the connection is the game's own.
pub(crate) fn ports(ctx: &Context<'_>) -> bool {
    if RUN_BY.load(Relaxed) != OURS {
        return false;
    }
    // SAFETY: the context is this site's: set_connection_ports' arguments at its start.
    let arguments = unsafe {
        raw::site::match_link_ports::frame(ctx).map(|frame| (*frame.id(), *frame.session(), *frame.first(), *frame.last()))
    };
    let Some((id, session, first, last)) = arguments else { return true };
    with_live(ctx.thread(), |live| {
        let ports = Ports::range(first, last);
        live.link.set_ports(ports);
        let Some(policy) = Policy::of(id) else { return };
        let mut probe = [id, 0, 0, 0, 0];
        probe[1..].copy_from_slice(&session.to_le_bytes());
        // A probe a port while the link has slots to spare: a server names one port, or a few.
        for port in (ports.first()..=ports.last()).take(SLOTS / 4) {
            if live.link.send(Outgoing { bytes: &probe, policy, route: Route::Port(port), joins: false }).is_err() {
                break;
            }
        }
    });
    true
}

/// What a getter of the match client answers.
pub(crate) enum Asked {
    Connected,
    Disconnected,
    HeardAt,
}

/// `match_link.is_connected` and its neighbours. None: the connection is the game's own.
pub(crate) fn answer(asked: Asked) -> Option<u32> {
    if RUN_BY.load(Relaxed) != OURS {
        return None;
    }
    let seen = SEEN.load(Relaxed);
    Some(match asked {
        Asked::Connected => u32::from(seen == SEEN_CONNECTED),
        Asked::Disconnected => u32::from(seen == SEEN_CLOSED),
        Asked::HeardAt => HEARD_AT.load(Relaxed),
    })
}

/// The reader a message is handed to the game in: `{begin, cursor, size}` (0x378743).
#[repr(C)]
struct Reader {
    begin: *const u8,
    cursor: *const u8,
    size: u32,
}

/// A boost function's invoker and its functor's buffer; None for an empty one.
///
/// # Safety
/// `function` is a boost function of the game's, alive.
unsafe fn invoker(function: raw::Callback) -> Option<(NonNull<c_void>, *mut c_void)> {
    // SAFETY: the caller's: a set function's first word is its table of {manager, invoker}, the
    // lowest bit a flag (0x4D3A5).
    unsafe {
        let table = (read(function.manager()) & !1) as usize as *const [Option<NonNull<c_void>>; 2];
        if table.is_null() {
            return None;
        }
        Some(((*table)[1]?, function.buffer().cast()))
    }
}

/// `match_link.dispatch`: on the logic thread, every turn of its loop, after the engine handed on
/// what its own links brought. What the network thread read is taken, a link that is ending is sent
/// for (the game sends no queue for it), and what came is handed to the game.
pub(crate) fn dispatch(ctx: &Context<'_>) {
    if RUN_BY.load(Relaxed) != OURS {
        return;
    }
    let thread = ctx.thread();
    let began = cycles(thread);
    let now = now(thread);
    let taken = with_live(thread, |live| {
        live.meter.enter(began, live.mail.is_none());
        wire::turned(now);
        let taken = live.read(now);
        live.meter.lap(thread, Part::Taking);
        let ending = matches!(live.link.state(), State::Leaving | State::Confirming { .. });
        if ending {
            live.work(|link, hands| link.flush(now, hands));
            live.meter.lap(thread, Part::Queueing);
        }
        if taken != 0 || ending || live.unsaid.is_some() {
            live.settle(thread);
        }
        live.meter.lap(thread, Part::Keeping);
        live.meter.leave(Call::Turn);
        if live.mail.as_ref().is_some_and(Mail::is_empty) {
            return None;
        }
        live.mail.take().map(|mail| (mail, live.client, live.epoch))
    })
    .flatten();
    let Some((mut mail, client, epoch)) = taken else { return };
    // The game's handlers run outside the link: they queue messages, close the match, connect.
    for letter in mail.letters() {
        // A handler connected anew: the rest was the old connection's.
        if EPOCH.load(Relaxed) != epoch {
            break;
        }
        // SAFETY: the engine client's functions, set by the game's network client (0x21C02A,
        // 0x219CBF) and by our connect; each is called as its type says, on the game's thread,
        // as the engine's own responses call them.
        unsafe {
            match letter {
                Letter::Greeted | Letter::Refused(_) => {
                    if let Some((function, buffer)) = invoker(client.on_connected()) {
                        let answer = if letter == Letter::Greeted { 0x80 } else { 0x81 };
                        raw::engine_match_connected(function, buffer, 0, 0, 0, answer);
                    }
                }
                // As the engine's own hand-over (0x379870): only while the connection stands.
                Letter::Message { id, payload } => {
                    if SEEN.load(Relaxed) == SEEN_CONNECTED
                        && let Some((function, buffer)) = invoker(client.on_message())
                    {
                        let mut reader = Reader { begin: payload.as_ptr(), cursor: payload.as_ptr(), size: payload.len() as u32 };
                        raw::engine_match_message(function, buffer, u32::from(id), (&raw mut reader).cast());
                    }
                }
                Letter::Closed(why) => {
                    if let Some((function, buffer)) = invoker(client.on_disconnect()) {
                        // The engine's reasons: 0 a timeout, 1 the connection lost, 2 by the one who
                        // left, 4 closed by the server at once (0x3FDF0A).
                        let reason = match why {
                            Closed::Timeout => 0,
                            Closed::Lost => 1,
                            Closed::Kicked => 4,
                            Closed::ByServer | Closed::Left | Closed::Never => 2,
                        };
                        raw::engine_match_disconnected(function, buffer, reason);
                    }
                }
            }
        }
    }
    mail.clear();
    LIVE.with(thread, |live| {
        if let Some(live) = live.as_mut() {
            live.meter.handed(thread);
            live.mail = Some(mail);
        }
    });
}
