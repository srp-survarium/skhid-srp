//! The motor's guard of the team's own traps ([`guard_own_traps_at`]): keys that would carry the body onto one are swapped or let go;
//! and the steps and the pace near one.

use mapdata::{NodeId, Vec3, WalkGrid};

use super::super::Bot;
use super::super::trap_clear::{OTHER_FLOOR_M, OWN_TRAP_CONTACT_M, off_route_m};
use super::super::trap_know::TrapField;
use super::super::view::PlaceView;
use super::keep_off::{FIELD_M, on_fallback};
use super::own_route::{keeps_clear, own_trap_note};
#[cfg(test)]
use super::counts::own_trap_counts;

/// [#2081] Whether the step from `from` to `to` keeps the clearance from the team's own traps of `field` ([`keeps_clear`]): the
/// fight's side step and the step apart from a mate take no step onto one.
pub(crate) fn step_keeps_clear(field: &TrapField, from: Vec3, to: Vec3) -> bool {
    field.is_empty() || keeps_clear(&[from, to], field.discs(), from, field.reach().max(FIELD_M))
}

/// [#2081] Within this of a team trap a body on a fallback route walks tight ([`walks_tight`]), metres: the zone the tight walk's
/// tolerance (`trap_clear::TIGHT_WALK_P90_M`) was measured in (the bench's feet off route by an own trap).
const TIGHT_ZONE_M: f32 = 3.0;

/// [#2081] Whether `bot` walks tight at `feet`: on a fallback route ([`on_fallback`]: a way that passes a team trap nearer than the
/// clearance, held only to the guard's contact) within [`TIGHT_ZONE_M`] of a team trap on its floor. Then no sprint, side step,
/// weave or step apart (`drive/side_steps.rs`, `drive/apart_step.rs`): the walk's tolerance there is the tight walk's (`trap_clear::TIGHT_WALK_P90_M` 0.47 m), not every
/// walk's 0.80 m the clearance is made of.
pub(crate) fn walks_tight(bot: &Bot, feet: Vec3) -> bool {
    on_fallback(bot)
        && bot
            .features
            .traps
            .field
            .discs()
            .iter()
            .any(|d| d.distance_xz(feet) < TIGHT_ZONE_M && (d.y - feet.y).abs() < OTHER_FLOOR_M)
}

/// [#2081] What the own-trap guard made of a tick's keys ([`own_trap_guard`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnTrapGuard {
    /// No known trap within contact of the keys' path, or the path leaves it: the keys as they are.
    Clear,
    /// These keys instead keep out of contact.
    Swapped(u32),
    /// None does: the brake against the velocity (or no move key at rest).
    Braked(u32),
}

/// [#2081] The ticks the guard holds the keys before their stop: the lip guard's (`Feel::lip_guard_ticks`, 2).
pub(crate) const GUARD_HOLD_TICKS: u32 = 2;

/// [#2081] The feet over the next ticks with `keys` held for `hold` ticks, then let go: the body's velocity blends linearly from
/// `velocity` to the keys' target (`Kinematics::target_velocity` at speed level 1, the fastest a kit moves) over
/// `Kinematics::blend_ticks`, a new target starting a new blend from the velocity then, as the frozen blend does; `turn` once.
/// The ground plane only: no walls, no falls (the lip guard's), so a path may run through a wall: the safe side.
#[cfg(test)]
pub(crate) fn forecast(kin: &super::super::kin::Kinematics, feet: Vec3, velocity: [f32; 2], yaw: f32, turn: f32, keys: u32, hold: u32) -> Vec<Vec3> {
    const MOVE: u32 = super::super::key::FORWARD | super::super::key::BACK | super::super::key::LEFT | super::super::key::RIGHT | super::super::key::SPRINT;
    let blend = kin.blend_ticks.max(1);
    let mut at = feet;
    let mut points = vec![at];
    let (mut from, mut to, mut step) = (velocity, kin.target_velocity(keys, yaw + turn, 1.0), 0u32);
    for k in 0..blend + hold + 2 {
        if k == hold {
            let now = [from[0] + (to[0] - from[0]) * (step as f32 / blend as f32).min(1.0), from[1] + (to[1] - from[1]) * (step as f32 / blend as f32).min(1.0)];
            (from, to, step) = (now, kin.target_velocity(keys & !MOVE, yaw + turn, 1.0), 0);
        }
        step += 1;
        let t = (step as f32 / blend as f32).min(1.0);
        let v = [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t];
        at = Vec3::new(at.x + v[0] * super::super::kin::TICK_S, at.y, at.z + v[1] * super::super::kin::TICK_S);
        points.push(at);
    }
    points
}

/// [#2081] A trap the own-trap guard keeps out of: where, and the nearest the body's forecast may come ([`OWN_TRAP_CONTACT_M`] and
/// the margins of [`guard_discs`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GuardDisc {
    pub(super) at: Vec3,
    pub(super) contact: f32,
}

impl From<Vec3> for GuardDisc {
    /// The bare contact.
    fn from(at: Vec3) -> Self {
        Self { at, contact: OWN_TRAP_CONTACT_M }
    }
}

/// [#2081] Whether the path `points` from `feet` comes within its contact of a trap of `discs` while nearer it than `feet` are (a
/// body inside contact may leave). Each leg is tested against the traps on its own floor: a fall's landing on a trap below counts
/// (the bench's tdm s3: a placer walked off a 1.5 m ledge onto its trap), as the route's check reads its legs.
pub(crate) fn path_touches(points: &[Vec3], discs: &[GuardDisc], feet: Vec3) -> bool {
    discs.iter().any(|disc| {
        let on = |p: Vec3| (p.y - disc.at.y).abs() < OTHER_FLOOR_M;
        let now = if on(feet) { feet.distance_xz(disc.at) } else { f32::INFINITY };
        let nearest = match points {
            [one] => if on(*one) { one.distance_xz(disc.at) } else { f32::INFINITY },
            _ => points.windows(2).filter(|leg| on(leg[0]) || on(leg[1])).map(|leg| off_route_m(leg, disc.at)).fold(f32::INFINITY, f32::min),
        };
        nearest < disc.contact && nearest < now - 0.01
    })
}

/// [#2081] The margin for the reckoning's own error on a bot's feet by the age of its last world, metres: the drift lab's
/// (`bots::tests::drift_replay::drift_on_a_real_match`, build 8d9d1f606: the server's reckoning of each bot's body from each world
/// against the client's feet at the next) flat error P90, 0.128 m at 250 ms, 0.153 m at 500 ms, 0.230 m at 1,000 ms (12,074 /
/// 17,611 / 16,415 intervals of firing bots), between the rows on a line, held past the ends.
fn reckon_margin_m(age_ms: u32) -> f32 {
    const ROWS: [(f32, f32); 3] = [(250.0, 0.128), (500.0, 0.153), (1_000.0, 0.230)];
    let age = age_ms as f32;
    if age <= ROWS[0].0 {
        return ROWS[0].1;
    }
    for w in ROWS.windows(2) {
        let ((a0, m0), (a1, m1)) = (w[0], w[1]);
        if age <= a1 {
            return m0 + (m1 - m0) * (age - a0) / (a1 - a0);
        }
    }
    ROWS[2].1
}

/// [#2081] The margin for a trap no world shows yet, metres: the team's promise is the press's own landing, and the trap lies off it
/// by the bench's promise -> world offsets ([`super::trap_know::landing_offsets`]): their P99, 51 offsets of 8 plain matches
/// (Rudnya TDM and Batteries, 600 s; P90 0.30-0.34 m, P95 0.37-0.42 m, and the P99 of 51 their largest, 0.71 m). The world showed
/// the trap 250-2,000 ms after the release (P90 about 1 s), the window this margin stands for. The team's field shuts its floors
/// that much farther round a promised trap too (`TrapField::shut_promised_within`).
pub(super) const PROMISE_MARGIN_M: f32 = 0.71;

/// [#2081] The traps the guard keeps `bot` out of, with their contact: its team's field (each at the world's armed trap within the
/// promise match `match_m` as soon as a world shows it, [`BotState::world_armed`]; until then at the promise, with
/// [`PROMISE_MARGIN_M`]) and the traps it noticed (at the world's place), all with the reckoning's margin for the age of the bot's
/// last world `age_ms` ([`reckon_margin_m`]); not those in `skip`.
fn guard_discs(bot: &Bot, match_m: f32, age_ms: u32, skip: &[Vec3]) -> Vec<GuardDisc> {
    let reckon = reckon_margin_m(age_ms);
    let world = &bot.features.traps.world_armed;
    let team = bot.features.traps.field.discs().iter().map(|&d| {
        match world.iter().filter(|w| w.distance_xz(d) <= match_m && (w.y - d.y).abs() < OTHER_FLOOR_M).min_by(|a, b| a.distance_xz(d).total_cmp(&b.distance_xz(d))) {
            Some(&w) => GuardDisc { at: w, contact: OWN_TRAP_CONTACT_M + reckon },
            None => GuardDisc { at: d, contact: OWN_TRAP_CONTACT_M + reckon + PROMISE_MARGIN_M },
        }
    });
    let noticed = bot.features.traps.react.field().discs().iter().map(|&d| GuardDisc { at: d, contact: OWN_TRAP_CONTACT_M + reckon });
    team.chain(noticed).filter(|d| !skip.contains(&d.at)).collect()
}

/// Conservative horizontal distance upper bound (m) that [`super::body::stop_path`] (or [`forecast`])
/// can travel from `feet` over `kin.blend_ticks + GUARD_HOLD_TICKS + 2` ticks, accounting for the
/// client's one-tick input lag (`prev_keys` on `k = 0`) and capsule placement/step-out slack.
pub(super) fn guard_max_stop_m(kin: &super::super::kin::Kinematics, velocity: [f32; 2], prev_keys: u32, keys: u32) -> f32 {
    use mapdata::controller::speed::{Gait, Heading, Stance};
    const MOVE: u32 = super::super::key::FORWARD | super::super::key::BACK | super::super::key::LEFT | super::super::key::RIGHT | super::super::key::SPRINT;
    const SLACK_M: f32 = 0.5;
    let speed = velocity[0].hypot(velocity[1]);
    let steps = kin.blend_ticks + GUARD_HOLD_TICKS + 2;
    let any_move = (keys | prev_keys) & MOVE != 0;
    let top = if !any_move {
        speed
    } else {
        let any_sprint = super::super::kin::Kinematics::sprint_state(keys) || super::super::kin::Kinematics::sprint_state(prev_keys);
        let gait = if any_sprint {
            Gait::Sprint
        } else {
            Gait::Move { stance: Stance::Stand, heading: Heading::Forward, aiming: false }
        };
        let [la, ll] = kin.target_local(keys, 1.0);
        let [pa, pl] = kin.target_local(prev_keys, 1.0);
        speed
            .max(mapdata::controller::speed::cap(gait, 1.0))
            .max(la.hypot(ll))
            .max(pa.hypot(pl))
    };
    top * super::super::kin::TICK_S * steps as f32 + SLACK_M
}

/// The walk the own-trap guard judges: the body, the view's `turn` and the keys of its tick, the traps it must keep off, and whether
/// it is in a jump.
#[derive(Clone, Copy)]
pub(crate) struct GuardWalk<'a> {
    pub(crate) feet: Vec3,
    pub(crate) velocity: [f32; 2],
    pub(crate) yaw: f32,
    pub(crate) turn: f32,
    pub(crate) keys: u32,
    pub(crate) discs: &'a [GuardDisc],
    pub(crate) jumping: bool,
}

/// [#2081] The own-trap guard at the motor's last stage (after the lip guard, `drive/key_guards.rs`): the tick's keys `keys` (the view turns
/// `turn`) played forward by `path_of` (the body's stop forecast, `body::stop_path`; [`forecast`] on the ground plane in tests); keys whose path touches a trap of `discs` ([`path_touches`]) give way to the same without
/// sprint, without the side keys, without either, to no move key, or to the brake against the velocity, the first that does not
/// and that `allowed` lets stand (the lip guard's test: dodging a trap never steps a body off a ledge; the brake is that guard's own
/// last resort).
/// Every mover's keys pass it: the route walk, the fight's side step and weave, the step apart, unstick, a retreat's or a dodge's
/// steps, a sprint's carry past a route's end, a goal or hold point inside a disc. A jump (`jumping`: its press tick, its air time) is
/// left alone, its line-up is not: in the air over a trap is legal (the sensor is 0.2 m high), and its landing is a waypoint of the route, held to the
/// clearance by the route's check ([`own_trap_route`]). A push by a mate's body is not keys: not guarded.
#[cfg(test)]
pub(crate) fn own_trap_guard(
    walk: &GuardWalk<'_>,
    path_of: impl Fn(u32) -> Vec<Vec3>,
    allowed: impl FnMut(u32) -> bool,
) -> OwnTrapGuard {
    let max_stop_m = guard_max_stop_m(&super::super::kin::Kinematics::default(), walk.velocity, walk.keys, walk.keys);
    own_trap_guard_within(walk, path_of, allowed, max_stop_m)
}

fn own_trap_guard_within(
    walk: &GuardWalk<'_>,
    path_of: impl Fn(u32) -> Vec<Vec3>,
    mut allowed: impl FnMut(u32) -> bool,
    max_stop_m: f32,
) -> OwnTrapGuard {
    use super::super::key;
    let GuardWalk { feet, velocity, yaw, turn, keys, discs, jumping } = *walk;
    const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
    if jumping || discs.iter().all(|d| d.at.distance_xz(feet) > max_stop_m + d.contact) {
        return OwnTrapGuard::Clear;
    }
    let touches = |k: u32| path_touches(&path_of(k), discs, feet);
    if !touches(keys) {
        return OwnTrapGuard::Clear;
    }
    let walk = keys & !key::SPRINT;
    let straight = keys & !(key::LEFT | key::RIGHT);
    if let Some(k) = [walk, straight, straight & !key::SPRINT, keys & !MOVE].into_iter().filter(|&k| k != keys).find(|&k| !touches(k) && allowed(k)) {
        return OwnTrapGuard::Swapped(k);
    }
    let speed = velocity[0].hypot(velocity[1]);
    let brake = if speed > super::super::drive::LIP_GLIDE_MPS {
        let relative = super::super::kin::wrap(super::super::kin::yaw_of([-velocity[0], -velocity[1]]) - (yaw + turn));
        (keys & !MOVE) | super::super::motor::keys_toward(relative)
    } else {
        keys & !MOVE
    };
    OwnTrapGuard::Braked(brake)
}

/// [#2081] [`own_trap_guard`] on the tick's decision: the team's known traps (its field, with those only it knows) and the traps of
/// others it noticed (`trap_react`, a human mate's among them); a note and a count when it changes the keys.
#[cfg(test)]
#[allow(clippy::too_many_arguments, reason = "the test's entry: the tick's inputs as a test has them")]
pub(crate) fn guard_own_traps(
    bot: &mut Bot,
    keys: u32,
    turn: f32,
    me: &PlaceView,
    tuning: &super::super::tuning::Tuning,
    grid: &WalkGrid,
    mut allowed: impl FnMut(u32) -> bool,
    now: u32,
) -> Option<u32> {
    let here = grid.locate(me.feet, 1.5);
    guard_own_traps_at(bot, keys, turn, me, here, tuning, grid, |_, k| allowed(k), now)
}

#[allow(clippy::too_many_arguments, reason = "the tick's inputs, and the lip guard's test it hands the keys to")]
pub(crate) fn guard_own_traps_at(
    bot: &mut Bot,
    keys: u32,
    turn: f32,
    me: &PlaceView,
    here: Option<NodeId>,
    tuning: &super::super::tuning::Tuning,
    grid: &WalkGrid,
    mut allowed: impl FnMut(&mut Bot, u32) -> bool,
    now: u32,
) -> Option<u32> {
    #[cfg(test)]
    {
        bot.features.traps.guard_seen = Some((now, me.feet));
    }
    let kin = &tuning.kin;
    // A noticed trap its route jumps is left to the jump's run-up (`trap_react::jump_due` presses it 0.3-1.1 m before the trap,
    // where a run's stop forecast already touches it).
    let run_up = super::super::trap_react::run_up(bot, me, now, &tuning.traps.react);
    let discs = guard_discs(bot, 2.0 * super::super::trap_know::DEPLOY_M, me.known_at.saturating_sub(me.seen_at), &run_up);
    if discs.is_empty() {
        bot.features.traps.guard_stall = None;
        return None;
    }
    // The press's own tick, or a body in the jump's air time (`body::JUMP_AIR_MS`, the press gate's); a line-up and a press held
    // for its gate walk on the ground and are guarded (the bench's batt s2: a line-up walked a placer onto its trap).
    let airborne = bot.jumping.jump_watch.as_ref().is_some_and(|watch| now < watch.at + super::super::body::JUMP_AIR_MS);
    let jumping = keys & super::super::key::JUMP != 0 || airborne;
    let max_stop_m = guard_max_stop_m(kin, me.velocity, me.keys, keys);
    if jumping || discs.iter().all(|d| d.at.distance_xz(me.feet) > max_stop_m + d.contact) {
        bot.features.traps.guard_stall = None;
        return None;
    }
    // The body's own stop forecast, as the lip guard's (its kept controller, at speed level 1: the fastest a kit moves).
    let at = super::super::body::Estimate { kept: bot.reckoning.reckoned_kept, ..super::super::body::Estimate::of_view(me, here) };
    let stop = super::super::body::Stop { kin, level: 1.0, grid, planned: &[], hold: GUARD_HOLD_TICKS, margin: super::super::body::RECKONING_M };
    let path_of = |k: u32| super::super::body::stop_path(&at, k, turn, &stop);
    let guard = own_trap_guard_within(
        &GuardWalk { feet: me.feet, velocity: me.velocity, yaw: me.yaw, turn, keys, discs: &discs, jumping },
        path_of,
        |k| allowed(bot, k),
        max_stop_m,
    );
    // A route the guard holds at rest (no move key, the body slower than the lip guard's glide) past the longest think gap is one
    // the body cannot walk: it ends, and the noticed traps it ran into are shut for the bot's searches (the team's are already).
    const MOVE: u32 = super::super::key::FORWARD | super::super::key::BACK | super::super::key::LEFT | super::super::key::RIGHT | super::super::key::SPRINT;
    let at_rest = matches!(guard, OwnTrapGuard::Swapped(k) | OwnTrapGuard::Braked(k) if k & MOVE == 0) && me.speed() < super::super::drive::LIP_GLIDE_MPS;
    let fallback = on_fallback(bot);
    #[cfg(test)]
    {
        if at_rest && bot.routing.route.is_none() {
            own_trap_counts::bump(own_trap_counts::HELD_WITHOUT_ROUTE);
        }
        if fallback && !matches!(guard, OwnTrapGuard::Clear) {
            own_trap_counts::bump(own_trap_counts::GUARDED_ON_FALLBACK);
        }
        if fallback && at_rest {
            own_trap_counts::bump(own_trap_counts::HELD_ON_FALLBACK);
        }
    }
    let held = at_rest && bot.routing.route.is_some();
    bot.features.traps.guard_stall = if held { Some(bot.features.traps.guard_stall.unwrap_or(now)) } else { None };
    if let Some(since) = bot.features.traps.guard_stall.filter(|&since| now.saturating_sub(since) >= tuning.think.think_ms.1) {
        let path = path_of(keys);
        let touched: Vec<Vec3> = discs.iter().filter(|d| path_touches(&path, &[**d], me.feet)).map(|d| d.at).collect();
        // A fallback route held by a team trap waits and goes on: the wide search would find no way again (a new loop), and the
        // guard lets the walk on once the body is clear of contact. A noticed trap still ends it (it is shut for the next search).
        let team = bot.features.traps.field.clone();
        if fallback && touched.iter().all(|t| team.discs().contains(t)) {
            bot.features.traps.guard_stall = Some(now);
            #[cfg(test)]
            own_trap_counts::bump(own_trap_counts::FALLBACK_WAITED);
            return match guard {
                OwnTrapGuard::Clear => None,
                OwnTrapGuard::Swapped(k) | OwnTrapGuard::Braked(k) => Some(k),
            };
        }
        let shut = bot.features.traps.react.block(&touched, grid);
        bot.features.traps.guard_stall = None;
        bot.end_route(super::super::route_end::RouteEnd::TrapAhead, now);
        own_trap_note(bot, now, format!("the guard held the route at rest {} ms: ended, {shut} noticed trap(s) shut", now - since));
    }
    match guard {
        OwnTrapGuard::Clear => None,
        OwnTrapGuard::Swapped(k) | OwnTrapGuard::Braked(k) => {
            own_trap_note(bot, now, format!("the guard changed keys {keys:#x} to {k:#x}: they ran within contact of an own trap"));
            Some(k)
        }
    }
}
