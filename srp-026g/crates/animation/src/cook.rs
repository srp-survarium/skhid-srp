//! A clip as the game keeps it, made of the one its file has: the B-splines become cubics, by the original's arithmetic to the
//! last bit, and those are laid out as [`crate::clip`] says. How much room that takes and what is written come of one [`Plan`].

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use crate::clip::{Arrays, CHANNELS, DRAWN, Half, Kept, Part, RECORD_WORDS, SIZED, Shape, Slots, head};
use crate::lanes::LANES;
use crate::skeleton::by_checksum;
use crate::spline::{Marks, Points, Spline};

/// As long as a bone's name may be, with the nought behind it.
const NAME: usize = 64;
/// A list's name; how many marks, where they are from that word on, and what kind of list it is.
const LIST: usize = LIST_NAME + 12;
const LIST_NAME: usize = 32;
/// How many rows a frame the guide to a clip's cubics may have, and how many times less room than those it takes: the first of
/// these is taken that is so small, or the last.
const PACES: [f32; 8] = [1.0, 0.5, 0.25, 0.125, 1.0 / 16.0, 1.0 / 32.0, 1.0 / 64.0, 1.0 / 128.0];
const GUIDE_IS_LESS: usize = 8;

fn words<const N: usize>(words: [u32; N], out: &mut [u8]) {
    for (word, out) in words.iter().zip(out.as_chunks_mut().0) {
        *out = word.to_le_bytes();
    }
}

/// As much of a name as there is room for with a nought behind it.
fn cut(name: &[u8], room: usize) -> &[u8] {
    &name[..name.len().min(room - 1)]
}

/// Each bone's row: its place in the order in which a skeleton counts its bones' tracks.
fn rows<'n>(names: impl Iterator<Item = &'n [u8]>, checksum: impl Fn(&[u8]) -> u32) -> Vec<usize> {
    let names: Vec<(u32, &[u8])> = names.map(|name| cut(name, NAME)).map(|name| (checksum(name), name)).collect();
    let mut bones: Vec<usize> = (0..names.len()).collect();
    bones.sort_unstable_by(|&a, &b| by_checksum(names[a], names[b]).then(a.cmp(&b)));
    let mut rows = vec![0; bones.len()];
    for (row, bone) in bones.into_iter().enumerate() {
        rows[bone] = row;
    }
    rows
}

/// One channel over the clip's time.
#[derive(Clone, Copy)]
struct Curve<'a> {
    points: Points<'a>,
    first: f32,
    last: f32,
    /// How many cubics it has, and where the last of them begins.
    cubics: usize,
    latest: f32,
}

/// A knot and the cubic from there on.
type Record = (f32, [f32; 4]);

impl<'a> Curve<'a> {
    #[optimize(speed)]
    fn new(points: Points<'a>) -> Self {
        let mut spans = points.spans();
        let first = spans.next().expect("a curve that takes time, as its file was read");
        let (mut cubics, mut latest) = (1, first);
        for at in spans {
            (cubics, latest) = (cubics + 1, at);
        }
        let [first, latest, last] = [points.frame(first), points.frame(latest), points.frame(points.len() - 1)];
        Self { points, first, last, cubics, latest }
    }

    #[inline]
    fn records(self) -> impl Iterator<Item = Record> {
        self.points.spans().map(move |at| (self.points.frame(at), polynomial(self.points, at)))
    }

    /// Where its cubics but the first begin.
    #[inline]
    fn later(self) -> impl Iterator<Item = f32> {
        self.points.spans().skip(1).map(move |at| self.points.frame(at))
    }

    /// Its value, if it never has another: each of its cubics is that constant, whose other terms add nought to it at any
    /// moment. One below nought by its sign alone is none, for which nought comes out of a sum hangs on the moment.
    #[optimize(speed)]
    fn still(self) -> Option<f32> {
        let value = self.records().next().map(|(_, [constant, ..])| constant)?;
        let same = |(_, [constant, rest @ ..]): Record| {
            constant.to_bits() == value.to_bits() && rest.iter().all(|term| term.to_bits() << 1 == 0)
        };
        ((value.is_normal() || value.to_bits() == 0) && self.records().all(same)).then_some(value)
    }
}

/// Which channel of its bone a curve is, among the drawn ones or the sizes, and which of the file's bones that is.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Channel {
    bone: usize,
    number: usize,
}

impl Channel {
    /// Which of the numbers of all rows it is, with so many channels a row ([`crate::lanes::Rows`]).
    fn place(self, rows: &[usize], channels: usize) -> usize {
        let row = rows[self.bone];
        (row / LANES * channels + self.number) * LANES + row % LANES
    }
}

/// The drawn channels of all bones, or their sizes, by what is kept of them.
#[derive(Default)]
struct Curves<'a> {
    still: Vec<(Channel, f32)>,
    lone: Vec<(Channel, [f32; 4])>,
    more: Vec<(Channel, Curve<'a>)>,
}

/// What a clip becomes, before its bones have their rows.
struct Plan<'a> {
    shape: Shape,
    slots: Slots,
    last: f32,
    parts: [Curves<'a>; 2],
}

/// Four of a kind side by side, the last one again where there are no more: it is put twice where it belongs.
fn fours<T>(kind: &[T]) -> impl Iterator<Item = [&T; LANES]> {
    kind.chunks(LANES).map(|four| core::array::from_fn(|lane| &four[lane.min(four.len() - 1)]))
}

fn half(number: usize) -> Half {
    u16::try_from(number).expect("a clip of fewer than 65,536 cubics").to_le_bytes()
}

impl<'a> Plan<'a> {
    fn of(clip: Spline<'a>) -> Self {
        let mut curves = clip.curves().map(Curve::new).peekable();
        // a clip of no bones takes no time
        let (first, last) = curves.peek().map_or((0.0, 0.0), |curve| (curve.first, curve.last));
        let mut parts = [Curves::default(), Curves::default()];
        for (at, curve) in curves.enumerate() {
            let (bone, number) = (at / CHANNELS, at % CHANNELS);
            let (part, number) = if number < DRAWN { (0, number) } else { (1, number - DRAWN) };
            let (channel, part) = (Channel { bone, number }, &mut parts[part]);
            if let Some(value) = curve.still() {
                part.still.push((channel, value));
            } else if curve.cubics == 1 && curve.first.to_bits() == first.to_bits() {
                part.lone.extend(curve.records().map(|(_, cubic)| (channel, cubic)));
            } else {
                part.more.push((channel, curve));
            }
        }
        for part in &mut parts {
            // channels that change cubics about as often stand together, so that a processor guesses how far each has got
            part.more.sort_unstable_by_key(|(channel, curve)| (Reverse(curve.cubics), channel.bone, channel.number));
        }
        let more = || parts.iter().flat_map(|part| &part.more).map(|(_, curve)| curve);
        let mut shape = Shape {
            rows: usize::from(clip.bones),
            lone: parts.each_ref().map(|part| part.lone.len().div_ceil(LANES)),
            more: parts.each_ref().map(|part| part.more.len().div_ceil(LANES)),
            slots: 0,
            records: more().map(|curve| curve.cubics).sum(),
        };
        // as far as a later cubic begins
        let guided = more().map(|curve| curve.latest).fold(first, f32::max);
        let mut slots = Slots { first, pace: 0.0 };
        for pace in PACES {
            slots.pace = pace;
            shape.slots = 1 + slots.of(guided);
            if shape.guide_bytes() * GUIDE_IS_LESS <= shape.record_bytes() {
                break;
            }
        }
        Self { shape, slots, last, parts }
    }

    #[optimize(speed)]
    fn write(&self, rows: &[usize], out: &mut [u8]) {
        let Arrays { drawn, sized, guide, records } = self.shape.cut(out, <[u8]>::split_at_mut);
        self.parts[0].write(rows, DRAWN, drawn);
        self.parts[1].write(rows, SIZED, sized);
        let mut records = records.as_chunks_mut::<{ 4 * RECORD_WORDS }>().0.iter_mut();
        let guide: &mut [[Half; LANES]] = guide.as_chunks_mut().0.as_chunks_mut().0;
        let mut written = 0;
        for (part, first) in self.parts.iter().zip([0, self.shape.more[0]]) {
            let mut columns = Vec::with_capacity(part.more.len());
            for (_, curve) in &part.more {
                for ((knot, [a, b, c, d]), record) in curve.records().zip(&mut records) {
                    words([knot, a, b, c, d].map(f32::to_bits), record);
                }
                columns.push(self.column(curve, written));
                written += curve.cubics;
            }
            for (four, columns) in (first..).zip(fours(&columns)) {
                for (row, guide) in guide.chunks_mut(self.shape.guided()).enumerate() {
                    guide[four] = columns.map(|column| column[row]);
                }
            }
        }
    }

    /// The guide to one channel, whose first record is the `written`th: for each slot the last record that holds before any
    /// frame of the slot, or its first. The row behind them is its last.
    #[optimize(speed)]
    fn column(&self, curve: &Curve<'_>, written: usize) -> Vec<Half> {
        let mut later = curve.later().map(|knot| self.slots.of(knot)).peekable();
        let mut record = written;
        let before = |slot| {
            while later.next_if(|&later| later < slot).is_some() {
                record += 1;
            }
            half(record)
        };
        (0..=self.shape.slots).map(before).collect()
    }
}

impl Curves<'_> {
    fn write(&self, rows: &[usize], channels: usize, out: Part<&mut [u8]>) {
        let place = |channel: &Channel| channel.place(rows, channels);
        let still = self.still.iter().map(|(channel, value)| (channel, Kept::Still(*value)));
        let lone = (0..).zip(&self.lone).map(|(at, (channel, _))| (channel, Kept::Lone(at)));
        let more = (0..).zip(&self.more).map(|(at, (channel, _))| (channel, Kept::More(at)));
        let numbers = out.still.as_chunks_mut().0;
        for (channel, kept) in still.chain(lone).chain(more) {
            numbers[place(channel)] = kept.word();
        }
        for (four, out) in fours(&self.lone).zip(out.lone.as_chunks_mut::<{ 4 * 4 * LANES }>().0) {
            words::<{ 4 * LANES }>(core::array::from_fn(|at| four[at % LANES].1[at / LANES].to_bits()), out);
        }
        for (four, out) in fours(&self.lone).zip(out.lone_at.as_chunks_mut().0.as_chunks_mut().0) {
            *out = four.map(|(channel, _)| half(place(channel)));
        }
        for (four, out) in fours(&self.more).zip(out.more_at.as_chunks_mut().0.as_chunks_mut().0) {
            *out = four.map(|(channel, _)| half(place(channel)));
        }
    }
}

impl Marks<'_> {
    fn bytes(self) -> usize {
        self.kinds.len() + self.frames.len()
    }

    /// The marks, their kinds first, and what says where they are: `from_head` bytes behind the start of the list's head.
    fn write(self, from_head: usize, head: &mut [u8], out: &mut [u8]) {
        let (kinds, frames) = out.split_at_mut(self.kinds.len());
        kinds.copy_from_slice(self.kinds);
        frames.copy_from_slice(self.frames);
        let name = cut(self.name, LIST_NAME);
        head[..name.len()].copy_from_slice(name);
        let numbers = [self.kinds.len() as u32, (from_head - LIST_NAME) as u32, u32::from(self.kind)];
        words(numbers, &mut head[LIST_NAME..]);
    }
}

/// How many bytes a clip takes when it is cooked.
pub fn size(clip: Spline<'_>) -> usize {
    let lists: usize = clip.lists().map(|marks| LIST + marks.bytes()).sum();
    4 * head::WORDS + Plan::of(clip).shape.bytes() + lists
}

/// Cooks a clip into its room, which is [`size`] bytes, all nought: what stands behind a list's name, and the rows of no bone
/// that fill up the last four, stay so.
pub fn cook<'n>(
    clip: Spline<'_>,
    names: impl Iterator<Item = &'n [u8]>,
    checksum: impl Fn(&[u8]) -> u32,
    out: &mut [u8],
) {
    let plan = Plan::of(clip);
    let rows = rows(names, checksum);
    assert_eq!(rows.len(), plan.shape.rows, "a name for each bone");
    let (head, rest) = out.split_at_mut(4 * head::WORDS);
    let (curves, rest) = rest.split_at_mut(plan.shape.bytes());
    plan.write(&rows, curves);
    let count = clip.lists().len();
    let lists = head.len() + curves.len();
    let (heads, mut marks) = rest.split_at_mut(count * LIST);
    let mut from_head = heads.len();
    for (list, head) in clip.lists().zip(heads.as_chunks_mut::<LIST>().0) {
        let bytes = list.bytes();
        list.write(from_head, head, marks.split_off_mut(..bytes).expect("room for a list's marks"));
        from_head = from_head + bytes - LIST;
    }
    assert!(marks.is_empty(), "a clip as large as was counted");
    let Plan { shape, slots, last, .. } = &plan;
    let mut numbers = [0; head::WORDS];
    numbers[head::ROWS] = shape.rows as u32;
    numbers[head::SLOTS] = shape.slots as u32;
    numbers[head::RECORDS] = shape.records as u32;
    numbers[head::LISTS] = count as u32;
    // where no list is, the file format has this instead of its place
    numbers[head::LISTS_AT] = if count == 0 { u32::MAX } else { (lists - 4 * head::LISTS) as u32 };
    numbers[head::KIND] = u32::from(clip.kind);
    numbers[head::LENGTH_AT] = 4 * head::KNOTS as u32;
    numbers[head::KNOTS] = 2;
    [numbers[head::FIRST], numbers[head::LAST]] = [slots.first.to_bits(), last.to_bits()];
    numbers[head::PACE] = slots.pace.to_bits();
    for part in 0..2 {
        numbers[head::LONE[part]] = shape.lone[part] as u32;
        numbers[head::MORE[part]] = shape.more[part] as u32;
    }
    numbers[head::MOVES] = rows.first().map_or(0, |&row| row as u32);
    words(numbers, head);
}

/// Coefficients in ascending powers of the frame relative to the span's first
/// knot. 0x3B33B0 repeats the last knot beyond the end. Group the products and
/// sums in SSE order, including the last point's signed zero.
#[optimize(speed)]
fn polynomial(points: Points<'_>, i: usize) -> [f32; 4] {
    let last = points.len() - 1;
    let [p3, p2, p1, p0] = [points.value(i - 3), points.value(i - 2), points.value(i - 1), points.value(i)];
    let [f2, f1, f0, next] = [points.frame(i - 2), points.frame(i - 1), points.frame(i), points.frame(i + 1)];
    let right = points.frame((i + 2).min(last));
    let d0 = f1 - f2;
    let d1 = f0 - f1;
    let d2 = next - f0;
    let d3 = right - next;
    let d4 = points.frame((i + 3).min(last)) - right;
    let a = d4 + d3 + d2;
    let b = d2 + d1;
    let c = d3 + d2;
    let e = c + d1;
    let g = d1 + d0;

    // The four denominators of the cubic B-spline basis on this span.
    let k0 = 1.0 / ((b + d0) * b * d2);
    let k11 = 1.0 / (e * b * d2);
    let k12 = 1.0 / (e * c * d2);
    let k22 = 1.0 / (a * c * d2);
    let zero = p0 * 0.0;
    let twice = d2 * 2.0;
    let square = d2 * d2;
    let product = d2 * d1;
    let constant = d1 * d1 * d2 * k11 * p1 + (c * d2 * d1 * k11 + g * square * k0) * p2 + square * k0 * d2 * p3 + zero;
    let linear = ((product * 2.0 - d1 * d1) * k11 + c * d1 * k12) * p1
        + ((square - g * d2 * 2.0) * k0 + ((d2 - d1) * c - product) * k11 + c * c * k12) * p2
        + square * k0 * -3.0 * p3
        + zero;
    let quadratic = ((d2 - d1 * 2.0) * k11 + (c - d1) * k12 + a * k22) * p1
        + ((d1 - (twice + d3)) * k11 + (g - twice) * k0 + c * -2.0 * k12) * p2
        + k0 * d2 * 3.0 * p3
        + zero;
    let cubic = ((k12 + k11 + k0) * p2 + (-k11 - k12 - k22) * p1) + -k0 * p3 + p0 * k22;
    [constant, linear, quadratic, cubic]
}

#[cfg(test)]
pub(crate) mod tests {
    extern crate std;

    use super::*;
    use crate::clip::{Clip, Kind};
    use crate::lanes::{Lanes, ZERO};
    use crate::pose::tests::Numbers;

    fn points(points: &[[f32; 2]]) -> Vec<u8> {
        points.as_flattened().iter().flat_map(|word| word.to_le_bytes()).collect()
    }

    /// A clip's file of these curves, nine a bone, and no lists.
    fn file(curves: &[Vec<[f32; 2]>]) -> Vec<u8> {
        let mut file = Vec::from([(curves.len() / CHANNELS) as u8, 0, 0, 0]);
        file.resize(4 + curves.len() * 8, 0);
        for curve in curves {
            file.extend((curve.len() as u32).to_le_bytes());
            file.extend(points(curve));
        }
        file
    }

    /// A clip's file cooked. Its bones have names that put them in some order.
    pub(crate) fn cooked(file: &[u8]) -> Vec<u8> {
        let clip = Spline::read(file).unwrap();
        let mut out = vec![0; size(clip)];
        let names: Vec<_> = (0..clip.bones).map(u16::to_le_bytes).collect();
        cook(clip, names.iter().map(|name| &name[..]), order, &mut out);
        out
    }

    /// The names' checksum in these tests.
    fn order(name: &[u8]) -> u32 {
        name.iter().fold(7, |sum: u32, &byte| (sum ^ u32::from(byte)).wrapping_mul(0x9E37_79B1).rotate_left(11))
    }

    /// A curve of one value for 64 frames.
    fn standing(value: f32) -> Vec<[f32; 2]> {
        [0.0, 0.0, 0.0, 0.0, 64.0].map(|frame| [frame, value]).into()
    }

    /// A cooked clip whose bones have these nine values each all the time.
    pub(crate) fn standing_at(bones: &[[f32; CHANNELS]]) -> Vec<u8> {
        let curves: Vec<_> = bones.as_flattened().iter().copied().map(standing).collect();
        cooked(&file(&curves))
    }

    /// A channel as the original had it: its records, and its last knot.
    struct Original(Vec<Record>, f32);

    impl Original {
        /// Its own way to a value (`evaluate_frame` 0x3B3180): the frame is kept within the knots to find the cubic, which is
        /// asked at the frame as it is.
        fn at(&self, frame: f32) -> u32 {
            let Self(records, last) = self;
            let within = frame.min(*last);
            let (knot, [a, b, c, d]) = records[records[1..].partition_point(|&(end, _)| end < within)];
            let into = frame - knot;
            (((d * into + c) * into + b) * into + a).to_bits()
        }
    }

    /// Whether a cooked clip has at these frames, to the last bit, what its file's curves have.
    fn same(file: &[u8], frames: impl Iterator<Item = f32>) {
        fn at(numbers: &[Lanes], channels: usize, row: usize, number: usize) -> f32 {
            numbers[row / LANES * channels + number][row % LANES]
        }
        let (clip, bytes) = (Spline::read(file).unwrap(), cooked(file));
        let rows = rows((0..clip.bones).map(u16::to_le_bytes).collect::<Vec<_>>().iter().map(|name| &name[..]), order);
        let curves: Vec<_> = clip.curves().map(Curve::new).map(|curve| Original(curve.records().collect(), curve.last)).collect();
        for frame in frames {
            let moment = Clip::new(&bytes).at(frame);
            let (mut drawn, mut sized) = (vec![ZERO; moment.fours() * DRAWN], vec![ZERO; moment.fours() * SIZED]);
            moment.drawn(&mut drawn);
            moment.sized(&mut sized);
            for (n, curve) in curves.iter().enumerate() {
                let (row, number) = (rows[n / CHANNELS], n % CHANNELS);
                let ours = if number < DRAWN { at(&drawn, DRAWN, row, number) } else { at(&sized, SIZED, row, number - DRAWN) };
                assert_eq!(ours.to_bits(), curve.at(frame), "channel {n} at {frame}");
            }
            // and each bone by itself, first the one that moves the object
            let alone = |bone: usize| [moment.place(rows[bone]), moment.angles(rows[bone]), moment.scale(rows[bone])];
            let bones = core::iter::once(Clip::new(&bytes).place(frame)).chain((0..rows.len()).flat_map(alone));
            let curves = curves.iter().take(3).chain(&curves).map(|curve| curve.at(frame));
            assert!(bones.flat_map(|three| three.to_array()).map(f32::to_bits).eq(curves), "the bones alone at {frame}");
        }
    }

    #[test]
    fn a_curve_held_at_its_ends_is_one_cubic() {
        let bytes = points(&[[0., 0.], [0., 0.], [0., 0.], [0., 1.], [1., 1.]]);
        let curve = Curve::new(bytes[..].into());
        assert_eq!((curve.cubics, curve.first, curve.last), (1, 0.0, 1.0));
        assert_eq!(polynomial(curve.points, 3), [0., 0., 0., 1.]);
    }

    #[test]
    fn repeated_knots_do_not_shift_control_points() {
        let bytes = points(&[0., 0., 0., 0., 1.0e-7, 1.1e-7, 1., 1., 2.].map(|frame| [frame, 1.]));
        let points = Points::from(&bytes[..]);
        assert_eq!(points.spans().collect::<Vec<_>>(), [3, 5, 7]);
        assert_eq!(Curve::new(points).cubics, 3);
    }

    #[test]
    fn rows_are_in_the_order_of_checksums_then_of_names() {
        let long = [42; 70];
        let names: [&[u8]; 4] = [b"z", &long, b"b", b"c"];
        let checksum = |name: &[u8]| match name {
            b"c" => 0,
            [42, ..] => {
                assert_eq!(name.len(), 63);
                u32::MAX
            }
            _ => 5,
        };
        assert_eq!(rows(names.into_iter(), checksum), [2, 3, 1, 0]);
    }

    /// Two bones whose channels stand still at the channel's number, and two lists.
    #[test]
    fn a_cooked_clip_reads_as_its_file_says() {
        let mut clip = file(&core::array::from_fn::<_, { 2 * CHANNELS }, _>(|channel| standing(channel as f32)));
        clip[2] = 2;
        let mut slots = Vec::new();
        for (count, kind) in [(1, 1), (2, 2)] {
            slots.extend([0, 0, 0, 0, 0, 0, 0, 0, count, 0, count, kind, 0, 0, 0, 0]);
        }
        let behind = 4 + 2 * CHANNELS * 8;
        clip.splice(behind..behind, slots);
        clip.extend(1.0f32.to_le_bytes());
        clip.extend(b"\x09jump\0\0\0");
        clip.extend([3.0f32, 4.0].map(f32::to_le_bytes).as_flattened());
        clip.extend(b"\x07\x08step\0\0");
        same(&clip, [-3.0, 0.0, 7.0, 64.0, 100.0].into_iter());
        let bytes = cooked(&clip);
        let cooked = Clip::new(&bytes);
        assert_eq!((cooked.kind(), cooked.seconds()), (Kind::Moves, 64.0 / 30.0));
        let lists: Vec<_> = cooked.marks().map(|list| (list.frames().collect::<Vec<_>>(), list.mark(0))).collect();
        assert_eq!(lists, [(vec![1.0], 9), (vec![3.0, 4.0], 0xFF)]);
        assert_eq!(cooked.domain(b"step", 0b10, 3.9 / 30.0), Some(8));
        // when it begins and ends, the guide's pace, and one number for each channel of four bones
        assert_eq!(cooked.motion().len(), 4 * 4 + 4 * CHANNELS * 4);
    }

    /// The game's code reads how long a clip is in its own way.
    #[test]
    fn the_first_channel_is_there_as_it_was() {
        let bytes = standing_at(&[[0.5; CHANNELS]]);
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let channel = word(0x14);
        let knots = channel + word(channel + 4) + 16 * word(channel);
        assert_eq!((word(channel), word(knots), word(knots + 4)), (2, 0, 64.0f32.to_bits() as usize));
    }

    /// Curves of every kind: that stand, that are nought below nought, of one cubic, of hundreds in few frames; that begin or
    /// end with others or by themselves.
    #[test]
    fn every_channel_has_the_bits_of_its_curve() {
        let mut next = Numbers::new();
        for round in 0..300 {
            let bones = 1 + round % 6;
            let last = 1.0 + (next.one() * 90.0).round();
            let curves: Vec<Vec<[f32; 2]>> = (0..bones * CHANNELS)
                .map(|_| {
                    let ends = if next.below(8) == 0 { (next.one(), last + next.one()) } else { (0.0, last) };
                    let inner = [0, 0, 0, 1, 2, 9, 70, 700][next.below(8) as usize];
                    let value = [0.0, -0.0, 1.0, next.one()][next.below(4) as usize];
                    let still = next.below(3) == 0;
                    let mut frames: Vec<f32> = (0..inner).map(|_| ends.0 + next.one() * (ends.1 - ends.0)).collect();
                    if next.below(2) == 0 {
                        frames.iter_mut().for_each(|frame| *frame = frame.round().clamp(ends.0, ends.1));
                    }
                    frames.sort_by(f32::total_cmp);
                    let frames = [ends.0; 4].into_iter().chain(frames).chain([ends.1; 2]);
                    frames.map(|frame| [frame, if still { value } else { next.one() - 0.5 }]).collect()
                })
                .collect();
            let knots = curves.iter().flatten().map(|point| point[0]).filter(|_| next.below(20) == 0).collect::<Vec<_>>();
            let near = knots.iter().flat_map(|knot| [knot.next_down(), *knot, knot.next_up()]);
            same(&file(&curves), [-1.0e6, -7.3, -0.0, last + 0.1, 1.0e6].into_iter().chain(near).collect::<Vec<_>>().into_iter());
        }
    }

    /// The files of the game's clips, where a folder of them is named.
    pub(crate) fn files() -> Vec<Vec<u8>> {
        let Some(folder) = std::env::var_os("ANIMATION_CLIPS") else { return Vec::new() };
        let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect();
        files.sort();
        files.into_iter().map(|path| std::fs::read(path).unwrap()).collect()
    }

    #[test]
    fn the_games_clips_have_the_bits_of_their_curves() {
        let mut next = Numbers::new();
        for file in files() {
            let last = Spline::read(&file).unwrap().curves().next().map_or(0.0, |points| points.frame(points.len() - 1));
            let knots = Spline::read(&file).unwrap().curves().map(|points| points.frame(points.len() / 2)).collect::<Vec<_>>();
            let frames = (0..6).map(|_| next.one() * last).chain((0..3).map(|n| knots[n * 7 % knots.len()])).collect::<Vec<_>>();
            same(&file, frames.into_iter().chain([-1.0, 0.0, last, last + 9.5]));
        }
    }
}
