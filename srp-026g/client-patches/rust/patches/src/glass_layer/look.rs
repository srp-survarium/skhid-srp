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

use super::moving::{Box6, Left, Moving};
use super::{Ball, Lamp, Rect, Region};
use crate::vostok::occlusion::BoundKey;

/// The steps of the eye the look answers for, metres (glass_composite.ps STEPS):
/// a hand's sway, a creep, a walk and a sprint over the frames an answer is used for.
pub const STEPS: [f32; 4] = [0.004, 0.06, 0.2, 0.6];

/// The most frames an answer is used after its look.
pub const LASTS: u32 = 16;
/// An answer this many frames old is asked for again whatever has happened: what no event tells
/// (leaves in the wind) uncovers no more than a leaf's width at a time.
const REFRESH: u32 = 8;
/// The frames from a look to the use of its answer, and as many to the next look's.
const LATE: f32 = 6.0;

/// What the frame draws nearest (the near plane), metres.
const NEAR: f32 = 0.05;
/// Glass is no nearer to the eye than this: a body stops at a pane before its eye does.
const CLEARANCE: f32 = 0.25;
/// About a pixel of the screen: what the arithmetic of two cameras is not trusted with.
const SLACK: f32 = 1e-3;
/// How much farther than the look's glass a frame's can be, beside the step: at a sheet's edge the
/// step can show some of the next one behind it.
const FARTHER: f32 = 1.05;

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

/// The most sheets of a frame. The most any map has is 198 (Vector Laboratory).
pub const SHEETS: usize = 512;

/// Which of a frame's sheets can show, by their places in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lit([u32; SHEETS / 32]);

impl Lit {
    pub const NONE: Lit = Lit([0; SHEETS / 32]);

    pub fn has(&self, place: usize) -> bool {
        self.0.get(place / 32).is_some_and(|places| places & 1 << (place % 32) != 0)
    }

    fn add(&mut self, place: usize) {
        if let Some(places) = self.0.get_mut(place / 32) {
            *places |= 1 << (place % 32);
        }
    }
}

/// A box of the world that glass is in: min x, y, z, max x, y, z.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glass(Box6);

impl Glass {
    /// Whether a ball reaches it.
    fn reached_by(&self, ball: &Ball) -> bool {
        let Glass(b) = self;
        let out = [0, 1, 2].map(|k| (b[k] - ball.centre[k]).max(ball.centre[k] - b[3 + k]).max(0.0));
        dot(out, out) <= ball.radius * ball.radius
    }

    /// Whether any of it can be in a cone from `apex` on, by the ball around it.
    fn in_cone(&self, apex: &[f32; 3], Cone { axis, sin, cos }: &Cone) -> bool {
        let (middle, half) = self.middle();
        let middle = sub(middle, *apex);
        let (away, along) = (dot(middle, middle), dot(middle, *axis));
        let beside = core::f32::math::sqrt((away - along * along).max(0.0));
        // A hand's width and 2 % of the way for the cone's arithmetic and its map's filter.
        let ball = core::f32::math::sqrt(dot(half, half)) + 0.1 + 0.02 * core::f32::math::sqrt(away);
        !(beside * cos - along * sin > ball)
    }

    /// Its middle and its half sides.
    fn middle(&self) -> ([f32; 3], [f32; 3]) {
        let Glass(b) = self;
        (core::array::from_fn(|k| (b[k] + b[3 + k]) * 0.5), core::array::from_fn(|k| (b[3 + k] - b[k]) * 0.5))
    }

    /// Whether a volume can touch it: a ball by its distance, a box at any angle by the sides of the two. One of
    /// numbers that are none can.
    fn touches(&self, volume: &Volume) -> bool {
        match volume {
            Volume::Ball(ball) => !(ball.radius >= 0.0) || self.reached_by(ball),
            Volume::Box { centre, sides } => {
                let (middle, half) = self.middle();
                let apart = sub(middle, *centre);
                let by_its = (0..3).any(|k| apart[k].abs() > half[k] + sides[0][k].abs() + sides[1][k].abs() + sides[2][k].abs());
                !by_its && !sides.iter().any(|side| {
                    let reach = (side[0] * half[0]).abs() + (side[1] * half[1]).abs() + (side[2] * half[2]).abs();
                    dot(*side, apart).abs() - reach > dot(*side, *side)
                })
            }
        }
    }

    /// Whether all of it is inside a ball, or a box whose sides are at right angles.
    fn is_inside(&self, volume: &Volume) -> bool {
        // A centimetre for the arithmetic of the shader that asks the same.
        const MARGIN: f32 = 0.01;
        let (middle, half) = self.middle();
        match volume {
            Volume::Ball(ball) => {
                let farthest: [f32; 3] = core::array::from_fn(|k| (middle[k] - ball.centre[k]).abs() + half[k]);
                ball.radius > MARGIN && dot(farthest, farthest) <= (ball.radius - MARGIN) * (ball.radius - MARGIN)
            }
            Volume::Box { centre, sides } => {
                let apart = sub(middle, *centre);
                sides.iter().all(|side| {
                    let reach = (side[0] * half[0]).abs() + (side[1] * half[1]).abs() + (side[2] * half[2]).abs();
                    let length = core::f32::math::sqrt(dot(*side, *side));
                    dot(*side, apart).abs() + reach <= length * (length - MARGIN)
                })
            }
        }
    }

    fn common(&self, other: &Box6) -> Option<Glass> {
        let both = core::array::from_fn(|k| if k < 3 { self.0[k].max(other[k]) } else { self.0[k].min(other[k]) });
        // A sheet that lies along an axis has a box without a depth.
        (0..3).all(|k| both[k] <= both[3 + k]).then_some(Glass(both))
    }

    /// Whether any of it can be in the pyramid a point lamp's shadow face lights: a quarter turn
    /// wide about an axis (+x, -x, +y, -y, +z, -z by `face`) from the lamp on.
    fn faces(&self, lamp: &[f32; 3], face: usize) -> bool {
        let along = face / 2;
        let from = |k: usize| [self.0[k] - lamp[k], self.0[3 + k] - lamp[k]];
        let farthest = if face % 2 == 0 { from(along)[1] } else { -from(along)[0] };
        let beside = |k: usize| {
            let [low, high] = from(k);
            low.max(-high).max(0.0)
        };
        // 2 % and a hand's width over the pyramid's sides, for the filter of its map.
        farthest * 1.02 + 0.1 >= beside((along + 1) % 3).max(beside((along + 2) % 3))
    }
}

/// A spot lamp's cone: its axis, unit, and the sine and cosine of the angle from it to the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub axis: [f32; 3],
    pub sin: f32,
    pub cos: f32,
}

impl Joined for Glass {
    fn with(self, Glass(b): Glass) -> Glass {
        let Glass(a) = self;
        Glass(core::array::from_fn(|k| if k < 3 { a[k].min(b[k]) } else { a[k].max(b[k]) }))
    }

    /// Of its surface: a flat box has one.
    fn area(&self) -> f32 {
        let [x, y, z] = [0, 1, 2].map(|k| self.0[3 + k] - self.0[k]);
        x * y + y * z + z * x
    }
}

/// Rectangles, of the look's marks or of a frame's screen.
trait Joined: Copy {
    /// The least one that holds both.
    fn with(self, other: Self) -> Self;
    fn area(&self) -> f32;
}

/// At most so many rectangles: glass that lies far apart is kept apart.
const PARTS: usize = 8;
/// The most rectangles of moving things a look is told: more are joined.
pub const COVERS: usize = 16;

/// A few rectangles that hold all that were added.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Few<T, const N: usize = PARTS>([Option<T>; N]);

#[expect(private_bounds, reason = "the look's two kinds of rectangles are all there are")]
impl<T: Joined, const N: usize> Few<T, N> {
    pub const NONE: Self = Few([None; N]);

    /// To the one it wastes nothing with, else as another, else to the one that grows least.
    pub fn add(&mut self, new: T) {
        let grows = |held: &T| held.with(new).area() - held.area() - new.area();
        let full = self.0.iter().all(Option::is_some);
        let least = self.0.iter_mut().flatten().min_by(|a, b| grows(a).total_cmp(&grows(b)));
        match least {
            Some(held) if full || grows(held) <= 0.0 => *held = held.with(new),
            _ => {
                if let Some(place) = self.0.iter_mut().find(|place| place.is_none()) {
                    *place = Some(new);
                }
            }
        }
    }

    fn iter(&self) -> impl Iterator<Item = T> {
        self.0.iter().copied().flatten()
    }
}

/// The slices of view depth a mark tells of (glass_composite.ps `slice_of`): each 2^(1/5) times as deep as
/// the one before, the first from the eye on, the last to the horizon.
const SLICES: usize = 48;

/// Where the slices end, half a percent wide of the shader's arithmetic; the first begins at the eye.
const SLICE_ENDS: [f32; SLICES] = {
    let mut ends = [0.0; SLICES];
    let (mut place, mut end) = (0, 0.4 * 1.148_698_4);
    while place < SLICES {
        ends[place] = end;
        end *= 1.148_698_4;
        place += 1;
    }
    ends[SLICES - 1] = 1.0e4;
    ends
};

/// Slices of view depth, a bit each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slices(u64);

impl Slices {
    /// Where each begins and ends.
    fn iter(self) -> impl Iterator<Item = [f32; 2]> {
        (0..SLICES).filter(move |slice| self.0 >> slice & 1 != 0).map(|slice| {
            [if slice == 0 { NEAR } else { SLICE_ENDS[slice - 1] * 0.995 }, SLICE_ENDS[slice] * 1.005]
        })
    }

    /// Where the first begins and the last ends, none for none.
    fn ends(self) -> Option<[f32; 2]> {
        let mut slices = self.iter();
        let first = slices.next()?;
        Some([first[0], slices.last().unwrap_or(first)[1]])
    }
}

/// What the look marked for a step in one of its cells: a rectangle of its scene's pixels, and the
/// slices of view depth the nearest glass in it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub rect: Rect,
    pub slices: Slices,
}

/// The pixels of a side of a texel of the look's marks.
const TILE: i32 = 8;

impl Mark {
    /// As CELLS writes it: none where nothing was marked, or for numbers it does not write.
    pub fn parse(texel: [f32; 4]) -> Option<Mark> {
        let [across, down, low, high] = texel;
        if !(across >= 0.0 && down >= 0.0 && (0.0..16_777_216.0).contains(&low) && (0.0..16_777_216.0).contains(&high) && low + high > 0.0) {
            return None;
        }
        let [(left, right), (top, bottom)] = [across, down].map(|sides| (sides as i32 / 4096, sides as i32 % 4096));
        Some(Mark { rect: Rect { left: left * TILE, top: top * TILE, right: (right + 1) * TILE, bottom: (bottom + 1) * TILE }, slices: Slices(u64::from(high as u32) << 24 | u64::from(low as u32)) })
    }
}

impl Joined for Mark {
    fn with(self, other: Mark) -> Mark {
        let (a, b) = (self.rect, other.rect);
        let rect = Rect { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) };
        Mark { rect, slices: Slices(self.slices.0 | other.slices.0) }
    }

    fn area(&self) -> f32 {
        ((self.rect.right - self.rect.left) * (self.rect.bottom - self.rect.top)) as f32
    }
}

/// The sheets a look can hold (the most any map has is 198); a frame with more is not looked at.
pub const LOOKED: usize = 256;

/// What a look asked about: its frame's camera, size and sheets.
#[derive(Clone, Copy)]
pub struct Asked {
    pub camera: Camera,
    pub size: [u32; 2],
    /// Its frame, as [`Moving`] counts them.
    frame: u32,
    /// The keys of its sheets, sorted, and by the same places which were whole on its screen, a bit each.
    keys: [Option<BoundKey>; LOOKED],
    whole: [u32; LOOKED / 32],
    count: usize,
}

/// How much of a sheet a look's screen had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Shown {
    Part,
    Whole,
}

impl Asked {
    /// None for more sheets than a look holds.
    pub fn of(camera: Camera, size: [u32; 2], frame: u32, sheets: &[Sheet]) -> Option<Asked> {
        let mut asked = [None; LOOKED];
        let held = asked.get_mut(..sheets.len())?;
        held.iter_mut().zip(sheets).for_each(|(asked, sheet)| *asked = Some((sheet.key, camera.shows(&sheet.bounds))));
        held.sort_unstable();
        let mut whole = [0; LOOKED / 32];
        for (place, _) in asked.iter().enumerate().filter(|(_, asked)| asked.is_some_and(|(_, shown)| shown == Shown::Whole)) {
            whole[place / 32] |= 1 << (place % 32);
        }
        Some(Asked { camera, size, frame, keys: asked.map(|asked| asked.map(|(key, _)| key)), whole, count: sheets.len() })
    }

    /// The box of the world around what a rectangle of its screen shows between two depths.
    fn around(&self, rect: &Rect, [nearest, farthest]: [f32; 2]) -> Glass {
        let [width, height] = self.size.map(|side| side as f32);
        let across = |x: i32| x as f32 / width * 2.0 - 1.0;
        let up = |y: i32| 1.0 - y as f32 / height * 2.0;
        Bounds { left: across(rect.left), bottom: up(rect.bottom), right: across(rect.right), top: up(rect.top), nearest, farthest }.around(&self.camera)
    }

    /// How much of a sheet it had, none of one it did not draw.
    fn had(&self, sheet: &Sheet) -> Option<Shown> {
        let place = self.keys[..self.count].binary_search(&Some(sheet.key)).ok()?;
        Some(if self.whole[place / 32] >> (place % 32) & 1 != 0 { Shown::Whole } else { Shown::Part })
    }
}

impl Camera {
    fn shows(&self, bounds: &[f32; 6]) -> Shown {
        let Camera { eye, axes, lens } = self;
        let whole = corners(bounds).into_iter().all(|corner| {
            let [x, y, z] = axes.map(|axis| dot(axis, sub(corner, *eye)));
            x.abs() * lens[0] <= z && y.abs() * lens[1] <= z
        });
        if whole { Shown::Whole } else { Shown::Part }
    }
}

fn corners(bounds: &[f32; 6]) -> [[f32; 3]; 8] {
    core::array::from_fn(|corner| core::array::from_fn(|k| bounds[if corner >> k & 1 == 0 { k } else { 3 + k }]))
}

/// What a look marked for one of [`STEPS`].
#[derive(Clone, Copy)]
pub struct Marked {
    /// Joined to as many as a frame's parts are.
    parts: Few<Mark>,
    /// The boxes of the world around the glass in its cells, slice by slice: where glass is does not
    /// depend on the eye that sees it.
    glass: Few<Glass, BOXES>,
}

impl Marked {
    pub const NONE: Marked = Marked { parts: Few::NONE, glass: Few::NONE };

    pub fn add(&mut self, mark: Mark, asked: &Asked) {
        self.parts.add(mark);
        for depths in mark.slices.iter() {
            self.glass.add(asked.around(&mark.rect, depths));
        }
    }
}

/// A look's answer: what it marked for each of [`STEPS`].
#[derive(Clone, Copy)]
pub struct Answer {
    pub asked: Asked,
    pub marks: [Marked; STEPS.len()],
}

/// A rectangle of the screen (x and y from -1 to 1, y up; never empty) and the
/// least and the greatest view depth of what is in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    left: f32,
    bottom: f32,
    right: f32,
    top: f32,
    nearest: f32,
    farthest: f32,
}

impl Bounds {
    pub const SCREEN: Bounds = Bounds { left: -1.0, bottom: -1.0, right: 1.0, top: 1.0, nearest: NEAR, farthest: f32::INFINITY };

    fn point(x: f32, y: f32, depth: f32) -> Bounds {
        Bounds { left: x, bottom: y, right: x, top: y, nearest: depth, farthest: depth }
    }

    fn common(self, other: Bounds) -> Option<Bounds> {
        let both = Bounds {
            left: self.left.max(other.left),
            bottom: self.bottom.max(other.bottom),
            right: self.right.min(other.right),
            top: self.top.min(other.top),
            nearest: self.nearest.max(other.nearest),
            farthest: self.farthest.min(other.farthest),
        };
        (both.left < both.right && both.bottom < both.top && both.nearest <= both.farthest).then_some(both)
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

    /// Its sides in the pixels of a scene of `size`: left, top, right, bottom.
    fn sides(self, [width, height]: [u32; 2]) -> [f32; 4] {
        let [width, height] = [width, height].map(|side| side as f32);
        [(self.left * 0.5 + 0.5) * width, (0.5 - self.top * 0.5) * height, (self.right * 0.5 + 0.5) * width, (0.5 - self.bottom * 0.5) * height]
    }

    /// A box of the world around what it shows.
    fn around(&self, now: &Camera) -> Glass {
        // The room is a few pixels wider, and its depths by as much.
        const WIDER: f32 = 8.0 * SLACK;
        let Camera { eye, axes: [right, up, ahead], lens } = now;
        let mut around = Glass([f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN]);
        for depth in [self.nearest * (1.0 - WIDER), self.farthest * (1.0 + WIDER)] {
            for (x, y) in [(self.left - WIDER, self.bottom - WIDER), (self.right + WIDER, self.bottom - WIDER), (self.left - WIDER, self.top + WIDER), (self.right + WIDER, self.top + WIDER)] {
                let at: [f32; 3] = core::array::from_fn(|k| eye[k] + (ahead[k] + right[k] * x / lens[0] + up[k] * y / lens[1]) * depth);
                if at.iter().any(|at| !at.is_finite()) {
                    return Glass([f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY, f32::INFINITY]);
                }
                around = around.with(Glass([at[0], at[1], at[2], at[0], at[1], at[2]]));
            }
        }
        around
    }

    /// Its pixels in a scene of `size`, with the margin.
    fn region(self, size: [u32; 2]) -> Region {
        Region::around(self.sides(size), size)
    }

    /// The room it shows from its nearest to its farthest, a few pixels wider.
    fn room(&self, view_projection: &[f32; 16]) -> Room {
        const WIDER: f32 = 4.0 * SLACK;
        let m = view_projection;
        let column = |k: usize| [m[k], m[4 + k], m[8 + k], m[12 + k]];
        let [x, y, w] = [column(0), column(1), column(3)];
        let from = |a: [f32; 4], by: f32, sign: f32| core::array::from_fn(|k| sign * (a[k] - by * w[k]));
        let ahead = [w[0], w[1], w[2], w[3] - self.nearest * (1.0 - WIDER)];
        let before = [-w[0], -w[1], -w[2], self.farthest * (1.0 + WIDER) - w[3]];
        Room([from(x, self.left - WIDER, 1.0), from(x, self.right + WIDER, -1.0), from(y, self.bottom - WIDER, 1.0), from(y, self.top + WIDER, -1.0), ahead, before])
    }
}

impl Joined for Bounds {
    fn with(self, other: Bounds) -> Bounds {
        Bounds {
            left: self.left.min(other.left),
            bottom: self.bottom.min(other.bottom),
            right: self.right.max(other.right),
            top: self.top.max(other.top),
            nearest: self.nearest.min(other.nearest),
            farthest: self.farthest.max(other.farthest),
        }
    }

    fn area(&self) -> f32 {
        (self.right - self.left) * (self.top - self.bottom)
    }
}

/// Where a frame can show see-through glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// All of it, in the scene's pixels.
    pub region: Region,
    /// The rooms it is in.
    pub sight: Sight,
    /// The boxes of the world it is in.
    glass: Boxes,
}

/// The boxes of a frame's glass by their sides, for the lists of the scene that are walked against them all:
/// the compiler tests four at a time. An empty place touches nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Boxes {
    low: [[f32; BOXES]; 3],
    high: [[f32; BOXES]; 3],
    count: usize,
    /// Around them all.
    all: Glass,
}

impl Boxes {
    /// None for no box.
    fn of(few: &Few<Glass, BOXES>) -> Option<Boxes> {
        let all = few.iter().reduce(Glass::with)?;
        let mut boxes = Boxes { low: [[f32::INFINITY; BOXES]; 3], high: [[f32::NEG_INFINITY; BOXES]; 3], count: 0, all };
        for (place, Glass(b)) in few.iter().enumerate() {
            for k in 0..3 {
                boxes.low[k][place] = b[k];
                boxes.high[k][place] = b[3 + k];
            }
            boxes.count += 1;
        }
        Some(boxes)
    }

    fn at(&self, place: usize) -> Glass {
        Glass(core::array::from_fn(|k| if k < 3 { self.low[k][place] } else { self.high[k - 3][place] }))
    }

    fn iter(&self) -> impl Iterator<Item = Glass> {
        (0..self.count).map(|place| self.at(place))
    }

    /// The places of those a volume can touch, a bit each. One of numbers that are none can touch all.
    fn touched_by(&self, volume: &Volume) -> u32 {
        if !self.all.touches(volume) {
            return 0;
        }
        match volume {
            Volume::Ball(ball) if ball.radius >= 0.0 => {
                let mut away = [0.0f32; BOXES];
                for k in 0..3 {
                    let at = ball.centre[k];
                    for ((away, low), high) in away.iter_mut().zip(&self.low[k]).zip(&self.high[k]) {
                        let (below, above) = (low - at, at - high);
                        let out = if below > above { below } else { above };
                        let out = if out > 0.0 { out } else { 0.0 };
                        *away += out * out;
                    }
                }
                let within = ball.radius * ball.radius;
                away.iter().enumerate().fold(0, |places, (place, away)| places | u32::from(!(*away > within)) << place) & self.places()
            }
            Volume::Ball(_) => self.places(),
            Volume::Box { centre, sides } => {
                let mut apart = [false; BOXES];
                for k in 0..3 {
                    let reach = sides[0][k].abs() + sides[1][k].abs() + sides[2][k].abs();
                    let (from, to) = (centre[k] - reach, centre[k] + reach);
                    for ((apart, low), high) in apart.iter_mut().zip(&self.low[k]).zip(&self.high[k]) {
                        *apart |= (*low > to) | (*high < from);
                    }
                }
                let near = apart.iter().enumerate().fold(0, |places, (place, apart)| places | u32::from(!apart) << place) & self.places();
                (0..self.count).filter(|place| near >> place & 1 != 0 && self.at(*place).touches(volume)).fold(0, |places, place| places | 1 << place)
            }
        }
    }

    fn places(&self) -> u32 {
        if self.count == BOXES { u32::MAX } else { (1 << self.count) - 1 }
    }
}

/// The most boxes the frame's glass is known by: a bit of a word each ([`Seen::covered`]).
const BOXES: usize = 32;

/// Which boxes of a frame's glass things of a list cover whole, one after the other.
#[derive(Clone, Copy, Debug)]
pub struct Covered {
    /// The places of those that cover some last of all, and which boxes, a bit each.
    froms: [(usize, u32); BOXES],
    runs: usize,
    /// The boxes nothing covers.
    bare: u32,
}

impl Seen {
    /// Whether any of a volume can be on the glass. A volume of numbers that are none can.
    pub fn meets(&self, volume: &Volume) -> bool {
        self.glass.touched_by(volume) != 0
    }

    /// Whether a lamp can light any of the glass.
    pub fn is_lit_by(&self, lamp: &Lamp) -> bool {
        let Some(ball) = lamp.reach() else { return true };
        self.meets(&Volume::Ball(ball)) && lamp.cone().is_none_or(|cone| self.glass.iter().any(|glass| glass.in_cone(&lamp.position, &cone)))
    }

    /// For each box of the glass, the place of the last of `count` things that covers it whole: `inside` says of a
    /// thing where it covers all, if it does anywhere.
    pub fn covered(&self, count: usize, inside: impl Fn(usize) -> Option<Volume>) -> Covered {
        let mut bare = self.glass.places();
        let mut froms = [(0, 0); BOXES];
        let mut runs = 0;
        for place in (0..count).rev() {
            if bare == 0 {
                break;
            }
            let Some(volume) = inside(place) else { continue };
            let over = (0..self.glass.count).filter(|at| bare >> at & 1 != 0 && self.glass.at(*at).is_inside(&volume)).fold(0, |over, at| over | 1 << at);
            if over != 0 {
                froms[runs] = (place, over);
                runs += 1;
                bare &= !over;
            }
        }
        Covered { froms, runs, bare }
    }

    /// Whether the thing at `place` can be on glass that none after it covers.
    pub fn meets_open(&self, covered: &Covered, place: usize, volume: &Volume) -> bool {
        let open = covered.froms[..covered.runs].iter().filter(|(from, _)| place >= *from).fold(covered.bare, |open, (_, over)| open | over);
        open != 0 && self.glass.touched_by(volume) & open != 0
    }

    /// Whether a shadow face of the point lamp at `lamp` can light any of the glass.
    pub fn faces(&self, lamp: &[f32; 3], face: usize) -> bool {
        self.glass.iter().any(|glass| glass.faces(lamp, face))
    }
}

/// Where a frame's scene can show see-through glass, and whether to look again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shows {
    /// None where it can show none.
    pub seen: Option<Seen>,
    /// The sheets that can show there.
    pub lit: Lit,
    /// A new answer could tell more than the one in use: another look is due.
    pub look: bool,
}

/// `answer`: the last look's, and how many frames ago it was asked.
pub fn shown(now: &Camera, view_projection: &[f32; 16], size: [u32; 2], sheets: &[Sheet], answer: Option<&(Answer, u32)>, moving: &Moving) -> Shows {
    if sheets.is_empty() {
        return Shows { seen: None, lit: Lit::NONE, look: false };
    }
    let own = |sheet: &Sheet| Bounds::of_box(view_projection, &sheet.bounds);
    let mut parts = Few::<Bounds>::NONE;
    // The places the answer in use does not tell of, whose glass is in the sheets' own boxes.
    let mut told_by_none = Few::<Bounds>::NONE;
    // The boxes of what the answer marked: as deep as its slices, metres where the glass in them is a pane.
    let mut marked = Few::<Glass, BOXES>::NONE;
    let mut look = true;
    let held = answer.filter(|(answer, _)| answer.asked.size == size).and_then(|(answer, age)| {
        let moved = sub(now.eye, answer.asked.camera.eye);
        let moved = dot(moved, moved);
        // A NaN is within no step.
        let step = STEPS.iter().position(|step| moved <= step * step)?;
        match moving.left_since(answer.asked.frame) {
            Left::Places(places) => Some((answer, *age, step, core::f32::math::sqrt(moved), places)),
            Left::Unknown => None,
        }
    });
    if let Some((Answer { asked, marks }, age, step, moved, places)) = held {
        marked = marks[step].glass;
        for mark in marks[step].parts.iter() {
            let Some([nearest, farthest]) = mark.slices.ends() else { continue };
            // The eye can have gone as far towards it, or back.
            let nearest = (nearest - STEPS[step]).max(NEAR);
            let farthest = farthest * FARTHER + STEPS[step];
            if let Some(part) = carried(&mark.rect, [nearest, farthest], asked, now).common(Bounds::SCREEN) {
                parts.add(part);
            }
        }
        let mut unknown = false;
        let shared = shared_screen(&asked.camera, now);
        for sheet in sheets {
            let part = match (asked.had(sheet), shared) {
                (Some(Shown::Whole), _) | (Some(Shown::Part), Some(Bounds::SCREEN)) => None,
                (Some(Shown::Part), Some(shared)) => own(sheet).and_then(|own| own.beside(shared)),
                (Some(Shown::Part), None) | (None, _) => own(sheet),
            };
            if let Some(part) = part {
                parts.add(part);
                told_by_none.add(part);
                unknown = true;
            }
        }
        // What stood before the glass then and has left: all of a sheet it could hide.
        for place in places.filter_map(|place| Bounds::of_box(view_projection, place)) {
            let behind = Bounds { farthest: f32::INFINITY, ..place };
            for part in sheets.iter().filter_map(|sheet| own(sheet)?.common(behind)) {
                parts.add(part);
                told_by_none.add(part);
                unknown = true;
            }
        }
        // As far again as it has come since, for the frames until the next answer is here.
        let soon = moved * (1.0 + LATE / age.max(1) as f32);
        look = unknown || age >= REFRESH || marks[step].parts != marks[0].parts || !(soon < STEPS[STEPS.len() - 1]);
    } else {
        for part in sheets.iter().filter_map(own) {
            parts.add(part);
            told_by_none.add(part);
        }
    }
    let sight = Sight(parts.0.map(|part| part.map(|part| part.room(view_projection))));
    let boxes = told_by_none.0.map(|part| part.map(|part| part.around(now)));
    let mut lit = Lit::NONE;
    let mut glass = Few::<Glass, BOXES>::NONE;
    for (place, sheet) in sheets.iter().enumerate().filter(|(_, sheet)| sight.shows(sheet)) {
        lit.add(place);
        // Its glass is in its own box, and in one of those.
        boxes.iter().flatten().copied().chain(marked.iter()).filter_map(|part| part.common(&sheet.bounds)).for_each(|part| glass.add(part));
    }
    let shown = parts.iter().reduce(Bounds::with).filter(|_| lit != Lit::NONE).zip(Boxes::of(&glass));
    Shows { seen: shown.map(|(all, glass)| Seen { region: all.region(size), sight, glass }), lit, look }
}

/// The places on a look's screen of what moves, each eight numbers for glass_composite.ps MARKS: its sides in the
/// scene's pixels, its least and its greatest view depth, two of no use; and how many there are.
pub fn covers<'a>(now: &Camera, view_projection: &[f32; 16], size: [u32; 2], boxes: impl Iterator<Item = &'a Box6>) -> ([[f32; 8]; COVERS], usize) {
    // A box that goes past the eye's plane is not at the eye for that: what the screen shows of it has at least
    // the view depth of the farthest corner's ray at the box's distance.
    let [across, down] = now.lens;
    let corner = 1.0 / core::f32::math::sqrt(1.0 + 1.0 / (across * across) + 1.0 / (down * down));
    let mut few = Few::<Bounds, COVERS>::NONE;
    for of in boxes {
        let away = [0, 1, 2].map(|k| (of[k] - now.eye[k]).max(now.eye[k] - of[3 + k]).max(0.0));
        if let Some(bounds) = Bounds::of_box(view_projection, of) {
            few.add(Bounds { nearest: bounds.nearest.max(core::f32::math::sqrt(dot(away, away)) * corner), ..bounds });
        }
    }
    let mut numbers = [[0.0; 8]; COVERS];
    let mut count = 0;
    for (numbers, bounds) in numbers.iter_mut().zip(few.iter()) {
        let [left, top, right, bottom] = bounds.sides(size);
        *numbers = [left, top, right, bottom, bounds.nearest, bounds.farthest, 0.0, 0.0];
        count += 1;
    }
    (numbers, count)
}

/// Where a mark's glass is in the frame of `now`: the points of its rectangle's
/// rays between two depths, at the depths they have there. A turn alone changes
/// those: 10 m ahead is 7 m of view depth at the side of the screen.
fn carried(rect: &Rect, depths: [f32; 2], asked: &Asked, now: &Camera) -> Bounds {
    let Camera { eye, axes: [right, up, ahead], lens } = asked.camera;
    let [width, height] = asked.size.map(|side| side as f32);
    let moved = sub(eye, now.eye);
    let Rect { left, top, right: end, bottom } = *rect;
    let points = [(left, top), (end, top), (left, bottom), (end, bottom)].into_iter().flat_map(|(x, y)| {
        let across = (x as f32 / width * 2.0 - 1.0) / lens[0];
        let rise = (1.0 - y as f32 / height * 2.0) / lens[1];
        let ray: [f32; 3] = core::array::from_fn(|k| ahead[k] + right[k] * across + up[k] * rise);
        depths.map(|depth| core::array::from_fn(|k| moved[k] + ray[k] * depth))
    });
    points
        .map(|from_eye: [f32; 3]| {
            let [x, y, z] = now.axes.map(|axis| dot(axis, from_eye));
            (z > 1e-3).then(|| Bounds::point(x * now.lens[0] / z, y * now.lens[1] / z, z))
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

/// Where on the screen something is that is drawn over the picture: against the places that show glass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    /// At none of them.
    All,
    /// At some, before the glass of each.
    Before,
    /// At some, behind it.
    Behind,
    /// At some both, or among the glass.
    Among,
}

impl Beside {
    /// Of two things together.
    pub fn and(self, other: Beside) -> Beside {
        match (self, other) {
            (Beside::All, side) | (side, Beside::All) => side,
            (a, b) if a == b => a,
            _ => Beside::Among,
        }
    }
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

/// What a view shows of a part of the screen from a depth on: a point p (x, y, z, 1) is
/// in it where its sum with none of them is below 0. The four sides, the nearest, the farthest.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Room([[f32; 4]; 6]);

/// The rooms a frame's glass is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight([Option<Room>; PARTS]);

impl Sight {
    /// The same parts of the screen from the eye on: what can be before the glass and behind it too.
    pub fn from_the_eye(self) -> Sight {
        Sight(self.0.map(|room| room.map(|Room([left, right, bottom, top, ..])| Room([left, right, bottom, top, [0.0; 4], [0.0; 4]]))))
    }

    /// Where a volume is to the glass of the rooms it is on the screen with.
    pub fn beside(&self, volume: &Volume) -> Beside {
        let centre = volume.centre();
        let outside = |[x, y, z, w]: &[f32; 4]| dot([*x, *y, *z], centre) + w + volume.reach([*x, *y, *z]) < 0.0;
        let sides = self.0.iter().flatten().map(|Room(planes)| match planes {
            planes if planes[..4].iter().any(outside) => Beside::All,
            planes if outside(&planes[4]) => Beside::Before,
            planes if outside(&planes[5]) => Beside::Behind,
            _ => Beside::Among,
        });
        sides.fold(Beside::All, Beside::and)
    }

    /// Whether any of a volume can be in one of them. One of numbers that are none can.
    pub fn holds(&self, volume: &Volume) -> bool {
        self.within(volume, |Room(planes)| planes)
    }

    /// Whether any of a sheet can be, or behind what is in them: a step can show it past another's edge.
    pub fn shows(&self, sheet: &Sheet) -> bool {
        self.within(&Volume::of_bounds(&sheet.bounds), |Room(planes)| &planes[..5])
    }

    fn within(&self, volume: &Volume, by: impl Fn(&Room) -> &[[f32; 4]]) -> bool {
        let centre = volume.centre();
        let outside = |[x, y, z, w]: &[f32; 4]| dot([*x, *y, *z], centre) + w + volume.reach([*x, *y, *z]) < 0.0;
        self.0.iter().flatten().any(|room| !by(room).iter().any(outside))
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

    fn answer(of: Camera, sheets: &[Sheet], marks: [Marked; STEPS.len()]) -> Answer {
        Answer { asked: Asked::of(of, SIZE, 0, sheets).expect("few sheets"), marks }
    }

    /// The slices from one depth to another.
    fn between(nearest: f32, farthest: f32) -> Slices {
        let first = SLICE_ENDS.iter().position(|end| nearest < *end).expect("before the horizon");
        let last = SLICE_ENDS.iter().position(|end| farthest < *end).expect("before the horizon");
        Slices((first..=last).map(|slice| 1 << slice).sum())
    }

    fn marked(of: &Camera, rect: Rect, nearest: f32, farthest: f32) -> Marked {
        let mut marked = Marked::NONE;
        marked.add(Mark { rect, slices: between(nearest, farthest) }, &Asked::of(*of, SIZE, 0, &[]).expect("none"));
        marked
    }

    fn shows(now: &Camera, sheets: &[Sheet], answer: Option<&Answer>, moving: &Moving) -> Shows {
        shown(now, &view_projection(now), SIZE, sheets, answer.map(|answer| (*answer, 3)).as_ref(), moving)
    }

    fn seen(now: &Camera, sheets: &[Sheet], answer: Option<&Answer>) -> Option<Rect> {
        shows(now, sheets, answer, &Moving::NONE).seen.map(|seen| seen.region.rect)
    }

    #[test]
    fn a_look_is_due_when_it_could_tell_more() {
        let then = camera([0.0; 3], 0.0);
        let sheets = [sheet([0.0, 0.0, 10.0], 1.0, 1)];
        let marked = marked(&then, Rect { left: 900, top: 500, right: 960, bottom: 540 }, 9.0, 11.0);
        let hidden = answer(then, &sheets, [Marked::NONE, Marked::NONE, Marked::NONE, marked]);
        let none = Moving::NONE;
        assert!(shows(&then, &sheets, None, &none).look && !shows(&then, &[], None, &none).look);
        assert!(!shows(&then, &sheets, Some(&hidden), &none).look);
        // A walk that will be past the steps, or whose step shows what a new look need not.
        assert!(!shows(&camera([0.1, 0.0, 0.0], 0.0), &sheets, Some(&hidden), &none).look);
        assert!(shows(&camera([0.25, 0.0, 0.0], 0.0), &sheets, Some(&hidden), &none).look);
        // A sheet it did not have.
        assert!(shows(&then, &[sheets[0], sheet([4.0, 0.0, 10.0], 1.0, 2)], Some(&hidden), &none).look);
    }

    #[test]
    fn what_leaves_its_place_shows_the_glass_there_in_that_frame() {
        let then = camera([0.0; 3], 0.0);
        let sheets = [sheet([0.0, 0.0, 10.0], 3.0, 1)];
        let hidden = answer(then, &sheets, [Marked::NONE; STEPS.len()]);
        let mut moving = Moving::NONE;
        assert_eq!(shows(&then, &sheets, Some(&hidden), &moving).seen, None);
        moving.next_frame(LASTS);
        let door = [-0.5, -1.0, 5.0, 0.5, 1.0, 5.1];
        moving.changed(super::super::moving::ModelId(7), &door, Some(&[-1.5, -1.0, 5.0, -0.5, 1.0, 5.1]));
        let shown = shows(&then, &sheets, Some(&hidden), &moving);
        let rect = shown.seen.expect("where it stood").region.rect;
        // Where it stood (1 m across at 5 m: 192 pixels) and not all of the sheet.
        assert!(shown.look && rect.left <= 864 && rect.left > 800 && rect.right >= 1056 && rect.right < 1100, "{rect:?}");
        // One before no sheet shows nothing.
        let mut beside = Moving::NONE;
        beside.next_frame(LASTS);
        beside.changed(super::super::moving::ModelId(7), &[4.0, -1.0, 5.0, 4.5, 1.0, 5.1], None);
        assert_eq!(shows(&then, &sheets, Some(&hidden), &beside).seen, None);
        // What moves is told by its place on the screen and its depths.
        let (numbers, count) = covers(&then, &view_projection(&then), SIZE, moving.covers());
        assert_eq!(count, 1);
        assert!((numbers[0][0] - 672.0).abs() < 0.5 && (numbers[0][2] - 864.0).abs() < 2.0 && numbers[0][4] == 5.0 && numbers[0][5] == 5.1, "{:?}", numbers[0]);
        // One above and beside the eye, across its plane, is not nearer than it is.
        let beside = [-1.0, 1.0, -1.0, 1.0, 5.0, 3.0];
        let (numbers, _) = covers(&then, &view_projection(&then), SIZE, core::iter::once(&beside));
        assert!(numbers[0][4] > 0.6 && numbers[0][5] == 3.0, "{:?}", numbers[0]);
    }

    #[test]
    fn a_turn_changes_the_depth_of_the_glass() {
        let (straight, turned) = (camera([0.0; 3], 0.0), camera([0.0; 3], 0.7));
        // In the middle of one view and near the side of the other, where its view depth is 7.65.
        let pane = [0.0, 0.0, 10.0];
        let sheets = [sheet(pane, 1.0, 1)];
        let on_it = Volume::Ball(Ball { centre: pane, radius: 0.05 });
        let side = Rect { left: 144, top: 530, right: 160, bottom: 550 };
        let middle = Rect { left: 950, top: 530, right: 970, bottom: 550 };
        for (then, now, rect, depth) in [(straight, turned, middle, 10.0), (turned, straight, side, 7.65)] {
            let asked = answer(then, &sheets, [marked(&then, rect, depth - 0.05, depth + 0.05); STEPS.len()]);
            assert!(shows(&now, &sheets, Some(&asked), &Moving::NONE).seen.expect("the pane").sight.holds(&on_it), "{depth}");
        }
    }

    #[test]
    fn a_box_shows_where_its_corners_are() {
        let vp = view_projection(&camera([0.0; 3], 0.0));
        // Its nearer face, 10 m ahead, 2 m across.
        let ahead = Bounds::of_box(&vp, &[-1.0, -1.0, 10.0, 1.0, 1.0, 11.0]).expect("ahead");
        assert!((ahead.right - 0.1).abs() < 1e-6 && (ahead.top - 0.1 * 16.0 / 9.0).abs() < 1e-6);
        assert_eq!(Bounds::of_box(&vp, &[-1.0; 6].map(|at: f32| at * 2.0)), None);
        assert_eq!(Bounds::of_box(&vp, &[100.0, -1.0, 10.0, 102.0, 1.0, 11.0]), None);
        // Around the eye: the whole view, as far as it goes.
        assert_eq!(Bounds::of_box(&vp, &[-1.0, -1.0, -1.0, 1.0, 1.0, 1.0]), Some(Bounds { farthest: 1.0, ..Bounds::SCREEN }));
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
        let asked = answer(camera([1.0, 0.0, 0.0], 0.0), &sheets, [Marked::NONE; STEPS.len()]);
        // A step longer than any it was asked for.
        assert_eq!(seen(&now, &sheets, Some(&asked)), Some(all));
    }

    #[test]
    fn what_the_look_found_hidden_shows_nothing() {
        let then = camera([0.0; 3], 0.0);
        let sheets = [sheet([0.0, 0.0, 10.0], 1.0, 1)];
        let marked = marked(&then, Rect { left: 900, top: 500, right: 960, bottom: 540 }, 9.0, 11.0);
        let asked = answer(then, &sheets, [Marked::NONE, Marked::NONE, marked, marked]);
        assert_eq!(seen(&then, &sheets, Some(&asked)), None);
        assert_eq!(seen(&camera([0.05, 0.0, 0.0], 0.0), &sheets, Some(&asked)), None);
        // A longer step has its own mark, carried to where it is now with the margin.
        let after = seen(&camera([0.1, 0.0, 0.0], 0.0), &sheets, Some(&asked)).expect("the mark");
        assert!(after.left < 900 - 32 && after.left > 900 - 60 && after.right >= 960 + 32 - 11 && after.right < 1010, "{after:?}");
    }

    #[test]
    fn what_the_look_did_not_see_can_be_anywhere_in_its_box() {
        let then = camera([0.0; 3], 0.0);
        let old = sheet([0.0, 0.0, 10.0], 1.0, 1);
        let asked = answer(then, &[old], [Marked::NONE; STEPS.len()]);
        // A sheet that was not there, or was elsewhere.
        let new = sheet([4.0, 0.0, 10.0], 1.0, 2);
        assert!(seen(&then, &[old, new], Some(&asked)).is_some_and(|rect| rect.left > 960));
        // A turn brings in what was beyond the screen: the part past it alone.
        let wide = sheet([10.0, 0.0, 10.0], 3.0, 3);
        let asked = answer(then, &[wide], [Marked::NONE; STEPS.len()]);
        assert_eq!(seen(&then, &[wide], Some(&asked)), None);
        let turned = seen(&camera([0.0; 3], 0.1), &[wide], Some(&asked)).expect("the strip that came in");
        assert!(turned.left > 1700 && turned.right == 1920, "{turned:?}");
        // One that was on it whole stays hidden whatever the turn.
        let asked = answer(then, &[old], [Marked::NONE; STEPS.len()]);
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
            let asked = answer(still, &[around], [Marked::NONE; STEPS.len()]);
            assert_eq!(shared_screen(&still, &still), Some(Bounds::SCREEN));
            assert_eq!(seen(&still, &[around], Some(&asked)), None, "turn {turn}");
        }
    }

    #[test]
    fn a_few_rectangles_hold_all_that_were_added() {
        let mark = |left: i32, top: i32| Mark { rect: Rect { left, top, right: left + 8, bottom: top + 8 }, slices: Slices(1 << (left / 48)) };
        let mut few = Few::<Mark>::NONE;
        // Side by side they are one; far apart they are two.
        [mark(0, 0), mark(8, 0), mark(800, 400)].into_iter().for_each(|mark| few.add(mark));
        assert_eq!(few.iter().count(), 2);
        assert_eq!(few.iter().next().map(|first| (first.rect.right, first.slices)), Some((16, Slices(1))));
        let many: [Mark; 40] = core::array::from_fn(|k| mark(k as i32 * 48, (k as i32 * 7 % 20) * 40));
        many.into_iter().for_each(|mark| few.add(mark));
        assert_eq!(few.iter().count(), PARTS);
        for Mark { rect, .. } in many {
            assert!(few.iter().any(|held| held.rect.left <= rect.left && held.rect.top <= rect.top && held.rect.right >= rect.right && held.rect.bottom >= rect.bottom));
        }
    }

    #[test]
    fn a_mark_is_read_as_it_is_written() {
        let texel = [3.0 * 4096.0 + 7.0, 1.0 * 4096.0 + 1.0, 8.0, 1.0];
        assert_eq!(Mark::parse(texel), Some(Mark { rect: Rect { left: 24, top: 8, right: 64, bottom: 16 }, slices: Slices(8 | 1 << 24) }));
        assert_eq!(Mark::parse([16773120.0, 16773120.0, 0.0, 0.0]), None);
    }

    #[test]
    fn the_slices_are_the_shaders() {
        // slice_of: floor(5 log2(depth / 0.4)), 0 to 47.
        for step in 1..4000 {
            let depth = step as f32 * 0.05;
            let slice = ((5.0 * (depth / 0.4).log2()).floor().max(0.0) as u32).min(47);
            let [begins, ends] = Slices(1 << slice).ends().expect("one");
            assert!(begins <= depth.max(NEAR) && depth <= ends, "{depth} in {slice}: {begins} to {ends}");
        }
        // Glass at two depths leaves out what is between.
        let two = Slices(between(3.0, 3.0).0 | between(80.0, 80.0).0);
        assert_eq!(two.iter().count(), 2);
        assert!(two.ends().is_some_and(|[first, last]| first > 2.5 && last < 95.0));
    }

    #[test]
    fn a_volume_is_left_out_only_where_none_of_it_can_be_on_the_glass() {
        let now = camera([0.0; 3], 0.0);
        let vp = view_projection(&now);
        let sheets = [sheet([0.0, 0.0, 10.0], 1.0, 1)];
        let shows = shown(&now, &vp, SIZE, &sheets, None, &Moving::NONE);
        let seen = shows.seen.expect("ahead");
        assert!(shows.lit.has(0) && !shows.lit.has(1));
        let ball = |centre, radius| Volume::Ball(Ball { centre, radius });
        assert!(seen.meets(&ball([5.0, 0.0, 10.0], 4.5)));
        assert!(!seen.meets(&ball([5.0, 0.0, 10.0], 3.5)));
        // Before the glass on the screen, but not at it; past it; and behind the eye.
        assert!(!seen.meets(&ball([0.0, 0.0, 3.0], 1.0)));
        let sight = seen.sight;
        assert!(!sight.holds(&ball([0.0, 0.0, 20.0], 5.0)) && sight.from_the_eye().holds(&ball([0.0, 0.0, 20.0], 5.0)));
        assert!(!seen.meets(&ball([0.0, 0.0, -20.0], 5.0)));
        assert!(sight.shows(&sheet([0.0, 0.0, 9.5], 1.0, 3)) && !sight.shows(&sheet([0.0, 0.0, 5.0], 1.0, 3)));
        assert!(sight.from_the_eye().shows(&sheet([0.0, 0.0, 5.0], 1.0, 3)));
        assert!(seen.meets(&ball([0.0, 0.0, 10.0], f32::NAN)));
        let boxed = |x: f32| Volume::of_bounds(&[x, -50.0, -50.0, x + 1.0, 50.0, 50.0]);
        assert!(sight.shows(&sheets[0]) && !sight.shows(&sheet([9.0, 0.0, 10.0], 1.0, 2)));
        assert!(seen.meets(&boxed(0.5)));
        assert!(!seen.meets(&boxed(4.0)));
    }

    #[test]
    fn a_lamp_lights_the_glass_by_the_faces_that_look_at_it() {
        let glass = Glass([4.0, -1.0, -1.0, 5.0, 1.0, 1.0]);
        let faces = |lamp: [f32; 3]| (0..6).filter(|&face| glass.faces(&lamp, face)).collect::<Vec<_>>();
        // From beside it one; from where two of them meet both; from within all.
        assert_eq!(faces([0.0; 3]), [0]);
        assert_eq!(faces([9.0, 0.0, 0.0]), [1]);
        assert_eq!(faces([0.0, 4.5, 0.0]), [0, 3]);
        assert_eq!(faces([4.5, 0.0, 0.0]), [0, 1, 2, 3, 4, 5]);
        assert_eq!(faces([4.5, 0.0, 9.0]), [5]);
    }

    #[test]
    fn what_a_later_probe_covers_needs_none_before_it() {
        let now = camera([0.0; 3], 0.0);
        // Two panes, far apart.
        let sheets = [sheet([0.0, 0.0, 10.0], 1.0, 1), sheet([8.0, 0.0, 12.0], 1.0, 2)];
        let seen = shows(&now, &sheets, None, &Moving::NONE).seen.expect("ahead");
        let (sin, cos) = 0.5f32.sin_cos();
        let around = |centre: [f32; 3], by: f32| Volume::Box { centre, sides: [[cos * by, 0.0, -sin * by], [0.0, by, 0.0], [sin * by, 0.0, cos * by]] };
        // All; the first pane alone; as wide as it but turned, so that its corners stick out.
        let probes = [around([0.0, 0.0, 10.0], 40.0), around([0.0, 0.0, 10.0], 1.6), around([0.0, 0.0, 10.0], 1.2)];
        let covered = seen.covered(probes.len(), |place| probes.get(place).copied());
        let needed = |place: usize, at: [f32; 3]| seen.meets_open(&covered, place, &Volume::Ball(Ball { centre: at, radius: 0.5 }));
        assert!(!needed(0, [0.0, 0.0, 10.0]) && needed(1, [0.0, 0.0, 10.0]) && needed(2, [0.0, 0.0, 10.0]));
        assert!(needed(0, [8.0, 0.0, 12.0]) && needed(1, [8.0, 0.0, 12.0]));
        // A ball holds the corners too: 1.73 and a bit.
        let ball = |radius| seen.covered(2, move |place| (place == 1).then_some(Volume::Ball(Ball { centre: [0.0, 0.0, 10.0], radius })));
        let first = |covered: &Covered| seen.meets_open(covered, 0, &Volume::Ball(Ball { centre: [0.0, 0.0, 10.0], radius: 0.5 }));
        assert!(!first(&ball(2.0)) && first(&ball(1.7)));
        let none = seen.covered(3, |_| None);
        assert!(seen.meets_open(&none, 0, &Volume::Ball(Ball { centre: [0.0, 0.0, 10.0], radius: 0.5 })));
    }

    #[test]
    fn the_boxes_together_touch_what_each_does() {
        let mut few = Few::<Glass, BOXES>::NONE;
        for k in 0..20 {
            let at = [k as f32 * 7.0 % 31.0, k as f32 * 3.0 % 17.0, k as f32 * 11.0 % 29.0];
            few.add(Glass([at[0], at[1], at[2], at[0] + 1.0, at[1] + 0.1, at[2] + 2.0]));
        }
        let boxes = Boxes::of(&few).expect("twenty");
        let (sin, cos) = 0.7f32.sin_cos();
        let mut touched = 0;
        for k in 0..500 {
            let centre = [k as f32 * 0.37 % 33.0, k as f32 * 0.91 % 19.0, k as f32 * 0.53 % 31.0];
            let by = 0.5 + k as f32 % 5.0;
            for volume in [Volume::Ball(Ball { centre, radius: by }), Volume::Box { centre, sides: [[cos * by, 0.0, sin * by], [0.0, 1.0, 0.0], [-sin, 0.0, cos]] }] {
                let each = boxes.iter().enumerate().filter(|(_, glass)| glass.touches(&volume)).fold(0, |places, (place, _)| places | 1 << place);
                assert_eq!(boxes.touched_by(&volume), each);
                touched += each.count_ones();
            }
        }
        assert!(touched > 100, "{touched}");
        assert_eq!(boxes.touched_by(&Volume::Ball(Ball { centre: [0.0; 3], radius: f32::NAN })), boxes.places());
    }

    #[test]
    fn haze_is_before_the_glass_or_behind_it() {
        let now = camera([0.0; 3], 0.0);
        let sight = shows(&now, &[sheet([0.0, 0.0, 10.0], 1.0, 1)], None, &Moving::NONE).seen.expect("ahead").sight;
        let at = |x: f32, z: f32, radius: f32| sight.beside(&Volume::Ball(Ball { centre: [x, 0.0, z], radius }));
        assert_eq!([at(0.0, 5.0, 1.0), at(0.0, 20.0, 3.0), at(0.0, 10.0, 0.5), at(8.0, 10.0, 1.0)], [Beside::Before, Beside::Behind, Beside::Among, Beside::All]);
        assert_eq!(at(0.0, 5.0, f32::NAN), Beside::Among);
        assert_eq!(Beside::Before.and(Beside::Behind), Beside::Among);
        assert_eq!(Beside::All.and(Beside::Behind).and(Beside::Behind), Beside::Behind);
    }

    #[test]
    fn a_spot_lights_the_glass_in_its_cone() {
        let glass = Glass([4.0, -0.5, -0.5, 5.0, 0.5, 0.5]);
        let cone = |axis: [f32; 3], angle: f32| Cone { axis, sin: angle.sin(), cos: angle.cos() };
        assert!(glass.in_cone(&[0.0; 3], &cone([1.0, 0.0, 0.0], 0.2)));
        assert!(!glass.in_cone(&[0.0; 3], &cone([0.0, 1.0, 0.0], 0.7)) && glass.in_cone(&[0.0; 3], &cone([0.0, 1.0, 0.0], 1.4)));
        assert!(!glass.in_cone(&[0.0; 3], &cone([-1.0, 0.0, 0.0], 1.0)));
        assert!(glass.in_cone(&[4.5, 0.0, 0.0], &cone([-1.0, 0.0, 0.0], 0.1)));
    }

    #[test]
    fn a_mark_far_away_is_a_small_box_of_the_world() {
        let now = camera([1.0, 2.0, 3.0], 0.0);
        let sheets = [sheet([1.0, 2.0, 200.0], 100.0, 1)];
        let marked = marked(&now, Rect { left: 960, top: 540, right: 968, bottom: 548 }, 150.0, 151.0);
        let seen = shows(&now, &sheets, Some(&answer(now, &sheets, [marked; STEPS.len()])), &Moving::NONE).seen.expect("the mark");
        let ball = |centre, radius| Volume::Ball(Ball { centre, radius });
        assert!(seen.meets(&ball([1.5, 1.5, 153.5], 1.0)) && !seen.meets(&ball([1.5, 1.5, 120.0], 8.0)) && !seen.meets(&ball([10.0, 2.0, 153.0], 5.0)));
    }
}
