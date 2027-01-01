//! The fog volumes' engine side (patch 590, docs/notes/fog-volumes.md): the
//! zones that are on, the constants of the programs, the picture of their
//! slices, and the draws in stage_volume_fog::execute.

use core::ffi::{CStr, c_void};
use core::ptr::{null, null_mut, write};

use super::collection::BoundedVec;
use super::render_size::{ColourTarget, Size};
use super::render_stage::{RenderSceneId, register_host};
use super::world::{ZoneState, floats, for_each_damage_zone, read};
use super::{Context, Lock, Thread, ThreadBound};
use crate::fog_volumes::{Bounds, CLOUDS, Drawn, Frame, Pass, ProbeReach, Side, Span, VOLUMES, Volumes, ZoneIndex};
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
const GRID: usize = 7;
const MADE: usize = 8;
const SHADOWS: usize = 9;
const CASCADES: usize = 4;
const NAMES: [&CStr; SHADOWS + CASCADES] = [
    c"srp_fog_frame", c"srp_fog_low", c"srp_fog_high", c"srp_fog_sun", c"srp_fog_shade", c"srp_fog_drift", c"srp_fog_clouds", c"srp_fog_grid", c"srp_fog_made",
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

/// DXGI_FORMAT_R16G16B16A16_FLOAT.
const LIGHT: u32 = 10;
/// The pixel slots the programs read by number, as the glass layer's: the
/// engine binds none so high. The probe's cube, then the slices' picture.
const FIRST_SLOT: u32 = 118;
/// A cell's side in pixels; the slices, and the near ones of them; where the
/// first slice ends, in metres of view depth, and how many times farther each
/// next one does: the programs' FOG_CELL, FOG_SLICES, FOG_NEAR, FOG_FIRST and
/// FOG_GROWTH (shaders/sm_4_0/fog_volume.h).
const CELL: u32 = 16;
const SLICES: u32 = 64;
const NEAR: u32 = 32;
const FIRST: f32 = 0.3;
const GROWTH: f32 = 1.1;
/// How many slices back each draw of the sum reaches, once, twice and three
/// times: after the last a slice has all of its part before it.
const BACK: [f32; 3] = [1.0, 4.0, 16.0];
/// $user$generic0, the scene.
const SCENE: usize = 55;

/// The slices' picture is made in two parts, each a column of it with its
/// slices one below the other: the far slices once the near ones are summed,
/// since behind fog that lets nothing through there is nothing to make.
#[derive(Clone, Copy)]
enum Part {
    Near,
    Far,
}

/// The slice a view depth is in.
fn slice_of(depth: f32) -> u32 {
    let (mut end, mut slice) = (FIRST, 0);
    while depth > end && slice < SLICES - 1 {
        end *= GROWTH;
        slice += 1;
    }
    slice
}

/// What of the slices a frame's volumes are in, which alone is made and
/// read: the cells across the screen from `left` to before `right`, and the
/// slices from `first` to `last`.
#[derive(Clone, Copy)]
struct Region {
    left: u32,
    right: u32,
    first: u32,
    last: u32,
}

impl Region {
    /// Of the volumes' part of a view `cells` across: with two cells more to
    /// each side (a place is read up to half a cell beside its own, and a
    /// pixel mixes the cells around it) and a slice more to each end.
    fn of(span: Span, cells: u32) -> Region {
        Region {
            left: ((span.across[0] * cells as f32) as u32).saturating_sub(2),
            right: ((span.across[1] * cells as f32) as u32 + 3).min(cells),
            first: slice_of(span.depths[0]).saturating_sub(1),
            last: (slice_of(span.depths[1]) + 1).min(SLICES - 1),
        }
    }

    /// The rectangle of the picture that is its part's: none where no slice
    /// of it is.
    fn rect(&self, part: Part, cells: [u32; 2]) -> Option<[i32; 4]> {
        let (from, to) = match part {
            Part::Near => (0, NEAR - 1),
            Part::Far => (NEAR, SLICES - 1),
        };
        let (first, last) = (self.first.max(from), self.last.min(to));
        let column = from / NEAR * cells[0];
        (first <= last).then(|| [column + self.left, (first - from) * cells[1], column + self.right, (last + 1 - from) * cells[1]].map(|side| side as i32))
    }

    /// As the programs are told it (srp_fog_made).
    fn told(&self) -> [f32; 4] {
        [self.left, self.right, self.first, self.last].map(|part| part as f32)
    }
}

/// What a draw's program is told of the slices' picture: its cells across
/// and down, how many slices back a draw of the sum reaches, and what of it
/// is made.
#[derive(Clone, Copy)]
struct Told {
    cells: [u32; 2],
    back: f32,
    made: Region,
}

/// The fog of the view by depth: the slices' picture, and a second one the
/// sum's draws write in turn with it.
struct Slices {
    size: Size,
    light: ColourTarget,
    turn: ColourTarget,
    /// The render's frame it is of (the frames ended when it was made), and
    /// what of it was made.
    made: Option<(u32, Region)>,
}

static KEPT: Lock<Option<ThreadBound<Slices>>> = Lock::new(None);

/// No map with fog: the targets go.
pub fn let_go(thread: &Thread) {
    drop(KEPT.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok()));
}

fn slices(thread: &Thread, size: Size) -> Option<Slices> {
    match KEPT.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok()) {
        Some(kept) if kept.size == size => Some(kept),
        _ => Some(Slices { size, light: ColourTarget::make(thread, size, LIGHT)?, turn: ColourTarget::make(thread, size, LIGHT)?, made: None }),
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

    /// One of the slices' pictures bound, `rect` of it drawn to: not the
    /// rectangle its viewport was given, which the glass layer's run keeps
    /// to where the panes are if the viewport is as large as a halving of
    /// the scene's (glass_layer.rs, `confine`).
    fn picture(&self, picture: &ColourTarget, size: Size, rect: [i32; 4]) {
        self.target([Some(picture.target()), None], [size.width as f32, size.height as f32]);
        // SAFETY: one D3D11_RECT, read in the call.
        unsafe { raw::engine_context_rs_set_scissor_rects(Some(self.d3d), 1, rect.as_ptr().cast()) };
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
    fn draw(&self, pass: Pass, side: Side, frame: &Frame, bounds: &Bounds, probe: f32, told: Told) {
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
        self.set(GRID, [told.cells[0] as f32, told.cells[1] as f32, told.back, 0.0].as_ptr());
        self.set(MADE, told.made.told().as_ptr());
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
    let Some(span) = volumes.span(&view_projection) else { return };
    let clouds = seen.clouds.iter().map(|cloud| Bounds::of_cloud(*cloud)).reduce(|all, one| all.with(&one));
    // Behind the clouds there is fog on the rays through them alone: that side is laid over the clouds' boxes.
    let bounds = match (side, clouds) {
        (Side::Over, _) => volumes,
        (Side::Behind, Some(clouds)) => clouds,
        (Side::Behind, None) => return,
    };
    // SAFETY: the targets' size the context's shaders are told (screen_res), the viewport to put back, the eye, and
    // the render's count of frames.
    let ([width, height], viewport, eye, ended) = unsafe {
        (floats::<2>(drawing.context.screen_res()), floats::<6>(drawing.backend.viewport()), floats::<3>(drawing.context.eye()),
         drawing.stage.owner().and_then(|renderer| renderer.frame_count()).map(|count| read(count.ended())))
    };
    let ended = ended.expect("the renderer's count of frames");
    let cells = [(width as u32).div_ceil(CELL), (height as u32).div_ceil(CELL)];
    let size = Size { width: cells[0] * (SLICES / NEAR), height: cells[1] * NEAR };
    let Some(mut slices) = slices(ctx.thread(), size) else { return };
    let heart = seen.volumes.iter().next().map_or([0.0; 3], |volume| volume.heart);
    let probe = drawing.probe(heart).unwrap_or(Probe { cube: 0, strength: 0.0 });

    // The slices, once a frame of the render: the draws of both sides of the clouds and of both sides of the
    // panes read the same ones.
    let made = match slices.made {
        Some((frame, made)) if frame == ended => made,
        _ => {
            let made = Region::of(span, cells[0]);
            // A box around the eye: its far sides are every pixel of the picture.
            let all = Bounds::around(eye, 8.0);
            // What a draw of the sum reads and writes: the last one writes the slices' picture.
            let turn = |draw: usize| if (BACK.len() - draw) % 2 == 1 { (&slices.turn, &slices.light) } else { (&slices.light, &slices.turn) };
            for part in [Part::Near, Part::Far] {
                let Some(rect) = made.rect(part, cells) else { continue };
                // The far slices read the near ones' sum.
                let summed = match part {
                    Part::Near => 0,
                    Part::Far => slices.light.shader_view(),
                };
                drawing.picture(turn(0).0, size, rect);
                drawing.slots([probe.cube, summed, 0]);
                drawing.draw(Pass::Fog, side, &seen, &all, probe.strength, Told { cells, back: 0.0, made });
                drawing.release();
                drawing.slots([0; 3]);
                for (draw, back) in BACK.into_iter().enumerate() {
                    let (from, to) = turn(draw);
                    drawing.picture(to, size, rect);
                    drawing.slots([0, from.shader_view(), 0]);
                    drawing.draw(Pass::Sum, side, &seen, &all, probe.strength, Told { cells, back, made });
                    drawing.release();
                    drawing.slots([0; 3]);
                }
            }
            slices.made = Some((ended, made));
            made
        }
    };

    drawing.target([target, None], [width, height]);
    drawing.slots([probe.cube, slices.light.shader_view(), 0]);
    drawing.draw(Pass::Apply, side, &seen, &bounds, probe.strength, Told { cells, back: 0.0, made });
    drawing.slots([0; 3]);
    drawing.release();
    // SAFETY: the viewport and the depth-stencil every stage starts from.
    unsafe {
        write(drawing.backend.depth_stencil(), read(drawing.backend.base_depth_stencil()));
        raw::engine_set_viewports(viewport.as_ptr(), Some(drawing.backend));
    }
    KEPT.with(ctx.thread(), |slot| *slot = Some(ThreadBound::new(ctx.thread(), slices)));
}
