//! The shooting range's weapon desk (`docs/notes/shooting-range-desk.md`): what a range match's
//! world holds of it ([`State`]: the match's builds, each place's choice and the build each place
//! is being sent) and how a commit is played ([`State::step`] over the profile-input values the
//! match server sends, [`Value`]). Pure Rust, no engine pointers: exe patch 85's desk, srp-validate
//! and the match server share it, so a game, the world's check and the server's mirror step alike.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

use core::num::NonZeroU16;

pub use weapon_pickup::{DeskBuild, PLACES, Place};

/// An item's dict id, never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Item(NonZeroU16);

impl Item {
    pub const fn new(dict_id: u16) -> Option<Item> {
        match NonZeroU16::new(dict_id) {
            Some(id) => Some(Item(id)),
            None => None,
        }
    }

    pub const fn get(self) -> u16 {
        self.0.get()
    }
}

/// The side a second sight is mounted on (the lobby's long form: 0 left, 1 right).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

/// The parts a build fits, by the gun's part set: bit i the i-th part of the gun's set in the
/// order of their dict ids (exe patch 418's mask, `range_bench::parts_of`). What a bit names is
/// the game data's; with it the server holds the mask to the gun's parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Parts(pub u32);

/// A gun as the desk gives it: the lobby's long form (`shooting-range.md` section 1) with its round
/// named, stock (no rolled modification, unworn). Its structural domain is [`Build::decode`]'s; what
/// fits the gun is the game data's (`survarium::v026g::shooting_range`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Build {
    pub gun: Item,
    pub scope: Option<Item>,
    pub muzzle: Option<Item>,
    pub grip: Option<Item>,
    pub second_sight: Option<(Item, Side)>,
    pub parts: Parts,
    pub round: Item,
}

impl Build {
    /// Its bytes: gun, scope, muzzle, grip and second sight (u16 each, 0 none), the side (u8: 0
    /// left, 1 right; 0 without a second sight), the parts (u32), the round (u16); little-endian.
    pub const BYTES: usize = 17;

    pub fn encode(&self) -> [u8; Self::BYTES] {
        let id = |item: Option<Item>| item.map_or(0, Item::get).to_le_bytes();
        let mut out = [0; Self::BYTES];
        out[0..2].copy_from_slice(&self.gun.get().to_le_bytes());
        out[2..4].copy_from_slice(&id(self.scope));
        out[4..6].copy_from_slice(&id(self.muzzle));
        out[6..8].copy_from_slice(&id(self.grip));
        out[8..10].copy_from_slice(&id(self.second_sight.map(|(sight, _)| sight)));
        out[10] = u8::from(matches!(self.second_sight, Some((_, Side::Right))));
        out[11..15].copy_from_slice(&self.parts.0.to_le_bytes());
        out[15..17].copy_from_slice(&self.round.get().to_le_bytes());
        out
    }

    /// The bytes [`encode`](Self::encode) writes; None for any other: a gun or a round of dict id
    /// 0, a side byte past 1, a right side without a second sight.
    pub fn decode(bytes: &[u8; Self::BYTES]) -> Option<Build> {
        let id = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let second_sight = match (Item::new(id(8)), bytes[10]) {
            (None, 0) => None,
            (Some(sight), 0) => Some((sight, Side::Left)),
            (Some(sight), 1) => Some((sight, Side::Right)),
            _ => return None,
        };
        Some(Build {
            gun: Item::new(id(0))?,
            scope: Item::new(id(2)),
            muzzle: Item::new(id(4)),
            grip: Item::new(id(6)),
            second_sight,
            parts: Parts(u32::from_le_bytes([bytes[11], bytes[12], bytes[13], bytes[14]])),
            round: Item::new(id(15))?,
        })
    }
}

/// Six bits of a build being sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sextet(u8);

impl Sextet {
    pub const fn new(bits: u8) -> Option<Sextet> {
        if bits < 64 { Some(Sextet(bits)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A desk value of a profile input (0xDE, relayed as 0xF3), which only the match server sends.
/// None is a kit choice (0..2) or Dead Man's Switch's 0x80 (`technical_skills::dead_mans_switch`):
/// the place's tick keeps the next kit for any value of 3 or more (0x321790), so a desk value
/// changes no kit in any game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    /// A new build follows, in [`SEXTETS`] values of [`Value::Data`].
    New,
    /// The server refused the place's request (its log says why).
    Refused,
    /// The listed build is the place's.
    Choose(DeskBuild),
    /// Six bits of the build that follows [`Value::New`], the lowest first.
    Data(Sextet),
}

/// The values of a build's bits: its 136, six a value.
pub const SEXTETS: usize = (Build::BYTES * 8).div_ceil(6);
const NEW: u8 = 0x81;
const REFUSED: u8 = 0x82;
const CHOOSE: u8 = 0xA0;
const DATA: u8 = 0xC0;

impl Value {
    /// The desk value of a profile input's byte, if it is one.
    pub fn parse(byte: u8) -> Option<Value> {
        match byte {
            NEW => Some(Value::New),
            REFUSED => Some(Value::Refused),
            CHOOSE..DATA => DeskBuild::new(byte - CHOOSE).map(Value::Choose),
            DATA.. => Sextet::new(byte - DATA).map(Value::Data),
            _ => None,
        }
    }

    pub fn byte(self) -> u8 {
        match self {
            Value::New => NEW,
            Value::Refused => REFUSED,
            Value::Choose(build) => CHOOSE + build.get(),
            Value::Data(bits) => DATA + bits.get(),
        }
    }
}

/// What the server commits for a place: a listed build chosen, or a new one listed and chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Commit {
    Choose(DeskBuild),
    New(Build),
}

impl Commit {
    /// Its values, in the order the server sends them, one a wire tick.
    pub fn values(self) -> impl Iterator<Item = Value> {
        let (choose, bytes) = match self {
            Commit::Choose(build) => (Some(Value::Choose(build)), None),
            Commit::New(build) => (None, Some(build.encode())),
        };
        let data = bytes.into_iter().flat_map(|bytes| (0..SEXTETS).map(move |n| Value::Data(Sextet(bits_at(&bytes, n * 6)))));
        choose.into_iter().chain(bytes.map(|_| Value::New)).chain(data)
    }
}

/// The six bits of `bytes` from bit `at` (the lowest first), zero past their end.
fn bits_at(bytes: &[u8; Build::BYTES], at: usize) -> u8 {
    (0..6).fold(0, |out, n| {
        let bit = at + n;
        let set = bytes.get(bit / 8).is_some_and(|byte| byte >> (bit % 8) & 1 != 0);
        out | u8::from(set) << n
    })
}

/// `sextet`'s six bits into `bits` from bit `at`, the lowest first; bits past the build's are
/// dropped (the last sextet's top two: a build is 136 bits).
fn put_bits(bits: &mut [u8; Build::BYTES], at: usize, sextet: Sextet) {
    for n in 0..6 {
        let bit = at + n;
        if let Some(byte) = bits.get_mut(bit / 8) {
            *byte |= (sextet.0 >> n & 1) << (bit % 8);
        }
    }
}

/// A place's build being received: none, or the sextets got so far (fewer than [`SEXTETS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Incoming {
    Idle,
    Receiving { got: u8, bits: [u8; Build::BYTES] },
}

/// What a desk value did at a place's tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    /// A new build starts coming (`dropped`: an unfinished one before it, which the server never
    /// leaves: a fault, logged).
    Started { dropped: bool },
    /// Six bits more of the build coming.
    Received,
    /// Its last bits: the build listed under its index and chosen.
    Listed(DeskBuild, Build),
    /// A listed build chosen.
    Chosen(DeskBuild, Build),
    /// The server refused the place's request.
    Refused,
    /// What the server never sends; the state is as it was, but a build being received ends.
    Fault(Fault),
}

/// A value the server never sends at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Bits with no build coming.
    DataWithoutNew,
    /// The bits are no build ([`Build::decode`]).
    Undecodable,
    /// A new build that is listed already (the server chooses it by its index).
    AlreadyListed(DeskBuild),
    /// A new build past [`DeskBuild::BUILDS`].
    Full,
    /// A build not listed chosen.
    NoSuchBuild(DeskBuild),
}

/// A range match's desk in its world: the match's builds in the order they were first listed
/// (append-only: the order every game registers their animations in), each place's chosen build
/// (kept through death and respawn) and the build each place is being sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// The first `count` are `Some`, the rest `None`.
    builds: [Option<Build>; DeskBuild::BUILDS as usize],
    chosen: [Option<DeskBuild>; PLACES as usize],
    incoming: [Incoming; PLACES as usize],
}

impl State {
    pub const EMPTY: State = State {
        builds: [None; DeskBuild::BUILDS as usize],
        chosen: [None; PLACES as usize],
        incoming: [Incoming::Idle; PLACES as usize],
    };
    const VERSION: u8 = 1;
    const INCOMING: usize = 1 + Build::BYTES;
    /// Its bytes in the rules section, after the respawn rule's: the version (1), the count of
    /// builds, the 32 builds' places (the first `count` builds, the rest zero), each place's chosen
    /// build (0xFF none), each place's build being received (a byte: 0 none, else 1 + the sextets
    /// got; then the bits so far, zero past them).
    pub const BYTES: usize = 2 + DeskBuild::BUILDS as usize * Build::BYTES + PLACES as usize * (1 + Self::INCOMING);

    /// The listed builds, in their order.
    pub fn builds(&self) -> impl Iterator<Item = (DeskBuild, Build)> + '_ {
        (0..DeskBuild::BUILDS).map_while(|n| Some((DeskBuild::new(n)?, self.builds[usize::from(n)]?)))
    }

    pub fn count(&self) -> u8 {
        self.builds().count() as u8
    }

    pub fn build(&self, index: DeskBuild) -> Option<Build> {
        self.builds[usize::from(index.get())]
    }

    /// The listed index of `build`, if it is listed.
    pub fn find(&self, build: &Build) -> Option<DeskBuild> {
        self.builds().find(|(_, listed)| listed == build).map(|(index, _)| index)
    }

    /// The build `place` has chosen, with its index.
    pub fn chosen(&self, place: Place) -> Option<(DeskBuild, Build)> {
        let index = self.chosen[usize::from(place.get())]?;
        Some((index, self.build(index)?))
    }

    /// Taking a dropped primary ends this place's choice. Keep the listed builds and any newer
    /// order still being received. Its last value will choose that build as usual.
    pub fn picked_primary(&mut self, place: Place) {
        self.chosen[usize::from(place.get())] = None;
    }

    /// Whether no place from `place` on has a build chosen or one coming (a match's places past
    /// its roster never get a commit).
    pub fn untouched_from(&self, place: u8) -> bool {
        let from = usize::from(place).min(usize::from(PLACES));
        self.chosen[from..].iter().all(Option::is_none) && self.incoming[from..].iter().all(|i| *i == Incoming::Idle)
    }

    /// Whether a build is being sent to `place`.
    pub fn receiving(&self, place: Place) -> bool {
        matches!(self.incoming[usize::from(place.get())], Incoming::Receiving { .. })
    }

    /// What the server commits for `build`: its index if listed, else a new one while there is
    /// room (None: 32 listed, this one not among them).
    pub fn commit_for(&self, build: Build) -> Option<Commit> {
        match self.find(&build) {
            Some(index) => Some(Commit::Choose(index)),
            None => (self.count() < DeskBuild::BUILDS).then_some(Commit::New(build)),
        }
    }

    /// `place`'s desk value at its tick played: the one transition, total over the values.
    pub fn step(&mut self, place: Place, value: Value) -> Played {
        let at = usize::from(place.get());
        match (value, self.incoming[at]) {
            (Value::New, before) => {
                self.incoming[at] = Incoming::Receiving { got: 0, bits: [0; Build::BYTES] };
                Played::Started { dropped: before != Incoming::Idle }
            }
            (Value::Data(_), Incoming::Idle) => Played::Fault(Fault::DataWithoutNew),
            (Value::Data(sextet), Incoming::Receiving { got, mut bits }) => {
                put_bits(&mut bits, usize::from(got) * 6, sextet);
                let got = got + 1;
                if usize::from(got) < SEXTETS {
                    self.incoming[at] = Incoming::Receiving { got, bits };
                    return Played::Received;
                }
                self.incoming[at] = Incoming::Idle;
                self.list(at, &bits)
            }
            (Value::Choose(index), _) => match self.build(index) {
                Some(build) => {
                    self.chosen[at] = Some(index);
                    Played::Chosen(index, build)
                }
                None => Played::Fault(Fault::NoSuchBuild(index)),
            },
            (Value::Refused, _) => Played::Refused,
        }
    }

    /// The build of `bits`, received whole for the place at `at`, listed and chosen.
    fn list(&mut self, at: usize, bits: &[u8; Build::BYTES]) -> Played {
        let Some(build) = Build::decode(bits) else { return Played::Fault(Fault::Undecodable) };
        if let Some(index) = self.find(&build) {
            return Played::Fault(Fault::AlreadyListed(index));
        }
        let count = self.count();
        let Some(index) = DeskBuild::new(count) else { return Played::Fault(Fault::Full) };
        self.builds[usize::from(count)] = Some(build);
        self.chosen[at] = Some(index);
        Played::Listed(index, build)
    }

    pub fn encode(&self) -> [u8; Self::BYTES] {
        let mut out = [0; Self::BYTES];
        out[0] = Self::VERSION;
        out[1] = self.count();
        let mut at = 2;
        for build in self.builds {
            if let Some(build) = build {
                out[at..at + Build::BYTES].copy_from_slice(&build.encode());
            }
            at += Build::BYTES;
        }
        for chosen in self.chosen {
            out[at] = chosen.map_or(0xFF, DeskBuild::get);
            at += 1;
        }
        for incoming in self.incoming {
            if let Incoming::Receiving { got, bits } = incoming {
                out[at] = 1 + got;
                out[at + 1..at + Self::INCOMING].copy_from_slice(&bits);
            }
            at += Self::INCOMING;
        }
        out
    }

    /// The bytes [`encode`](Self::encode) writes; None for any other: another version, a count
    /// past 32, a build of the count that does not decode or is listed twice, bytes past the count
    /// not zero, a chosen index not listed, a build being received with as many sextets as a whole
    /// one or bits past those got.
    pub fn decode(bytes: &[u8; Self::BYTES]) -> Option<State> {
        if bytes[0] != Self::VERSION || bytes[1] > DeskBuild::BUILDS {
            return None;
        }
        let count = usize::from(bytes[1]);
        let mut state = State::EMPTY;
        let mut at = 2;
        for n in 0..usize::from(DeskBuild::BUILDS) {
            let piece: &[u8; Build::BYTES] = bytes[at..at + Build::BYTES].try_into().ok()?;
            if n < count {
                let build = Build::decode(piece)?;
                if state.find(&build).is_some() {
                    return None;
                }
                state.builds[n] = Some(build);
            } else if piece.iter().any(|&byte| byte != 0) {
                return None;
            }
            at += Build::BYTES;
        }
        for place in 0..usize::from(PLACES) {
            state.chosen[place] = match bytes[at] {
                0xFF => None,
                index if usize::from(index) < count => DeskBuild::new(index),
                _ => return None,
            };
            at += 1;
        }
        for place in 0..usize::from(PLACES) {
            let bits: [u8; Build::BYTES] = bytes[at + 1..at + Self::INCOMING].try_into().ok()?;
            state.incoming[place] = match bytes[at] {
                0 if bits == [0; Build::BYTES] => Incoming::Idle,
                tag @ 1.. if usize::from(tag) <= SEXTETS => {
                    let got = tag - 1;
                    let mut known = [0; Build::BYTES];
                    for n in 0..usize::from(got) {
                        put_bits(&mut known, n * 6, Sextet(bits_at(&bits, n * 6)));
                    }
                    if known != bits {
                        return None;
                    }
                    Incoming::Receiving { got, bits }
                }
                _ => return None,
            };
            at += Self::INCOMING;
        }
        Some(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build() -> Build {
        Build {
            gun: Item::new(2296).unwrap(),
            scope: Item::new(640),
            muzzle: None,
            grip: Item::new(705),
            second_sight: Some((Item::new(641).unwrap(), Side::Right)),
            parts: Parts(0b1001),
            round: Item::new(7).unwrap(),
        }
    }

    #[test]
    fn taking_a_primary_replaces_only_the_pickers_current_choice() {
        let picker = Place::new(0).unwrap();
        let other = Place::new(1).unwrap();
        let mut state = State::EMPTY;
        for value in Commit::New(build()).values() {
            state.step(picker, value);
        }
        let first = DeskBuild::new(0).unwrap();
        state.step(other, Value::Choose(first));
        let next = Build { scope: None, second_sight: None, ..build() };
        let mut values = Commit::New(next).values();
        state.step(picker, values.next().unwrap());
        state.picked_primary(picker);
        assert_eq!(state.chosen(picker), None);
        assert_eq!(state.chosen(other), Some((first, build())));
        assert_eq!(state.commit_for(build()), Some(Commit::Choose(first)));
        assert!(state.receiving(picker));
        let mut restored = State::decode(&state.encode()).unwrap();
        assert_eq!(restored, state);
        for value in values {
            restored.step(picker, value);
        }
        assert_eq!(restored.chosen(picker), Some((DeskBuild::new(1).unwrap(), next)));
    }

    /// The proof of the world's bytes: a build sent value by value, its state written into a world
    /// and read back half way and at the end, chosen again by its index; no value a kit choice's or
    /// Dead Man's Switch's.
    #[test]
    fn a_commit_is_played_and_its_state_survives_the_world() {
        let place = Place::new(3).unwrap();
        let mut state = State::EMPTY;
        let values: Vec<Value> = Commit::New(build()).values().collect();
        assert_eq!(values.len(), 1 + SEXTETS);
        for value in &values {
            assert!(value.byte() > 0x80 && Value::parse(value.byte()) == Some(*value));
        }
        let mut last = None;
        for (n, value) in values.into_iter().enumerate() {
            if n == 10 {
                assert_eq!(State::decode(&state.encode()), Some(state), "a build half received");
            }
            last = Some(state.step(place, value));
        }
        let first = DeskBuild::new(0).unwrap();
        assert_eq!(last, Some(Played::Listed(first, build())));
        assert_eq!(state.chosen(place), Some((first, build())));
        assert_eq!(State::decode(&state.encode()), Some(state));
        assert_eq!(state.commit_for(build()), Some(Commit::Choose(first)));
        assert_eq!(State::BYTES, 926);
        for byte in [0, 1, 2, 3, 0x80] {
            assert_eq!(Value::parse(byte), None);
        }
    }
}
