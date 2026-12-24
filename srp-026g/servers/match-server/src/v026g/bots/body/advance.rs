//! One reckoned tick of the body ([`advance_held`], [`advance`]): the move, the fall, the jump and the turn.

use mapdata::{NodeId, RayTree, Vec3, WalkGrid};
use mapdata::controller::tick::Saved;
use survarium::v026g::match_msgs::TICK_MS;

use super::super::jump_arc::{ArcStep, JumpArc};
use super::super::kin::{Blend, Kinematics, SpeedBonuses, TICK_S, cap_speed, slope_share, to_world, wrap};
use super::{ClientPress, Estimate, Fall, GridExtra, JumpGate, LOCATE_M, MOVE_KEYS, Role, Tick};
use super::counters::{creep_steps, flown_jumps, kept_clock, kept_edges};
use super::kept::{
    Creep, FlownJump, FlownStep, Jump, KeptBody, KeptOff, WALKER_GROUND_OVER_M, crouch_input, kept_off_ground,
    kept_step,
};
use super::slide::{WalkOffs, slide_edge, under_edge};
use crate::v026g::drive::key;
#[cfg(test)]
use super::counters::{client_steps, walker_holds};

/// [A318] `fall_params.gravity`, m/s^2 (PROVEN, `docs/notes/fall_damage.md`; `step_down` 0x7E1B0's g).
const GRAVITY: f32 = 9.8;

/// The pitch's limit in the game's own unit: +-1 at the clamp 0x2E1012 (PROVEN, exactness FIXES F27 / F29 amended; the unit is
/// 67.48 degrees, not a radian: `pitch::PitchScale`).
const MAX_PITCH: f32 = 1.0;

/// The speed over which a calm man who stands is held, m/s.
const CALM_HELD_OVER_MS: f32 = 0.2;

/// What a tick of the body goes by: its movement model, speed level and bonuses, the floors, and the walls.
#[derive(Clone, Copy)]
pub(super) struct StepWorld<'a> {
    pub(super) kin: &'a Kinematics,
    pub(super) level: f32,
    pub(super) bonuses: SpeedBonuses,
    pub(super) grid: Option<&'a WalkGrid>,
    pub(super) walls: Option<&'a RayTree>,
}

impl<'a> StepWorld<'a> {
    /// A forecast's: no speed bonuses, and no walls beside the grid's.
    pub(super) fn forecast(kin: &'a Kinematics, level: f32, grid: &'a WalkGrid) -> Self {
        Self { kin, level, bonuses: SpeedBonuses::default(), grid: Some(grid), walls: None }
    }
}

/// A tick's body between its two phases ([`advance_move`], [`advance_finish`]).
#[derive(Clone, Copy)]
pub(super) struct Moved {
    pub(super) at: Estimate,
    /// Its feet before the move.
    pub(super) started: Vec3,
    /// Whether the client walker moved it.
    pub(super) client_walker: bool,
}

/// [`advance`], and whether the walk grid held the body on that tick ([`Reckoned::held`]): the keys it moved by meant a move
/// ([`Kinematics::target_local`]) and the reckoning ends the tick at rest, which only a slide stopped short does (a blend from rest
/// toward a move is under way after its first tick).
pub(super) fn advance_held(at: Estimate, tick: Tick, over: &StepWorld<'_>, event: bool) -> (Estimate, bool) {
    let StepWorld { kin, level, bonuses, grid, .. } = *over;
    let meant = kin.target_local_with(at.step_by().0, level, bonuses);
    let next = advance(at, tick, over, Role::Reckoning, event);
    // A calm man begins and ends his walk so slowly that no step of his is counted there.
    let meant = next.calm.speed(kin).map_or(meant[0].hypot(meant[1]) > 1e-3, |speed| speed > CALM_HELD_OVER_MS);
    let held = grid.is_some() && meant && next.velocity == [0.0, 0.0];
    (next, held)
}

/// The body at the next decided tick: moved by the keys it held (a tick
/// missed between two decided ones, a stall, held the same keys), then the
/// tick's turn and keys taken. In the air ([`Estimate::air_until`]), a step
/// a ledge stops that walks into a floor its floor jumps to gets up on it. `event`: the tick's input is a selector event the
/// reckoning sees (its actions word changed, or the stagger started or ended since the last tick: [`Creep`]).
pub(super) fn advance(at: Estimate, tick: Tick, over: &StepWorld<'_>, role: Role, event: bool) -> Estimate {
    let steps = (tick.time.saturating_sub(at.time) / TICK_MS).max(1);
    let moved = advance_move(at, steps, tick.legs_broken, over, role);
    advance_finish(moved, tick, steps, over, role, event)
}

/// First phase of [`advance`]: steps the body forward by `steps` ticks using its already-held input
/// `(at.keys, at.yaw)` (independent of the incoming tick's `keys` and `turn`).
pub(super) fn advance_move(mut at: Estimate, steps: u32, legs_broken: bool, over: &StepWorld<'_>, role: Role) -> Moved {
    let StepWorld { kin, level, bonuses, grid, walls } = *over;
    let falls = role.steps_as_reckoning();
    at.grid_extra = GridExtra::default();
    // [A364] The body's last horizontal move, the client's player+334h: what a jump pressed now reads for its kind and its carry.
    let started = at.feet;
    // [body physics S3] The client's body moves these steps ([`client_steps`]); the lattice's steps below then run none.
    let client_walker = client_walks(&at, role, grid);
    let lattice_steps = match client_walker {
        Some(grid) => {
            client_steps(&mut at, legs_broken, over, grid, steps, role);
            0
        }
        None => steps,
    };
    for step in 1..=lattice_steps {
        // [A318] The held-back input moves the first step only; a stall's further steps (no input
        // decided between) move with the newest input, as the client holds it.
        let (step_keys, step_yaw) = if step == 1 { at.step_by() } else { (at.keys, at.yaw) };
        // [F42] Both legs broken: the move keys move the body in the crouch run state only ([`Creep`]).
        let creep = if step == 1 { at.step_creep } else { at.creep };
        if legs_broken && role != Role::Press {
            creep_steps::step(creep);
        }
        // A calm man goes by his own clips ([`Calm`]), and by any move that is none of them from there.
        let calm = if legs_broken || at.in_jump() { None } else { at.calm.step(step_keys, level, &mut at.blend, kin) };
        let target = if legs_broken {
            creep.target(kin.target_local_with(step_keys, level, bonuses))
        } else {
            kin.target_local_with(step_keys, level, bonuses)
        };
        // [landing walk] The step after a flown jump's landing walks at the jump's travel, its input aside ([`Estimate::landing_walk`]).
        let target = match at.landing_walk.take() {
            Some(travel) => [travel, 0.0],
            None => target,
        };
        // [A318] A falling body moves across from its floor; its height is played after the step.
        let top = at.feet.y;
        if let (Some(grid), Fall::Falling { .. }, Some(node), None) = (grid, at.fall, at.node, at.arc) {
            at.feet.y = grid.position(node).y;
        }
        let local = calm.unwrap_or_else(|| at.blend.tick(target, kin.blend_ticks));
        // [A318] The client's jump: the clip's arc moves the body, the blend ticks on under it so the landing resumes from the
        // client's mix (fx-zones' `kin.mixer`).
        // [A388 step 3] The client's own flight: its next step's feet; at its landing step the controller it left is the body's kept
        // one, on the ground or falling on from there (`fall_step`, the client's fall).
        if let (Some(Jump::Flown(mut flown)), Some(grid), Some(node)) = (at.arc, grid, at.node) {
            // [press forecast] A flight the press forecast steps is on its clock, whoever pressed it.
            if role == Role::Press {
                flown.clock = kept_clock::Of::Press;
            }
            let Some(out) = flown.step(grid, step_yaw, at.keys, at.yaw) else {
                // No walker any more (no grid change does that within a match): the jump is over where it is.
                at.arc = None;
                continue;
            };
            match out {
                FlownStep::Air(feet) => {
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.feet = feet;
                    at.arc = Some(Jump::Flown(flown));
                }
                FlownStep::Last { feet, landed, after, vertical, travel } => {
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.arc = None;
                    at.kept = Some(after);
                    // The ground walk after the landing resumes from the jump's own travel, straight ahead, not from the blend
                    // the keys held through the flight would have reached (the walk cap): the client's walk in the jump is the
                    // clip's, and its walk after `end_jump` blends from it. Recorded (exactness, `landing-walk-check-v2`):
                    // 10 of 10 short landings with the keys let go run the travel (0.83 m/s from a slow press) down to rest
                    // in 6 steps, and with forward held the walk rises from it to the cap over 6 steps; after a sprint landing
                    // it is at the cap, the travel there. The step after the landing still walks at the travel, whatever its input
                    // (the landing substate; 17 of 17 recorded short landings), so the keys' blend starts a step later.
                    if matches!(role, Role::Reckoning | Role::Press) {
                        let [a, l] = at.blend.now(kin.blend_ticks);
                        flown_jumps::landing_walk(role == Role::Press, a.hypot(l), travel);
                    }
                    at.blend = Blend::at([travel, 0.0]);
                    at.landing_walk = Some(travel);
                    let under = grid.locate(feet, LOCATE_M).or(Some(node));
                    // The press forecast's flights are not the reckoning's count (a stop forecast stepping a flight it was handed
                    // counts as before).
                    let counted = role != Role::Press;
                    if landed {
                        if counted {
                            flown_jumps::count(flown_jumps::Kind::Landed);
                        }
                        at.feet = feet;
                        at.node = under;
                        at.fall = Fall::Ground;
                    } else {
                        if counted {
                            flown_jumps::count(flown_jumps::Kind::Falling);
                        }
                        // Falling on: onto the floor under the feet open above them, from where the flight left it.
                        let floor = under_edge(grid, feet, feet.y, feet.y).or(under);
                        at.feet = feet;
                        at.node = floor;
                        at.fall = Fall::Falling { speed: (-vertical).max(0.0) };
                        // [press forecast] The press forecast follows the controller down ([`press_forecast`]); the reckoning
                        // falls by its own rule.
                        at.kept = (role == Role::Press).then_some(after);
                    }
                }
            }
            continue;
        }
        if let (Some(Jump::Clip(mut arc)), Some(grid), Some(node)) = (at.arc, grid, at.node) {
            let out = arc.step(grid, walls, at.feet, step_yaw, step_keys, at.time + step * TICK_MS);
            at.arc = Some(Jump::Clip(arc));
            match out {
                ArcStep::Ground(travel) => {
                    let to = Vec3::new(at.feet.x + travel[0], at.feet.y, at.feet.z + travel[1]);
                    let offs = WalkOffs::of(travel[0].hypot(travel[1]) / TICK_S);
                    let (next, feet, _) = slide_edge(grid, node, at.feet, to, offs);
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.node = Some(next);
                    at.feet = feet;
                }
                ArcStep::Air(feet) => {
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.feet = feet;
                }
                ArcStep::Landed(feet, landed) => {
                    at.velocity = [(feet.x - at.feet.x) / TICK_S, (feet.z - at.feet.z) / TICK_S];
                    at.feet = feet;
                    at.node = landed.or_else(|| grid.locate(feet, LOCATE_M)).or(Some(node));
                    at.arc = None;
                    at.fall = Fall::Ground;
                }
            }
            continue;
        }
        // [A318] The client's step cap (`max_speed` 0x2DC010 in 0x2D9060) on the blend's speed; not in a jump. [A364 P10] Its sprint
        // flag is one input AHEAD of the walk vector: the step ending at t moves by the input stamped t-50 but its flag follows the
        // input stamped t (99.5 % of 220,994 traced steps, 98.4 % at t-50: `docs/notes/sprint_state.md`), so the cap is the newest
        // input's (`at.keys`), the move the held-back one's.
        let jumping = at.time + step * TICK_MS <= at.air_until;
        let local = if jumping { local } else { cap_speed(local, at.keys, level) };
        at.velocity = to_world(local, step_yaw);
        let to = Vec3::new(
            at.feet.x + at.velocity[0] * TICK_S,
            at.feet.y,
            at.feet.z + at.velocity[1] * TICK_S,
        );
        match (grid, at.node) {
            (Some(grid), Some(node)) => {
                let offs = WalkOffs::of(at.velocity[0].hypot(at.velocity[1]));
                let (mut node, mut feet, mut stopped) = slide_edge(grid, node, at.feet, to, offs);
                // [A304] On the ground, a step over a slope covers its grade's cosine of the run.
                let in_air = at.time + step * TICK_MS <= at.air_until;
                let ramp_deg = grid
                    .ramp_slope_deg(node)
                    .or_else(|| at.node.and_then(|start| grid.ramp_slope_deg(start)))
                    .filter(|&deg| deg >= kin.ramp_min_deg);
                let share =
                    if in_air { 1.0 } else { slope_share(at.feet.distance_xz(feet), feet.y - at.feet.y, ramp_deg) };
                // [A388 step 2] The kept controller's step left the ground ([`KeptStep::airborne`]).
                let mut airborne = false;
                let client = match (in_air, at.fall) {
                    // [A364 P9] Every ground step by the body's kept controller. [A388 step 2b] The lip guard's stop forecast's too:
                    // its body is the reckoning's, so it leaves an edge where the reckoned body does. [press forecast] The press
                    // forecast's too.
                    (false, Fall::Ground) => {
                        let by = Vec3::new(to.x - at.feet.x, 0.0, to.z - at.feet.z);
                        kept_step(grid, &mut at.kept, at.feet, by, crouch_input(step_keys, legs_broken), Kinematics::sprint_state(at.keys), role.clock()).map(|step| {
                            airborne = step.airborne;
                            step.to
                        })
                    }
                    _ => None,
                };
                #[cfg(test)]
                {
                    if role == Role::Reckoning && !in_air && matches!(at.fall, Fall::Ground) {
                        client_steps::ground();
                    }
                    if client.is_some() && role != Role::Press {
                        client_steps::count();
                    }
                }
                if let Some(target) = client {
                    // The grid's step alone (its slide, its slope share) for the stuck watch's meaning.
                    let grid_feet = if share < 1.0 {
                        let short = Vec3::new(
                            at.feet.x + (to.x - at.feet.x) * share,
                            at.feet.y,
                            at.feet.z + (to.z - at.feet.z) * share,
                        );
                        slide_edge(grid, at.node.unwrap_or(node), at.feet, short, offs).1
                    } else {
                        feet
                    };
                    (node, feet, stopped) = slide_edge(grid, at.node.unwrap_or(node), at.feet, target, offs);
                    let net = Vec3::new(grid_feet.x - feet.x, 0.0, grid_feet.z - feet.z);
                    let short = at.feet.distance_xz(grid_feet) - at.feet.distance_xz(feet);
                    at.grid_extra.way_m += short;
                    if grid_feet.y - at.feet.y > STEP_UP_RISE_M {
                        at.grid_extra.up_m += short;
                    }
                    at.grid_extra.net = at.grid_extra.net + net;
                    #[cfg(test)]
                    if feet.distance_xz(grid_feet) > 1e-3 {
                        client_steps::moved();
                    }
                } else if share < 1.0 {
                    let short = Vec3::new(
                        at.feet.x + (to.x - at.feet.x) * share,
                        at.feet.y,
                        at.feet.z + (to.z - at.feet.z) * share,
                    );
                    (node, feet, stopped) = slide_edge(grid, at.node.unwrap_or(node), at.feet, short, offs);
                }
                // [A388 step 2] Where the kept controller leaves the ground, so does the body: on the floor it
                // falls onto at the controller's feet, and [`fall_step`] plays the client's fall from the top.
                let mut left = false;
                let off = client.filter(|_| airborne).map(|target| kept_off_ground(grid, target, top));
                if let (Role::Reckoning, Some(off)) = (role, off) {
                    kept_edges::count(off);
                }
                if let Some(KeptOff::Left(down, at_down)) = off {
                    (node, feet, stopped, left) = (down, at_down, false, true);
                    at.kept = None;
                }
                if in_air
                    && feet.distance_xz(to) > 1e-3
                    && let Some(up) = jumped_to(grid, node, feet, to)
                    && grid.position(up).y - grid.position(node).y <= at.air_cap
                {
                    node = up;
                    feet = grid.position(up);
                    stopped = false;
                    at.air_until = 0;
                }
                // [A366] A step the grid takes onto a floor more than a step under the body, where the client's walker (the map's
                // walker triangles) still has ground within a step under its feet, is no fall: the grid has no floor in that cell
                // (eroded by a beam or a rail over it) and the next one down is under the ground (School's sealed void 6 m below,
                // `nav-builder-20261112/A366-root-cause.md`). The body stays on the walker's ground with its last floor.
                if role.steps_as_reckoning()
                    && !in_air
                    && !left
                    && matches!(at.fall, Fall::Ground)
                    && top - feet.y > grid.body().step
                    && let Some(ground) = grid.walker_ground_below(to, top + WALKER_GROUND_OVER_M, WALKER_GROUND_OVER_M + grid.body().step)
                {
                    #[cfg(test)]
                    if role == Role::Reckoning {
                        walker_holds::held();
                    }
                    // Where the walk asked to go, on the ground (the grid's slide put it on the lower floor's cell).
                    feet = Vec3::new(to.x, ground, to.z);
                    node = at.node.unwrap_or(node);
                    stopped = false;
                }
                at.node = Some(node);
                at.feet = feet;
                if stopped {
                    at.velocity = [0.0, 0.0];
                }
                at.fall = if falls && !in_air { fall_step(at.fall, top, &mut at.feet, grid.body().step) } else { Fall::Ground };
            }
            _ => at.feet = to,
        }
    }
    Moved { at, started, client_walker: client_walker.is_some() }
}

/// Second phase of [`advance`]: applies the incoming tick's jump press and input (`keys`, `turn`, `time`).
pub(super) fn advance_finish(moved: Moved, tick: Tick, steps: u32, over: &StepWorld<'_>, role: Role, event: bool) -> Estimate {
    let Moved { mut at, started, client_walker } = moved;
    let StepWorld { level, grid, .. } = *over;
    // [A318] A press starts the client's jump when it may (`on_ground` 0x7EF90: standing, uncrouched, not falling; none under
    // way). [A390] Uncrouched is the capsule, not the key: a body let go of the key where it has no room to stand stays
    // crouched (the stand test 0x7F7B0 fails), and so does a body on a floor a standing capsule does not fit.
    if tick.keys & key::JUMP != 0
        && at.keys & key::JUMP == 0
        && tick.keys & key::CROUCH == 0
        && !capsule_crouched(&at, grid)
        && tick.jump == JumpGate::Open
        && !at.in_jump()
        && at.fall == Fall::Ground
        && {
            if at.node.is_none()
                && let Some(grid) = grid
            {
                at.node = grid.locate(at.feet, LOCATE_M);
            }
            at.node.is_some()
        }
    {
        // [A364] The kind (a sprint jump from the walk cap up) and a short jump's carry read the body's last MOVE (player+334h,
        // `docs/notes/turning_and_jumps.md`), not the speed its keys asked for: a body pushing into a face moves short of its
        // keys, and the client then gives it the short jump (a 1.2 m pit wall pressed at the face: the sprint clip would clear
        // it, the short one does not).
        let span = (steps * TICK_MS) as f32 / 1000.0;
        let moved = [(at.feet.x - started.x) / span, (at.feet.z - started.z) / span];
        // [body physics S3] The client's body flies a forward press itself: after its next step, which takes this input
        // ([`client_steps`], one input behind the ticks); a side or back one goes to the clip below, and the body is put down
        // anew where the clip lands ([`client_walks`]).
        if client_walker && at.client.is_some() {
            if super::super::jump_arc::Direction::of(tick.keys) == super::super::jump_arc::Direction::Forward {
                at.client_due = Some(ClientPress::of(tick.keys));
                return finish(at, tick, event);
            }
            at.client = None;
        }
        // [A388 step 3] A forward press of the reckoning is flown by the client's own jump; a side
        // or back one, the stop forecasts' and a grid with no walker keep the clip.
        let flown = match (role, grid) {
            (Role::Reckoning | Role::Press, Some(grid)) => {
                FlownJump::pressed(grid, at.kept, at.feet, tick.keys, moved[0].hypot(moved[1]), level, role.clock())
            }
            _ => None,
        };
        at.arc = Some(match flown {
            Some(flown) => Jump::Flown(flown),
            None => Jump::Clip(JumpArc::pressed(tick.time, tick.keys, moved, at.feet, at.yaw)),
        });
    }
    finish(at, tick, event)
}

/// The end of [`advance`]: the tick's input taken (its turn, keys and selector state) after its steps.
fn finish(mut at: Estimate, tick: Tick, event: bool) -> Estimate {
    at.step = Some((at.keys, at.yaw));
    // [F42] The new input's selector tick: a change of the key word or the stagger's edge is an event ([`Creep`]).
    let creep = at.creep.next(tick.keys, event, tick.legs_broken);
    at.step_creep = at.creep;
    at.creep = creep;
    at.yaw = wrap(at.yaw + tick.turn.0);
    at.pitch = (at.pitch + tick.turn.1).clamp(-MAX_PITCH, MAX_PITCH);
    at.kick = tick.kick;
    at.keys = tick.keys;
    at.time = tick.time;
    at
}

/// [body physics S3] A body not in a jump counts as falling ([`Fall::Falling`], for the decisions that read it) while its controller
/// goes down faster than this, m/s: `on_ground_max_vertical_speed` (2.0, `controller::tick::Settings::LIVE`), past which `step_down`
/// no longer snaps a body down, so a walk down a slope or a stair is no fall. The bench stand-in's rule (S2).
pub(super) const CLIENT_FALLING_MS: f32 = 2.0;

/// [body physics S3] The client's body put down at `feet` (no controller block to start from: a world without one, after a clip's
/// landing): standing ([`client_body::ClientBody::placed`]), or crouched where the grid's floor leaves a standing capsule no room
/// (`WalkGrid::can_stand`: the client's body there is crouched, its block's `capsule_crouch` with `can_stand` false, as the
/// reckoning's controller started crouched there before S3).
pub(super) fn put_down(grid: &WalkGrid, feet: Vec3, yaw: f32, level: f32, legs_broken: bool) -> client_body::ClientBody {
    if !grid.locate(feet, LOCATE_M).is_some_and(|node| !grid.can_stand(node)) {
        return client_body::ClientBody::placed(feet, yaw);
    }
    let crouched = Saved {
        feet: feet + Vec3::new(0.0, client_body::PUT_OVER_M, 0.0),
        jumping: false,
        input_crouch: false,
        logic_crouch: true,
        capsule_crouch: true,
        can_stand: false,
        colliding_with_player: false,
        velocity: Vec3::new(0.0, -0.01, 0.0),
        support_normal: Vec3::new(0.0, 1.0, 0.0),
        ceiling_normal: Vec3::new(0.0, -1.0, 0.0),
        ceiling_slide: Vec3::ZERO,
    };
    client_body::ClientBody::from_saved(&crouched, &[client_body::Input { keys: 0, yaw }], client_body::Kin { level, legs_broken })
}

/// [body physics S3] The grid whose client walker moves `at` by the client's body ([`client_steps`]): for the reckoning and the
/// stop forecasts, and the press forecast from a body that has one, on a grid with the client's walker, while no clip is flying (a
/// side or back jump: the clip's, then a body put down anew).
fn client_walks<'g>(at: &Estimate, role: Role, grid: Option<&'g WalkGrid>) -> Option<&'g WalkGrid> {
    let steps_it = match role {
        Role::Reckoning | Role::Forecast => true,
        // [body physics S4] The press forecast plays the client's body when the estimate it forecasts from has one (the reckoning's).
        Role::Press => at.client.is_some(),
    };
    grid.filter(|grid| steps_it && at.arc.is_none() && grid.has_client_walker())
}

/// [body physics S3] `steps` steps of the client's body (`client_body::ClientBody::tick` on the grid's client walker): the controller
/// owns the feet. Its input stream runs one input behind the estimate's ticks, as a world shows the body: a world at W carries the
/// body before the step that input W - 50 moves (the client's walk tick moves the step ending at t by input t - 50; the bench's
/// stand-in records its world before its tick's movement; the reckoning before S3 took input W - 50 for the step after a world,
/// [`StepInput::Previous`]). So each step takes the estimate's last input (its keys as taken and its yaw after its turn), and a stall's
/// further steps the same, as the client holds an input. A forward press waiting ([`Estimate::client_due`]) is taken after these
/// steps, at the move of the step before them ([jump start]: player+334h as the jump state reads it, the step ending a tick before
/// the press; the press tick's own step, these steps' first, is the jump state's already: `initialize` 0x337040 at 0x33705A, the
/// census of 116 traced jumps in `notes-jump-state.md` §8.3).
/// The feet. A body without one yet is put down at the feet ([`client_body::ClientBody::placed`]). The rest of the estimate is read off
/// it: the feet, the last step's move, the floor `locate` names, a fall ([`CLIENT_FALLING_MS`]), and for the press forecast (S4) its
/// controller as the kept one and its move as the blend.
pub(super) fn client_steps(at: &mut Estimate, legs_broken: bool, over: &StepWorld<'_>, grid: &WalkGrid, steps: u32, role: Role) {
    let StepWorld { kin, level, bonuses, .. } = *over;
    // [bot CPU] Enable exact bit-for-bit sweep memoization for Reckoning, Press, and Forecast steps
    // (nested holds are reference-counted in `sweep_memo::On`): Reckoning's `k = 0` hits right after
    // `lip_guard`, and the six sprint `press_forecast` variants share their identical prefix sweeps.
    let _sweep_memo = mapdata::controller::sweep_memo::On::new();
    let timer = kept_clock::Timer::start();
    let mut body = match at.client {
        Some(body) => body,
        None => {
            kept_clock::anew(role.clock());
            put_down(grid, at.feet, at.yaw, level, legs_broken)
        }
    };
    let walker = super::super::client_walker::GridWalker(grid);
    let ck = client_body::Kin { level, legs_broken };
    // [F42] Both legs broken in `Creep::OnSite`: mask move keys (preserving CROUCH and `legs_broken: true`) so `body.moving`
    // does not advance the body while the crouch selector is on site.
    let now_keys = if legs_broken && at.creep == Creep::OnSite { at.keys & !MOVE_KEYS } else { at.keys };
    let now = client_body::Input { keys: now_keys, yaw: at.yaw };
    // [jump start] The move of the step before these: a waiting press's speed.
    let press_move = at.velocity[0].hypot(at.velocity[1]);
    let mut before = at.feet;
    let mut last = None;
    for step in 1..=steps {
        if legs_broken && role != Role::Press {
            creep_steps::step(if step == 1 { at.step_creep } else { at.creep });
        }
        before = body.feet();
        let keys = if step == 1 { at.step_by().0 } else { at.keys };
        let calm = if legs_broken || body.flying() { None } else { at.calm.step(keys, level, &mut at.blend, kin) };
        last = Some(match calm {
            Some(local) => body.tick_walking(&walker, ck, now, local),
            None => body.tick_with_bonuses(&walker, ck, bonuses, now),
        });
    }
    let Some(t) = last else { return };
    at.feet = t.feet;
    at.velocity = [(t.feet.x - before.x) / TICK_S, (t.feet.z - before.z) / TICK_S];
    if let Some(ClientPress { keys, leg, first_air_frame }) = at.client_due.take()
        && body.press_forward(keys, press_move, ck, leg, first_air_frame).is_ok()
        && role == Role::Reckoning
    {
        flown_jumps::count(if client_body::sprints(keys) { flown_jumps::Kind::Sprint } else { flown_jumps::Kind::Short });
    }
    timer.stop(role.clock());
    // Defer `grid.locate` when callers do not read `at.node`:
    // - `Reckoning`: always locate (world estimates expose `node`).
    // - `Press`: only `at.node.is_some()` is ever read (jump gate), so skip once `Some`.
    // - `Forecast`: `stop_path` never reads `at.node`, and `stays_up_step_ok` locates lazily only when `speed > 0.3 && margin > 0`.
    match role {
        Role::Reckoning => at.node = grid.locate(t.feet, LOCATE_M).or(at.node),
        Role::Press => {
            if at.node.is_none() {
                at.node = grid.locate(t.feet, LOCATE_M);
            }
        }
        Role::Forecast => {}
    }
    let down = -body.controller().velocity.y;
    at.fall = if !t.in_jump && !body.flying() && down > CLIENT_FALLING_MS { Fall::Falling { speed: down } } else { Fall::Ground };
    at.kept = Some(KeptBody { controller: *body.controller(), feet: t.feet, airborne: t.airborne });
    let [fx, fz] = super::super::kin::forward(now.yaw);
    at.blend = Blend::at([at.velocity[0] * fx + at.velocity[1] * fz, -at.velocity[0] * fz + at.velocity[1] * fx]);
    at.landing_walk = None;
    at.air_until = 0;
    at.client = Some(body);
}

/// [A390] Whether the reckoned body's capsule is crouched with the key up: its kept controller's own state
/// ([`KeptBody`]), else a floor a standing capsule does not fit under (`WalkGrid::can_stand` false: the client's standing
/// body cannot be there, `crouch_logic.md`). `on_ground` 0x7EF90 is false for a crouched capsule: no jump starts.
pub(super) fn capsule_crouched(at: &Estimate, grid: Option<&WalkGrid>) -> bool {
    match at.kept {
        Some(kept) => kept.controller.crouched,
        None => at.node.zip(grid).is_some_and(|(node, grid)| !grid.can_stand(node)),
    }
}

/// [A318] One step of the reckoned body's height over a drop, the client's fall ([`client_fall_tick`]), `feet` on its floor after
/// the step and `top` the height it had before: falling, it goes down by the client's tick until it is on the floor; on the ground,
/// a floor more than `step` under where it was starts the fall from there, from rest (the capsule finds no ground within its step:
/// the edge tick is the fall's first).
pub(super) fn fall_step(fall: Fall, top: f32, feet: &mut Vec3, step: f32) -> Fall {
    let floor = feet.y;
    let speed = match fall {
        Fall::Falling { speed } => speed,
        Fall::Ground if top - floor > step => 0.0,
        Fall::Ground => return Fall::Ground,
    };
    let (after, down) = client_fall_tick(speed);
    let y = top - down;
    if y <= floor {
        Fall::Ground
    } else {
        feet.y = y;
        Fall::Falling { speed: after }
    }
}

/// [A318] The live client's controller settings (`startup.cfg`): the client fall's slow start.
pub(crate) const CLIENT: mapdata::controller::tick::Settings = mapdata::controller::tick::Settings::LIVE;

/// [A318] One tick of the client's airborne capsule falling at `speed` (m/s down at the tick's start): its speed after the tick and
/// how far it goes down in it. `step_down` 0x7E1B0 (PROVEN, port `mapdata::controller::tick`): slow while the speed at the tick's
/// start is under `on_ground_max_vertical_speed` (2.0 m/s, `startup.cfg`, port tick.rs:267-269), then down by
/// `additional_down_speed` (0.05 m); else by the speed at its start (`(v + a dt).y * tick`, `a` the slope's slide: none in the air,
/// tick.rs:357-359); `g * tick` goes into the speed after the move (`fall_params.gravity`, tick.rs:924-926). From rest: 5 slow ticks,
/// then 2.45, 2.94 m/s (fx-gear-2's probe). The reckoning's fall ([`fall_step`]), the jump arc's fall after its clip and the bench
/// stand-in's fall play it.
pub(crate) fn client_fall_tick(speed: f32) -> (f32, f32) {
    let down = if speed < CLIENT.on_ground_max_vertical_speed { CLIENT.additional_down_speed } else { speed * TICK_S };
    (speed + GRAVITY * TICK_S, down)
}

/// [A318] The rise (m) over which a reckoned step is a step up (the stuck watch's [`GridExtra::up_m`], the stand-in's walk tick):
/// the grid's floors are level to the centimetre, so any rise above it is a climb.
pub(crate) const STEP_UP_RISE_M: f32 = 0.02;

/// [A318] How far short of its target (m) a grid step ends for the stand-in's walk tick to take it as stopped by a wall.
#[cfg(test)]
pub(crate) const CLIENT_BLOCKED_M: f32 = 1e-3;

/// The floor a body in the air at `feet` (on `node`) gets up on walking
/// toward `to`: a jump link of `node`'s ahead of the step whose line from
/// `node` passes within half a cell of `to`, the nearest to it. The
/// reckoning's ([`JUMP_AIR_MS`]) and the tests' stand-in game's.
pub(crate) fn jumped_to(grid: &WalkGrid, node: NodeId, feet: Vec3, to: Vec3) -> Option<NodeId> {
    let half = grid.cell_size() * 0.5 + 1e-4;
    let from = grid.position(node);
    let (sx, sz) = (to.x - feet.x, to.z - feet.z);
    grid.links(node)
        .filter(|(_, kind)| kind.is_leap())
        .map(|(next, _)| next)
        .filter(|&next| {
            let at = grid.position(next);
            let (dx, dz) = (at.x - from.x, at.z - from.z);
            let len2 = dx * dx + dz * dz;
            if len2 <= 0.0 || dx * sx + dz * sz <= 0.0 {
                return false;
            }
            let t = (((to.x - from.x) * dx + (to.z - from.z) * dz) / len2).clamp(0.0, 1.0);
            let (ex, ez) = (from.x + dx * t - to.x, from.z + dz * t - to.z);
            ex * ex + ez * ez <= half * half
        })
        .min_by(|&a, &b| {
            let d = |n: NodeId| grid.position(n).distance_xz(to);
            d(a).total_cmp(&d(b))
        })
}
