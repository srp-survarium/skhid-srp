//! The forward compile's emissive colour (`forward.emissive`) and where the compiled effect reads it from.

use core::sync::atomic::AtomicU32;

use super::config::ConfigValue;
use super::context::Context;
use crate::raw::site::forward_emissive as site;

/// For a material marked `srp_hour_lit`: the effect being compiled reads its emissive colour from what `source` gives
/// for the material's own colour, at every draw from then on. Nothing else changes: not for another material, not in
/// the pass that only caches shaders, and not where `source` gives none. What `source` gives must hold the colour it is
/// to draw with.
pub fn read_from(ctx: &Context<'_>, source: impl FnOnce([f32; 4]) -> Option<&'static [AtomicU32; 4]>) {
    let marked = || {
        // SAFETY: the site's EBX, the compile's config tree, immutable while the effect compiles.
        let tree = unsafe { ConfigValue::read(site::tree(ctx)?).ok()?.table().ok()? };
        tree.get(c"srp_hour_lit").ok()?
    };
    if marked().is_none() {
        return;
    }
    // SAFETY: the site's EDI is the compile's compiler and its ESP frame holds the colour that was just bound, both
    // this compile's own on this thread. The last binding is read only when the compiler has one, and the colour it
    // points at only when it has a colour's size.
    unsafe {
        let (Some(compiler), Some(frame)) = (site::compiler(ctx), site::frame(ctx)) else { return };
        let end = compiler.bindings_end().read();
        if compiler.caching().read() != 0 || compiler.bindings_begin().read() == end {
            return;
        }
        let Some(last) = end else { return };
        let held = last.last_source().read() as usize as *const [u32; 4];
        let own = [frame.red().read(), frame.green().read(), frame.blue().read(), frame.alpha().read()];
        if last.last_size().read() != 16 || held.is_null() || held.read_unaligned() != own.map(f32::to_bits) {
            return;
        }
        if let Some(shown) = source(own) {
            // a `'static` of four floats' bits: the renderer may read it for as long as the effect lives
            last.last_source().write(shown.as_ptr() as usize as u32);
        }
    }
}
