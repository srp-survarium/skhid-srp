//! The stage_lights constant for the shadow-steps pack. One binding
//! per pass, including each shadow face and each stencil pass.

use super::render_stage::register_host;
use super::world::read;
use super::{Context, Lock};
use crate::{shadow_steps::offsets, raw};

struct Steps(raw::ConstantHost);

// SAFETY: the backend owns the registered host for the life of the process.
// The constructor publishes the handle. Only the render thread uses it.
unsafe impl Send for Steps {}

static HOST: Lock<Option<Steps>> = Lock::new(None);

pub fn register(ctx: &Context<'_>) {
    let next = register_host(c"srp_shadow_steps").map(Steps);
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
        let host = HOST.with(ctx.thread(), |slot| slot.as_ref().map(|steps| steps.0))?;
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

    fn write(self, width: f32) {
        let row = offsets(width);
        // SAFETY: current checked the active float4. set_ps_constant copies
        // its four floats synchronously while the same pass is bound.
        unsafe { raw::engine_set_ps_constant(Some(self.host), Some(self.backend), row.as_ptr()) };
    }
}

macro_rules! draw {
    ($name:ident, $site:ident) => {
        pub fn $name(ctx: &Context<'_>) {
            let Some(binding) = Binding::current(ctx) else { return };
            // SAFETY: all five sites hold the live stage_lights pointer
            // used to read the host at +180h. This same stage supplies
            // +220h to the setter, with no width change in between.
            let Some(width) = (unsafe { raw::site::$site::stage(ctx).map(|s| read(s.shadow_width())) }) else {
                return;
            };
            binding.write(width);
        }
    };
}

draw!(spot, shadow_steps_spot);
draw!(plane, shadow_steps_plane);
draw!(face_box, shadow_steps_face_box);
draw!(face_volume, shadow_steps_face_volume);
draw!(face_point, shadow_steps_face_point);
