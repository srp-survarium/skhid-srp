//! The motor's keys and view turn with no route in it: the eased turn of the view, the walk keys' eight-way pick and how long
//! a set is held, and the ticks that only turn, stand, rest or step straight to a point.

use std::f32::consts::PI;

use mapdata::Vec3;

use super::super::encode::Decision;
use super::super::kin::{TICK_S, wrap, yaw_of};
use super::super::rng::Rng;
use super::{Floor, Motor, Pose};
use super::jump_ahead::Lining;
use crate::v026g::drive::key;
#[cfg(test)]
use super::counters::counts;

/// The walk keys are the set nearest the way to go, and a set is held at
/// least this many ticks (100 ms) while the way stays within
/// [`KEY_FORCE_RAD`] of it: no chatter between two sets at a boundary. A
/// human holds a set 100 ms or more in 92 % of his holds (574 players in 12+
/// live matches), a one-tick hold is 1-2 %.
pub(super) const KEY_HOLD_TICKS: u32 = 2;
/// [keys] On open floors ([`Floor::Open`]: no lip or fall next to them) a set is held at least this many ticks (200 ms) …
pub(super) const KEY_HOLD_OPEN_TICKS: u32 = 4;
/// … and after that kept while the way stays within this much past its sector's edge, radians (8 degrees): a way that hovers at the
/// boundary of two sets no longer changes the set each hold. The key-source trace of one bench match (level_06 batteries, seed 1,
/// `key_sources`): the pick owned a set in 644 of 667 chatters (6+ changes of the walk set in 2 s) and changed its set 2,368 times
/// after its two ticks' hold against 95 for a swung way. In the owner's 14 local matches the bots' walk sets were held 150 ms
/// (median; diagonal sets 100 ms, 51 % of them one or two inputs), his 300 ms. Off open floors the two ticks and the nearest set
/// stay: a set held past the boundary walks the body up to the band's angle off its line, which an edge's floor does not have.
pub(super) const KEY_BAND_RAD: f32 = 8.0 * std::f32::consts::PI / 180.0;
// The band stays well inside a sector's half-width.
const _: () = assert!(KEY_BAND_RAD < std::f32::consts::FRAC_PI_8);

/// A set is let go at once when the way to go is this far from it, radians
/// (more than a sector and a half: the facing swung round).
const KEY_FORCE_RAD: f32 = 3.0 * std::f32::consts::FRAC_PI_8;

/// The walk key set held: its sector (45 degrees apart, 0 forward, positive
/// to the left), the motor's tick it was last used and for how many ticks it
/// has been held.
#[derive(Clone, Copy, Debug)]
pub(super) struct KeyHold {
    pub(super) sector: i32,
    pub(super) at: u32,
    pub(super) held: u32,
}

/// Whether a key set is one the client sprints on: FORWARD, alone or with one side key, no BACK.
pub(super) fn forward_set(keys: u32) -> bool {
    keys & key::FORWARD != 0 && keys & key::BACK == 0
}

impl Motor {
    /// [keys] Whether this tick's walk keys are the eight-way pick's ([`Motor::pick_keys`]), for the debug trace of where a key
    /// change comes from (`key_sources`).
    pub(crate) fn picked(&self) -> bool {
        self.key_pick.picked_at == Some(self.decision.clock)
    }

    /// The walk keys for a way to go `relative` to the facing (positive to
    /// the left): the set of the eight nearest the way, held at least
    /// [`KEY_HOLD_TICKS`] unless the way swung round. The body moves where
    /// the keys point and the view turns on its own: a player's keys and
    /// mouse. (A dither between the two nearest sets for a mean track was
    /// tried: its minor holds weave the body 0.25 m off the line and it fell
    /// off ledges it walks with the nearest set alone.)
    pub(super) fn pick_keys(&mut self, relative: f32, floor: Floor) -> u32 {
        use std::f32::consts::{FRAC_PI_4, FRAC_PI_8};
        let relative = wrap(relative);
        let nearest = (relative / FRAC_PI_4).round() as i32;
        let held = self
            .key_pick.key_hold
            .filter(|hold| self.decision.clock.wrapping_sub(hold.at) <= 2);
        // [keys] On open floors the longer hold and the band past the sector's edge.
        let (hold_ticks, band) = match floor {
            Floor::Open => (KEY_HOLD_OPEN_TICKS, KEY_BAND_RAD),
            Floor::Edge => (KEY_HOLD_TICKS, 0.0),
        };
        let (sector, ticks) = match held {
            Some(hold) if hold.sector == nearest || {
                let off = wrap(relative - hold.sector as f32 * FRAC_PI_4).abs();
                (hold.held < hold_ticks && off <= KEY_FORCE_RAD) || off <= FRAC_PI_8 + band
            } =>
            {
                (hold.sector, hold.held + 1)
            }
            _ => (nearest, 1),
        };
        #[cfg(test)]
        counts::key(
            held.is_some(),
            held.is_some_and(|hold| hold.sector != sector),
            held.map_or(0, |hold| hold.held),
        );
        // [keys] The debug trace of where a key change comes from (`key_sources`).
        match held {
            None => super::super::key_sources::pick(super::super::key_sources::Pick::Fresh),
            Some(hold) if hold.sector != sector && hold.held < hold_ticks => super::super::key_sources::pick(super::super::key_sources::Pick::Forced),
            Some(hold) if hold.sector != sector => super::super::key_sources::pick(super::super::key_sources::Pick::AfterHold),
            Some(_) => {}
        }
        self.key_pick.picked_at = Some(self.decision.clock);
        self.key_pick.key_hold = Some(KeyHold {
            sector,
            at: self.decision.clock,
            held: ticks,
        });
        keys_toward(sector as f32 * FRAC_PI_4)
    }

    /// The keys a lining up lets through ([`Self::lining_up`]): no crouch (a crouched body seldom jumps: 9 route jumps of 12
    /// pressed crouched did in the owner's matches, 6 unstick jumps of 23, against 149 of 159 standing; `player_bots_stuck.md`
    /// §8.9), and no sprint unless the lining keeps it ([`Self::keeps_sprint`]). The drive's one rule for it, after every other
    /// stage: a forecast press's plan is flown with the keys this lets through, so its chain and the body's keys stay one.
    pub(crate) fn lined_keys(&self, keys: u32) -> u32 {
        match self.decision.lining {
            Lining::No => keys,
            Lining::Walk => keys & !(key::CROUCH | key::SPRINT),
            Lining::Sprint => keys & !key::CROUCH,
        }
    }

    /// The tick's turn toward `yaw` and `pitch` from the pose: eased, within
    /// the top speed and change of speed, never past the aim.
    pub(super) fn turn_toward(&mut self, pose: &Pose, yaw: f32, pitch: f32) -> (f32, f32) {
        self.turn_fed(pose, yaw, pitch, (0.0, 0.0))
    }

    /// [NV1] A tick of the view's turn toward `yaw`, the pitch kept, at the bots' own turn limits ([`Self::turn_toward`]): the
    /// ladder's hop turning to its way before its jump. A tick of its own, as [`Self::aim_still`]'s: the clock on, no walk, no
    /// look.
    pub(crate) fn turn_to(&mut self, pose: &Pose, yaw: f32) -> (f32, f32) {
        self.next_tick();
        self.gait.walking = false;
        self.gait.sprinting = false;
        self.gait.facing_ticks = 0;
        self.view.look = None;
        self.turn_toward(pose, yaw, pose.pitch)
    }

    /// [NV1] The view's turn stopped, its rate zeroed: a hop's turn that ended with no press, so the walk after it does not carry
    /// its rate on.
    pub(crate) fn stop_turn(&mut self) {
        self.view.rate = (0.0, 0.0);
    }

    /// [NV1] The ticks this motor's own turn ([`Self::turn_to`], its skill's limits) takes from rest to bring a view within
    /// `within` of a turn of `angle` radians, at most `cap`: the hop's turn's budget.
    pub(crate) fn turn_ticks(&self, angle: f32, within: f32, cap: u32) -> u32 {
        let mut motor = self.clone();
        motor.view.rate = (0.0, 0.0);
        motor.view.turn_time = None;
        let mut pose = Pose::default();
        let target = wrap(angle);
        for tick in 0..cap {
            if wrap(target - pose.yaw).abs() <= within {
                return tick;
            }
            let (turn, _) = motor.turn_toward(&pose, target, 0.0);
            pose.yaw = wrap(pose.yaw + turn);
        }
        cap
    }

    /// [`Self::turn_toward`] onto the aim, following its turn rate
    /// ([`Self::track`]).
    pub(super) fn aim_toward(&mut self, pose: &Pose, yaw: f32, pitch: f32) -> (f32, f32) {
        let feed = self.view.track.unwrap_or((0.0, 0.0));
        self.turn_fed(pose, yaw, pitch, feed)
    }

    /// [`Self::turn_toward`] with the aim turning at `feed` (radians a
    /// second): the ease asks the rate to close the gap and that rate too.
    /// The aim is where the target is at this tick, so a turn of the whole
    /// gap at one tick needs none of it: at a time constant of `turn_time`
    /// the part of the rate the ease leaves behind is `1 - tick / turn_time`
    /// of it, and that is what is added (none at a tick's time constant).
    fn turn_fed(&mut self, pose: &Pose, yaw: f32, pitch: f32, feed: (f32, f32)) -> (f32, f32) {
        let feel = &self.feel;
        let skill = self.view.skill;
        let turn_time = self.view.turn_time.unwrap_or(feel.turn_time_s).max(0.02);
        let share = (1.0 - TICK_S / turn_time).max(0.0);
        let ease = |rate: &mut f32, left: f32, feed: f32| {
            let cap = feel.max_turn_speed + skill.clamp(0.0, 1.0) * (feel.max_turn_speed_top - feel.max_turn_speed).max(0.0);
            let want = (left / turn_time + feed * share).clamp(-cap, cap);
            let step = feel.max_turn_accel * TICK_S;
            *rate += (want - *rate).clamp(-step, step);
            let mut turn = *rate * TICK_S;
            // Not past the aim: a player slows into it.
            if turn * left <= 0.0 && left.abs() > 1e-4 {
                turn = 0.0;
                *rate = 0.0;
            } else if turn.abs() > left.abs() {
                turn = left;
                *rate = left / TICK_S;
            }
            turn
        };
        let yaw_left = wrap(yaw - pose.yaw);
        let pitch_left = pitch - pose.pitch;
        let (mut yaw_rate, mut pitch_rate) = self.view.rate;
        let turn = (
            ease(&mut yaw_rate, yaw_left, feed.0),
            ease(&mut pitch_rate, pitch_left, feed.1),
        );
        self.view.rate = (yaw_rate, pitch_rate);
        turn
    }

    pub(super) fn sway(&mut self) -> f32 {
        self.view.t += TICK_S;
        self.feel.sway * (self.view.phase + self.view.t * 2.0 * PI / self.feel.sway_period_s).sin()
    }

    /// The decision of one tick standing and looking at `aim`.
    pub(crate) fn aim_still(&mut self, pose: &Pose, aim: (f32, f32)) -> Decision {
        self.next_tick();
        self.gait.walking = false;
        self.gait.sprinting = false;
        self.gait.facing_ticks = 0;
        self.view.look = None;
        let turn = self.aim_toward(pose, aim.0, aim.1);
        let keys = self.step_walk_off(None, pose, 0);
        Decision { keys, turn }
    }

    /// The decision of one tick that steps straight to `to`, a metre or
    /// two off, no route (a take's stand round a battery, or a step back
    /// out of a nook the walk grid has no line from): the legs pick the key
    /// of the eight ways nearest the way to go while the view turns to
    /// `aim`, else keeps its yaw; no sprint.
    pub(crate) fn step_to(&mut self, pose: &Pose, to: Vec3, aim: Option<(f32, f32)>) -> Decision {
        self.next_tick();
        // Moved by keys off any route: the hop's trail is not the way.
        self.hops.trail.clear();
        self.gait.sprinting = false;
        self.gait.facing_ticks = 0;
        self.view.look = None;
        let turn = match aim {
            Some((yaw, pitch)) => self.aim_toward(pose, yaw, pitch),
            None => self.turn_toward(pose, pose.yaw, pose.pitch),
        };
        let (dx, dz) = (to.x - pose.feet.x, to.z - pose.feet.z);
        let raw_keys = if dx.abs() + dz.abs() < 1e-3 {
            0
        } else {
            keys_toward(wrap(yaw_of([dx, dz]) - (pose.yaw + turn.0)))
        };
        let keys = self.step_walk_off(None, pose, raw_keys);
        self.gait.walking = keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0;
        Decision { keys, turn }
    }

    /// The decision of one tick standing still and looking about.
    pub(crate) fn stand(&mut self, pose: &Pose, rng: &mut Rng) -> Decision {
        self.next_tick();
        self.gait.walking = false;
        self.gait.sprinting = false;
        self.gait.facing_ticks = 0;
        let (low, high) = self.feel.look_every_s;
        let (aim, ticks) = match self.view.look {
            Some((aim, ticks)) if ticks > 0 => (aim, ticks - 1),
            _ => (
                wrap(pose.yaw + rng.range(-self.feel.look_turn, self.feel.look_turn)),
                (rng.range(low, high) / TICK_S) as u32,
            ),
        };
        self.view.look = Some((aim, ticks));
        let turn = self.turn_toward(pose, aim, 0.0);
        let keys = self.step_walk_off(None, pose, 0);
        Decision { keys, turn }
    }

    /// Hands off: no keys, no turn (dead, or waiting for a world).
    pub(crate) fn rest(&mut self) -> Decision {
        self.next_tick();
        self.hops.trail.clear();
        self.view.rate = (0.0, 0.0);
        self.gait.walking = false;
        self.gait.sprinting = false;
        self.gait.facing_ticks = 0;
        self.view.look = None;
        Decision::default()
    }
}

/// The keys of the eight ways nearest `relative` (the way to go less the
/// view's yaw; a positive angle is to the left, `kin`).
pub(crate) fn keys_toward(relative: f32) -> u32 {
    use std::f32::consts::FRAC_PI_4;
    let sector = (wrap(relative) / FRAC_PI_4).round() as i32;
    match sector.rem_euclid(8) {
        0 => key::FORWARD,
        1 => key::FORWARD | key::LEFT,
        2 => key::LEFT,
        3 => key::BACK | key::LEFT,
        4 => key::BACK,
        5 => key::BACK | key::RIGHT,
        6 => key::RIGHT,
        _ => key::FORWARD | key::RIGHT,
    }
}
