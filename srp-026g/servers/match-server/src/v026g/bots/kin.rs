//! How a player's body moves for the keys it holds: the bot's model of
//! the game's movement, used to keep track of every body between two
//! worlds ([`super::body`]) and to plan a bot's steps ([`super::motor`]).
//!
//! Read in the 0.26g client's code and checked tick by tick on a recorded
//! match (the private `KINEMATICS-CODE.md` of the bot research; summed up
//! in `docs/notes/player_bots.md` §4):
//! - **Movement is the animation's** (`set_physics_controller_walk_vector`
//!   0x2D9060): each tick the body moves at the movement class's desired
//!   speed × the body's factor `f = 1 + Σ movement_speed_modifier`
//!   (0x2D5AE0; weapons, mods, a hurt leg, the battery). PROVEN.
//! - **Speeds**, m/s (forward / side / back), the body's on traced steps (F5): walk 3.5 / 2.4933 /
//!   3.0, aiming 3.0 / 1.9947 / 2.5, crouched 2.5 / 2.0143 / 1.95, crouched and
//!   aiming 2.0 / 1.5107 / 1.4625; sprint 4.9587 (the config's desired speeds x the clip's root speed / its default; the
//!   config's 5.5 is the sprint animation's own speed). Forward diagonals go at the forward speed,
//!   back diagonals at the back speed; F+B and L+R cancel. PROVEN.
//! - **Sprint** is a state, not the keys: it starts on SPRINT and FORWARD
//!   with none of BACK, FIRE, CROUCH (`sprint_predicate` 0x2FBC90) and
//!   `can_sprint` 0x2DBF40 letting it; AIM refuses and ends it; it ends at
//!   a JUMP press, by crouch, when the predicate fails; strafing does not
//!   end it. PROVEN (`docs/notes/sprint_state.md`, A364 P10; 0x2F1220 is
//!   the jump state's key test, not the sprint's).
//! - **A change of speed** is a 0.3 s animation blend (0x921804): linear
//!   over 6 ticks from the present velocity to the new one, held in the
//!   body's frame, so a turn turns it at once. Blend PROVEN; the linear
//!   shape PROVEN for a single change of keys (A364, the game's own walk
//!   vector, +20h of the controller, at every step of 27,790 traced steps,
//!   `docs/notes/exactness_rig.md`): a clean start is k/6 of the steady
//!   speed from the FIRST step (0.632 1.263 1.895 2.527 3.159 3.790 of
//!   3.79 m/s), a clean stop 5/6 4/6 3/6 2/6 1/6 0 (17 stops, the medians
//!   0.8333 0.6667 0.5000 0.3333 0.1667 0); a released sprint is at the walk
//!   cap on the very next step (5.15 -> 3.63 m/s), holds it five steps, then
//!   stops over six. Changes that overlap a blend under way: the mixer's
//!   (`Mixer::Layers`), fitted, not traced.
//! - **Ways:** forward at yaw `a` is `(-sin a, cos a)` in the map frame; a
//!   positive yaw turns left; LEFT goes to yaw + 90°. PROVEN.
//! - **Order:** a world of tick T has T's turn and keys; its position is
//!   from before T's move, which uses T's keys and the yaw after T's turn
//!   (`body/advance.rs` keeps that order). PROVEN. The yaw is never wrapped by the
//!   game; the pitch is clamped at ±1. PROVEN.
//!
//! On the recording this model, with the body's level read from a world,
//! lands a median 0.33 m (p90 1.55 m) from the next world ~5 s on, walls
//! not counted. Every world puts the body back where the game has it.

use std::f32::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::v026g::drive::key;

/// The game's ticks, seconds.
pub(super) const TICK_S: f32 = 0.05;

/// The desired speeds of a movement class: forward, side, back (m/s).
type Speeds = [f32; 3];

pub(crate) use mapdata::motion::SpeedBonuses;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Kinematics {
    pub(super) walk: Speeds,
    pub(super) aim: Speeds,
    pub(super) crouch: Speeds,
    pub(super) crouch_aim: Speeds,
    pub(super) sprint: f32,
    /// Ticks of the blend to a new velocity.
    pub(super) blend_ticks: u32,
    /// [A304] The flattest ramp face (degrees, the grid's ramp mark) slowed on: a floor whose mark is
    /// flatter counts as unmarked. 35 (the lab, 2026-11-05: Vostok Radar Station's and Chemical Plant's stairs carry 20-39 degree
    /// marks and the client climbs them at full speed; Cologne's slowing stairs are 45; 35 was better than 40 and 44). 20: every
    /// mark (`mapdata::grid::RAMP_MIN_DEG`).
    pub(super) ramp_min_deg: f32,
}

/// `local` (body frame) capped at the client's `max_speed` (`max(desired x F, minimal)`, the floor included) by the sprint
/// state of the newest input ([`Kinematics::sprint_state`]: one input ahead of the walk vector, A364 P10) and `level`.
pub(super) fn cap_speed(local: Local, keys: u32, level: f32) -> Local {
    use mapdata::controller::speed::{Gait, Heading, Stance, cap};
    let gait = if Kinematics::sprint_state(keys) {
        Gait::Sprint
    } else {
        Gait::Move { stance: Stance::Stand, heading: Heading::Forward, aiming: false }
    };
    let cap = cap(gait, level);
    let len = local[0].hypot(local[1]);
    if len > cap { [local[0] * cap / len, local[1] * cap / len] } else { local }
}

/// [A331] How near a world's speed level must be to one of the kit's computed values to be taken as that value: the A332 check's
/// spread (93 of 103 player-kits within 0.02) with room for the loaded rounds spent.
pub(super) const LEVEL_SNAP: f32 = 0.03;

/// [A331] How far outside the kit's computed values a world's speed level is still taken: the terms the kit does not give, a
/// battery's -0.05 (`victory_item_core::set_user` 0x300B00) and Adrenalin's +0.05 a rank (patch 94), with room.
pub(super) const LEVEL_REACH: f32 = 0.1;

/// [A304] The share of a ground step of `run` metres that rises `rise` metres the body covers, on a floor whose ramp mark is
/// `ramp_deg` (`None`: no mark, or one flatter than [`Kinematics::ramp_min_deg`]): 1 unless rising on a marked ramp, else the
/// grade's cosine.
pub(super) fn slope_share(run: f32, rise: f32, ramp_deg: Option<f32>) -> f32 {
    if rise > 0.0 && ramp_deg.is_some() && run > 1e-4 {
        run / run.hypot(rise)
    } else {
        1.0
    }
}

/// How far over a world's feet a world fix takes a floor, metres: a floor's height is its cell centre's, which on the
/// steepest walkable slope (55 degrees, `impassable_slope` 0x7DE10, PROVEN) lies up to 0.25 m over feet at the cell's edge (half
/// the diagonal of a 0.25 m cell, 0.18 m, times tan 55); a little over that.
pub(super) const FIX_ABOVE_M: f32 = 0.3;

impl Default for Kinematics {
    fn default() -> Self {
        Self {
            // [F5 + rev 76] The speeds the body moves at: rev 76's +6 % desired speeds x the clip's root speed / its default
            // (PROVEN on traced steady steps for rev 75, exactness F5, and rev 76's uniform 1.06 scale in character.tsv):
            // sprint 5.2562, sideways 2.6429 and aimed 2.1144, crouched back 2.0670, crouched sideways 2.1352, crouched and
            // aimed back 1.5503 and sideways 1.6013; forward and back otherwise exact.
            walk: [3.71, 2.6429, 3.18],
            aim: [3.18, 2.1144, 2.65],
            crouch: [mission_rule::calm_eyes::CROUCH_WALK_MPS, 2.1352, 2.0670],
            crouch_aim: [2.12, 1.6013, 1.5503],
            sprint: 5.2562,
            blend_ticks: 6,
            ramp_min_deg: 35.0,
        }
    }
}

/// The ground direction a body faces at `yaw` (map frame, x and z).
pub(crate) fn forward(yaw: f32) -> [f32; 2] {
    let (s, c) = yaw.sin_cos();
    [-s, c]
}

/// The yaw that faces the ground direction `(x, z)`; the inverse of
/// [`forward`], in `(-π, π]`.
pub(crate) fn yaw_of(direction: [f32; 2]) -> f32 {
    (-direction[0]).atan2(direction[1])
}

/// `angle` brought into `(-π, π]`.
pub(super) fn wrap(angle: f32) -> f32 {
    let a = (angle + PI).rem_euclid(TAU) - PI;
    if a <= -PI { a + TAU } else { a }
}

/// A velocity in the body's frame: (ahead, to the left), m/s.
pub(super) type Local = [f32; 2];

/// The world velocity of `local` for a body at `yaw`.
pub(super) fn to_world(local: Local, yaw: f32) -> [f32; 2] {
    let [fx, fz] = forward(yaw);
    // Left of facing: a quarter turn to the positive side.
    let [lx, lz] = [-fz, fx];
    [local[0] * fx + local[1] * lx, local[0] * fz + local[1] * lz]
}

/// The most layers a blend holds: a change a tick at most, and a layer at full weight after the blend's ticks hides all under
/// it, so a 6-tick blend holds 7 at most.
const LAYERS: usize = 8;

/// One layer of a [`Blend`]: its velocity and the ticks since it was laid on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Layer {
    local: Local,
    step: u32,
}

/// The blend to a new velocity, in the body's frame: the client's lexeme stack, the first at full weight under the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Blend {
    layers: [Layer; LAYERS],
    len: usize,
}

impl Default for Blend {
    fn default() -> Self {
        Self::at([0.0, 0.0])
    }
}

impl Blend {
    /// [lip fixpoint] Whether `other` is this blend bit for bit. Every field is named (no `..`).
    pub(super) fn same_bits(&self, other: &Self) -> bool {
        let Blend { layers, len } = self;
        *len == other.len
            && layers.iter().zip(other.layers.iter()).all(|(a, b)| {
                let Layer { local, step } = a;
                local[0].to_bits() == b.local[0].to_bits() && local[1].to_bits() == b.local[1].to_bits() && *step == b.step
            })
    }

    /// The velocity now: each layer from the top takes its ramp's share of what the layers above leave.
    pub(super) fn now(&self, ticks: u32) -> Local {
        // Two layers: the blend from the first to the second, in the arithmetic the frozen blend always had (its numbers stay
        // bit for bit what they were).
        if self.len == 2 {
            let (from, to) = (self.layers[0].local, self.layers[1].local);
            let t = if ticks == 0 { 1.0 } else { (self.layers[1].step as f32 / ticks as f32).min(1.0) };
            return [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t];
        }
        let mut v = [0.0f32; 2];
        let mut rest = 1.0f32;
        for (i, layer) in self.layers[..self.len].iter().enumerate().rev() {
            let ramp = if i == 0 || ticks == 0 { 1.0 } else { (layer.step as f32 / ticks as f32).min(1.0) };
            let w = rest * ramp;
            v[0] += w * layer.local[0];
            v[1] += w * layer.local[1];
            rest -= w;
            if rest <= 0.0 {
                break;
            }
        }
        v
    }

    /// One tick on toward `target`: a new target lays a new layer on over the client's lexeme stack.
    pub(super) fn tick(&mut self, target: Local, ticks: u32) -> Local {
        if target != self.layers[self.len - 1].local {
            self.lay(target, ticks);
        }
        self.advance(ticks)
    }

    /// One tick on along a move whose velocity changes as it goes, as setting off does: `now` its
    /// velocity in this tick, `anew` whether the move begins with it.
    pub(super) fn tick_along(&mut self, now: Local, anew: bool, ticks: u32) -> Local {
        if anew {
            self.lay(now, ticks);
        } else {
            self.layers[self.len - 1].local = now;
        }
        self.advance(ticks)
    }

    /// A new layer over the client's lexeme stack.
    fn lay(&mut self, local: Local, ticks: u32) {
        if self.len == LAYERS {
            *self = Self::at(self.now(ticks));
        }
        self.layers[self.len] = Layer { local, step: 0 };
        self.len += 1;
    }

    /// Every layer a tick on, and the velocity then.
    fn advance(&mut self, ticks: u32) -> Local {
        for layer in &mut self.layers[..self.len] {
            layer.step = layer.step.saturating_add(1);
        }
        if let Some(top) = (0..self.len).rev().find(|&i| ticks == 0 || self.layers[i].step >= ticks) {
            self.layers.copy_within(top..self.len, 0);
            self.len -= top;
            self.layers[self.len..].fill(Layer::default());
        }
        self.now(ticks)
    }

    /// Already at `local`, no blend going.
    pub(super) fn at(local: Local) -> Self {
        let mut layers = [Layer::default(); LAYERS];
        layers[0] = Layer { local, step: u32::MAX };
        Self { layers, len: 1 }
    }
}

impl Kinematics {
    /// Whether the keys sprint (SPRINT and FORWARD, none of BACK, FIRE,
    /// CROUCH, AIM).
    pub(super) fn sprints(keys: u32) -> bool {
        keys & key::SPRINT != 0
            && keys & key::FORWARD != 0
            && keys & (key::BACK | key::FIRE | key::CROUCH | key::AIM) == 0
    }

    /// [A318] Whether the keys hold the client's sprint state: [`Self::sprints`]. The start predicates (`sprint_predicate` 0x2FBC90,
    /// `is_trying_to_sprint` 0x2FC1F0) test SPRINT and FORWARD with none of `0x122` (BACK, FIRE, CROUCH); AIM both refuses and ends
    /// the state (PROVEN, A364 P10, `docs/notes/sprint_state.md`; fx-review A328 on the movement FSM built in 0x2FAB70): 0x2FBD50 (to
    /// stand_run) and 0x2FBCE0 (to stand_on_site) leave when `sprint_predicate` fails or AIM (keys +0x330 bit 0x80, 0x2FBD65 /
    /// 0x2FBCF5) is held. `can_sprint`'s gates (a reload, the aim's way out, a stagger, the legs, the bot's own low stamina) reach the
    /// reckoned body as keys without SPRINT (`BodyTrack::as_taken`). The live game agrees: humans holding SPRINT + FORWARD + AIM move at a
    /// median 3.69 m/s (89 worlds), 5.59 without AIM. The state ends on the release tick (fx-smoke: the client's flag, 2,524 worlds).
    pub(super) fn sprint_state(keys: u32) -> bool {
        Self::sprints(keys)
    }

    /// The velocity the keys ask for, in the body's frame, for a body at
    /// `level` × the desired speeds.
    pub(super) fn target_local(&self, keys: u32, level: f32) -> Local {
        self.target_local_with(keys, level, SpeedBonuses::default())
    }

    /// [`Self::target_local`] with per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`).
    pub(super) fn target_local_with(&self, keys: u32, level: f32, bonuses: SpeedBonuses) -> Local {
        let held = |bit| f32::from(u8::from(keys & bit != 0));
        let ahead = held(key::FORWARD) - held(key::BACK);
        let left = held(key::LEFT) - held(key::RIGHT);
        if ahead == 0.0 && left == 0.0 {
            return [0.0, 0.0];
        }
        let n = ahead.hypot(left);
        if Self::sprints(keys) {
            let speed = self.sprint * level;
            return [ahead / n * speed, left / n * speed];
        }
        // [register #24] The client's aimed class follows the weapon's aim state (`weapon_core::is_aimed`, PROVEN:
        // `mapdata::controller::speed::Gait::Move`), which the AIM key starts unless the aim gate 0x2FC2A0 refuses it (a sprint
        // state, the hands); the AIM key stands for it here.
        let crouched = keys & key::CROUCH != 0;
        let aiming = keys & key::AIM != 0;
        let class = match (crouched, aiming) {
            (false, false) => self.walk,
            (false, true) => self.aim,
            (true, false) => self.crouch,
            (true, true) => self.crouch_aim,
        };
        let base = if ahead > 0.0 {
            class[0]
        } else if ahead < 0.0 {
            class[2]
        } else {
            class[1]
        };
        let mut roll = 1.0;
        if crouched {
            roll *= 1.0 + bonuses.crouch_speed;
        }
        if ahead < 0.0 {
            roll *= 1.0 + bonuses.backpedal_speed;
        }
        let scale = if aiming { (level + bonuses.aim_sum).max(0.0) } else { level };
        let speed = base * roll * scale;
        [ahead / n * speed, left / n * speed]
    }

    /// The world velocity the keys ask for at `yaw`.
    #[cfg(test)]
    pub(super) fn target_velocity(&self, keys: u32, yaw: f32, level: f32) -> [f32; 2] {
        to_world(self.target_local(keys, level), yaw)
    }

    /// The body's speed level from a world: its speed over the desired one
    /// of its keys, if it moved steadily under keys that have one.
    #[cfg(test)]
    fn level_of(&self, keys: u32, speed: f32) -> Option<f32> {
        self.level_of_with(keys, speed, SpeedBonuses::default(), 0.0)
    }

    /// [`Self::level_of`] accounting for per-place rev 76-78 movement bonuses, and without `term`, what the body carries adds to its
    /// kit's own factor.
    pub(super) fn level_of_with(&self, keys: u32, speed: f32, bonuses: SpeedBonuses, term: f32) -> Option<f32> {
        self.level_raw_with(keys, speed, bonuses).map(|raw| raw - term).filter(|level| (0.85..=1.15).contains(level))
    }

    /// [A331] A world's speed over the desired one of its keys, with no band, the place's rev 76-78 movement bonuses counted: none
    /// for keys with no desired speed.
    pub(super) fn level_raw_with(&self, keys: u32, speed: f32, bonuses: SpeedBonuses) -> Option<f32> {
        let held = |bit| f32::from(u8::from(keys & bit != 0));
        let ahead = held(key::FORWARD) - held(key::BACK);
        let left = held(key::LEFT) - held(key::RIGHT);
        if ahead == 0.0 && left == 0.0 {
            return None;
        }
        if Self::sprints(keys) {
            return (self.sprint >= 0.5).then(|| speed / self.sprint);
        }
        let crouched = keys & key::CROUCH != 0;
        let aiming = keys & key::AIM != 0;
        let class = match (crouched, aiming) {
            (false, false) => self.walk,
            (false, true) => self.aim,
            (true, false) => self.crouch,
            (true, true) => self.crouch_aim,
        };
        let base = if ahead > 0.0 {
            class[0]
        } else if ahead < 0.0 {
            class[2]
        } else {
            class[1]
        };
        let mut roll = 1.0;
        if crouched {
            roll *= 1.0 + bonuses.crouch_speed;
        }
        if ahead < 0.0 {
            roll *= 1.0 + bonuses.backpedal_speed;
        }
        let nominal = base * roll;
        if nominal < 0.5 {
            return None;
        }
        let scale = speed / nominal;
        Some(if aiming { scale - bonuses.aim_sum } else { scale })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_and_direction_are_inverse_and_angles_wrap() {
        for yaw in [-3.0_f32, -1.0, 0.0, 0.5, 2.0, 3.1] {
            assert!((yaw_of(forward(yaw)) - yaw).abs() < 1e-5, "{yaw}");
        }
        assert!((wrap(3.0 * PI) - PI).abs() < 1e-5);
        assert!((wrap(-PI) - PI).abs() < 1e-5);
        assert!((wrap(0.25 - TAU) - 0.25).abs() < 1e-5);
        let (a, b) = (forward(0.4), forward(0.4 + 8.0 * PI));
        assert!((a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4);
    }

    #[test]
    fn keys_give_the_desired_speeds_of_the_code() {
        let k = Kinematics::default();
        let speed = |keys| {
            let [a, l] = k.target_local(keys, 1.0);
            a.hypot(l)
        };
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(close(speed(key::FORWARD), 3.71));
        assert!(close(speed(key::LEFT), 2.6429));
        assert!(close(speed(key::BACK), 3.18));
        assert!(
            close(speed(key::FORWARD | key::LEFT), 3.71),
            "forward diagonals"
        );
        assert!(close(speed(key::BACK | key::RIGHT), 3.18), "back diagonals");
        assert!(close(speed(key::FORWARD | key::SPRINT), 5.2562));
        assert!(
            close(speed(key::FORWARD | key::RIGHT | key::SPRINT), 5.2562),
            "a diagonal sprints"
        );
        assert!(
            close(speed(key::FORWARD | key::SPRINT | key::FIRE), 3.71),
            "no sprint firing"
        );
        assert!(close(speed(key::FORWARD | key::CROUCH | key::SPRINT), 2.65));
        assert!(close(speed(key::FORWARD | key::AIM), 3.18));
        assert!(close(speed(key::BACK | key::CROUCH | key::AIM), 1.5503));
        assert_eq!(speed(key::FORWARD | key::BACK), 0.0);
        assert_eq!(speed(key::LEFT | key::RIGHT), 0.0);
        // At yaw 0 forward is +z, LEFT is -x (a positive yaw turns left).
        let at = |keys| k.target_velocity(keys, 0.0, 1.0);
        assert!(close(at(key::FORWARD)[1], 3.71));
        assert!(close(at(key::LEFT)[0], -2.6429));
        assert!(close(at(key::RIGHT)[0], 2.6429));
        assert!(close(k.target_velocity(key::FORWARD, 0.0, 0.95)[1], 3.71 * 0.95));
    }

    #[test]
    fn speed_bonuses_scale_aim_crouch_and_backpedal_but_not_sprint() {
        let k = Kinematics::default();
        let bonuses = SpeedBonuses { aim_sum: 0.12, crouch_speed: 0.12, backpedal_speed: 0.08 };
        let mag = |local: Local| local[0].hypot(local[1]);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // Sprint ignores all three bonuses.
        assert!(close(mag(k.target_local_with(key::FORWARD | key::SPRINT, 1.0, bonuses)), 5.2562));
        // Aimed forward adds aim_sum to level (AMMO_POUCH +12 %).
        let aimed = mag(k.target_local_with(key::FORWARD | key::AIM, 0.95, bonuses));
        assert!(close(aimed, 3.18 * (0.95 + 0.12)));
        assert!(close(k.level_raw_with(key::FORWARD | key::AIM, aimed, bonuses).unwrap(), 0.95));
        // Crouched backpedal stacks crouch * backpedal and aimed adds aim_sum.
        let cb = mag(k.target_local_with(key::BACK | key::CROUCH | key::AIM, 1.0, bonuses));
        assert!(close(cb, 1.5503 * 1.12 * 1.08 * 1.12));
        assert!(close(k.level_raw_with(key::BACK | key::CROUCH | key::AIM, cb, bonuses).unwrap(), 1.0));
    }

    #[test]
    fn a_step_up_a_marked_ramp_covers_its_grades_cosine_and_any_other_step_all_of_it() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let cos45 = std::f32::consts::FRAC_1_SQRT_2;
        // A 45 degree ramp with its mark: a step of 0.25 m that rises 0.25 m covers cos 45 of the run.
        let up = slope_share(0.25, 0.25, Some(45.0));
        assert!(close(up, cos45), "{up}");
        // The sprint's ground speed there: 5.1 x 0.707 = 3.6 m/s, the client's on Cologne's stairs.
        assert!(close(5.1 * up, 3.606), "{}", 5.1 * up);
        // Across a ramp: the step's own grade, not the face's.
        assert!(close(slope_share(0.25, 0.1, Some(45.0)), 0.25 / 0.25f32.hypot(0.1)));
        assert_eq!(slope_share(0.25, 0.25, None), 1.0, "no mark (real stairs): full speed");
        assert_eq!(slope_share(0.25, -0.25, Some(45.0)), 1.0, "down a ramp: all of it");
        assert_eq!(slope_share(0.25, 0.0, Some(45.0)), 1.0, "a flat step on a marked floor");
        assert_eq!(slope_share(0.0, 0.3, Some(45.0)), 1.0, "no run: nothing to shorten");
        assert_eq!(Kinematics::default().ramp_min_deg, 35.0);
    }

    #[test]
    fn a_new_velocity_is_blended_in_over_six_ticks() {
        let k = Kinematics::default();
        let mut blend = Blend::default();
        let target = k.target_local(key::FORWARD, 1.0);
        let speeds: Vec<f32> = (0..8)
            .map(|_| blend.tick(target, k.blend_ticks)[0])
            .collect();
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(
            close(speeds[0], 3.71 / 6.0) && close(speeds[5], 3.71) && close(speeds[7], 3.71),
            "{speeds:?}"
        );
        assert!((k.level_of(key::FORWARD, 3.71 * 1.05).unwrap() - 1.05).abs() < 1e-4);
        assert_eq!(k.level_of(key::FORWARD, 1.0), None);
    }

    /// [A318] From rest, forward for two ticks, then left: the forward layer keeps its own ramp under the
    /// left one (the client's lexeme stack) and reaches the left velocity when its ramp is full.
    #[test]
    fn an_interrupted_blend_keeps_the_layers_under_it_ramping() {
        let close = |a: Local, b: Local| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4;
        let (fwd, left) = ([3.71, 0.0], [0.0, 2.65]);
        let mut blend = Blend::default();
        let mut layers = Vec::new();
        for target in [fwd, fwd, left, left, left, left, left, left, left] {
            layers.push(blend.tick(target, 6));
        }
        assert!(close(layers[1], [3.71 * 2.0 / 6.0, 0.0]));
        assert!(close(layers[2], [3.71 * 5.0 / 12.0, 2.65 / 6.0]), "{:?}", layers[2]);
        assert!(close(layers[3], [3.71 * 16.0 / 36.0, 2.65 * 2.0 / 6.0]), "{:?}", layers[3]);
        assert!(close(layers[7], left));
        assert!(close(layers[8], left));
    }
}
