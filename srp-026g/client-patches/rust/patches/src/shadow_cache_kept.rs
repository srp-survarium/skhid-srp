//! Patch 230: a sun cascade that did not move keeps its cache (renderer-026g.md 4.5).
//!
//! stage_shadow_direct::execute keeps each cascade's static casters from
//! frame to frame (r_use_csm_scrolling): it draws the frame's map from the
//! cache moved by the cascade's scroll (copy_shadow_map, a draw writing
//! depth), clears the cache, draws the static casters new to the cascade into
//! the map and copies the map back into the cache (CopyResource), before the
//! moving casters. A cascade whose scroll is 0 (it did not move a texel) gets
//! its map as the cache's copy: the draw with a 0 offset writes every texel
//! as it reads it. Its map is now made with CopyResource instead of the draw,
//! and its cache is neither cleared nor copied back when no static caster
//! was drawn into the map that frame: the cache already holds the map. A
//! cascade that moved, or that drew a static caster, does as before.

#![forbid(unsafe_code)]

use crate::vostok::shadow_cache::{self, CacheSite, Cascade};
use crate::vostok::{Context, Flow, Lock, NoExit};
use crate::vostok::{ShadowCacheKeptOnCacheClearExit, ShadowCacheKeptOnCacheCopyExit, ShadowCacheKeptOnScrollExit};

/// A cascade's frame so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    /// Moved, or not seen yet this frame: the stage's own steps.
    Moved,
    /// Its map made as its cache, nothing drawn into it since.
    Kept,
    /// Kept, then a static caster drawn into the map: the copy-back stays.
    Drawn,
}

/// Each cascade's frame.
static FRAMES: Lock<[Frame; Cascade::COUNT]> = Lock::new([Frame::Moved; Cascade::COUNT]);

/// The scroll: an unmoved cascade's map is its cache's copy.
fn scrolled(still: bool) -> Frame {
    if still { Frame::Kept } else { Frame::Moved }
}

/// A static caster drawn into the map.
fn drawn(frame: Frame) -> Frame {
    match frame {
        Frame::Kept => Frame::Drawn,
        other => other,
    }
}

/// The copy-back: whether it is skipped, and the cascade's next frame.
fn copied_back(frame: Frame) -> (bool, Frame) {
    (frame == Frame::Kept, Frame::Moved)
}

/// `shadow_direct.scroll`: an unmoved cascade's map by CopyResource.
pub fn on_scroll(ctx: &mut Context<'_>) -> Flow<ShadowCacheKeptOnScrollExit> {
    let Some((cascade, still)) = shadow_cache::scroll(ctx) else { return Flow::Continue };
    let copied = still && shadow_cache::copy_cache_into_map(ctx);
    FRAMES.with(ctx.thread(), |frames| frames[cascade.index()] = scrolled(copied));
    if copied { Flow::Exit(ShadowCacheKeptOnScrollExit::Copied) } else { Flow::Continue }
}

/// `shadow_direct.cache_clear`: a kept cascade's cache is not cleared.
pub fn on_cache_clear(ctx: &mut Context<'_>) -> Flow<ShadowCacheKeptOnCacheClearExit> {
    let Some(cascade) = shadow_cache::cache_cascade(ctx, CacheSite::Clear) else { return Flow::Continue };
    let kept = FRAMES.with(ctx.thread(), |frames| frames[cascade.index()] == Frame::Kept);
    if kept { Flow::Exit(ShadowCacheKeptOnCacheClearExit::Kept) } else { Flow::Continue }
}

/// `shadow_direct.static_draw`: the map is no longer the cache.
pub fn on_static_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(cascade) = shadow_cache::static_draw_cascade(ctx) {
        FRAMES.with(ctx.thread(), |frames| frames[cascade.index()] = drawn(frames[cascade.index()]));
    }
    Flow::Continue
}

/// `shadow_direct.cache_copy`: a kept cascade's cache is not copied back.
pub fn on_cache_copy(ctx: &mut Context<'_>) -> Flow<ShadowCacheKeptOnCacheCopyExit> {
    let Some(cascade) = shadow_cache::cache_cascade(ctx, CacheSite::Copy) else { return Flow::Continue };
    let skip = FRAMES.with(ctx.thread(), |frames| {
        let (skip, next) = copied_back(frames[cascade.index()]);
        frames[cascade.index()] = next;
        skip
    });
    if skip { Flow::Exit(ShadowCacheKeptOnCacheCopyExit::Kept) } else { Flow::Continue }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unmoved_cascade_without_static_casters_skips_its_copy_back() {
        assert_eq!(copied_back(scrolled(true)), (true, Frame::Moved));
    }

    #[test]
    fn a_static_caster_keeps_the_copy_back() {
        assert_eq!(copied_back(drawn(scrolled(true))), (false, Frame::Moved));
    }

    #[test]
    fn a_moved_cascade_does_as_before() {
        assert_eq!(drawn(scrolled(false)), Frame::Moved);
        assert_eq!(copied_back(scrolled(false)), (false, Frame::Moved));
    }

    #[test]
    fn nothing_is_carried_to_the_next_frame() {
        let (_, next) = copied_back(scrolled(true));
        assert_eq!(copied_back(next), (false, Frame::Moved));
        let _ = Cascade::test(3);
    }
}
