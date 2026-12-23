//! Bullet's closest-point detector as patch 470 (closest_points) meets it at its start (0xD6CD0): the two shapes
//! and the settings it holds, its input's transforms, the fields it leaves, and the result it reports a contact to.
//! Everything stays in Bullet's frame (z negated).

use core::marker::PhantomData;

use physics::closest_points::{Contact, Left};
use physics::pair_detector::{Axis, ClosestPointInput, Detector, Margins, Penetration, Transform, Triangle, WorldShape};
use physics::penetration::Convex;

use super::hook::{Handle, Thread};
use super::world::{floats, read, write_floats};
use crate::raw;

/// The detector (a btGjkPairDetector of the caller's frame).
pub struct PairDetector<'t> {
    native: raw::BtGjkPairDetector,
    _call: PhantomData<&'t Thread>,
}

/// The call's input (a ClosestPointInput of the caller's frame).
pub struct DetectorInput<'t> {
    native: raw::BtClosestPointInput,
    _call: PhantomData<&'t Thread>,
}

/// What the detector reports to: a sweep's point collector, a pair's manifold, or one of Bullet's two helpers.
pub struct DetectorResult<'t> {
    native: raw::BtDetectorResult,
    _call: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for PairDetector<'t> {
    type Raw = raw::BtGjkPairDetector;
    unsafe fn from_raw(_: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
        Some(PairDetector { native: native?, _call: PhantomData })
    }
}

impl<'t> Handle<'t> for DetectorInput<'t> {
    type Raw = raw::BtClosestPointInput;
    unsafe fn from_raw(_: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
        Some(DetectorInput { native: native?, _call: PhantomData })
    }
}

impl<'t> Handle<'t> for DetectorResult<'t> {
    type Raw = raw::BtDetectorResult;
    unsafe fn from_raw(_: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
        Some(DetectorResult { native: native?, _call: PhantomData })
    }
}

/// A shape of the pair with its own margin.
pub struct Side {
    pub shape: WorldShape,
    pub margin: f32,
}

impl Side {
    pub fn convex(&self) -> Convex<'_, WorldShape> {
        Convex { shape: &self.shape, margin: self.margin }
    }

    /// A shape the crate knows (localGetSupportVertexWithoutMarginNonVirtual 0x8D680's cases, the margin
    /// localGetSupportVertexNonVirtual 0x8DD40's); None for the others.
    ///
    /// # Safety
    /// `shape` is a live btCollisionShape.
    pub(super) unsafe fn of(shape: raw::BtCollisionShape) -> Option<Side> {
        // SAFETY: a live shape (this function's contract). The types matched below are the
        // btConvexInternalShapes these fields belong to: +40h is a capsule's and a cylinder's alone, +50h a
        // triangle's.
        unsafe {
            let convex = shape.convex();
            let dimensions = floats::<3>(convex.dimensions());
            let scaling = floats::<3>(convex.scaling());
            let margin = read(convex.margin());
            let up = || Axis::from_index(read(convex.up_axis()) as i32);
            let (shape, margin) = match read(shape.shape_type()) {
                0 => (WorldShape::Box { half_extents: dimensions }, margin),
                1 => {
                    let [ax, ay, az, _, bx, by, bz, _, cx, cy, cz] = floats::<11>(convex.corners());
                    (WorldShape::Triangle(Triangle([[ax, ay, az], [bx, by, bz], [cx, cy, cz]])), margin)
                }
                8 => (WorldShape::Sphere, dimensions[0] * scaling[0]),
                10 => (WorldShape::capsule(dimensions, scaling, margin, up()?), margin),
                13 => (WorldShape::cylinder(dimensions, up()?), margin),
                _ => return None,
            };
            Some(Side { shape, margin })
        }
    }
}

/// What a call asks: the two shapes and the detector's settings.
pub struct Query {
    pub a: Side,
    pub b: Side,
    pub detector: Detector,
}

impl PairDetector<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::BtGjkPairDetector {
        self.native
    }

    /// The call's question; None when it is not one the physics crate answers.
    pub fn query(&self) -> Option<Query> {
        // SAFETY: the detector the game called, alive while it runs, with the shapes and the solver it was made with.
        unsafe {
            let penetration = match self.native.penetration_solver() {
                None => Penetration::NoSolver,
                Some(solver) if read(solver.vtable()) == raw::image::EPA_SOLVER_VTABLE => {
                    Penetration::Solver { catch_degeneracies: read(self.native.catch_degeneracies()) != 0 }
                }
                Some(_) => return None,
            };
            let margins = if read(self.native.ignore_margin()) != 0 {
                Margins::Ignored
            } else {
                Margins::Applied { a: read(self.native.margin_a()), b: read(self.native.margin_b()) }
            };
            Some(Query {
                a: Side::of(self.native.shape_a()?)?,
                b: Side::of(self.native.shape_b()?)?,
                detector: Detector { margins, penetration },
            })
        }
    }

    /// The fields the call leaves in the detector.
    pub fn leave(&mut self, left: &Left) {
        let [x, y, z] = left.separating_axis;
        // SAFETY: the detector's own fields, which its caller reads only after the call.
        unsafe {
            write_floats(self.native.separating_axis(), [x, y, z, 0.0]);
            self.native.separating_distance().write(left.separating_distance);
            self.native.last_used_method().write(left.method.code() as u32);
            self.native.iterations().write(left.iterations);
            self.native.degenerate_simplex().write(left.degenerate.code() as u32);
        }
    }
}

impl DetectorInput<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::BtClosestPointInput {
        self.native
    }

    pub fn read(&self) -> ClosestPointInput {
        // SAFETY: the input the game handed the call, alive while it runs, and the two transforms inside it.
        unsafe {
            ClosestPointInput {
                transform_a: transform(self.native.transform_a()),
                transform_b: transform(self.native.transform_b()),
                maximum_distance_squared: read(self.native.maximum_distance_squared()),
            }
        }
    }
}

/// A btTransform's bytes.
///
/// # Safety
/// `native` is a live btTransform.
pub(super) unsafe fn transform(native: raw::BtTransform) -> Transform {
    // SAFETY: the 16 f32 of a live transform (three basis rows of four, the origin).
    let m = unsafe { floats::<16>(native.basis()) };
    let row = |r: usize| [m[4 * r], m[4 * r + 1], m[4 * r + 2]];
    Transform { basis: [row(0), row(1), row(2)], origin: row(3) }
}

/// Bullet's vectors are 16-byte aligned.
#[repr(C, align(16))]
pub(super) struct Float4(pub [f32; 4]);

impl Float4 {
    pub fn of([x, y, z]: [f32; 3]) -> Float4 {
        Float4([x, y, z, 0.0])
    }
}

impl DetectorResult<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::BtDetectorResult {
        self.native
    }

    /// Reports the contact (the result's own addContactPoint).
    pub fn add(&mut self, contact: &Contact) {
        let (normal, point) = (Float4::of(contact.normal_on_b), Float4::of(contact.point_on_b));
        // SAFETY: the result the game handed the call; it copies the two vectors before it returns.
        unsafe { raw::engine_add_contact_point(Some(self.native), normal.0.as_ptr(), point.0.as_ptr(), contact.distance) }
    }
}
