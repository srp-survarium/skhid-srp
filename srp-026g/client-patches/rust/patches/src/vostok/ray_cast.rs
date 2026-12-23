//! What a ray's hits go to, for patches 472 (ray_cast) and 473 (walk_step): any class of Bullet's RayResultCallback, or
//! a taker of our own. Everything stays in Bullet's frame (z negated).

use core::ffi::c_void;
use core::marker::PhantomData;

use physics::pair_detector::Vec3;
use physics::ray::RayFlags;

use super::closest_points::Float4;
use super::hook::{Handle, Thread};
use super::shapes::{Candidate, QueriedObject, Spot};
use super::world::read;
use crate::raw;

super::shapes::handles! {
    /// A ray's callback (a btCollisionWorld::RayResultCallback of any class: only the base's fields are read).
    RayHits(ClosestRayResultCallback);
}

/// btCollisionWorld::LocalRayResult.
#[repr(C, align(16))]
struct LocalRayResult {
    object: u32,
    /// A compound's callback writes its own here (0xA1089).
    shape_info: u32,
    normal: Float4,
    fraction: f32,
}

/// Who takes the hits of a ray at one object.
pub trait TakesRay {
    /// The closest hit so far: only one closer counts.
    fn closest(&self) -> f32;

    fn flags(&self) -> RayFlags;

    /// The number a hit on a compound's child is reported with.
    fn number_of(&self, child: u32) -> u32;

    /// A hit, its normal in the world's space. The answer is the bound of a mesh's triangles still to come.
    fn add(&mut self, object: &mut QueriedObject<'_>, spot: &Spot<'_>, normal: Vec3, fraction: f32) -> f32;
}

impl RayHits<'_> {
    /// Whether it asks for hits on an object (the callback's own needsCollision).
    pub fn wants(&self, found: &Candidate<'_>) -> bool {
        // SAFETY: the callback the game handed the call, and a proxy of the world's: it reads both.
        unsafe { raw::engine_ray_wants(Some(self.raw()), Some(found.raw())) != 0 }
    }
}

impl TakesRay for RayHits<'_> {
    fn closest(&self) -> f32 {
        // SAFETY: the callback the game handed the call, alive while it runs.
        unsafe { read(self.raw().fraction()) }
    }

    fn flags(&self) -> RayFlags {
        // SAFETY: as in `closest`.
        RayFlags(unsafe { read(self.raw().flags()) })
    }

    /// The child's own, or the callback's (its fourth method, 0x73550, the same in every class).
    fn number_of(&self, child: u32) -> u32 {
        // SAFETY: as in `closest`.
        match unsafe { read(self.raw().child_number()) } {
            u32::MAX => child,
            number => number,
        }
    }

    /// Hands it on (the callback's own addSingleResult).
    fn add(&mut self, object: &mut QueriedObject<'_>, spot: &Spot<'_>, normal: Vec3, fraction: f32) -> f32 {
        object.hit(spot, |object, shape_info| {
            let mut result = LocalRayResult { object, shape_info, normal: Float4::of(normal), fraction };
            // SAFETY: the callback the game handed the call; it reads and writes the result only until it returns.
            unsafe { raw::engine_add_ray_result(Some(self.raw()), (&raw mut result).cast::<c_void>(), 1) }
        })
    }
}
