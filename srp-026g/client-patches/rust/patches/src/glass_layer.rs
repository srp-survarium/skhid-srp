//! Patch 447. See-through glass as a second deferred layer
//! (docs/notes/glass-layer.md). No simulation state.
//!
//! The frame's G-buffer pass drops the see-through texels of one-layer
//! materials (pack glass-layer) and this patch notes the surfaces that have
//! them. After the water, when there are any, it draws those texels into the
//! G-buffer, executes the lighting stages a second time and lays the result
//! over the frame by the glass's opacity. With none, nothing runs.
#![forbid(unsafe_code)]

use crate::vostok::glass_layer as stage;
use crate::vostok::{Context, Flow, GlassLayerOnRainAdvanceExit, GlassLayerOnRainMapExit, GlassLayerOnResolveExit, Lock, NoExit};

/// The slot whose end starts a frame's surfaces: the sun's shadow maps, before the G-buffer.
const FIRST: usize = 0;
/// The slot the layer run follows: the water, the last thing drawn that the glass covers.
const WATER: usize = 14;

/// Which of a frame's two runs of the lighting stages is executing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Run {
    /// The frame without see-through glass.
    Opaque,
    /// The stages again, over the glass.
    Layer,
}

static RUN: Lock<Run> = Lock::new(Run::Opaque);

/// What the end of a slot asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    /// A frame's stages begin: no surface is noted yet.
    Forget,
    /// The layer run, then the frame goes on.
    Layer,
}

/// `sheets` is the number of one-layer surfaces the frame's G-buffer pass drew.
fn step(slot: usize, sheets: usize) -> Step {
    match (slot, sheets) {
        (FIRST, _) => Step::Forget,
        (WATER, 1..) => Step::Layer,
        _ => Step::Nothing,
    }
}

pub fn on_stage_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    match step(stage::slot_done(ctx), stage::drawn(thread)) {
        Step::Nothing => {}
        Step::Forget => stage::forget(thread),
        Step::Layer => {
            // The stages re-enter this patch's hooks. Never hold the lock across them.
            RUN.with(thread, |run| *run = Run::Layer);
            stage::run(ctx);
            RUN.with(thread, |run| *run = Run::Opaque);
            stage::forget(thread);
        }
    }
    Flow::Continue
}

pub fn on_surface(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if RUN.with(ctx.thread(), |run| *run) == Run::Opaque {
        stage::collect(ctx);
    }
    Flow::Continue
}

/// The AO filters over last frame's view; its first execute of a frame
/// overwrites it, and the layer's needs the same one.
pub fn on_ao_begin(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    match RUN.with(thread, |run| *run) {
        Run::Opaque => stage::keep_prev_view(thread),
        Run::Layer => stage::restore_prev_view(thread),
    }
    Flow::Continue
}

/// A light waiting for its first draw stays so until the frame's last walk
/// of the lights: both layers then meet it the same way.
pub fn on_first_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    match (RUN.with(thread, |run| *run), stage::drawn(thread)) {
        (Run::Opaque, 1..) => Flow::Skip,
        _ => Flow::Continue,
    }
}

/// The rain's phase advances once a frame.
pub fn on_rain_advance(ctx: &mut Context<'_>) -> Flow<GlassLayerOnRainAdvanceExit> {
    match RUN.with(ctx.thread(), |run| *run) {
        Run::Opaque => Flow::Continue,
        Run::Layer => Flow::Exit(GlassLayerOnRainAdvanceExit::Kept),
    }
}

/// And its shadow map is drawn once.
pub fn on_rain_map(ctx: &mut Context<'_>) -> Flow<GlassLayerOnRainMapExit> {
    match RUN.with(ctx.thread(), |run| *run) {
        Run::Opaque => Flow::Continue,
        Run::Layer => {
            stage::rain_matrix(ctx);
            Flow::Exit(GlassLayerOnRainMapExit::Kept)
        }
    }
}

/// No G-buffer row holds a stipple: the resolve has nothing to do.
pub fn on_resolve(ctx: &mut Context<'_>) -> Flow<GlassLayerOnResolveExit> {
    stage::frame_to_generic1(ctx);
    Flow::Exit(GlassLayerOnResolveExit::Copied)
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::close(ctx.thread());
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layer_runs_after_the_water_when_glass_was_drawn() {
        assert_eq!(step(WATER, 3), Step::Layer);
        assert_eq!(step(WATER, 0), Step::Nothing);
        assert_eq!(step(FIRST, 3), Step::Forget);
        assert_eq!(step(13, 3), Step::Nothing);
    }
}
