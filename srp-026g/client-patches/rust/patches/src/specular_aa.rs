//! Patch 421. Both the material and terrain effects call compile_begin
//! (0x1DE6E7 and 0x1E4A65). When requested at startup, use the filtered
//! G-buffer writers on both the file request and pass creation rounds.
//! The material's own override (patch 221) gets first choice.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::hud_options;
use crate::vostok::effect_compile::MaterialPass;
use crate::vostok::{Context, Flow, NoExit};

fn filtered(family: &CStr) -> Option<&'static CStr> {
    match family.to_bytes() {
        b"gbuffer_pass" => Some(c"gbuffer_spec_aa"),
        b"terrain_gbuffer_pass" => Some(c"terrain_gbuffer_spec_aa"),
        _ => None,
    }
}

pub fn on_material_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if hud_options::specular_aa(ctx.thread())
        && let Some(mut pass) = MaterialPass::at(ctx)
        && let Some(shader) = pass.pixel_shader().and_then(filtered)
    {
        pass.set_pixel_shader(shader);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_gbuffer_writers() {
        assert_eq!(filtered(c"gbuffer_pass"), Some(c"gbuffer_spec_aa"));
        assert_eq!(filtered(c"terrain_gbuffer_pass"), Some(c"terrain_gbuffer_spec_aa"));
        for other in [c"gbuffer_emissive_pass", c"forward_water", c"gbuffer_pass_custom", c"gbuffer_spec_aa"] {
            assert_eq!(filtered(other), None);
        }
    }
}
