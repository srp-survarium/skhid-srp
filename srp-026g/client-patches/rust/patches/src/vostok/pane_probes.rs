//! The forward probe pass of a blended pane (patch 445): the surface
//! render_forward_lighting chose a probe for, the frame's sorted probes
//! and the constants the pane's program reads their volumes from.

use core::ffi::CStr;

use super::render_stage::register_host;
use super::world::{floats, read};
use super::{Context, Lock, Thread};
use crate::pane_probes::{REACH, VOLUMES, Volume};
use crate::raw;

/// The 0.11 weathers' glass bricks: their probe program weighs the volumes
/// (pack vostok-glass). Any other pane's takes one probe whole.
const BLENDED: &[u8] = b"ported/v011w/tiled/window/glass_tile";

const NAMES: [[&CStr; 4]; VOLUMES] = [
    [c"srp_pane_probe_0_0", c"srp_pane_probe_0_1", c"srp_pane_probe_0_2", c"srp_pane_probe_0_3"],
    [c"srp_pane_probe_1_0", c"srp_pane_probe_1_1", c"srp_pane_probe_1_2", c"srp_pane_probe_1_3"],
    [c"srp_pane_probe_2_0", c"srp_pane_probe_2_1", c"srp_pane_probe_2_2", c"srp_pane_probe_2_3"],
    [c"srp_pane_probe_3_0", c"srp_pane_probe_3_1", c"srp_pane_probe_3_2", c"srp_pane_probe_3_3"],
    [c"srp_pane_probe_4_0", c"srp_pane_probe_4_1", c"srp_pane_probe_4_2", c"srp_pane_probe_4_3"],
    [c"srp_pane_probe_5_0", c"srp_pane_probe_5_1", c"srp_pane_probe_5_2", c"srp_pane_probe_5_3"],
    [c"srp_pane_probe_6_0", c"srp_pane_probe_6_1", c"srp_pane_probe_6_2", c"srp_pane_probe_6_3"],
    [c"srp_pane_probe_7_0", c"srp_pane_probe_7_1", c"srp_pane_probe_7_2", c"srp_pane_probe_7_3"],
];

struct Hosts([[raw::ConstantHost; 4]; VOLUMES]);

// SAFETY: the backend owns the registered hosts for the life of the process.
// The constructor publishes the handles. Only the render thread uses them.
unsafe impl Send for Hosts {}

static HOSTS: Lock<Option<Hosts>> = Lock::new(None);

pub fn register(ctx: &Context<'_>) {
    let mut hosts = [[None; 4]; VOLUMES];
    for (row, names) in hosts.iter_mut().zip(NAMES) {
        *row = names.map(register_host);
    }
    let all = hosts.iter().flatten().all(Option::is_some);
    let next = all.then(|| Hosts(hosts.map(|row| row.map(|host| host.expect("a registered host")))));
    HOSTS.with(ctx.thread(), |slot| *slot = next);
}

/// At `pane_probes.draw`: the pass of render_model_probe_lighting is
/// applied and its own constants are set.
pub fn send(ctx: &Context<'_>, volumes: [[[f32; 4]; 4]; VOLUMES]) {
    // SAFETY: the render backend's global, made before any stage runs.
    let Some(backend) = (unsafe { raw::image::backend_global().backend() }) else { return };
    HOSTS.with(ctx.thread(), |slot| {
        let Some(hosts) = slot.as_ref() else { return };
        for (rows, values) in hosts.0.iter().zip(volumes) {
            for (host, value) in rows.iter().zip(values) {
                // SAFETY: as backend::set_ps_constant (0x132A90) tests it: the
                // host is bound to the program this pass applied, as one float4.
                let bound = unsafe {
                    read(host.bound_program()) == read(backend.pixel_program_stamp())
                        && read(host.pixel_slot()) != u16::MAX
                        && read(host.pixel_bytes()) == 16
                };
                if bound {
                    // SAFETY: set_ps_constant copies the four floats during the call.
                    unsafe { raw::engine_set_ps_constant(Some(*host), Some(backend), value.as_ptr()) };
                }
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
        // probes stage_visibility made for this frame (0x1B6B54).
        let (first, end) = unsafe {
            let view = stage.context()?.scene_view()?;
            (view.sorted_probes()?, view.sorted_probes_end()?)
        };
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
