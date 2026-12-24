//! [patch 143] The strike with a carried battery: when one lands, and keeping out of an enemy carrier's reach.
//!
//! Exe patch 143 (`docs/notes/battery-hit.md`, `client-patches/rust/patches/src/battery_hit.rs`, PROVEN in its code):
//! - **The input:** the melee key (input bit 27, 0x8000000, `player_bots.md`'s input table) held while carrying, not in
//!   the air (`battery_hit::on_wants_swing`, `vostok/battery_hit.rs` `melee_down`: the actions +330h bit 27, as
//!   `weapon_core::melee_pred` 0x2E4100 reads it). Held, it swings again once a strike ends.
//! - **The timing:** press to impact 0.2 s (`battery_hit::TIMES.swing`, 6 frames at 30 a second), 0.55 s a strike.
//! - **The reach:** one melee bullet from the eye at the swing's end, the bullet's length the carrier's primary gun's
//!   melee distance (`vostok/battery_hit.rs` `strike`, `gun.melee_distance()`, the gun's +578h; `melee.data.distance` in the
//!   game data, 1.7 m for every gun of the stock archive), along the first of 15 rays (a 0.6 m wide grid on the plane
//!   0.7 m ahead of the look) whose first hit is a living body.
//! - **The damage:** the gun's melee data, blunt with an attacker: patch 108 deals 1000 (`docs/notes/hand-kill.md`), a
//!   kill on any zone.
//!
//! So a body whose hit volume is within the melee distance of a carrier's eye dies at his next strike. The bots keep
//! their centre farther from a carrier they see than that distance, plus the body's radius (the stand capsule's half
//! width, `mapdata::grid::Body::radius`), plus the carrier's walk in the swing's 0.2 s (the run's 3.5 m/s times the
//! carrier's 0.95, [`super::switch_take::CARRIER_SHARE`]): what he closes before his strike lands. A body that wins by its strike
//! (Arms Race's last rung) is not carrying the battery somewhere, it comes for them: they begin to back off sooner.

use super::view::Place;
use mapdata::Vec3;

/// Press to impact, seconds (`battery_hit::TIMES.swing`: 6 frames of 30 a second).
const SWING_S: f32 = 6.0 / 30.0;
/// A press to the next strike's first moment, ms (`battery_hit::TIMES`: the swing and the way back, 16.5 frames).
const CYCLE_MS: u32 = 550;
/// A body's surface is this far before its middle where a strike at the chest meets it, metres. GUESS from the hit boxes.
const CHEST_HALF_M: f32 = 0.2;
/// A strike is pressed with this much of its reach to spare, metres: the two bodies are reckoned, not seen where they will be.
const SPARE_M: f32 = 0.2;
/// The keep-off's goal is this far past the reach, metres: out of it with a step to spare.
const STEP_OUT_M: f32 = 0.5;

/// The largest melee distance of the game data's guns, metres (`item_params::ItemParams::melee_distance`): a carrier's
/// strike reaches as far as his primary gun's.
pub(super) fn melee_distance_m() -> f32 {
    static LARGEST: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *LARGEST.get_or_init(|| {
        survarium::v026g::item_params::all()
            .iter()
            .filter(|item| item.gun.is_some())
            .map(|item| item.melee_distance)
            .fold(0.0, f32::max)
    })
}

/// How near a body's centre may be to a carrier's feet (across, metres) before his next strike can reach it: the melee
/// distance, the body's radius and the carrier's walk in the swing.
pub(super) fn reach_m(melee_m: f32, body_radius_m: f32) -> f32 {
    melee_m + body_radius_m + super::switch_take::RUN_MPS * super::switch_take::CARRIER_SHARE * SWING_S
}

/// How much farther than its reach the others keep from a body that wins by its strike, metres: its walk in `keep_s` seconds.
pub(super) fn head_start_m(keep_s: f32) -> f32 {
    super::switch_take::RUN_MPS * super::switch_take::CARRIER_SHARE * keep_s
}

/// A point of a body, where it is at the press and how it moves over the ground, m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Moving {
    pub(super) at: Vec3,
    pub(super) velocity: [f32; 2],
}

impl Moving {
    /// Where it is when a swing begun now ends.
    fn at_impact(self) -> Vec3 {
        self.at + Vec3::new(self.velocity[0] * SWING_S, 0.0, self.velocity[1] * SWING_S)
    }
}

/// Whether a strike pressed now lands on the body whose `chest` it is, both going on as they go: the strike's line leaves the `eye` at
/// the swing's end and is `melee_m` long. With the chest's own way out of reach now but not then, it lands; the other way it does not.
pub(super) fn lands(eye: Moving, chest: Moving, melee_m: f32) -> bool {
    (chest.at_impact() - eye.at_impact()).length() <= melee_m + CHEST_HALF_M - SPARE_M
}

/// The ways out of a striker's reach other than straight from him, tried in this order: radians round him.
const ROUND: [f32; 4] = [0.8, -0.8, 1.5, -1.5];

/// The points `m` from `him` a body at `me` may back off to: straight from him, then round him to both sides.
pub(super) fn ways_off(me: Vec3, him: Vec3, m: f32) -> impl Iterator<Item = Vec3> {
    let away = (me.x - him.x, me.z - him.z);
    let far = away.0.hypot(away.1).max(1e-3);
    std::iter::once(0.0).chain(ROUND).map(move |turn: f32| {
        let (sin, cos) = turn.sin_cos();
        let (x, z) = ((away.0 * cos - away.1 * sin) / far, (away.0 * sin + away.1 * cos) / far);
        Vec3::new(him.x + x * m, me.y, him.z + z * m)
    })
}

/// The nearest carrier within `reach` of `me` among `carriers` (each where the bot sees him), and where to step to be
/// out of it: on the line from him through `me`, [`STEP_OUT_M`] past the reach. A carrier on its very spot gives no
/// line: none.
pub(super) fn keep_off(me: Vec3, carriers: impl IntoIterator<Item = (Place, Vec3)>, reach: f32) -> Option<(Place, Vec3)> {
    let (who, at, d) = carriers
        .into_iter()
        .map(|(who, at)| (who, at, me.distance_xz(at)))
        .filter(|&(_, _, d)| d < reach)
        .min_by(|a, b| a.2.total_cmp(&b.2))?;
    if d < 1e-3 {
        return None;
    }
    let out = reach + STEP_OUT_M;
    let (dx, dz) = ((me.x - at.x) / d, (me.z - at.z) / d);
    Some((who, Vec3::new(at.x + dx * out, me.y, at.z + dz * out)))
}

/// [measure] The strikes a bot pressed the key for this match. The key goes down again on every other tick while he is in reach, so
/// one a swing's cycle is counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Swings {
    pub(super) count: u32,
    last: Option<u32>,
}

impl Swings {
    /// The key went down at `time`.
    pub(super) fn pressed(&mut self, time: u32) {
        if self.last.is_none_or(|last| time >= last.saturating_add(CYCLE_MS)) {
            self.count += 1;
            self.last = Some(time);
        }
    }
}

/// [measure] The keep-off over a match, a bot's: ticks it took the legs, the times it began, and those it could not (its
/// way out not a fine goal).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct KeepCounts {
    pub(super) ticks: u32,
    pub(super) began: u32,
    pub(super) no_way: u32,
}

impl KeepCounts {
    pub(super) fn add(&mut self, other: &Self) {
        self.ticks += other.ticks;
        self.began += other.began;
        self.no_way += other.no_way;
    }

    pub(super) fn line(&self) -> String {
        format!(
            "carrier strike keep-off this match: bot ticks {} (seconds {:.1}), times begun {}, no way out {}",
            self.ticks,
            f64::from(self.ticks) * f64::from(survarium::v026g::match_msgs::TICK_MS) / 1000.0,
            self.began,
            self.no_way
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reach from the exe's numbers: 1.7 m of melee, the 0.38 m radius, 3.71 * 0.95 m/s for 0.2 s.
    #[test]
    fn the_reach_is_the_melee_the_body_and_the_lunge() {
        assert_eq!(melee_distance_m(), 1.7, "every gun of the stock archive");
        let reach = reach_m(1.7, 0.38);
        assert!((reach - (1.7 + 0.38 + 3.71 * 0.95 * 0.2)).abs() < 1e-4, "{reach}");
    }

    /// A strike lands on what is in its reach when it ends, not when it is pressed: a man walking into it is hit from farther, one
    /// walking away from it is missed from nearer.
    #[test]
    fn a_strike_lands_where_the_bodies_are_when_the_swing_ends() {
        let body = |x: f32, vx: f32| Moving { at: Vec3::new(x, 1.3, 0.0), velocity: [vx, 0.0] };
        let (still, coming, going) = (0.0, -3.5, 3.5);
        assert!(lands(body(0.0, still), body(1.65, still), 1.7));
        assert!(!lands(body(0.0, still), body(1.75, still), 1.7));
        assert!(lands(body(0.0, 3.5), body(2.35, still), 1.7), "its own run in the swing");
        assert!(lands(body(0.0, 3.5), body(3.0, coming), 1.7), "both");
        assert!(!lands(body(0.0, still), body(1.5, going), 1.7));
        let over = Moving { at: Vec3::new(1.0, 2.9, 0.0), velocity: [0.0, 0.0] };
        assert!(!lands(body(0.0, still), over, 1.7), "a step under him");
    }

    /// Straight from him first, then round him: every one as far from him as asked, and none on his other side.
    #[test]
    fn the_ways_off_a_striker_go_round_him_and_never_past_him() {
        let (me, him) = (Vec3::new(3.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 0.0));
        let ways: Vec<Vec3> = ways_off(me, him, 6.0).collect();
        assert_eq!(ways.len(), 5);
        assert!((ways[0] - Vec3::new(7.0, 1.0, 0.0)).length() < 1e-4, "{ways:?}");
        assert!(ways.iter().all(|way| (way.distance_xz(him) - 6.0).abs() < 1e-3 && way.x > him.x), "{ways:?}");
    }

    /// The key goes down on every other tick while he is in reach, and that is one strike a cycle.
    #[test]
    fn a_swing_pressed_over_and_over_counts_once_a_cycle() {
        let mut swings = Swings::default();
        for tick in (0..24).step_by(2) {
            swings.pressed(10_000 + tick * 50);
        }
        assert_eq!(swings.count, 2, "1.1 s of presses: at 0 and at 0.6 s");
    }

    /// Inside the reach the nearest carrier gives a step out on the line from him; outside it, none.
    #[test]
    fn a_carrier_within_the_reach_is_stepped_away_from() {
        let me = Vec3::new(0.0, 1.0, 0.0);
        let reach = 2.745;
        assert_eq!(keep_off(me, [(3, Vec3::new(3.0, 1.0, 0.0))], reach), None, "3 m: out of it");
        let (who, to) = keep_off(me, [(3, Vec3::new(2.5, 1.0, 0.0)), (4, Vec3::new(0.0, 1.0, 1.5))], reach).unwrap();
        assert_eq!(who, 4, "the nearer");
        assert!((to.x).abs() < 1e-5 && (to.z - (1.5 - reach - STEP_OUT_M)).abs() < 1e-5, "{to:?}");
        assert!(to.distance_xz(Vec3::new(0.0, 1.0, 1.5)) > reach);
    }
}
