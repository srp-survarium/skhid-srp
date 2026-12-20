//! The opaque forward stage's emission (renderer-026g.md 6.2) and the first
//! person, for patch 385 (first_person_emission). The render thread's.
//!
//! `stage_forward::render_opaque_models` (0x1AB5A0) walks every opaque
//! surface of the frame (scene view +84ACh..+84B0h, first person and world)
//! and draws the emission of those whose material has one (technique 6,
//! added over the composition, depth less-or-equal, no write) at the
//! projection in force; stage_forward::execute calls it once, before
//! `foreground_begin`: the first person's surfaces too, at the world's
//! projection and depth range, where the G-buffer has them at the first
//! person's own. Site `emission.first_person`, the stage right after its
//! `foreground_begin`, calls it again for the first person; at site
//! `emission.surface`, the top of its loop, first_person_emission_026g.asm
//! leaves each surface to the call of its pass, by [`EMISSION_PASS`].

use core::sync::atomic::{AtomicU8, Ordering};

use super::context::Context;
use super::world::read;
use crate::raw;

/// Which surfaces a call of render_opaque_models draws: the game's own
/// call the world's, ours (inside the first-person pass) the first
/// person's.
#[repr(u8)]
enum Pass {
    World = 0,
    FirstPerson = 1,
}

/// The call in progress, a [`Pass`]: the one byte the NASM at
/// `emission.surface` reads. One owner: [`draw_first_person`] sets it for
/// its call and puts it back.
#[unsafe(no_mangle)]
static EMISSION_PASS: AtomicU8 = AtomicU8::new(Pass::World as u8);

/// At `emission.first_person`: the first person's emission, drawn with the
/// first-person pass's projection and depth range, as its G-buffer was.
pub fn draw_first_person(ctx: &Context<'_>) {
    // SAFETY: the site's EBX is the stage executing (the renderer's, alive
    // with it); +94h a field its constructor wrote.
    let Some(stage) = (unsafe { raw::site::emission_first_person::stage(ctx) }) else { return };
    // SAFETY: as above.
    if unsafe { read(stage.mode()) } != 0 {
        return;
    }
    EMISSION_PASS.store(Pass::FirstPerson as u8, Ordering::Relaxed);
    // SAFETY: the stage's own call (0x1ABD78) with the stage it executes,
    // on the render thread, between foreground_begin (0x1ABD91) and
    // foreground_end (0x1ABDA8), as its first-person forward models are
    // drawn there; it binds its own targets and effects, as that draw does.
    unsafe { raw::engine_render_opaque_models(Some(stage)) };
    EMISSION_PASS.store(Pass::World as u8, Ordering::Relaxed);
}

/// The first person's emission drawn by `stage` (the opaque forward stage,
/// slot 15) in its first-person pass, from a hook of the frame warp's late
/// first person (patch 425): its caller brackets it with foreground_begin
/// and foreground_end and binds the first person's depth-stencil, as the
/// stage's own first-person pass has them.
pub(in crate::vostok) fn draw_first_person_of(stage: raw::StageForward) {
    EMISSION_PASS.store(Pass::FirstPerson as u8, Ordering::Relaxed);
    // SAFETY: the renderer's slot 15, on the render thread, inside the
    // caller's first-person pass: the stage's own call (0x1ABD78), which
    // binds generic0 and the base depth-stencil and its effects.
    unsafe { raw::engine_render_opaque_models(Some(stage)) };
    EMISSION_PASS.store(Pass::World as u8, Ordering::Relaxed);
}
