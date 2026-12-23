//! What a sweep's hits go to, for patch 471 (convex_cast): any class of Bullet's ConvexResultCallback. Everything stays
//! in Bullet's frame (z negated).

use core::ffi::c_void;
use core::marker::PhantomData;

use physics::pair_detector::Vec3;

use super::closest_points::Float4;
use super::hook::{Handle, Thread};
use super::shapes::{Candidate, QueriedObject, Spot};
use super::world::read;
use crate::raw;

super::shapes::handles! {
    /// A sweep's callback (a btCollisionWorld::ConvexResultCallback of any class: only the base's field is read).
    SweepHits(BtConvexResultCallback);
}

/// btCollisionWorld::LocalConvexResult.
#[repr(C, align(16))]
struct LocalConvexResult {
    object: u32,
    shape_info: u32,
    normal: Float4,
    point: Float4,
    fraction: f32,
}

impl SweepHits<'_> {
    /// The closest hit so far: only one closer counts.
    pub fn closest(&self) -> f32 {
        // SAFETY: the callback the game handed the call, alive while it runs.
        unsafe { read(self.raw().closest_fraction()) }
    }

    /// Whether it asks for hits on an object (the callback's own needsCollision).
    pub fn wants(&self, found: &Candidate<'_>) -> bool {
        // SAFETY: the callback the game handed the call, and a proxy of the world's: it reads both.
        unsafe { raw::engine_sweep_wants(Some(self.raw()), Some(found.raw())) != 0 }
    }

    /// Hands a hit on (the callback's own addSingleResult), its normal and its point in the world's space.
    pub fn add(&mut self, object: &mut QueriedObject<'_>, spot: &Spot<'_>, normal: Vec3, point: Vec3, fraction: f32) {
        object.hit(spot, |object, shape_info| {
            let (normal, point) = (Float4::of(normal), Float4::of(point));
            let mut result = LocalConvexResult { object, shape_info, normal, point, fraction };
            // SAFETY: the callback the game handed the call; it reads and writes the result only until it returns. Its
            // answer is dropped, as objectQuerySingle and processTriangle drop it.
            unsafe { raw::engine_add_sweep_result(Some(self.raw()), (&raw mut result).cast::<c_void>(), 1) };
        });
    }
}
