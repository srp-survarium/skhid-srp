//! Patch 433. The world glass pass and its later additive lights share
//! exactly this view's outer and inner pairs. No simulation state.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, ForwardLayersOnDrawExit, GateState, Lock, NoExit, Thread, ThreadBound};
use crate::vostok::forward_layers_gate_Capture as CAPTURE;
use crate::vostok::panes::{self, Binding, Pair, Scene, Targets};

/// Only active while repeating the tile's native draw. Its ordinary draw
/// and every other forward surface take the original DrawIndexed path.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Capture {
    Off,
    Writing(Pair),
}

impl GateState for Capture {
    const INACTIVE: Self = Self::Off;
}

enum Stage {
    Idle,
    Waiting(Scene),
    Lighting { _binding: Binding },
}

struct Frame {
    targets: Targets,
    stage: Stage,
}

static FRAME: Lock<Option<ThreadBound<Frame>>> = Lock::new(None);

fn with_frame(thread: &Thread, f: impl FnOnce(&mut Frame)) {
    FRAME.with(thread, |slot| {
        if let Some(frame) = slot.as_mut().and_then(|b| b.get_mut(thread)) {
            f(frame);
        }
    });
}

pub fn on_world(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(world) = panes::World::at(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let scene = world.scene();
    if !world.has_tiles() {
        with_frame(thread, |frame| frame.stage = Stage::Idle);
        return Flow::Continue;
    }
    let ready = FRAME.with(thread, |slot| {
        let old = slot.take().and_then(|b| b.into_inner(thread).ok()).map(|frame| frame.targets);
        let Some(targets) = Targets::prepare(old) else { return false };
        *slot = Some(ThreadBound::new(thread, Frame { targets, stage: Stage::Idle }));
        true
    });
    if ready {
        // render_forward_model re-enters on_draw. Never hold a lock across it.
        for pair in [Pair::Outer, Pair::Inner] {
            CAPTURE.update(thread, |capture| *capture = Capture::Writing(pair));
            world.draw_tiles();
            CAPTURE.update(thread, |capture| *capture = Capture::Off);
        }
        with_frame(thread, |frame| frame.stage = Stage::Waiting(scene));
    }
    Flow::Continue
}

pub fn on_draw(ctx: &mut Context<'_>) -> Flow<ForwardLayersOnDrawExit> {
    let thread = ctx.thread();
    let Capture::Writing(pair) = CAPTURE.read(thread) else { return Flow::Continue };
    with_frame(thread, |frame| frame.targets.draw(ctx, pair));
    // This is a duplicate draw. Even if its context went away, do not
    // let the regular call blend into the scene a second time.
    Flow::Exit(ForwardLayersOnDrawExit::Captured)
}

pub fn on_lights(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(scene) = panes::world_lighting(ctx) {
        with_frame(ctx.thread(), |frame| {
            if let Stage::Waiting(wanted) = frame.stage
                && wanted == scene
                && let Some(bound) = frame.targets.bind()
            {
                frame.stage = Stage::Lighting { _binding: bound };
            }
        });
    }
    Flow::Continue
}

pub fn on_lit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    with_frame(ctx.thread(), |frame| {
        if let Stage::Lighting { .. } = frame.stage {
            frame.stage = Stage::Idle;
        }
    });
    Flow::Continue
}

pub fn on_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    // When slot 16 is disabled, discard the unconsumed result too.
    with_frame(ctx.thread(), |frame| frame.stage = Stage::Idle);
    Flow::Continue
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    FRAME.with(ctx.thread(), |slot| *slot = None);
    Flow::Continue
}
