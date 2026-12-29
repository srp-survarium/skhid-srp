//! What the game asks of the clips that play: where the bones of an object are, and where the clips have brought it
//! (patch 560). For the bones the game's tree is read once a question; the answer goes where the game wants it.

use alloc::vec::Vec;
use core::ops::Range;
use core::sync::atomic::{AtomicU32, Ordering};

use animation::clip::{Clip, Kind};
use animation::matrix::Matrix;
use animation::movement::{Moved, together};
use animation::pose::{Playing, Pose, Room, Scales};
use animation::skeleton::{self, Bone, Readers};
use engine_math::Vec3;

use super::context::{Context, Reg};
use super::hook::Thread;
use super::sync::Lock;
use super::types::{GameTime, Place};
use super::world::{GameWorld, ItemId, MatchId, Player, PlayerId, Skeleton, SkeletonId, floats, read};
use crate::raw::{self, site};

/// The rooms no pose is worked out in at this moment: in the end one for each thread that asks for poses.
static ROOMS: Lock<Vec<Room>> = Lock::new(Vec::new());

/// Answers a question of poses with a room of its own, which others have after it.
pub fn in_a_room<R>(thread: &Thread, answer: impl FnOnce(&mut Room) -> R) -> R {
    let mut room = ROOMS.with(thread, Vec::pop).unwrap_or_default();
    let answered = answer(&mut room);
    ROOMS.with(thread, |rooms| rooms.push(room));
    answered
}

/// A clip whose bytes stay where they are while this lives.
pub struct PinnedClip {
    /// The memory its bytes lie in, which counts who keeps it in its place.
    node: raw::ManagedNode,
    count: usize,
    /// The clip, where this has a reference of it.
    owned: Option<raw::ManagedResource>,
}

impl PinnedClip {
    /// The clip an interval plays: its own, or for one that a world brought what `resolver` makes of its number.
    ///
    /// # Safety
    /// The interval is one of a live tree, which goes on for as long as this lives, and the resolver one its asker gave, on
    /// the asker's thread.
    pub(super) unsafe fn of(interval: raw::AnimationInterval, resolver: Option<raw::EventFunctor>) -> PinnedClip {
        // SAFETY: the caller's. The interval has a reference of its own clip, and what is resolved comes with one.
        unsafe {
            match resolver.filter(|resolver| read(resolver.manager()) != 0) {
                Some(resolver) => {
                    let mut made = None::<raw::ManagedResource>;
                    raw::engine_resolve_clip(Some(resolver), (&raw mut made).cast(), read(interval.id()));
                    let made = made.expect("pose: the clip of its number");
                    Self::pin(made, Some(made))
                }
                None => Self::pin(interval.clip().expect("pose: the clip of an interval"), None),
            }
        }
    }

    /// # Safety
    /// The clip is held by a live interval or a notification.
    pub(super) unsafe fn from_clip(resource: raw::ManagedResource) -> Self {
        // SAFETY: a reference of its own, which goes into this pin.
        unsafe {
            AtomicU32::from_ptr(resource.references()).fetch_add(1, Ordering::AcqRel);
            Self::pin(resource, Some(resource))
        }
    }

    /// As the engine's pinned pointer (0x3DD9E0), without the references it takes and gives back on the way.
    ///
    /// # Safety
    /// Somebody has a reference of the clip for as long as this lives: `owned`, if it is there.
    unsafe fn pin(clip: raw::ManagedResource, owned: Option<raw::ManagedResource>) -> Self {
        // SAFETY: a live clip's memory, whose count of pins is changed by whole operations alone.
        unsafe {
            let node = clip.node().expect("pose: a clip's memory");
            AtomicU32::from_ptr(node.pins()).fetch_add(1, Ordering::AcqRel);
            PinnedClip { node, count: read(clip.bytes()) as usize, owned }
        }
    }

    fn clip(&self) -> Clip<'_> {
        Clip::new(self.as_ref())
    }
}

impl AsRef<[u8]> for PinnedClip {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: the pin keeps exactly this many bytes behind the node's head stable for the borrow.
        // Event frames can end partway through a word.
        unsafe { core::slice::from_raw_parts(self.node.at(1).address() as *const u8, self.count) }
    }
}

impl Drop for PinnedClip {
    fn drop(&mut self) {
        // SAFETY: the pin of `pin`, given back once, as 0x3C1020 does: the last one tells who waits for the memory. Then the
        // clip's reference, if it is this one's.
        unsafe {
            let pins = AtomicU32::from_ptr(self.node.pins());
            pins.fetch_sub(1, Ordering::AcqRel);
            if let Some(waits) = self.node.waits()
                && pins.load(Ordering::Acquire) == 0
            {
                AtomicU32::from_ptr(waits.freed()).fetch_add(1, Ordering::AcqRel);
                self.node.set_waits(None);
            }
            if let Some(mut owned) = self.owned {
                raw::engine_managed_release((&raw mut owned).cast());
            }
        }
    }
}

/// The records of a tree's clips.
///
/// # Safety
/// The tree is alive, on its thread.
unsafe fn states(tree: raw::NAryTree) -> impl Iterator<Item = (raw::AnimationState, raw::AnimationNode)> {
    // SAFETY: the caller's; a tree has `animation_count` records side by side, each with its node.
    unsafe {
        let (first, count) = (tree.animations(), read(tree.animation_count()) as usize);
        (0..count).map(move |at| {
            let state = first.expect("pose: a tree's records").at(at);
            (state, state.node().expect("pose: a record's node"))
        })
    }
}

/// One clip of an object as it plays.
struct Held {
    clip: PinnedClip,
    seconds: f32,
    weight: f32,
    layer: u32,
    parts: u32,
}

/// The clips of one object that play.
pub struct Clips(Vec<Held>);

impl Clips {
    /// # Safety
    /// As [`states`]' and [`PinnedClip::of`]'s.
    unsafe fn of(tree: raw::NAryTree, object: u32, resolver: Option<raw::EventFunctor>) -> Clips {
        // SAFETY: the caller's; a record's interval is one of its node's.
        let (most, clips) = unsafe {
            let most = read(tree.animation_count()) as usize;
            let clips = states(tree).filter(|(_, node)| read(node.animated_object()) == object).map(|(state, node)| {
                let intervals = node.intervals().expect("pose: a node's intervals");
                Held {
                    clip: PinnedClip::of(intervals.at(read(state.interval()) as usize), resolver),
                    seconds: read(state.clip_seconds()),
                    weight: read(state.weight()),
                    layer: read(node.layer()),
                    parts: read(node.parts()),
                }
            });
            (most, clips)
        };
        let mut held = Vec::with_capacity(most);
        held.extend(clips);
        Clips(held)
    }

    pub fn pose<'r>(&self, scales: Scales, room: &'r mut Room) -> Pose<'r, '_> {
        let playing = self.0.iter().map(|held| Playing {
            clip: held.clip.clip(),
            seconds: held.seconds,
            weight: held.weight,
            layer: held.layer,
            parts: held.parts,
        });
        Pose::new(playing, scales, room)
    }
}

impl skeleton::Skeleton for Skeleton<'_> {
    fn bone(&self, index: usize) -> Bone {
        let bone = self.record(index as u32).expect("pose: a bone of the skeleton");
        // SAFETY: a record of a live skeleton, which nothing changes after it is made (add_bone 0x3ACDA0).
        unsafe {
            Bone {
                children: match (bone.children(), bone.children_end()) {
                    (Some(first), Some(end)) => self.number(first)..self.number(end),
                    _ => Range::default(),
                },
                parts: read(bone.parts()),
                track: read(bone.track()),
                computed_for: Readers(read(bone.computed_layers())),
            }
        }
    }

    fn parent(&self, index: usize) -> Option<usize> {
        // SAFETY: as in `bone`.
        unsafe { self.record(index as u32).expect("pose: a bone of the skeleton").parent() }.map(|bone| self.number(bone))
    }
}

impl Skeleton<'_> {
    fn number(&self, of: raw::SkeletonBone) -> usize {
        let root = self.record(0).expect("pose: a skeleton's root");
        of.index_from(root).expect("pose: a bone of the same skeleton")
    }
}

/// The matrices the game has room for: one for each bone but the root.
///
/// # Safety
/// `matrices` has room for them, nobody else's while the question is answered.
unsafe fn room<'t>(matrices: *mut f32, skeleton: &Skeleton<'t>) -> &'t mut [Matrix] {
    let count = skeleton.bone_count() as usize - 1;
    // SAFETY: the caller's; a matrix is sixteen floats.
    unsafe { core::slice::from_raw_parts_mut(matrices.cast(), count) }
}

/// A question of every bone of an object.
pub struct Bones<'t> {
    pub clips: Clips,
    pub skeleton: Skeleton<'t>,
    pub readers: Readers,
    pub scales: Scales,
    pub matrices: &'t mut [Matrix],
}

fn scales(scaled: bool) -> Scales {
    if scaled { Scales::Mixed } else { Scales::Left }
}

impl<'t> Bones<'t> {
    /// Asked against the object.
    pub fn against_object(ctx: &'t Context<'_>) -> Bones<'t> {
        use site::pose_against_object as at;
        // SAFETY: at compute_bones_matrices' start: a live tree, its asker's arguments and room, on its thread.
        unsafe {
            let told = at::arguments(ctx).expect("pose: the arguments");
            let skeleton = Skeleton::at(ctx, told.skeleton().expect("pose: a skeleton"));
            Bones {
                clips: Clips::of(at::tree(ctx).expect("pose: a tree"), read(told.object()), told.resolver()),
                readers: Readers(read(told.readers())),
                scales: scales(ctx.reg(Reg::Eax) as u8 != 0),
                matrices: room(told.matrices(), &skeleton),
                skeleton,
            }
        }
    }

}

/// The render caller has already made room for these bones. Some entries
/// may not have been written yet. Only offer indexed writes, never reads.
pub struct LocalMatrices<'t> {
    first: *mut Matrix,
    count: usize,
    _borrow: core::marker::PhantomData<&'t mut [Matrix]>,
}

impl LocalMatrices<'_> {
    pub fn write(&mut self, index: usize, matrix: Matrix) {
        assert!(index < self.count);
        for (at, row) in matrix.0.into_iter().enumerate() {
            // SAFETY: the caller provided count matrices exclusively for this
            // query. Write only the entry the traversal requested. By rows it
            // is four moves; the whole would be a call to copy so many bytes.
            unsafe { self.first.add(index).cast::<[f32; 4]>().add(at).write_unaligned(row) };
        }
    }
}

/// Defer resource resolution until it is known that the pose must be mixed.
pub struct LocalBones<'t> {
    ctx: &'t Context<'t>,
    tree: raw::NAryTree,
    resolver: Option<raw::EventFunctor>,
    arguments: raw::LocalBonesArguments,
    skeleton: Skeleton<'t>,
    readers: Readers,
    scales: Scales,
    pub out: LocalMatrices<'t>,
}

impl<'t> LocalBones<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Self {
        use site::pose_against_parents as at;
        // SAFETY: the local pose entry has a live tree, skeleton, optional
        // resolver and space for one matrix per non-root bone until return.
        unsafe {
            let arguments = at::arguments(ctx).expect("pose: the arguments");
            let skeleton = Skeleton::at(ctx, arguments.skeleton().expect("pose: a skeleton"));
            Self {
                ctx,
                tree: at::tree(ctx).expect("pose: a tree"),
                resolver: at::resolver(ctx),
                arguments,
                readers: Readers(read(arguments.readers())),
                scales: scales(read(arguments.scaled()) != 0),
                out: LocalMatrices {
                    first: arguments.matrices().cast(),
                    count: skeleton.bone_count() as usize - 1,
                    _borrow: core::marker::PhantomData,
                },
                skeleton,
            }
        }
    }

    fn clips(&self) -> Clips {
        // SAFETY: the original request keeps its tree, records and resolver
        // alive throughout this hook, including when a cache entry expires.
        unsafe { Clips::of(self.tree, read(self.arguments.object()), self.resolver) }
    }

    /// Resolve once and write each requested local matrix only once. The picture's bones are worked out the faster way.
    pub fn mix(&mut self, mut record: impl FnMut(usize, Matrix)) {
        let clips = self.clips();
        let write = |at, matrix| {
            self.out.write(at, matrix);
            record(at, matrix);
        };
        in_a_room(self.ctx.thread(), |room| {
            let mut pose = clips.pose(self.scales, room);
            if self.readers == Readers::PICTURE {
                pose.for_each_shown(&self.skeleton, self.readers, write);
            } else {
                pose.for_each_local(&self.skeleton, self.readers, write);
            }
        });
    }

    pub fn count(&self) -> usize {
        self.out.count
    }

    /// The one render call allowed to reuse a local pose. Check the stack
    /// chain before interpreting the generic animated object as a player.
    pub fn drawing(&self) -> Option<Draw> {
        let ctx = self.ctx;
        if self.readers != Readers::PICTURE || self.scales != Scales::Left {
            return None;
        }
        // SAFETY: ESP points to this function's return address. Each check
        // proves the identity and EBP layout of the next frame before reading it.
        let player = unsafe {
            if read(self.arguments.return_to()) != raw::image::LOCAL_BONES_RETURN {
                return None;
            }
            let frame = site::pose_against_parents::caller(ctx)?;
            if read(frame.return_to()) != raw::image::USER_BONES_RETURN
                || read(frame.count()) as usize != self.out.count
                || read(frame.parent()?.return_to()) != raw::image::ITEM_BONES_RETURN
            {
                return None;
            }
            Player::of(ctx, self.arguments.user())?
        };
        let place = Place::new(u32::from(player.place()))?;
        if !player.inserted() || !player.alive() || player.not_seen() || player.switching() {
            return None;
        }
        // SAFETY: mt_draw holds the player, its item and its model during
        // this call. A camera handler also excludes a spectated player.
        let (item, model, time) = unsafe {
            if player.this.camera_handler().is_some() {
                return None;
            }
            (ItemId::of(player.this.held_item()?), player.this.model()?.address(), GameTime(read(self.tree.actual_time())))
        };
        let key = DrawKey {
            player: player.id(),
            spawn: player.spawned(),
            item,
            model,
            skeleton: self.skeleton.id(),
            count: self.out.count,
        };
        Some(Draw { place, key, time, feet: player.feet() })
    }
}

/// Identities are compared only. No engine reference outlives the draw.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DrawKey {
    player: PlayerId,
    spawn: u32,
    item: ItemId,
    model: u32,
    skeleton: SkeletonId,
    count: usize,
}

#[cfg(test)]
impl DrawKey {
    pub fn for_test(spawn: u32) -> Self {
        Self {
            player: PlayerId::for_test(42),
            spawn,
            item: ItemId::named(7),
            model: 4,
            skeleton: SkeletonId::for_test(1),
            count: 69,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Draw {
    pub place: Place,
    pub key: DrawKey,
    pub time: GameTime,
    pub feet: [f32; 3],
}

/// One world frame, after movement and before any player draw job.
pub struct DrawFrame {
    pub game: MatchId,
    pub local: Option<Place>,
    pub elapsed: u32,
}

impl DrawFrame {
    pub fn at(ctx: &Context<'_>) -> Option<Self> {
        let world = GameWorld::at_after_move(ctx)?;
        // SAFETY: at this site the world tick's EBP frame is still live.
        let elapsed = unsafe {
            let frame = site::game_world_after_move::frame(ctx)?;
            if read(frame.paused()) != 0 {
                return None;
            }
            read(frame.step())
        };
        let client = world.network_client()?;
        Some(Self { game: client.match_id()?, local: client.local_place().and_then(|n| Place::new(u32::from(n))), elapsed })
    }
}

/// Matrices against their parents, to be made matrices against the object.
pub struct Joined<'t> {
    pub skeleton: Skeleton<'t>,
    pub readers: Readers,
    pub matrices: &'t mut [Matrix],
}

impl<'t> Joined<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Joined<'t> {
        // SAFETY: at convert_to_object_matrices' start: its asker's skeleton and matrices.
        unsafe {
            let told = site::pose_joined::arguments(ctx).expect("pose: the arguments");
            let skeleton = Skeleton::at(ctx, told.skeleton().expect("pose: a skeleton"));
            let readers = Readers(ctx.reg(Reg::Eax) as u8);
            Joined { readers, matrices: room(told.matrices(), &skeleton), skeleton }
        }
    }
}

/// A question of one bone of a player.
pub struct OneBone<'t> {
    /// None for a player with no clips yet.
    pub clips: Option<Clips>,
    pub skeleton: Skeleton<'t>,
    pub bone: usize,
    matrix: *mut f32,
}

impl<'t> OneBone<'t> {
    pub fn of(ctx: &'t Context<'_>) -> OneBone<'t> {
        use site::pose_of_bone as at;
        // SAFETY: at compute_bone_matrix' start: a live player's clips, a bone of the skeleton that is given.
        unsafe {
            let told = at::arguments(ctx).expect("pose: the arguments");
            let tree = at::clips(ctx).expect("pose: whose clips").tree();
            let skeleton = Skeleton::at(ctx, told.skeleton().expect("pose: a skeleton"));
            let root = skeleton.record(0).expect("pose: a skeleton's root");
            let bone = at::bone(ctx).and_then(|bone| bone.index_from(root)).expect("pose: a bone of the skeleton");
            let clips = tree.map(|tree| Clips::of(tree, read(told.object()), told.resolver()));
            OneBone { clips, skeleton, bone, matrix: told.matrix() }
        }
    }

    pub fn answer(self, matrix: Matrix) {
        // SAFETY: the asker's room for one matrix.
        unsafe { self.matrix.cast::<Matrix>().write_unaligned(matrix) };
    }
}

/// Where the clips of a tree have brought an object, and the answer in the asker's room.
pub fn stands(ctx: &mut Context<'_>) {
    // SAFETY: at get_object_transform's start: a live tree, one of its objects and room for a matrix, on its thread.
    let answer = unsafe {
        let told = site::pose_stands::arguments(ctx).expect("pose: the arguments");
        let matrix = place_of(told.tree().expect("pose: a tree"), read(told.object()));
        let room = told.matrix();
        room.cast::<Matrix>().write_unaligned(matrix);
        room as usize as u32
    };
    ctx.set_reg(Reg::Eax, answer);
}

/// Where the clips have brought an object: how far they have moved it from where it was set.
///
/// # Safety
/// The tree is alive and has the object, on its thread.
pub(super) unsafe fn place_of(tree: raw::NAryTree, object: u32) -> Matrix {
    // SAFETY: the caller's; the tree's holders lie side by side, and so do its clips' records.
    unsafe {
        let holders = tree.objects().expect("pose: a tree's objects");
        let holder = (0..read(tree.object_count()) as usize)
            .map(|at| holders.at(at))
            .find(|holder| read(holder.object()) == object)
            .expect("pose: an object of the tree");
        let set = holder.stands().cast::<Matrix>().read_unaligned();
        if tree.animations().is_none() {
            return set;
        }
        // Consume one root under one pin. There is no need to allocate a
        // list of all the resources or keep the preceding ones pinned.
        let moved = states(tree)
            .filter(|(_, node)| read(node.animated_object()) == object && read(node.moves_object()) != 0)
            .filter_map(|(state, node)| {
                let intervals = node.intervals().expect("pose: a node's intervals");
                let pin = PinnedClip::of(intervals.at(read(state.interval()) as usize), None);
                let clip = pin.clip();
                if clip.kind() != Kind::Moves {
                    return None;
                }
                let place = Vec3::from_array(floats(state.gathered()));
                let moved = if read(state.gathers()) != 0 {
                    Moved::Gathered(place)
                } else {
                    Moved::Since { clip, seconds: read(state.clip_seconds()), start: place }
                };
                Some((moved.place(), read(state.weight())))
            });
        Matrix::at(together(moved)).then(&set)
    }
}
