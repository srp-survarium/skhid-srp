//! Shapes as the game's constructors, `setLocalScaling`s and destructors make, change and end them, for patch 477
//! (world_things): the game's objects with the numbers its own code reads, and at +40h of a compound and of a mesh what
//! only we read: a compound's children with the tree of their boxes, and a mesh's tree of its triangles.

use alloc::boxed::Box;
use alloc::vec::Vec;

use physics::bounds::Bounds;
use physics::compound::Children;
use physics::mesh_tree::MeshTree;
use physics::motion::IDENTITY;
use physics::pair_detector::Vec3;
use physics::primitive::{Kind, Primitive, compound_inertia};

use super::closest_points::transform;
use super::context::{Context, Reg};
use super::shapes::{BOX, CAPSULE, COMPOUND, CYLINDER, MESH, Mesh, QueriedShape, Shape};
use super::world::{floats, read, write_floats};
use crate::raw::{self, site};

/// What a shape's constructor finds: no memory of its own yet, only the game's.
///
/// # Safety
/// `at` is the start of `N` bytes the game made for the object, which nobody reads yet.
unsafe fn clean<const N: usize>(at: u32) {
    // SAFETY: this function's contract.
    unsafe { (at as usize as *mut [u8; N]).write([0; N]) }
}

fn of_kind(kind: Kind) -> (u32, u32) {
    match kind {
        Kind::Box => (raw::image::BOX_METHODS, BOX),
        Kind::Ball => unreachable!("making: a ball's constructor is the game's"),
        Kind::Cylinder => (raw::image::CYLINDER_METHODS, CYLINDER),
        Kind::Capsule => (raw::image::CAPSULE_METHODS, CAPSULE),
    }
}

/// # Safety
/// `native` is memory the game made for a primitive that nobody reads yet.
pub(super) unsafe fn make(native: raw::BtConvexShape, made: &Primitive) {
    let (methods, kind) = of_kind(made.kind);
    // SAFETY: this function's contract.
    unsafe {
        clean::<{ size_of::<raw::BtConvexShapeStorage>() }>(native.address());
        let shape = native.shape();
        shape.vtable().write(methods);
        shape.shape_type().write(kind);
        native.up_axis().write(u32::from(kind != BOX));
        write(native, made);
    }
}

/// The numbers of a primitive the game has.
///
/// # Safety
/// `native` is a primitive of the kind of `made`, which nobody reads while it changes.
unsafe fn write(native: raw::BtConvexShape, made: &Primitive) {
    // SAFETY: this function's contract.
    unsafe {
        write_floats(native.scaling(), wide(made.scaling));
        write_floats(native.dimensions(), wide(made.implicit));
        native.margin().write(made.margin);
    }
}

fn wide([x, y, z]: Vec3) -> [f32; 4] {
    [x, y, z, 0.0]
}

pub fn make_box(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor's start EAX is its memory and EDI its halves.
    unsafe {
        let native = site::physics_make_box::shape(ctx).expect("making: a box's memory");
        let half = site::physics_make_box::half(ctx).expect("making: a box's halves");
        make(native, &Primitive::new_box(floats(half.parts())));
    }
}

pub fn make_cylinder(ctx: &mut Context<'_>) {
    // SAFETY: as in `make_box`.
    unsafe {
        let native = site::physics_make_cylinder::cylinder(ctx).expect("making: a cylinder's memory");
        let half = site::physics_make_cylinder::half(ctx).expect("making: a cylinder's halves");
        make(native, &Primitive::cylinder(floats(half.parts())));
    }
}

pub fn make_capsule(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor's start EAX is its memory, its radius the argument on the stack and its height in XMM2.
    unsafe {
        let native = site::physics_make_capsule::capsule(ctx).expect("making: a capsule's memory");
        let arguments = site::physics_make_capsule::arguments(ctx).expect("making: a capsule's arguments");
        make(native, &Primitive::capsule(read(arguments.radius()), ctx.xmm_f32(2)));
    }
}

/// What a compound has of ours, at its +40h.
#[derive(Default)]
struct Parts {
    boxes: Children,
    /// What the game reads, by the address and the count its compound has.
    children: Vec<Child>,
}

#[repr(C, align(16))]
struct Child(raw::BtCompoundChildStorage);

/// A compound the game changes or ends.
struct Compound {
    native: raw::BtCompoundShape,
}

impl Compound {
    /// # Safety
    /// `native` is a compound that `make_compound` made and `end_compound` has not ended, and nobody else reads or
    /// changes it while this lives.
    unsafe fn of(native: raw::BtCompoundShape) -> Compound {
        Compound { native }
    }

    fn parts(&mut self) -> &mut Parts {
        // SAFETY: made with the compound, and the compound's until it ends (`of`).
        unsafe { &mut *(read(self.native.ours()) as usize as *mut Parts) }
    }

    /// Tells the game where its children are now.
    fn show(&mut self) {
        let parts = self.parts();
        let (count, room) = (parts.children.len() as u32, parts.children.capacity() as u32);
        let first = parts.children.first_mut().map(|child| child.0.handle());
        // SAFETY: the compound's own fields (`of`).
        unsafe {
            self.native.child_count().write(count);
            self.native.child_room().write(room);
            self.native.set_children(first);
        }
    }

    /// Makes its own box the one around its children.
    fn fit(&mut self) {
        let around = self.parts().boxes.around().unwrap_or(Bounds { min: [1e18; 3], max: [-1e18; 3] });
        // SAFETY: as in `show`.
        unsafe {
            write_floats(self.native.lowest(), wide(around.min));
            write_floats(self.native.highest(), wide(around.max));
        }
    }

    /// The box around a child where it stands.
    fn around(&mut self, child: u32) -> Bounds {
        let child = self.parts().children[child as usize].0.handle();
        // SAFETY: a child of the compound's (`of`); its shape lives as long as the compound.
        unsafe { Shape::of(child.shape().expect("making: a child's shape")).around(&transform(child.transform())) }
    }

    fn add(&mut self, place: raw::BtTransform, shape: raw::BtCollisionShape) {
        let mut child = Child(raw::BtCompoundChildStorage::zeroed());
        let native = child.0.handle();
        // SAFETY: a place and a shape the game hands over, alive while the call runs; the shape as long as the compound.
        unsafe {
            write_floats(native.transform().basis(), floats::<16>(place.basis()));
            native.set_shape(Some(shape));
            native.kind().write(read(shape.shape_type()));
            native.margin().write(Shape::of(shape).margin());
        }
        let parts = self.parts();
        parts.children.push(child);
        let number = parts.children.len() as u32 - 1;
        let around = self.around(number);
        self.parts().boxes.add(around);
        self.show();
        self.fit();
    }

    /// Its child stands or is as big as it was not before.
    fn moved(&mut self, child: u32) {
        let around = self.around(child);
        self.parts().boxes.moved(child, around);
    }

    /// Makes it, whose size was `now` times its first, `scaling` times that.
    fn scale(&mut self, scaling: Vec3) {
        // SAFETY: the compound's own fields (`of`).
        let now: Vec3 = unsafe { floats(self.native.scaling()) };
        for at in 0..self.parts().children.len() {
            let child = self.parts().children[at].0.handle();
            // SAFETY: a child of the compound's and its shape, which is no other's.
            unsafe {
                let mut shape = QueriedShape::of(child.shape().expect("making: a child's shape"));
                let own = shape.scaling();
                shape.scale([0, 1, 2].map(|k| scaling[k] * own[k] / now[k]));
                let origin = child.transform().origin();
                let from: Vec3 = floats(origin);
                write_floats(origin, wide([0, 1, 2].map(|k| scaling[k] * from[k])));
            }
            self.moved(at as u32);
        }
        // SAFETY: as above.
        unsafe { write_floats(self.native.scaling(), wide(scaling)) };
        self.fit();
    }
}

pub fn make_compound(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor's start ESI is its memory; it gives it back in EAX.
    unsafe {
        let native = site::physics_make_compound::compound(ctx).expect("making: a compound's memory");
        clean::<{ size_of::<raw::BtCompoundShapeStorage>() }>(native.address());
        let shape = native.shape();
        shape.vtable().write(raw::image::COMPOUND_METHODS);
        shape.shape_type().write(COMPOUND);
        write_floats(native.scaling(), wide([1.0; 3]));
        native.ours().write(Box::into_raw(Box::<Parts>::default()) as usize as u32);
        Compound::of(native).fit();
        ctx.set_reg(Reg::Eax, native.address());
    }
}

pub fn add_child(ctx: &mut Context<'_>) {
    use site::physics_add_child as at;
    // SAFETY: at addChildShape's start ESI is the compound, EAX the place and the argument on the stack the shape.
    unsafe {
        let mut compound = Compound::of(at::compound(ctx).expect("making: a compound"));
        let place = at::place(ctx).expect("making: a child's place");
        let shape = at::arguments(ctx).and_then(|arguments| arguments.shape()).expect("making: a child's shape");
        compound.add(place, shape);
    }
}

pub fn move_child(ctx: &mut Context<'_>) {
    use site::physics_move_child as at;
    // SAFETY: at updateChildTransform's start EAX is the child's number, EDX its place and the arguments on the stack the
    // compound and whether its box is to be made anew.
    unsafe {
        let arguments = at::arguments(ctx).expect("making: a moved child's arguments");
        let mut compound = Compound::of(arguments.compound().expect("making: a compound"));
        let (child, place) = (at::child(ctx), at::place(ctx).expect("making: a child's place"));
        let native = compound.parts().children[child as usize].0.handle();
        write_floats(native.transform().basis(), floats::<16>(place.basis()));
        compound.moved(child);
        if read(arguments.last()) != 0 {
            compound.fit();
        }
    }
}

pub fn remove_child(ctx: &mut Context<'_>) {
    use site::physics_remove_child as at;
    // SAFETY: at removeChildShapeByIndex's start ESI is the compound and the argument on the stack the child's number.
    unsafe {
        let mut compound = Compound::of(at::compound(ctx).expect("making: a compound"));
        let child = read(at::arguments(ctx).expect("making: a child's number").child());
        let parts = compound.parts();
        parts.children.swap_remove(child as usize);
        parts.boxes.remove(child);
        compound.show();
    }
}

/// The game frees its memory itself.
pub fn end_compound(compound: &mut QueriedShape<'_>) {
    // SAFETY: a compound the game ends: nobody asks for its parts after this.
    unsafe {
        let native = compound.raw().compound();
        drop(Box::from_raw(read(native.ours()) as usize as *mut Parts));
        native.ours().write(0);
        native.child_count().write(0);
        native.set_children(None);
    }
}

pub fn make_mesh(ctx: &mut Context<'_>) {
    use site::physics_make_mesh as at;
    // SAFETY: at the constructor's start EAX is its memory and EDI what its triangles are read from. Its maker writes the
    // rest, its class among it (0x79EEF).
    unsafe {
        let native = at::mesh(ctx).expect("making: a mesh's memory");
        native.shape().shape_type().write(MESH);
        native.shape().mark().write(0);
        native.margin().write(0.0);
        native.set_triangles(at::source(ctx));
        let mesh = Mesh::of(native);
        let corners = || (0..mesh.triangle_count()).flat_map(|triangle| mesh.triangle(triangle).0);
        let corner = |at| Bounds { min: at, max: at };
        let around = corners().map(corner).reduce(|around, one| around.with(&one)).expect("making: a mesh of triangles");
        write_floats(native.lowest(), wide(around.min));
        write_floats(native.highest(), wide(around.max));
    }
}

pub fn make_mesh_tree(ctx: &mut Context<'_>) {
    // SAFETY: at buildOptimizedBvh's start ESI is the mesh, whole but for its tree.
    unsafe {
        let native = site::physics_make_mesh_tree::mesh(ctx).expect("making: a mesh");
        assert!(read(native.ours()) == 0, "making: a mesh's tree made twice");
        let mesh = Mesh::of(native);
        let tree = MeshTree::new(&mesh.around(), (0..mesh.triangle_count()).map(|triangle| mesh.triangle(triangle)));
        native.ours().write(Box::into_raw(Box::new(tree)) as usize as u32);
    }
}

pub fn end_mesh(ctx: &mut Context<'_>) {
    // SAFETY: in the destructor ESI is the mesh, which nobody asks for its triangles any more.
    unsafe {
        let native = site::physics_end_mesh::mesh(ctx).expect("making: a mesh");
        let tree = read(native.ours()) as usize as *mut MeshTree;
        if !tree.is_null() {
            drop(Box::from_raw(tree));
            native.ours().write(0);
        }
    }
}

/// A mesh's tree.
///
/// # Safety
/// `mesh` is one of the game's, whole, alive as long as `'a`.
pub(super) unsafe fn tree_of<'a>(mesh: raw::BtTriangleMeshShape) -> &'a MeshTree {
    // SAFETY: made by `make_mesh_tree`, and the mesh's until it ends.
    unsafe {
        let tree = read(mesh.ours()) as usize as *const MeshTree;
        tree.as_ref().expect("making: a mesh with its tree")
    }
}

/// The boxes of a compound's children.
///
/// # Safety
/// `compound` is one of the game's, alive and not changed as long as `'a`.
pub(super) unsafe fn boxes_of<'a>(compound: raw::BtCompoundShape) -> &'a Children {
    // SAFETY: made with the compound, and the compound's until it ends.
    unsafe { &(*(read(compound.ours()) as usize as *const Parts)).boxes }
}

impl QueriedShape<'_> {
    /// How many times its first size it is.
    fn scaling(&self) -> Vec3 {
        // SAFETY: a shape the game handed the call, or a child's, alive while it runs.
        unsafe {
            match self.read() {
                Shape::Primitive(_) => floats(self.raw().convex().scaling()),
                Shape::Compound(_) => floats(self.raw().compound().scaling()),
                Shape::Mesh(_) => panic!("making: a mesh is given its size when it is made"),
            }
        }
    }

    pub fn scale(&mut self, scaling: Vec3) {
        // SAFETY: as in `scaling`; the game changes a shape before anybody else has it.
        unsafe {
            match self.read() {
                Shape::Primitive(now) => write(self.raw().convex(), &now.read().scaled(scaling)),
                Shape::Compound(_) => Compound::of(self.raw().compound()).scale(scaling),
                Shape::Mesh(_) => panic!("making: a mesh is given its size when it is made"),
            }
        }
    }

    /// Of a cylinder, with its margin.
    pub fn radius(&self) -> f32 {
        let Shape::Primitive(cylinder) = self.read() else { panic!("making: a cylinder is a primitive") };
        let cylinder = cylinder.read();
        cylinder.implicit[0] + cylinder.margin
    }

    /// How hard it is to turn when it weighs `mass`; what is a mesh never moves.
    pub fn inertia(&self, mass: f32) -> Vec3 {
        match self.read() {
            Shape::Primitive(shape) => shape.read().inertia(mass),
            Shape::Compound(compound) => compound_inertia(&compound.around(&IDENTITY), mass),
            Shape::Mesh(_) => [0.0; 3],
        }
    }
}
