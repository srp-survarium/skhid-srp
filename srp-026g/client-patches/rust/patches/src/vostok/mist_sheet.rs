//! The forward compile's emissive colour (`forward.tile_uv`) and where the compiled effect reads it from.

use core::sync::atomic::AtomicU32;

use mission_rule::SheetKind;

use super::config::ConfigValue;
use super::context::Context;
use crate::raw;
use crate::raw::site::forward_tile_uv as site;

/// For a material marked `srp_hour_lit` (mist) or `srp_hour_lit_danger` (a sign of danger): the effect being compiled
/// reads its emissive colour from what `source` gives for the material's own colour and kind, at every draw from then on. Nothing else changes: not for another material, not in
/// the pass that only caches shaders, and not where `source` gives none. What `source` gives must hold the colour it is
/// to draw with.
pub fn read_from(ctx: &Context<'_>, source: impl FnOnce([f32; 4], SheetKind) -> Option<&'static [AtomicU32; 4]>) {
    let marked = || {
        // SAFETY: the site's EBX, the compile's config tree, immutable while the effect compiles.
        let tree = unsafe { ConfigValue::read(site::tree(ctx)?).ok()?.table().ok()? };
        if tree.get(c"srp_hour_lit").ok()?.is_some() {
            return Some(SheetKind::Mist);
        }
        tree.get(c"srp_hour_lit_danger").ok()?.map(|_| SheetKind::Danger)
    };
    let Some(kind) = marked() else { return };
    // SAFETY: the site's EDI is the compile's compiler and its ESP frame holds the colour that the game is about to
    // bind, both this compile's own on this thread. The set is the game's own call made a little earlier with the same
    // value (a name keeps its first binding, so the game's call then adds nothing); the last binding is written only
    // when that set added it.
    unsafe {
        let (Some(compiler), Some(frame)) = (site::compiler(ctx), site::frame(ctx)) else { return };
        if compiler.caching().read() != 0 {
            return;
        }
        let own = [frame.red().read(), frame.green().read(), frame.blue().read(), frame.alpha().read()];
        let Some(shown) = source(own, kind) else { return };
        let before = compiler.bindings_end();
        (raw::engine_set_constant_float4)(own.as_ptr(), Some(compiler), c"solid_color_specular".as_ptr().cast());
        let end = compiler.bindings_end();
        if let Some(last) = end.filter(|_| end != before) {
            // a `'static` of four floats' bits: the renderer may read it for as long as the effect lives
            last.last_source().write(shown.as_ptr() as usize as u32);
        }
    }
}
