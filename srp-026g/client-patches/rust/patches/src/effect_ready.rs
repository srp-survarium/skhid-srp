//! Patch 223: `material_effects_instance_cook::on_effect_ready` gives back
//! both arrays `query_effects` made for it, not only the first
//! (`vostok::material_effects`). The game's own free, the same allocator;
//! nothing it draws changes.
#![forbid(unsafe_code)]

use crate::vostok::material_effects;
use crate::vostok::{Context, Flow, NoExit};

pub fn on_effect_ready_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    material_effects::free_variant_masks(ctx);
    Flow::Continue
}
