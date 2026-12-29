//! A clip as its file has it (`.b-spline`): for each bone nine curves of control points, then lists of marks. The file is read
//! as it is. The game put addresses into the slots in front of the curves and the lists (0x3B4EA0); a curve follows the one
//! before it, so nothing needs them.

/// Four little-endian bytes of a float.
type Word = [u8; 4];
/// A control point: its frame and its value.
type PointBytes = [Word; 2];

pub const CHANNELS: usize = 9;
/// In front of all: how many bones, how many lists, and the kind of the clip.
const HEAD: usize = 4;
/// What the file keeps free for a curve's address, and for a list's; a list's has its numbers behind that.
const CURVE_SLOT: usize = 8;
const LIST_SLOT: usize = 16;
/// Two frames nearer than this are one knot.
const KNOT_EPSILON: f32 = 1.0e-7;

/// The control points of one channel.
#[derive(Clone, Copy, Debug)]
pub struct Points<'a>(&'a [PointBytes]);

impl<'a> Points<'a> {
    pub(crate) fn len(self) -> usize {
        self.0.len()
    }

    pub(crate) fn frame(self, at: usize) -> f32 {
        f32::from_le_bytes(self.0[at][0])
    }

    pub(crate) fn value(self, at: usize) -> f32 {
        f32::from_le_bytes(self.0[at][1])
    }

    /// The points at which a cubic begins that lasts until the next. The game's reader starts at the fourth. Repeated knots
    /// still contribute control points to later spans, so they cannot be removed from the input.
    #[inline]
    pub(crate) fn spans(self) -> impl Iterator<Item = usize> {
        let spans = (3..).zip(self.0.get(3..).unwrap_or_default().array_windows());
        spans.filter(|(_, [at, next])| frame(next) - frame(at) >= KNOT_EPSILON).map(|(at, _)| at)
    }

    fn goes_back(self) -> bool {
        !self.0.array_windows().all(|[at, next]| frame(at) <= frame(next))
    }
}

fn frame(point: &PointBytes) -> f32 {
    f32::from_le_bytes(point[0])
}

impl<'a> From<&'a [u8]> for Points<'a> {
    fn from(bytes: &'a [u8]) -> Self {
        Self(bytes.as_chunks().0.as_chunks().0)
    }
}

/// A list of marks: where each is, in frames, and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marks<'a> {
    pub frames: &'a [u8],
    pub kinds: &'a [u8],
    pub name: &'a [u8],
    pub kind: u8,
}

/// Why a file is no clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It ends before all it says it has.
    Short,
    /// A curve that takes no time, and so has no cubic.
    NoTime,
    /// A curve whose control points go back in time.
    GoesBack,
    /// A list with fewer kinds than marks.
    NoKind,
    /// More behind the last list.
    Long,
}

/// A clip's file that was read through once: every curve and every list is there.
#[derive(Clone, Copy, Debug)]
pub struct Spline<'a> {
    pub bones: u16,
    pub kind: u8,
    lists: &'a [[u8; LIST_SLOT]],
    curves: &'a [u8],
    marks: &'a [u8],
}

impl<'a> Spline<'a> {
    #[optimize(speed)]
    pub fn read(file: &'a [u8]) -> Result<Self, Broken> {
        let mut rest = file;
        let head = take(&mut rest, HEAD)?;
        let (bones, lists, kind) = (u16::from_le_bytes([head[0], head[1]]), usize::from(head[2]), head[3]);
        take(&mut rest, usize::from(bones) * CHANNELS * CURVE_SLOT)?;
        let lists = take(&mut rest, lists * LIST_SLOT)?.as_chunks().0;
        let curves = rest;
        for _ in 0..usize::from(bones) * CHANNELS {
            let curve = curve(&mut rest)?;
            if curve.goes_back() {
                return Err(Broken::GoesBack);
            }
            curve.spans().next().ok_or(Broken::NoTime)?;
        }
        let marks = rest;
        for slot in lists {
            list(slot, &mut rest)?;
        }
        if !rest.is_empty() {
            return Err(Broken::Long);
        }
        Ok(Self { bones, kind, lists, curves, marks })
    }

    /// Every bone's nine channels, bone by bone.
    pub fn curves(self) -> impl Iterator<Item = Points<'a>> {
        let mut rest = self.curves;
        (0..usize::from(self.bones) * CHANNELS).map(move |_| curve(&mut rest).expect("a curve that was read before"))
    }

    pub fn lists(self) -> impl ExactSizeIterator<Item = Marks<'a>> {
        let mut rest = self.marks;
        self.lists.iter().map(move |slot| list(slot, &mut rest).expect("a list that was read before"))
    }
}

fn take<'a>(rest: &mut &'a [u8], bytes: usize) -> Result<&'a [u8], Broken> {
    rest.split_off(..bytes).ok_or(Broken::Short)
}

fn curve<'a>(rest: &mut &'a [u8]) -> Result<Points<'a>, Broken> {
    let count = take(rest, 4)?.first_chunk().map_or(0, |count| u32::from_le_bytes(*count));
    let bytes = (count as usize).checked_mul(size_of::<PointBytes>()).ok_or(Broken::Short)?;
    Ok(take(rest, bytes)?.into())
}

/// A list's numbers are in its slot. Its body ends on a whole word, counted from its kinds on.
fn list<'a>(slot: &[u8; LIST_SLOT], rest: &mut &'a [u8]) -> Result<Marks<'a>, Broken> {
    let (count, kinds, kind) = (usize::from(u16::from_le_bytes([slot[8], slot[9]])), usize::from(slot[10]), slot[11]);
    if kinds < count {
        return Err(Broken::NoKind);
    }
    let frames = take(rest, 4 * count)?;
    let name = rest.get(kinds..).ok_or(Broken::Short)?;
    let name = &name[..name.iter().position(|&byte| byte == 0).ok_or(Broken::Short)?];
    let body = take(rest, (kinds + name.len() + 1).next_multiple_of(4))?;
    Ok(Marks { frames, kinds: &body[..count], name, kind })
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;

    /// One bone of nine curves with five points each, and a list `step` of two marks.
    fn file() -> Vec<u8> {
        let mut file = Vec::from([1, 0, 1, 2]);
        file.extend([0xEE; CHANNELS * CURVE_SLOT]);
        file.extend([0xEE; 8]);
        file.extend([2, 0, 2, 1, 0xEE, 0xEE, 0xEE, 0xEE]);
        for channel in 0..CHANNELS {
            file.extend(5u32.to_le_bytes());
            for frame in [1.5, 1.5, 1.5, 1.5, 2.5] {
                file.extend([frame, channel as f32].map(f32::to_le_bytes).as_flattened());
            }
        }
        file.extend([3.0f32, 4.0].map(f32::to_le_bytes).as_flattened());
        file.extend(b"\x07\x08step\0\xEE");
        file
    }

    #[test]
    fn a_file_says_where_all_its_parts_are() {
        let file = file();
        let clip = Spline::read(&file).unwrap();
        assert_eq!((clip.bones, clip.kind), (1, 2));
        let values: Vec<_> = clip.curves().map(|points| (points.len(), points.frame(0), points.value(0))).collect();
        assert_eq!(values, core::array::from_fn::<_, CHANNELS, _>(|channel| (5, 1.5, channel as f32)));
        let frames = [3.0f32, 4.0].map(f32::to_le_bytes);
        let lists: Vec<_> = clip.lists().collect();
        assert_eq!(lists, [Marks { frames: frames.as_flattened(), kinds: &[7, 8], name: b"step", kind: 1 }]);
    }

    #[test]
    fn a_file_that_ends_early_or_late_is_no_clip() {
        let mut file = file();
        for end in 0..file.len() {
            assert_eq!(Spline::read(&file[..end]).unwrap_err(), Broken::Short, "{end} bytes");
        }
        file.push(0);
        assert_eq!(Spline::read(&file).unwrap_err(), Broken::Long);
        // fewer kinds than marks
        file.pop();
        file[HEAD + CHANNELS * CURVE_SLOT + 10] = 1;
        assert_eq!(Spline::read(&file).unwrap_err(), Broken::NoKind);
        // the first curve's last point is before the others
        let frame = HEAD + CHANNELS * CURVE_SLOT + LIST_SLOT + 4 + 4 * 8;
        let was = file[frame..frame + 4].to_vec();
        file[frame..frame + 4].copy_from_slice(&1.0f32.to_le_bytes());
        assert_eq!(Spline::read(&file).unwrap_err(), Broken::GoesBack);
        file[frame..frame + 4].copy_from_slice(&was);
        // a curve that says it has more points than there are bytes
        file[HEAD + CHANNELS * CURVE_SLOT + LIST_SLOT..][..4].fill(0xFF);
        assert_eq!(Spline::read(&file).unwrap_err(), Broken::Short);
        file[HEAD + CHANNELS * CURVE_SLOT + LIST_SLOT..][..4].fill(0);
        assert_eq!(Spline::read(&file).unwrap_err(), Broken::NoTime);
    }
}
