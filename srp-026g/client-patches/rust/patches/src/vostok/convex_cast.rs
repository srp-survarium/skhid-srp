//! Bullet's convex casts as patch 471 (convex_cast) meets them: the callback that casts a sweep's shape at a mesh's
//! triangles (0xB8670), and the caster of two convex shapes (0xB9320) with its transforms and its result. Everything
//! stays in Bullet's frame (z negated).

use core::marker::PhantomData;

use physics::cast::Sweep;
use physics::pair_detector::{Transform, Triangle, Vec3};

use super::closest_points::{Float4, Side, transform};
use super::hook::{Handle, Thread};
use super::world::{floats, read, write_floats};
use crate::raw;

/// Handles of objects the hooked call was given, alive while it runs.
macro_rules! handles {
    ($($(#[$doc:meta])* $name:ident($raw:ident);)*) => {$(
        $(#[$doc])*
        pub struct $name<'t> {
            native: raw::$raw,
            _call: PhantomData<&'t Thread>,
        }

        impl<'t> Handle<'t> for $name<'t> {
            type Raw = raw::$raw;
            unsafe fn from_raw(_: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
                Some($name { native: native?, _call: PhantomData })
            }
        }

        impl $name<'_> {
            pub(in crate::vostok) fn raw(&self) -> raw::$raw {
                self.native
            }
        }
    )*};
}

pub(super) use handles;

handles! {
    /// A sweep's callback for the triangles of one mesh (a btTriangleConvexcastCallback).
    TriangleCast(BtTriangleConvexcastCallback);
    /// The triangle it is given: three corners of four floats.
    TriangleCorners(BtTriangleCorners);
    /// A caster of two convex shapes (a btContinuousConvexCollision).
    ConvexCast(BtContinuousConvexCollision);
    /// One end of a shape's way.
    CastPlace(BtTransform);
    /// What a cast answers (a btConvexCast::CastResult).
    CastResult(BtCastResult);
}

/// A sweep at the triangles of a mesh.
pub struct MeshSweep {
    pub side: Side,
    pub way: Sweep,
    /// The mesh's place.
    pub mesh: Transform,
    pub triangle_margin: f32,
    pub allowed_penetration: f32,
    /// The callback's own bound: it reports a hit under it.
    pub hit_fraction: f32,
    /// The sweep's closest hit so far: its result takes none past it.
    pub closest: f32,
}

impl TriangleCast<'_> {
    /// The sweep; None when its shape is not one the physics crate knows.
    pub fn sweep(&self) -> Option<MeshSweep> {
        let native = self.native;
        // SAFETY: the callback the game called, alive while it runs, with the shape it was made with. +E0h is the
        // field of the two classes named, whose result callback outlives them (objectQuerySingle's own argument).
        unsafe {
            let side = Side::of(native.convex_shape()?)?;
            let (from, to) = (transform(native.from()), transform(native.to()));
            let closest = match (read(native.vtable()), native.result_callback()) {
                (raw::image::MESH_BRIDGE_VTABLE | raw::image::CONCAVE_BRIDGE_VTABLE, Some(result)) => {
                    read(result.closest_fraction())
                }
                _ => 1.0,
            };
            Some(MeshSweep {
                side,
                way: Sweep::between(&from, &to),
                mesh: transform(native.triangle_to_world()),
                triangle_margin: read(native.triangle_margin()),
                allowed_penetration: read(native.allowed_penetration()),
                hit_fraction: read(native.hit_fraction()),
                closest,
            })
        }
    }

    /// Reports a hit (the callback's own reportHit).
    pub fn report(&mut self, normal: Vec3, point: Vec3, fraction: f32, part: u32, index: u32) {
        let (normal, point) = (Float4::of(normal), Float4::of(point));
        // SAFETY: the callback the game called; it copies the two vectors before it returns. Its answer is dropped,
        // as processTriangle drops it.
        unsafe {
            raw::engine_report_triangle_hit(Some(self.native), normal.0.as_ptr(), point.0.as_ptr(), fraction, part, index);
        }
    }
}

impl TriangleCorners<'_> {
    pub fn read(&self) -> Triangle {
        // SAFETY: the three corners the game handed the call, alive while it runs.
        let [ax, ay, az, _, bx, by, bz, _, cx, cy, cz] = unsafe { floats::<11>(self.native.corners()) };
        Triangle([[ax, ay, az], [bx, by, bz], [cx, cy, cz]])
    }
}

impl ConvexCast<'_> {
    /// The moving shape and the standing one; None when the physics crate does not know one of them, or the caster
    /// has a penetration solver of another class.
    pub fn sides(&self) -> Option<(Side, Side)> {
        // SAFETY: the caster the game called, alive while it runs, with the shapes and the solver it was made with.
        unsafe {
            let solver = self.native.penetration_solver()?;
            if read(solver.vtable()) != raw::image::EPA_SOLVER_VTABLE {
                return None;
            }
            Some((Side::of(self.native.shape_a()?)?, Side::of(self.native.shape_b()?)?))
        }
    }
}

impl CastPlace<'_> {
    pub fn read(&self) -> Transform {
        // SAFETY: a transform the game handed the call, alive while it runs.
        unsafe { transform(self.native) }
    }

    /// The way from here to `to`.
    pub fn sweep_to(&self, to: &CastPlace<'_>) -> Sweep {
        Sweep::between(&self.read(), &to.read())
    }
}

impl CastResult<'_> {
    /// How deep a touch may be; None for a result that wants the cast drawn (none in the game).
    pub fn allowed_penetration(&self) -> Option<f32> {
        // SAFETY: the result the game handed the call, alive while it runs.
        unsafe { (read(self.native.debug_drawer()) == 0).then(|| read(self.native.allowed_penetration())) }
    }

    /// The hit, as the caller reads it.
    pub fn leave(&mut self, fraction: f32, normal: Vec3, point: Vec3) {
        // SAFETY: the result's own fields, which its caller reads only after the call.
        unsafe {
            self.native.fraction().write(fraction);
            write_floats(self.native.normal(), Float4::of(normal).0);
            write_floats(self.native.hit_point(), Float4::of(point).0);
        }
    }
}
