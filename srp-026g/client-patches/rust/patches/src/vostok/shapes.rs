//! The collision shapes of the game, as patches 471 (convex_cast) and 472 (ray_cast) read them, the object they belong
//! to and the world it is in. Every kind the game makes: a box, a sphere, an upright cylinder and a capsule (create_bt_primitive,
//! 0.10b's collision_shapes.cpp), a mesh of one part (create_btBvhTriangleMeshShape 0x7A6E0) and a compound of any of
//! those: a model's primitives with its mesh as the last child (the collision cook, 0x832E5..0x834B1), a body's hit
//! targets (0x71080), a joint's elements (0x70F40). The executable has no other but Bullet's own triangle and hull, which
//! never stand in the world. Everything stays in Bullet's frame (z negated).

use core::marker::PhantomData;

use physics::pair_detector::{Axis, Transform, Triangle, Vec3};
use physics::ray::ConvexShape;
use physics::trees::{Bounds, Grid, MeshNode, MeshNodeKind, Node, NodeKind, walk, walk_mesh, walk_mesh_in};

use physics::controller::WalkerBehaviour;

use super::closest_points::{Side, transform};
use super::hook::{Handle, Thread};
use super::step::GroundMaterial;
use super::world::{floats, read};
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
pub struct Mesh<'a> {
    native: raw::BtTriangleMeshShape,
    _shape: PhantomData<&'a ()>,
}

/// Shapes, each at a place of its own (a btCompoundShape).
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
    /// The triangle, of a mesh: its part and its number.
    pub triangle: Option<(u32, u32)>,
}

impl Spot<'_> {
    /// The number its object keeps the spot's face data under, and whether that is a child's: none for an object that is
    /// one primitive.
    pub fn number(&self) -> Option<(u32, bool)> {
        match *self {
            Spot { triangle: Some((_, number)), .. } => Some((number, false)),
            Spot { child: Some(child), .. } => Some((child.number, true)),
            Spot { child: None, triangle: None } => None,
        }
    }
}

// BroadphaseNativeTypes
const BOX: u32 = 0;
const SPHERE: u32 = 8;
const CAPSULE: u32 = 10;
const CYLINDER: u32 = 13;
const MESH: u32 = 21;
const COMPOUND: u32 = 31;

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
    pub fn read(&self) -> Shape<'_> {
        // SAFETY: a shape the game handed the call, alive while it runs.
        unsafe { Shape::of(self.native) }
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
        // SAFETY: as in `side`.
        matches!(unsafe { read(self.native.shape_type()) }, SPHERE | CAPSULE)
    }

    /// As the closest points take it.
    pub fn side(&self) -> Side {
        // SAFETY: alive as long as this value (its `PhantomData`).
        unsafe { Side::of(self.native) }.expect("shapes: a primitive the closest points know")
    }

    /// As its own localGetSupportingVertex and getAabb read it, for a ray and for the box around it.
    pub fn outline(&self) -> ConvexShape {
        // SAFETY: as in `side`. The types matched are the btConvexInternalShapes these fields belong to: +40h is a
        // capsule's and a cylinder's alone.
        unsafe {
            let convex = self.native.convex();
            let (implicit, margin) = (floats::<3>(convex.dimensions()), read(convex.margin()));
            match read(self.native.shape_type()) {
                BOX => ConvexShape::Box { implicit, margin },
                SPHERE => ConvexShape::sphere(implicit[0], floats::<3>(convex.scaling())[0]),
                CAPSULE => {
                    let up = Axis::from_index(read(convex.up_axis()) as i32).expect("shapes: a capsule along an axis");
                    ConvexShape::Capsule { implicit, scaling: floats(convex.scaling()), margin, up }
                }
                CYLINDER => ConvexShape::CylinderY { implicit, margin },
                other => unreachable!("shapes: a primitive of type {other}"),
            }
        }
    }
}

impl Mesh<'_> {
    pub fn margin(&self) -> f32 {
        // SAFETY: alive as long as this value.
        unsafe { read(self.native.margin()) }
    }

    /// Goes through the triangles on the way between two places, or on that of a box moved along it.
    pub fn walk(&self, way: (Vec3, Vec3), around: &Bounds, visit: impl FnMut(u32, u32)) {
        let (grid, count) = self.tree();
        walk_mesh(&grid, way, around, count, |at| self.node(at), visit);
    }

    /// Goes through the triangles within a box in the mesh's frame.
    pub fn within(&self, within: &Bounds, visit: impl FnMut(u32, u32)) {
        let (grid, count) = self.tree();
        walk_mesh_in(&grid, within, count, |at| self.node(at), visit);
    }

    /// How its tree writes a corner, and how many nodes it has.
    fn tree(&self) -> (Grid, u32) {
        // SAFETY: the mesh and its tree, made whole before the shape is used and never changed after (0x7A831).
        unsafe {
            let tree = self.native.tree().expect("shapes: a mesh with its tree");
            let bounds = Bounds { min: floats(tree.lowest()), max: floats(tree.highest()) };
            (Grid { bounds, scale: floats(tree.scale()) }, read(tree.node_count()))
        }
    }

    fn node(&self, at: u32) -> MeshNode {
        // SAFETY: as in `tree`; `at` is held against the count of its nodes.
        unsafe {
            let tree = self.native.tree().expect("shapes: a mesh with its tree");
            assert!(at < read(tree.node_count()));
            let node = tree.nodes().expect("shapes: a tree with its nodes").at(at as usize);
            MeshNode {
                min: node.lowest().cast::<[u16; 3]>().read(),
                max: node.highest().cast::<[u16; 3]>().read(),
                kind: MeshNodeKind::from_number(read(node.number())),
            }
        }
    }

    /// A triangle's corners in the mesh's frame, scaled (0xA83E0).
    pub fn triangle(&self, part: u32, triangle: u32) -> Triangle {
        // SAFETY: the mesh's own arrays, as 0x7A6E0 makes them (three u32 a triangle, three f32 a corner), each index
        // held against its array's count.
        unsafe {
            let source = self.native.triangles().expect("shapes: a mesh with its triangles");
            assert!(part < read(source.part_count()));
            let part = source.parts().expect("shapes: a mesh with its parts").at(part as usize);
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

/// Goes through the leaves of a tree of boxes that meet what is asked for; `visit` gets what `held` reads of a leaf.
///
/// # Safety
/// The tree is alive, and nothing changes it before the walk ends.
unsafe fn walk_tree<L>(
    tree: raw::BtDbvt,
    held: impl Fn(raw::BtDbvtNode) -> L,
    meets: impl Fn(&Bounds) -> bool,
    visit: impl FnMut(L),
) {
    // SAFETY: the nodes reached from the root of a living tree (this function's contract).
    unsafe {
        let Some(root) = tree.root() else { return };
        let node = |at: raw::BtDbvtNode| {
            let volume = at.volume();
            Node {
                bounds: Bounds { min: floats(volume.lowest()), max: floats(volume.highest()) },
                parent: at.parent(),
                kind: match at.second() {
                    Some(second) => NodeKind::Inner { first: at.first().expect("shapes: a node's first child"), second },
                    None => NodeKind::Leaf(held(at)),
                },
            }
        };
        walk(root, node, meets, visit);
    }
}

impl<'a> Compound<'a> {
    /// Goes through the children whose boxes meet what is asked for.
    pub fn walk(&self, meets: impl Fn(&Bounds) -> bool, mut visit: impl FnMut(Child<'a>)) {
        // SAFETY: a compound's tree, made with it (0x8A2C1), and never changed by a query.
        unsafe {
            let tree = self.native.tree().expect("shapes: a compound with its tree");
            walk_tree(tree, |leaf| read(leaf.child()), meets, |number| visit(self.child(number)));
        }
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
    part: u32,
    number: u32,
    /// Whether the number is a child's, not a triangle's.
    is_child: u32,
}

/// An object whose box a ray or a sweep of the world goes through (its btBroadphaseProxy): its callback says whether
/// it is asked.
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

    /// Goes through the objects whose boxes meet what is asked for. The world's broadphase is a btAxisSweep3, which
    /// hands rays to the two trees it keeps beside its axes (0x94C70, 0xB4FE0): the tree of what moved lately, then
    /// that of what did not.
    pub fn walk(&self, meets: impl Fn(&Bounds) -> bool, mut visit: impl FnMut(&Candidate<'t>)) {
        // SAFETY: the world the game handed the call, alive while it runs, with the broadphase and the trees it was made
        // with; no query changes them.
        unsafe {
            let axes = self.native.broadphase().expect("shapes: a world with its broadphase");
            let trees = axes.trees().expect("shapes: a broadphase with its trees");
            for tree in [trees.lately_moved(), trees.settled()] {
                let held = |leaf: raw::BtDbvtNode| leaf.proxy().expect("shapes: a leaf of an object");
                walk_tree(tree, held, &meets, |proxy| visit(&Candidate { proxy, _call: PhantomData }));
            }
        }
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
            Spot { triangle: Some((part, number)), .. } => Some(SpotInfo { part, number, is_child: 0 }),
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
