//! The take of a battery (`State::Take`): the first press on the move, then the stands one after another, each with its
//! presses and its wait for a world that judges them; and what a take that failed leaves for the next one, the bot's own
//! (`FailedStand`) and its team's (`TeamTakes`).

use super::super::{Ctx, Intent, Look, Pace, Step, TakeThreat, TargetRef, ThreatBy, Vec3};
#[cfg(test)]
use super::crossing::routed_asks;
use super::crossing::crossing_leaves_give_up;
use super::stand::{
    AT_STAND_M, AT_STAND_UP_M, BATTERY_AIM_M, RING_USE_M, SETTLE_MS, STRAIGHT_M, SUNK_MIN_M, TAKE_PITCH_MAX_RAD, TakeStand,
    USE_NEAR_M, UseFrom, approach, look_turn_s, meet_aim, next_stand, settled, straight_if_clear, sunk_aim, sunk_take,
    take_approach_within, take_pitch_limits, to_stand, use_from, view_ray_meets,
};
use super::{FirstPress, State, n, take_counts};
use crate::v026g::bots::tactics::CROSS_MPS;
use crate::v026g::drive::key;

/// The way it came: where it last stood at least this far off the
/// battery, metres; a step back out of a nook goes that way...
pub(super) const FROM_M: f32 = 0.8;
/// ... until this far off the battery, metres, or for at most this, ms.
const BACKED_M: f32 = 0.6;
const BACKING_MS: u32 = 2_000;
/// A stand failed is kept this long, ms.
pub(super) const FAILED_KEEP_MS: u32 = 90_000;

/// A use (a take, a put-in) is judged by a world of this long after it, ms,
/// before it counts as failed or the next is pressed: the world showing
/// it comes a second or two after the press (a world a second, behind the
/// clock), and the bench's put-ins "failed" at the second press while the
/// first had put the battery in, to be taken again and end "put it in" a
/// second later (291 of 442 put-in plays, 8 seeds; GUESS: a press is in
/// the next server frame).
const USE_SEEN_MS: u32 = 300;
/// ... unless no such world came for this long (the worlds stopped), ms.
const USE_SEEN_WAIT_MS: u32 = 3_000;

/// Whether a use pressed at `pressed` (0: none yet), whose effect shows
/// `lasts` ms after the press, has been judged by a world
/// ([`USE_SEEN_MS`] after that).
pub(super) fn use_seen(cx: &Ctx, pressed: u32, lasts: u32) -> bool {
    pressed == 0
        || cx.view.world_time >= pressed + lasts + USE_SEEN_MS
        || cx.now >= pressed + lasts + USE_SEEN_WAIT_MS
}
/// Each use at a stand aims at the next of these heights over the
/// battery's position (as the eye's height is a GUESS, `view`).
const AIM_LIFTS_M: [f32; 2] = [BATTERY_AIM_M, 0.0];

/// A stand a take of a battery gave up at (its uses spent, the battery
/// still lying there): the bot keeps it for a while, so its next take of
/// that battery stands elsewhere (in the owner's match of 2026-10-16 a
/// bot took the same play and stand 9 times).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FailedStand {
    pub(super) battery: usize,
    /// Where the battery lay.
    pub(super) at: Vec3,
    pub(super) feet: Vec3,
    pub(super) crouch: bool,
    pub(crate) until: u32,
    /// Why it was given up, for the log.
    pub(crate) why: StandFail,
}

/// Why a take gave a stand up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StandFail {
    /// Its uses were spent and the battery lies there still. The last use's ray, for the log: from the eye to the battery's
    /// point aimed at (metres; the client's ray is 1.80 m), how far down (radians), and how far the view was off it (radians).
    NoTake { ray_m: f32, down: f32, off: f32 },
    /// [take.world_stand] The latest world put the body this far off the stand across and up (+) or down (-), metres: the
    /// body cannot hold the stand (A281: lifted onto a root beside a one-cell slot).
    WorldOff { across_m: f32, up_m: f32 },
    /// [take.press_on_meet] No press there in `SETTLE_MS`: its view ray never met the box and its view never settled on it (as
    /// [`Self::NoTake`], the view at the end). This bot's own view (a body forced to crouch by broken legs never settles): kept
    /// for it alone, never the team's ([`Self::shared`]).
    NoPress { ray_m: f32, down: f32, off: f32 },
}

impl StandFail {
    /// Whether the team keeps the stand too (`TeamTakes::stand_failed`): not for a stand left only for this bot's own view.
    pub(crate) fn shared(&self) -> bool {
        !matches!(self, Self::NoPress { .. })
    }
}

/// How a take of a battery failed, for the team's memory ([`TeamTakes`]): each is one failed play (A394).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TakeEnd {
    /// "could not take it" with an untried stand still round the battery (the play's stands were spent).
    StandsLeft,
    /// "could not take it" with no stand left ([`NO_STAND_LEFT`]).
    NoStandLeft,
    /// "no way to its goal": the bot's search found no way to the take's goal.
    NoWay,
    /// [A394] Any other failure of the play (its `Step::Failed` reason).
    Failed,
}

/// The failure a take ends with when no stand round the battery is left untried, team memory on ([`TeamTakes`]):
/// "could not take it" for every reader that matches its start.
pub(crate) const NO_STAND_LEFT: &str = "could not take it: no stand left";

/// The failure when this bot's own health/pools cannot bear a battery's zone crossing.
pub(super) const ZONE_HURTS_TOO_MUCH: &str = "its zone hurts too much";

/// Whether a `Collect` failure reason is specific to this bot's current health/pools
/// rather than a geometric or stand failure, so it must not poison [`TeamTakes`] for healthy teammates.
pub(crate) fn personal_failure(why: &str) -> bool {
    why == ZONE_HURTS_TOO_MUCH
}

/// A battery's failed takes the team remembers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TakeFails {
    battery: usize,
    /// Where it lay: a battery found elsewhere is a new take.
    at: Vec3,
    /// Plays that ended "could not take it" in a row.
    plays: u8,
    /// Set aside for the team until then.
    aside_until: Option<u32>,
}

/// [take.team_memory] What a team remembers of its takes (A281 (b), A282): the stands its bots gave up, and the batteries
/// whose takes failed. One per team (`TeamKnowledge::takes`), kept only with the switch on.
#[derive(Clone, Debug, Default)]
pub(crate) struct TeamTakes {
    stands: Vec<FailedStand>,
    batteries: Vec<TakeFails>,
}

impl TeamTakes {
    /// A stand a bot of the team gave up, kept `keep_ms` from `now`.
    pub(crate) fn stand_failed(&mut self, failed: FailedStand, now: u32, keep_ms: u32) {
        self.stands.retain(|f| f.until > now);
        self.stands.push(FailedStand {
            until: now + keep_ms,
            ..failed
        });
    }

    /// Whether a bot of the team gave up `stand` at battery `battery` lying at `at` lately.
    fn gave_up(&self, battery: usize, at: Vec3, stand: TakeStand, now: u32) -> bool {
        self.stands.iter().any(|f| {
            f.until > now
                && f.battery == battery
                && (f.at - at).length() < 0.5
                && TakeStand {
                    feet: f.feet,
                    crouch: f.crouch,
                }
                .same(stand.feet, stand.crouch)
        })
    }

    /// A take of `battery` lying at `at` failed (`end`): [A394] after `rule.aside_after` failed plays at that place, by any of the
    /// team's bots and whatever the failure, the battery is set aside for the team for `rule.aside_s`. Before, only plays that
    /// left no stand counted (one that found no way set it aside at once, and plays with stands left never did), so a battery
    /// no bot could reach by its stands was tried all match. Gives whether it was set aside now.
    pub(crate) fn play_ended(&mut self, battery: usize, at: Vec3, end: TakeEnd, now: u32, rule: &crate::v026g::bots::tuning::TeamMemory) -> bool {
        let aside_ms = (rule.aside_s.get() * 1000.0) as u32;
        let index = match self.batteries.iter().position(|b| b.battery == battery && (b.at - at).length() < 0.5) {
            Some(i) => i,
            None => {
                self.batteries.retain(|b| b.battery != battery);
                self.batteries.push(TakeFails {
                    battery,
                    at,
                    plays: 0,
                    aside_until: None,
                });
                self.batteries.len() - 1
            }
        };
        let fails = &mut self.batteries[index];
        fails.plays = fails.plays.saturating_add(1);
        let aside = fails.plays >= rule.aside_after;
        log::debug!(
            "team takes: battery {battery} at ({:.1}, {:.1}, {:.1}) failed play {} of {} ({end:?}) at {now} ms{}",
            at.x,
            at.y,
            at.z,
            fails.plays,
            rule.aside_after,
            if aside { ": set aside" } else { "" }
        );
        if aside {
            fails.aside_until = Some(now + aside_ms);
            fails.plays = 0;
        }
        aside
    }

    /// Whether battery `battery`, lying at `at`, is set aside for the team now.
    pub(crate) fn aside(&self, battery: usize, at: Vec3, now: u32) -> bool {
        self.batteries
            .iter()
            .any(|b| b.battery == battery && (b.at - at).length() < 0.5 && b.aside_until.is_some_and(|until| now < until))
    }
}

impl FailedStand {
    /// Its line in the log, with where the bot believed the battery lay
    /// (to hold against the worlds: a belief left behind by a battery
    /// that moved is aimed at and missed).
    pub(crate) fn note(&self) -> String {
        let stance = if self.crouch { "crouched" } else { "standing" };
        match self.why {
            StandFail::NoTake { ray_m, down, off } => format!(
                "took no battery {} from a stand {:.1} m off it ({}): its use's ray {:.2} m to it, {:.0} deg down, the view {:.1} deg off it; it was believed at ({:.2}, {:.2}, {:.2})",
                self.battery,
                self.feet.distance_xz(self.at),
                stance,
                ray_m,
                down.to_degrees(),
                off.to_degrees(),
                self.at.x,
                self.at.y,
                self.at.z,
            ),
            StandFail::WorldOff { across_m, up_m } => format!(
                "left a stand {:.1} m off battery {} ({}): the world had the body {:.2} m across and {:+.2} m up off it",
                self.feet.distance_xz(self.at),
                self.battery,
                stance,
                across_m,
                up_m,
            ),
            StandFail::NoPress { ray_m, down, off } => format!(
                "left a stand {:.1} m off battery {} ({}) with no press: its view ray met no box and its view did not settle in {} ms, the view {:.1} deg off it, its use's ray {:.2} m to it, {:.0} deg down (its own)",
                self.feet.distance_xz(self.at),
                self.battery,
                stance,
                SETTLE_MS,
                off.to_degrees(),
                ray_m,
                down.to_degrees(),
            ),
        }
    }
}

/// The take's threat ([`Ctx::take_threat`]) for a battery lying at `at`, with its own numbers: the enemies it knows of by
/// the battery only with `take.known_threats`.
pub(super) fn take_threat(cx: &Ctx, at: Vec3) -> Option<TakeThreat> {
    let num = |number| cx.num(number);
    cx.take_threat(
        Some(at),
        num(n::EXPOSED_M),
        (num(n::RELOAD_COVER_S) * 1000.0) as u32,
        num(n::COVER_M),
    )
}

/// [take.press_on_meet] The line of a take that ended carrying the battery: the drive's presses since the take last asked
/// for none (`UsePresses`), the first press's and the play's start's times; and the bench's counts.
pub(super) fn taken_line(cx: &Ctx, target: TargetRef) {
    let started = cx.bot.current.map_or(cx.now, |(_, _, since)| since);
    let presses = cx.bot.use_pressed;
    take_counts::count(take_counts::Count::Taken);
    take_counts::add(take_counts::Count::TakenPresses, u64::from(presses.map_or(0, |p| p.count)));
    take_counts::add(take_counts::Count::TakenMs, u64::from(cx.now.saturating_sub(started)));
    let pressed = match presses {
        Some(p) => format!("{} presses of the drive, the first {:.1} s before", p.count, f64::from(cx.now.saturating_sub(p.first)) / 1_000.0),
        None => "no press of the drive read".to_owned(),
    };
    let what = match target {
        TargetRef::Battery(battery) => format!("battery {battery}"),
        other => format!("{other:?}"),
    };
    let key = crate::v026g::bots::nav_log::key(("taken", cx.me.place, started));
    let line = format!(
        "take: {what} taken at {:.1} s after {pressed}, {:.1} s after the play began",
        f64::from(cx.now) / 1_000.0,
        f64::from(cx.now.saturating_sub(started)) / 1_000.0
    );
    // [S3] No `nav: ` on this line: the decision digest hashes it.
    cx.lines.push_as(crate::v026g::bots::nav_log::Kind::Take, Some(key), line, crate::v026g::bots::NoteKind::Decision);
}

/// The time the walk to `to` needs when it is a storey off the bot's floor
/// ([`Ctx::storey_walk_dist`], at [`CROSS_MPS`]), ms: a stand's clock
/// (`stand_walk_s`) runs from when the walk should be done, not from when
/// it starts (School's battery 3: two plays ended "could not take it" 28
/// and 34 m off, still climbing). 0 on one level.
pub(super) fn storey_walk_ms(cx: &Ctx, to: Vec3) -> u32 {
    cx.storey_walk_dist(to)
        .map_or(0, |walk| (walk / CROSS_MPS * 1000.0) as u32)
}

/// Where a body right over a battery lying at `at` steps back to: a metre
/// off it the way it came (`from`), else behind its back.
fn back_spot(cx: &Ctx, at: Vec3, from: Option<Vec3>) -> Vec3 {
    let (dx, dz) = match from {
        Some(from) if from.distance_xz(at) > 0.05 => (from.x - at.x, from.z - at.z),
        _ => {
            let [fx, fz] = crate::v026g::bots::kin::forward(cx.me.yaw);
            (-fx, -fz)
        }
    };
    let n = dx.hypot(dz).max(1e-3);
    Vec3::new(at.x + dx / n, cx.me.feet.y, at.z + dz / n)
}

/// A take: uses at the stand where it stopped; when they fail (or no use
/// reaches from there: the battery under a ledge, right under its feet),
/// at other stands round the battery, crouched and standing in turn, none
/// it gave up at lately (`BotFacts::failed_stands`); wedged right over
/// it with no line to walk off by, a step back the way it came.
pub(super) fn take(state: &mut State, target: TargetRef, cx: &Ctx) -> Step {
    let num = |number| cx.num(number);
    let every = (num(n::USE_EVERY_S) * 1000.0) as u32;
    let per_stand = num(n::TRIES) as u8;
    let stands = num(n::STANDS) as usize;
    let walk_ms = (num(n::STAND_WALK_S) * 1000.0) as u32;
    let State::Take {
        tries,
        last_use,
        stand,
        since,
        arrived,
        tried,
        from,
        backing,
        crossing,
        first,
        wait_since,
        ..
    } = state
    else {
        unreachable!("a take's state");
    };
    let crossing = *crossing;
    // Seen gone at last (it was taken since the team saw it), or taken.
    let TargetRef::Battery(battery) = target else {
        return Step::Failed("the battery is gone");
    };
    let Some(at) = cx.battery_lying(battery) else {
        return Step::Failed(if cx.tuning.cheats.batteries {
            "someone took it"
        } else {
            "the battery is gone"
        });
    };
    let me = cx.me.feet;
    // On a crossing, out once the way out would leave too little health
    // ([`Ctx::zone_give_up_left`]), at the current health (enemy fire counts):
    // the crossing a carrier walks out by from here (`Ctx::way_out`), else
    // the line back to its edge. The motor walks it out of the zone once
    // the play ends (no `Intent::zone_ok`).
    if let Some(edge) = crossing
        && !crossing_leaves_give_up(cx, at, edge)
    {
        #[cfg(test)]
        if cx.crossing(at).is_some_and(|c| c.routed) {
            routed_asks::count(routed_asks::Ask::Aborted);
        }
        return Step::Failed(ZONE_HURTS_TOO_MUCH);
    }
    // In an enemy's sight, the fight first (`Ctx::exposed_to`): the play
    // stays, its look gives way to the reflex's (no use within reach, so
    // it aims, moves and fires), and its timers wait. [take.known_threats]
    // A man known by the battery and out of sight: it waits looking at his
    // spot (the reflex fights him once he shows), no use pressed. [take.on_the_move, F7] Not the first press on the move:
    // the client starts the use on the key's down edge with the ray on the box and carries it on with no key or look
    // (0x2D88B1, 0x300830), so a wait there only keeps the bot by the battery longer, empty-handed. A man seen still comes
    // first; the walk in to a battery a man is known to hold is `take.clear_first`'s (`plays::clear_first`).
    const TAKE_WAIT_MAX_MS: u32 = 8_000;
    let first_on_the_move = matches!(*first, FirstPress::OnTheMove);
    if me.distance_xz(at) <= num(n::HOLD_NEAR_M)
        && let Some(threat) = take_threat(cx, at)
        && !(first_on_the_move && matches!(threat.by, ThreatBy::Spot { .. }))
    {
        if matches!(threat.by, ThreatBy::Spot { .. }) {
            let started = *wait_since.get_or_insert(cx.now);
            if cx.now.saturating_sub(started) >= TAKE_WAIT_MAX_MS {
                return Step::Failed("battery held by known enemy");
            }
        } else {
            *wait_since = None;
        }
        *since = cx.now;
        *arrived = None;
        return Step::Continue(match threat {
            TakeThreat { by: ThreatBy::Sight, .. } => Intent::stay(),
            TakeThreat { who, by: ThreatBy::Spot { at: spot, .. } } => {
                take_counts::count(take_counts::Count::WaitKnown);
                let started = cx.bot.current.map_or(0, |(_, _, since)| since);
                let key = crate::v026g::bots::nav_log::key(("take waits", battery, who, started));
                cx.lines.push(
                    crate::v026g::bots::nav_log::Kind::Take,
                    Some(key),
                    crate::v026g::bots::nav_log::take_wait_line(battery, at, who, spot),
                );
                Intent::stay().looking(Look::At(spot))
            }
        });
    }
    *wait_since = None;
    // The use's ray from the eye must hit the battery: at it, not a metre
    // over it as at a place (`Look::At`), which from a crouch passes over
    // a battery on the floor.
    let aim = at + Vec3::new(0.0, BATTERY_AIM_M, 0.0);
    if me.distance_xz(at) >= FROM_M {
        *from = Some(me);
    }
    let gave_up = |s: TakeStand| {
        cx.bot.failed_stands.iter().any(|f| {
            f.until > cx.now
                && f.battery == battery
                && (f.at - at).length() < 0.5
                && TakeStand {
                    feet: f.feet,
                    crouch: f.crouch,
                }
                .same(s.feet, s.crouch)
        }) || cx.team.taking.takes.gave_up(battery, at, s, cx.now)
    };
    // Stepping back out of a nook: straight, no line looked at.
    if let Some(started) = *backing {
        if me.distance_xz(at) < BACKED_M && cx.now < started + BACKING_MS {
            return Step::Continue(back_off(cx, at, aim, *from));
        }
        *backing = None;
        *since = cx.now;
    }
    // [take.on_the_move] The first press on the move ([`FirstPress`]); the stands below only after it.
    match *first {
        FirstPress::OnTheMove => {
            // The drive pressed USE on the tick the view ray met the box ([`Intent::use_on_meet`], `drive::press_on_meet`;
            // counted and logged there): standing, looking at it, until a world judges the press.
            if let Some(presses) = presses_at(cx, at) {
                log::debug!("take: battery {battery}: the press on the move at {} ms read at {} ms", presses.first, cx.now);
                *first = FirstPress::Pressed(presses.first);
                *last_use = presses.first;
                // [take.press_on_meet] Standing, looking at it: the drive goes on pressing while the ray meets.
                return Step::Continue(Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at));
            }
            let walk = approach(cx, at, crossing.is_some());
            match walk {
                Some(intent) if cx.now < *since + walk_ms => return Step::Continue(intent.pressing_use_on_meet(at)),
                // No walk left, the view on the box now: the press on this step's first tick.
                _ if view_ray_meets(cx, at) => {
                    return Step::Continue(Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at));
                }
                _ => {
                    take_counts::count(take_counts::Count::OnTheMoveNoPress);
                    log::debug!("take: battery {battery}: no press on the move by {} ms, the stands", cx.now);
                    *first = FirstPress::Stands { pressed: false };
                    *since = cx.now;
                }
            }
        }
        FirstPress::Pressed(pressed) => {
            // [take.press_on_meet] Judged a `use_every_s` and a world after the first press; the presses go on meanwhile (one
            // while a use runs starts nothing and ends nothing, 0x2D88B1, 0x300830).
            if cx.now < pressed + every || !use_seen(cx, pressed, 0) {
                return Step::Continue(Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at));
            }
            take_counts::count(take_counts::Count::OnTheMoveMissed);
            log::debug!("take: battery {battery}: the press on the move at {pressed} ms started no use, the stands");
            *first = FirstPress::Stands { pressed: true };
            *since = cx.now;
        }
        FirstPress::Stands { .. } => {}
    }
    let mut failed = None;
    // [take.press_on_meet] The stand is left with no press there ([`StandFail::NoPress`]).
    let mut no_press = false;
    let target_stand = cx.stand_to_take(at);
    // The first stand: where it stopped, if a use reaches from there.
    if stand.is_none() && tried.is_empty() {
        let here = TakeStand {
            feet: me,
            crouch: true,
        };
        let at_off_stand = target_stand.is_some_and(|to| {
            (to - at).length() >= 0.01
                && me.distance_xz(to) <= AT_STAND_M * 1.5
                && (me.y - to.y).abs() <= AT_STAND_UP_M
        });
        let first_max_m = if at_off_stand {
            crate::v026g::bots::tactics::BATTERY_USE_REACH_M
        } else {
            USE_NEAR_M
        };
        match use_from(cx, here, at, aim, first_max_m, take_pitch_limits(cx).1) {
            UseFrom::Clear(_) if !gave_up(here) => {
                *stand = Some(here);
                *since = cx.now;
            }
            UseFrom::Far
                if cx.now
                    < *since
                        + walk_ms
                        + crossing.map_or(0, |edge| {
                            // A routed crossing's walk is its route's, not the line's.
                            let walk_m = cx
                                .crossing(at)
                                .filter(|c| c.routed)
                                .map_or_else(|| edge.distance_xz(at), |c| c.walk_m);
                            (walk_m / CROSS_MPS * 1000.0) as u32
                        }) =>
            {
                // On the floor: stopped short of it, where the look down
                // is easy; on a shelf: at the floor beside it.
                let Some(to) = target_stand else {
                    return Step::Failed("no way to it");
                };
                let within = take_approach_within(me, to, at, aim, take_pitch_limits(cx).1);
                let mut intent = Intent::to(to, Pace::Walk).within(within);
                // Across a zone, upright till near (a crouch walks slower).
                if crossing.is_none() || me.distance_xz(to) <= STRAIGHT_M {
                    intent = intent.crouched();
                }
                let intent = straight_if_clear(cx, intent, to, crossing.is_some());
                // [take.press_on_meet] On the way to the stand too: a press on every tick the view ray meets the box.
                return Step::Continue(intent.looking(Look::Use(aim)).pressing_use_on_meet(at));
            }
            _ => {
                // Steep, blocked, too far still, or given up before.
                tried.push(here);
            }
        }
    }
    if let Some(s) = *stand {
        let off = me.distance_xz(s.feet);
        let level = (me.y - s.feet.y).abs() <= AT_STAND_UP_M;
        if level && (off <= AT_STAND_M || (arrived.is_some() && off <= AT_STAND_M * 2.0)) {
            let arrived_at = *arrived.get_or_insert(cx.now);
            let aim_now = if sunk_take(s, at) {
                sunk_aim(s, at)
            } else {
                let lift = AIM_LIFTS_M[usize::from(*tries) % AIM_LIFTS_M.len()];
                at + Vec3::new(0.0, lift, 0.0)
            };
            let mut intent = Intent::stay().looking(Look::Use(aim_now));
            if s.crouch {
                intent = intent.crouched();
            }
            // [take.press_on_meet] The drive presses on every tick the view ray meets the box (`drive::press_on_meet`), the key
            // let go between. Not for a sunk battery: the ray's test wants the box above the feet ([`view_ray_meets_at`]), so
            // the take presses itself there, once settled, as before.
            let sunk = sunk_take(s, at);
            if !sunk {
                intent = intent.pressing_use_on_meet(at);
            }
            // A try running (`last_use`: its first press): judged a `use_every_s` and a world after it; the drive's presses
            // go on meanwhile (one while a use runs starts nothing and ends nothing, 0x2D88B1, 0x300830).
            if cx.now < *last_use + every || !use_seen(cx, *last_use, 0) {
                return Step::Continue(intent);
            }
            if *tries < per_stand {
                // Off the stand where no use reaches (it stopped past it,
                // or was pushed): back onto it first, a while.
                let here = TakeStand {
                    feet: me,
                    crouch: s.crouch,
                };
                let stand_max_m = if target_stand.is_some_and(|to| {
                    (to - at).length() >= 0.01
                        && to.distance_xz(s.feet) <= AT_STAND_M * 1.5
                        && (to.y - s.feet.y).abs() <= AT_STAND_UP_M
                }) {
                    crate::v026g::bots::tactics::BATTERY_USE_REACH_M
                } else {
                    RING_USE_M
                };
                if off > 0.05
                    && cx.now < arrived_at + SETTLE_MS
                    && !matches!(
                        use_from(cx, here, at, aim_now, stand_max_m, take_pitch_limits(cx).1),
                        UseFrom::Clear(_)
                    )
                {
                    return Step::Continue(to_stand(cx, s, aim, crossing.is_some()).within(0.05));
                }
                if sunk {
                    let on_it = settled(cx, s, aim_now);
                    if on_it || cx.now >= arrived_at + SETTLE_MS {
                        *tries += 1;
                        *last_use = cx.now;
                        intent = intent.pressing(key::USE);
                        let eye = cx.me.eye();
                        if (eye.y - aim_now.y).atan2(eye.distance_xz(aim_now)) > 1.0 {
                            take_counts::count(if on_it {
                                take_counts::Count::SteepPressAimed
                            } else {
                                take_counts::Count::SteepPressLate
                            });
                        }
                    }
                    return Step::Continue(intent);
                }
                // [take.press_on_meet] A try begins with the drive's first press here since the last try was judged, or
                // with the take's own press once its view is settled on the aim point (the box's: `aimed_at`; the drive's ray
                // test is the box's inner ball, [`view_ray_meets_at`], and missed takes the client gives from a view on the
                // box: 45 stands given up against 8 in the bench without it). With neither in [`SETTLE_MS`] no timed press:
                // the next stand.
                let waits_from = if *last_use > 0 { arrived_at.max(*last_use + every) } else { arrived_at };
                if let Some(presses) = presses_at(cx, at).filter(|p| p.last >= waits_from) {
                    *tries += 1;
                    *last_use = presses.last;
                    take_counts::count(take_counts::Count::TryByRay);
                    log::debug!(
                        "take: battery {battery}: try {tries} at the stand {:?} begun by the drive's press on its view ray at {} ms ({} presses so far)",
                        s.feet,
                        presses.last,
                        presses.count
                    );
                    return Step::Continue(intent);
                }
                if settled(cx, s, aim_now) {
                    *tries += 1;
                    *last_use = cx.now;
                    take_counts::count(take_counts::Count::TryByAim);
                    log::debug!(
                        "take: battery {battery}: try {tries} at the stand {:?} begun by its own press, the view settled on the aim at {} ms",
                        s.feet,
                        cx.now
                    );
                    return Step::Continue(intent.pressing(key::USE));
                }
                if cx.now < waits_from + SETTLE_MS {
                    return Step::Continue(intent);
                }
                take_counts::count(take_counts::Count::StandNoMeet);
                log::debug!("take: battery {battery}: no press from the stand at {:?} in {SETTLE_MS} ms: the view ray does not meet it", s.feet);
                no_press = true;
                *tries = per_stand;
            }
            // Its uses spent there: kept, and another stand.
            let eye = cx.me.eye();
            let to = aim_now - eye;
            let [fx, fz] = crate::v026g::bots::kin::forward(cx.me.yaw);
            let (sin, cos) = cx.me.pitch.sin_cos();
            let looking = Vec3::new(fx * cos, sin, fz * cos);
            let (ray_m, down, off) =
                (to.length(), (-to.y).atan2(to.x.hypot(to.z)), (looking.dot(to) / to.length().max(1e-3)).clamp(-1.0, 1.0).acos());
            failed = Some(FailedStand {
                battery,
                at,
                feet: s.feet,
                crouch: s.crouch,
                until: cx.now + FAILED_KEEP_MS,
                why: if no_press { StandFail::NoPress { ray_m, down, off } } else { StandFail::NoTake { ray_m, down, off } },
            });
            tried.push(s);
            *stand = None;
        } else if cx.now < *since + walk_ms {
            return Step::Continue(to_stand(cx, s, aim, crossing.is_some()));
        } else {
            // Not reached in time: another.
            tried.push(s);
            *stand = None;
        }
    }
    // Another stand round it.
    if tried.len() >= stands {
        return match failed {
            // Kept first; the play ends at the next step.
            Some(_) => Step::Continue(Intent {
                failed_stand: failed,
                ..Intent::stay()
            }),
            None => Step::Failed("could not take it"),
        };
    }
    let steep = matches!(
        use_from(
            cx,
            TakeStand {
                feet: me,
                crouch: true
            },
            at,
            aim,
            f32::INFINITY,
            TAKE_PITCH_MAX_RAD
        ),
        UseFrom::Steep
    );
    let through = crossing.is_some();
    let intent = match next_stand(cx, at, aim, tried, steep, &gave_up, through) {
        Some(s) => {
            *stand = Some(s);
            *since = cx.now + storey_walk_ms(cx, s.feet);
            *arrived = None;
            *tries = 0;
            *last_use = 0;
            to_stand(cx, s, aim, through)
        }
        None if steep && backing.is_none() => {
            // Wedged right over it: a step back the way it came, with no
            // line looked at (none is found from where it stands).
            *backing = Some(cx.now);
            back_off(cx, at, aim, *from)
        }
        None if failed.is_some() => Intent::stay(),
        // [take.team_memory] Every stand round it tried: the team's memory hears it (`TakeEnd::NoStandLeft`).
        None => return Step::Failed(NO_STAND_LEFT),
    };
    Step::Continue(Intent {
        failed_stand: failed,
        ..intent
    })
}

/// A step back off a battery the way it came ([`back_spot`]), straight
/// with no line looked at, facing the battery from that side.
fn back_off(cx: &Ctx, at: Vec3, aim: Vec3, from: Option<Vec3>) -> Intent {
    let back = back_spot(cx, at, from);
    let (dx, dz) = (at.x - back.x, at.z - back.z);
    let n = dx.hypot(dz).max(1e-3);
    let ahead = Vec3::new(at.x + dx / n, aim.y, at.z + dz / n);
    Intent::to(back, Pace::Walk)
        .within(0.1)
        .crouched()
        .straight()
        .looking(Look::Use(ahead))
}

/// [take.press_on_meet] The USE presses the drive made for a play's [`Intent::use_on_meet`] (`drive::press_on_meet`) since the
/// play last asked for none: the battery's position, the first and the last press's tick, and how many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UsePresses {
    pub(crate) at: Vec3,
    pub(crate) first: u32,
    pub(crate) last: u32,
    pub(crate) count: u32,
}

impl UsePresses {
    /// The presses after one at `time` at the battery lying at `at`: a press at another battery begins anew.
    pub(crate) fn pressed(before: Option<Self>, at: Vec3, time: u32) -> Self {
        match before {
            Some(p) if p.at_battery(at) => Self { last: time, count: p.count + 1, ..p },
            _ => Self { at, first: time, last: time, count: 1 },
        }
    }

    /// Whether they were made at the battery lying at `at`.
    pub(crate) fn at_battery(&self, at: Vec3) -> bool {
        (self.at - at).length() < 0.01
    }
}

/// The drive's presses at the battery lying at `at` ([`UsePresses`]), if any.
pub(super) fn presses_at(cx: &Ctx, at: Vec3) -> Option<UsePresses> {
    cx.bot.use_pressed.filter(|p| p.at_battery(at))
}

/// [take.on_the_move, F7] Whether a fetch of a battery lying at `at`, its take standing at `stand`, walks its last stretch
/// with the take's look and press on the move ([`meet_aim`], [`Intent::use_on_meet`]): `take.on_the_move` on, a battery
/// the take walks in to upright ([`approach`]: not one under the feet, the patched client's take through the floor), not in
/// an enemy's sight ([`take_threat`], [`ThreatBy::Sight`]: the fight first, as the take's own step has it), and the eye
/// within a look's lead of the meet: at its ground speed it would come within the meet's distance across ([`meet_aim`])
/// before the next think (`think.think_ms`'s longest) and the view's turn onto the lead ([`look_turn_s`]) are over. Before:
/// the fetch's view looked along the way till the take's step at `reach_m` (1.5 m across), and the use look took the view
/// only within `drive::USE_LOOK_M` (2.5 m) of the eye, a think late: at the walk's 3.5 m/s the eye passed the meet with the
/// view 0.25-0.3 rad short of the look down (the full-loop test's trace, `f7_run`).
pub(super) fn meets_from_fetch(cx: &Ctx, at: Vec3, stand: Vec3) -> bool {
    if stand.y >= at.y + SUNK_MIN_M
        || at.y < cx.me.feet.y
        || matches!(take_threat(cx, at), Some(TakeThreat { by: ThreatBy::Sight, .. }))
    {
        return false;
    }
    let eye = cx.me.eye();
    let lead = meet_aim(eye, at, cx.tactics.use_ray_m);
    let across = eye.distance_xz(at);
    let meet = eye.distance_xz(lead).min(across);
    // At least the walk's forward speed (`Kinematics::walk`): a body slowing from a sprint to this stretch's walk would
    // shrink the window about as fast as it closes the distance, and the look would come and go.
    let speed = cx.me.velocity[0].hypot(cx.me.velocity[1]).max(cx.tuning.kin.walk[0]);
    let think_s = cx.tuning.think.think_ms.1 as f32 / 1000.0;
    across - meet <= speed * (think_s + look_turn_s(cx, eye, lead))
}
