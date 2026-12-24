//! Patch 497: what a blast does is Rust (docs/PLAN-RUST-ENGINE.md, part 2h): whom a grenade, a trap or the Sponge hurts, at
//! which bones, and how much. It breaks the lamps first, as they were hooked in.

#![forbid(unsafe_code)]

use engine_math::Vec3;
use game_core::blast::{Around, Ray};

use crate::lamps;
use crate::vostok::Context;
use crate::vostok::explosion::{Explosion, Near};
use crate::vostok::geometry::WorldPoint;
use crate::vostok::questions::RayHit;

pub fn on_explode(ctx: &mut Context<'_>) {
    let mut explosion = Explosion::at(ctx);
    lamps::explode(&explosion);
    let (blast, middle) = (explosion.blast(), explosion.middle());
    let (near, bones) = (explosion.near(), explosion.bones());
    blast.hurts(&mut explosion, middle, near, bones);
}

/// Whether something of a blast gets to a point, as it would to somebody's bone there.
pub fn reaches(explosion: &Explosion<'_>, point: WorldPoint) -> bool {
    let (middle, point) = (explosion.middle(), Vec3::from_array(point.coordinates()));
    point == middle || explosion.blast().left(explosion, middle, point, None) > 0.0
}

impl Around for Explosion<'_> {
    type Body = Near;
    type Met = RayHit;

    fn place(&self, body: Near) -> Vec3 {
        self.place(body)
    }

    fn pose(&mut self, body: Near) {
        Explosion::pose(self, body);
    }

    fn bone(&self, body: Near, bone: u32) -> Vec3 {
        self.bone(body, bone)
    }

    fn meets(&self, ray: &Ray) -> impl Iterator<Item = RayHit> {
        self.meets(ray)
    }

    fn is_of(&self, met: &RayHit, body: Near) -> bool {
        self.is_of(met, body)
    }

    fn normal(&self, met: &RayHit) -> Vec3 {
        Vec3::from_array(met.normal)
    }

    fn armour(&self, met: &RayHit) -> f32 {
        self.armour(met)
    }

    fn hurts(&mut self, body: Near, bone: u32, at: Vec3, damage: f32) {
        Explosion::hurts(self, body, bone, at, damage);
    }
}
