//! The detail of the surfaces' textures where the scene's colour is computed
//! at fewer points than the window has pixels (renderer-026g.md 10.1, "Below
//! native resolution"). The device picks a texture's level by how far apart
//! the pixels it draws lie on it, which is the samples' distance, while the
//! samples of many frames add up to the window's pixels. So the G-buffer's
//! programs sample with the engine's own states, their level moved by the
//! logarithm of the one over the other: the level the window's size picks.
//! The render thread's.

use core::ffi::c_void;
use core::ptr::{null_mut, write, NonNull};

use super::sync::{Lock, ThreadBound};
use super::{hud_options_gate_Surfaces as SURFACES, Context, GateState, Thread};
use crate::raw;

/// A D3D11_SAMPLER_DESC as words; MipLODBias is the fifth.
type SamplerDesc = [u32; 13];
const MIP_LOD_BIAS: usize = 4;
/// The engine's cache of sampler states has as many (state_cache<.., 32>).
const STATES: usize = 32;

/// One reference to a sampler state of ours.
struct Sampler(NonNull<c_void>);

impl Drop for Sampler {
    fn drop(&mut self) {
        // SAFETY: the reference CreateSamplerState gave.
        unsafe { raw::engine_dxgi_release(self.0.as_ptr()) };
    }
}

/// The states made of the engine's, whose own live as long as the device.
struct Finer {
    bias: f32,
    made: [Option<(u32, Sampler)>; STATES],
}

enum Detail {
    /// The engine's own states.
    Own(Option<ThreadBound<Finer>>),
    /// The surfaces are being drawn.
    Finer(ThreadBound<Finer>),
}

/// Whether the surfaces are being drawn with the finer states: outside their
/// draws, and at the window's own size always, `samplers.pixel` costs a compare.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Surfaces {
    Own,
    Finer,
}

impl GateState for Surfaces {
    const INACTIVE: Self = Self::Own;
}

static DETAIL: Lock<Detail> = Lock::new(Detail::Own(None));

/// The next draw sets its samplers on the device again.
fn samplers_again() {
    // SAFETY: the backend's global, set before any stage runs; a flag of the
    // render thread's own.
    unsafe {
        if let Some(backend) = raw::image::backend_global().backend() {
            write(backend.ps_samplers_changed(), 1);
        }
    }
}

/// The surfaces' draws begin: their textures with `bias` levels more.
pub fn begin(thread: &Thread, bias: f32) {
    DETAIL.with(thread, |detail| {
        let made = match core::mem::replace(detail, Detail::Own(None)) {
            Detail::Own(made) => made,
            Detail::Finer(made) => Some(made),
        };
        *detail = Detail::Finer(made.filter(|made| made.get(thread).is_some_and(|made| made.bias == bias)).unwrap_or_else(|| {
            ThreadBound::new(thread, Finer { bias, made: [const { None }; STATES] })
        }));
    });
    SURFACES.update(thread, |surfaces| *surfaces = Surfaces::Finer);
    samplers_again();
}

/// They are done; nothing when none had begun.
pub fn end(thread: &Thread) {
    let ended = DETAIL.with(thread, |detail| match core::mem::replace(detail, Detail::Own(None)) {
        Detail::Finer(made) => {
            *detail = Detail::Own(Some(made));
            true
        }
        own => {
            *detail = own;
            false
        }
    });
    if ended {
        SURFACES.update(thread, |surfaces| *surfaces = Surfaces::Own);
        samplers_again();
    }
}

/// The scale is gone, and the states made for it.
pub fn let_go(thread: &Thread) {
    end(thread);
    DETAIL.with(thread, |detail| *detail = Detail::Own(None));
}

impl Finer {
    fn of(&mut self, own: u32) -> *mut c_void {
        let known = self.made.iter().position(|made| made.as_ref().is_none_or(|(state, _)| *state == own));
        let place = known.expect("surface_detail: more sampler states than the engine keeps");
        self.made[place].get_or_insert_with(|| (own, finer(own, self.bias))).1.0.as_ptr()
    }
}

/// `own`, its level moved by `bias`.
fn finer(own: u32, bias: f32) -> Sampler {
    let mut desc: SamplerDesc = [0; 13];
    let mut state = null_mut();
    // SAFETY: a state the engine is about to set, room for its descriptor,
    // and the device both are of, which makes one more from it.
    unsafe {
        raw::engine_sampler_state_get_desc(own as usize as *mut c_void, desc.as_mut_ptr().cast());
        desc[MIP_LOD_BIAS] = (f32::from_bits(desc[MIP_LOD_BIAS]) + bias).to_bits();
        let device = raw::image::device_global().device().expect("surface_detail: the device");
        raw::engine_device_create_sampler_state(device.d3d().cast(), desc.as_ptr().cast(), &mut state);
    }
    Sampler(NonNull::new(state).expect("surface_detail: a sampler state"))
}

/// At `samplers.pixel`: whether the slot was set here, with a finer state.
pub fn set(ctx: &Context<'_>) -> bool {
    use raw::site::samplers_pixel as site;
    DETAIL.with(ctx.thread(), |detail| {
        let Detail::Finer(finer) = detail else { return false };
        let Some(finer) = finer.get_mut(ctx.thread()) else { return false };
        // SAFETY: the site: EDI the slot's state, not 0, EBX its number; the
        // device's context, whose PSSetSamplers the site is about to call.
        unsafe {
            let own = super::world::read(site::state(ctx) as usize as *mut u32);
            let state = finer.of(own);
            let d3d = raw::image::device_global().device().and_then(|device| device.context());
            raw::engine_context_ps_set_samplers(d3d, site::slot(ctx), 1, &state);
        }
        true
    })
}
