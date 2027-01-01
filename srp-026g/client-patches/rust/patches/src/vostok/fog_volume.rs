//! The fog volumes' engine side (patch 590, docs/notes/fog-volumes.md): the
//! zones that are on, the constants of the programs, their half-size
//! targets, and the draws in stage_volume_fog::execute.

use core::ffi::{CStr, c_void};
use core::ptr::{null, null_mut, write};

use super::collection::BoundedVec;
use super::render_size::{ColourTarget, Size};
use super::render_stage::{RenderSceneId, register_host};
use super::world::{ZoneState, floats, for_each_damage_zone, read};
use super::{Context, Lock, Thread, ThreadBound};
use crate::fog_volumes::{Bounds, CLOUDS, Drawn, Frame, Pass, ProbeReach, Side, VOLUMES, Volumes, ZoneIndex};
use crate::raw;

/// The damage zones of the loaded project that are on, by their place among
/// them: the project's vector has them in the order of its config.
pub struct ZonesOn([u32; 8]);

impl ZonesOn {
    /// On the thread that steps the world, outside its step.
    pub fn now(thread: &Thread) -> ZonesOn {
        let (mut on, mut index) = ([0u32; 8], 0);
        for_each_damage_zone(thread, |zone| {
            if let Some(word) = on.get_mut(index / 32)
                && zone.state() == ZoneState::Active
            {
                *word |= 1 << (index % 32);
            }
            index += 1;
        });
        ZonesOn(on)
    }

    pub fn has(&self, zone: ZoneIndex) -> bool {
        self.0[zone.get() / 32] >> (zone.get() % 32) & 1 != 0
    }
}

/// At `game.frame_end`: the frame's milliseconds.
pub fn frame_milliseconds(ctx: &Context<'_>) -> u32 {
    // SAFETY: the site's EDI, game::tick's own count.
    unsafe { raw::site::game_frame_end::dt(ctx) }
}

// The programs' constants (shaders/sm_4_0/fog_volume.h).
const FRAME: usize = 0;
const LOW: usize = 1;
const HIGH: usize = 2;
const SUN: usize = 3;
const SHADE: usize = 4;
const DRIFT: usize = 5;
const CLOUD: usize = 6;
const ACROSS: usize = 7;
const SHADOWS: usize = 8;
const CASCADES: usize = 4;
const NAMES: [&CStr; SHADOWS + CASCADES] = [
    c"srp_fog_frame", c"srp_fog_low", c"srp_fog_high", c"srp_fog_sun", c"srp_fog_shade", c"srp_fog_drift", c"srp_fog_clouds", c"srp_fog_across",
    c"m_shadow0", c"m_shadow1", c"m_shadow2", c"m_shadow3",
];
const MAPS: [&CStr; CASCADES] =
    [c"t_cascaded_shadow_map0", c"t_cascaded_shadow_map1", c"t_cascaded_shadow_map2", c"t_cascaded_shadow_map3"];

#[derive(Clone, Copy)]
struct Hosts([raw::ConstantHost; NAMES.len()]);

// SAFETY: a constant host lives as long as the backend that made it, the
// process; only its address crosses from the constructor's thread to the
// render thread, which alone writes through it (set_ps_constant).
unsafe impl Send for Hosts {}

static HOSTS: Lock<Option<Hosts>> = Lock::new(None);

/// At `volume_fog.constructed`, where the stage registers its own.
pub fn register(ctx: &Context<'_>) {
    let hosts = NAMES.map(register_host);
    if hosts.iter().all(Option::is_some) {
        HOSTS.with(ctx.thread(), |slot| *slot = Some(Hosts(hosts.map(|host| host.expect("just tested")))));
    }
}

/// DXGI_FORMAT_R16G16B16A16_FLOAT and R16G16_FLOAT.
const LIGHT: u32 = 10;
const DEPTH: u32 = 34;
/// The pixel slots the programs read by number, as the glass layer's: the
/// engine binds none so high. The probe's cube, a half-size light, the
/// half-size depths.
const FIRST_SLOT: u32 = 118;
/// $user$generic0, the scene.
const SCENE: usize = 55;

/// What the passes before the last draw: the fog's light, then evened out
/// along its rows into `rows`, then along its columns back into `light`.
struct Half {
    size: Size,
    light: ColourTarget,
    depth: ColourTarget,
    rows: ColourTarget,
}

static HALF: Lock<Option<ThreadBound<Half>>> = Lock::new(None);

/// No map with fog: the targets go.
pub fn let_go(thread: &Thread) {
    drop(HALF.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok()));
}

fn half(thread: &Thread, size: Size) -> Option<Half> {
    match HALF.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok()) {
        Some(kept) if kept.size == size => Some(kept),
        _ => Some(Half {
            size,
            light: ColourTarget::make(thread, size, LIGHT)?,
            depth: ColourTarget::make(thread, size, DEPTH)?,
            rows: ColourTarget::make(thread, size, LIGHT)?,
        }),
    }
}

/// What lights the fog in the shade.
struct Probe {
    /// Its diffuse cube's shader view.
    cube: u32,
    strength: f32,
}

/// What a draw needs of the frame.
struct Drawing {
    backend: raw::Backend,
    d3d: raw::ImmediateContext,
    context: raw::RendererContext,
    stage: raw::StageVolumeFog,
    effect: raw::ResEffect,
    hosts: Hosts,
}

impl Drawing {
    /// At the site `side` is drawn at.
    fn at(ctx: &Context<'_>, side: Side) -> Option<Drawing> {
        let hosts = HOSTS.with(ctx.thread(), |slot| *slot)?;
        // SAFETY: the renderer whose stages are running (EDI), its fog stage
        // in their vector, or that stage executing (EBP); its context is the
        // frame's; the globals are made before any stage runs.
        unsafe {
            let stage = match side {
                Side::Behind => raw::site::glass_layer_stage_done::renderer(ctx)?.stages()?.volume_fog()?,
                Side::Over => raw::site::volume_fog_execute::stage(ctx)?,
            };
            Some(Drawing {
                backend: raw::image::backend_global().backend()?,
                d3d: raw::image::device_global().device()?.context()?,
                context: stage.context()?,
                stage,
                effect: stage.effect()?,
                hosts,
            })
        }
    }

    fn set(&self, host: usize, value: *const f32) {
        // SAFETY: the pass's program is bound; the host's binding copies the
        // constant's bytes of `value`, which each caller gives whole.
        unsafe { raw::engine_set_ps_constant(Some(self.hosts.0[host]), Some(self.backend), value) };
    }

    fn set_volumes(&self, host: usize, frame: &Frame, of: impl Fn(&Drawn) -> [f32; 4]) {
        let mut values = [[0.0; 4]; VOLUMES];
        for (value, volume) in values.iter_mut().zip(frame.volumes.iter()) {
            *value = of(volume);
        }
        self.set(host, values.as_flattened().as_ptr());
    }

    /// `targets` alone bound, without a depth-stencil, under a viewport of `size`.
    fn target(&self, targets: [Option<raw::RenderTarget>; 2], size: [f32; 2]) {
        let viewport = [0.0, 0.0, size[0], size[1], 0.0, 1.0];
        let [a, b] = targets;
        // SAFETY: backend::set_render_targets and set_viewports as the stage
        // calls them (0x1AED12..0x1AED85); no depth-stencil view is a state
        // the flush binds.
        unsafe {
            raw::engine_set_render_targets(a, b, None, None, Some(self.backend));
            write(self.backend.depth_stencil(), 0);
            write(self.backend.depth_stencil_dirty(), 1);
            raw::engine_set_viewports(viewport.as_ptr(), Some(self.backend));
        }
    }

    /// No target bound, on the device too: what was one can be read.
    fn release(&self) {
        // SAFETY: the backend's reset, then the device's own with no views;
        // the backend is told its slots are to be set again.
        unsafe {
            raw::engine_reset_render_targets(Some(self.backend));
            raw::engine_context_om_set_render_targets(Some(self.d3d), 0, null(), null_mut());
            write(self.backend.render_target0_changed(), 1);
            write(self.backend.render_target1_changed(), 1);
            write(self.backend.depth_stencil_dirty(), 1);
        }
    }

    /// What the programs read by slot, or none of it.
    fn slots(&self, views: [u32; 3]) {
        let views = views.map(|view| view as usize as *mut c_void);
        // SAFETY: slots the engine never binds; the views are alive for the draw.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT, 3, views.as_ptr()) };
    }

    /// The light of the probe a place is in: the smallest that has it, else
    /// the largest of the scene. (The engine's own choice for the lit
    /// particles, 0x1964F6, takes a box that does not have it: abi.tsv,
    /// 0x001c3150.)
    fn probe(&self, at: [f32; 3]) -> Option<Probe> {
        // SAFETY: the scene's list of probes and the probes, the render thread's.
        unsafe {
            let (scene, view) = (self.context.scene()?, self.context.scene_view()?);
            let first = scene.probes()?;
            let count = scene.probes_end()?.index_from(first)?;
            let reach = |probe: &raw::EnvironmentProbe| match read(probe.geometry()) {
                0 => ProbeReach::sphere(floats(probe.world()), read(probe.radius())),
                _ => ProbeReach::cuboid(floats(probe.world())),
            };
            let (probe, _) = (0..count).filter_map(|i| first.at(i).probe()).map(|probe| (probe, reach(&probe)))
                .min_by(|(_, a), (_, b)| a.before(b, at))?;
            Some(Probe {
                cube: read(probe.cube()?.shader_view()),
                strength: read(probe.diffuse_multiplier()) * read(view.probes_diffuse_intensity()),
            })
        }
    }

    /// The frame's sun cascades: three at the lowest shadow quality, none
    /// without the sun's shadows.
    fn cascades(&self) -> usize {
        // SAFETY: the frame's maps; the options live as long as the renderer.
        let (shadowed, low) = unsafe {
            (self.context.cascade_maps().at(0).texture().is_some(),
             raw::image::render_options_global().options().is_some_and(|options| read(options.shadow_quality()) == 0))
        };
        match (shadowed, low) {
            (false, _) => 0,
            (true, true) => CASCADES - 1,
            (true, false) => CASCADES,
        }
    }

    /// The smoke grenades' clouds, and which side of them this draws.
    fn set_clouds(&self, frame: &Frame, side: Side) {
        let mut values = [[0.0; 4]; CLOUDS];
        for (value, [x, y, z]) in values.iter_mut().zip(frame.clouds.iter()) {
            *value = [*x, *y, *z, if side == Side::Behind { 2.0 } else { 1.0 }];
        }
        self.set(CLOUD, values.as_flattened().as_ptr());
    }

    fn set_sun(&self, cascades: usize) {
        for (cascade, name) in MAPS.iter().enumerate().take(cascades) {
            // SAFETY: the context's matrices and maps are the frame's, written
            // by stage_shadow_direct before this stage; the program is bound,
            // as for the shadow mask's own set_overwrite (sun_shadow_mask.rs).
            unsafe {
                let m: [f32; 16] = floats(self.context.view_to_shadow().add(16 * cascade));
                let transposed: [f32; 16] = core::array::from_fn(|i| m[(i % 4) * 4 + i / 4]);
                self.set(SHADOWS + cascade, transposed.as_ptr());
                let map = self.context.cascade_maps().at(cascade).texture();
                if raw::engine_ps_texture_set(Some(self.backend.ps_textures()), name.as_ptr().cast(), map) != 0 {
                    write(self.backend.ps_textures_changed(), 1);
                }
            }
        }
    }

    /// One pass over the pixels of `bounds`, by the engine's own box and its
    /// vertex program: the box's far sides, so it is drawn from inside too.
    fn draw(&self, pass: Pass, side: Side, frame: &Frame, bounds: &Bounds, probe: f32, across: [f32; 2]) {
        // SAFETY: the stage's effect, with the techniques its compile appended.
        unsafe {
            write(self.effect.technique(), pass.technique());
            raw::engine_apply_effect_pass(Some(self.effect));
            raw::engine_set_ps_constant(self.stage.eye_ray(), Some(self.backend), self.context.eye_ray_x().cast_const());
        }
        let cascades = self.cascades();
        let most = frame.volumes.iter().map(|volume| volume.look.extinction).fold(0.0, f32::max);
        self.set(FRAME, [frame.volumes.len() as f32, cascades as f32, most, probe].as_ptr());
        let with = |[x, y, z]: [f32; 3], w: f32| [x, y, z, w];
        self.set_volumes(LOW, frame, |v| with(v.bounds.low(), v.look.extinction));
        self.set_volumes(HIGH, frame, |v| with(v.bounds.high(), v.look.whole_to));
        self.set_volumes(SUN, frame, |v| with(v.look.sun, v.look.edge));
        self.set_volumes(SHADE, frame, |v| with(v.look.shade, 1.0 / v.look.swirl));
        self.set_volumes(DRIFT, frame, |v| with(v.drifted, 0.0));
        self.set_sun(cascades);
        self.set_clouds(frame, side);
        self.set(ACROSS, [across[0], across[1], 0.0, 0.0].as_ptr());
        let (low, high) = (bounds.low(), bounds.high());
        let mut world = [0.0f32; 16];
        for axis in 0..3 {
            world[axis * 5] = (high[axis] - low[axis]) * 0.5;
            world[12 + axis] = (high[axis] + low[axis]) * 0.5;
        }
        world[15] = 1.0;
        // SAFETY: as the stage draws a box of its own (0x1AEE70, 0x1AF192..0x1AF1A4).
        unsafe {
            raw::engine_set_world(world.as_ptr(), Some(self.context));
            raw::engine_geometry_apply(self.stage.cuboid());
            raw::engine_render_indexed(36, Some(self.backend), 4, 0, 0);
        }
    }
}

/// At `particles.partitioned`: the eye of the frame the stage draws and the
/// volumes it has in view, if it is the stage after the distortion, in
/// `scene`, with any in view.
pub fn at_particles(ctx: &Context<'_>, scene: RenderSceneId, frame: &Frame) -> Option<([f32; 3], Volumes)> {
    // SAFETY: the stage executing (EBP) and its frame's context.
    let (pass, drawn, eye, view_projection) = unsafe {
        let stage = raw::site::particles_partitioned::stage(ctx)?;
        let context = stage.context()?;
        (read(stage.pass()), context.scene().map(RenderSceneId::of), floats::<3>(context.eye()), floats::<16>(context.view_projection()))
    };
    let mut seen = Volumes::new();
    for volume in frame.volumes.iter().filter(|volume| volume.bounds.in_view(&view_projection)) {
        seen.push(*volume).expect("no more than the frame's");
    }
    (pass == super::particle_draw::AFTER_DISTORTION && drawn == Some(scene) && !seen.is_empty()).then_some((eye, seen))
}

/// The frame's volumes, those in view, over its scene: one side of the
/// smoke grenades' clouds.
pub fn draw(ctx: &Context<'_>, scene: RenderSceneId, frame: &Frame, side: Side) {
    let Some(drawing) = Drawing::at(ctx, side) else { return };
    // SAFETY: the frame's scene, its matrix, and one of its targets.
    let (drawn, view_projection, target) = unsafe {
        (drawing.context.scene().map(RenderSceneId::of), floats::<16>(drawing.context.view_projection()),
         drawing.context.targets().and_then(|table| table.places().at(SCENE).target()))
    };
    if drawn != Some(scene) {
        return;
    }
    // Those of the volumes and of the clouds the frame has in view: a cloud out of view cuts no ray of it.
    let mut seen = Frame { volumes: BoundedVec::new(), clouds: BoundedVec::new() };
    for volume in frame.volumes.iter().filter(|volume| volume.bounds.in_view(&view_projection)) {
        seen.volumes.push(*volume).expect("no more than the frame's");
    }
    for cloud in frame.clouds.iter().filter(|cloud| Bounds::of_cloud(**cloud).in_view(&view_projection)) {
        seen.clouds.push(*cloud).expect("no more than the frame's");
    }
    let Some(volumes) = seen.volumes.iter().map(|volume| volume.bounds).reduce(|all, one| all.with(&one)) else { return };
    let clouds = seen.clouds.iter().map(|cloud| Bounds::of_cloud(*cloud)).reduce(|all, one| all.with(&one));
    // Behind the clouds there is fog on the rays through them alone: that side is drawn over the clouds' boxes.
    let bounds = match (side, clouds) {
        (Side::Over, _) => volumes,
        (Side::Behind, Some(clouds)) => clouds,
        (Side::Behind, None) => return,
    };
    // SAFETY: the targets' size the context's shaders are told (screen_res), and the viewport to put back.
    let ([width, height], viewport) = unsafe { (floats::<2>(drawing.context.screen_res()), floats::<6>(drawing.backend.viewport())) };
    let size = Size { width: (width as u32).div_ceil(2), height: (height as u32).div_ceil(2) };
    let Some(half) = half(ctx.thread(), size) else { return };
    let heart = seen.volumes.iter().next().map_or([0.0; 3], |volume| volume.heart);
    let probe = drawing.probe(heart).unwrap_or(Probe { cube: 0, strength: 0.0 });

    // At half size, this side of the clouds. Behind panes each pixel walks its own ray.
    if !crate::glass_layer::behind_panes(ctx.thread()) {
        // SAFETY: the two targets' own views, on the immediate context. Where no
        // fog is drawn the later passes read no light, all let through, and a fog that ends at once.
        unsafe {
            let clear = |target: &ColourTarget, value: [f32; 4]| {
                let view = read(target.target().view()) as usize as *mut c_void;
                raw::engine_context_clear_render_target_view(Some(drawing.d3d), view, value.as_ptr());
            };
            clear(&half.light, [0.0, 0.0, 0.0, 1.0]);
            clear(&half.depth, [60000.0, 0.0, 0.0, 0.0]);
            clear(&half.rows, [0.0, 0.0, 0.0, 1.0]);
        }
        drawing.target([Some(half.light.target()), Some(half.depth.target())], [size.width as f32, size.height as f32]);
        drawing.slots([probe.cube, 0, 0]);
        drawing.draw(Pass::Fog, side, &seen, &bounds, probe.strength, [0.0; 2]);
        drawing.release();

        // Evened out along the rows, then along the columns.
        for (from, to, across) in [(&half.light, &half.rows, [1.0, 0.0]), (&half.rows, &half.light, [0.0, 1.0])] {
            drawing.target([Some(to.target()), None], [size.width as f32, size.height as f32]);
            drawing.slots([0, from.shader_view(), half.depth.shader_view()]);
            drawing.draw(Pass::Smooth, side, &seen, &bounds, probe.strength, across);
            drawing.release();
            drawing.slots([0; 3]);
        }
    }

    drawing.target([target, None], [width, height]);
    drawing.slots([probe.cube, half.light.shader_view(), half.depth.shader_view()]);
    drawing.draw(Pass::Apply, side, &seen, &bounds, probe.strength, [0.0; 2]);
    drawing.slots([0; 3]);
    drawing.release();
    // SAFETY: the viewport and the depth-stencil every stage starts from.
    unsafe {
        write(drawing.backend.depth_stencil(), read(drawing.backend.base_depth_stencil()));
        raw::engine_set_viewports(viewport.as_ptr(), Some(drawing.backend));
    }
    HALF.with(ctx.thread(), |slot| *slot = Some(ThreadBound::new(ctx.thread(), half)));
}
