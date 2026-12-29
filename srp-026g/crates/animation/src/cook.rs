//! A clip as the game keeps it, made of the one its file has: the B-splines become the cubics that [`crate::clip`] reads.
//! How much room it takes and what is written there count the same spans.

use alloc::vec::Vec;

use crate::skeleton::by_checksum;
use crate::spline::{CHANNELS, Marks, Points, Spline};

/// The seven words in front: where the tracks are, how many; how many lists of marks, where the first is from here on; how
/// many bones, where their channels are; the clip's kind.
const HEAD: usize = 4 * 7;
/// How many knots a channel has, and where they are from here on.
const CHANNEL: usize = 8;
/// A bone's name, its checksum, and which of the clip's bones it is.
const TRACK: usize = NAME + 8;
const NAME: usize = 64;
/// A list's name; how many marks, where they are from that word on, and what kind of list it is.
const LIST: usize = LIST_NAME + 12;
const LIST_NAME: usize = 32;
/// Four coefficients and a frame.
const KNOT: usize = 20;
/// Two frames nearer than this are one knot.
const KNOT_EPSILON: f32 = 1.0e-7;

const _: () = assert!(TRACK == CHANNELS * CHANNEL);

fn words<const N: usize>(words: [u32; N], out: &mut [u8]) {
    for (word, out) in words.iter().zip(out.as_chunks_mut().0) {
        *out = word.to_le_bytes();
    }
}

/// As much of a name as there is room for with a nought behind it.
fn kept(name: &[u8], room: usize) -> &[u8] {
    &name[..name.len().min(room - 1)]
}

/// The bones' names in the order a skeleton's bones are counted in, each with the place its channels have.
fn write_tracks<'n>(names: impl Iterator<Item = &'n [u8]>, checksum: impl Fn(&[u8]) -> u32, out: &mut [u8]) {
    let mut tracks: Vec<(u32, &[u8], u32)> =
        names.map(|name| kept(name, NAME)).zip(0..).map(|(name, bone)| (checksum(name), name, bone)).collect();
    tracks.sort_unstable_by(|a, b| by_checksum((a.0, a.1), (b.0, b.1)).then(a.2.cmp(&b.2)));
    let records = out.as_chunks_mut::<TRACK>().0;
    assert_eq!(tracks.len(), records.len(), "a name for each bone");
    for ((checksum, name, bone), record) in tracks.into_iter().zip(records) {
        record[..name.len()].copy_from_slice(name);
        words([checksum, bone], &mut record[NAME..]);
    }
}

/// One channel's control points and how many knots they make.
#[derive(Clone, Copy, Debug)]
struct Curve<'a> {
    points: Points<'a>,
    knots: usize,
}

/// The game's reader starts at knot three. Repeated knots still contribute
/// control points to later spans, so they cannot be removed from the input.
fn spans(points: Points<'_>) -> impl Iterator<Item = usize> {
    (3..points.len().saturating_sub(1)).filter(move |&at| points.frame(at + 1) - points.frame(at) >= KNOT_EPSILON)
}

impl<'a> Curve<'a> {
    fn new(points: Points<'a>) -> Self {
        Self { points, knots: spans(points).count() + 1 }
    }

    fn bytes(self) -> usize {
        self.knots * KNOT
    }

    /// 0x3B3250. The last knot has no cubic, but the room of one: the frames come after it.
    fn write(self, out: &mut [u8]) {
        let (cubics, frames) = out.split_at_mut(self.knots * 16);
        let frames = frames.as_chunks_mut().0;
        for ((at, cubic), frame) in spans(self.points).zip(cubics.as_chunks_mut::<16>().0).zip(&mut *frames) {
            words(polynomial(self.points, at).map(f32::to_bits), cubic);
            *frame = self.points.frame(at).to_le_bytes();
        }
        frames[self.knots - 1] = self.points.frame(self.points.len() - 1).to_le_bytes();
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
        let name = kept(self.name, LIST_NAME);
        head[..name.len()].copy_from_slice(name);
        let numbers = [self.kinds.len() as u32, (from_head - LIST_NAME) as u32, u32::from(self.kind)];
        words(numbers, &mut head[LIST_NAME..]);
    }
}

/// How many bytes a clip takes when it is cooked (0x3B50D0).
pub fn size(clip: Spline<'_>) -> usize {
    let tables = HEAD + usize::from(clip.bones) * (TRACK + CHANNELS * CHANNEL);
    let curves: usize = clip.curves().map(|points| Curve::new(points).bytes()).sum();
    let lists: usize = clip.lists().map(|marks| LIST + marks.bytes()).sum();
    tables + curves + lists
}

/// Cooks a clip into its room, which is [`size`] bytes, all nought: what stands behind a name and in the last knot's cubic
/// stays so (0x3B4F40).
pub fn cook<'n>(
    clip: Spline<'_>,
    names: impl Iterator<Item = &'n [u8]>,
    checksum: impl Fn(&[u8]) -> u32,
    out: &mut [u8],
) {
    let table = usize::from(clip.bones) * TRACK;
    let (head, rest) = out.split_at_mut(HEAD);
    let (tracks, rest) = rest.split_at_mut(table);
    let (channels, mut data) = rest.split_at_mut(table);
    write_tracks(names, checksum, tracks);
    let mut written = 0;
    for (at, points) in clip.curves().enumerate() {
        let curve = Curve::new(points);
        let channel = at * CHANNEL;
        words([curve.knots as u32, (table - channel + written) as u32], &mut channels[channel..]);
        curve.write(data.split_off_mut(..curve.bytes()).expect("room for a channel"));
        written += curve.bytes();
    }
    let lists = HEAD + 2 * table + written;
    let count = clip.lists().len();
    let (heads, mut marks) = data.split_at_mut(count * LIST);
    let mut from_head = heads.len();
    for (list, head) in clip.lists().zip(heads.as_chunks_mut::<LIST>().0) {
        let bytes = list.bytes();
        list.write(from_head, head, marks.split_off_mut(..bytes).expect("room for a list's marks"));
        from_head = from_head + bytes - LIST;
    }
    assert!(marks.is_empty(), "a clip as large as was counted");
    let bones = u32::from(clip.bones);
    // where no list is, the file format has this instead of its place
    let lists = if count == 0 { u32::MAX } else { (lists - 8) as u32 };
    words([HEAD as u32, bones, count as u32, lists, bones, (HEAD + table) as u32, u32::from(clip.kind)], head);
}

/// Coefficients in ascending powers of the frame relative to the span's first
/// knot. 0x3B33B0 repeats the last knot beyond the end. Group the products and
/// sums in SSE order, including the last point's signed zero.
fn polynomial(points: Points<'_>, i: usize) -> [f32; 4] {
    let last = points.len() - 1;
    let [p3, p2, p1, p0] = [i - 3, i - 2, i - 1, i].map(|at| points.value(at));
    let [f2, f1, f0, next] = [i - 2, i - 1, i, i + 1].map(|at| points.frame(at));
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
mod tests {
    use alloc::vec;

    use super::*;
    use crate::clip::{Clip, Kind};

    fn points(points: &[[f32; 2]]) -> Vec<u8> {
        points.as_flattened().iter().flat_map(|word| word.to_le_bytes()).collect()
    }

    #[test]
    fn a_curve_held_at_its_ends_is_one_cubic_and_a_spare() {
        let bytes = points(&[[0., 0.], [0., 0.], [0., 0.], [0., 1.], [1., 1.]]);
        let curve = Curve::new(bytes[..].into());
        assert_eq!(curve.bytes(), 2 * KNOT);
        assert_eq!(polynomial(curve.points, 3), [0., 0., 0., 1.]);
    }

    #[test]
    fn repeated_knots_do_not_shift_control_points() {
        let bytes = points(&[0., 0., 0., 0., 1.0e-7, 1.1e-7, 1., 1., 2.].map(|frame| [frame, 1.]));
        let points = Points::from(&bytes[..]);
        assert_eq!(spans(points).collect::<Vec<_>>(), [3, 5, 7]);
        assert_eq!(Curve::new(points).knots, 4);
    }

    #[test]
    fn tracks_are_in_the_order_of_checksums_then_of_names() {
        let long = [42; 70];
        let names: [&[u8]; 4] = [b"z", &long, b"b", b"c"];
        let mut out = vec![0; 4 * TRACK];
        write_tracks(
            names.into_iter(),
            |name| match name {
                b"c" => 0,
                [42, ..] => {
                    assert_eq!(name.len(), 63);
                    u32::MAX
                }
                _ => 5,
            },
            &mut out,
        );
        let records = out.as_chunks::<TRACK>().0;
        let bones: Vec<_> = records.iter().map(|record| record[NAME + 4]).collect();
        assert_eq!(bones, [3, 2, 0, 1]);
        assert_eq!(records[3][62..64], [42, 0]);
    }

    /// Two bones whose channels stand still at the channel's number, and one list.
    #[test]
    fn a_cooked_clip_reads_as_its_file_says() {
        let mut file = Vec::from([2, 0, 2, 0]);
        file.extend([0; 2 * CHANNELS * 8]);
        for (count, kind) in [(1, 1), (2, 2)] {
            file.extend([0, 0, 0, 0, 0, 0, 0, 0, count, 0, count, kind, 0, 0, 0, 0]);
        }
        for channel in 0..2 * CHANNELS {
            let value = channel as f32;
            file.extend(5u32.to_le_bytes());
            file.extend(points(&[[0., value], [0., value], [0., value], [0., value], [64., value]]));
        }
        file.extend(points(&[[1.0, 2.0]])[..4].iter());
        file.extend(b"\x09jump\0\0\0");
        file.extend(points(&[[3.0, 4.0]]));
        file.extend(b"\x07\x08step\0\0");
        let clip = Spline::read(&file).unwrap();
        let mut out = vec![0; size(clip)];
        cook(clip, [&b"b"[..], b"a"].into_iter(), |name| u32::from(name[0]), &mut out);
        let cooked = Clip::new(&out);
        assert_eq!((cooked.kind(), cooked.seconds()), (Kind::Moves, 64.0 / 30.0));
        // `a` is the file's second bone and the first track
        assert_eq!(cooked.bone(0).place(30.0).to_array(), [9.0, 10.0, 11.0]);
        assert_eq!(cooked.bone(1).scale(7.0).to_array(), [6.0, 7.0, 8.0]);
        let lists: Vec<_> = cooked.marks().map(|list| (list.frames().collect::<Vec<_>>(), list.mark(0))).collect();
        assert_eq!(lists, [(vec![1.0], 9), (vec![3.0, 4.0], 0xFF)]);
        assert_eq!(cooked.domain(b"step", 0b10, 3.9 / 30.0), Some(8));
        // two bones' heads of nine channels, each with two knots, and no list
        assert_eq!(cooked.motion().len(), 2 * CHANNELS * (CHANNEL + 2 * KNOT));
    }
}
