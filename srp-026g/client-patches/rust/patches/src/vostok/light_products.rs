//! The stage_lights constant for the light-products pack. One binding
//! per pass, including each shadow face and each stencil pass.

use super::render_stage::register_host;
use super::world::{floats, read};
use super::{Context, Lock};
use crate::{light_products::energy, raw};

struct Energy(raw::ConstantHost);

// SAFETY: the backend owns the registered host for the life of the process.
// The constructor publishes the handle. Only the render thread uses it.
unsafe impl Send for Energy {}

static HOST: Lock<Option<Energy>> = Lock::new(None);

pub fn register(ctx: &Context<'_>) {
    let next = register_host(c"srp_light_energy").map(Energy);
    HOST.with(ctx.thread(), |slot| *slot = next);
}

struct Binding {
    host: raw::ConstantHost,
    backend: raw::Backend,
}

impl Binding {
    /// As in backend::set_ps_constant (0x132A90). Leave the game's
    /// programs and the shared positional light buffer alone.
    fn current(ctx: &Context<'_>) -> Option<Self> {
        let host = HOST.with(ctx.thread(), |slot| slot.as_ref().map(|energy| energy.0))?;
        // SAFETY: every draw site is after apply_pass, on the render thread.
        // The backend owns both the binding stamp and the registered host.
        let backend = unsafe { raw::image::backend_global().backend()? };
        // SAFETY: the host's pixel binding and the backend's stamp belong to
        // this pass. A stale host, an absent slot or a wrong size cannot bind.
        let bound = unsafe {
            read(host.bound_program()) == read(backend.pixel_program_stamp())
                && read(host.pixel_slot()) != u16::MAX
                && read(host.pixel_bytes()) == 16
        };
        bound.then_some(Self { host, backend })
    }

    /// The caller holds the pass's live light on the render thread.
    unsafe fn write(self, light: raw::Light, range: f32) {
        // SAFETY: render_light and render_shadowed_light copy the three
        // consecutive floats at light+204h to light_color and give the
        // following float directly to light_intensity.
        let color = unsafe { floats(light.color()) };
        // SAFETY: same light, the adjacent scalar at light+210h.
        let intensity = unsafe { read(light.intensity()) };
        let row = energy(color, intensity, range);
        // SAFETY: current checked the active float4. set_ps_constant copies
        // its four floats synchronously while the same pass is bound.
        unsafe { raw::engine_set_ps_constant(Some(self.host), Some(self.backend), row.as_ptr()) };
    }
}

// Read the exact range each path just bound, before the next setter
// reuses that slot. In particular type 1 overwrites its range at 0x19510D.
macro_rules! local {
    ($name:ident, $site:ident, $range:ident) => {
        pub fn $name(ctx: &Context<'_>) {
            use raw::site::$site as site;
            let Some(binding) = Binding::current(ctx) else { return };
            // SAFETY: this render_light site holds its second argument in EBX
            // and the live frame in ESP. The preceding range write has returned.
            let (Some(light), Some(frame)) = (unsafe { site::light(ctx) }, unsafe { site::frame(ctx) }) else { return };
            // SAFETY: the value passed to the game's setter at this site.
            let range = unsafe { read(frame.$range()) };
            // SAFETY: this draw still owns the light, with its pass bound.
            unsafe { binding.write(light, range) };
        }
    };
}

local!(point, light_products_point, range);
local!(spot, light_products_spot, spot_range);
local!(volume, light_products_volume, range);
local!(capsule, light_products_capsule, range);
local!(box_light, light_products_box, range);
local!(plane, light_products_plane, plane_range);

macro_rules! face {
    ($name:ident, $site:ident) => {
        pub fn $name(ctx: &Context<'_>) {
            use raw::site::$site as site;
            let Some(binding) = Binding::current(ctx) else { return };
            // SAFETY: render_shadowed_light still has the second argument at
            // EBP+0Ch, reloaded by the instruction here.
            let Some(light) = (unsafe { site::args(ctx).and_then(|args| args.light()) }) else { return };
            // SAFETY: ESP+30h is the scalar the preceding setter just read.
            let Some(range) = (unsafe { site::frame(ctx).map(|frame| read(frame.range())) }) else { return };
            // SAFETY: the shadow face's light is live for this pass.
            unsafe { binding.write(light, range) };
        }
    };
}

face!(shadow_box, light_products_shadow_box);
face!(shadow_volume, light_products_shadow_volume);

pub fn shadow_point(ctx: &Context<'_>) {
    use raw::site::light_products_shadow_point as site;
    let Some(binding) = Binding::current(ctx) else { return };
    // SAFETY: render_shadowed_light has its light at EBP+0Ch (0x194669).
    let Some(light) = (unsafe { site::args(ctx).and_then(|args| args.light()) }) else { return };
    // SAFETY: only this inlined write takes the raw range at light+260h.
    let range = unsafe { read(light.range()) };
    // SAFETY: the current face still owns its light and pixel bindings.
    unsafe { binding.write(light, range) };
}
