//! Convert a clip's B-splines to the layout read by [`crate::clip`]. The size
//! pass and the writer share one definition of a usable span.

use core::mem::MaybeUninit;

pub const CHANNELS: usize = 9;
pub const HEADER_BYTES: usize = size_of::<Header>();
pub const CHANNEL_BYTES: usize = 8;
const MARK_LIST_BYTES: usize = size_of::<ListHeader>();
const MARK_BYTES: usize = 5;
const KNOT_EPSILON: f32 = 1.0e-7;

/// All offsets are from the field holding the corresponding table count
/// or from the start of the clip, as read by [`crate::clip::Clip`].
#[repr(C)]
pub struct Header {
    tracks: u32,
    track_count: u32,
    lists: u32,
    first_list: u32,
    bones: u32,
    channels: u32,
    kind: u32,
}

impl Header {
    pub fn new(bones: u16, kind: u8, lists: u8, list_offset: usize) -> Self {
        Self {
            tracks: HEADER_BYTES as u32,
            track_count: u32::from(bones),
            lists: u32::from(lists),
            // The on-disk representation of an absent list table.
            first_list: if lists == 0 { u32::MAX } else { (list_offset - 8) as u32 },
            bones: u32::from(bones),
            channels: (HEADER_BYTES + usize::from(bones) * size_of::<Track>()) as u32,
            kind: u32::from(kind),
        }
    }
}

fn label<const N: usize>(name: &[u8]) -> [u8; N] {
    let n = name.len().min(N - 1);
    let mut bytes = [0; N];
    bytes[..n].copy_from_slice(&name[..n]);
    bytes
}

/// The 0x48-byte record looked up by skeleton track. No pointer to a
/// configuration or any padding from a temporary stack table survives.
#[repr(C)]
pub struct Track {
    name: [u8; 64],
    checksum: u32,
    index: u32,
}

impl Track {
    pub fn new(index: usize, name: &[u8], checksum: impl FnOnce(&[u8]) -> u32) -> Self {
        let checksum = checksum(&name[..name.len().min(63)]);
        Self { name: label(name), checksum, index: index as u32 }
    }

    pub fn sort(tracks: &mut [Self]) {
        tracks.sort_unstable_by(|a, b| a.checksum.cmp(&b.checksum).then_with(|| a.name.cmp(&b.name)));
    }
}

#[repr(C)]
pub struct ListHeader {
    name: [u8; 32],
    count: u32,
    offset: u32,
    kind: u32,
}

const _: () = {
    assert!(HEADER_BYTES == 28);
    assert!(size_of::<Track>() == CHANNELS * CHANNEL_BYTES);
    assert!(MARK_LIST_BYTES == 44);
};

/// One list of marks in a fixed-up spline clip. Both layouts pack the
/// frames as bytes. The cooked representation puts the kinds first.
pub struct List<'a> {
    frames: &'a [u8],
    kinds: &'a [u8],
    name: [u8; 32],
    kind: u8,
}

impl<'a> List<'a> {
    pub fn new(body: &'a [u8], name: &[u8], kind: u8) -> Option<Self> {
        if !body.len().is_multiple_of(MARK_BYTES) {
            return None;
        }
        let (frames, kinds) = body.split_at(body.len() / MARK_BYTES * 4);
        Some(Self { frames, kinds, name: label(name), kind })
    }

    pub fn bytes(&self) -> usize {
        self.kinds.len() + self.frames.len()
    }

    /// The first mark is `offset` bytes past the start of this list's header.
    pub fn write(self, offset: usize, out: &mut [MaybeUninit<u8>]) -> ListHeader {
        let (kinds, frames) = out.split_at_mut(self.kinds.len());
        kinds.write_copy_of_slice(self.kinds);
        frames.write_copy_of_slice(self.frames);
        ListHeader {
            name: self.name,
            count: self.kinds.len() as u32,
            offset: (offset - size_of_val(&self.name)) as u32,
            kind: u32::from(self.kind),
        }
    }
}

/// One channel in a loaded spline resource. Each pair is a frame and a control value.
#[derive(Clone, Copy, Debug)]
pub struct Curve<'a> {
    points: &'a [[f32; 2]],
    knots: usize,
}

/// The native reader starts at knot three. Repeated knots still contribute
/// control points to later spans, so they cannot be removed from the input.
fn spans(points: &[[f32; 2]]) -> impl Iterator<Item = usize> + '_ {
    points.windows(2).enumerate().skip(3).filter_map(|(i, pair)| (pair[1][0] - pair[0][0] >= KNOT_EPSILON).then_some(i))
}

impl<'a> Curve<'a> {
    pub fn new(points: &'a [[f32; 2]]) -> Option<Self> {
        if points.is_empty() {
            return None;
        }
        Some(Self { points, knots: spans(points).count() + 1 })
    }

    pub fn knots(self) -> usize {
        self.knots
    }

    /// Four coefficients and one frame per knot. The last has no coefficients,
    /// but the engine reserves its four words and expects the frames after them.
    pub fn words(self) -> usize {
        self.knots * 5
    }

    /// 0x3B3250. Initialize the spare slot as well so the complete buffer can be borrowed as bytes.
    pub fn write(self, out: &mut [MaybeUninit<f32>]) {
        let (cubics, frames) = out[..self.words()].split_at_mut(4 * self.knots);
        for (index, i) in spans(self.points).enumerate() {
            let at = 4 * index;
            let [a, b, c, d] = polynomial(self.points, i);
            cubics[at].write(a);
            cubics[at + 1].write(b);
            cubics[at + 2].write(c);
            cubics[at + 3].write(d);
            frames[index].write(self.points[i][0]);
        }
        cubics[(self.knots - 1) * 4..].fill(MaybeUninit::new(0.));
        frames[self.knots - 1].write(self.points[self.points.len() - 1][0]);
    }
}

/// 0x3B50D0. The bone remapping and the channel headers take one table each.
pub fn size<'a>(curves: impl Iterator<Item = Curve<'a>>, lists: impl Iterator<Item = u16>) -> Option<u32> {
    let tracks = curves.map(|curve| 2 * CHANNEL_BYTES as u64 + 4 * curve.words() as u64).sum::<u64>();
    let marks = lists.map(|n| MARK_LIST_BYTES as u64 + MARK_BYTES as u64 * u64::from(n)).sum::<u64>();
    (HEADER_BYTES as u64 + tracks + marks).try_into().ok()
}

/// Coefficients in ascending powers of the frame relative to the span's first
/// knot. 0x3B33B0 repeats the last knot beyond the end. Group the products and
/// sums in SSE order, including the last point's signed zero.
fn polynomial(points: &[[f32; 2]], i: usize) -> [f32; 4] {
    let last = points.len() - 1;
    let [p3, p2, p1, p0] = [points[i - 3][1], points[i - 2][1], points[i - 1][1], points[i][1]];
    let right = points[(i + 2).min(last)][0];
    let d0 = points[i - 1][0] - points[i - 2][0];
    let d1 = points[i][0] - points[i - 1][0];
    let d2 = points[i + 1][0] - points[i][0];
    let d3 = right - points[i + 1][0];
    let d4 = points[(i + 3).min(last)][0] - right;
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
    use super::*;

    #[test]
    fn clamped_curve_and_spare_cubic() {
        let points = [[0., 0.], [0., 0.], [0., 0.], [0., 1.], [1., 1.]];
        let curve = Curve::new(&points).unwrap();
        assert_eq!(curve.knots(), 2);
        assert_eq!(curve.words(), 10);
        assert_eq!(polynomial(&points, 3), [0., 0., 0., 1.]);
        assert_eq!(size([curve; CHANNELS].into_iter(), [2, 1].into_iter()), Some(28 + 144 + 9 * 40 + 88 + 15));
    }

    #[test]
    fn track_order_uses_unsigned_checksum_and_breaks_ties_by_name() {
        let mut tracks = [
            Track::new(0, b"z", |_| 5),
            Track::new(1, &[42; 70], |n| {
                assert_eq!(n.len(), 63);
                u32::MAX
            }),
            Track::new(2, b"b", |_| 5),
            Track::new(3, b"c", |_| 0),
        ];
        Track::sort(&mut tracks);
        assert_eq!(tracks.each_ref().map(|t| t.index), [3, 2, 0, 1]);
        assert_eq!(tracks[3].name[63], 0);
    }

    #[test]
    fn event_header_measures_from_its_count() {
        let body = [0, 0, 0, 0, 0, 0, 128, 63, 1, 7];
        let list = List::new(&body, &[42; 32], 2).unwrap();
        let header = list.write(44, &mut [MaybeUninit::uninit(); 10]);
        assert_eq!(header.name[31], 0);
        assert_eq!((header.count, header.offset, header.kind), (2, 12, 2));
        assert!(List::new(&body[..9], b"", 2).is_none());
    }

    #[test]
    fn repeated_knots_do_not_shift_control_points() {
        let times = [0., 0., 0., 0., 1.0e-7, 1.1e-7, 1., 1., 2.];
        let points = times.map(|frame| [frame, 1.]);
        assert_eq!(spans(&points).collect::<alloc::vec::Vec<_>>(), [3, 5, 7]);
        assert_eq!(Curve::new(&points).unwrap().knots(), 4);
        assert!(Curve::new(&[]).is_none());
    }
}
