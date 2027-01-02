//! What a link sends: the messages in their slots, the order they go in, and what the server has acked.
//!
//! A flush reads `again_at` and `end` of the slots that wait (a bit set says which), a pack reads the
//! queue's links and each message's row, an ACK reads one row of `carried` for each datagram it names.
//! The rows of bytes are the cold part and lie apart.

use super::{Body, Host, Life, MAX_DEPTH, Millis, Outgoing, Route, SEND_WINDOW, Seq};
use alloc::boxed::Box;
use alloc::vec;

/// How many messages a link holds, waiting to go or for their ACK: the game's packet pool has 256
/// packets and each message out is one of them until it is acked or ends.
pub const SLOTS: usize = 256;
/// A message's row: its id and payload, 505 bytes at most, to a multiple of a cache line.
const ROW: usize = 512;
/// The most messages of one datagram (§3.2).
const MAX_JOINED: usize = 252;

/// A message's place in the link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot(u8);

impl Slot {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A set of slots, or of sequence numbers: a bit each. Words of 32 bits: the game is a 32-bit
/// program, where a bit of a 64-bit word is set by a dozen instructions and of a 32-bit one by two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Set([u32; 8]);

impl Set {
    const NONE: Self = Self([0; 8]);

    fn insert(&mut self, at: u8) {
        self.0[usize::from(at >> 5)] |= 1 << (at & 31);
    }

    fn remove(&mut self, at: u8) {
        self.0[usize::from(at >> 5)] &= !(1 << (at & 31));
    }

    fn contains(&self, at: u8) -> bool {
        self.0[usize::from(at >> 5)] >> (at & 31) & 1 != 0
    }

    fn and(self, other: Self) -> Self {
        Self(core::array::from_fn(|word| self.0[word] & other.0[word]))
    }

    fn or(self, other: Self) -> Self {
        Self(core::array::from_fn(|word| self.0[word] | other.0[word]))
    }

    /// The lowest one that is not in the set.
    fn first_absent(&self) -> Option<u8> {
        self.0.iter().enumerate().find_map(|(word, bits)| {
            (*bits != u32::MAX).then(|| (word as u8) << 5 | bits.trailing_ones() as u8)
        })
    }

    /// Every one in the set, the lowest first.
    fn each(self) -> impl Iterator<Item = u8> {
        self.0.into_iter().enumerate().flat_map(|(word, mut bits)| {
            core::iter::from_fn(move || {
                (bits != 0).then(|| {
                    let bit = bits.trailing_zeros() as u8;
                    bits &= bits - 1;
                    (word as u8) << 5 | bit
                })
            })
        })
    }
}

/// When a message that waits for its ACK is given up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Never,
    /// This long after its first send, which has not happened yet.
    AfterFirstSend(u32),
    At(Millis),
}

/// The slots in the order they go: a list through two columns, so a message acked while it waits to go
/// again leaves from the middle.
struct Queue {
    next: [u8; SLOTS],
    prev: [u8; SLOTS],
    /// The first and the last.
    ends: Option<(u8, u8)>,
}

impl Queue {
    const fn new() -> Self {
        Self {
            next: [0; SLOTS],
            prev: [0; SLOTS],
            ends: None,
        }
    }

    fn front(&self) -> Option<u8> {
        self.ends.map(|(first, _)| first)
    }

    /// The one after `slot`, which is in the queue.
    fn after(&self, slot: u8) -> Option<u8> {
        let (_, last) = self.ends?;
        (slot != last).then(|| self.next[usize::from(slot)])
    }

    fn push_back(&mut self, slot: u8) {
        self.ends = Some(match self.ends {
            None => (slot, slot),
            Some((first, last)) => {
                self.next[usize::from(last)] = slot;
                self.prev[usize::from(slot)] = last;
                (first, slot)
            }
        });
    }

    /// Takes out `slot`, which is in the queue.
    fn remove(&mut self, slot: u8) {
        let Some((first, last)) = self.ends else {
            return;
        };
        let (before, after) = (self.prev[usize::from(slot)], self.next[usize::from(slot)]);
        self.ends = match (slot == first, slot == last) {
            (true, true) => None,
            (true, false) => Some((after, last)),
            (false, true) => Some((first, before)),
            (false, false) => {
                self.next[usize::from(before)] = after;
                self.prev[usize::from(after)] = before;
                Some((first, last))
            }
        };
    }
}

/// How far back a datagram's ACKs have to reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Depth {
    /// Sequence numbers before the newest, 125 at most.
    pub(super) back: u8,
    /// Whether that is all the server lacks (false: more than a datagram can name).
    pub(super) all: bool,
}

pub(super) struct Outbox {
    /// `SLOTS` rows of `ROW` bytes: each message's id and payload.
    bytes: Box<[u8]>,
    len: [u16; SLOTS],
    /// When a slot that waits for its ACK goes again.
    again_at: [Millis; SLOTS],
    end: [End; SLOTS],
    resend_ms: [u16; SLOTS],
    route: [Route; SLOTS],
    /// How many datagrams had gone when the slot was filled: an ACK of an earlier one is not of it.
    born: [u32; SLOTS],
    /// The slots that go once and are not kept.
    once: Set,
    /// The slots that may share a datagram.
    joins: Set,
    /// The slots in the queue.
    queued: Set,
    /// The slots sent and waiting for their ACK.
    waiting: Set,
    queue: Queue,

    /// By a datagram's sequence number: which slots went in the last datagram of that number,
    carried: [Set; 256],
    /// how many datagrams had gone before it,
    sent_tick: [u32; 256],
    /// and the server's newest sequence number it named.
    told: [Seq; 256],
    /// The numbers whose datagram carried every ACK the server had not been told.
    told_all: Set,
    /// The slots of the datagram being packed.
    packing: Set,

    /// The last number sent, and the newest the server has acked (the game's L and A, §2.4).
    last_sent: Seq,
    newest_acked: Seq,
    /// Which of the 127 before the newest acked are acked too; bit 127 is the newest.
    acked_bits: u128,
    /// Datagrams sent.
    ticks: u32,
    /// The server knows what we have of its datagrams up to this one: an ACK of ours that named it
    /// and all before it was acked.
    floor: Option<Seq>,
}

impl Outbox {
    pub(super) fn new() -> Self {
        Self {
            bytes: vec![0; SLOTS * ROW].into_boxed_slice(),
            len: [0; SLOTS],
            again_at: [Millis::new(0); SLOTS],
            end: [End::Never; SLOTS],
            resend_ms: [0; SLOTS],
            route: [Route::Any; SLOTS],
            born: [0; SLOTS],
            once: Set::NONE,
            joins: Set::NONE,
            queued: Set::NONE,
            waiting: Set::NONE,
            queue: Queue::new(),
            carried: [Set::NONE; 256],
            sent_tick: [0; 256],
            told: [Seq::BEFORE_FIRST; 256],
            told_all: Set::NONE,
            packing: Set::NONE,
            last_sent: Seq::BEFORE_FIRST,
            newest_acked: Seq::BEFORE_FIRST,
            acked_bits: 0,
            ticks: 0,
            floor: None,
        }
    }

    /// Every number back to its start (a new connection). The slots are empty already.
    pub(super) fn restart(&mut self) {
        self.carried = [Set::NONE; 256];
        self.told_all = Set::NONE;
        self.packing = Set::NONE;
        self.last_sent = Seq::BEFORE_FIRST;
        self.newest_acked = Seq::BEFORE_FIRST;
        self.acked_bits = 0;
        self.ticks = 0;
        self.floor = None;
    }

    pub(super) fn last_sent(&self) -> Seq {
        self.last_sent
    }

    /// The slots taken: they wait to go or for their ACK.
    fn held(&self) -> Set {
        self.queued.or(self.waiting)
    }

    /// How many slots are taken.
    pub(super) fn used(&self) -> usize {
        self.held().each().count()
    }

    /// Whether every slot is taken.
    pub(super) fn is_full(&self) -> bool {
        self.held().first_absent().is_none()
    }

    /// Whether no message waits to go.
    pub(super) fn nothing_queued(&self) -> bool {
        self.queue.front().is_none()
    }

    /// Whether no slot is taken.
    pub(super) fn nothing_held(&self) -> bool {
        self.nothing_queued() && self.waiting == Set::NONE
    }

    /// Whether the next datagram's number is one the server still takes: 1 to 127 past the newest it
    /// acked (§2.5).
    pub(super) fn window_open(&self) -> bool {
        (1..=SEND_WINDOW).contains(&self.last_sent.next().past(self.newest_acked))
    }

    fn row(&self, slot: u8) -> &[u8] {
        let start = usize::from(slot) * ROW;
        &self.bytes[start..start + usize::from(self.len[usize::from(slot)])]
    }

    /// Puts a message at the end of the queue. `None`: every slot is taken.
    pub(super) fn push(&mut self, message: Outgoing<'_>) -> Option<Slot> {
        let slot = self.held().first_absent()?;
        let at = usize::from(slot);
        self.bytes[at * ROW..at * ROW + message.bytes.len()].copy_from_slice(message.bytes);
        self.len[at] = message.bytes.len() as u16;
        self.resend_ms[at] = message.policy.resend_ms;
        self.route[at] = message.route;
        self.born[at] = self.ticks;
        self.once.remove(slot);
        self.end[at] = match message.policy.life {
            Life::Once => {
                self.once.insert(slot);
                End::Never
            }
            Life::For(ms) => End::AfterFirstSend(ms),
            Life::Forever => End::Never,
        };
        if message.joins {
            self.joins.insert(slot);
        } else {
            self.joins.remove(slot);
        }
        self.queued.insert(slot);
        self.queue.push_back(slot);
        Some(Slot(slot))
    }

    fn release(&mut self, slot: u8, host: &mut impl Host) {
        if self.queued.contains(slot) {
            self.queue.remove(slot);
            self.queued.remove(slot);
        }
        self.waiting.remove(slot);
        host.released(Slot(slot));
    }

    /// Drops every message.
    pub(super) fn clear(&mut self, host: &mut impl Host) {
        for slot in self.held().each() {
            host.released(Slot(slot));
        }
        self.queued = Set::NONE;
        self.waiting = Set::NONE;
        self.queue = Queue::new();
    }

    /// Drops the messages whose time is over (the game's 0x3FE470): silently, the link stays.
    pub(super) fn expire(&mut self, now: Millis, host: &mut impl Host) {
        for slot in self.held().each() {
            if let End::At(end) = self.end[usize::from(slot)]
                && now.reached(end)
            {
                self.release(slot, host);
            }
        }
    }

    /// Queues again the unacked messages whose resend time has come (the game's 0x3FE520).
    pub(super) fn requeue_due(&mut self, now: Millis) {
        for slot in self.waiting.each() {
            if now.reached(self.again_at[usize::from(slot)]) {
                self.waiting.remove(slot);
                self.queued.insert(slot);
                self.queue.push_back(slot);
            }
        }
    }

    /// Fills a datagram from the front of the queue: the first message, and the ones after it while
    /// they may be joined, go the same way and leave room for `tail` ACK bytes. `None`: nothing waits.
    pub(super) fn pack(
        &mut self,
        now: Millis,
        body: &mut Body<'_>,
        tail: usize,
        host: &mut impl Host,
    ) -> Option<Route> {
        let first = self.queue.front()?;
        let route = self.route[usize::from(first)];
        let mut cursor = Some(first);
        let mut count = 0;
        while let Some(slot) = cursor {
            let at = usize::from(slot);
            if count != 0 {
                let fits = usize::from(self.len[at]) + tail <= body.room();
                let together = self.joins.contains(slot) && self.route[at] == route;
                if !fits || !together || count == MAX_JOINED {
                    break;
                }
            }
            cursor = self.queue.after(slot);
            body.push(self.row(slot));
            count += 1;
            self.queue.remove(slot);
            self.queued.remove(slot);
            if self.once.contains(slot) {
                host.released(Slot(slot));
            } else {
                self.waiting.insert(slot);
                self.packing.insert(slot);
                self.again_at[at] = now.after(u32::from(self.resend_ms[at]));
                if let End::AfterFirstSend(ms) = self.end[at] {
                    self.end[at] = End::At(now.after(ms));
                }
            }
            if !self.joins.contains(slot) {
                break;
            }
        }
        Some(route)
    }

    /// The next datagram's number, with what is remembered of it: the slots packed into it, the
    /// server's `newest` it names, and whether it carries `all` the ACKs the server lacks.
    pub(super) fn stamp(&mut self, newest: Seq, all: bool) -> Seq {
        let seq = self.last_sent.next();
        let at = usize::from(seq.get());
        self.last_sent = seq;
        self.carried[at] = core::mem::replace(&mut self.packing, Set::NONE);
        self.sent_tick[at] = self.ticks;
        self.ticks = self.ticks.wrapping_add(1);
        self.told[at] = newest;
        if all {
            self.told_all.insert(seq.get());
        } else {
            self.told_all.remove(seq.get());
        }
        seq
    }

    /// How many sequence numbers before the server's `newest` the next datagram has to name: back to
    /// what the server is known to know, and no further than anything was received.
    pub(super) fn ack_depth(&self, newest: Seq, received: u128) -> Depth {
        if received == 0 {
            return Depth { back: 0, all: true };
        }
        let oldest = 127 - received.trailing_zeros() as u8;
        let untold = match self.floor {
            Some(floor) if newest.past(floor) < 128 => newest.past(floor),
            _ => 127,
        };
        let wanted = untold.min(oldest);
        Depth {
            back: wanted.min(MAX_DEPTH),
            all: wanted <= MAX_DEPTH,
        }
    }

    /// The ACKs of a datagram from the server: `echo` is the newest number of ours it has, `bits` the
    /// ones before it (bit 127 is `echo`), `count` how many of the bits it sent (the game's
    /// `update_local_acknowledgements`, 0x3FD7E0). False: the ACK could not be used.
    pub(super) fn acknowledge(&mut self, echo: Seq, bits: u128, count: u32, host: &mut impl Host) -> bool {
        let acked = self.newest_acked;
        if echo == acked {
            return true;
        }
        if !echo.is_newer_than(acked) {
            let back = u32::from(acked.past(echo));
            if back >= 128 {
                return false;
            }
            self.release_acked(echo, count, bits, host);
            self.acked_bits |= 1 << (127 - back);
            return true;
        }
        let ahead = u32::from(echo.past(acked));
        let shifted = self.acked_bits >> ahead;
        let new = if count > ahead {
            // The acked ones below what this datagram names stay acked.
            let below = self.acked_bits << (count - ahead) >> count;
            let new = bits | below;
            if shifted & new != shifted {
                return false;
            }
            new
        } else {
            shifted | bits
        };
        self.acked_bits = new;
        self.newest_acked = echo;
        self.release_acked(echo, count, new ^ shifted, host);
        if self.told_all.contains(echo.get()) && self.carried_since_restart(echo) {
            self.floor = Some(self.told[usize::from(echo.get())]);
        }
        true
    }

    /// Whether a datagram of this number was sent on this connection.
    fn carried_since_restart(&self, seq: Seq) -> bool {
        u32::from(self.last_sent.past(seq)) < self.ticks
    }

    /// Frees the messages that went in the datagrams `bits` names: bit `127 - k` is `echo - k`, for
    /// `k` below `count` (the game's `acknowledge_packets`, 0x3FD690).
    fn release_acked(&mut self, echo: Seq, count: u32, bits: u128, host: &mut impl Host) {
        let mut left = if count >= 128 { bits } else { bits & !(u128::MAX >> count) };
        while left != 0 {
            let back = left.leading_zeros() as u8;
            left &= !(1 << (127 - back));
            let seq = echo.back(back);
            if !self.carried_since_restart(seq) {
                continue;
            }
            let at = usize::from(seq.get());
            let sent = self.sent_tick[at];
            for slot in self.carried[at].and(self.held()).each() {
                // A slot filled after that datagram went holds another message.
                if sent.wrapping_sub(self.born[usize::from(slot)]) < 1 << 31 {
                    self.release(slot, host);
                }
            }
            self.carried[at] = Set::NONE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_gives_its_members_in_order_and_its_first_gap() {
        let mut set = Set::NONE;
        assert_eq!(set.first_absent(), Some(0));
        for at in [0, 1, 63, 64, 200, 255] {
            set.insert(at);
        }
        assert_eq!(set.each().collect::<alloc::vec::Vec<_>>(), [0, 1, 63, 64, 200, 255]);
        assert_eq!(set.first_absent(), Some(2));
        set.remove(63);
        assert!(!set.contains(63) && set.contains(64));
        let full = Set([u32::MAX; 8]);
        assert_eq!((full.each().count(), full.first_absent()), (256, None));
    }

    #[test]
    fn the_queue_keeps_its_order_when_one_leaves_from_anywhere() {
        let order = |queue: &Queue| {
            let mut slots = alloc::vec::Vec::new();
            let mut cursor = queue.front();
            while let Some(slot) = cursor {
                slots.push(slot);
                cursor = queue.after(slot);
            }
            slots
        };
        for gone in 0..4u8 {
            let mut queue = Queue::new();
            for slot in [7, 3, 9, 1] {
                queue.push_back(slot);
            }
            let left = [7, 3, 9, 1][usize::from(gone)];
            queue.remove(left);
            let expected: alloc::vec::Vec<u8> = [7, 3, 9, 1].into_iter().filter(|slot| *slot != left).collect();
            assert_eq!(order(&queue), expected);
            queue.push_back(left);
            assert_eq!(order(&queue).last(), Some(&left));
        }
        let mut queue = Queue::new();
        queue.push_back(5);
        queue.remove(5);
        assert_eq!(queue.front(), None);
    }
}
