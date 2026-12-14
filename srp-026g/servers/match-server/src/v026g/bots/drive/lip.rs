//! The lip guard's question: whether a tick's keys walk the body off a floor it should stay on ([`lip_guard_detail`]), asked of the stop
//! forecast; its watch over its own hold ([`LipWatch`]), its kept answer ([`LipMemo`]) and the falls it gave up on ([`GaveUpFall`]).

use super::lip_keys::PLANNED_DROP_M;
use super::route_rules::RouteProgressCache;
use super::super::{Bot, NodeId, PlaceView, Tactics, Tuning, Vec3, body, key, kin, motor};

/// The guard also looks this far on along the velocity (s) for a lip's floor.
const LIP_LOOK_S: f32 = 0.4;
/// A tick that changed the keys adds this to the [`LipWatch`] score, and one that did not takes 1 off.
pub(super) const LIP_HELD_SCORE: u8 = 3;
/// The score at which the guard gives a bot up for [`LIP_OFF_MS`].
pub(super) const LIP_GIVE_UP: u8 = 30;
const LIP_OFF_MS: u32 = 3_000;
/// [`Feel::lip_guard_full`]: a body with no move key held is still a glide to stop when it is faster than this (m/s).
pub(in crate::v026g::bots) const LIP_GLIDE_MPS: f32 = 0.5;
/// [`Feel::lip_guard_full`]: a bot the guard gave up is watched again when it has moved this far from where it was given up (m).
pub(super) const LIP_RESUME_M: f32 = 0.5;

#[cfg(test)]
thread_local! {
    /// The bench's reason for the lip guard's last verdict that the keys fall (`Probe::guard_why`): 1 the walk from the reckoned
    /// feet falls, 2 only the same walk a reckoning's error to a side falls ([`Feel::lip_guard_full`]'s sides), plus 2 when the lip
    /// was seen only on the floors about the reckoned feet (3, 4).
    pub(super) static GUARD_WHY: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    /// The floors the lip guard's last ask was made for (A269c): 0 a lip's, 1 only an open side's with a deep fall's route cost
    /// (`WalkGrid::near_fall`), 2 only an open side's with no route cost.
    pub(super) static GUARD_FLOOR: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The lip guard's watch over its own hold on a bot: a guard that keeps changing a bot's keys has stopped its
/// walk, not saved it (a bot braked at a rim it must turn at, again and again). The score rises with each
/// tick the keys are changed and falls with each that they are not; past [`LIP_GIVE_UP`] the guard leaves
/// the bot's keys alone for [`LIP_OFF_MS`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::v026g::bots) enum LipWatch {
    Watching(u8),
    /// Left off until this time (ms).
    Off(u32),
    /// [`Feel::lip_guard_full`]: given up at these feet with these keys held; watched again once the body has moved
    /// [`LIP_RESUME_M`] from them or holds other move keys. Asked for the glide of a stop meanwhile ([`LipMay::Glide`]).
    GaveUp { feet: Vec3, keys: u32 },
}

/// What the guard may do with a bot's keys this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LipMay {
    /// Change them.
    Keys,
    /// Only the keys of a tick with no move key held, the glide of a stop.
    Glide,
    /// Leave them.
    No,
}

impl Default for LipWatch {
    fn default() -> Self {
        Self::Watching(0)
    }
}

impl LipWatch {
    /// The watch after a tick's verdict at `time`; whether the guard may change the keys this tick.
    pub(super) fn after(self, guard: LipGuard, time: u32) -> (Self, bool) {
        match self {
            Self::Off(until) if time < until => (self, false),
            Self::Off(_) | Self::GaveUp { .. } => Self::Watching(0).after(guard, time),
            Self::Watching(score) => {
                let score = match guard {
                    LipGuard::Swapped(_) | LipGuard::Braked(_) => score.saturating_add(LIP_HELD_SCORE),
                    LipGuard::Doomed | LipGuard::Safe | LipGuard::Clear => score.saturating_sub(1),
                };
                if score >= LIP_GIVE_UP {
                    (Self::Off(time + LIP_OFF_MS), false)
                } else {
                    (Self::Watching(score), true)
                }
            }
        }
    }

    /// [`Self::after`] with [`Feel::lip_guard_full`]: the bot given up is not left for a timer but for where it is and what it
    /// presses (`feet`, `keys` now), and the guard may still change a tick with no move key.
    pub(super) fn after_full(self, guard: LipGuard, time: u32, feet: Vec3, keys: u32) -> (Self, LipMay) {
        const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
        let score = match self {
            Self::GaveUp { feet: at, keys: held } => {
                if feet.distance_xz(at) < LIP_RESUME_M && keys & MOVE == held & MOVE {
                    return (self, LipMay::Glide);
                }
                bench!(motor::counts::lip_gap(6));
                0
            }
            Self::Off(until) if time < until => return (self, LipMay::No),
            Self::Off(_) => 0,
            Self::Watching(score) => score,
        };
        let score = match guard {
            LipGuard::Swapped(_) | LipGuard::Braked(_) => score.saturating_add(LIP_HELD_SCORE),
            LipGuard::Doomed | LipGuard::Safe | LipGuard::Clear => score.saturating_sub(1),
        };
        if score >= LIP_GIVE_UP {
            bench!(motor::counts::lip_gap(5));
            (Self::GaveUp { feet, keys }, LipMay::Glide)
        } else {
            (Self::Watching(score), LipMay::Keys)
        }
    }
}

/// [gave-up fall] Route distance ahead of `feet` (m) that a given-up guard's fall may come down on and be the route's way
/// (replaces fixed leg count so 0.25 m stairs/ledges and 10 m pulled straights share the same spatial window).
pub(in crate::v026g::bots) const GAVE_UP_WAY_AHEAD_M: f32 = 3.0;

/// [gave-up fall] How far across a leg of the route the fall's end may be and be on it (m): the route's own line test's
/// [`body::RECKONING_M`] and the body's radius about it.
pub(in crate::v026g::bots) const GAVE_UP_WAY_M: f32 = 0.75;

/// [gave-up fall] How far under a stop forecast's end its landing is looked for (m).
const GAVE_UP_GROUND_M: f32 = 10.0;

/// [gave-up fall] Where a stop forecast that ends in the air comes down: the client walker's ground under its end (the forecast stops
/// mid-fall: at Mamayev Kurgan (90.8, 30.6, 121.4), 1.1 m under the feet at 248.85 s, with its ground 2.0 m under them), else its end.
pub(in crate::v026g::bots) fn gave_up_landing(grid: &mapdata::WalkGrid, end: Vec3) -> Vec3 {
    grid.walker_ground_below(end, end.y + 0.1, GAVE_UP_GROUND_M).map_or(end, |y| Vec3::new(end.x, y, end.z))
}

/// [gave-up fall] What a given-up guard does with a walk the full guard would change ([`fall_after_give_up`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum GaveUpFall {
    /// The asked keys' own forecast stays up: the walk is left alone.
    Up,
    /// It falls, but comes down on the route's way ahead: the walk is left alone.
    OnTheWay,
    /// It falls off the route's way: these keys instead (a swap or the brake).
    Changed(LipGuard),
}

/// [gave-up fall] A given-up guard's answer (`LipWatch::GaveUp`) to a walk the full guard would change: the asked keys' own forecast
/// alone, from the body the full guard starts from (the plain guard: no side bodies, no floors about the feet, no glide). Where it
/// falls and its end is not on the route's way (`on_way`: a floor the route walks to within its next legs, not one under them), its
/// brake or the first slower or straighter keys that stay up; else, and where nothing keeps the body up, the walk is left alone:
/// the give-up stops the guard steering a bot it keeps turning at a rim, not stopping a walk off it. Mamayev Kurgan (90.6, 31.6,
/// 120.3), 7e0eb5b0 bot 10: given up at 248.55 s after holding the keys 9 ticks, the motor's forward + sprint went out 7 ticks the
/// guard would have changed on 6 (the reckoning replayed on the recorded worlds and keys), and the body went 2.5 m over the rim, off
/// its route's way (its route went west, the fall east). The team-0 spawn rim of level_01 (81.5, 19.6, 42.4): the crouched walk
/// down it is the route's (the #2918 gate held it there 1.5 s).
#[allow(clippy::too_many_arguments)]
pub(super) fn fall_after_give_up_of(
    plain: LipGuard,
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    here: Option<NodeId>,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
    cached_path: Option<&[Vec3]>,
    on_way: impl Fn(Vec3) -> bool,
) -> GaveUpFall {
    match plain {
        changed @ (LipGuard::Swapped(_) | LipGuard::Braked(_)) => {
            let owned_path;
            let path = match cached_path {
                Some(path) => path,
                None => {
                    let view = body::Estimate { kept, ..body::Estimate::of_view(me, here) };
                    let (at, level) = client.unwrap_or((view, 1.0));
                    let stop = body::Stop { kin, level, grid, planned, hold, margin };
                    owned_path = body::stop_path(&at, keys, turn, &stop);
                    &owned_path
                }
            };
            match path.last() {
                Some(&end) if on_way(gave_up_landing(grid, end)) => GaveUpFall::OnTheWay,
                _ => GaveUpFall::Changed(changed),
            }
        }
        LipGuard::Clear | LipGuard::Safe | LipGuard::Doomed => GaveUpFall::Up,
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn fall_after_give_up(
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
    on_way: impl Fn(Vec3) -> bool,
) -> GaveUpFall {
    let here = grid.locate(me.feet, 1.5);
    let plain = lip_guard_with_node(grid, kin, me, here, turn, keys, planned, hold, false, kept, margin, client);
    fall_after_give_up_of(plain, grid, kin, me, here, turn, keys, planned, hold, kept, margin, client, None, on_way)
}

/// [lip client] The bot's client reckoned estimate and its speed level, where its reckoning keeps a client body (`Bot::reckoned`):
/// what the lip guard's forecast starts from.
pub(super) fn client_estimate(bot: &Bot) -> Option<(body::Estimate, f32)> {
    bot.reckoning.reckoned.filter(|(at, _)| at.client.is_some())
}

/// [lip client] The lip guard's forecasts by the body they started from: the client's, or the view (the match-end line).
pub(crate) mod lip_client {
    use super::super::super::counters::here;

    pub(crate) fn count(client: bool) {
        here(|c| c.lip_client[if client { 0 } else { 1 }].add(1));
    }
}

/// [A388 step 2b] Everything [`lip_guard_with`] reads that changes within a match, bit for bit: the view's feet, velocity, yaw
/// and keys, the tick's turn and keys, the route's drop landings, the hold and the full guard (`pitch` and `kick` are never read
/// by the stop forecast and are excluded so aiming/recoil does not bust the memo cache; the grid and the tuning are the match's;
/// the forecast reads no time while no jump is under way, and none is in a forecast of keys without the jump). The same ask gets
/// the same answer, so a memo of the last one changes no decision.
/// [M7] The route's drop landings, which it reads too, are compared by [`LipMemo::answer`] against its own kept copy (no copy an ask).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LipAsk {
    pub(super) feet: [u32; 3],
    pub(super) velocity: [u32; 2],
    pub(super) yaw: u32,
    pub(super) view_keys: u32,
    pub(super) turn: u32,
    pub(super) keys: u32,
    pub(super) hold: u32,
    pub(super) full: bool,
    /// [A388 step 2b] The reckoning's kept controller the forecast starts from (compared field by field).
    pub(super) kept: Option<body::KeptBody>,
    /// [fix-lip] The stop forecast's margin ([`body::Stop::margin`]).
    pub(super) margin: u32,
    /// [lip client] The client reckoned estimate the centre forecast starts from, and its speed level (none: the view's).
    pub(super) client: Option<(body::Estimate, u32)>,
}

impl LipAsk {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn of(me: &PlaceView, turn: f32, keys: u32, hold: u32, full: bool, kept: Option<body::KeptBody>, margin: f32, client: Option<(body::Estimate, f32)>) -> Self {
        Self {
            feet: point_bits(me.feet),
            velocity: [me.velocity[0].to_bits(), me.velocity[1].to_bits()],
            yaw: me.yaw.to_bits(),
            view_keys: me.keys,
            turn: turn.to_bits(),
            keys,
            hold,
            full,
            kept,
            margin: margin.to_bits(),
            // [lip client memo] The forecast reads no time while no jump is under way (no clip arc, the client's body not flying, no
            // press due, `air_until` 0), and never reads `pitch` or `kick` (aiming/recoil): zero them in the key.
            client: client.map(|(at, level)| {
                let timeless = !at.in_jump() && at.air_until == 0;
                (body::Estimate { time: if timeless { 0 } else { at.time }, pitch: 0.0, kick: 0.0, ..at }, level.to_bits())
            }),
        }
    }
}

/// Output of [`lip_guard_detail`], carrying the plain-centre fall and side-body facts so
/// `guard_keys_at`'s given-up check can reuse them without re-running `lip_guard_with(..., full: false, ...)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LipOutcome {
    pub(super) guard: LipGuard,
    /// True when the body was on a plain lip (`plain == true`) and the asked keys' centre forecast failed.
    pub(super) plain_falls: bool,
    /// True when at least one side body was evaluated (`full && speed > 0.3` with a located side floor).
    pub(super) has_sides: bool,
}

/// [M2] The lip guard's key sets not played again within one ask (a repeat of the replacement list; the match-end
/// line).
pub(in crate::v026g::bots) mod lip_repeats {
    use super::super::super::counters::here;

    pub(crate) fn skipped() {
        here(|c| c.lip_repeats.add(1));
    }

    pub(crate) fn take() -> u64 {
        here(|c| c.lip_repeats.take())
    }
}

/// A point's bits, x, y, z.
fn point_bits(v: Vec3) -> [u32; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

/// [A388 step 2b] A bot's last lip guard forecast and its ask ([`LipAsk`]), and the match's counts: forecasts asked anew, and the
/// same ask's answer used again (the log's match-end line). A body standing or pushing at a lip asks the same each tick.
#[derive(Clone, Debug, Default)]
pub(in crate::v026g::bots) struct LipMemo {
    last: Option<(LipAsk, LipOutcome)>,
    /// [M7] The last ask's route drop landings, bit for bit (part of the ask; the buffer is kept between asks).
    planned: Vec<[u32; 3]>,
    /// The bench's reasons the forecast left (`GUARD_WHY`, `GUARD_FLOOR`), put back with a reused answer.
    #[cfg(test)]
    why: (u8, usize),
    pub(in crate::v026g::bots) asked: u32,
    pub(in crate::v026g::bots) reused: u32,
}

impl LipMemo {
    /// The answer to `ask` with the route's drop landings `planned`: the last one when it was the same ask, else `forecast`'s (kept
    /// for the next).
    pub(super) fn answer(&mut self, ask: LipAsk, planned: &[Vec3], forecast: impl FnOnce() -> LipOutcome) -> LipOutcome {
        let same_planned = self.planned.len() == planned.len() && self.planned.iter().zip(planned).all(|(a, &b)| *a == point_bits(b));
        if let Some((last, outcome)) = &self.last
            && *last == ask
            && same_planned
        {
            self.reused += 1;
            #[cfg(test)]
            {
                GUARD_WHY.set(self.why.0);
                GUARD_FLOOR.set(self.why.1);
            }
            return *outcome;
        }
        self.asked += 1;
        let outcome = forecast();
        #[cfg(test)]
        {
            self.why = (GUARD_WHY.get(), GUARD_FLOOR.get());
        }
        self.last = Some((ask, outcome));
        if !same_planned {
            self.planned.clear();
            self.planned.extend(planned.iter().map(|&p| point_bits(p)));
        }
        outcome
    }
}

/// What the lip guard made of a tick's keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::v026g::bots) enum LipGuard {
    /// Not on a lip's floors, nor about to be: the keys as they are.
    Clear,
    /// The keys stop on the floor.
    Safe,
    /// These keys instead stop on the floor.
    Swapped(u32),
    /// None stops on the floor: these brake hardest.
    Braked(u32),
    /// None stops on the floor, and the body has no speed to brake.
    Doomed,
}

/// The lip guard: the keys `keys` of a tick (the view turns `turn` radians), played forward over the body
/// model to a stop ([`body::stays_up`]). Those that carry the body off a lip's floor, the walk's own
/// diagonal, a side step, the eight-way keys of a walk that aims, give way to the same without the side keys,
/// to none, or to the brake against the velocity, whichever stops on the floor first. `planned`: the landings
/// of the drops the route makes (a fall there is the route's). Every unplanned fall of the bench was off a
/// lip (`WalkGrid::near_lip`), with the keys pushing the body over or its glide carrying it.
#[cfg(test)]
pub(super) fn lip_guard(grid: &mapdata::WalkGrid, kin: &kin::Kinematics, me: &PlaceView, turn: f32, keys: u32, planned: &[Vec3], hold: u32) -> LipGuard {
    lip_guard_with(grid, kin, me, turn, keys, planned, hold, false, None, body::RECKONING_M, None)
}

/// The lip guard with the three gaps closed when `full` ([`Feel::lip_guard_full`]): a body with no move key held that still
/// glides is asked too (its stop is played, the brake against the velocity the way out); the floors [`body::RECKONING_M`]
/// about the reckoned feet count for a lip's floors (the reckoned floor may be off the lip's band while the body is on it); and a
/// walk is held when the same stop from the feet [`body::RECKONING_M`] to either side, where there is a floor, would fall.
/// `kept`: the reckoning's kept controller at the view's feet ([`body::Estimate::kept`]), which the forecast starts from (the client's
/// height on the rim and its crouch: the exe review of #1892); none: a standing body placed at the feet. `margin`: how far on along
/// its way the same stop must not fall either ([`body::Stop::margin`]: the bot's measured [`body::MeasuredError::margin_m`]).
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(in crate::v026g::bots) fn lip_guard_with(
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    full: bool,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
) -> LipGuard {
    let here = grid.locate(me.feet, 1.5);
    lip_guard_with_node(grid, kin, me, here, turn, keys, planned, hold, full, kept, margin, client)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lip_guard_with_node(
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    node: Option<NodeId>,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    full: bool,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
) -> LipGuard {
    lip_guard_detail(grid, kin, me, node, turn, keys, planned, hold, full, kept, margin, client).guard
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lip_guard_detail(
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    node: Option<NodeId>,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    full: bool,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
) -> LipOutcome {
    const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
    let clear = LipOutcome { guard: LipGuard::Clear, plain_falls: false, has_sides: false };
    let speed = me.velocity[0].hypot(me.velocity[1]);
    // On a lip's floors, or about to be (the glide of a stop is a stride or more).
    let ahead = Vec3::new(me.feet.x + me.velocity[0] * LIP_LOOK_S, me.feet.y, me.feet.z + me.velocity[1] * LIP_LOOK_S);
    let on_lip = |node: Option<NodeId>| node.is_some_and(|node| grid.near_lip(node) || grid.is_lip(node));
    let glide = full && keys & MOVE == 0 && speed > LIP_GLIDE_MPS;
    if (keys & MOVE == 0 && !glide) || hold == 0 {
        return clear;
    }
    let ahead_node = (!on_lip(node)).then(|| grid.locate(ahead, 1.0)).flatten();
    let plain = on_lip(node) || on_lip(ahead_node);
    // The floors about the reckoned feet: the body is up to the reckoning's error from them.
    let about = full
        && !plain
        && [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .iter()
            .any(|&(dx, dz)| on_lip(grid.locate(Vec3::new(me.feet.x + dx * body::RECKONING_M, me.feet.y, me.feet.z + dz * body::RECKONING_M), 1.0)));
    if !(plain || about) {
        return clear;
    }
    #[cfg(test)]
    {
        if glide {
            motor::counts::lip_gap(0);
        } else if about {
            motor::counts::lip_gap(2);
        }
        GUARD_FLOOR.set(0);
    }
    // [lip client] The centre forecast starts from the bot's client reckoned body at its own level where it has one (the client's
    // body is the exe's: the exe replays of 2026-11-26), else from the view. The side bodies are the view's, moved a reckoning's
    // error across (a client body cannot be moved so).
    let view = body::Estimate { kept, ..body::Estimate::of_view(me, node) };
    let (at, level) = client.unwrap_or((view, 1.0));
    lip_client::count(client.is_some());
    let stop = body::Stop { kin, level, grid, planned, hold, margin };
    // The same body a reckoning's error to either side, where the floor is (across the way it goes).
    // [M7] Two at most, in an array (no Vec an ask): the same estimates in the same order.
    let sides: [Option<body::Estimate>; 2] = if full && speed > 0.3 {
        let (ux, uz) = (me.velocity[0] / speed, me.velocity[1] / speed);
        [(-uz, ux), (uz, -ux)].map(|(px, pz)| {
            let feet = Vec3::new(me.feet.x + px * body::RECKONING_M, me.feet.y, me.feet.z + pz * body::RECKONING_M);
            let node = grid.locate(feet, 0.5)?;
            Some(body::Estimate { feet, node: Some(node), kept: None, ..view })
        })
    } else {
        [None, None]
    };
    let has_sides = sides[0].is_some() || sides[1].is_some();
    // Hoist step `k = 0` once per body (`StopStep0`): `ClientBody::tick` is 1 input behind so `k = 0`
    // depends only on `(at.keys, at.yaw)` and fails fast across all 6 candidate `tries`.
    let centre0 = body::StopStep0::of(&at, &stop);
    let mut side0: [Option<body::StopStep0>; 2] = [None, None];
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum SideResult {
        Up,
        Fails,
        /// A side body failed on step `k = 0` (independent of candidate keys): no try can pass.
        AlwaysFails,
    }
    let mut sides_up = |k: u32| -> SideResult {
        for idx in 0..2 {
            let Some(ref side) = sides[idx] else { continue };
            let prepared = side0[idx].get_or_insert_with(|| body::StopStep0::of(side, &stop));
            if prepared.failed() {
                return SideResult::AlwaysFails;
            }
            if !prepared.stays_up(k, turn, &stop) {
                return SideResult::Fails;
            }
        }
        SideResult::Up
    };
    // [M2] The asked keys' centre forecast, played once: the sides are played only when it stays up (as `up` does), and the
    // test-only `sides_only` count below reads it rather than playing it again.
    let centre_up = !centre0.failed() && centre0.stays_up(keys, turn, &stop);
    let initial_sides = if centre_up { sides_up(keys) } else { SideResult::Fails };
    let guard = {
        if centre_up && initial_sides == SideResult::Up {
            LipGuard::Safe
        } else {
            #[cfg(test)]
            let sides_only = full && centre_up;
            #[cfg(test)]
            if sides_only {
                motor::counts::lip_gap(4);
            }
            bench!(GUARD_WHY.set(1 + u8::from(sides_only) + 2 * u8::from(about)));
            let brake = (speed > 0.5).then(|| {
                let relative = kin::wrap(kin::yaw_of([-me.velocity[0], -me.velocity[1]]) - (me.yaw + turn));
                (keys & !MOVE) | motor::keys_toward(relative)
            });
            // If centre or a side already failed at `k = 0`, no candidate key set can stay up.
            let found = if centre0.failed() || initial_sides == SideResult::AlwaysFails {
                None
            } else {
                // The same walk slower (no sprint, then crouched), then without the side keys, then none, then the brake.
                let walk = keys & !key::SPRINT;
                let straight = keys & !(key::LEFT | key::RIGHT);
                // [M2] A key set the list gave before is not played again: `up` is a function of the keys alone within one ask, and an
                // earlier one was not up (the search stops at the first that is). The list repeats some (with no side key held,
                // `straight == keys` and `(straight & !SPRINT) | CROUCH == walk | CROUCH`; the brake may be any of them).
                let tries = [Some(walk), Some(walk | key::CROUCH), Some(straight), Some((straight & !key::SPRINT) | key::CROUCH), Some(keys & !MOVE), brake];
                let mut found = None;
                for (i, &k) in tries.iter().enumerate() {
                    let Some(k) = k.filter(|&k| k != keys) else { continue };
                    if tries[..i].contains(&Some(k)) {
                        lip_repeats::skipped();
                        continue;
                    }
                    if !centre0.stays_up(k, turn, &stop) {
                        continue;
                    }
                    match sides_up(k) {
                        SideResult::Up => {
                            found = Some(k);
                            break;
                        }
                        SideResult::Fails => {}
                        SideResult::AlwaysFails => break,
                    }
                }
                found
            };
            match (found, brake) {
                (Some(found), _) => LipGuard::Swapped(found),
                (None, Some(brake)) => LipGuard::Braked(brake),
                (None, None) => LipGuard::Doomed,
            }
        }
    };
    #[cfg(test)]
    if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) {
        if glide {
            motor::counts::lip_gap(1);
        } else if about {
            motor::counts::lip_gap(3);
        }
    }
    LipOutcome { guard, plain_falls: plain && !centre_up, has_sides }
}

/// [#2081] Whether keys stay up by the lip guard's own test ([`lip_guard_with`], with the inputs [`guard_keys`] gives it): for the
/// own-trap guard's replacement keys. Always with the lip guard off (`Feel::lip_guard_ticks` 0).
/// Computed lazily so ticks where the own-trap guard is clear (~99.9%) skip `route.progress` and `Vec<Vec3>` allocation.
pub(super) fn lip_ok_of<'a>(
    me: &'a PlaceView,
    here: Option<NodeId>,
    tactics: &'a Tactics,
    tuning: &'a Tuning,
    turn: f32,
    route_prog: &'a mut RouteProgressCache,
) -> impl FnMut(&mut Bot, u32) -> bool + use<'a> {
    let mut planned: Option<Vec<Vec3>> = None;
    move |bot: &mut Bot, keys: u32| {
        let hold = bot.motor.feel.lip_guard_ticks;
        if hold == 0 {
            return true;
        }
        let planned = planned.get_or_insert_with(|| {
            bot.routing.route.as_mut().map_or_else(Vec::new, |(route, _)| {
                let (walked, _) = route_prog.of(route, me.feet);
                route.drop_landings(walked, PLANNED_DROP_M)
            })
        });
        let full = true;
        let kept = bot.reckoning.reckoned_kept;
        let client = client_estimate(bot);
        let margin = bot.reckoning.reckon_error.margin_m(me.speed());
        matches!(
            lip_guard_with_node(&tactics.world.grid, &tuning.kin, me, here, turn, keys, planned, hold, full, kept, margin, client),
            LipGuard::Clear | LipGuard::Safe
        )
    }
}
