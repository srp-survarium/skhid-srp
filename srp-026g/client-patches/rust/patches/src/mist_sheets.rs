//! Patch 641: the map's sheets of mist in a mission's light (docs/notes/client_patch.md). They are meshes with a
//! material that lights itself, so no light of the frame reaches them and by night they would shine as by day. Their
//! emissive colour is a constant of the compiled effect which the renderer reads at every draw: for a material marked
//! `srp_hour_lit` that constant is read from here, the material's own colour until a mission's sky gives the hour's
//! fog colour, and never brighter than the material's own (`mission_rule::mist_colour`, as the volumes of mist).

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use mission_rule::{Knob, Sky, mist_colour};

use crate::vostok::{Context, Flow, Lock, NoExit, Thread, mist_sheet};

/// The marked materials' own colours; the two shipped ones differ, more than four of them keep theirs in any light.
const COLOURS: usize = 4;
static OWN: Lock<[Option<[f32; 4]>; COLOURS]> = Lock::new([None; COLOURS]);
/// What the renderer reads for each, as `f32`s' bits.
static SHOWN: [[AtomicU32; 4]; COLOURS] = [const { [const { AtomicU32::new(0) }; 4] }; COLOURS];

fn show(at: &[AtomicU32; 4], colour: [f32; 4]) {
    for (to, value) in at.iter().zip(colour) {
        to.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// The forward effect of a material has its emissive colour.
pub fn on_emissive(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    mist_sheet::read_from(ctx, |own| {
        OWN.with(thread, |colours| {
            let at = colours.iter().position(|slot| slot.is_none_or(|colour| colour == own))?;
            let (slot, shown) = (colours.get_mut(at)?, SHOWN.get(at)?);
            if slot.is_none() {
                *slot = Some(own);
                show(shown, own);
            }
            Some(shown)
        })
    });
    Flow::Continue
}

/// The frame's sky, from patch 628's site: without one every sheet has its own colour.
pub(crate) fn follow(thread: &Thread, sky: Option<&Sky>) {
    let fog = sky.map_or([f32::INFINITY; 3], |sky| {
        [sky.get(Knob::FogRed), sky.get(Knob::FogGreen), sky.get(Knob::FogBlue)]
    });
    OWN.with(thread, |colours| {
        for (own, shown) in colours.iter().zip(&SHOWN) {
            if let Some([red, green, blue, alpha]) = *own {
                let [red, green, blue] = mist_colour([red, green, blue], fog);
                show(shown, [red, green, blue, alpha]);
            }
        }
    });
}
