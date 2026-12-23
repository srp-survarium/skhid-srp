//! From where the game draws a face, and what that makes of the light it stops.
//!
//! The game draws a face to the eyes on its front (`two_sided` materials: on either side). A pillar's top that lies a
//! centimetre under a ceiling is drawn to no one below: they see the ceiling through it, and there it is not in the
//! way of the ceiling's light either. A room's wall faces the floor beside it in the same way and does stop its light.
//! What tells the two apart is the eyes: those that see the ceiling look through the pillar's top, those that see the
//! floor cannot look through the wall.
//!
//! So a point is looked at for the eyes that see it. To an eye a face is there but where the eye looks through it: at
//! a place on its undrawn side with nothing drawn between the two. A point's value is the mean over its eyes. Where no
//! face around a point can be looked through, that is the plain value: each direction closed by the nearest face.
//!
//! A point's eyes are found by its own rays: each goes on through the faces that are not drawn to someone beyond them,
//! and the first place on it where a player's eye can be is one. Those places are the cells a flood reaches from the
//! spawn points, faces being its walls whichever side they are drawn from, a player's height over a floor: not under a
//! sheet of litter, nor in the void between a ceiling and its roof.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Write};
use std::simd::cmp::SimdPartialOrd;
use std::simd::f32x8;
use std::simd::num::SimdFloat;

use crate::beam::{Beam, Lanes, PACKETS, RAYS, Rays, Stack, WIDTH, Wide, eight_wide};
use crate::bvh::{AlphaMap, Bvh, Crossing, Face, Sides, Skin};
use crate::math::Vec3;
use crate::volume::Box3;

/// A cell's side, metres. A player's body is wider than two: the flood keeps a cell off every face to its sides.
const CELL: f32 = 0.25;
/// An eye's height over a spawn point, metres.
const EYE: f32 = 1.6;
/// The least height of an eye over the floor, metres: a crouched player's (`docs/notes/head-clearance.md`).
const CROUCHED: f32 = 1.06;
/// The farthest a floor is under an eye (a jump off a box), metres.
const FLOOR: f32 = 3.0;
/// The farthest a floor is under a place a player passes (a fall), metres: the flood does not go round the world's edge
/// to its underside.
const FALL: f32 = 8.0;
/// How much nearer than a change what comes before it must be, metres: more than any rounding.
const NEARER: f32 = 0.01;
/// How far a ray looks for an eye, metres.
const FAR: f32 = 40.0;

/// The cells of a box where a player's eye can be.
#[derive(Clone)]
pub struct Eyes {
    low: Vec3,
    cells: [usize; 3],
    /// By blocks of [`BLOCK`] cells a side, a bit a cell.
    held: Vec<u64>,
    /// For each block, how many blocks away the nearest one with such a cell is, the way a
    /// king goes; 0: itself.
    blocks: [usize; 3],
    away: Vec<u8>,
}

const BLOCK: usize = 4;

impl Eyes {
    pub fn of(faces: &[Face], maps: &[AlphaMap], spawns: &[Vec3], volume: &Box3) -> Self {
        let size = (volume.max - volume.min).array();
        let cells = size.map(|side| (side / CELL).ceil().max(1.0) as usize);
        let mut eyes = Self {
            low: volume.min,
            cells,
            held: Vec::new(),
            blocks: cells.map(|side| side.div_ceil(BLOCK)),
            away: Vec::new(),
        };
        let count = cells[0] * cells[1] * cells[2];
        let [mut wall, mut floor, mut ceiling, mut cut] = [(); 4].map(|()| vec![false; count]);
        for face in faces {
            let [a, b, c] = face.corners;
            let (along, over) = (b - a, c - a);
            let normal = along.cross(over);
            let up = normal.y / normal.dot(normal).sqrt();
            let floors = up > 0.5 || (up < -0.5 && face.sides == Sides::Both);
            // Points of it nearer each other than half a cell.
            let longest = [along, over, c - b]
                .map(|edge| edge.dot(edge).sqrt())
                .into_iter()
                .fold(0.0, f32::max);
            let steps = (longest / (0.4 * CELL)).ceil().max(1.0) as usize;
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let at =
                        a + along * (i as f32 / steps as f32) + over * (j as f32 / steps as f32);
                    let Some(index) = eyes.index(at) else {
                        continue;
                    };
                    if face.skin == Skin::Solid {
                        wall[index] = true;
                        floor[index] |= floors;
                        ceiling[index] |= up < -0.5;
                    } else {
                        let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                        cut[index] = cut[index] || !face.skin.passes(maps, u, v);
                    }
                }
            }
        }
        // Clear of faces to its sides. Leaves and wires, drawn in part, a player passes close by, but no eye is in them:
        // the inside of a hollow thing of such a material is no place for one.
        let [w, h, d] = cells;
        let at = |x: usize, y: usize, z: usize| (z * h + y) * w + x;
        let mut free = vec![false; count];
        for z in 1..d.saturating_sub(1) {
            for y in 0..h {
                for x in 1..w.saturating_sub(1) {
                    free[at(x, y, z)] = !cut[at(x, y, z)]
                        && (z - 1..=z + 1).all(|z| (x - 1..=x + 1).all(|x| !wall[at(x, y, z)]));
                }
            }
        }
        // How many cells over a floor each is, up to the highest fall. The floor of a room is none to what is over its
        // ceiling.
        let fall = (FALL / CELL) as u8;
        let mut over = vec![fall + 1; count];
        for index in 0..count {
            if floor[index] {
                over[index] = 0;
            } else if index / w % h > 0 && !ceiling[index] {
                over[index] = (over[index - w] + 1).min(fall + 1);
            }
        }
        let mut reached = vec![false; count];
        let mut open: Vec<usize> = spawns
            .iter()
            .filter_map(|&spawn| eyes.index(spawn + Vec3::new(0.0, EYE, 0.0)))
            .filter(|&index| free[index])
            .collect();
        for &index in &open {
            reached[index] = true;
        }
        while let Some(index) = open.pop() {
            let (x, y, z) = (index % w, index / w % h, index / (w * h));
            let beside = [
                (x > 0).then(|| index - 1),
                (x + 1 < w).then(|| index + 1),
                (y > 0).then(|| index - w),
                (y + 1 < h).then(|| index + w),
                (z > 0).then(|| index - w * h),
                (z + 1 < d).then(|| index + w * h),
            ];
            for next in beside.into_iter().flatten() {
                if free[next] && !reached[next] && over[next] <= fall {
                    reached[next] = true;
                    open.push(next);
                }
            }
        }
        // A floor lies anywhere in its cell, an eye in its own: heights are known to a cell.
        let can: Vec<bool> = (0..count)
            .map(|index| {
                let height = f32::from(over[index]) * CELL;
                reached[index] && height > CROUCHED - CELL && height <= FLOOR
            })
            .collect();
        eyes.hold(&can);
        eyes
    }

    /// Puts the cells there are into blocks.
    fn hold(&mut self, can: &[bool]) {
        let ([w, h, _], [bw, bh, bd]) = (self.cells, self.blocks);
        let mut held = vec![0u64; bw * bh * bd];
        for (index, _) in can.iter().enumerate().filter(|&(_, &can)| can) {
            let (block, bit) = self.block_of([index % w, index / w % h, index / (w * h)]);
            held[block] |= bit;
        }
        self.held = held;
        self.space();
    }

    /// Finds how far each block is from the nearest one with a cell.
    fn space(&mut self) {
        let [bw, bh, _] = self.blocks;
        let mut away: Vec<u8> = self
            .held
            .iter()
            .map(|&held| if held == 0 { u8::MAX } else { 0 })
            .collect();
        // Once from the first block on and once from the last back, each from the neighbours already gone over: between
        // the two, every way a king takes.
        let count = away.len();
        for back in [false, true] {
            for turn in 0..count {
                let index = if back { count - 1 - turn } else { turn };
                let at = [index % bw, index / bw % bh, index / (bw * bh)];
                let mut least = away[index];
                for step in 0..13 {
                    // The 13 of the 27 about a block that come before it; mirrored, those after it.
                    let mut beside = [step % 3, step / 3 % 3, step / 9];
                    if back {
                        beside = beside.map(|k| 2 - k);
                    }
                    let to: [usize; 3] =
                        core::array::from_fn(|k| (at[k] + beside[k]).wrapping_sub(1));
                    if (0..3).all(|k| to[k] < self.blocks[k]) {
                        let there = away[(to[2] * bh + to[1]) * bw + to[0]];
                        least = least.min(there.saturating_add(1));
                    }
                }
                away[index] = least;
            }
        }
        self.away = away;
    }

    /// A cell's block and its bit there.
    #[inline(always)]
    fn block_of(&self, cell: [usize; 3]) -> (usize, u64) {
        let [x, y, z] = cell.map(|k| k / BLOCK);
        let [i, j, k] = cell.map(|k| k % BLOCK);
        (
            (z * self.blocks[1] + y) * self.blocks[0] + x,
            1 << ((k * BLOCK + j) * BLOCK + i),
        )
    }

    /// How many cells there are.
    pub fn count(&self) -> usize {
        self.held
            .iter()
            .map(|held| held.count_ones() as usize)
            .sum()
    }

    /// A digest of which cells they are.
    pub fn digest(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.low.array().map(f32::to_bits), self.cells).hash(&mut hasher);
        self.held.hash(&mut hasher);
        hasher.finish()
    }

    /// No place at all: every face counts whole.
    pub fn nowhere() -> Self {
        Self {
            low: Vec3::default(),
            cells: [0; 3],
            held: Vec::new(),
            blocks: [0; 3],
            away: Vec::new(),
        }
    }

    #[inline(always)]
    fn cell(&self, at: Vec3) -> Option<[usize; 3]> {
        let at = (at - self.low).array();
        let mut cell = [0; 3];
        for axis in 0..3 {
            let place = (at[axis] / CELL).floor();
            if !(place >= 0.0 && place < self.cells[axis] as f32) {
                return None;
            }
            cell[axis] = place as usize;
        }
        Some(cell)
    }

    #[inline(always)]
    fn index_of(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * self.cells[1] + y) * self.cells[0] + x
    }

    /// The boxes of the blocks where the cells differ from `other`'s, as a tree to look them up in; `None` when the two
    /// are not of one box.
    pub fn differ(&self, other: &Self) -> Option<Bvh> {
        if (self.low, self.cells) != (other.low, other.cells) {
            return None;
        }
        let [w, h, _] = self.blocks;
        let blocks: Vec<Face> = (0..self.held.len())
            .filter(|&index| self.held[index] != other.held[index])
            .flat_map(|index| {
                let at = [index % w, index / w % h, index / (w * h)];
                // Its six sides, each of two triangles over the corners `0..8` (a bit an axis).
                let corner = move |k: usize| {
                    let along =
                        [0, 1, 2].map(|axis| ((at[axis] + (k >> axis & 1)) * BLOCK) as f32 * CELL);
                    self.low + Vec3::from_array(along)
                };
                (0..3).flat_map(move |axis| {
                    let (u, v) = (1 << ((axis + 1) % 3), 1 << ((axis + 2) % 3));
                    [0, 1 << axis].into_iter().flat_map(move |from| {
                        [
                            [from, from + u, from + v],
                            [from + u + v, from + u, from + v],
                        ]
                        .map(|corners| Face {
                            corners: corners.map(corner),
                            skin: Skin::Solid,
                            sides: Sides::Both,
                        })
                    })
                })
            })
            .collect();
        Some(Bvh::build(&blocks, Vec::new()))
    }

    /// Writes it for another run: [`Eyes::read`] reads it back.
    pub fn write(&self, file: &mut impl Write) -> std::io::Result<()> {
        for value in self.low.array() {
            file.write_all(&value.to_le_bytes())?;
        }
        for side in self.cells {
            file.write_all(&(side as u32).to_le_bytes())?;
        }
        for held in &self.held {
            file.write_all(&held.to_le_bytes())?;
        }
        Ok(())
    }

    pub fn read(file: &mut impl Read) -> std::io::Result<Self> {
        let mut words = [[0u8; 4]; 6];
        for word in &mut words {
            file.read_exact(word)?;
        }
        let [x, y, z, w, h, d] = words;
        let cells = [w, h, d].map(|side| u32::from_le_bytes(side) as usize);
        let mut eyes = Self {
            low: Vec3::from_array([x, y, z].map(f32::from_le_bytes)),
            cells,
            held: Vec::new(),
            blocks: cells.map(|side| side.div_ceil(BLOCK)),
            away: Vec::new(),
        };
        for _ in 0..eyes.blocks.iter().product() {
            let mut held = [0; 8];
            file.read_exact(&mut held)?;
            eyes.held.push(u64::from_le_bytes(held));
        }
        eyes.space();
        Ok(eyes)
    }

    fn index(&self, at: Vec3) -> Option<usize> {
        self.cell(at).map(|cell| self.index_of(cell))
    }

    /// The eye that sees `origin` along `direction` through what is not drawn to it, if there is one.
    #[inline(always)]
    fn seeing(
        &self,
        wide: &Wide,
        origin: Vec3,
        direction: Vec3,
        skip: f32,
        stack: &mut Stack,
    ) -> Option<Vec3> {
        // Most start inside a body, whose far side is near: an eye is looked for no farther than the first face found.
        let end = wide.hidden(origin, direction, FAR, skip, stack);
        let (at, distance) = self.along(origin, direction, end.unwrap_or(FAR))?;
        // That face need not be the nearest. One at the very place hides it too.
        let hidden = end.is_some()
            && wide
                .hidden(origin, direction, distance.next_up(), skip, stack)
                .is_some();
        (!hidden).then_some(at)
    }

    /// The first place on a ray, nearer than `end`, where an eye can be, and how far along it.
    #[inline(always)]
    fn along(&self, origin: Vec3, direction: Vec3, end: f32) -> Option<(Vec3, f32)> {
        // In half cells, so that a place is the same however it was come to.
        let mut step = 2u32;
        let (low, inverse) = (self.low.array(), direction.array().map(|d| 1.0 / d));
        let from = origin.array();
        loop {
            let distance = step as f32 * (0.5 * CELL);
            if distance >= end {
                return None;
            }
            let at = origin + direction * distance;
            let cell = self.cell(at)?;
            let (block, bit) = self.block_of(cell);
            let away = self.away[block];
            if away == 0 && self.held[block] & bit != 0 {
                return Some((at, distance));
            }
            step += 1;
            if away > 0 {
                // On to where it leaves the empty blocks around this one; one half cell less, for the rounding.
                let mut leaves = end;
                for axis in 0..3 {
                    let block = (cell[axis] / BLOCK) as i32;
                    let side = if inverse[axis] > 0.0 {
                        block + i32::from(away)
                    } else {
                        block - i32::from(away) + 1
                    };
                    let plane = low[axis] + (side * BLOCK as i32) as f32 * CELL;
                    leaves = leaves.min((plane - from[axis]) * inverse[axis]);
                }
                step = step.max((leaves * (2.0 / CELL)) as u32);
            }
        }
    }
}

/// The spacing of the places on a face that are asked for an eye behind it, metres, and the rays each asks with.
const ASKED: f32 = 0.25;
const ASKING: usize = 32;

/// A box that grows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub low: [f32; 3],
    pub high: [f32; 3],
}

impl Span {
    pub const NONE: Self = Self {
        low: [f32::INFINITY; 3],
        high: [f32::NEG_INFINITY; 3],
    };

    fn add(&mut self, at: Vec3) {
        *self = self.with(&Self {
            low: at.array(),
            high: at.array(),
        });
    }

    /// The box around both.
    pub fn with(&self, other: &Self) -> Self {
        Self {
            low: core::array::from_fn(|axis| self.low[axis].min(other.low[axis])),
            high: core::array::from_fn(|axis| self.high[axis].max(other.high[axis])),
        }
    }
}

impl Default for Span {
    fn default() -> Self {
        Self::NONE
    }
}

/// The scene as the eyes in it see it.
pub struct Views<'a> {
    bvh: &'a Bvh,
    eyes: &'a Eyes,
    /// Whether an eye looks through each face somewhere: sees its undrawn side with nothing drawn between.
    through: Vec<bool>,
    wide: Wide,
    /// The faces it is true of.
    open: Bvh,
    open_wide: Wide,
}

/// How a point looks around itself.
#[derive(Clone, Copy, Debug)]
pub struct Looking {
    /// A face nearer than this closes its direction in full, from `reach` on it leaves it open, metres.
    pub full: f32,
    pub reach: f32,
    /// The backs of faces nearer than this are passed through, metres.
    pub skip: f32,
    /// How far a direction above the horizon looks for a face before it is the sky's, metres.
    pub sky: Option<f32>,
}

/// What a point meets along one direction, the mean over its eyes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Toward {
    /// How open the direction is.
    pub open: f32,
    /// The share a face closes within reach.
    pub met: f32,
    /// The share that sees the sky; 0 when it was not asked for.
    pub sky: f32,
}

/// What a point meets for its eyes.
#[derive(Clone, Debug, PartialEq)]
pub struct Sight {
    /// Along each of its directions, in their order.
    pub towards: Vec<Toward>,
    /// On how many of them an eye sees it: directions spread by their cosine make it the part of the views of it.
    pub seen: u32,
}

/// Brings the faces a ray crosses in order: the nearest first, without the backs that are passed. Which of two at one
/// place comes first says nothing: the ray is closed there by either.
fn in_order(direction: Vec3, looking: &Looking, crossings: &mut Vec<Crossing>) {
    crossings.retain(|crossing| {
        crossing.distance >= looking.skip || direction.dot(crossing.normal) < 0.0
    });
    crossings.sort_unstable_by(|a, b| a.distance.total_cmp(&b.distance));
}

/// The received share under which a point is closed all round. One that no eye sees either is buried, whichever way the
/// faces around it are wound and drawn, and has no value of its own.
pub const CLOSED: f32 = 0.05;

/// The most eyes a point is looked at for.
const EYES: usize = 16;
/// The step through a point's directions in search of them: a prime over how many there are takes each once, those one
/// after another far apart.
const STRIDE: usize = 7919;

impl<'a> Views<'a> {
    pub fn new(faces: &[Face], bvh: &'a Bvh, eyes: &'a Eyes, threads: usize) -> Self {
        let wide = Wide::new(bvh);
        let through = Self::looked_through(faces, &wide, eyes, threads);
        Self::of(faces, bvh, wide, eyes, through)
    }

    /// Of a scene whose faces are known to be looked through or not (`through`, one a face).
    pub fn known(faces: &[Face], bvh: &'a Bvh, eyes: &'a Eyes, through: Vec<bool>) -> Self {
        Self::of(faces, bvh, Wide::new(bvh), eyes, through)
    }

    /// Whether an eye looks through each of `faces` somewhere.
    fn looked_through(faces: &[Face], wide: &Wide, eyes: &Eyes, threads: usize) -> Vec<bool> {
        let directions = crate::bake::directions(2 * ASKING);
        const RUN: usize = 4096;
        crate::reuse::parallel(threads, faces.len().div_ceil(RUN), |run| {
            let faces = &faces[run * RUN..faces.len().min((run + 1) * RUN)];
            let mut stack = Stack::new();
            faces
                .iter()
                .map(|face| {
                    let [a, b, c] = face.corners;
                    let normal = (b - a).cross(c - a);
                    if face.sides == Sides::Both || normal.dot(normal) == 0.0 {
                        return false;
                    }
                    // Rows along its longest edge, each of places in its middle, ASKED apart at most.
                    let length = |edge: Vec3| edge.dot(edge).sqrt();
                    let [from, to, top] = [[a, b, c], [b, c, a], [c, a, b]]
                        .into_iter()
                        .max_by(|x, y| length(x[1] - x[0]).total_cmp(&length(y[1] - y[0])))
                        .expect("three");
                    let base = length(to - from);
                    let rows = (length(normal) / base / ASKED).ceil().max(1.0);
                    (0..rows as usize).any(|row| {
                        let up = (row as f32 + 0.5) / rows;
                        let places = (base * (1.0 - up) / ASKED).ceil().max(1.0);
                        (0..places as usize).any(|place| {
                            let along = (place as f32 + 0.5) / places;
                            let at = from + (to - from) * along;
                            let at = at + (top - at) * up;
                            directions
                                .iter()
                                .filter(|direction| direction.dot(normal) < 0.0)
                                .any(|&direction| {
                                    eight_wide(
                                        #[inline(always)]
                                        || eyes.seeing(wide, at, direction, 0.0, &mut stack),
                                    )
                                    .is_some()
                                })
                        })
                    })
                })
                .collect::<Vec<bool>>()
        })
        .concat()
    }

    fn of(faces: &[Face], bvh: &'a Bvh, wide: Wide, eyes: &'a Eyes, through: Vec<bool>) -> Self {
        let seen_through: Vec<Face> = faces
            .iter()
            .zip(&through)
            .filter_map(|(face, &through)| through.then_some(*face))
            .collect();
        let open = Bvh::over(&seen_through, bvh.maps.clone());
        Self {
            open_wide: Wide::new(&open),
            open,
            wide,
            bvh,
            eyes,
            through,
        }
    }

    /// Whether an eye looks through each face somewhere.
    pub fn through(&self) -> &[bool] {
        &self.through
    }

    /// How many faces an eye looks through.
    pub fn count(&self) -> usize {
        self.open.len()
    }

    pub fn wide(&self) -> &Wide {
        &self.wide
    }

    pub fn bvh(&self) -> &'a Bvh {
        self.bvh
    }

    /// Whether a face an eye looks through may touch the box from `low` to `high`.
    pub fn touches(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        self.open.touches(low, high)
    }

    /// Up to `most` of the eyes that see the point `origin` along `directions`, as spread over them as the directions are.
    pub fn eyes_of(&self, origin: Vec3, directions: &[Vec3], skip: f32, most: usize) -> Vec<Vec3> {
        let mut stack = Stack::new();
        eight_wide(
            #[inline(always)]
            || {
                spread(directions.len())
                    .map(|at| directions[at])
                    .filter_map(|direction| {
                        self.eyes
                            .seeing(&self.wide, origin, direction, skip, &mut stack)
                    })
                    .take(most)
                    .collect()
            },
        )
    }

    /// What each of the points `origins` (at most [`RAYS`], beside each other) meets along each of its directions, in
    /// their order; `None` where that is the plain look's: no face it meets first is ever looked through, or no eye
    /// sees the point. `rays` gives the points' rays along direction `0..count`, a packet of them at a time; `over`: as
    /// for [`Beam::new`]. `to` is widened by the eyes found.
    ///
    /// The one way to look for the eyes: everything that bakes calls it.
    #[allow(clippy::too_many_arguments)]
    pub fn look(
        &self,
        origins: &[Vec3],
        wanted: &[bool],
        over: Option<(Vec3, f32)>,
        count: usize,
        rays: impl Fn(usize, usize) -> Rays,
        looking: &Looking,
        to: &mut Span,
        stack: &mut Stack,
    ) -> Vec<Option<Sight>> {
        eight_wide(
            #[inline(always)]
            || self.look_inlined(origins, wanted, over, count, rays, looking, to, stack),
        )
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn look_inlined(
        &self,
        origins: &[Vec3],
        wanted: &[bool],
        over: Option<(Vec3, f32)>,
        count: usize,
        rays: impl Fn(usize, usize) -> Rays,
        looking: &Looking,
        to: &mut Span,
        stack: &mut Stack,
    ) -> Vec<Option<Sight>> {
        let mut out: Vec<Option<Sight>> = vec![None; origins.len()];
        let open = Beam::new(&self.open_wide, origins, looking.reach, over);
        if open.is_clear() && !wanted.contains(&true) {
            return out;
        }
        let all = Beam::new(&self.wide, origins, looking.reach, over);
        let used = origins.len().div_ceil(WIDTH);
        let mut packets = [Rays::NONE; PACKETS];
        let packets = &mut packets[..used];
        // The points whose nearest face along some direction is looked through somewhere, and those wanted anyhow.
        let mut first = [Lanes::splat(false); PACKETS];
        for (point, _) in wanted.iter().enumerate().filter(|(_, wanted)| **wanted) {
            first[point / WIDTH].set(point % WIDTH, true);
        }
        for direction in 0..if open.is_clear() { 0 } else { count } {
            let mut any = false;
            for (packet, own) in packets.iter_mut().enumerate() {
                *own = rays(direction, packet);
                own.asked &= !first[packet];
                own.distance = f32x8::splat(looking.reach);
                any |= own.asked.any();
            }
            if !any {
                continue;
            }
            open.walk::<false>(packets, looking.skip, stack);
            for own in packets.iter_mut() {
                own.asked &= own.distance.simd_lt(f32x8::splat(looking.reach));
                // A face at the same distance is not nearer.
                own.inside = Lanes::splat(false);
            }
            // The rays with nothing nearer are asked still.
            all.walk::<true>(packets, looking.skip, stack);
            for (first, own) in first.iter_mut().zip(packets.iter()) {
                *first |= own.asked;
            }
        }
        // Each point's rays, and the eye each finds.
        let far = Beam::new(&self.wide, origins, FAR, over);
        let mut found: Vec<Vec<Option<Vec3>>> = vec![Vec::new(); origins.len()];
        for direction in 0..count {
            for (packet, own) in packets.iter_mut().enumerate() {
                *own = rays(direction, packet);
                own.asked &= first[packet];
                own.distance = f32x8::splat(looking.reach);
            }
            let asked: [Lanes; PACKETS] = core::array::from_fn(|packet| {
                packets
                    .get(packet)
                    .map_or(Lanes::splat(false), |own| own.asked)
            });
            // Most are hidden by a face close by, and an eye is looked for no farther than that.
            all.seen(packets, looking.skip, stack);
            let mut places = [None; RAYS];
            for (packet, own) in packets.iter_mut().enumerate() {
                for lane in (0..WIDTH).filter(|&lane| asked[packet].test(lane)) {
                    let point = packet * WIDTH + lane;
                    let end = if own.asked.test(lane) {
                        FAR
                    } else {
                        own.distance[lane]
                    };
                    let place = self
                        .eyes
                        .along(origins[point], own.direction.get(lane), end);
                    own.asked.set(lane, place.is_some());
                    if let Some((at, distance)) = place {
                        // A face at the very place hides it too.
                        own.distance[lane] = distance.next_up();
                        places[point] = Some(at);
                    }
                }
            }
            far.seen(packets, looking.skip, stack);
            for (point, found) in found.iter_mut().enumerate() {
                let (packet, lane) = (point / WIDTH, point % WIDTH);
                if asked[packet].test(lane) {
                    let place = places[point].filter(|_| packets[packet].asked.test(lane));
                    if let Some(at) = place {
                        to.add(at);
                    }
                    found.push(place);
                }
            }
        }
        let mut seen = [Lanes::splat(false); PACKETS];
        let eyes: Vec<Vec<Vec3>> = found
            .iter()
            .map(|found| {
                spread(found.len())
                    .filter_map(|at| found[at])
                    .take(EYES)
                    .collect()
            })
            .collect();
        for (point, eyes) in eyes.iter().enumerate() {
            if !eyes.is_empty() {
                seen[point / WIDTH].set(point % WIDTH, true);
            }
        }
        if !seen.iter().any(|seen| seen.any()) {
            return out;
        }
        // The faces each point's rays cross, a ray's after another's, and where each ray's begin.
        let mut crossed: Vec<Crossed> = vec![Crossed::default(); origins.len()];
        let mut crossings: Vec<Vec<Crossing>> = vec![Vec::new(); origins.len()];
        for direction in 0..count {
            for (packet, own) in packets.iter_mut().enumerate() {
                *own = rays(direction, packet);
                own.asked &= seen[packet];
            }
            crossings.iter_mut().for_each(Vec::clear);
            all.crossings(packets, looking.reach, stack, |ray, crossing| {
                crossings[ray].push(crossing);
            });
            for (point, met) in crossings.iter_mut().enumerate() {
                let own = &packets[point / WIDTH];
                if own.asked.test(point % WIDTH) {
                    let direction = own.direction.get(point % WIDTH);
                    in_order(direction, looking, met);
                    crossed[point].add(direction, met);
                }
            }
        }
        for (point, eyes) in eyes.iter().enumerate() {
            if !eyes.is_empty() {
                out[point] = Some(Sight {
                    towards: self.towards(origins[point], &crossed[point], eyes, looking, stack),
                    seen: found[point].iter().flatten().count() as u32,
                });
            }
        }
        out
    }

    /// Whether the eyes of points looked at in another scene are theirs in this one: along each of their rays an eye or
    /// a face that hides what is beyond it comes before the first of `changed`, the faces and the boxes of cells that
    /// only one of the two scenes has. No such face may be within reach of the points, and no point in such a box.
    #[allow(clippy::too_many_arguments)]
    pub fn stand(
        &self,
        origins: &[Vec3],
        over: Option<(Vec3, f32)>,
        count: usize,
        rays: impl Fn(usize, usize) -> Rays,
        changed: [&Wide; 3],
        looking: &Looking,
        stack: &mut Stack,
    ) -> bool {
        let changed = changed.map(|wide| Beam::new(wide, origins, FAR, over));
        if changed.iter().all(Beam::is_clear) {
            return true;
        }
        let near = Beam::new(&self.wide, origins, looking.reach, over);
        let far = Beam::new(&self.wide, origins, FAR, over);
        let mut packets = [Rays::NONE; PACKETS];
        let packets = &mut packets[..origins.len().div_ceil(WIDTH)];
        (0..count).all(|direction| {
            for (packet, own) in packets.iter_mut().enumerate() {
                *own = rays(direction, packet);
                own.distance = f32x8::splat(FAR);
            }
            for beam in &changed {
                beam.walk::<false>(packets, 0.0, stack);
            }
            // The first change along each; a ray that meets none is as it was.
            let mut first = [f32x8::splat(0.0); PACKETS];
            let mut any = false;
            for (own, first) in packets.iter_mut().zip(&mut first) {
                own.asked &= own.distance.simd_lt(f32x8::splat(FAR));
                *first = own.distance - f32x8::splat(NEARER);
                own.distance = first.simd_min(f32x8::splat(looking.reach));
                any |= own.asked.any();
            }
            if !any {
                return true;
            }
            near.seen(packets, looking.skip, stack);
            for (packet, (own, first)) in packets.iter_mut().zip(&first).enumerate() {
                own.distance = *first;
                let asked = own.asked;
                for lane in (0..WIDTH).filter(|&lane| asked.test(lane)) {
                    let origin = origins[packet * WIDTH + lane];
                    let place = self
                        .eyes
                        .along(origin, own.direction.get(lane), first[lane]);
                    own.asked.set(lane, place.is_none());
                }
            }
            far.seen(packets, looking.skip, stack);
            !packets.iter().any(|own| own.asked.any())
        })
    }

    /// What a point meets along each of its rays for `eyes`.
    #[inline(always)]
    fn towards(
        &self,
        origin: Vec3,
        crossed: &Crossed,
        eyes: &[Vec3],
        looking: &Looking,
        stack: &mut Stack,
    ) -> Vec<Toward> {
        // For each eye, which of each ray's crossings closes it.
        let rays = crossed.rays.len();
        let mut closing: Vec<Option<u32>> = vec![None; rays * eyes.len()];
        let mut asked: Vec<(u32, u32)> = Vec::new();
        for (&eye, closing) in eyes.iter().zip(closing.chunks_exact_mut(rays)) {
            // The crossings of each ray up to the first the eye may look through; that one is asked.
            asked.clear();
            let ask = |ray: u32, from: u32, asked: &mut Vec<(u32, u32)>| {
                if from == crossed.rays[ray as usize].end {
                    return None;
                }
                let crossing = &crossed.crossings[from as usize];
                if self.through[crossing.face as usize] && !crossing.drawn_to(eye) {
                    asked.push((ray, from));
                    None
                } else {
                    Some(from)
                }
            };
            for (ray, own) in crossed.rays.iter().enumerate() {
                closing[ray] = ask(ray as u32, own.start, &mut asked);
            }
            let mut from = 0;
            while from < asked.len() {
                let to = asked.len().min(from + RAYS);
                let turn: [Option<(u32, u32)>; RAYS] =
                    core::array::from_fn(|at| asked[from..to].get(at).copied());
                from = to;
                let turn = turn.iter().flatten();
                let mut places = [Vec3::default(); RAYS];
                let mut packets = [Rays::NONE; PACKETS];
                let count = turn.clone().count();
                for (at, &(ray, crossing)) in turn.clone().enumerate() {
                    let direction = crossed.rays[ray as usize].direction;
                    let distance = crossed.crossings[crossing as usize].distance;
                    let place = origin + direction * distance;
                    let away = eye - place;
                    let far = away.dot(away).sqrt();
                    let own = &mut packets[at / WIDTH];
                    own.direction.set(at % WIDTH, away * (1.0 / far));
                    own.distance[at % WIDTH] = far;
                    own.asked.set(at % WIDTH, true);
                    places[at] = place;
                }
                let packets = &mut packets[..count.div_ceil(WIDTH)];
                Beam::once(&self.wide, &places[..count]).seen(packets, 0.0, stack);
                for (at, &(ray, crossing)) in turn.enumerate() {
                    closing[ray as usize] = if packets[at / WIDTH].asked.test(at % WIDTH) {
                        ask(ray, crossing + 1, &mut asked)
                    } else {
                        Some(crossing)
                    };
                }
            }
        }
        let each = 1.0 / eyes.len() as f32;
        (0..rays)
            .map(|ray| {
                let direction = crossed.rays[ray].direction;
                let mut toward = Toward::default();
                for closing in closing.chunks_exact(rays) {
                    let Some(crossing) = closing[ray] else {
                        toward.open += each;
                        continue;
                    };
                    let crossing = &crossed.crossings[crossing as usize];
                    let t = (crossing.distance - looking.full) / (looking.reach - looking.full);
                    let t = t.clamp(0.0, 1.0);
                    toward.open += each * t * t * (3.0 - 2.0 * t);
                    toward.met += each;
                }
                if let Some(sky) = looking.sky
                    && direction.y > 0.0
                    && toward.met < 1.0
                    && !self
                        .bvh
                        .any(origin + direction * looking.reach, direction, sky)
                {
                    toward.sky = 1.0 - toward.met;
                }
                toward
            })
            .collect()
    }
}

/// The faces a point's rays cross, ray by ray.
#[derive(Clone, Default)]
struct Crossed {
    rays: Vec<Ray>,
    crossings: Vec<Crossing>,
}

/// One of its rays, and which of the crossings are its own.
#[derive(Clone)]
struct Ray {
    direction: Vec3,
    start: u32,
    end: u32,
}

impl Crossed {
    fn add(&mut self, direction: Vec3, crossings: &[Crossing]) {
        let start = self.crossings.len() as u32;
        self.crossings.extend_from_slice(crossings);
        let end = self.crossings.len() as u32;
        self.rays.push(Ray {
            direction,
            start,
            end,
        });
    }
}

/// The order a point's rays are gone through in search of its eyes: `0..count`, those one after another far apart.
fn spread(count: usize) -> impl Iterator<Item = usize> {
    (0..count).map(move |index| index * STRIDE % count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangle in the plane y = `height`, its normal up or down.
    fn level(low: [f32; 2], high: [f32; 2], height: f32, up: bool) -> [Face; 2] {
        let corner = |x: f32, z: f32| Vec3::new(x, height, z);
        let [a, b, c, d] = [
            corner(low[0], low[1]),
            corner(low[0], high[1]),
            corner(high[0], high[1]),
            corner(high[0], low[1]),
        ];
        [[a, b, c], [a, c, d]].map(|[a, b, c]| Face {
            corners: if up { [a, b, c] } else { [a, c, b] },
            skin: Skin::Solid,
            sides: Sides::Front,
        })
    }

    /// The upright rectangle from `from` to `to` (x and z), `low` to `high`; its normal to the left of the way.
    fn upright(from: [f32; 2], to: [f32; 2], low: f32, high: f32) -> [Face; 2] {
        let corner = |[x, z]: [f32; 2], y: f32| Vec3::new(x, y, z);
        let [a, b, c, d] = [
            corner(from, low),
            corner(to, low),
            corner(to, high),
            corner(from, high),
        ];
        [[a, b, c], [a, c, d]].map(|corners| Face {
            corners,
            skin: Skin::Solid,
            sides: Sides::Front,
        })
    }

    /// The sides of a box, facing out or in.
    fn around(low: [f32; 2], high: [f32; 2], under: f32, over: f32, out: bool) -> Vec<Face> {
        let mut corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
        let normal = |face: &Face| {
            let [a, b, c] = face.corners;
            (b - a).cross(c - a)
        };
        let first = upright(corners[0], corners[1], under, over);
        // The first side lies at the least z: out is towards less.
        if (normal(&first[0]).z < 0.0) != out {
            corners.reverse();
        }
        (0..4)
            .flat_map(|side| upright(corners[side], corners[(side + 1) % 4], under, over))
            .collect()
    }

    fn eyes_alone(this: &Views<'_>, origin: Vec3, directions: &[Vec3], skip: f32) -> Vec<Vec3> {
        spread(directions.len())
            .map(|at| directions[at])
            .filter_map(|direction| {
                let end = this.bvh.hidden_from(origin, direction, FAR, skip);
                (2..)
                    .map(|step| step as f32 * (0.5 * CELL))
                    .take_while(|&distance| distance < end)
                    .map(|distance| this.eyes.cell(origin + direction * distance))
                    .take_while(Option::is_some)
                    .zip(2..)
                    .find(|(cell, _)| {
                        let (block, bit) = this.eyes.block_of(cell.unwrap());
                        this.eyes.held[block] & bit != 0
                    })
                    .map(|(_, step)| origin + direction * (step as f32 * (0.5 * CELL)))
            })
            .take(EYES)
            .collect()
    }

    /// Whether an eye sees the place `at` of a face from its undrawn side.
    fn looks_through(this: &Views<'_>, crossing: &Crossing, at: Vec3, eye: Vec3) -> bool {
        this.through[crossing.face as usize] && !crossing.drawn_to(eye) && {
            let away = eye - at;
            let far = away.dot(away).sqrt();
            this.bvh.hidden_from(at, away * (1.0 / far), far, 0.0) >= far
        }
    }

    /// [`Views::look`] of one point, ray by ray with the scalar walks: what the rule says, plainly.
    fn alone(
        this: &Views<'_>,
        origin: Vec3,
        directions: &[Vec3],
        looking: &Looking,
    ) -> Option<Vec<Toward>> {
        // Whether the nearest face along one is looked through somewhere.
        let first = |&direction: &Vec3| {
            this.open
                .nearest_past(origin, direction, looking.reach, looking.skip)
                .is_some_and(|open| {
                    this.bvh
                        .nearest_past(origin, direction, open.distance, looking.skip)
                        .is_none()
                })
        };
        if !directions.iter().any(first) {
            return None;
        }
        let eyes = eyes_alone(this, origin, directions, looking.skip);
        if eyes.is_empty() {
            return None;
        }
        let met: Vec<Vec<Crossing>> = directions
            .iter()
            .map(|&direction| {
                let mut crossings = Vec::new();
                this.bvh
                    .crossings(origin, direction, looking.reach, &mut crossings);
                crossings.retain(|crossing| {
                    crossing.distance >= looking.skip || direction.dot(crossing.normal) < 0.0
                });
                crossings
            })
            .collect();
        let each = 1.0 / eyes.len() as f32;
        let toward = |(&direction, crossings): (&Vec3, &Vec<Crossing>)| {
            let mut toward = Toward::default();
            for &eye in &eyes {
                let closing = crossings.iter().find(|crossing| {
                    let at = origin + direction * crossing.distance;
                    !looks_through(this, crossing, at, eye)
                });
                let Some(crossing) = closing else {
                    toward.open += each;
                    continue;
                };
                let t = (crossing.distance - looking.full) / (looking.reach - looking.full);
                let t = t.clamp(0.0, 1.0);
                toward.open += each * t * t * (3.0 - 2.0 * t);
                toward.met += each;
            }
            if let Some(sky) = looking.sky
                && direction.y > 0.0
                && toward.met < 1.0
                && !this
                    .bvh
                    .any(origin + direction * looking.reach, direction, sky)
            {
                toward.sky = 1.0 - toward.met;
            }
            toward
        };
        Some(directions.iter().zip(&met).map(toward).collect())
    }

    /// [`Views::look`] of points that all look along the same directions.
    fn together(
        views: &Views<'_>,
        origins: &[Vec3],
        directions: &[Vec3],
        looking: &Looking,
    ) -> Vec<Option<Vec<Toward>>> {
        views
            .look(
                origins,
                &vec![false; origins.len()],
                None,
                directions.len(),
                |direction, packet| Rays {
                    direction: crate::beam::Eight::splat(directions[direction].array()),
                    asked: Lanes::from_array(core::array::from_fn(|lane| {
                        packet * WIDTH + lane < origins.len()
                    })),
                    ..Rays::NONE
                },
                looking,
                &mut Span::NONE.clone(),
                &mut Stack::new(),
            )
            .into_iter()
            .map(|sight| sight.map(|sight| sight.towards))
            .collect()
    }

    #[test]
    fn points_together_see_what_each_sees_alone() {
        // A room full of one-sided sheets at every angle, some drawn on both sides.
        let mut seed = 3u64;
        let mut random = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let mut faces = room();
        for sheet in 0..160 {
            let mut place =
                |size: f32| Vec3::new(random() - 0.5, random() - 0.5, random() - 0.5) * size;
            let middle = Vec3::new(4.0, 1.5, 4.0) + place(7.0);
            faces.push(Face {
                corners: [
                    middle + place(1.5),
                    middle + place(1.5),
                    middle + place(1.5),
                ],
                skin: Skin::Solid,
                sides: if sheet % 5 == 0 {
                    Sides::Both
                } else {
                    Sides::Front
                },
            });
        }
        let volume = Box3 {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(9.0, 5.0, 9.0),
        };
        let spawns: Vec<Vec3> = (0..64)
            .map(|at| Vec3::new((at % 8) as f32 + 0.5, 0.0, (at / 8) as f32 + 0.5))
            .collect();
        let eyes = Eyes::of(&faces, &[], &spawns, &volume);
        assert!(eyes.count() > 100, "{}", eyes.count());
        let bvh = Bvh::build(&faces, Vec::new());
        let views = Views::new(&faces, &bvh, &eyes, 1);
        assert!(views.count() > 20, "{}", views.count());
        let directions = crate::bake::directions(256);
        let mut seen = 0;
        for patch in 0..40 {
            let corner = Vec3::new(random(), random() * 0.3, random()) * 7.0;
            let origins: Vec<Vec3> = (0..1 + patch * 11 % 64)
                .map(|at| corner + Vec3::new((at % 8) as f32, 0.0, (at / 8) as f32) * 0.05)
                .collect();
            let looking = Looking {
                full: 1.0,
                reach: 2.0,
                skip: if patch % 3 == 0 { 0.2 } else { 0.0 },
                sky: (patch % 2 == 0).then_some(20.0),
            };
            let all = together(&views, &origins, &directions, &looking);
            for (&origin, together) in origins.iter().zip(all) {
                let alone = alone(&views, origin, &directions, &looking);
                seen += usize::from(alone.is_some());
                assert_eq!(together, alone);
            }
        }
        assert!(seen > 100, "{seen}");
    }

    fn look(faces: &[Face], at: Vec3, normal: Vec3) -> (f32, Option<f32>) {
        let volume = Box3 {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(9.0, 5.0, 9.0),
        };
        let eyes = Eyes::of(faces, &[], &[Vec3::new(1.5, 0.0, 1.5)], &volume);
        let bvh = Bvh::build(faces, Vec::new());
        let views = Views::new(faces, &bvh, &eyes, 1);
        let directions: Vec<Vec3> = crate::bake::directions(512)
            .into_iter()
            .filter(|direction| direction.dot(normal) > 0.02)
            .collect();
        let origin = at + normal * 0.002;
        let looking = Looking {
            full: 1.0,
            reach: 2.0,
            skip: 0.0,
            sky: None,
        };
        let count = directions.len() as f32;
        let plain = directions
            .iter()
            .filter(|&&direction| bvh.nearest(origin, direction, 1.0).is_none())
            .count() as f32
            / count;
        let seen = alone(&views, origin, &directions, &looking);
        assert_eq!(
            together(&views, &[origin], &directions, &looking),
            std::slice::from_ref(&seen)
        );
        (
            plain,
            seen.map(|towards| towards.iter().map(|toward| toward.open).sum::<f32>() / count),
        )
    }

    /// A room of one-sided faces, 8 x 8 m and 3 m high.
    fn room() -> Vec<Face> {
        let mut faces = around([0.0, 0.0], [8.0, 8.0], 0.0, 3.0, false);
        faces.extend(level([0.0, 0.0], [8.0, 8.0], 0.0, true));
        faces.extend(level([0.0, 0.0], [8.0, 8.0], 3.0, false));
        faces
    }

    #[test]
    fn what_an_eye_looks_through_closes_nothing() {
        // A pillar's top a centimetre under the ceiling: its drawn side is towards the ceiling, and no one sees it.
        let mut faces = room();
        faces.extend(level([3.0, 3.0], [5.0, 5.0], 2.99, true));
        let (plain, seen) = look(&faces, Vec3::new(4.0, 3.0, 4.0), Vec3::new(0.0, -1.0, 0.0));
        assert!(plain < 0.05, "{plain}");
        assert!(seen.unwrap() > 0.98, "{seen:?}");
    }

    #[test]
    fn a_rooms_walls_and_what_stands_in_it_keep_their_shade() {
        // The floor in the corner, and under a box a few centimetres over it.
        let mut faces = room();
        faces.extend(around([4.0, 4.0], [6.0, 6.0], 0.05, 1.0, true));
        faces.extend(level([4.0, 4.0], [6.0, 6.0], 0.05, false));
        faces.extend(level([4.0, 4.0], [6.0, 6.0], 1.0, true));
        let up = Vec3::new(0.0, 1.0, 0.0);
        for at in [[0.05, 0.05], [5.0, 5.0], [4.02, 5.0]] {
            let (plain, seen) = look(&faces, Vec3::new(at[0], 0.0, at[1]), up);
            assert!(plain < 0.8, "{at:?} {plain}");
            assert_eq!(seen, None, "{at:?}");
        }
    }

    #[test]
    fn no_eye_is_in_a_hollow_thing_of_a_cut_material() {
        // A drum on the floor, 0.9 m wide, its texture opaque there.
        let mut faces = room();
        let mut drum = around([3.0, 3.0], [3.9, 3.9], 0.0, 2.5, true);
        drum.extend(level([3.0, 3.0], [3.9, 3.9], 2.5, true));
        faces.extend(drum.into_iter().map(|face| Face {
            skin: Skin::Cutout {
                uv: [[0.5; 2]; 3],
                map: 0,
                reference: 128,
            },
            sides: Sides::Both,
            ..face
        }));
        let volume = Box3 {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(9.0, 5.0, 9.0),
        };
        let inside = |alpha: u8| {
            let maps = [AlphaMap::new(1, 1, vec![alpha]).unwrap()];
            let eyes = Eyes::of(&faces, &maps, &[Vec3::new(1.5, 0.0, 1.5)], &volume);
            let (block, bit) = eyes.block_of(eyes.cell(Vec3::new(3.45, 1.6, 3.45)).unwrap());
            assert!(eyes.count() > 0);
            eyes.held[block] & bit != 0
        };
        assert!(!inside(255));
        assert!(inside(0));
    }

    #[test]
    fn no_eye_is_where_no_player_fits() {
        // Over the room's ceiling: a void as high as a player with no floor, and one with a floor but too low.
        let under = |height: f32, floored: bool| {
            let mut faces = room();
            // A hole in the wall is not needed: the flood starts in the void.
            faces.extend(around([0.0, 0.0], [8.0, 8.0], 3.0, height, false));
            faces.extend(level([0.0, 0.0], [8.0, 8.0], height, true));
            if floored {
                faces.extend(level([0.0, 0.0], [8.0, 8.0], 3.1, true));
            }
            let volume = Box3 {
                min: Vec3::new(-1.0, -1.0, -1.0),
                max: Vec3::new(9.0, 8.0, 9.0),
            };
            Eyes::of(&faces, &[], &[Vec3::new(4.0, 3.55 - EYE, 4.0)], &volume).count()
        };
        assert_eq!(under(6.0, false), 0);
        assert_eq!(under(4.0, true), 0);
        assert!(under(6.0, true) > 0);
    }

    #[test]
    fn a_slab_wound_inside_out_is_its_far_inner_side() {
        // The game draws the slab's bottom through its top: open, and the floor under it stays closed.
        let mut faces = room();
        faces.extend(around([3.0, 3.0], [5.0, 5.0], 0.01, 0.06, false));
        faces.extend(level([3.0, 3.0], [5.0, 5.0], 0.01, true));
        faces.extend(level([3.0, 3.0], [5.0, 5.0], 0.06, false));
        let up = Vec3::new(0.0, 1.0, 0.0);
        let (plain, seen) = look(&faces, Vec3::new(4.0, 0.01, 4.0), up);
        assert!(plain < 0.05, "{plain}");
        assert!(seen.unwrap() > 0.9, "{seen:?}");
        let (plain, seen) = look(&faces, Vec3::new(4.0, 0.0, 4.0), up);
        assert!(
            plain < 0.05 && seen.is_none_or(|seen| seen < 0.05),
            "{plain} {seen:?}"
        );
    }
}
