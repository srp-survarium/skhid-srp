//! How a bot moves its body: the keys and the view's turn for each tick,
//! made to look like a player's hands.
//!
//! - **The view turns smoothly.** A player's mouse does not jump to a new
//!   heading: the view speeds up, turns and slows into it. The turn of a
//!   tick comes from a turning speed that eases toward what the remaining
//!   angle asks ([`Feel::turn_time_s`]), within a top speed and a top
//!   change of speed a tick, and never past the heading aimed at.
//! - **It walks while it turns**, as players do, and lets go of forward
//!   only for a turn of more than [`Feel::stop_turn`] (picking it up again
//!   once facing near the way).
//! - **It steers at a point ahead** on the route ([`super::path`]), so it
//!   rounds a corner in a curve; never a point it could not walk to in a
//!   line, or it would cut the corner into the wall (the look ahead is
//!   shortened till the line is clear).
//! - **It sprints on long straight stretches** only: after facing the way
//!   for a moment, and not into a sharp corner.
//! - **Its heading wanders a little** (a slow sway of a degree or two) and
//!   its view settles near level, so no two bots walk the same line.
//! - **Standing**, it looks about: a new look every second or two, eased
//!   into as any turn.
//! - **It hops when caught on rising ground**, as players jump over lips and
//!   ledges on the move: when a world puts the body well behind where its
//!   keys took the reckoning while the ground there climbs a little
//!   ([`Feel::hop_behind_m`]); at most once in a few seconds.
//! - **It lines up for a jump of its route** ([`Motor::jump_ahead`]): from
//!   [`LINE_UP_FROM_M`] before the take-off it walks to a run-up on the
//!   jump's own line, turns to the jump (standing, for a turn of more than
//!   [`LINE_UP_GO`]), and jumps walking along it from the take-off; it
//!   keeps to that line through the jump. A jump that did not get it up is
//!   tried again only from the run-up, [`JUMP_TRIES`] times in all; then
//!   it gives up on it ([`Walked::JumpFailed`]).
//!
//! The numbers are [`Feel`]'s: tuning, not game data.

mod counters;
mod forecast;
mod hop;
mod jump_ahead;
mod keys;
mod landing;
mod press;
mod state;
mod steer;
mod walk;

use std::collections::VecDeque;
use std::f32::consts::PI;

use mapdata::Vec3;

use super::kin::TICK_S;
use super::rng::Rng;
use super::tactics::ARRIVE_M;
use super::tuning::{Metres, Positive, Span};
use forecast::WatchNow;
use jump_ahead::Lining;
use landing::Stay;
use press::LinkTries;
use state::{
    DropWatch, GaitState, HopMemory, KeyPick, LandingState, PressForecast, RouteJump, SprintBar, TickDecision, ViewTurn,
    WalkSteering,
};
#[cfg(test)]
use super::link_time;
#[cfg(test)]
use state::LinkTiming;

pub(super) use counters::{press_casts, takeoff_rests};
pub(super) use forecast::PressFlyer;
#[cfg(test)]
pub(super) use jump_ahead::LIFT_TOP_M;
pub(super) use jump_ahead::{JUMP_FACING, SPRINT_LINE_UP_FROM_M};
pub(super) use keys::keys_toward;
pub(super) use landing::{UP_M, on_landing, on_landing_floor, on_top};
#[cfg(test)]
pub(super) use press::{LIFT_MAX_RISE_M, WALK_JUMP_TOP_M};
pub(super) use press::{JUMP_TRIES, JumpBy, RoutePress};
pub(super) use walk::exact_end_arrived;
#[cfg(test)]
pub(super) use counters::{
    band_jumps, counts, drop_aim, drop_walks, flown_presses, hop_off_drops, landings, lifts, low_presses, press_waits,
    sprint_gaps, sprint_jumps, sprint_turns, stays, step_aim, straight_jumps, walk_reach,
};
#[cfg(test)]
pub(super) use press::PressState;
pub(super) use jump_ahead::LIFT_WAIT_S;
pub(super) use press::{CapPressOff, TRY_KEPT_S, cap_press_off, press_due};
pub(super) use walk::{ARRIVE_ABOVE_M, ARRIVE_BELOW_M, ARRIVE_OVER_M};

/// The motor's tuning.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Feel {
    /// The time to take most of a turn, seconds: the turning speed asked is
    /// the remaining angle over this.
    pub(super) turn_time_s: f32,
    /// Top turning speed, radians a second (at skill 0, [`Motor::skill`]).
    pub(super) max_turn_speed: f32,
    /// [A416, human-steering 2.6] Top turning speed at skill 1, radians a second: the cap rises with the bot's skill from
    /// [`Self::max_turn_speed`] to this. The client has no turn cap (one yaw for view and body, 0x2D8AD0, human-steering
    /// `exe-movement-rules.md`, PROVEN); live humans while moving turn at P95 288 and P99 604 degrees a second (P99 standing 631),
    /// the bots were held at 286.5 (`max_turn_speed` 5.0 rad/s, their P99). So skill 0 keeps the humans' P95 and skill 1 reaches
    /// their P99 (10.54 rad/s). The skill's own turn time (`settle_s`, the reflex) still sets how fast a turn is asked.
    pub(super) max_turn_speed_top: f32,
    /// Top change of the turning speed, radians a second per second.
    pub(super) max_turn_accel: f32,
    /// The walk's keys are let go for a target more than this off the
    /// facing, radians (it turns on the spot) …
    stop_turn: f32,
    /// … and taken up again once the target is within this.
    go_turn: f32,
    /// The point steered at is this far ahead, metres, plus
    /// `look_ahead_per_speed` × speed.
    pub(super) look_ahead_m: f32,
    /// How far under a walked leg's floor a body is still on the route, m
    /// (`path::OFF_WALK_BELOW_M`); 1.5 (`path::OFF_ROUTE_HEIGHT_M`) is the old rule.
    pub(super) off_walk_below_m: f32,
    look_ahead_per_speed: f32,
    /// Sprint only with this much straight route ahead, metres …
    sprint_from_m: f32,
    /// … and stop sprinting with this little left before a corner.
    sprint_until_m: f32,
    /// Facing the way within this for `sprint_after_s` before a sprint.
    sprint_facing: f32,
    sprint_after_s: f32,
    /// A corner sharper than this ends a straight stretch, radians.
    corner: f32,
    /// The heading's sway: amplitude (radians) and period (seconds).
    sway: f32,
    sway_period_s: f32,
    /// The route's end is reached this near, metres.
    pub(super) arrive_m: f32,
    /// Standing, a new look every this many seconds (low, high) …
    look_every_s: (f32, f32),
    /// … turning by up to this, radians.
    look_turn: f32,
    /// The hop ([`Motor::hop_key`]), a jump while walking a route when
    /// the body was caught: a world put the body at least this far behind
    /// the reckoning along the way, metres …
    ///
    /// Players jump 0.98 times a minute (0.53-1.43), 94 % of them while
    /// moving, over lips and to free themselves (`player_bots_stuck.md`
    /// §6, the recordings). The hop's numbers are tuning, not measured:
    /// 1 m behind is §6's suggestion (a walk of 0.3 s; the stuck watch
    /// steps in at 1.5 s, `stuck.rs`), the rest a choice.
    hop_behind_m: f32,
    /// … and at least this share of the way the reckoning went since the
    /// world before: a body caught for a fifth of a world's period is, one
    /// a little slower than reckoned all along (up a slope, a few per cent)
    /// is not. Low, as the hop has to come at the first world that shows
    /// the catch: at the next the stuck watch takes over …
    hop_behind_share: f32,
    /// … while the ground climbs by this much (low, high), metres: the
    /// floors the reckoning walked about the body, or the route ahead;
    /// from a rough floor's unevenness to a step and a half (the grid
    /// walks up 0.6 m a cell) …
    hop_rise_m: Span,
    /// … within this, metres along the way.
    hop_look_m: f32,
    /// No hop while the heading is still this far from the way (a turn,
    /// a sprint round a corner: the reckoning is off there anyway),
    /// radians.
    hop_max_turn: f32,
    /// At most one hop in this, seconds: a few seconds, never spammy
    /// (a player's once a minute is mostly over things the bot's route
    /// jumps at its jump links) …
    hop_every_s: Positive,
    /// … and none this soon after a jump of the route.
    hop_after_jump_s: f32,
    /// The lip guard ([`drive::lip_guard`]): the ticks a walk's keys count held when they are played forward
    /// to a stop on a lip's floors; 0 is off (the default is 2).
    pub(super) lip_guard_ticks: u32,
    /// The look-ahead of a walk on a lip's floors, metres; 0 is off (the walk looks as far as anywhere; the default is 0.8).
    pub(super) lip_look_ahead_m: Metres,
    /// The highest jump link a route of a body that cannot sprint (a battery carrier) takes, metres: the
    /// client's standing jump (`STANDING_JUMP_M`, 0.998, PROVEN) and no sprint jump with a battery (PROVEN, 0x337040).
    pub(super) carrier_jump_m: Positive,
    /// A landing from a jump or planned drop of the route whose carried run (the planar velocity) goes more than this, degrees,
    /// from both the route's next leg and the way to the goal, or into a wall within its coast, is braked: the
    /// walk's keys are the ones against the run until it is slow (the owner's rule, 2026-10-27: a landing run is
    /// cancelled when it is against the bot's direction and path, and a wall is no direction). 0 is off (the counters ([`landings`]) count the landings either way). 60 is a GUESS to tune on the bench.
    pub(super) landing_cancel_deg: f32,
}

impl Default for Feel {
    fn default() -> Self {
        Self {
            turn_time_s: 0.15,
            max_turn_speed: 5.0,
            max_turn_speed_top: 604f32.to_radians(),
            max_turn_accel: 45.0,
            stop_turn: 1.4,
            go_turn: 0.7,
            look_ahead_m: 1.6,
            off_walk_below_m: super::path::OFF_WALK_BELOW_M,
            look_ahead_per_speed: 0.35,
            sprint_from_m: 10.0,
            sprint_until_m: 3.5,
            sprint_facing: 0.17,
            sprint_after_s: 0.3,
            corner: 0.6,
            sway: 0.025,
            sway_period_s: 3.7,
            arrive_m: ARRIVE_M,
            look_every_s: (0.8, 2.2),
            look_turn: 1.1,
            hop_behind_m: 1.0,
            hop_behind_share: 0.2,
            hop_rise_m: Span::of(0.25, 0.9),
            hop_look_m: 1.5,
            hop_max_turn: 0.35,
            hop_every_s: Positive::of(4.0),
            hop_after_jump_s: 2.0,
            lip_guard_ticks: 2,
            lip_look_ahead_m: Metres::of(0.8),
            carrier_jump_m: Positive::of(0.998),
            landing_cancel_deg: 60.0,
        }
    }
}

/// Where the body is, as the motor needs it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pose {
    pub(super) feet: Vec3,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    /// Ground speed, m/s.
    pub(super) speed: f32,
    /// The planar velocity (x, z), m/s: the way the body is carried.
    pub(super) velocity: [f32; 2],
    /// Hurt so it does not jump now ([`Hurt::may_jump`]), or on foot
    /// (`drive/on_foot.rs`): the motor presses no jump and counts no try at one.
    pub(super) no_jump: bool,
    /// Why the client takes no sprint jump now, if it does not (`base_player::can_sprint`, the sprint-jump RE §1.4):
    /// the cases the bot knows of. None: nothing known against it.
    pub(super) sprint_block: Option<SprintBlock>,
    /// In a fight or a rush ([`Feel::fight_lift`]): the body runs and an enemy is known near it or it is bound for the enemy
    /// base. Set by the driver; a calm body's low tops are jumped.
    pub(super) urgent: bool,
    /// What the legs are asked to do, from the play's pace (`Pace`), for the sprint rules.
    pub(super) gait: Gait,
    /// The floor under the body as the grid has it, for [`Feel::sprint_turns`] (read by the driver only with it on).
    pub(super) floor: Floor,
    /// [A318] How far the grid's steps would have taken the reckoning past where the client's walk tick held it since the last
    /// world (`BodyTrack::held_short_since_fix`; zero without the grid's walker): the hop's "behind" ([`Motor::stalled`]).
    pub(super) held_short_m: f32,
    /// [A386] The body's own walk cap ([`WalkCap`]): the speed the client's sprint jump asks of the press.
    pub(super) walk_cap: WalkCap,
    /// [A386] On the ground or in the air, as the reckoning has it ([`Footing`]): the let-go after a link's reckoned landing.
    pub(super) footing: Footing,
    /// [press forecast] The time the reckoned body is at, ms (`PlaceView::known_at`: the body after the last decided tick).
    pub(super) known_at: u32,
    /// [press forecast] The time of the newest world that showed the body, ms (`PlaceView::seen_at`): a world at T has the feet the
    /// reckoning has at T (`kin::StepInput`), so one at or after a reckoned time shows where the body really was then.
    pub(super) seen_at: u32,
}

/// [A386] Whether the reckoned body is on the ground, or in a jump or a fall (`body::Estimate::arc`, `body::Estimate::fall`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Footing {
    #[default]
    Ground,
    Air,
}

/// [A386] A body's walk cap, m/s: the client's `base_player::max_speed` 0x2DC010 times `long_jump_speed_factor` 1.0, which the
/// sprint jump's speed test compares the press's speed with (0x33705A, exactness 1 on A385-FORMAT §1): the walk's 3.5 m/s
/// ([`mapdata::controller::jump::WALK_CAP_MS`]) times the body's speed level (the stance's base speed through the kit's movement
/// modifiers, `apply_modifier` 0x2D5AE0 index 4: the reckoning's `BodyTrack::level`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WalkCap(f32);

impl WalkCap {
    /// The cap of a body at speed level `level` ([`body::BodyTrack::level`]).
    pub(super) fn of_level(level: f32) -> Self {
        Self(mapdata::controller::jump::WALK_CAP_MS * level)
    }

    fn ms(self) -> f32 {
        self.0
    }
}

impl Default for WalkCap {
    /// The client's body at the movement factor 1 (`Body::client()`'s, the grid's flights).
    fn default() -> Self {
        Self::of_level(1.0)
    }
}

/// The floor under the body, for the sprint through turns ([`Feel::sprint_turns`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Floor {
    /// Away from any lip or fall, or not read.
    #[default]
    Open,
    /// A lip's floor, or one next to a lip or a fall (the grid's `is_lip`, `near_lip`, `near_fall`): a corner overshot at a
    /// sprint there falls (A207's falls probe: the sprints the rule took up on these floors).
    Edge,
}

/// The gait the driver asks of the motor, one state for the legs' pace (not a pair of flags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Gait {
    /// Walking: the sprint only on a long straight stretch ([`Feel::sprint_from_m`]) the walk is not aimed at.
    #[default]
    Walk,
    /// The legs run (`Pace::Run`): the sprint is the body's pace where the way allows ([`Feel::sprint_through`]).
    Run,
    /// The legs may run and the pace gate decides (`Pace::Cruise`, `Pace::Arrive`): [`Gait::Walk`] for every rule but
    /// [`Feel::sprint_turns`]; the driver strips the sprint the gate walks.
    Cruise,
    /// Out of a blast (`Pace::Escape`): [`Gait::Run`], and the sprint on any route: no long straight stretch to wait for, no
    /// facing time, and not let go at a corner.
    Escape,
}

impl Gait {
    /// The legs run or escape: the sprint is the pace where the way allows.
    fn runs(self) -> bool {
        matches!(self, Self::Run | Self::Escape)
    }
}

/// Why the client takes no sprint (so no sprint jump) now: the conditions of `base_player::can_sprint` and the
/// hits' stagger that the bot knows of (the sprint-jump RE §1.4 and §1.8, PROVEN in the code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SprintBlock {
    /// The weapon is aimed (the aim transition must be at exactly 0), or the walk is aimed.
    Aiming,
    /// The weapon is not idle: it fires, or a grenade is thrown.
    Busy,
    /// A reload is on.
    Reloading,
    /// Hit within [`STAGGER_SPRINT_MS`]: no sprint, and the speed built up again takes a run.
    Staggered,
    /// The reckoned bar is in the low-stamina state.
    Tired,
    /// A battery is carried.
    Carrying,
}

/// After a hit no sprint jump is taken for this long, ms: the stagger's 0.5 s (no sprint, speed cut by up to half;
/// PROVEN, the sprint-jump RE `FINDINGS.md` 1.8) and the run to build the speed again, "about 1.25 s after the last
/// hit" (LIKELY, the same section).
pub(super) const STAGGER_SPRINT_MS: u32 = 1_250;

/// What the world last showed of the body's hurts, as the jump needs it
/// (the sprint-jump RE, `FINDINGS.md` §1.8).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Hurt {
    /// A leg pool (`Damage::part_health` 6 or 7, 0.5 full, more with Strong Bones) at 0 (the team's carers read it). The game's jump gate is the leg's
    /// `leg_damage` affect, not the pool ([`Self::may_jump`]).
    pub(super) leg_broken: bool,
    /// The last bullet hit, the world's ms (`m_last_hit_time_ms`).
    pub(super) last_hit_ms: Option<u32>,
    /// [A313] The legs' pools as the world showed them (none where it did not).
    legs: [Option<f32>; 2],
    /// [Strong Bones] What a whole leg of this body holds ([`super::pools::LimbMax`]): the legs' slowing threshold is a share of it.
    limb_max: super::pools::LimbMax,
    /// [A325f] The legs' `leg_damage` affects as the world showed them ([`super::legs`]; `Sound` with `kin.leg_damage`
    /// ignored).
    pub(super) leg_damage: super::legs::LegDamage,
}

/// The bots' own policy, not a client rule: after a hit a bot presses no jump for this long, ms (`stagger_duration`). The client
/// takes a staggered body's jump (`is_trying_to_jump` has no stagger test: PROVEN, A364 P11, `docs/notes/stagger_and_legs.md`); a
/// stagger slows by up to half, so a route jump pressed then may fall short [GUESS], and the bot waits for the stagger's end.
const HIT_JUMP_HOLD_MS: u32 = 500;

/// A leg pool at or under this is broken (the worlds show 0, and 0.01-0.03 just after it mends): the team's carers' reading.
const LEG_BROKEN: f32 = 0.005;

impl Hurt {
    /// From the world's leg pools, the body's limbs' most `limb_max` (its own Strong Bones) and last hit at `now`, ms (a hit
    /// time of 0 or later than `now` is none).
    pub(crate) fn of(legs: [Option<f32>; 2], limb_max: super::pools::LimbMax, last_hit_ms: u32, now: u32) -> Self {
        Self {
            leg_broken: legs.iter().flatten().any(|&pool| pool <= LEG_BROKEN),
            legs,
            limb_max,
            last_hit_ms: (last_hit_ms != 0 && last_hit_ms <= now).then_some(last_hit_ms),
            leg_damage: super::legs::LegDamage::Sound,
        }
    }

    /// [A325f] With the legs' `leg_damage` affects the world showed.
    pub(crate) fn with_leg_damage(self, leg_damage: super::legs::LegDamage) -> Self {
        Self { leg_damage, ..self }
    }

    /// [A313] The client's speed factor from the legs alone, `max(0, 1 + the legs' terms)`: a leg at EXACTLY 0 -0.2, over 0 and under
    /// 20 % of its own most -0.1 ([`super::pools::LimbMax::leg_term`]: the last matching threshold in the config's order, PROVEN,
    /// A364 P11 `docs/notes/stagger_and_legs.md`; the 0.005 of [`LEG_BROKEN`] gave -0.2 to a pool of 0.001-0.005); 1 for a leg the
    /// world did not show.
    pub(super) fn legs_factor(&self) -> f32 {
        let term = |pool: Option<f32>| pool.map_or(0.0, |pool| self.limb_max.leg_term(pool));
        (1.0 + term(self.legs[0]) + term(self.legs[1])).max(0.0)
    }

    /// Whether the body may jump at `now`, ms: no `leg_damage` affect (the client's gate: 8 s from the hit that left a leg at 0, while
    /// the pool can stay at 0 longer: PROVEN, A364 P11, `docs/notes/stagger_and_legs.md`; the pool at 0 is not the gate), and not
    /// within [`HIT_JUMP_HOLD_MS`] of the last hit (the bots' own policy). Stamina is not in the world's state, so its gate (no jump
    /// under 10, nor from 0 until back over 20) is not known here.
    pub(super) fn may_jump(&self, now: u32) -> bool {
        self.leg_damage.at(now) == super::legs::LegGate::Free
            && self
                .last_hit_ms
                .is_none_or(|at| now >= at.saturating_add(HIT_JUMP_HOLD_MS))
    }
}

/// What the motor did with a route this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Walked {
    OnTheWay,
    Arrived,
    /// Farther off the route than the caller allows.
    Off(f32),
    /// A jump of the route did not get the body up in [`JUMP_TRIES`]
    /// tries: the take-off.
    JumpFailed(Vec3),
    /// [A386] The route's sprint link from this take-off is refused by the client now (no sprint jump: [`Motor::sprint_refused`])
    /// and the link has no walking press: the route is planned again without it while the refusal lasts. No try is spent and
    /// nothing is failed: the link is the client's when the sprint is.
    JumpRefused(Vec3),
}

/// One bot's hands.
#[derive(Clone, Debug)]
pub(super) struct Motor {
    pub(super) feel: Feel,
    /// What this tick decides and the tick itself: set anew as each tick begins ([`Motor::next_tick`]).
    decision: TickDecision,
    /// How the view turns: its speed, its sway, the look round while standing, and what this tick asks of the turn.
    pub(super) view: ViewTurn,
    /// Whether the body walks or sprints, and the ticks faced the way for a sprint.
    gait: GaitState,
    /// The stamina bar the sprint goes by ([`Motor::sprint_by_the_bar`]).
    pub(super) bar: SprintBar,
    /// The walk keys' eight-way pick ([`Motor::pick_keys`]).
    key_pick: KeyPick,
    /// Where a walk of the route steers: what the caller asks of it this tick, and what it did.
    pub(super) steering: WalkSteering,
    /// The route's planned drops: the look-ahead cut to a landing, the edge crossed, the sprint let go of before one, the walk-off.
    drops: DropWatch,
    /// What follows a landing: the press or take-off watched for it, and the landing let go on.
    landing: LandingState,
    /// The route jump being made: its tries, its sprint band, what holds its press.
    pub(super) route_jump: RouteJump,
    /// [press forecast] The forecast press of the route jump under way ([`PressFlyer`]), its watch and its keys.
    forecast: PressForecast,
    /// The hop's memory ([`Motor::hop_key`]).
    hops: HopMemory,
    /// The timing of a jump link ([`link_time`]).
    #[cfg(test)]
    timing: LinkTiming,
}

impl Motor {
    pub(super) fn new(feel: Feel, rng: &mut Rng) -> Self {
        Self {
            feel,
            decision: TickDecision {
                lining: Lining::No,
                pressed: None,
                clock: 0,
                jump: None,
                jump_line: None,
            },
            view: ViewTurn {
                rate: (0.0, 0.0),
                phase: rng.range(0.0, 2.0 * PI),
                t: 0.0,
                look: None,
                turn_time: None,
                skill: 0.0,
                track: None,
            },
            gait: GaitState {
                walking: false,
                sprinting: false,
                facing_ticks: 0,
            },
            bar: SprintBar {
                gauge: None,
                tired: false,
                reserve: None,
                released_by_bar: false,
                short_for: None,
            },
            key_pick: KeyPick {
                key_hold: None,
                picked_at: None,
            },
            steering: WalkSteering {
                over_end: None,
                lane_use: super::apart::LaneUse::Idle,
                exact_end: None,
                ahead_cap: None,
                precise: super::precise::Precise::Off,
                precise_kept: None,
                steer: None,
            },
            drops: DropWatch {
                last_s: None,
                sprinted_drop: None,
                release: None,
                walk_off: super::walk_off::WalkOff::Idle,
                walk_off_line: None,
                caught: None,
                failed_drop: None,
                drop_aim_run: 0,
            },
            landing: LandingState {
                last_press: None,
                held_line: None,
                stay: Stay::Idle,
            },
            route_jump: RouteJump {
                jump_try: None,
                link_tries: LinkTries::default(),
                band_gave_up: None,
                band_watch: None,
                due_held: None,
                due_line: None,
                line_hold_line: None,
                carrying: false,
                #[cfg(test)]
                bench_held: None,
            },
            forecast: PressForecast {
                cast: None,
                cast_line: None,
                cast_watch: None,
                watch_now: WatchNow::Off,
                held_up: None,
                cast_keys: None,
            },
            hops: HopMemory {
                hop_line: None,
                trail: VecDeque::new(),
                way: [0.0, 0.0],
                hopped: None,
            },
            #[cfg(test)]
            timing: LinkTiming {
                links: super::link_time::Watch::default(),
                link_why: link_time::Why::Unknown,
            },
        }
    }

    /// Resets all per-life motion, jump, cast, and walk-off state on respawn while preserving
    /// match-wide knowledge (`feel`, `link_tries`, `phase`, `clock`). Returns `true` when
    /// active `stay` or `walk_off` state was cleared.
    pub(super) fn new_life(&mut self) -> bool {
        let leaked_stay = !matches!(self.landing.stay, Stay::Idle);
        let leaked_walk_off = !matches!(self.drops.walk_off, super::walk_off::WalkOff::Idle);
        if leaked_stay || leaked_walk_off {
            log::debug!(
                "motor::new_life cleared active state: stay={:?} walk_off={:?}",
                self.landing.stay,
                self.drops.walk_off
            );
        }
        self.drops.drop_aim_run = 0;
        self.view.rate = (0.0, 0.0);
        self.gait.walking = false;
        self.gait.sprinting = false;
        self.gait.facing_ticks = 0;
        self.route_jump.jump_try = None;
        self.decision.lining = Lining::No;
        self.decision.pressed = None;
        self.route_jump.band_gave_up = None;
        self.route_jump.band_watch = None;
        self.landing.last_press = None;
        self.drops.last_s = None;
        self.drops.sprinted_drop = None;
        self.drops.release = None;
        self.drops.walk_off = super::walk_off::WalkOff::Idle;
        self.drops.walk_off_line = None;
        self.drops.caught = None;
        self.drops.failed_drop = None;
        self.landing.held_line = None;
        self.hops.hop_line = None;
        self.steering.over_end = None;
        self.forecast.cast = None;
        self.forecast.cast_line = None;
        self.route_jump.due_held = None;
        self.route_jump.due_line = None;
        self.route_jump.line_hold_line = None;
        self.forecast.cast_watch = None;
        self.forecast.watch_now = WatchNow::Off;
        self.forecast.held_up = None;
        self.forecast.cast_keys = None;
        self.view.look = None;
        self.steering.lane_use = super::apart::LaneUse::Idle;
        self.view.turn_time = None;
        self.view.track = None;
        self.steering.exact_end = None;
        self.steering.ahead_cap = None;
        self.steering.precise = super::precise::Precise::Off;
        self.steering.precise_kept = None;
        self.bar.gauge = None;
        self.route_jump.carrying = false;
        self.bar.tired = false;
        self.bar.released_by_bar = false;
        self.bar.short_for = None;
        self.hops.trail.clear();
        self.hops.way = [0.0, 0.0];
        self.hops.hopped = None;
        self.decision.jump = None;
        self.decision.jump_line = None;
        self.landing.stay = Stay::Idle;
        #[cfg(test)]
        {
            self.timing.links = super::link_time::Watch::default();
            self.timing.link_why = link_time::Why::Unknown;
        }
        self.key_pick.key_hold = None;
        self.key_pick.picked_at = None;
        self.steering.steer = None;
        #[cfg(test)]
        {
            self.route_jump.bench_held = None;
        }
        leaked_stay || leaked_walk_off
    }

    /// A new tick's decision begins.
    fn next_tick(&mut self) {
        self.decision.clock = self.decision.clock.wrapping_add(1);
        self.decision.jump = None;
        self.decision.pressed = None;
        self.decision.lining = Lining::No;
        // [press forecast] Set again by a walk's `cast_watch_tick`; a tick with no walk has no forecast flight to leave nor hold.
        self.forecast.watch_now = WatchNow::Off;
        self.decision.jump_line = None;
    }

    /// Seconds since the tick `at` of this motor's clock.
    fn since(&self, at: u32) -> f32 {
        self.decision.clock.wrapping_sub(at) as f32 * TICK_S
    }
}

#[cfg(test)]
mod tests;
