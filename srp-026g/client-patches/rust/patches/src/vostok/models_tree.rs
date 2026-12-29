//! render::scene's model tree, its frusta answered from the spatial index
//! (patch 234, `model_culling`; the index is the crate `spatial-index`).
//!
//! The scene's constructor makes the tree (a loose_oct_tree of the models'
//! collision objects, model +118h) and keeps it at +9B7664h. select_models,
//! the sun's cascades and the other stages ask it for the objects in a
//! frustum through its vtable: cuboid_query walks the nodes, testing each
//! node's box and then each object's (cuboid::test_inexact, six
//! aabb_plane::test), every frame and every stage, the objects scattered in
//! memory.
//!
//! A copy of that vtable goes on the tree at its birth
//! (`scene.models_tree_made`, before any object is in it), and a [`Mirror`]
//! holds the tree's objects from then on: an index of their boxes, type bits
//! and moved bytes. Its insert, erase and move are done here and the game's
//! own never run, so the game's tree has no node ([`Kept::Alone`]); its two
//! object queries answer from the index; its destructor lets the mirror go.
//! Of the tree's other queries (boxes, triangles, rays) none is ever asked
//! of the scene's tree (`docs/notes/spatial-index.md` has every caller).
//! With the check on the game's tree is kept beside the index
//! ([`Kept::Beside`]) and its queries are the game's, compared.
//!
//! An object is found when no plane has the far corner of its box behind it,
//! as cuboid_object::query (0x3C92C) tests it: the box center +- extents of
//! the object's (min + max, max - min, each * 0.5), the far corner's floats
//! by the plane's bits (the index triples at 0x9CC880), the distance
//! ((nx x + nz z) + ny y) + d summed as aabb_plane::test sums it, outside
//! when it is below 0. The index makes the same sums in the same order for
//! every object it tests, so each gets the game's verdict. The octree also
//! takes an object without its own test when a node around it is inside; a
//! box inside another has no far corner farther out, so the found set is the
//! same; the order is the index's (the stages sort what they draw).
//!
//! The tree's own calls are on the render thread, which also makes the
//! scene; the mirrors sit behind one [`Lock`](super::Lock) all the same, and
//! no game code runs while it is held (a callback's objects are gathered
//! first and handed out after).

use core::marker::PhantomData;
use core::mem::MaybeUninit;

use spatial_index::{Cursor, Dense, Frustum, Full, GROUP_SLOTS, Index, Key, Members, Ordered, Place, Plane, Rooms, Selection, Side,
                    Store, TOP, Top};

use super::log::{Piece::{Dec, Hex, Text}, line};
use super::memory_profile::{reserve, Room};
use super::project::NativeVtable;
use super::{Context, Handle, Thread};
use crate::raw;

/// The trees kept at once: a scene each (the game's world, the lobby's).
const TREES: usize = 4;
/// A new mirror's room, in objects (a map has some thousands); it doubles
/// when full.
const FIRST_ROOM: usize = 4096;
/// The objects a callback query hands out per lock.
const HANDED: usize = 256;
/// 2^32 / the golden ratio: the slots' hash of an address.
const FIBONACCI: u32 = 0x9E37 << 16 | 0x79B9;

/// The tree, as its vtable's methods get it.
pub struct OctTree<'t> {
    native: raw::LooseOctTree,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for OctTree<'t> {
    type Raw = raw::LooseOctTree;
    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::LooseOctTree>) -> Option<Self> {
        Some(OctTree { native: native?, thread })
    }
}

impl<'t> OctTree<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::LooseOctTree {
        self.native
    }

    /// The thread its method runs on.
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// `scene.models_tree_made`: the scene's new model tree, empty (None
    /// when its room could not be had).
    pub fn made(ctx: &'t Context<'_>) -> Option<OctTree<'t>> {
        // SAFETY: at the site EAX is the tree loose_oct_tree's constructor
        // just built (or 0), the scene's, alive while the scene is.
        unsafe { raw::site::scene_models_tree_made::tree(ctx) }.map(|native| OctTree { native, thread: ctx.thread() })
    }
}

/// An object the tree is given.
pub struct TreeObject<'t> {
    native: raw::TreeObject,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for TreeObject<'t> {
    type Raw = raw::TreeObject;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::TreeObject>) -> Option<Self> {
        Some(TreeObject { native: native?, _thread: PhantomData })
    }
}

impl TreeObject<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::TreeObject {
        self.native
    }

    /// Its box as a query tests it, and its type bits; None when it is not a
    /// render model's (whose cuboid_test, 0x301CA0, is always true).
    fn tested(&self) -> Option<Tested> {
        // SAFETY: the object the tree's caller passed is live and polymorphic.
        if unsafe { *self.native.vtable() } != raw::image::MODEL_OBJECT_VTABLE {
            return None;
        }
        // SAFETY: the render model owns these fields. Insert or move has
        // finished, including any reinsertion.
        let (aabb, kinds, moved) = unsafe {
            (self.native.aabb().cast::<[f32; 6]>().read_unaligned(), *self.native.kinds(), *self.native.moved() != 0)
        };
        Some(Tested { corners: tested_box(aabb), kinds, moved })
    }
}

/// A box as cuboid_object::query makes it from an object's (0x3C92C): its
/// center and extents, then center - extents and center + extents.
fn tested_box(aabb: [f32; 6]) -> [f32; 6] {
    let center = |k: usize| (aabb[k] + aabb[k + 3]) * 0.5;
    let extent = |k: usize| (aabb[k + 3] - aabb[k]) * 0.5;
    [
        center(0) - extent(0),
        center(1) - extent(1),
        center(2) - extent(2),
        center(0) + extent(0),
        center(1) + extent(1),
        center(2) + extent(2),
    ]
}

impl TreeObject<'_> {
    /// The object's box in the world for `transform`, asked of it and stored
    /// as loose_oct_tree::insert stores it (0x39E50..0x39E6C); false, and
    /// nothing done, when it is not a render model's.
    fn take_box(&self, transform: &TreeTransform<'_>) -> bool {
        // SAFETY: the object the tree's caller passed is live and polymorphic.
        if unsafe { *self.native.vtable() } != raw::image::MODEL_OBJECT_VTABLE {
            return false;
        }
        let mut room = [0.0f32; 6];
        // SAFETY: a render model's object (its vtable says so): its
        // update_aabb (0x1598B0, the vtable's +20h) fills the six floats it
        // is given from its model's own box and the caller's live transform
        // and returns them; the object's box is six floats at +4.
        unsafe {
            let aabb = raw::engine_model_object_box(Some(self.native), room.as_mut_ptr(), transform.at);
            self.native.aabb().cast::<[f32; 6]>().write_unaligned(aabb.cast::<[f32; 6]>().read_unaligned());
        }
        true
    }

    fn mark_moved(&self) {
        // SAFETY: the live object's moved byte, the render thread's while a tree method runs.
        unsafe { *self.native.moved() = 1 };
    }
}

#[derive(Clone, Copy)]
struct Tested {
    corners: [f32; 6],
    kinds: u32,
    moved: bool,
}

/// The transform insert and move are given (passed on as it is).
pub struct TreeTransform<'t> {
    at: *const f32,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> TreeTransform<'t> {
    /// # Safety
    /// `at` is the method's transform argument, alive while it runs.
    pub(in crate::vostok) unsafe fn from_raw(_: &'t Thread, at: *const f32) -> TreeTransform<'t> {
        TreeTransform { at, _thread: PhantomData }
    }

    pub(in crate::vostok) fn raw(&self) -> *const f32 {
        self.at
    }
}

/// A query's frustum.
pub struct TreeCuboid<'t> {
    native: raw::Cuboid,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for TreeCuboid<'t> {
    type Raw = raw::Cuboid;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::Cuboid>) -> Option<Self> {
        Some(TreeCuboid { native: native?, _thread: PhantomData })
    }
}

impl TreeCuboid<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::Cuboid {
        self.native
    }

    /// Its six planes, each with the far corner the game stores for it; None
    /// for a far corner that is not one (the game's planes have none): then
    /// a box around others would not decide for them, and the game's own
    /// walk answers.
    fn frustum(&self) -> Option<Frustum> {
        let mut planes = [Plane::facing([0.0; 3], 0.0); 6];
        for (index, plane) in planes.iter_mut().enumerate() {
            // SAFETY: the query's cuboid, six planes of 14h bytes, alive
            // while it runs; the index triples are the image's (8 of them,
            // bits & 7 picks one).
            let (normal, d, far) = unsafe {
                let native = self.native.planes().at(index);
                let triple = raw::image::corner_indices().at((*native.bits() & 7) as usize);
                (native.normal().cast::<[f32; 3]>().read_unaligned(), *native.d(),
                 [*triple.x(), *triple.y(), *triple.z()].map(|k| k as usize))
            };
            // each far coordinate is the box's min or max on its own axis
            let side = |axis: usize| match far[axis] {
                k if k == axis => Some(Side::Min),
                k if k == axis + 3 => Some(Side::Max),
                _ => None,
            };
            *plane = Plane::with_far(normal, d, [side(0)?, side(1)?, side(2)?])?;
        }
        Some(Frustum::new(planes))
    }
}

/// The objects a query fills.
pub struct TreeResults<'t> {
    native: raw::TreeResults,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for TreeResults<'t> {
    type Raw = raw::TreeResults;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::TreeResults>) -> Option<Self> {
        Some(TreeResults { native: native?, _thread: PhantomData })
    }
}

impl TreeResults<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::TreeResults {
        self.native
    }

    /// buffer_vector::push_back (0x3C4E0) only stores the pointer and
    /// advances the end when there is room. Fill the unused slots in
    /// mirror order and publish the new end once, after the last match.
    fn append(&mut self, mirror: &mut Mirror, mask: u32, frustum: &Frustum) -> Answer {
        let start = self.end();
        // SAFETY: the query has exclusive use of the caller's fixed vector.
        let limit = unsafe { *self.native.capacity_end() };
        let Some(bytes) = limit.checked_sub(start) else { return Answer::Game };
        if start == 0 || !(start | bytes).is_multiple_of(4) || bytes > isize::MAX as u32 {
            return Answer::Game;
        }
        // SAFETY: end..capacity_end is the writable tail of this one
        // buffer. Both ends are word aligned and the byte length fits
        // isize. The visit runs no game code and reads only the index.
        let spare = unsafe {
            core::slice::from_raw_parts_mut(start as usize as *mut MaybeUninit<u32>, bytes as usize / 4)
        };
        let mut matched = 0;
        mirror.index.visit(frustum, mask, Selection::All, Cursor::START, |object| {
            if let Some(slot) = spare.get_mut(matched) {
                slot.write(object.address());
            }
            matched += 1;
            matched <= spare.len()
        });
        if matched > spare.len() {
            match mirror.kept {
                // Leave the original end intact for the game's capacity check.
                Kept::Beside => return Answer::Game,
                // The game asserts here and writes past the vector's end
                // (push_back 0x3C4E9): the vector is filled, the rest left out, and the log says so.
                Kept::Alone => {
                    line(&[Text("model_culling: a query's vector is full: "), Dec((matched - spare.len()) as u32),
                           Text(" objects left out of "), Dec(matched as u32)]);
                    matched = spare.len();
                }
            }
        }
        // SAFETY: the first matched slots now hold linked objects. The
        // new end is at most limit. The caller owns the preceding slots.
        unsafe { *self.native.end() = start + matched as u32 * 4 };
        Answer::Mirrored(matched != 0)
    }

    /// Where its end is now (an address, to compare).
    fn end(&self) -> u32 {
        // SAFETY: the query's vector, its end word.
        unsafe { *self.native.end() }
    }

    /// The objects from `from` to `to`, two ends it had (the check's).
    fn read(&self, from: u32, to: u32) -> Listed {
        let mut listed = Listed { objects: [0; LISTED], len: 0 };
        for at in (from..to).step_by(4).take(LISTED) {
            // SAFETY: inside the vector's filled part (`from` and `to` were
            // its end before and after pushes), a word each.
            listed.objects[listed.len] = unsafe { (at as usize as *const u32).read() };
            listed.len += 1;
        }
        listed
    }
}

/// The objects the check compares at most, of one answer.
const LISTED: usize = 8192;

/// An answer's objects (their addresses), for the check.
struct Listed {
    objects: [u32; LISTED],
    len: usize,
}

impl Listed {
    fn all(&mut self) -> &mut [u32] {
        &mut self.objects[..self.len]
    }
}

/// The function a callback query calls for each object.
pub struct TreeCallback<'t> {
    native: raw::TreeCallback,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for TreeCallback<'t> {
    type Raw = raw::TreeCallback;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::TreeCallback>) -> Option<Self> {
        Some(TreeCallback { native: native?, _thread: PhantomData })
    }
}

impl TreeCallback<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::TreeCallback {
        self.native
    }

    /// Only select_models' bound check_object (0x150607, 0x150797) is a
    /// no-op on a stationary object. Other callbacks see the full query.
    fn selection(&self) -> Selection {
        // SAFETY: the live boost::function passed to this query.
        if unsafe { *self.native.manager() } != (raw::image::TREE_MEMBER_MANAGER | 1) {
            return Selection::All;
        }
        // SAFETY: this tagged manager from 0x1537B6 stores the member at +8.
        if unsafe { *self.native.member() } == raw::image::MOVED_OBJECT_CHECK {
            Selection::Moved
        } else {
            Selection::All
        }
    }

    fn call(&mut self, object: raw::TreeObject) {
        // SAFETY: the query's boost::function (0x10E2A0: EAX it, the object),
        // as cuboid_object::query calls it; the object is linked in the tree.
        unsafe { raw::engine_tree_callback_call(Some(self.native), Some(object)) }
    }
}

/// An index's rooms: pages of our own, the still objects' first and the
/// moving ones' after them in the same two rooms (every room costs at least
/// 64 KiB of the process's addresses).
struct Pages {
    tops: Room<Top>,
    members: Room<Members<raw::TreeObject>>,
    places: Room<Place>,
    /// The groups of still objects: the rest are the moving ones'.
    still: usize,
}

impl Pages {
    /// Rooms for `objects` objects, with an eighth as many held apart as
    /// moving (a match's players, doors and thrown things are far fewer than
    /// its models); None when they cannot be had.
    fn new(thread: &Thread, objects: usize) -> Option<Pages> {
        let still = objects.div_ceil(GROUP_SLOTS);
        let moving = (still / 8).max(1);
        Some(Pages {
            tops: reserve(thread, still.div_ceil(TOP) + moving.div_ceil(TOP))?,
            members: reserve(thread, still + moving)?,
            places: reserve(thread, still * GROUP_SLOTS)?,
            still,
        })
    }
}

impl Store<raw::TreeObject> for Pages {
    fn rooms(&mut self) -> Rooms<'_, raw::TreeObject> {
        let (still_tops, moving_tops) = self.tops.items().split_at_mut(self.still.div_ceil(TOP));
        let (still_members, moving_members) = self.members.items().split_at_mut(self.still);
        Rooms {
            still: Dense { tops: still_tops, members: still_members },
            moving: Dense { tops: moving_tops, members: moving_members },
            places: self.places.items(),
        }
    }
}

/// Who has a mirrored tree's objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// The index alone: the game's own insert, erase and move never run and
    /// its tree has no node.
    Alone,
    /// The game's tree too, beside the index (the check: its queries are the
    /// game's, the index's answers compared with them).
    Beside,
}

/// An insert or a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Insert,
    Move,
}

/// What became of an insert, a move or an erase.
pub enum Taken {
    /// Done here: the game's method is not called.
    Ours,
    /// The game's method does it (the tree is not mirrored, or the game's
    /// tree is kept beside the index).
    Games,
    /// The index could not go on alone: the game's tree is to be given its
    /// objects back ([`GivenBack::rebuild`]), then the game's method does it.
    GivenBack(GivenBack),
}

/// A mirror the index could not go on with, taken off its tree.
pub struct GivenBack(Mirror);

// SAFETY: as Mirrors: the objects and the tree it names are the game's, used
// only by the render thread, which took it out of the Lock.
unsafe impl Send for GivenBack {}

impl GivenBack {
    /// The game's tree gets every object the index held, linked by its own
    /// insert_impl (0x39D50) from the boxes they have, their moved bytes as
    /// they were (its first object's would be set, 0x39509). The tree has
    /// the game's methods again already. No lock is held: this is the game's code.
    pub fn rebuild(mut self, tree: &OctTree<'_>) {
        self.0.index.each(|_, object, _, _| {
            // SAFETY: the tree our copy was on, alive while its method runs
            // on the render thread, and an object the scene gave it and has
            // not taken back; insert_impl reads the box at the object's +4
            // and links it, as loose_oct_tree::insert's tail does.
            unsafe {
                let moved = *object.moved();
                raw::engine_tree_link(Some(tree.native), Some(object));
                *object.moved() = moved;
            }
        });
    }
}

/// A tree's objects in an index, and each native object's key in it.
struct Mirror {
    tree: raw::LooseOctTree,
    kept: Kept,
    index: Index<raw::TreeObject, Pages>,
    /// Open addressing from a native object to its key.
    named: Room<Option<(raw::TreeObject, Key)>>,
}

impl Mirror {
    fn new(tree: raw::LooseOctTree, kept: Kept, thread: &Thread, room: usize) -> Option<Mirror> {
        Some(Mirror {
            tree,
            kept,
            index: Index::new(Pages::new(thread, room)?),
            named: reserve(thread, (2 * room).next_power_of_two())?,
        })
    }

    fn start(&mut self, object: raw::TreeObject) -> usize {
        let mask = self.named.items().len() - 1;
        (object.address().wrapping_mul(FIBONACCI) >> 7) as usize & mask
    }

    /// Stop at this object or the bucket for naming it: a new object needs
    /// only one lookup.
    fn lookup(&mut self, object: raw::TreeObject) -> (usize, Option<Key>) {
        let mask = self.named.items().len() - 1;
        let mut at = self.start(object);
        loop {
            match self.named.items()[at] {
                None => return (at, None),
                Some((named, key)) if named == object => return (at, Some(key)),
                Some(_) => at = (at + 1) & mask,
            }
        }
    }

    /// Adds the object (or gives it its new box); false when it is full.
    fn place(&mut self, object: raw::TreeObject, tested: Tested) -> bool {
        match self.lookup(object) {
            (_, Some(key)) => self.index.update(key, tested.corners, tested.kinds, tested.moved),
            (at, None) => match self.index.insert(object, tested.corners, tested.kinds, tested.moved) {
                Ok(key) => {
                    self.named.items()[at] = Some((object, key));
                    true
                }
                Err(Full) => false,
            },
        }
    }

    /// Takes the object out.
    fn remove(&mut self, object: raw::TreeObject) {
        let (at, Some(key)) = self.lookup(object) else { return };
        self.index.remove(key);
        self.unlink(at);
    }

    /// Empties the bucket `at` (linear probing's deletion: the entries after
    /// it that belong before it move back).
    fn unlink(&mut self, mut at: usize) {
        let mask = self.named.items().len() - 1;
        let mut next = (at + 1) & mask;
        while let Some(entry) = self.named.items()[next] {
            let home = self.start(entry.0);
            if (next.wrapping_sub(home) & mask) >= (next.wrapping_sub(at) & mask) {
                self.named.items()[at] = Some(entry);
                at = next;
            }
            next = (next + 1) & mask;
        }
        self.named.items()[at] = None;
    }

    /// The mirror with twice the room, the same objects under the same keys;
    /// None when that room cannot be had.
    fn grown(&mut self, thread: &Thread) -> Option<Mirror> {
        let room = 2 * self.index.room();
        let index = self.index.grown(Pages::new(thread, room)?)?;
        let mut grown =
            Mirror { tree: self.tree, kept: self.kept, index, named: reserve(thread, (2 * room).next_power_of_two())? };
        for at in 0..self.named.items().len() {
            if let Some(entry) = self.named.items()[at] {
                let (to, _) = grown.lookup(entry.0);
                grown.named.items()[to] = Some(entry);
            }
        }
        Some(grown)
    }

    /// The index with its objects in order (still ones along a space curve,
    /// moving ones apart), in rooms of the same size; None when the room for
    /// that cannot be had.
    fn ordered(&mut self, thread: &Thread) -> Option<Index<raw::TreeObject, Pages>> {
        let mut scratch: Room<Ordered> = reserve(thread, self.index.len().max(1))?;
        let room = self.index.room();
        self.index.ordered(scratch.items(), Pages::new(thread, room)?)
    }

    /// The query's frustum; None for one whose planes name a far corner that
    /// is not one, which the game's own walk then answers. The game makes no
    /// such cuboid (frustum::frustum 0xEF940 writes each plane's corner from
    /// its normal), and a tree the index has alone has no walk to fall back
    /// on: there it stops the game, loudly.
    fn frustum_of(&self, cuboid: &TreeCuboid<'_>) -> Option<Frustum> {
        let frustum = cuboid.frustum();
        assert!(frustum.is_some() || self.kept == Kept::Beside,
                "a query's plane names a far corner that is not one, and the game's tree has no objects to walk");
        frustum
    }

    /// How far inside the frustum the object at `address` is by its far
    /// corners (below 0: outside), when it is in the mirror (the check's).
    fn margin(&mut self, address: u32, frustum: &Frustum) -> Option<f32> {
        let mut margin = None;
        self.index.each(|_, object, corners, _| {
            if object.address() == address {
                margin = Some(frustum.margin(&corners));
            }
        });
        margin
    }
}

/// The one line for a tree left to the game's own methods.
fn said(tree: &OctTree<'_>, why: &str) {
    line(&[Text("model_culling: the tree "), Hex(tree.native.address()), Text(" keeps the game's methods: "), Text(why)]);
}

/// The trees mirrored.
pub struct Mirrors {
    trees: [Option<Mirror>; TREES],
}

// SAFETY: a mirror's rooms are its own pages; the objects and trees it names
// are the game's, used only by the thread that holds the Lock around this.
unsafe impl Send for Mirrors {}

impl Default for Mirrors {
    fn default() -> Self {
        Self::new()
    }
}

/// A query's answers compared ([`Mirrors::compare`]): how many objects the
/// game and the mirror found, how many only one of them did (the game's,
/// the mirror's), and the largest distance of such an object's far corner
/// from the plane that decides it (m; NaN for an object not in the mirror).
#[derive(Clone, Copy, Debug, Default)]
pub struct Compared {
    pub game: u32,
    pub mirror: u32,
    pub differ: [u32; 2],
    pub margin: f32,
}

/// Native moved bytes compared with the mirror immediately before unmove_all.
#[derive(Clone, Copy, Default)]
pub struct Movement {
    pub checked: u32,
    pub moved: u32,
    pub differ: u32,
}

/// What a query is answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// From the mirror: whether it found any object.
    Mirrored(bool),
    /// The tree is not mirrored (or the frustum is not one it can test): the
    /// game's own query.
    Game,
}

impl Mirrors {
    pub const fn new() -> Mirrors {
        Mirrors { trees: [const { None }; TREES] }
    }

    fn mirror(&mut self, tree: &OctTree<'_>) -> Option<&mut Mirror> {
        self.trees.iter_mut().flatten().find(|mirror| mirror.tree == tree.native)
    }

    /// The tree's mirror for a query: its index put in order first when
    /// that pays (enough new objects, or enough that started or stopped moving).
    fn queried(&mut self, tree: &OctTree<'_>) -> Option<&mut Mirror> {
        let mirror = self.mirror(tree)?;
        if mirror.index.wants_order()
            && let Some(ordered) = mirror.ordered(tree.thread) {
            mirror.index = ordered;
        }
        Some(mirror)
    }

    /// `scene.models_tree_made`: the tree's methods become `methods` and a
    /// mirror is kept for it, while there is room for one.
    pub fn adopt(&mut self, tree: &OctTree<'_>, methods: NativeVtable<raw::LooseOctTreeMethods>, kept: Kept) {
        let Some(free) = self.trees.iter_mut().find(|mirror| mirror.is_none()) else {
            return said(tree, "four trees are mirrored already");
        };
        let Some(mirror) = Mirror::new(tree.native, kept, tree.thread, FIRST_ROOM) else {
            return said(tree, "no room for its mirror");
        };
        // SAFETY: the tree its constructor just built, empty; its vtable
        // word is loose_oct_tree's (checked), the copy has its layout.
        unsafe {
            let vtable = tree.native.vtable();
            if *vtable != raw::image::loose_oct_tree_methods().address() {
                return said(tree, "its methods are not loose_oct_tree's");
            }
            *vtable = methods.address();
        }
        *free = Some(mirror);
    }

    /// The tree goes back to the game's methods and its mirror is taken off
    /// it: an object it cannot keep came, or its room ran out.
    fn take_off(&mut self, tree: &OctTree<'_>, why: &str) -> Option<Mirror> {
        let slot = self.trees.iter_mut().find(|mirror| mirror.as_ref().is_some_and(|m| m.tree == tree.native))?;
        // SAFETY: the tree our copy is on (the mirror was its), alive
        // while its method runs; loose_oct_tree's vtable is its own.
        unsafe { *tree.native.vtable() = raw::image::loose_oct_tree_methods().address() };
        said(tree, why);
        slot.take()
    }

    /// An insert or a move on a mirrored tree the index has alone: the
    /// object's box asked of it and stored, its moved byte as the game's
    /// methods leave it, the object in the index.
    /// - A move marks the object moved (0x3A6DC, 0x3A701). The game leaves
    ///   the byte as it was when the box left the tree's cube; there is no
    ///   cube here, and every move marks it (the plan's Differences).
    /// - An insert marks only the first object of an empty tree (initialize, 0x39509).
    pub fn take(&mut self, tree: &OctTree<'_>, object: &TreeObject<'_>, transform: &TreeTransform<'_>, step: Step) -> Taken {
        let Some(mirror) = self.mirror(tree) else { return Taken::Games };
        if mirror.kept == Kept::Beside {
            return Taken::Games;
        }
        if !object.take_box(transform) {
            return self.give_back(tree, "an object not a render model's came");
        }
        if step == Step::Move || mirror.index.is_empty() {
            object.mark_moved();
        }
        let tested = object.tested().expect("a render model's object: its box was just taken");
        if mirror.place(object.native, tested) {
            return Taken::Ours;
        }
        let kept = match mirror.grown(tree.thread) {
            Some(mut grown) => {
                let kept = grown.place(object.native, tested);
                *mirror = grown;
                kept
            }
            None => false,
        };
        if kept { Taken::Ours } else { self.give_back(tree, "no room for more objects") }
    }

    fn give_back(&mut self, tree: &OctTree<'_>, why: &str) -> Taken {
        self.take_off(tree, why).map_or(Taken::Games, |mirror| Taken::GivenBack(GivenBack(mirror)))
    }

    /// An erase: the object leaves the index. Whether the game's method is
    /// still to be called (the tree is not mirrored, or its own tree is kept).
    pub fn erased(&mut self, tree: &OctTree<'_>, object: &TreeObject<'_>) -> Taken {
        match self.mirror(tree) {
            Some(mirror) => {
                mirror.remove(object.native);
                if mirror.kept == Kept::Alone { Taken::Ours } else { Taken::Games }
            }
            None => Taken::Games,
        }
    }

    /// The objects the tree's mirror holds (the check's line).
    pub fn held(&mut self, tree: &OctTree<'_>) -> u32 {
        self.mirror(tree).map_or(0, |mirror| mirror.index.len() as u32)
    }

    /// The tree's destructor: its mirror goes (the destructor puts
    /// loose_oct_tree's methods back itself, 0x39426).
    pub fn release(&mut self, tree: &OctTree<'_>) {
        for slot in self.trees.iter_mut().filter(|mirror| mirror.as_ref().is_some_and(|m| m.tree == tree.native)) {
            *slot = None;
        }
    }

    /// After the game's own insert or move, on a tree whose own tree is
    /// kept beside the index: the object's box as the tree now has it.
    pub fn placed(&mut self, tree: &OctTree<'_>, object: &TreeObject<'_>) {
        let Some(mirror) = self.mirror(tree) else { return };
        let Some(tested) = object.tested() else {
            self.take_off(tree, "an object not a render model's came");
            return;
        };
        if mirror.place(object.native, tested) {
            return;
        }
        let kept = match mirror.grown(tree.thread) {
            Some(mut grown) => {
                let kept = grown.place(object.native, tested);
                *mirror = grown;
                kept
            }
            None => false,
        };
        if !kept {
            self.take_off(tree, "no room for more objects");
        }
    }

    /// Only for SKHID_CULLING_CHECK. Include stationary and off-screen models
    /// so the comparison catches a setter missing from the mirror's hooks.
    pub fn compare_movement(&mut self, tree: &OctTree<'_>) -> Movement {
        let mut result = Movement::default();
        if let Some(mirror) = self.mirror(tree) {
            mirror.index.each(|_, object, _, mirrored| {
                // SAFETY: this object is linked in the render thread's tree.
                let moved = unsafe { *object.moved() } != 0;
                result.checked += 1;
                result.moved += u32::from(moved);
                result.differ += u32::from(mirrored != moved);
            });
        }
        result
    }

    /// unmove_all: the tree's inserts and moves are the only setters while
    /// linked. Clear those native bytes once, including off-screen objects.
    /// False when the tree is not mirrored (the game's walk does it).
    pub fn unmove(&mut self, tree: &OctTree<'_>) -> bool {
        let Some(mirror) = self.mirror(tree) else { return false };
        mirror.index.clear_moved(|object| {
            // SAFETY: only linked objects are in the index. The render
            // thread owns this tree through unmove_all.
            unsafe { *object.moved() = 0 };
        });
        true
    }

    /// cuboid_query into `results`.
    pub fn fill(&mut self, tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>, results: &mut TreeResults<'_>) -> Answer {
        let Some(mirror) = self.queried(tree) else { return Answer::Game };
        let Some(frustum) = mirror.frustum_of(cuboid) else { return Answer::Game };
        results.append(mirror, mask, &frustum)
    }

    /// The check (SKHID_CULLING_CHECK): `game`, the game's own query, fills
    /// `results`; the mirror's answer, gathered in a list of ours, is
    /// compared with what it added.
    // Keep the diagnostic's large object lists out of the ordinary query's stack frame.
    #[cold]
    #[inline(never)]
    pub fn compare<'t>(&mut self, tree: &mut OctTree<'t>, mask: u32, cuboid: &TreeCuboid<'_>, results: &mut TreeResults<'_>,
                       game: impl FnOnce(&mut OctTree<'t>, &mut TreeResults<'_>) -> bool) -> (bool, Option<Compared>) {
        let before = results.end();
        let found = game(tree, results);
        let (Some(mirror), Some(frustum)) = (self.queried(tree), cuboid.frustum()) else { return (found, None) };
        let mut ours = Listed { objects: [0; LISTED], len: 0 };
        let mut mirrored = 0;
        mirror.index.visit(&frustum, mask, Selection::All, Cursor::START, |object| {
            if ours.len < LISTED {
                ours.objects[ours.len] = object.address();
                ours.len += 1;
            }
            mirrored += 1;
            true
        });
        let mut lists = [results.read(before, results.end()), ours];
        for list in &mut lists {
            list.all().sort_unstable();
        }
        let mut compared = Compared { game: lists[0].len as u32, mirror: mirrored, ..Compared::default() };
        for index in 0..2 {
            for at in 0..lists[index].len {
                let object = lists[index].objects[at];
                if lists[1 - index].all().binary_search(&object).is_err() {
                    let margin = mirror.margin(object, &frustum).unwrap_or(f32::NAN);
                    compared.differ[index] += 1;
                    compared.margin = compared.margin.max(margin.abs());
                }
            }
        }
        (found, Some(compared))
    }

    /// cuboid_query for a callback, up to [`HANDED`] objects from `first`
    /// on: the objects and where to go on from. The game's code runs for
    /// each only after the lock is let go ([`hand_out`]).
    fn gather(&mut self, tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>, selection: Selection, first: Cursor,
              into: &mut [Option<raw::TreeObject>; HANDED]) -> Option<(usize, Option<Cursor>)> {
        let mirror = self.queried(tree)?;
        let frustum = mirror.frustum_of(cuboid)?;
        let mut count = 0;
        let next = mirror.index.visit(&frustum, mask, selection, first, |object| {
            into[count] = Some(object);
            count += 1;
            count < HANDED
        });
        Some((count, next))
    }
}

/// cuboid_query for a callback: the objects gathered under `lock` a batch
/// at a time, each batch handed to the callback with the lock let go.
pub fn hand_out(lock: &super::Lock<Mirrors>, tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>,
                callback: &mut TreeCallback<'_>) -> Answer {
    let thread = tree.thread;
    let selection = callback.selection();
    let mut batch = [None; HANDED];
    let mut first = Some(Cursor::START);
    let mut mirrored = false;
    while let Some(from) = first {
        let Some((count, next)) = lock.with(thread, |mirrors| mirrors.gather(tree, mask, cuboid, selection, from, &mut batch)) else {
            return if mirrored { Answer::Mirrored(false) } else { Answer::Game };
        };
        mirrored = true;
        for object in batch[..count].iter().flatten() {
            callback.call(*object);
        }
        first = next;
    }
    Answer::Mirrored(false)
}
