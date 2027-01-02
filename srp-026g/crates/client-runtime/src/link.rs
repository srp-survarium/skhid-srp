//! A game's end of its match connection: the reliable-UDP link to the match server. The wire is
//! described in `docs/notes/transport.md` (the section numbers here are its), its bytes are
//! `net-protocol`'s, and the server's end is `udp-transport`.
//!
//! No socket, clock, thread or address: a host hands in the datagrams it read and the time, and sends
//! what [`Link::flush`] gives it. The 0.26g exe is one host (its match client's calls into the engine's
//! transport come here instead), a program of our own is the other.
//!
//! # The data
//!
//! What a full match (16 to 20 players) puts through one link, and what the layout follows from:
//!
//! | What | How much | Where from |
//! |---|---|---|
//! | Datagrams in | 50 to 70 a second (the server gathers a tick's relays for 15 ms); 220 a second is the most seen | §11.1 |
//! | Messages in a datagram | 1 to about 44 (a relay is 11 bytes); 252 at most | §3.2 |
//! | A datagram | 508 bytes at most, 17 of them ACK bytes at its end | §2.1 |
//! | Messages out | an input a tick (50 ms), sent again every 50 ms until it is acked or 500 ms old; a ping's answer; a world's hash: 20 to 60 a second, joined into a datagram or two a frame | §4 |
//! | The largest message in | a split world or the match's options: 255 parts of 501 bytes, 127,755 bytes | §5 |
//! | The largest message out | what fits one datagram, 505 bytes; a world goes up as up to 128 messages of 489 | §4 |
//! | A message waits for its ACK | a round trip, 20 to 300 ms; it goes again after 50 ms or 500 ms by its kind | §4 |
//! | In flight at most | 256 messages (the game's own packet pool); 127 datagrams past the newest acked | §2.5 |
//!
//! Every pass reads forwards over arrays that are there from the start:
//!
//! - **Out**: a message is a slot, a number below 256. Its bytes are a row of 512 in one block of
//!   128 KiB; what a flush looks at (when it goes again, when it ends) are columns of their own, and
//!   which slots wait are two bit sets of four words. Which slots went in which datagram is a row of
//!   four words per sequence number, so an ACK frees its messages with a few word operations and no
//!   search.
//! - **In**: a datagram is parsed in place (`&'msg [u8]` into the host's buffer) and a whole message is
//!   handed on as that slice. Only the parts of a split message are copied, once, to their place in one
//!   of four assemblies of 127,755 bytes.
//! - Nothing is allocated after [`Link::new`]. Every bound is the wire's or the game's own, and what
//!   happens at each is said where it is checked.
//!
//! # What differs from the game's own transport
//!
//! It is written anew, not ported: the class of networking in `PLAN-RUST-ENGINE.md` is "free". What a
//! server can see is kept (the table's lifetimes and resend times, the window of 127, the keep-alive,
//! the timeout, how a link is left); what it takes from the server is the same to the message (the
//! generated test compares it with the model of the game's own reader). On purpose otherwise:
//!
//! - messages go out in the order they were sent, not the largest first;
//! - an ACK of any copy still counts, not of the last eight only;
//! - how many ACK bytes go is what the server has not been told yet (the server's ACKs say which of
//!   our datagrams, and so which of our ACKs, it has), not the game's estimate;
//! - datagrams are paced as the server paces its own (48 at once, then one a millisecond): the game's
//!   transport sends up to 127 in one go, and one of them that comes late enough is then taken for a
//!   new one.

mod inbox;
mod mail;
mod outbox;
pub mod ring;
#[cfg(test)]
mod tests;

use inbox::{Inbox, Part, Taken};
use net_protocol::ack::{self, TailLen};
use net_protocol::table::{Direction, Lifetime, Table};
use net_protocol::wire::{self, Delivery, Fragment, Message, MessageBuffer, low_level};
use outbox::Outbox;

pub use mail::{Letter, Mail};
pub use outbox::{SLOTS, Slot};

/// The most bytes of a datagram (§1 row 18).
pub const MAX_DATAGRAM: usize = wire::MAX_DATAGRAM;
/// The most bytes of one message out, its id and its payload: what a datagram holds after its header.
pub const MAX_MESSAGE: usize = MAX_DATAGRAM - wire::HEADER;
/// How far the next datagram may be past the newest acked one (§2.5): the server's window.
const SEND_WINDOW: u8 = 127;
/// The most ACK bits a datagram carries after its newest: 17 tail bytes (§2.2).
const MAX_DEPTH: u8 = 125;
/// The most datagrams sent at once, and one more for each millisecond since: the server's own pace
/// (§11). A datagram that comes 129 or more numbers late is taken for a new one by its reader (§2.3
/// step 6), so no more than 127 may go in the time a datagram can be late: 48 and one a millisecond
/// keep that for 80 ms. A frame's few datagrams never wait; a world's 128 chunks go over five frames.
const BURST: u32 = 48;

/// A time of the host's clock in milliseconds, as the game counts it. It wraps; two times are compared
/// only when less than 24 days apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Millis(u32);

impl Millis {
    pub const fn new(ms: u32) -> Self {
        Self(ms)
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    /// The time `ms` later.
    pub const fn after(self, ms: u32) -> Self {
        Self(self.0.wrapping_add(ms))
    }

    /// Whether this time is `deadline` or later.
    pub const fn reached(self, deadline: Self) -> bool {
        self.0.wrapping_sub(deadline.0) < 1 << 31
    }
}

/// A datagram's sequence number, or a unique message's: one byte that wraps, compared in a half range
/// of 128 (§1 row 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seq(u8);

impl Seq {
    /// What both ends start from: the number before the first (§2.4).
    const BEFORE_FIRST: Self = Self(0xFF);

    pub const fn new(byte: u8) -> Self {
        Self(byte)
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }

    /// The number `back` before this one.
    const fn back(self, back: u8) -> Self {
        Self(self.0.wrapping_sub(back))
    }

    /// How far this one is past `other`, modulo 256.
    const fn past(self, other: Self) -> u8 {
        self.0.wrapping_sub(other.0)
    }

    /// 1 to 127 past `other`.
    const fn is_newer_than(self, other: Self) -> bool {
        let past = self.past(other);
        past != 0 && past < 128
    }
}

/// The server's UDP ports a link may send to: one before the server names its range (0xE3), then any
/// of the range (§7). srp's servers name one port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ports {
    first: u16,
    last: u16,
}

impl Ports {
    pub const fn one(port: u16) -> Self {
        Self {
            first: port,
            last: port,
        }
    }

    /// `first..=last`; the other way round is the one port `first`.
    pub const fn range(first: u16, last: u16) -> Self {
        Self {
            first,
            last: if last < first { first } else { last },
        }
    }

    pub const fn contains(self, port: u16) -> bool {
        self.first <= port && port <= self.last
    }

    pub const fn first(self) -> u16 {
        self.first
    }

    pub const fn last(self) -> u16 {
        self.last
    }

    /// One of them, by `random`.
    const fn pick(self, random: u32) -> u16 {
        let count = (self.last - self.first) as u32 + 1;
        self.first + (random % count) as u16
    }
}

/// Where a message goes: any port of the link's, or one the game names (a port probe, 0xD9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Any,
    Port(u16),
}

/// How long a message is kept and how soon it goes again: its id's row of the table (§4), or what the
/// game wrote into its packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub life: Life,
    /// Milliseconds until an unacked copy goes again.
    pub resend_ms: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Life {
    /// Sent once and forgotten.
    Once,
    /// Sent again until acked or until this many milliseconds after its first send, then dropped.
    For(u32),
    /// Sent again until acked.
    Forever,
}

impl Policy {
    /// The table's row for a message a game sends; `None` for an id no game sends.
    pub fn of(id: u8) -> Option<Self> {
        let info = Table::Match.info(Direction::ToServer, id)?;
        Some(Self {
            life: match info.lifetime {
                Lifetime::Once => Life::Once,
                Lifetime::For(time) => Life::For(time.as_millis() as u32),
                Lifetime::Forever => Life::Forever,
            },
            resend_ms: info.resend.as_millis() as u16,
        })
    }
}

/// A message to send: `id`, then its payload, as they go on the wire.
#[derive(Clone, Copy, Debug)]
pub struct Outgoing<'a> {
    /// The id and the payload, at most [`MAX_MESSAGE`] bytes, at least the id.
    pub bytes: &'a [u8],
    pub policy: Policy,
    pub route: Route,
    /// Whether it may share a datagram with others. One that may not has a length its id's row does
    /// not say (a world's chunk under 0xE0), which a reader finds only when it is alone.
    pub joins: bool,
}

/// Why a link is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// It was never opened.
    Never,
    /// Nothing came from the server for the timeout.
    Timeout,
    /// 256 messages wait for their ACK: the server takes nothing.
    Lost,
    /// The game left, and the server confirmed or was given up on.
    Left,
    /// The server said it closes the link, and the wait after our confirm is over.
    ByServer,
    /// The server closed it at once (0xFD).
    Kicked,
}

/// The server's first message to a game: its ports, which is also its yes to the connection.
pub const GREETING: u8 = 0xE3;

/// Where a link is in its life. The game's own numbers for these are 3, 0 (the first two), 1 and 2
/// (§6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Closed(Closed),
    /// Connected, and waiting for the server's [`GREETING`]: the game is handed nothing before it
    /// (the game's own client hands its messages on only from then, 0x385D50).
    Greeting,
    Open,
    /// The game left: 0xFA goes every idle time until the server's 0xFB.
    Leaving,
    /// The server leaves (its 0xFA came at `since`): 0xFB goes every idle time, for half a second.
    Confirming { since: Millis },
}

/// What happens to a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Connect,
    Greeted,
    Leave,
    /// The send window is shut when the game leaves: no 0xFA can go.
    LeaveUnsendable,
    ServerLeaves(Millis),
    ServerConfirms,
    Kick,
    Silence,
    Unacked,
    ConfirmOver,
}

impl State {
    /// The one transition function: every (state, event) has its answer here.
    const fn after(self, event: Event) -> Self {
        match (self, event) {
            (_, Event::Connect) => State::Greeting,
            (State::Closed(why), _) => State::Closed(why),
            (_, Event::Kick) => State::Closed(Closed::Kicked),
            (State::Greeting, Event::Greeted) => State::Open,
            (State::Greeting | State::Open, Event::Leave) => State::Leaving,
            (State::Greeting | State::Open, Event::LeaveUnsendable) => State::Closed(Closed::Left),
            (State::Greeting | State::Open, Event::ServerLeaves(since)) => State::Confirming { since },
            (State::Greeting | State::Open, Event::Silence) => State::Closed(Closed::Timeout),
            (State::Greeting | State::Open, Event::Unacked) => State::Closed(Closed::Lost),
            (State::Greeting, Event::ServerConfirms | Event::ConfirmOver) => State::Greeting,
            (State::Open, Event::ServerConfirms | Event::ConfirmOver | Event::Greeted) => State::Open,
            (State::Leaving, Event::ServerConfirms) => State::Closed(Closed::Left),
            // A server that does not confirm is given up after the timeout.
            (State::Leaving, Event::Unacked | Event::Silence) => State::Closed(Closed::Left),
            // A game that left stays leaving whatever else comes (the game's own 0x3FDD1F logs it).
            (State::Leaving, _) => State::Leaving,
            (State::Confirming { .. }, Event::ConfirmOver) => State::Closed(Closed::ByServer),
            (State::Confirming { .. }, Event::Unacked) => State::Closed(Closed::ByServer),
            (State::Confirming { since }, _) => State::Confirming { since },
        }
    }
}

/// The link's times, the game's own (§6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// A keep-alive goes when nothing was sent for this long: 100 ms.
    pub idle_ms: u32,
    /// The link closes when nothing came for this long: 5 s (two minutes under a debugger).
    pub timeout_ms: u32,
    /// How long a confirmed leave of the server's is waited out: 500 ms.
    pub confirm_ms: u32,
}

impl Config {
    pub const MATCH: Self = Self {
        idle_ms: 100,
        timeout_ms: 5000,
        confirm_ms: 500,
    };
}

/// Why a message was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The link is not open: the message is dropped, as the game's own transport does.
    NotOpen,
    /// No id, or more than [`MAX_MESSAGE`] bytes.
    Size(usize),
    /// All 256 slots are taken. The game's packet pool has as many, so a game cannot get here.
    Full,
}

/// What a link asks of its host while it works.
pub trait Host {
    /// A datagram to send to the server's `port`.
    fn datagram(&mut self, port: u16, bytes: &[u8]);
    /// The server's greeting came: the connection stands. The greeting itself is delivered next.
    fn greeted(&mut self);
    /// A message came before the greeting and was dropped ("connection forbidden", 0x385E32).
    fn refused(&mut self, id: u8);
    /// A message for the game: its id and its payload, whole. The slice is gone after the call.
    fn deliver(&mut self, id: u8, payload: &[u8]);
    /// A slot is free again: its message was acked, ended or went its one time.
    fn released(&mut self, slot: Slot);
}

/// What a datagram was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Received {
    Taken,
    /// The link is closed.
    NotOpen,
    /// Not a datagram of this wire (§3.1); nothing of it is used and it is not acked.
    Malformed(wire::ParseError),
    /// The same sequence number as the newest, or one already taken.
    Duplicate,
    /// It acks a datagram that was not sent yet (§2.3 step 3).
    FromAhead,
}

/// Counts of what should not happen with a correct server, for the host's log. Of one connection:
/// they start at its connect and stay after its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    pub malformed: u32,
    pub from_ahead: u32,
    /// An ACK older than the window can place, or one that takes back an earlier ACK (§2.4).
    pub acks_refused: u32,
    /// A split message dropped unfinished: 128 newer ones came, or all assemblies were taken.
    pub assemblies_dropped: u32,
    /// A part that does not fit its message (a second first part, an index past the count).
    pub parts_refused: u32,
    /// 0xFE, which the game's own table has no entry for.
    pub forbidden: u32,
    /// Messages that came before the greeting.
    pub refused: u32,
}

/// One match connection. Some 660 KiB, all reserved by [`Link::new`]; a host makes one and keeps it.
pub struct Link {
    core: Core,
    /// Where a datagram's messages are found while it is read.
    parsed: MessageBuffer,
    /// The datagram being built.
    datagram: [u8; MAX_DATAGRAM],
}

/// Everything of a link but the scratch of one call.
struct Core {
    config: Config,
    state: State,
    ports: Ports,
    /// For the choice among several ports: xorshift, seeded at the connect.
    random: u32,
    /// The size of the player mask in 0xED and 0xEE, which the game sets from the roster (§4).
    mask_bytes: u8,
    last_received: Option<Millis>,
    last_sent: Option<Millis>,
    /// A low-level id to send before anything else: the confirm of the server's leave.
    urgent: Option<u8>,
    /// How many datagrams may go now ([`BURST`]), and when that was counted.
    allowance: u32,
    allowed_at: Option<Millis>,
    inbox: Inbox,
    outbox: Outbox,
    faults: Faults,
}

impl Link {
    pub fn new(config: Config) -> Self {
        Self {
            core: Core {
                config,
                state: State::Closed(Closed::Never),
                ports: Ports::one(0),
                random: 1,
                mask_bytes: 0,
                last_received: None,
                last_sent: None,
                urgent: None,
                allowance: BURST,
                allowed_at: None,
                inbox: Inbox::new(),
                outbox: Outbox::new(),
                faults: Faults::default(),
            },
            parsed: MessageBuffer::new(),
            datagram: [0; MAX_DATAGRAM],
        }
    }

    pub fn state(&self) -> State {
        self.core.state
    }

    /// Connected: greeted or waiting for the greeting. A game may send.
    pub fn is_connected(&self) -> bool {
        matches!(self.core.state, State::Greeting | State::Open)
    }

    pub fn ports(&self) -> Ports {
        self.core.ports
    }

    pub fn last_received(&self) -> Option<Millis> {
        self.core.last_received
    }

    pub fn faults(&self) -> Faults {
        self.core.faults
    }

    /// Messages waiting to go or for their ACK.
    pub fn backlog(&self) -> usize {
        self.core.outbox.used()
    }

    /// Opens the link to the server's `port` (the game's `connect`, 0x3FCC40): everything starts over,
    /// the time of the last datagram is now. A link still open or leaving is dropped for the new one.
    /// `seed` is any number of the host's (it only chooses among several ports).
    pub fn connect(&mut self, now: Millis, port: u16, seed: u32, host: &mut impl Host) {
        let core = &mut self.core;
        core.reset(host);
        core.state = core.state.after(Event::Connect);
        core.ports = Ports::one(port);
        core.random = seed | 1;
        core.last_received = Some(now);
        core.faults = Faults::default();
    }

    /// The server named its ports (0xE3): datagrams from any of them are the server's, and a message
    /// goes to any of them.
    pub fn set_ports(&mut self, ports: Ports) {
        self.core.ports = ports;
    }

    /// The roster's size is known: how many bytes the player mask of 0xED and 0xEE has.
    pub fn set_mask_bytes(&mut self, bytes: u8) {
        self.core.mask_bytes = bytes;
    }

    /// Queues a message. It goes at the next [`Link::flush`].
    pub fn send(&mut self, message: Outgoing<'_>) -> Result<Slot, SendError> {
        if !self.is_connected() {
            return Err(SendError::NotOpen);
        }
        if message.bytes.is_empty() || message.bytes.len() > MAX_MESSAGE {
            return Err(SendError::Size(message.bytes.len()));
        }
        self.core.outbox.push(message).ok_or(SendError::Full)
    }

    /// The game leaves (its `disconnect`, 0x3FE000): what waits is dropped, and 0xFA goes at the next
    /// send and then at the idle pace until the server confirms or nothing came from it for the
    /// timeout. With the send window shut nothing can go, and the link closes at once.
    pub fn leave(&mut self, host: &mut impl Host) {
        if !self.is_connected() {
            return;
        }
        let core = &mut self.core;
        let event = if core.outbox.window_open() {
            Event::Leave
        } else {
            Event::LeaveUnsendable
        };
        core.outbox.clear(host);
        core.turn(event, host);
        if core.state == State::Leaving {
            core.urgent = Some(low_level::INITIATE_DISCONNECTION);
        }
    }

    /// Drops the connection where it stands, without a word to the server: every slot is given back
    /// and the link is closed as left. For a host whose game connects anew over it.
    pub fn abandon(&mut self, host: &mut impl Host) {
        if !matches!(self.core.state, State::Closed(_)) {
            self.core.state = State::Closed(Closed::Left);
            self.core.reset(host);
        }
    }

    /// Takes a datagram that came from the server (the game's `process_incoming_packet`, 0x3F3BB0).
    /// Its messages go to `host.deliver` before this returns, in the datagram's order.
    pub fn receive(&mut self, now: Millis, datagram: &[u8], host: &mut impl Host) -> Received {
        let core = &mut self.core;
        if let State::Closed(_) = core.state {
            return Received::NotOpen;
        }
        // Step 1: before anything is read, so a server that only sends rubbish is not timed out.
        core.last_received = Some(now);
        let mask = usize::from(core.mask_bytes);
        let parsed = wire::parse_into(Table::Match, Direction::ToClient, datagram, mask, &mut self.parsed);
        match parsed {
            Ok(parsed) => core.take(now, &parsed, host),
            Err(error) => {
                core.faults.malformed += 1;
                Received::Malformed(error)
            }
        }
    }

    /// Sends what is due (the game's `send_queued_packets`, 0x3FBF70): new messages, unacked ones
    /// whose time has come, the leave's low-level ids, and a keep-alive when nothing else went for the
    /// idle time. The game calls it when it queued a message, and every 100 ms when not (0x27CF2E): an ACK
    /// goes no sooner.
    pub fn flush(&mut self, now: Millis, host: &mut impl Host) {
        self.core.flush(now, &mut self.datagram, host);
    }
}

impl Core {
    fn turn(&mut self, event: Event, host: &mut impl Host) {
        self.state = self.state.after(event);
        if let State::Closed(_) = self.state {
            self.reset(host);
        }
    }

    /// What `instant_disconnect` (0x3FDF30) does: every number back to its start, nothing waiting.
    fn reset(&mut self, host: &mut impl Host) {
        self.outbox.clear(host);
        self.outbox.restart();
        self.inbox.restart();
        self.urgent = None;
        self.allowance = BURST;
        self.allowed_at = None;
        self.last_received = None;
        self.last_sent = None;
        self.mask_bytes = 0;
    }

    /// Steps 3 to 7 of §2.3 for a datagram that parsed.
    fn take(&mut self, now: Millis, parsed: &wire::Datagram<'_, '_>, host: &mut impl Host) -> Received {
        let (seq, echo) = (Seq(parsed.seq), Seq(parsed.rseq));
        // Step 3.
        if seq == self.inbox.received.newest() {
            return Received::Duplicate;
        }
        if echo.is_newer_than(self.outbox.last_sent()) {
            self.faults.from_ahead += 1;
            return Received::FromAhead;
        }
        // Step 5.
        if !self.outbox.acknowledge(echo, parsed.acks.bits, parsed.acks.count, host) {
            self.faults.acks_refused += 1;
        }
        // Step 6.
        if self.inbox.received.contains(seq) {
            return Received::Duplicate;
        }
        self.inbox.received.record(seq);
        // Step 7.
        for message in parsed.messages() {
            match (self.state, message) {
                (State::Closed(_), _) => break,
                (_, Message::LowLevel { id, .. }) => self.low_level(now, id, host),
                (_, Message::Application { id, delivery, payload, .. }) => match delivery {
                    Delivery::Plain => self.hand(id, payload, host),
                    Delivery::Unique { sequence, fragment } => self.unique(Seq(sequence), id, fragment, payload, host),
                    // No id of a match is ordered, and the parser reads by the match's table.
                    Delivery::Ordered { .. } => self.faults.malformed += 1,
                },
            }
        }
        Received::Taken
    }

    /// A low-level id (the game's 0x3FDCF0).
    fn low_level(&mut self, now: Millis, id: u8, host: &mut impl Host) {
        let event = match id {
            low_level::INITIATE_DISCONNECTION => Event::ServerLeaves(now),
            low_level::CONFIRM_DISCONNECTION => Event::ServerConfirms,
            low_level::INSTANT_DISCONNECT => Event::Kick,
            low_level::CONTINUOUS_FLOW => return,
            _ => {
                self.faults.forbidden += 1;
                return;
            }
        };
        let was_connected = matches!(self.state, State::Greeting | State::Open);
        self.turn(event, host);
        if was_connected && matches!(self.state, State::Confirming { .. }) {
            self.urgent = Some(low_level::CONFIRM_DISCONNECTION);
        }
    }

    /// Hands a whole message to the game, by where the link is: nothing before the greeting but the
    /// greeting, and nothing to a game that left (its `disconnect` takes its callbacks away, 0x3861D0).
    fn hand(&mut self, id: u8, payload: &[u8], host: &mut impl Host) {
        match self.state {
            State::Greeting if id == GREETING => {
                self.state = self.state.after(Event::Greeted);
                host.greeted();
                host.deliver(id, payload);
            }
            State::Greeting => {
                self.faults.refused += 1;
                host.refused(id);
            }
            State::Open | State::Confirming { .. } => host.deliver(id, payload),
            State::Leaving | State::Closed(_) => {}
        }
    }

    /// A message of a unique id, whole or a part (the game's 0x3F4720 and 0x3F4DA0).
    fn unique(&mut self, unique: Seq, id: u8, fragment: Fragment, payload: &[u8], host: &mut impl Host) {
        let part = match fragment {
            Fragment::Whole => {
                if !self.inbox.unique.contains(unique) {
                    self.inbox.unique.record(unique);
                    self.hand(id, payload, host);
                }
                return;
            }
            Fragment::First { count } => Part::First { count },
            Fragment::Following { index } => Part::Following { index },
        };
        // The state is read before the part is taken: the whole message borrows the inbox.
        let state = self.state;
        match self.inbox.part(unique, id, part, payload) {
            Taken::Waiting => {}
            Taken::Whole(whole) => match state {
                // The greeting is never split: a split message before it is refused like any other.
                State::Greeting => {
                    self.faults.refused += 1;
                    host.refused(id);
                }
                State::Open | State::Confirming { .. } => host.deliver(id, whole),
                State::Leaving | State::Closed(_) => {}
            },
            Taken::Refused => self.faults.parts_refused += 1,
        }
        self.faults.assemblies_dropped += self.inbox.take_dropped();
    }

    fn flush(&mut self, now: Millis, datagram: &mut [u8; MAX_DATAGRAM], host: &mut impl Host) {
        let idle = self.last_sent.is_none_or(|sent| now.reached(sent.after(self.config.idle_ms)));
        let mut low = self.urgent.take();
        match self.state {
            State::Closed(_) => return,
            State::Greeting | State::Open => {
                let silent = self.last_received.is_some_and(|at| now.reached(at.after(self.config.timeout_ms)));
                if silent {
                    return self.turn(Event::Silence, host);
                }
            }
            State::Leaving => {
                let silent = self.last_received.is_some_and(|at| now.reached(at.after(self.config.timeout_ms)));
                if silent {
                    return self.turn(Event::Silence, host);
                }
                if idle && low.is_none() {
                    low = Some(low_level::INITIATE_DISCONNECTION);
                }
            }
            State::Confirming { since } => {
                if now.reached(since.after(self.config.confirm_ms)) {
                    return self.turn(Event::ConfirmOver, host);
                }
                if idle && low.is_none() {
                    low = Some(low_level::CONFIRM_DISCONNECTION);
                }
            }
        }
        // Every slot is taken: the game's next packet would be one more than its pool has.
        if self.outbox.is_full() {
            return self.turn(Event::Unacked, host);
        }
        // Most frames of a match: no message is held, none is owed, the last datagram is young.
        let owed = low.is_some() || idle;
        if self.outbox.nothing_held() && !owed {
            return;
        }
        self.outbox.expire(now, host);
        self.outbox.requeue_due(now);
        // What is held waits for its ACK or its time, and nothing goes.
        if self.outbox.nothing_queued() && !owed {
            return;
        }
        let earned = self.allowed_at.map_or(BURST, |at| now.get().wrapping_sub(at.get()));
        self.allowance = self.allowance.saturating_add(earned).min(BURST);
        self.allowed_at = Some(now);

        let mut sent = false;
        // Whether a datagram of this flush carried every ACK the server has not been told.
        let mut told = false;
        let newest = self.inbox.received.newest();
        let bits = self.inbox.received.bits();
        while self.outbox.window_open() && self.allowance != 0 && (low.is_some() || !self.outbox.nothing_queued()) {
            let depth = self.outbox.ack_depth(newest, bits);
            let wanted = ack::tail_for_depth(usize::from(depth.back));
            let mut body = Body::new(datagram);
            let route = if let Some(id) = low.take() {
                body.push(&[id]);
                Route::Any
            } else {
                match self.outbox.pack(now, &mut body, wanted, host) {
                    Some(route) => route,
                    None => break,
                }
            };
            let (messages, used) = (body.messages, body.used);
            let tail = wanted.min(MAX_DATAGRAM - used);
            let all = tail == wanted && depth.all;
            told |= all;
            let port = match route {
                Route::Port(port) => port,
                Route::Any => self.ports.pick(self.next_random()),
            };
            self.seal(datagram, used, tail, messages > 1, all);
            host.datagram(port, &datagram[..used + tail]);
            self.allowance -= 1;
            sent = true;
        }
        // A keep-alive: after the idle time, or at once when no datagram had room for the ACKs.
        if ((!sent && idle) || (sent && !told)) && self.outbox.window_open() && self.allowance != 0 {
            let depth = self.outbox.ack_depth(newest, bits);
            let tail = ack::tail_for_depth(usize::from(depth.back));
            datagram[wire::HEADER] = low_level::CONTINUOUS_FLOW;
            let used = wire::HEADER + 1;
            let port = self.ports.pick(self.next_random());
            self.seal(datagram, used, tail, false, depth.all);
            host.datagram(port, &datagram[..used + tail]);
            self.allowance -= 1;
            sent = true;
        }
        if sent {
            self.last_sent = Some(now);
        }
    }

    /// Gives the datagram its number, the newest of the server's and the ACK bytes (§2.1).
    fn seal(&mut self, datagram: &mut [u8; MAX_DATAGRAM], used: usize, tail: usize, multi: bool, full: bool) {
        let newest = self.inbox.received.newest();
        let seq = self.outbox.stamp(newest, full);
        let length = TailLen::new(tail).expect("a tail of at most 17 bytes");
        let encoded = ack::encode(self.inbox.received.bits() | 1 << 127, length, multi);
        datagram[0] = seq.get();
        datagram[1] = newest.get();
        datagram[2] = encoded.header();
        datagram[used..used + tail].copy_from_slice(encoded.tail());
    }

    fn next_random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }
}

/// The message area of the datagram being built.
pub(crate) struct Body<'a> {
    bytes: &'a mut [u8; MAX_DATAGRAM],
    /// Bytes used, the three of the header among them.
    used: usize,
    messages: usize,
}

impl<'a> Body<'a> {
    fn new(bytes: &'a mut [u8; MAX_DATAGRAM]) -> Self {
        Self { bytes, used: wire::HEADER, messages: 0 }
    }

    pub(crate) fn room(&self) -> usize {
        MAX_DATAGRAM - self.used
    }

    pub(crate) fn push(&mut self, message: &[u8]) {
        self.bytes[self.used..self.used + message.len()].copy_from_slice(message);
        self.used += message.len();
        self.messages += 1;
    }
}
