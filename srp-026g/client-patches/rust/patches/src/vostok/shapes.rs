//! The collision shapes of the game, as patches 471 (convex_cast) and 472 (ray_cast) read them, the object they belong
//! to and the world it is in. Every kind the game makes: a box, a sphere, an upright cylinder and a capsule (create_bt_primitive,
//! 0.10b's collision_shapes.cpp), a mesh of one part (create_btBvhTriangleMeshShape 0x7A6E0) and a compound of any of
//! those: a model's primitives with its mesh as the last child (the collision cook, 0x832E5..0x834B1), a body's hit
//! targets (0x71080), a joint's elements (0x70F40). The executable has no other but Bullet's own triangle and hull, which
//! never stand in the world. Everything stays in Bullet's frame (z negated).

use core::marker::PhantomData;

use physics::bounds::Bounds;
use physics::controller::WalkerBehaviour;
use physics::mesh_tree::MeshTree;
use physics::pair_detector::{Transform, Triangle, Vec3};
use physics::primitive;
use physics::ray::ConvexShape;

use super::closest_points::{Side, transform};
use super::hook::{Handle, Thread};
use super::making::{boxes_of, tree_of};
use super::step::GroundMaterial;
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

        // (not every kind is asked for it)
        #[allow(dead_code)]
        impl $name<'_> {
            pub(in crate::vostok) fn raw(&self) -> raw::$raw {
                self.native
            }
        }
    )*};
}

pub(super) use handles;

handles! {
    /// The object a ray or a sweep is tried at (a btCollisionObject).
    QueriedObject(BtCollisionObject);
    /// A shape: the object's, or the one that moves (a btCollisionShape).
    QueriedShape(BtCollisionShape);
    /// A place (a btTransform).
    Place(BtTransform);
    /// A point (a btVector3).
    QueriedPoint(BtVector3);
    /// Everything a ray or a sweep can meet (a btCollisionWorld).
    QueriedWorld(BtCollisionWorld);
}

impl QueriedPoint<'_> {
    pub fn read(&self) -> Vec3 {
        // SAFETY: a point the game handed the call, alive while it runs.
        unsafe { floats(self.native.parts()) }
    }

    /// Of one the game wants filled.
    pub fn write(&mut self, [x, y, z]: Vec3) {
        // SAFETY: as in `read`.
        unsafe { write_floats(self.native.parts(), [x, y, z, 0.0]) }
    }
}

impl Place<'_> {
    pub fn read(&self) -> Transform {
        // SAFETY: a transform the game handed the call, alive while it runs.
        unsafe { transform(self.native) }
    }
}

/// What a shape is. It lives as long as the call that was given it.
pub enum Shape<'a> {
    Primitive(Primitive<'a>),
    Mesh(Mesh<'a>),
    Compound(Compound<'a>),
}

/// A box, a sphere, an upright cylinder or a capsule.
#[derive(Clone, Copy)]
pub struct Primitive<'a> {
    native: raw::BtCollisionShape,
    _shape: PhantomData<&'a ()>,
}

/// The triangles of one mesh (a btBvhTriangleMeshShape).
#[derive(Clone, Copy)]
pub struct Mesh<'a> {
    native: raw::BtTriangleMeshShape,
    _shape: PhantomData<&'a ()>,
}

/// Shapes, each at a place of its own (a btCompoundShape).
#[derive(Clone, Copy)]
pub struct Compound<'a> {
    native: raw::BtCompoundShape,
    _shape: PhantomData<&'a ()>,
}

/// One of a compound's shapes.
#[derive(Clone, Copy)]
pub struct Child<'a> {
    /// Its place in the compound's array; a ray's callback may be told another ([`Child::reported_as`]).
    pub number: u32,
    /// Where it stands in the compound.
    pub place: Transform,
    native: raw::BtCollisionShape,
    _shape: PhantomData<&'a ()>,
}

/// Where on an object a hit is.
#[derive(Clone, Copy)]
pub struct Spot<'a> {
    /// The child it is on, of an object that is a compound.
    pub child: Option<Child<'a>>,
    /// The triangle, of a mesh.
    pub triangle: Option<u32>,
}

impl Spot<'_> {
    /// The number its object keeps the spot's face data under, and whether that is a child's: none for an object that is
    /// one primitive.
    pub fn number(&self) -> Option<(u32, bool)> {
        match *self {
            Spot { triangle: Some(number), .. } => Some((number, false)),
            Spot { child: Some(child), .. } => Some((child.number, true)),
            Spot { child: None, triangle: None } => None,
        }
    }
}

// BroadphaseNativeTypes
pub(super) const BOX: u32 = 0;
pub(super) const SPHERE: u32 = 8;
pub(super) const CAPSULE: u32 = 10;
pub(super) const CYLINDER: u32 = 13;
pub(super) const MESH: u32 = 21;
pub(super) const COMPOUND: u32 = 31;

impl<'a> Shape<'a> {
    /// # Safety
    /// `native` is a btCollisionShape that lives as long as `'a`.
    pub(super) unsafe fn of(native: raw::BtCollisionShape) -> Shape<'a> {
        // SAFETY: alive (this function's contract); its type says its class.
        unsafe {
            match read(native.shape_type()) {
                BOX | SPHERE | CAPSULE | CYLINDER => Shape::Primitive(Primitive { native, _shape: PhantomData }),
                MESH => Shape::Mesh(Mesh { native: native.mesh(), _shape: PhantomData }),
                COMPOUND => Shape::Compound(Compound { native: native.compound(), _shape: PhantomData }),
                other => panic!("shapes: the game makes no shape of type {other}"),
            }
        }
    }
}

impl QueriedShape<'_> {
    /// # Safety
    /// `native` is a shape alive while the call runs.
    pub(super) unsafe fn of(native: raw::BtCollisionShape) -> Self {
        QueriedShape { native, _call: PhantomData }
    }

    pub fn read(&self) -> Shape<'_> {
        // SAFETY: a shape the game handed the call, alive while it runs.
        unsafe { Shape::of(self.native) }
    }
}

impl Shape<'_> {
    /// The box around it where it stands (its getAabb).
    pub fn around(&self, place: &Transform) -> Bounds {
        match self {
            Shape::Primitive(shape) => {
                let (min, max) = shape.outline().aabb(place);
                Bounds { min, max }
            }
            Shape::Mesh(mesh) => mesh.around().of_what_stands_at(place, mesh.margin()),
            Shape::Compound(compound) => compound.around(place),
        }
    }

    /// What it has around it that counts as it.
    pub fn margin(&self) -> f32 {
        match self {
            Shape::Primitive(shape) => shape.side().margin,
            Shape::Mesh(mesh) => mesh.margin(),
            Shape::Compound(_) => 0.0,
        }
    }

    /// How many triangles its meshes have.
    pub fn triangles(&self) -> u32 {
        match self {
            Shape::Primitive(_) => 0,
            Shape::Mesh(mesh) => mesh.triangle_count(),
            Shape::Compound(compound) => {
compound.children().map(|child| child.shape().triangles()).sum()
            }
        }
    }
}

impl<'a> Child<'a> {
    pub fn shape(&self) -> Shape<'a> {
        // SAFETY: a compound's own shape, which lives as long as the compound (`Compound::child`).
        unsafe { Shape::of(self.native) }
    }

    /// The same child under the number its hits are reported with.
    pub fn reported_as(self, number: u32) -> Child<'a> {
        Child { number, ..self }
    }
}

impl Primitive<'_> {
    pub(super) fn raw(&self) -> raw::BtCollisionShape {
        self.native
    }

    /// Whether it is round every way it is met: a sphere or a capsule.
    pub fn is_ball(&self) -> bool {
        matches!(self.read().kind, primitive::Kind::Ball | primitive::Kind::Capsule)
    }

    /// As the closest points take it.
    pub fn side(&self) -> Side {
        let (shape, margin) = self.outline().solid();
        Side { shape, margin }
    }

    /// As its own localGetSupportingVertex and getAabb read it, for a ray and for the box around it.
    pub fn outline(&self) -> ConvexShape {
        self.read().outline()
    }

    /// Its numbers.
    pub fn read(&self) -> primitive::Primitive {
        // SAFETY: alive as long as this value (its `PhantomData`), and one of the four kinds (`Shape::of`), all of them
        // with these fields.
        unsafe {
            let convex = self.native.convex();
            let kind = match read(self.native.shape_type()) {
                BOX => primitive::Kind::Box,
                SPHERE => primitive::Kind::Ball,
                CAPSULE => primitive::Kind::Capsule,
                CYLINDER => primitive::Kind::Cylinder,
                other => unreachable!("shapes: a primitive of type {other}"),
            };
            primitive::Primitive {
                kind,
                scaling: floats(convex.scaling()),
                implicit: floats(convex.dimensions()),
                margin: read(convex.margin()),
            }
        }
    }
}

impl<'a> Mesh<'a> {
    /// # Safety
    /// `native` is a mesh of the game's that lives as long as `'a`, whole but maybe for its tree and its box.
    pub(super) unsafe fn of(native: raw::BtTriangleMeshShape) -> Mesh<'a> {
        Mesh { native, _shape: PhantomData }
    }

    pub fn margin(&self) -> f32 {
        // SAFETY: alive as long as this value.
        unsafe { read(self.native.margin()) }
    }

    /// The box around it in its own frame.
    pub fn around(&self) -> Bounds {
        // SAFETY: alive as long as this value, with its box from the moment it is made (`vostok::making`).
        unsafe { Bounds { min: floats(self.native.lowest()), max: floats(self.native.highest()) } }
    }

    fn tree(&self) -> &'a MeshTree {
        // SAFETY: the mesh and its tree, made whole before the shape is used and never changed after (0x7A831).
        unsafe { tree_of(self.native) }
    }

    /// Goes through the triangles on the way between two places, or on that of a box moved along it.
    pub fn walk(&self, way: (Vec3, Vec3), around: &Bounds, visit: impl FnMut(u32)) {
        self.tree().on_the_way(way, around, visit);
    }

    /// Goes through the triangles within a box in the mesh's frame.
    pub fn within(&self, within: &Bounds, visit: impl FnMut(u32)) {
        self.tree().within(within, visit);
    }

    /// Its one part (0x7A6E0 makes no more).
    fn part(&self) -> raw::BtIndexedMesh {
        // SAFETY: alive as long as this value, with the triangles it was made of.
        unsafe {
            let source = self.native.triangles().expect("shapes: a mesh with its triangles");
            assert!(read(source.part_count()) == 1);
            source.parts().expect("shapes: a mesh with its parts")
        }
    }

    pub fn triangle_count(&self) -> u32 {
        // SAFETY: as in `part`.
        unsafe { read(self.part().triangle_count()) }
    }

    /// A triangle's corners in the mesh's frame, scaled (0xA83E0).
    pub fn triangle(&self, triangle: u32) -> Triangle {
        // SAFETY: the mesh's own arrays, as 0x7A6E0 makes them (three u32 a triangle, three f32 a corner), each index
        // held against its array's count.
        unsafe {
            let source = self.native.triangles().expect("shapes: a mesh with its triangles");
            let part = self.part();
            assert!(triangle < read(part.triangle_count()));
            let scale = floats::<3>(source.scaling());
            let corners = part.indices().add(3 * triangle as usize).cast::<[u32; 3]>().read();
            Triangle(corners.map(|corner| {
                assert!(corner < read(part.vertex_count()));
                let at = floats::<3>(part.vertices().add(3 * corner as usize));
                [at[0] * scale[0], at[1] * scale[1], at[2] * scale[2]]
            }))
        }
    }
}

impl<'a> Compound<'a> {
    /// Goes through the children whose boxes meet what is asked for.
    pub fn walk(&self, meets: impl Fn(&Bounds) -> bool, mut visit: impl FnMut(Child<'a>)) {
        // SAFETY: a compound of the game's, which no query changes.
        unsafe { boxes_of(self.native) }.walk(meets, |number| visit(self.child(number)));
    }

    /// The box around it where it stands (`btCompoundShape::getAabb` 0x8A900); an empty one is a point.
    pub(super) fn around(&self, place: &Transform) -> Bounds {
        // SAFETY: alive as long as this value.
        let own = unsafe {
            match read(self.native.child_count()) {
                0 => Bounds::NONE,
                _ => Bounds { min: floats(self.native.lowest()), max: floats(self.native.highest()) },
            }
        };
        own.of_what_stands_at(place, 0.0)
    }

    /// All of them, in the order it was given them.
    pub fn children(&self) -> impl Iterator<Item = Child<'a>> {
        // SAFETY: alive as long as this value.
        let count = unsafe { read(self.native.child_count()) };
        (0..count).map(|number| self.child(number))
    }

    fn child(&self, number: u32) -> Child<'a> {
        // SAFETY: the compound's own array of children, `number` held against its count; a child's shape lives as long as
        // the compound.
        unsafe {
            assert!(number < read(self.native.child_count()));
            let child = self.native.children().expect("shapes: a compound with its children").at(number as usize);
            Child {
                number,
                place: transform(child.transform()),
                native: child.shape().expect("shapes: a child's shape"),
                _shape: PhantomData,
            }
        }
    }
}

/// btCollisionWorld::LocalShapeInfo.
#[repr(C)]
struct SpotInfo {
    /// Of a mesh, which has one: 0.
    part: u32,
    number: u32,
    /// Whether the number is a child's, not a triangle's.
    is_child: u32,
}

/// An object whose box a ray or a sweep of the world goes through (its entry, `vostok::contents`): its callback says
/// whether it is asked.
pub struct Candidate<'t> {
    proxy: raw::BtBroadphaseProxy,
    _call: PhantomData<&'t Thread>,
}

impl<'t> Candidate<'t> {
    /// # Safety
    /// `proxy` is one of the world's, alive while the call runs.
    pub(super) unsafe fn of(proxy: raw::BtBroadphaseProxy) -> Candidate<'t> {
        Candidate { proxy, _call: PhantomData }
    }

    pub(super) fn raw(&self) -> raw::BtBroadphaseProxy {
        self.proxy
    }

    /// Whether an asker of `group` that wants the groups of `mask` meets it, and it them (the needsCollision of most
    /// callbacks, 0x73D70).
    pub fn meets(&self, group: u16, mask: u16) -> bool {
        // SAFETY: a proxy of the world's, which is alive while the call runs.
        unsafe { read(self.proxy.group()) & mask != 0 && read(self.proxy.mask()) & group != 0 }
    }

    pub fn object(&self) -> QueriedObject<'t> {
        // SAFETY: a proxy of the world's; an object takes its proxy with it when it leaves the world.
        let native = unsafe { self.proxy.object() }.expect("shapes: a proxy of an object");
        QueriedObject { native, _call: PhantomData }
    }
}

impl<'t> QueriedWorld<'t> {
    /// # Safety
    /// `native` is a world alive while the call runs.
    pub(super) unsafe fn of(native: raw::BtCollisionWorld) -> QueriedWorld<'t> {
        QueriedWorld { native, _call: PhantomData }
    }
}

impl<'t> QueriedObject<'t> {
    /// # Safety
    /// `native` is an object in the world, alive while the call runs.
    pub(super) unsafe fn of(native: raw::BtCollisionObject) -> QueriedObject<'t> {
        QueriedObject { native, _call: PhantomData }
    }

    /// What it is made of.
    pub fn shape(&self) -> Shape<'t> {
        // SAFETY: the object is in the world, alive while the call runs; so is the shape it was given.
        unsafe { Shape::of(self.native.shape().expect("shapes: an object with its shape")) }
    }

    /// Where it stands.
    pub fn place(&self) -> Transform {
        // SAFETY: as in `shape`.
        unsafe { transform(self.native.transform()) }
    }

    /// A place on it that was met.
    pub fn met(&self, spot: &Spot<'t>) -> Met<'t> {
        Met { native: self.native, spot: *spot, _call: PhantomData }
    }

    /// Hands a hit on this object to its callback: `give` gets the addresses of the object and of the hit's
    /// LocalShapeInfo (0: none), good while it runs. The info names the triangle where there is one, and only else the
    /// child (0xA1071, 0xA2BF1). The object's shape is the child that was hit meanwhile, as the callbacks find it in the
    /// original (0xA2FC2, 0xA142A).
    pub(super) fn hit<R>(&mut self, spot: &Spot<'_>, give: impl FnOnce(u32, u32) -> R) -> R {
        let info = match *spot {
            Spot { triangle: Some(number), .. } => Some(SpotInfo { part: 0, number, is_child: 0 }),
            Spot { child: Some(child), .. } => Some(SpotInfo { part: u32::MAX, number: child.number, is_child: 1 }),
            Spot { child: None, triangle: None } => None,
        };
        let at = info.as_ref().map_or(0, |info| (&raw const *info) as u32);
        let Some(child) = spot.child else { return give(self.native.address(), at) };
        // SAFETY: the object the game handed the call, alive while it runs, and a shape of its own compound's.
        unsafe {
            let whole = self.native.shape();
            self.native.set_shape(Some(child.native));
            let answer = give(self.native.address(), at);
            self.native.set_shape(whole);
            answer
        }
    }
}

/// What a sweep met: an object, and where on it.
#[derive(Clone, Copy)]
pub struct Met<'t> {
    native: raw::BtCollisionObject,
    spot: Spot<'t>,
    _call: PhantomData<&'t Thread>,
}

impl<'t> Met<'t> {
    pub fn same_mesh(&self, other: &Self) -> bool {
        self.native == other.native
            && self.spot.triangle.is_some()
            && other.spot.triangle.is_some()
            && self.spot.child.map(|child| child.number) == other.spot.child.map(|child| child.number)
    }

    pub fn object(&self) -> QueriedObject<'t> {
        QueriedObject { native: self.native, _call: PhantomData }
    }

    pub fn spot(&self) -> &Spot<'t> {
        &self.spot
    }

    pub(super) fn number(&self) -> Option<(u32, bool)> {
        self.spot.number()
    }

    /// How a body may walk on it: by its slope where nothing says (0x84561..0x84582).
    pub fn walker(&self) -> WalkerBehaviour {
        let Some((number, of_child)) = self.number() else { return WalkerBehaviour::BySlope };
        // SAFETY: an object of the world's, alive while the call runs, and with it the game's object that made it; the
        // number is one of its own shape's.
        WalkerBehaviour::from_u8(unsafe {
            let made_by = self.native.user().expect("shapes: an object of the game's");
            raw::engine_walker_behaviour(Some(made_by), number, u32::from(of_child))
        })
    }

    /// Its material; of an object that is one primitive, its first part's.
    pub fn material(&self) -> Option<GroundMaterial> {
        let (number, of_child) = self.number().unwrap_or((0, true));
        // SAFETY: as in `walker`.
        unsafe {
            let made_by = self.native.user()?;
            Some(GroundMaterial::of(raw::engine_triangle_material(Some(made_by), number, u32::from(of_child))))
        }
    }
}
