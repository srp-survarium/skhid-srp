//! The fog volumes' engine side (patch 590, docs/notes/fog-volumes.md): the
//! zones that are on, the constants of the two programs, their half-size
//! targets, and the draws in stage_volume_fog::execute.

use core::ffi::{CStr, c_void};
use core::ptr::{null, null_mut, write};

use super::render_size::{ColourTarget, Size};
use super::render_stage::register_host;
use super::world::{ZoneState, floats, for_each_damage_zone, read};
use super::{Context, Lock, Thread, ThreadBound};
use crate::fog_volumes::{Bounds, Drawn, Frame, Pass, VOLUMES, ZoneIndex};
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
const SHADOWS: usize = 6;
const CASCADES: usize = 4;
const NAMES: [&CStr; SHADOWS + CASCADES] = [
    c"srp_fog_frame", c"srp_fog_low", c"srp_fog_high", c"srp_fog_sun", c"srp_fog_shade", c"srp_fog_drift",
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
/// The pixel slots the second program reads the first's targets from by
/// number, as the glass layer's: the engine binds none so high.
const FIRST_SLOT: u32 = 119;
/// $user$generic0, the scene.
const SCENE: usize = 55;

/// What the first pass draws and the second reads.
struct Half {
    size: Size,
    light: ColourTarget,
    depth: ColourTarget,
}

static HALF: Lock<Option<ThreadBound<Half>>> = Lock::new(None);

/// No map with fog: the targets go.
pub fn let_go(thread: &Thread) {
    drop(HALF.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok()));
}

fn half(thread: &Thread, size: Size) -> Option<Half> {
    match HALF.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok()) {
        Some(kept) if kept.size == size => Some(kept),
        _ => Some(Half { size, light: ColourTarget::make(thread, size, LIGHT)?, depth: ColourTarget::make(thread, size, DEPTH)? }),
    }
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
    /// SAFETY: at `volume_fog.execute`, on the render thread.
    unsafe fn at(ctx: &Context<'_>) -> Option<Drawing> {
        let hosts = HOSTS.with(ctx.thread(), |slot| *slot)?;
        // SAFETY: the site's EBP is the stage executing; its context is the
        // frame's; the globals are made before any stage runs.
        unsafe {
            let stage = raw::site::volume_fog_execute::stage(ctx)?;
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
        for (value, volume) in values.iter_mut().zip(frame.iter()) {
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

    /// Both of the half-size views, or none, where the second program reads them.
    fn slots(&self, views: [*mut c_void; 2]) {
        // SAFETY: slots the engine never binds; the views are alive for the draw.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT, 2, views.as_ptr()) };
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
    fn draw(&self, pass: Pass, frame: &Frame, bounds: &Bounds) {
        // SAFETY: the stage's effect, with the techniques its compile appended.
        unsafe {
            write(self.effect.technique(), pass.technique());
            raw::engine_apply_effect_pass(Some(self.effect));
            raw::engine_set_ps_constant(self.stage.eye_ray(), Some(self.backend), self.context.eye_ray_x().cast_const());
        }
        let cascades = self.cascades();
        let most = frame.iter().map(|volume| volume.look.extinction).fold(0.0, f32::max);
        self.set(FRAME, [frame.len() as f32, cascades as f32, most, 0.0].as_ptr());
        let with = |[x, y, z]: [f32; 3], w: f32| [x, y, z, w];
        self.set_volumes(LOW, frame, |v| with(v.bounds.low(), v.look.extinction));
        self.set_volumes(HIGH, frame, |v| with(v.bounds.high(), v.look.whole_to));
        self.set_volumes(SUN, frame, |v| with(v.look.sun, v.look.edge));
        self.set_volumes(SHADE, frame, |v| with(v.look.shade, 1.0 / v.look.swirl));
        self.set_volumes(DRIFT, frame, |v| with(v.drifted, 0.0));
        self.set_sun(cascades);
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

/// The frame's volumes, those in view, over its scene.
pub fn draw(ctx: &Context<'_>, frame: &Frame) {
    // SAFETY: the handler is the site's.
    let Some(drawing) = (unsafe { Drawing::at(ctx) }) else { return };
    // SAFETY: the frame's matrix, and its scene target.
    let (view_projection, scene) = unsafe {
        let scene = drawing.context.targets().and_then(|table| table.places().at(SCENE).target());
        (floats::<16>(drawing.context.view_projection()), scene)
    };
    let mut seen = Frame::new();
    for volume in frame.iter().filter(|volume| volume.bounds.in_view(&view_projection)) {
        seen.push(*volume).expect("no more than the frame's");
    }
    let Some(bounds) = seen.iter().map(|volume| volume.bounds).reduce(|all, one| all.with(&one)) else { return };
    // SAFETY: the targets' size the context's shaders are told (screen_res), and the viewport to put back.
    let ([width, height], viewport) = unsafe { (floats::<2>(drawing.context.screen_res()), floats::<6>(drawing.backend.viewport())) };
    let size = Size { width: (width as u32).div_ceil(2), height: (height as u32).div_ceil(2) };
    let Some(half) = half(ctx.thread(), size) else { return };

    // SAFETY: the two targets' own views, on the immediate context. Where no
    // fog is drawn the second pass reads no light, all let through, and a fog that ends at once.
    unsafe {
        let clear = |target: &ColourTarget, value: [f32; 4]| {
            let view = read(target.target().view()) as usize as *mut c_void;
            raw::engine_context_clear_render_target_view(Some(drawing.d3d), view, value.as_ptr());
        };
        clear(&half.light, [0.0, 0.0, 0.0, 1.0]);
        clear(&half.depth, [60000.0, 0.0, 0.0, 0.0]);
    }
    drawing.target([Some(half.light.target()), Some(half.depth.target())], [size.width as f32, size.height as f32]);
    drawing.draw(Pass::Fog, &seen, &bounds);
    drawing.release();

    drawing.target([scene, None], [width, height]);
    drawing.slots([&half.light, &half.depth].map(|target| target.shader_view() as usize as *mut c_void));
    drawing.draw(Pass::Apply, &seen, &bounds);
    drawing.slots([null_mut(); 2]);
    drawing.release();
    // SAFETY: the viewport and the depth-stencil every stage starts from.
    unsafe {
        write(drawing.backend.depth_stencil(), read(drawing.backend.base_depth_stencil()));
        raw::engine_set_viewports(viewport.as_ptr(), Some(drawing.backend));
    }
    HALF.with(ctx.thread(), |slot| *slot = Some(ThreadBound::new(ctx.thread(), half)));
}
