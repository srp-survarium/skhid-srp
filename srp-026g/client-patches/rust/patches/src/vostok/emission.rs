//! The opaque forward stage's emission (renderer-026g.md 6.2) and the first
//! person, for patch 385 (first_person_emission). The render thread's.
//!
//! `stage_forward::render_opaque_models` (0x1AB5A0) draws the emission of
//! every G-buffer surface of the frame whose material has one (technique 6,
//! added over the composition, depth less-or-equal, no write) at the
//! projection in force, and stage_forward::execute calls it once, before
//! `foreground_begin`: the first person's surfaces too, at the world's
//! projection and depth range, where the G-buffer has them at the first
//! person's own. Site `emission.surface` is the top of its loop, site
//! `emission.first_person` the stage right after its `foreground_begin`.

use core::sync::atomic::{AtomicU8, Ordering};

use super::context::Context;
use super::occlusion::Drawn;
use super::world::read;
use crate::raw;

/// Which surfaces a call of render_opaque_models draws: the game's own
/// call the world's, ours (inside the first-person pass) the first
/// person's. One owner: [`draw_first_person`] sets it for its call and
/// puts it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Pass {
    World = 0,
    FirstPerson = 1,
}

static PASS: AtomicU8 = AtomicU8::new(Pass::World as u8);

fn pass() -> Pass {
    match PASS.load(Ordering::Relaxed) {
        1 => Pass::FirstPerson,
        _ => Pass::World,
    }
}

impl Pass {
    fn draws(self, drawn: Drawn) -> bool {
        matches!((self, drawn), (Pass::World, Drawn::World) | (Pass::FirstPerson, Drawn::FirstPerson))
    }
}

/// At `emission.surface`: whether the call in progress draws this entry's
/// surface (None: no surface there, the game's own code goes on).
pub fn draws_entry(ctx: &Context<'_>) -> Option<bool> {
    // SAFETY: the site's EDX is render_opaque_models' iterator into the
    // frame's G-buffer list (scene view +84ACh..+84B0h), within it; the
    // entry is a surface of the frame and its model the instance it is
    // a surface of, alive for the pass.
    let drawn = unsafe {
        let surface = raw::site::emission_surface::entry(ctx)?.surface()?;
        Drawn::of_surface(surface)
    };
    Some(pass().draws(drawn))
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
    PASS.store(Pass::FirstPerson as u8, Ordering::Relaxed);
    // SAFETY: the stage's own call (0x1ABD78) with the stage it executes,
    // on the render thread, between foreground_begin (0x1ABD91) and
    // foreground_end (0x1ABDA8), as its first-person forward models are
    // drawn there; it binds its own targets and effects, as that draw does.
    unsafe { raw::engine_render_opaque_models(Some(stage)) };
    PASS.store(Pass::World as u8, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_call_draws_its_own_surfaces() {
        assert!(Pass::World.draws(Drawn::World));
        assert!(!Pass::World.draws(Drawn::FirstPerson));
        assert!(Pass::FirstPerson.draws(Drawn::FirstPerson));
        assert!(!Pass::FirstPerson.draws(Drawn::World));
    }
}
