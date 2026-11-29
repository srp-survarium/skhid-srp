//! Scaleform's D3D1x textures and their staging copies. `MappedTexture::Map`
//! (0x2BD2F0) writes a texture's pixels through a staging texture (usage
//! STAGING, CPU write) it makes the first time the texture is mapped and keeps
//! in the texture's record (+10h) for as long as the texture lives;
//! `MappedTexture::Unmap` (0x2BD720) copies it into the texture. Every image
//! the Flash UI uploads this way keeps a second copy of its pixels in memory
//! the CPU maps: system memory in the 32-bit process.

use core::ffi::c_void;
use core::ptr::NonNull;

use super::context::Context;
use crate::raw;

/// A texture's ImageUse flags (+26h; the values are the 0.21d PDB's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ImageUse(u16);

impl ImageUse {
    /// Update, PartialUpdate, MapSimThread, MapRenderThread
    /// (ImageUse_ReadOnly_Mask): the CPU may write the texture again.
    const WRITTEN_AGAIN: u16 = 0xF0;

    /// MapRenderThread with RenderTarget: Map copies the texture into its
    /// staging texture before every write (0x2BD52A..0x2BD5A0) when the
    /// device can ([`map_reads_back`]).
    const READ_BACK: u16 = 0x480;

    /// Whether the staging copy may go once Unmap has copied it: a texture
    /// the CPU never writes again, or one Map fills from the texture before
    /// each write. Any other texture written again (glyphs, a drawable image)
    /// keeps it: a later Map writes only part of it and Unmap copies the
    /// whole of it back.
    fn staging_can_go(self, map_reads_back: bool) -> bool {
        self.0 & Self::WRITTEN_AGAIN == 0 || (map_reads_back && self.0 & Self::READ_BACK == Self::READ_BACK)
    }
}

/// Whether Map copies a MapRenderThread render target into its staging
/// texture before it is written: its answer, once it has worked it out.
fn map_reads_back() -> bool {
    // SAFETY: a byte of the image's data that Map writes on the render
    // thread, the thread this runs on.
    let known = unsafe { *raw::image::readback().known() } != 0;
    // SAFETY: as above.
    known && unsafe { *raw::image::readback_supported().supported() } != 0
}

/// At `scaleform.texture_unmapped` (Unmap past its copies): the staging
/// textures of a texture whose next Map needs none of them ([`ImageUse`]) let go,
/// their slots emptied. A later Map of the texture makes them again (its
/// slot is 0), as it did the first time. Returns how many were let go.
pub fn release_staging(ctx: &Context<'_>) -> u32 {
    use raw::site::scaleform_texture_unmapped as site;
    // SAFETY: at the site ESI is the mapped texture Unmap was called on; its
    // +4 is the texture it unmapped (set by Map, cleared after the site).
    let Some(texture) = (unsafe { site::mapped(ctx).and_then(|mapped| mapped.texture()) }) else { return 0 };
    // SAFETY: the texture is alive while it is mapped; its records are its own.
    let (Some(first), count, use_flags) = (unsafe { (texture.textures(), *texture.texture_count(), ImageUse(*texture.image_use())) })
    else { return 0 };
    if !use_flags.staging_can_go(map_reads_back()) {
        return 0;
    }
    let mut released = 0;
    for index in 0..usize::from(count) {
        // SAFETY: record `index` of the texture's `count`; its staging slot
        // holds 0 or the ID3D11Texture2D Map made, referenced by the slot
        // alone. Unmap has issued its last use (the copy), which the runtime
        // keeps alive until it has run, and the slot's other readers (Map,
        // ReleaseHWTextures 0x2BCD70) take 0 as "none".
        if unsafe { release(first.at(index).staging()) } {
            released += 1;
        }
    }
    released
}

/// The staging texture in `slot` released and the slot emptied; false when
/// the slot held none.
///
/// # Safety
/// `slot` is a texture record's staging slot, as [`release_staging`] says.
unsafe fn release(slot: *mut u32) -> bool {
    // SAFETY: the caller's slot, read and written on the render thread that
    // maps the texture.
    let staging = unsafe { slot.replace(0) };
    let Some(object) = NonNull::new(staging as usize as *mut c_void) else { return false };
    // SAFETY: a live COM object: its vtable's third entry is IUnknown::Release
    // (stdcall, the object its argument).
    let release = unsafe { *(*object.as_ptr().cast::<*const *mut c_void>()).add(2) };
    let Some(release) = NonNull::new(release) else { return false };
    // SAFETY: the slot's reference, given back once (the slot is now 0).
    unsafe { raw::engine_com_release(release, object.as_ptr()) };
    true
}
