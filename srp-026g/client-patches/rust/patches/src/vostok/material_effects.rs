//! `material_effects_instance_cook::on_effect_ready` (0x1363C0), the callback
//! of `query_effects` (0x135C20): query_effects makes two arrays with `new[]`
//! from the render's allocator (0x136133, 0x136175: the requests' count of
//! u32, an 8-byte header before each) and binds both into the callback. At its
//! end on_effect_ready frees the first (0x136F3C..0x136F72) and never the
//! second: one block a material effects instance, about 30 000 a match, kept
//! in the render's arena for the rest of the game.

use core::ffi::c_void;

use super::context::Context;
use crate::raw;

/// The 8-byte header `new[]` puts before the array (its count, then 4).
const ARRAY_HEADER: u32 = 8;

/// At `material_effects.effect_ready_end` (the callback's exit, past the
/// first array's free): the second array, the variant masks, given back to
/// the render's allocator as the first is. True when one was freed.
pub fn free_variant_masks(ctx: &Context<'_>) -> bool {
    use raw::site::material_effects_effect_ready_end as site;
    // SAFETY: at the site ESP is on_effect_ready's frame, its fourth argument
    // the array query_effects allocated for this call alone and read only by
    // value (0x13651A); the callback is its one user and runs once, so the
    // block is freed once, by the allocator that made it (render, [1F1D960h]).
    unsafe {
        let Some(frame) = site::frame(ctx) else { return false };
        let masks = *frame.variant_masks();
        if masks < ARRAY_HEADER {
            return false;
        }
        let Some(allocator) = raw::image::render_allocator().allocator() else { return false };
        let mut block = (masks - ARRAY_HEADER) as usize as *mut c_void;
        raw::engine_free(allocator.address() as usize as *mut c_void, block, &mut block);
        *frame.variant_masks() = 0;
    }
    true
}
