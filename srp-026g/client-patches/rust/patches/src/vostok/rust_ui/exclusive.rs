//! Backend used only when the whole client is started without the
//! Scaleform loader, heap and D3D renderer. The game still owns its
//! recipient objects and uses its original view and callback ABI.
use super::{Context, Reg, raw};
use crate::vostok::system;

/// The ordinary standalone experiment can still decline a resource.
/// Here there is no native factory to call. Give the developer a way
/// back to the original path before the cook publishes a broken view.
pub(super) fn cannot_load(ctx: &Context<'_>) -> ! {
    const MB_ICONERROR: u32 = 0x10;
    const MB_SETFOREGROUND: u32 = 1 << 16;
    // SAFETY: the game's MessageBoxA import, two static terminated
    // strings and no owner. No game resource or account text escapes.
    unsafe {
        raw::engine_message_box_a(
            core::ptr::null_mut(),
            c"Rust UI could not open a required movie. Restart with SKHID_RUST_UI unset to use the original interface.".as_ptr().cast(),
            c"Skhid - Rust UI test".as_ptr().cast(), MB_SETFOREGROUND | MB_ICONERROR,
        );
    }
    system::exit(ctx.thread(), 1)
}

/// A live, independent movie has no original display to fall back to.
/// The DLL reports this once per lost movie, with all locks released.
/// Let a player finish an active match even if a layer has failed.
pub(super) fn lost_movie(ctx: &Context<'_>) {
    const MB_YESNO: u32 = 4;
    const MB_ICONERROR: u32 = 0x10;
    const MB_DEFBUTTON2: u32 = 0x100;
    const MB_SETFOREGROUND: u32 = 1 << 16;
    const IDYES: u32 = 6;
    // SAFETY: the game's MessageBoxA import gets only static C strings
    // and no window handle. No movie memory is borrowed by the dialog.
    let response = unsafe {
        raw::engine_message_box_a(
            core::ptr::null_mut(),
            c"A Rust UI movie stopped. Close this test client?\n\nChoose No to continue with part of the interface missing. Restart with SKHID_RUST_UI unset to restore the original interface.".as_ptr().cast(),
            c"Skhid - Rust UI test".as_ptr().cast(),
            MB_SETFOREGROUND | MB_DEFBUTTON2 | MB_ICONERROR | MB_YESNO,
        )
    };
    if response == IDYES {
        system::exit(ctx.thread(), 1);
    }
}

pub fn factory(ctx: &mut Context<'_>) {
    // SAFETY: EDI is the game object's embedded factory, still under
    // construction and exclusive to its startup thread.
    let Some(factory) = (unsafe { raw::site::rust_ui_factory::factory(ctx) }) else { cannot_load(ctx) };
    // SAFETY: the complete first pointer slot in the factory.
    unsafe { factory.loader().write(0) };
    // SAFETY: the next pointer is passed to the renderer constructor.
    unsafe { factory.queue().write(0) };
    ctx.set_reg(Reg::Eax, factory.address());
}

pub fn renderer(ctx: &mut Context<'_>) {
    // SAFETY: the output window allocates sixteen bytes for this object
    // at 0x1199E3 and calls the constructor only on success.
    let Some(renderer) = (unsafe { raw::site::rust_ui_renderer::renderer(ctx) }) else { cannot_load(ctx) };
    // SAFETY: the first two fields are initialized again by set_viewport
    // at 0x119A36, before the window reads them.
    unsafe { renderer.width().write(0) };
    // SAFETY: exclusive storage for the second member.
    unsafe { renderer.height().write(0) };
    // SAFETY: no HAL is created or bound to this window.
    unsafe { renderer.hal().write(0) };
    // SAFETY: the last word is the unused Renderer2D pointer.
    unsafe { renderer.renderer().write(0) };
    ctx.set_reg(Reg::Eax, renderer.address());
}

pub enum Storage {
    Chat,
    Move,
    Setting,
    External,
}

pub fn allocate(ctx: &mut Context<'_>, kind: Storage) {
    // Each caller checks EAX and initializes the vtable, reference
    // count and recipient itself. Reproduce the other live writes
    // between its vtable load and the return of the allocation.
    let bytes = match kind {
        Storage::Chat => {
            ctx.set_reg(Reg::Ebx, 0);
            12
        }
        Storage::Move => {
            ctx.set_reg(Reg::Esi, 0);
            12
        }
        Storage::Setting => {
            // SAFETY: before the two pushes at 0x260EAF, the
            // constructor's initialized local is at ESP+3Ch.
            let Some(frame) = (unsafe { raw::site::rust_ui_setting_storage::frame(ctx) }) else { cannot_load(ctx) };
            // SAFETY: this is the local written at 0x260EB2.
            unsafe { frame.initial().write(0) };
            12
        }
        Storage::External => 16,
    };
    // SAFETY: the game's malloc accepts this byte count and returns
    // suitably aligned storage or null. No field is read until the
    // caller constructs its callback. Both destructors use its free.
    let block = unsafe { raw::engine_movie_state_malloc(bytes) };
    ctx.set_reg(Reg::Eax, block.map_or(0, raw::GfxExternalState::address));
}

/// # Safety
/// The destructor owns the matching exclusive-mode callback. Its
/// caller's argument word is still live at the original stack offset.
pub(super) unsafe fn destroy(ctx: &mut Context<'_>, state: raw::GfxExternalState, frame: raw::MovieDestroyFrame) {
    // SAFETY: both deleting destructors test bit zero of ESP+4.
    let free = unsafe { frame.flags().read() } & 1 != 0;
    ctx.set_reg(Reg::Eax, state.address());
    // SAFETY: the callbacks contain only the refcount prefix and
    // non-owning fields. This is the entire base destructor (0x505C70).
    unsafe { state.vtable().write(raw::image::FLASH_BASE_VTABLE) };
    if free {
        // SAFETY: every live registration has been retired, or this is
        // the final reference. The allocation came from the paired CRT.
        unsafe { raw::engine_movie_state_free(Some(state)) };
    }
}
