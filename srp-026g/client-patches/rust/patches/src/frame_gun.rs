//! Patch 425: the frame warp's gun layer, its first step
//! (docs/notes/frame-warp.md, "The gun layer", "Step 1 as built"), behind
//! `SKHID_FRAME_WARP=on` and its own `SKHID_FRAME_WARP_GUN_LAYER=on`: the
//! frame's world picture, the frame's colour before the first person's
//! forward surfaces, post-processed with the frame's own programs, kept with
//! the frame in its layers' set; present.ps takes it where a turn shows what
//! was behind the first person's glass and marks.
//!
//! Per frame, on the render thread (`by_frame::drawing`'s frame):
//!
//! - the early first-person forward passes (slots 13 and 15) skip their
//!   surfaces ([`on_early_surface`], a member of patch 386's site);
//! - slot 22's start ([`on_foreground`]): generic0, the frame's world, copied
//!   into the world picture; then slot 15's execute_foreground once more,
//!   the skipped early draws (each first-person forward surface still drawn
//!   twice, both after the world picture);
//! - after the complex blend ([`on_blended`]): its program drawn again over
//!   the world picture;
//! - after the final encode ([`on_encoded`]): its program drawn again over
//!   that into the world layer of the set the frame's screen image keeps;
//! - the screen image (patch 420's `on_screen`) asks [`world_of`] and the
//!   layers bind the layer.
//!
//! Off (either switch), none of its sites is written, its member of patch
//! 386's site is gated off, and the layers have no world layer.
#![forbid(unsafe_code)]

use crate::by_frame::{self, Frame};
use crate::frame_warp::layers::{self, World};
use crate::vostok::device_context::{self, Real};
use crate::vostok::frame_gun::{self as d3d, Foreground, Post, Scratch, Shape, StartRefused};
use crate::vostok::frame_late as late;
use crate::vostok::frame_layers::{Refused, Worlds};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::render_stage::{self, Foreground as Pass};
use crate::vostok::{Context, Flow, FrameGunOnEarlySurfaceExit, FrameGunOnGbufferExit, InstallRefused, Lock, NoExit, Thread,
                    ThreadBound};
use crate::vostok::frame_gun_gate_Layer as LAYER;

/// The gun layer's gate (its member of patch 386's site): on from its start.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    Off,
    On,
}

impl crate::vostok::GateState for Layer {
    const INACTIVE: Self = Layer::Off;
}

/// The world picture's targets.
enum Life {
    /// The switch off: nothing of it.
    Off,
    /// On, nothing made: the first frame's slot 22 makes it.
    Waiting,
    Ready(ThreadBound<Scratch>),
    /// The device refused a target (said once): no world picture, the
    /// frames walk past their first person as without the gun layer; the
    /// first person's forward surfaces are still drawn after the world.
    Lost,
    /// The screen image's present.ps declares no `t_srp_frame_world`
    /// (render-scale@5 or older; said once): the gun layer off for the run,
    /// its gate off (the early first-person draws where the game draws them),
    /// no world layers.
    Refused,
}

/// How far the frame being drawn has made its world picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Idle,
    /// generic0 copied at slot 22's start.
    Captured(Frame),
    /// The complex blend drawn again over it.
    Toned(Frame),
    /// The encode drawn again into the upcoming set's world layer.
    Drawn(Frame),
}

impl Step {
    /// The next step after `done` for `frame`: each one only after the one
    /// before for the same frame (a frame whose post-process skipped a site
    /// never reaches Drawn).
    fn after(self, frame: Frame, done: Done) -> Step {
        match (self, done) {
            (_, Done::Captured) => Step::Captured(frame),
            (Step::Captured(f), Done::Toned) if f == frame => Step::Toned(frame),
            (Step::Toned(f), Done::Drawn) if f == frame => Step::Drawn(frame),
            (_, Done::Failed) | (_, Done::Toned) | (_, Done::Drawn) => Step::Idle,
        }
    }

    /// What `frame`'s screen image keeps.
    fn of(self, frame: Frame) -> World {
        match self {
            Step::Drawn(f) if f == frame => World::BehindGlass,
            Step::Idle | Step::Captured(_) | Step::Toned(_) | Step::Drawn(_) => World::Absent,
        }
    }

    /// Whether `frame` is at the step before `done`.
    fn awaits(self, frame: Frame, done: Done) -> bool {
        matches!((self, done), (Step::Captured(f), Done::Toned) | (Step::Toned(f), Done::Drawn) if f == frame)
    }
}

/// What a site did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Done {
    Captured,
    Toned,
    Drawn,
    /// Its draw found nothing to draw (no target, another shape, a program
    /// that read no frame).
    Failed,
}

struct State {
    life: Life,
    step: Step,
}

static STATE: Lock<State> = Lock::new(State { life: Life::Off, step: Step::Idle });

/// Patch 420's start with `SKHID_FRAME_WARP=on`: with `SKHID_FRAME_WARP_GUN_LAYER=on` the sites written,
/// the gate on, the layers given world layers.
pub fn start(ctx: &Context<'_>) {
    let thread = ctx.thread();
    if !d3d::asked(thread) {
        return;
    }
    let head = Text("frame warp gun layer: none (SKHID_FRAME_WARP_GUN_LAYER=on), ");
    match d3d::start(ctx) {
        Ok(()) => {}
        Err(StartRefused::NotTheStart) => return line(&[head, Text("not the start")]),
        Err(StartRefused::Site(InstallRefused::Changed { site })) => return line(&[head, Text("a site is not the game's, "), Hex(site)]),
        Err(StartRefused::Site(InstallRefused::Protect { site })) => return line(&[head, Text("a site's page refused, "), Hex(site)]),
        Err(StartRefused::Site(InstallRefused::TooMany)) => return line(&[head, Text("too many sites")]),
    }
    STATE.with(thread, |state| state.life = Life::Waiting);
    LAYER.update(thread, |layer| *layer = Layer::On);
    line(&[Text("frame warp gun layer: on (SKHID_FRAME_WARP_GUN_LAYER=on): the first person's forward surfaces drawn \
                 after the frame's world, its world picture post-processed and kept, shown behind the first person's \
                 glass and marks")]);
}

/// Whether the layers' sets have world layers (the switch on).
pub fn worlds(thread: &Thread) -> Worlds {
    STATE.with(thread, |state| match state.life {
        Life::Off | Life::Refused => Worlds::None,
        Life::Waiting | Life::Ready(_) | Life::Lost => Worlds::Kept,
    })
}

/// What `frame`'s screen image keeps of its world picture.
pub fn world_of(thread: &Thread, frame: Option<Frame>) -> World {
    let Some(frame) = frame else { return World::Absent };
    let world = STATE.with(thread, |state| state.step.of(frame));
    match (world, LATE.with(thread, |late| late.step)) {
        (World::BehindGlass, LateStep::Lit(f)) if f == frame => World::Whole,
        (world, _) => world,
    }
}

/// The screen image's present.ps declares no `t_srp_frame_world` (patch
/// 420's `on_screen`, a world picture bound and refused by name): the gun
/// layer stands down for the run, said once. From the next frame the early
/// passes draw the first person's forward surfaces where the game draws them
/// (the gate off), slot 22's start draws none more, no world picture is
/// made, and the layers are made again without world layers; every turn
/// walks past the first person as without the gun layer.
pub fn refuse(thread: &Thread) {
    let refused = STATE.with(thread, |state| match state.life {
        Life::Waiting | Life::Ready(_) | Life::Lost => {
            state.life = Life::Refused;
            state.step = Step::Idle;
            true
        }
        Life::Off | Life::Refused => false,
    });
    if refused {
        LAYER.update(thread, |layer| *layer = Layer::Off);
        line(&[Text("frame warp gun layer: off: the screen image's present.ps has no t_srp_frame_world (is the pack \
                     render-scale@6 in this game?); the first person's forward surfaces where the game draws them, \
                     the turns walk past the first person")]);
    }
}

/// `forward.reticle` (gated, after patch 386's member): a first-person
/// surface of an early forward pass (slots 13 and 15) skipped; slot 22's
/// start draws it (`on_foreground`).
pub fn on_early_surface(ctx: &mut Context<'_>) -> Flow<FrameGunOnEarlySurfaceExit> {
    match render_stage::foreground(ctx) {
        Some((Pass::Early, _)) => Flow::Exit(FrameGunOnEarlySurfaceExit::Skipped),
        Some((Pass::Late(_), _)) | None => Flow::Continue,
    }
}

/// `foreground.start` (slot 22's start): the frame's world copied into the
/// world picture, the late first person drawn, then its early forward draws.
pub fn on_foreground(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    // stood down at an earlier screen image (its gate off since): the early passes drew them
    if STATE.with(thread, |state| matches!(state.life, Life::Refused | Life::Off)) {
        return Flow::Continue;
    }
    let start = Foreground::at(ctx);
    let frame = by_frame::drawing(thread);
    if let (Some(start), Some(frame)) = (&start, frame) {
        let done = match (start.targets(), device_context::real(thread)) {
            (Some(targets), Some(real)) => scratch(thread, Shape::of(&targets), |scratch| {
                if scratch.capture(&real, &targets) { Done::Captured } else { Done::Failed }
            }),
            _ => Done::Failed,
        };
        STATE.with(thread, |state| state.step = state.step.after(frame, done));
    }
    // the late first person (step 2), whatever became of the world picture: drawn, lit, merged back
    if let (Some(frame), Some(stages)) = (frame, late::stages_at_foreground(ctx)) {
        light_late(thread, &stages, frame);
    }
    // the early draws, after the world picture and the late first person
    if let Some(start) = start {
        start.draw_first_person();
    }
    Flow::Continue
}

/// `postprocess.blended`: the complex blend drawn again over the world picture.
pub fn on_blended(ctx: &mut Context<'_>) -> Flow<NoExit> {
    post(ctx, Done::Toned, Post::blended, |scratch, real, post| scratch.tone(real, post));
    Flow::Continue
}

/// `postprocess.encoded`: the final encode drawn again over the toned world
/// picture into the upcoming set's world layer.
pub fn on_encoded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    post(ctx, Done::Drawn, Post::encoded, |scratch, real, post| {
        layers::with_upcoming_world(thread, |layer| scratch.encode(real, post, layer)).unwrap_or(false)
    });
    Flow::Continue
}

/// A post-process site's step: when the frame is at the step before `done`,
/// `draw` with the scratch; the frame's step after.
fn post<'h>(ctx: &'h Context<'_>, done: Done, at: fn(&'h Context<'_>) -> Option<Post<'h>>,
            draw: impl FnOnce(&Scratch, &Real<'_>, &Post<'h>) -> bool) {
    let thread = ctx.thread();
    let Some(frame) = by_frame::drawing(thread) else { return };
    if !STATE.with(thread, |state| state.step.awaits(frame, done)) {
        return;
    }
    let drawn = match (at(ctx), device_context::real(thread)) {
        (Some(post), Some(real)) => STATE.with(thread, |state| match &state.life {
            Life::Ready(scratch) => scratch.get(thread).is_some_and(|scratch| draw(scratch, &real, &post)),
            Life::Off | Life::Waiting | Life::Lost | Life::Refused => false,
        }),
        _ => false,
    };
    let done = if drawn { done } else { Done::Failed };
    STATE.with(thread, |state| state.step = state.step.after(frame, done));
}

/// `f` with the scratch of `shape` (made, or made again for another shape);
/// Failed without one.
fn scratch(thread: &Thread, shape: Option<Shape>, f: impl FnOnce(&Scratch) -> Done) -> Done {
    let Some(shape) = shape else { return Done::Failed };
    let refused = STATE.with(thread, |state| {
        let fits = match &state.life {
            Life::Off | Life::Lost | Life::Refused => return Err(()),
            Life::Ready(scratch) => scratch.get(thread).map(Scratch::shape) == Some(shape),
            Life::Waiting => false,
        };
        if fits {
            return Ok(None);
        }
        // the old targets go first: their video memory back before the new is asked
        let again = matches!(core::mem::replace(&mut state.life, Life::Waiting), Life::Ready(_));
        match Scratch::make(thread, shape) {
            Ok(scratch) => {
                said_made(shape, again);
                state.life = Life::Ready(ThreadBound::new(thread, scratch));
                Ok(None)
            }
            Err(refused) => {
                state.life = Life::Lost;
                Ok(Some(refused))
            }
        }
    });
    match refused {
        Err(()) => return Done::Failed,
        Ok(Some(refused)) => {
            said_lost(refused);
            return Done::Failed;
        }
        Ok(None) => {}
    }
    STATE.with(thread, |state| match &state.life {
        Life::Ready(scratch) => scratch.get(thread).map_or(Done::Failed, f),
        Life::Off | Life::Waiting | Life::Lost | Life::Refused => Done::Failed,
    })
}

fn said_made(shape: Shape, again: bool) {
    let size = shape.size();
    line(&[Text(if again { "frame warp gun layer: the world picture made again, " } else {
               "frame warp gun layer: ready: the world picture " }),
           Dec(size.width), Text("x"), Dec(size.height), Text(" and its toned picture")]);
}

fn said_lost(refused: Refused) {
    let head = Text("frame warp gun layer: no world picture, the turns walk past the first person: ");
    match refused {
        Refused::NoDevice => line(&[head, Text("no device")]),
        Refused::Call(object, code) => {
            line(&[head, Text("the device made no "), Text(crate::frame_warp::layers::object_name(object)), Text(", "),
                   Hex(code)])
        }
    }
}

// ---- the late first person (step 2) ---------------------------------------------------------

/// The late first person's targets.
enum LateLife {
    /// Nothing made: the first frame with a first person makes them.
    Waiting,
    Ready(ThreadBound<late::Late>),
    /// The device refused one (said once): the first person drawn as today.
    Lost,
}

/// How far the frame being drawn has come with its late first person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LateStep {
    Idle,
    /// Its first person kept and left out of the world's G-buffer (slot 1).
    Listed(Frame),
    /// D', N' and P' made: the AO and the god rays see it (slot 2's start).
    Prepared(Frame),
    /// Drawn on its own depth-stencil, lit, composed, merged back (slot 22).
    Lit(Frame),
}

impl LateStep {
    /// Whether `frame`'s first person is late (left out of its G-buffer).
    fn late(self, frame: Frame) -> bool {
        matches!(self, LateStep::Listed(f) | LateStep::Prepared(f) | LateStep::Lit(f) if f == frame)
    }
}

/// rt 9's (and rt 10's) views swapped, with the stages of the frame that
/// swapped them.
type Swapped = ThreadBound<(late::Stages, late::Views)>;

struct LateState {
    life: LateLife,
    step: LateStep,
    first_person: late::FirstPerson,
    /// The views swapped and not yet set back.
    views: Option<Swapped>,
}

static LATE: Lock<LateState> = Lock::new(LateState {
    life: LateLife::Waiting,
    step: LateStep::Idle,
    first_person: late::FirstPerson::EMPTY,
    views: None,
});

/// The screen image (patch 420's `on_screen`, every frame, before anything of
/// it): rt 9's view the engine's again, for the next frame's visibility and the
/// frames after (the late pass keeps P''s through slots 22 and 23).
pub fn screen_image(thread: &Thread) {
    late_views_back(thread);
}

/// The views swapped set back (at a stage after the one swapped for, and at
/// the screen image whatever happened).
fn late_views_back(thread: &Thread) {
    let Some(swapped) = LATE.with(thread, |state| state.views.take()) else { return };
    if let Some((stages, views)) = swapped.get(thread) {
        late::Late::restore(stages, *views);
    }
}

/// Whether patch 385's first-person emission is left to the late pass (the
/// frame being drawn has its first person late).
pub fn emission_late(thread: &Thread) -> bool {
    let Some(frame) = by_frame::drawing(thread) else { return false };
    LATE.with(thread, |state| state.step.late(frame))
}

/// `gbuffer.first_person` (slot 1, before the first person's render_models):
/// with the gun layer on and the targets made, its surfaces kept and its draw
/// skipped; else drawn as today.
pub fn on_gbuffer(ctx: &mut Context<'_>) -> Flow<FrameGunOnGbufferExit> {
    let thread = ctx.thread();
    let on = STATE.with(thread, |state| matches!(state.life, Life::Waiting | Life::Ready(_) | Life::Lost));
    let (Some(frame), true) = (by_frame::drawing(thread), on) else { return Flow::Continue };
    let (Some(stages), Some(depth)) = (late::stages_at_gbuffer(ctx), crate::hud_options::scene_depth(thread)) else {
        return Flow::Continue;
    };
    if !late_ready(thread, late::Shape::of(&stages, depth)) {
        return Flow::Continue;
    }
    let listed = LATE.with(thread, |state| {
        state.step = LateStep::Idle;
        state.first_person.keep(ctx).is_ok() && state.first_person.count() > 0
    });
    if !listed {
        return Flow::Continue;
    }
    LATE.with(thread, |state| state.step = LateStep::Listed(frame));
    Flow::Exit(FrameGunOnGbufferExit::Skip)
}

/// The late targets of `shape` made (or made again); false without them.
fn late_ready(thread: &Thread, shape: Option<late::Shape>) -> bool {
    let Some(shape) = shape else { return false };
    let refused = LATE.with(thread, |state| {
        let fits = match &state.life {
            LateLife::Lost => return Err(()),
            LateLife::Ready(made) => made.get(thread).map(late::Late::shape) == Some(shape),
            LateLife::Waiting => false,
        };
        if fits {
            return Ok(None);
        }
        // the old targets go first: their video memory back before the new is asked
        let again = matches!(core::mem::replace(&mut state.life, LateLife::Waiting), LateLife::Ready(_));
        match late::Late::make(thread, shape) {
            Ok(made) => {
                state.life = LateLife::Ready(ThreadBound::new(thread, made));
                line(&[Text(if again {
                    "frame warp gun layer: the late first person's targets made again"
                } else {
                    "frame warp gun layer: ready: the late first person (its depth-stencil, the AO's depth, normals \
                     and linear depth)"
                })]);
                Ok(None)
            }
            Err(refused) => {
                state.life = LateLife::Lost;
                Ok(Some(refused))
            }
        }
    });
    match refused {
        Ok(None) => true,
        Ok(Some(refused)) => {
            let why = match refused {
                Refused::NoDevice => "no target",
                Refused::Call(..) => "the device refused a target",
            };
            line(&[Text("frame warp gun layer: no late first person, the first person drawn as the game draws it: "),
                   Text(why)]);
            false
        }
        Err(()) => false,
    }
}

/// `f` with the late targets, the kept first person and the views swapped,
/// on the render thread; None without the targets.
fn with_late<R>(thread: &Thread, f: impl FnOnce(&late::Late, &mut late::FirstPerson, &mut Option<Swapped>) -> R)
                -> Option<R> {
    LATE.with(thread, |state| {
        let LateState { life, first_person, views, .. } = state;
        let LateLife::Ready(made) = life else { return None };
        made.get(thread).map(|made| f(made, first_person, views))
    })
}

/// `renderer.stage`: before slots 2, 5, 6, 10 and 11 of a frame with its
/// first person late: the AO's inputs made, rt 9's (and rt 10's) views
/// swapped for slots 5 and 10, set back after them.
pub fn on_stage(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(call) = late::StageCall::at(ctx) else { return Flow::Continue };
    if !matches!(call.slot, 2 | 5 | 6 | 10 | 11) {
        return Flow::Continue;
    }
    late_views_back(thread);
    let Some(frame) = by_frame::drawing(thread) else { return Flow::Continue };
    let step = LATE.with(thread, |state| state.step);
    let stages = call.stages();
    match (call.slot, step) {
        (2, LateStep::Listed(f)) if f == frame => prepare(thread, &stages, frame),
        (5 | 10, LateStep::Prepared(f)) if f == frame => {
            with_late(thread, |made, _, views| {
                *views = made.swap(&stages, call.slot == 5).map(|swapped| ThreadBound::new(thread, (stages, swapped)));
            });
        }
        _ => {}
    }
    Flow::Continue
}

/// D', N' and P' made for `frame`.
fn prepare(thread: &Thread, stages: &late::Stages, frame: Frame) {
    let (Some(real), Some(depth)) = (device_context::real(thread), crate::hud_options::scene_depth(thread)) else { return };
    let prepared = with_late(thread, |made, first_person, _| made.prepare(&real, stages, depth, first_person));
    if prepared == Some(true) {
        LATE.with(thread, |state| state.step = LateStep::Prepared(frame));
    }
}

/// At slot 22's start, after the world picture: the late first person drawn,
/// lit and merged back for `frame`; rt 9's view P''s through slots 22 and 23.
fn light_late(thread: &Thread, stages: &late::Stages, frame: Frame) {
    if !LATE.with(thread, |state| state.step.late(frame)) {
        return;
    }
    if LATE.with(thread, |state| state.step) == LateStep::Listed(frame) {
        // the AO's inputs were not made at slot 2: made now (the scene's depth is still the world's)
        prepare(thread, stages, frame);
    }
    let (Some(real), Some(depth)) = (device_context::real(thread), crate::hud_options::scene_depth(thread)) else { return };
    let (eye, projection) = late::eye(stages);
    let shell = shell(projection);
    let lit = with_late(thread, |made, first_person, views| {
        *views = made.swap(stages, false).map(|swapped| ThreadBound::new(thread, (*stages, swapped)));
        made.light(&real, stages, depth, first_person, |light| {
            let (position, range, spot, penumbra) = light.place();
            reaches(eye, shell, position, range, spot, penumbra)
        })
    });
    if lit == Some(true) {
        LATE.with(thread, |state| state.step = LateStep::Lit(frame));
    }
}

/// The radius about the eye the first person's pixels lie within for the
/// lighting: the linearised depth of 0..0.12 is n..1.136 n along the eye
/// rays, the farthest ray the frame's corner's (`projection` row vectors:
/// m00, m11 the scales, m22, m32 the depth terms of D3D's left-handed
/// projection: n = -m32 / m22). sqrt(c) <= (c + 1) / 2 keeps it an upper
/// bound without a square root.
fn shell(projection: [f32; 16]) -> f32 {
    let (m00, m11, m22, m32) = (projection[0], projection[5], projection[10], projection[14]);
    let near = if m22 != 0.0 { (m32 / m22).abs() } else { 0.0 };
    let corner = 1.0 + 1.0 / (m00 * m00).max(1e-6) + 1.0 / (m11 * m11).max(1e-6);
    1.136 * near * (corner + 1.0) * 0.5
}

/// Whether a light's volume can reach the shell of `shell` about `eye`: a
/// point light's volume within range x sqrt 3 (its six faces' pyramids reach
/// the cube's corners; 1.7321 bounds it), a spot's within its cone's
/// bounding sphere, range / cos(penumbra / 2) (cos x >= 1 - x^2 / 2: a
/// larger bound), 0.05 m more.
fn reaches(eye: [f32; 3], shell: f32, position: [f32; 3], range: f32, spot: bool, penumbra: f32) -> bool {
    let reach = if spot {
        let half = 0.5 * penumbra;
        range / (1.0 - 0.5 * half * half).max(0.1)
    } else {
        range * 1.7321
    };
    let d = [position[0] - eye[0], position[1] - eye[1], position[2] - eye[2]];
    let far = reach.max(0.0) + shell + 0.05;
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= far * far
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame's world picture is drawn only through its three sites in
    /// order, each for the same frame; anything else leaves it absent.
    #[test]
    fn a_world_picture_is_its_frames_three_steps_in_order() {
        let (one, two) = (Frame(1), Frame(2));
        let drawn = Step::Idle.after(one, Done::Captured).after(one, Done::Toned).after(one, Done::Drawn);
        assert_eq!(drawn.of(one), World::BehindGlass);
        assert_eq!(drawn.of(two), World::Absent, "another frame's");
        let skipped = Step::Idle.after(one, Done::Captured).after(one, Done::Drawn);
        assert_eq!(skipped.of(one), World::Absent, "the encode without the blend");
        let late = Step::Idle.after(one, Done::Captured).after(two, Done::Toned).after(two, Done::Drawn);
        assert_eq!(late.of(two), World::Absent, "the post of a frame not captured");
        let failed = Step::Idle.after(one, Done::Captured).after(one, Done::Failed).after(one, Done::Drawn);
        assert_eq!(failed.of(one), World::Absent);
        assert!(Step::Captured(one).awaits(one, Done::Toned));
        assert!(!Step::Captured(one).awaits(one, Done::Drawn));
        assert!(!Step::Captured(two).awaits(one, Done::Toned));
        // a new capture starts the next frame's, whatever was left
        assert_eq!(drawn.after(two, Done::Captured), Step::Captured(two));
    }

    /// The shell bounds the first person's lit points: n..1.136 n along the
    /// frame's corner ray, at the game's 65 degrees and a margin's 1.25.
    #[test]
    fn the_shell_holds_the_first_persons_points() {
        let (near, far) = (0.1f32, 4000.0f32);
        let m11 = 1.0 / 0.6371f32; // 1 / tan(32.5 degrees)
        let m00 = m11 / (16.0 / 9.0) / 1.25;
        let m22 = far / (far - near);
        let mut p = [0.0f32; 16];
        (p[0], p[5], p[10], p[14]) = (m00, m11 / 1.25, m22, -near * m22);
        let corner = (1.0 + 1.0 / (p[0] * p[0]) + 1.0 / (p[5] * p[5])).sqrt();
        let farthest = 1.136 * near * corner;
        assert!(shell(p) >= farthest, "{} < {}", shell(p), farthest);
        assert!(shell(p) < 2.0 * farthest, "a bound, not far above");
    }

    /// A light reaches the shell when its volume's bound does: a point by range
    /// x sqrt 3, a spot by its cone's sphere.
    #[test]
    fn the_lights_that_reach_the_eye() {
        let eye = [10.0, 2.0, -5.0];
        let at = |d: f32| [10.0 + d, 2.0, -5.0];
        assert!(reaches(eye, 0.2, at(5.0), 3.0, false, 0.0), "5 m inside 3 x 1.73 + 0.25");
        assert!(!reaches(eye, 0.2, at(6.0), 3.0, false, 0.0), "6 m past it");
        // a spot of 4 m and a 90 degree cone: 4 / (1 - 0.5 x 0.785^2) = 5.82
        assert!(reaches(eye, 0.2, at(6.0), 4.0, true, core::f32::consts::FRAC_PI_2));
        assert!(!reaches(eye, 0.2, at(6.2), 4.0, true, core::f32::consts::FRAC_PI_2));
        // the bound is never under the true one: cos(x) >= 1 - x^2 / 2
        for i in 1..=30 {
            let half = i as f32 * 0.05;
            assert!(1.0 - 0.5 * half * half <= half.cos() + 1e-6);
        }
    }

    /// A frame's first person is late only for its own frame.
    #[test]
    fn the_late_first_person_is_its_frames() {
        let (one, two) = (Frame(1), Frame(2));
        for step in [LateStep::Listed(one), LateStep::Prepared(one), LateStep::Lit(one)] {
            assert!(step.late(one));
            assert!(!step.late(two));
        }
        assert!(!LateStep::Idle.late(one));
    }
}
