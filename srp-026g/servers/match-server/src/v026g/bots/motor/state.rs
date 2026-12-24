//! [`super::Motor`]'s state, by what it is about: each struct is one field of `Motor`.

use super::{Vec3, VecDeque};
use super::forecast::{CastKeys, CastWatch, PressCast, WatchNow};
use super::jump_ahead::Lining;
use super::keys::KeyHold;
use super::landing::{LandingWatch, Stay};
use super::press::{BandWatch, DueHeld, GaveUp, JumpBy, JumpTry, LinkTries, RoutePress};
use super::walk::Release;
#[cfg(test)]
use super::link_time;
#[cfg(test)]
use super::press::PressHeld;

/// What this tick decides and the tick itself: set anew as each tick begins ([`Motor::next_tick`]).
#[derive(Clone, Debug)]
pub(super) struct TickDecision {
    /// Whether this tick's walk lines up for a jump of the route, and for which kind (the caller lets go of crouch
    /// then: a crouched body does not jump).
    pub(super) lining: Lining,
    /// The route jump this tick's decision pressed, if any.
    pub(super) pressed: Option<RoutePress>,
    /// The ticks decided so far (each decision is a tick).
    pub(super) clock: u32,
    /// The jump this tick's decision pressed, if any.
    pub(super) jump: Option<JumpBy>,
    /// This tick's route jump being lined up for: how far before its take-off along its way the feet are ([`Motor::on_jump_line`]).
    pub(super) jump_line: Option<f32>,
}

/// How the view turns: its speed, its sway, the look round while standing, and what this tick asks of the turn.
#[derive(Clone, Debug)]
pub(crate) struct ViewTurn {
    /// The view's turning speed now (yaw, pitch), radians a second.
    pub(super) rate: (f32, f32),
    /// The sway's phase and the time, seconds, for it.
    pub(super) phase: f32,
    pub(super) t: f32,
    /// Standing: the heading looked at, and ticks till the next look.
    pub(super) look: Option<(f32, u32)>,
    /// The turn's time constant for this tick when not the feel's (the
    /// reflex aims faster or slower by skill).
    pub(crate) turn_time: Option<f32>,
    /// [A416] The bot's skill, 0 to 1, for the turn cap ([`Feel::max_turn_speed_top`]); set by the driver each tick.
    pub(crate) skill: f32,
    /// The aim's turn rate this tick, yaw and pitch, radians a second (the
    /// reflex's, at a seen target: `CombatTuning::turn_feed`): a turn onto
    /// the aim follows it ([`Motor::aim_toward`]).
    pub(crate) track: Option<(f32, f32)>,
}

/// Whether the body walks or sprints, and the ticks faced the way for a sprint.
#[derive(Clone, Debug)]
pub(super) struct GaitState {
    pub(super) walking: bool,
    pub(super) sprinting: bool,
    /// Ticks faced the way well enough to sprint.
    pub(super) facing_ticks: u32,
}

/// The stamina bar the sprint goes by ([`Motor::sprint_by_the_bar`]).
#[derive(Clone, Debug)]
pub(crate) struct SprintBar {
    /// The bar as the bot reckons it ([`stamina`]), when `think.stamina` is on: the sprint is let go of at an empty
    /// bar and for a jump the bar could not pay.
    pub(crate) gauge: Option<super::super::stamina::Gauge>,
    /// Tired: the sprint was let go of at the empty bar and is not taken up again before the bar is back over
    /// [`stamina::CLEAR_ABOVE`](super::super::stamina::CLEAR_ABOVE).
    pub(super) tired: bool,
    /// The bar this life's sprint is let go of at and taken up again over (`pace.reserve`, drawn at each spawn, [`Motor::reserve_for_life`]);
    /// none: [`STAMINA_TIRED_AT`] and [`stamina::CLEAR_ABOVE`](super::super::stamina::CLEAR_ABOVE).
    pub(super) reserve: Option<(f32, f32)>,
    /// The sprint was let go of at the reserve this tick (the pace counts' cause of a burst's end).
    pub(super) released_by_bar: bool,
    /// The take-off of the sprint segment that was short of the bar when first seen ([`stamina::counts`]).
    pub(super) short_for: Option<Vec3>,
}

/// The walk keys' eight-way pick ([`Motor::pick_keys`]).
#[derive(Clone, Debug)]
pub(super) struct KeyPick {
    /// The walk key set held ([`Motor::pick_keys`]).
    pub(super) key_hold: Option<KeyHold>,
    /// [keys] The motor's tick of its last eight-way pick (the debug trace `key_sources`).
    pub(super) picked_at: Option<u32>,
}

/// Where a walk of the route steers: what the caller asks of it this tick, and what it did.
#[derive(Clone, Debug)]
pub(crate) struct WalkSteering {
    /// [T3] The route end the feet stand over by more than [`ARRIVE_OVER_M`], within its reach across, and how far over: not
    /// arrived at, walked on ([`Motor::take_over_end`]).
    pub(super) over_end: Option<(Vec3, f32)>,
    /// What this tick's lane did to the steering point ([`LaneAim`], A175): the bench counts it by reason.
    pub(crate) lane_use: super::super::apart::LaneUse,
    /// This tick's route ends at an exact spot the play asked for (a goal
    /// within 0: Collect's walk to its stand): it is not arrived at from over
    /// it ([`ARRIVE_ABOVE_M`]), and it is walked to within this many metres
    /// (the play's own, else [`Feel::arrive_m`]). Cleared each tick before the
    /// walk sets it.
    pub(crate) exact_end: Option<f32>,
    /// This tick's walk looks no further ahead on the route than this, m (set by the caller each tick: on a
    /// lip's floors, where a line to a point further on cuts a corner over the rim).
    pub(crate) ahead_cap: Option<f32>,
    /// [S5] This tick's mode on a thin top ([`super::super::precise::Precise`], set by the caller each tick).
    pub(crate) precise: super::super::precise::Precise,
    /// [S5] The thin top's line the walk last steered on, kept while the feet stay within its moving bar (set by the caller with
    /// [`Self::precise`], [`super::super::precise::Precise::kept`]).
    pub(crate) precise_kept: Option<super::super::precise::Line>,
    /// [F5] The last walk tick's steering and its motor tick, for the key trace ([`Motor::steer`]).
    pub(super) steer: Option<(u32, super::super::key_sources::Steer)>,
}

/// The route's planned drops: the look-ahead cut to a landing, the edge crossed, the sprint let go of before one, the walk-off.
#[derive(Clone, Debug)]
pub(super) struct DropWatch {
    /// Walk ticks in a row whose look-ahead was cut to a drop's landing ([`Feel::drop_aim`]).
    pub(super) drop_aim_run: u32,
    /// The route's progress at the last walk, for the edge of a drop crossed since ([`Route::left_drop_edge`]).
    pub(super) last_s: Option<f32>,
    /// A planned drop's edge crossed at a sprint (`Feel::drop_walk` on, so one safe at a sprint): the tick of the
    /// motor's clock and the feet's height there, till a fall of [`DROP_SPRINTED_WATCH_S`] has shown whether it was a
    /// hard one.
    pub(super) sprinted_drop: Option<(u32, f32)>,
    /// A release of the sprint before a planned drop that is on (the trace of #671).
    pub(super) release: Option<Release>,
    /// [A1b] The walk-off at release under way ([`super::super::walk_off`]).
    pub(super) walk_off: super::super::walk_off::WalkOff,
    /// [A1b] The log line of the last let-go that ended, for the driver ([`Motor::take_walk_off_line`]).
    pub(super) walk_off_line: Option<String>,
    /// The body caught over the landing of a drop it walked off.
    pub(super) caught: Option<super::super::walk_off::Caught>,
    /// The drop it failed so, for the driver ([`Motor::take_failed_drop`]).
    pub(super) failed_drop: Option<super::super::path::WalkOffRelease>,
}

/// What follows a landing: the press or take-off watched for it, and the landing let go on.
#[derive(Clone, Debug)]
pub(super) struct LandingState {
    /// The landing being watched: from the last press of a route jump or the last take-off of a planned drop.
    pub(super) last_press: Option<LandingWatch>,
    /// [item 10] The log line of the last held sprint's walk that ended ([`Motor::take_held_line`]).
    pub(super) held_line: Option<String>,
    /// [A386] A gap or rim link's landing let go on ([`Stay`]).
    pub(super) stay: Stay,
}

/// The route jump being made: its tries, its sprint band, what holds its press.
#[derive(Clone, Debug)]
pub(crate) struct RouteJump {
    /// The route jump being made ([`Motor::jump_ahead`]).
    pub(super) jump_try: Option<JumpTry>,
    /// [A387] The presses at each route jump that no world has shown up yet, for the match.
    pub(super) link_tries: LinkTries,
    /// The last sprint-band jump given up: a pick of it again soon is counted.
    pub(super) band_gave_up: Option<GaveUp>,
    /// The sprint-band press being followed for the strict got-up count ([`band_jumps::Slot::StrictUp`]).
    pub(super) band_watch: Option<BandWatch>,
    /// [due hold] A flown gap or rim press that was due by its lead and held by another gate of the due test ([`DueHeld`]):
    /// counted until it is pressed, then its log line ([`Motor::take_due_line`]). Logging only.
    pub(super) due_held: Option<DueHeld>,
    /// [due hold] The log line of the last such press ([`Motor::take_due_line`]).
    pub(super) due_line: Option<String>,
    /// [T1] The log line of the last try a line-up hold spent ([`Motor::take_line_hold_line`]).
    pub(super) line_hold_line: Option<String>,
    /// [2d] A route jump is carried through its clip now (`jump_carry`, set by the driver each tick): no jump is pressed.
    pub(crate) carrying: bool,
    /// [spot suite] TEST ONLY: what held the route jump's press last, and the motor's tick ([`PressHeld`]).
    #[cfg(test)]
    pub(super) bench_held: Option<(u32, PressHeld)>,
}

/// [press forecast] The forecast press of the route jump under way ([`PressFlyer`]), its watch and its keys.
#[derive(Clone, Debug)]
pub(super) struct PressForecast {
    /// [press forecast] The forecast press of the route jump under way ([`PressFlyer`]).
    pub(super) cast: Option<PressCast>,
    /// [press forecast] The log line of its last press or spent try ([`Motor::take_cast_line`]).
    pub(super) cast_line: Option<String>,
    /// [press forecast] The last forecast press, followed for its line ([`Motor::cast_watch_tick`]).
    pub(super) cast_watch: Option<CastWatch>,
    /// [press forecast] What the last forecast press's watch makes of this tick ([`Motor::cast_watch_tick`]).
    pub(super) watch_now: WatchNow,
    /// [press forecast] A world ended a press's hold showing the body up on the landing, here, for the driver
    /// ([`Motor::take_held_up`]).
    pub(super) held_up: Option<Vec3>,
    /// [press forecast] This tick's keys by the forecast press, if it decided them ([`Motor::press_stops`]).
    pub(super) cast_keys: Option<CastKeys>,
}

/// The hop's memory ([`Motor::hop_key`]).
#[derive(Clone, Debug)]
pub(super) struct HopMemory {
    /// [fix-lip] The log line of the last hop kept off the route's drop ([`Motor::take_hop_line`]).
    pub(super) hop_line: Option<String>,
    /// The hop's memory ([`Motor::hop_key`]): the feet at the last walking
    /// ticks, with their tick, the newest last (the floors the reckoning
    /// walked: `body` keeps it on the walk grid) …
    pub(super) trail: VecDeque<(u32, Vec3)>,
    /// … the way the keys took the body at the newest (unit, map x/z) …
    pub(super) way: [f32; 2],
    /// … and the tick of the last hop.
    pub(super) hopped: Option<u32>,
}

/// The timing of a jump link ([`link_time`]), for the bench's tallies: it decides nothing.
#[cfg(test)]
#[derive(Clone, Debug)]
pub(super) struct LinkTiming {
    /// The link being timed ([`link_time`]), and what the last tick's walk was doing with the body in its approach.
    pub(super) links: super::super::link_time::Watch,
    pub(super) link_why: link_time::Why,
}
