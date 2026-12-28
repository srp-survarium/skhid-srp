//! The water as the screen space reflections stage draws it (the loop of 0x1ACE60), for patch 635 (water_light).
//! The render thread's.

use core::ffi::CStr;

use super::Lock;
use super::context::Context;
use super::render_stage::{Technique, register_host};
use crate::raw;

const LIGHT_NAME: &CStr = c"srp_water_light";

struct Host(raw::ConstantHost);

// SAFETY: a constant host lives as long as the backend that made it, the process; only its address crosses from
// the constructor's thread to the render thread, which alone writes through it (set_ps_constant).
unsafe impl Send for Host {}

static HOST: Lock<Option<Host>> = Lock::new(None);

/// Registers the constant's host at `shadow_mask.constructed`, as that stage registers its own.
pub fn register(ctx: &Context<'_>) {
    let host = register_host(LIGHT_NAME).map(Host);
    HOST.with(ctx.thread(), |slot| *slot = host);
}

/// At `water.technique`, makes `technique` the one apply_pass applies of the surface's water effect, in the place of
/// the game's 0. The caller takes the site's `apply` exit, past the game's write.
pub fn set_technique(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: the site's EAX is the effect of the surface being drawn, alive with its material; +5620h is the
    // technique the next apply_pass reads, written here as the game does.
    unsafe { raw::site::water_technique::effect(ctx).expect("the water's effect").technique().write(technique.number()) }
}

/// At `water.applied`: the constant of the program that is bound. A program without the name keeps nothing of it.
pub fn set_light(ctx: &Context<'_>, light: [f32; 4]) {
    let Some(host) = HOST.with(ctx.thread(), |slot| slot.as_ref().map(|host| host.0)) else { return };
    // SAFETY: called after apply_pass on the render thread, as for the stage's own set_ps_constant calls; the
    // backend is the one that registered the host.
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        raw::engine_set_ps_constant(Some(host), Some(backend), light.as_ptr());
    }
}
