//! The unlit draw lists in stage_particles::execute. Each has 0x3000
//! bytes of inline storage immediately after its three pointers. The
//! entries live only for this invocation on the render thread.

use core::mem::MaybeUninit;

use crate::raw;
use super::Context;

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
