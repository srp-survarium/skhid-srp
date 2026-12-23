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
use std::simd::cmp::SimdPartialOrd;
use std::simd::f32x8;

use crate::beam::{Beam, Lanes, Last, PACKETS, Rays, Stack, WIDTH, Wide, eight_wide};
use crate::bvh::{Bvh, Crossing, Face, Sides, Skin};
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
/// How far a ray looks for an eye, metres.
const FAR: f32 = 40.0;

/// The cells of a box where a player's eye can be.
pub struct Eyes {
    low: Vec3,
    cells: [usize; 3],
    can: Vec<bool>,
    /// For each block of [`BLOCK`] cells a side, how many blocks away the nearest one with such a cell is, the way a
    /// king goes; 0: itself.
    blocks: [usize; 3],
    away: Vec<u8>,
}

const BLOCK: usize = 4;

impl Eyes {
    pub fn of(faces: &[Face], spawns: &[Vec3], volume: &Box3) -> Self {
        let size = (volume.max - volume.min).array();
        let cells = size.map(|side| (side / CELL).ceil().max(1.0) as usize);
        let mut eyes = Self {
            low: volume.min,
            cells,
            can: Vec::new(),
            blocks: cells.map(|side| side.div_ceil(BLOCK)),
            away: Vec::new(),
        };
        let count = cells[0] * cells[1] * cells[2];
        let [mut wall, mut floor, mut ceiling] = [(); 3].map(|()| vec![false; count]);
        for face in faces.iter().filter(|face| face.skin == Skin::Solid) {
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
                    if let Some(index) = eyes.index(at) {
                        wall[index] = true;
                        floor[index] |= floors;
                        ceiling[index] |= up < -0.5;
                    }
                }
            }
        }
        // Clear of faces to its sides.
        let [w, h, d] = cells;
        let at = |x: usize, y: usize, z: usize| (z * h + y) * w + x;
        let mut free = vec![false; count];
        for z in 1..d.saturating_sub(1) {
            for y in 0..h {
                for x in 1..w.saturating_sub(1) {
                    free[at(x, y, z)] =
                        (z - 1..=z + 1).all(|z| (x - 1..=x + 1).all(|x| !wall[at(x, y, z)]));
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
        eyes.can = (0..count)
            .map(|index| {
                let height = f32::from(over[index]) * CELL;
                reached[index] && height > CROUCHED - CELL && height <= FLOOR
            })
            .collect();
        eyes.away = eyes.apart();
        eyes
    }

    /// `away` of the cells there are.
    fn apart(&self) -> Vec<u8> {
        let ([w, h, _], [bw, bh, bd]) = (self.cells, self.blocks);
        let mut away = vec![u8::MAX; bw * bh * bd];
        for (index, _) in self.can.iter().enumerate().filter(|&(_, &can)| can) {
            let [x, y, z] = [index % w, index / w % h, index / (w * h)].map(|k| k / BLOCK);
            away[(z * bh + y) * bw + x] = 0;
        }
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
        away
    }

    /// How many cells there are.
    pub fn count(&self) -> usize {
        self.can.iter().filter(|&&can| can).count()
    }

    /// A digest of which cells they are.
    pub fn digest(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.can.hash(&mut hasher);
        hasher.finish()
    }

    /// No place at all: every face counts whole.
    pub fn nowhere() -> Self {
        Self {
            low: Vec3::default(),
            cells: [0; 3],
            can: Vec::new(),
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
        // The place first: most have one near, or none at all, and only the way to it is asked for a face.
        let (at, distance) = self.along(origin, direction, FAR)?;
        // A face at the very place hides it too.
        let reach = distance.next_up();
        (!wide.hides(origin, direction, reach, skip, &mut None, stack)).then_some(at)
    }

    /// The first place on a ray, nearer than `end`, where an eye can be, and how far along it.
    #[inline(always)]
    fn along(&self, origin: Vec3, direction: Vec3, end: f32) -> Option<(Vec3, f32)> {
        // In half cells, so that a place is the same however it was come to.
        let mut step = 2u32;
        loop {
            let distance = step as f32 * (0.5 * CELL);
            if distance >= end {
                return None;
            }
            let at = origin + direction * distance;
            let cell = self.cell(at)?;
            if self.can[self.index_of(cell)] {
                return Some((at, distance));
            }
            let [x, y, z] = cell.map(|k| k / BLOCK);
            let away = self.away[(z * self.blocks[1] + y) * self.blocks[0] + x];
            // Along no axis does a ray pass more blocks than it is long; one half cell less, for the rounding.
            step += match away {
                0 | 1 => 1,
                away => (u32::from(away) - 1) * 2 * BLOCK as u32 - 1,
            };
        }
    }
}

/// The spacing of the places on a face that are asked for an eye behind it, metres, and the rays each asks with.
const ASKED: f32 = 0.25;
const ASKING: usize = 32;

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
    /// How near a face met from inside its model counts as one, metres.
    pub inside: f32,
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
    /// The share a face closes within reach, and that is met from inside.
    pub met: f32,
    pub inside: f32,
    /// The share that sees the sky; 0 when it was not asked for.
    pub sky: f32,
}

/// The most eyes a point is looked at for.
const EYES: usize = 16;
/// The step through a point's directions in search of them: a prime over how many there are takes each once, those one
/// after another far apart.
const STRIDE: usize = 7919;

impl<'a> Views<'a> {
    pub fn new(faces: &[Face], bvh: &'a Bvh, eyes: &'a Eyes, threads: usize) -> Self {
        let directions = crate::bake::directions(2 * ASKING);
        const RUN: usize = 4096;
        let wide = Wide::new(bvh);
        let through = crate::reuse::parallel(threads, faces.len().div_ceil(RUN), |run| {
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
                                        || eyes.seeing(&wide, at, direction, 0.0, &mut stack),
                                    )
                                    .is_some()
                                })
                        })
                    })
                })
                .collect::<Vec<bool>>()
        })
        .concat();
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

    /// Whether an eye sees the place `at` of a face from its undrawn side.
    #[inline(always)]
    fn looks_through(
        &self,
        crossing: &Crossing,
        at: Vec3,
        eye: Vec3,
        last: &mut Last,
        stack: &mut Stack,
    ) -> bool {
        self.through[crossing.face as usize] && !crossing.drawn_to(eye) && {
            let away = eye - at;
            let far = away.dot(away).sqrt();
            !self
                .wide
                .hides(at, away * (1.0 / far), far, 0.0, last, stack)
        }
    }

    /// Up to `most` of the eyes that see the point `origin` along `directions`, as spread over them as the directions are.
    pub fn eyes_of(&self, origin: Vec3, directions: &[Vec3], skip: f32, most: usize) -> Vec<Vec3> {
        let mut stack = Stack::new();
        eight_wide(
            #[inline(always)]
            || {
                (0..directions.len())
                    .map(|index| directions[index * STRIDE % directions.len()])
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
    /// for [`Beam::new`].
    ///
    /// The one way to look for the eyes: everything that bakes calls it.
    pub fn look(
        &self,
        origins: &[Vec3],
        over: Option<(Vec3, f32)>,
        count: usize,
        rays: impl Fn(usize, usize) -> Rays,
        looking: &Looking,
        stack: &mut Stack,
    ) -> Vec<Option<Vec<Toward>>> {
        eight_wide(
            #[inline(always)]
            || self.look_inlined(origins, over, count, rays, looking, stack),
        )
    }

    #[inline(always)]
    fn look_inlined(
        &self,
        origins: &[Vec3],
        over: Option<(Vec3, f32)>,
        count: usize,
        rays: impl Fn(usize, usize) -> Rays,
        looking: &Looking,
        stack: &mut Stack,
    ) -> Vec<Option<Vec<Toward>>> {
        let mut out: Vec<Option<Vec<Toward>>> = vec![None; origins.len()];
        let open = Beam::new(&self.open_wide, origins, looking.reach, over);
        if open.is_clear() {
            return out;
        }
        let all = Beam::new(&self.wide, origins, looking.reach, over);
        let used = origins.len().div_ceil(WIDTH);
        let mut packets = [Rays::NONE; PACKETS];
        let packets = &mut packets[..used];
        // The points whose nearest face along some direction is looked through somewhere.
        let mut first = [Lanes::splat(false); PACKETS];
        for direction in 0..count {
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
        let mut eyes: Vec<Vec<Vec3>> = vec![Vec::new(); origins.len()];
        let mut seen = [Lanes::splat(false); PACKETS];
        for (point, eyes) in eyes.iter_mut().enumerate() {
            let (packet, lane) = (point / WIDTH, point % WIDTH);
            if !first[packet].test(lane) {
                continue;
            }
            let directions: Vec<Vec3> = (0..count)
                .map(|direction| rays(direction, packet))
                .filter(|own| own.asked.test(lane))
                .map(|own| own.direction.get(lane))
                .collect();
            *eyes = self.eyes_of(origins[point], &directions, looking.skip, EYES);
            if !eyes.is_empty() {
                seen[packet].set(lane, true);
                out[point] = Some(Vec::with_capacity(directions.len()));
            }
        }
        if !seen.iter().any(|seen| seen.any()) {
            return out;
        }
        let mut crossings: Vec<Vec<Crossing>> = vec![Vec::new(); origins.len()];
        let mut last = [None; EYES];
        for direction in 0..count {
            for (packet, own) in packets.iter_mut().enumerate() {
                *own = rays(direction, packet);
                own.asked &= seen[packet];
            }
            crossings.iter_mut().for_each(Vec::clear);
            all.crossings(packets, looking.reach, stack, |ray, crossing| {
                crossings[ray].push(crossing);
            });
            for (point, toward) in out.iter_mut().enumerate() {
                let (packet, lane) = (point / WIDTH, point % WIDTH);
                if let Some(toward) = toward
                    && packets[packet].asked.test(lane)
                {
                    let ray = (origins[point], packets[packet].direction.get(lane));
                    let met = &mut crossings[point];
                    toward.push(self.toward(ray, met, &eyes[point], looking, &mut last, stack));
                }
            }
        }
        out
    }

    /// What a ray that crosses `crossings` within reach meets for `eyes`.
    #[inline(always)]
    fn toward(
        &self,
        (origin, direction): (Vec3, Vec3),
        crossings: &mut Vec<Crossing>,
        eyes: &[Vec3],
        looking: &Looking,
        last: &mut [Last; EYES],
        stack: &mut Stack,
    ) -> Toward {
        let back = |crossing: &Crossing| direction.dot(crossing.normal) > 0.0;
        crossings.retain(|crossing| {
            crossing.distance >= looking.skip || direction.dot(crossing.normal) < 0.0
        });
        crossings.sort_unstable_by(|a, b| a.distance.total_cmp(&b.distance));
        if crossings
            .windows(2)
            .any(|two| two[0].distance == two[1].distance && back(&two[0]) != back(&two[1]))
        {
            // Two sides at one place: the order of the tree says which counts.
            self.bvh
                .crossings(origin, direction, looking.reach, crossings);
            crossings.retain(|crossing| {
                crossing.distance >= looking.skip || direction.dot(crossing.normal) < 0.0
            });
        }
        let each = 1.0 / eyes.len() as f32;
        let mut toward = Toward::default();
        for (&eye, last) in eyes.iter().zip(last) {
            let closing = crossings.iter().find(|crossing| {
                let at = origin + direction * crossing.distance;
                !self.looks_through(crossing, at, eye, last, stack)
            });
            let Some(crossing) = closing else {
                toward.open += each;
                continue;
            };
            let t = (crossing.distance - looking.full) / (looking.reach - looking.full);
            let t = t.clamp(0.0, 1.0);
            toward.open += each * t * t * (3.0 - 2.0 * t);
            toward.met += each;
            if crossing.distance < looking.inside && back(crossing) {
                toward.inside += each;
            }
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
    }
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

    fn look(faces: &[Face], at: Vec3, normal: Vec3) -> (f32, Option<f32>) {
        let volume = Box3 {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(9.0, 5.0, 9.0),
        };
        let eyes = Eyes::of(faces, &[Vec3::new(1.5, 0.0, 1.5)], &volume);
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
            inside: 1.0,
            skip: 0.0,
            sky: None,
        };
        let count = directions.len() as f32;
        let plain = directions
            .iter()
            .filter(|&&direction| bvh.nearest(origin, direction, 1.0).is_none())
            .count() as f32
            / count;
        let seen = views.look(origin, &directions, &looking);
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
            Eyes::of(&faces, &[Vec3::new(4.0, 3.55 - EYE, 4.0)], &volume).count()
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
