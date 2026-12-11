//! The hit report's trial block of tag 1: what a game counted in a match
//! that plays the confirmed view (`docs/notes/confirmed-view-trial.md`,
//! "What the trial counts"; exe patch 324 counts them, `confirmed_view/
//! counts.rs`). Every count is the game's own: of what it showed and of the
//! shots its player fired or took.
//!
//! ```text
//! shown against final over the level, 5 classes (jump or fall, reversal, abrupt
//!   stop, crouch change, the rest): 5 x u24 ticks by mm (to 50, 100, 200, 400,
//!   over)  u32 mm sum                                                          5 x 19 = 95
//! u16 the greatest of them, mm                                                          2
//! shown under the final place: 3 x u24 ticks by mm under it (over 100 to 200,
//!   to 400, over)                                                                       9
//! shown from a root that later moved 1 cm or more: u24 ticks  u24 cm sum                 6
//! steps of a drawn place beyond smooth motion (over 3 to 5, over 5 to 10, over
//!   10 cm), by what happened in the frame: a late input moved his ring 3 x u16,
//!   the shown age changed 3 x u16, a ring knot crossed 3 x u24, any other 3 x u24       30
//! 11 x u16 seconds the others were shown at each age level (0, 15, .. 150 ms)           22
//! rewound hits, the player shooting and the player hit apart:
//!   10 x u16 hits by the level of the age applied (15, 30, .. 150 ms)
//!   u24 ms sum of the ages their shooters had declared
//!   5 x u16 hits by mm from where the target was (the same edges)  u24 mm sum
//!   u16 behind cover
//!   of them, the target's own age 30 ms or more under the one his shooter
//!   declared: u16 hits  u24 mm sum  u16 behind cover                           2 x 45 = 90
//! ```
//! Little-endian, [`SIZE`] bytes of the block's 255.
//!
//! A part stops counting whole at its most ([`MAX_TICKS`] ticks of a class,
//! [`MAX_HITS`] hits of a side, [`MAX_SECONDS`]), so its numbers stay each
//! other's: a count at its most says "at least". A step count stops at its
//! own most. A distance is counted as [`MAX_MM`] at most. The parse refuses
//! a block no such counting makes: a count over its most, a part's counts
//! that disagree (a sum its bins cannot make, the greatest outside the
//! highest bin, more ticks under or moved than ticks, hits by level and by
//! distance that differ, declared ages under the applied, more behind cover
//! than hits).
//!
//! Not in the block, for its room: the 2 cm bin, a greatest for each class,
//! the ticks shown over the final place, the frames the steps are of (a tick
//! is 50 ms of a drawn player: the ticks tell the time), the hits by the
//! level declared (their sum is kept), the match's cap and share (the
//! server knows its match). The markers with no kept hit and the kept hits
//! with no marker are the report's own counts, in every match.

pub use rewind::{Age, Level};

/// The block's bytes.
pub const SIZE: usize = 254;
/// Ticks of a class, or a kind of frame's steps, at most: 19 players a tick
/// for seven hours.
pub const MAX_TICKS: u32 = 10_000_000;
/// Hits of a side at most.
pub const MAX_HITS: u16 = 50_000;
/// The seconds of all levels at most.
pub const MAX_SECONDS: u16 = 50_000;
/// A distance at most, mm; a longer one is counted as this.
pub const MAX_MM: u32 = 60_000;
/// A sum kept in three bytes at most.
const MAX_U24: u32 = 0xFF_FFFF;
/// The distance bins: up to each edge, mm, and one over the last.
pub const BINS: usize = 5;
pub const EDGES_MM: [u32; BINS - 1] = [50, 100, 200, 400];
/// A frame's step beyond smooth motion is counted over each of these, mm.
pub const STEPS: usize = 3;
pub const STEP_EDGES_MM: [u32; STEPS] = [30, 50, 100];
/// A place shown under the final one is counted over each of these, mm.
pub const UNDER_EDGES_MM: [u32; 3] = [100, 200, 400];
/// A root moved by a late input is counted from this far, mm.
pub const MOVED_MM: u32 = 10;
/// A target whose own age is this much under the one his shooter declared,
/// ms, or more, is counted apart.
pub const LOWER_MS: u32 = 30;
/// The age levels: 0, 15, .. 150 ms; a rewound hit's is over 0.
pub const LEVELS: usize = Level::COUNT as usize;

/// The level's number, 0..[`LEVELS`].
fn level_index(level: Level) -> usize {
    (level.age().ms() / Level::STEP_MS) as usize
}

/// The count over the highest of `edges` that `mm` is over: its slot.
fn over(edges: &[u32], mm: u32) -> Option<usize> {
    edges.iter().rposition(|&edge| mm > edge)
}

fn bin(mm: u32) -> usize {
    EDGES_MM.iter().take_while(|&&edge| mm > edge).count()
}

/// Whether `sum` (kept to `most`) can be the sum of the samples `bins`
/// counts, none over `greatest`.
fn sum_fits(bins: impl Iterator<Item = u32>, sum: u32, greatest: u32, most: u32) -> bool {
    let (mut low, mut high, mut floor) = (0u64, 0u64, 0u64);
    for (count, edge) in bins.zip(EDGES_MM.iter().map(|&edge| Some(edge)).chain([None])) {
        let top = edge.map_or(greatest, |edge| edge.min(greatest));
        low = low.saturating_add(u64::from(count).saturating_mul(floor));
        high = high.saturating_add(u64::from(count).saturating_mul(u64::from(top)));
        floor = edge.map_or(floor, |edge| u64::from(edge).saturating_add(1));
    }
    let (sum, most) = (u64::from(sum), u64::from(most));
    low.min(most) <= sum && sum <= high.min(most)
}

/// What a shown player finally did around a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    JumpOrFall,
    Reversal,
    Stop,
    Crouch,
    Rest,
}

impl Class {
    pub const ALL: [Class; 5] = [Class::JumpOrFall, Class::Reversal, Class::Stop, Class::Crouch, Class::Rest];

    pub fn word(self) -> &'static str {
        match self {
            Class::JumpOrFall => "jump",
            Class::Reversal => "reversal",
            Class::Stop => "stop",
            Class::Crouch => "crouch",
            Class::Rest => "rest",
        }
    }
}

/// What happened to a drawn player's place between two frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// A late input moved a root of his ring.
    Late,
    /// The age he is shown at changed.
    Age,
    /// The shown time crossed a knot of his ring.
    Knot,
    Other,
}

impl Frame {
    pub const ALL: [Frame; 4] = [Frame::Late, Frame::Age, Frame::Knot, Frame::Other];

    pub fn word(self) -> &'static str {
        match self {
            Frame::Late => "late",
            Frame::Age => "age",
            Frame::Knot => "knot",
            Frame::Other => "other",
        }
    }
}

/// Which end of a rewound hit the game's player was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Shooting,
    Hit,
}

impl Side {
    pub const ALL: [Side; 2] = [Side::Shooting, Side::Hit];

    pub fn word(self) -> &'static str {
        match self {
            Side::Shooting => "shooting",
            Side::Hit => "hit",
        }
    }
}

/// A class's ticks by how far over the level the shown place was from the
/// final one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spread {
    bins: [u32; BINS],
    sum_mm: u32,
}

impl Spread {
    const EMPTY: Spread = Spread { bins: [0; BINS], sum_mm: 0 };

    pub fn bins(&self) -> [u32; BINS] {
        self.bins
    }

    pub fn ticks(&self) -> u32 {
        self.bins.iter().fold(0, |sum, &n| sum.saturating_add(n))
    }

    pub fn sum_mm(&self) -> u32 {
        self.sum_mm
    }

    fn highest(&self) -> Option<usize> {
        self.bins.iter().rposition(|&n| n > 0)
    }

    /// None of its ticks over `greatest`.
    fn fits(&self, greatest: u32) -> bool {
        self.ticks() <= MAX_TICKS && sum_fits(self.bins.iter().copied(), self.sum_mm, greatest, u32::MAX)
    }

    fn write(&self, out: &mut Out<'_>) -> Option<()> {
        for &n in &self.bins {
            out.u24(n)?;
        }
        out.put(self.sum_mm.to_le_bytes())
    }

    fn read(bytes: &mut In<'_>) -> Option<Spread> {
        let mut bins = [0; BINS];
        for slot in &mut bins {
            *slot = bytes.u24()?;
        }
        Some(Spread { bins, sum_mm: bytes.u32()? })
    }
}

/// The ticks a player was shown from a root a late input moved afterwards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub ticks: u32,
    pub sum_cm: u32,
}

impl Moved {
    fn add(&mut self, mm: u32) {
        self.ticks = self.ticks.saturating_add(1);
        self.sum_cm = self.sum_cm.saturating_add(mm.min(MAX_MM) / 10).min(MAX_U24);
    }

    /// Each a centimetre or more and [`MAX_MM`] at most.
    fn fits(self) -> bool {
        let most = u64::from(self.ticks).saturating_mul(u64::from(MAX_MM / 10)).min(u64::from(MAX_U24));
        self.ticks.min(MAX_U24) <= self.sum_cm && u64::from(self.sum_cm) <= most
    }
}

/// The steps of drawn places beyond smooth motion, by what happened in the
/// frame: over 3 to 5, over 5 to 10 and over 10 cm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    late: [u16; STEPS],
    age: [u16; STEPS],
    knot: [u32; STEPS],
    other: [u32; STEPS],
}

impl Steps {
    const EMPTY: Steps = Steps { late: [0; STEPS], age: [0; STEPS], knot: [0; STEPS], other: [0; STEPS] };

    fn add(&mut self, frame: Frame, mm: u32) {
        let Some(step) = over(&STEP_EDGES_MM, mm) else { return };
        let (narrow, wide) = match frame {
            Frame::Late => (self.late.get_mut(step), None),
            Frame::Age => (self.age.get_mut(step), None),
            Frame::Knot => (None, self.knot.get_mut(step)),
            Frame::Other => (None, self.other.get_mut(step)),
        };
        if let Some(slot) = narrow {
            *slot = slot.saturating_add(1);
        }
        if let Some(slot) = wide {
            *slot = slot.saturating_add(1).min(MAX_TICKS);
        }
    }

    pub fn of(&self, frame: Frame) -> [u32; STEPS] {
        match frame {
            Frame::Late => self.late.map(u32::from),
            Frame::Age => self.age.map(u32::from),
            Frame::Knot => self.knot,
            Frame::Other => self.other,
        }
    }

    fn fits(&self) -> bool {
        self.knot.iter().chain(&self.other).all(|&n| n <= MAX_TICKS)
    }
}

/// One rewound hit, as the game's player's side counts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RewoundHit {
    /// The level of the age the target was tested at, over 0: the one his
    /// shooter declared, or less where the match's rule limits it.
    pub level: Level,
    /// The age the shooter had declared: the applied one or more.
    pub declared: Age,
    /// From the place the target was tested at to where he was when the
    /// bullet crossed him, mm.
    pub off_mm: u32,
    /// The level stood between the bullet's start and the struck point of
    /// his body where he was.
    pub behind_cover: bool,
    /// His own age was [`LOWER_MS`] or more under the one his shooter
    /// declared.
    pub target_lower: bool,
}

/// A side's hits of targets whose own age was well under the shooter's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lower {
    pub hits: u16,
    pub sum_mm: u32,
    pub behind_cover: u16,
}

/// A side's rewound hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rewound {
    by_level: [u16; LEVELS - 1],
    declared_ms: u32,
    bins: [u16; BINS],
    sum_mm: u32,
    behind_cover: u16,
    lower: Lower,
}

impl Rewound {
    const EMPTY: Rewound = Rewound {
        by_level: [0; LEVELS - 1],
        declared_ms: 0,
        bins: [0; BINS],
        sum_mm: 0,
        behind_cover: 0,
        lower: Lower { hits: 0, sum_mm: 0, behind_cover: 0 },
    };

    fn add(&mut self, hit: RewoundHit) {
        // an age of 0 is no rewound hit; a declared age under the applied one is no game's
        let applied = hit.level.age().ms();
        let Some(by_level) = level_index(hit.level).checked_sub(1).and_then(|index| self.by_level.get_mut(index)) else { return };
        if hit.declared.ms() < applied || self.bins.iter().fold(0u32, |sum, &n| sum.saturating_add(u32::from(n))) >= u32::from(MAX_HITS) {
            return;
        }
        let mm = hit.off_mm.min(MAX_MM);
        *by_level = by_level.saturating_add(1);
        self.declared_ms = self.declared_ms.saturating_add(hit.declared.ms());
        if let Some(slot) = self.bins.get_mut(bin(mm)) {
            *slot = slot.saturating_add(1);
        }
        self.sum_mm = self.sum_mm.saturating_add(mm).min(MAX_U24);
        self.behind_cover = self.behind_cover.saturating_add(u16::from(hit.behind_cover));
        if hit.target_lower {
            let lower = &mut self.lower;
            lower.hits = lower.hits.saturating_add(1);
            lower.sum_mm = lower.sum_mm.saturating_add(mm).min(MAX_U24);
            lower.behind_cover = lower.behind_cover.saturating_add(u16::from(hit.behind_cover));
        }
    }

    pub fn hits(&self) -> u32 {
        self.bins.iter().fold(0, |sum, &n| sum.saturating_add(u32::from(n)))
    }

    /// The hits by the level of the age applied: 15, 30, .. 150 ms.
    pub fn by_level(&self) -> [u16; LEVELS - 1] {
        self.by_level
    }

    /// The sum of the ages the hits' shooters had declared, ms.
    pub fn declared_ms(&self) -> u32 {
        self.declared_ms
    }

    pub fn bins(&self) -> [u16; BINS] {
        self.bins
    }

    pub fn sum_mm(&self) -> u32 {
        self.sum_mm
    }

    pub fn behind_cover(&self) -> u16 {
        self.behind_cover
    }

    pub fn lower(&self) -> Lower {
        self.lower
    }

    fn fits(&self) -> bool {
        let hits = self.hits();
        let by_level = self.by_level.iter().fold(0u32, |sum, &n| sum.saturating_add(u32::from(n)));
        // each hit's applied level's ms: the least its shooter declared
        let applied_ms = (1u32..).zip(&self.by_level).fold(0u32, |sum, (level, &n)| {
            sum.saturating_add(u32::from(n).saturating_mul(level.saturating_mul(Level::STEP_MS)))
        });
        let lower = self.lower;
        hits <= u32::from(MAX_HITS)
            && by_level == hits
            && applied_ms <= self.declared_ms
            && self.declared_ms <= hits.saturating_mul(Age::MAX.ms())
            && u32::from(self.behind_cover) <= hits
            && sum_fits(self.bins.iter().map(|&n| u32::from(n)), self.sum_mm, MAX_MM, MAX_U24)
            && u32::from(lower.hits) <= hits
            && lower.behind_cover <= lower.hits.min(self.behind_cover)
            && lower.sum_mm <= self.sum_mm
            && u64::from(lower.sum_mm) <= u64::from(lower.hits).saturating_mul(u64::from(MAX_MM))
    }

    fn write(&self, out: &mut Out<'_>) -> Option<()> {
        for &n in &self.by_level {
            out.put(n.to_le_bytes())?;
        }
        out.u24(self.declared_ms)?;
        for &n in &self.bins {
            out.put(n.to_le_bytes())?;
        }
        out.u24(self.sum_mm)?;
        out.put(self.behind_cover.to_le_bytes())?;
        out.put(self.lower.hits.to_le_bytes())?;
        out.u24(self.lower.sum_mm)?;
        out.put(self.lower.behind_cover.to_le_bytes())
    }

    fn read(bytes: &mut In<'_>) -> Option<Rewound> {
        let (mut by_level, mut bins) = ([0; LEVELS - 1], [0; BINS]);
        for slot in &mut by_level {
            *slot = bytes.u16()?;
        }
        let declared_ms = bytes.u24()?;
        for slot in &mut bins {
            *slot = bytes.u16()?;
        }
        let (sum_mm, behind_cover) = (bytes.u24()?, bytes.u16()?);
        let lower = Lower { hits: bytes.u16()?, sum_mm: bytes.u24()?, behind_cover: bytes.u16()? };
        let rewound = Rewound { by_level, declared_ms, bins, sum_mm, behind_cover, lower };
        rewound.fits().then_some(rewound)
    }
}

/// How far from his final place a tick's first frame showed a player, mm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Off {
    /// Over the level (the horizontal distance).
    pub level_mm: u32,
    /// Under the final place (0: at its height or over it).
    pub under_mm: u32,
    /// How far a late input moved the root he was shown from afterwards.
    pub moved_mm: u32,
}

/// What a game counted in a match that plays the confirmed view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counters {
    shown: [Spread; 5],
    greatest_mm: u16,
    under: [u32; 3],
    moved: Moved,
    steps: Steps,
    seconds: [u16; LEVELS],
    rewound: [Rewound; 2],
}

impl Counters {
    /// Nothing counted yet.
    pub const EMPTY: Counters = Counters {
        shown: [Spread::EMPTY; 5],
        greatest_mm: 0,
        under: [0; 3],
        moved: Moved { ticks: 0, sum_cm: 0 },
        steps: Steps::EMPTY,
        seconds: [0; LEVELS],
        rewound: [Rewound::EMPTY; 2],
    };

    /// A tick of a shown player of `class` whose final place is known.
    pub fn shown(&mut self, class: Class, off: Off) {
        let Some(spread) = self.shown.get_mut(class as usize) else { return };
        if spread.ticks() >= MAX_TICKS {
            return;
        }
        let mm = off.level_mm.min(MAX_MM);
        if let Some(slot) = spread.bins.get_mut(bin(mm)) {
            *slot = slot.saturating_add(1);
        }
        spread.sum_mm = spread.sum_mm.saturating_add(mm);
        self.greatest_mm = self.greatest_mm.max(mm as u16);
        if let Some(slot) = over(&UNDER_EDGES_MM, off.under_mm).and_then(|bin| self.under.get_mut(bin)) {
            *slot = slot.saturating_add(1);
        }
        if off.moved_mm >= MOVED_MM {
            self.moved.add(off.moved_mm);
        }
    }

    /// A drawn player's place stepped `mm` beyond smooth motion in a frame
    /// of `frame`.
    pub fn step(&mut self, frame: Frame, mm: u32) {
        self.steps.add(frame, mm);
    }

    /// A second the game showed the others at the age of `level`.
    pub fn second(&mut self, level: Level) {
        let all = self.seconds.iter().fold(0u32, |sum, &n| sum.saturating_add(u32::from(n)));
        if all < u32::from(MAX_SECONDS)
            && let Some(slot) = self.seconds.get_mut(level_index(level))
        {
            *slot = slot.saturating_add(1);
        }
    }

    /// A kept hit tested at an age over 0, the player on `side` of it.
    pub fn rewound(&mut self, side: Side, hit: RewoundHit) {
        if let Some(rewound) = self.rewound.get_mut(side as usize) {
            rewound.add(hit);
        }
    }

    pub fn shown_of(&self, class: Class) -> Spread {
        self.shown.get(class as usize).copied().unwrap_or_default()
    }

    /// The ticks of every class.
    pub fn ticks(&self) -> u32 {
        self.shown.iter().fold(0, |sum, spread| sum.saturating_add(spread.ticks()))
    }

    /// The greatest distance over the level of any tick, mm.
    pub fn greatest_mm(&self) -> u16 {
        self.greatest_mm
    }

    /// The ticks shown over 100 to 200, over 200 to 400 and over 400 mm
    /// under the final place.
    pub fn under(&self) -> [u32; 3] {
        self.under
    }

    pub fn moved(&self) -> Moved {
        self.moved
    }

    pub fn steps(&self) -> Steps {
        self.steps
    }

    /// The seconds at each age level: 0, 15, .. 150 ms.
    pub fn seconds(&self) -> [u16; LEVELS] {
        self.seconds
    }

    pub fn rewound_of(&self, side: Side) -> Rewound {
        self.rewound.get(side as usize).copied().unwrap_or_default()
    }

    fn fits(&self) -> bool {
        let greatest = u32::from(self.greatest_mm);
        let highest = self.shown.iter().filter_map(Spread::highest).max();
        let ticks = u64::from(self.ticks());
        let under = self.under.iter().fold(0u64, |sum, &n| sum.saturating_add(u64::from(n)));
        let seconds = self.seconds.iter().fold(0u32, |sum, &n| sum.saturating_add(u32::from(n)));
        greatest <= MAX_MM
            && highest.map_or(greatest == 0, |highest| highest == bin(greatest))
            && self.shown.iter().all(|spread| spread.fits(greatest))
            && under <= ticks
            && self.moved.fits()
            && u64::from(self.moved.ticks) <= ticks
            && self.steps.fits()
            && seconds <= u32::from(MAX_SECONDS)
    }

    pub(super) fn write(&self, out: &mut [u8]) -> Option<usize> {
        let mut out = Out(out.get_mut(..SIZE)?);
        for spread in &self.shown {
            spread.write(&mut out)?;
        }
        out.put(self.greatest_mm.to_le_bytes())?;
        for &n in &self.under {
            out.u24(n)?;
        }
        out.u24(self.moved.ticks)?;
        out.u24(self.moved.sum_cm)?;
        for &n in self.steps.late.iter().chain(&self.steps.age) {
            out.put(n.to_le_bytes())?;
        }
        for &n in self.steps.knot.iter().chain(&self.steps.other) {
            out.u24(n)?;
        }
        for &n in &self.seconds {
            out.put(n.to_le_bytes())?;
        }
        for rewound in &self.rewound {
            rewound.write(&mut out)?;
        }
        out.0.is_empty().then_some(SIZE)
    }

    /// Exactly a block a game's counting makes.
    pub(super) fn parse(bytes: &[u8]) -> Option<Counters> {
        if bytes.len() != SIZE {
            return None;
        }
        let mut bytes = In(bytes);
        let mut counters = Counters::EMPTY;
        for slot in &mut counters.shown {
            *slot = Spread::read(&mut bytes)?;
        }
        counters.greatest_mm = bytes.u16()?;
        for slot in &mut counters.under {
            *slot = bytes.u24()?;
        }
        counters.moved = Moved { ticks: bytes.u24()?, sum_cm: bytes.u24()? };
        for slot in counters.steps.late.iter_mut().chain(&mut counters.steps.age) {
            *slot = bytes.u16()?;
        }
        for slot in counters.steps.knot.iter_mut().chain(&mut counters.steps.other) {
            *slot = bytes.u24()?;
        }
        for slot in &mut counters.seconds {
            *slot = bytes.u16()?;
        }
        for slot in &mut counters.rewound {
            *slot = Rewound::read(&mut bytes)?;
        }
        (bytes.0.is_empty() && counters.fits()).then_some(counters)
    }
}

/// The bytes left to write.
struct Out<'a>(&'a mut [u8]);

impl Out<'_> {
    fn put<const N: usize>(&mut self, bytes: [u8; N]) -> Option<()> {
        let (head, rest) = core::mem::take(&mut self.0).split_first_chunk_mut::<N>()?;
        *head = bytes;
        self.0 = rest;
        Some(())
    }

    fn u24(&mut self, value: u32) -> Option<()> {
        let [a, b, c, top] = value.to_le_bytes();
        (top == 0).then_some(())?;
        self.put([a, b, c])
    }
}

/// The bytes left to read.
struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    fn u24(&mut self) -> Option<u32> {
        self.take::<3>().map(|[a, b, c]| u32::from_le_bytes([a, b, c, 0]))
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::vec::Vec;

    fn level(ms: u32) -> Level {
        Level::of_ms(ms).unwrap()
    }

    fn age(ms: u32) -> Age {
        Age::new(ms).unwrap()
    }

    fn off(level_mm: u32) -> Off {
        Off { level_mm, under_mm: 0, moved_mm: 0 }
    }

    /// A match's counters with something in every part.
    pub(crate) fn counted() -> Counters {
        let mut c = Counters::EMPTY;
        for (class, mm) in [(Class::Rest, 3), (Class::Rest, 51), (Class::Rest, 50), (Class::Stop, 130)] {
            c.shown(class, off(mm));
        }
        c.shown(Class::JumpOrFall, Off { level_mm: 450, under_mm: 230, moved_mm: 0 });
        c.shown(Class::Reversal, Off { level_mm: 90, under_mm: 100, moved_mm: 35 });
        c.shown(Class::Crouch, Off { level_mm: 7, under_mm: 0, moved_mm: 9 });
        for (frame, mm) in [(Frame::Knot, 31), (Frame::Knot, 30), (Frame::Late, 120), (Frame::Age, 75), (Frame::Other, 0)] {
            c.step(frame, mm);
        }
        for ms in [0, 0, 90, 90, 90, 150] {
            c.second(level(ms));
        }
        let hit = RewoundHit { level: level(90), declared: age(120), off_mm: 55, behind_cover: false, target_lower: true };
        c.rewound(Side::Shooting, hit);
        c.rewound(Side::Shooting, RewoundHit { level: level(15), declared: age(15), off_mm: 0, target_lower: false, ..hit });
        c.rewound(Side::Hit, RewoundHit { level: level(150), declared: age(150), off_mm: 260, behind_cover: true, ..hit });
        c
    }

    fn bytes(c: &Counters) -> Vec<u8> {
        let mut out = [0; SIZE];
        assert_eq!(c.write(&mut out), Some(SIZE));
        out.to_vec()
    }

    #[test]
    fn counting_fills_the_parts() {
        let c = counted();
        let rest = c.shown_of(Class::Rest);
        assert_eq!((rest.bins(), rest.sum_mm()), ([2, 1, 0, 0, 0], 104));
        assert_eq!(c.shown_of(Class::JumpOrFall).bins(), [0, 0, 0, 0, 1]);
        assert_eq!(c.shown_of(Class::Stop).bins(), [0, 0, 1, 0, 0]);
        assert_eq!((c.ticks(), c.greatest_mm()), (7, 450));
        assert_eq!(c.under(), [0, 1, 0], "23 cm under; 10 cm is not over 10");
        assert_eq!(c.moved(), Moved { ticks: 1, sum_cm: 3 }, "a root moved under a centimetre is not counted");
        let steps = c.steps();
        assert_eq!((steps.of(Frame::Knot), steps.of(Frame::Late), steps.of(Frame::Age), steps.of(Frame::Other)),
                   ([1, 0, 0], [0, 0, 1], [0, 1, 0], [0, 0, 0]));
        assert_eq!(c.seconds(), [2, 0, 0, 0, 0, 0, 3, 0, 0, 0, 1]);
        let shooting = c.rewound_of(Side::Shooting);
        assert_eq!((shooting.by_level(), shooting.declared_ms()), ([1, 0, 0, 0, 0, 1, 0, 0, 0, 0], 135));
        assert_eq!((shooting.bins(), shooting.sum_mm(), shooting.behind_cover()), ([1, 1, 0, 0, 0], 55, 0));
        assert_eq!(shooting.lower(), Lower { hits: 1, sum_mm: 55, behind_cover: 0 });
        let hit = c.rewound_of(Side::Hit);
        assert_eq!((hit.hits(), hit.by_level()[9], hit.bins()[3], hit.behind_cover()), (1, 1, 1, 1));
        assert_eq!(hit.lower(), Lower { hits: 1, sum_mm: 260, behind_cover: 1 });
        // an age of 0 is no rewound hit, nor one declared under the age applied
        let mut c = counted();
        let none = RewoundHit { level: Level::ZERO, declared: age(0), off_mm: 5, behind_cover: false, target_lower: false };
        c.rewound(Side::Hit, none);
        c.rewound(Side::Hit, RewoundHit { level: level(90), declared: age(75), ..none });
        assert_eq!(c, counted());
    }

    #[test]
    fn a_block_round_trips() {
        for c in [Counters::EMPTY, counted()] {
            let b = bytes(&c);
            assert_eq!(b.len(), SIZE);
            assert_eq!(Counters::parse(&b), Some(c));
        }
        assert!(bytes(&Counters::EMPTY).iter().all(|&b| b == 0));
    }

    #[test]
    fn a_part_stops_at_its_most() {
        let mut c = Counters::EMPTY;
        c.shown[4] = Spread { bins: [MAX_TICKS - 1, 0, 0, 0, 0], sum_mm: 0 };
        c.shown(Class::Rest, Off { level_mm: 70_000, under_mm: 70_000, moved_mm: 70_000 });
        let full = c;
        assert_eq!((c.shown_of(Class::Rest).bins(), c.shown_of(Class::Rest).sum_mm(), c.greatest_mm()),
                   ([MAX_TICKS - 1, 0, 0, 0, 1], 60_000, 60_000));
        assert_eq!((c.under(), c.moved()), ([0, 0, 1], Moved { ticks: 1, sum_cm: 6000 }));
        c.shown(Class::Rest, Off { level_mm: 5, under_mm: 500, moved_mm: 500 });
        assert_eq!(c, full, "a class at its most counts nothing more, under or moved either");
        assert!(full.fits());
        // a sum past its four bytes stays there, and fits
        let mut long = Counters::EMPTY;
        long.shown[0] = Spread { bins: [0, 0, 0, 0, 80_000], sum_mm: u32::MAX - 10 };
        long.greatest_mm = 60_000;
        long.shown(Class::JumpOrFall, off(60_000));
        assert!(long.shown_of(Class::JumpOrFall).sum_mm() == u32::MAX && long.fits());
        let mut steps = Steps { late: [0, 0, u16::MAX - 1], knot: [MAX_TICKS - 1, 0, 0], ..Steps::EMPTY };
        for _ in 0..3 {
            steps.add(Frame::Late, 200);
            steps.add(Frame::Knot, 40);
        }
        assert!(steps.of(Frame::Late) == [0, 0, 65_535] && steps.of(Frame::Knot) == [MAX_TICKS, 0, 0] && steps.fits());
        let mut moved = Moved { ticks: 3000, sum_cm: MAX_U24 - 1 };
        moved.add(900);
        assert!(moved == Moved { ticks: 3001, sum_cm: MAX_U24 } && moved.fits());
        let mut seconds = Counters::EMPTY;
        seconds.seconds[0] = MAX_SECONDS - 1;
        seconds.second(level(30));
        seconds.second(level(30));
        assert!(seconds.seconds()[2] == 1 && seconds.fits());
        let mut rewound = Rewound::EMPTY;
        let hit = RewoundHit { level: level(45), declared: age(150), off_mm: 90_000, behind_cover: true, target_lower: true };
        for _ in 0..u32::from(MAX_HITS) + 5 {
            rewound.add(hit);
        }
        assert_eq!((rewound.hits(), rewound.by_level()[2], rewound.behind_cover()), (50_000, MAX_HITS, MAX_HITS));
        assert_eq!((rewound.sum_mm(), rewound.declared_ms()), (MAX_U24, 7_500_000));
        assert_eq!(rewound.lower(), Lower { hits: MAX_HITS, sum_mm: MAX_U24, behind_cover: MAX_HITS });
        assert!(rewound.fits());
    }

    /// Where the parts are in the block.
    const JUMP: usize = 0;
    const REST: usize = 4 * 19;
    const GREATEST: usize = 5 * 19;
    const UNDER: usize = GREATEST + 2;
    const MOVED: usize = UNDER + 9;
    const STEPS_AT: usize = MOVED + 6;
    const SECONDS: usize = STEPS_AT + 30;
    const SHOOTING: usize = SECONDS + 22;
    const HIT: usize = SHOOTING + 45;
    const _: () = assert!(HIT + 45 == SIZE);

    #[test]
    fn every_broken_bound_is_refused() {
        let good = bytes(&counted());
        let u24 = |n: u32| -> [u8; 3] { n.to_le_bytes()[..3].try_into().unwrap() };
        let refused = |what: &str, change: &dyn Fn(&mut Vec<u8>)| {
            let mut b = good.clone();
            change(&mut b);
            assert_eq!(Counters::parse(&b), None, "{what}");
        };
        let read = |what: &str, change: &dyn Fn(&mut Vec<u8>)| {
            let mut b = good.clone();
            change(&mut b);
            assert!(Counters::parse(&b).is_some(), "{what}");
        };
        refused("short", &|b| b.truncate(SIZE - 1));
        refused("long", &|b| b.push(0));
        // the rest's ticks: 2 to 50 mm, 1 to 100, sum 104
        refused("ticks over their most", &|b| b[REST..REST + 3].copy_from_slice(&u24(MAX_TICKS + 1)));
        refused("a sum under its bins' least", &|b| b[REST + 15] = 50);
        refused("a sum over its bins' most", &|b| b[REST + 15] = 201);
        read("the most its bins make", &|b| b[REST + 15] = 200);
        // the greatest: 450, the jump's one tick over 400
        refused("a greatest under the highest bin", &|b| b[GREATEST..GREATEST + 2].copy_from_slice(&400u16.to_le_bytes()));
        refused("a greatest under a tick's sum", &|b| b[GREATEST..GREATEST + 2].copy_from_slice(&449u16.to_le_bytes()));
        refused("a greatest over the most", &|b| {
            b[JUMP + 15..JUMP + 19].copy_from_slice(&60_001u32.to_le_bytes());
            b[GREATEST..GREATEST + 2].copy_from_slice(&60_001u16.to_le_bytes());
        });
        read("the most a distance is", &|b| {
            b[JUMP + 15..JUMP + 19].copy_from_slice(&60_000u32.to_le_bytes());
            b[GREATEST..GREATEST + 2].copy_from_slice(&60_000u16.to_le_bytes());
        });
        refused("a greatest with no tick", &|b| {
            b[..GREATEST].fill(0);
            b[UNDER..STEPS_AT].fill(0);
        });
        read("no tick and no greatest", &|b| {
            b[..UNDER].fill(0);
            b[UNDER..STEPS_AT].fill(0);
        });
        // under: 1 of 7 ticks; moved: 1 tick, 3 cm
        refused("more ticks under than ticks", &|b| b[UNDER] = 7);
        read("as many under as ticks", &|b| b[UNDER] = 6);
        refused("a moved sum under a centimetre a tick", &|b| b[MOVED + 3] = 0);
        refused("a moved sum over the most a tick", &|b| b[MOVED + 3..MOVED + 6].copy_from_slice(&u24(6001)));
        refused("more moved ticks than ticks", &|b| {
            b[MOVED] = 8;
            b[MOVED + 3] = 8;
        });
        // steps: a kind of frame's over their most (the knot's first)
        refused("steps over their most", &|b| b[STEPS_AT + 12..STEPS_AT + 15].copy_from_slice(&u24(MAX_TICKS + 1)));
        // seconds: 6
        refused("seconds over their most", &|b| b[SECONDS + 2..SECONDS + 4].copy_from_slice(&MAX_SECONDS.to_le_bytes()));
        // shooting: levels 15 and 90, declared 135 ms, bins 1 and 1, sum 55, no cover, lower 1 hit of 55 mm
        refused("hits by level and by distance that differ", &|b| b[SHOOTING] = 2);
        refused("declared ages under the applied", &|b| b[SHOOTING + 20] = 104);
        read("declared ages the applied", &|b| b[SHOOTING + 20] = 105);
        refused("declared ages over the most", &|b| b[SHOOTING + 20..SHOOTING + 23].copy_from_slice(&u24(301)));
        refused("a sum its bins cannot make", &|b| b[SHOOTING + 33] = 151);
        refused("more behind cover than hits", &|b| b[SHOOTING + 36] = 3);
        refused("more lower hits than hits", &|b| b[SHOOTING + 38] = 3);
        refused("a lower sum over the side's", &|b| b[SHOOTING + 40] = 56);
        refused("more lower hits behind cover than behind cover", &|b| b[SHOOTING + 43] = 1);
        refused("a lower sum with no lower hit", &|b| b[SHOOTING + 38] = 0);
        refused("hits over their most", &|b| {
            b[HIT..HIT + 45].fill(0);
            b[HIT..HIT + 2].copy_from_slice(&(MAX_HITS + 1).to_le_bytes());
            b[HIT + 20..HIT + 23].copy_from_slice(&u24(u32::from(MAX_HITS + 1) * 15));
            b[HIT + 23..HIT + 25].copy_from_slice(&(MAX_HITS + 1).to_le_bytes());
        });
        read("hits at their most", &|b| {
            b[HIT..HIT + 45].fill(0);
            b[HIT..HIT + 2].copy_from_slice(&MAX_HITS.to_le_bytes());
            b[HIT + 20..HIT + 23].copy_from_slice(&u24(u32::from(MAX_HITS) * 15));
            b[HIT + 23..HIT + 25].copy_from_slice(&MAX_HITS.to_le_bytes());
        });
        assert_eq!(Counters::parse(&good), Some(counted()));
    }
}
