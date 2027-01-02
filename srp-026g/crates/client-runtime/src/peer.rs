//! Bounded, authenticated peer hints. These never establish confirmed history.
//!
//! Compatibility port of peer_prediction_026g.c. Endpoint selection, secret
//! storage, platform crypto and native projection belong to the adapter. The
//! caller supplies the endpoint-bound Link; packet fields cannot select a player.

use net_protocol::{input::Value, time::GameTime};

pub const WIRE_SIZE: usize = 76;
pub const MAX_HINTS: usize = 8;
const ACTIONS: u32 = 0x9bff_f3ff;
const BURST: u32 = 8000;
const RATE: u32 = 40;

/// An owned platform secret, not a copyable array exposed by the runtime.
/// Implementations must erase secret storage on drop, compare keys/tags in
/// constant time, implement HMAC-SHA256 exactly, and fail closed on provider
/// failure. Implementations never access native worlds. Adapters must handle
/// any platform callback reentry through the resource owner's epoch gate.
/// The pure machine does not supply a substitute MAC or random generator.
pub trait MacKey {
    fn same_key(&self, other: &Self) -> bool;
    fn sign(&self, message: &[u8]) -> Option<[u8; 32]>;
    fn verify(&self, message: &[u8], tag: &[u8; 32]) -> bool;
}

/// Validated directed pair, distinct players in the native twenty-player roster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    sender: u8,
    recipient: u8,
}
impl Pair {
    pub const fn new(sender: u8, recipient: u8) -> Option<Self> {
        if sender < 20 && recipient < 20 && sender != recipient {
            Some(Self { sender, recipient })
        } else {
            None
        }
    }
    pub const fn sender(self) -> u8 {
        self.sender
    }
    pub const fn recipient(self) -> u8 {
        self.recipient
    }
    pub const fn reversed(self) -> Self {
        Self {
            sender: self.recipient,
            recipient: self.sender,
        }
    }
}

pub struct Identity<K> {
    pair: Pair,
    epoch: [u8; 16],
    key: K,
}
impl<K: MacKey> Identity<K> {
    pub fn new(pair: Pair, epoch: [u8; 16], key: K) -> Self {
        Self { pair, epoch, key }
    }
    pub const fn pair(&self) -> Pair {
        self.pair
    }
    fn same(&self, other: &Self) -> bool {
        self.pair == other.pair && self.epoch == other.epoch && self.key.same_key(&other.key)
    }

    /// No partially authenticated output is exposed on provider failure.
    pub fn encode(&self, sequence: u64, input: Hint) -> Option<[u8; WIRE_SIZE]> {
        self.encode_for(self.pair, sequence, input)
    }
    fn encode_for(&self, pair: Pair, sequence: u64, input: Hint) -> Option<[u8; WIRE_SIZE]> {
        let mut out = [0; WIRE_SIZE];
        out[..8].copy_from_slice(&[b'S', b'P', b'P', 1, 1, pair.sender, pair.recipient, 0]);
        out[8..24].copy_from_slice(&self.epoch);
        out[24..32].copy_from_slice(&sequence.to_le_bytes());
        out[32..36].copy_from_slice(&input.time.millis().to_le_bytes());
        out[36..44].copy_from_slice(&input.value.encode());
        let tag = self.key.sign(&out[..44])?;
        out[44..].copy_from_slice(&tag);
        Some(out)
    }

    pub fn encode_probe(&self, sequence: u64) -> Option<[u8; WIRE_SIZE]> {
        self.encode_probe_for(self.pair, sequence)
    }
    fn encode_probe_for(&self, pair: Pair, sequence: u64) -> Option<[u8; WIRE_SIZE]> {
        // Preserve the C provider's two-call failure behavior during this port.
        let mut out = self.encode_for(
            pair,
            sequence,
            Hint {
                time: GameTime::from_millis(0),
                value: Value {
                    rotation: [0; 4],
                    actions: 0,
                },
            },
        )?;
        out[4] = 2;
        let tag = self.key.sign(&out[..44])?;
        out[44..].copy_from_slice(&tag);
        Some(out)
    }
}

/// A hint admitted by the stricter native speculative-input policy. Ordinary
/// server inputs retain all action bits; only hints exclude the unsafe native
/// previous-weapon action (bit 26, native quick-slot selector 0x2D8D1C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hint {
    time: GameTime,
    value: Value,
}
impl Hint {
    pub fn new(time: GameTime, value: Value) -> Option<Self> {
        (value.rotation_is_sane() && value.actions & !ACTIONS == 0).then_some(Self { time, value })
    }
    pub const fn time(self) -> GameTime {
        self.time
    }
    pub const fn value(self) -> Value {
        self.value
    }
}

/// Raw server-confirmed values intentionally do not pass hint admission: a
/// confirmed unsafe/different action must still contradict an earlier hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfirmedInput {
    pub time: GameTime,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ignored,
    Changed,
    Rejected,
    Contradiction,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Closed,
    Open,
    Quarantined,
}

pub enum Event<'a, K> {
    Introduce {
        identity: Identity<K>,
        floor: GameTime,
        now: GameTime,
    },
    Receive {
        bytes: &'a [u8],
        now: GameTime,
    },
    Confirm(ConfirmedInput),
    Advance {
        floor: GameTime,
        now: GameTime,
    },
    Reset,
}

// No inactive array tail/count contract is exposed. A frame owns at most eight
// hints and never borrows receive storage or mutable state in the link.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    hints: [Option<Hint>; MAX_HINTS],
}
impl Frame {
    pub fn iter(&self) -> impl Iterator<Item = Hint> + '_ {
        self.hints.iter().flatten().copied()
    }
    fn retain(&mut self, keep: impl Fn(Hint) -> bool) -> bool {
        let old = *self;
        let mut next = Self::default();
        for (slot, hint) in next.hints.iter_mut().zip(old.iter().filter(|&h| keep(h))) {
            *slot = Some(hint);
        }
        *self = next;
        old != next
    }
    fn insert(&mut self, hint: Hint) -> bool {
        let Some(end) = self.hints.iter().position(Option::is_none) else {
            return false;
        };
        let mut at = end;
        while at > 0 && self.hints[at - 1].is_some_and(|old| old.time.is_after(hint.time)) {
            self.hints[at] = self.hints[at - 1];
            at -= 1;
        }
        self.hints[at] = Some(hint);
        true
    }
}

struct Open<K> {
    identity: Identity<K>,
    floor: GameTime,
    rate_time: GameTime,
    credits: u32,
    sequence: Option<u64>,
    frame: Frame,
}
enum State<K> {
    Closed,
    Open(Open<K>),
    Quarantined(Identity<K>),
}
pub struct Link<K> {
    state: State<K>,
}
impl<K: MacKey> Default for Link<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: MacKey> Link<K> {
    pub const fn new() -> Self {
        Self {
            state: State::Closed,
        }
    }
    pub const fn status(&self) -> Status {
        match self.state {
            State::Closed => Status::Closed,
            State::Open(_) => Status::Open,
            State::Quarantined(_) => Status::Quarantined,
        }
    }

    /// Repeated credentials may refresh an endpoint even while quarantined;
    /// they must not reset receive replay protection or outbound sequence.
    pub fn has_identity(&self, identity: &Identity<K>) -> bool {
        match &self.state {
            State::Open(open) => open.identity.same(identity),
            State::Quarantined(old) => old.same(identity),
            State::Closed => false,
        }
    }

    /// The same owned key signs the reverse direction; no second secret copy.
    pub fn encode_to_peer(&self, sequence: u64, input: Hint) -> Option<[u8; WIRE_SIZE]> {
        let State::Open(open) = &self.state else {
            return None;
        };
        open.identity
            .encode_for(open.identity.pair.reversed(), sequence, input)
    }
    pub fn probe_to_peer(&self, sequence: u64) -> Option<[u8; WIRE_SIZE]> {
        let State::Open(open) = &self.state else {
            return None;
        };
        open.identity
            .encode_probe_for(open.identity.pair.reversed(), sequence)
    }

    /// Sole mutation API. Changed describes the speculative view, not every
    /// field mutation: rate credit, probe sequence and floor-only changes can
    /// deliberately return Ignored or Rejected, matching the C contract.
    pub fn transition(&mut self, event: Event<'_, K>) -> Outcome {
        let state = core::mem::replace(&mut self.state, State::Closed);
        let (state, outcome) = match (state, event) {
            (_, Event::Reset) => (State::Closed, Outcome::Changed),
            (
                state,
                Event::Introduce {
                    identity,
                    floor,
                    now,
                },
            ) => {
                let repeated = match &state {
                    State::Open(open) if open.identity.same(&identity) => Some(Outcome::Ignored),
                    State::Quarantined(old) if old.same(&identity) => Some(Outcome::Rejected),
                    _ => None,
                };
                if let Some(outcome) = repeated {
                    (state, outcome)
                } else {
                    (
                        State::Open(Open {
                            identity,
                            floor,
                            rate_time: now,
                            credits: BURST,
                            sequence: None,
                            frame: Frame::default(),
                        }),
                        Outcome::Changed,
                    )
                }
            }
            (State::Open(mut open), event) => {
                let outcome = match event {
                    Event::Receive { bytes, now } => open.receive(bytes, now),
                    Event::Confirm(input) => open.confirm(input),
                    Event::Advance { floor, now } => open.advance(floor, now),
                    Event::Introduce { .. } | Event::Reset => unreachable!("handled above"),
                };
                if outcome == Outcome::Contradiction {
                    (State::Quarantined(open.identity), outcome)
                } else {
                    (State::Open(open), outcome)
                }
            }
            (state, Event::Receive { .. }) => (state, Outcome::Rejected),
            (state, Event::Confirm(_) | Event::Advance { .. }) => (state, Outcome::Ignored),
        };
        self.state = state;
        outcome
    }

    /// The pending hints as they are, nothing expired: a read for reports,
    /// never a view to project (that is [`Link::frame`]).
    pub fn pending(&self) -> Frame {
        match &self.state {
            State::Open(open) => open.frame,
            _ => Frame::default(),
        }
    }

    /// Expire and copy together; callers cannot read an unexpired stale view.
    pub fn frame(&mut self, floor: GameTime, now: GameTime) -> Frame {
        self.transition(Event::Advance { floor, now });
        match &self.state {
            State::Open(open) => open.frame,
            _ => Frame::default(),
        }
    }
}

fn timely(time: GameTime, now: GameTime) -> bool {
    time.wrapping_since(now) <= 100 || now.wrapping_since(time) <= 150
}
fn changed(did_change: bool) -> Outcome {
    if did_change {
        Outcome::Changed
    } else {
        Outcome::Ignored
    }
}

impl<K: MacKey> Open<K> {
    fn receive(&mut self, bytes: &[u8], now: GameTime) -> Outcome {
        let Ok(packet) = <&[u8; WIRE_SIZE]>::try_from(bytes) else {
            return Outcome::Rejected;
        };
        if packet[..4] != *b"SPP\x01"
            || !matches!(packet[4], 1 | 2)
            || packet[5] != self.identity.pair.sender
            || packet[6] != self.identity.pair.recipient
            || packet[7] != 0
            || packet[8..24] != self.identity.epoch
        {
            return Outcome::Rejected;
        }
        // Header rejection is free. Otherwise charge before crypto, including
        // invalid MACs, bad inputs, replay, probes and exhausted hint storage.
        let elapsed = now.wrapping_since(self.rate_time);
        if elapsed >= 0x8000_0000 {
            return Outcome::Rejected;
        }
        self.credits = if elapsed >= BURST / RATE {
            BURST
        } else {
            (self.credits + elapsed * RATE).min(BURST)
        };
        self.rate_time = now;
        if self.credits < 1000 {
            return Outcome::Rejected;
        }
        self.credits -= 1000;
        if !self
            .identity
            .key
            .verify(&packet[..44], packet[44..].try_into().unwrap())
        {
            return Outcome::Rejected;
        }
        let sequence = u64::from_le_bytes(packet[24..32].try_into().unwrap());
        if self.sequence.is_some_and(|last| sequence <= last) {
            return Outcome::Rejected;
        }
        if packet[4] == 2 {
            // A slice/array equality here lowers to libc bcmp in the arena's
            // size-optimized i686 build. Keep the native bounded zero scan.
            if packet[32..44].iter().any(|&byte| byte != 0) {
                return Outcome::Rejected;
            }
            self.sequence = Some(sequence);
            return Outcome::Ignored;
        }
        let time = GameTime::from_millis(u32::from_le_bytes(packet[32..36].try_into().unwrap()));
        let value = Value::decode(packet[36..44].try_into().unwrap());
        let Some(input) = Hint::new(time, value) else {
            return Outcome::Rejected;
        };
        if !timely(time, now) || !time.is_after(self.floor) {
            return Outcome::Rejected;
        }
        if let Some(old) = self.frame.iter().find(|old| old.time == time) {
            if old != input {
                return Outcome::Contradiction;
            }
            self.sequence = Some(sequence);
            return Outcome::Ignored;
        }
        if !self.frame.insert(input) {
            return Outcome::Rejected;
        }
        self.sequence = Some(sequence);
        Outcome::Changed
    }
    fn confirm(&mut self, input: ConfirmedInput) -> Outcome {
        if self
            .frame
            .iter()
            .any(|hint| hint.time == input.time && hint.value != input.value)
        {
            return Outcome::Contradiction;
        }
        let removed = self.frame.retain(|hint| hint.time.is_after(input.time));
        if input.time.is_after(self.floor) {
            self.floor = input.time;
        }
        changed(removed)
    }
    fn advance(&mut self, floor: GameTime, now: GameTime) -> Outcome {
        if floor.is_after(self.floor) {
            self.floor = floor;
        }
        changed(
            self.frame
                .retain(|hint| hint.time.is_after(self.floor) && timely(hint.time, now)),
        )
    }
}

#[cfg(test)]
mod tests;
