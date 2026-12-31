//! Patch 451: the temporal resolve (renderer-026g.md 10.1, "The temporal
//! resolve").
//!
//! The game resolves the finished picture, at the end of the post-process:
//! glass, water, smoke, rain and the marks of a sight are in it, none with a
//! depth or a motion of its own, so a resolve there can only guess which
//! surface a pixel's history is of. Here the frame is resolved as soon as
//! its opaque surfaces are lit, in HDR, where every pixel is one surface
//! whose motion and previous depth patch 450 writes exactly. Everything else
//! is drawn after it, once, over the resolved picture.
//!
//! The lit frame was drawn with the jitter; what follows is drawn without
//! it. So the frame's depth and motion are drawn again without the jitter
//! before the resolve: they give it each pixel's surface at the pixel's
//! centre, and give the later stages a depth that agrees with the picture
//! they draw over and does not move from frame to frame.
//!
//! What is drawn after it and was made with the jitter is made exact too:
//! the heat haze's offsets are drawn again, and in a frame that draws water
//! or a 0.11 weather's rain, which read the light on the surface at their
//! pixel (and the water its gloss), those are resolved by the same rule.
//!
//! One rule decides the history, in the program: it counts where the motion
//! lands on the same surface, at the depth that surface had. TAA and SMAA
//! T2x, on the maps of 0.26g and the 0.11 weathers', are this one program.
//!
//! Below the window's size (hud_options/render_size.rs) the lit frame is the
//! samples of a picture of the window's: here the frame goes over to that
//! size, its depth, motion and offsets are drawn at it, the program gathers
//! each pixel's samples by its surface, and all that follows is drawn at the
//! window's size, once a pixel.

#![forbid(unsafe_code)]

use crate::vostok::frame_resolve::{self, Constants, DepthSurface, DepthTechnique, Drawn, Frame, Hosts, LightHistory, Seen, Solid, Targets, WorldBox};
use crate::vostok::frame_resolve_gate_Surfaces as SURFACES;
use crate::hud_options;
use crate::vostok::motion_vectors::Matrix;
use crate::vostok::{self, Context, Flow, GateState, Lock, NoExit, Thread, ThreadBound, emission, surface_detail};

/// How this frame was jittered, for its resolve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jitter {
    /// One of many places: the picture accumulates. In pixels, y down: how
    /// far the world was moved.
    Place([f32; 2]),
    /// One of the engine's two places: the picture is the mean of two frames.
    Pair,
}

impl Jitter {
    fn accumulates(self) -> bool {
        matches!(self, Jitter::Place(_))
    }
}

/// Whose draw of the frame's surfaces render_models is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surfaces {
    /// The game's own, into the G-buffer.
    Frame,
    /// The resolve's, into the depth alone.
    DepthAgain,
}

impl GateState for Surfaces {
    const INACTIVE: Self = Self::Frame;
}

/// What a surface's depth is drawn again with. The depth-only technique
/// draws what the G-buffer's programs do where the pixel program leaves no
/// texel out and the vertex program moves the mesh by nothing the other does
/// not have. A surface the motion pass draws keeps the G-buffer's vertex
/// program, bit for bit: that pass tests its own depth against this one.
fn depth_technique(solid: &Solid) -> DepthTechnique {
    let moves = crate::motion_data::draws(solid.key, solid.wind, solid.drawn, solid.moved);
    if solid.has_depth_only && !solid.discards && !solid.displaced && !moves {
        DepthTechnique::DepthOnly
    } else {
        DepthTechnique::Gbuffer
    }
}

/// `gbuffer.technique`, while the frame's depth is drawn again.
pub fn on_technique(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if SURFACES.read(ctx.thread()) == Surfaces::DepthAgain && trial(ctx.thread()) & 16 == 0
        && let Some(surface) = DepthSurface::at(ctx)
    {
        surface.draw_with(depth_technique(&surface.solid()));
    }
    Flow::Continue
}

/// Set as the frame's projection is jittered, taken by its resolve.
static JITTER: Lock<Option<Jitter>> = Lock::new(None);

pub(crate) fn jittered(thread: &Thread, jitter: Jitter) {
    JITTER.with(thread, |slot| *slot = Some(jitter));
}

/// Whether the frame being drawn is one whose resolve draws the motion pass
/// at its pixels' centres, with a sample for each pixel: the pass drawn with
/// the samples is then read only for what a sample alone hit. (Below the
/// window's size every sample is asked whose surface it is.)
pub(crate) fn draws_motion_at_centres(thread: &Thread) -> bool {
    JITTER.with(thread, |slot| slot.is_some()) && hud_options::sampling(thread).is_none()
}

/// A frame's resolve, for the next one's.
struct Resolved {
    seen: Seen,
    accumulates: bool,
    /// Its light and gloss were resolved too.
    lit: bool,
}

struct Resolver {
    targets: ThreadBound<Targets>,
    /// None until the targets hold a frame.
    last: Option<Resolved>,
}

static RESOLVER: Lock<Option<Resolver>> = Lock::new(None);
/// What the last frame drew that reads the light on the opaque frame. A
/// frame is resolved before it is known to draw any: the first one that does
/// has no history of the light to go on from in any case, and reads its own,
/// as a water surface does in the first frame the camera has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Readers {
    /// The box around the water surfaces it drew.
    water: Option<WorldBox>,
    rain: bool,
}

/// Where a frame's light and gloss are read after its resolve.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LightRead {
    Nowhere,
    /// Where water can be drawn: in this box of the world.
    Water(WorldBox),
    Everywhere,
}

impl Readers {
    /// Only the rain of the 0.11 weathers reads it (rain_v011w.ps), at every
    /// pixel a drop is drawn over.
    fn read_light(self, v011w: bool) -> LightRead {
        match self.water {
            _ if self.rain && v011w => LightRead::Everywhere,
            Some(water) => LightRead::Water(water),
            None => LightRead::Nowhere,
        }
    }
}

static READERS: Lock<Readers> = Lock::new(Readers { water: None, rain: false });

static HOSTS: Lock<Option<Hosts>> = Lock::new(None);

/// The window's targets are being made again: no history survives them. On
/// the render thread, which ours are dropped on.
pub(crate) fn targets_replaced(thread: &Thread) {
    drop(RESOLVER.with(thread, |slot| slot.take()));
    frame_resolve::let_go(thread);
}

/// `water.draws`: the frame has water surfaces to draw.
pub fn on_water(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let water = frame_resolve::water(ctx);
    READERS.with(ctx.thread(), |readers| readers.water = water);
    Flow::Continue
}

/// `rain.draws`: the frame draws its rain.
pub fn on_rain(ctx: &mut Context<'_>) -> Flow<NoExit> {
    READERS.with(ctx.thread(), |readers| readers.rain = true);
    Flow::Continue
}

/// `gbuffer.bake_host`.
pub fn on_hosts(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let hosts = Hosts::register(ctx);
    HOSTS.with(ctx.thread(), |slot| *slot = hosts);
    Flow::Continue
}

/// `frame.opaque_lit`, in both forward stages: once a frame in the sky's.
pub fn on_opaque_lit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !frame_resolve::is_opaque_lit(ctx) {
        return Flow::Continue;
    }
    let thread = ctx.thread();
    emission::begin_frame();
    let readers = READERS.with(thread, core::mem::take);
    let pushed = JITTER.with(thread, |slot| slot.take());
    let sampled = hud_options::sampling(thread).is_some();
    let jitter = match pushed {
        Some(jitter) => jitter,
        // a view the game does not jitter: its samples are at their centres
        None if sampled => Jitter::Place([0.0; 2]),
        None => {
            // no temporal anti-aliasing: its targets go
            targets_replaced(thread);
            return Flow::Continue;
        }
    };
    let Some(frame) = Frame::at(ctx) else { return Flow::Continue };
    hud_options::surfaces_begin(thread);
    frame.draw_emission();
    surface_detail::end(thread);
    let frame = match hud_options::show_at_window(thread) {
        Some(window) => frame.show_at_window(thread, window),
        None => frame,
    };
    let size = frame.size();
    let resolver = RESOLVER.with(thread, |slot| slot.take());
    let (mut targets, last) = match resolver.and_then(|r| Some((r.targets.into_inner(thread).ok()?, r.last))) {
        Some((targets, last)) if targets.size() == size => (targets, last),
        _ => (frame.make_targets(thread), None),
    };
    frame.keep_sampled(&targets);
    if pushed.is_some() {
        frame.unjitter();
    }
    let glass = vostok::glass_layer::seen(thread).is_some();
    // What the layer lights the glass beside, at its own size.
    let trial = trial(thread);
    let drawn = if glass && sampled { Drawn::Surfaces } else { Drawn::Depth };
    // The normals are the G-buffer's programs' to write.
    if drawn == Drawn::Depth {
        SURFACES.update(thread, |surfaces| *surfaces = Surfaces::DepthAgain);
    }
    frame.draw_depth(ctx, drawn, trial);
    SURFACES.update(thread, |surfaces| *surfaces = Surfaces::Frame);
    if trial & 8 == 0 {
        frame.draw_motion();
    }
    // With glass in view the layer draws them, split at the panes.
    if !glass {
        frame.draw_offsets();
    }
    let seen = frame.seen();
    // The window's targets hold no light of their own to read meanwhile.
    let read = match sampled {
        true => LightRead::Everywhere,
        false => readers.read_light(crate::v011w_render::uses_alpha_lighting(ctx, Some(seen.scene))),
    };
    let lit = read != LightRead::Nowhere;
    let constants = constants(&seen, last.as_ref(), jitter, read);
    let hosts = HOSTS.with(thread, |hosts| *hosts).expect("the resolve's constants");
    let light = lit.then(|| light_history(&seen, last.as_ref()));
    frame.resolve(thread, &mut targets, &hosts, &constants, light);
    let last = Some(Resolved { seen, accumulates: jitter.accumulates(), lit });
    RESOLVER.with(thread, |slot| *slot = Some(Resolver { targets: ThreadBound::new(thread, targets), last }));
    Flow::Continue
}

static TRIAL: Lock<Option<u32>> = Lock::new(None);

/// TRIAL ONLY: SKHID_TAA_TRIAL's digit.
pub(crate) fn trial(thread: &Thread) -> u32 {
    TRIAL.with(thread, |slot| {
        *slot.get_or_insert_with(|| {
            let mut room = [0u8; 8];
            let len = vostok::renderer::get_environment(thread, c"SKHID_TAA_TRIAL", &mut room);
            room[..len].iter().fold(0, |n, &digit| n * 10 + u32::from(digit.wrapping_sub(b'0')))
        })
    })
}

/// `gbuffer.targets_set`: the frame's surfaces are about to be drawn.
pub fn on_surfaces(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hud_options::surfaces_begin(ctx.thread());
    Flow::Continue
}

/// `glass_layer.stage_done`: from the decals' on nothing draws a surface's
/// textures but the emission.
pub fn on_stage_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if vostok::glass_layer::slot_done(ctx) == frame_resolve::DECALS {
        surface_detail::end(ctx.thread());
    }
    Flow::Continue
}

/// `postprocess.temporal_gate`: the picture is resolved already.
pub fn on_postprocess(_: &mut Context<'_>) -> Flow<vostok::FrameResolveOnPostprocessExit> {
    Flow::Exit(vostok::FrameResolveOnPostprocessExit::Resolved)
}

/// This view space to the one before, as three rows that a position (x, y,
/// z, 1) is multiplied with. In f64: a map's eye is hundreds of metres from
/// the origin and its surfaces are compared at millimetres.
fn to_previous(now: &Matrix, before: &Matrix) -> [[f32; 4]; 3] {
    let (n, b) = (now.map(f64::from), before.map(f64::from));
    // A view matrix is a rotation and a translation: its inverse is the
    // rotation transposed and the eye.
    let eye: [f64; 3] = core::array::from_fn(|r| -(0..3).map(|k| n[12 + k] * n[r * 4 + k]).sum::<f64>());
    core::array::from_fn(|c| {
        let axis = |r: usize| (0..3).map(|k| n[k * 4 + r] * b[k * 4 + c]).sum::<f64>() as f32;
        let moved = (0..3).map(|k| eye[k] * b[k * 4 + c]).sum::<f64>() + b[12 + c];
        [axis(0), axis(1), axis(2), moved as f32]
    })
}

/// This view space to the world, as three rows that a position (x, y, z, 1)
/// is multiplied with: the view's rotation transposed and the eye.
fn to_world(view: &Matrix) -> [[f32; 4]; 3] {
    let n = view.map(f64::from);
    core::array::from_fn(|r| {
        let eye = -(0..3).map(|k| n[12 + k] * n[r * 4 + k]).sum::<f64>();
        [n[r * 4] as f32, n[r * 4 + 1] as f32, n[r * 4 + 2] as f32, eye as f32]
    })
}

/// How far past a water surface's box its pixels are looked for: a wave's
/// height and the rounding of a pixel's place in the world.
const WATER_MARGIN: f32 = 0.5;

/// The water's box as the program takes it: low.w below 0 says every pixel.
fn water_corners(read: LightRead) -> [[f32; 4]; 2] {
    match read {
        LightRead::Water(WorldBox { low: [lx, ly, lz], high: [hx, hy, hz] }) => [
            [lx - WATER_MARGIN, ly - WATER_MARGIN, lz - WATER_MARGIN, 1.0],
            [hx + WATER_MARGIN, hy + WATER_MARGIN, hz + WATER_MARGIN, 1.0],
        ],
        LightRead::Everywhere | LightRead::Nowhere => [[0.0, 0.0, 0.0, -1.0], [0.0; 4]],
    }
}

/// Whether `last` is the frame right before `now`, of one view of one scene.
fn follows(last: &Seen, now: &Seen) -> bool {
    last.scene == now.scene && last.frame.followed_by(now.frame)
}

fn light_history(now: &Seen, last: Option<&Resolved>) -> LightHistory {
    match last {
        Some(last) if last.lit && follows(&last.seen, now) => LightHistory::Last,
        _ => LightHistory::None,
    }
}

/// temporal_antialiasing.ps's constants.
fn constants(now: &Seen, last: Option<&Resolved>, jitter: Jitter, read: LightRead) -> Constants {
    let history = last.filter(|last| follows(&last.seen, now) && last.accumulates == jitter.accumulates());
    let before = history.map_or(now, |last| &last.seen);
    let focal = |seen: &Seen| [seen.projection[0], seen.projection[5]];
    let ([fx, fy], [bx, by]) = (focal(now), focal(before));
    let [x, y, z] = to_previous(&now.view, &before.view);
    let ([jx, jy], samples) = match jitter {
        Jitter::Place(place) => (place, 1.0),
        Jitter::Pair => ([0.0; 2], 2.0),
    };
    // Depth 1 as the depth copy turns it into a view depth.
    let sky = -now.projection[14] / (now.projection[10] - 1.0);
    let known = if history.is_some() { samples } else { -samples };
    let [low, high] = water_corners(read);
    let [world_x, world_y, world_z] = to_world(&now.view);
    [x, y, z, [fx, fy, bx, by], held(before), [jx, jy, known, 0.98 * sky], low, high, world_x, world_y, world_z]
}

/// What takes a first-person surface's view depth to what the frame's depth
/// copy holds for it: the first person's depth is a - b / w, times its
/// viewport's greatest, and the copy undoes the world's projection.
fn held(seen: &Seen) -> [f32; 4] {
    let [near, far, greatest] = seen.held;
    let a = far / (far - near);
    [greatest * a, greatest * a * near, -seen.projection[14], seen.projection[10]]
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

    fn apply(m: &Matrix, p: [f32; 3]) -> [f32; 3] {
        core::array::from_fn(|c| p[0] * m[c] + p[1] * m[4 + c] + p[2] * m[8 + c] + m[12 + c])
    }

    #[test]
    fn a_point_goes_to_where_the_view_before_had_it() {
        // turned a quarter about y, and moved
        let now: Matrix = [0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, -1.0, 3.0, 1.0];
        let mut before = IDENTITY;
        before[12..15].copy_from_slice(&[-4.0, 0.5, 1.0]);
        let world = [1.0, 2.0, 7.0];
        let (seen, was) = (apply(&now, world), apply(&before, world));
        for (row, was) in to_previous(&now, &before).iter().zip(was) {
            let got = row[0] * seen[0] + row[1] * seen[1] + row[2] * seen[2] + row[3];
            assert!((got - was).abs() < 1e-5);
        }
    }

    #[test]
    fn a_point_of_the_view_goes_back_to_the_world() {
        // turned a quarter about y, and moved
        let view: Matrix = [0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, -1.0, 3.0, 1.0];
        let world = [1.0, 2.0, 7.0];
        let seen = apply(&view, world);
        for (row, was) in to_world(&view).iter().zip(world) {
            assert!((row[0] * seen[0] + row[1] * seen[1] + row[2] * seen[2] + row[3] - was).abs() < 1e-5);
        }
        // the rows' fourth numbers are the eye
        let eye = to_world(&view).map(|row| row[3]);
        assert!(apply(&view, eye).iter().all(|v| v.abs() < 1e-5));
    }

    #[test]
    fn a_held_surface_has_the_depth_its_own_projection_and_the_copy_give() {
        // the world's: near 0.1, far 1000; the first person's: 0.02 to 10, front eighth
        let (n, f) = (0.1f32, 1000.0f32);
        let mut projection = IDENTITY;
        (projection[10], projection[14]) = (f / (f - n), -n * f / (f - n));
        let (near, far, greatest, w) = (0.02f32, 10.0f32, 0.12f32, 0.4f32);
        let drawn = greatest * (far / (far - near) - far * near / (far - near) / w);
        let copied = -projection[14] / (projection[10] - drawn);
        let [x, y, z, k] = held_of(projection, [near, far, greatest]);
        assert!((z / (k - x + y / w) - copied).abs() < 1e-5);
    }

    fn held_of(projection: Matrix, planes: [f32; 3]) -> [f32; 4] {
        held(&Seen { projection, held: planes, ..Seen::for_test(1) })
    }

    #[test]
    fn the_depth_only_technique_draws_what_stands_still_and_is_whole() {
        use crate::vostok::occlusion::Drawn as By;
        let wall = Solid { key: 2, wind: 0, drawn: By::World, moved: false, discards: false, displaced: false, has_depth_only: true };
        assert_eq!(depth_technique(&wall), DepthTechnique::DepthOnly);
        for other in [
            Solid { discards: true, ..wall },
            Solid { displaced: true, ..wall },
            Solid { has_depth_only: false, ..wall },
            // what the motion pass draws against this depth
            Solid { key: 8, ..wall },
            Solid { wind: 1, ..wall },
            Solid { moved: true, ..wall },
            Solid { drawn: By::FirstPerson, ..wall },
        ] {
            assert_eq!(depth_technique(&other), DepthTechnique::Gbuffer);
        }
    }

    #[test]
    fn only_the_frame_right_before_is_history() {
        let last = |number, accumulates| Resolved { seen: Seen::for_test(number), accumulates, lit: false };
        let known = |last: Option<Resolved>, jitter| constants(&Seen::for_test(8), last.as_ref(), jitter, LightRead::Nowhere)[5][2];
        let place = Jitter::Place([0.25, 0.0]);
        assert_eq!(known(Some(last(7, true)), place), 1.0);
        assert_eq!(known(Some(last(7, false)), Jitter::Pair), 2.0);
        for (last, jitter) in [(None, place), (Some(last(6, true)), place), (Some(last(7, false)), place)] {
            assert_eq!(known(last, jitter), -1.0);
        }
        assert_eq!(known(Some(last(7, true)), Jitter::Pair), -2.0);
    }

    #[test]
    fn the_light_is_resolved_for_what_reads_it() {
        let pond = WorldBox { low: [-4.0, 1.0, 2.0], high: [6.0, 1.5, 9.0] };
        let readers = |water, rain| Readers { water, rain };
        assert_eq!(readers(Some(pond), false).read_light(false), LightRead::Water(pond));
        assert_eq!(readers(None, true).read_light(true), LightRead::Everywhere);
        assert_eq!(readers(Some(pond), true).read_light(true), LightRead::Everywhere);
        assert_eq!([readers(None, true).read_light(false), readers(None, false).read_light(true)], [LightRead::Nowhere; 2]);
        // the box with its margin, and every pixel said by the low corner's w
        let [low, high] = water_corners(LightRead::Water(pond));
        assert_eq!((low, high), ([-4.5, 0.5, 1.5, 1.0], [6.5, 2.0, 9.5, 1.0]));
        assert!(water_corners(LightRead::Everywhere)[0][3] < 0.0);
        let last = |number, lit| Resolved { seen: Seen::for_test(number), accumulates: true, lit };
        let history = |last: Resolved| light_history(&Seen::for_test(8), Some(&last));
        assert_eq!(history(last(7, true)), LightHistory::Last);
        assert_eq!([history(last(7, false)), history(last(6, true))], [LightHistory::None; 2]);
    }
}
