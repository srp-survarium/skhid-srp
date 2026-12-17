//! Patch 396: a collimator's reticle chosen per scope item (`docs/notes/reticle-choice.md`,
//! "The build's contract"). [`table`] keeps the server's `A9` for the process and serves the
//! lobby's window (`srp_set_reticle`, each scope item's `srp_reticle`); [`draw`] draws it in the
//! holder's first-person view from [`table::drawn`].

#![forbid(unsafe_code)]

pub mod draw;
pub mod live;
pub mod preview;
pub mod table;

use crate::vostok::{Context, Flow, NoExit, ReticleOnAppendedExit};

pub fn on_atlas(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::effect_compile::keep_forward_atlas(ctx, c"weapons/reticles_069/collimator_reticles");
    Flow::Continue
}

pub fn on_appended(ctx: &mut Context<'_>) -> Flow<ReticleOnAppendedExit> {
    if crate::vostok::reticle::draw_appended(ctx).is_some() {
        Flow::Exit(ReticleOnAppendedExit::Drawn)
    } else {
        Flow::Continue
    }
}

pub use live::on_frame;
pub use draw::{on_other, on_character, on_culled, on_draw, on_hidden, on_loaded, on_second, on_release, on_tick};
pub use preview::{on_body, on_close, on_close as on_shutdown};
pub use table::{on_inventory_item, on_key, on_lobby_call, on_lobby_message, on_match_close, on_match_close as on_return};
