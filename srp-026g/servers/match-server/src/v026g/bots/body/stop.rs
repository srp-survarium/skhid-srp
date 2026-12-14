//! Where the body stops if the keys are let go now, and whether that stays up on the floor ([`stays_up`], [`stop_path`]).

use mapdata::{NodeId, Vec3, WalkGrid};
use survarium::v026g::match_msgs::TICK_MS;

use super::super::kin::Kinematics;
use super::{Estimate, JumpGate, LOCATE_M, MOVE_KEYS, Role, Tick};
use super::advance::{Moved, StepWorld, advance, advance_finish, advance_move};
use super::counters::{lip_fixpoint, margin_walk_offs};
use super::kept::WALKER_GROUND_OVER_M;
use super::slide::{WalkOffs, slide_edge, under_edge};

/// [lip client rest] The stop's start height over which the client's body is put at a margin point ([`client_rest_at`]), m: the exe
/// rig's put (body-physics' lipray-v1 and the rest test: the port's body at rest equals the exe's to the millimetre on 13 of 13).
pub(super) const REST_PUT_OVER_M: f32 = 0.05;

/// [lip client rest] Where the client's own body comes to rest put at `at`'s place at the height `top` + [`REST_PUT_OVER_M`]
/// (`ClientBody::at_rest_or_wedged` on the grid's walker: its capsule, the client's ground rule); none when it does not come to rest (it falls
/// on, or is held still off the ground) or the grid keeps no client walker. Where the walker-ground ray down the body's axis finds no ground, this says whether the
/// body stands there all the same: on a rim past which the axis looks into the gap, on a face too steep for the ray's normal test
/// with ground about it, or on ground over the ray's start (exe-checked, 13 points, 2026-11-26).
///
/// [lip client rest cache] The rest is made at the point snapped to [`REST_SNAP_M`] (its place and `top`), on a hit and on a miss alike,
/// so the answer depends only on the snapped key: the cache ([`REST_CACHE`]) only keeps the answer for the next ask of that key. A rest
/// depends on the grid's shapes alone, so a grid's answers stay valid for as long as it lives.
pub(crate) fn client_rest_at(grid: &WalkGrid, at: Vec3, top: f32) -> Option<Vec3> {
    if !grid.has_client_walker() {
        return None;
    }
    let snap = |v: f32| (v / REST_SNAP_M).round() as i32;
    let ends = |n: usize| grid.position(n as NodeId).to_array().map(f32::to_bits);
    let id = (std::ptr::from_ref(grid) as usize, grid.len(), ends(0), ends(grid.len().saturating_sub(1)));
    let key = (id, snap(at.x), snap(at.z), snap(top));
    if let Some(rest) = REST_CACHE.with_borrow(|c| c.get(&key).copied()) {
        margin_walk_offs::rest_hit();
        return rest;
    }
    let back = |k: i32| k as f32 * REST_SNAP_M;
    let feet = Vec3::new(back(key.1), back(key.3) + REST_PUT_OVER_M - client_body::PUT_OVER_M, back(key.2));
    let started = std::time::Instant::now();
    let end = client_body::ClientBody::at_rest_or_wedged(&super::super::client_walker::GridWalker(grid), feet, 0.0);
    if end == client_body::RestEnd::Held {
        margin_walk_offs::rest_held();
    }
    let rest = end.body().map(|b| b.feet());
    margin_walk_offs::rest_made(started.elapsed());
    REST_CACHE.with_borrow_mut(|c| {
        if c.len() >= REST_CACHE_MAX {
            c.clear();
        }
        c.insert(key, rest);
    });
    rest
}

/// [lip client rest cache] The lattice the rest points are snapped to, m: a point moves 3.5 cm at most, against the margin's 0.3 m.
const REST_SNAP_M: f32 = 0.05;

/// [lip client rest cache] At most this many answers a thread; then the cache starts again (the answers are the same either way).
const REST_CACHE_MAX: usize = 1 << 18;

thread_local! {
    /// [lip client rest cache] The rests made on this thread, by the grid (its address, floors, and its first and last floors' places,
    /// bit for bit: another grid at a freed one's address does not match) and the snapped x, z and top. [`clear_rests`] empties it
    /// when the last bot match on this thread ends (`SearchMemory::drop`), not on every match start.
    #[allow(clippy::type_complexity)]
    static REST_CACHE: std::cell::RefCell<std::collections::HashMap<((usize, usize, [u32; 3], [u32; 3]), i32, i32, i32), Option<Vec3>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// [lip client rest cache] Empties this thread's cache of rests ([`client_rest_at`]) and frees its buffer,
/// returning how many entries were held. Called when the thread's last match with bots ends (`SearchMemory::drop`).
pub(crate) fn clear_rests() -> usize {
    REST_CACHE.with_borrow_mut(|c| std::mem::take(c).len())
}

#[cfg(test)]
pub(crate) fn rest_cache_len() -> usize {
    REST_CACHE.with_borrow(std::collections::HashMap::len)
}

/// A fall within this of a landing of the route's own drops (m) is planned.
pub(crate) const PLANNED_LANDING_M: f32 = 1.0;

/// What the stop check [`stays_up`] plays the body over: its movement model and speed level, the grid, the
/// landings of the route's own drops, and the ticks the keys count held.
#[derive(Clone, Copy)]
pub(crate) struct Stop<'a> {
    pub(crate) kin: &'a Kinematics,
    pub(crate) level: f32,
    pub(crate) grid: &'a WalkGrid,
    pub(crate) planned: &'a [Vec3],
    pub(crate) hold: u32,
    /// How far on along its way the same stop must not fall either (m): [`RECKONING_M`], or the lip guard's measured
    /// [`MeasuredError::margin_m`].
    pub(crate) margin: f32,
}

/// Whether the body `at` that holds `keys` for the next tick (turning `turn` radians) and then lets go keeps up: no
/// step of its slide, over the blend to a stop, goes down a ledge of a lip's height ([`mapdata::grid::LIP_DROP_M`]) off
/// the floor it stands on. A body does not stop at once (the blend of [`Kinematics::blend_ticks`]): a key
/// pressed at a rim carries it a stride on, so the check plays the stop, not the step.
#[cfg(test)]
pub(crate) fn stays_up(at: &Estimate, keys: u32, turn: f32, stop: &Stop) -> bool {
    let up = stays_up_with(at, keys, turn, stop, Fixpoint::Ends);
    // [lip fixpoint] TEST ONLY with `SRP_BENCH_LIP_DUAL`: the same forecast played whole, the answers compared.
    #[cfg(test)]
    if super::super::tests::bench_settings().flag("SRP_BENCH_LIP_DUAL") {
        lip_fixpoint::dual(up == stays_up_with(at, keys, turn, stop, Fixpoint::PlayedOn));
    }
    up
}

/// [lip fixpoint] Whether [`stays_up`] ends at its body's fixpoint, or plays every step (the dual run's).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fixpoint {
    Ends,
    #[cfg_attr(not(test), allow(dead_code))]
    PlayedOn,
}

/// One body after step `k = 0` of a stop forecast ([`stays_up`]): `ClientBody::tick` (and the lattice's
/// `StepInput::Previous`) is one input behind the estimate's ticks, so step `k = 0`'s body move and
/// fall/margin checks depend only on the body's current state `(at.keys, at.yaw, ...)` and not on the
/// tick's candidate `(keys, turn)`. Hoisting `k = 0` once per body avoids repeating it across all
/// candidate key sets and lets callers fail-fast when `k = 0` already falls.
pub(crate) struct StopStep0 {
    before: Estimate,
    /// `None` when step `k = 0` already failed the fall or margin check (every `(keys, turn)` fails).
    stepped: Option<Moved>,
    top: f32,
    steps: u32,
}

impl StopStep0 {
    /// Plays step `k = 0` of `at`'s stop forecast once under `stop`.
    pub(crate) fn of(at: &Estimate, stop: &Stop) -> Self {
        let _sweep_memo = mapdata::controller::sweep_memo::On::new();
        let Stop { kin, level, grid, planned, hold, margin: margin_m } = *stop;
        let before = at.landed(grid);
        let top = before.feet.y;
        let steps = kin.blend_ticks + hold + 2;
        if steps == 0 {
            return Self { before, stepped: Some(Moved { at: before, started: before.feet, client_walker: false }), top, steps };
        }
        let mut stepped = advance_move(before, 1, false, &StepWorld::forecast(kin, level, grid), Role::Forecast);
        let ok = stays_up_step_ok(&mut stepped.at, top, grid, planned, margin_m);
        Self { before, stepped: ok.then_some(stepped), top, steps }
    }

    /// Whether step `k = 0` already failed: every candidate `(keys, turn)` returns `false`.
    pub(crate) fn failed(&self) -> bool {
        self.stepped.is_none()
    }

    /// Continues the stop forecast from the hoisted `k = 0` step for candidate `(keys, turn)`.
    pub(crate) fn stays_up(&self, keys: u32, turn: f32, stop: &Stop) -> bool {
        let up = self.stays_up_with(keys, turn, stop, Fixpoint::Ends);
        #[cfg(test)]
        if super::super::tests::bench_settings().flag("SRP_BENCH_LIP_DUAL") {
            lip_fixpoint::dual(up == self.stays_up_with(keys, turn, stop, Fixpoint::PlayedOn));
        }
        up
    }

    fn stays_up_with(&self, keys: u32, turn: f32, stop: &Stop, fixpoint: Fixpoint) -> bool {
        let Some(stepped) = self.stepped else {
            return false;
        };
        if self.steps == 0 {
            return true;
        }
        let _sweep_memo = mapdata::controller::sweep_memo::On::new();
        let Stop { kin, level, grid, planned, hold, margin: margin_m } = *stop;
        let over = StepWorld::forecast(kin, level, grid);
        let (held0, turn0) = if hold > 0 { (keys, turn) } else { (keys & !MOVE_KEYS, 0.0) };
        let tick0 = Tick {
            time: self.before.time + TICK_MS,
            keys: held0,
            turn: (turn0, 0.0),
            kick: 0.0,
            jump: JumpGate::Open,
            legs_broken: false,
        };
        let mut at = advance_finish(stepped, tick0, 1, &over, Role::Forecast, false);
        if fixpoint == Fixpoint::Ends && hold == 0 && self.before.same_bits_but_time(&at) {
            lip_fixpoint::ended(self.steps - 1);
            return true;
        }
        for k in 1..self.steps {
            let (held, turn) = if k < hold { (keys, 0.0) } else { (keys & !MOVE_KEYS, 0.0) };
            let before = at;
            at = advance(
                at,
                Tick { time: at.time + TICK_MS, keys: held, turn: (turn, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false },
                &over,
                Role::Forecast,
                false,
            );
            let settled = fixpoint == Fixpoint::Ends && k >= hold && before.same_bits_but_time(&at);
            if !stays_up_step_ok(&mut at, self.top, grid, planned, margin_m) {
                return false;
            }
            if settled {
                lip_fixpoint::ended(self.steps - k - 1);
                return true;
            }
        }
        true
    }
}

/// Checks one step of [`stays_up_with`] / [`StopStep0`]: the feet fall check and, when moving with
/// a positive margin, the margin slide and walker-ground checks. Short-circuits `falls(margin)`
/// and checks the 4x4 grid `under_edge` before casting a `walker_ground_below` BVH ray.
fn stays_up_step_ok(at: &mut Estimate, top: f32, grid: &WalkGrid, planned: &[Vec3], margin_m: f32) -> bool {
    // A fall that lands where the route drops is the route's.
    let falls = |feet: Vec3| top - feet.y >= mapdata::grid::LIP_DROP_M && !planned.iter().any(|landing| landing.distance_xz(feet) <= PLANNED_LANDING_M);
    if falls(at.feet) {
        return false;
    }
    // The body is not exactly where it is reckoned (a world's lateness, a ping's jitter): the same stop
    // from [`Stop::margin`] further on along its way must not fall either (at the body's own edge, [`slide_edge`]).
    let speed = at.velocity[0].hypot(at.velocity[1]);
    if speed > 0.3 && margin_m > 0.0 {
        if at.client.is_some() {
            at.node = grid.locate(at.feet, LOCATE_M).or(at.node);
        }
        if let Some(node) = at.node {
            let to = Vec3::new(
                at.feet.x + at.velocity[0] / speed * margin_m,
                at.feet.y,
                at.feet.z + at.velocity[1] / speed * margin_m,
            );
            let (_, margin, _) = slide_edge(grid, node, at.feet, to, WalkOffs::Landings);
            if falls(margin) {
                margin_walk_offs::count(false);
                return false;
            }
            // [A388 step 2b, the exe review of #1892] At a ledge the grid holds the margin point up to 0.435 m past a floor's centre
            // while the client's body leaves 0.18-0.25 m past the rim: the margin point is off its floor where the client's walker
            // has no ground within a step under it and a floor lies below (the same two tests as a reckoned step's,
            // [`kept_off_ground`]): at most 0.25 m early, the safe side.
            // Check the cheap 4x4 grid lookup `under_edge` and `falls(landing)` BEFORE the BVH raycast
            // `walker_ground_below`: bit-exact, skips ~80-90% of BVH raycasts on non-edge margin points.
            let walks_off = if !grid.has_client_walker() {
                margin_walk_offs::no_walker();
                false
            } else {
                let step = grid.body().step;
                let margin_top = Vec3::new(margin.x, top, margin.z);
                match under_edge(grid, margin_top, top, top - step) {
                    Some(down) => {
                        let landing = Vec3::new(margin.x, grid.position(down).y, margin.z);
                        falls(landing)
                            && grid.walker_ground_below(margin_top, top + WALKER_GROUND_OVER_M, WALKER_GROUND_OVER_M + step).is_none()
                            // [lip client rest] The axis ray's walk-off stands only where the client's own body at rest there
                            // comes down a lip's height too (or does not come to rest): its capsule stands on ground the ray misses.
                            && match client_rest_at(grid, margin, top) {
                                Some(rest) => {
                                    let off = falls(rest);
                                    if !off {
                                        margin_walk_offs::refused();
                                    }
                                    off
                                }
                                None => true,
                            }
                    }
                    None => false,
                }
            };
            if walks_off {
                margin_walk_offs::count(true);
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
fn stays_up_with(at: &Estimate, keys: u32, turn: f32, stop: &Stop, fixpoint: Fixpoint) -> bool {
    // [bot CPU] The forecast's walk ticks remember their sweeps (`mapdata::controller::sweep_memo`, exact: each key holds every
    // bit its callback reads): a lip guard's bodies stand where the last poll's stood, and their sweeps come again bit for bit.
    let _sweep_memo = mapdata::controller::sweep_memo::On::new();
    let Stop { kin, level, grid, planned, hold, margin: margin_m } = *stop;
    let over = StepWorld::forecast(kin, level, grid);
    let mut at = at.landed(grid);
    let top = at.feet.y;
    let steps = kin.blend_ticks + hold + 2;
    for k in 0..steps {
        // The keys count a tick more than the model's one-tick lag (the game may take them at once).
        let (held, turn) = if k < hold { (keys, if k == 0 { turn } else { 0.0 }) } else { (keys & !MOVE_KEYS, 0.0) };
        let before = at;
        at = advance(at, Tick { time: at.time + TICK_MS, keys: held, turn: (turn, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false }, &over, Role::Forecast, false);
        // [lip fixpoint] A step with the keys let go (the inputs every later step takes too: `held` and no turn) that left the
        // body bit for bit as it was (its time aside, which `advance` reads only to count one step) is the body's fixpoint:
        // every later step gives it again, and the checks below, which read the body alone, give what they give now.
        let settled = fixpoint == Fixpoint::Ends && k >= hold && before.same_bits_but_time(&at);
        if !stays_up_step_ok(&mut at, top, grid, planned, margin_m) {
            return false;
        }
        // [lip fixpoint] This step's checks passed at the fixpoint: so would every later step's.
        if settled {
            lip_fixpoint::ended(steps - k - 1);
            return true;
        }
    }
    true
}

/// [#2081] The feet of [`stays_up`]'s stop forecast, tick by tick from the body `at` (landed on its floor): `keys` held for
/// `stop.hold` ticks (turning `turn` radians the first), then let go, over the blend to a stop. The same steps as `stays_up` takes
/// (its fall and margin tests aside): the own-trap guard (`traps::own_trap_guard`) reads where they lead.
pub(crate) fn stop_path(at: &Estimate, keys: u32, turn: f32, stop: &Stop) -> Vec<Vec3> {
    let _sweep_memo = mapdata::controller::sweep_memo::On::new();
    let Stop { kin, level, grid, hold, .. } = *stop;
    let over = StepWorld::forecast(kin, level, grid);
    let mut at = at.landed(grid);
    let steps = kin.blend_ticks + hold + 2;
    let mut path = Vec::with_capacity(steps as usize + 1);
    path.push(at.feet);
    for k in 0..steps {
        let (held, turn) = if k < hold { (keys, if k == 0 { turn } else { 0.0 }) } else { (keys & !MOVE_KEYS, 0.0) };
        let before = at;
        at = advance(at, Tick { time: at.time + TICK_MS, keys: held, turn: (turn, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false }, &over, Role::Forecast, false);
        path.push(at.feet);
        // [lip fixpoint] Once the body settles after release (bit-identical apart from time), every later tick stays at the same feet.
        if k >= hold && before.same_bits_but_time(&at) {
            path.resize(steps as usize + 1, at.feet);
            break;
        }
    }
    path
}
