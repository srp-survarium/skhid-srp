//! Patch 641: the map's sheets of mist in a mission's light (docs/notes/client_patch.md). They are meshes with a
//! material that lights itself, so no light of the frame reaches them and by night they would shine as by day. Their
//! emissive colour is a constant of the compiled effect which the renderer reads at every draw: for a material marked
//! `srp_hour_lit` (or `srp_hour_lit_danger`, a sign of danger) that constant is read from here, the material's own colour until a mission's sky gives the hour's
//! fog colour, lifted, and never brighter than the material's own (`mission_rule::sheet_colour`).

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use mission_rule::{Knob, SheetKind, Sky, sheet_colour};

use crate::vostok::{Context, Flow, Lock, NoExit, Thread, mist_sheet};

/// A sheet's own colour and what it is.
type Marked = ([f32; 4], SheetKind);
/// The marked materials' own colours and kinds, each pair once; the marked ones past the last keep theirs in any light.
/// Room for every marked material of a process: those of an earlier match's map keep their places.
const COLOURS: usize = 8;
static OWN: Lock<[Option<Marked>; COLOURS]> = Lock::new([None; COLOURS]);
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
    mist_sheet::read_from(ctx, |own, kind| {
        OWN.with(thread, |colours| {
            let at = colours.iter().position(|slot| slot.is_none_or(|taken| taken == (own, kind)))?;
            let (slot, shown) = (colours.get_mut(at)?, SHOWN.get(at)?);
            if slot.is_none() {
                *slot = Some((own, kind));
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
            if let Some(([red, green, blue, alpha], kind)) = *own {
                let [red, green, blue] = sheet_colour([red, green, blue], fog, kind);
                show(shown, [red, green, blue, alpha]);
            }
        }
    });
}
