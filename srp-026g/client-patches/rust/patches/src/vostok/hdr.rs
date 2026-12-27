//! DXGI and D3D11 boundary for the optional display path. A creation
//! attempt publishes the new swap chain only with both passes ready.
//! The monitor and buffers can change independently of the swap chain.

mod compiler;
pub(super) mod draw;

use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::{NonNull, null_mut};

use super::{Context, Thread};
use crate::raw;
pub(crate) use draw::Passes;

const FP16: u32 = 10;
const UNORM: u32 = 28;
const FLIP_DISCARD: u32 = 4;
const SCRGB: u32 = 1; // RGB_FULL_G10_NONE_P709
const HDR10: u32 = 12; // RGB_FULL_G2084_NONE_P2020
const OUTPUT6: [u8; 16] = [0xe8, 0x46, 0x83, 0x06, 0xec, 0xaa, 0x84, 0x4b, 0xad, 0xd7, 0x13, 0x7f, 0x51, 0x3f, 0x77, 0xa1];
const SWAP3: [u8; 16] = [0xdb, 0x9b, 0xd9, 0x94, 0xf8, 0xf1, 0xb0, 0x4a, 0xb2, 0x36, 0x7d, 0xa0, 0x17, 0x0e, 0xda, 0xb1];

pub(super) fn ok(hr: u32) -> bool {
    hr & (1 << 31) == 0
}

/// One owned reference. Kept private to the COM boundary.
pub(super) struct Com(NonNull<c_void>);

impl Com {
    /// SAFETY: on a successful HRESULT, p must be a COM out parameter
    /// with a reference transferred to this object.
    pub(super) unsafe fn take(hr: u32, p: *mut c_void) -> Option<Self> {
        NonNull::new(p).filter(|_| ok(hr)).map(Self)
    }

    pub(super) fn ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: IUnknown::Release for our single reference.
        unsafe { raw::engine_dxgi_release(self.ptr()) };
    }
}

#[derive(Clone, Copy)]
pub(super) struct Device(NonNull<c_void>);

impl Device {
    pub(super) fn ptr(self) -> *mut c_void {
        self.0.as_ptr()
    }
}

pub(super) struct Graphics {
    pub(super) device: Device,
    pub(super) immediate: raw::ImmediateContext,
    factory: NonNull<c_void>,
}

impl Graphics {
    pub(super) fn get() -> Option<Self> {
        // SAFETY: the render device global is set before output creation.
        let device = unsafe { raw::image::device_global().device() }?;
        // SAFETY: the device owns these interfaces through output destruction.
        let (d3d, immediate, factory) = unsafe { (device.d3d(), device.context(), device.factory()) };
        Some(Self { device: Device(NonNull::new(d3d.cast())?), immediate: immediate?,
                    factory: NonNull::new(factory.cast())? })
    }
}

/// A peak reported by a connected display which is actually running HDR.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Peak(f32);

impl Peak {
    fn parse(desc: &[u32; 36]) -> Option<Self> {
        // DXGI_OUTPUT_DESC1 on x86. AttachedToDesktop +50h, ColorSpace
        // +60h, MaxLuminance +88h. Do not invent a peak for a missing EDID.
        let nits = f32::from_bits(desc[34]);
        (desc[20] != 0 && desc[24] == HDR10 && (100.0..=10000.0).contains(&nits)).then_some(Self(nits))
    }

    pub(crate) fn nits(self) -> f32 {
        self.0
    }
}

/// SAFETY: a live IDXGIOutput borrowed for this call.
unsafe fn peak(output: NonNull<c_void>) -> Option<Peak> {
    // SAFETY: the first method of the live output is QueryInterface.
    let table = unsafe { *output.as_ptr().cast::<*const *mut c_void>() };
    // SAFETY: the first pointer in this interface's method table.
    let query = NonNull::new(unsafe { *table })?;
    let mut extended = null_mut();
    // SAFETY: IID_IDXGIOutput6 with space for one owned interface.
    let result = unsafe {
        raw::engine_com_query_interface(query, output.as_ptr(), OUTPUT6.as_ptr().cast(), &mut extended)
    };
    // SAFETY: the reference just returned by QueryInterface.
    let output6 = unsafe { Com::take(result, extended) }?;
    let mut desc = [0u32; 36];
    // SAFETY: the retained Output6 and 144 bytes for its 32-bit descriptor.
    let result = unsafe { raw::engine_hdr_output_desc(output6.ptr(), desc.as_mut_ptr().cast()) };
    if !ok(result) { return None }
    Peak::parse(&desc)
}

fn containing(chain: raw::SwapChain) -> Option<Peak> {
    let mut monitor = null_mut();
    // SAFETY: the live swap chain on the render thread and one output slot.
    let result = unsafe { raw::engine_hdr_chain_output(Some(chain), &mut monitor) };
    // SAFETY: GetContainingOutput adds a reference on success.
    let output = unsafe { Com::take(result, monitor) }?;
    // SAFETY: retained by output for this call.
    unsafe { peak(output.0) }
}

fn colour_space(chain: raw::SwapChain, space: u32) -> bool {
    // SAFETY: the live swap chain's method table begins with IUnknown.
    let table = unsafe { chain.methods() };
    // SAFETY: read the QueryInterface entry of that table.
    let Some(query) = NonNull::new(unsafe { *table.cast::<*mut c_void>() }) else { return false };
    let mut extended = null_mut();
    // SAFETY: IID_IDXGISwapChain3 and space for one owned interface.
    let result = unsafe {
        raw::engine_hdr_chain_query(query, Some(chain), SWAP3.as_ptr().cast(), &mut extended)
    };
    // SAFETY: QueryInterface transferred a reference on success.
    let Some(swap) = (unsafe { Com::take(result, extended) }) else { return false };
    let mut flags = 0;
    // SAFETY: the retained SwapChain3 and a UINT for the support flags.
    let result = unsafe { raw::engine_hdr_check_colour(swap.ptr(), space, &mut flags) };
    if !ok(result) || flags & 1 == 0 { return false }
    // SAFETY: the chain advertises presentation in this colour space.
    ok(unsafe { raw::engine_hdr_set_colour(swap.ptr(), space) })
}

/// Only used for equality, never dereferenced.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Id(u32);

pub(crate) struct Output<'a> {
    output: raw::ResRenderOutput,
    site: PhantomData<&'a Thread>,
}

impl<'a> Output<'a> {
    fn of(output: Option<raw::ResRenderOutput>) -> Option<Self> {
        Some(Self { output: output?, site: PhantomData })
    }

    pub(crate) fn targets(ctx: &'a Context<'_>) -> Option<Self> {
        // SAFETY: EDI at the start of update_targets, before GetBuffer.
        Self::of(unsafe { raw::site::render_output_targets::output(ctx) })
    }

    pub(crate) fn release_views(ctx: &'a Context<'_>) -> Option<Id> {
        // SAFETY: ESI in resize, still owning the old views.
        Self::of(unsafe { raw::site::render_output_release_views::output(ctx) }).map(|o| o.id())
    }

    pub(crate) fn closing(ctx: &'a Context<'_>) -> Option<Id> {
        // SAFETY: ESI at the beginning of the output destructor.
        Self::of(unsafe { raw::site::render_output_closing::output(ctx) }).map(|o| o.id())
    }

    pub(crate) fn scene(ctx: &'a Context<'_>) -> Option<Self> {
        // SAFETY: render_flash_ui's second argument is the frame's window.
        Self::of(unsafe { raw::site::render_flash_ui::frame(ctx)?.window()?.output() })
    }

    pub(crate) fn present(ctx: &'a Context<'_>) -> Option<Self> {
        // SAFETY: ESI at render_output.present, before the driver Present.
        Self::of(unsafe { raw::site::render_output_present::output(ctx) })
    }

    pub(crate) fn id(&self) -> Id {
        Id(self.output.address())
    }

    pub(super) fn identity(output: raw::ResRenderOutput) -> Id {
        Id(output.address())
    }

    fn chain(&self) -> Option<raw::SwapChain> {
        // SAFETY: this live output owns its swap chain.
        unsafe { self.output.swap_chain() }
    }

    pub(crate) fn panel(&self) -> Option<Peak> {
        containing(self.chain()?)
    }

    pub(crate) fn expand(&self, passes: &Passes, levels: [f32; 4]) -> bool {
        let Some(g) = Graphics::get() else { return false };
        passes.scene(g.immediate, levels);
        true
    }

    pub(crate) fn finish(&self, passes: &Passes, levels: Option<[f32; 4]>) {
        if let Some(g) = Graphics::get() {
            passes.output(g.immediate, levels);
        }
    }

    /// The only entry that changes the initial swap chain. No engine
    /// references or descriptor words escape on failure.
    pub(crate) fn create(ctx: &'a Context<'_>) -> Option<(Id, Peak, Passes)> {
        // SAFETY: EDI in initialize_swap_chain before the factory call.
        let output = unsafe { raw::site::render_output_create_swap_chain::output(ctx) }?;
        let graphics = Graphics::get()?;
        // SAFETY: this is the output's own creation thread. +90h contains
        // the complete x86 DXGI_SWAP_CHAIN_DESC (15 words).
        let mut desc = unsafe { output.buffer_width().cast::<[u32; 15]>().read_unaligned() };
        if desc[4] != UNORM || desc[7] != 1 || desc[12] != 1 {
            return None;
        }
        // Fullscreen will cover the selected monitor later. At creation
        // the window can still be on another one.
        // SAFETY: same output-selection routine as the game's SetFullscreenState.
        let selected = unsafe { raw::engine_fullscreen_output(Some(output)) };
        let requested = match NonNull::new(selected) {
            // SAFETY: selected belongs to the device for the output's lifetime.
            Some(monitor) => Some(unsafe { peak(monitor) }?),
            None => None,
        };
        desc[4] = FP16;
        desc[10] = 2;
        desc[13] = FLIP_DISCARD;
        desc[14] = 0;
        let mut swap = None;
        // SAFETY: same factory, device and complete descriptor as the
        // engine, with the flip-model fields changed in our local copy.
        let made = unsafe {
            raw::engine_factory_create_swap_chain(graphics.factory.as_ptr(), graphics.device.ptr(),
                                                  desc.as_mut_ptr().cast(), &mut swap)
        };
        let chain = swap.filter(|_| ok(made))?;
        let ready = requested.or_else(|| containing(chain)).and_then(|peak| {
            if !colour_space(chain, SCRGB) { return None }
            Some((peak, Passes::record(graphics.device, chain)?))
        });
        let Some((peak, passes)) = ready else {
            // SAFETY: no views or lists still hold its buffers. Drop the
            // unpublished chain and drain deferred destruction for the HWND.
            unsafe { raw::engine_hdr_chain_release(Some(chain)) };
            // SAFETY: the device's live immediate context on its thread.
            unsafe { raw::engine_hdr_flush(Some(graphics.immediate)) };
            return None;
        };
        // SAFETY: transfer the factory's reference, just as the engine
        // does. The owned descriptor is what resize subsequently reads.
        unsafe {
            *output.buffer_format() = FP16;
            *output.buffer_count() = 2;
            *output.swap_effect() = FLIP_DISCARD;
            *output.swap_flags() = 0;
            output.set_swap_chain(Some(chain));
        }
        Some((Id(output.address()), peak, passes))
    }

    /// Called only in update_targets following a resize. The old lists
    /// have been released, and the engine has not obtained any new views.
    pub(crate) fn rebuild(&self) -> Option<Passes> {
        let chain = self.chain()?;
        let graphics = Graphics::get()?;
        if colour_space(chain, SCRGB)
            && let Some(passes) = Passes::record(graphics.device, chain)
        {
            return Some(passes);
        }
        // SAFETY: no outstanding back-buffer references. Retain the current
        // size, two buffers and the flip flags. Switch to 8-bit SDR.
        let result = unsafe {
            raw::engine_hdr_chain_resize(Some(chain), 0, *self.output.buffer_width(), *self.output.buffer_height(), UNORM, 0)
        };
        if ok(result) {
            // SAFETY: keep the output's descriptor consistent for future resizes.
            unsafe { *self.output.buffer_format() = UNORM };
            colour_space(chain, 0);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_connected_hdr_panel_with_a_real_peak() {
        let mut desc = [0u32; 36];
        desc[20] = 1;
        desc[24] = HDR10;
        desc[34] = 600f32.to_bits();
        assert_eq!(Peak::parse(&desc), Some(Peak(600.)));
        desc[20] = 0;
        assert_eq!(Peak::parse(&desc), None);
        desc[20] = 1;
        for space in [0, SCRGB] {
            desc[24] = space;
            assert_eq!(Peak::parse(&desc), None);
        }
        desc[24] = HDR10;
        for bad in [0., -1., 99., 10001., f32::NAN, f32::INFINITY] {
            desc[34] = bad.to_bits();
            assert_eq!(Peak::parse(&desc), None);
        }
    }
}
