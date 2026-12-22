//! The scene's shared shader constant for specular antialiasing.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::raw;

// Host and resource manager keep the address, never the temporary descriptor.
// One aligned, process-lifetime float. Only the renderer writes it, between
// frames. The Settings callback writes a separate choice under its lock.
static FILTER: AtomicU32 = AtomicU32::new(0);

/// Mirror the scalar binding of scene_time at 0x1498A6..0x1498EB.
#[repr(C)]
struct Scalar {
    data: *const u32,
    bytes: u32,
    name: Option<raw::SharedString>,
    auxiliary: u32,
    kind: u32,
}

/// Once per renderer context, immediately following the native bindings.
pub fn register(enabled: bool) {
    select(enabled);
    bind(c"srp_gloss_filter", &FILTER);
}

/// Binds a program's float `name` to `data` as scene_time is bound: every
/// program made after it that reads the name takes the float from there
/// whenever it is applied. Once per renderer context, immediately following
/// the native bindings.
pub(super) fn bind(name: &core::ffi::CStr, data: &'static AtomicU32) {
    // SAFETY: the context constructor supplies the resource manager before
    // registering scene_time. No binding ever owns the manager or the float.
    let Some(manager) = (unsafe { raw::image::render_resources().manager() }) else { return };
    // SAFETY: the game interns the static, nul-terminated ASCII name.
    let Some(name) = (unsafe { raw::engine_shared_string_create(name.as_ptr().cast()) }) else { return };
    let mut binding = Scalar { data: data.as_ptr(), bytes: 4, name: None, auxiliary: 0, kind: 4 };
    // SAFETY: an empty, aligned holder and the newly interned name. Assignment
    // takes one reference, which stays live through the synchronous call.
    unsafe { raw::engine_shared_string_assign(&mut binding.name, Some(name)) };
    // SAFETY: register_constant_binding reads five x86 words and copies the
    // descriptor if new, retaining its own name and the static data address.
    unsafe { raw::engine_register_constant_binding(core::ptr::from_ref(&binding).cast(), Some(manager)) };
    // SAFETY: release exactly our holder's reference with the engine's lock
    // xadd protocol (0x1498F6..0x14990A). The counter is aligned.
    if unsafe { AtomicU32::from_ptr(name.references()) }.fetch_sub(1, Ordering::AcqRel) == 1 {
        // SAFETY: this holder had the final reference.
        unsafe { raw::engine_shared_string_destroy(Some(name)) };
    }
}

/// Before the first material draw of a view, on the render thread.
pub fn select(enabled: bool) {
    FILTER.store(if enabled { 1.0_f32.to_bits() } else { 0 }, Ordering::Relaxed);
}
