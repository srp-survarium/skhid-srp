//! The frame warp's glass (docs/notes/frame-warp.md, "Aimed optics"): the
//! first person's forward surfaces (an optic's lens and glass, its dots and
//! reticles, patch 386's marks among them) write no depth (the forward
//! compile, 0x1D913E), so present.ps would turn them with the world behind
//! them. Patch 386 draws them once more, after its own redraw of the marks,
//! into a cover of ours cleared to grey, with their own shaders and blends and
//! the scene's depth test (the housing in front clips them as in the frame);
//! then a pass of ours writes the first person's depth (0) wherever they moved
//! the cover by half or more: a black overlay of alpha 0.5 or more, light of
//! 0.25 or more added. present.ps keeps those pixels as the frame drew them
//! and turns the world around them; the frame's own picture is drawn as
//! before. The layers keep that depth with the frame, so the show thread's
//! pictures keep them too.
//!
//! Per frame (the render thread's, by `by_frame::drawing`): the late
//! foreground pass meets them ([`met`]), the post-process's marks site covers
//! them ([`cover`]), the screen image asks what became of them ([`of`]). A
//! frame whose glass was met and not kept is shown as drawn
//! (`Fixed::Glass`).
#![forbid(unsafe_code)]

use crate::by_frame::{self, Frame};
use crate::vostok::device_context::{self, Real};
use crate::vostok::frame_glass::{self as d3d, Made, Replaced, SceneStencil};
use crate::vostok::frame_layers::Refused;
use crate::vostok::log::{Piece::*, line};
use crate::vostok::render_size::Size;
use crate::vostok::{Lock, Thread, ThreadBound};

/// Why a frame's first-person forward surfaces were not made first person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unkept {
    /// The post-process reached neither marks site after the late pass met
    /// them, so they were not drawn into the cover.
    NotCovered,
    /// No cover: the device context is not ours (patch 423), or the device
    /// refused one.
    NoCover,
    /// The scene has no depth-stencil view, or one of another size than the
    /// cover made for it.
    NoDepth,
}

impl Unkept {
    pub fn why(self) -> &'static str {
        match self {
            Unkept::NotCovered => "not drawn into the cover",
            Unkept::NoCover => "no cover",
            Unkept::NoDepth => "no depth-stencil of the cover's size",
        }
    }
}

/// What became of a frame's first-person forward surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glass {
    /// First person wherever they hide or outshine the world.
    Kept,
    Unkept(Unkept),
}

/// The cover's life.
enum Life {
    /// The switch off: patch 386 draws as without the warp.
    Off,
    /// On, nothing made: the first glass pass makes it.
    Waiting,
    Ready(ThreadBound<Made>),
    /// Stood down (said once, with why): every frame with glass shown as drawn.
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Down {
    NoContext,
    Refused(Refused),
}

/// Where the frame being drawn is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Idle,
    /// The late foreground pass met first-person forward surfaces.
    Met(Frame),
    /// The glass pass under way: the engine's slot-0 view the cover replaced,
    /// once it did.
    Covering(Frame, Option<Replaced>),
    Done(Frame, Glass),
}

impl Step {
    fn frame(self) -> Option<Frame> {
        match self {
            Step::Idle => None,
            Step::Met(frame) | Step::Covering(frame, _) | Step::Done(frame, _) => Some(frame),
        }
    }

    /// What became of `frame`'s glass as of this step: None when it met none;
    /// met and never covered, not kept.
    fn of(self, frame: Frame) -> Option<Glass> {
        match self {
            Step::Done(f, glass) if f == frame => Some(glass),
            step if step.frame() == Some(frame) => Some(Glass::Unkept(Unkept::NotCovered)),
            Step::Idle | Step::Met(_) | Step::Covering(..) | Step::Done(..) => None,
        }
    }
}

/// The lines of turnable frames shown as drawn for their glass (said when the
/// reason changes), at most this many a run.
const LINES: u32 = 100;

struct State {
    life: Life,
    step: Step,
    told: Option<Unkept>,
    lines: u32,
}

static STATE: Lock<State> = Lock::new(State { life: Life::Off, step: Step::Idle, told: None, lines: 0 });

/// Patch 420's start with the switch on: the glass pass wanted from now on.
pub fn start(thread: &Thread) {
    STATE.with(thread, |state| {
        if let Life::Off = state.life {
            state.life = Life::Waiting;
        }
    });
}

/// Whether patch 386 draws the glass pass (the switch on).
pub fn wanted(thread: &Thread) -> bool {
    STATE.with(thread, |state| !matches!(state.life, Life::Off))
}

/// The late foreground pass met a first-person forward surface (patch 386's
/// first of the frame).
pub fn met(thread: &Thread) {
    let Some(frame) = by_frame::drawing(thread) else { return };
    STATE.with(thread, |state| {
        if state.step.frame() != Some(frame) {
            state.step = Step::Met(frame);
        }
    });
}

/// At the post-process's marks site, after patch 386's own redraw of the
/// marks: the cover made and grey, `draw` (patch 386's glass pass:
/// execute_foreground once more, each surface into the cover by
/// [`into_cover`]), the engine's slot 0 back, and the depth pass. What became
/// of the frame's glass is kept for its screen image.
pub fn cover(thread: &Thread, draw: impl FnOnce()) {
    let Some(frame) = by_frame::drawing(thread) else { return };
    let glass = match covered(thread, frame, draw) {
        Ok(()) => Glass::Kept,
        Err(why) => Glass::Unkept(why),
    };
    STATE.with(thread, |state| state.step = Step::Done(frame, glass));
}

fn covered(thread: &Thread, frame: Frame, draw: impl FnOnce()) -> Result<(), Unkept> {
    let real = device_context::real(thread).ok_or_else(|| {
        lose(thread, Down::NoContext);
        Unkept::NoCover
    })?;
    let stencil = SceneStencil::at(thread).ok_or(Unkept::NoDepth)?;
    ready(thread, &real, stencil.size())?;
    STATE.with(thread, |state| state.step = Step::Covering(frame, None));
    draw();
    STATE.with(thread, |state| {
        if let Step::Covering(_, Some(replaced)) = state.step {
            d3d::put_back(thread, replaced);
        }
        let Life::Ready(made) = &state.life else { return Err(Unkept::NoCover) };
        let made = made.get(thread).ok_or(Unkept::NoCover)?;
        if made.keep(&real, &stencil) { Ok(()) } else { Err(Unkept::NoDepth) }
    })
}

/// The cover of `size` (made, or made again for another size), grey.
fn ready(thread: &Thread, real: &Real<'_>, size: Size) -> Result<(), Unkept> {
    let refused = STATE.with(thread, |state| {
        let fits = match &state.life {
            Life::Off | Life::Lost => return Err(Unkept::NoCover),
            Life::Ready(made) => made.get(thread).map(Made::size) == Some(size),
            Life::Waiting => false,
        };
        if fits {
            return Ok(None);
        }
        // the old cover goes first: its video memory back before the new is asked
        let again = matches!(core::mem::replace(&mut state.life, Life::Waiting), Life::Ready(_));
        match Made::make(thread, size) {
            Ok(made) => {
                said_made(size, again);
                state.life = Life::Ready(ThreadBound::new(thread, made));
                Ok(None)
            }
            Err(refused) => Ok(Some(refused)),
        }
    })?;
    if let Some(refused) = refused {
        lose(thread, Down::Refused(refused));
        return Err(Unkept::NoCover);
    }
    STATE.with(thread, |state| match &state.life {
        Life::Ready(made) => made.get(thread).map(|made| made.clear(real)).ok_or(Unkept::NoCover),
        Life::Off | Life::Waiting | Life::Lost => Err(Unkept::NoCover),
    })
}

/// The cover stood down, said once.
fn lose(thread: &Thread, down: Down) {
    let said = STATE.with(thread, |state| match state.life {
        Life::Waiting | Life::Ready(_) => {
            state.life = Life::Lost;
            true
        }
        Life::Off | Life::Lost => false,
    });
    if said {
        said_lost(down);
    }
}

/// Patch 386's glass pass at one of its surfaces, before its draw: the
/// backend's slot 0 the cover.
pub fn into_cover(thread: &Thread) {
    STATE.with(thread, |state| {
        let (Step::Covering(frame, replaced), Life::Ready(made)) = (state.step, &state.life) else { return };
        let Some(made) = made.get(thread) else { return };
        let now = d3d::draw_into(thread, made);
        if replaced.is_none() && now.is_some() {
            state.step = Step::Covering(frame, now);
        }
    });
}

/// What became of `frame`'s first-person forward surfaces (the screen
/// image's question): None when it had none.
pub fn of(thread: &Thread, frame: Frame) -> Option<Glass> {
    STATE.with(thread, |state| state.step.of(frame))
}

/// The render thread's line of a turnable frame shown as drawn for its glass
/// (`Some`) or turned again (`None`), when that changes.
pub fn tell(thread: &Thread, unkept: Option<Unkept>) {
    let say = STATE.with(thread, |state| {
        if state.told == unkept || state.lines > LINES {
            return None;
        }
        state.told = unkept;
        state.lines += 1;
        Some((unkept, state.lines > LINES))
    });
    match say {
        Some((_, true)) => line(&[Text("frame warp: no more lines of the glass")]),
        Some((Some(why), false)) => {
            line(&[Text("frame warp: the pictures as drawn: a first-person glass or mark not kept, "), Text(why.why())])
        }
        Some((None, false)) => line(&[Text("frame warp: the first person's glass and marks kept again, the pictures turned")]),
        None => {}
    }
}

fn said_made(size: Size, again: bool) {
    line(&[Text(if again { "frame glass: the cover made again, " } else { "frame glass: ready: the cover " }),
           Dec(size.width), Text("x"), Dec(size.height),
           Text("; the first person's glass and marks kept where they hide or outshine the world")]);
}

fn said_lost(down: Down) {
    let head = Text("frame glass: stood down, every picture with a first-person glass or mark as drawn: ");
    match down {
        Down::NoContext => line(&[head, Text("the device's context is not ours")]),
        Down::Refused(Refused::NoDevice) => line(&[head, Text("no device")]),
        Down::Refused(Refused::Call(object, code)) => {
            line(&[head, Text("the device made no "), Text(super::layers::object_name(object)), Text(", "), Hex(code)])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame's glass is the frame's alone: met and never covered (the
    /// post-process skipped, or under way) is not kept; another frame's
    /// answer says nothing of this one.
    #[test]
    fn a_frames_glass_is_its_own() {
        let not_covered = Some(Glass::Unkept(Unkept::NotCovered));
        assert_eq!(Step::Idle.of(Frame(3)), None);
        assert_eq!(Step::Met(Frame(3)).of(Frame(3)), not_covered);
        assert_eq!(Step::Covering(Frame(3), None).of(Frame(3)), not_covered);
        assert_eq!(Step::Met(Frame(2)).of(Frame(3)), None);
        assert_eq!(Step::Done(Frame(2), Glass::Kept).of(Frame(3)), None);
        assert_eq!(Step::Done(Frame(3), Glass::Kept).of(Frame(3)), Some(Glass::Kept));
    }
}
