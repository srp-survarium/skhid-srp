//! The match connection's host in the exe: the game's match client calls `client_runtime::link`
//! here instead of the engine's own transport (`docs/notes/match-link.md`).
//!
//! Who owns what:
//! - The **logic thread** owns the link, its socket, and what came for the game. It reads the socket,
//!   takes the datagrams, sends, and hands the messages on, all inside the game's own calls of a
//!   frame (the match client's send of its queue, and the engine's hand-over of what came). Nothing
//!   of that is written or read by another thread, and nothing waits: [`LIVE`] is a lock only to
//!   be a `static` and to stop, loudly, a call that comes back in while one is at work.
//! - The **network thread** never touches the link. Twenty times a second it reads one stamp, when
//!   the logic thread last ran the link. Only when that is 300 ms old (a game that loads, or hangs)
//!   does it send a copy of the link's last datagram, which the logic thread left in [`SHOWN`] with
//!   its socket: to the server a double, which it drops, and a sign of life. What is late then: the
//!   server's datagrams of the stall wait in the socket and are acked when the game is back.
//!
//! The words two threads share are [`SHOWN`] (written by the logic thread alone) and
//! [`NETWORK`] (written by the network thread alone), each on cache lines of its own.

mod meter;

use self::meter::{Call, Meter, Part};
use super::world::read;
use super::{Context, Lock, Thread, ThreadId, clock::cycles, log, log::Piece, ui::c_string};
use crate::raw;
use alloc::boxed::Box;
use client_runtime::link::{
    Closed, Config, Host, Letter, Life, Link, MAX_DATAGRAM, Mail, Millis, Outgoing, Policy, Ports, Route, SLOTS,
    SendError, Slot, State,
};
use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null, null_mut};
use core::sync::atomic::{AtomicU32, Ordering::Acquire, Ordering::Relaxed, Ordering::Release, fence};

/// How long the logic thread may be away before the network thread says "alive" for it: the
/// game's own bound (three idle times, `send_heart_beat` 0x3798F4).
const AWAY_MS: u32 = 300;
/// How often the network thread looks.
const LOOK_MS: u32 = 50;
/// The most datagrams read in one call: what is left waits for the next, a turn of the logic
/// thread's loop later.
const READS: usize = 64;
/// The socket's buffers, as the game's own (0x3F2679).
const SOCKET_BUFFER: u32 = 128 << 10;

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

/// ws2_32's functions, by GetProcAddress (the exe imports them by ordinal for its own sockets).
#[derive(Clone, Copy)]
struct Winsock {
    socket: NonNull<c_void>,
    bind: NonNull<c_void>,
    close: NonNull<c_void>,
    control: NonNull<c_void>,
    option: NonNull<c_void>,
    send: NonNull<c_void>,
    receive: NonNull<c_void>,
    resolve: NonNull<c_void>,
    free: NonNull<c_void>,
}

impl Winsock {
    fn get() -> Option<Self> {
        // SAFETY: the exe's imports with NUL-ended names; ws2_32 is loaded for the game's own
        // sockets (and started: WSAStartup) before any match, and never unloaded.
        unsafe {
            let mut module = (raw::engine_get_module_handle_a)(c"ws2_32.dll".as_ptr().cast());
            if module.is_null() {
                module = (raw::engine_load_library_a)(c"ws2_32.dll".as_ptr().cast());
            }
            if module.is_null() {
                return None;
            }
            let function = |name: &CStr| NonNull::new((raw::engine_get_proc_address)(module, name.as_ptr().cast()));
            Some(Self {
                socket: function(c"socket")?,
                bind: function(c"bind")?,
                close: function(c"closesocket")?,
                control: function(c"ioctlsocket")?,
                option: function(c"setsockopt")?,
                send: function(c"sendto")?,
                receive: function(c"recvfrom")?,
                resolve: function(c"getaddrinfo")?,
                free: function(c"freeaddrinfo")?,
            })
        }
    }
}

/// sockaddr_in.
#[repr(C)]
struct Address {
    family: u16,
    port: [u8; 2],
    ip: [u8; 4],
    zero: [u8; 8],
}

impl Address {
    fn of(ip: [u8; 4], port: u16) -> Self {
        Self { family: 2, port: port.to_be_bytes(), ip, zero: [0; 8] }
    }
}

/// ADDRINFOA (x86).
#[repr(C)]
struct AddressInfo {
    flags: i32,
    family: i32,
    kind: i32,
    protocol: i32,
    length: usize,
    name: *mut u8,
    address: *mut Address,
    next: *mut AddressInfo,
}

/// A host's IPv4 address: its four numbers read here, or a name resolved by the system (which
/// waits for the answer; a match server is named by its numbers).
fn resolve(api: &Winsock, host: &CStr) -> Option<[u8; 4]> {
    let mut ip = [0u8; 4];
    let mut parts = host.to_bytes().split(|byte| *byte == b'.');
    let numbers = ip.iter_mut().all(|part| {
        parts.next().and_then(|text| core::str::from_utf8(text).ok()).and_then(|text| text.parse().ok()).is_some_and(|number| {
            *part = number;
            true
        })
    });
    if numbers && parts.next().is_none() {
        return Some(ip);
    }
    let hints = AddressInfo { flags: 0, family: 2, kind: 2, protocol: 17, length: 0, name: null_mut(), address: null_mut(), next: null_mut() };
    let mut result: *mut c_void = null_mut();
    // SAFETY: getaddrinfo of a NUL-ended host, our hints and result slot.
    if unsafe { raw::engine_getaddrinfo(api.resolve, host.as_ptr().cast(), null(), (&raw const hints).cast(), &mut result) } != 0 {
        return None;
    }
    let first = NonNull::new(result.cast::<AddressInfo>())?;
    // SAFETY: getaddrinfo's own list (one complete node at least), read and then freed once.
    unsafe {
        let node = first.as_ref();
        let ip = (node.family == 2 && node.length == size_of::<Address>() && !node.address.is_null() && (*node.address).family == 2)
            .then(|| (*node.address).ip);
        raw::engine_freeaddrinfo(api.free, first.as_ptr().cast());
        ip
    }
}

/// A nonblocking UDP socket of the link's own. Closed by [`Socket::close`] alone.
#[derive(Clone, Copy)]
struct Socket {
    handle: u32,
    api: Winsock,
}

/// What a read of the socket found.
enum Read {
    Datagram { len: usize, ip: [u8; 4], port: u16 },
    /// Something that is no datagram of ours (too long, or the system's word of an earlier send).
    Other,
    Nothing,
}

impl Socket {
    fn open(api: Winsock) -> Option<Self> {
        // SAFETY: socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP).
        let handle = unsafe { raw::engine_socket(api.socket, 2, 2, 17) };
        if handle == u32::MAX {
            return None;
        }
        let socket = Socket { handle, api };
        // FIONBIO: _IOW('f', 126, u_long).
        const FIONBIO: u32 = (1 << 31) | (4 << 16) | ((b'f' as u32) << 8) | 126;
        let (mut on, any, size) = (1u32, Address::of([0; 4], 0), SOCKET_BUFFER);
        // SAFETY: our socket; one u_long, a sockaddr_in and two ints of ours with their sizes.
        let ready = unsafe {
            for name in [0x1002, 0x1001] {
                // SO_RCVBUF, SO_SNDBUF at SOL_SOCKET: a refusal leaves the system's own size.
                raw::engine_setsockopt(api.option, handle, 0xFFFF, name, (&raw const size).cast(), 4);
            }
            raw::engine_ioctlsocket(api.control, handle, FIONBIO, &mut on) == 0
                && raw::engine_bind(api.bind, handle, (&raw const any).cast(), 16) == 0
        };
        if !ready {
            socket.close();
            return None;
        }
        Some(socket)
    }

    fn send(&self, ip: [u8; 4], port: u16, bytes: &[u8]) {
        let address = Address::of(ip, port);
        // SAFETY: our socket, our bytes and sockaddr_in. A datagram the system does not take is one
        // the line lost.
        unsafe { raw::engine_sendto(self.api.send, self.handle, bytes.as_ptr(), bytes.len() as u32, 0, (&raw const address).cast(), 16) };
    }

    fn receive(&self, into: &mut [u8; MAX_DATAGRAM + 4]) -> Read {
        let mut address = Address::of([0; 4], 0);
        let mut size = 16;
        // SAFETY: our socket, our bytes and sockaddr_in with their sizes.
        let received = unsafe {
            raw::engine_recvfrom(self.api.receive, self.handle, into.as_mut_ptr(), into.len() as u32, 0, (&raw mut address).cast(), &mut size)
        } as i32;
        if received < 0 {
            // SAFETY: the exe's import; the socket call's error of this thread.
            return match unsafe { (raw::engine_get_last_error)() } {
                // WSAEMSGSIZE: longer than a datagram of ours, and gone. WSAECONNRESET: a port that
                // did not take an earlier datagram; the next read goes on.
                10040 | 10054 => Read::Other,
                _ => Read::Nothing,
            };
        }
        if size != 16 || address.family != 2 || received as usize > MAX_DATAGRAM {
            return Read::Other;
        }
        Read::Datagram { len: received as usize, ip: address.ip, port: u16::from_be_bytes(address.port) }
    }

    fn close(self) {
        // SAFETY: the socket is this value's alone; closed once.
        unsafe { raw::engine_closesocket(self.api.close, self.handle) };
    }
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

/// What the logic thread shows the network thread: when it last ran the link, and the link's last
/// datagram with where it went. Written by the logic thread alone, under a count that is odd while
/// it writes; the network thread copies it and takes the copy only when the count did not move.
#[repr(align(64))]
struct Shown {
    count: AtomicU32,
    stamp: AtomicU32,
    /// 0: nothing to send.
    len: AtomicU32,
    socket: AtomicU32,
    send: AtomicU32,
    ip: AtomicU32,
    port: AtomicU32,
    words: [AtomicU32; MAX_DATAGRAM / 4],
}

static SHOWN: Shown = Shown {
    count: AtomicU32::new(0),
    stamp: AtomicU32::new(0),
    len: AtomicU32::new(0),
    socket: AtomicU32::new(0),
    send: AtomicU32::new(0),
    ip: AtomicU32::new(0),
    port: AtomicU32::new(0),
    words: [const { AtomicU32::new(0) }; MAX_DATAGRAM / 4],
};

impl Shown {
    /// The logic thread ran the link at `stamp`.
    fn stamp(&self, stamp: Millis) {
        self.stamp.store(stamp.get(), Relaxed);
    }

    /// The link's last datagram, or none (`len` 0) when the connection is over.
    fn show(&self, socket: Option<&Socket>, ip: [u8; 4], last: &Last) {
        // Odd while the words change; the reader's second read of the count sees that they did.
        let count = self.count.load(Relaxed);
        self.count.swap(count.wrapping_add(1), Acquire);
        match socket {
            Some(socket) if last.len != 0 => {
                self.socket.store(socket.handle, Relaxed);
                self.send.store(socket.api.send.as_ptr() as usize as u32, Relaxed);
                self.ip.store(u32::from_le_bytes(ip), Relaxed);
                self.port.store(u32::from(last.port), Relaxed);
                for (word, bytes) in self.words.iter().zip(last.bytes[..last.len.next_multiple_of(4)].chunks_exact(4)) {
                    word.store(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]), Relaxed);
                }
                self.len.store(last.len as u32, Relaxed);
            }
            _ => self.len.store(0, Relaxed),
        }
        self.count.store(count.wrapping_add(2), Release);
    }
}

/// The network thread's own words: when it last looked and last sent, and how often it looked
/// (which the logic thread reads to know that no look still holds a socket it wants to close).
#[repr(align(64))]
struct Network {
    looked_at: AtomicU32,
    sent_at: AtomicU32,
    looks: AtomicU32,
}

static NETWORK: Network = Network { looked_at: AtomicU32::new(0), sent_at: AtomicU32::new(0), looks: AtomicU32::new(0) };

/// The network thread's turn (`match_link.network_tick`): a look at the stamp twenty times a
/// second, and a sign of life for a logic thread that is away.
pub(crate) fn network_turn(ctx: &Context<'_>) {
    if RUN_BY.load(Relaxed) != OURS {
        return;
    }
    let now = now(ctx.thread()).get();
    if now.wrapping_sub(NETWORK.looked_at.load(Relaxed)) < LOOK_MS {
        return;
    }
    NETWORK.looked_at.store(now, Relaxed);
    NETWORK.looks.fetch_add(1, Relaxed);
    if now.wrapping_sub(SHOWN.stamp.load(Relaxed)) < AWAY_MS || now.wrapping_sub(NETWORK.sent_at.load(Relaxed)) < AWAY_MS {
        return;
    }
    let count = SHOWN.count.load(Acquire);
    let len = SHOWN.len.load(Relaxed) as usize;
    if count & 1 != 0 || len == 0 || len > MAX_DATAGRAM {
        return;
    }
    let (socket, send) = (SHOWN.socket.load(Relaxed), SHOWN.send.load(Relaxed));
    let address = Address::of(SHOWN.ip.load(Relaxed).to_le_bytes(), SHOWN.port.load(Relaxed) as u16);
    let mut bytes = [0u8; MAX_DATAGRAM];
    for (word, bytes) in SHOWN.words.iter().zip(bytes[..len.next_multiple_of(4)].chunks_exact_mut(4)) {
        bytes.copy_from_slice(&word.load(Relaxed).to_le_bytes());
    }
    fence(Acquire);
    let Some(send) = NonNull::new(send as usize as *mut c_void) else { return };
    if SHOWN.count.load(Relaxed) != count {
        return;
    }
    NETWORK.sent_at.store(now, Relaxed);
    // SAFETY: ws2_32's sendto at the address the logic thread got from GetProcAddress, our bytes
    // and sockaddr_in. The socket is open: the logic thread closes one only after a later look of
    // this thread began (`Live::retire`), and this look read it before.
    unsafe { raw::engine_sendto(send, socket, bytes.as_ptr(), len as u32, 0, (&raw const address).cast(), 16) };
}

/// The link's last datagram, kept to be shown.
struct Last {
    len: usize,
    port: u16,
    bytes: [u8; MAX_DATAGRAM],
    /// Whether it went since it was last shown.
    fresh: bool,
}

/// A socket that is to be closed once the network thread cannot hold it any more.
#[derive(Clone, Copy)]
struct Retired {
    socket: Socket,
    looks: u32,
    at: Millis,
}

/// Everything of the match connection. The logic thread's.
struct Live {
    link: Link,
    /// What came for the game; out of here while it is handed on.
    mail: Option<Mail>,
    socket: Option<Socket>,
    server: [u8; 4],
    /// The engine's match client inside the game's, which lives as long as the game: its pool, and
    /// the functions the game set for what comes.
    client: raw::MatchClient,
    /// The game's match client, known from its first call after the connect: the mask's size.
    holder: Option<raw::MatchOptionsHolder>,
    /// The game's packet of each slot: it stays out of the game's pool as long as its message is
    /// the link's, as the game's own transport keeps it (the pool's count is what the game's other
    /// senders ask before they send).
    packets: [Option<raw::MatchPacket>; SLOTS],
    last: Last,
    /// Where a datagram is read from the socket: kept, so that no read fills 512 bytes first.
    scratch: [u8; MAX_DATAGRAM + 4],
    retired: [Option<Retired>; 4],
    /// How many of them wait.
    retiring: u8,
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

/// The link's hands while it works: the socket, the mail, the packets.
struct Hands<'a> {
    socket: Option<&'a Socket>,
    server: [u8; 4],
    mail: Option<&'a mut Mail>,
    packets: &'a mut [Option<raw::MatchPacket>; SLOTS],
    pool: Option<raw::MatchPacketPool>,
    last: &'a mut Last,
    meter: &'a mut Meter,
    thread: &'a Thread,
}

impl Host for Hands<'_> {
    fn datagram(&mut self, port: u16, bytes: &[u8]) {
        if let Some(socket) = self.socket {
            self.meter.lap(self.thread, Part::Queueing);
            socket.send(self.server, port, bytes);
            self.meter.lap(self.thread, Part::Sending);
        }
        self.last.len = bytes.len();
        self.last.port = port;
        self.last.bytes[..bytes.len()].copy_from_slice(bytes);
        self.last.fresh = true;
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
    fn new(client: raw::MatchClient, owner: ThreadId) -> Self {
        Self {
            link: Link::new(Config::MATCH),
            mail: Some(Mail::new()),
            socket: None,
            server: [0; 4],
            client,
            holder: None,
            packets: [None; SLOTS],
            last: Last { len: 0, port: 0, bytes: [0; MAX_DATAGRAM], fresh: false },
            scratch: [0; MAX_DATAGRAM + 4],
            retired: [None; 4],
            retiring: 0,
            seen: State::Closed(Closed::Never),
            unsaid: None,
            epoch: 0,
            owner,
            game_time: None,
            meter: Meter::default(),
        }
    }

    /// Runs `f` with the link and its hands.
    fn work<R>(&mut self, thread: &Thread, f: impl FnOnce(&mut Link, &mut Hands<'_>) -> R) -> R {
        // SAFETY: the engine's match client is alive with the game.
        let pool = unsafe { self.client.pool() };
        let mut hands = Hands {
            socket: self.socket.as_ref(),
            server: self.server,
            mail: self.mail.as_mut(),
            packets: &mut self.packets,
            pool,
            last: &mut self.last,
            meter: &mut self.meter,
            thread,
        };
        f(&mut self.link, &mut hands)
    }

    /// Reads the socket dry (64 datagrams at most) into the link, and says how many of the server's
    /// it took. Not while the mail is out (the game is being handed a message) or has no room: what
    /// waits in the socket waits.
    fn read(&mut self, thread: &Thread, now: Millis) -> u32 {
        let Some(socket) = self.socket else { return 0 };
        if let Some(holder) = self.holder {
            // SAFETY: a byte of the game's match client, alive with the game.
            self.link.set_mask_bytes(unsafe { read(holder.mask_bytes()) });
        }
        // SAFETY: the engine's match client is alive with the game.
        let pool = unsafe { self.client.pool() };
        let Live { link, mail, server, packets, last, meter, scratch, .. } = self;
        let mut taken = 0;
        for _ in 0..READS {
            if !mail.as_ref().is_some_and(Mail::has_room) {
                break;
            }
            meter.lap(thread, Part::Keeping);
            let read = socket.receive(scratch);
            meter.lap(thread, if matches!(read, Read::Nothing) { Part::Looking } else { Part::Reading });
            match read {
                Read::Nothing => break,
                Read::Other => {}
                Read::Datagram { len, ip, port } => {
                    if ip == *server && link.ports().contains(port) {
                        taken += 1;
                        meter.datagrams_in += 1;
                        let mut hands = Hands {
                            socket: Some(&socket),
                            server: *server,
                            mail: mail.as_mut(),
                            packets: &mut *packets,
                            pool,
                            last: &mut *last,
                            meter: &mut *meter,
                            thread,
                        };
                        link.receive(now, &scratch[..len], &mut hands);
                        meter.lap(thread, Part::Taking);
                    }
                }
            }
        }
        taken
    }

    /// A turn in which nothing came and nothing went: the network thread is told that the logic
    /// thread runs the link, and that is all.
    fn quiet(&mut self, now: Millis) {
        SHOWN.stamp(now);
        if self.retiring != 0 {
            self.close_retired(now);
        }
    }

    /// After the link worked: what its state is now goes where the getters and the network
    /// thread read it, and a link that closed says so to the game and gives its socket up.
    fn settle(&mut self, thread: &Thread, now: Millis) {
        let state = self.link.state();
        if state != self.seen {
            if let State::Closed(why) = state {
                if !matches!(why, Closed::Left | Closed::Never) {
                    self.unsaid = Some(why);
                }
                self.report(thread, why);
                self.retire(now);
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
        SHOWN.stamp(now);
        if core::mem::take(&mut self.last.fresh) {
            SHOWN.show(self.socket.as_ref(), self.server, &self.last);
        }
        if self.retiring != 0 {
            self.close_retired(now);
        }
    }

    /// The socket is no more the link's: the network thread is shown nothing, and the socket is
    /// closed once no look of that thread can still hold it.
    fn retire(&mut self, now: Millis) {
        self.last.len = 0;
        SHOWN.show(None, self.server, &self.last);
        let Some(socket) = self.socket.take() else { return };
        let retired = Retired { socket, looks: NETWORK.looks.load(Relaxed), at: now };
        match self.retired.iter_mut().find(|place| place.is_none()) {
            Some(place) => {
                *place = Some(retired);
                self.retiring += 1;
            }
            // Four connections came and went while the network thread did not look once: it is
            // not running, and holds nothing.
            None => {
                if let Some(oldest) = self.retired[0].replace(retired) {
                    oldest.socket.close();
                }
            }
        }
    }

    fn close_retired(&mut self, now: Millis) {
        let looks = NETWORK.looks.load(Relaxed);
        for place in &mut self.retired {
            // A look that began after the socket was hidden has not seen it; one that began before
            // is over when the next begins. Five seconds without a look: that thread is not running.
            if place.is_some_and(|retired| looks != retired.looks || now.reached(retired.at.after(5000))) {
                if let Some(retired) = place.take() {
                    retired.socket.close();
                    self.retiring -= 1;
                }
            }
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
        live.work(thread, |link, hands| link.abandon(hands));
        live.retire(now);
        live.settle(thread, now);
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
        let live = live.get_or_insert_with(|| Box::new(Live::new(client, ThreadId::current(thread))));
        live.owner = ThreadId::current(thread);
        live.client = client;
        live.holder = None;
        live.socket = Some(socket);
        live.server = ip;
        live.epoch = epoch;
        live.unsaid = None;
        live.game_time = None;
        live.meter = Meter::start(thread);
        if let Some(mail) = live.mail.as_mut() {
            mail.clear();
        }
        live.work(thread, |link, hands| link.connect(now, port, epoch ^ now.get(), hands));
        if let Some(packet) = packet {
            live.send(packet);
        }
        live.settle(thread, now);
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
        // The socket is read at the hand-over, once a turn of the logic thread, not here.
        live.work(thread, |link, hands| link.flush(now, hands));
        live.meter.lap(thread, Part::Queueing);
        // A send that sent nothing and left the link's state as it was changed nothing that
        // the getters or the network thread read.
        if live.last.fresh || live.link.state() != live.seen {
            live.settle(thread, now);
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
        live.work(thread, |link, hands| {
            link.leave(hands);
            link.flush(now, hands);
        });
        live.meter.lap(thread, Part::Queueing);
        live.meter.leave(Call::Other);
        live.settle(thread, now);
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
/// what its own links brought. The socket is read, a link that is ending is sent for (the game
/// sends no queue for it), and what came is handed to the game.
pub(crate) fn dispatch(ctx: &Context<'_>) {
    if RUN_BY.load(Relaxed) != OURS {
        return;
    }
    let thread = ctx.thread();
    let began = cycles(thread);
    let now = now(thread);
    let taken = with_live(thread, |live| {
        live.meter.enter(began, live.mail.is_none());
        let taken = live.read(thread, now);
        let ending = matches!(live.link.state(), State::Leaving | State::Confirming { .. });
        if ending {
            live.work(thread, |link, hands| link.flush(now, hands));
            live.meter.lap(thread, Part::Queueing);
        }
        if taken == 0 && !ending && live.unsaid.is_none() {
            live.quiet(now);
        } else {
            live.settle(thread, now);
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
