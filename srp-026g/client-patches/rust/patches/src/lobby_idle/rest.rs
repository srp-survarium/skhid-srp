//! Only the account's displayed character can rest. The game signals the end
//! of each preview by picking another one. Switch out of the one-shot
//! transitions early, while the mixer can still fade over their last pose.
#![forbid(unsafe_code)]

use crate::vostok::clock::RealTime;
use crate::vostok::lobby_idle::{self as engine, Actor, Carry, RestClip};
use crate::vostok::log::Piece;
use crate::vostok::world::Player;
use crate::vostok::{Context, GameCell, Lock, Thread, renderer};

#[derive(Clone, Copy)]
enum Delay { Normal, Preview }

impl Delay {
    fn millis(self) -> u32 {
        match self {
            Self::Normal => 5 * 60 * 1000,
            Self::Preview => 10_000,
        }
    }
}

static DELAY: GameCell<Delay> = GameCell::new(Delay::Normal);

pub(super) fn start(thread: &Thread) {
    let mut room = [0; 8];
    let len = renderer::get_environment(thread, c"SKHID_LOBBY_REST_TEST", &mut room);
    let value = room.get(..len).unwrap_or(&[]);
    let delay = if value.eq_ignore_ascii_case(b"on") || value == b"1" { Delay::Preview } else { Delay::Normal };
    DELAY.set(thread, delay);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pose {
    Standing(RealTime),
    SitRequested,
    SittingDown(Carry),
    Squatting(Carry),
    // Measure the next five minutes from the change, including the rise.
    RiseRequested(RealTime, Carry),
    Rising { changed: RealTime, started: RealTime, carry: Carry },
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
    Playback(Actor, u32),
    Pick(Actor, Carry),
    Failed(Actor),
    Leave,
    Unload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    None,
    Prepare(Actor),
    Observe(Actor, RestClip, Carry),
    Select(Actor),
    Play(RestClip),
    Restore,
}

impl Pose {
    fn equipped(self, now: RealTime) -> Self {
        match self {
            Self::Standing(_) | Self::SitRequested => Self::Standing(now),
            Self::SittingDown(_) | Self::StandRequested(_) => Self::StandRequested(now),
            Self::Squatting(carry) | Self::RiseRequested(_, carry) => Self::RiseRequested(now, carry),
            Self::Rising { started, carry, .. } => Self::Rising { changed: now, started, carry },
        }
    }
}

fn step(state: State, event: Event, now: RealTime, delay: Delay) -> (State, Action) {
    use Pose::*;
    use State::*;
    match (state, event) {
        (_, Event::Unload | Event::Frame(None)) => (Empty, Action::None),
        (Shown(actor, pose), Event::Leave) => {
            let playing = !matches!(pose, Standing(_) | SitRequested);
            (Away(playing.then_some(actor)), Action::None)
        },
        (Shown(actor, pose), Event::Equipped) => (Shown(actor, pose.equipped(now)), Action::None),
        // A primary weapon can replace the whole player between the click
        // and the next tick. Start its rise on the new player as well.
        (Shown(_, Squatting(carry)), Event::Installed(actor)) => (Shown(actor, RiseRequested(now, carry)), Action::None),
        (Shown(_, RiseRequested(changed, carry) | Rising { changed, carry, .. }), Event::Installed(actor)) => {
            (Shown(actor, RiseRequested(changed, carry)), Action::None)
        }
        // Retarget already recorded the equipment change. A late player
        // query must not add its load time to those five minutes.
        (Shown(_, Standing(since) | StandRequested(since)), Event::Installed(actor)) => {
            (Shown(actor, Standing(since)), Action::None)
        }
        (_, Event::Installed(actor)) => (Shown(actor, Standing(now)), Action::None),
        (Away(Some(old)), Event::Frame(Some(actor))) if actor == old => {
            (Shown(actor, StandRequested(now)), Action::Select(actor))
        }
        (Shown(old, pose), Event::Frame(Some(actor))) if old == actor => {
            let action = match pose {
                Standing(since) if now.since(since) >= delay.millis() - 5000 => Action::Prepare(actor),
                SittingDown(carry) => Action::Observe(actor, RestClip::Down, carry),
                Rising { carry, .. } => Action::Observe(actor, RestClip::Up, carry),
                SitRequested | RiseRequested(..) | StandRequested(_) => Action::Select(actor),
                _ => Action::None,
            };
            (state, action)
        }
        (_, Event::Frame(Some(actor))) => (Shown(actor, Standing(now)), Action::None),
        (Shown(actor, Standing(since)), Event::Ready(who)) if who == actor && now.since(since) >= delay.millis() => {
            (Shown(actor, SitRequested), Action::Select(actor))
        }
        // These are frames of the 30 Hz clips in scripts/lobby-rest. The
        // motion ends 24 frames before the clip would loop. Use the actual
        // playing interval, even when the game clock pauses or slows down.
        (Shown(actor, pose), Event::Playback(who, frame)) if who == actor => {
            let end = match pose {
                SittingDown(Carry::Long | Carry::Heavy) => 100,
                Rising { carry: Carry::Long | Carry::Heavy, .. } => 101,
                SittingDown(_) | Rising { .. } => 60,
                _ => return (state, Action::None),
            };
            (state, if frame >= end { Action::Select(actor) } else { Action::None })
        }
        (Shown(actor, pose), Event::Pick(who, carry)) if who == actor => {
            let (next, action) = match pose {
                Standing(_) => return (state, Action::None),
                SitRequested => (SittingDown(carry), Action::Play(RestClip::Down)),
                SittingDown(_) | Squatting(_) => (Squatting(carry), Action::Play(RestClip::Hold)),
                RiseRequested(changed, _) => (Rising { changed, started: now, carry }, Action::Play(RestClip::Up)),
                // initialize and first tick can both pick on a newly installed
                // player. Keep the rise for both picks inside its initial blend.
                Rising { changed, started, .. } if now.since(started) < 300 => {
                    (Rising { changed, started, carry }, Action::Play(RestClip::Up))
                }
                Rising { changed, .. } | StandRequested(changed) => (Standing(changed), Action::Restore),
            };
            (Shown(actor, next), action)
        }
        (Shown(actor, _), Event::Failed(who)) if who == actor => (Shown(actor, Standing(now)), Action::Restore),
        _ => (state, Action::None),
    }
}

// The renderer reads the same actor and pose the preview selector set.
// Never call the engine or take the clip resource lock while holding this.
static REST: Lock<State> = Lock::new(State::Empty);

fn take(thread: &Thread, event: Event, now: RealTime) -> Action {
    let delay = DELAY.get(thread);
    REST.with(thread, |state| {
        let (next, action) = step(*state, event, now, delay);
        *state = next;
        action
    })
}

pub(crate) fn hidden(thread: &Thread, player: &Player<'_>) -> bool {
    use Pose::*;
    REST.with(thread, |state| matches!(*state, State::Shown(actor,
        SittingDown(Carry::Sidearm) | Squatting(Carry::Sidearm) |
        RiseRequested(_, Carry::Sidearm) | Rising { carry: Carry::Sidearm, .. }
    ) if actor.is_player(player)))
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
    if let Action::Observe(actor, clip, carry) = action
        && let Some(frame) = engine::rest_frame(ctx, actor, clip, carry)
    {
        action = take(thread, Event::Playback(actor, frame), now);
        if matches!(action, Action::Select(_)) {
            super::said(ctx, &[Piece::Text("lobby idle: blending out at frame "), Piece::Dec(frame)]);
        }
    }
    if let Action::Select(actor) = action {
        engine::select_again(ctx, actor);
    }
}

pub(super) enum Selector { Weapon, Empty }

pub(super) fn pick(ctx: &Context<'_>, selector: Selector) -> bool {
    let thread = ctx.thread();
    let State::Shown(actor, pose) = REST.with(thread, |state| *state) else { return false };
    if matches!(pose, Pose::Standing(_)) {
        return false;
    }
    let selection = match selector {
        Selector::Weapon => engine::weapon_pick(ctx, actor),
        Selector::Empty => engine::empty_pick(ctx, actor),
    };
    let Some(selection) = selection else { return false };
    let carry = selection.carry();
    let now = RealTime::now(thread);
    match take(thread, Event::Pick(actor, carry), now) {
        Action::Play(clip) => {
            if selection.play(clip) {
                if !matches!(pose, Pose::Squatting(_) | Pose::Rising { .. }) {
                    super::said(ctx, &[Piece::Text(match clip {
                        RestClip::Down => match carry {
                            Carry::Long | Carry::Heavy => "lobby idle: stowing before the squat",
                            Carry::Sidearm => "lobby idle: squatting with the sidearm hidden",
                            Carry::Empty => "lobby idle: squatting empty-handed",
                        },
                        RestClip::Hold => "lobby idle: resting in a squat",
                        RestClip::Up => "lobby idle: rising after a kit change",
                    })]);
                }
                return true;
            }
            take(thread, Event::Failed(actor), now);
        }
        Action::Restore => {
            // The outgoing draw and the next lobby idle agree on the
            // hands. Resetting them here would pull the pistol's free
            // hand across the torso for a frame.
            super::said(ctx, &[Piece::Text("lobby idle: standing with the equipped item")]);
        }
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

    fn step(state: State, event: Event, now: RealTime) -> (State, Action) {
        super::step(state, event, now, Delay::Normal)
    }

    #[test]
    fn ten_second_preview_stows_before_lowering_and_draws_after_rising() {
        let actor = test_actor(1);
        let at = RealTime::at;
        let standing = Shown(actor, Standing(at(0)));
        let preview = |event, ms| super::step(standing, event, at(ms), Delay::Preview);
        assert_eq!(preview(Event::Frame(Some(actor)), 4999), (standing, Action::None));
        assert_eq!(preview(Event::Frame(Some(actor)), 5000).1, Action::Prepare(actor));
        assert_eq!(preview(Event::Ready(actor), 9999), (standing, Action::None));
        let (ready, select) = preview(Event::Ready(actor), 10_000);
        assert_eq!(select, Action::Select(actor));
        let progress = |state, frame| step(state, Event::Playback(actor, frame), at(20_000));
        for (carry, enter, exit) in [(Carry::Long, 100, 101), (Carry::Heavy, 100, 101),
                                     (Carry::Sidearm, 60, 60), (Carry::Empty, 60, 60)] {
            let (down, _) = step(ready, Event::Pick(actor, carry), at(10_000));
            assert_eq!(down, Shown(actor, SittingDown(carry)));
            let up = Shown(actor, Rising { changed: at(0), started: at(1), carry });
            assert_eq!(progress(down, enter - 1), (down, Action::None));
            assert_eq!(progress(down, enter), (down, Action::Select(actor)));
            assert_eq!(progress(up, exit - 1), (up, Action::None));
            assert_eq!(progress(up, exit), (up, Action::Select(actor)));
            assert_eq!(step(up, Event::Pick(actor, carry), at(20_000)), (standing, Action::Restore));
        }
    }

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
        assert_eq!(step(requested, Event::Pick(test_actor(2), Carry::Long), at(300_010)), (requested, Action::None));
        assert_eq!(step(requested, Event::Equipped, at(300_010)), (Shown(actor, Standing(at(300_010))), Action::None));
        let (down, action) = step(requested, Event::Pick(actor, Carry::Long), at(300_010));
        assert_eq!(action, Action::Play(RestClip::Down));
        assert_eq!(step(down, Event::Failed(actor), at(300_011)), (Shown(actor, Standing(at(300_011))), Action::Restore));
    }

    #[test]
    fn the_new_players_initial_picks_both_rise_and_gear_changes_restart_the_clock() {
        let (old, new) = (test_actor(1), test_actor(2));
        let changed = RealTime::at(10_000);
        let (wake, _) = step(Shown(old, Squatting(Carry::Long)), Event::Equipped, changed);
        let (installed, _) = step(wake, Event::Installed(new), RealTime::at(10_040));
        let (up, action) = step(installed, Event::Pick(new, Carry::Sidearm), RealTime::at(10_041));
        assert_eq!(action, Action::Play(RestClip::Up));
        assert_eq!(step(up, Event::Pick(new, Carry::Sidearm), RealTime::at(10_060)), (up, Action::Play(RestClip::Up)));
        let again = RealTime::at(11_000);
        let (up, _) = step(up, Event::Equipped, again);
        let (standing, action) = step(up, Event::Pick(new, Carry::Sidearm), RealTime::at(12_041));
        assert_eq!((standing, action), (Shown(new, Standing(again)), Action::Restore));
        assert_eq!(step(standing, Event::Ready(new), RealTime::at(310_999)), (standing, Action::None));
        assert_eq!(step(standing, Event::Ready(new), RealTime::at(311_000)).1, Action::Select(new));
        let (reset, _) = step(standing, Event::Equipped, RealTime::at(311_000));
        assert_eq!(reset, Shown(new, Standing(RealTime::at(311_000))));
        assert_eq!(step(reset, Event::Installed(old), RealTime::at(312_000)).0, Shown(old, Standing(RealTime::at(311_000))));
    }

    #[test]
    fn an_interrupted_descent_and_a_surviving_player_after_a_match_resume_standing() {
        let (actor, now) = (test_actor(1), RealTime::at(50));
        let (cancel, _) = step(Shown(actor, SittingDown(Carry::Long)), Event::Equipped, now);
        assert_eq!(step(cancel, Event::Pick(actor, Carry::Long), now), (Shown(actor, Standing(now)), Action::Restore));
        let (away, _) = step(Shown(actor, Squatting(Carry::Long)), Event::Leave, now);
        assert_eq!(step(away, Event::Leave, now).0, away);
        assert_eq!(step(away, Event::Frame(Some(actor)), now), (cancel, Action::Select(actor)));
        assert_eq!(step(away, Event::Unload, now), (Empty, Action::None));
        let other = test_actor(2);
        assert_eq!(step(away, Event::Frame(Some(other)), now), (Shown(other, Standing(now)), Action::None));
        assert_eq!(step(Shown(actor, Squatting(Carry::Long)), Event::Frame(None), now), (Empty, Action::None));
    }
}
