//! Where a player's eye can be, and the places of the faces that are asked whether one looks through them (`look.rs`).
//!
//! The places are the cells a flood reaches from the spawn points, faces being its walls whichever side they are drawn
//! from, a player's height over a floor: not under a sheet of litter, nor in the void between a ceiling and its roof.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::bvh::{Face, Holes, Sides, Skin};
use crate::look::{Point, Way, seeking};
use crate::math::Vec3;
use crate::volume::Box3;

/// A cell's side, metres. A player's body is wider than two: the flood keeps a cell off every face to its sides.
pub const CELL: f32 = 0.25;
/// An eye's height over a spawn point, metres.
const EYE: f32 = 1.6;
/// The least height of an eye over the floor, metres: a crouched player's (`docs/notes/head-clearance.md`).
const CROUCHED: f32 = 1.06;
/// The farthest a floor is under an eye (a jump off a box), metres.
const FLOOR: f32 = 3.0;
/// The farthest a floor is under a place a player passes (a fall), metres: the flood does not go round the world's edge
/// to its underside.
const FALL: f32 = 8.0;
/// The cells of a box where a player's eye can be.
#[derive(Clone)]
pub struct Eyes {
    pub(crate) low: Vec3,
    pub(crate) cells: [usize; 3],
    /// How many cells away the nearest one with an eye is, the way a king goes, at most 255; 0: itself. x runs fastest,
    /// then y.
    pub(crate) away: Vec<u8>,
}

/// First index for which the predicate is false, or the end of the range.
fn boundary(mut range: std::ops::Range<usize>, before: impl Fn(usize) -> bool) -> usize {
    while !range.is_empty() {
        let middle = range.start + range.len() / 2;
        if before(middle) {
            range.start = middle + 1;
        } else {
            range.end = middle;
        }
    }
    range.start
}

impl Eyes {
    // Samples on a long triangle can run hundreds of metres past the box.
    // On each axis the coordinates along a row are monotone. Compare the very
    // same floating point positions as index(), also at a box boundary.
    fn row(&self, a: Vec3, edge: Vec3, steps: usize, count: usize) -> std::ops::Range<usize> {
        if count < 80 {
            return 0..count;
        }
        let mut range = 0..count;
        for axis in 0..3 {
            let from = a.array()[axis];
            let by = edge.array()[axis];
            let low = self.low.array()[axis];
            let n = self.cells[axis] as f32;
            let position = |j| (from + by * (j as f32 / steps as f32) - low) / CELL;
            let before = |x: f32| if by < 0.0 { x >= n } else { x < 0.0 };
            let after = |x: f32| if by < 0.0 { x < 0.0 } else { x >= n };
            let (first, last) = (position(range.start), position(range.end - 1));
            if before(last) || after(first) {
                return 0..0;
            }
            if before(first) {
                range.start = boundary(range.clone(), |j| before(position(j)));
            }
            if after(last) {
                range.end = boundary(range.clone(), |j| !after(position(j)));
            }
            if range.is_empty() {
                return 0..0;
            }
        }
        range
    }

    pub fn of(faces: &[Face], holes: &Holes, spawns: &[Vec3], volume: &Box3) -> Self {
        Self::with_threads(faces, holes, spawns, volume, 1)
    }

    /// Sample triangles independently. The four flags for a cell fit in one byte,
    /// so even four workers need only the space of four arrays of bool.
    pub fn with_threads(
        faces: &[Face],
        holes: &Holes,
        spawns: &[Vec3],
        volume: &Box3,
        threads: usize,
    ) -> Self {
        const WALL: u8 = 1;
        const FLOOR_FACE: u8 = 2;
        const CEILING: u8 = 4;
        const CUT: u8 = 8;
        let size = (volume.max - volume.min).array();
        let cells = size.map(|side| (side / CELL).ceil().max(1.0) as usize);
        let mut eyes = Self {
            low: volume.min,
            cells,
            away: Vec::new(),
        };
        let count = cells[0] * cells[1] * cells[2];
        let next = AtomicUsize::new(0);
        let draw = |_: usize| {
            let mut cells = vec![0u8; count];
            // Nearby faces usually touch the same cells. A few large triangles
            // can be more work than a whole group of small ones.
            let remaining = || faces.chunks(128).nth(next.fetch_add(1, Ordering::Relaxed));
            while let Some(group) = remaining() {
                for face in group {
                    let [a, b, c] = face.corners;
                    let (along, over) = (b - a, c - a);
                    let normal = along.cross(over);
                    let up = normal.y / normal.dot(normal).sqrt();
                    let floors = up > 0.5 || (up < -0.5 && face.sides == Sides::Both);
                    let mask =
                        WALL | (u8::from(floors) * FLOOR_FACE) | (u8::from(up < -0.5) * CEILING);
                    // Points of it nearer each other than half a cell.
                    let longest = [along, over, c - b]
                        .map(|edge| edge.dot(edge).sqrt())
                        .into_iter()
                        .fold(0.0, f32::max);
                    let steps = (longest / (0.4 * CELL)).ceil().max(1.0) as usize;
                    for i in 0..=steps {
                        let from = a + along * (i as f32 / steps as f32);
                        for j in eyes.row(from, over, steps, steps - i + 1) {
                            let at = from + over * (j as f32 / steps as f32);
                            let Some(index) = eyes.index(at) else {
                                continue;
                            };
                            if face.skin == Skin::Solid {
                                cells[index] |= mask;
                            } else if cells[index] & CUT == 0 {
                                let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                                if face.skin.stops(holes, u, v) >= 1.0 {
                                    cells[index] |= CUT;
                                }
                            }
                        }
                    }
                }
            }
            cells
        };
        let workers = threads.clamp(1, 4).min(faces.len().div_ceil(128).max(1));
        let mask = if workers == 1 {
            draw(0)
        } else {
            let mut masks = crate::threads::parallel(workers, workers, draw);
            let mut mask = masks.pop().unwrap();
            for other in masks {
                for (here, &there) in mask.iter_mut().zip(&other) {
                    *here |= there;
                }
            }
            mask
        };
        // Clear of faces to its sides. Leaves and wires, drawn in part, a player passes close by, but no eye is in them:
        // the inside of a hollow thing of such a material is no place for one.
        let [w, h, d] = cells;
        let at = |x: usize, y: usize, z: usize| (z * h + y) * w + x;
        let mut free = vec![false; count];
        for z in 1..d.saturating_sub(1) {
            for y in 0..h {
                for x in 1..w.saturating_sub(1) {
                    free[at(x, y, z)] = mask[at(x, y, z)] & CUT == 0
                        && (z - 1..=z + 1)
                            .all(|z| (x - 1..=x + 1).all(|x| mask[at(x, y, z)] & WALL == 0));
                }
            }
        }
        // How many cells over a floor each is, up to the highest fall. The floor of a room is none to what is over its
        // ceiling.
        let fall = (FALL / CELL) as u8;
        let mut over = vec![fall + 1; count];
        for index in 0..count {
            if mask[index] & FLOOR_FACE != 0 {
                over[index] = 0;
            } else if index / w % h > 0 && mask[index] & CEILING == 0 {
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

    /// Takes the cells there are, and finds how far each cell is from the nearest of them.
    fn hold(&mut self, can: &[bool]) {
        let [w, h, d] = self.cells;
        self.away = can
            .iter()
            .map(|&can| if can { 0 } else { u8::MAX })
            .collect();
        // Once from the first cell on and once from the last back, each from the neighbours already gone over: between the
        // two, every way a king takes.
        let mut own = vec![0u8; w];
        for (back, turn) in [false, true]
            .into_iter()
            .flat_map(|back| (0..h * d).map(move |turn| (back, turn)))
        {
            let row = if back { h * d - 1 - turn } else { turn };
            own.copy_from_slice(&self.away[row * w..][..w]);
            let step = if back { -1 } else { 1 };
            let [y, z] = [row % h, row / h];
            for [up, along] in [[-1, -1], [0, -1], [1, -1], [-1, 0]] {
                let [y, z] =
                    [(y, up), (z, along)].map(|(at, by)| at.wrapping_add_signed(step * by));
                if y >= h || z >= d {
                    continue;
                }
                let beside = &self.away[(z * h + y) * w..][..w];
                let mut least = |from: usize, to: usize| {
                    for (own, &beside) in own[to..].iter_mut().zip(&beside[from..]) {
                        *own = (*own).min(beside.saturating_add(1));
                    }
                };
                least(0, 0);
                least(0, 1);
                least(1, 0);
            }
            let mut before = u8::MAX;
            let mut next = |own: &mut u8| {
                *own = (*own).min(before.saturating_add(1));
                before = *own;
            };
            if back {
                own.iter_mut().rev().for_each(&mut next);
            } else {
                own.iter_mut().for_each(&mut next);
            }
            self.away[row * w..][..w].copy_from_slice(&own);
        }
    }

    /// How many cells there are.
    pub fn count(&self) -> usize {
        self.away.iter().filter(|&&away| away == 0).count()
    }

    /// A digest of which cells they are.
    pub fn digest(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.low.array().map(f32::to_bits), self.cells).hash(&mut hasher);
        self.away.hash(&mut hasher);
        hasher.finish()
    }

    /// No place at all: every face counts whole.
    pub fn nowhere() -> Self {
        Self {
            low: Vec3::default(),
            cells: [0; 3],
            away: Vec::new(),
        }
    }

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

    fn index_of(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * self.cells[1] + y) * self.cells[0] + x
    }

    fn index(&self, at: Vec3) -> Option<usize> {
        self.cell(at).map(|cell| self.index_of(cell))
    }

    /// Whether a ray from `at` can come to a place where an eye can be: [`Self::along`] looks from [`CELL`] out on, and
    /// no farther than the cells go. Twice that, for the rounding.
    pub fn near(&self, at: Vec3) -> bool {
        let at = (at - self.low).array();
        (0..3).all(|axis| {
            let size = self.cells[axis] as f32 * CELL;
            (-2.0 * CELL..=size + 2.0 * CELL).contains(&at[axis])
        })
    }

    /// How far along a ray the first place on it is, nearer than `end`, where an eye can be.
    pub fn along(&self, origin: Vec3, direction: Vec3, end: f32) -> Option<f32> {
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
            let away = i32::from(self.away[self.index_of(cell)]);
            if away == 0 {
                return Some(distance);
            }
            // On to where it leaves the cells without one around this one; the last place before that, for the rounding.
            let mut leaves = end;
            for axis in 0..3 {
                let cell = cell[axis] as i32;
                let side = if inverse[axis] > 0.0 {
                    cell + away
                } else {
                    cell - away + 1
                };
                let plane = low[axis] + side as f32 * CELL;
                leaves = leaves.min((plane - from[axis]) * inverse[axis]);
            }
            step = (step + 1).max((leaves * (2.0 / CELL)) as u32);
        }
    }
}

/// The spacing of the places on a face that are asked for an eye behind it, metres, and the rays each asks with.
const ASKED: f32 = 0.25;
const ASKING: usize = 32;

/// How a place of a face asks for an eye that looks through the face: along what leaves its undrawn side.
pub fn asking() -> Way {
    Way {
        directions: Vec::new(),
        over: 0.0,
        full: 0.0,
        reach: 0.0,
        eyes: seeking(&crate::bake::directions(2 * ASKING), &[]),
        bounces: 0,
        lamps: 0,
        contact: 0.0,
        about: Vec::new(),
    }
}

/// The places of a face that are asked, looking the way `way` ([`asking`]): none of one that is drawn on both sides, which
/// no eye looks through.
pub fn asked(face: &Face, way: u32) -> impl Iterator<Item = Point> + use<> {
    let [a, b, c] = face.corners;
    let normal = (b - a).cross(c - a);
    let length = |edge: Vec3| edge.dot(edge).sqrt();
    let twice = length(normal);
    let one_sided = face.sides != Sides::Both && twice > 0.0;
    // Rows along its longest edge, each of places in its middle, ASKED apart at most.
    let [from, to, top] = [[a, b, c], [b, c, a], [c, a, b]]
        .into_iter()
        .max_by(|x, y| length(x[1] - x[0]).total_cmp(&length(y[1] - y[0])))
        .expect("three");
    let base = length(to - from);
    let rows = if one_sided {
        (twice / base / ASKED).ceil().max(1.0)
    } else {
        0.0
    };
    (0..rows as usize).flat_map(move |row| {
        let up = (row as f32 + 0.5) / rows;
        let places = (base * (1.0 - up) / ASKED).ceil().max(1.0);
        (0..places as usize).map(move |place| {
            let at = from + (to - from) * ((place as f32 + 0.5) / places);
            Point {
                at: at + (top - at) * up,
                skip: 0.0,
                normal: Vec3::new(0.0, 0.0, 1.0),
                way,
                face: normal * (-1.0 / twice),
                model: 0,
            }
        })
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bvh::{Bvh, Cut, There};
    use crate::card::{Scene, tests::CARD};
    use crate::look::{MANY, Plain, View, about};
    use crate::paint::Gives;
    use crate::shine::Shine;
    use crate::texels::hemisphere;

    #[test]
    fn clipping_a_row_keeps_every_sample_inside_the_box() {
        let eyes = Eyes {
            low: Vec3::new(-120.2, 1.0, 0.125),
            cells: [851, 93, 699],
            away: Vec::new(),
        };
        let high = eyes.low + Vec3::new(851.0, 93.0, 699.0) * CELL;
        let mut state = 0x7d8f41a5u32;
        let mut coordinate = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state as i32 as f32) * (480.0 / i32::MAX as f32)
        };
        for i in 0..800 {
            let start = match i % 4 {
                0 => eyes.low,
                1 => high,
                2 => (eyes.low + high) * 0.5,
                _ => Vec3::new(coordinate(), coordinate() * 0.05, coordinate()),
            };
            let edge = match i % 5 {
                0 => Vec3::new(coordinate(), 0.0, 0.0),
                1 => Vec3::new(0.0, coordinate(), 0.0),
                2 => Vec3::new(0.0, 0.0, coordinate()),
                _ => Vec3::new(coordinate(), coordinate() * 0.08, coordinate()),
            };
            let steps = [1, 78, 79, 80, 81, 128, 599, 4096][i / 5 % 8];
            let count = steps + 1 - i % (steps + 1);
            let samples = |row: std::ops::Range<usize>| {
                row.filter_map(|j| {
                    eyes.index(start + edge * (j as f32 / steps as f32))
                        .map(|at| (j, at))
                })
                .collect::<Vec<_>>()
            };
            assert_eq!(
                samples(eyes.row(start, edge, steps, count)),
                samples(0..count)
            );
        }
    }

    #[test]
    fn parallel_sampling_keeps_the_same_reachable_cells() {
        let mut faces = Vec::new();
        for x in 0..16 {
            for z in 0..16 {
                let low = [x as f32, z as f32];
                let high = low.map(|x| x + 1.0);
                faces.extend(level(low, high, 0.0, true));
                if x < 8 {
                    faces.extend(level(low, high, 3.25, false));
                }
            }
        }
        faces.extend(around([5.0, 5.0], [8.0, 10.0], 0.0, 3.25, true));
        let volume = Box3 {
            min: Vec3::new(-1.0, -0.5, -1.0),
            max: Vec3::new(17.0, 5.0, 17.0),
        };
        let spawns = [Vec3::new(1.0, 0.0, 1.0)];
        let holes = Holes::default();
        let first = Eyes::of(&faces, &holes, &spawns, &volume);
        assert!(first.count() > 0);
        for threads in [2, 3, 4, 8] {
            let other = Eyes::with_threads(&faces, &holes, &spawns, &volume, threads);
            assert!(first.away == other.away);
        }
    }

    #[test]
    fn distance_to_the_nearest_eye_in_cells() {
        for cells in [[5, 7, 9], [1, 7, 3], [260, 1, 1]] {
            let [w, h, d] = cells;
            let coordinates = |i: usize| [i % w, i / w % h, i / w / h];
            let count = w * h * d;
            for places in [
                vec![],
                vec![0],
                vec![count - 1],
                vec![2, count / 3, count - 2],
                (0..count).collect(),
            ] {
                let mut eyes = Eyes {
                    cells,
                    ..Eyes::nowhere()
                };
                let can: Vec<_> = (0..count).map(|i| places.contains(&i)).collect();
                eyes.hold(&can);
                for (i, &away) in eyes.away.iter().enumerate() {
                    let distance = places
                        .iter()
                        .map(|&j| {
                            coordinates(i)
                                .into_iter()
                                .zip(coordinates(j))
                                .map(|(a, b)| a.abs_diff(b))
                                .max()
                                .unwrap()
                        })
                        .min()
                        .unwrap_or(usize::MAX);
                    assert_eq!(away as usize, distance.min(255), "{cells:?}, cell {i}");
                }
            }
        }
    }

    #[test]
    fn skipping_empty_cells_finds_the_same_first_eye_as_every_half_step() {
        let low = Vec3::new(-2189.3, -21.7, 2040.1);
        let mut eyes = Eyes {
            low,
            cells: [23, 17, 15],
            away: Vec::new(),
        };
        let can: Vec<_> = (0..eyes.cells.iter().product())
            .map(|i| i % 127 == 2)
            .collect();
        eyes.hold(&can);
        for i in 0..900 {
            let origin = low + Vec3::new((i % 23) as f32, (i % 17) as f32, (i % 15) as f32) * CELL;
            let d = Vec3::new(
                (i % 7) as f32 - 3.0,
                (i % 11) as f32 - 5.0,
                (i % 13) as f32 - 6.0,
            );
            if d.dot(d) == 0.0 {
                continue;
            }
            let direction = d * (1.0 / d.dot(d).sqrt());
            let end = (i % 80) as f32 * (0.5 * CELL);
            let expected = (2..)
                .map(|step| step as f32 * (0.5 * CELL))
                .take_while(|&distance| distance < end)
                .map_while(|distance| {
                    eyes.index(origin + direction * distance)
                        .map(|index| (distance, index))
                })
                .find_map(|(distance, index)| can[index].then_some(distance));
            assert_eq!(eyes.along(origin, direction, end), expected, "ray {i}");
        }
    }

    /// A rectangle in the plane y = `height`, its normal up or down.
    pub fn level(low: [f32; 2], high: [f32; 2], height: f32, up: bool) -> [Face; 2] {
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
    pub fn around(low: [f32; 2], high: [f32; 2], under: f32, over: f32, out: bool) -> Vec<Face> {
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

    /// What places of a face with `normal` see by the nearest faces, and for the eyes that see them, as a texel does.
    fn looks(
        faces: &[Face],
        [full, reach]: [f32; 2],
        places: &[Vec3],
        normal: Vec3,
    ) -> Vec<[View; 2]> {
        let volume = Box3 {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(9.0, 5.0, 9.0),
        };
        let eyes = Eyes::of(
            faces,
            &Holes::default(),
            &[Vec3::new(1.5, 0.0, 1.5)],
            &volume,
        );
        let directions = hemisphere(256);
        let way = |eyes: Vec<Vec3>| Way {
            directions: directions.clone(),
            over: 0.02,
            full,
            reach,
            eyes,
            bounces: 0,
            lamps: 0,
            contact: 0.0,
            about: about(),
        };
        let ways = [
            way(Vec::new()),
            way(seeking(&directions, &hemisphere(MANY))),
        ];
        let points: Vec<Point> = places
            .iter()
            .flat_map(|&at| {
                [0, 1].map(|way| Point {
                    at: at + normal * 0.002,
                    skip: 0.0,
                    normal,
                    way,
                    face: normal,
                    model: 0,
                })
            })
            .collect();
        let gives = vec![Gives::default(); faces.len()];
        let scene = Scene::new(
            &CARD,
            faces,
            &gives,
            &Holes::default(),
            &[],
            &eyes,
            &Shine::none(),
            &ways,
            1,
        )
        .unwrap();
        let plain = Plain {
            bvh: &Bvh::build(faces, Holes::default()),
            through: scene.through(),
            eyes: &eyes,
            gives: &gives,
            shine: &Shine::none(),
        };
        let views = scene.look(&points);
        for (point, view) in points.iter().zip(&views) {
            let says = plain.look(point, &ways[point.way as usize]);
            assert!((view.open - says.open).abs() < 0.01, "{view:?} {says:?}");
            assert_eq!(view.eyes, says.eyes);
        }
        views.chunks(2).map(|views| [views[0], views[1]]).collect()
    }

    /// The received share at `at` by the nearest faces, and by its eyes if it has any.
    fn look(faces: &[Face], at: Vec3, normal: Vec3) -> (f32, Option<f32>) {
        let [plain, seen] = looks(faces, [1.0, 2.0], &[at], normal)[0];
        (plain.open, (seen.eyes > 0).then_some(seen.open))
    }

    /// A room of one-sided faces, 8 x 8 m and 3 m high.
    pub fn room() -> Vec<Face> {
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
    fn what_few_eyes_see_is_seen_as_beside_it() {
        // The same ceiling over a screen with a slit. One is as wide as those between the boards of level_08's ceiling, 23 cm,
        // by the bake's own distances: 0.4 to 0.8 % of a place's directions lead to an eye, and its own 256 find one at some
        // places and none at those beside them. By the other, 4 cm, only 0.11 to 0.16 % do, and each of those eyes sees no
        // more than some centimetres of the ceiling: a few of them say 0.03 to 0.98 of a place that is 0.63 to 0.72 to all.
        for ([wide, height, first, step], distances) in [
            ([0.23, 2.5, 2.2, 0.02], [0.25, 1.0]),
            ([0.04, 2.7, 2.9, 0.01], [0.05, 0.2]),
        ] {
            let mut faces = room();
            faces.extend(level([1.0, 1.0], [7.0, 7.0], 2.99, true));
            for z in [[0.0, 4.0], [4.0 + wide, 8.0]] {
                let screen = level([0.0, z[0]], [8.0, z[1]], height, true);
                faces.extend(screen.map(|face| Face {
                    sides: Sides::Both,
                    ..face
                }));
            }
            let places: Vec<Vec3> = (0..24)
                .map(|at| Vec3::new(4.0, 3.0, first + step * at as f32))
                .collect();
            let views = looks(&faces, distances, &places, Vec3::new(0.0, -1.0, 0.0));
            for [plain, seen] in &views {
                assert!(plain.open < 0.05 && seen.open > 0.5, "{plain:?} {seen:?}");
            }
            for beside in views.windows(2) {
                let [one, next] = [beside[0][1].open, beside[1][1].open];
                assert!((one - next).abs() < 0.1, "{wide}: {one} {next}");
            }
        }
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
    fn no_ray_from_a_place_left_out_comes_to_an_eye() {
        // Every cell of the box holds one, far from the world's middle, where a place is known to a tenth of a millimetre.
        let low = Vec3::new(-2189.3, -21.7, 2040.1);
        let volume = Box3 {
            min: low,
            max: low + Vec3::new(3.0, 2.0, 2.5),
        };
        let mut eyes = Eyes::of(&[], &Holes::default(), &[], &volume);
        let count = eyes.cells.iter().product();
        eyes.hold(&vec![true; count]);
        let ways = asking().eyes;
        let [mut inside, mut outside] = [0; 2];
        for index in 0..40 * 36 * 38 {
            let step = [index % 40, index / 40 % 36, index / (40 * 36)].map(|at| at as f32);
            let at = low + Vec3::new(step[0], step[1], step[2]) * 0.11 - Vec3::new(0.7, 1.0, 0.8);
            let found = ways.iter().any(|&way| eyes.along(at, way, 40.0).is_some());
            assert!(eyes.near(at) || !found, "{at:?}");
            inside += usize::from(found);
            outside += usize::from(!eyes.near(at));
        }
        assert!(inside > 10_000 && outside > 10_000, "{inside} {outside}");
    }

    #[test]
    fn no_eye_is_in_a_hollow_thing_of_a_cut_material() {
        // A drum on the floor, 0.9 m wide, its texture opaque there.
        let mut faces = room();
        let mut drum = around([3.0, 3.0], [3.9, 3.9], 0.0, 2.5, true);
        drum.extend(level([3.0, 3.0], [3.9, 3.9], 2.5, true));
        faces.extend(drum.into_iter().map(|face| Face {
            skin: Skin::Cut {
                cut: 0,
                uv: [[0.5; 2]; 3],
                weights: [1.0; 3],
                number: 0,
            },
            sides: Sides::Both,
            ..face
        }));
        let volume = Box3 {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(9.0, 5.0, 9.0),
        };
        let inside = |stops: f32| {
            let there = There {
                from: 0.0,
                to: 1.0,
                stops,
            };
            let cut = Cut {
                layers: Vec::new(),
                there: vec![there],
            };
            let holes = Holes::new(Vec::new(), vec![cut]);
            let eyes = Eyes::of(&faces, &holes, &[Vec3::new(1.5, 0.0, 1.5)], &volume);
            assert!(eyes.count() > 0);
            eyes.away[eyes.index(Vec3::new(3.45, 1.6, 3.45)).unwrap()] == 0
        };
        assert!(!inside(1.0));
        assert!(inside(0.0));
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
            Eyes::of(
                &faces,
                &Holes::default(),
                &[Vec3::new(4.0, 3.55 - EYE, 4.0)],
                &volume,
            )
            .count()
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
