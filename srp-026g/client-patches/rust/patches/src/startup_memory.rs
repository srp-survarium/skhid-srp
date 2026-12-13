//! Keep the resource allocator's region list consistent with what the OS can reserve.
#![forbid(unsafe_code)]
use crate::vostok::{Context, Flow, Reg, StartupMemoryOnRegionExit, startup_arenas};

// 32-bit WoW64 can report free memory up to FFFF0000 but reject an explicit
// reservation crossing FFFE0000. Other systems can use the entire reported range.
pub(crate) const TOP_BLOCK: u32 = u32::MAX - (2 * GRANULARITY - 1);
pub(crate) const GRANULARITY: u32 = 64 * 1024;

pub fn on_region(ctx: &mut Context<'_>) -> Flow<StartupMemoryOnRegionExit> {
    let size = ctx.reg(Reg::Ecx);
    if ctx.reg(Reg::Ebp) != GRANULARITY || size < GRANULARITY {
        return Flow::Continue;
    }
    let Some((base, minimum)) = startup_arenas::region_bounds(ctx) else {
        return Flow::Continue;
    };
    if base.checked_add(size) != Some(TOP_BLOCK + GRANULARITY)
        || startup_arenas::can_reserve_top_block()
    {
        return Flow::Continue;
    }
    let usable = size - GRANULARITY;
    if usable == 0 || u64::from(usable) < minimum {
        return Flow::Exit(StartupMemoryOnRegionExit::Next);
    }
    ctx.set_reg(Reg::Ecx, usable);
    Flow::Continue
}
