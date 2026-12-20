//! Patch 385: what is held in first person glows where it is drawn
//! (renderer-026g.md 6.2; the owner, 2026-12-12, of the VSS "Firebird":
//! "I didn't see animation at all", and of a TOZ-34 paint: not "where
//! weapon is").
//!
//! A material's emission (its colour, map and flicker) is drawn by the
//! opaque forward stage, added over the lit picture, testing the frame's
//! depth (less-or-equal, no write). The stage drew it once for every
//! surface, at the world's projection and depth range, before the first
//! person's pass; the first person's G-buffer is drawn at its own
//! projection (the weapon view's angle, patches 161 and 219) and at the front of the
//! depth range. So a held gun's glow came out where the world's projection
//! puts the gun, smaller and nearer the screen's centre than the gun, over
//! the world and under the gun's own pixels, and a gun drawn at the world's
//! projection (an optic of its own: the VSS) lost its glow whole, behind its
//! own depth.
//!
//! The stage's own call now draws the world's surfaces, and the first
//! person's are drawn in its first-person pass, after foreground_begin, as
//! its forward models are: the glow is on the gun, under the hands. Third
//! person and the lobby were right and stay so. Which call draws a surface
//! is first_person_emission_026g.asm's, at the top of the stage's loop.

#![forbid(unsafe_code)]

use crate::vostok::emission;
use crate::vostok::{Context, Flow, NoExit};

/// `emission.first_person`: the first person's emission, in its pass; with the
/// frame warp's late first person (patch 425) its own pass draws it, on the
/// first person's depth.
pub fn on_first_person(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if crate::frame_gun::emission_late(ctx.thread()) {
        return Flow::Continue;
    }
    emission::draw_first_person(ctx);
    Flow::Continue
}
