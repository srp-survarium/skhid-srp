//! The link's socket, and the network thread's end of the connection.
//!
//! The network thread owns the socket: it reads it, writes it, and closes it. A system's call on a socket is the
//! dear part of a connection (under Wine each is a round trip to the wineserver: 140 to 370 us on a busy machine,
//! where a whole send of the link's queue is 27), and the game's own transport makes them on this thread too. What
//! crosses to the logic thread and back is two rings of datagrams (`client_runtime::link::ring`): neither side ever
//! waits for the other.
//!
//! - **Orders**, from the logic thread: this socket is yours now, send this datagram, close. In their order, so a
//!   connection's last datagrams go before its socket is closed, and the next connection's socket comes after.
//! - **What came**, to the logic thread: each datagram of the server's, with the connection it came on. Read from the
//!   socket into the ring itself. A full ring leaves the rest in the socket (128 KB).
//!
//! The thread turns about once a millisecond (`Sleep(1)` at the engine's 1 ms of timer resolution), as it did for the
//! game's own transport: a datagram waits as long as it did there.
//!
//! A logic thread that is away (a level that loads, a hang) gives no order. When its last sign is 300 ms old, the
//! network thread sends the connection's last datagram again: to the server a double, which it drops, and a sign of
//! life. What is late then: the server's datagrams wait in the ring and the socket, and are acked when the game is
//! back.

use super::super::{Context, Lock, Thread};
use super::now;
use crate::raw;
use client_runtime::link::ring::{RING, Reader, Writer, ring};
use client_runtime::link::{MAX_DATAGRAM, Millis};
use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null, null_mut};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};

/// How long the logic thread may be away before the network thread says "alive" for it: the
/// game's own bound (three idle times, `send_heart_beat` 0x3798F4).
const AWAY_MS: u32 = 300;
/// The socket's buffers, as the game's own (0x3F2679).
const SOCKET_BUFFER: u32 = 128 << 10;
/// Entries of the orders' ring no datagram takes: an open and a close always have room.
const KEPT: usize = 8;

/// What the logic thread tells the network thread; a datagram's bytes are its entry's.
#[derive(Clone, Copy)]
pub(super) enum Order {
    /// The socket is yours, of this connection to this server; one still open is closed.
    Open { socket: Socket, server: [u8; 4], connection: u32 },
    Send { port: u16, len: u16 },
    Close,
}

/// A datagram of the server's: the connection whose socket read it, the server's port, its length.
#[derive(Clone, Copy)]
pub(super) struct Came {
    pub(super) connection: u32,
    pub(super) port: u16,
    pub(super) len: u16,
}

/// The logic thread's end of the orders.
pub(super) struct Orders(Writer<Order>);

impl Orders {
    pub(super) fn open(&mut self, socket: Socket, server: [u8; 4], connection: u32) {
        self.tell(Order::Open { socket, server, connection });
    }

    /// Nothing for a network thread whose socket is closed already.
    pub(super) fn close(&mut self) {
        self.tell(Order::Close);
    }

    fn tell(&mut self, order: Order) {
        let Some(entry) = self.0.next() else { panic!("match link: the network thread takes no orders") };
        entry.head = order;
        self.0.publish();
    }

    /// A datagram to the server's port. With no room (the thread has not turned while 120 went) it is one the line
    /// lost: what was in it goes again.
    pub(super) fn send(&mut self, port: u16, bytes: &[u8]) {
        if self.0.room(KEPT + 1) <= KEPT {
            return;
        }
        let Some(entry) = self.0.next() else { return };
        entry.head = Order::Send { port, len: bytes.len() as u16 };
        entry.bytes[..bytes.len()].copy_from_slice(bytes);
        self.0.publish();
    }
}

/// The two rings, made once: the logic thread's ends are given, the network thread's wait for its next turn.
pub(super) fn rings(thread: &Thread) -> (Orders, Reader<Came>) {
    let (orders, to_do) = ring(Order::Close);
    let (found, came) = ring(Came { connection: 0, port: 0, len: 0 });
    NETWORK.with(thread, |network| *network = Some(Network { orders: to_do, came: found, open: None }));
    MADE.store(true, Release);
    (Orders(orders), came)
}

/// When the logic thread last ran the link. Its alone to write.
#[repr(align(64))]
struct Turned(AtomicU32);
static TURNED: Turned = Turned(AtomicU32::new(0));

/// The logic thread is here.
pub(super) fn turned(now: Millis) {
    TURNED.0.store(now.get(), Relaxed);
}

/// Whether [`NETWORK`] is there: a game whose matches never ran on the link looks no further.
static MADE: AtomicBool = AtomicBool::new(false);
/// The network thread's own, a lock only to be a `static`: the logic thread puts it there once.
static NETWORK: Lock<Option<Network>> = Lock::new(None);

struct Network {
    orders: Reader<Order>,
    came: Writer<Came>,
    open: Option<Open>,
}

/// The socket, and the connection's last datagram with when one last went.
struct Open {
    socket: Socket,
    server: [u8; 4],
    connection: u32,
    last: Last,
    sent_at: Millis,
}

struct Last {
    port: u16,
    len: usize,
    bytes: [u8; MAX_DATAGRAM],
}

impl Open {
    fn send(&mut self, now: Millis, port: u16, bytes: &[u8]) {
        self.socket.send(self.server, port, bytes);
        self.sent_at = now;
        self.last.port = port;
        self.last.len = bytes.len();
        self.last.bytes[..bytes.len()].copy_from_slice(bytes);
    }
}

impl Network {
    fn turn(&mut self, now: Millis) {
        while let Some(entry) = self.orders.front() {
            match entry.head {
                Order::Open { socket, server, connection } => {
                    let last = Last { port: 0, len: 0, bytes: [0; MAX_DATAGRAM] };
                    if let Some(old) = self.open.replace(Open { socket, server, connection, last, sent_at: now }) {
                        old.socket.close();
                    }
                }
                Order::Send { port, len } => {
                    if let Some(open) = &mut self.open {
                        open.send(now, port, &entry.bytes[..usize::from(len)]);
                    }
                }
                Order::Close => {
                    if let Some(old) = self.open.take() {
                        old.socket.close();
                    }
                }
            }
            self.orders.release();
        }
        let Some(open) = &mut self.open else { return };
        for _ in 0..RING {
            let Some(entry) = self.came.next() else { break };
            match open.socket.receive(&mut entry.bytes) {
                Read::Nothing => break,
                Read::Datagram { len, ip, port } if ip == open.server => {
                    entry.head = Came { connection: open.connection, port, len: len as u16 };
                    self.came.publish();
                }
                // Somebody else's, or no datagram of ours.
                Read::Datagram { .. } | Read::Other => {}
            }
        }
        let away = now.get().wrapping_sub(TURNED.0.load(Relaxed)) as i32 >= AWAY_MS as i32;
        if away && open.last.len != 0 && now.reached(open.sent_at.after(AWAY_MS)) {
            open.socket.send(open.server, open.last.port, &open.last.bytes[..open.last.len]);
            open.sent_at = now;
        }
    }
}

/// The network thread's turn (`match_link.network_tick`).
pub(crate) fn network_turn(ctx: &Context<'_>) {
    if !MADE.load(Acquire) {
        return;
    }
    let thread = ctx.thread();
    let now = now(thread);
    NETWORK.with(thread, |network| {
        if let Some(network) = network {
            network.turn(now);
        }
    });
}

/// ws2_32's functions, by GetProcAddress (the exe imports them by ordinal for its own sockets).
#[derive(Clone, Copy)]
pub(super) struct Winsock {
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
    pub(super) fn get() -> Option<Self> {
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
pub(super) fn resolve(api: &Winsock, host: &CStr) -> Option<[u8; 4]> {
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

/// A nonblocking UDP socket of the link's own. Made by the logic thread for a connect, and the network thread's from
/// the order that hands it over: nobody else calls it, and [`Socket::close`] alone closes it.
#[derive(Clone, Copy)]
pub(super) struct Socket {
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

// SAFETY: a handle and ws2_32's functions, which any thread of the process may use.
unsafe impl Send for Socket {}

impl Socket {
    pub(super) fn open(api: Winsock) -> Option<Self> {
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

