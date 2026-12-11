//! The sun cascades' cache as stage_shadow_direct::execute (0x172E30;
//! renderer-026g.md 4.5) scrolls, clears and copies it back, for patch 230
//! (shadow_cache_kept). The render thread's.
//!
//! Each frame, for each cascade i: the scroll draws the frame's map from the
//! cache moved by the cascade's scroll (`shadow_direct.scroll`), the cache is
//! cleared (`shadow_direct.cache_clear`), the static casters new to the
//! cascade are drawn into the map (`shadow_direct.static_draw`), and the map
//! is copied back into the cache (`shadow_direct.cache_copy`, CopyResource
//! from feature level 10_1 with the switch at 0xA71AFD); then the moving
//! casters are drawn into the map.

use super::context::{Context, Reg};
use super::world::{floats, read};
use crate::raw;

/// A cascade, 0..4 (`m_num_shadow_cascades` is at most 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cascade(u8);

impl Cascade {
    pub const COUNT: usize = 4;

    fn of(index: u32) -> Option<Cascade> {
        (index < Self::COUNT as u32).then_some(Cascade(index as u8))
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }

    #[cfg(test)]
    pub fn test(index: u8) -> Cascade {
        Cascade::of(u32::from(index)).expect("a cascade")
    }
}

/// The stage's slot array +80BFCh (maps) and +80C0Ch (caches): a slot's cascade.
fn cascade_of(stage: raw::StageShadowDirect, slot: u32, array: u32) -> Option<Cascade> {
    let offset = slot.checked_sub(stage.address().checked_add(array)?)?;
    if offset % 4 != 0 {
        return None;
    }
    Cascade::of(offset / 4)
}

/// Whether the stage copies its cascades back with CopyResource this frame
/// (0x1739BD..0x1739D4): feature level 10_1 or above and the switch on.
fn copies_back() -> bool {
    // SAFETY: the render device's global, a pointer the game sets once, and
    // its feature level (written at its creation); the switch is an image byte.
    unsafe {
        let level = raw::image::device_global().device().map(|device| read(device.feature_level()));
        let switch = read(raw::image::CSM_COPY_BACK_BY_COPY as usize as *mut u8);
        level.is_some_and(|level| level >= 0xA100) && switch != 0
    }
}

/// The cascade the scroll at `shadow_direct.scroll` draws, and whether its
/// map is its cache unmoved this frame: its scroll 0 on every axis and the
/// cache copied back with CopyResource.
pub fn scroll(ctx: &Context<'_>) -> Option<(Cascade, bool)> {
    // SAFETY: the site's EBX is the cascade's slot in the stage executing
    // (+80BFCh + 4 x i) and ESP the loop's frame, its [esp+20h] that stage and
    // [esp+34h] the three floats the loop wrote for the copy's constant.
    let (stage, slot, scroll) = unsafe {
        let frame = raw::site::shadow_direct_scroll::frame(ctx)?;
        let slot = raw::site::shadow_direct_scroll::slot(ctx)?;
        (frame.stage()?, slot, floats::<3>(frame.scroll()))
    };
    let cascade = cascade_of(stage, slot.address(), 0x80BFC)?;
    // -0.0 is 0: the copy's add and subtract of it are the identity
    Some((cascade, scroll.iter().all(|&axis| axis == 0.0) && copies_back()))
}

/// The scroll's draw of an unmoved cascade as a copy: CopyResource of the
/// cache's texture into the map's, and ESI 1 as the draw's span leaves it
/// (`shadow_direct.scroll`'s `copied` exit). False, nothing done, when a
/// texture is missing: the draw then runs.
pub fn copy_cache_into_map(ctx: &mut Context<'_>) -> bool {
    // SAFETY: the slot's map and cache are the stage's for its life, their
    // textures' resources two D16 textures of one size (the copy-back copies
    // them with CopyResource the other way, 0x173A3C); the immediate context
    // is the render thread's, this one's.
    let copied = unsafe {
        let Some(slot) = raw::site::shadow_direct_scroll::slot(ctx) else { return false };
        let resource = |target: Option<raw::ShadowTarget>| target?.texture()?.hw_resource();
        let (Some(map), Some(cache)) = (resource(slot.map()), resource(slot.cache())) else { return false };
        let Some(context) = raw::image::device_global().device().and_then(|device| device.context()) else {
            return false;
        };
        raw::engine_context_copy_resource(Some(context), Some(map), Some(cache));
        true
    };
    if copied {
        ctx.set_reg(Reg::Esi, 1);
    }
    copied
}

/// The cascade whose cache the clear (`shadow_direct.cache_clear`) or the
/// copy-back (`shadow_direct.cache_copy`) is at.
pub fn cache_cascade(ctx: &Context<'_>, site: CacheSite) -> Option<Cascade> {
    // SAFETY: the site's ESI is the cache's slot (+80C0Ch + 4 x i) of the
    // stage at its frame's [esp+20h]; only addresses are compared.
    let (stage, slot) = unsafe {
        match site {
            CacheSite::Clear => (
                raw::site::shadow_direct_cache_clear::frame(ctx)?.stage()?,
                raw::site::shadow_direct_cache_clear::slot(ctx)?.address(),
            ),
            CacheSite::Copy => (
                raw::site::shadow_direct_cache_copy::frame(ctx)?.stage()?,
                raw::site::shadow_direct_cache_copy::slot(ctx)?.address(),
            ),
        }
    };
    cascade_of(stage, slot, 0x80C0C)
}

/// The two cache sites.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheSite {
    Clear,
    Copy,
}

/// The cascade the static casters are drawn into at `shadow_direct.static_draw`.
pub fn static_draw_cascade(ctx: &Context<'_>) -> Option<Cascade> {
    Cascade::of(ctx.reg(Reg::Ebx))
}
