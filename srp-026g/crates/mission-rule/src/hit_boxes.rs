//! Where a bullet and a blast meet the box of a thing that they hurt, and in how many points: the one reckoning of it.
//! Each game finds the hits in its own simulation and adds what this says to the rule's state
//! ([`State::add_hit`](crate::State::add_hit)).
//!
//! A bullet counts its damage once, on the step whose way enters the box from outside, as far as the ray got: a step
//! that begins inside counts nothing, so neither a ricochet off the body nor a way through it counts again. A blast
//! counts by the distance to the box's nearest point; whether it reaches there, past what stands between, is the
//! game's own trace to say. The game's damage is a share of a man's pool of health; a thing's points are those of
//! which a man has 100.
//!
//! Plain IEEE arithmetic ([`ragdoll::math`]): every game gets the same numbers, and the exe's arena links no libm.

use ragdoll::math::{sin_cos, sqrt};

use crate::blasts::MAN_POINTS;
use crate::command::SceneryRow;
use crate::scenery::HitBox;
use crate::tables::Tables;

/// How far under its point a box reaches.
const UNDER: f32 = 0.05;

/// The way that a bullet has gone in one step.
#[derive(Clone, Copy, Debug)]
pub struct BulletWay {
    pub origin: [f32; 3],
    /// Of length 1.
    pub direction: [f32; 3],
    /// As long as the step would be with nothing in it.
    pub length: f32,
    /// Where it struck something, if it did.
    pub struck: Option<[f32; 3]>,
}

impl BulletWay {
    /// How far it got: to what it struck, or its whole length.
    fn reached(&self) -> f32 {
        let to_struck = |hit: [f32; 3]| (0..3).map(|k| (hit[k] - self.origin[k]) * self.direction[k]).sum::<f32>();
        self.struck.map_or(self.length, |hit| to_struck(hit).min(self.length))
    }
}

/// The box of a thing that is hurt, where it stands.
#[derive(Clone, Copy, Debug)]
pub struct StandingBox {
    at: [f32; 3],
    sin: f32,
    cos: f32,
    hit_box: HitBox,
}

impl StandingBox {
    /// That of the scenery of `row`; none for a row that nothing hurts.
    pub fn of(tables: &Tables, row: SceneryRow) -> Option<StandingBox> {
        let (point, scenery) = tables.scenery(row)?;
        Some(StandingBox::at(point.position(), point.yaw(), scenery.kind.hit_box()?))
    }

    fn at(at: [f32; 3], yaw: f32, hit_box: HitBox) -> StandingBox {
        let (sin, cos) = sin_cos(yaw);
        StandingBox { at, sin, cos, hit_box }
    }

    /// The points that a bullet of `damage` does to the thing on `way`: one at the least where the way enters the box
    /// from outside, else none.
    pub fn bullet_points(&self, way: &BulletWay, damage: f32) -> u16 {
        if damage > 0.0 && self.is_entered(way.origin, way.direction, way.reached()) { points(damage).max(1) } else { 0 }
    }

    /// The box's point nearest to `centre` and the points that a blast from there does to the thing, if it reaches
    /// that point: by the game's own rule from `most` at the centre down to `least` at `radius`. None where it does
    /// none.
    pub fn blast_points(&self, centre: [f32; 3], (least, most): (f32, f32), radius: f32) -> Option<([f32; 3], u16)> {
        let near = self.nearest(centre);
        let off: [f32; 3] = core::array::from_fn(|k| near[k] - centre[k]);
        let distance = sqrt(off.iter().map(|one| one * one).sum());
        if !(radius > 0.0 && distance <= radius) {
            return None;
        }
        let points = points(least + (most - least) * (radius - distance) / radius);
        (points > 0).then_some((near, points))
    }

    /// A direction of the world in the box's own axes: across, up, along its heading.
    fn turned_in(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        [x * self.cos + z * self.sin, y, z * self.cos - x * self.sin]
    }

    fn turned_out(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        [x * self.cos - z * self.sin, y, x * self.sin + z * self.cos]
    }

    fn inward(&self, point: [f32; 3]) -> [f32; 3] {
        self.turned_in(core::array::from_fn(|k| point[k] - self.at[k]))
    }

    fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let HitBox { half_width, height, half_depth } = self.hit_box;
        ([-half_width, -UNDER, -half_depth], [half_width, height, half_depth])
    }

    /// Whether a way from `origin` along the unit `direction`, `length` long, begins outside the box and enters it.
    fn is_entered(&self, origin: [f32; 3], direction: [f32; 3], length: f32) -> bool {
        let (from, way) = (self.inward(origin), self.turned_in(direction));
        let (low, high) = self.bounds();
        let (mut enters, mut leaves) = (f32::NEG_INFINITY, f32::INFINITY);
        for k in 0..3 {
            if way[k] == 0.0 {
                if from[k] < low[k] || from[k] > high[k] {
                    return false;
                }
                continue;
            }
            let (one, other) = ((low[k] - from[k]) / way[k], (high[k] - from[k]) / way[k]);
            enters = enters.max(one.min(other));
            leaves = leaves.min(one.max(other));
        }
        enters > 0.0 && enters <= length && enters <= leaves
    }

    /// The box's point nearest to `point`.
    fn nearest(&self, point: [f32; 3]) -> [f32; 3] {
        let inward = self.inward(point);
        let (low, high) = self.bounds();
        let near = self.turned_out(core::array::from_fn(|k| inward[k].max(low[k]).min(high[k])));
        core::array::from_fn(|k| self.at[k] + near[k])
    }
}

/// The points of a damage that the game reckons as a share of a man's pool of health, to the nearest whole one.
fn points(damage: f32) -> u16 {
    (damage * MAN_POINTS + 0.5) as u16
}

#[cfg(test)]
mod tests;
