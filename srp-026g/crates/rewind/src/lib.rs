//! Other players drawn at a confirmed past place, and a bullet's hit tested
//! where its shooter saw the target: the rules every game and the match
//! server share for the confirmed-view trial (`docs/notes/
//! confirmed-view-trial.md`; the exe patch drives them, `srp-validate` reads
//! their record in a world). Pure Rust, no game bindings, no dependencies.
//!
//! - [`View`]: whether a match plays it, with its cap and how far forward of
//!   a confirmed place a target is shown: one entry of srp's block in the
//!   static info. No entry: the match is today's, byte for byte.
//! - [`Ring`]: where a place's player stood at the last [`RING`] grid points.
//! - [`Choice`]: a kit choice's byte (0xDE, relayed as 0xF3): a kit, or the
//!   age a shooter's game declares ([`Declaration`]).
//! - [`Declared`]: which age is in force for a place's shots, and since when.
//! - [`Record`]: ring and declared age in a world, a block of the place's
//!   player state in a match that plays it: in every history item, the hash
//!   and an uploaded world.
//! - [`Path`]: where a target is shown some ms old, from the ring's roots
//!   alone: the one function both the draw and the hit test place him with.
//!
//! Every game computes the same from the same world: times in integer ms,
//! f32 adds, subtracts, multiplies and divides only (SSE2, no FMA), the
//! game's floats kept bit for bit.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(test)]
extern crate std;

pub type Vec3 = [f32; 3];

/// The world's grid, ms.
pub const TICK_MS: u32 = 50;
/// Grid roots a ring keeps: from a bullet's step's start back past the
/// greatest age ([`Age::MAX`]), one more for the step.
///
/// The trial's three numbers are this, [`Age::MAX`] and [`Level::STEP_MS`];
/// the checks below hold them together. A match's own cap and forward share
/// are its [`View`]'s; the margin a game adds to what it measures is the exe
/// patch's.
pub const RING: usize = 4;
const _: () = assert!(Age::MAX.ms().div_ceil(TICK_MS) + 1 == RING as u32, "the ring covers the greatest age");
const _: () = assert!((Level::COUNT as u32 - 1) * Level::STEP_MS == Age::MAX.ms(), "the levels end at the greatest age");
const _: () = assert!(
    Declaration::FIRST as u32 + (Place::COUNT as u32 + 1) * Level::COUNT as u32 <= 256,
    "every declaration fits the byte"
);
/// A root further back than this is no root of now's (a world time set
/// back, a ring of another clock): the ring's reach and a step.
const REACH_MS: u32 = (RING as u32 + 1) * TICK_MS;

/// A time of the match's clock, ms. It wraps, as the game's does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Time(pub u32);

impl Time {
    /// The ms from `earlier` to this time; none when `earlier` is the later
    /// one (the wrapping difference read as signed: half the range either
    /// way).
    pub fn since(self, earlier: Time) -> Option<u32> {
        let ms = self.0.wrapping_sub(earlier.0);
        (ms <= i32::MAX as u32).then_some(ms)
    }

    /// Strictly after `earlier`.
    pub fn after(self, earlier: Time) -> bool {
        self.since(earlier).is_some_and(|ms| ms > 0)
    }

    /// On the 50 ms grid (atomic_tick's own test, `time % 50 == 0`).
    pub fn on_grid(self) -> bool {
        self.0.is_multiple_of(TICK_MS)
    }

    /// The ring's slot of a grid time. Across the clock's wrap (2^32 is no
    /// multiple of 50) two times may share a slot early: each root keeps its
    /// time, so a stale one is no root of now's.
    fn slot(self) -> usize {
        (self.0 / TICK_MS) as usize % RING
    }
}

/// A place of a match's roster, 0..20.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place(u8);

impl Place {
    pub const COUNT: u8 = 20;

    pub fn new(place: u8) -> Option<Place> {
        (place < Self::COUNT).then_some(Place(place))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// How old a target is drawn and tested, ms: 0..=[`Age::MAX`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Age(u8);

impl Age {
    pub const ZERO: Age = Age(0);
    /// The most any age is: what the ring covers.
    pub const MAX: Age = Age(150);

    pub const fn new(ms: u32) -> Option<Age> {
        if ms <= Self::MAX.0 as u32 { Some(Age(ms as u8)) } else { None }
    }

    pub const fn ms(self) -> u32 {
        self.0 as u32
    }
}

/// A match's cap on every age, ms: 1..=[`Age::MAX`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap(Age);

impl Cap {
    /// The most a cap is.
    pub const MAX: Cap = Cap(Age::MAX);

    pub const fn new(ms: u8) -> Option<Cap> {
        match Age::new(ms as u32) {
            Some(age) if ms > 0 => Some(Cap(age)),
            _ => None,
        }
    }

    pub const fn age(self) -> Age {
        self.0
    }
}

/// How far forward of his confirmed place a target is shown and tested: a
/// share of the age, 0..=100 %. 0: where he stood that long ago; 100: where
/// he is now if he went on as he did then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Forward(u8);

impl Forward {
    /// The confirmed past place itself.
    pub const NONE: Forward = Forward(0);
    /// Moved on by the whole age.
    pub const WHOLE: Forward = Forward(100);

    pub const fn new(percent: u8) -> Option<Forward> {
        if percent <= Self::WHOLE.0 { Some(Forward(percent)) } else { None }
    }

    pub const fn percent(self) -> u8 {
        self.0
    }
}

/// A confirmed view's two numbers, the match's own: tuned by the server, a
/// match at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub cap: Cap,
    pub forward: Forward,
}

/// How a match draws and tests other players: the match's rule, the same in
/// every game of it. The server says it in the static info (srp's block,
/// "SRPX"): the entry `{13, 2, cap ms, forward %}`, or no entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// Today's: everyone at the predicted present, a shot tested where the
    /// target is. No record in a world, no declaration sent, nothing of this
    /// crate runs.
    #[default]
    Present,
    /// Others shown from their confirmed places ([`Path::shown_back`]), a
    /// shot tested where its shooter was shown the target.
    Confirmed(Rule),
}

impl View {
    /// Its entry's tag in srp's block (2..=12 are others').
    pub const TAG: u8 = 13;
    /// Its entry's bytes: the cap, the forward share.
    pub const ENTRY: usize = 2;

    /// The match's view from its entry's bytes (`None`: the block has no
    /// such entry). No view: bytes no server writes (not two bytes, a cap of
    /// 0 or over [`Age::MAX`], a share over 100).
    pub fn from_entry(entry: Option<&[u8]>) -> Option<View> {
        match entry {
            None => Some(View::Present),
            Some(&[cap, forward]) => {
                Some(View::Confirmed(Rule { cap: Cap::new(cap)?, forward: Forward::new(forward)? }))
            }
            Some(_) => None,
        }
    }

    /// Its entry's bytes; none: the match has no entry.
    pub fn entry(self) -> Option<[u8; Self::ENTRY]> {
        match self {
            View::Present => None,
            View::Confirmed(rule) => Some([rule.cap.0.0, rule.forward.0]),
        }
    }

    /// The age a shot is tested at, of the age its shooter has in force.
    pub fn age(self, declared: Age) -> Age {
        match self {
            View::Present => Age::ZERO,
            View::Confirmed(rule) => declared.min(rule.cap.0),
        }
    }
}

/// One of the ages a declaration carries: [`Level::STEP_MS`] apart, 0..=150.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Level(u8);

impl Level {
    pub const STEP_MS: u32 = 15;
    /// 0, 15, .. 150.
    pub const COUNT: u8 = 11;

    pub const ZERO: Level = Level(0);

    /// The level of an age it carries exactly; none for any other ms.
    pub fn of_ms(ms: u32) -> Option<Level> {
        (ms.is_multiple_of(Self::STEP_MS) && ms <= Age::MAX.ms()).then_some(Level((ms / Self::STEP_MS) as u8))
    }

    /// The least level that is not younger than `age`.
    pub fn at_least(age: Age) -> Level {
        Level(age.ms().div_ceil(Self::STEP_MS) as u8)
    }

    pub fn age(self) -> Age {
        Age(self.0 * Self::STEP_MS as u8)
    }

    /// `steps` levels younger, none below 0.
    pub fn younger(self, steps: u8) -> Option<Level> {
        self.0.checked_sub(steps).map(Level)
    }
}

/// Whose age a declaration gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Every other place (version 1: the one age a game draws everyone at).
    Every,
    /// One place (a later version's: a target seen fresher by a direct route).
    Place(Place),
}

/// The age a shooter's game declares, in the byte of a kit choice (0xDE
/// `{tick, value}`, relayed as 0xF3 to every game and recorded in a replay):
/// `3 + target x 11 + level`, the target 0 for every place and 1 + p for
/// place p. 0..=2 are the kits (the place's tick 0x321790 takes those and
/// leaves its next kit for any other); 234..=255 are nobody's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub target: Target,
    pub level: Level,
}

impl Declaration {
    /// The first byte that is no kit.
    const FIRST: u8 = 3;

    pub fn every(level: Level) -> Declaration {
        Declaration { target: Target::Every, level }
    }

    /// The byte's declaration; none for a kit or a byte nobody sends.
    pub fn decode(value: u8) -> Option<Declaration> {
        let code = value.checked_sub(Self::FIRST)?;
        let (target, level) = (code / Level::COUNT, Level(code % Level::COUNT));
        let target = match target {
            0 => Target::Every,
            place => Target::Place(Place::new(place - 1)?),
        };
        Some(Declaration { target, level })
    }

    pub fn encode(self) -> u8 {
        let target = match self.target {
            Target::Every => 0,
            Target::Place(place) => place.0 + 1,
        };
        Self::FIRST + target * Level::COUNT + self.level.0
    }
}

/// One of a place's three kits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kit(u8);

impl Kit {
    pub const COUNT: u8 = Declaration::FIRST;

    pub fn get(self) -> u8 {
        self.0
    }
}

/// What the byte of a kit choice says (0xDE `{tick, value}`, 0xF3 relayed):
/// the byte's whole domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// 0..=2: the kit the place takes next.
    Kit(Kit),
    /// 3..=233: the age its game draws others at.
    Age(Declaration),
}

impl Choice {
    /// None: 234..=255, bytes nobody sends.
    pub fn parse(value: u8) -> Option<Choice> {
        if value < Kit::COUNT {
            Some(Choice::Kit(Kit(value)))
        } else {
            Declaration::decode(value).map(Choice::Age)
        }
    }
}

/// The age in force for a place's shots: world state, the same in every game
/// (a declaration is an input, played at its tick in every game and replay,
/// and this is in the place's record of every world).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Declared {
    /// Nothing declared: every shot's age is 0 (patch 103's hits).
    #[default]
    Never,
    /// `now` for a shot fired after `at` (its declaration's tick), `before`
    /// for one fired at or before it, still in flight.
    Since { before: Level, now: Level, at: Time },
}

impl Declared {
    /// The one transition, once a grid step at its end: the place's newest
    /// kit choice at or before the step's time, if it has one (its time and
    /// byte). A declaration for every place in it is in force for shots after
    /// its time; found again at later steps, it changes nothing. A kit, a
    /// byte nobody sends or (in this version) one place's age: as it was.
    pub fn step(self, newest: Option<(Time, u8)>) -> Declared {
        let Some((at, value)) = newest else { return self };
        let Some(Choice::Age(Declaration { target: Target::Every, level })) = Choice::parse(value) else { return self };
        match self {
            Declared::Never => Declared::Since { before: Level::ZERO, now: level, at },
            Declared::Since { now, at: since, .. } if at.after(since) => Declared::Since { before: now, now: level, at },
            Declared::Since { before, .. } => Declared::Since { before, now: level, at },
        }
    }

    /// The age of `target` for a shot fired at `fired`. One age for every
    /// target in this version; the target is what a later one's state looks up.
    pub fn age_for(self, fired: Time, _target: Place) -> Age {
        match self {
            Declared::Never => Age::ZERO,
            Declared::Since { before, now, at } => {
                if fired.after(at) {
                    now.age()
                } else {
                    before.age()
                }
            }
        }
    }
}

/// Where a place's player stood (his feet: the simulated transform's place,
/// game frame) at a grid point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root {
    pub at: Time,
    pub feet: Vec3,
}

/// A place's player's roots at the last [`RING`] grid points, a slot each by
/// its grid index.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ring([Option<Root>; RING]);

impl Ring {
    pub const EMPTY: Ring = Ring([None; RING]);

    /// The player stood at `feet` at the end of the grid step to `at`
    /// (written once a step, before the world saves that point). Not a grid
    /// time, or no place (a coordinate that is no finite number): nothing,
    /// in every game alike.
    pub fn record(&mut self, at: Time, feet: Vec3) {
        if at.on_grid() && feet.iter().all(|v| v.is_finite()) {
            self.0[at.slot()] = Some(Root { at, feet });
        }
    }

    pub fn roots(&self) -> impl Iterator<Item = Root> + '_ {
        self.0.iter().flatten().copied()
    }
}

/// How far back from where it is now a target stood, `ms` before now:
/// now's feet less that time's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub ms: u32,
    pub back: Vec3,
}

impl Knot {
    /// Where it is: nothing back, 0 ms before now.
    pub const NOW: Knot = Knot { ms: 0, back: [0.0; 3] };
}

/// Where a target stood before now: knots, nearest first (ms ascending);
/// between two a lerp, beyond the last the last (no further back than the
/// ring, his life or the world's reach).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    knots: [Knot; RING + 1],
    len: usize,
}

impl Path {
    /// A target whose feet are `feet` at `now`: the nearest knot `first` (a
    /// frame's [`Knot::NOW`]; a bullet's step's start: its move in the step,
    /// the step's ms back), then each root of `ring` further back than it,
    /// within reach, after his life began at `life` (his spawn ms: a root
    /// of then may be his last life's).
    pub fn new(ring: &Ring, now: Time, feet: Vec3, first: Knot, life: Time) -> Path {
        let mut path = Path { knots: [first; RING + 1], len: 1 };
        for root in ring.roots() {
            let Some(ms) = now.since(root.at) else { continue };
            if ms <= first.ms || ms > REACH_MS || !root.at.after(life) {
                continue;
            }
            let back = [feet[0] - root.feet[0], feet[1] - root.feet[1], feet[2] - root.feet[2]];
            // in order of ms (distinct: one root a grid time)
            let mut at = path.len;
            while at > 1 && path.knots[at - 1].ms > ms {
                path.knots[at] = path.knots[at - 1];
                at -= 1;
            }
            path.knots[at] = Knot { ms, back };
            path.len += 1;
        }
        path
    }

    /// How far back the target stood `ms` before now: lerped between the
    /// knots either side; nearer than the first, the first's; beyond the
    /// last, the last's.
    pub fn back_at(&self, ms: f32) -> Vec3 {
        let mut newer = self.knots[0];
        // no number of ms, or nearer than the first: the first
        if ms.is_nan() || ms <= newer.ms as f32 {
            return newer.back;
        }
        for &older in &self.knots[1..self.len] {
            let older_ms = older.ms as f32;
            if ms <= older_ms {
                let newer_ms = newer.ms as f32;
                let share = (ms - newer_ms) / (older_ms - newer_ms);
                return core::array::from_fn(|i| newer.back[i] + (older.back[i] - newer.back[i]) * share);
            }
            newer = older;
        }
        newer.back
    }

    /// How far back from where it is now the target is shown, drawn or
    /// tested `ms` old: where he stood then ([`Path::back_at`]), moved on by
    /// `forward` of those ms at the speed he had there (the slope between the
    /// knots either side; none outside them). [`Forward::NONE`] is
    /// [`Path::back_at`], bit for bit.
    pub fn shown_back(&self, ms: f32, forward: Forward) -> Vec3 {
        let back = self.back_at(ms);
        if forward == Forward::NONE || ms.is_nan() {
            return back;
        }
        let mut newer = self.knots[0];
        if ms <= newer.ms as f32 {
            return back;
        }
        for &older in &self.knots[1..self.len] {
            let (newer_ms, older_ms) = (newer.ms as f32, older.ms as f32);
            if ms <= older_ms {
                let on = ms * (f32::from(forward.0) / 100.0) / (older_ms - newer_ms);
                return core::array::from_fn(|i| back[i] - (older.back[i] - newer.back[i]) * on);
            }
            newer = older;
        }
        back
    }

    /// The furthest back the path reaches, ms.
    pub fn reach(&self) -> u32 {
        self.knots[self.len - 1].ms
    }
}

/// A place's state of the confirmed view in a world: its player's ring and
/// the age in force for its shots. A block of the place's player state,
/// written only in a match whose [`View`] is [`View::Confirmed`]: in every
/// history item, the hash and an uploaded world of such a match, so a late
/// joiner or a resynced game holds it from its first tick.
///
/// Its bytes ([`Record::SIZE`], little endian):
///
/// ```text
///  0      version, 1
///  1      the ring's mask: bit s set = slot s holds a root (bits 4..=7 zero)
///  2+16s  slot s: u32 the root's time (a grid time whose slot is s),
///         f32 x, y, z (finite); an empty slot is 16 zero bytes
/// 66      the declared age's state: 0 never (67..=72 zero), 1 since
/// 67      the age before, ms (a level: 0, 15, .. 150)
/// 68      the age now, ms (a level)
/// 69      u32 the time it is in force after
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Record {
    pub ring: Ring,
    pub declared: Declared,
}

/// Why bytes are no record: what [`Record::encode`] never writes, or what no
/// world of time `now` holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Version(u8),
    /// A slot the ring does not have.
    Mask(u8),
    /// An empty slot whose bytes are not zeros.
    EmptySlot { slot: u8 },
    /// A root's time off the grid, in another slot than its own, or after
    /// the world's.
    RootTime { slot: u8 },
    /// A root's coordinate that is no finite number.
    RootPlace { slot: u8 },
    /// No such state of the declared age, or bytes after "never".
    Declared(u8),
    /// An age that is no level.
    Age { ms: u8 },
    /// In force after a time later than the world's.
    DeclaredTime,
}

impl Record {
    pub const EMPTY: Record = Record { ring: Ring::EMPTY, declared: Declared::Never };
    /// The block's tag in a player's state (0x53..=0x56 are others').
    pub const TAG: u8 = 0x57;
    pub const VERSION: u8 = 1;
    pub const SIZE: usize = 2 + RING * 16 + 7;
    const DECLARED_AT: usize = 2 + RING * 16;

    pub fn encode(&self) -> [u8; Self::SIZE] {
        let mut out = [0; Self::SIZE];
        out[0] = Self::VERSION;
        for (slot, root) in self.ring.0.iter().enumerate() {
            let Some(root) = root else { continue };
            out[1] |= 1 << slot;
            let at = 2 + slot * 16;
            out[at..at + 4].copy_from_slice(&root.at.0.to_le_bytes());
            for (n, v) in root.feet.iter().enumerate() {
                out[at + 4 + 4 * n..at + 8 + 4 * n].copy_from_slice(&v.to_bits().to_le_bytes());
            }
        }
        if let Declared::Since { before, now, at } = self.declared {
            let d = Self::DECLARED_AT;
            out[d] = 1;
            out[d + 1] = before.age().0;
            out[d + 2] = now.age().0;
            out[d + 3..d + 7].copy_from_slice(&at.0.to_le_bytes());
        }
        out
    }

    /// The record of a world whose time is `now`: the bytes
    /// [`Record::encode`] writes at or before that time, and no others.
    pub fn decode(bytes: &[u8; Self::SIZE], now: Time) -> Result<Record, Fault> {
        if bytes[0] != Self::VERSION {
            return Err(Fault::Version(bytes[0]));
        }
        if bytes[1] >> RING != 0 {
            return Err(Fault::Mask(bytes[1]));
        }
        let u32_at = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let mut ring = Ring::EMPTY;
        for (index, root) in ring.0.iter_mut().enumerate() {
            let (at, slot) = (2 + index * 16, index as u8);
            if bytes[1] >> index & 1 == 0 {
                if bytes[at..at + 16].iter().any(|&b| b != 0) {
                    return Err(Fault::EmptySlot { slot });
                }
                continue;
            }
            let time = Time(u32_at(at));
            if !time.on_grid() || time.slot() != index || now.since(time).is_none() {
                return Err(Fault::RootTime { slot });
            }
            let feet: Vec3 = core::array::from_fn(|n| f32::from_bits(u32_at(at + 4 + 4 * n)));
            if !feet.iter().all(|v| v.is_finite()) {
                return Err(Fault::RootPlace { slot });
            }
            *root = Some(Root { at: time, feet });
        }
        let d = Self::DECLARED_AT;
        let level = |ms: u8| Level::of_ms(u32::from(ms)).ok_or(Fault::Age { ms });
        let declared = match bytes[d] {
            0 if bytes[d + 1..].iter().all(|&b| b == 0) => Declared::Never,
            1 => {
                let at = Time(u32_at(d + 3));
                if now.since(at).is_none() {
                    return Err(Fault::DeclaredTime);
                }
                Declared::Since { before: level(bytes[d + 1])?, now: level(bytes[d + 2])?, at }
            }
            state => return Err(Fault::Declared(state)),
        };
        Ok(Record { ring, declared })
    }
}

#[cfg(test)]
mod tests;
