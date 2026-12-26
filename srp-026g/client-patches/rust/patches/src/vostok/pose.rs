//! What the game asks of the clips that play: where the bones of an object are, and where the clips have brought it
//! (patch 560). The game's tree of clips is read once a question; the answer goes where the game wants it.

use alloc::vec::Vec;
use core::ops::Range;
use core::sync::atomic::{AtomicU32, Ordering};

use animation::clip::{Clip, Kind};
use animation::matrix::Matrix;
use animation::movement::{Moved, together};
use animation::pose::{Playing, Pose, Scales};
use animation::skeleton::{self, Bone, Readers};
use engine_math::Vec3;

use super::context::{Context, Reg};
use super::world::{Skeleton, floats, read};
use crate::raw::{self, site};

/// A clip whose bytes stay where they are while this lives.
struct PinnedClip {
    pinned: raw::PinnedResourceStorage,
    words: *const u32,
    count: usize,
}

impl PinnedClip {
    /// The clip an interval plays: its own, or for one that a world brought what `resolver` makes of its number.
    ///
    /// # Safety
    /// The interval is one of a live tree and the resolver one its asker gave, on the asker's thread.
    unsafe fn of(interval: raw::AnimationInterval, resolver: Option<raw::EventFunctor>) -> PinnedClip {
        // SAFETY: the caller's. Either way the resource comes with a reference that the pinned pointer takes.
        let resource = unsafe {
            match resolver.filter(|resolver| read(resolver.manager()) != 0) {
                Some(resolver) => {
                    let mut made = None::<raw::ManagedResource>;
                    raw::engine_resolve_clip(Some(resolver), (&raw mut made).cast(), read(interval.id()));
                    made.expect("pose: the clip of its number")
                }
                None => {
                    let clip = interval.clip().expect("pose: the clip of an interval");
                    AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
                    clip
                }
            }
        };
        let mut pinned = raw::PinnedResourceStorage::zeroed();
        let handle = pinned.handle();
        // SAFETY: a live resource with a reference for the pinned pointer, which is ours.
        let (bytes, count) = unsafe {
            raw::engine_pin_resource(Some(handle), Some(resource));
            (handle.bytes(), read(handle.count()))
        };
        PinnedClip { pinned, words: bytes.cast_const().cast(), count: count as usize / 4 }
    }

    fn clip(&self) -> Clip<'_> {
        // SAFETY: the resource's bytes, `count` words of them, which stay where they are and as they are while it is
        // pinned; the game keeps a resource's bytes at a multiple of four.
        Clip::new(unsafe { core::slice::from_raw_parts(self.words, self.count) })
    }
}

impl Drop for PinnedClip {
    fn drop(&mut self) {
        // SAFETY: filled by `of`, let go once.
        unsafe { raw::engine_unpin_resource(Some(self.pinned.handle())) };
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
        let clips = unsafe {
            states(tree).filter(|(_, node)| read(node.animated_object()) == object).map(|(state, node)| {
                let intervals = node.intervals().expect("pose: a node's intervals");
                Held {
                    clip: PinnedClip::of(intervals.at(read(state.interval()) as usize), resolver),
                    seconds: read(state.clip_seconds()),
                    weight: read(state.weight()),
                    layer: read(node.layer()),
                    parts: read(node.parts()),
                }
            })
        };
        Clips(clips.collect())
    }

    pub fn pose(&self, scales: Scales) -> Pose<'_> {
        let playing = self.0.iter().map(|held| Playing {
            clip: held.clip.clip(),
            seconds: held.seconds,
            weight: held.weight,
            layer: held.layer,
            parts: held.parts,
        });
        Pose::new(playing, scales)
    }
}

impl skeleton::Skeleton for Skeleton<'_> {
    fn bone(&self, index: usize) -> Bone {
        let bone = self.record(index as u32).expect("pose: a bone of the skeleton");
        let root = self.record(0).expect("pose: a skeleton's root");
        let number = |of: raw::SkeletonBone| of.index_from(root).expect("pose: a bone of the same skeleton");
        // SAFETY: a record of a live skeleton, which nothing changes after it is made (add_bone 0x3ACDA0).
        unsafe {
            Bone {
                parent: bone.parent().map(number),
                children: match (bone.children(), bone.children_end()) {
                    (Some(first), Some(end)) => number(first)..number(end),
                    _ => Range::default(),
                },
                parts: read(bone.parts()),
                track: read(bone.track()),
                computed_for: Readers(read(bone.computed_layers())),
            }
        }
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

    /// Asked against each bone's parent.
    pub fn against_parents(ctx: &'t Context<'_>) -> Bones<'t> {
        use site::pose_against_parents as at;
        // SAFETY: at compute_bones_local_matrices' start, as above.
        unsafe {
            let told = at::arguments(ctx).expect("pose: the arguments");
            let skeleton = Skeleton::at(ctx, told.skeleton().expect("pose: a skeleton"));
            Bones {
                clips: Clips::of(at::tree(ctx).expect("pose: a tree"), read(told.object()), at::resolver(ctx)),
                readers: Readers(read(told.readers())),
                scales: scales(read(told.scaled()) != 0),
                matrices: room(told.matrices(), &skeleton),
                skeleton,
            }
        }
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
unsafe fn place_of(tree: raw::NAryTree, object: u32) -> Matrix {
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
        let clips: Vec<_> = states(tree)
            .filter(|(_, node)| read(node.animated_object()) == object && read(node.moves_object()) != 0)
            .map(|(state, node)| {
                let intervals = node.intervals().expect("pose: a node's intervals");
                (state, PinnedClip::of(intervals.at(read(state.interval()) as usize), None))
            })
            .collect();
        let moved = clips.iter().filter(|(_, clip)| clip.clip().kind() == Kind::Moves).map(|(state, clip)| {
            let place = Vec3::from_array(floats(state.gathered()));
            let moved = if read(state.gathers()) != 0 {
                Moved::Gathered(place)
            } else {
                Moved::Since { clip: clip.clip(), seconds: read(state.clip_seconds()), start: place }
            };
            (moved, read(state.weight()))
        });
        Matrix::at(together(moved)).then(&set)
    }
}
