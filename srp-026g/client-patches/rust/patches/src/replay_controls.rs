//! Patch 257: a replay's controls advanced only while they are shown.
//!
//! update_ui (0x23B200) advances the replay movie (replay_player.swf, the
//! hud's +14h, a replay's alone) at each of its 25 Hz ticks, shown or not.
//! The controls are hidden until the hide-interface key shows them, so a
//! replay ran their ActionScript and display walk for a picture nobody saw.
//! As the game does for the hud's cursor (+2DCh), the tick now advances them
//! only while they are shown. On the first frame they are shown again, the
//! tick runs at once: they show the present picture, not their last one.

#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, GameCell, GameWorldUi};
use crate::vostok::{ReplayControlsOnBetweenTicksExit, ReplayControlsOnReplayAdvanceExit};

/// The replay movie's picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Controls {
    /// Advanced at the last tick.
    Current,
    /// A tick passed it hidden: its picture is older than the match.
    Behind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    /// The tick at the movie's advance.
    Tick { shown: bool },
    /// A frame between ticks.
    Between { shown: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    /// The game's own step: the advance at a tick, the wait between them.
    Continue,
    /// The tick passes the movie.
    Skip,
    /// The tick runs now.
    TickNow,
}

fn step(controls: Controls, event: Event) -> (Controls, Action) {
    match (controls, event) {
        (_, Event::Tick { shown: true }) => (Controls::Current, Action::Continue),
        (_, Event::Tick { shown: false }) => (Controls::Behind, Action::Skip),
        (Controls::Behind, Event::Between { shown: true }) => (Controls::Behind, Action::TickNow),
        (controls, Event::Between { .. }) => (controls, Action::Continue),
    }
}

static CONTROLS: GameCell<Controls> = GameCell::new(Controls::Current);

fn run(ctx: &Context<'_>, event: Event) -> Action {
    let (next, action) = step(CONTROLS.get(ctx.thread()), event);
    CONTROLS.set(ctx.thread(), next);
    action
}

/// `update_ui.replay_advance`: the movie advanced only while it is shown.
pub fn on_replay_advance(ctx: &mut Context<'_>) -> Flow<ReplayControlsOnReplayAdvanceExit> {
    let Some(ui) = GameWorldUi::at_replay_advance(ctx) else { return Flow::Continue };
    match run(ctx, Event::Tick { shown: ui.replay_controls_shown() }) {
        Action::Skip => Flow::Exit(ReplayControlsOnReplayAdvanceExit::Hidden),
        Action::Continue | Action::TickNow => Flow::Continue,
    }
}

/// `update_ui.between_ticks`: controls shown behind the match tick at once.
pub fn on_between_ticks(ctx: &mut Context<'_>) -> Flow<ReplayControlsOnBetweenTicksExit> {
    let Some(ui) = GameWorldUi::at_between_ticks(ctx) else { return Flow::Continue };
    match run(ctx, Event::Between { shown: ui.replay_controls_shown() }) {
        Action::TickNow => Flow::Exit(ReplayControlsOnBetweenTicksExit::Tick),
        Action::Continue | Action::Skip => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_movie_is_passed_and_falls_behind() {
        assert_eq!(step(Controls::Current, Event::Tick { shown: false }), (Controls::Behind, Action::Skip));
    }

    #[test]
    fn a_shown_movie_advances_at_its_tick() {
        assert_eq!(step(Controls::Behind, Event::Tick { shown: true }), (Controls::Current, Action::Continue));
        assert_eq!(step(Controls::Current, Event::Tick { shown: true }), (Controls::Current, Action::Continue));
    }

    #[test]
    fn shown_behind_the_tick_runs_at_once() {
        assert_eq!(step(Controls::Behind, Event::Between { shown: true }), (Controls::Behind, Action::TickNow));
    }

    #[test]
    fn between_ticks_nothing_else_changes() {
        assert_eq!(step(Controls::Behind, Event::Between { shown: false }), (Controls::Behind, Action::Continue));
        assert_eq!(step(Controls::Current, Event::Between { shown: true }), (Controls::Current, Action::Continue));
    }
}
