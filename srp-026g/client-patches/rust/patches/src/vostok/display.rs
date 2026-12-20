//! What patch 275's borderless fullscreen asks of the engine's render output
//! and of Windows (docs/notes/borderless.md): the output at its sites, the
//! monitor its fullscreen output is on, its window made a popup over that
//! monitor, a flip-model swap chain made in the engine's place, that swap
//! chain's Present, and the cursor and the window size the game reads and
//! sets. user32's functions through the exe's delayed import slots; DXGI's
//! through its interfaces (dxgi.h), on the window's own thread, which makes
//! and presents the swap chain (engine_world::run 0x18B30).

use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::{NonNull, null_mut};

use super::context::{Context, Reg};
use super::hook::Thread;
use crate::raw;

/// A rectangle of the desktop in this process's coordinates (the ones
/// GetCursorPos, SetCursorPos and SetWindowPos take), never empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    /// From a RECT's four sides; None for an empty one.
    pub fn of_sides(left: i32, top: i32, right: i32, bottom: i32) -> Option<Rect> {
        let width = u32::try_from(right.checked_sub(left)?).ok().filter(|&w| w > 0)?;
        let height = u32::try_from(bottom.checked_sub(top)?).ok().filter(|&h| h > 0)?;
        Some(Rect { left, top, width, height })
    }
}

/// A size in pixels, both sides above 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub fn new(width: u32, height: u32) -> Option<Size> {
        (width > 0 && height > 0).then_some(Size { width, height })
    }
}

/// A point: of the desktop (the system cursor) or of the back buffer (the
/// game's cursor), by where it is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// The monitor a fullscreen output covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Monitor {
    /// The one of the output the engine makes fullscreen on (r_monitor_index's,
    /// res_render_output::fullscreen_output 0x3CFAF0): its HMONITOR's rectangle.
    Output(Rect),
    /// No such output, or Windows gave none of its rectangle: the primary one.
    Primary(Rect),
}

impl Monitor {
    pub fn rect(self) -> Rect {
        match self {
            Monitor::Output(rect) | Monitor::Primary(rect) => rect,
        }
    }
}

/// What a flip-model swap chain made in the engine's place came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// Made, at +CCh; `tearing` its DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.
    Flip { tearing: bool },
    /// CreateSwapChain refused it (its HRESULT): the desc is the engine's
    /// again, for the engine's own call.
    Refused(u32),
    /// No render device or factory yet: nothing asked.
    NoFactory,
    /// The factory is DXVK's (a Wine prefix's, a player's own): nothing
    /// asked, two buffers would raise its frame latency.
    Dxvk,
}

/// DXGI_SWAP_EFFECT_FLIP_DISCARD.
const FLIP_DISCARD: u32 = 4;
/// DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.
pub const ALLOW_TEARING: u32 = 0x800;
/// DXGI_PRESENT_ALLOW_TEARING.
pub const PRESENT_ALLOW_TEARING: u32 = 0x200;
/// IID_IDXGIFactory5 {7632E1F5-EE65-4DCA-87FD-84CD75F8838D}.
const FACTORY5: [u8; 16] = [0xF5, 0xE1, 0x32, 0x76, 0x65, 0xEE, 0xCA, 0x4D, 0x87, 0xFD, 0x84, 0xCD, 0x75, 0xF8, 0x83, 0x8D];
/// DXGI_FEATURE_PRESENT_ALLOW_TEARING.
const FEATURE_ALLOW_TEARING: u32 = 0;

/// The game's render output (res_render_output) at one of patch 275's sites,
/// for the hook's length.
pub struct Output<'t> {
    output: raw::ResRenderOutput,
    site: PhantomData<&'t ()>,
}

impl<'t> Output<'t> {
    fn of(output: Option<raw::ResRenderOutput>) -> Option<Output<'t>> {
        output.map(|output| Output { output, site: PhantomData })
    }

    /// At `render_output.show`, its start.
    pub fn at_show(ctx: &'t Context<'_>) -> Option<Output<'t>> {
        // SAFETY: the context is this site's: ESI the output show runs on,
        // alive while it runs on the window's thread.
        Output::of(unsafe { raw::site::render_output_show::output(ctx) })
    }

    /// At `render_output.apply_state`, apply_fullscreen_state's start.
    pub fn at_apply(ctx: &'t Context<'_>) -> Option<Output<'t>> {
        // SAFETY: this site's ESI, the output resize runs on.
        Output::of(unsafe { raw::site::render_output_apply_state::output(ctx) })
    }

    /// At `render_output.minimize`, minimize's start.
    pub fn at_minimize(ctx: &'t Context<'_>) -> Option<Output<'t>> {
        // SAFETY: this site's ESI, the game's output (game vtable +2Ch).
        Output::of(unsafe { raw::site::render_output_minimize::output(ctx) })
    }

    /// At `render_output.present_check`, present's fullscreen check.
    pub fn at_present_check(ctx: &'t Context<'_>) -> Option<Output<'t>> {
        // SAFETY: this site's ESI, the output present runs on.
        Output::of(unsafe { raw::site::render_output_present_check::output(ctx) })
    }

    /// At `render_output.fullscreen_size`, set_size's fullscreen branch.
    pub fn at_fullscreen_size(ctx: &'t Context<'_>) -> Option<Output<'t>> {
        // SAFETY: this site's ESI, the output set_size runs on.
        Output::of(unsafe { raw::site::render_output_fullscreen_size::output(ctx) })
    }

    /// At `render_output.windowed_size`, set_size's windowed branch.
    pub fn at_windowed_size(ctx: &'t Context<'_>) -> Option<Output<'t>> {
        // SAFETY: this site's ESI, the output set_size runs on.
        Output::of(unsafe { raw::site::render_output_windowed_size::output(ctx) })
    }

    /// At `render_output.create_swap_chain`, before the engine's CreateSwapChain.
    pub fn at_create(ctx: &'t Context<'_>) -> Option<Output<'t>> {
        // SAFETY: this site's EDI, the output its constructor makes.
        Output::of(unsafe { raw::site::render_output_create_swap_chain::output(ctx) })
    }

    /// The output is fullscreen (+EDh 0), as r_fullscreen or Settings asked.
    pub fn fullscreen(&self) -> bool {
        // SAFETY: the site's live output; a byte its owner writes on this thread.
        unsafe { *self.output.windowed() == 0 }
    }

    /// The swap chain is in the state the output wants (+EFh 1): what
    /// apply_fullscreen_state sets after a SetFullscreenState that succeeded.
    pub fn mark_in_state(&self) {
        // SAFETY: the site's live output, its byte written on its own thread
        // as apply_fullscreen_state writes it.
        unsafe { *self.output.in_state() = 1 }
    }

    /// The back buffer's size, as the swap chain desc has it.
    pub fn buffer(&self) -> Option<Size> {
        // SAFETY: the site's live output, two words of its desc.
        let (width, height) = unsafe { (*self.output.buffer_width(), *self.output.buffer_height()) };
        Size::new(width, height)
    }

    fn window(&self) -> Option<NonNull<c_void>> {
        // SAFETY: the site's live output; its window is the constructor's.
        NonNull::new(unsafe { *self.output.window() } as usize as *mut c_void)
    }

    /// The monitor this output is fullscreen on: its output's (as the
    /// engine's SetFullscreenState would take it), else the primary one.
    pub fn monitor(&self, _: &Thread) -> Option<Monitor> {
        // SAFETY: res_render_output::fullscreen_output on the site's live
        // output (thiscall, it reads +EDh, the render device's outputs and
        // r_monitor_index); the IDXGIOutput it answers is one of the
        // device's, alive with it.
        let output = unsafe { raw::engine_fullscreen_output(Some(self.output)) };
        if let Some(output) = NonNull::new(output)
            && let Some(rect) = output_rect(output)
        {
            return Some(Monitor::Output(rect));
        }
        primary().map(Monitor::Primary)
    }

    /// The window made a popup (WS_POPUP, its WS_VISIBLE kept: no caption, no
    /// frame) covering `rect`, not topmost: SetWindowLongA and SetWindowPos
    /// (HWND_TOP, SWP_SHOWWINDOW | SWP_FRAMECHANGED), as set_size places a
    /// window, from the window's own thread. Whether SetWindowPos took it.
    pub fn cover(&self, _: &Thread, rect: Rect) -> bool {
        const GWL_STYLE: u32 = -16i32 as u32;
        const WS_POPUP: u32 = 1 << 31;
        const WS_VISIBLE: u32 = 1 << 28;
        const SWP_FRAMECHANGED: u32 = 0x20;
        const SWP_SHOWWINDOW: u32 = 0x40;
        let Some(window) = self.window() else { return false };
        // SAFETY: GetWindowLongA, SetWindowLongA and SetWindowPos through the
        // game's delayed user32 slots with the game's window; HWND_TOP is 0.
        unsafe {
            let style = (raw::engine_get_window_long_a)(window.as_ptr(), GWL_STYLE);
            (raw::engine_set_window_long_a)(window.as_ptr(), GWL_STYLE, WS_POPUP | (style & WS_VISIBLE));
            (raw::engine_set_window_pos)(window.as_ptr(), null_mut(), rect.left as u32, rect.top as u32, rect.width,
                                         rect.height, SWP_SHOWWINDOW | SWP_FRAMECHANGED) != 0
        }
    }

    /// The swap chain made in the engine's place before its own
    /// CreateSwapChain: its desc (+90h) as the engine filled it, but two
    /// buffers, DXGI_SWAP_EFFECT_FLIP_DISCARD and, with `tearing` asked and
    /// the factory saying the system has it (IDXGIFactory5::CheckFeatureSupport),
    /// tearing allowed; through the engine's own factory and device (+128h,
    /// +17Ch of the render device). Refused, the desc is put back as it was.
    pub fn make_flip(&self, _: &Thread, tearing: bool) -> Made {
        // SAFETY: the render device's global, a pointer the game set before
        // it made this output; its factory and device are the ones the
        // engine's CreateSwapChain is about to be given.
        let (factory, device) = unsafe {
            match raw::image::device_global().device() {
                Some(device) => (device.factory(), device.d3d()),
                None => return Made::NoFactory,
            }
        };
        let (Some(factory), Some(device)) = (NonNull::new(factory.cast::<c_void>()), NonNull::new(device.cast::<c_void>()))
        else {
            return Made::NoFactory;
        };
        if answers(factory, &DXVK_MONITOR_INFO) {
            return Made::Dxvk;
        }
        let tearing = tearing && tearing_supported(factory);
        // SAFETY: the site's live output, its desc's words, written on the
        // thread that made it before anything reads them.
        let stock = unsafe {
            let o = self.output;
            let stock = (*o.buffer_count(), *o.swap_effect(), *o.swap_flags());
            *o.buffer_count() = 2;
            *o.swap_effect() = FLIP_DISCARD;
            *o.swap_flags() = if tearing { ALLOW_TEARING } else { 0 };
            stock
        };
        let mut chain = None;
        // SAFETY: IDXGIFactory::CreateSwapChain of the engine's factory with
        // its device and the output's desc (a DXGI_SWAP_CHAIN_DESC at +90h,
        // the buffer width its first word); the swap chain into `chain`.
        let made = unsafe {
            raw::engine_factory_create_swap_chain(factory.as_ptr(), device.as_ptr(),
                                                  self.output.buffer_width().cast(), &mut chain)
        };
        match chain.filter(|_| made & 1 << 31 == 0) {
            Some(chain) => {
                // SAFETY: the output's swap chain field, the engine's call's own place.
                unsafe { self.output.set_swap_chain(Some(chain)) };
                Made::Flip { tearing }
            }
            None => {
                // SAFETY: the desc's words written above, back as they were.
                unsafe {
                    *self.output.buffer_count() = stock.0;
                    *self.output.swap_effect() = stock.1;
                    *self.output.swap_flags() = stock.2;
                }
                Made::Refused(made)
            }
        }
    }
}

/// An HMONITOR's rectangle (GetMonitorInfoA's rcMonitor) of an IDXGIOutput
/// (GetDesc's Monitor): the process's own coordinates, as user32 gives them.
fn output_rect(output: NonNull<c_void>) -> Option<Rect> {
    // DXGI_OUTPUT_DESC: DeviceName[32] (WCHAR), DesktopCoordinates, AttachedToDesktop, Rotation, Monitor.
    let mut desc = [0u32; 0x5C / 4];
    // SAFETY: IDXGIOutput::GetDesc of a live output, into a DXGI_OUTPUT_DESC's room.
    let got = unsafe { raw::engine_output_get_desc(output.as_ptr(), desc.as_mut_ptr().cast()) };
    let monitor = NonNull::new(desc[0x58 / 4] as usize as *mut c_void).filter(|_| got & 1 << 31 == 0)?;
    // MONITORINFO: cbSize, rcMonitor, rcWork, dwFlags.
    let mut info = [0u32; 10];
    info[0] = 40;
    // SAFETY: GetMonitorInfoA through the game's delayed user32 slot, into a
    // MONITORINFO whose cbSize says its size.
    if unsafe { (raw::engine_get_monitor_info_a)(monitor.as_ptr(), info.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    Rect::of_sides(info[1] as i32, info[2] as i32, info[3] as i32, info[4] as i32)
}

/// The primary monitor: (0, 0) and SM_CXSCREEN by SM_CYSCREEN.
fn primary() -> Option<Rect> {
    // SAFETY: GetSystemMetrics through the game's delayed user32 slot.
    let (width, height) = unsafe { ((raw::engine_screen_metric)(0), (raw::engine_screen_metric)(1)) };
    Rect::of_sides(0, 0, width as i32, height as i32)
}

/// IID_IDXGIVkMonitorInfo, c06a236f-5be3-448a-8943-89c611c0c2c1: an
/// interface DXVK's DXGI factory answers and Windows' does not.
pub(super) const DXVK_MONITOR_INFO: [u8; 16] = [0x6F, 0x23, 0x6A, 0xC0, 0xE3, 0x5B, 0x8A, 0x44, 0x89, 0x43, 0x89, 0xC6, 0x11, 0xC0, 0xC2, 0xC1];

/// Whether a COM object answers QueryInterface for `iid` (the interface let
/// go of again).
pub(super) fn answers(object: NonNull<c_void>, iid: &[u8; 16]) -> bool {
    // SAFETY: IUnknown::QueryInterface (the vtable's first entry, stdcall) of
    // a live COM object; an interface it answers is ours to release (the
    // third entry of that interface's vtable).
    unsafe {
        let vtable = *object.as_ptr().cast::<*const *mut c_void>();
        let Some(query) = NonNull::new(*vtable) else { return false };
        let mut interface = null_mut();
        let asked = raw::engine_com_query_interface(query, object.as_ptr(), iid.as_ptr().cast(), &mut interface);
        let Some(interface) = NonNull::new(interface).filter(|_| asked & 1 << 31 == 0) else { return false };
        let vtable = *interface.as_ptr().cast::<*const *mut c_void>();
        if let Some(release) = NonNull::new(*vtable.add(2)) {
            raw::engine_com_release(release, interface.as_ptr());
        }
        true
    }
}

/// Whether DXGI presents with tearing on this system: the factory as an
/// IDXGIFactory5 (QueryInterface; none before Windows 10 1607), its
/// CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING).
fn tearing_supported(factory: NonNull<c_void>) -> bool {
    // SAFETY: IUnknown::QueryInterface (the vtable's first entry, stdcall) of
    // the engine's live factory; an interface it answers is ours to release
    // (the third entry), after CheckFeatureSupport writes the BOOL given.
    unsafe {
        let vtable = *factory.as_ptr().cast::<*const *mut c_void>();
        let Some(query) = NonNull::new(*vtable) else { return false };
        let mut factory5 = null_mut();
        let asked = raw::engine_com_query_interface(query, factory.as_ptr(), FACTORY5.as_ptr().cast(), &mut factory5);
        let Some(factory5) = NonNull::new(factory5).filter(|_| asked & 1 << 31 == 0) else { return false };
        let mut allowed = 0u32;
        let checked = raw::engine_factory5_check_feature_support(factory5.as_ptr(), FEATURE_ALLOW_TEARING,
                                                                 (&raw mut allowed).cast(), 4);
        let vtable = *factory5.as_ptr().cast::<*const *mut c_void>();
        if let Some(release) = NonNull::new(*vtable.add(2)) {
            raw::engine_com_release(release, factory5.as_ptr());
        }
        checked & 1 << 31 == 0 && allowed != 0
    }
}

/// res_render_output::present right before its IDXGISwapChain::Present
/// (`render_output.swap_present`): the swap chain and the sync interval.
pub struct SwapPresent {
    chain: raw::SwapChain,
    interval: u32,
}

impl SwapPresent {
    pub fn at(ctx: &Context<'_>) -> Option<SwapPresent> {
        // SAFETY: the context is this site's: ESI the output's swap chain
        // (present just loaded it from +CCh), EAX the sync interval.
        let (chain, interval) = unsafe {
            (raw::site::render_output_swap_present::chain(ctx)?, raw::site::render_output_swap_present::interval(ctx))
        };
        Some(SwapPresent { chain, interval })
    }

    pub fn interval(&self) -> u32 {
        self.interval
    }

    /// Present with `flags`, the HRESULT the engine's own call would answer.
    /// A flip-model Present unbinds the back buffer from the pipeline
    /// (IDXGISwapChain::Present's remarks), so the render backend's cached
    /// render targets are marked changed: its next flush binds them again,
    /// as the engine's next frame expects them bound.
    pub fn present_flip(self, _: &Thread, flags: u32) -> u32 {
        // SAFETY: IDXGISwapChain::Present of the game's live swap chain on
        // the thread that renders, as the engine's own call.
        let presented = unsafe { raw::engine_swap_chain_present(Some(self.chain), self.interval, flags) };
        // SAFETY: the render backend's global, set once; its slot 0's
        // changed byte, which its own set_render_targets writes on this thread.
        unsafe {
            if let Some(backend) = raw::image::backend_global().backend() {
                *backend.render_target0_changed() = 1;
            }
        }
        presented
    }
}

/// resize's ResizeBuffers flags (`render_output.resize_buffers`): the
/// engine pushes 0; a swap chain made with a flag must be given it again.
pub fn set_resize_flags(ctx: &Context<'_>, flags: u32) {
    // SAFETY: the context is this site's: the pushed flags' slot, by its ESP,
    // read by the ResizeBuffers call right after.
    unsafe {
        if let Some(frame) = raw::site::render_output_resize_buffers::frame(ctx) {
            *frame.flags() = flags;
        }
    }
}

/// The system cursor's position mouse_helper::get_cursor_position read
/// (`cursor.read`), before it takes the window's origin from it.
pub struct CursorRead<'t> {
    frame: raw::CursorReadFrame,
    site: PhantomData<&'t ()>,
}

impl<'t> CursorRead<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<CursorRead<'t>> {
        // SAFETY: the context is this site's: its POINT, by its ESP.
        unsafe { raw::site::cursor_read::frame(ctx) }.map(|frame| CursorRead { frame, site: PhantomData })
    }

    pub fn point(&self) -> Point {
        // SAFETY: the POINT GetCursorPos wrote, the function's own local.
        unsafe { Point { x: *self.frame.x() as i32, y: *self.frame.y() as i32 } }
    }

    pub fn set(&self, point: Point) {
        // SAFETY: the same local, read by the function right after.
        unsafe {
            *self.frame.x() = point.x as u32;
            *self.frame.y() = point.y as u32;
        }
    }
}

/// The game's cursor position mouse_helper::set_cursor_position was given
/// (`cursor.set`), before it adds the window's origin and calls SetCursorPos.
pub struct CursorSet<'t> {
    frame: raw::CursorSetFrame,
    site: PhantomData<&'t ()>,
}

impl<'t> CursorSet<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<CursorSet<'t>> {
        // SAFETY: the context is this site's: its two stack arguments, by its ESP.
        unsafe { raw::site::cursor_set::frame(ctx) }.map(|frame| CursorSet { frame, site: PhantomData })
    }

    pub fn point(&self) -> Point {
        // SAFETY: the function's arguments, its own (stdcall).
        unsafe { Point { x: *self.frame.x() as i32, y: *self.frame.y() as i32 } }
    }

    pub fn set(&self, point: Point) {
        // SAFETY: the same arguments, read by the function right after.
        unsafe {
            *self.frame.x() = point.x as u32;
            *self.frame.y() = point.y as u32;
        }
    }
}

/// engine_world's window client size (`engine.client_size`) answered with
/// `size`: the two floats into its argument, EAX the argument, as the
/// function answers; false (nothing written) without one.
pub fn answer_client_size(ctx: &mut Context<'_>, size: Size) -> bool {
    // SAFETY: the context is this site's: the caller's two-float room, its
    // one argument, by its ESP.
    let Some(room) = (unsafe { raw::site::engine_client_size::frame(ctx).map(|frame| frame.size()) }) else {
        return false;
    };
    if room.is_null() {
        return false;
    }
    // SAFETY: the caller's room for two floats (every caller passes a local of eight bytes).
    unsafe {
        room.write_unaligned(size.width as f32);
        room.add(1).write_unaligned(size.height as f32);
    }
    ctx.set_reg(Reg::Eax, room as usize as u32);
    true
}
