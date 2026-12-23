//! Bullet's rays as patch 472 (ray_cast) meets them: a ray at one object (rayTestSingle 0xA02D0) with its shape and
//! its callback, and the callback that is given a mesh's triangles (0xB8010). Everything stays in Bullet's frame
//! (z negated).

use core::ffi::c_void;
use core::marker::PhantomData;

use physics::pair_detector::{Axis, Vec3};
use physics::ray::{ConvexShape, RayFlags};

use super::closest_points::Float4;
use super::hook::{Handle, Thread};
use super::world::{floats, read};
use crate::raw;

super::convex_cast::handles! {
    /// The object a ray is tried at.
    RayObject(BtCollisionObject);
    /// Its shape, or a compound's child.
    RayShape(BtCollisionShape);
    /// What a ray's hits go to (a btCollisionWorld::RayResultCallback of any class: only the base's fields are read).
    RayHits(ClosestRayResultCallback);
    /// A ray's callback for the triangles of one mesh (a btTriangleRaycastCallback).
    TriangleRays(BtTriangleRaycastCallback);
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

impl RayShape<'_> {
    /// The shape as the ray's cast reads it (the classes' own localGetSupportingVertex and getAabb); None for one the
    /// physics crate does not know: a mesh, a compound, a hull, a cylinder that lies.
    pub fn convex(&self) -> Option<ConvexShape> {
        // SAFETY: the shape the game handed the call, alive while it runs. The types matched below are the
        // btConvexInternalShapes these fields belong to: +40h is a capsule's and a cylinder's alone.
        unsafe {
            let convex = self.raw().convex();
            let implicit = floats::<3>(convex.dimensions());
            let up = || Axis::from_index(read(convex.up_axis()) as i32);
            Some(match read(self.raw().shape_type()) {
                0 => ConvexShape::Box { implicit, margin: read(convex.margin()) },
                8 => ConvexShape::sphere(implicit[0], floats::<3>(convex.scaling())[0]),
                10 => ConvexShape::Capsule {
                    implicit,
                    scaling: floats(convex.scaling()),
                    margin: read(convex.margin()),
                    up: up()?,
                },
                13 if up()? == Axis::Y => ConvexShape::CylinderY { implicit, margin: read(convex.margin()) },
                _ => return None,
            })
        }
    }
}

impl RayHits<'_> {
    /// The closest hit so far: only one closer counts.
    pub fn closest(&self) -> f32 {
        // SAFETY: the callback the game handed the call, alive while it runs.
        unsafe { read(self.raw().fraction()) }
    }

    /// Hands a hit on (the callback's own addSingleResult), its normal in the world's space.
    pub fn add(&mut self, object: &RayObject<'_>, normal: Vec3, fraction: f32) {
        let mut result =
            LocalRayResult { object: object.raw().address(), shape_info: 0, normal: Float4::of(normal), fraction };
        // SAFETY: the callback the game handed the call; it reads and writes the result only until it returns.
        unsafe {
            raw::engine_add_ray_result(Some(self.raw()), (&raw mut result).cast::<c_void>(), 1);
        }
    }
}

/// A ray in a mesh's frame.
pub struct MeshRay {
    pub from: Vec3,
    pub to: Vec3,
    pub flags: RayFlags,
    /// Only a hit under it counts.
    pub hit_fraction: f32,
}

impl TriangleRays<'_> {
    pub fn ray(&self) -> MeshRay {
        let native = self.raw();
        // SAFETY: the callback the game called, alive while it runs.
        unsafe {
            MeshRay {
                from: floats(native.from()),
                to: floats(native.to()),
                flags: RayFlags(read(native.flags())),
                hit_fraction: read(native.hit_fraction()),
            }
        }
    }

    /// Reports a hit (the callback's own reportHit), and keeps its answer as the bound of the triangles to come.
    pub fn report(&mut self, normal: Vec3, fraction: f32, part: u32, index: u32) {
        let normal = Float4::of(normal);
        // SAFETY: the callback the game called; it copies the normal before it returns.
        unsafe {
            let bound = raw::engine_report_ray_triangle(Some(self.raw()), normal.0.as_ptr(), fraction, part, index);
            self.raw().hit_fraction().write(bound);
        }
    }
}
