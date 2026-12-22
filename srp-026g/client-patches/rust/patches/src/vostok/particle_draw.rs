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


/// Resolve lit particles before any unlit emitter which has lit emitters
/// on both sides. The engine has already appended such entries to the
/// front of far, nearest first. Keep that traversal order across the cut.
pub(crate) fn resolve_before_mixed(ctx: &Context<'_>) {
    use raw::site::particles_partitioned as site;

    // SAFETY: the partition hook owns this frame in stage_particles::execute.
    let Some(stage) = (unsafe { site::stage(ctx) }) else { return };
    // SAFETY: the stage is live. Only pass 1 resolves the lit target.
    if unsafe { stage.pass().read_volatile() } != 1 {
        return;
    }
    // SAFETY: ESP here is the stage's live, post-partition frame.
    let Some(frame) = (unsafe { site::frame(ctx) }) else { return };
    // SAFETY: three disjoint vectors in the same frame.
    let (all, near, far) = unsafe { (frame.all(), frame.near(), frame.far()) };
    let (Some(total), Some(n), Some(f)) = (count(all), count(near), count(far)) else { return };
    if f == 0 || total < n + f + 2 {
        return; // fewer than two lit emitters, or no unlit entries before the resolve
    }

    // Every entry before the first lit one is unlit and behind all lights.
    // If the first f are all unlit, the split already has that property.
    // SAFETY: count bounded all three arrays and n + f is at most total.
    let first = unsafe { all.begin() };
    let Some(keep) = (0..f).find(|i| {
        // SAFETY: the stage wrote the lit byte at +8 of each 12-byte entry.
        unsafe { first.add(i * size_of::<Entry>() + 8).read() != 0 }
    }) else { return };
    let moved = f - keep;
    // SAFETY: the exclusive inline arrays have LIMIT slots each. Include
    // room after the near tail for the prefix, keeping padding unobserved.
    let to = unsafe { core::slice::from_raw_parts_mut(near.begin().cast::<Entry>(), n + moved) };
    // SAFETY: the far list is disjoint and contains exactly f entries.
    let from = unsafe { core::slice::from_raw_parts_mut(far.begin().cast::<Entry>(), f) };
    to[n..].copy_from_slice(&from[..moved]);
    from.copy_within(moved.., 0);
    // SAFETY: these are now the ends of the initialized portions of the
    // two inline arrays. No code can see an intermediate partition.
    unsafe { near.set_end(to.as_mut_ptr().add(n + moved).cast()) };
    // SAFETY: the suffix of length keep now starts at the old far begin.
    unsafe { far.set_end(from.as_mut_ptr().add(keep).cast()) };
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
