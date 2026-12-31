//! Which part of the screen can show glass, and what lights it.
//!
//! The look (vostok/glass_layer.rs `Looks`) asks the GPU: the sheets are drawn for
//! their view depth over a whole frame, and the fills of glass_composite.ps say
//! for each of [`STEPS`] where glass is seen or could be uncovered by a step of
//! the eye as long. The answer comes some frames later, and holds for a frame
//! whose eye is within a step of the look's ([`Answer`]). What it was not
//! asked is not taken as hidden: a sheet that was not drawn then, one that has
//! moved since, and what of a sheet was off that screen can be anywhere in
//! their boxes ([`shown`]). So a pane is in the first frame that shows it.

#![forbid(unsafe_code)]

use super::{Ball, Rect, Region};
use crate::vostok::occlusion::BoundKey;

/// The steps of the eye the look answers for, metres (glass_composite.ps STEPS):
/// a hand's sway, a creep, a walk and a sprint over the frames an answer is used for.
pub const STEPS: [f32; 4] = [0.004, 0.03, 0.12, 0.35];

/// What the frame draws nearest (the near plane), metres.
const NEAR: f32 = 0.05;
/// Glass is no nearer to the eye than this: a body stops at a pane before its eye does.
const CLEARANCE: f32 = 0.25;
/// About a pixel of the screen: what the arithmetic of two cameras is not trusted with.
const SLACK: f32 = 1e-3;

/// A frame's camera without its jitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: [f32; 3],
    /// Its right, up and forward in the world, unit.
    pub axes: [[f32; 3]; 3],
    /// The cotangents of its half angles: the projection's [0][0] and [1][1].
    pub lens: [f32; 2],
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// A sheet as the frame notes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// Its world box: min x, y, z, max x, y, z.
    pub bounds: [f32; 6],
    /// The surface and its box: another surface, or this one moved, has another.
    pub key: BoundKey,
}

impl Sheet {
    /// Whether a ball reaches its box.
    fn reached_by(&self, ball: &Ball) -> bool {
        let b = &self.bounds;
        let out = [0, 1, 2].map(|k| (b[k] - ball.centre[k]).max(ball.centre[k] - b[3 + k]).max(0.0));
        dot(out, out) <= ball.radius * ball.radius
    }

    fn overlaps(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        (0..3).all(|k| self.bounds[k] <= high[k] && self.bounds[3 + k] >= low[k])
    }
}

/// What the look marked for a step: a rectangle of its scene's pixels, and the
/// least view depth of the glass in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub rect: Rect,
    pub nearest: f32,
}

/// The pixels of a side of a texel of the look's marks.
const TILE: i32 = 8;

impl Mark {
    /// As TOTAL writes it: none where nothing was marked, or for numbers it does not write.
    pub fn parse(texel: [f32; 4]) -> Option<Mark> {
        let [across, down, nearest, count] = texel;
        if !(count > 0.0 && nearest > 0.0 && across >= 0.0 && down >= 0.0) {
            return None;
        }
        let [(left, right), (top, bottom)] = [across, down].map(|sides| (sides as i32 / 4096, sides as i32 % 4096));
        Some(Mark { rect: Rect { left: left * TILE, top: top * TILE, right: (right + 1) * TILE, bottom: (bottom + 1) * TILE }, nearest })
    }
}

/// The sheets a look can hold (the most any map has is 198); a frame with more is not looked at.
pub const LOOKED: usize = 256;

/// What a look asked about: its frame's camera, size and sheets.
#[derive(Clone, Copy)]
pub struct Asked {
    pub camera: Camera,
    pub size: [u32; 2],
    /// The keys of its sheets, sorted.
    keys: [Option<BoundKey>; LOOKED],
    count: usize,
}

impl Asked {
    /// None for more sheets than a look holds.
    pub fn of(camera: Camera, size: [u32; 2], sheets: &[Sheet]) -> Option<Asked> {
        let mut keys = [None; LOOKED];
        let held = keys.get_mut(..sheets.len())?;
        held.iter_mut().zip(sheets).for_each(|(key, sheet)| *key = Some(sheet.key));
        held.sort_unstable();
        Some(Asked { camera, size, keys, count: sheets.len() })
    }

    fn has(&self, sheet: &Sheet) -> bool {
        self.keys[..self.count].binary_search(&Some(sheet.key)).is_ok()
    }

    /// Whether all of a box was on its screen.
    fn showed(&self, bounds: &[f32; 6]) -> bool {
        let Camera { eye, axes, lens } = self.camera;
        corners(bounds).into_iter().all(|corner| {
            let [x, y, z] = axes.map(|axis| dot(axis, sub(corner, eye)));
            x.abs() * lens[0] <= z && y.abs() * lens[1] <= z
        })
    }
}

fn corners(bounds: &[f32; 6]) -> [[f32; 3]; 8] {
    core::array::from_fn(|corner| core::array::from_fn(|k| bounds[if corner >> k & 1 == 0 { k } else { 3 + k }]))
}

/// A look's answer: what it marked for each of [`STEPS`].
#[derive(Clone, Copy)]
pub struct Answer {
    pub asked: Asked,
    pub marks: [Option<Mark>; STEPS.len()],
}

/// A rectangle of the screen (x and y from -1 to 1, y up; never empty) and the
/// least view depth of what is in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    left: f32,
    bottom: f32,
    right: f32,
    top: f32,
    nearest: f32,
}

impl Bounds {
    pub const SCREEN: Bounds = Bounds { left: -1.0, bottom: -1.0, right: 1.0, top: 1.0, nearest: NEAR };

    fn point(x: f32, y: f32, nearest: f32) -> Bounds {
        Bounds { left: x, bottom: y, right: x, top: y, nearest }
    }

    fn with(self, other: Bounds) -> Bounds {
        Bounds {
            left: self.left.min(other.left),
            bottom: self.bottom.min(other.bottom),
            right: self.right.max(other.right),
            top: self.top.max(other.top),
            nearest: self.nearest.min(other.nearest),
        }
    }

    fn common(self, other: Bounds) -> Option<Bounds> {
        let both = Bounds {
            left: self.left.max(other.left),
            bottom: self.bottom.max(other.bottom),
            right: self.right.min(other.right),
            top: self.top.min(other.top),
            nearest: self.nearest.max(other.nearest),
        };
        (both.left < both.right && both.bottom < both.top).then_some(both)
    }

    /// What of it is outside `other`, as one rectangle.
    fn beside(self, other: Bounds) -> Option<Bounds> {
        let Bounds { left, bottom, right, top, .. } = self;
        let strips = [
            Bounds { right: right.min(other.left), ..self },
            Bounds { left: left.max(other.right), ..self },
            Bounds { top: top.min(other.bottom), ..self },
            Bounds { bottom: bottom.max(other.top), ..self },
        ];
        strips.into_iter().filter(|strip| strip.left < strip.right && strip.bottom < strip.top).reduce(Bounds::with)
    }

    /// What a view shows of a world box, none when nothing. `view_projection`
    /// takes a row vector to clip space.
    pub fn of_box(view_projection: &[f32; 16], bounds: &[f32; 6]) -> Option<Bounds> {
        let m = view_projection;
        let clip = corners(bounds).map(|[x, y, z]| [0, 1, 3].map(|k| x * m[k] + y * m[4 + k] + z * m[8 + k] + m[12 + k]));
        if clip.iter().flatten().any(|at| !at.is_finite()) {
            return Some(Bounds::SCREEN);
        }
        // All of it beyond one side of the view, or behind the eye.
        let beyond = |out: fn([f32; 3]) -> bool| clip.iter().all(|&corner| out(corner));
        if beyond(|[_, _, w]| w < NEAR) || beyond(|[x, _, w]| x > w) || beyond(|[x, _, w]| x < -w) || beyond(|[_, y, w]| y > w) || beyond(|[_, y, w]| y < -w) {
            return None;
        }
        let shown = |[x, y, w]: [f32; 3]| Bounds::point(x / w, y / w, w);
        // The corners before the eye, and where the edges to those behind it pass the near plane.
        let ahead = clip.iter().filter(|corner| corner[2] >= NEAR).map(|&corner| shown(corner));
        let crossing = (0..8).flat_map(|from| [1, 2, 4].map(|edge| (from, from | edge))).filter_map(|(from, to)| {
            let (a, b) = (clip[from], clip[to]);
            ((a[2] < NEAR) != (b[2] < NEAR)).then(|| {
                let part = (NEAR - a[2]) / (b[2] - a[2]);
                shown([a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part, NEAR])
            })
        });
        ahead.chain(crossing).reduce(Bounds::with)?.common(Bounds::SCREEN)
    }

    /// Its pixels in a scene of `size`, with the margin.
    fn region(self, size: [u32; 2]) -> Region {
        let [width, height] = size.map(|side| side as f32);
        Region::around([(self.left * 0.5 + 0.5) * width, (0.5 - self.top * 0.5) * height, (self.right * 0.5 + 0.5) * width, (0.5 - self.bottom * 0.5) * height], size)
    }
}

/// Where a frame can show see-through glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub region: Region,
    /// The glass there is no nearer than this, view depth in metres.
    pub nearest: f32,
}

/// Where a frame's scene can show see-through glass, none where it cannot.
pub fn shown(now: &Camera, view_projection: &[f32; 16], size: [u32; 2], sheets: &[Sheet], answer: Option<&Answer>) -> Option<Seen> {
    let own = |sheet: &Sheet| Bounds::of_box(view_projection, &sheet.bounds);
    let all = sheets.iter().filter_map(own).reduce(Bounds::with)?;
    let shown = |bounds: Bounds| Seen { region: bounds.region(size), nearest: bounds.nearest };
    let within = |answer: &Answer| {
        let moved = sub(now.eye, answer.asked.camera.eye);
        // A NaN is within no step.
        STEPS.iter().position(|step| dot(moved, moved) <= step * step)
    };
    let held = answer.filter(|answer| answer.asked.size == size).and_then(|answer| Some((answer, within(answer)?)));
    let Some((Answer { asked, marks }, step)) = held else { return Some(shown(all)) };
    let shared = shared_screen(&asked.camera, now);
    let unknown = sheets.iter().filter_map(|sheet| {
        let own = own(sheet)?;
        if !asked.has(sheet) {
            return Some(own);
        }
        let beside = shared.map_or(Some(own), |shared| own.beside(shared))?;
        (!asked.showed(&sheet.bounds)).then_some(beside)
    });
    // The eye can have gone as far towards it.
    let marked = marks[step].map(|mark| Bounds { nearest: (mark.nearest - STEPS[step]).max(NEAR), ..carried(&mark, asked, now) });
    let seen = marked.into_iter().chain(unknown).reduce(Bounds::with)?;
    Some(shown(seen.common(all)?))
}

/// Where a mark's glass is in the frame of `now`: the points of its rectangle's
/// rays from its least depth on.
fn carried(mark: &Mark, asked: &Asked, now: &Camera) -> Bounds {
    let Camera { eye, axes: [right, up, ahead], lens } = asked.camera;
    let [width, height] = asked.size.map(|side| side as f32);
    let moved = sub(eye, now.eye);
    let Rect { left, top, right: end, bottom } = mark.rect;
    let points = [(left, top), (end, top), (left, bottom), (end, bottom)].into_iter().flat_map(|(x, y)| {
        let across = (x as f32 / width * 2.0 - 1.0) / lens[0];
        let rise = (1.0 - y as f32 / height * 2.0) / lens[1];
        let ray: [f32; 3] = core::array::from_fn(|k| ahead[k] + right[k] * across + up[k] * rise);
        // The nearest point of the ray, and where the farther ones go to.
        [core::array::from_fn(|k| moved[k] + ray[k] * mark.nearest), ray]
    });
    points
        .map(|from_eye: [f32; 3]| {
            let [x, y, z] = now.axes.map(|axis| dot(axis, from_eye));
            (z > 1e-3).then(|| Bounds::point(x * now.lens[0] / z, y * now.lens[1] / z, NEAR))
        })
        // A point that is not ahead can be anywhere.
        .reduce(|a, b| Some(a?.with(b?)))
        .flatten()
        .unwrap_or(Bounds::SCREEN)
}

/// The part of `now`'s screen where all from [`CLEARANCE`] on was on `then`'s:
/// none when no part is sure to be.
fn shared_screen(then: &Camera, now: &Camera) -> Option<Bounds> {
    let moved = sub(now.eye, then.eye);
    let mut shared = Bounds::SCREEN;
    for (axis, sign) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
        // A side of `then`'s view: the points with inward . (point - its eye) >= 0.
        let inward: [f32; 3] = core::array::from_fn(|k| then.axes[2][k] / then.lens[axis] + sign * then.axes[axis][k]);
        let need = (-dot(inward, moved) / CLEARANCE).max(0.0);
        // Of `now`'s ray through (x, y): ahead + across x + rise y.
        let ahead = dot(inward, now.axes[2]);
        let (across, rise) = (dot(inward, now.axes[0]) / now.lens[0], dot(inward, now.axes[1]) / now.lens[1]);
        // Cut across the way the side changes most, for the worst of the other.
        let (slope, other, low, high) = if across.abs() >= rise.abs() {
            (across, rise, &mut shared.left, &mut shared.right)
        } else {
            (rise, across, &mut shared.bottom, &mut shared.top)
        };
        let lacks = need - ahead + other.abs();
        if slope > 0.0 {
            *low = low.max(lacks / slope - SLACK);
        } else if slope < 0.0 {
            *high = high.min(lacks / slope + SLACK);
        } else if !(lacks <= 0.0) {
            return None;
        }
    }
    shared.common(Bounds::SCREEN)
}

/// What a light, a probe or a decal is drawn on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Volume {
    Ball(Ball),
    /// Its middle and its three half sides.
    Box { centre: [f32; 3], sides: [[f32; 3]; 3] },
}

impl Volume {
    pub fn of_bounds(bounds: &[f32; 6]) -> Volume {
        let half = [0, 1, 2].map(|k| (bounds[3 + k] - bounds[k]) * 0.5);
        Volume::Box {
            centre: core::array::from_fn(|k| bounds[k] + half[k]),
            sides: core::array::from_fn(|k| core::array::from_fn(|axis| if axis == k { half[k] } else { 0.0 })),
        }
    }

    fn centre(&self) -> [f32; 3] {
        match self {
            Volume::Ball(ball) => ball.centre,
            Volume::Box { centre, .. } => *centre,
        }
    }

    /// How far along `way` it reaches from its middle, times the length of `way`.
    fn reach(&self, way: [f32; 3]) -> f32 {
        match self {
            Volume::Ball(ball) => ball.radius * core::f32::math::sqrt(dot(way, way)),
            Volume::Box { sides, .. } => sides.iter().map(|side| dot(*side, way).abs()).sum(),
        }
    }
}

/// The room the frame's glass is in: what the view shows in the region from the
/// nearest glass on. Half-spaces: a point p (x, y, z, 1) is in each where the sum
/// is not below 0.
#[derive(Clone, Copy)]
pub struct Sight {
    planes: [[f32; 4]; 5],
}

impl Sight {
    pub fn of(shown: &Seen, view_projection: &[f32; 16]) -> Sight {
        let m = view_projection;
        let column = |k: usize| [m[k], m[4 + k], m[8 + k], m[12 + k]];
        let [x, y, w] = [column(0), column(1), column(3)];
        let from = |a: [f32; 4], by: f32, sign: f32| core::array::from_fn(|k| sign * (a[k] - by * w[k]));
        let [left, bottom, right, top] = shown.region.on_screen();
        let ahead = [w[0], w[1], w[2], w[3] - shown.nearest];
        Sight { planes: [from(x, left, 1.0), from(x, right, -1.0), from(y, bottom, 1.0), from(y, top, -1.0), ahead] }
    }

    /// The same part of the screen from the eye on: what can be before the glass too.
    pub fn from_the_eye(self) -> Sight {
        let [left, right, bottom, top, _] = self.planes;
        Sight { planes: [left, right, bottom, top, [0.0; 4]] }
    }

    /// Whether any of a volume can be in it. One of numbers that are none can.
    pub fn holds(&self, volume: &Volume) -> bool {
        let centre = volume.centre();
        let outside = |[x, y, z, w]: &[f32; 4]| dot([*x, *y, *z], centre) + w + volume.reach([*x, *y, *z]) < 0.0;
        !self.planes.iter().any(outside)
    }

    /// Whether any of a sheet can be.
    pub fn shows(&self, sheet: &Sheet) -> bool {
        self.holds(&Volume::of_bounds(&sheet.bounds))
    }

    /// Whether any of a volume can be on the glass. A volume of numbers that
    /// are none can.
    pub fn meets(&self, volume: &Volume, sheets: &[Sheet]) -> bool {
        let centre = volume.centre();
        self.holds(volume) && match volume {
            Volume::Ball(ball) => !(ball.radius >= 0.0) || sheets.iter().any(|sheet| sheet.reached_by(ball)),
            Volume::Box { .. } => {
                let half = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|axis| volume.reach(axis));
                let [low, high] = [-1.0, 1.0].map(|sign| core::array::from_fn(|k| centre[k] + sign * half[k]));
                centre.iter().chain(&half).any(|at| at.is_nan()) || sheets.iter().any(|sheet| sheet.overlaps(low, high))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1920, 1080];

    /// An eye that looks along z, 90 degrees across, turned by `turn` radians to the right.
    fn camera(eye: [f32; 3], turn: f32) -> Camera {
        let (sin, cos) = turn.sin_cos();
        Camera { eye, axes: [[cos, 0.0, -sin], [0.0, 1.0, 0.0], [sin, 0.0, cos]], lens: [1.0, 16.0 / 9.0] }
    }

    fn view_projection(of: &Camera) -> [f32; 16] {
        // Row vectors: a point's clip x, y, z, w are its sums with the columns.
        let [right, up, ahead] = of.axes;
        let mut m = [0.0; 16];
        for (column, axis, by) in [(0, right, of.lens[0]), (1, up, of.lens[1]), (2, ahead, 1.0), (3, ahead, 1.0)] {
            for k in 0..3 {
                m[4 * k + column] = axis[k] * by;
            }
            m[12 + column] = -dot(axis, of.eye) * by;
        }
        m
    }

    fn sheet(centre: [f32; 3], half: f32, key: u64) -> Sheet {
        let [low, high] = [-half, half].map(|by| centre.map(|at| at + by));
        Sheet { bounds: [low[0], low[1], low[2], high[0], high[1], high[2]], key: BoundKey::test(key) }
    }

    fn answer(of: Camera, sheets: &[Sheet], marks: [Option<Mark>; STEPS.len()]) -> Answer {
        Answer { asked: Asked::of(of, SIZE, sheets).expect("few sheets"), marks }
    }

    fn seen(now: &Camera, sheets: &[Sheet], answer: Option<&Answer>) -> Option<Rect> {
        shown(now, &view_projection(now), SIZE, sheets, answer).map(|shown| shown.region.rect)
    }

    #[test]
    fn a_box_shows_where_its_corners_are() {
        let vp = view_projection(&camera([0.0; 3], 0.0));
        // Its nearer face, 10 m ahead, 2 m across.
        let ahead = Bounds::of_box(&vp, &[-1.0, -1.0, 10.0, 1.0, 1.0, 11.0]).expect("ahead");
        assert!((ahead.right - 0.1).abs() < 1e-6 && (ahead.top - 0.1 * 16.0 / 9.0).abs() < 1e-6);
        assert_eq!(Bounds::of_box(&vp, &[-1.0; 6].map(|at: f32| at * 2.0)), None);
        assert_eq!(Bounds::of_box(&vp, &[100.0, -1.0, 10.0, 102.0, 1.0, 11.0]), None);
        // Around the eye: the whole view.
        assert_eq!(Bounds::of_box(&vp, &[-1.0, -1.0, -1.0, 1.0, 1.0, 1.0]), Some(Bounds::SCREEN));
        assert_eq!(Bounds::of_box(&vp, &[f32::NAN; 6]), Some(Bounds::SCREEN));
    }

    #[test]
    fn a_box_beside_the_eye_is_not_in_the_view() {
        let vp = view_projection(&camera([0.0; 3], 0.0));
        // It reaches from behind the eye to before it, all of it right of the view.
        assert_eq!(Bounds::of_box(&vp, &[30.0, -1.0, -20.0, 32.0, 1.0, 20.0]), None);
        // This one's far end is in the view, at its right alone.
        let end = Bounds::of_box(&vp, &[30.0, -1.0, -20.0, 32.0, 1.0, 40.0]).expect("its end");
        assert!((end.left - 0.75).abs() < 1e-6 && end.right == 1.0);
    }

    #[test]
    fn with_no_answer_all_the_boxes_can_show_glass() {
        let now = camera([0.0; 3], 0.0);
        assert_eq!(seen(&now, &[], None), None);
        let sheets = [sheet([0.0, 0.0, 10.0], 1.0, 1)];
        let all = seen(&now, &sheets, None).expect("a box ahead");
        let asked = answer(camera([1.0, 0.0, 0.0], 0.0), &sheets, [None; STEPS.len()]);
        // A step longer than any it was asked for.
        assert_eq!(seen(&now, &sheets, Some(&asked)), Some(all));
    }

    #[test]
    fn what_the_look_found_hidden_shows_nothing() {
        let then = camera([0.0; 3], 0.0);
        let sheets = [sheet([0.0, 0.0, 10.0], 1.0, 1)];
        let mark = Mark { rect: Rect { left: 900, top: 500, right: 960, bottom: 540 }, nearest: 9.0 };
        let asked = answer(then, &sheets, [None, None, Some(mark), Some(mark)]);
        assert_eq!(seen(&then, &sheets, Some(&asked)), None);
        assert_eq!(seen(&camera([0.02, 0.0, 0.0], 0.0), &sheets, Some(&asked)), None);
        // A longer step has its own mark, carried to where it is now with the margin.
        let after = seen(&camera([0.1, 0.0, 0.0], 0.0), &sheets, Some(&asked)).expect("the mark");
        assert!(after.left < 900 - 32 && after.left > 900 - 60 && after.right >= 960 + 32 && after.right < 1010, "{after:?}");
    }

    #[test]
    fn what_the_look_did_not_see_can_be_anywhere_in_its_box() {
        let then = camera([0.0; 3], 0.0);
        let old = sheet([0.0, 0.0, 10.0], 1.0, 1);
        let asked = answer(then, &[old], [None; STEPS.len()]);
        // A sheet that was not there, or was elsewhere.
        let new = sheet([4.0, 0.0, 10.0], 1.0, 2);
        assert!(seen(&then, &[old, new], Some(&asked)).is_some_and(|rect| rect.left > 960));
        // A turn brings in what was beyond the screen: the part past it alone.
        let wide = sheet([10.0, 0.0, 10.0], 3.0, 3);
        let asked = answer(then, &[wide], [None; STEPS.len()]);
        assert_eq!(seen(&then, &[wide], Some(&asked)), None);
        let turned = seen(&camera([0.0; 3], 0.1), &[wide], Some(&asked)).expect("the strip that came in");
        assert!(turned.left > 1700 && turned.right == 1920, "{turned:?}");
        // One that was on it whole stays hidden whatever the turn.
        let asked = answer(then, &[old], [None; STEPS.len()]);
        assert_eq!(seen(&camera([0.0; 3], 0.5), &[old], Some(&asked)), None);
    }

    #[test]
    fn the_shared_screen_is_what_both_showed() {
        let then = camera([0.0; 3], 0.0);
        assert_eq!(shared_screen(&then, &then), Some(Bounds::SCREEN));
        let turned = camera([0.0; 3], 0.2);
        let shared = shared_screen(&then, &turned).expect("most of it");
        // Every point of it, near and far, was on the first's screen.
        assert!(shared.right < 1.0 && shared.left == -1.0);
        let [right, up, ahead] = turned.axes;
        for (x, y) in [(shared.left, shared.bottom), (shared.right - SLACK, shared.top), (shared.right - SLACK, shared.bottom)] {
            let ray: [f32; 3] = core::array::from_fn(|k| ahead[k] + right[k] * x / turned.lens[0] + up[k] * y / turned.lens[1]);
            let [x, y, z] = then.axes.map(|axis| dot(axis, ray));
            assert!(x.abs() * then.lens[0] <= z * 1.0001 && y.abs() * then.lens[1] <= z * 1.0001);
        }
        assert_eq!(shared_screen(&then, &camera([0.0; 3], 2.0)), None);
    }

    #[test]
    fn a_still_eye_shares_all_of_its_screen() {
        // Whatever way it looks, a sheet that crosses the screen's edges adds nothing unknown.
        for turn in 0..200 {
            let still = camera([12.3, 4.5, -67.8], turn as f32 * 0.0317);
            let around = sheet(still.eye, 30.0, 1);
            let asked = answer(still, &[around], [None; STEPS.len()]);
            assert_eq!(shared_screen(&still, &still), Some(Bounds::SCREEN));
            assert_eq!(seen(&still, &[around], Some(&asked)), None, "turn {turn}");
        }
    }

    #[test]
    fn a_mark_is_read_as_it_is_written() {
        let texel = [3.0 * 4096.0 + 7.0, 1.0 * 4096.0 + 1.0, 2.5, 12.0];
        assert_eq!(Mark::parse(texel), Some(Mark { rect: Rect { left: 24, top: 8, right: 64, bottom: 16 }, nearest: 2.5 }));
        assert_eq!(Mark::parse([16773120.0, 16773120.0, f32::MAX, 0.0]), None);
    }

    #[test]
    fn a_volume_is_left_out_only_where_none_of_it_can_be_on_the_glass() {
        let now = camera([0.0; 3], 0.0);
        let vp = view_projection(&now);
        let sheets = [sheet([0.0, 0.0, 10.0], 1.0, 1)];
        let seen = shown(&now, &vp, SIZE, &sheets, None).expect("ahead");
        assert_eq!(seen.nearest, 9.0);
        let sight = Sight::of(&seen, &vp);
        let ball = |centre, radius| Volume::Ball(Ball { centre, radius });
        assert!(sight.meets(&ball([5.0, 0.0, 10.0], 4.5), &sheets));
        assert!(!sight.meets(&ball([5.0, 0.0, 10.0], 3.5), &sheets));
        // Before the glass on the screen, but not at it; and behind the eye.
        assert!(!sight.meets(&ball([0.0, 0.0, 3.0], 1.0), &sheets));
        assert!(!sight.meets(&ball([0.0, 0.0, -20.0], 5.0), &sheets));
        assert!(sight.shows(&sheet([0.0, 0.0, 9.5], 1.0, 3)) && !sight.shows(&sheet([0.0, 0.0, 5.0], 1.0, 3)));
        assert!(sight.from_the_eye().shows(&sheet([0.0, 0.0, 5.0], 1.0, 3)));
        assert!(sight.meets(&ball([0.0, 0.0, 10.0], f32::NAN), &sheets));
        let boxed = |x: f32| Volume::of_bounds(&[x, -50.0, -50.0, x + 1.0, 50.0, 50.0]);
        assert!(sight.shows(&sheets[0]) && !sight.shows(&sheet([9.0, 0.0, 10.0], 1.0, 2)));
        assert!(sight.meets(&boxed(0.5), &sheets));
        assert!(!sight.meets(&boxed(4.0), &sheets));
    }
}
