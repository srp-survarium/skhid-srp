//! Patch 628: the map's volumes of mist in a mission's light (docs/notes/client_patch.md). Their colour is the map's
//! and no light reaches it, so by night a swamp's mist would shine as by day: it takes the colour of the hour's fog
//! instead, never brighter than the map has it (`mission_rule::mist_colour`).
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use mission_rule::{Knob, Sky, mist_colour};

use crate::vostok::frame_environment::MistColour;
use crate::vostok::{Context, Flow, NoExit};

/// The fog colour of the hour, as `f32`s' bits: the game thread writes it, the render thread reads. Without a light it
/// is past every colour, so that the volumes keep their own.
static FOG: [AtomicU32; 3] = [const { AtomicU32::new(f32::INFINITY.to_bits()) }; 3];

pub(crate) fn follow(sky: Option<&Sky>) {
    let fog = sky.map_or([f32::INFINITY; 3], |sky| {
        [sky.get(Knob::FogRed), sky.get(Knob::FogGreen), sky.get(Knob::FogBlue)]
    });
    for (share, value) in FOG.iter().zip(fog) {
        share.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// At a mist volume, its colour set for the shader but not yet handed over.
pub fn on_mist(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let fog = core::array::from_fn(|at| f32::from_bits(FOG[at].load(Ordering::Relaxed)));
    if let Some(mut mist) = MistColour::at(ctx) {
        let own = mist.get();
        mist.set(mist_colour(own, fog));
    }
    Flow::Continue
}
