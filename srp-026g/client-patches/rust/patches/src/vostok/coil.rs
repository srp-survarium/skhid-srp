//! Patch 59's Coil (artefact type 13; docs/notes/coil.md): the artefact cook's construct and size
//! for its type, after the Sponge's (sponge.construct and sponge.size, the function's epilogue with
//! EAX the object or the size). Its object is Rattle's with the Coil's vtable and numbers
//! (rattle_026g.c `coil_construct`); every Coil has that vtable (`vostok::artefact::kind`).
use core::ffi::c_void;

use super::world::read;
use super::{Context, Reg};
use crate::raw;

/// data/type of the Coil (the cook's switch reads it before `add eax,-3`; 0.26g's classes end at
/// 11, the Sponge's is 12).
const TYPE: u32 = 13;

fn is_coil_type(value: raw::EngineCfg) -> bool {
    // SAFETY: the cook's &data/type, a config value's own u32.
    unsafe { read(value.data()) == TYPE }
}

/// sponge.size for a Coil: EAX the size of its object (rattle_026g.c's struct rattle).
pub fn size(ctx: &mut Context<'_>) -> bool {
    // SAFETY: the site's EAX, &data/type.
    if !unsafe { raw::site::sponge_size::value(ctx) }.is_some_and(is_coil_type) {
        return false;
    }
    ctx.set_reg(Reg::Eax, raw::Rattle::SIZE as u32);
    true
}

/// sponge.construct for a Coil: EAX the object (0 for no memory, as the cook's cases).
pub fn construct(ctx: &mut Context<'_>) -> bool {
    use raw::site::sponge_construct as site;
    // SAFETY: the site's EAX, &data/type.
    if !unsafe { site::value(ctx) }.is_some_and(is_coil_type) {
        return false;
    }
    // SAFETY: the site's frame, the construct's arguments: the memory the cook sized (`size`), its
    // config resource live through the cook, the spawn effect's emitter and the scene.
    let object = unsafe {
        site::frame(ctx).and_then(|frame| {
            let memory = read(frame.room());
            let root = frame.config()?.resource()?.root()?;
            (memory != 0).then(|| {
                raw::coil_construct(read(frame.effect()) as usize as *mut c_void, Some(root),
                                    memory as usize as *mut c_void, read(frame.scene()) as usize as *mut c_void)
            })
        })
    };
    ctx.set_reg(Reg::Eax, object.map_or(0, |object| object as usize as u32));
    true
}
