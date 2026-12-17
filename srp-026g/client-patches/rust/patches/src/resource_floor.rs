//! Patch 413: the resource arenas are their floor on every PC (README "The
//! resource arenas at their floor").
//!
//! The engine sizes the resource arenas from the address space left after
//! the fixed arenas, less the video memory the adapter reports
//! (`calculate_desirable_resource_arenas` 0xE8DC0). A card of 2 GiB leaves
//! them at the floor, `minimum_resources_memory_size` (768 MiB), and the rest
//! to the video driver; an adapter reporting 512 MiB (an integrated GPU's)
//! gets 1.8 GiB of arenas and leaves the driver 0.5 GiB, too little to
//! create the renderer's shaders (E_OUTOFMEMORY at the start). The engine's
//! own cap, `-max_resources_size` (raised to the floor), is the floor when
//! the command line gives none; a value given still sets it.
#![forbid(unsafe_code)]

use crate::vostok::{startup_arenas, Context, Flow, NoExit, Reg};

/// The cap when `-max_resources_size` is absent: the floor, where the
/// engine had none (its `or ebx,-1` / `or ebp,-1`, skipped).
pub fn on_cap_unset(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(floor) = startup_arenas::resource_floor(ctx) else {
        return Flow::Continue;
    };
    ctx.set_reg(Reg::Ebx, floor as u32);
    ctx.set_reg(Reg::Ebp, (floor >> 32) as u32);
    Flow::Skip
}
