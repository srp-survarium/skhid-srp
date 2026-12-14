//! The lip guard on the tick's keys ([`guard_keys_at`]): the route's own drops and jumps it leaves alone ([`OwnDrop`], [`JumpAir`]), and a
//! swap held its ticks ([`LipHold`]).

use super::jumps::take_off_near;
use super::lip::{
    GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, GaveUpFall, LIP_RESUME_M, LipAsk, LipGuard, LipMay, LipOutcome, LipWatch,
    client_estimate, fall_after_give_up_of, gave_up_landing, lip_guard_detail, lip_guard_with_node,
};
use super::route_rules::RouteProgressCache;
use super::super::{Bot, Decision, NodeId, PlaceView, Tactics, Tuning, Vec3, body, key, kin, motor};
#[cfg(test)]
use super::bench_hooks;

/// The route's drops this far on (m along it) are the guard's planned falls.
pub(super) const PLANNED_DROP_M: f32 = 6.0;

/// [drop give-ups] The ticks the lip guard left a body to its route's own walk-off at release (`guard_keys`).
/// [fix-lip] The ticks the lip guard left a route jump's flight after its carry ([`JumpAir`]).
#[cfg(test)]
pub mod jump_air_left {
    use std::sync::atomic::{AtomicU64, Ordering};

    static LEFT: AtomicU64 = AtomicU64::new(0);

    pub fn left() {
        LEFT.fetch_add(1, Ordering::Relaxed);
    }

    /// The ticks left so far.
    pub fn count() -> u64 {
        LEFT.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
pub mod walk_off_guards {
    use std::sync::atomic::{AtomicU64, Ordering};

    static LEFT: AtomicU64 = AtomicU64::new(0);

    pub fn left() {
        LEFT.fetch_add(1, Ordering::Relaxed);
    }

    /// The ticks left so far.
    pub fn count() -> u64 {
        LEFT.load(Ordering::Relaxed)
    }
}

/// [fix-lip] A route jump's body flown on after its carry is left by the lip guard at most this long (ms): the jump watch's own wait
/// for its landing.
pub(super) const JUMP_AIR_MAX_MS: u32 = 3_000;

/// [fix-lip] A route jump's flight, for the lip guard: carried ([`Motor::carrying`](motor::Motor)), then flown on until the reckoned
/// body is on the ground again. The carry ends with the jump's clip (24 frames), and a jump down flies on after it: from that tick
/// the guard judged the airborne body and braked it, the brake keys air control against the landing. In the spot suite (887697d4a)
/// 19 of the 29 lip-guard brakes the game's controller could not judge from the ground came in such a flight (the bodies of the
/// route jumps "not down", S408 and S325, were braked 1.2-1.4 m above the landing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::v026g::bots) enum JumpAir {
    /// No route jump in the air.
    #[default]
    Ground,
    /// A route jump carried this tick (ms).
    Carried { at: u32 },
    /// Flown on after the carry of that time (ms), not yet on the ground.
    After { carried_at: u32 },
}

impl JumpAir {
    /// The flight after a tick at `time`: carried, still in the air after the carry (the reckoned body `on_ground` or not), or down.
    pub(super) fn next(self, carrying: bool, on_ground: bool, time: u32) -> Self {
        match self {
            _ if carrying => Self::Carried { at: time },
            Self::Carried { at: carried_at } | Self::After { carried_at } if !on_ground && time.saturating_sub(carried_at) < JUMP_AIR_MAX_MS => {
                Self::After { carried_at }
            }
            _ => Self::Ground,
        }
    }
}

/// [keys] A swap of the lip guard is held at least this many ticks (200 ms): a crouch it swaps in, and the walk keys it gave for the
/// motor's same keys. The guard's forecast holds a tick's keys `lip_guard_ticks` (2) and asks again each tick, so a swap went back
/// to the motor's keys the next tick they stopped on the floor again: the crouch key for one input, the walk set back and forth.
/// In the owner's 14 local matches the bots held the crouch one input 3,197 times (585 on the tick of a "swapped to +CROUCH" note;
/// the note writes one line a kind a bot in 2 s), the owner never (his shortest holds 400 ms, p10); his walk sets are held 300 ms
/// (median), the bots' 150 ms. The key-source trace of one bench match (level_06 batteries, seed 1, `key_sources`): 107 of 110
/// one-tick crouches were the guard's, and the guard owned a walk set in 1,177 of 5,252 changes and in 265 of 667 chatters.
/// Each held tick is still asked of the guard with the held keys.
pub(super) const LIP_HOLD_TICKS: u32 = 4;

/// [keys] What the lip guard's last swap holds ([`LIP_HOLD_TICKS`]).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::v026g::bots) struct LipHold {
    /// The crouch it swapped in, held to this time, ms.
    crouch_until: Option<u32>,
    /// Its swap of the walk: the motor's walk keys and sprint it was asked, those it gave, held to this time, ms.
    walk: Option<LipWalk>,
    /// This tick's keys before the holds: what a swap this tick was asked of the motor.
    unheld: u32,
}

#[derive(Clone, Copy, Debug)]
struct LipWalk {
    asked: u32,
    gave: u32,
    until: u32,
}

/// The walk keys and the sprint: what a held swap of the walk keeps.
const LIP_WALK_KEYS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

impl LipHold {
    /// The swap the guard made this tick (to `to`, at `time`), held from the next tick.
    pub(super) fn swapped(&mut self, to: u32, time: u32) {
        let asked = self.unheld;
        let until = time + (LIP_HOLD_TICKS - 1) * super::super::anomalies::TICK_MS;
        if to & key::CROUCH != 0 && asked & key::CROUCH == 0 {
            self.crouch_until = Some(until);
        }
        // A swap to no walk key (a stop) or a `LipGuard::Braked` reverse thrust is not held: holding either
        // re-triggers `glide`/`Braked` loops on the next ticks, burns `LipWatch` into `GaveUp`, and causes
        // unplanned falls. The motor's walk is asked again at once.
        let (asked, gave) = (asked & LIP_WALK_KEYS, to & LIP_WALK_KEYS);
        if gave != asked && gave & !key::SPRINT != 0 {
            self.walk = Some(LipWalk { asked, gave, until });
        }
    }

    /// This tick's keys with the swaps still held: the crouch to its end, the walk while the motor asks the same keys. Not on a jump's
    /// line-up, a press, a carried jump or a forecast press's flight (they let the crouch go and walk their own way).
    pub(super) fn hold(&mut self, keys: u32, time: u32, jumping: bool) -> u32 {
        if jumping {
            *self = Self { unheld: keys, ..Self::default() };
            return keys;
        }
        self.unheld = keys;
        let mut keys = keys;
        match self.walk {
            Some(walk) if time <= walk.until && keys & LIP_WALK_KEYS == walk.asked => keys = (keys & !LIP_WALK_KEYS) | walk.gave,
            Some(_) => self.walk = None,
            None => {}
        }
        match self.crouch_until {
            Some(until) if time <= until => keys = (keys | key::CROUCH) & !key::SPRINT,
            Some(_) => self.crouch_until = None,
            None => {}
        }
        keys
    }
}

/// [keys] The lip guard's swaps held to their end ([`LipHold`]), before the guard asks this tick's keys.
pub(super) fn lip_held(bot: &mut Bot, decision: &mut Decision, time: u32) {
    let jumping = bot.motor.lining_up() || bot.motor.jumped().is_some() || bot.motor.route_jump.carrying || bot.motor.press_flight();
    decision.keys = bot.lips.lip_hold.hold(decision.keys, time, jumping);
    bot.keying.key_tick.after(super::super::key_sources::Stage::LipGuard, decision.keys);
}

/// [keys] The floor's kind under `here` for the motor ([`motor::Floor`]): an edge on a lip's floor, next to a lip or a fall, or off the grid.
pub(super) fn floor_kind_of(grid: &mapdata::WalkGrid, here: Option<NodeId>) -> motor::Floor {
    match here {
        Some(node) if !(grid.is_lip(node) || grid.near_lip(node) || grid.near_fall(node)) => motor::Floor::Open,
        _ => motor::Floor::Edge,
    }
}

/// [body physics S4b] A line-up's back or side keys are judged by the lip guard while the feet are within this of the take-off's
/// height, m ([`guard_keys`]): on the take-off's floor, not up on the landing.
const LINE_UP_LEVEL_M: f32 = 0.35;

/// [`lip_guard_with`] on the tick's decision.
#[cfg(test)]
pub(super) fn guard_keys(bot: &mut Bot, decision: &mut Decision, me: &PlaceView, tactics: &Tactics, tuning: &Tuning, time: u32) {
    let here = tactics.world.grid.locate(me.feet, 1.5);
    let mut route_prog = RouteProgressCache::default();
    guard_keys_at(bot, decision, me, here, tactics, tuning, time, &mut route_prog);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn guard_keys_at(
    bot: &mut Bot,
    decision: &mut Decision,
    me: &PlaceView,
    here: Option<NodeId>,
    tactics: &Tactics,
    tuning: &Tuning,
    time: u32,
    route_prog: &mut RouteProgressCache,
) {
    bench!(bot.bench.guard_begun());
    // Off (the default): nothing is looked at.
    if bot.motor.feel.lip_guard_ticks == 0 {
        return;
    }
    // [fix-lip] The route jump's flight: on the ground is the reckoned body neither in an arc or a fall nor its kept controller off
    // the ground.
    let on_ground = bot.reckoning.footing == motor::Footing::Ground && !bot.reckoning.reckoned_kept.is_some_and(|kept| kept.airborne());
    let was = bot.jumping.jump_air;
    bot.jumping.jump_air = bot.jumping.jump_air.next(bot.motor.route_jump.carrying, on_ground, time);
    // A jump (the route's, a hop) goes off the floor on purpose; [A1b] so does a body let go at a walk-off's release. [press forecast]
    // A body the press forecast stops (no press from this walk-in: it coasts up to `motor::let_go_travel_m` on) is judged as any.
    // [press forecast] A forecast press in its flight is left too (`Motor::press_flight`): the forecast flew it to its landing.
    // [body physics S4b] A line-up is left only while it walks straight ahead (forward, no back or side key): a line-up whose view
    // the fight holds on an enemy walks to its point with back and side keys, off the take-off's sides (the S4a gates' batt-m8-s2
    // bot 7: 0x8a / 0x89 / 0x85 with AIM and FIRE, off the gap take-off at (-2.8, 34.9, 29.9) twice), and is judged as any walk.
    // Only at the take-off's level (within [`LINE_UP_LEVEL_M`] of the route's take-off near the feet): a body up on the landing,
    // still lining up, is left as before (tdm-m3-s1: braked to back and left there, it walked off the top it had landed on).
    let straight = decision.keys & (key::BACK | key::LEFT | key::RIGHT) == 0;
    let at_take_off = bot
        .routing.route
        .as_ref()
        .and_then(|(route, _)| take_off_near(route, me.feet))
        .is_some_and(|(_, take_off)| (me.feet.y - take_off.y).abs() <= LINE_UP_LEVEL_M);
    if decision.keys & key::JUMP != 0
        || (bot.motor.lining_up() && !bot.motor.press_stops() && (straight || !at_take_off))
        || bot.motor.press_tapping()
        || bot.motor.letting_go()
        || bot.motor.press_flight()
    {
        let rule = if decision.keys & key::JUMP != 0 {
            "jump pressed"
        } else if bot.motor.press_flight() {
            "the forecast's press in its flight"
        } else if bot.motor.press_tapping() {
            "the forecast's placement tap"
        } else if bot.motor.lining_up() {
            "lining up"
        } else {
            "walk-off let go"
        };
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", rule, None);
        bench!(bot.bench.guard_left());
        return;
    }
    // [fix-lip] A route jump carried through its clip (`jump_carry`, `Feel::carry_jumps`): the carry has the last word on the tick's
    // keys (forward and the sprint as pressed, `JumpCarry::hold`, applied after this guard in `drive_tick`), so a brake or a swap here
    // changed no key the client got. It only wrote a "braked" line (the spot suite counted it as the start's error) and fed the
    // give-up watch (`LipWatch`) a held tick for each tick of the flight, which could leave the guard given up after the landing.
    if bot.motor.route_jump.carrying {
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", "carried jump", None);
        bench!(bot.bench.guard_left());
        return;
    }
    // [fix-lip] Flown on after the carry, not yet on the ground: the guard leaves it as it left the carry (`JumpAir`). The first such
    // tick of a flight writes a line.
    if let JumpAir::After { .. } = bot.jumping.jump_air {
        bench!(jump_air_left::left());
        if matches!(was, JumpAir::Carried { .. }) {
            let speed = me.velocity[0].hypot(me.velocity[1]);
            bot.logs.nav_log.push(
                super::super::nav_log::Kind::Guard,
                time,
                format!(
                    "{}lip guard left in a route jump's flight after its carry at ({:.2}, {:.2}, {:.2}), speed {speed:.2} m/s, until on the ground",
                    super::super::nav_log::PREFIX,
                    me.feet.x,
                    me.feet.y,
                    me.feet.z
                ),
            );
        }
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", "a route jump's flight after its carry", None);
        bench!(bot.bench.guard_left());
        return;
    }
    // [drop give-ups] The route's own drop, from the stop forecast's reach before its take-off to its landing: the body goes over
    // this lip by the drop's own script (walked on along its line, let go: the walk the builder proved lands on the drop's landing,
    // `drop_check` / `drop_lands`), which the forecast of a stop does not play. The stop's fall at the lip was judged unplanned
    // where it came down off [`body::PLANNED_LANDING_M`] of the landing, and the guard braked the route's own drop: the route lost it
    // and planned again (7 of 20 drops given up, fix-builder's diagnostic match of 2026-11-19, level_02; on its edge strip a drop
    // 0.71 m across braked 30 ticks). Only on the route's line (within [`body::RECKONING_M`] of it).
    // The reach is the stop forecast's own travel: it holds the keys `lip_guard_ticks`, lets go over the blend and plays 2 ticks more
    // (`body::stays_up`), at the level 1.0 of `lip_guard_with`'s `Stop`, so never faster than the body moves now or the client's cap
    // on those keys (`max_speed` 0x2DC010, `mapdata::controller::speed::cap`), and looks `RECKONING_M` further. A body at rest on the
    // level_02 strip's bar 0.71 m before the match's own gap drop (11.20, 19.40, 37.72) has no speed yet, and its forecast walks
    // over that lip: a reach of the speed now (0.30 m) braked it 4 ticks.
    let gait = if kin::Kinematics::sprint_state(decision.keys) {
        mapdata::controller::speed::Gait::Sprint
    } else {
        use mapdata::controller::speed::{Gait, Heading, Stance};
        Gait::Move { stance: Stance::Stand, heading: Heading::Forward, aiming: false }
    };
    let top = me.velocity[0].hypot(me.velocity[1]).max(mapdata::controller::speed::cap(gait, 1.0));
    let reach = top * kin::TICK_S * (tuning.kin.blend_ticks + bot.motor.feel.lip_guard_ticks + 2) as f32 + body::RECKONING_M;
    // And only the route's way there: the guard's own stop forecast of these keys (`lip_guard_with`'s main body) stays on the route's
    // line ([`body::RECKONING_M`]) until it is down a lip's height. Keys that carry the body off the line first (a side step toward a
    // side rim, a swerve) are not the drop's walk, and the guard judges them as any other.
    let kept = bot.reckoning.reckoned_kept;
    let client = client_estimate(bot);
    let hold = bot.motor.feel.lip_guard_ticks;
    let (planned, own_drop, own_drop_path) = bot.routing.route.as_mut().map_or_else(
        || (Vec::new(), OwnDrop::NoRoute, None),
        |(route, _)| {
            let (walked, off) = route_prog.of(route, me.feet);
            let planned = route.drop_landings(walked, PLANNED_DROP_M);
            // [fix-lip] A body already over the edge of the route's own walk-off (its take-off behind, within reach, and no ground of the
            // client's walker within a step under the feet: the walk-off came, `body::kept_off_ground`'s test) is down the drop: a brake
            // there is the air control against it.
            let grid = &tactics.world.grid;
            let over_own_edge = || {
                route.walk_off_behind(walked, reach)
                    && grid.has_client_walker()
                    && grid.walker_ground_below(me.feet, me.feet.y + 0.1, 0.1 + grid.body().step).is_none()
            };
            // Over it, the line is no test: the body's drift off it in its first air steps grows with its speed (the suite's S101 0.31 m
            // and 0.64 m, S306 0.41 m, S377 1.02 m), and a brake in the air is only the air control against the drop.
            let over = off > body::RECKONING_M && over_own_edge();
            let line_m = if over { f32::INFINITY } else { body::RECKONING_M };
            let (own, path) = if off > line_m {
                (OwnDrop::OffLine(off), None)
            } else if !route.walk_off_within(walked, reach) {
                (OwnDrop::NotInReach(reach), None)
            } else {
                // [lip client] From the client's body where the bot reckons one, as the guard below.
                let (at, level) = client.unwrap_or((body::Estimate { kept, ..body::Estimate::of_view(me, here) }, 1.0));
                let stop = body::Stop { kin: &tuning.kin, level, grid, planned: &planned, hold, margin: body::RECKONING_M };
                let path = body::stop_path(&at, decision.keys, decision.turn.0, &stop);
                if route.walk_off_path_on_line(walked, reach, &path, line_m) {
                    (OwnDrop::Own, None)
                } else {
                    (OwnDrop::ForecastOffLine, Some(path))
                }
            };
            (planned, own, path)
        },
    );
    let own_walk_off = own_drop == OwnDrop::Own;
    if own_walk_off {
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", "the route's own walk-off", None);
        bench!(walk_off_guards::left());
        bench!(bot.bench.guard_left());
        return;
    }
    let full = true;
    // [fix-lip] The stop forecast's margin: the reckoning's error the bot measured at its last worlds, at most `RECKONING_M`.
    // Widen slightly on floors adjacent to a fixed lethal damage zone so drift cannot step off a rim into instant death.
    const LETHAL_LIP_MARGIN_EXTRA_M: f32 = 0.15;
    let mut margin = bot.reckoning.reckon_error.margin_m(me.speed());
    if here.is_some_and(|node| tactics.near_lethal_zone(node)) {
        margin = (margin + LETHAL_LIP_MARGIN_EXTRA_M).max(body::RECKONING_M);
    }
    let hold = bot.motor.feel.lip_guard_ticks;
    let kept = bot.reckoning.reckoned_kept;
    const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
    // [gave-up fall] Still given up on a moving tick where `full = false` and `full = true` agree on whether the asked keys fall
    // (`speed <= 0.3` has no side bodies; `speed > 0.5` always has a brake so `full = true` cannot turn a fall into `Doomed`):
    // `after_full` stays in `GaveUp` (`LipMay::Glide`) regardless of `guard`, so skip the 21-forecast `full = true` pass and ask
    // `fall_after_give_up`'s plain (`full = false`) forecast directly (memoized in `bot.lip_memo`).
    let speed = me.velocity[0].hypot(me.velocity[1]);
    let gave_up_move = full
        && decision.keys & MOVE != 0
        && (speed <= 0.3 || speed > 0.5)
        && matches!(
            bot.lips.lip_watch,
            LipWatch::GaveUp { feet: at, keys: held }
                if me.feet.distance_xz(at) < LIP_RESUME_M && decision.keys & MOVE == held & MOVE
        );
    let on_way = |end: Vec3| {
        let hit = bot.routing.route.as_ref().is_some_and(|(route, _)| {
            route.ends_on_way(route.segment(), me.feet, end, GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, mapdata::grid::LIP_DROP_M)
        });
        if hit {
            log::trace!(
                "gave-up fall let through on route way (within {GAVE_UP_WAY_AHEAD_M:.1} m): bot {} feet ({:.2},{:.2},{:.2}) end ({:.2},{:.2},{:.2})",
                me.place, me.feet.x, me.feet.y, me.feet.z, end.x, end.y, end.z
            );
        }
        hit
    };
    let finish_gave_up = |fall: GaveUpFall| -> (LipGuard, bool) {
        #[cfg(test)]
        match fall {
            GaveUpFall::Changed(_) => motor::counts::lip_gap(8),
            GaveUpFall::OnTheWay => motor::counts::lip_gap(9),
            GaveUpFall::Up => {}
        }
        match fall {
            GaveUpFall::Changed(changed) => (changed, true),
            GaveUpFall::OnTheWay | GaveUpFall::Up => (LipGuard::Clear, false),
        }
    };
    // [gave-up fall] The keys of a given-up guard changed because their own forecast falls (`fall_after_give_up`), for the note.
    let (guard, gave_up_fall) = if gave_up_move {
        let ask = LipAsk::of(me, decision.turn.0, decision.keys, hold, false, kept, margin, client);
        let plain = bot
            .lips.lip_memo
            .answer(ask, &planned, || {
                lip_guard_detail(&tactics.world.grid, &tuning.kin, me, here, decision.turn.0, decision.keys, &planned, hold, false, kept, margin, client)
            })
            .guard;
        let fall = fall_after_give_up_of(
            plain,
            &tactics.world.grid,
            &tuning.kin,
            me,
            here,
            decision.turn.0,
            decision.keys,
            &planned,
            hold,
            kept,
            margin,
            client,
            own_drop_path.as_deref(),
            on_way,
        );
        finish_gave_up(fall)
    } else {
        let outcome = if matches!(bot.lips.lip_watch, LipWatch::Off(until) if time < until) {
            LipOutcome { guard: LipGuard::Clear, plain_falls: false, has_sides: false }
        } else {
            let ask = LipAsk::of(me, decision.turn.0, decision.keys, hold, full, kept, margin, client);
            bot.lips.lip_memo.answer(ask, &planned, || {
                lip_guard_detail(&tactics.world.grid, &tuning.kin, me, here, decision.turn.0, decision.keys, &planned, hold, full, kept, margin, client)
            })
        };
        let guard = outcome.guard;
        if full {
            let (watch, may) = bot.lips.lip_watch.after_full(guard, time, me.feet, decision.keys);
            bot.lips.lip_watch = watch;
            match may {
                LipMay::Keys => (guard, false),
                // Given up on a stationary (`held & MOVE == 0`) self-induced brake loop: stop applying `glide`
                // brakes forever, while still braking genuine glides when `GaveUp` was entered while moving.
                LipMay::Glide
                    if decision.keys & MOVE == 0
                        && matches!(bot.lips.lip_watch, LipWatch::GaveUp { keys: held, .. } if held & MOVE == 0) =>
                {
                    (LipGuard::Clear, false)
                }
                // Given up: only the glide of a tick with no move key is still asked.
                LipMay::Glide if decision.keys & MOVE == 0 && matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) => {
                    bench!(motor::counts::lip_gap(7));
                    (guard, false)
                }
                // [gave-up fall] Given up, the guard no longer steers the walk, but it still stops one whose own forecast falls.
                // Reuse `outcome.plain_falls`, `outcome.has_sides`, and `own_drop_path` so we only re-run `full = false` when needed.
                LipMay::Glide if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) => {
                    let fall = if !outcome.plain_falls {
                        GaveUpFall::Up
                    } else if !outcome.has_sides {
                        fall_after_give_up_of(
                            guard,
                            &tactics.world.grid,
                            &tuning.kin,
                            me,
                            here,
                            decision.turn.0,
                            decision.keys,
                            &planned,
                            hold,
                            kept,
                            margin,
                            client,
                            own_drop_path.as_deref(),
                            on_way,
                        )
                    } else {
                        let grid = &tactics.world.grid;
                        let owned_path;
                        let path = match own_drop_path.as_deref() {
                            Some(path) => path,
                            None => {
                                let view = body::Estimate { kept, ..body::Estimate::of_view(me, here) };
                                let (at, level) = client.unwrap_or((view, 1.0));
                                let stop = body::Stop { kin: &tuning.kin, level, grid, planned: &planned, hold, margin };
                                owned_path = body::stop_path(&at, decision.keys, decision.turn.0, &stop);
                                &owned_path
                            }
                        };
                        if speed > 0.5 && path.last().is_some_and(|&end| on_way(gave_up_landing(grid, end))) {
                            GaveUpFall::OnTheWay
                        } else {
                            let plain = lip_guard_with_node(grid, &tuning.kin, me, here, decision.turn.0, decision.keys, &planned, hold, false, kept, margin, client);
                            fall_after_give_up_of(
                                plain,
                                grid,
                                &tuning.kin,
                                me,
                                here,
                                decision.turn.0,
                                decision.keys,
                                &planned,
                                hold,
                                kept,
                                margin,
                                client,
                                Some(path),
                                on_way,
                            )
                        }
                    };
                    finish_gave_up(fall)
                }
                LipMay::Glide | LipMay::No => (LipGuard::Clear, false),
            }
        } else {
            let (watch, may) = bot.lips.lip_watch.after(guard, time);
            bot.lips.lip_watch = watch;
            (if may { guard } else { LipGuard::Clear }, false)
        }
    };
    // [S5] Along a thin top the walk is on its line: no keys swapped sideways, and no brake off the rest bar (a stop there slides
    // the body off, F2).
    let guard = match (bot.motor.steering.precise.line(), guard) {
        (Some(_), LipGuard::Swapped(_)) => {
            super::super::precise::counts::add(super::super::precise::counts::Slot::LipSwap);
            LipGuard::Clear
        }
        (Some((line, _)), LipGuard::Braked(_)) if !line.may_stop(me.feet) => {
            super::super::precise::counts::add(super::super::precise::counts::Slot::LipBrake);
            LipGuard::Clear
        }
        (_, guard) => guard,
    };
    // [A388] A change of the keys at an edge, with both bodies' word on it, for the log (decision-neutral; a line a kind per bot per
    // `nav_log::EVERY_MS`, `nav_log::MAX_PER_KIND` a match).
    let changed = match guard {
        LipGuard::Swapped(to) if gave_up_fall => Some(("swapped (given up, the keys fall)", Some(to))),
        LipGuard::Braked(to) if gave_up_fall => Some(("braked (given up, the keys fall)", Some(to))),
        LipGuard::Swapped(to) => Some(("swapped", Some(to))),
        LipGuard::Braked(to) => Some(("braked", Some(to))),
        LipGuard::Doomed => Some(("doomed", None)),
        LipGuard::Clear | LipGuard::Safe => None,
    };
    if let Some((verdict, to)) = changed {
        // The kept controller the guard's forecast was given (`bot.reckoned_kept`): the note said "no kept controller" on every
        // line (591 braked and 783 swapped lines of the live log) because it was handed none.
        let edge = super::super::nav_log::EdgeWord::at(&tactics.world.grid, me.feet, bot.reckoning.reckoned_kept.as_ref().map(|kept| kept.airborne()));
        let speed = me.velocity[0].hypot(me.velocity[1]);
        // [fix-lip] With the stop forecast's margin it was judged with.
        let line = format!("{}, margin {margin:.2} m", super::super::nav_log::guard_line(verdict, me.feet, decision.keys, to, speed, edge));
        bot.logs.nav_log.push(super::super::nav_log::Kind::Guard, time, line);
    }
    bench!(bench_hooks::guarded(
        &mut bot.bench,
        me,
        guard,
        &planned,
        decision.keys,
        bot.routing.route.as_ref(),
        bot.playing.intent.go,
        bot.place,
        time,
    ));
    // [keys] The swap is held its ticks (`LipHold`).
    if let LipGuard::Swapped(to) = guard {
        bot.lips.lip_hold.swapped(to, time);
    }
    if let LipGuard::Swapped(to) | LipGuard::Braked(to) = guard {
        let verdict = if matches!(guard, LipGuard::Braked(_)) { "braked" } else { "swapped" };
        let rule = format!("the stop forecast falls, margin {margin:.2} m; the route's own drop: {}", own_drop.word());
        take_off_note(bot, me, here, tactics, tuning, decision, time, verdict, &rule, Some(to));
        decision.keys = to;
    }
}

/// [fix-lip] Why the guard did or did not leave the body to the route's own walk-off (#2273's three tests, in their order), for the
/// take-off note.
#[derive(Clone, Copy, Debug, PartialEq)]
enum OwnDrop {
    NoRoute,
    /// The feet this far (m) off the route's line, more than [`body::RECKONING_M`].
    OffLine(f32),
    /// No walk-off of the route within the stop forecast's reach (m) nor on the body's leg.
    NotInReach(f32),
    /// The stop forecast of the tick's keys leaves the route's line before it is a lip's height down.
    ForecastOffLine,
    /// Left to the drop.
    Own,
}

impl OwnDrop {
    fn word(self) -> String {
        match self {
            Self::NoRoute => "no route".to_owned(),
            Self::OffLine(m) => format!("off its line {m:.2} m"),
            Self::NotInReach(m) => format!("none within {m:.2} m"),
            Self::ForecastOffLine => "the forecast leaves its line".to_owned(),
            Self::Own => "yes".to_owned(),
        }
    }
}

/// [fix-lip] The guard's word near a take-off of the route's own jump or drop links ([`take_off_near`]), for the log
/// ([`super::nav_log::take_off_line`]; [`super::nav_log::Kind::TakeOff`] for a brake or a swap, [`super::nav_log::Kind::TakeOffLeft`]
/// for an exemption): `verdict` and `rule`, and the stop forecast of the tick's keys
/// (made only when the line is due: at most one a bot per [`super::nav_log::EVERY_MS`], [`super::nav_log::MAX_PER_KIND`] a match;
/// played with no planned landing, so it shows where the keys would take the body). `to`: the keys the guard put instead.
/// Decision-neutral.
#[allow(clippy::too_many_arguments)]
fn take_off_note(bot: &mut Bot, me: &PlaceView, here: Option<NodeId>, tactics: &Tactics, tuning: &Tuning, decision: &Decision, time: u32, verdict: &str, rule: &str, to: Option<u32>) {
    use super::super::nav_log::Kind;
    let Some((link, take_off, records)) =
        bot.routing.route.as_ref().and_then(|(route, _)| take_off_near(route, me.feet).map(|(link, take_off)| (link, take_off, route.record_counts())))
    else {
        return;
    };
    let kind = if to.is_some() { Kind::TakeOff } else { Kind::TakeOffLeft };
    if !bot.logs.nav_log.due(kind, time) {
        bot.logs.nav_log.push(kind, time, String::new());
        return;
    }
    let grid = &tactics.world.grid;
    let at = body::Estimate { kept: bot.reckoning.reckoned_kept, ..body::Estimate::of_view(me, here) };
    let stop = body::Stop { kin: &tuning.kin, level: 1.0, grid, planned: &[], hold: bot.motor.feel.lip_guard_ticks, margin: body::RECKONING_M };
    let end = body::stop_path(&at, decision.keys, decision.turn.0, &stop).last().copied();
    let air = bot.reckoning.footing == motor::Footing::Air;
    let line = super::super::nav_log::take_off_line(verdict, rule, me.feet, link, take_off, end, bot.motor.route_jump.carrying, air, decision.keys, to.unwrap_or(decision.keys), records);
    bot.logs.nav_log.push(kind, time, line);
}
