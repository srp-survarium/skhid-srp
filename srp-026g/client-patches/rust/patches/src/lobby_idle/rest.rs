//! Only the account's displayed character can rest. The game signals the end
//! of each preview by picking another one, including every turn of the loop.
#![forbid(unsafe_code)]

use crate::vostok::clock::RealTime;
use crate::vostok::lobby_idle::{self as engine, Actor, RestClip};
use crate::vostok::world::Player;
use crate::vostok::{Context, Lock, Thread};

const IDLE_MS: u32 = 5 * 60 * 1000;
const PRELOAD_MS: u32 = IDLE_MS - 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pose {
    Standing(RealTime),
    SitRequested,
    SittingDown,
    Squatting,
    // Measure the next five minutes from the change, including the rise.
    RiseRequested(RealTime),
    Rising { changed: RealTime, started: RealTime },
    // Interrupted before the squat, or returning from a match.
    StandRequested(RealTime),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Empty,
    Shown(Actor, Pose),
    // A match can hide the character without destroying its animation tree.
    Away(Option<Actor>),
}

#[derive(Clone, Copy)]
enum Event {
    Frame(Option<Actor>),
    Installed(Actor),
    Equipped,
    Ready(Actor),
    Pick(Actor),
    Failed(Actor),
    Leave,
    Unload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    None,
    Prepare(Actor),
    Select(Actor),
    Play(RestClip),
    Restore,
}

impl Pose {
    fn hidden(self) -> bool {
        !matches!(self, Self::Standing(_) | Self::SitRequested)
    }

    fn equipped(self, now: RealTime) -> Self {
        match self {
            Self::Standing(_) | Self::SitRequested => Self::Standing(now),
            Self::SittingDown | Self::StandRequested(_) => Self::StandRequested(now),
            Self::Squatting | Self::RiseRequested(_) => Self::RiseRequested(now),
            Self::Rising { started, .. } => Self::Rising { changed: now, started },
        }
    }
}

fn step(state: State, event: Event, now: RealTime) -> (State, Action) {
    use Pose::*;
    use State::*;
    match (state, event) {
        (_, Event::Unload | Event::Frame(None)) => (Empty, Action::None),
        (Shown(actor, pose), Event::Leave) => (Away(pose.hidden().then_some(actor)), Action::None),
        (Shown(actor, pose), Event::Equipped) => (Shown(actor, pose.equipped(now)), Action::None),
        // A primary weapon can replace the whole player between the click
        // and the next tick. Start its rise on the new player as well.
        (Shown(_, Squatting), Event::Installed(actor)) => (Shown(actor, RiseRequested(now)), Action::None),
        (Shown(_, RiseRequested(changed) | Rising { changed, .. }), Event::Installed(actor)) => {
            (Shown(actor, RiseRequested(changed)), Action::None)
        }
        (_, Event::Installed(actor)) => (Shown(actor, Standing(now)), Action::None),
        (Away(Some(old)), Event::Frame(Some(actor))) if actor == old => {
            (Shown(actor, StandRequested(now)), Action::Select(actor))
        }
        (Shown(old, pose), Event::Frame(Some(actor))) if old == actor => {
            let action = match pose {
                Standing(since) if now.since(since) >= PRELOAD_MS => Action::Prepare(actor),
                SitRequested | RiseRequested(_) | StandRequested(_) => Action::Select(actor),
                _ => Action::None,
            };
            (state, action)
        }
        (_, Event::Frame(Some(actor))) => (Shown(actor, Standing(now)), Action::None),
        (Shown(actor, Standing(since)), Event::Ready(who)) if who == actor && now.since(since) >= IDLE_MS => {
            (Shown(actor, SitRequested), Action::Select(actor))
        }
        (Shown(actor, pose), Event::Pick(who)) if who == actor => {
            let (next, action) = match pose {
                Standing(_) => return (state, Action::None),
                SitRequested => (SittingDown, Action::Play(RestClip::Down)),
                SittingDown | Squatting => (Squatting, Action::Play(RestClip::Hold)),
                RiseRequested(changed) => (Rising { changed, started: now }, Action::Play(RestClip::Up)),
                // initialize and first tick can both pick on a newly installed
                // player. Keep the rise for both picks inside its initial blend.
                Rising { started, .. } if now.since(started) < 300 => (pose, Action::Play(RestClip::Up)),
                Rising { changed, .. } | StandRequested(changed) => (Standing(changed), Action::Restore),
            };
            (Shown(actor, next), action)
        }
        (Shown(actor, _), Event::Failed(who)) if who == actor => (Shown(actor, Standing(now)), Action::Restore),
        _ => (state, Action::None),
    }
}

// Rendering may run on another thread. Never hold this lock across a
// resource query, selection or draw call.
static REST: Lock<State> = Lock::new(State::Empty);

fn take(thread: &Thread, event: Event, now: RealTime) -> Action {
    REST.with(thread, |state| {
        let (next, action) = step(*state, event, now);
        *state = next;
        action
    })
}

pub(crate) fn hidden(thread: &Thread, player: &Player<'_>) -> bool {
    REST.with(thread, |state| matches!(*state, State::Shown(actor, pose) if pose.hidden() && actor.is_player(player)))
}

pub(crate) fn equipped(thread: &Thread) {
    take(thread, Event::Equipped, RealTime::now(thread));
}

pub(super) fn installed(thread: &Thread, actor: Actor) {
    take(thread, Event::Installed(actor), RealTime::now(thread));
}

pub(crate) fn leave(ctx: &Context<'_>) {
    take(ctx.thread(), Event::Leave, RealTime::now(ctx.thread()));
    engine::unload_rest(ctx);
}

pub(crate) fn unload(ctx: &Context<'_>) {
    take(ctx.thread(), Event::Unload, RealTime::now(ctx.thread()));
    engine::unload_rest(ctx);
}

pub(super) fn frame(ctx: &Context<'_>, shown: Option<Actor>) {
    let thread = ctx.thread();
    let now = RealTime::now(thread);
    let mut action = take(thread, Event::Frame(shown), now);
    if let Action::Prepare(actor) = action && engine::prepare_rest(ctx) {
        action = take(thread, Event::Ready(actor), now);
    }
    if let Action::Select(actor) = action {
        engine::select_again(ctx, actor);
    }
}

pub(super) fn pick(ctx: &Context<'_>) -> bool {
    let thread = ctx.thread();
    let State::Shown(actor, pose) = REST.with(thread, |state| *state) else { return false };
    if matches!(pose, Pose::Standing(_)) || !engine::picks_for(ctx, actor) {
        return false;
    }
    let now = RealTime::now(thread);
    match take(thread, Event::Pick(actor), now) {
        Action::Play(clip) => {
            if engine::pick_rest(ctx, actor, clip) {
                return true;
            }
            take(thread, Event::Failed(actor), now);
            engine::restore_hands(ctx, actor);
        }
        Action::Restore => engine::restore_hands(ctx, actor),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::lobby_idle::test_actor;
    use Pose::*;
    use State::*;

    #[test]
    fn only_a_ready_set_and_five_full_minutes_allow_the_descent() {
        let actor = test_actor(1);
        let start = RealTime::at(u32::MAX - 99);
        let at = |ms| RealTime::at((u32::MAX - 99).wrapping_add(ms));
        let waiting = Shown(actor, Standing(start));
        assert_eq!(step(Empty, Event::Frame(Some(actor)), start), (waiting, Action::None));
        assert_eq!(step(waiting, Event::Frame(Some(actor)), at(294_999)), (waiting, Action::None));
        assert_eq!(step(waiting, Event::Frame(Some(actor)), at(295_000)), (waiting, Action::Prepare(actor)));
        assert_eq!(step(waiting, Event::Ready(actor), at(299_999)), (waiting, Action::None));
        assert_eq!(step(waiting, Event::Frame(Some(actor)), at(300_000)), (waiting, Action::Prepare(actor)));
        let requested = Shown(actor, SitRequested);
        assert_eq!(step(waiting, Event::Ready(actor), at(300_000)), (requested, Action::Select(actor)));
        assert!(!SitRequested.hidden());
        assert_eq!(step(requested, Event::Pick(test_actor(2)), at(300_010)), (requested, Action::None));
        assert_eq!(step(requested, Event::Equipped, at(300_010)), (Shown(actor, Standing(at(300_010))), Action::None));
        let (down, action) = step(requested, Event::Pick(actor), at(300_010));
        assert_eq!(action, Action::Play(RestClip::Down));
        assert!(SittingDown.hidden());
        assert_eq!(step(down, Event::Failed(actor), at(300_011)), (Shown(actor, Standing(at(300_011))), Action::Restore));
    }

    #[test]
    fn the_new_players_initial_picks_both_rise_and_gear_changes_restart_the_clock() {
        let (old, new) = (test_actor(1), test_actor(2));
        let changed = RealTime::at(10_000);
        let (wake, _) = step(Shown(old, Squatting), Event::Equipped, changed);
        let (installed, _) = step(wake, Event::Installed(new), RealTime::at(10_040));
        let (up, action) = step(installed, Event::Pick(new), RealTime::at(10_041));
        assert_eq!(action, Action::Play(RestClip::Up));
        assert_eq!(step(up, Event::Pick(new), RealTime::at(10_060)), (up, Action::Play(RestClip::Up)));
        let again = RealTime::at(11_000);
        let (up, _) = step(up, Event::Equipped, again);
        let (standing, action) = step(up, Event::Pick(new), RealTime::at(12_041));
        assert_eq!((standing, action), (Shown(new, Standing(again)), Action::Restore));
        assert_eq!(step(standing, Event::Ready(new), RealTime::at(310_999)), (standing, Action::None));
        assert_eq!(step(standing, Event::Ready(new), RealTime::at(311_000)).1, Action::Select(new));
        assert_eq!(step(standing, Event::Equipped, RealTime::at(311_000)).0, Shown(new, Standing(RealTime::at(311_000))));
    }

    #[test]
    fn an_interrupted_descent_and_a_surviving_player_after_a_match_resume_standing() {
        let (actor, now) = (test_actor(1), RealTime::at(50));
        let (cancel, _) = step(Shown(actor, SittingDown), Event::Equipped, now);
        assert_eq!(step(cancel, Event::Pick(actor), now), (Shown(actor, Standing(now)), Action::Restore));
        let (away, _) = step(Shown(actor, Squatting), Event::Leave, now);
        assert_eq!(step(away, Event::Leave, now).0, away);
        assert_eq!(step(away, Event::Frame(Some(actor)), now), (cancel, Action::Select(actor)));
        assert_eq!(step(away, Event::Unload, now), (Empty, Action::None));
        let other = test_actor(2);
        assert_eq!(step(away, Event::Frame(Some(other)), now), (Shown(other, Standing(now)), Action::None));
        assert_eq!(step(Shown(actor, Squatting), Event::Frame(None), now), (Empty, Action::None));
    }
}
