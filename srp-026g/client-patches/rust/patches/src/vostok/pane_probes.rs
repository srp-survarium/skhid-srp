//! The forward probe pass of a blended pane (patch 445): the surface
//! render_forward_lighting chose a probe for, the frame's sorted probes
//! and the constants the pane's program reads their volumes from.

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering};

use super::gloss;
use super::render_stage::register_host;
use super::world::{floats, read};
use super::{Context, Lock, Thread};
use crate::pane_probes::{REACH, VOLUMES, Volume};
use crate::raw;

/// The 0.11 weathers' glass bricks: their probe program weighs the volumes
/// (pack vostok-glass). Any other pane's takes one probe whole.
const BLENDED: &[u8] = b"ported/v011w/tiled/window/glass_tile";

const NAMES: [&CStr; VOLUMES] = [
    c"srp_pane_probe_0", c"srp_pane_probe_1", c"srp_pane_probe_2", c"srp_pane_probe_3",
    c"srp_pane_probe_4", c"srp_pane_probe_5", c"srp_pane_probe_6", c"srp_pane_probe_7",
];

struct Hosts([raw::ConstantHost; VOLUMES]);

// SAFETY: the backend owns the registered hosts for the life of the process.
// The constructor publishes the handles. Only the render thread uses them.
unsafe impl Send for Hosts {}

static HOSTS: Lock<Option<Hosts>> = Lock::new(None);

pub fn register(ctx: &Context<'_>) {
    let hosts = NAMES.map(register_host);
    let next = hosts.iter().all(Option::is_some).then(|| Hosts(hosts.map(|host| host.expect("a registered host"))));
    HOSTS.with(ctx.thread(), |slot| *slot = next);
}

// One aligned, process-lifetime float each, which the bindings name. Only
// the render thread writes them, before the passes that read them.
/// What stage_gbuffer::render_models sends as smoothness_multiplier (0x177575..0x1775B7).
static GLOSS: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
/// The 0.11 weather's inscatter distance, 0 until its fog is drawn.
static INSCATTER: AtomicU32 = AtomicU32::new(0);

pub fn bind() {
    gloss::bind(c"srp_pane_gloss", &GLOSS);
    gloss::bind(c"srp_pane_inscatter", &INSCATTER);
}

/// The 0.11 weather's geometry fog is drawn with this inscatter distance.
pub(crate) fn inscatter(metres: f32) {
    INSCATTER.store(metres.to_bits(), Ordering::Relaxed);
}

/// At `pane_probes.draw`: the pass of render_model_probe_lighting is
/// applied and its own constants are set.
pub fn send(ctx: &Context<'_>, volumes: [[[f32; 4]; 4]; VOLUMES]) {
    // SAFETY: the render backend's global, made before any stage runs.
    let Some(backend) = (unsafe { raw::image::backend_global().backend() }) else { return };
    HOSTS.with(ctx.thread(), |slot| {
        let Some(hosts) = slot.as_ref() else { return };
        for (host, value) in hosts.0.iter().zip(volumes) {
            // SAFETY: as backend::set_ps_constant (0x132A90) tests it: the
            // host is bound to the program this pass applied, as a matrix
            // of four rows of four (its type's low byte the 64 bytes copied).
            let bound = unsafe {
                read(host.bound_program()) == read(backend.pixel_program_stamp())
                    && read(host.pixel_slot()) != u16::MAX
                    && read(host.pixel_bytes()) == 64
            };
            if bound {
                // SAFETY: set_ps_constant copies the 16 floats during the call.
                unsafe { raw::engine_set_ps_constant(Some(*host), Some(backend), value.as_ptr().cast()) };
            }
        }
    });
}

/// A blended pane at `pane_probes.select`, where render_forward_lighting
/// is about to draw its probe pass. The stage, the surface and the frame's
/// probes are the caller's throughout the hook.
pub(crate) struct Selection<'a> {
    _thread: &'a Thread,
    stage: raw::StageLights,
    instance: raw::RenderSurfaceInstance,
    probes: [Option<raw::EnvironmentProbe>; REACH],
    volumes: [Volume; REACH],
    count: usize,
}

impl<'a> Selection<'a> {
    pub(crate) fn at(ctx: &'a Context<'_>) -> Option<Self> {
        use raw::site::pane_probes_select as site;
        // SAFETY: EDI is the surface of the list (mov edi,[ecx] at 0x192D84)
        // and EBP the function's frame at this site.
        let (instance, stage) = unsafe { (site::instance(ctx)?, site::frame(ctx)?.stage()?) };
        // SAFETY: the surface's material, as render_forward_lighting read it
        // at 0x192D89, and its inline 260-byte name (0x16AFC1).
        let name = unsafe { super::ui::c_string(instance.surface()?.material()?.material_name(), 260) }?;
        if name.to_bytes() != BLENDED { return None }
        // SAFETY: the surface's world bound sphere, centre then radius.
        let [x, y, z, radius] = unsafe { floats(instance.sphere()) };
        // SAFETY: the stage's context and the view it draws, whose sorted
        // probes stage_visibility made for this frame (0x1B6B54); the view's
        // gloss multiplier and the option that replaces it with 1, as
        // stage_gbuffer::render_models reads them.
        let (first, end, wet) = unsafe {
            let view = stage.context()?.scene_view()?;
            let plain = read(raw::image::render_options_global().options()?.plain_gloss()) != 0;
            (view.sorted_probes()?, view.sorted_probes_end()?, if plain { 1.0 } else { read(view.gloss_multiplier()) })
        };
        GLOSS.store(wet.to_bits(), Ordering::Relaxed);
        let places = end.address().checked_sub(first.address()).filter(|bytes| bytes.is_multiple_of(4))? / 4;
        let mut selection =
            Self { _thread: ctx.thread(), stage, instance, probes: [None; REACH], volumes: [Volume::None; REACH], count: 0 };
        for place in 0..places as usize {
            // SAFETY: a place before the end of the frame's sorted list.
            let Some(probe) = (unsafe { first.at(place).probe() }) else { continue };
            // SAFETY: a live probe of the list.
            let Some(volume) = (unsafe { volume(probe) }) else { continue };
            if volume.reaches([x, y, z], radius) {
                selection.push(probe, volume);
            }
        }
        Some(selection)
    }

    /// The list is largest first: past `REACH` the largest go.
    fn push(&mut self, probe: raw::EnvironmentProbe, volume: Volume) {
        if self.count == REACH {
            self.probes.copy_within(1.., 0);
            self.volumes.copy_within(1.., 0);
            self.count -= 1;
        }
        self.probes[self.count] = Some(probe);
        self.volumes[self.count] = volume;
        self.count += 1;
    }

    /// The surface's probes in the ambient stage's order, and how many.
    pub(crate) fn volumes(&self) -> ([Volume; REACH], usize) {
        (self.volumes, self.count)
    }

    /// Draws the surface's probe pass with its probe number `own`.
    pub(crate) fn draw(&self, own: usize) {
        // SAFETY: the game's own call at 0x1930BA with another probe of the
        // frame's list: the stage, the surface and a probe with both cubes.
        unsafe { raw::engine_forward_probe_pass(Some(self.stage), Some(self.instance), self.probes[own]) };
    }
}

/// A probe the forward pass can draw (render_forward_lighting's own test,
/// 0x192E5E..0x192EAF), with where it lights.
///
/// SAFETY: `probe` is a live render probe.
unsafe fn volume(probe: raw::EnvironmentProbe) -> Option<Volume> {
    // SAFETY: the probe's flag and its two cubes, each loaded with a view.
    let drawable = unsafe {
        let loaded = |cube: Option<raw::ResTexture>| {
            cube.is_some_and(|cube| read(cube.loaded()) != 0 && read(cube.shader_view()) != 0)
        };
        read(probe.ready()) != 0 && loaded(probe.specular_cube()) && loaded(probe.diffuse_cube())
    };
    if !drawable { return None }
    // SAFETY: the probe's properties as set_properties (0x1C36F0) copied them.
    Some(unsafe {
        if read(probe.geometry()) == 0 {
            Volume::sphere(floats(probe.location()), read(probe.radius()), read(probe.inner_radius()))
        } else {
            Volume::cube(floats(probe.outer_transform()), floats(probe.inner_transform()))
        }
    })
}
