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
use crate::vostok::frame_layers::{Refused, Worlds};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::render_stage::{self, Foreground as Pass};
use crate::vostok::{Context, Flow, FrameGunOnEarlySurfaceExit, InstallRefused, Lock, NoExit, Thread, ThreadBound};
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
            Step::Drawn(f) if f == frame => World::Drawn,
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
    STATE.with(thread, |state| state.step.of(frame))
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
/// world picture, then the first person's early forward draws.
pub fn on_foreground(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    // stood down at an earlier screen image (its gate off since): the early passes drew them
    if STATE.with(thread, |state| matches!(state.life, Life::Refused | Life::Off)) {
        return Flow::Continue;
    }
    let Some(start) = Foreground::at(ctx) else { return Flow::Continue };
    if let Some(frame) = by_frame::drawing(thread) {
        let done = match (start.targets(), device_context::real(thread)) {
            (Some(targets), Some(real)) => scratch(thread, Shape::of(&targets), |scratch| {
                if scratch.capture(&real, &targets) { Done::Captured } else { Done::Failed }
            }),
            _ => Done::Failed,
        };
        STATE.with(thread, |state| state.step = state.step.after(frame, done));
    }
    // the early draws, whatever became of the world picture
    start.draw_first_person();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame's world picture is drawn only through its three sites in
    /// order, each for the same frame; anything else leaves it absent.
    #[test]
    fn a_world_picture_is_its_frames_three_steps_in_order() {
        let (one, two) = (Frame(1), Frame(2));
        let drawn = Step::Idle.after(one, Done::Captured).after(one, Done::Toned).after(one, Done::Drawn);
        assert_eq!(drawn.of(one), World::Drawn);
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
}
