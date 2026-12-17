//! Boundary between the startup region enumerator and the OS.
use super::{Context, world::read};
use crate::raw;

/// Free range already accepted by the engine's MEM_FREE and minimum-size checks.
pub(crate) fn region_bounds(ctx: &Context<'_>) -> Option<(u32, u64)> {
    // SAFETY: this generated site frame describes the live VirtualQuery result
    // and the minimum region size in iterate_regions<regions_filler>.
    unsafe {
        let frame = raw::site::memory_free_region::frame(ctx)?;
        Some((
            read(frame.base()),
            u64::from(read(frame.minimum_low())) | u64::from(read(frame.minimum_high())) << 32,
        ))
    }
}

/// The resource arenas' floor in bytes, the argument
/// calculate_desirable_resource_arenas sizes them against.
pub(crate) fn resource_floor(ctx: &Context<'_>) -> Option<u64> {
    // SAFETY: this generated site frame is calculate_desirable_resource_arenas'
    // own, on the main thread at the process's start; its argument words.
    unsafe {
        let frame = raw::site::memory_resource_cap::frame(ctx)?;
        Some(u64::from(read(frame.floor_low())) | u64::from(read(frame.floor_high())) << 32)
    }
}

/// Tests only the last block of a 32-bit large-address-aware process. Reserve
/// without committing pages, then immediately return the reservation to the OS.
pub(crate) fn can_reserve_top_block() -> bool {
    const MEM_RESERVE: u32 = 0x2000;
    const MEM_RELEASE: u32 = 0x8000;
    const PAGE_NOACCESS: u32 = 1;
    // SAFETY: VirtualAlloc validates the requested address. A non-null result
    // is a new reservation owned by this call, never dereferenced.
    let reservation = unsafe {
        (raw::engine_virtual_alloc)(
            crate::startup_memory::TOP_BLOCK as usize as *mut _,
            crate::startup_memory::GRANULARITY,
            MEM_RESERVE,
            PAGE_NOACCESS,
        )
    };
    if reservation.is_null() {
        return false;
    }
    // SAFETY: this is the base returned by VirtualAlloc immediately above.
    unsafe { (raw::engine_virtual_free)(reservation, 0, MEM_RELEASE) != 0 }
}
