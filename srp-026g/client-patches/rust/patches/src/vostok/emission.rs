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
/// person's. In a frame with a temporal resolve, the call before it the
/// world's opaque ones, and the game's own the one-layer glass alone, whose
/// see-through texels lie over the resolved picture (patch 447).
#[derive(Clone, Copy)]
#[repr(u8)]
enum Pass {
    World = 0,
    FirstPerson = 1,
    Opaque = 2,
    Glass = 3,
}

/// The call in progress, a [`Pass`]: the one byte the NASM at
/// `emission.surface` and `emission.material` reads. World from [`begin_frame`]
/// on; [`draw_early`] leaves it at Glass.
#[unsafe(no_mangle)]
static EMISSION_PASS: AtomicU8 = AtomicU8::new(Pass::World as u8);

fn enter(pass: Pass) {
    EMISSION_PASS.store(pass as u8, Ordering::Relaxed);
}

/// A frame's opaque surfaces are lit: none of their emission is drawn yet.
pub fn begin_frame() {
    enter(Pass::World);
}

/// The emission of the frame's opaque surfaces now, the world's then the
/// first person's, as the opaque forward stage would draw it: that stage then
/// draws the one-layer glass's alone. For the temporal resolve, before which
/// every surface has its light.
pub(super) fn draw_early(stage: raw::StageForward, owner: raw::StageOwner) {
    enter(Pass::Opaque);
    // SAFETY: render_opaque_models takes of its stage the renderer context
    // alone (0x1AB5AC), which both forward stages share; on the render
    // thread inside a stage's execute, it binds its own targets and
    // effects. The first person's bracket is stage_forward::execute's own
    // (0x1ABD91, 0x1ABDA8), of the same renderer.
    unsafe {
        raw::engine_render_opaque_models(Some(stage));
        raw::engine_foreground_begin(Some(owner));
        enter(Pass::FirstPerson);
        raw::engine_render_opaque_models(Some(stage));
        raw::engine_foreground_end(Some(owner));
    }
    enter(Pass::Glass);
}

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
    if EMISSION_PASS.load(Ordering::Relaxed) == Pass::Glass as u8 {
        return;
    }
    enter(Pass::FirstPerson);
    // SAFETY: the stage's own call (0x1ABD78) with the stage it executes,
    // on the render thread, between foreground_begin (0x1ABD91) and
    // foreground_end (0x1ABDA8), as its first-person forward models are
    // drawn there; it binds its own targets and effects, as that draw does.
    unsafe { raw::engine_render_opaque_models(Some(stage)) };
    enter(Pass::World);
}
