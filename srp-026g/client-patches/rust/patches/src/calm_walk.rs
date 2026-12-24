//! Patch 606: how a calm man of a mission stands and walks (docs/notes/calm_walk.md).
//!
//! The mission's rule says who is calm. While he stands or walks forward with his sights down, the
//! game's own pick of his clips takes them from the calm list instead of his weapon's: he stands,
//! sets off, walks, stops. With his sights up, firing, crouched, sprinting or going another way he
//! moves as any man.
//!
//! What he plays now is read from his own tree of clips, which is part of the world, so nothing is
//! kept here. The game picks again only when something of the man changes; a clip of a moment that
//! comes to its end, and the rule's word, are such a change too.
#![forbid(unsafe_code)]

use crate::vostok::calm_walk::{Clip, Doing, Picked, Plays, Playing, Request, Step, Ticked};
use crate::vostok::{Context, Flow, NoExit};
use crate::{calm_clips, mission_rule};

/// A clip gives way to the next over 0.3 s, and the pick is asked at the ticks, 50 ms apart: so much
/// before its end the next one is picked, and it is there in time.
const GIVES_WAY: f32 = 0.4;
/// The stop joins the walk in its first step, and has to have taken over before that step ends.
const TAKES_OVER: f32 = 0.3;

/// The calm clip of what he does now, after what he plays.
fn next(doing: Doing, plays: Plays) -> Clip {
    match (doing, plays) {
        (Doing::Walks, Plays::Calm(Playing { clip: Clip::Start, left, .. })) if left > GIVES_WAY => Clip::Start,
        // Every walking clip joins in step.
        (Doing::Walks, Plays::Calm(Playing { clip: Clip::Start | Clip::Walk | Clip::Stop, .. }) | Plays::Gait) => Clip::Walk,
        (Doing::Walks, Plays::Calm(Playing { clip: Clip::Stand, .. }) | Plays::Plain | Plays::Other) => Clip::Start,

        (Doing::Stands, Plays::Calm(Playing { clip: Clip::Stop, left, .. })) if left > GIVES_WAY => Clip::Stop,
        // The stop begins with the walk's first step: until that comes he walks on.
        (Doing::Stands, Plays::Calm(Playing { clip: Clip::Walk, step: Step::First, step_left, .. })) if step_left > TAKES_OVER => {
            Clip::Stop
        }
        (Doing::Stands, Plays::Calm(Playing { clip: Clip::Walk, .. })) => Clip::Walk,
        // The start ends as the walk's second step.
        (Doing::Stands, Plays::Calm(Playing { clip: Clip::Start, step: Step::Second, left, .. })) => {
            if left > GIVES_WAY { Clip::Start } else { Clip::Walk }
        }
        (Doing::Stands, _) => Clip::Stand,
    }
}

/// Whether the pick has to be asked again: he is calm and plays what a calm man does not, or not any
/// more; or he is not calm and still plays a calm clip.
fn outdated(calm: bool, doing: Doing, plays: Plays) -> bool {
    match plays {
        Plays::Calm(playing) => !calm || next(doing, plays) != playing.clip,
        Plays::Plain => calm,
        Plays::Gait | Plays::Other => false,
    }
}

/// The picked clips of a man who stands.
pub fn on_stand_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::standing(ctx));
    Flow::Continue
}

/// The picked clips of a man who walks.
pub fn on_run_clips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    picked(Picked::walking(ctx));
    Flow::Continue
}

fn picked(picked: Option<Picked<'_>>) {
    let Some(picked) = picked else { return };
    let thread = picked.thread();
    if !mission_rule::calm(thread, picked.place()) {
        return;
    }
    if let Some(list) = calm_clips::list(thread) {
        let clip = next(picked.doing(), picked.plays(list));
        picked.take(list, clip);
    }
}

/// A standing man's request: the stop, and the walk that goes on to it, run in the gait's time, where
/// the stop joins in step.
pub fn on_stand_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(request) = calm_clips::list(ctx.thread()).and_then(|list| Request::standing(ctx, list))
        && matches!(request.clip(), Clip::Stop | Clip::Walk)
    {
        request.run_with_the_gait();
    }
    Flow::Continue
}

/// A walking man's request: the start begins with its first step. (The game begins its forward clips
/// with their second.)
pub fn on_run_request(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(request) = calm_clips::list(ctx.thread()).and_then(|list| Request::walking(ctx, list))
        && request.clip() == Clip::Start
    {
        request.begin_with_the_first_step();
    }
    Flow::Continue
}

/// A player's tick before his animations.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(list) = calm_clips::list(thread) else { return Flow::Continue };
    if let Some(ticked) = Ticked::at(ctx, list)
        && outdated(mission_rule::calm(thread, ticked.place()), ticked.doing(), ticked.plays())
    {
        ticked.pick_again();
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 0.6;

    fn playing(clip: Clip, step: Step, step_left: f32, left: f32) -> Plays {
        Plays::Calm(Playing { clip, step, step_left, left })
    }

    #[test]
    fn he_sets_off_walks_and_stops() {
        assert_eq!(next(Doing::Stands, Plays::Other), Clip::Stand);
        let stand = playing(Clip::Stand, Step::First, 9.0, 22.0);
        assert_eq!(next(Doing::Stands, stand), Clip::Stand);
        assert_eq!(next(Doing::Walks, stand), Clip::Start);
        assert_eq!(next(Doing::Walks, playing(Clip::Start, Step::First, 1.0, 1.0 + STEP)), Clip::Start);
        assert_eq!(next(Doing::Walks, playing(Clip::Start, Step::Second, 0.39, 0.39)), Clip::Walk);
        for step in [Step::First, Step::Second] {
            assert_eq!(next(Doing::Walks, playing(Clip::Walk, step, 0.1, 0.1)), Clip::Walk);
        }
        assert_eq!(next(Doing::Stands, playing(Clip::Walk, Step::First, 0.5, 0.5 + STEP)), Clip::Stop);
        assert_eq!(next(Doing::Stands, playing(Clip::Stop, Step::Second, 3.0, 3.0)), Clip::Stop);
        assert_eq!(next(Doing::Stands, playing(Clip::Stop, Step::Second, 0.4, 0.4)), Clip::Stand);
    }

    #[test]
    fn told_to_stop_too_late_in_the_step_he_walks_on_to_the_next_first_one() {
        assert_eq!(next(Doing::Stands, playing(Clip::Walk, Step::First, 0.3, 0.3 + STEP)), Clip::Walk);
        assert_eq!(next(Doing::Stands, playing(Clip::Walk, Step::Second, STEP, STEP)), Clip::Walk);
        assert_eq!(next(Doing::Stands, playing(Clip::Start, Step::Second, 0.5, 0.5)), Clip::Start);
        assert_eq!(next(Doing::Stands, playing(Clip::Start, Step::Second, 0.2, 0.2)), Clip::Walk);
    }

    #[test]
    fn told_to_stop_before_he_has_set_off_he_stands() {
        assert_eq!(next(Doing::Stands, playing(Clip::Start, Step::First, 1.5, 1.5 + STEP)), Clip::Stand);
    }

    #[test]
    fn calmed_while_he_runs_he_goes_over_in_step() {
        assert_eq!(next(Doing::Walks, Plays::Gait), Clip::Walk);
    }

    #[test]
    fn the_pick_is_asked_again_when_a_clip_of_a_moment_is_over() {
        assert!(outdated(true, Doing::Walks, playing(Clip::Start, Step::Second, 0.35, 0.35)));
        assert!(!outdated(true, Doing::Walks, playing(Clip::Start, Step::Second, 0.45, 0.45)));
        assert!(!outdated(true, Doing::Walks, playing(Clip::Walk, Step::Second, 0.1, 0.1)));
        assert!(outdated(true, Doing::Stands, playing(Clip::Walk, Step::First, 0.55, 0.55 + STEP)));
        assert!(outdated(true, Doing::Stands, playing(Clip::Stop, Step::Second, 0.35, 0.35)));
        assert!(!outdated(true, Doing::Stands, playing(Clip::Stand, Step::Second, 0.1, 0.1)));
    }

    #[test]
    fn the_rules_word_is_a_change_and_his_other_moves_are_not() {
        assert!(outdated(true, Doing::Stands, Plays::Plain));
        assert!(!outdated(false, Doing::Stands, Plays::Plain));
        assert!(outdated(false, Doing::Walks, playing(Clip::Walk, Step::First, 0.5, 0.5 + STEP)));
        for plays in [Plays::Gait, Plays::Other] {
            assert!(!outdated(true, Doing::Walks, plays) && !outdated(false, Doing::Walks, plays));
        }
    }
}
