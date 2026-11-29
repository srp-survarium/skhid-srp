//! Which connections the login server takes: so many at once in all, and
//! from one address so many at once and so many a minute. Over an
//! address's limits a connection is closed at once, unread. With every
//! place taken, the connection that has waited longest for its first bytes
//! is closed for the new one; only with none waiting is the new one
//! closed. Each of these is logged once a minute, with its count. The
//! places are guards: one is freed when it is dropped, however its handler
//! ends.
//!
//! An address counts by [`session::limits::bucket`] (an IPv6 one by its
//! /64). This machine (loopback) has no limit of its own, as in
//! `session::limits`: srp's own bots and the local tests sign in from it.
//! The relay's connections count for the client behind it: the address
//! [`udp_transport::relay::Peer`] says.

#![forbid(unsafe_code)]

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::net::{IpAddr, Shutdown, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Connections handled at once, in all: a thread each (`HANDLER_STACK`,
/// 256 MiB of address space for all, little of it touched) and, while it
/// waits for its first bytes, a second descriptor (`docker-compose.yml`'s
/// `pids_limit` and `nofile` leave room for them). A start of the game
/// opens at most two at a time (the updater's route check, then the
/// sign-in), each over in a second or two: this is many times a whole
/// server's players coming back together after a restart.
pub const MAX_CONNECTIONS: usize = 1024;

/// Connections closed for a new one whose threads have not ended yet, at
/// most: past it, the new one is closed. A closed one's next read fails at
/// once, so they are few.
const MAX_CLOSING: usize = 64;

/// Connections from one address at once: a home router with two players
/// starting the game together.
pub const MAX_CONNECTIONS_PER_ADDRESS: usize = 4;

/// Connections one address may open in [`WINDOW`]. A start of the game
/// opens 3 when its route answers at once (the launcher's route check, the
/// updater's before PLAY, the sign-in) and 15 at the most (each check up to
/// 6 rounds of the direct route and one through the relay, which counts
/// for the client behind it; `client/updater/README.md`, "The check"):
/// this is room for 4 such starts behind one address, or 20 usual ones.
pub const CONNECTIONS_PER_MINUTE: usize = 60;
pub const WINDOW: Duration = Duration::from_secs(60);

/// Addresses remembered at most (about 1 KiB each): past it, those with
/// nothing open or in the last minute go, then the one seen longest ago
/// with nothing open. At most [`MAX_CONNECTIONS`] + [`MAX_CLOSING`] have
/// one open.
const MAX_ADDRESSES: usize = 4096;

/// The places of the connections: the one owner of the counts.
#[derive(Clone)]
pub struct Admission {
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    /// [`MAX_CONNECTIONS`] (fewer in tests).
    capacity: usize,
    slots: HashMap<u64, SlotState>,
    next_slot: u64,
    /// The slots not [`SlotState::Closing`].
    live: usize,
    full: Refusals,
    closed_for_new: Refusals,
    addresses: HashMap<IpAddr, Address>,
}

/// Where a connection is.
enum SlotState {
    /// Since its accept: nothing or part of its first bytes in. The other
    /// handle of its socket, to close it for a new one.
    Waiting { since: Instant, socket: TcpStream },
    /// Its first bytes are in: it is let finish.
    Heard,
    /// Closed for a new one; its thread is ending.
    Closing,
}

/// One address's connections.
#[derive(Default)]
struct Address {
    open: usize,
    /// When those let in during the last [`WINDOW`] came, oldest first: at
    /// most [`CONNECTIONS_PER_MINUTE`].
    recent: VecDeque<Instant>,
    refused: Refusals,
}

/// The refusals of one limit, logged once a [`WINDOW`].
#[derive(Default)]
pub(crate) enum Refusals {
    #[default]
    Unsaid,
    /// Said at `at`; `since` refused after it.
    Said { at: Instant, since: u32 },
}

impl Refusals {
    /// One more refused at `now`: how many to say now (this one and those
    /// since the last line), or `None` while a line is less than a
    /// [`WINDOW`] old.
    pub(crate) fn refuse(&mut self, now: Instant) -> Option<u32> {
        let closed = match *self {
            Self::Said { at, since } if now.saturating_duration_since(at) < WINDOW => {
                *self = Self::Said { at, since: since + 1 };
                return None;
            }
            Self::Said { since, .. } => since + 1,
            Self::Unsaid => 1,
        };
        *self = Self::Said { at: now, since: 0 };
        Some(closed)
    }

    /// Whether a line was said less than a [`WINDOW`] ago.
    fn recent(&self, now: Instant) -> bool {
        matches!(*self, Self::Said { at, .. } if now.saturating_duration_since(at) < WINDOW)
    }
}

impl Address {
    /// Whether it is worth remembering at `now`.
    fn live(&self, now: Instant) -> bool {
        self.open > 0
            || self.recent.back().is_some_and(|at| now.saturating_duration_since(*at) < WINDOW)
            || self.refused.recent(now)
    }
}

/// Why an address's connection is refused.
enum Over {
    Open(usize),
    Recent(usize),
}

impl fmt::Display for Over {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(open) => write!(f, "{open} open, the most at once"),
            Self::Recent(recent) => write!(f, "{recent} in the last minute, the most"),
        }
    }
}

fn locked(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(PoisonError::into_inner)
}

fn peer(socket: &TcpStream) -> String {
    socket
        .peer_addr()
        .map_or_else(|_| "?".to_owned(), |peer| peer.to_string())
}

impl Admission {
    pub fn new() -> Self {
        Self::with_capacity(MAX_CONNECTIONS)
    }

    fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                capacity,
                slots: HashMap::new(),
                next_slot: 0,
                live: 0,
                full: Refusals::Unsaid,
                closed_for_new: Refusals::Unsaid,
                addresses: HashMap::new(),
            })),
        }
    }

    /// A place among [`MAX_CONNECTIONS`] for `socket`, just accepted:
    /// with all of them taken, the one waiting longest for its first bytes
    /// is closed for it. `None`: every place's first bytes are in (or too
    /// many closed ones are still ending), and `socket` is to be closed.
    pub fn enter(&self, socket: &TcpStream, now: Instant) -> Option<Slot> {
        let mut inner = locked(&self.inner);
        if inner.live >= inner.capacity && !close_longest_waiting(&mut inner, socket, now) {
            if let Some(closed) = inner.full.refuse(now) {
                log::warn!(
                    "Login connections: {} open, the most at once, all of them \
                     heard; the latest, from {}, closed unread ({closed} since this was last \
                     said, once a minute)",
                    inner.capacity,
                    peer(socket)
                );
            }
            return None;
        }
        // Without a second handle it could not be closed for another.
        let other = socket.try_clone().ok()?;
        let id = inner.next_slot;
        inner.next_slot += 1;
        inner.slots.insert(
            id,
            SlotState::Waiting {
                since: now,
                socket: other,
            },
        );
        inner.live += 1;
        Some(Slot {
            inner: self.inner.clone(),
            id,
        })
    }

    /// A place among its address's for a connection from `ip` (its
    /// client's address), or `None` when that address has
    /// [`MAX_CONNECTIONS_PER_ADDRESS`] open or opened
    /// [`CONNECTIONS_PER_MINUTE`] in the last minute.
    pub fn address(&self, ip: IpAddr, now: Instant) -> Option<AddressPlace> {
        if ip.to_canonical().is_loopback() {
            return Some(AddressPlace {
                inner: self.inner.clone(),
                address: None,
            });
        }
        let address = session::limits::bucket(ip);
        let mut inner = locked(&self.inner);
        let addresses = &mut inner.addresses;
        if !addresses.contains_key(&address) && addresses.len() >= MAX_ADDRESSES {
            make_room(addresses, now);
        }
        let counted = addresses.entry(address).or_default();
        while counted
            .recent
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= WINDOW)
        {
            counted.recent.pop_front();
        }
        let over = if counted.open >= MAX_CONNECTIONS_PER_ADDRESS {
            Over::Open(counted.open)
        } else if counted.recent.len() >= CONNECTIONS_PER_MINUTE {
            Over::Recent(counted.recent.len())
        } else {
            counted.open += 1;
            counted.recent.push_back(now);
            return Some(AddressPlace {
                inner: self.inner.clone(),
                address: Some(address),
            });
        };
        if let Some(closed) = counted.refused.refuse(now) {
            log::warn!(
                "Login connections from {address}: {over}; closed unread ({closed} since this was \
                 last said, once a minute)"
            );
        }
        None
    }

    /// The connections that hold a place now (closing ones too).
    #[cfg(test)]
    fn slots(&self) -> usize {
        locked(&self.inner).slots.len()
    }
}

/// With every place taken, the connection waiting longest for its first
/// bytes closed (its thread ends at its next read) and its place freed;
/// `false` if none waits or too many closed ones are still ending.
fn close_longest_waiting(inner: &mut Inner, new: &TcpStream, now: Instant) -> bool {
    if inner.slots.len() >= inner.capacity + MAX_CLOSING {
        return false;
    }
    let longest = inner
        .slots
        .iter()
        .filter_map(|(id, state)| match state {
            SlotState::Waiting { since, .. } => Some((*since, *id)),
            SlotState::Heard | SlotState::Closing => None,
        })
        .min();
    let Some((since, id)) = longest else {
        return false;
    };
    if let Some(SlotState::Waiting { socket, .. }) = inner.slots.insert(id, SlotState::Closing) {
        let _ = socket.shutdown(Shutdown::Both);
        if let Some(closed) = inner.closed_for_new.refuse(now) {
            log::warn!(
                "Login connections: {} open, the most at once; the one waiting \
                 longest for its first bytes ({}, {:.1} s) closed for one from {} ({closed} since \
                 this was last said, once a minute)",
                inner.capacity,
                peer(&socket),
                now.saturating_duration_since(since).as_secs_f64(),
                peer(new)
            );
        }
    }
    inner.live -= 1;
    true
}

/// Room for one more address: those not [`Address::live`] go, and if none
/// is, the one seen longest ago with nothing open (there is one: fewer
/// than [`MAX_ADDRESSES`] have one open).
fn make_room(addresses: &mut HashMap<IpAddr, Address>, now: Instant) {
    addresses.retain(|_, address| address.live(now));
    if addresses.len() < MAX_ADDRESSES {
        return;
    }
    let stalest = addresses
        .iter()
        .filter(|(_, address)| address.open == 0)
        .min_by_key(|(_, address)| address.recent.back().copied())
        .map(|(ip, _)| *ip);
    if let Some(ip) = stalest {
        addresses.remove(&ip);
    }
}

/// A connection's place among [`MAX_CONNECTIONS`], freed when dropped.
pub struct Slot {
    inner: Arc<Mutex<Inner>>,
    id: u64,
}

impl Slot {
    /// Its first bytes are in: it is no longer closed for a new one.
    pub fn heard(&self) {
        let mut inner = locked(&self.inner);
        if let Some(state @ SlotState::Waiting { .. }) = inner.slots.get_mut(&self.id) {
            *state = SlotState::Heard;
        }
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut inner = locked(&self.inner);
        match inner.slots.remove(&self.id) {
            Some(SlotState::Waiting { .. } | SlotState::Heard) => inner.live -= 1,
            Some(SlotState::Closing) | None => {}
        }
    }
}

/// A connection's place among its address's, freed when dropped.
pub struct AddressPlace {
    inner: Arc<Mutex<Inner>>,
    /// The address it counts against; `None` for this machine.
    address: Option<IpAddr>,
}

impl Drop for AddressPlace {
    fn drop(&mut self) {
        if let Some(address) = self.address
            && let Some(counted) = locked(&self.inner).addresses.get_mut(&address)
        {
            counted.open -= 1;
        }
    }
}

/// A connection let in: its two places, held until it ends.
pub struct Admitted {
    slot: Slot,
    _address: AddressPlace,
}

impl Admitted {
    pub fn new(slot: Slot, address: AddressPlace) -> Self {
        Self {
            slot,
            _address: address,
        }
    }

    /// Its first bytes are in ([`Slot::heard`]).
    pub fn heard(&self) {
        self.slot.heard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    /// Sockets to take places with: the accepted ends of `count` local
    /// connections (and the client ends, kept open).
    fn sockets(count: usize) -> Vec<(TcpStream, TcpStream)> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        (0..count)
            .map(|_| {
                let client = TcpStream::connect(address).unwrap();
                (listener.accept().unwrap().0, client)
            })
            .collect()
    }

    #[test]
    fn an_address_opens_so_many_a_minute_in_a_sliding_window() {
        let admission = Admission::new();
        let start = Instant::now();
        let from = ip("203.0.113.1");
        let open = |at| admission.address(from, at);
        // Under and at the limit, each closed at once.
        for n in 0..CONNECTIONS_PER_MINUTE {
            let at = start + Duration::from_millis(n as u64 * 100);
            assert!(open(at).is_some(), "{n}");
        }
        // Over it: refused.
        let full = start + Duration::from_secs(10);
        assert!(open(full).is_none());
        // Another address is not held back.
        assert!(admission.address(ip("203.0.113.2"), full).is_some());
        // The window slides: a minute after the first, one more.
        assert!(open(start + WINDOW).is_some());
        assert!(open(start + WINDOW).is_none());
        assert!(open(start + WINDOW + Duration::from_millis(200)).is_some());
        // An IPv6 address counts by its /64.
        for n in 0..CONNECTIONS_PER_MINUTE {
            let text = if n % 2 == 0 { "2001:db8::1" } else { "2001:db8::ffff:2" };
            assert!(admission.address(ip(text), start).is_some());
        }
        assert!(admission.address(ip("2001:db8::3"), start).is_none());
        assert!(admission.address(ip("2001:db8:0:1::3"), start).is_some());
    }

    #[test]
    fn an_address_holds_so_many_at_once() {
        let admission = Admission::new();
        let now = Instant::now();
        let from = ip("198.51.100.4");
        let held: Vec<AddressPlace> = (0..MAX_CONNECTIONS_PER_ADDRESS)
            .map(|_| admission.address(from, now).unwrap())
            .collect();
        assert!(admission.address(from, now).is_none());
        drop(held);
        assert!(admission.address(from, now).is_some());
        // This machine has no limit of its own.
        let local: Vec<_> = (0..100).map(|_| admission.address(ip("127.0.0.1"), now)).collect();
        assert!(local.iter().all(Option::is_some));
    }

    #[test]
    fn a_full_server_closes_the_longest_waiting_for_a_new_one() {
        const CAPACITY: usize = 6;
        let admission = Admission::with_capacity(CAPACITY);
        let start = Instant::now();
        let sockets = sockets(CAPACITY + 3);
        // Every place taken; all but the second and the fourth heard.
        let mut held: Vec<Slot> = sockets[..CAPACITY]
            .iter()
            .enumerate()
            .map(|(n, (socket, _))| {
                let slot = admission.enter(socket, start + Duration::from_millis(n as u64)).unwrap();
                if n != 1 && n != 3 {
                    slot.heard();
                }
                slot
            })
            .collect();
        // A new one closes the second, which waited longest, then the
        // fourth: their reads end at once.
        let now = start + Duration::from_secs(1);
        for (new, closed) in [(CAPACITY, 1), (CAPACITY + 1, 3)] {
            let slot = admission.enter(&sockets[new].0, now).unwrap();
            slot.heard();
            held.push(slot);
            let mut byte = [0; 1];
            assert_eq!(io::Read::read(&mut &sockets[closed].0, &mut byte).unwrap(), 0);
        }
        assert_eq!(locked(&admission.inner).live, CAPACITY);
        // None waits now: the new one is closed.
        assert!(admission.enter(&sockets[CAPACITY + 2].0, now).is_none());
        // The closed ones' threads end; every place is given back.
        drop(held);
        assert_eq!(admission.slots(), 0);
        assert_eq!(locked(&admission.inner).live, 0);
        assert!(admission.enter(&sockets[0].0, now).is_some());
    }

    use std::io;

    #[test]
    fn a_place_is_freed_by_a_handler_that_panics() {
        let admission = Admission::new();
        let now = Instant::now();
        let sockets = sockets(1);
        let slot = admission.enter(&sockets[0].0, now).unwrap();
        let address = admission.address(ip("192.0.2.1"), now).unwrap();
        let ended = std::thread::spawn(move || {
            let _admitted = Admitted::new(slot, address);
            panic!("the handler fails");
        })
        .join();
        assert!(ended.is_err());
        assert_eq!(admission.slots(), 0);
        assert_eq!(locked(&admission.inner).addresses[&ip("192.0.2.1")].open, 0);
    }

    #[test]
    fn so_many_addresses_are_remembered_at_most() {
        let admission = Admission::new();
        let start = Instant::now();
        let held = admission.address(ip("192.0.2.7"), start).unwrap();
        for n in 0..(MAX_ADDRESSES as u32 * 2) {
            let at = start + Duration::from_millis(u64::from(n));
            let from = IpAddr::from((0x0A00_0000 + n).to_be_bytes());
            assert!(admission.address(from, at).is_some());
            assert!(locked(&admission.inner).addresses.len() <= MAX_ADDRESSES);
        }
        // The one with a connection open is kept; the oldest others went.
        let inner = locked(&admission.inner);
        assert_eq!(inner.addresses[&ip("192.0.2.7")].open, 1);
        assert!(!inner.addresses.contains_key(&ip("10.0.0.0")));
        drop(inner);
        drop(held);
        // A minute later, the old ones go all at once.
        let later = start + Duration::from_millis(MAX_ADDRESSES as u64 * 2) + WINDOW;
        assert!(admission.address(ip("192.0.2.8"), later).is_some());
        assert_eq!(locked(&admission.inner).addresses.len(), 1);
    }

    #[test]
    fn refusals_are_said_once_a_minute_with_their_count() {
        let mut refusals = Refusals::default();
        let start = Instant::now();
        assert_eq!(refusals.refuse(start), Some(1));
        for n in 1..=5 {
            assert_eq!(refusals.refuse(start + Duration::from_secs(n)), None);
        }
        assert_eq!(refusals.refuse(start + WINDOW), Some(6));
        assert_eq!(refusals.refuse(start + WINDOW + Duration::from_secs(1)), None);
    }
}
