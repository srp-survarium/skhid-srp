//! A clip as poses read it: for each of its bones nine channels, each a number over the clip's time, a cubic between every two
//! knots. [`crate::cook`] makes it of a clip's file when that is loaded.
//!
//! It is laid out for a pose, which wants six or nine channels of every bone at one moment. Of the 420 drawn channels of a
//! body's clip 308 never change, 37 are one cubic and 75 are more, 64 each. So there are three kinds, in arrays that are
//! read from one end to the other, four channels at a time:
//!
//! - **still**: one number a channel, those of four bones side by side ([`crate::lanes::Rows`]);
//! - **lone**: a channel of one cubic from the clip's start on, the coefficients of four channels in one line of 64 bytes;
//! - **more**: records of a knot and the cubic from there on, one channel's behind the other's. The guide has for every second
//!   frame or so which record of each channel holds then, so nobody searches for it.
//!
//! The bones stand in the order in which a skeleton counts a clip's tracks: a bone's `track` is its row, in every clip of its
//! skeleton. The game's own code still reads how long a clip is and its lists of marks, and finds them where it always did
//! ([`head`]).

use engine_math::Vec3;

use crate::lanes::{LANES, Lanes, turned_over, words};
use crate::lexeme::Interval;

/// A clip's time is in frames; the engine asks in seconds.
pub const FRAMES_A_SECOND: f32 = 30.0;
pub const SECONDS_A_FRAME: f32 = 1.0 / FRAMES_A_SECOND;

/// A bone's channels: its place and its turn (Euler angles), which everybody asks for, and then its scale.
pub(crate) const CHANNELS: usize = DRAWN + SIZED;
pub(crate) const DRAWN: usize = 6;
pub(crate) const SIZED: usize = 3;

/// Little-endian, wherever they lie.
type Word = [u8; 4];
pub(crate) type Half = [u8; 2];
/// A knot and the cubic from there on, its constant first.
type Record = [Word; RECORD_WORDS];
pub(crate) const RECORD_WORDS: usize = 5;

/// What stands in front, by the word. Native code (docs/notes/animation-resources.md) reads LISTS and LISTS_AT; and how
/// long the clip is from its first channel as the original had it: LENGTH_AT leads there, to how many knots it has and to
/// where its memory is from there on, 16 bytes for each knot and then the knots.
pub(crate) mod head {
    pub const ROWS: usize = 0;
    pub const SLOTS: usize = 1;
    /// How many lists of marks, and where they are from this word on.
    pub const LISTS: usize = 2;
    pub const LISTS_AT: usize = 3;
    pub const RECORDS: usize = 4;
    pub const LENGTH_AT: usize = 5;
    pub const KIND: usize = 6;
    /// That channel: two knots, whose memory begins here. What it has before the knots nobody reads, so our numbers are there.
    pub const KNOTS: usize = 7;
    /// Fours of channels, the drawn ones and the sizes.
    pub const LONE: [usize; 2] = [9, 10];
    pub const MORE: [usize; 2] = [11, 12];
    /// The row of the file's first bone, which moves an object.
    pub const MOVES: usize = 13;
    pub const FIRST: usize = 15;
    pub const LAST: usize = 16;
    pub const PACE: usize = 17;
    pub const WORDS: usize = 19;

    /// The game puts a clip 34h bytes behind a multiple of 128 of its arena: if that begins on a line of 64, so do the arrays.
    const _: () = assert!(FIRST == KNOTS + 2 * 4 && LAST == FIRST + 1 && (0x34 + 4 * WORDS).is_multiple_of(64));
}

/// How many a clip has of everything. Its arrays lie one behind the other, so this says where each of them is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shape {
    pub(crate) rows: usize,
    /// Fours of channels, the drawn ones and the sizes.
    pub(crate) lone: [usize; 2],
    pub(crate) more: [usize; 2],
    pub(crate) slots: usize,
    pub(crate) records: usize,
}

/// The arrays of the drawn channels, or of the sizes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Part<T> {
    pub(crate) lone: T,
    pub(crate) still: T,
    /// Which of the still numbers' places each of the lone channels has, and each of those of more cubics.
    pub(crate) lone_at: T,
    pub(crate) more_at: T,
}

pub(crate) struct Arrays<T> {
    pub(crate) drawn: Part<T>,
    pub(crate) sized: Part<T>,
    pub(crate) guide: T,
    pub(crate) records: T,
}

impl Shape {
    /// The bones' rows by fours.
    pub(crate) fn fours(self) -> usize {
        self.rows.div_ceil(LANES)
    }

    /// How many fours the guide has for a slot.
    pub(crate) fn guided(self) -> usize {
        self.more[0] + self.more[1]
    }

    /// One row more than there are slots: what the last one ends with.
    pub(crate) fn guide_bytes(self) -> usize {
        (self.slots + 1) * self.guided() * size_of::<[Half; LANES]>()
    }

    pub(crate) fn record_bytes(self) -> usize {
        self.records * size_of::<Record>()
    }

    /// All that follows the head, `cut` in this order. Vectors come first, so each of them is on 16 bytes if the first is.
    pub(crate) fn cut<T>(self, all: T, mut cut: impl FnMut(T, usize) -> (T, T)) -> Arrays<T> {
        const NUMBERS: usize = size_of::<[Word; LANES]>();
        const PLACES: usize = size_of::<[Half; LANES]>();
        let still = self.fours() * NUMBERS;
        let (drawn_lone, rest) = cut(all, self.lone[0] * 4 * NUMBERS);
        let (drawn_still, rest) = cut(rest, still * DRAWN);
        let (sized_lone, rest) = cut(rest, self.lone[1] * 4 * NUMBERS);
        let (sized_still, rest) = cut(rest, still * SIZED);
        let (drawn_lone_at, rest) = cut(rest, self.lone[0] * PLACES);
        let (drawn_more_at, rest) = cut(rest, self.more[0] * PLACES);
        let (sized_lone_at, rest) = cut(rest, self.lone[1] * PLACES);
        let (sized_more_at, rest) = cut(rest, self.more[1] * PLACES);
        let (guide, rest) = cut(rest, self.guide_bytes());
        let (records, _) = cut(rest, self.record_bytes());
        Arrays {
            drawn: Part { lone: drawn_lone, still: drawn_still, lone_at: drawn_lone_at, more_at: drawn_more_at },
            sized: Part { lone: sized_lone, still: sized_still, lone_at: sized_lone_at, more_at: sized_more_at },
            guide,
            records,
        }
    }

    pub(crate) fn bytes(self) -> usize {
        let mut bytes = 0;
        self.cut((), |(), of| {
            bytes += of;
            ((), ())
        });
        bytes
    }
}

/// Which row of the guide a frame has: from the clip's first frame on, so many a frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slots {
    pub(crate) first: f32,
    pub(crate) pace: f32,
}

impl Slots {
    /// The cook asks this for every knot and a pose for its moment: however a difference is rounded, a later frame never has an
    /// earlier row, so the guide never leads past the record that holds.
    pub(crate) fn of(self, frame: f32) -> usize {
        ((frame - self.first) * self.pace) as u32 as usize
    }
}

/// How a channel is kept, as its place among the still numbers says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kept {
    /// That is its value.
    Still(f32),
    /// Which one of the lone channels it is, or of those of more cubics.
    Lone(usize),
    More(usize),
}

impl Kept {
    /// A channel that moves has what is no number there: this, with which one it is in the lower half.
    const MOVES: u32 = f32::NAN.to_bits();
    const MANY: u32 = 1 << 16;

    pub(crate) fn word(self) -> Word {
        let moves = |of: u32, at: usize| of | u32::from(u16::try_from(at).expect("a clip of fewer channels"));
        let word = match self {
            Self::Still(value) => value.to_bits(),
            Self::Lone(at) => moves(Self::MOVES, at),
            Self::More(at) => moves(Self::MOVES | Self::MANY, at),
        };
        word.to_le_bytes()
    }

    fn of(word: Word) -> Self {
        let value = f32::from_le_bytes(word);
        let at = usize::from(u16::from_le_bytes([word[0], word[1]]));
        match value.is_nan() {
            false => Self::Still(value),
            true if value.to_bits() & Self::MANY == 0 => Self::Lone(at),
            true => Self::More(at),
        }
    }
}

/// A list of marks: 2Ch bytes, its name first; how many marks, where they are from that word on, and what they are.
const LIST_WORDS: usize = 11;
const MARKS: usize = 8;

/// Only the arrays are whole words. Mark lists end on arbitrary
/// byte boundaries, even when the last mark is the last byte of the resource.
#[derive(Clone, Copy, Debug)]
pub struct Clip<'a> {
    bytes: &'a [u8],
}

/// What a clip does with its object's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its first bone moves the object.
    Moves,
    /// It is laid over others, or stays where it is.
    Stays,
}

/// Rows of the guide, or of places.
fn halves(bytes: &[u8]) -> &[[Half; LANES]] {
    bytes.as_chunks().0.as_chunks().0
}

fn vectors(bytes: &[u8]) -> &[[Word; LANES]] {
    bytes.as_chunks().0.as_chunks().0
}

impl<'a> Clip<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    fn word(self, at: usize) -> u32 {
        u32::from_le_bytes(self.bytes.as_chunks::<4>().0[at])
    }

    fn count(self, at: usize) -> usize {
        self.word(at) as usize
    }

    pub fn kind(self) -> Kind {
        if self.word(head::KIND) == 0 { Kind::Moves } else { Kind::Stays }
    }

    /// How long it is, by the first of its channels.
    pub fn seconds(self) -> f32 {
        self.frames() * SECONDS_A_FRAME
    }

    fn frames(self) -> f32 {
        f32::from_bits(self.word(head::LAST)) - f32::from_bits(self.word(head::FIRST))
    }

    /// One of the intervals it is made of (0x395100): each goes from its mark in the list of them to the next one, the last
    /// past the clip's end on to the first. One without such marks is a single interval, whole. A clip that has fewer than
    /// is asked for gives its last.
    pub fn interval(self, nth: u32) -> Interval {
        let list = self.marks().find(|list| list.name() == b"anim_intervals").filter(|list| !list.frames.is_empty());
        let Some(list) = list else { return Interval { start: 0.0, length: self.seconds() } };
        let mark = |at: usize| f32::from_le_bytes(list.frames[at]) * SECONDS_A_FRAME;
        let at = (nth as usize).min(list.frames.len() - 1);
        let end = if at + 1 < list.frames.len() { mark(at + 1) } else { mark(0) + self.seconds() };
        Interval { start: mark(at), length: end - mark(at) }
    }

    /// The kind byte of the closest mark on the named channel, when
    /// that list contributed to the pending event.
    pub fn domain(self, name: &[u8], lists: u8, seconds: f32) -> Option<u8> {
        let (index, list) = self.list(name)?;
        let bit = 1u8.checked_shl(index as u32)?;
        if lists & bit == 0 {
            return None;
        }
        list.nearest(seconds * FRAMES_A_SECOND, self.frames())
    }

    /// The first list of marks with a name (0x3A85C0), and its place among them.
    fn list(self, name: &[u8]) -> Option<(usize, Marks<'a>)> {
        self.marks().enumerate().find(|(_, list)| list.name() == name)
    }

    /// The frames its intervals start at, by a list of marks that is there for it; none when it is played whole.
    pub fn cuts(self) -> Option<impl ExactSizeIterator<Item = f32> + Clone + 'a> {
        let (_, marks) = self.list(b"anim_intervals")?;
        let frames = marks.frames.iter().copied().map(f32::from_le_bytes);
        (frames.len() > 0).then_some(frames)
    }

    /// Its lists of marks, eight at most.
    pub fn marks(self) -> impl Iterator<Item = Marks<'a>> {
        let lists = head::LISTS + self.count(head::LISTS_AT) / 4;
        (0..self.count(head::LISTS)).map(move |list| {
            let head = lists + list * LIST_WORDS + MARKS;
            let count = self.count(head);
            let first = head * 4 + self.count(head + 1);
            let (kinds, frames) = self.bytes[first..first + 5 * count].split_at(count);
            let label = &self.bytes[(head - MARKS) * 4..head * 4];
            Marks { label, kinds, frames: frames.as_chunks::<4>().0, named: self.word(head + 2) as i32 > 1 }
        })
    }

    /// How long it is and its curves, as they lie, which are the motion in it: the same bytes in every clip that moves the same
    /// bones the same way, whatever its marks are.
    pub fn motion(self) -> &'a [u8] {
        &self.bytes[4 * head::FIRST..4 * head::WORDS + self.shape().bytes()]
    }

    fn shape(self) -> Shape {
        Shape {
            rows: self.count(head::ROWS),
            lone: head::LONE.map(|at| self.count(at)),
            more: head::MORE.map(|at| self.count(at)),
            slots: self.count(head::SLOTS),
            records: self.count(head::RECORDS),
        }
    }

    /// The clip at a frame: its arrays are found here, once for all its channels.
    pub(crate) fn at(self, frame: f32) -> Moment<'a> {
        let shape = self.shape();
        let [first, pace] = [head::FIRST, head::PACE].map(|at| f32::from_bits(self.word(at)));
        let Arrays { drawn, sized, guide, records } = shape.cut(&self.bytes[4 * head::WORDS..], <[u8]>::split_at);
        let (row, now) = (shape.guided(), Slots { first, pace }.of(frame).min(shape.slots - 1));
        let (from, to) = halves(guide)[row * now..][..2 * row].split_at(row);
        Moment { shape, frame, into: frame - first, drawn, sized, from, to, records: records.as_chunks().0.as_chunks().0 }
    }

    /// Where its first bone is at a frame, which moves its object.
    pub fn place(self, frame: f32) -> Vec3 {
        self.at(frame).place(self.count(head::MOVES))
    }
}

/// A clip at one moment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment<'a> {
    shape: Shape,
    frame: f32,
    /// How far that is from the clip's first frame.
    into: f32,
    drawn: Part<&'a [u8]>,
    sized: Part<&'a [u8]>,
    /// The guide's row of the frame and the one behind it: the record of a channel that holds is from the first to the second.
    from: &'a [[Half; LANES]],
    to: &'a [[Half; LANES]],
    records: &'a [Record],
}

impl<'a> Moment<'a> {
    /// How many fours of rows it has.
    pub(crate) fn fours(&self) -> usize {
        self.shape.fours()
    }

    /// All its bones' places and angles, to the start of `out`.
    pub(crate) fn drawn(&self, out: &mut [Lanes]) {
        self.read(&self.drawn, 0, out);
    }

    /// All its bones' scales.
    pub(crate) fn sized(&self, out: &mut [Lanes]) {
        self.read(&self.sized, self.shape.more[0], out);
    }

    /// `guided`: how many fours the guide has before these.
    #[optimize(speed)]
    fn read(&self, part: &Part<&[u8]>, guided: usize, out: &mut [Lanes]) {
        let still = vectors(part.still);
        let numbers = &mut out[..still.len()];
        for (number, still) in numbers.iter_mut().zip(still) {
            *number = words(still);
        }
        let into = Lanes::splat(self.into);
        for ([a, b, c, d], places) in vectors(part.lone).as_chunks().0.iter().zip(halves(part.lone_at)) {
            put(at([words(a), words(b), words(c), words(d)], into), places, numbers);
        }
        let guide = self.from[guided..].iter().zip(&self.to[guided..]);
        for (places, (from, to)) in halves(part.more_at).iter().zip(guide) {
            put(self.four(from, to), places, numbers);
        }
    }

    /// Four channels of more cubics.
    #[inline(always)]
    fn four(&self, from: &[Half; LANES], to: &[Half; LANES]) -> Lanes {
        let [since_a, a @ ..] = self.held(from[0], to[0]);
        let [since_b, b @ ..] = self.held(from[1], to[1]);
        let [since_c, c @ ..] = self.held(from[2], to[2]);
        let [since_d, d @ ..] = self.held(from[3], to[3]);
        let into = Lanes::splat(self.frame) - words(&[*since_a, *since_b, *since_c, *since_d]);
        at(turned_over([words(a), words(b), words(c), words(d)]), into)
    }

    /// The record of a channel that holds now, of those from one to another: the last whose knot the frame is behind. On a knot
    /// it is the one before still (`time_channel::domain` 0x3B3340).
    #[inline(always)]
    fn held(&self, from: Half, to: Half) -> &'a Record {
        let (mut at, last) = (usize::from(u16::from_le_bytes(from)), usize::from(u16::from_le_bytes(to)));
        while at < last && f32::from_le_bytes(self.records[at + 1][0]) < self.frame {
            at += 1;
        }
        &self.records[at]
    }

    /// Three channels of one bone, which are the `first` and those behind it of its part, for who asks for it alone.
    fn three(&self, part: &Part<&[u8]>, channels: usize, guided: usize, row: usize, first: usize) -> Vec3 {
        let four = &vectors(part.still)[row / LANES * channels..][..channels];
        let [x, y, z] = [0, 1, 2].map(|number| self.one(part, guided, Kept::of(four[first + number][row % LANES])));
        Vec3::new(x, y, z)
    }

    /// Where a bone is.
    pub(crate) fn place(&self, row: usize) -> Vec3 {
        self.three(&self.drawn, DRAWN, 0, row, 0)
    }

    /// Its turn, as angles about x, y and z.
    pub(crate) fn angles(&self, row: usize) -> Vec3 {
        self.three(&self.drawn, DRAWN, 0, row, 3)
    }

    pub(crate) fn scale(&self, row: usize) -> Vec3 {
        self.three(&self.sized, SIZED, self.shape.more[0], row, 0)
    }

    fn one(&self, part: &Part<&[u8]>, guided: usize, kept: Kept) -> f32 {
        let (cubic, into) = match kept {
            Kept::Still(value) => return value,
            Kept::Lone(at) => {
                let powers = &vectors(part.lone).as_chunks::<4>().0[at / LANES];
                (powers.map(|power| power[at % LANES]), self.into)
            }
            Kept::More(at) => {
                let at = guided * LANES + at;
                let [since, cubic @ ..] = *self.held(self.from.as_flattened()[at], self.to.as_flattened()[at]);
                (cubic, self.frame - f32::from_le_bytes(since))
            }
        };
        let [a, b, c, d] = cubic.map(f32::from_le_bytes);
        ((d * into + c) * into + b) * into + a
    }
}

/// Four cubics so far from their knots (`evaluate_frame` 0x3B3180). They are asked at the frame as it is: before a clip's first
/// knot and past its last they go on.
#[inline(always)]
fn at([a, b, c, d]: [Lanes; 4], into: Lanes) -> Lanes {
    ((d * into + c) * into + b) * into + a
}

/// Puts four numbers where they belong.
#[inline(always)]
fn put(four: Lanes, places: &[Half; LANES], numbers: &mut [Lanes]) {
    for (lane, place) in places.iter().enumerate() {
        let place = usize::from(u16::from_le_bytes(*place));
        numbers[place / LANES][place % LANES] = four[lane];
    }
}

/// Moments of a clip that somebody may wait for: footsteps, the parts of a reload.
#[derive(Clone, Copy, Debug)]
pub struct Marks<'a> {
    label: &'a [u8],
    kinds: &'a [u8],
    frames: &'a [Word],
    /// The list is told by its name alone.
    named: bool,
}

impl<'a> Marks<'a> {
    /// What a mark is when its list's name says it all.
    pub const NONE: u8 = 0xFF;

    /// One packed byte per mark precedes the frames, which may be unaligned.
    pub fn frames(self) -> impl Iterator<Item = f32> + 'a {
        self.frames.iter().copied().map(f32::from_le_bytes)
    }

    pub fn name(self) -> &'a [u8] {
        &self.label[..self.label.iter().position(|&b| b == 0).unwrap_or(self.label.len())]
    }

    /// 0x3A1310. The keys on either side of the wrap are neighbours.
    /// Ties belong to the preceding key. Dispatch uses the stored kind
    /// even when the name alone is enough for the scheduling iterator.
    fn nearest(self, frame: f32, period: f32) -> Option<u8> {
        let count = self.frames.len();
        if count == 0 {
            return None;
        }
        let at = self.frames.partition_point(|&key| f32::from_le_bytes(key) < frame);
        let hi = if at == count { 0 } else { at };
        let lo = if hi == 0 { count - 1 } else { hi - 1 };
        let lower = f32::from_le_bytes(self.frames[lo]);
        let upper = f32::from_le_bytes(self.frames[hi]);
        let lower = if frame >= lower { lower } else { lower - period };
        let upper = if upper >= frame { upper } else { upper + period };
        let frame = if upper > frame { frame } else { upper };
        Some(self.kinds[if frame - lower > upper - frame { hi } else { lo }])
    }

    pub fn mark(self, at: usize) -> u8 {
        if self.named { Self::NONE } else { self.kinds[at] }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    #[test]
    fn nearest_mark_wraps_and_breaks_ties_towards_the_previous_key() {
        let frames = [2., 4., 8.].map(f32::to_le_bytes);
        let marks = Marks { label: b"feet\0padding", kinds: &[1, 2, 3], frames: &frames, named: true };
        assert_eq!(marks.name(), b"feet");
        assert_eq!(marks.mark(1), Marks::NONE);
        for (frame, kind) in [(0., 3), (0.25, 1), (2., 1), (3., 1), (4., 2), (6.25, 3), (9., 3), (10., 3)] {
            assert_eq!(marks.nearest(frame, 10.), Some(kind));
        }
    }

    #[test]
    fn final_event_frame_can_end_at_any_byte() {
        for count in 1..=4 {
            let first = 28 + 44;
            let mut bytes = vec![0; first + 5 * count];
            bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
            bytes[12..16].copy_from_slice(&20u32.to_le_bytes());
            bytes[60..64].copy_from_slice(&(count as u32).to_le_bytes());
            bytes[64..68].copy_from_slice(&12u32.to_le_bytes());
            for i in 0..count {
                bytes[first + i] = 3 + i as u8;
                let start = first + count + i * 4;
                bytes[start..start + 4].copy_from_slice(&(i as f32 + 0.5).to_le_bytes());
            }
            let marks = Clip::new(&bytes).marks().next().unwrap();
            assert_eq!(marks.mark(count - 1), 2 + count as u8);
            assert_eq!(marks.frames().last(), Some(count as f32 - 0.5));
        }
    }
}
