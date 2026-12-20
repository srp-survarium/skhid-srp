//! The sun's shadow mask as stage_shadow_mask::execute (0x1A1910;
//! renderer-026g.md 4.6) draws it, for patch 341 (sun_shadow_blend). The
//! render thread's.
//!
//! Each frame the stage marks the screen's pixels by the nearest cascade
//! whose volume holds them (a stencil reference a cascade), then draws a
//! full-screen sun_shadow pass a cascade, the last first, over its own
//! pixels alone: its map (`t_cascaded_shadow_map`), its `view_to_shadow` and
//! its `z_bias`. A pixel so reads one cascade's map, and the picture changes
//! along the line where two cascades meet.
//!
//! Here a cascade's pass is also given the next cascade's map, matrix and
//! bias (`t_cascaded_shadow_map_next`, `view_to_shadow_next`, `z_bias_next`),
//! for a program that draws a cascade's rim from both. A program that has
//! none of the three names (the game's own) is not touched by them.

use core::ffi::CStr;

use super::context::Context;
use super::render_stage::register_host;
use super::world::{floats, read};
use super::Lock;
use crate::raw;

const MAP_NAME: &CStr = c"t_cascaded_shadow_map_next";
const MATRIX_NAME: &CStr = c"view_to_shadow_next";
const BIAS_NAME: &CStr = c"z_bias_next";
const CONTACT_NAME: &CStr = c"contact_shadow_parameters";

struct Hosts {
    matrix: raw::ConstantHost,
    bias: raw::ConstantHost,
    contact: Option<raw::ConstantHost>,
}

// SAFETY: a constant host lives as long as the backend that made it, the
// process; only its address crosses from the constructor's thread to the
// render thread, which alone writes through it (set_ps_constant).
unsafe impl Send for Hosts {}

static HOSTS: Lock<Option<Hosts>> = Lock::new(None);

/// Registers the next cascade and optional contact constant hosts at
/// `shadow_mask.constructed`, as the stage registers its own.
pub fn register_next_cascade(ctx: &Context<'_>) {
    let hosts = match (register_host(MATRIX_NAME), register_host(BIAS_NAME)) {
        (Some(matrix), Some(bias)) => Some(Hosts { matrix, bias, contact: register_host(CONTACT_NAME) }),
        _ => None,
    };
    HOSTS.with(ctx.thread(), |slot| *slot = hosts);
}

/// The cascade after `cascade` in a list read at `set` (the context's
/// offset of the list: 0 the four cascades, else quality 0's three).
fn next_cascade(cascade: u32, set: u32) -> Option<usize> {
    let count = if set == 0 { 4 } else { 3 };
    let next = cascade.checked_add(1)?;
    (next < count).then_some(next as usize)
}

/// At `shadow_mask.cascade_constants`, set the contact multiplier for this
/// pass, then the next cascade's map, transposed matrix and bias if it exists.
pub fn set_pass(ctx: &Context<'_>, contacts: bool) {
    let Some((matrix, bias, contact)) = HOSTS.with(ctx.thread(), |slot| {
        slot.as_ref().map(|hosts| (hosts.matrix, hosts.bias, hosts.contact))
    })
    else {
        return;
    };
    use raw::site::shadow_mask_cascade_constants as site;
    // SAFETY: the site's EBP is the stage execute runs, its +4 the renderer
    // context its constructor stored, ESP the second loop's frame and ESI its
    // cascade (0..3); the context's matrices, maps and cascade list are the
    // frame's, written by stage_shadow_direct before this stage; the pass's
    // program is bound (apply_pass 0x1A1E45), as for the stage's own
    // set_overwrite and set_ps_constant before and after this site.
    unsafe {
        let (Some(stage), Some(frame)) = (site::stage(ctx), site::frame(ctx)) else { return };
        let Some(backend) = raw::image::backend_global().backend() else { return };
        if let Some(host) = contact {
            // SAFETY: this pass is bound, the host belongs to this backend
            // and set_ps_constant copies the complete float4 during the call.
            let value = [if contacts { 0.25 } else { 0.0 }, 0.0, 0.0, 0.0];
            raw::engine_set_ps_constant(Some(host), Some(backend), value.as_ptr());
        }
        let set = read(frame.cascade_set());
        let Some(next) = next_cascade(site::cascade(ctx), set) else { return };
        let Some(context) = stage.context() else { return };
        let cascades = if set == 0 { context.sun_cascades() } else { context.sun_cascades_low() };
        let Some(cascades) = cascades else { return };

        let m: [f32; 16] = floats(context.view_to_shadow().add(16 * next));
        let transposed: [f32; 16] = core::array::from_fn(|i| m[(i % 4) * 4 + i / 4]);
        raw::engine_set_ps_constant(Some(matrix), Some(backend), transposed.as_ptr());
        let value = [read(cascades.at(next).bias()), 0.0, 0.0, 0.0];
        raw::engine_set_ps_constant(Some(bias), Some(backend), value.as_ptr());

        let map = context.cascade_maps().at(next).texture();
        if raw::engine_ps_texture_set(Some(backend.ps_textures()), MAP_NAME.as_ptr().cast(), map) != 0 {
            backend.ps_textures_changed().write(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_cascade_has_none_after_it() {
        assert_eq!(next_cascade(0, 0), Some(1));
        assert_eq!(next_cascade(2, 0), Some(3));
        assert_eq!(next_cascade(3, 0), None);
        assert_eq!(next_cascade(1, 0x8CC), Some(2));
        assert_eq!(next_cascade(2, 0x8CC), None);
        assert_eq!(next_cascade(u32::MAX, 0), None);
    }
}
