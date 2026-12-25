//! Patch 620: bullets and grenades hurt a mission's things (docs/notes/client_patch.md). Which rows of the match's
//! scenery they are, and the box of each, the tables say (patch 600); what it has taken is the mission's rule's state
//! (`mission_rule::State::add_hit`), so every game counts the same hits, right after a rollback and for a game that comes
//! back. The game's own ray of each step of a bullet's way and its own blast find them.
//!
//! A bullet counts its damage once, on the step whose way enters the box from outside, as far as the ray got: a step
//! that begins inside counts nothing, so neither a ricochet off the body nor a way through it counts again. A blast
//! counts by the distance to the box's nearest point, if the game's own trace says it reaches there. A blow counts
//! nothing.
#![forbid(unsafe_code)]

use mission_rule::tables::Tables;
use mission_rule::{HitBox, MAN_POINTS, Place, SceneryRow, scenery_rows};

use crate::mission_rule::with_rule;
use crate::vostok::bullet::BulletRay;
use crate::vostok::explosion::Explosion;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::{Context, Flow, NoExit};

/// How far under its point a box reaches.
const UNDER: f32 = 0.05;

/// The box of a row where it stands.
#[derive(Clone, Copy)]
struct Body {
    at: [f32; 3],
    sin: f32,
    cos: f32,
    hit_box: HitBox,
}

impl Body {
    /// None for a row that nothing hurts.
    fn of(tables: &Tables, row: SceneryRow) -> Option<Body> {
        let (point, scenery) = tables.scenery(row)?;
        Some(Body::at(point.position(), point.yaw(), scenery.kind.hit_box()?))
    }

    fn at(at: [f32; 3], yaw: f32, hit_box: HitBox) -> Body {
        let (sin, cos) = ::ragdoll::math::sin_cos(yaw);
        Body { at, sin, cos, hit_box }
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

/// How far a ray got: to what it struck, or its whole length.
fn reached(origin: [f32; 3], direction: [f32; 3], length: f32, struck: Option<[f32; 3]>) -> f32 {
    let to_struck = |hit: [f32; 3]| (0..3).map(|k| (hit[k] - origin[k]) * direction[k]).sum::<f32>();
    struck.map_or(length, |hit| to_struck(hit).min(length))
}

/// The points of a damage that the game reckons as a share of a man's pool of health, to the nearest whole one.
fn points(damage: f32) -> u16 {
    (damage * MAN_POINTS + 0.5) as u16
}

/// A bullet's points, one at the least.
fn bullet_points(damage: f32) -> u16 {
    if damage > 0.0 { points(damage).max(1) } else { 0 }
}

/// A blast's points this far from its centre, by the game's own rule: from `most` at the centre down to `least` at
/// `radius`, nothing beyond it.
fn blast_points((least, most): (f32, f32), radius: f32, distance: f32) -> u16 {
    if !(radius > 0.0 && distance <= radius) {
        return 0;
    }
    points(least + (most - least) * (radius - distance) / radius)
}

/// A step of a bullet's way has just been traced.
pub fn on_ray(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(ray) = BulletRay::at(ctx) else { return Flow::Continue };
    if ray.melee().is_some() {
        return Flow::Continue;
    }
    let (origin, direction) = (ray.origin(), ray.direction());
    let length = reached(origin, direction, ray.length(), ray.struck());
    let by = ray.shooter_place().and_then(Place::new);
    // Bullets are moved on several threads: the rule's lock keeps their points apart, and whole numbers add the same in
    // every order.
    with_rule(ctx.thread(), |rule, tables| {
        for row in scenery_rows() {
            if Body::of(tables, row).is_some_and(|body| body.is_entered(origin, direction, length)) {
                rule.add_hit(tables, row, by, bullet_points(ray.damage()));
            }
        }
    });
    Flow::Continue
}

/// A blast is about to splash.
pub fn on_explode(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(blast) = Explosion::at(ctx) else { return Flow::Continue };
    let centre = blast.centre().coordinates();
    let by = blast.thrower_place().and_then(Place::new);
    with_rule(ctx.thread(), |rule, tables| {
        for row in scenery_rows() {
            let Some(body) = Body::of(tables, row) else { continue };
            let near = body.nearest(centre);
            let off: [f32; 3] = core::array::from_fn(|k| near[k] - centre[k]);
            let distance = ::ragdoll::math::sqrt(off.iter().map(|one| one * one).sum());
            let points = blast_points(blast.damage(), blast.radius().metres(), distance);
            if points > 0 && WorldPoint::parse(near).is_some_and(|near| blast.reaches(near)) {
                rule.add_hit(tables, row, by, points);
            }
        }
    });
    Flow::Continue
}

#[cfg(test)]
mod tests;
