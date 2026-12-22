//! Patch 450: the motion data. Every opaque surface the frame draws writes
//! where its point was a frame ago, its class and its view depth then
//! (renderer-026g.md 10.1, "The motion data").
//!
//! The game draws its object motion pass at the start of the post-process,
//! only above Postprocessing Minimal, for skinned surfaces and for models
//! moved since the frame before. What the wind moves in a vertex program
//! (grass, trees) wrote nothing, and a rigid surface's vector went through
//! world space and back in the pixel program: a part 7 cm from the eye came
//! out up to pixels wrong a few hundred metres from the map's origin.
//!
//! Here the pass is drawn right after the G-buffer, whenever something
//! reads it (a temporal resolve, the motion blur), with:
//! - grass, by the scene's own grass draw with the motion technique, and
//!   statics the wind moves: the pack `motion-vectors` gives their vertex
//!   programs one more output, the same sway at the frame before's time and
//!   wind. The motion pass draws them with the G-buffer's own program and
//!   tests the frame's depth for equality, so it writes exactly the pixels
//!   where the surface is the frame's;
//! - a rigid surface's transform from this frame's view space to the frame
//!   before's, made here in f64 from the two world-view matrices as they
//!   were drawn;
//! - the frame before's focal lengths over this frame's in every previous
//!   position, so a zoom is motion like any other;
//! - the class of each surface where the object flag was, and its previous
//!   view depth in the target's fourth channel.
//! Nothing a match computes: the picture only.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::effect_compile::MaterialPass;
use crate::vostok::motion_vectors::{self, DepthTest, Hosts, List, Listed, Matrix, MotionCompile, MotionDraw, PassFrame};
use crate::vostok::occlusion::Drawn;
use crate::vostok::render_stage::ViewFrame;
use crate::vostok::{self, Context, Flow, Lock, NoExit};

/// What a pixel of the opaque frame belongs to: the motion target's third
/// channel. 0, the target's cleared value, is a static visual of the map,
/// which the pass does not draw: its motion is the camera's, by its depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Class {
    /// A rigid model the game moved.
    Moved = 1,
    Skinned = 2,
    FirstPerson = 3,
    // 4, grass, and 5, a static the wind moves, are written by their own
    // pixel programs (motion_vectors_pack.py's GRASS and WIND).
}

/// A surface's vertex key (render surface +48h): 1 << its vertex input type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mesh {
    /// Skinned, 4 to 1 bones (types 3 to 6).
    Skinned,
    Rigid,
}

impl Mesh {
    fn of(key: u32) -> Mesh {
        match key {
            8 | 0x10 | 0x20 | 0x40 => Mesh::Skinned,
            _ => Mesh::Rigid,
        }
    }
}

/// wind_motion 1 and 2 move a static in its vertex program (wind.h); 0 and
/// 3 do not.
fn sways(wind: u8) -> bool {
    matches!(wind, 1 | 2)
}

/// Whether the pass draws a listed surface. The G-buffer's list gives what
/// has motion of its own whether or not the scene moved it: skinned
/// surfaces, the first person, statics in the wind. The moved models' list
/// gives the rest, so nothing is drawn twice.
fn keeps(listed: &Listed) -> bool {
    let own = Mesh::of(listed.key) == Mesh::Skinned || listed.drawn == Drawn::FirstPerson || sways(listed.wind);
    listed.has_effect
        && match listed.list {
            List::Gbuffer => own,
            List::Moved => !own,
        }
}

/// A row-vector 4x4 affine matrix in f64.
type Wide = [f64; 16];

fn wide(m: &Matrix) -> Wide {
    core::array::from_fn(|i| f64::from(m[i]))
}

/// The inverse of an affine matrix (rows 0..2 the linear part, row 3 the
/// translation); None where its linear part has no inverse.
fn inverse(m: &Wide) -> Option<Wide> {
    let a = |r: usize, c: usize| m[r * 4 + c];
    let cofactor = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    let determinant = a(0, 0) * cofactor(0, 0) + a(0, 1) * cofactor(0, 1) + a(0, 2) * cofactor(0, 2);
    if determinant == 0.0 || !determinant.is_finite() {
        return None;
    }
    let mut out = [0.0; 16];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 4 + c] = cofactor(c, r) / determinant;
        }
    }
    for c in 0..3 {
        out[12 + c] = -(a(3, 0) * out[c] + a(3, 1) * out[4 + c] + a(3, 2) * out[8 + c]);
    }
    out[15] = 1.0;
    Some(out)
}

/// `a` then `b`, row vectors.
fn product(a: &Wide, b: &Wide) -> Wide {
    core::array::from_fn(|i| {
        let (row, column) = (i / 4, i % 4);
        (0..4).map(|k| a[row * 4 + k] * b[k * 4 + column]).sum()
    })
}

/// What the pass uploads for a surface as its previous transform: `to`
/// takes the position the pixel program has (this frame's view space for a
/// rigid surface, the model's for a skinned one) to the frame before's view
/// space; x and y come out times `scale` (the frame before's focal lengths
/// over this frame's), and the fourth column, which no position reads,
/// carries the class.
fn upload(to: &Wide, scale: [f32; 2], class: Class) -> Matrix {
    let mut out: Matrix = core::array::from_fn(|i| to[i] as f32);
    for row in 0..4 {
        out[row * 4] = (to[row * 4] * f64::from(scale[0])) as f32;
        out[row * 4 + 1] = (to[row * 4 + 1] * f64::from(scale[1])) as f32;
        out[row * 4 + 3] = 0.0;
    }
    out[15] = f32::from(class as u8);
    out
}

/// A surface's previous transform. `now` is the world-view it is drawn
/// with, `before` the one it was drawn with a frame ago.
fn previous(mesh: Mesh, class: Class, now: &Matrix, before: &Matrix, scale: [f32; 2]) -> Matrix {
    let before = wide(before);
    match mesh {
        // its pixel program has the model-space position of the frame before
        Mesh::Skinned => upload(&before, scale, class),
        // its pixel program has this frame's view-space position
        Mesh::Rigid => match inverse(&wide(now)) {
            Some(back) => upload(&product(&back, &before), scale, class),
            // a surface squashed flat has no position to take back: it
            // covers no pixel either
            None => upload(&before, scale, class),
        },
    }
}

/// What the frame before left for this one.
#[derive(Clone, Copy)]
struct Kept {
    frame: ViewFrame,
    focal: [f32; 2],
    time: f32,
    wind: [f32; 3],
}

/// The constants of one frame's pass.
#[derive(Clone, Copy)]
struct Drawing {
    frame: ViewFrame,
    /// The frame before's focal lengths over this frame's.
    scale: [f32; 2],
    /// The rows of the frame before's view matrix, x and y times `scale`.
    view: [[f32; 4]; 3],
    /// The frame before's wind and scene_time.
    wind_before: [f32; 4],
    wind_now: [f32; 4],
}

/// The pass, frame by frame.
enum Pass {
    /// Nothing drawn yet, or the view's last frame is not the one before.
    Fresh,
    /// A frame's pass was drawn; `kept` is what the next frame takes.
    Drawn { drawing: Drawing, kept: Kept },
}

impl Pass {
    /// A frame's pass begins: its constants, from the frame before's where
    /// that was this view's last frame, else from its own (no wind motion,
    /// no zoom, no camera motion: such a frame has no frame before).
    fn begin(&mut self, now: &PassFrame) -> Drawing {
        let own = Kept { frame: now.frame, focal: now.focal, time: now.time, wind: now.wind };
        // the stage's previous view is the frame before's only where that frame was drawn
        let (before, v) = match self {
            Pass::Drawn { kept, .. } if kept.frame.followed_by(now.frame) => (*kept, &now.previous_view),
            _ => (own, &now.view),
        };
        let scale = [before.focal[0] / now.focal[0], before.focal[1] / now.focal[1]];
        let row = |c: usize, k: f32| [v[c] * k, v[4 + c] * k, v[8 + c] * k, v[12 + c] * k];
        let drawing = Drawing {
            frame: now.frame,
            scale,
            view: [row(0, scale[0]), row(1, scale[1]), row(2, 1.0)],
            wind_before: [before.wind[0], before.wind[1], before.wind[2], before.time],
            wind_now: [now.wind[0], now.wind[1], now.wind[2], 0.0],
        };
        *self = Pass::Drawn { drawing, kept: own };
        drawing
    }

    fn drawing(&self) -> Option<Drawing> {
        match self {
            Pass::Drawn { drawing, .. } => Some(*drawing),
            Pass::Fresh => None,
        }
    }
}

static PASS: Lock<Pass> = Lock::new(Pass::Fresh);
static HOSTS: Lock<Option<Hosts>> = Lock::new(None);

fn drawing(ctx: &Context<'_>) -> Option<Drawing> {
    PASS.with(ctx.thread(), |pass| pass.drawing())
}

/// Whose draw the constants are set for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Draws {
    /// A grass patch's own draw, which sets this frame's wind itself.
    Grass,
    /// The motion pass's draw of a surface, which sets no wind.
    Surface,
}

fn set_constants(ctx: &Context<'_>, drawing: &Drawing, draws: Draws) {
    HOSTS.with(ctx.thread(), |hosts| {
        if let Some(hosts) = hosts {
            hosts.set(ctx, &drawing.view, drawing.wind_before, (draws == Draws::Surface).then_some(drawing.wind_now));
        }
    });
}

/// `gbuffer.bake_host`: the pass's constants registered with the G-buffer
/// stage's own.
pub fn on_hosts(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let hosts = Hosts::register(ctx);
    HOSTS.with(ctx.thread(), |slot| *slot = hosts);
    Flow::Continue
}

/// `gbuffer.executed`: the frame's depth is drawn: the motion pass.
pub fn on_gbuffer_executed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if motion_vectors::has_reader() || crate::baked_ao::reads_class(ctx) {
        motion_vectors::draw_pass(ctx);
    }
    Flow::Continue
}

/// `motion_vectors.accumulate`: the pass begins.
pub fn on_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let now = PassFrame::at(ctx);
    PASS.with(ctx.thread(), |pass| pass.begin(&now));
    Flow::Continue
}

/// `motion_vectors.post_gate`: the post-process does not draw the pass a
/// second time.
pub fn on_post_gate(ctx: &mut Context<'_>) -> Flow<vostok::MotionDataOnPostGateExit> {
    let frame = motion_vectors::post_frame(ctx);
    if drawing(ctx).is_some_and(|drawing| drawing.frame == frame) {
        Flow::Exit(vostok::MotionDataOnPostGateExit::Skip)
    } else {
        Flow::Continue
    }
}

/// `motion_vectors.clear_gate` (before SMAA T2x's): the target is cleared
/// for every frame the pass is drawn in, whatever the Postprocessing level.
pub fn on_clear_gate(ctx: &mut Context<'_>) -> Flow<vostok::MotionDataOnClearGateExit> {
    // Both are asked: the baked occlusion settles here whether it reads this frame's classes.
    let baked = crate::baked_ao::reads_class_from(ctx);
    if motion_vectors::has_reader() || baked {
        Flow::Exit(vostok::MotionDataOnClearGateExit::Clear)
    } else {
        Flow::Continue
    }
}

/// `motion_vectors.filter`: which surfaces the pass draws.
pub fn on_filter(ctx: &mut Context<'_>) -> Flow<vostok::MotionDataOnFilterExit> {
    let keep = Listed::at(ctx).is_some_and(|listed| keeps(&listed));
    motion_vectors::decide(ctx, keep);
    Flow::Exit(vostok::MotionDataOnFilterExit::Decided)
}

/// `motion_vectors.world_models`: the grass, with the world's surfaces.
pub fn on_world_models(ctx: &mut Context<'_>) -> Flow<NoExit> {
    motion_vectors::draw_grass(ctx);
    Flow::Continue
}

/// `grass.patch_constants`: a grass patch's draw takes the frame before's
/// view and wind. Its vertex program reads them in every pass it draws (the
/// G-buffer's, where the last frame's are still set and nothing reads the
/// output made of them); only the motion pass's pixel program does.
pub fn on_grass_patch(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(drawing) = drawing(ctx) {
        set_constants(ctx, &drawing, Draws::Grass);
    }
    Flow::Continue
}

/// `motion_vectors.previous` (after patch 215's): the surface's previous
/// transform as its pixel program takes it, and the constants of a static
/// the wind moves.
pub fn on_previous(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(drawing) = drawing(ctx) else { return Flow::Continue };
    set_constants(ctx, &drawing, Draws::Surface);
    if let (Some(key), Some(now), Some(draw)) = (MotionDraw::key(ctx), MotionDraw::world_view(ctx), MotionDraw::at(ctx)) {
        let mesh = Mesh::of(key);
        let class = match (draw.drawn, mesh) {
            (Drawn::FirstPerson, _) => Class::FirstPerson,
            (Drawn::World, Mesh::Skinned) => Class::Skinned,
            (Drawn::World, Mesh::Rigid) => Class::Moved,
        };
        let before = draw.previous();
        draw.set_previous(previous(mesh, class, &now, &before, drawing.scale));
    }
    Flow::Continue
}

/// Whether the motion pass compiling now draws with the G-buffer pass's own
/// vertex program (set at its begin_pass, read where the compile sets the
/// pass's depth comparison: one compile, one thread).
static OWN_VERTEX: Lock<bool> = Lock::new(false);

/// London's grass and trees (the pack london-v042) sway by 0.42's vertex
/// programs, wind_motion 3, which have no source here and no output for the
/// frame before: their motion pass keeps the game's programs and writes
/// nothing, since its depth is not the frame's.
const WIND_OF_042: u32 = 3;

/// What a material's motion pass compiles with, by its vertex type, its
/// wind_motion and its use_displacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MotionPass {
    /// The game's own: a rigid or skinned mesh, by its transforms.
    Transforms,
    /// Grass: its one vertex program sways in every pass.
    Grass,
    /// A static whose G-buffer vertex program moves it: the same program,
    /// by the same two switches of the configuration.
    Swaying { wind: u8, displaced: bool },
}

fn motion_pass(kind: u8, wind: u32, displaced: bool) -> MotionPass {
    match (kind, wind) {
        (11, _) => MotionPass::Grass,
        (1 | 2, 1 | 2) => MotionPass::Swaying { wind: wind as u8, displaced },
        (1 | 2, w) if displaced && w != WIND_OF_042 => MotionPass::Swaying { wind: 0, displaced },
        _ => MotionPass::Transforms,
    }
}

/// `material.begin_pass` (before the 0.21 maps' grass, which then names its
/// own vertex family for this pass as for the others): a material's motion
/// technique compiles with the vertex program its G-buffer pass draws with,
/// where that program moves the mesh by the time. The pack's copies of
/// those programs give the position at the frame before's time too.
pub fn on_material_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut pass) = MaterialPass::at(ctx) else { return Flow::Continue };
    if !motion_vectors::is_motion_pass(pass.pixel_shader()) {
        return Flow::Continue;
    }
    let value = |key: &CStr| motion_vectors::config_value(pass.config(), key);
    let kind = motion_pass(pass.vertex_input().number(), value(c"wind_motion"), value(c"use_displacement") != 0);
    if let MotionPass::Swaying { wind, displaced } = kind {
        pass.set_vertex_motion(wind, displaced);
    }
    OWN_VERTEX.with(ctx.thread(), |slot| *slot = kind != MotionPass::Transforms);
    Flow::Continue
}

/// A pass drawn with the G-buffer's own vertex program is the frame's
/// surface exactly where its depth is the frame's: it tests for equality and
/// needs no alpha test of its own (the game's copy at 0x1C02A2 binds no
/// texture for one). Every other pass keeps the game's LESS_EQUAL.
fn depth_function(ctx: &mut Context<'_>, site: MotionCompile) -> Flow<NoExit> {
    let own = OWN_VERTEX.with(ctx.thread(), |slot| core::mem::take(slot));
    motion_vectors::set_depth_test(ctx, site, if own { DepthTest::Equal } else { DepthTest::LessEqual });
    Flow::Skip
}

/// `motion_effect.depth_function_a` to `_d`: the four copies of the motion
/// technique's compile.
pub fn on_depth_function_a(ctx: &mut Context<'_>) -> Flow<NoExit> {
    depth_function(ctx, MotionCompile::A)
}

pub fn on_depth_function_b(ctx: &mut Context<'_>) -> Flow<NoExit> {
    depth_function(ctx, MotionCompile::B)
}

pub fn on_depth_function_c(ctx: &mut Context<'_>) -> Flow<NoExit> {
    depth_function(ctx, MotionCompile::C)
}

pub fn on_depth_function_d(ctx: &mut Context<'_>) -> Flow<NoExit> {
    depth_function(ctx, MotionCompile::D)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

    fn translation(x: f32, y: f32, z: f32) -> Matrix {
        let mut m = IDENTITY;
        m[12..15].copy_from_slice(&[x, y, z]);
        m
    }

    fn apply(m: &Matrix, p: [f32; 3]) -> [f32; 4] {
        core::array::from_fn(|c| p[0] * m[c] + p[1] * m[4 + c] + p[2] * m[8 + c] + m[12 + c])
    }

    #[test]
    fn a_rigid_surface_goes_from_this_view_space_to_the_one_before() {
        // turned a quarter about y and 3 m in front now; 1 m to the left of that a frame ago
        let turn: Matrix = [0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0, 1.0];
        let mut before = turn;
        before[12] = -1.0;
        let to = previous(Mesh::Rigid, Class::Moved, &turn, &before, [1.0, 1.0]);
        let point = [0.25, -0.5, 2.0];
        let seen = apply(&turn, point);
        let was = apply(&before, point);
        let got = apply(&to, [seen[0], seen[1], seen[2]]);
        for c in 0..3 {
            assert!((got[c] - was[c]).abs() < 1e-6);
        }
        assert_eq!(got[3], 1.0); // the class
    }

    #[test]
    fn a_part_at_the_eye_keeps_its_place_far_from_the_origin() {
        // 7 cm in front of the eye, drawn the same in both frames: no motion, wherever the map is
        let held = translation(0.01, -0.02, 0.07);
        let to = previous(Mesh::Rigid, Class::FirstPerson, &held, &held, [1.0, 1.0]);
        assert_eq!(apply(&to, [0.0, 0.0, 0.07]), [0.0, 0.0, 0.07, 3.0]);
    }

    #[test]
    fn a_zoom_scales_the_previous_position() {
        let to = previous(Mesh::Skinned, Class::Skinned, &IDENTITY, &translation(0.0, 0.0, 5.0), [0.5, 0.25]);
        assert_eq!(apply(&to, [2.0, 4.0, 1.0]), [1.0, 1.0, 6.0, 2.0]);
    }

    fn listed(key: u32, wind: u8, drawn: Drawn, list: List) -> Listed {
        Listed { key, wind, drawn, has_effect: true, list }
    }

    #[test]
    fn each_surface_is_drawn_from_one_list() {
        for (key, wind, drawn) in [(8, 0, Drawn::World), (2, 1, Drawn::World), (2, 0, Drawn::FirstPerson), (0x40, 0, Drawn::FirstPerson)] {
            assert!(keeps(&listed(key, wind, drawn, List::Gbuffer)));
            assert!(!keeps(&listed(key, wind, drawn, List::Moved)));
        }
        // a rigid model of the world: only when the scene moved it
        assert!(!keeps(&listed(2, 0, Drawn::World, List::Gbuffer)));
        assert!(keeps(&listed(2, 3, Drawn::World, List::Moved)));
        assert!(!keeps(&Listed { has_effect: false, ..listed(8, 0, Drawn::World, List::Gbuffer) }));
    }

    #[test]
    fn a_motion_pass_takes_the_vertex_program_that_moves_its_mesh() {
        assert_eq!(motion_pass(11, 1, false), MotionPass::Grass);
        assert_eq!(motion_pass(1, 0, false), MotionPass::Transforms);
        assert_eq!(motion_pass(3, 1, false), MotionPass::Transforms);
        assert_eq!(motion_pass(2, 1, false), MotionPass::Swaying { wind: 1, displaced: false });
        assert_eq!(motion_pass(1, 2, true), MotionPass::Swaying { wind: 2, displaced: true });
        assert_eq!(motion_pass(1, 0, true), MotionPass::Swaying { wind: 0, displaced: true });
        // London's 0.42 sway has no program here
        assert_eq!(motion_pass(2, 3, false), MotionPass::Transforms);
    }
}
