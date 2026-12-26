//! Patch 629: how strongly the map's lamps that cast no shadow and add to the light around them shine in a mission's
//! light (docs/notes/client_patch.md): by night they would light the insides of the houses as by day.
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use crate::vostok::frame_environment::ambient_intensity;
use crate::vostok::{Context, Flow, NoExit};

/// The share of their strength that they have, as an `f32`'s bits: the game thread writes it, the render thread reads.
static SHARE: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

pub(crate) fn scale(share: f32) {
    SHARE.store(share.to_bits(), Ordering::Relaxed);
}

/// At a light that is added on top of the rest: XMM0 holds the strength by which its colour is taken.
pub fn on_ambient(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let share = f32::from_bits(SHARE.load(Ordering::Relaxed));
    // Over 1, what is over is added on top of the rest.
    if share != 1.0 && ambient_intensity(ctx).is_some_and(|intensity| intensity > 1.0) {
        ctx.set_xmm_f32(0, ctx.xmm_f32(0) * share);
    }
    Flow::Continue
}
