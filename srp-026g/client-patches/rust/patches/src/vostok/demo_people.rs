//! What `srp_demo late` (demo_zone/late.rs; docs/notes/anomaly-demos.md) needs of player::mt_draw 0x2474A0 beside its
//! bones ([`DrawnBones`](super::draw::DrawnBones)): the held item's bones, the place the body's model has in the scene,
//! and memory of ours for the moments kept. Nothing here writes a player: only the draw's own arrays, and the renderer's
//! copy of a model's place.

use core::ffi::c_void;
use core::ops::{Deref, DerefMut};
use core::ptr::NonNull;

use weapon_modules::Affine;

use super::world::{ItemId, Player, floats, read, write_floats};
use super::{Context, Thread};
use crate::raw;

impl Player<'_> {
    /// Whether the camera is on it: one's own player, or the one watched.
    pub fn has_view(&self) -> bool {
        // SAFETY: the player is alive for the hook; only whether the pointer is 0 is read.
        unsafe { self.this.camera_handler() }.is_some()
    }

    /// Its model stands at `at` in the scene, whatever mt_draw's own command before said (render_model 0x1F3070, at
    /// 0x1F3105 with the player's transform). The player's transform stays.
    pub fn place_model(&self, at: &Affine) {
        let matrix = at.matrix();
        // SAFETY: the player's model and game world, the world's scene and its game's renderer: alive for the hook. The
        // command is asked for a model the scene holds alone, as render_model asks it, and copies the matrix.
        unsafe {
            let (Some(model), Some(world)) = (self.this.model(), self.this.game_world()) else { return };
            let reference = model.scene_ref();
            if reference.instance().is_none_or(|instance| read(instance.in_scene()) == 0) {
                return;
            }
            let Some(renderer) = world.game().and_then(|game| game.renderer()).and_then(|r| r.scene_renderer()) else { return };
            raw::engine_update_model(Some(renderer), Some(reference), Some(world.scene()), matrix.as_ptr(), matrix.as_ptr());
        }
    }
}

/// The held item's bones at `player_draw.bones` (mt_draw's stack array, in the item's own space): what it is drawn with
/// right after.
pub struct HeldBones<'t> {
    pub item: ItemId,
    bones: raw::Float4x4,
    count: u32,
    _thread: &'t Thread,
}

impl<'t> HeldBones<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<HeldBones<'t>> {
        use raw::site::player_draw_bones as site;
        // SAFETY: the context is this site's: the player mt_draw draws and its frame, whose array of the held item's
        // bones and its count are made (0x24760D, 0x247661, filled at 0x2476AB).
        unsafe {
            let (player, frame) = (site::player(ctx)?, site::frame(ctx)?);
            let item = ItemId::of(player.held_item()?);
            Some(HeldBones { item, bones: frame.item_bones()?, count: read(frame.item_bone_count()), _thread: ctx.thread() })
        }
    }

    pub fn count(&self) -> usize {
        self.count as usize
    }

    pub fn get(&self, index: usize) -> Affine {
        assert!(index < self.count(), "a bone of the held item");
        // SAFETY: a matrix of the array, below its count, for the draw.
        Affine::from_matrix(&unsafe { floats(self.bones.at(index).value()) })
    }

    pub fn set(&self, index: usize, bone: &Affine) {
        assert!(index < self.count(), "a bone of the held item");
        // SAFETY: as get; the draw's own array.
        unsafe { write_floats(self.bones.at(index).value(), bone.matrix()) }
    }
}

/// A row of values in pages of our own (VirtualAlloc), given back when dropped.
pub struct Shelf<T: Copy> {
    first: NonNull<T>,
    len: usize,
}

// SAFETY: the pages are this value's alone.
unsafe impl<T: Copy + Send> Send for Shelf<T> {}

impl<T: Copy> Shelf<T> {
    pub fn new(len: usize, value: T) -> Option<Shelf<T>> {
        let bytes = u32::try_from(len.checked_mul(size_of::<T>())?).ok().filter(|&bytes| bytes > 0)?;
        let first = NonNull::new(pages(bytes).cast::<T>())?;
        for index in 0..len {
            // SAFETY: inside the pages, `len` values of T long.
            unsafe { first.add(index).write(value) };
        }
        Some(Shelf { first, len })
    }
}

impl<T: Copy> Deref for Shelf<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        // SAFETY: `len` values, written by `new`, ours while this lives.
        unsafe { core::slice::from_raw_parts(self.first.as_ptr(), self.len) }
    }
}

impl<T: Copy> DerefMut for Shelf<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: as deref, borrowed by one alone.
        unsafe { core::slice::from_raw_parts_mut(self.first.as_ptr(), self.len) }
    }
}

impl<T: Copy> Drop for Shelf<T> {
    fn drop(&mut self) {
        #[cfg(not(test))]
        {
            const MEM_RELEASE: u32 = 0x8000;
            // SAFETY: the exe's import on the pages `new` was given, released once.
            unsafe { (raw::engine_virtual_free)(self.first.as_ptr().cast(), 0, MEM_RELEASE) };
        }
    }
}

/// Fresh pages of our own (aligned to 64 KiB), or null.
#[cfg(not(test))]
fn pages(bytes: u32) -> *mut c_void {
    const MEM_COMMIT: u32 = 0x1000;
    const MEM_RESERVE: u32 = 0x2000;
    const PAGE_READWRITE: u32 = 0x04;
    // SAFETY: the exe's import.
    unsafe { (raw::engine_virtual_alloc)(core::ptr::null_mut(), bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) }
}

/// The host's, never given back: a test has no exe.
#[cfg(test)]
fn pages(bytes: u32) -> *mut c_void {
    std::vec![0u128; (bytes as usize).div_ceil(16)].leak().as_mut_ptr().cast()
}
