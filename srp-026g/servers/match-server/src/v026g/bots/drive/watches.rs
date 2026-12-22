//! What the drive watches of a walk for the log and the no-way proofs: a steady creep ([`creep_watch`]), a walk held by the walk grid with a
//! key down ([`held_watch`], [`held_fail_fast`]), and a crouched climb ([`crouch_climb_watch`]).

use super::super::{Bot, Decision, NodeId, PlaceView, RouteEnd, Vec3, body, key, tactics};

/// [F42] A creep's keys and turn with the key word held steady ([`super::body::Creep`]): the client's crouch selector flips run <->
/// on site at each change of the key word, and stays with steady keys, so a creep that changes its keys as it steers stops every
/// other change. The move keys' way is taken by the turn instead (left of facing is a quarter turn to the positive side,
/// `kin::to_world`; a tick's turn comes before its keys move the body): FORWARD and the crouch, turned by the keys' angle. In the
/// on-site state with the steady word already sent, one tick lets the move go (the crouch alone: an event that keeps on site), so
/// the next tick's steady word is the event that flips to the run. Not with the sights or the trigger (the look is the fight's),
/// nor a turn over the encoder's [`super::encode::MAX_TURN`].
pub(super) fn steady_creep(bot: &mut Bot, decision: Decision, time: u32) -> Decision {
    if decision.keys & (key::AIM | key::FIRE) != 0 || bot.reflex.throwing_or_smoking() {
        return decision;
    }
    let held = |bit| f32::from(u8::from(decision.keys & bit != 0));
    let (ahead, left) = (held(key::FORWARD) - held(key::BACK), held(key::LEFT) - held(key::RIGHT));
    if ahead == 0.0 && left == 0.0 {
        return decision;
    }
    let turn = decision.turn.0 + left.atan2(ahead);
    if turn.abs() > super::super::encode::MAX_TURN {
        return decision;
    }
    let steady = (decision.keys & !(key::FORWARD | key::BACK | key::LEFT | key::RIGHT)) | key::CROUCH | key::FORWARD;
    // The word the client gets is the steady one less what the legs refuse (`bot.sent_keys` is after the gate).
    let parked = bot.reckoning.reckoned_creep == super::super::body::Creep::OnSite && bot.keying.sent_keys == bot.hits.hurt.leg_damage.at(time).keys(steady);
    let keys = if parked { steady & !key::FORWARD } else { steady };
    steady_creeps::count(parked);
    if parked {
        let line = super::super::nav_log::creep_unpark_line(time);
        bot.logs.nav_log.push(super::super::nav_log::Kind::Creep, time, line);
    }
    Decision { keys, turn: (turn, decision.turn.1) }
}

/// [F42] The bots' steady creep ticks and the ticks that let the move go to leave the on-site state (the match-end line).
/// Decides nothing.
pub(crate) mod steady_creeps {
    use super::super::super::counters::{here, take_all};

    pub(crate) fn count(unpark: bool) {
        here(|c| {
            c.steady_creeps[0].add(1);
            if unpark {
                c.steady_creeps[1].add(1);
            }
        });
    }

    /// (ticks, unparks) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64) {
        here(|c| take_all(&c.steady_creeps)).into()
    }
}

/// [F42] The log lines of a creep ([`super::nav_log::creep_begun_line`], [`super::nav_log::creep_ended_line`]): begun on the
/// first tick both legs hold (`LegGate::Stand`) with the crouch key and a move sent (the client's test: forward xor back, or
/// left xor right), ended on the first tick without.
/// Decides nothing.
pub(super) fn creep_watch(bot: &mut Bot, me: &PlaceView, keys: u32, time: u32) {
    // The client's move test (0x2FBE50, 0x2FBE78..0x2FBE89): forward xor back, or left xor right.
    let along = (keys & key::FORWARD != 0) != (keys & key::BACK != 0);
    let side = (keys & key::LEFT != 0) != (keys & key::RIGHT != 0);
    let creeping = bot.hits.hurt.leg_damage.at(time) == super::super::legs::LegGate::Stand && keys & key::CROUCH != 0 && (along || side);
    match (bot.walking.creep, creeping) {
        (None, true) => {
            bot.walking.creep = Some((me.feet, time));
            bot.logs.nav_log.push(super::super::nav_log::Kind::Creep, time, super::super::nav_log::creep_begun_line(me.feet));
        }
        (Some((from, at)), false) => {
            bot.walking.creep = None;
            let line = super::super::nav_log::creep_ended_line(from, me.feet, time.saturating_sub(at));
            bot.logs.nav_log.push(super::super::nav_log::Kind::Creep, time, line);
        }
        _ => {}
    }
}

/// [held watch] A hold this many decided ticks long (the reckoning held with a walk key down, `body::BodyTrack::held_run`) gets its
/// log line and the bench's count: 200 ms (owner-20261128 REPORT §8f: "a note when the bot's own reckoning is held for 4 ticks with
/// a walk key down").
const HELD_NOTE_TICKS: u32 = 4;

/// [held fail-fast] A hold this many decided ticks long fails its leg at once ([`held_watch`], `Stuck::held_walk`): 400 ms. From the
/// held watch's bench (16 matches, all 8 maps x Batteries/TDM, seed 7, b73f47759): of the holds that ended at 4-5 ticks 84 % moved
/// on by themselves (a corner, a slide that took), at 6-7 ticks 60-67 %, at 8-11 ticks 27 %, at 8+ ticks 28 % (and 79 % of the held
/// time); so 8 ticks is where a hold stops being one the walk gets out of by itself.
pub(super) const HELD_FAIL_TICKS: u32 = 8;

/// [held watch] No decided tick for this long ends a hold (a death, a stall), ms.
pub(super) const HELD_BREAK_MS: u32 = 500;

/// [held watch] A hold of the bot's walk ([`held_watch`]): its reckoning held by the walk grid with a walk key down, tick after tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Held {
    #[default]
    Free,
    Holding(Hold),
}

/// [held watch] A hold under way, or one ended ([`HeldDone`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hold {
    /// Its first held tick, ms.
    pub(super) since: u32,
    /// The last tick that saw it, ms.
    pub(super) last: u32,
    /// Its held ticks.
    pub(super) ticks: u32,
    /// The reckoned feet on its last held tick.
    pub(super) at: Vec3,
    /// The keys it held.
    pub(super) keys: u32,
    /// The route's leg then: its corner before and the next one (their floors and the next's jump, for the line's link).
    pub(super) leg: Option<(super::super::path::Waypoint, super::super::path::Waypoint)>,
    /// The motor's steer target and source branch when the hold ran (decides nothing; for the held line).
    pub(super) steer: Option<(Vec3, &'static str)>,
    /// [held fail-fast] When its leg was failed (`Stuck::held_walk`), the fast try at the spot it was, and the walk steps shut.
    pub(super) failed: Option<(u32, u32, usize)>,
}

/// [held watch] How a hold ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeldEnd {
    /// The reckoning moved again with the same keys: the body got by (a corner, a slide that took).
    MovedOn,
    /// The keys changed (the bot let go, turned its walk, or the stuck ladder took over).
    KeysChanged,
    /// No decided tick for [`HELD_BREAK_MS`] (a death, a stall).
    Break,
}

/// [held watch] A hold of [`HELD_NOTE_TICKS`]+ ended, for its line and count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeldDone {
    pub(super) hold: Hold,
    pub(super) end: HeldEnd,
}

impl Held {
    /// The watch at decided tick `time`: `run` the reckoning's held ticks up to the tick before, `keys` that tick's keys, `leg`
    /// the route's leg, `steer` the motor's last steer target and source. Gives the next state, and a hold of [`HELD_NOTE_TICKS`]+ ticks that ended.
    pub(super) fn next(
        self,
        time: u32,
        run: body::HeldRun,
        keys: u32,
        leg: Option<(super::super::path::Waypoint, super::super::path::Waypoint)>,
        steer: Option<(Vec3, &'static str)>,
    ) -> (Held, Option<HeldDone>) {
        let noted = |hold: Hold, end| (hold.ticks >= HELD_NOTE_TICKS).then_some(HeldDone { hold, end });
        let (state, done) = match self {
            Held::Holding(hold) if time > hold.last + HELD_BREAK_MS => (Held::Free, noted(hold, HeldEnd::Break)),
            other => (other, None),
        };
        match (state, run.feet.filter(|_| run.ticks > 0)) {
            (Held::Free, Some(at)) => {
                let since = time.saturating_sub(run.ticks * survarium::v026g::match_msgs::TICK_MS);
                (Held::Holding(Hold { since, last: time, ticks: run.ticks, at, keys, leg, steer, failed: None }), done)
            }
            (Held::Holding(hold), Some(at)) => {
                (Held::Holding(Hold { last: time, ticks: hold.ticks.max(run.ticks), at, steer: steer.or(hold.steer), ..hold }), done)
            }
            (Held::Holding(hold), None) => {
                let end = if keys == hold.keys { HeldEnd::MovedOn } else { HeldEnd::KeysChanged };
                (Held::Free, done.or(noted(hold, end)))
            }
            (Held::Free, None) => (Held::Free, done),
        }
    }
}

/// [held watch] The log line of a hold of [`HELD_NOTE_TICKS`]+ ticks (`nav: held ...`) and the bench's count ([`held_counts`]).
/// Decides nothing.
pub(super) fn held_watch(bot: &mut Bot, grid: &mapdata::WalkGrid, time: u32) {
    let leg = bot.routing.route.as_ref().and_then(|(route, _)| {
        let leg = route.segment();
        Some((*route.points().get(leg)?, *route.points().get(leg + 1)?))
    });
    let (held, done) = bot.walking.held.next(time, bot.reckoning.held_run, bot.keying.sent_keys, leg, bot.motor.last_steer());
    bot.walking.held = held;
    held_fail_fast(bot, grid, time);
    let Some(HeldDone { hold, end }) = done else {
        return;
    };
    bench!(held_counts::count(&hold, end));
    let ms = hold.ticks * survarium::v026g::match_msgs::TICK_MS;
    let route = hold.leg.map_or_else(
        || ", no route".to_owned(),
        |(from, next)| {
            format!(
                ", the route's next point {} {:.1} m off (leg from {}, {})",
                super::super::nav_log::at(next.at),
                hold.at.distance_xz(next.at),
                super::super::nav_log::at(from.at),
                held_leg_text(grid, &from, &next)
            )
        },
    );
    let steer = hold.steer.map_or_else(
        String::new,
        |(target, source)| format!(", steer {source} {}", super::super::nav_log::at(target)),
    );
    let then = match (end, hold.failed) {
        (_, Some((at, try_k, steps))) => {
            format!("its leg failed fast at {} ms (try {try_k}), {steps} walk step(s) shut one way", at.saturating_sub(hold.since))
        }
        (HeldEnd::MovedOn, None) => "moved on".to_owned(),
        (HeldEnd::KeysChanged, None) => "the keys changed".to_owned(),
        (HeldEnd::Break, None) => "a break".to_owned(),
    };
    let line = format!(
        "{}held {ms} ms ({} ticks) at {}: walk keys {:#x}{route}{steer}; then {then}",
        super::super::nav_log::PREFIX,
        hold.ticks,
        super::super::nav_log::at(hold.at),
        hold.keys
    );
    bot.logs.nav_log.push(super::super::nav_log::Kind::Held, hold.since, line);
}

/// [held watch] The leg a hold was on, for its line: the floors at its ends and how it is taken. A route jump by the press the route
/// stores (`path::Leap`: a gap press from rest `Slow(k)` or at the walk cap, its lead; a sprint gap; a ledge); a single grid link
/// by its kind (an off-mesh one with the grid's press, a sprint climb's `Climb` among them); a walk over several floors as such.
pub(super) fn held_leg_text(grid: &mapdata::WalkGrid, from: &super::super::path::Waypoint, next: &super::super::path::Waypoint) -> String {
    use super::super::path::{GapPress, Leap, WalkPress};
    let (a, b) = (from.node, next.node);
    match next.jump {
        Some(Leap::Gap(GapPress { lead, walk: WalkPress::Slow(k), .. })) => format!("jump {a}->{b} gap Slow({k}) lead {:.2}", lead.metres()),
        Some(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, .. })) => format!("jump {a}->{b} gap Cap lead {:.2}", lead.metres()),
        Some(Leap::SprintGap(_)) => format!("jump {a}->{b} sprint gap"),
        Some(Leap::Ledge) => format!("jump {a}->{b} ledge"),
        Some(Leap::SprintLedge) => format!("jump {a}->{b} sprint ledge"),
        None => match grid.links(a).find(|&(to, _)| to == b).map(|(_, kind)| kind) {
            Some(kind) if kind.is_off_mesh() => {
                format!("link {a}->{b} {kind:?} press {:?}", grid.off_link(a, b).map(|link| link.press))
            }
            Some(kind) => format!("link {a}->{b} {kind:?}"),
            None => format!("walk leg {a}->{b}"),
        },
    }
}

/// [held fail-fast] A route's end this near up or down, m (and within `tactics::ARRIVE_M` across, the motor's own arrival) is the
/// one the body is at: a hold there is an arrival against a face, not a walk the face stops. The f3 table's dead walk links lie
/// 0.15-0.35 m across but 0.2-0.6 m up or down of the feet, so they are not arrivals. A waypoint before the end is not arrived at
/// this near: the route goes on from it only once the body is past it (`Route::progress`), and a body held 0.39 m short of one
/// with a wall between (REPORT 8d place 6, Vector Laboratory's base_a wall) pushes into the wall.
const HELD_ARRIVED_UP_M: f32 = 0.15;

/// [held fail-fast] A walk step out of a floor under the held body heads within this of the way to the leg's next point (cos 45
/// deg): one that pushes into the face, not one along it.
pub(super) const CROSSING_COS: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// [held link] A crossing step's landing lies more than this ahead of the held feet along the way to the leg's next point, m: half
/// the lattice's 0.25 m cell, past the floor under the feet. A step landing on that floor, or behind the feet, was crossed already
/// ([`crossing_steps`]): on the held link's small world (`tests/held_link_walk.rs`) feet held at x 9.607 by the doorway's post were
/// told failed on the step landing at x 9.625 (2 cm ahead) where the step into the post was the next one, and the body's next
/// walk onto that floor made it again.
pub(super) const CROSSING_AHEAD_M: f32 = 0.125;

/// [held fail-fast] A hold of [`HELD_FAIL_TICKS`]+ ticks on a route's walk leg (its next point reached by no jump, no lip's drop under
/// the feet), the body free to walk (no pocket escape's try, legs not held, no carried jump, the motor not letting go at a walk-off)
/// and on no jump's straight line or take-off rest (`Motor::on_jump_line`, `Motor::at_takeoff_rest`: the cast's taps at a take-off
/// move a held body centimetres by design; early `Motor::lining_up` on an earlier walk leg is not exempted), and not at its route's end (`tactics::ARRIVE_M` across, [`HELD_ARRIVED_UP_M`] up or down):
/// the leg is failed at once, where the world's watch took 3 s and more to its first back-off (owner-20261128 REPORT 8f). The walk
/// steps that cross the face ([`crossing_steps`]) are shut to this body one way (`Stuck::held_walk`), the leg's step is told to the
/// match as failed, the keys are let go for a tick and the route dropped: the next search goes round them, the way back stays open,
/// and no floor is kept out (a first version kept a 2 m spot clear round the next point: no way +100 % on its A/B). With no such
/// step under the body nothing is shut and the leg is left to the world's watch. Past `stuck::HELD_FAST_TRIES` at one spot the
/// world's watch and its ladder take it, as before.
pub(super) fn held_fail_fast(bot: &mut Bot, grid: &mapdata::WalkGrid, time: u32) {
    let Held::Holding(hold) = bot.walking.held else {
        return;
    };
    let Some((from, next)) = hold.leg else {
        return;
    };
    #[cfg(test)]
    if held_counts::FAST_OFF.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if hold.failed.is_some() || hold.ticks < HELD_FAIL_TICKS {
        return;
    }
    let walk_leg = bot.routing.route.as_ref().is_some_and(|(route, _)| route.points().get(route.segment() + 1).is_some_and(|p| p.jump.is_none()))
        && next.at.y > hold.at.y - mapdata::grid::LIP_DROP_M;
    let at_end = bot.routing.route.as_ref().is_some_and(|(route, _)| route.segment() + 2 == route.points().len());
    let jump_approach = bot.motor.on_jump_line() || bot.motor.at_takeoff_rest();
    let free = bot.control.reacts()
        && !bot.stuck.escape.as_ref().is_some_and(super::super::escape::Escape::trying)
        && bot.hits.hurt.leg_damage.at(time) != super::super::legs::LegGate::Stand
        && !bot.motor.letting_go()
        && !bot.jumping.carry.holds(time);
    let arrived = at_end && hold.at.distance_xz(next.at) < tactics::ARRIVE_M && (next.at.y - hold.at.y).abs() < HELD_ARRIVED_UP_M;
    if !walk_leg || jump_approach || !free || arrived {
        return;
    }
    let mut steps = crossing_steps(grid, hold.at, next.at);
    // [held link] The leg's own step first when it is one of them: the walk the planner hands back.
    if let Some(i) = steps.iter().position(|&step| step == (from.node, next.node)) {
        steps[..=i].rotate_right(1);
    }
    if steps.is_empty()
        && hold.at.distance_xz(from.at) <= 1.0
        && (hold.at.y - from.at.y).abs() <= 0.8
        && grid.links(from.node).any(|(to, k)| to == next.node && k == mapdata::LinkKind::Walk)
    {
        steps.push((from.node, next.node));
    }
    if steps.is_empty() {
        return;
    }
    let Some(try_k) = bot.stuck.held_walk(time, hold.at, &steps) else {
        return;
    };
    bot.walking.held = Held::Holding(Hold { failed: Some((time, try_k, steps.len())), ..hold });
    bot.end_route(RouteEnd::NoProgress, time);
    bench!(held_counts::failed());
}

/// [held fail-fast] The walk steps a body held at `feet` pushes across on its way to `next`: the grid's Walk links out of the floors
/// under its capsule (within the grid body's radius across and [`super::stuck::LANDING_SHUT_UP_M`] up or down of the feet), each
/// heading within [`CROSSING_COS`] of the way to `next` and landing ahead of the feet along it (more than [`CROSSING_AHEAD_M`]);
/// the most aligned with that way first. None when the way has no length.
///
/// [held link] A step that lands behind the feet, or under them, is one the body already crossed: the face does not hold it there.
/// Level_03 day_2's gap on the 0.25 m lattice shift (the throwaway gap walk, 2026-12-07): a body held at (-22.07, 6.31, -2.16) on
/// its leg (-22.1, -2.1) -> (-21.9, -2.1) was told failed on the step (-22.4, -2.1) -> (-22.1, -2.1) behind it (the most aligned);
/// 3.5 s later its back-off and return crossed that step, which made it for the match (`Stuck::walk_passed`,
/// `DeadLinks::made`), and the step that held it was never told.
pub(crate) fn crossing_steps(grid: &mapdata::WalkGrid, feet: Vec3, next: Vec3) -> Vec<(NodeId, NodeId)> {
    let (wx, wz) = (next.x - feet.x, next.z - feet.z);
    let wl = wx.hypot(wz);
    if wl < 1e-3 {
        return Vec::new();
    }
    let r = grid.body().radius;
    let mut steps: Vec<(f32, NodeId, NodeId)> = grid
        .floors_in([feet.x - r, feet.z - r, feet.x + r, feet.z + r])
        .filter(|&n| {
            let p = grid.position(n);
            p.distance_xz(feet) <= r && (p.y - feet.y).abs() < super::super::stuck::LANDING_SHUT_UP_M
        })
        .flat_map(|a| grid.links(a).filter(|&(_, k)| k == mapdata::LinkKind::Walk).map(move |(b, _)| (a, b)))
        .filter_map(|(a, b)| {
            let (p, q) = (grid.position(a), grid.position(b));
            let (dx, dz) = (q.x - p.x, q.z - p.z);
            let dl = dx.hypot(dz);
            let cos = (dx * wx + dz * wz) / (dl * wl);
            let ahead = ((q.x - feet.x) * wx + (q.z - feet.z) * wz) / wl;
            (dl > 1e-3 && cos >= CROSSING_COS && ahead > CROSSING_AHEAD_M).then_some((cos, a, b))
        })
        .collect();
    steps.sort_by(|x, y| y.0.total_cmp(&x.0));
    steps.into_iter().map(|(_, a, b)| (a, b)).collect()
}

/// [slid step] The walk step up a face by which the straight leg from the floor `from` to the floor `to` leaves a body at `feet` under it: its
/// links followed from cell to cell under the line, as the pull laid it (`WalkGrid::walks_straight`), the first that
/// - goes from a floor the body may stand at to one more than [`path::UNDER_LEG_M`] over its feet,
/// - rises more than that itself: on a slope or a stair the floor that high is only where the slope gets there, past what holds the body, and
/// - lands ahead of the feet along the leg (more than [`CROSSING_AHEAD_M`]): a kerb the body is over holds it no more.
///
/// None where no step does, or where no walk goes on under the line.
pub(crate) fn climb_over(grid: &mapdata::WalkGrid, from: NodeId, to: NodeId, feet: Vec3) -> Option<(NodeId, NodeId)> {
    let (a, b) = (grid.position(from), grid.position(to));
    let (half, length) = (grid.cell_size() * 0.5, a.distance_xz(b));
    if length < 1e-3 {
        return None;
    }
    let count = (length / half).ceil().max(1.0) as usize;
    let mut floor = from;
    for k in 1..=count {
        let t = k as f32 / count as f32;
        let (x, z) = (a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t);
        let here = |floor: NodeId| {
            let at = grid.position(floor);
            (at.x - x).abs() <= half + 1e-4 && (at.z - z).abs() <= half + 1e-4
        };
        if here(floor) {
            continue;
        }
        let (next, _) = grid.links(floor).find(|&(next, kind)| kind == mapdata::LinkKind::Walk && here(next))?;
        let (foot, top) = (grid.position(floor), grid.position(next));
        let over = |at: Vec3| at.y - feet.y > super::super::path::UNDER_LEG_M;
        let ahead = ((top.x - feet.x) * (b.x - a.x) + (top.z - feet.z) * (b.z - a.z)) / length;
        if !over(foot) && over(top) && top.y - foot.y > super::super::path::UNDER_LEG_M && ahead > CROSSING_AHEAD_M {
            return Some((floor, next));
        }
        floor = next;
    }
    None
}

/// [S7] How far from a crouched climb's take-off a crouched body is taken to be at it, m (flat).
const CROUCH_CLIMB_AT_M: f32 = 1.0;
/// [S7] How long after the crouch at its foot a crouched climb is watched for the body up it, ms.
const CROUCH_CLIMB_WATCH_MS: u32 = 5_000;

/// [S7] The log line of a crouched climb of the route ([`path::Route::crouch_climb_ahead`]; [`super::nav_log::crouch_climb_line`]):
/// watched from the tick the bot holds the crouch key within [`CROUCH_CLIMB_AT_M`] of its take-off, written when a world shows
/// the body up it ([`body::is_up`]) or after [`CROUCH_CLIMB_WATCH_MS`]. Decides nothing.
pub(super) fn crouch_climb_watch(bot: &mut Bot, me: &PlaceView, keys: u32, time: u32) {
    if let Some((take_off, top, at)) = bot.jumping.crouch_climb {
        let up = body::is_up(me.feet, take_off, top);
        if up || time >= at + CROUCH_CLIMB_WATCH_MS {
            let line = super::super::nav_log::crouch_climb_line(up, take_off, top, time.saturating_sub(at), me.feet);
            bot.logs.nav_log.push(super::super::nav_log::Kind::CrouchClimb, time, line);
            bot.jumping.crouch_climb = None;
        }
        return;
    }
    if keys & key::CROUCH == 0 {
        return;
    }
    let ahead = bot.routing.route.as_ref().and_then(|(route, _)| route.crouch_climb_ahead(me.feet, CROUCH_CLIMB_AT_M));
    bot.jumping.crouch_climb = ahead.map(|(take_off, top)| (take_off, top, time));
}

/// [held watch] The bench's counts of the holds of [`HELD_NOTE_TICKS`]+ ticks: by length (4-5, 6-7, 8-11, 12-19, 20-39, 40+ ticks)
/// and how they ended (moved on, the keys changed, a break), and their held ticks in all.
#[cfg(test)]
pub(crate) mod held_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    /// The length classes' first ticks.
    pub(crate) const FROM: [u32; 6] = [4, 6, 8, 12, 20, 40];
    /// 6 classes x 3 ends, then the held ticks, then the legs failed fast.
    pub(crate) const TICKS: usize = 18;
    pub(crate) const FAILED: usize = 19;

    static COUNTS: [AtomicU64; 20] = [const { AtomicU64::new(0) }; 20];

    /// The replays' own switch (`tests/held_spots.rs`): the fail-fast off, to compare the same place without it. No bench sets it.
    pub(crate) static FAST_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    pub(super) fn failed() {
        COUNTS[FAILED].fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn count(hold: &super::Hold, end: super::HeldEnd) {
        let class = FROM.iter().rposition(|&from| hold.ticks >= from).unwrap_or(0);
        let end = match end {
            super::HeldEnd::MovedOn => 0,
            super::HeldEnd::KeysChanged => 1,
            super::HeldEnd::Break => 2,
        };
        COUNTS[class * 3 + end].fetch_add(1, Ordering::Relaxed);
        COUNTS[TICKS].fetch_add(u64::from(hold.ticks), Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 20] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}
