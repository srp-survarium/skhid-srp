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
//! reads it (a temporal resolve, the motion blur; a frame whose resolve draws
//! it again at the pixels' centres has here what the game moves alone,
//! `Purpose`), with:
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
//! - a rigid model's world matrix of the frame before kept here, from the
//!   one place the game moves a model: the game's own map knows only the
//!   last frame the pass drew the surface;
//! - a skinned model's previous palette held to the pose it was drawn with a
//!   frame ago: the game copies current to previous at each bone update, not
//!   each frame;
//! - the first person through its own projection (patch 215 gave it a
//!   vector of 0), every pixel of it;
//! - the class of each surface where the object flag was, and its previous
//!   view depth in the target's fourth channel.
//!
//! Nothing a match computes: the picture only.

#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::num::NonZeroU32;

use crate::vostok::effect_compile::MaterialPass;
use crate::vostok::motion_data_gate_Repeat as REPEAT;
use crate::vostok::motion_vectors::{
    self, DepthTest, Hosts, List, Listed, Matrix, MatrixId, MotionCompile, MotionDraw, Moving, PassFrame, SkeletonId, WorldBefore,
};
use crate::vostok::occlusion::Drawn;
use crate::vostok::render_stage::ViewFrame;
use crate::vostok::{self, Context, Flow, GateState, Lock, NoExit};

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

/// Whether a static's vertex program moves it by the wind: wind_motion 1 and
/// 2 (wind.h), and 3 for a coloured static, London's 0.42 programs (the pack
/// `london-v042`; the game's own programs of 3 move nothing).
fn sways(key: u32, wind: u8) -> bool {
    const COLOURED_STATIC: u32 = 1 << 2;
    matches!(wind, 1 | 2) || (wind == 3 && key == COLOURED_STATIC)
}

/// What a frame's pass is drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    /// The pixels every reader of the target takes: every surface the pass has.
    Whole,
    /// The samples of a frame whose resolve draws the pass again at the
    /// pixels' centres (patch 451, a sample for each pixel). That resolve
    /// asks of this pass one thing: whether a detail thinner than a pixel,
    /// which a sample hit and no centre did, moves apart from the surface
    /// behind it. So it holds the surfaces the game moves; what only the
    /// wind sways is taken there by the camera's motion at its depth.
    Samples,
}

static PURPOSE: Lock<Purpose> = Lock::new(Purpose::Whole);

/// Whether the pass draws a listed surface: everything the G-buffer drew
/// that is not a static visual of the map, at rest or not. The moved models'
/// list holds no other surface the frame shows (what enters the scene is on
/// it too, a map's visuals included), so nothing is taken from it.
fn keeps(listed: &Listed, purpose: Purpose) -> bool {
    listed.has_effect
        && listed.list == List::Gbuffer
        && (transformed(listed.key, listed.drawn, listed.moved) || (purpose == Purpose::Whole && sways(listed.key, listed.wind)))
}

/// Whether the game itself moves a surface: by bones, with the view, or by
/// its model's matrix.
fn transformed(key: u32, drawn: Drawn, moved: bool) -> bool {
    Mesh::of(key) == Mesh::Skinned || drawn == Drawn::FirstPerson || moved
}

/// Whether the pass ever draws a surface of the G-buffer's with these: all
/// but the map's static visuals.
pub(crate) fn draws(key: u32, wind: u8, drawn: Drawn, moved: bool) -> bool {
    transformed(key, drawn, moved) || sways(key, wind)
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

/// The count of the motion passes drawn: frame n's pass begins epoch n, so
/// what the render thread does between two passes (the game's commands for
/// the frame: model transforms, bone updates) happens in the epoch of the
/// pass before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Epoch(u32);

impl Epoch {
    fn next(self) -> Epoch {
        Epoch(self.0.wrapping_add(1))
    }

    /// Whether `self` is the epoch right before `now`.
    fn before(self, now: Epoch) -> bool {
        self.next() == now
    }
}

/// What was noted of things by their address, in the current epoch or the
/// one before: older notes are dead and their places free.
struct Notes<V: Copy, const N: usize> {
    /// Whose note each place holds and when it was made. Apart from the
    /// values: most lookups find nothing, and pass over all in reach.
    places: [Option<(NonZeroU32, Epoch)>; N],
    /// The value of each place that holds a note.
    values: [V; N],
}

/// How many places from an address's own one hold or take its note.
const REACH: usize = 48;

impl<V: Copy, const N: usize> Notes<V, N> {
    /// `unused` fills the places without a note.
    const fn new(unused: V) -> Self {
        Notes { places: [None; N], values: [unused; N] }
    }

    fn run(address: NonZeroU32) -> impl Iterator<Item = usize> {
        let address = address.get();
        let first = ((address >> 4) ^ (address >> 16)) as usize % N;
        (0..REACH).map(move |step| (first + step) % N)
    }

    fn get(&self, address: NonZeroU32) -> Option<(Epoch, V)> {
        Self::run(address).find_map(|at| match self.places[at] {
            Some((noted, epoch)) if noted == address => Some((epoch, self.values[at])),
            _ => None,
        })
    }

    /// Notes `value` of `address` at `now`, over its own older note or a dead
    /// one. With every place in reach alive the first is taken: its thing
    /// then reads as not noted, which is the answer for most.
    fn put(&mut self, address: NonZeroU32, now: Epoch, value: V) {
        let alive = |epoch: Epoch| epoch == now || epoch.before(now);
        let own = Self::run(address).find(|&at| matches!(self.places[at], Some((noted, ..)) if noted == address));
        let free = || Self::run(address).find(|&at| !matches!(self.places[at], Some((_, epoch)) if alive(epoch)));
        let at = own.or_else(free).unwrap_or_else(|| Self::run(address).next().expect("a run has a first place"));
        self.places[at] = Some((address, now));
        self.values[at] = value;
    }
}

/// Where a model was in the pass before, noted at the first thing the game
/// did to it since.
#[derive(Clone, Copy)]
enum Was {
    /// It entered the scene since: nowhere.
    Added,
    /// It was drawn with this world matrix, its three columns (the fourth
    /// of an affine row-vector matrix is 0, 0, 0, 1).
    At([[f32; 3]; 4]),
}

impl Was {
    fn at(world: &Matrix) -> Was {
        Was::At(core::array::from_fn(|r| [world[r * 4], world[r * 4 + 1], world[r * 4 + 2]]))
    }

    fn matrix(rows: &[[f32; 3]; 4]) -> Matrix {
        core::array::from_fn(|i| match (i / 4, i % 4) {
            (3, 3) => 1.0,
            (_, 3) => 0.0,
            (r, c) => rows[r][c],
        })
    }
}

/// The frames' epoch, where the models were in the pass before, and when
/// each skeleton was last posed.
///
/// The places are some three times what a match moves in two frames: 25
/// players, each a body, its worn parts, a weapon and its modules.
struct Motion {
    epoch: Epoch,
    worlds: Notes<Was, 1024>,
    /// The epoch of a skeleton's last bone update.
    posed: Notes<(), 1024>,
}

impl Motion {
    /// A model enters the scene.
    fn added(&mut self, model: MatrixId) {
        self.worlds.put(model.number(), self.epoch, Was::Added);
    }

    /// A model is about to get a new world matrix.
    fn moving(&mut self, moving: &Moving) {
        let first = !matches!(self.worlds.get(moving.matrix.number()), Some((epoch, _)) if epoch == self.epoch);
        if first {
            self.worlds.put(moving.matrix.number(), self.epoch, Was::at(&moving.was));
        }
    }

    /// The world matrix the pass before drew a model with, `now` the one it
    /// has: the same where nothing moved it since, and where it was not in
    /// the scene then.
    fn world_before(&self, matrix: MatrixId, now: Matrix) -> Matrix {
        match self.worlds.get(matrix.number()) {
            Some((epoch, Was::At(was))) if epoch.before(self.epoch) => Was::matrix(&was),
            _ => now,
        }
    }

    /// A skeleton is about to be posed; whether it was already in this epoch.
    fn posing(&mut self, skeleton: SkeletonId) -> Repeat {
        let again = matches!(self.posed.get(skeleton.number()), Some((epoch, ())) if epoch == self.epoch);
        self.posed.put(skeleton.number(), self.epoch, ());
        if again { Repeat::Again } else { Repeat::First }
    }

    /// Whether a skeleton drawn now was posed since the pass before the
    /// current one began: its previous palette is then the pose that pass
    /// drew. (During a pass the epoch is the pass's own, so a pose of the
    /// epoch before is this frame's; before the pass, the G-buffer's draw
    /// reads no previous palette.)
    fn posed_this_frame(&self, skeleton: SkeletonId) -> bool {
        matches!(self.posed.get(skeleton.number()), Some((epoch, ())) if epoch == self.epoch || epoch.before(self.epoch))
    }
}

static MOTION: Lock<Motion> = Lock::new(Motion { epoch: Epoch(0), worlds: Notes::new(Was::Added), posed: Notes::new(()) });

/// Whether the bone update running now is a skeleton's first in its epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Repeat {
    First,
    /// A second update before the frame was drawn: each bone's previous
    /// matrix must stay the frame before's.
    Again,
}

impl GateState for Repeat {
    const INACTIVE: Self = Self::First;
}

/// What the frame before left for this one.
#[derive(Clone, Copy)]
struct Kept {
    frame: ViewFrame,
    focal: [f32; 2],
    /// The first person's own focal lengths, once the pass drew one of its
    /// surfaces.
    held: Option<[f32; 2]>,
    time: f32,
    wind: [f32; 3],
}

/// The constants of one frame's pass.
#[derive(Clone, Copy)]
struct Drawing {
    frame: ViewFrame,
    /// The frame before's focal lengths over this frame's.
    scale: [f32; 2],
    /// The first person's focal lengths of the frame before, where the
    /// pass drew it then.
    held_before: Option<[f32; 2]>,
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
        let own = Kept { frame: now.frame, focal: now.focal, held: None, time: now.time, wind: now.wind };
        // the stage's previous view is the frame before's only where that frame was drawn
        let (before, v, held_before) = match self {
            Pass::Drawn { kept, .. } if kept.frame.followed_by(now.frame) => (*kept, &now.previous_view, kept.held),
            _ => (own, &now.view, None),
        };
        let scale = [before.focal[0] / now.focal[0], before.focal[1] / now.focal[1]];
        let row = |c: usize, k: f32| [v[c] * k, v[4 + c] * k, v[8 + c] * k, v[12 + c] * k];
        let drawing = Drawing {
            frame: now.frame,
            scale,
            held_before,
            view: [row(0, scale[0]), row(1, scale[1]), row(2, 1.0)],
            wind_before: [before.wind[0], before.wind[1], before.wind[2], before.time],
            wind_now: [now.wind[0], now.wind[1], now.wind[2], 0.0],
        };
        *self = Pass::Drawn { drawing, kept: own };
        drawing
    }

    /// The pass draws a first-person surface with these focal lengths: what
    /// its previous positions are scaled by, and the next frame's "before".
    fn held(&mut self, focal: [f32; 2]) -> [f32; 2] {
        match self {
            Pass::Drawn { drawing, kept } => {
                kept.held = Some(focal);
                drawing.held_before.map_or([1.0, 1.0], |before| [before[0] / focal[0], before[1] / focal[1]])
            }
            Pass::Fresh => [1.0, 1.0],
        }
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

/// What a grass patch is drawn into. The constants of the frame before are
/// the motion pass's alone: London's programs take them in constants of the
/// material (motion_vectors_042.py), which the G-buffer's pixel program reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GrassInto {
    Frame,
    MotionPass,
}

static GRASS_INTO: Lock<GrassInto> = Lock::new(GrassInto::Frame);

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
    let thread = ctx.thread();
    if motion_vectors::has_reader() {
        let purpose = if crate::frame_resolve::draws_motion_at_centres(thread) { Purpose::Samples } else { Purpose::Whole };
        PURPOSE.with(thread, |slot| *slot = purpose);
        motion_vectors::draw_pass(ctx);
        PURPOSE.with(thread, |slot| *slot = Purpose::Whole);
    }
    Flow::Continue
}

/// `motion_vectors.accumulate`: the pass begins. The temporal resolve
/// (patch 451) draws a frame's pass a second time, without the jitter: with
/// the same constants, against the same frame before.
pub fn on_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let now = PassFrame::at(ctx);
    if drawing(ctx).is_some_and(|drawing| drawing.frame == now.frame) {
        return Flow::Continue;
    }
    PASS.with(ctx.thread(), |pass| pass.begin(&now));
    MOTION.with(ctx.thread(), |motion| motion.epoch = motion.epoch.next());
    Flow::Continue
}

/// `model.added`: a model enters the scene.
pub fn on_model_added(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(model) = motion_vectors::model_added(ctx) {
        MOTION.with(ctx.thread(), |motion| motion.added(model));
    }
    Flow::Continue
}

/// `model.moved`: a model's matrix as the last pass drew it.
pub fn on_model_moved(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(moving) = Moving::at(ctx) {
        MOTION.with(ctx.thread(), |motion| motion.moving(&moving));
    }
    Flow::Continue
}

/// `motion_vectors.previous_world`: the world matrix of the frame before,
/// in place of the game's map's.
pub fn on_previous_world(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(world) = WorldBefore::at(ctx) {
        let before = MOTION.with(ctx.thread(), |motion| motion.world_before(world.matrix, world.now));
        world.set(before);
    }
    Flow::Continue
}

/// `render.skeleton_update`: a skeleton's bone update begins.
pub fn on_skeleton_update(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(skeleton) = SkeletonId::updating(ctx) {
        let repeat = MOTION.with(ctx.thread(), |motion| motion.posing(skeleton));
        REPEAT.update(ctx.thread(), |state| *state = repeat);
    }
    Flow::Continue
}

/// `render.skeleton_bone` (only during a skeleton's second update in an
/// epoch): the bone's previous matrix stays the frame before's.
pub fn on_skeleton_bone(ctx: &mut Context<'_>) -> Flow<vostok::MotionDataOnSkeletonBoneExit> {
    match REPEAT.read(ctx.thread()) {
        Repeat::First => Flow::Continue,
        Repeat::Again => {
            motion_vectors::keep_previous_bone(ctx);
            Flow::Exit(vostok::MotionDataOnSkeletonBoneExit::Kept)
        }
    }
}

/// `skeleton.previous_palette`: a skeleton not posed this frame is drawn
/// with the pose it had a frame ago: its previous palette is its current.
pub fn on_previous_palette(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(skeleton) = SkeletonId::uploading(ctx)
        && !MOTION.with(ctx.thread(), |motion| motion.posed_this_frame(skeleton))
    {
        motion_vectors::upload_current_palette_as_previous(ctx);
    }
    Flow::Continue
}

/// `motion_vectors.first_person`: every pixel of the first person is
/// written, then the game's own draw sorts its surfaces by the frame's depth.
pub fn on_first_person(ctx: &mut Context<'_>) -> Flow<NoExit> {
    motion_vectors::draw_first_person_whole(ctx);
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
pub fn on_clear_gate(_: &mut Context<'_>) -> Flow<vostok::MotionDataOnClearGateExit> {
    if motion_vectors::has_reader() {
        Flow::Exit(vostok::MotionDataOnClearGateExit::Clear)
    } else {
        Flow::Continue
    }
}

/// `motion_vectors.filter`: which surfaces the pass draws.
pub fn on_filter(ctx: &mut Context<'_>) -> Flow<vostok::MotionDataOnFilterExit> {
    let purpose = PURPOSE.with(ctx.thread(), |slot| *slot);
    let keep = Listed::at(ctx).is_some_and(|listed| keeps(&listed, purpose));
    motion_vectors::decide(ctx, keep);
    Flow::Exit(vostok::MotionDataOnFilterExit::Decided)
}

/// `motion_vectors.world_models`: the grass, with the world's surfaces.
pub fn on_world_models(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if PURPOSE.with(ctx.thread(), |slot| *slot) == Purpose::Samples {
        return Flow::Continue;
    }
    GRASS_INTO.with(ctx.thread(), |into| *into = GrassInto::MotionPass);
    motion_vectors::draw_grass(ctx);
    GRASS_INTO.with(ctx.thread(), |into| *into = GrassInto::Frame);
    Flow::Continue
}

/// `grass.patch_constants`: a grass patch's draw into the motion pass takes
/// the frame before's view and wind. Its vertex program makes the previous
/// position in every pass it draws, but only this one's pixel program reads it.
pub fn on_grass_patch(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let into = GRASS_INTO.with(ctx.thread(), |into| *into);
    if into == GrassInto::MotionPass
        && let Some(drawing) = drawing(ctx)
    {
        set_constants(ctx, &drawing, Draws::Grass);
    }
    Flow::Continue
}

/// `motion_vectors.previous`: the surface's previous transform as its pixel
/// program takes it, and the constants of a static the wind moves. The first
/// person's is scaled by its own projection's focal lengths, which the
/// weapon's angle changes every frame while aiming.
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
        let scale = match draw.drawn {
            Drawn::World => drawing.scale,
            Drawn::FirstPerson => match motion_vectors::focal_now(ctx) {
                Some(focal) => PASS.with(ctx.thread(), |pass| pass.held(focal)),
                None => [1.0, 1.0],
            },
        };
        let before = draw.previous();
        draw.set_previous(previous(mesh, class, &now, &before, scale));
    }
    Flow::Continue
}

/// Whether the motion pass compiling now draws with the G-buffer pass's own
/// vertex program (set at its begin_pass, read where the compile sets the
/// pass's depth comparison: one compile, one thread).
static OWN_VERTEX: Lock<bool> = Lock::new(false);

/// London's grass and coloured statics (the pack london-v042) sway by 0.42's
/// vertex programs, wind_motion 3.
const WIND_OF_042: u32 = 3;

/// What a material's motion pass compiles with, by its vertex type, its
/// wind_motion and its use_displacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MotionPass {
    /// The game's own: a rigid or skinned mesh, by its transforms.
    Transforms,
    /// The game's grass: its one vertex program sways in every pass.
    Grass,
    /// A static, or London's grass, whose G-buffer vertex program moves it:
    /// the same program, by the same two switches of the configuration.
    Swaying { wind: u8, displaced: bool },
}

fn motion_pass(kind: u8, wind: u32, displaced: bool) -> MotionPass {
    match (kind, wind) {
        (11, WIND_OF_042) => MotionPass::Swaying { wind: 3, displaced: false },
        (11, _) => MotionPass::Grass,
        (2, WIND_OF_042) => MotionPass::Swaying { wind: 3, displaced },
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
    let own = OWN_VERTEX.with(ctx.thread(), core::mem::take);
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
        Listed { key, wind, drawn, has_effect: true, moved: false, list }
    }

    #[test]
    fn what_is_no_static_visual_of_the_map_is_drawn_once() {
        for (key, wind, drawn) in [(8, 0, Drawn::World), (2, 1, Drawn::World), (2, 0, Drawn::FirstPerson), (0x40, 0, Drawn::FirstPerson)] {
            assert!(keeps(&listed(key, wind, drawn, List::Gbuffer), Purpose::Whole));
            assert!(!keeps(&listed(key, wind, drawn, List::Moved), Purpose::Whole));
        }
        // a rigid model of the world: once the game has moved it, at rest too
        assert!(!keeps(&listed(2, 0, Drawn::World, List::Gbuffer), Purpose::Whole));
        assert!(!keeps(&listed(2, 3, Drawn::World, List::Moved), Purpose::Whole));
        assert!(keeps(&Listed { moved: true, ..listed(2, 0, Drawn::World, List::Gbuffer) }, Purpose::Whole));
        // London's coloured statics sway where they stand
        assert!(keeps(&listed(4, 3, Drawn::World, List::Gbuffer), Purpose::Whole));
        assert!(!keeps(&Listed { has_effect: false, ..listed(8, 0, Drawn::World, List::Gbuffer) }, Purpose::Whole));
    }

    #[test]
    fn the_samples_of_a_frame_drawn_again_at_its_centres_have_what_the_game_moves() {
        for (key, wind, drawn) in [(8, 0, Drawn::World), (2, 0, Drawn::FirstPerson), (0x40, 1, Drawn::FirstPerson)] {
            assert!(keeps(&listed(key, wind, drawn, List::Gbuffer), Purpose::Samples));
        }
        assert!(keeps(&Listed { moved: true, ..listed(2, 1, Drawn::World, List::Gbuffer) }, Purpose::Samples));
        // what the wind alone sways waits for the centres' pass
        assert!(!keeps(&listed(2, 1, Drawn::World, List::Gbuffer), Purpose::Samples));
        assert!(!keeps(&listed(4, 3, Drawn::World, List::Gbuffer), Purpose::Samples));
    }

    #[test]
    fn a_model_was_where_the_pass_before_drew_it() {
        let mut motion = Motion { epoch: Epoch(7), worlds: Notes::new(Was::Added), posed: Notes::new(()) };
        let model = MatrixId::test(0x1000);
        let [a, b, c] = [1.0, 2.0, 3.0].map(|x| translation(x, 0.0, 0.0));
        // two moves before a frame: from where the last one drew it
        motion.moving(&Moving { matrix: model, was: a });
        motion.moving(&Moving { matrix: model, was: b });
        motion.epoch = motion.epoch.next();
        assert_eq!(motion.world_before(model, c), a);
        // at rest since
        motion.epoch = motion.epoch.next();
        assert_eq!(motion.world_before(model, c), c);
        // added and placed before its first frame
        motion.added(model);
        motion.moving(&Moving { matrix: model, was: IDENTITY });
        motion.epoch = motion.epoch.next();
        assert_eq!(motion.world_before(model, b), b);
    }

    #[test]
    fn a_motion_pass_takes_the_vertex_program_that_moves_its_mesh() {
        assert_eq!(motion_pass(11, 1, false), MotionPass::Grass);
        assert_eq!(motion_pass(1, 0, false), MotionPass::Transforms);
        assert_eq!(motion_pass(3, 1, false), MotionPass::Transforms);
        assert_eq!(motion_pass(2, 1, false), MotionPass::Swaying { wind: 1, displaced: false });
        assert_eq!(motion_pass(1, 2, true), MotionPass::Swaying { wind: 2, displaced: true });
        assert_eq!(motion_pass(1, 0, true), MotionPass::Swaying { wind: 0, displaced: true });
        // London's 0.42 programs; the game's own of wind_motion 3 stand still
        assert_eq!(motion_pass(2, 3, false), MotionPass::Swaying { wind: 3, displaced: false });
        assert_eq!(motion_pass(11, 3, false), MotionPass::Swaying { wind: 3, displaced: false });
        assert_eq!(motion_pass(1, 3, false), MotionPass::Transforms);
    }
}
