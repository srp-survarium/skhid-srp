//! A clip (`cubic_spline_skeleton_animation`): for each of its bones nine channels, each a cubic between every two knots.

use core::simd::cmp::SimdPartialOrd;

use engine_math::Vec3;

use crate::lanes::{LANES, Lanes, turned_over, words};
use crate::lexeme::Interval;

/// A clip's time is in frames; the engine asks in seconds.
pub const FRAMES_A_SECOND: f32 = 30.0;
pub const SECONDS_A_FRAME: f32 = 1.0 / FRAMES_A_SECOND;

/// A bone of a clip has nine channels: its place, its turn (Euler angles) and its scale.
const CHANNELS: usize = 9;
/// A channel's head: how many knots, and where its memory is from the head on, in bytes.
const CHANNEL_WORDS: usize = 2;
/// What a clip says of each bone of a skeleton: 48h bytes, which of the clip's bones it is at +44h.
const TRACK_WORDS: usize = 18;
const TRACK_BONE: usize = 17;

/// Where the clip's tracks start, in bytes from its first; how many lists of marks it has, and where they are from this
/// word on; where its bones' channels start; whether it moves its object.
const TRACKS: usize = 0;
const LISTS: usize = 2;
const BONES: usize = 5;
const KIND: usize = 6;

/// A list of marks: 2Ch bytes, its name first; how many marks, where they are from that word on, and what they are.
const LIST_WORDS: usize = 11;
const MARKS: usize = 8;

/// Only the headers and curves are whole words. Mark lists end on arbitrary
/// byte boundaries, even when the last mark is the last byte of the resource.
#[derive(Clone, Copy, Debug)]
pub struct Clip<'a> {
    bytes: &'a [u8],
}

type Word = [u8; 4];

/// What a clip does with its object's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its first bone moves the object.
    Moves,
    /// It is laid over others, or stays where it is.
    Stays,
}

impl<'a> Clip<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    fn word(self, at: usize) -> u32 {
        u32::from_le_bytes(self.bytes.as_chunks::<4>().0[at])
    }

    pub fn kind(self) -> Kind {
        if self.word(KIND) == 0 { Kind::Moves } else { Kind::Stays }
    }

    /// The channels of what the skeleton's bone `track` is in this clip.
    pub fn bone(self, track: u32) -> Bone<'a> {
        let record = self.word(TRACKS) as usize / 4 + track as usize * TRACK_WORDS;
        self.channels(self.word(record + TRACK_BONE) as usize)
    }

    /// The channels of the clip's first bone, which moves its object.
    pub fn root(self) -> Bone<'a> {
        self.channels(0)
    }

    /// How long it is, by the first of its channels.
    pub fn seconds(self) -> f32 {
        self.frames() * SECONDS_A_FRAME
    }

    fn frames(self) -> f32 {
        let knots = self.root().channel(0).knots;
        f32::from_le_bytes(knots[knots.len() - 1]) - f32::from_le_bytes(knots[0])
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
        let (index, list) = self.marks().enumerate().find(|(_, list)| list.name() == name)?;
        let bit = 1u8.checked_shl(index as u32)?;
        if lists & bit == 0 {
            return None;
        }
        list.nearest(seconds * FRAMES_A_SECOND, self.frames())
    }

    /// Its lists of marks, eight at most.
    pub fn marks(self) -> impl Iterator<Item = Marks<'a>> {
        let lists = LISTS + self.word(LISTS + 1) as usize / 4;
        (0..self.word(LISTS) as usize).map(move |list| {
            let head = lists + list * LIST_WORDS + MARKS;
            let count = self.word(head) as usize;
            let first = head * 4 + self.word(head + 1) as usize;
            let (kinds, frames) = self.bytes[first..first + 5 * count].split_at(count);
            let label = &self.bytes[(head - MARKS) * 4..head * 4];
            Marks { label, kinds, frames: frames.as_chunks::<4>().0, named: self.word(head + 2) as i32 > 1 }
        })
    }

    /// Its channels as they lie, which are the motion in it: the same bytes in every clip that moves the same, whatever
    /// its bones and its marks are.
    pub fn motion(self) -> &'a [u8] {
        let end = if self.word(LISTS) == 0 { self.bytes.len() } else { 4 * LISTS + self.word(LISTS + 1) as usize };
        &self.bytes[self.word(BONES) as usize..end]
    }

    fn channels(self, bone: usize) -> Bone<'a> {
        let first = self.word(BONES) as usize / 4 + bone * CHANNELS * CHANNEL_WORDS;
        Bone { clip: self.bytes.as_chunks::<4>().0, first }
    }
}

/// One bone's nine channels.
#[derive(Clone, Copy, Debug)]
pub struct Bone<'a> {
    clip: &'a [Word],
    first: usize,
}

impl<'a> Bone<'a> {
    fn channel(self, index: usize) -> Channel<'a> {
        let head = self.first + index * CHANNEL_WORDS;
        let count = u32::from_le_bytes(self.clip[head]) as usize;
        let memory = head + u32::from_le_bytes(self.clip[head + 1]) as usize / 4;
        let (cubics, knots) = self.clip[memory..memory + 5 * count].split_at(4 * count);
        Channel { cubics: cubics.as_chunks::<4>().0, knots }
    }

    fn three(self, first: usize, frame: f32) -> Vec3 {
        Vec3::new(self.channel(first).at(frame), self.channel(first + 1).at(frame), self.channel(first + 2).at(frame))
    }

    /// Its place at a frame of the clip.
    pub fn place(self, frame: f32) -> Vec3 {
        self.three(0, frame)
    }

    /// Its turn, as angles about x, y and z.
    pub fn angles(self, frame: f32) -> Vec3 {
        self.three(3, frame)
    }

    pub fn scale(self, frame: f32) -> Vec3 {
        self.three(6, frame)
    }
}

/// A channel's head, as its bytes are.
type Head = [Word; CHANNEL_WORDS];

/// A clip at one moment, for who asks it for many bones: its head is read and its tables are cut once, and then four bones
/// are read at a time, a channel of all four in one go. Each value has the bits [`Channel::at`] gives.
#[derive(Clone, Copy, Debug)]
pub struct Sampler<'a> {
    words: &'a [Word],
    /// What the clip says of each bone of a skeleton, from its first on.
    tracks: &'a [[Word; TRACK_WORDS]],
    /// The heads of each of the clip's bones, from its first on, and where they start.
    bones: &'a [[Head; CHANNELS]],
    first: usize,
    frame: f32,
    /// How far into the clip the frame is, of one: where a channel's knots are looked at first.
    into: f32,
}

impl<'a> Sampler<'a> {
    pub fn new(clip: Clip<'a>, seconds: f32) -> Self {
        let words = clip.bytes.as_chunks().0;
        let (tracks, first) = (clip.word(TRACKS) as usize / 4, clip.word(BONES) as usize / 4);
        let frame = seconds * FRAMES_A_SECOND;
        Self {
            words,
            tracks: words[tracks..].as_chunks().0,
            bones: words[first..].as_chunks::<CHANNEL_WORDS>().0.as_chunks().0,
            first,
            frame,
            into: frame / clip.frames(),
        }
    }

    /// Which of the clip's bones the skeleton's is: their curves lie one after another in this order.
    pub fn bone(&self, track: u32) -> usize {
        u32::from_le_bytes(self.tracks[track as usize][TRACK_BONE]) as usize
    }

    /// The first `N` channels of what four of the skeleton's bones are in this clip: their places, then their angles, then
    /// their scales.
    #[optimize(speed)]
    pub fn four<const N: usize>(&self, tracks: [u32; LANES]) -> [Lanes; N] {
        let [one, two, three, four] = tracks.map(|track| {
            let bone = self.bone(track);
            (self.first + bone * CHANNELS * CHANNEL_WORDS, &self.bones[bone])
        });
        let frame = Lanes::splat(self.frame);
        core::array::from_fn(|channel| {
            let curve = |(first, heads): (usize, &[Head; CHANNELS])| {
                let [count, memory] = heads[channel].map(|word| u32::from_le_bytes(word) as usize);
                (first + channel * CHANNEL_WORDS + memory / 4, count)
            };
            let (one, two, three, four) = (curve(one), curve(two), curve(three), curve(four));
            // nearly nine in ten channels of the game's clips have one cubic: asked once for all four, so that the processor
            // knows which way it goes
            let single = (one.1 == 2) & (two.1 == 2) & (three.1 == 2) & (four.1 == 2);
            // each by itself and not as an array: that would go through memory, a word at a time in and four at a time out
            let ((a, since_a), (b, since_b), (c, since_c), (d, since_d)) = if single {
                (self.only(one.0), self.only(two.0), self.only(three.0), self.only(four.0))
            } else {
                (self.held(one), self.held(two), self.held(three), self.held(four))
            };
            let into = frame - Lanes::from_array([since_a, since_b, since_c, since_d]);
            let [a, b, c, d] = turned_over([a, b, c, d]);
            ((d * into + c) * into + b) * into + a
        })
    }

    /// A curve's only cubic, and since when it holds: it, a spare one and its two knots lie side by side.
    #[inline(always)]
    fn only(&self, memory: usize) -> (Lanes, f32) {
        let curve: &[Word; 10] = self.words[memory..].first_chunk().expect("a clip's curve");
        let from = f32::from_le_bytes(curve[8]);
        assert!(from <= f32::from_le_bytes(curve[9]), "a clip's knots go up");
        (words(curve.first_chunk().expect("four of ten")), from)
    }

    /// A curve's cubic that holds at this moment, and since when it does.
    #[inline(always)]
    fn held(&self, (memory, count): (usize, usize)) -> (Lanes, f32) {
        let (cubics, knots) = self.words[memory..memory + 5 * count].split_at(4 * count);
        let span = span_near(knots, self.frame, self.into);
        (words(&cubics.as_chunks().0[span]), f32::from_le_bytes(knots[span]))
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

    fn name(self) -> &'a [u8] {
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

/// One number over the clip's time: at each knot a cubic (its constant first) that holds until the next.
#[derive(Clone, Copy, Debug)]
pub struct Channel<'a> {
    cubics: &'a [[Word; 4]],
    knots: &'a [Word],
}

impl Channel<'_> {
    /// Its value at any frame (`evaluate_frame` 0x3B3180). Which cubic is asked by the frame kept within the knots; the
    /// cubic itself is asked at the frame as it is, so past the last knot it goes on.
    pub fn at(self, frame: f32) -> f32 {
        let from = span(self.knots, frame);
        let cubic = self.cubics[from].map(f32::from_le_bytes);
        let into = frame - f32::from_le_bytes(self.knots[from]);
        ((cubic[3] * into + cubic[2]) * into + cubic[1]) * into + cubic[0]
    }
}

/// As [`span`], looked for first among eight knots about where the frame would be if they were as far apart as each other:
/// they lie together, while a search of all goes through the whole list.
#[inline(always)]
fn span_near(knots: &[Word], frame: f32, into: f32) -> usize {
    const NEAR: usize = 2 * LANES;
    if let [from, until] = knots {
        assert!(f32::from_le_bytes(*from) <= f32::from_le_bytes(*until), "a clip's knots go up");
        return 0;
    }
    if let [_, ends @ .., _] = knots
        && let Some(last) = ends.len().checked_sub(NEAR)
    {
        let first = ((into * ends.len() as f32) as usize).saturating_sub(NEAR / 2).min(last);
        let (near, after) = ends[first..first + NEAR].split_at(LANES);
        let frame = Lanes::splat(frame);
        // a frame that is no number is before none of them
        let reached = |ends: &[Word]| words(&ends.as_chunks().0[0]).simd_ge(frame).to_bitmask() as u32;
        let reached = reached(near) | reached(after) << LANES;
        let before = reached.trailing_zeros() as usize;
        if reached != 0 && (before != 0 || first == 0) {
            return first + before;
        }
    }
    span(knots, frame)
}

/// The first knot whose span has the frame (`time_channel::domain` 0x3B3340).
#[inline(never)]
#[optimize(speed)]
fn span(knots: &[Word], frame: f32) -> usize {
    let [first, ends @ .., last] = knots else { panic!("a channel needs at least two knots") };
    // Most channels have a single span. The last knot has no cubic
    // of its own. Equality at a boundary belongs to the earlier span.
    if ends.is_empty() {
        assert!(f32::from_le_bytes(*first) <= f32::from_le_bytes(*last), "a clip's knots go up");
        return 0;
    }
    let last = f32::from_le_bytes(*last);
    let within = if frame <= last { frame } else { last };
    ends.partition_point(|&end| f32::from_le_bytes(end) < within)
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    #[test]
    fn sample_extrapolates_the_boundary_cubic_at_the_original_time() {
        let cubics = [[1., 2., 0., 0.], [10., 0., 1., 0.]].map(|c| c.map(f32::to_le_bytes));
        let knots = [2., 5., 8.].map(f32::to_le_bytes);
        let channel = Channel { cubics: &cubics, knots: &knots };
        assert_eq!(channel.at(-1.), -5.);
        assert_eq!(channel.at(5.), 7.);
        assert_eq!(channel.at(6.), 11.);
        assert_eq!(channel.at(10.), 35.);
    }

    #[test]
    fn span_picks_the_first_inclusive_end_even_at_repeated_knots() {
        for count in [2, 3, 4, 17, 100, 945] {
            let knots: alloc::vec::Vec<_> = (0..count).map(|i| ((i / 3) as f32).to_le_bytes()).collect();
            for step in -2..2 * count as i32 {
                let frame = step as f32 * 0.5;
                let within = frame.min(f32::from_le_bytes(knots[count - 1]));
                let expected = knots[1..].iter().position(|&end| f32::from_le_bytes(end) >= within).unwrap();
                assert_eq!(span(&knots, frame), expected);
                let into = frame / f32::from_le_bytes(knots[count - 1]);
                for wrong in [0.0, 0.1, -0.7, 2.0, f32::NAN] {
                    assert_eq!(span_near(&knots, frame, into + wrong), expected);
                }
            }
        }
    }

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
