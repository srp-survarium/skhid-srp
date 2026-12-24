//! [A1b] The walk-off at release: a drop link the grid flew as `mapdata::grid::gap::Takeoff::Release` (a shallow ledge under an
//! edge that a steady walk overshoots) is walked from its take-off along its way, crouched when the press says, and the walk key
//! is let go once the body's centre is the release's `at` m along the way. Then no move key until the body is down and still:
//! the client's stop blend carries it the rest of the way (exactness `mapflights` §2 A1b: crouched, released on the step before
//! the body leaves the top, 45 of 45 on the ledge; the grid's release flight, `drop_check::released_rest`).
//!
//! A let-go that ended stays [`WalkOff::Done`] while the body is on the same link's leg, so a body down short of the
//! landing's point is not let go again.
//!
//! One state ([`WalkOff`]) and one transition ([`step`]) from (state, the tick's [`Input`]) to the new state and its [`Effect`].
//!
//! A let-go may end over the landing: a gutter or a sill between the top and the ground caught the body. Many drops are made so, in two
//! steps, and the body walks on down. One that stays up is told as failed ([`Caught`]).

use mapdata::Vec3;
use mapdata::grid::drop_check::{ARRIVE_FLAT_M, ARRIVE_HEIGHT_M, RELEASE_SETTLE_S};

use super::kin::TICK_S;
use super::motor::Footing;
use super::path::{LetGo, WalkOffRelease};
#[cfg(test)]
use super::path::DropLine;
use crate::v026g::drive::key;

/// The keys a let-go body holds none of.
const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

/// A body under this ground speed, m/s, is still: the motor's own let-go after a flown landing (`motor/press.rs` `STILL_MS`).
const STILL_MS: f32 = 0.3;

/// Minimum forward progress along the drop line, m, before `LetGo::At` may release: prevents early key-cuts while
/// clearly behind the take-off (e.g. after a lip-guard slowdown on `at = 0.00 m` links).
const RELEASE_MIN_ALONG_M: f32 = -0.05;

/// Consecutive ticks standing still on the top edge during a `LetGo::At` release before aborting early (200 ms),
/// instead of holding zero move keys for the full [`RELEASE_SETTLE_S`] (2,050 ms).
const RELEASE_STILL_ON_TOP_TICKS: u8 = 4;

/// A body still a lip's height or more over a drop's landing this long after its let-go ended there does not get down, s. Where the bench's
/// drops are made in two steps the body is down by then nearly always (level_05: 48 of 54), where they are not nearly never (level_04's
/// wall by team 1's spawn: 1 of 47).
const CAUGHT_S: f32 = 4.0;

/// Where the motor is in a walk-off at release.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum WalkOff {
    /// No release link under way.
    #[default]
    Idle,
    /// On the link's leg past its take-off, short of the release: the route's walk, crouched when the press says.
    Approach { link: WalkOffRelease },
    /// The walk key let go at motor tick `since`, the body's feet `from` then, `along` m past the take-off and stepping `step`
    /// m a tick, until it is down and still (`still_on_top` counts consecutive still ticks on the top edge for `LetGo::At`).
    LetGo { link: WalkOffRelease, since: u32, from: Vec3, along: f32, step: f32, still_on_top: u8 },
    /// The let-go of `link` ended (landed, overshot or timed out): the route's walk, and no new release of the same link while
    /// the body is still on its leg (a body down short of the landing's point is still on it).
    Done { link: WalkOffRelease },
}

/// One tick's facts for [`step`].
#[derive(Clone, Copy, Debug)]
pub(super) struct Input {
    /// The release link whose leg the body is on and how far along the leg, m (`Route::walk_off_at`).
    pub(super) on_leg: Option<(WalkOffRelease, f32)>,
    /// [F2] The body stands on the ground (not in a jump or a fall).
    pub(super) standing: bool,
    pub(super) feet: Vec3,
    pub(super) footing: Footing,
    /// Ground speed, m/s.
    pub(super) speed: f32,
    /// Planar velocity (x, z), m/s.
    pub(super) velocity: [f32; 2],
    /// The motor's tick.
    pub(super) clock: u32,
}

/// How a let-go ended, for the log.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// Down and still on the link's landing (the grid's arrival: [`ARRIVE_FLAT_M`] across, [`ARRIVE_HEIGHT_M`] in height).
    Landed(Vec3),
    /// Down and still somewhere else.
    Overshot(Vec3),
    /// Not down and still within [`RELEASE_SETTLE_S`]: the route's walk takes over.
    TimedOut(Vec3),
}

/// A let-go that ended, for its log line: where it began (the body `along` m past the take-off, its feet `from`), how long it
/// took, and how it ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ended {
    link: WalkOffRelease,
    from: Vec3,
    along: f32,
    /// The body's step at the let-go, m (its speed x [`TICK_S`]): its last full step ends about `along + step`.
    step: f32,
    after_ms: u32,
    end: End,
}

/// A body that something caught over the landing of the drop `link`, since motor tick `since`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Caught {
    link: WalkOffRelease,
    since: u32,
}

impl Caught {
    /// The body as a let-go that `ended` leaves it, `before` it caught already: caught again over the same landing, it is so since then.
    fn by(ended: Ended, before: Option<Self>, clock: u32) -> Option<Self> {
        let caught = matches!(ended.end, End::Overshot(feet) if over(feet, ended.link));
        let since = before.filter(|before| before.link == ended.link).map_or(clock, |before| before.since);
        caught.then_some(Self { link: ended.link, since })
    }

    /// A tick of a body that may be caught, with the let-go it `ended`: whether it still is, and the drop it failed by staying up for
    /// [`CAUGHT_S`].
    pub(super) fn step(caught: Option<Self>, ended: Option<Ended>, input: &Input) -> (Option<Self>, Option<WalkOffRelease>) {
        let caught = ended.map_or(caught, |ended| Self::by(ended, caught, input.clock));
        match caught {
            Some(Self { link, .. }) if !over(input.feet, link) => (None, None),
            Some(Self { link, since }) if input.standing && input.clock.wrapping_sub(since) as f32 * TICK_S >= CAUGHT_S => (None, Some(link)),
            _ => (caught, None),
        }
    }
}

/// Whether `feet` are a lip's height or more over the landing of `link`: a body there has the drop, or the rest of it, still to go.
fn over(feet: Vec3, link: WalkOffRelease) -> bool {
    feet.y - link.landing.y >= mapdata::grid::LIP_DROP_M
}

/// What a tick of [`step`] does to the keys, and the let-go it ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Effect {
    /// Hold the crouch key.
    crouch: bool,
    /// Let every move key go.
    let_go: bool,
    pub(super) ended: Option<Ended>,
}

impl Effect {
    const ROUTE: Self = Self { crouch: false, let_go: false, ended: None };

    /// The route's `keys` with this tick's.
    pub(super) fn keys(self, keys: u32) -> u32 {
        let keys = if self.let_go { keys & !MOVE } else { keys };
        if self.crouch { keys | key::CROUCH } else { keys }
    }
}

/// [A1b] Whether the input this tick should let go: the client's step ending at the input's own stamp still moves with the
/// keys held before (a step ending at t answers the input stamped t - 50, `kin.rs` `StepInput::Previous`, PROVEN), and the
/// body the bot decides on is the one after the step ending a tick before (`PlaceView::known_at`). So a let-go sent with the
/// body `along` m past the take-off is followed by one more full step, to about `along + step`; the release `at` is the end of
/// the last held step the flight took (`drop_check::release_point`). Let go at the first tick at which waiting one more would
/// put that last full step past `at`: `along + 2 step > at` (its last full step then ends in (at - step, at], or at once when
/// the body is past that already). The exe review of #1959 (0x2DA9A0 / 0x2DAA60 order).
fn lets_go(along: f32, step: f32, at: f32) -> bool {
    along + 2.0 * step > at
}

/// [F2/F3] Whether the let-go of `link` is due this tick, returning the step distance (m) used to trigger it:
/// - a release's (`LetGo::At`) only when moving forward along the drop's line (`v_along > STILL_MS`) and not clearly behind
///   its take-off (`along >= RELEASE_MIN_ALONG_M`), using the projected forward step `v_along * TICK_S` in [`lets_go`];
/// - a walked-off drop's (`LetGo::Standing`) on the first step the body stands past the take-off (`along >= 0.0`) at or under
///   the height it has left the take-off by (`drop_check::left_take_off`, as `drop_check::walk_off_rest` flies it).
fn lets_go_now(link: WalkOffRelease, along: f32, input: Input) -> Option<f32> {
    match link.let_go {
        LetGo::At(at) => {
            let [wx, wz] = link.line.way(link.take_off, link.landing).unwrap_or([0.0, 0.0]);
            let v_along = input.velocity[0] * wx + input.velocity[1] * wz;
            if v_along <= STILL_MS || along < RELEASE_MIN_ALONG_M {
                return None;
            }
            let step_along = v_along * TICK_S;
            lets_go(along, step_along, at).then_some(step_along)
        }
        LetGo::Standing => (input.standing
            && along >= 0.0
            && input.feet.y <= mapdata::grid::drop_check::left_take_off(link.take_off.y, link.landing.y))
        .then_some(input.speed * TICK_S),
    }
}

/// The transition: total over the states and the tick's facts.
pub(super) fn step(state: WalkOff, input: Input) -> (WalkOff, Effect) {
    let held = |link: WalkOffRelease| Effect { crouch: link.crouched, ..Effect::ROUTE };
    let let_go = |link: WalkOffRelease| Effect { crouch: link.crouched, let_go: true, ended: None };
    let begin = |link: WalkOffRelease, along: f32, step_m: f32| {
        (WalkOff::LetGo { link, since: input.clock, from: input.feet, along, step: step_m, still_on_top: 0 }, let_go(link))
    };
    match state {
        WalkOff::Idle | WalkOff::Approach { .. } => match input.on_leg {
            Some((link, along)) => match lets_go_now(link, along, input) {
                Some(step_m) => begin(link, along, step_m),
                None => (WalkOff::Approach { link }, held(link)),
            },
            None => (WalkOff::Idle, Effect::ROUTE),
        },
        WalkOff::Done { link } => match input.on_leg {
            Some((on, _)) if on == link => (state, Effect::ROUTE),
            // Off its leg: a release ahead (another link's) starts as from Idle.
            _ => step(WalkOff::Idle, input),
        },
        WalkOff::LetGo { link, since, from, along, step, still_on_top } => {
            // A walked-off drop lets go once down already: still is enough; a release lets go on the top and must actually
            // descend meaningfully toward `link.landing.y` (at least `max(ARRIVE_HEIGHT_M, 0.45 * drop_h)`) so gentle
            // upper-slope dips while still above the edge do not finish as `End::Overshot` on the top ledge.
            let lower = match link.let_go {
                LetGo::At(_) => {
                    let drop_h = (from.y - link.landing.y).max(0.0);
                    input.feet.y < from.y - ARRIVE_HEIGHT_M.max(drop_h * 0.45)
                }
                LetGo::Standing => true,
            };
            let still_ground = input.footing == Footing::Ground && input.speed < STILL_MS;
            let down = still_ground && lower;
            let still_on_top = if matches!(link.let_go, LetGo::At(_)) && still_ground && !lower {
                still_on_top.saturating_add(1)
            } else {
                0
            };
            let end = if down {
                let on_landing =
                    input.feet.distance_xz(link.landing) <= ARRIVE_FLAT_M && (input.feet.y - link.landing.y).abs() <= ARRIVE_HEIGHT_M;
                Some(if on_landing { End::Landed(input.feet) } else { End::Overshot(input.feet) })
            } else if still_on_top >= RELEASE_STILL_ON_TOP_TICKS
                || input.clock.wrapping_sub(since) as f32 * TICK_S > RELEASE_SETTLE_S
            {
                Some(End::TimedOut(input.feet))
            } else {
                None
            };
            match end {
                Some(end) => {
                    let after_ms = (input.clock.wrapping_sub(since) as f32 * TICK_S * 1000.0).round() as u32;
                    (WalkOff::Done { link }, Effect { ended: Some(Ended { link, from, along, step, after_ms, end }), ..Effect::ROUTE })
                }
                None => (WalkOff::LetGo { link, since, from, along, step, still_on_top }, let_go(link)),
            }
        }
    }
}

/// The log line of an ended let-go, its start, its end and its time in one (two lines of a kind within `nav_log::EVERY_MS`
/// would hold the second back): `nav: release walk-off from (..) to (..) at +X.XX m crouched|standing: let go at +Y.YY m (..),
/// step S.SSS m, last full step to +Z.ZZ m (D.DD from the release), after N ms landed|overshot|timed out (..)`. A let-go of the same link again shows as another line (or its held count).
pub(super) fn line(ended: Ended) -> String {
    let Ended { link, from, along, step, after_ms, end } = ended;
    let p = |v: Vec3| format!("({:.2} {:.2} {:.2})", v.x, v.y, v.z);
    let (word, feet) = match end {
        End::Landed(feet) => ("landed", feet),
        End::Overshot(feet) => ("overshot", feet),
        End::TimedOut(feet) => ("timed out", feet),
    };
    match link.let_go {
        LetGo::At(at) => format!(
            "{}release walk-off from {} to {} at +{:.2} m {}: let go at +{along:.2} m {}, step {step:.3} m, last full step to +{:.2} ({:+.2} from the release), after {after_ms} ms {word} {}",
            super::nav_log::PREFIX,
            p(link.take_off),
            p(link.landing),
            at,
            if link.crouched { "crouched" } else { "standing" },
            p(from),
            along + step,
            along + step - at,
            p(feet)
        ),
        LetGo::Standing => format!(
            "{}drop walk-off from {} to {}: let go standing {:.2} m under the take-off {}, +{along:.2} m along, step {step:.3} m, after {after_ms} ms {word} {}",
            super::nav_log::PREFIX,
            p(link.take_off),
            p(link.landing),
            link.take_off.y - from.y,
            p(from),
            p(feet)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> WalkOffRelease {
        WalkOffRelease { take_off: Vec3::new(0.0, 2.0, 0.0), landing: Vec3::new(0.5, 1.0, 0.0), let_go: LetGo::At(0.3), crouched: true, line: DropLine::ToLanding }
    }

    fn input(on_leg: Option<f32>, feet: Vec3, footing: Footing, speed: f32, clock: u32) -> Input {
        Input {
            on_leg: on_leg.map(|along| (link(), along)),
            standing: footing == Footing::Ground,
            feet,
            footing,
            speed,
            velocity: [speed, 0.0],
            clock,
        }
    }

    /// Crouched on the leg, let go at the release, no move key until down and still on the landing.
    #[test]
    fn a_release_lets_go_at_its_point_and_ends_on_the_landing() {
        let top = Vec3::new(0.1, 2.0, 0.0);
        // 2.5 m/s: a 0.125 m step. At +0.0 waiting a tick still ends the last full step at +0.25 <= 0.3: held.
        let (s, e) = step(WalkOff::Idle, input(Some(0.0), top, Footing::Ground, 2.5, 1));
        assert!(matches!(s, WalkOff::Approach { .. }) && e.crouch && !e.let_go);
        // At +0.125 waiting would end it at +0.375: let go now, its last full step ends at +0.25, within (0.175, 0.3].
        let (s, e) = step(s, input(Some(0.125), top, Footing::Ground, 2.5, 2));
        assert!(matches!(s, WalkOff::LetGo { .. }) && e.let_go);
        assert_eq!(e.keys(key::FORWARD | key::SPRINT), key::CROUCH);
        let (s, e) = step(s, input(None, Vec3::new(0.5, 1.5, 0.0), Footing::Air, 1.0, 3));
        assert!(matches!(s, WalkOff::LetGo { .. }) && e.let_go);
        let (s, e) = step(s, input(None, Vec3::new(0.5, 1.0, 0.0), Footing::Ground, 0.1, 4));
        assert_eq!(s, WalkOff::Done { link: link() });
        assert!(matches!(e.ended, Some(Ended { end: End::Landed(_), .. })));
    }

    /// A let-go of [`link`] that ended with the body standing at `feet`.
    fn ended(end: fn(Vec3) -> End, feet: Vec3) -> Ended {
        Ended { link: link(), from: Vec3::new(0.2, 2.0, 0.0), along: 0.2, step: 0.1, after_ms: 200, end: end(feet) }
    }

    /// The first tick at which a body caught at tick 100 has failed its drop.
    const FAILS_AT: u32 = 100 + (CAUGHT_S / TICK_S) as u32;

    /// Caught over the landing at tick 100 and still over it, the body has failed the drop [`CAUGHT_S`] later, told once; not while it is in
    /// the air.
    #[test]
    fn a_body_that_stays_over_a_drops_landing_fails_it() {
        let (gutter, sill) = (Vec3::new(0.3, 2.0, 0.0), Vec3::new(0.9, 2.2, 0.0));
        let (caught, failed) = Caught::step(None, Some(ended(End::Overshot, gutter)), &input(None, gutter, Footing::Ground, 0.0, 100));
        assert!(caught.is_some() && failed.is_none());
        let at = |clock: u32, footing: Footing| Caught::step(caught, None, &input(None, sill, footing, 1.0, clock));
        assert_eq!(at(FAILS_AT - 1, Footing::Ground), (caught, None), "not yet, wherever up there it walks");
        assert_eq!(at(FAILS_AT, Footing::Air), (caught, None));
        assert_eq!(at(FAILS_AT, Footing::Ground), (None, Some(link())));
    }

    /// Caught again over the same landing, it has been so since the first time.
    #[test]
    fn a_second_try_does_not_start_the_time_anew() {
        let gutter = Vec3::new(0.3, 2.0, 0.0);
        let again = |before: Option<Caught>, clock: u32| {
            Caught::step(before, Some(ended(End::Overshot, gutter)), &input(None, gutter, Footing::Ground, 0.0, clock))
        };
        let (first, _) = again(None, 100);
        let (second, failed) = again(first, FAILS_AT - 1);
        assert_eq!((second, failed), (first, None));
        assert_eq!(again(second, FAILS_AT).1, Some(link()));
    }

    /// A body that gets down has passed the drop: at once, on the landing or beside it, or in two steps from where it was caught.
    #[test]
    fn a_body_that_gets_down_has_passed_the_drop() {
        let (gutter, beside) = (Vec3::new(0.3, 2.0, 0.0), Vec3::new(3.0, 1.2, 0.0));
        for end in [ended(End::Landed, link().landing), ended(End::Overshot, beside)] {
            assert_eq!(Caught::step(None, Some(end), &input(None, beside, Footing::Ground, 0.0, 100)), (None, None), "{end:?}");
        }
        let (caught, _) = Caught::step(None, Some(ended(End::Overshot, gutter)), &input(None, gutter, Footing::Ground, 0.0, 100));
        assert_eq!(Caught::step(caught, None, &input(None, beside, Footing::Air, 2.0, 120)), (None, None), "on its way down");
    }

    /// Down on the landing with the route's progress still on the link's leg past `at`: no new let-go, the route's keys come
    /// back; off the leg, the machine is idle again.
    #[test]
    fn a_body_down_on_its_leg_is_not_let_go_again() {
        let down = Vec3::new(0.45, 1.0, 0.0);
        let (s, e) = step(WalkOff::Done { link: link() }, input(Some(0.45), down, Footing::Ground, 0.0, 10));
        assert_eq!(s, WalkOff::Done { link: link() });
        assert_eq!(e, Effect::ROUTE);
        assert_eq!(e.keys(key::FORWARD), key::FORWARD);
        let (s, _) = step(s, input(None, down, Footing::Ground, 0.0, 11));
        assert_eq!(s, WalkOff::Idle);
    }

    /// [F2/F3] A walked-off drop (1.0 m) keeps the route's keys over the edge and through the fall, lets go on the first step the
    /// body stands 0.4 m or more under the take-off (half the drop is 0.5), and ends when it is still.
    #[test]
    fn a_walked_off_drop_lets_go_on_its_first_standing_step_below_the_take_off() {
        let drop = WalkOffRelease { take_off: Vec3::new(0.0, 2.0, 0.0), landing: Vec3::new(1.0, 1.0, 0.0), let_go: LetGo::Standing, crouched: false, line: DropLine::ToLanding };
        let at = |feet: Vec3, footing: Footing, speed: f32, clock: u32| Input {
            on_leg: Some((drop, feet.x)),
            standing: footing == Footing::Ground,
            feet,
            footing,
            speed,
            velocity: [speed, 0.0],
            clock,
        };
        let (s, e) = step(WalkOff::Idle, at(Vec3::new(0.2, 2.0, 0.0), Footing::Ground, 3.5, 1));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "on the top: walked");
        let (s, e) = step(s, at(Vec3::new(0.5, 1.5, 0.0), Footing::Air, 3.5, 2));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "in the fall: held");
        let (s, e) = step(s, at(Vec3::new(0.6, 1.7, 0.0), Footing::Ground, 3.5, 3));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "standing only 0.3 m under: held");
        let (s, e) = step(s, at(Vec3::new(0.9, 1.0, 0.0), Footing::Ground, 3.4, 4));
        assert!(matches!(s, WalkOff::LetGo { .. }) && e.let_go, "standing 1.0 m under: let go");
        assert_eq!(e.keys(key::FORWARD | key::SPRINT), 0);
        let (s, e) = step(s, at(Vec3::new(1.0, 1.0, 0.0), Footing::Ground, 0.1, 9));
        assert_eq!(s, WalkOff::Done { link: drop });
        assert!(matches!(e.ended, Some(Ended { end: End::Landed(_), .. })), "{e:?}");
        assert!(line(e.ended.unwrap()).contains("drop walk-off"));
    }

    /// A body still on the top aborts early (~200 ms) instead of freezing for the full settle time,
    /// while a body still coasting or airborne waits normally until `RELEASE_SETTLE_S`.
    #[test]
    fn a_body_left_on_the_top_times_out() {
        let top = Vec3::new(0.3, 2.0, 0.0);
        // Enters LetGo while moving forward over the release point.
        let (mut s, e) = step(WalkOff::Idle, input(Some(0.35), top, Footing::Ground, 2.0, 0));
        assert!(matches!(s, WalkOff::LetGo { .. }) && e.let_go);
        // Stops still on top: aborts after RELEASE_STILL_ON_TOP_TICKS (4 ticks = 200 ms), well before 2,050 ms.
        for t in 1..=RELEASE_STILL_ON_TOP_TICKS as u32 {
            let (next, e) = step(s, input(None, top, Footing::Ground, 0.0, t));
            s = next;
            if t < RELEASE_STILL_ON_TOP_TICKS as u32 {
                assert!(e.ended.is_none(), "must not abort before {RELEASE_STILL_ON_TOP_TICKS} still ticks (t={t})");
            } else {
                let ended = e.ended.expect("must abort early when still on top");
                assert!(matches!(ended.end, End::TimedOut(_)));
                assert_eq!(ended.after_ms, 200);
            }
        }
        // Coasting during stop blend or airborne must NOT abort early.
        let (mut s, _) = step(WalkOff::Idle, input(Some(0.35), top, Footing::Ground, 2.0, 0));
        for t in 1..=10 {
            let (footing, speed) = if t <= 5 { (Footing::Ground, 1.0) } else { (Footing::Air, 0.0) };
            let (next, e) = step(s, input(None, top, footing, speed, t));
            s = next;
            assert!(e.ended.is_none(), "coasting/airborne must not abort early at t={t}");
        }
        // Falls back to RELEASE_SETTLE_S if stuck airborne forever.
        let ticks = (RELEASE_SETTLE_S / TICK_S).ceil() as u32 + 1;
        let mut timed_out = false;
        for t in 11..=ticks {
            let (next, e) = step(s, input(None, top, Footing::Air, 0.0, t));
            s = next;
            if let Some(ended) = e.ended {
                assert!(matches!(ended.end, End::TimedOut(_)));
                timed_out = true;
                break;
            }
        }
        assert!(timed_out, "airborne body must still time out at RELEASE_SETTLE_S");
    }

    /// `LetGo::At` uses projected forward speed along the drop line and never triggers while reversing,
    /// moving sideways, stopped, or clearly behind the take-off (`along < -0.05`).
    #[test]
    fn release_requires_forward_velocity_and_not_behind_take_off() {
        let zero_at = WalkOffRelease {
            take_off: Vec3::new(0.0, 2.0, 0.0),
            landing: Vec3::new(0.5, 1.0, 0.0),
            let_go: LetGo::At(0.0),
            crouched: true,
            line: DropLine::ToLanding,
        };
        let top = Vec3::new(0.0, 2.0, 0.0);
        let mk = |along: f32, velocity: [f32; 2]| Input {
            on_leg: Some((zero_at, along)),
            standing: true,
            feet: top,
            footing: Footing::Ground,
            speed: velocity[0].hypot(velocity[1]),
            velocity,
            clock: 1,
        };
        // Reversing (lip-guard BACK swap) must NOT trigger LetGo::At.
        let (s, e) = step(WalkOff::Idle, mk(0.05, [-2.5, 0.0]));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "reversing must stay in Approach");
        // Pure sideways speed must NOT trigger LetGo::At.
        let (s, e) = step(WalkOff::Idle, mk(0.05, [0.0, 2.5]));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "sideways motion must stay in Approach");
        // Stopped on top must NOT trigger LetGo::At.
        let (s, e) = step(WalkOff::Idle, mk(0.05, [0.0, 0.0]));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "stopped body must stay in Approach");
        // Behind take-off (`along < -0.05`) must NOT trigger even with forward velocity.
        let (s, e) = step(WalkOff::Idle, mk(-0.10, [2.5, 0.0]));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "behind take-off must stay in Approach");
        // Forward velocity projected along drop triggers using `v_along * TICK_S`, not scalar speed.
        // For `link()` (`at = 0.30`), at `along = 0.10`, scalar speed 3.0 m/s with only 1.0 m/s forward:
        // `0.10 + 2 * (1.0 * 0.05) = 0.20 <= 0.30` -> held (scalar 3.0 would have given 0.40 > 0.30!).
        let angled = Input {
            on_leg: Some((link(), 0.10)),
            standing: true,
            feet: top,
            footing: Footing::Ground,
            speed: 3.0,
            velocity: [1.0, 2.828],
            clock: 2,
        };
        let (s, e) = step(WalkOff::Idle, angled);
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "projected forward step must govern release");
        // Once `along = 0.21` with `v_along = 1.0`: `0.21 + 2 * 0.05 = 0.31 > 0.30` -> releases with projected step 0.05.
        let (s, e) = step(s, Input { on_leg: Some((link(), 0.21)), ..angled });
        assert!(
            matches!(s, WalkOff::LetGo { step, .. } if (step - 0.05).abs() < 1e-4) && e.let_go,
            "expected LetGo with projected step 0.05, got {s:?}"
        );
    }

    /// `LetGo::Standing` must not trigger while approaching uphill behind the take-off (`along < 0.0`),
    /// and must trigger once `along >= 0.0` and under `left_take_off`.
    #[test]
    fn standing_walk_off_ignores_uphill_approach_behind_take_off() {
        let drop = WalkOffRelease {
            take_off: Vec3::new(0.0, 2.0, 0.0),
            landing: Vec3::new(1.0, 0.0, 0.0),
            let_go: LetGo::Standing,
            crouched: false,
            line: DropLine::ToLanding,
        };
        let mk = |along: f32, y: f32, clock: u32| Input {
            on_leg: Some((drop, along)),
            standing: true,
            feet: Vec3::new(along, y, 0.0),
            footing: Footing::Ground,
            speed: 3.0,
            velocity: [3.0, 0.0],
            clock,
        };
        // Approaching uphill behind take-off (`along = -0.8`, `y = 1.0 <= left_take_off(2.0, 0.0)`): must NOT let go!
        let (s, e) = step(WalkOff::Idle, mk(-0.8, 1.0, 1));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "uphill behind take-off must stay in Approach");
        // Still behind at `along = -0.05`: must NOT let go.
        let (s, e) = step(s, mk(-0.05, 1.2, 2));
        assert!(matches!(s, WalkOff::Approach { .. }) && !e.let_go, "slightly behind take-off must stay in Approach");
        // Past take-off (`along = 0.05 >= 0.0`) and under `left_take_off`: triggers LetGo!
        let (s, e) = step(s, mk(0.05, 1.0, 3));
        assert!(matches!(s, WalkOff::LetGo { .. }) && e.let_go, "past take-off below left_take_off must let go");
    }

    /// A gentle upper-slope dip (e.g. `0.34 m` down on a `3.72 m` release drop) must not prematurely end `LetGo::At` as
    /// `Overshot` while still near the top ledge; it times out if stuck on top, and ends `Landed` once down at the landing.
    #[test]
    fn release_upper_slope_dip_does_not_falsely_overshoot() {
        let drop = WalkOffRelease {
            take_off: Vec3::new(-48.49, 24.63, -2.79),
            landing: Vec3::new(-48.79, 20.91, -3.38),
            let_go: LetGo::At(0.0),
            crouched: false,
            line: DropLine::ToLanding,
        };
        let mk = |along: Option<f32>, feet: Vec3, speed: f32, clock: u32| Input {
            on_leg: along.map(|a| (drop, a)),
            standing: true,
            feet,
            footing: Footing::Ground,
            speed,
            velocity: [-speed, 0.0],
            clock,
        };
        let top = drop.take_off;
        let (mut s, e) = step(WalkOff::Idle, mk(Some(0.01), top, 2.0, 0));
        assert!(matches!(s, WalkOff::LetGo { .. }) && e.let_go);

        // Stand `0.34 m` lower on the upper slope (still `3.38 m` above landing): counts as `still_on_top`, not `Overshot`!
        let upper_dip = Vec3::new(-48.60, 24.29, -3.00);
        for t in 1..=RELEASE_STILL_ON_TOP_TICKS as u32 {
            let (next, ev) = step(s, mk(None, upper_dip, 0.0, t));
            s = next;
            if t < RELEASE_STILL_ON_TOP_TICKS as u32 {
                assert!(ev.ended.is_none());
            } else {
                let ended = ev.ended.expect("still_on_top times out cleanly");
                assert!(matches!(ended.end, End::TimedOut(_)), "must not falsely report Overshot: {ended:?}");
            }
        }

        // Falling past the upper dip all the way down to `link.landing` still finishes `Landed`.
        let (s2, _) = step(WalkOff::Idle, mk(Some(0.01), top, 2.0, 0));
        let (s2, ev_dip) = step(s2, mk(None, upper_dip, 0.0, 1));
        assert!(ev_dip.ended.is_none());
        let (s2, ev_land) = step(s2, mk(None, drop.landing, 0.05, 5));
        assert_eq!(s2, WalkOff::Done { link: drop });
        assert!(matches!(ev_land.ended, Some(Ended { end: End::Landed(_), .. })));
    }
}
