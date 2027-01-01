//! The unlit draw lists in stage_particles::execute. Each has 0x3000
//! bytes of inline storage immediately after its three pointers. The
//! entries live only for this invocation on the render thread.

use core::mem::MaybeUninit;

use crate::raw;
use super::world::{floats, read};
use super::{Context, Lock, Thread};

// The engine copies three words at 0x14CA25..0x14CA30. Only the low
// byte of word 3 need be initialized. Move the padding opaquely.
type Entry = MaybeUninit<[u8; 12]>;

const LIMIT: usize = 1024;

fn count(list: raw::ParticleDrawList) -> Option<usize> {
    // SAFETY: the three pointers of a list in the current stage's frame.
    let (begin, end, limit) = unsafe { (list.begin(), list.end(), list.limit()) };
    let bytes = end.addr().checked_sub(begin.addr())?;
    if begin.addr() != list.address() as usize + 12
        || limit != begin.wrapping_add(LIMIT * size_of::<Entry>())
        || bytes > LIMIT * size_of::<Entry>() || !bytes.is_multiple_of(size_of::<Entry>())
    {
        return None;
    }
    Some(bytes / size_of::<Entry>())
}

/// The reverse split appends each group nearest first. Both draw loops
/// walk forward. Reverse each group once, preserving the split itself.
pub(crate) fn back_to_front(ctx: &Context<'_>) {
    // SAFETY: the partition site holds the live stack frame after the
    // last write to both lists, before any render_particle_entries.
    let Some(frame) = (unsafe { raw::site::particles_partitioned::frame(ctx) }) else { return };
    // SAFETY: the two disjoint lists the stage just filled.
    let groups = unsafe { [frame.far(), frame.near()] };
    for list in groups {
        if let Some(len) = count(list).filter(|n| *n > 1) {
            // SAFETY: count bounded the extent to the unique inline
            // array. Only this hook accesses it while the stage waits.
            let entries = unsafe { core::slice::from_raw_parts_mut(list.begin().cast::<Entry>(), len) };
            entries.reverse();
        }
    }
}

/// `particle_draw_stage.pass` of the stage after the distortion (slot 20).
pub(crate) const AFTER_DISTORTION: u32 = 1;

/// What the stage knows of an emitter it draws.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    /// Its box, world.
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// From the eye, squared: what the stage sorts by.
    pub distance_squared: f32,
    /// Drawn into the lit particles' target, resolved between the two unlit lists.
    pub lit: bool,
}

/// The entries of a list; none of one that is not laid out as the stage's.
///
/// # Safety
/// A list of the stage's frame at the partition site.
unsafe fn entries<'a>(list: raw::ParticleDrawList) -> Option<&'a mut [Entry]> {
    let len = count(list)?;
    // SAFETY: count bounded the extent to the list's own storage, which only the caller's hook touches while the stage waits.
    Some(unsafe { core::slice::from_raw_parts_mut(list.begin().cast::<Entry>(), len) })
}

fn seen(entry: &Entry) -> Option<Seen> {
    // SAFETY: the stage wrote the entry's emitter, its distance and the lit byte (0x14C491..0x14C4BF);
    // the emitter is the scene's, alive for the frame.
    unsafe {
        let entry = raw::ParticleDrawEntry::at_address(entry.as_ptr() as usize as u32)?;
        let emitter = entry.emitter()?;
        Some(Seen {
            low: floats(emitter.box_low()),
            high: floats(emitter.box_high()),
            distance_squared: read(entry.distance_squared()),
            lit: read(entry.lit()) != 0,
        })
    }
}

/// At `particles.partitioned`: every entry of the stage, lit and unlit.
pub(crate) fn for_each(ctx: &Context<'_>, mut each: impl FnMut(Seen)) {
    // SAFETY: the partition site's frame; its list of all entries is whole (0x14C4D7).
    let Some(frame) = (unsafe { raw::site::particles_partitioned::frame(ctx) }) else { return };
    // SAFETY: that list.
    for entry in unsafe { entries(frame.all()) }.into_iter().flatten() {
        if let Some(entry) = seen(entry) {
            each(entry);
        }
    }
}

/// The entries a stage held back at its partition, and the stage, by its
/// address, for [`draw_held`].
struct Held {
    stage: u32,
    entries: [Entry; LIMIT],
    len: usize,
}

static HELD: Lock<Held> = Lock::new(Held { stage: 0, entries: [MaybeUninit::uninit(); LIMIT], len: 0 });

/// At `particles.partitioned`: the entries of the stage's two unlit lists
/// that `later` names leave them, in their order, and are kept for
/// [`draw_held`]. What an earlier stage held and nothing drew is forgotten.
pub(crate) fn hold_back(ctx: &Context<'_>, later: impl Fn(&Seen) -> bool) {
    // SAFETY: the partition site's frame and stage.
    let Some((frame, stage)) = (unsafe { raw::site::particles_partitioned::frame(ctx).zip(raw::site::particles_partitioned::stage(ctx)) }) else { return };
    HELD.with(ctx.thread(), |held| {
        held.stage = stage.address();
        held.len = 0;
        // SAFETY: the two disjoint lists the stage just filled.
        for list in unsafe { [frame.far(), frame.near()] } {
            // SAFETY: one of them.
            let Some(entries) = (unsafe { entries(list) }) else { continue };
            let mut kept = 0;
            for at in 0..entries.len() {
                if seen(&entries[at]).is_some_and(|entry| later(&entry)) {
                    // Both lists together are no more than the stage's entries, LIMIT at most.
                    held.entries[held.len] = entries[at];
                    held.len += 1;
                } else {
                    entries[kept] = entries[at];
                    kept += 1;
                }
            }
            // SAFETY: the list's end, within its storage: the kept entries are its first ones.
            unsafe { list.set_end(list.begin().wrapping_add(kept * size_of::<Entry>())) };
        }
    });
}

/// $user$generic0, the scene.
const SCENE: usize = 55;

/// Draws what [`hold_back`] kept as the stage draws a list of its own
/// (0x14C75F..0x14C808): over the scene, under the frame's depth. On the
/// render thread, in the frame the stage held them in.
pub(crate) fn draw_held(thread: &Thread) {
    HELD.with(thread, |held| {
        let len = core::mem::take(&mut held.len);
        if len == 0 {
            return;
        }
        let begin = held.entries.as_mut_ptr() as usize as u32;
        let end = begin + (len * size_of::<Entry>()) as u32;
        // A list's three words: its begin, its end, the end of its room.
        let mut list = [begin, end, end];
        // SAFETY: the stage that held them, alive as its renderer; its frame's
        // context and targets; the list is laid out as the stage's own, of
        // entries the stage made this frame. The targets and the depth-stencil
        // as the stage binds them for its lists (0x14C5AF..0x14C62B), let go
        // as it lets them go (0x14C853..0x14C875).
        unsafe {
            let Some(stage) = raw::ParticleDrawStage::at_address(held.stage) else { return };
            let Some((context, backend)) = stage.context().zip(raw::image::backend_global().backend()) else { return };
            let target = context.targets().and_then(|table| table.places().at(SCENE).target());
            raw::engine_set_render_targets(target, None, None, None, Some(backend));
            core::ptr::write(backend.depth_stencil(), read(backend.base_depth_stencil()));
            core::ptr::write(backend.depth_stencil_dirty(), 1);
            raw::engine_render_particle_entries(raw::ParticleDrawList::at_address(list.as_mut_ptr() as usize as u32), Some(stage), 0);
            raw::engine_reset_render_targets(Some(backend));
            core::ptr::write(backend.depth_stencil(), read(backend.base_depth_stencil()));
            core::ptr::write(backend.depth_stencil_dirty(), 1);
        }
    });
}
