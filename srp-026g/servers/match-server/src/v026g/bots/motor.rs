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

use std::collections::VecDeque;
use std::f32::consts::PI;

use mapdata::Vec3;
use mapdata::grid::{SPRINT_JUMP_LOW_M, STANDING_JUMP_M};

use super::body::{Estimate, LinkLearned, PressOutcome, WalkIn};
use super::encode::Decision;
use super::kin::{TICK_S, wrap, yaw_of};
use super::press_plan::{Ask, CastGait, Choice, MIN_RUN, Plan, same_body};
use super::link_time;
use super::path::{AfterLanding, DropTruth, GapPress, Leap, PressAim, Route, RouteHeight, SprintPress, WalkPress};
use super::rng::Rng;
use super::tuning::{Metres, Positive, Span};
use crate::v026g::drive::key;

/// The look ahead is not shortened below this, metres.
const MIN_AHEAD_M: f32 = 0.5;

/// With [`Feel::unclear_aim`], how far back of the progress along the route the walk looks for a point it walks to in a
/// line, metres (the doorway behind the leg it has been taken to be on).
const BACK_AIM_M: f32 = 3.0;

/// What the walk steers at ([`Motor::aim_point`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    /// A point the body walks to in a line.
    Clear(Vec3),
    /// The nearest the look-ahead came, not one (the rule is off).
    Unclear(Vec3),
    /// No point of the route is one.
    None,
}

/// The motor's tuning.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Feel {
    /// The time to take most of a turn, seconds: the turning speed asked is
    /// the remaining angle over this.
    pub turn_time_s: f32,
    /// Top turning speed, radians a second (at skill 0, [`Motor::skill`]).
    pub max_turn_speed: f32,
    /// [A416, human-steering 2.6] Top turning speed at skill 1, radians a second: the cap rises with the bot's skill from
    /// [`Self::max_turn_speed`] to this. The client has no turn cap (one yaw for view and body, 0x2D8AD0, human-steering
    /// `exe-movement-rules.md`, PROVEN); live humans while moving turn at P95 288 and P99 604 degrees a second (P99 standing 631),
    /// the bots were held at 286.5 (`max_turn_speed` 5.0 rad/s, their P99). So skill 0 keeps the humans' P95 and skill 1 reaches
    /// their P99 (10.54 rad/s). The skill's own turn time (`settle_s`, the reflex) still sets how fast a turn is asked.
    pub max_turn_speed_top: f32,
    /// Top change of the turning speed, radians a second per second.
    pub max_turn_accel: f32,
    /// The walk's keys are let go for a target more than this off the
    /// facing, radians (it turns on the spot) …
    pub stop_turn: f32,
    /// … and taken up again once the target is within this.
    pub go_turn: f32,
    /// The point steered at is this far ahead, metres, plus
    /// `look_ahead_per_speed` × speed.
    pub look_ahead_m: f32,
    /// How far under a walked leg's floor a body is still on the route, m
    /// (`path::OFF_WALK_BELOW_M`); 1.5 (`path::OFF_ROUTE_HEIGHT_M`) is the old rule.
    pub off_walk_below_m: f32,
    /// Which of the route's floors behind a body count for where it is along it (`path::PastDrop`).
    pub past_drop: super::path::PastDrop,
    pub look_ahead_per_speed: f32,
    /// Sprint only with this much straight route ahead, metres …
    pub sprint_from_m: f32,
    /// … and stop sprinting with this little left before a corner.
    pub sprint_until_m: f32,
    /// Facing the way within this for `sprint_after_s` before a sprint ([`SprintBy::Facing`]).
    pub sprint_facing: f32,
    pub sprint_after_s: f32,
    /// [A416, human-steering part D] What a walk's sprint asks of the way faced ([`SprintBy`]).
    pub sprint_by: SprintBy,
    /// [A416, human-steering part D] Whether a walking body's look follows the view schedule ([`ViewRule`]).
    pub view_rule: ViewRule,
    /// A corner sharper than this ends a straight stretch, radians.
    pub corner: f32,
    /// The heading's sway: amplitude (radians) and period (seconds).
    pub sway: f32,
    pub sway_period_s: f32,
    /// The route's end is reached this near, metres.
    pub arrive_m: f32,
    /// Standing, a new look every this many seconds (low, high) …
    pub look_every_s: (f32, f32),
    /// … turning by up to this, radians.
    pub look_turn: f32,
    /// The hop ([`Motor::hop_key`]), a jump while walking a route when
    /// the body was caught: a world put the body at least this far behind
    /// the reckoning along the way, metres …
    ///
    /// Players jump 0.98 times a minute (0.53-1.43), 94 % of them while
    /// moving, over lips and to free themselves (`player_bots_stuck.md`
    /// §6, the recordings). The hop's numbers are tuning, not measured:
    /// 1 m behind is §6's suggestion (a walk of 0.3 s; the stuck watch
    /// steps in at 1.5 s, `stuck.rs`), the rest a choice.
    pub hop_behind_m: f32,
    /// … and at least this share of the way the reckoning went since the
    /// world before: a body caught for a fifth of a world's period is, one
    /// a little slower than reckoned all along (up a slope, a few per cent)
    /// is not. Low, as the hop has to come at the first world that shows
    /// the catch: at the next the stuck watch takes over …
    pub hop_behind_share: f32,
    /// … while the ground climbs by this much (low, high), metres: the
    /// floors the reckoning walked about the body, or the route ahead;
    /// from a rough floor's unevenness to a step and a half (the grid
    /// walks up 0.6 m a cell) …
    pub hop_rise_m: Span,
    /// … within this, metres along the way.
    pub hop_look_m: f32,
    /// No hop while the heading is still this far from the way (a turn,
    /// a sprint round a corner: the reckoning is off there anyway),
    /// radians.
    pub hop_max_turn: f32,
    /// At most one hop in this, seconds: a few seconds, never spammy
    /// (a player's once a minute is mostly over things the bot's route
    /// jumps at its jump links) …
    pub hop_every_s: Positive,
    /// … and none this soon after a jump of the route.
    pub hop_after_jump_s: f32,
    /// The lip guard ([`drive::lip_guard`]): the ticks a walk's keys count held when they are played forward
    /// to a stop on a lip's floors; 0 is off (the default is 2).
    pub lip_guard_ticks: u32,
    /// The lip guard's three gaps closed (the default; `false`: as it was): a body that let go of its keys at a rim and still
    /// glides is asked too (the stop it makes is played, braking if it goes over); the guard also looks at the floors
    /// [`body::RECKONING_M`] about the reckoned feet, and holds a walk that would fall from the feet that far to the side; and a
    /// bot it gave up (after holding its keys too often) is watched again once it has moved 0.5 m or changed its keys, not after a
    /// timer, and is asked for the glide meanwhile ([`drive::LipWatch::GaveUp`]).
    pub lip_guard_full: bool,
    /// The look-ahead of a walk on a lip's floors, metres; 0 is off (the walk looks as far as anywhere; the default is 0.8).
    pub lip_look_ahead_m: Metres,
    /// A body above a drop of the route that is within its look-ahead aims at the drop's landing, not past it
    /// (`false` looks as far as anywhere). The route's distance is across the ground, so the look-ahead
    /// of a drop 0.35 m across (B8, Vector Laboratory) reaches the legs that come back under the way in and the body
    /// turns round on the upper floor instead of stepping off.
    pub drop_aim: bool,
    /// When no point of the route ahead is one the body walks to in a line (it is on the other side of a wall from the
    /// route's next legs): `false` (the default; the bench's trains switch it on) steers at the unclear point all the
    /// same, into the wall; `true` steers at the farthest route point it does walk to in a line, up to [`BACK_AIM_M`]
    /// back, and plans again from where it stands with none (`Motor::aim_point`).
    pub unclear_aim: bool,
    /// A body on floors a zone refuses tests the lines of its walk over the refused floors of its first stretch, the way
    /// out ([`Tactics::clear_line_leaving`]); `false`: over allowed floors only, so with `unclear_aim` it finds no clear
    /// point in the zone's band and stands there (A136: four `zone_runs` stood in the zone with the defaults).
    pub zone_lines: bool,
    /// The height of the route's points the walk asks whether the body walks to ([`Motor::aim_point`], the run-up,
    /// the hop's rise) and the threat detour's exposure: `false` on the line between each leg's ends
    /// ([`Route::point_at`]), which over a hump of the floor (Cologne's deck: a long leg between two lower ends) lies
    /// up to 1.6 m under the floor, so that the grid finds no floor under the point (`line_ends` takes floors up to
    /// 1.0 m over it) and the walk sees no clear point, cuts its look-ahead and, with `unclear_aim`, steers back;
    /// `true` on the route's floor ([`Route::floor_point`]). The chord is not where the body walks: in whole matches (A261,
    /// 256 pairs, the 16 offered map-days at 10 a side) 402,078 look-ahead cuts were of a point unclear at the chord and clear at
    /// the floor (`counts::cut_false`, PROVEN false), so the all-off arm keeps it on (`KEPT_RIGHT`). With it: the cuts
    /// 5.61 M -> 4.42 M, "no way" -25.7 % (z -2.1), Cologne's deck day 4 stuck s -35 %; stuck episodes +3.4 % (z +0.7), falls off
    /// the route +2.4 % (z +0.7), kills -0.7 %: the bench's verdict PASS. (#668 had stuck s +19 %, falls +12 % before the lip
    /// guard's fix.)
    pub floor_height_clear: bool,
    /// The highest jump link a route of a body that cannot sprint (a battery carrier) takes, metres: the
    /// client's standing jump (`STANDING_JUMP_M`, 0.998, PROVEN) and no sprint jump with a battery (PROVEN, 0x337040);
    /// `None` (the default; the bench's `SRP_BENCH_CARRIER_JUMP=on` sets the standing jump) plans it over every jump
    /// link of the grid (up to `Body::max_jump`: 0.998 with the clients' numbers, 1.05 with the exe's).
    pub carrier_jump_m: Option<Positive>,
    /// A planned drop (a lip's height or more) that a sprint would carry past the harmless fall is walked off: the
    /// sprint is let go of [`DROP_WALK_AHEAD_M`] before it, so the body is not carried into the air at 5 m/s over the
    /// steps below (`GridTuning::honest_drops` keeps a Drop link only where the body that walks off at a walk lands
    /// within the harmless fall; [`Route::sprint_unsafe_drop`] asks the same at the sprint's speed). A drop that is
    /// harmless at a sprint is sprinted off. Off: the sprint as the route's straight stretch asks.
    pub drop_walk: bool,
    /// [S5] On a held thin top (the grid's line tops, S3) the walk steers on the top's centre line, its look-ahead along the line
    /// and cut past the client's rest bar so it turns back at 45 degrees at most, and it does not stop off the rest bar
    /// ([`super::precise`]); the driver keeps every sideways step, strafe, sway, lane and sideways escape off while the route is
    /// on or onto one. Off: the route's own steering there.
    pub precise_tops: bool,
    /// A sprint gap link ([`Leap::SprintGap`]) is run up to at a sprint, the run turning onto the jump's way, and
    /// pressed at speed; off, it is made as a walking gap jump.
    pub sprint_gaps: bool,
    /// A sprint-band ledge jump (a link the grid labels a sprint jump, [`Feel::band_from_grid`]) is pressed only with the sprint held and the speed
    /// at [`SPRINT_PRESS_SPEED_MS`] or more, at the take-off as before it (the client makes the sprint jump only at
    /// the walk cap, 3.5 m/s, with sprint and forward held; a walk jump tops at 0.998 m); a body that arrives
    /// slower backs off for another run-up, each a try, and a link with no clear run of the grid's
    /// `mapdata::grid::SPRINT_RUN_UP_M` is given up at once so the route is planned again. The lining up of a sprint
    /// ledge or a sprint gap link ([`Feel::sprint_gaps`]) keeps the sprint, which the driver let go of for every
    /// jump's lining up. Off: the speed is asked only short of the take-off, a run-up as short as half
    /// of [`SPRINT_RUN_UP_M`] is taken, and the sprint is let go of.
    pub band_jump_gate: bool,
    /// The sprint-band gate ([`Feel::band_jump_gate`]) covers every link the grid labels a sprint jump
    /// ([`Route::sprint_ledge`]: a rise over the grid's jump cap, 0.998 m with the clients' numbers), not only those over
    /// [`WALK_JUMP_TOP_M`]. The motor then keeps no number of its own for "what a walk jump reaches": the grid's label is
    /// the one. A link of 1.0-1.09 m was labelled a sprint jump by the grid and pressed at a walk by the motor; the
    /// client's walk jump is the `on_site_fwd` clip, whose root tops at 0.998 m (PROVEN, the jump study), and the
    /// stand-in's too (0 of 53 such presses got up). Off: the gate starts at [`WALK_JUMP_TOP_M`].
    pub band_from_grid: bool,
    /// A landing from a jump of the route whose carried run (the planar velocity) goes more than this, degrees,
    /// from both the route's next leg and the way to the goal, or into a wall within its coast, is braked: the
    /// walk's keys are the ones against the run until it is slow (the owner's rule, 2026-10-27: a landing run is
    /// cancelled when it is against the bot's direction and path, and a wall is no direction). 0 is off (the counters ([`landings`]) count the landings either way). 60 is a GUESS to tune on the bench.
    pub landing_cancel_deg: f32,
    /// The landing cancel covers a planned drop too: its window starts when the body walks off the edge
    /// ([`Route::left_drop_edge`]), and the run it lands with is braked by the same rule (the owner's rule,
    /// 2026-10-27: after a jump or a drop). Off: drop landings are counted, never braked.
    pub landing_cancel_drops: bool,
    /// What every reader of the route's drops takes a drop to be: the lip guard's planned landings, the drop aim, the
    /// landing watch, the drop walk ([`DropTruth`]). [`DropTruth::Height`] is a waypoint a lip's height
    /// under the one before it, so a stair or a ramp counts and a Drop link of 0.8-1.0 m does not;
    /// [`DropTruth::Links`] (the default) is the planner's Drop links.
    pub drop_truth: DropTruth,
    /// A body in a fight or a rush (an enemy known near, or bound for the enemy base, at a run: [`Pose::urgent`]) climbs
    /// a low top of its route by the sprint lift, not a jump (the owner's rule, 2026-10-26: "jump only out of fights"):
    /// it runs into the face at a sprint with no press, and the client carries it up (a rise up to [`LIFT_MAX_RISE_M`],
    /// a top [`LIFT_TOP_M`] deep, a run of [`LIFT_RUN_UP_M`]); the lift that has not got it up [`LIFT_WAIT_S`] after the
    /// face is given up for the jump. A calm body jumps as before. Off (the default): it jumps in a fight too. Off because
    /// a body in a fight is the one the client takes no sprint of (it aims, fires, is hit): in the bench 114 of 136 faces
    /// were refused for that, and of the 21 lifts that reached the face 2 got up, the whole face (0.8-1.2 m) taking as
    /// long and giving up as often with the lift as without it. On to measure it again (`SRP_BENCH_TUNING`).
    pub fight_lift: bool,
    /// A body that runs keeps its sprint into the walking jump up a ledge whose top is deep enough for the sprint jump
    /// ([`mapdata::grid::SPRINT_TOP_M`] past the face, `Route::ledge_top`) and presses it on the move, instead of letting go
    /// of the sprint to line up at a walk (humans keep it: the sprint is held at 58 % of their jump presses and kept after
    /// 88 % of those). The sprint jump carries the body about 3 m past the face (the 8f rows, PROVEN), which that top holds.
    /// Off: a walking jump is lined up at a walk, as before.
    pub sprint_through: bool,
    /// No side key is added to the walk on a route jump's line ([`Motor::on_jump_line`]): the reflex's side step woven into
    /// a walk that aims (`combat.strafe_walking`) and the step apart from a teammate (`spacing.apart`) are held off from
    /// [`STRAIGHT_JUMP_M`] before the take-off until the jump's landing. A jump pressed with forward and a side key goes the
    /// diagonal, off the jump's line: at Vostok Radar Station's take-off 17 of 31 failed bench presses held a side key,
    /// against 5 of 40 that got up (A198). Off: the side keys as before (counted, `straight_jumps`).
    pub straight_jumps: bool,
    /// [2d, owner-14 row 13] A route jump pressed is carried through the client's clip whatever the reckoning says
    /// (`jump_carry`): from the press to the clip's end (0.80 s, a sprint jump's 0.955 s) the tick's final keys are forward
    /// (and the sprint as pressed), no back, side or crouch key and no other jump, and the view stays within [`JUMP_FACING`]
    /// of the jump's way. The reckoning put the body up the link ~100 ms after the press and the walk then steered at the
    /// next leg (keys off the way in 92 of 118 broken carries; carried 0.7-0.95 m presses got up 72 %, broken ones 44 %,
    /// PROVEN, `jumps-rootcause.md` 1c). Also: a walking ledge jump is not pressed standing at its face where a run-up is
    /// clear (since A364 P6 the rule of [`Feel::walk_jump_reach`]). Off: the carry lasts while the motor's own route jump steering does
    /// (as before).
    pub carry_jumps: bool,
    /// [A364 P6] A walking (short-clip) ledge or gap jump is pressed only with a walk that carries the body to the landing: the
    /// client's short jump moves its forward clip's travel x min(max(1, v) / 4, 0.99) of the press's speed v ([A364]
    /// `jump_arc::Clip::carry`, 0x337280, PROVEN on 100 of 100 short jumps: 0.833 x v) plus the air control, so it reaches the clip's
    /// 2.50 m to its last air step (frame 22.5, 0.75 s) x that + the control's 12 steps x 0.05 m, held at the face while under the
    /// top ([`walk_jump_lands`]).
    /// Short of the landing's near side (the landing less the body's radius) the body backs off to its run-up once (no try spent)
    /// and walks in at speed; with no run-up
    /// clear, or the second time, it presses as before (counted, [`walk_reach`]). Replaces 2d's "no press at rest at the face",
    /// which it covers. Off: pressed at any speed.
    pub walk_jump_reach: bool,
    /// [fix-move, owner-16 row 29] How a plain jump link (`Leap::Ledge`, no press stored) up to the standing jump's top
    /// ([`STANDING_JUMP_M`]) is pressed ([`LedgePress`]). Stand (KEPT_RIGHT): the walking press there is proven to miss in the exe.
    pub ledge_press: LedgePress,
    /// [press forecast] A gap or rim link walked at the cap (`Leap::Gap`) and the plain ledge pressed from a stand are pressed when
    /// the body model's forecast of the press lands (`body::press_forecast`, the reckoning's own steps of the client's walk and
    /// flight; design `DESIGN-press-by-prediction` §2-§3): the line moved to the middle of the stored side window, locked facing
    /// its way, the ticks before the take-off flown one a poll, the middle of the longest run of landing ticks pressed; with no
    /// landing tick the body stops and asks from its rest (the slow press, 0-5 steps), and a try is spent when that finds none.
    /// The motor's own press gates (the flown window, the lead, the walk-up from a rest box) are not asked then. Off: as before.
    /// Each try writes one nav line (`Motor::take_cast_line`): every plan's candidates and verdicts, the press or the reason
    /// none was made, and 2.5 s after a press where the body is against the forecast's rest.
    pub press_forecast: bool,
    /// [A198] At the take-off's place (along the jump's way) under its floor and out of reach of any jump its approach makes, the
    /// jump is given up and the route planned again. Off (A262: given up 17 -> 104 with the stand-in's air control). The hold of
    /// such a press, and following the route up to the take-off instead of lining up under it, are always on (`under_reach`:
    /// the client's jump rises from where it is pressed, PROVEN).
    pub press_in_reach: bool,
    /// The sprint on short legs and through turns (A207, [`SprintTurns`]) for the legs that may run: a sprint is taken up on
    /// any leg with room before a sharp turn or the route's end, kept through the turns under [`SprintTurns::sharp_deg`]
    /// and let go of [`SprintTurns::release_m`] before a sharper one. Live humans sprint 59 % of their calm ticks with under
    /// 3.5 m of straight way ahead and 57 % before a turn of 60-90 degrees within 3 m; the live bots 4 % and 2 %
    /// (`a199-sprint`). Off by default (A207 ON's by-side bench, 288 matches): the bench bots' 6 % sprint under 3.5 m of
    /// straight way became 20 %, but the corners walked right after a sprint was let go of fell more (falls off the route
    /// 943 vs 794, z +2.6; a corner taken at a sprint fell 6 times in 5,702) with no outcome gained; let go of 1.5 m before
    /// every turn over 34 degrees they fell more still (falls at turns +41 %), 3.5 m before them the sprint was back at the
    /// old rule's share and the wins fewer (z -2.3). None: [`Feel::sprint_from_m`] of straight way to start and
    /// [`Feel::sprint_until_m`] before every corner over [`Feel::corner`], as before.
    pub sprint_turns: Option<SprintTurns>,
}

/// The sprint on short legs and through turns ([`Feel::sprint_turns`]): the turn ahead decides the pace, not the length of
/// the straight way, as a path follower takes its speed from the curve ahead (Unity's corner speed, the curvature-based
/// target speed of de Schaetzen and Sestini, CoG 2023). The client turns the velocity with the view at once
/// (`kin.rs`, PROVEN), so what limits a sprint at a corner is the view's turning speed, not a skid.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SprintTurns {
    /// The legs it is for.
    pub gaits: SprintGaits,
    /// A turn of the way sharper than this, degrees ([`Route::turn_through`]), is not sprinted through ...
    pub sharp_deg: Positive,
    /// ... the sprint is let go of this far before it, metres (a walk's second to turn on: humans sprint 45 % of the ticks
    /// before a turn of 90-135 degrees within 3 m, 33 % before one of 135-180).
    pub release_m: Metres,
    /// A turn is read over its corner and the legs starting this far after it, metres: a doorway's centre and the corner
    /// past it are one turn.
    pub merge_m: Metres,
    /// A sprint is taken up only with this much way left before the point it is let go of (a sharp turn's release, or
    /// [`Feel::sprint_until_m`] before the route's end, which stays), metres: under it the sprint would not reach its speed
    /// (the client blends a change of speed over 0.3 s).
    pub min_run_m: Metres,
    /// A sprint held is let go of when the view is this far off the way, degrees (the old rule's twice
    /// [`Feel::sprint_facing`], 20): the view lags the way a little through a turn at a sprint.
    pub keep_facing_deg: Positive,
}

impl Default for SprintTurns {
    fn default() -> Self {
        Self {
            gaits: SprintGaits::RunAndCruise,
            sharp_deg: Positive::of(115.0),
            release_m: Metres::of(1.5),
            merge_m: Metres::of(2.0),
            min_run_m: Metres::of(1.5),
            keep_facing_deg: Positive::of(30.0),
        }
    }
}

/// Which legs [`SprintTurns`] is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SprintGaits {
    /// A play's run ([`Gait::Run`]) only.
    Run,
    /// A play's run and the legs the pace gate decides ([`Gait::Cruise`]): 60 % of the bots' calm moving ticks on the
    /// tip's bench, the run 22 %.
    #[default]
    RunAndCruise,
}

/// [A416, human-steering part D] What a walk's sprint asks of the way faced ([`Feel::sprint_by`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SprintBy {
    /// As before: the plain walk sprints after facing the way within [`Feel::sprint_facing`] for [`Feel::sprint_after_s`]; the
    /// aimed walk (the view held off the course) never sprints.
    Facing,
    /// The client's own predicate (`sprint_predicate` 0x2FBC90: SPRINT and FORWARD, none of BACK, FIRE, CROUCH; side keys allowed,
    /// no angle test, no wait; human-steering `exe-movement-rules.md`): either walk sprints while its key set is W, W+A or W+D (the
    /// way within [`SPRINT_KEYS_RAD`] of the view). Live humans sprint 36 % of their alive time and 32 % of their sprint on W+A/D;
    /// the bots 5.9 % and 1 % (human-steering 2.1-2.2, 124 matches, 246 players).
    #[default]
    Keys,
}

/// [A416, human-steering part D] Whether a walking body's look follows the view schedule ([`Feel::view_rule`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewRule {
    /// As before: any look the reflex or the play gives is held while it lasts.
    Free,
    /// A look that is no threat and no use is a glance of the live humans' length, then the course
    /// ([`super::view_schedule::View`]).
    #[default]
    Schedule,
}

/// [A416] The way within this of the view is a W, W+A or W+D key set ([`Motor::pick_keys`]'s nearest sector 0 or 1): 67.5 degrees.
const SPRINT_KEYS_RAD: f32 = 3.0 * std::f32::consts::FRAC_PI_8;

/// [fix-move, owner-16 row 29] How a plain jump link up to the standing jump's top is pressed ([`Feel::ledge_press`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgePress {
    /// At the walk, as any ledge (as before).
    Walk,
    /// From a stand at [`LEDGE_STAND_LEAD_M`] before the take-off: the exe (owner-16 report 10b, class (b/c), 27 plain 0.82-0.97 m
    /// links) lands the standing press at leads 0-0.5 m 5 of 5 at 22 of the 27, the walk at the cap at 2 of 8 leads or fewer at 16.
    #[default]
    Stand,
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
            past_drop: super::path::PastDrop::Landed,
            look_ahead_per_speed: 0.35,
            sprint_from_m: 10.0,
            sprint_until_m: 3.5,
            sprint_facing: 0.17,
            sprint_after_s: 0.3,
            sprint_by: SprintBy::Keys,
            view_rule: ViewRule::Schedule,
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
            lip_guard_full: true,
            lip_look_ahead_m: Metres::of(0.8),
            drop_aim: true,
            unclear_aim: true,
            zone_lines: true,
            floor_height_clear: true,
            carrier_jump_m: Some(Positive::of(0.998)),
            drop_walk: true,
            precise_tops: true,
            sprint_gaps: true,
            band_jump_gate: true,
            band_from_grid: true,
            landing_cancel_deg: 60.0,
            landing_cancel_drops: true,
            drop_truth: DropTruth::Links,
            fight_lift: false,
            sprint_through: true,
            straight_jumps: false,
            carry_jumps: true,
            walk_jump_reach: true,
            ledge_press: LedgePress::Stand,
            press_forecast: true,
            press_in_reach: false,
            sprint_turns: None,
        }
    }
}

/// Where the body is, as the motor needs it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Ground speed, m/s.
    pub speed: f32,
    /// The planar velocity (x, z), m/s: the way the body is carried.
    pub velocity: [f32; 2],
    /// Hurt so it does not jump now ([`Hurt::may_jump`]): the motor
    /// presses no jump and counts no try at one.
    pub no_jump: bool,
    /// Why the client takes no sprint jump now, if it does not (`base_player::can_sprint`, the sprint-jump RE §1.4):
    /// the cases the bot knows of. None: nothing known against it.
    pub sprint_block: Option<SprintBlock>,
    /// In a fight or a rush ([`Feel::fight_lift`]): the body runs and an enemy is known near it or it is bound for the enemy
    /// base. Set by the driver; a calm body's low tops are jumped.
    pub urgent: bool,
    /// What the legs are asked to do, from the play's pace (`Pace`), for the sprint rules.
    pub gait: Gait,
    /// The floor under the body as the grid has it, for [`Feel::sprint_turns`] (read by the driver only with it on).
    pub floor: Floor,
    /// [A318] How far the grid's steps would have taken the reckoning past where the client's walk tick held it since the last
    /// world (`BodyTrack::held_short_since_fix`; zero without the grid's walker): the hop's "behind" ([`Motor::stalled`]).
    pub held_short_m: f32,
    /// [A386] The body's own walk cap ([`WalkCap`]): the speed the client's sprint jump asks of the press.
    pub walk_cap: WalkCap,
    /// [A386] On the ground or in the air, as the reckoning has it ([`Footing`]): the let-go after a link's reckoned landing.
    pub footing: Footing,
    /// [press forecast] The time the reckoned body is at, ms (`PlaceView::known_at`: the body after the last decided tick).
    pub known_at: u32,
    /// [press forecast] The time of the newest world that showed the body, ms (`PlaceView::seen_at`): a world at T has the feet the
    /// reckoning has at T (`kin::StepInput`), so one at or after a reckoned time shows where the body really was then.
    pub seen_at: u32,
}

/// [A386] Whether the reckoned body is on the ground, or in a jump or a fall (`body::Estimate::arc`, `body::Estimate::fall`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Footing {
    #[default]
    Ground,
    Air,
}

/// [A386] A gap or rim link's landing "stays" as the grid flew it (A385-FORMAT §1, §6): from the landing the keys are let go and
/// the body comes to rest on the top. After such a press the motor follows the reckoned body into the air and, on its first
/// step on the ground, lets go of the move keys until it is at rest ([`STILL_MS`]), unless the route's next corner is on the
/// same top (then the walk on is the route's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stay {
    /// No such landing under way.
    #[default]
    Idle,
    /// Pressed at this motor tick; not yet in the air.
    Pressed { at: u32, landing: StayLanding },
    /// In the air since `since` (motor ticks).
    Flying { since: u32, landing: StayLanding },
    /// [item 10] Landed from a held sprint (`path::AfterLanding::Held`): the forward key alone along the press's heading, `left`
    /// more ticks (a motor tick is the client's 50 ms step, `kin::TICK_S`), then its `walk.then`.
    Held { walk: HeldWalk, left: u32 },
    /// Landed: the move keys let go until at rest, since `since` (motor ticks).
    Settling { since: u32 },
}

/// [item 10] What a pressed link's landing does ([`Stay`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum StayLanding {
    /// The move keys let go at the landing until at rest (A385-FORMAT §1).
    LetGo,
    /// The forward key held after the landing (`path::AfterLanding::Held`, [`HeldWalk`]).
    Held(HeldWalk),
}

/// [item 10] A held sprint's walk after its landing, as pressed: `steps` ticks of the forward key alone along `heading` (the
/// press's line, unit map x/z: `jump::held_flight` walks along it), then `then`; `landing` the link's, for the log.
#[derive(Clone, Copy, Debug, PartialEq)]
struct HeldWalk {
    steps: u32,
    heading: [f32; 2],
    landing: Vec3,
    then: AfterHeld,
}

/// [item 10] After a held sprint's held steps ([`Stay::Held`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterHeld {
    /// The move keys let go until at rest, as a let-go landing ([`Stay::Settling`]): the route goes on off the top.
    Settle,
    /// The route's walk goes on: its next corner is on the same top.
    WalkOn,
}

/// [A386] A body's walk cap, m/s: the client's `base_player::max_speed` 0x2DC010 times `long_jump_speed_factor` 1.0, which the
/// sprint jump's speed test compares the press's speed with (0x33705A, exactness 1 on A385-FORMAT §1): the walk's 3.5 m/s
/// ([`mapdata::controller::jump::WALK_CAP_MS`]) times the body's speed level (the stance's base speed through the kit's movement
/// modifiers, `apply_modifier` 0x2D5AE0 index 4: the reckoning's `BodyTrack::level`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkCap(f32);

impl WalkCap {
    /// The cap of a body at speed level `level` ([`body::BodyTrack::level`]).
    pub fn of_level(level: f32) -> Self {
        Self(mapdata::controller::jump::WALK_CAP_MS * level)
    }

    pub fn ms(self) -> f32 {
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
pub enum Floor {
    /// Away from any lip or fall, or not read.
    #[default]
    Open,
    /// A lip's floor, or one next to a lip or a fall (the grid's `is_lip`, `near_lip`, `near_fall`): a corner overshot at a
    /// sprint there falls (A207's falls probe: the sprints the rule took up on these floors).
    Edge,
}

/// The gait the driver asks of the motor, one state for the legs' pace (not a pair of flags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gait {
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
    pub fn runs(self) -> bool {
        matches!(self, Self::Run | Self::Escape)
    }
}

/// Why the client takes no sprint (so no sprint jump) now: the conditions of `base_player::can_sprint` and the
/// hits' stagger that the bot knows of (the sprint-jump RE §1.4 and §1.8, PROVEN in the code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SprintBlock {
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
pub const STAGGER_SPRINT_MS: u32 = 1_250;

/// What the world last showed of the body's hurts, as the jump needs it
/// (the sprint-jump RE, `FINDINGS.md` §1.8).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hurt {
    /// A leg pool (`Damage::part_health` 6 or 7, 0.5 full) at 0 (the team's carers read it). The game's jump gate is the leg's
    /// `leg_damage` affect, not the pool ([`Self::may_jump`]).
    pub leg_broken: bool,
    /// The last bullet hit, the world's ms (`m_last_hit_time_ms`).
    pub last_hit_ms: Option<u32>,
    /// [A313] The legs' pools as the world showed them (none where it did not).
    pub legs: [Option<f32>; 2],
    /// [A325f] The legs' `leg_damage` affects as the world showed them ([`super::legs`]; `Sound` with `kin.leg_damage`
    /// ignored).
    pub leg_damage: super::legs::LegDamage,
}

/// The bots' own policy, not a client rule: after a hit a bot presses no jump for this long, ms (`stagger_duration`). The client
/// takes a staggered body's jump (`is_trying_to_jump` has no stagger test: PROVEN, A364 P11, `docs/notes/stagger_and_legs.md`); a
/// stagger slows by up to half, so a route jump pressed then may fall short [GUESS], and the bot waits for the stagger's end.
pub const HIT_JUMP_HOLD_MS: u32 = 500;

/// A leg pool at or under this is broken (the worlds show 0, and 0.01-0.03 just after it mends): the team's carers' reading.
const LEG_BROKEN: f32 = 0.005;

impl Hurt {
    /// From the world's leg pools and last hit at `now`, ms (a hit time
    /// of 0 or later than `now` is none).
    pub fn of(legs: [Option<f32>; 2], last_hit_ms: u32, now: u32) -> Self {
        Self {
            leg_broken: legs.iter().flatten().any(|&pool| pool <= LEG_BROKEN),
            legs,
            last_hit_ms: (last_hit_ms != 0 && last_hit_ms <= now).then_some(last_hit_ms),
            leg_damage: super::legs::LegDamage::Sound,
        }
    }

    /// [A325f] With the legs' `leg_damage` affects the world showed.
    pub fn with_leg_damage(self, leg_damage: super::legs::LegDamage) -> Self {
        Self { leg_damage, ..self }
    }

    /// [A313] The client's speed factor from the legs alone, `max(0, 1 + the legs' terms)`: a leg at EXACTLY 0 -0.2, over 0 and under
    /// 20 % of its pool -0.1 (`update_movement_speed_modifier` 0x32A9C0: the last matching threshold in the config's order, PROVEN,
    /// A364 P11 `docs/notes/stagger_and_legs.md`; the 0.005 of [`LEG_BROKEN`] gave -0.2 to a pool of 0.001-0.005); 1 for a leg the
    /// world did not show.
    pub fn legs_factor(&self) -> f32 {
        let term = |pool: Option<f32>| -> f32 {
            match pool {
                Some(p) if p <= 0.0 => -0.2,
                Some(p) if p < 0.2 * super::pools::LIMB_MAX => -0.1,
                _ => 0.0,
            }
        };
        (1.0 + term(self.legs[0]) + term(self.legs[1])).max(0.0)
    }

    /// Whether the body may jump at `now`, ms: no `leg_damage` affect (the client's gate: 8 s from the hit that left a leg at 0, while
    /// the pool can stay at 0 longer: PROVEN, A364 P11, `docs/notes/stagger_and_legs.md`; the pool at 0 is not the gate), and not
    /// within [`HIT_JUMP_HOLD_MS`] of the last hit (the bots' own policy). Stamina is not in the world's state, so its gate (no jump
    /// under 10, nor from 0 until back over 20) is not known here.
    pub fn may_jump(&self, now: u32) -> bool {
        self.leg_damage.at(now) == super::legs::LegGate::Free
            && self
                .last_hit_ms
                .is_none_or(|at| now >= at.saturating_add(HIT_JUMP_HOLD_MS))
    }
}

/// What the motor did with a route this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Walked {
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

/// A jump not yet up its ledge is pressed again no sooner than this,
/// seconds (the game's jump is over 0.8 s after the press,
/// `body::JUMP_AIR_MS`).
pub const JUMP_AGAIN_S: f32 = 1.0;
/// A jump of the route is lined up from this far before its take-off along
/// the route, metres ([`Motor::jump_ahead`]).
pub const LINE_UP_FROM_M: f32 = 2.5;
/// The run-up: the jump is walked into from this far behind the take-off on
/// the jump's line, metres (or half that, or none, where the way back is
/// not clear).
pub const RUN_UP_M: f32 = 0.8;
/// The sprint jump counters' bands start here, metres ([`sprint_jumps`]): a little under the standing jump's cap, so that the
/// links of the capped band (the cap to 1.05 m) are counted apart.
const SPRINT_BAND_FROM_M: f32 = 0.95;
/// A sprint jump is lined up from this far before its take-off along the route, metres (the run is 2 m and the
/// take-off's lead), and walked into from this far behind the take-off on its line: a sprint from rest is at speed
/// by 2 m (the 8e rows).
pub const SPRINT_LINE_UP_FROM_M: f32 = 4.5;
pub const SPRINT_RUN_UP_M: f32 = 2.0;
/// The sprint is let go of this far before the edge of a planned drop, metres (`Feel::drop_walk`): 0.6 s of a sprint.
pub const DROP_WALK_AHEAD_M: f32 = 3.0;
/// A drop crossed at a sprint is watched this long for a hard fall (`stuck::HARD_FALL_M`), seconds.
const DROP_SPRINTED_WATCH_S: f32 = 4.0;
/// A release of the sprint before a planned drop is followed this long, seconds, for the sprint to come back.
const DROP_RELEASE_WATCH_S: f32 = 10.0;

/// A release of the sprint before a planned drop, from its first tick till the sprint is back (the trace of #671).
#[derive(Clone, Copy, Debug)]
struct Release {
    start: u32,
    /// How far along the route the drop's edge was at the start, metres.
    dist: f32,
    edge: Option<Edge>,
}

/// The edge of a release's drop, once crossed: the tick, the height there and at the tick before, and the tick the
/// body landed (the height steady again, 0.5 m or more down).
#[derive(Clone, Copy, Debug)]
struct Edge {
    at: u32,
    y: f32,
    last_y: f32,
    landed: Option<u32>,
}
/// A sprint jump is pressed at this ground speed at least, m/s (a sprint is 5.0-5.1 m/s). The client's own bar is
/// lower: the walk cap, 3.5 m/s times (1 + the movement modifiers), 3.32-3.70 (PROVEN, `get_move_direction` and the
/// speed test at 0x33705A, the sprint-jump RE §1.2); this is the margin above it for the speed the body reckons.
const SPRINT_PRESS_SPEED_MS: f32 = 4.0;
/// The highest rise a jump pressed without the sprint jump was taken to reach, metres, under `Feel::band_from_grid` off: its
/// apex 1.0 and a settle onto the top, +1.08-1.09. The 8f woodbox rows (PROVEN: a +1.00 box mounted 12 of 12, a +1.36 face
/// 0 of 12, from a stand or a walk) read +1.06-1.08 on the top in every row, but the press row itself reads +0.07
/// before the clip's rise has begun (the jump event is at frame 7), so the +0.07 is an offset of the rows' height, not a
/// settle (LIKELY): the walk jump's top is the clip's apex, [`mapdata::grid::STANDING_JUMP_M`] 0.998. With the switch on
/// the motor reads the grid's label instead of this number.
pub const WALK_JUMP_TOP_M: f32 = 1.09;
/// The highest rise the sprint lift carries a body up, metres: the owner's sprint-step limit (2026-10-26), a margin under
/// the client's ceiling (the J0 box +1.00 lifted 19 of 20, a +1.12 face failed about 1 in 4 at any run-in, PROVEN).
pub const LIFT_MAX_RISE_M: f32 = 1.11;
/// A route jump's line is kept free of side keys from this far before its take-off, metres ([`Feel::straight_jumps`]): the
/// press lead is up to 0.85 m at a walk (`JUMP_LEAD_S` x 3.5 + `PRESS_M`) and the live players press about 1 m before
/// (fx-cover, A198); 2 m is the lining up's last stretch.
pub const STRAIGHT_JUMP_M: f32 = 2.0;
/// The least depth of a top the lift is tried up, metres: a 0.33 m rail head-on lifted 0 of 20 (PROVEN); 0.35 is the owner's
/// bar (LIKELY).
pub const LIFT_TOP_M: f32 = 0.35;
/// The least clear run before the face for a lift, metres: the box +1.00 lifted 19 of 20 from 1, 2, 3 and 4 m (PROVEN).
/// The run is walked into from [`SPRINT_RUN_UP_M`] behind the take-off where that is clear, else from this.
pub const LIFT_RUN_UP_M: f32 = 1.0;
/// A lift is at its face from this near the take-off along the jump, metres (the client holds 0.15-0.3 s there before it
/// lifts, PROVEN).
const LIFT_FACE_M: f32 = 0.5;
/// A lift that has stood at the face this long, seconds, and is not up is given up for the jump; so is one whose sprint the
/// client no longer takes (a shot, an aim). [fix-move] PROVEN on the exe (rig_real_v3, the game's own objects, 2026-11-22): a
/// sprinting body at a face was lifted within 0.85 s at each of the 13 faces it was lifted at (S219 from 0.2 m back at its
/// tick 10, S262 on the bot's own keys at tick 17), and never later in runs of 2-3 s; S284 and S008 were held for the whole
/// run. The riser gait gives its sprint up after the same wait (`drive::RISER_LIFT_WAIT_MS`).
pub(super) const LIFT_WAIT_S: f32 = 1.0;
/// A lift at its face that the walk has not asked for in this long is left: it is counted left, and the jump is the way up.
const LIFT_RESUME_S: f32 = 0.5;
/// A sprint-band press needs the body's velocity within this of the jump's way, degrees, and its speed along that way
/// at the press speed ([`SPRINT_PRESS_SPEED_MS`]): a body moving at 45 degrees to the way carries 3.5 m/s of 5 into the
/// face. Quetoo's bot jumps only when its velocity points within 30 degrees of the target node
/// (<https://github.com/jdolan/quetoo/pull/1108>).
const BAND_PRESS_ALIGN_DEG: f32 = 30.0;

/// Whether a body moving with `velocity` (x, z) is carried along the jump's `way` (a unit vector) fast enough for a
/// sprint-band press: its speed along the way is the press speed or more, and within [`BAND_PRESS_ALIGN_DEG`] of the way.
fn press_aligned(velocity: [f32; 2], way: [f32; 2]) -> bool {
    let along = velocity[0] * way[0] + velocity[1] * way[1];
    along >= SPRINT_PRESS_SPEED_MS && along >= velocity[0].hypot(velocity[1]) * BAND_PRESS_ALIGN_DEG.to_radians().cos()
}
/// A jump of the route this far on or nearer is priced by the bar ([`Motor::sprint_by_the_bar`]), metres.
const STAMINA_LOOKAHEAD_M: f32 = 40.0;
/// A bar at this or under is empty for the sprint: let go before the lockout, units.
const STAMINA_TIRED_AT: f32 = 3.0;
/// The landing window after a route jump's press, seconds: from the first ground the jump can land on (a
/// 1 m jump is in the air about 0.6 s) to the end of the coast (the J0 rows: a sprint coasts 1.3 m, a walk 0.45 m).
const LANDING_FROM_S: f32 = 0.6;
const LANDING_TO_S: f32 = 1.6;
/// The same window after the take-off of a planned drop: a 1.4 m fall lands in 0.53 s, a 5 m fall in 1.0 s.
const LANDING_DROP_FROM_S: f32 = 0.5;
/// Only a body carried at this speed at least is braked, m/s.
const LANDING_MIN_SPEED_MS: f32 = 2.5;
/// A run's coast, seconds of its speed (5 m/s coasts 1.3 m).
const LANDING_COAST_S: f32 = 0.26;
/// The route's next leg is looked at this far on, metres.
const LANDING_LEG_M: f32 = 1.5;
/// On the jump's line: within this of it to a side, metres …
const LINED_SIDE_M: f32 = 0.3;
/// … from this far behind the run-up …
const LINED_BEHIND_M: f32 = 0.5;
/// … to this far past the take-off (a body pressed to the ledge's face is
/// about a tenth of a metre past it: the face is about the landing's cell
/// centre, `player_bots_stuck.md` §8.9).
const LINED_PAST_M: f32 = 0.15;
/// The run-up is reached this near, metres.
const AT_RUN_UP_M: f32 = 0.3;

/// [fix-move, owner-16 row 29] A plain jump link (`Leap::Ledge`, no press stored) up to the standing jump's top
/// ([`STANDING_JUMP_M`], 0.998, PROVEN) is pressed from a stand this far before its take-off, m, the body at rest within this of
/// that point (so at leads 0-0.5 m). The exe (the game's own tick on its captured collision objects, `rig_real_v2`; owner-16
/// report 10b, class (b/c), 27 plain 0.82-0.97 m links the bots failed): the standing press at leads 0-0.5 m lands 5 of 5 at 22
/// of the 27, the walk at the cap lands at 2 of 8 leads or fewer at 16, the sprint jump at none of 10 at 21.
const LEDGE_STAND_LEAD_M: f32 = 0.25;
/// On the jump's line it walks only facing within this of the jump's way,
/// radians (else it stands and turns) …
pub const LINE_UP_GO: f32 = 0.45;
/// … and presses jump facing within this.
pub const JUMP_FACING: f32 = 0.2;
/// The game's jump rises from about 0.2 s after the press (the worlds,
/// `body::JUMP_AIR_MS`): it is pressed that long before the body walks
/// over the take-off at its speed …
const JUMP_LEAD_S: f32 = 0.2;
/// … and this much more, metres.
const PRESS_M: f32 = 0.15;
/// A walking jump pressed farther before its take-off than the usual lead ([`Route::ledge_lead`]) is walked into from this
/// much farther back than the press, metres.
const LEAD_RUN_UP_M: f32 = 0.4;
/// A body moving less than this a tick, m, is standing ([`Ahead::going`]).
const STANDING_M: f32 = 0.02;
/// The arrivals at a sprint-band take-off, short of what the client asks, backed off from before it is given up.
const BAND_REFUSALS: u32 = 2;
/// A band press is got up (strictly) if the body stands on the landing's floor, within [`BAND_UP_NEAR_M`] of it, this long,
/// seconds, after the press at most, with no second press before.
const BAND_UP_S: f32 = 1.5;
/// ... on the landing's floor: its feet within this of the landing's height, metres.
const BAND_UP_FLOOR_M: f32 = 0.2;
/// ... and this near the landing, metres (the jump carries it on past the face).
const BAND_UP_NEAR_M: f32 = 4.5;
/// A sprint-band press held off by a block that passes (aiming, a reload, a stagger, the weapon busy) waits this long,
/// seconds, without spending a try; then the arrival counts as one backed off from.
const BAND_HOLD_S: f32 = 3.0;
/// A face given up and picked again within this, seconds, is counted ([`band_jumps::repicked`]).
const BAND_REPICK_S: f32 = 10.0;
/// A body this near a band jump's take-off along its way, metres, and under [`STILL_MS`], is standing at its face.
const BAND_FACE_M: f32 = 0.6;
/// A body slower than this, m/s, is standing.
const STILL_MS: f32 = 0.3;
/// Moving within this of the jump's way, radians, it goes the way
/// ([`Ahead::going`]).
const GOING_TURN: f32 = 0.6;
/// After a press the body is kept walking on the jump's line this long,
/// seconds: the jump's 0.8 s and a tick.
const CARRY_S: f32 = 0.85;
/// Maximum time [`Stay::Flying`] waits for landing before returning to [`Stay::Idle`], seconds.
const STAY_FLYING_MAX_S: f32 = 2.0;
/// Maximum time [`Stay::Settling`] holds move keys off waiting for speed < [`STILL_MS`] before returning to [`Stay::Idle`], seconds.
const STAY_SETTLING_MAX_S: f32 = 1.0;
/// The feet within this under the landing's floor (and at most half the
/// jump's rise), within [`UP_NEAR_M`] of it across: up the ledge, metres.
pub const UP_M: f32 = 0.35;
const UP_NEAR_M: f32 = 1.5;
// [body physics S4] The one verdict ([`is_up`]): the motor's numbers are the shared model's.
const _: () = assert!(UP_NEAR_M == client_body::verdict::LANDS_FLAT_M && UP_M == client_body::verdict::UP_UNDER_M);
/// A jump is pressed at most this many times while it does not get the body
/// up; then the motor gives up on it ([`Walked::JumpFailed`]). In the
/// owner's matches a jump that did not get up at once got up at the next
/// press 29 times in 124, at the one after 15 times
/// (`player_bots_stuck.md` §8.9).
pub const JUMP_TRIES: u32 = 3;
/// [loops] How long a wait at a route jump's press point lasts before it spends a try ([`PressWait`]), s. The owner's 3 matches
/// on the final build (LOOPS.md, the D11 lines): the slow standing presses that were made waited a median 0.6 s, 25 of 27 within
/// 4 s; the waits that never pressed went on up to 33 s.
pub const PRESS_WAIT_S: f32 = 4.0;
/// [T1] A try's line-up hold ([`LineHold`]) spends the try after this, seconds: the press point's wait ([`PRESS_WAIT_S`]) and the
/// walk of the line-up to it (from [`SPRINT_LINE_UP_FROM_M`] at a walk's speed, about 2 s), so no try a press point's wait would
/// end comes to it first.
pub const LINE_HOLD_S: f32 = PRESS_WAIT_S + 2.0;
/// [T1] A line-up hold not ticked for this long (the route left the jump, a press's flight) starts again, seconds.
const LINE_HOLD_GAP_S: f32 = 1.0;
/// The press's own state (its band hold, its lift, the carry after it) is kept over a route planned again to the jump within
/// this, seconds. The TRIES at a link are kept for the match ([`LinkTries`], A387): a link retried more than 10 s apart was
/// never counted failed (owner-5 R3: one bot pressed a Mamayev Kurgan link 14 times in 190 s).
pub(super) const TRY_KEPT_S: f32 = 10.0;
/// A world that shows the body at most this far from the take-off of the
/// jump it last pressed, on its floor, and not up, has it still under that
/// jump: the route is looked at from that jump's leg again, metres.
const UNDER_JUMP_M: f32 = 1.5;
/// [`Feel::arrive_m`] as the bots' feel has it: a route's end is reached this near, metres. A way out of a zone ends clear
/// of it by more ([`super::tactics::EXIT_CLEAR_M`]).
pub const ARRIVE_M: f32 = 0.6;
/// A route's end higher than the feet by more than this is not arrived at
/// (the end up a ledge: it is jumped to), metres.
pub(super) const ARRIVE_BELOW_M: f32 = 0.5;
/// An exact spot's route end ([`Motor::exact_end`]) lower than the feet by
/// more than this is not arrived at (the bot is over it: on an overhang, a
/// box top, the top of a drop; it walks on by the route), metres. GUESS:
/// over a step or stair's rise the grid walks, under a storey. Collect's
/// Fetch→Take uses the same rule. Cologne CG-17: a bot on the overhang over
/// battery 2's stand was "there". Every route's end at first: the batt
/// bench's stuck rose +1.5 to +2.7 (about 2 SE) for it.
pub(super) const ARRIVE_ABOVE_M: f32 = 0.6;
/// [T3] Any route's end lower than the feet by more than this is not arrived at (the feet on another floor over it: the top of
/// a drop down to it, an overhang), metres: the spot suite's own height for a goal reached. The 887 final round's timeouts
/// "stops at the top" (S023, S039, S248, S279, S341, S206, S045) ended within 1 m across of the goal and 1.3-5.7 m over it,
/// "arrived" at the drop's take-off with the drop not walked. An exact spot's end keeps [`ARRIVE_ABOVE_M`].
pub(super) const ARRIVE_OVER_M: f32 = 1.0;

/// [T3] Where the feet are against the route's end (`Motor::end_arrival`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum EndArrival {
    /// Not within its reach across, or under it.
    Short,
    /// Within its reach across, over it by this many metres, more than the end allows: not arrived, walked on.
    Over(f32),
    /// Arrived at.
    Arrived,
}
/// A route whose last leg is a jump is arrived at only on its landing:
/// the end at most this higher than the feet, metres. GUESS: above a
/// floor's unevenness under the feet, well below the lowest jump (a
/// pocket's rim 0.23 m up, 0.56 m off, was "walked" with no press).
const ARRIVE_ON_LANDING_M: f32 = 0.15;
// A landing counts as reached only below the lowest rim a pocket's exit
// jumps to, or a low rim would be "walked" with no press.
const _: () = assert!(ARRIVE_ON_LANDING_M < mapdata::grid::POCKET_EXIT_LOW_M);
/// A low leg this near ahead, metres, is walked crouched already.
pub const LOW_AHEAD_M: f32 = 1.0;
/// The hop's trail keeps this many walking ticks (4 s: more than a
/// world's period while a bot walks) …
const HOP_TRAIL_TICKS: usize = 80;
/// … and is dropped after this many ticks of not walking a route (1 s).
const HOP_GAP_TICKS: u32 = 20;
/// A move of a tick longer than this, metres, is a world's correction,
/// not the keys' (a sprint moves 0.26 m a tick).
const HOP_STEP_M: f32 = 0.5;
/// The trail's floors this far to a side of the way, metres, are the
/// ground about the body.
const HOP_SIDE_M: f32 = 1.0;
/// [fix-lip] The route's heights are read this often, metres, between the feet and a drop's take-off ([`Motor::climbs_before`]): a
/// grid cell.
const HOP_CLIMB_STEP_M: f32 = 0.25;

/// The walk keys are the set nearest the way to go, and a set is held at
/// least this many ticks (100 ms) while the way stays within
/// [`KEY_FORCE_RAD`] of it: no chatter between two sets at a boundary. A
/// human holds a set 100 ms or more in 92 % of his holds (574 players in 12+
/// live matches), a one-tick hold is 1-2 %.
const KEY_HOLD_TICKS: u32 = 2;
/// [keys] On open floors ([`Floor::Open`]: no lip or fall next to them) a set is held at least this many ticks (200 ms) …
const KEY_HOLD_OPEN_TICKS: u32 = 4;
/// … and after that kept while the way stays within this much past its sector's edge, radians (8 degrees): a way that hovers at the
/// boundary of two sets no longer changes the set each hold. The key-source trace of one bench match (level_06 batteries, seed 1,
/// `key_sources`): the pick owned a set in 644 of 667 chatters (6+ changes of the walk set in 2 s) and changed its set 2,368 times
/// after its two ticks' hold against 95 for a swung way. In the owner's 14 local matches the bots' walk sets were held 150 ms
/// (median; diagonal sets 100 ms, 51 % of them one or two inputs), his 300 ms. Off open floors the two ticks and the nearest set
/// stay: a set held past the boundary walks the body up to the band's angle off its line, which an edge's floor does not have.
const KEY_BAND_RAD: f32 = 8.0 * std::f32::consts::PI / 180.0;
// The band stays well inside a sector's half-width.
const _: () = assert!(KEY_BAND_RAD < std::f32::consts::FRAC_PI_8);

#[cfg(test)]
thread_local! {
    /// [`OldKeyHold`]: this thread's motor picks its walk keys as before #2450.
    static OLD_KEY_HOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The walk keys' pick before #2450 for this thread while it lives: every floor is held as an edge's ([`KEY_HOLD_TICKS`], no band
/// past the sector's edge). Tests whose pinned numbers predate the open floors' hold; never live.
#[cfg(test)]
pub(crate) struct OldKeyHold(());

#[cfg(test)]
impl OldKeyHold {
    pub(crate) fn scope() -> Self {
        OLD_KEY_HOLD.set(true);
        Self(())
    }
}

#[cfg(test)]
impl Drop for OldKeyHold {
    fn drop(&mut self) {
        OLD_KEY_HOLD.set(false);
    }
}

/// Whether the walk keys' pick is the one before #2450 ([`OldKeyHold`]); never live.
fn old_key_hold() -> bool {
    #[cfg(test)]
    {
        OLD_KEY_HOLD.get()
    }
    #[cfg(not(test))]
    {
        false
    }
}

/// A set is let go at once when the way to go is this far from it, radians
/// (more than a sector and a half: the facing swung round).
const KEY_FORCE_RAD: f32 = 3.0 * std::f32::consts::FRAC_PI_8;

/// The lane a walk is in this tick (A175, `spacing.lane`): how far to the left the steering point moves (negative: the right), whether the body itself stands where a shift is safe
/// (or why not), and the test of a shifted point against the route's own (the same floor, off a lip and a fall; or why not).
pub struct LaneAim<'a> {
    pub offset_m: f32,
    pub body: Result<(), super::apart::Unsafe>,
    pub safe: &'a dyn Fn(Vec3, Vec3) -> Result<(), super::apart::Unsafe>,
}

/// A lane is kept off a gate, a jump or a drop within this far past the look-ahead, m, and off the route's last stretch of this length, m: the route's own line is the one that lines
/// up for a jump, a gate or an arrival.
const LANE_ROUTE_M: f32 = 4.0;
const LANE_END_M: f32 = 6.0;
/// The steering point is this far from the feet at least for a side to be known, m.
const LANE_MIN_AIM_M: f32 = 0.5;

/// One bot's hands.
#[derive(Clone, Debug)]
pub struct Motor {
    pub feel: Feel,
    /// Walk ticks in a row whose look-ahead was cut to a drop's landing ([`Feel::drop_aim`]).
    drop_aim_run: u32,
    /// The view's turning speed now (yaw, pitch), radians a second.
    rate: (f32, f32),
    walking: bool,
    sprinting: bool,
    /// Ticks faced the way well enough to sprint.
    facing_ticks: u32,
    /// The route jump being made ([`Motor::jump_ahead`]).
    jump_try: Option<JumpTry>,
    /// [A387] The presses at each route jump that no world has shown up yet, for the match.
    link_tries: LinkTries,
    /// Whether this tick's walk lines up for a jump of the route, and for which kind (the caller lets go of crouch
    /// then: a crouched body does not jump).
    lining: Lining,
    /// The route jump this tick's decision pressed, if any.
    pressed: Option<RoutePress>,
    /// The last sprint-band jump given up: a pick of it again soon is counted.
    band_gave_up: Option<GaveUp>,
    /// The sprint-band press being followed for the strict got-up count ([`band_jumps::Slot::StrictUp`]).
    band_watch: Option<BandWatch>,
    /// The landing being watched: from the last press of a route jump or the last take-off of a planned drop.
    last_press: Option<LandingWatch>,
    /// The route's progress at the last walk, for the edge of a drop crossed since ([`Route::left_drop_edge`]).
    last_s: Option<f32>,
    /// A planned drop's edge crossed at a sprint (`Feel::drop_walk` on, so one safe at a sprint): the tick of the
    /// motor's clock and the feet's height there, till a fall of [`DROP_SPRINTED_WATCH_S`] has shown whether it was a
    /// hard one.
    sprinted_drop: Option<(u32, f32)>,
    /// A release of the sprint before a planned drop that is on (the trace of #671).
    release: Option<Release>,
    /// [A1b] The walk-off at release under way ([`super::walk_off`]).
    walk_off: super::walk_off::WalkOff,
    /// [A1b] The log line of the last let-go that ended, for the driver ([`Self::take_walk_off_line`]).
    walk_off_line: Option<String>,
    /// [item 10] The log line of the last held sprint's walk that ended ([`Self::take_held_line`]).
    held_line: Option<String>,
    /// [fix-lip] The log line of the last hop kept off the route's drop ([`Self::take_hop_line`]).
    hop_line: Option<String>,
    /// [T3] The route end the feet stand over by more than [`ARRIVE_OVER_M`], within its reach across, and how far over: not
    /// arrived at, walked on ([`Self::take_over_end`]).
    over_end: Option<(Vec3, f32)>,
    /// [press forecast] The forecast press of the route jump under way ([`Feel::press_forecast`]).
    cast: Option<PressCast>,
    /// [press forecast] The log line of its last press or spent try ([`Self::take_cast_line`]).
    cast_line: Option<String>,
    /// [due hold] A flown gap or rim press that was due by its lead and held by another gate of the due test ([`DueHeld`]):
    /// counted until it is pressed, then its log line ([`Self::take_due_line`]). Logging only.
    due_held: Option<DueHeld>,
    /// [due hold] The log line of the last such press ([`Self::take_due_line`]).
    due_line: Option<String>,
    /// [T1] The log line of the last try a line-up hold spent ([`Self::take_line_hold_line`]).
    line_hold_line: Option<String>,
    /// [press forecast] The last forecast press, followed for its line ([`Self::cast_watch_tick`]).
    cast_watch: Option<CastWatch>,
    /// [press forecast] What the last forecast press's watch makes of this tick ([`Self::cast_watch_tick`]).
    watch_now: WatchNow,
    /// [press forecast] A world ended a press's hold showing the body up on the landing, here, for the driver
    /// ([`Self::take_held_up`]).
    held_up: Option<Vec3>,
    /// [press forecast] This tick's keys by the forecast press, if it decided them ([`Self::press_stops`]).
    cast_keys: Option<CastKeys>,
    /// The sway's phase and the time, seconds, for it.
    phase: f32,
    t: f32,
    /// Standing: the heading looked at, and ticks till the next look.
    look: Option<(f32, u32)>,
    /// What this tick's lane did to the steering point ([`LaneAim`], A175): the bench counts it by reason.
    pub lane_use: super::apart::LaneUse,
    /// The turn's time constant for this tick when not the feel's (the
    /// reflex aims faster or slower by skill).
    pub turn_time: Option<f32>,
    /// [A416] The bot's skill, 0 to 1, for the turn cap ([`Feel::max_turn_speed_top`]); set by the driver each tick.
    pub skill: f32,
    /// The aim's turn rate this tick, yaw and pitch, radians a second (the
    /// reflex's, at a seen target: `CombatTuning::turn_feed`): a turn onto
    /// the aim follows it ([`Motor::aim_toward`]).
    pub track: Option<(f32, f32)>,
    /// This tick's route ends at an exact spot the play asked for (a goal
    /// within 0: Collect's walk to its stand): it is not arrived at from over
    /// it ([`ARRIVE_ABOVE_M`]), and it is walked to within this many metres
    /// (the play's own, else [`Feel::arrive_m`]). Cleared each tick before the
    /// walk sets it.
    pub exact_end: Option<f32>,
    /// This tick's walk looks no further ahead on the route than this, m (set by the caller each tick: on a
    /// lip's floors, where a line to a point further on cuts a corner over the rim).
    pub ahead_cap: Option<f32>,
    /// [S5] This tick's mode on a thin top ([`super::precise::Precise`], set by the caller each tick).
    pub precise: super::precise::Precise,
    /// [S5] The thin top's line the walk last steered on, kept while the feet stay within its moving bar (set by the caller with
    /// [`Self::precise`], [`super::precise::Precise::kept`]).
    pub precise_kept: Option<super::precise::Line>,
    /// The bar as the bot reckons it ([`stamina`]), when `think.stamina` is on: the sprint is let go of at an empty
    /// bar and for a jump the bar could not pay.
    pub gauge: Option<super::stamina::Gauge>,
    /// [2d] A route jump is carried through its clip now (`jump_carry`, set by the driver each tick): no jump is pressed.
    pub carrying: bool,
    /// Tired: the sprint was let go of at the empty bar and is not taken up again before the bar is back over
    /// [`stamina::CLEAR_ABOVE`](super::stamina::CLEAR_ABOVE).
    tired: bool,
    /// The bar this life's sprint is let go of at and taken up again over (`pace.reserve`, drawn at each spawn, [`Motor::reserve_for_life`]);
    /// none: [`STAMINA_TIRED_AT`] and [`stamina::CLEAR_ABOVE`](super::stamina::CLEAR_ABOVE).
    reserve: Option<(f32, f32)>,
    /// The sprint was let go of at the reserve this tick (the pace counts' cause of a burst's end).
    released_by_bar: bool,
    /// The take-off of the sprint segment that was short of the bar when first seen ([`stamina::counts`]).
    short_for: Option<Vec3>,
    /// The ticks decided so far (each decision is a tick).
    clock: u32,
    /// The hop's memory ([`Motor::hop_key`]): the feet at the last walking
    /// ticks, with their tick, the newest last (the floors the reckoning
    /// walked: `body` keeps it on the walk grid) …
    trail: VecDeque<(u32, Vec3)>,
    /// … the way the keys took the body at the newest (unit, map x/z) …
    way: [f32; 2],
    /// … and the tick of the last hop.
    hopped: Option<u32>,
    /// The jump this tick's decision pressed, if any.
    jump: Option<JumpBy>,
    /// This tick's route jump being lined up for: how far before its take-off along its way the feet are ([`Motor::on_jump_line`]).
    jump_line: Option<f32>,
    /// [A386] A gap or rim link's landing let go on ([`Stay`]).
    stay: Stay,
    /// The link being timed ([`link_time`]), and what the last tick's walk was doing with the body in its approach.
    links: super::link_time::Watch,
    link_why: link_time::Why,
    /// The walk key set held ([`Motor::pick_keys`]).
    key_hold: Option<KeyHold>,
    /// [keys] The motor's tick of its last eight-way pick (the debug trace `key_sources`).
    picked_at: Option<u32>,
    /// [F5] The last walk tick's steering and its motor tick, for the key trace ([`Self::steer`]).
    steer: Option<(u32, super::key_sources::Steer)>,
    /// [spot suite] TEST ONLY: what held the route jump's press last, and the motor's tick ([`PressHeld`]).
    #[cfg(test)]
    bench_held: Option<(u32, PressHeld)>,
}

/// The walk key set held: its sector (45 degrees apart, 0 forward, positive
/// to the left), the motor's tick it was last used and for how many ticks it
/// has been held.
#[derive(Clone, Copy, Debug)]
struct KeyHold {
    sector: i32,
    at: u32,
    held: u32,
}

/// A jump of the route being made: its take-off and landing (the
/// waypoints), the presses made at it and the tick of the last, and
/// whether the next press waits for the run-up ([`RUN_UP_M`]).
#[derive(Clone, Copy, Debug)]
struct JumpTry {
    take_off: Vec3,
    landing: Vec3,
    tries: u32,
    pressed: Option<u32>,
    back: bool,
    /// Its outcome is in the bench's counts ([`counts`]).
    #[cfg(test)]
    counted: bool,
    /// A sprint jump's outcome is counted ([`sprint_jumps`]).
    sprint_counted: bool,
    /// A sprint-band jump's own state ([`BandTry`]).
    band: BandTry,
    /// The sprint lift up this face ([`Feel::fight_lift`]).
    lift: LiftTry,
    /// What kept the lift from a face of its band is in the counts ([`lifts::refused`]).
    lift_noted: bool,
    /// The motor's tick the lift was last at this face: a lift not at it for [`TRY_KEPT_S`] is a new one.
    lift_seen: Option<u32>,
    /// What refused the lift at the face after it had reached it (the walk aims, the bar is spent...): the jump is the way
    /// up from then, and a lift not taken up again within [`LIFT_RESUME_S`] is counted left for this ([`lifts::left`]).
    lift_refused_at_face: Option<lifts::Refused>,
    /// This try was backed off from once for a walk that would not carry the jump to its landing ([`Feel::walk_jump_reach`]).
    faced: bool,
    /// [A386] A slow press's walk-up from a stand ([`WalkPress::Slow`]).
    walk_up: WalkUp,
    /// [loops] The wait at the press point under way, if any ([`PressWait`]).
    wait: Option<PressWait>,
    /// [T1] The try's line-up hold under way, if any ([`LineHold`]).
    hold: Option<LineHold>,
}

/// [T1] A try's hold at its route jump: from the first line-up tick of try `tries` that pressed nothing (motor tick `since`), its
/// last such tick `last`. Unlike [`PressWait`] it runs on every such tick, the body moving or not, lined or not, at the press
/// point or short of it; once it has lasted [`LINE_HOLD_S`] the try is spent as a back-off spends it, so the link fails after
/// [`JUMP_TRIES`]. The press point's wait runs only on a still body or at the press point lined, and a sprint gap's back-off only
/// lined at its due press: the 887 final round's NotDue(NotLined) and SprintGapNotSprinted holds spent none (S209 40 s at one
/// take-off, S187 23 s; 76 failing starts in 62 spots held one try over 6 s), with the stuck watch paused for the line-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LineHold {
    since: u32,
    last: u32,
    tries: u32,
}

/// [loops] A wait at a route jump's press point: begun at motor tick `since`, at try `tries`. A wait at the press point that
/// lasts [`PRESS_WAIT_S`] spends a try as a back-off does, so a press the body never makes ends in [`JUMP_TRIES`] and the link
/// fails ([`JumpEnd::Failed`], its landing shut to the searches) instead of being waited at forever (the owner's 3 matches on
/// the final build: 300 of 507 stuck lines and 30 of 40 loop places were waits at slow presses that spent no try).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PressWait {
    since: u32,
    tries: u32,
}

/// [press forecast] What the motor asks of the body model at a route jump ([`Feel::press_forecast`]): the caller builds it each tick
/// (`drive.rs`: the reckoned body, the grid's client walker, the match's forecast of the poll, `body::PressToken`).
pub trait PressFlyer {
    /// Whether it can forecast at all (a reckoned body, a grid with the client's walker): with none the motor presses as before.
    fn ready(&self) -> bool;
    /// The body as reckoned before this tick's decision.
    fn body(&self) -> Option<Estimate>;
    /// `keys` held with no turn for `ticks` ticks from `from` (`body::press_chain`), `from` first; none when the poll's forecast
    /// is taken.
    fn chain(&mut self, from: &Estimate, keys: u32, ticks: u32) -> Option<Vec<Estimate>>;
    /// The press `plan` from `from` (`body::press_forecast`); none when the poll's forecast is taken.
    fn fly(&mut self, from: &Estimate, plan: &super::body::PressPlan) -> Option<PressOutcome>;
    /// [take-off rest] `keys` held with no turn for `held` ticks from `from`, then none until the body is at rest
    /// (`body::press_tap`): the rest; none when the poll's forecast is taken.
    fn tap(&mut self, from: &Estimate, keys: u32, held: u32) -> Option<Estimate>;
    /// What the match learned of the link from `take_off` to `landing` at the walk cap `cap` m/s (`body::PressLearned`).
    fn learned(&self, take_off: Vec3, landing: Vec3, cap: f32) -> LinkLearned;
    /// Learns of it.
    fn learn(&mut self, take_off: Vec3, landing: Vec3, cap: f32, learn: &mut dyn FnMut(&mut LinkLearned));
}

/// [press forecast] What a forecast press does with this tick's keys ([`Motor::cast_tick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CastKeys {
    /// Not on the jump's line: walked to it as before (the run-up point, the route).
    Approach,
    /// On the line, not locked: walked along it, turning to its way; a sprint pass's walk-in sprints ([`CastGait`]).
    Line(CastGait),
    /// Locked on a plan: its gait's keys alone (forward, or forward and the sprint), no turn (the chain's own keys).
    Walk(CastGait),
    /// The plan's press: its gait's keys and jump, no turn.
    Press(CastGait),
    /// No key, turning to the line's way: coming to rest (the bail-out, design §3.4).
    Stand,
    /// No key and no turn: at rest, facing the way, while its rest is asked (the ask's chain starts from this very body).
    Hold,
    /// [take-off rest] These move keys and no turn: a tap from rest toward the link's take-off rest ([`CastState::Placing`]).
    Tap(u32),
}

/// [press forecast] Why a forecast press did not press ([`Motor::cast_tick`]), for the nav line and the counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CastWhy {
    /// No run of [`MIN_RUN`] landing ticks in the moving pass: `flown` flights, `unflown` candidates passed unflown, `longest` the
    /// longest run of landing ticks.
    NoTickLands { flown: u32, unflown: u32, longest: u32 },
    /// At the bail-out point with flights still to fly.
    NotFlownInTime,
    /// The body was not where the plan's chain put it (a world's fix, a push, a hit, another module's keys).
    Moved,
    /// No run of [`MIN_RUN`] landing steps from this rest: `flown` flights, `longest` the longest run.
    NoPressFromRest { flown: u32, longest: u32 },
    /// At rest where the rest was asked already.
    RestAgain,
    /// [take-off rest] The taps did not bring the body onto the stored press's own rest: not asked off it (the stored press is
    /// that rest's alone).
    OffStoredRest,
    /// No press [`PLAN_DEADLINE_S`] after the body last reached the lock (or was last pushed off the plan's chain).
    Deadline,
}

impl CastWhy {
    /// For the nav line.
    fn text(self) -> String {
        match self {
            CastWhy::NoTickLands { flown, unflown, longest } => {
                format!("no run of {MIN_RUN} landing ticks (longest {longest}; {flown} flown, {unflown} not flown in time)")
            }
            CastWhy::NotFlownInTime => "not flown in time".to_owned(),
            CastWhy::Moved => "body moved (fix / push)".to_owned(),
            CastWhy::NoPressFromRest { flown, longest } => format!("no press from rest (longest run {longest}; {flown} flown)"),
            CastWhy::RestAgain => "at a rest asked before".to_owned(),
            CastWhy::OffStoredRest => "not on the stored press's rest after the taps".to_owned(),
            CastWhy::Deadline => format!("no press {PLAN_DEADLINE_S} s after the lock"),
        }
    }
}

/// [press forecast] Where a forecast press of the route jump under way is ([`Motor::cast_tick`]).
#[derive(Clone, Debug)]
enum CastState {
    /// Walking in, no plan.
    Approach,
    /// A plan live: a moving pass's, or a rest's whose walk-up started.
    Planned(Plan),
    /// No press from the moving pass: no key until the body is at rest.
    Stopping,
    /// [take-off rest] At rest off a take-off rest ([`CastLink::rest_at`]): `keys` held up to the motor's tick `until`, then
    /// no key to the next rest ([`Self::Stopping`]), which is asked or tapped again.
    Placing { keys: u32, until: u32 },
    /// [take-off rest] At rest off the take-off rest: a tap's length forecast, one a poll ([`Sizing`]).
    Sizing(Sizing),
    /// At rest: its steps flown ([`Ask::Rest`]), no key meanwhile.
    Asking(Plan),
    /// [S108] At "rest" on a floor the client's walker slides the body along with no key and no speed (the level_05 gap at
    /// (11.6, 7.2, 29.9): 0.0037 m a step, the exe's own tick on the game's objects as the stand-in): the body never holds still
    /// for the ask's flights, so it is asked from the end of a hold of no key, chained ([`Creep`]).
    Creeping(Creep),
}

/// [press forecast, S108] The ask of a rest that creeps: the hold chained, then the walk-up from its end asked while the body
/// holds along it, and the walk-up started on the hold's last tick, where the plan's chain starts.
#[derive(Clone, Debug)]
enum Creep {
    /// The hold to chain (the next forecast the poll gives).
    Seen,
    /// The hold chained; the walk-up from its end to chain.
    Held(Hold),
    /// The walk-up from the hold's end asked: its steps flown while the body holds.
    Asking(Hold, Plan),
}

/// [press forecast, S108] A hold of no key chained from the motor's tick `lock`: the body tick by tick ([`PressFlyer::chain`]).
#[derive(Clone, Debug)]
struct Hold {
    lock: u32,
    path: Vec<Estimate>,
}

impl Hold {
    /// Whether the body as reckoned on the motor's tick `now` is where the hold has it ([`same_body`]); none past its end.
    fn follows(&self, body: &Estimate, now: u32) -> bool {
        now.checked_sub(self.lock).and_then(|k| self.path.get(k as usize)).is_some_and(|expected| same_body(body, expected))
    }

    /// The motor's tick of the hold's last body: the walk-up's tick 0.
    fn end_tick(&self) -> u32 {
        self.lock + self.path.len() as u32 - 1
    }

    fn end(&self) -> &Estimate {
        self.path.last().expect("a chain has its first body")
    }
}

/// [press forecast, S108] The ticks a creeping rest's hold lasts: one forecast for the walk-up's chain and one for each of its
/// steps ([`super::press_plan::REST_STEPS_MAX`] + 1, flown in order), with as many ticks again for polls whose forecast another
/// bot takes: 14 ticks, 0.7 s, within the try's [`PLAN_DEADLINE_S`].
const CREEP_HOLD_TICKS: u32 = 2 * (super::press_plan::REST_STEPS_MAX + 2);

/// [take-off rest] Where a rest is asked from against its link's take-off rest ([`CastLink::rest_place`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RestPlace {
    /// The link has none, or the try's first rest: asked where the body came to rest, as before.
    Unplaced,
    /// Within [`TAKEOFF_REST_WINDOW_M`] of it along the line and [`TAKEOFF_SIDE_M`] of the line.
    OnTakeOff,
    /// Off it: no tap brought it nearer, or the try's taps are spent.
    Off,
}

/// [take-off rest] What a rest needs before its ask ([`takeoff_need`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum TakeOffNeed {
    /// Asked here.
    Ask(RestPlace),
    /// Moved by a tap of `keys` (one move key) toward the take-off rest `at`, its length sized first ([`Sizing`]).
    Move { keys: u32, at: f32 },
}

/// [take-off rest] The rest at `feet` against the take-off rest `at` (m before the take-off; none: the link has no more): asked
/// where it is when it is on it, when there is none, or after [`TAKEOFF_TAPS_MAX`] taps; else moved by a tap: a side key onto
/// the line first (the walk-up is flown along it), then forward or back along it.
fn takeoff_need(link: &CastLink, feet: Vec3, taps: u32, at: Option<f32>) -> TakeOffNeed {
    let Some(at) = at else {
        return TakeOffNeed::Ask(RestPlace::Unplaced);
    };
    match link.rest_place(feet, Some(at)) {
        RestPlace::OnTakeOff => return TakeOffNeed::Ask(RestPlace::OnTakeOff),
        _ if taps >= TAKEOFF_TAPS_MAX => return TakeOffNeed::Ask(RestPlace::Off),
        _ => {}
    }
    let side = link.side_of(feet);
    let keys = if side.abs() > TAKEOFF_SIDE_M {
        if side > 0.0 { key::RIGHT } else { key::LEFT }
    } else if link.before(feet) > at {
        key::FORWARD
    } else {
        key::BACK
    };
    TakeOffNeed::Move { keys, at }
}

/// [take-off rest] A tap's length sized by the reckoning's own forecast ([`PressFlyer::tap`]: `keys` held `held` ticks from the
/// rest, then let go to its next rest), one length a poll from 1 tick up: the client's walker carries the body on after the key
/// goes farther than [`let_go_travel_m`] says (the rev-75 Vector Laboratory climb on the port: a 5-tick tap the formula put
/// 0.48 m on went 0.87 m), so the length is the forecast's. `best`: the length so far whose rest is nearest the take-off rest.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sizing {
    keys: u32,
    /// The take-off rest it sizes for, m before the take-off.
    at: f32,
    held: u32,
    best: Option<(u32, Vec3)>,
}

/// [take-off rest] What a length's forecast rest says ([`Sizing::step`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum SizeStep {
    /// A longer tap to forecast next.
    Longer(Sizing),
    /// The tap: held this many ticks, its forecast rest `to`.
    Tap { held: u32, to: Vec3 },
    /// No length brings the rest nearer: the nearest forecast, `held` ticks and its rest.
    None { held: u32, to: Vec3 },
}

impl Sizing {
    fn new(keys: u32, at: f32) -> Self {
        Self { keys, at, held: 1, best: None }
    }

    /// The rest `rest` of this length, from the rest `feet`: a longer length is forecast while the rests come nearer and none has
    /// passed the take-off rest (a longer tap goes farther), up to [`TAKEOFF_TAP_TICKS_MAX`]; then the nearest, if nearer than
    /// `feet`.
    fn step(self, link: &CastLink, feet: Vec3, rest: Vec3) -> SizeStep {
        let off = |p: Vec3| link.takeoff_off(self.keys, p, self.at);
        let worse = self.best.is_some_and(|(_, best)| off(rest).abs() > off(best).abs());
        let best = match self.best {
            Some(best) if worse => best,
            _ => (self.held, rest),
        };
        let passed = off(rest) == 0.0 || off(rest).signum() != off(feet).signum();
        if !passed && !worse && self.held < TAKEOFF_TAP_TICKS_MAX {
            return SizeStep::Longer(Self { held: self.held + 1, best: Some(best), ..self });
        }
        if off(best.1).abs() < off(feet).abs() { SizeStep::Tap { held: best.0, to: best.1 } } else { SizeStep::None { held: best.0, to: best.1 } }
    }
}

/// [take-off rest] A try's first rest, asked where the body came to it: counted as on the take-off rest when it is on the first.
fn first_ask(link: &CastLink, feet: Vec3) -> TakeOffNeed {
    TakeOffNeed::Ask(match link.rest_place(feet, link.rest_at(1)) {
        RestPlace::OnTakeOff => RestPlace::OnTakeOff,
        RestPlace::Off | RestPlace::Unplaced => RestPlace::Unplaced,
    })
}

/// [take-off rest] A move key's name for the nav line.
fn key_name(keys: u32) -> &'static str {
    match keys {
        key::FORWARD => "forward",
        key::BACK => "back",
        key::LEFT => "left",
        key::RIGHT => "right",
        _ => "keys",
    }
}

/// [press forecast, S108] Whether the body left `expected` (the ask's first body) by creeping: no key held, no speed and the same
/// yaw on both, on the ground; only the feet moved.
fn creeps(now: &Estimate, expected: &Estimate) -> bool {
    let still = |body: &Estimate| {
        body.velocity[0].hypot(body.velocity[1]) <= super::press_plan::SAME_VELOCITY_MS && body.keys == 0 && !body.in_jump()
    };
    still(now) && still(expected) && wrap(now.yaw - expected.yaw).abs() <= super::press_plan::SAME_YAW_RAD
}

/// [press forecast] The forecast press of one link: its try, since when the body is at it, its state, and the rests asked.
#[derive(Clone, Debug)]
struct PressCast {
    take_off: Vec3,
    landing: Vec3,
    /// The try it is at ([`JumpTry::tries`]); a new try starts it again.
    tries: u32,
    /// The motor's tick the body last reached the lock in this try, or was last pushed off the plan's chain
    /// ([`PLAN_DEADLINE_S`]); none while it is out of the lock.
    since: Option<u32>,
    state: CastState,
    /// The moving pass's last reason for no press, for the line of the try spent after it.
    why: Option<CastWhy>,
    /// The rests asked at this link (a rest asked is not asked again: [`CastWhy::RestAgain`]).
    rests: Vec<Vec3>,
    /// [take-off rest] This try's taps toward the take-off rest ([`TAKEOFF_TAPS_MAX`]).
    taps: u32,
    /// [take-off rest] This try's rests asked: the first where the body came to rest, a later one on the take-off rest.
    asks: u32,
    /// This try's plans so far, for its nav line ([`Self::note`]).
    notes: String,
}

impl PressCast {
    /// The longest a try's notes grow, chars; past it the rest is cut ([`Self::note`]).
    const NOTES_MAX: usize = 900;

    /// A plan's word for this try's line.
    fn note(&mut self, text: &str) {
        if self.notes.len() >= Self::NOTES_MAX {
            if !self.notes.ends_with(" ...") {
                self.notes.push_str(" ...");
            }
            return;
        }
        if !self.notes.is_empty() {
            self.notes.push_str("; ");
        }
        self.notes.push_str(text);
    }
}

/// [press forecast] A forecast press made, followed for its nav line until [`CAST_WATCH_S`] after it ([`Motor::cast_watch_tick`]).
#[derive(Clone, Debug)]
struct CastWatch {
    /// The motor's tick of the press.
    at: u32,
    take_off: Vec3,
    landing: Vec3,
    /// Where the forecast had the body rest.
    forecast: Option<Vec3>,
    /// A press from rest: its rest's lead (m before the take-off), learned for the link once the press gets up.
    rest_lead: Option<f32>,
    /// The walk cap the link is learned at.
    cap: f32,
    /// The press's part of the line.
    text: String,
    /// In its flight, or held for a world after the reckoning brought the body down off the landing.
    phase: WatchPhase,
}

/// [press forecast] Where a forecast press's watch is ([`Motor::cast_watch_tick`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum WatchPhase {
    /// From the press until the reckoned body is down on the ground.
    Flying,
    /// The reckoned body came down off the landing (not [`is_up`]) at `at` (ms, the reckoning's time; `tick` the motor's) at
    /// `feet`: the forecast flew this press to the landing and the reckoning disagrees, and only a world shows which is right
    /// (the suite's S235/2: the walk-in press landed at the forecast's rest, the reckoned flight, started 0.1 m off it, stopped at
    /// the top's face and fell; the landing brake then pushed the landed body back off). Held until a world at or after `at`
    /// ([`Pose::seen_at`]), at most [`HOLD_MOST_S`].
    Held { at: u32, tick: u32, feet: Vec3 },
}

/// What the watch makes of a walk tick ([`Motor::press_flight`], [`Motor::press_hold`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WatchNow {
    /// No forecast press in its flight or held.
    #[default]
    Off,
    /// In its flight.
    Flight,
    /// Held for a world ([`WatchPhase::Held`]).
    Hold,
}

/// [press forecast] The longest a forecast press's body is held for a world ([`WatchPhase::Held`]), s: two of the PvB server's world
/// periods while bots play (`v026g::DEFAULT_PVB_WORLD_MS`), so a world missed or late does not hold it longer.
const HOLD_MOST_S: f32 = 2.0 * crate::v026g::DEFAULT_PVB_WORLD_MS as f32 / 1000.0;

/// [press forecast] A press is judged by its landing: up on the link's landing on the ground ([`is_up`]), or not up this long after
/// it, s: past the flight's landing step (19 steps at most) and the stay steps (7) the forecast played (1.3 s), and a world's fix
/// after them (the reckoned body is the motor's only view of the body: the map 91 test's worlds come every 1 s, 0.3 s late).
const CAST_WATCH_S: f32 = 2.5;
/// [press forecast] A learned rest's lead within this of a rest that did not get up is dropped, m.
const SAME_LEAD_M: f32 = 0.1;
/// [press forecast] A body farther than this from the forecast's rest, flat, m, is counted ([`press_casts::Slot::OffForecast`]).
const CAST_OFF_M: f32 = 0.1;

/// [press forecast] A forecast press's link as this tick sees it ([`Motor::cast_tick`]).
#[derive(Clone, Copy, Debug)]
struct CastLink {
    take_off: Vec3,
    landing: Vec3,
    /// The press's line: its origin (the stored side window's middle) and way.
    line_from: Vec3,
    way: [f32; 2],
    /// The press zone, m before the take-off along the line: (near, far).
    zone: (f32, f32),
    /// The lock is from this far before the take-off on ([`LOCK_TICKS`] at the cap before the zone).
    lock_from: f32,
    /// The walk cap, m/s.
    cap: f32,
    /// [sprint pass] The walk-in's keys ([`CastLink::pass`]).
    gait: CastGait,
    /// [sprint pass] The walk-in's speed, m/s: the walk cap, or the sprint at it.
    pace: f32,
    /// On the line's band ([`LINED_SIDE_M`]) and not under the take-off's floor.
    on_line: bool,
    /// How far the feet are off the press's line to either side, m.
    side: f32,
    /// The feet within [`FLOWN_RUN_UP_HEIGHT_M`] of the take-off's height.
    level: bool,
    /// The last press still in the air ([`CARRY_S`]).
    in_the_air: bool,
    /// The client's jump would go now: legs, the bar, not carrying a jump, the last press landed.
    may_press: bool,
    /// What the keys do after the landing step: let go where the landing is held ([`Ahead::let_go`]).
    after: super::body::AfterLanding,
    /// [take-off rest] The link's stored press from rest, its rest and walk-up ([`StoredRest`]): a try's rest that found no press
    /// is brought onto that rest and asked for that press alone ([`Self::rest_at`]); none for a link whose stored press is not
    /// made from rest (flown at the walk cap, a sprint, a ledge).
    takeoff: Option<StoredRest>,
}

/// [take-off rest] A link's stored press from rest ([`CastLink::takeoff`]): the builder's slow press (`jump::Kind::Slow(steps)`,
/// [`WalkPress::Slow`]): the body at rest `lead` m before the take-off along the press's line (the press's own lead plus its
/// walk-up's length, `blend_steps_m`), forward held `steps` ticks, pressed on the next, let go at the landing. Only that press is
/// made from that rest, and only when the forecast lands it with its neighbours ([`super::press_plan::Plan::stored`]). The
/// 96-match bench of 2026-11-29: a take-off rest asked for any press (a second rest, a learned one, one for presses flown at the
/// cap, a standing press without a run) pressed where the forecast had refused, and the route jumps failed 99 -> 148.
#[derive(Clone, Copy, Debug, PartialEq)]
struct StoredRest {
    lead: f32,
    steps: u32,
}

impl CastLink {
    /// How far `p` is before the take-off along the line, m.
    fn before(&self, p: Vec3) -> f32 {
        -((p.x - self.line_from.x) * self.way[0] + (p.z - self.line_from.z) * self.way[1])
    }

    /// The press of a candidate of a plan walked with `gait`: its keys, pressed on its tick.
    fn press(&self, gait: CastGait) -> super::body::PressPlan {
        super::body::PressPlan { walk: gait.keys(), press_in: 0, take_off: self.take_off, landing: self.landing, after: self.after }
    }

    /// [sprint pass] The walk-in's gait, its press zone and its pace for a link rising `rise` m: a sprint where the rise is over the
    /// client's standing jump ([`STANDING_JUMP_M`], 0.998, PROVEN) and the body may sprint (`may_sprint`: the client's sprint, its
    /// run-up clear) and no sprint walk-in found a run here this match (`learned`). A sprint is pressed anywhere in the builder's
    /// sprint press range ([`SPRINT_PASS_ZONE`]); a walk in `walk_zone`.
    fn pass(rise: f32, may_sprint: bool, learned: LinkLearned, walk_zone: (f32, f32), cap: f32) -> (CastGait, (f32, f32), f32) {
        if rise > STANDING_JUMP_M && may_sprint && learned.sprint_in != WalkIn::NoRun {
            (CastGait::Sprint, SPRINT_PASS_ZONE, mapdata::controller::jump::Flight { cap, dy: 0.0 }.sprint_ms())
        } else {
            (CastGait::Walk, walk_zone, cap)
        }
    }

    /// [take-off rest] The rest the try's ask after its `asks`-th is brought to: the stored press's after the first ask; none
    /// past it (a refusal there spends the try), nor for a link with none.
    fn rest_at(&self, asks: u32) -> Option<f32> {
        match (self.takeoff, asks) {
            (Some(stored), 1) => Some(stored.lead),
            _ => None,
        }
    }

    /// [take-off rest] A rest plan of a try's ask after its `asks`-th: from the second on (the one on the stored press's rest), the
    /// stored press alone ([`Plan::stored`]); the first as it was.
    /// [Slow(5)] The ticks a rest's ask chains: [`super::press_plan::REST_STEPS_MAX`], and one more for a stored walk-up of that many
    /// steps (its late neighbour, [`super::press_plan::STORED_EXTRA_STEPS`]).
    fn rest_ticks(&self, asks: u32) -> u32 {
        let stored = self.takeoff.filter(|_| asks >= 1).map(|stored| stored.steps);
        super::press_plan::REST_STEPS_MAX
            + if stored == Some(super::press_plan::REST_STEPS_MAX) { super::press_plan::STORED_EXTRA_STEPS } else { 0 }
    }

    fn stored_plan(&self, plan: Plan, asks: u32) -> Plan {
        match self.takeoff.filter(|_| asks >= 1) {
            Some(stored) => plan.stored(stored.steps),
            None => plan,
        }
    }

    /// [take-off rest] Where the feet `p` are against the take-off rest `at` ([`Self::rest_at`]).
    fn rest_place(&self, p: Vec3, at: Option<f32>) -> RestPlace {
        match at {
            None => RestPlace::Unplaced,
            Some(at) if (self.before(p) - at).abs() <= TAKEOFF_REST_WINDOW_M && self.side_of(p).abs() <= TAKEOFF_SIDE_M => {
                RestPlace::OnTakeOff
            }
            Some(_) => RestPlace::Off,
        }
    }

    /// [take-off rest] How far `p` is off the take-off rest on the axis a tap of `keys` moves it on, signed: to the left of the
    /// line for a side key, before the rest along it for forward or back.
    fn takeoff_off(&self, keys: u32, p: Vec3, at: f32) -> f32 {
        if keys & (key::LEFT | key::RIGHT) != 0 { self.side_of(p) } else { self.before(p) - at }
    }

    /// [take-off rest] How far `p` is to the left of the press's line (facing its way), m; negative to the right.
    fn side_of(&self, p: Vec3) -> f32 {
        let left = super::kin::to_world([0.0, 1.0], yaw_of(self.way));
        (p.x - self.line_from.x) * left[0] + (p.z - self.line_from.z) * left[1]
    }

    /// The ticks a moving chain from `before` m out plays: to the zone's near end at the pass's pace, and the 6-step blend's more for
    /// a body still speeding up, at most [`CHAIN_TICKS_MAX`].
    fn chain_ticks(&self, before: f32) -> u32 {
        let ticks = ((before - self.zone.0).max(0.0) / (self.pace * TICK_S).max(1e-3)).ceil() as u32;
        (ticks + LOCK_TICKS).min(CHAIN_TICKS_MAX)
    }
}

/// [press forecast] The ticks of travel at the pass's pace before the press zone at which the body locks on the line (design §3.2).
const LOCK_TICKS: u32 = 6;
/// [press forecast, sprint pass] A sprint walk-in's press zone, m before the take-off: the builder's sprint presses, from the take-off
/// to [`mapdata::grid::gap::SPRINT_PRESS_MAX_M`] before it (`grid::gap`'s sprint press sweep: the client's sprint jump runs its
/// prepare on the ground after the press, so its presses lie up to 3 m out).
const SPRINT_PASS_ZONE: (f32, f32) = (0.0, mapdata::grid::gap::SPRINT_PRESS_MAX_M);
/// [press forecast] A forecast press's run-up point, m before the take-off, for its lock `lock_from`: [`CAST_RUN_UP_M`] behind it,
/// within the line-up's reach.
fn cast_run_up_m(lock_from: f32) -> f32 {
    (lock_from + CAST_RUN_UP_M).min(SPRINT_LINE_UP_FROM_M - AT_RUN_UP_M - LINED_BEHIND_M)
}

/// [press forecast] The zone's far end is the stored lead's far end + the cap x this (the four ground steps before the jump's
/// take-off step, exe §4) + [`ZONE_FAR_EXTRA_M`]; its near end the lead's near end - [`ZONE_NEAR_SLACK_M`]. A search bound: a
/// landing press outside it is only missed.
const ZONE_LAG_S: f32 = 0.2;
const ZONE_FAR_EXTRA_M: f32 = 0.3;
const ZONE_NEAR_SLACK_M: f32 = 0.2;
/// [press forecast] The run-up of a forecast press: this far behind the lock, so a body from rest there is at the cap by it (the
/// 6-step blend at the walk cap, `let_go_travel_m(3.5)` 0.61 m).
const CAST_RUN_UP_M: f32 = 0.65;
/// [press forecast] Facing the line's way within this, rad, the body locks and turns no more (the plan's chain has no turn).
const LOCK_YAW_RAD: f32 = 0.01;
/// [press forecast] Within this of the press's line to either side, m, the body locks; farther off it the walk steers onto it.
const LOCK_SIDE_M: f32 = 0.03;
/// [press forecast] The walk onto the press's line aims this far ahead along it, m (a 0.2 m offset closes in about 0.3 s at the cap).
const LINE_CONVERGE_M: f32 = 1.0;
/// [press forecast] A body off the line before the lock aims at least this many times its distance off it ahead along it (the
/// pursuit's look-ahead): it meets the line at under 27 degrees (atan 1/2), so its turn at the cap is made before it crosses.
const CAST_PURSUIT_SIDES: f32 = 2.0;
/// [press forecast] The most ticks a moving plan's chain plays.
const CHAIN_TICKS_MAX: u32 = 24;
/// [press forecast] A plan not pressed this long after the body first reached the lock spends the try, s (design §3.4 step 5).
const PLAN_DEADLINE_S: f32 = 2.0;
/// [press forecast] A rest within this of one asked, m, is that rest again.
const SAME_REST_M: f32 = 0.05;
/// [take-off rest] A rest within this of the stored press's rest along the line, m, is on it. The rev-75 local test of
/// 2026-11-28 (rig_real_v3 on the game's own collision capture, exe = port on 74 of 75 presses): the standing presses that land
/// lie within 0-0.2 m before the take-off.
const TAKEOFF_REST_WINDOW_M: f32 = 0.1;
/// [take-off rest] … and within this of the line to a side, m (the exe's presses are flown on the line; the rev-75 rest 0.46 m
/// beside Vector Laboratory's 1.12 m ledge flew `SLLSLL`).
const TAKEOFF_SIDE_M: f32 = 0.1;
/// [take-off rest] The most taps a try makes to bring its rest there; then it is asked where it is.
const TAKEOFF_TAPS_MAX: u32 = 4;
/// [take-off rest] The most ticks a tap holds its key: the longest length [`Sizing`] forecasts.
const TAKEOFF_TAP_TICKS_MAX: u32 = 6;

/// [spot suite] TEST ONLY: what held a route jump's press at the last tick [`Motor::jump_key`] did not press (the first of its
/// tests that refused, in its order), for the suite's notes ([`Motor::bench_link_text`]). Decides nothing.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum PressHeld {
    /// The body cannot jump now ([`Pose::no_jump`]).
    NoJump,
    /// A route jump is carried through its clip ([`Motor::carrying`]).
    Carrying,
    /// The sprint lift: no press.
    Lift,
    /// Under the take-off out of reach of any jump: given up ([`Feel::press_in_reach`]).
    GaveUpUnder,
    /// A sprint gap link not at the client's sprint: no press (a back-off at its press point).
    SprintGapNotSprinted,
    /// A sprint approach still running up before the take-off.
    SprintRunUp,
    /// Not due: the first term of the press's test that was false.
    NotDue(DueTerm),
    /// Not pressed as the grid flew it ([`flown_press_off`]): a back-off.
    FlownOff(FlownOff),
    /// A sprint-band face short of the speed: backed off or held.
    Band,
    /// The landing out of reach of this press from where the feet are: the walk goes on.
    OutOfReach,
    /// [A347a] Later than its window's latest press: a back-off.
    LatePress,
    /// [A364 P6] A walk that would not carry the jump: a back-off.
    WalkReach,
}

/// [due hold] A flown gap or rim press ([`Leap::Gap`], [`Leap::SprintGap`]) due by its lead ([`press_due`]) and held by another
/// term of the due test, for the log only (v54's UP_THEN_DOWN presses: four walking presses flown with a 0.6-1.2 m lead were
/// pressed at the take-off, 2.2-3.8 m/s, and came down short; the trace did not say what held them): the take-off, the lead,
/// how far before the take-off the press was first held so, the ticks each term held it (not lined, not going, not walking,
/// not facing its way, resting), from which motor tick.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DueHeld {
    take_off: Vec3,
    lead: f32,
    first_before: f32,
    since: u32,
    ticks: [u32; DUE_GATES.len()],
}

/// [due hold] The due test's terms other than the lead, in the order the test reads them ([`DueHeld::ticks`]).
const DUE_GATES: [&str; 5] = ["not lined", "not going", "not walking", "not facing", "resting"];

impl DueHeld {
    /// The log line of the press that ends the hold: pressed `before` m before the take-off at `speed` m/s, motor tick `now`.
    fn line(&self, before: f32, speed: f32, now: u32) -> String {
        let gates: Vec<String> = DUE_GATES.iter().zip(self.ticks).filter(|&(_, n)| n > 0).map(|(g, n)| format!("{g} {n}")).collect();
        format!(
            "nav: gap press due at its lead {:.2} m held {} ticks ({}) from {:.2} m before its take-off {}; pressed at {:.2} m, {:.2} m/s",
            self.lead,
            now.saturating_sub(self.since),
            gates.join(", "),
            self.first_before,
            super::nav_log::at(self.take_off),
            before,
            speed
        )
    }
}

/// [spot suite] TEST ONLY: the term of [`Motor::jump_key`]'s due test that held the press ([`PressHeld::NotDue`]).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DueTerm {
    NotLined,
    NotGoing,
    NotWalking,
    Facing,
    NotNear,
    Resting,
}

/// [A386] Where a slow press's walk-up is (A385-FORMAT §1 `Kind::Slow`: the body comes to rest at the run-up point, then walks
/// `steps` steps and presses on the last).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WalkUp {
    /// Coming to the run-up point, or standing there until the body is at rest ([`STILL_MS`]).
    #[default]
    ToRest,
    /// At rest there once: walking up to the press.
    Walking,
}

/// The sprint lift up a face ([`Feel::fight_lift`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LiftTry {
    /// Not lifting: a jump is pressed as it always was.
    #[default]
    Open,
    /// Run into the face at a sprint with no press; `at_face` is the motor's tick it first stood at the face.
    Lifting { at_face: Option<u32> },
    /// The lift did not get up in [`LIFT_WAIT_S`]: the jump is pressed.
    GaveUp,
}

/// What a lining up is for ([`Motor::lining`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Lining {
    /// No jump of the route ahead.
    #[default]
    No,
    /// A walking jump: no crouch, no sprint.
    Walk,
    /// A sprint jump (a sprint ledge or a sprint gap link) under [`Feel::band_jump_gate`]: it is run up to at a sprint.
    Sprint,
}

/// [A416, human-steering part D] How a walk's sprint judges the way faced ([`Motor::sprint_gate`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum SprintFacing {
    /// The view turned to the way (the plain walk): `still` radians off it, faced within [`Feel::sprint_facing`] for
    /// [`Feel::sprint_after_s`], let go past twice that.
    View { still: f32 },
    /// The keys relative to a view held elsewhere (the aimed walk): `forward` when the key set is W, W+A or W+D, the client's own
    /// sprint predicate (`sprint_predicate` 0x2FBC90: SPRINT and FORWARD, none of BACK, FIRE, CROUCH; side keys allowed; no angle
    /// test; human-steering `exe-movement-rules.md`). No facing wait: the client has none.
    Keys { forward: bool },
}

impl SprintFacing {
    fn faced(self, feel: &Feel) -> bool {
        match self {
            SprintFacing::View { still } => still < feel.sprint_facing,
            SprintFacing::Keys { forward } => forward,
        }
    }

    fn off(self, feel: &Feel) -> bool {
        match self {
            SprintFacing::View { still } => still > 2.0 * feel.sprint_facing,
            SprintFacing::Keys { forward } => !forward,
        }
    }

    /// The angle the turn rule ([`Motor::sprint_by_the_turns`]) reads: the view's, or none off a forward key set.
    fn still(self) -> f32 {
        match self {
            SprintFacing::View { still } => still,
            SprintFacing::Keys { forward: true } => 0.0,
            SprintFacing::Keys { forward: false } => PI,
        }
    }
}

/// Whether a key set is one the client sprints on: FORWARD, alone or with one side key, no BACK ([`SprintFacing::Keys`]).
fn forward_set(keys: u32) -> bool {
    keys & key::FORWARD != 0 && keys & key::BACK == 0
}

/// Where a sprint-band ledge jump stands as to the speed the client asks of it ([`Feel::band_jump_gate`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum BandTry {
    /// Walked up to; no arrival short of the speed yet.
    #[default]
    Approaching,
    /// Backed off from `refused` arrivals short of the speed (or blocked), the last at the motor's tick `at`.
    BackedOff { refused: u32, at: u32 },
    /// Held off the face since the motor's tick `since`, by a block that passes (aiming, a reload, a stagger, the
    /// weapon busy): no try is spent for it until [`BAND_HOLD_S`] is up; `refused` arrivals were backed off from before.
    Held { since: u32, refused: u32 },
}

impl BandTry {
    fn refused(self) -> u32 {
        match self {
            Self::Approaching => 0,
            Self::BackedOff { refused, .. } | Self::Held { refused, .. } => refused,
        }
    }

    /// The tick of the last arrival backed off from or held off at its start.
    fn last(self) -> Option<u32> {
        match self {
            Self::Approaching => None,
            Self::BackedOff { at, .. } => Some(at),
            Self::Held { since, .. } => Some(since),
        }
    }
}

/// A sprint-band press followed for [`BAND_UP_S`]: the tick, the landing it is for and the take-off.
#[derive(Clone, Copy, Debug)]
struct BandWatch {
    at: u32,
    landing: Vec3,
    /// The feet and the take-off at the press, the speed and the sprint key then (the trace of #673).
    #[cfg(test)]
    from: Vec3,
    #[cfg(test)]
    take_off: Vec3,
    #[cfg(test)]
    speed: f32,
    #[cfg(test)]
    sprint: bool,
}

/// A sprint-band jump given up: its take-off and the tick.
#[derive(Clone, Copy, Debug)]
struct GaveUp {
    take_off: Vec3,
    at: u32,
}

/// A press of a route jump, for the trace: the jump's take-off and landing,
/// which try, how far before the take-off along the jump's way the feet
/// were (negative past it), and how far from the way the heading was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoutePress {
    pub take_off: Vec3,
    pub landing: Vec3,
    pub tries: u32,
    pub before: f32,
    pub facing: f32,
    /// [owner-5] A sprint gap or rim link pressed without sprint: the gate that held the sprint (the log's line).
    pub sprint_gate: Option<SprintGate>,
    /// [A386 R83/R94] The press's aim off the link's line ([`PressAim`]; the log's line says it when not straight).
    pub aim: PressAim,
    /// [jump start] The way the press was lined up and pressed along (map x/z, unit): the flight's heading, the link's press way
    /// turned by its aim ([`aimed_line`]); the take-off to landing line only for a straight press along its own line. The jump's
    /// carry holds the view on it (`jump_carry`).
    pub way: [f32; 2],
    /// [F3] The body at the press, against the window the grid flew (the log's line of a jump that missed).
    pub state: PressState,
}

/// [F3] The body at a route press, as the entry gate measures it ([`flown_press_off`], [`lead_off`]), and the window the grid
/// stored for the link's press ([`path::Leap::window`]): decides nothing, the log's line of a jump that missed its landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressState {
    /// Where the jump's first step starts, m before the take-off (the key acts a step later: [`press_due`]).
    pub lead_m: f32,
    /// The lead the grid flew the press from, m (none for a ledge).
    pub flown_lead_m: Option<f32>,
    /// The feet off the jump's line, m.
    pub side_m: f32,
    /// The view off the jump's way, rad.
    pub turn_rad: f32,
    /// The feet over the take-off's height, m.
    pub above_m: f32,
    /// The speed along the jump's way, m/s.
    pub along_ms: f32,
    /// The stored window, if the link has one.
    pub window: Option<mapdata::grid::gap::TakeoffWindow>,
}

impl PressState {
    /// The state as the log writes it.
    pub fn text(&self) -> String {
        let flown = self.flown_lead_m.map_or_else(|| "none".to_string(), |l| format!("{l:.2}"));
        let window = match self.window {
            Some(w) => format!(
                "window lead {:.2}..{:.2} m, side -{:.2}..+{:.2} m, turn -{:.3}..+{:.3} rad, {:?}{}",
                w.lead_m.0,
                w.lead_m.1,
                w.side_m.0,
                w.side_m.1,
                w.turn_rad.1,
                w.turn_rad.0,
                w.speed,
                if w.fastest_kit { ", fastest kit lands" } else { "" }
            ),
            None => "no window".to_string(),
        };
        format!(
            "pressed at lead {:.2} m (flown {flown}), side {:.2} m, turn {:.3} rad, {:+.2} m over the take-off, {:.2} m/s along; {window}",
            self.lead_m, self.side_m, self.turn_rad, self.above_m, self.along_ms
        )
    }
}

/// [owner-5] Why a sprint link's press went without sprint, the first gate that held it (`Motor::jump_key`'s `sprinted`):
/// the client's own refusal (`SprintBlock`), the sprint not on, the speed under [`SPRINT_PRESS_SPEED_MS`], or, at a band
/// face, the run not along the jump's way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SprintGate {
    Block(SprintBlock),
    NotSprinting,
    Slow { speed: f32 },
    NotAligned,
}

impl SprintGate {
    /// The gate as the log writes it.
    pub fn text(self) -> String {
        match self {
            Self::Block(block) => format!("sprint blocked ({block:?})"),
            Self::NotSprinting => "sprint not on".to_string(),
            Self::Slow { speed } => format!("speed {speed:.2} m/s under {SPRINT_PRESS_SPEED_MS:.2}"),
            Self::NotAligned => "run not along the jump's way".to_string(),
        }
    }
}

/// What the jump ahead asks of this tick's walk ([`Motor::jump_ahead`]).
#[derive(Clone, Copy, Debug)]
struct Ahead {
    /// The point to walk toward.
    aim: Vec3,
    /// On the jump's line (or in the jump): walk only facing its way, and
    /// press near the take-off.
    lined: bool,
    /// The jump's way, unit (map x/z).
    way: [f32; 2],
    /// How far before the take-off along the way the feet are.
    before: f32,
    /// How far the feet are off the jump's line (the take-off's line along the way) to either side, metres.
    side: f32,
    /// Not moving against the jump's way (since the last tick: standing,
    /// or within [`GOING_TURN`] of it).
    going: bool,
    /// Given up on, or refused ([`JumpEnd`]).
    end: Option<JumpEnd>,
    /// [A386] A slow press's body stands (no move key) to come to rest at its run-up point ([`WalkUp::ToRest`]).
    stand: bool,
    /// [A386] The landing is let go on ([`Stay`]): a gap or rim link whose route goes on off the landing's top.
    let_go: bool,
    /// How it is pressed.
    leap: Leap,
    /// How the face is approached.
    approach: Approach,
    /// The jump's rise, metres; over [`WALK_JUMP_TOP_M`] only the sprint jump gets up ([`Feel::band_jump_gate`]).
    rise: f32,
    /// How far the take-off is above the feet, metres (under them: below 0); a body on the take-off's floor reads about 0.
    take_off_above: f32,
    /// A walking jump up a short top is pressed this far before the take-off ([`Route::ledge_lead`]); 0 is the usual lead.
    lead_m: f32,
    /// [A347a] The latest press of a walking jump onto a short top, metres before the take-off (`Route::ledge_least`); 0 for none.
    least_m: f32,
    /// The run-up walked into the jump from, metres behind the take-off; 0: none is clear (pressed from where it stands).
    run_up: f32,
    /// From the take-off to the landing, flat, metres.
    span: f32,
    /// [press forecast] This tick's keys as the forecast press has them ([`Motor::cast_tick`]); none: pressed as before.
    cast: Option<CastKeys>,
}

impl Ahead {
    /// Whether the landing is out of reach of a press from where the feet are: the feet under the take-off and the landing
    /// above them by more than `reach`, the most the jump the press makes rises (the client's jump rises from where it is
    /// pressed, PROVEN, the jump study).
    fn out_of_reach(&self, reach: f32) -> bool {
        under_reach(self.leap, self.take_off_above, self.take_off_above + self.rise, reach)
    }

    /// The turn off the jump's way a press is made within, radians: a flown press's tested turn ([`FlownWindow::TURN_RAD`]),
    /// else [`JUMP_FACING`].
    fn press_facing(&self) -> f32 {
        if self.leap.flown() { FlownWindow::TURN_RAD } else { JUMP_FACING }
    }

    /// [map 91] Whether a body on the jump's line `still` off its way walks: within [`LINE_UP_GO`]; a press from a stand (a slow
    /// gap press with no walk-up steps, `WalkPress::Slow(0)`) only within its press's own facing ([`Self::press_facing`]), so
    /// the walk starts on the tick of the press: the body at rest, the jump with forward held, as the grid flew it (the
    /// exe's stand presses). A walk started within [`LINE_UP_GO`] carried the body out of the press's window while it still
    /// turned (Mamayev Kurgan's rise: at rest 0.31 m before the take-off, facing within the press's turn at 0.23 m and 1.1 m/s,
    /// off the stored leads, backed off).
    fn walks_lined(&self, still: f32) -> bool {
        if matches!(self.leap, Leap::Gap(GapPress { walk: WalkPress::Slow(0), .. })) {
            still <= self.press_facing()
        } else {
            still < LINE_UP_GO
        }
    }

    /// [map 91] Whether the body is at the press's point for the press wait ([`PRESS_WAIT_S`]): a gap press's body not past its
    /// press point by more than [`FlownWindow::LEAD_M`] and within [`LINED_SIDE_M`] of the line; a ledge's anywhere its `near`
    /// holds. A body past a gap's take-off on the landing's side (the route coming in from there) is not at it: its wait's
    /// clock ran out while it walked round to the rest point (Mamayev Kurgan's rise, the wait started 2 m past the take-off).
    fn at_press_point(&self) -> bool {
        match self.leap {
            Leap::Gap(GapPress { lead, .. }) | Leap::SprintGap(SprintPress { lead, .. }) => {
                self.before >= lead.metres() - FlownWindow::LEAD_M && self.side <= LINED_SIDE_M
            }
            Leap::Ledge | Leap::SprintLedge => true,
        }
    }
}

/// Whether a ledge jump pressed from feet `take_off_above` under its take-off and `landing_above` under its landing cannot get
/// up: the feet under the take-off and the landing higher above them than `reach`, the most the press's jump rises.
fn under_reach(leap: Leap, take_off_above: f32, landing_above: f32, reach: f32) -> bool {
    matches!(leap, Leap::Ledge | Leap::SprintLedge) && take_off_above > 0.0 && landing_above > reach
}

/// [A386] Whether this tick's input is the press of a jump flown with the body `lead` metres before the take-off, the body
/// `before` metres before it now and going `speed` m/s along the way: the key moves the body on the step after this tick's
/// (`kin::StepInput::Previous`: the step from input N's tick moves with input N-1's keys, PROVEN), so the jump's step 0 starts
/// a step's travel (`speed` x [`TICK_S`]) further on, and the press is the tick whose step 0 starts nearest `lead`.
pub(super) fn press_due(before: f32, lead: f32, speed: f32) -> bool {
    let step = speed.max(0.0) * TICK_S;
    before - step <= lead + 0.5 * step
}

/// [A386] The height band of a flown press's run-up: the flyer's run-up ends with the feet within this of the press point's
/// height, which is the take-off's (`controller::jump::run_up` / `run_up_slow`'s own test, `jump::press_point`), metres.
const FLOWN_RUN_UP_HEIGHT_M: f32 = 0.35;

/// [A386 R83/R94] The line a press is lined up and pressed along, as the grid flew it: its origin and its way (flat, unit). A
/// straight press's is the link's take-off and way. An aimed one ([`PressAim`]) is pressed at the flight's press point
/// (`controller::jump::press_point`: `lead` back along the link's way and `side` to its right) and run up along the heading, the
/// way turned `turn` counter-clockwise. The origin is then the point `lead` on along the heading from the press point, so a point
/// `m` back from it along the heading is the flight's run-up at `m`, and its press is at `lead`. The flyer's neighbourhood
/// ([`FlownWindow`]) is scored around this press, so the window is measured on this line too.
fn aimed_line(take_off: Vec3, way: [f32; 2], leap: Leap) -> (Vec3, [f32; 2]) {
    let aim = leap.aim();
    let lead = match leap {
        Leap::Gap(GapPress { lead, .. }) | Leap::SprintGap(SprintPress { lead, .. }) if !aim.is_straight() => lead.metres(),
        _ => return (take_off, way),
    };
    let (side, (sin, cos)) = (aim.side_m(), aim.turn_rad().sin_cos());
    let right = [way[1], -way[0]];
    let heading = [way[0] * cos - way[1] * sin, way[0] * sin + way[1] * cos];
    let press = Vec3::new(take_off.x - way[0] * lead + right[0] * side, take_off.y, take_off.z - way[1] * lead + right[1] * side);
    (Vec3::new(press.x + heading[0] * lead, press.y, press.z + heading[1] * lead), heading)
}

/// [A386] The press offsets the grid flew a gap or rim link's press with and scored it over: its share is how many of these
/// neighbours land (`controller::jump::neighbourhood`, A385-FORMAT §2). A press off them is a flight the grid never tried.
struct FlownWindow;

impl FlownWindow {
    /// The lead earlier or later: the largest of `jump::NEIGHBOUR_LEADS_M`, metres.
    const LEAD_M: f32 = max_abs(mapdata::controller::jump::NEIGHBOUR_LEADS_M);
    /// The line moved to either side (`jump::NEIGHBOUR_SIDE_M`), metres.
    const SIDE_M: f32 = mapdata::controller::jump::NEIGHBOUR_SIDE_M;
    /// The heading turned either way about the press (`jump::NEIGHBOUR_TURN_RAD`), radians.
    const TURN_RAD: f32 = mapdata::controller::jump::NEIGHBOUR_TURN_RAD;
}

/// The largest magnitude in `values`.
const fn max_abs<const N: usize>(values: [f32; N]) -> f32 {
    let mut most = 0.0f32;
    let mut i = 0;
    while i < N {
        let v = values[i].abs();
        if v > most {
            most = v;
        }
        i += 1;
    }
    most
}

/// [A386] Why a press now is not the one the grid flew for a gap or rim link, if it is not (A385-FORMAT §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlownOff {
    /// The feet more than [`FLOWN_RUN_UP_HEIGHT_M`] off the take-off's height: no flight of the link starts there.
    Height,
    /// A slow press (`jump::Kind::Slow(k)`) at a speed along the way at or over the walk-up's step k + 1 ((k + 1) / 6 of the
    /// body's cap, `jump::run_up_slow`'s k / 6 at step k): a faster press is another jump than the one flown.
    Fast,
    /// The jump's first step starting farther than [`FlownWindow::LEAD_M`] from the flown lead (past it: arrived late).
    Lead,
    /// The feet farther than [`FlownWindow::SIDE_M`] off the jump's line.
    Side,
    /// [utd] A press at the walk cap (`jump::Kind::Walk`, [`WalkPress::Cap`]: the short jump from the walk-up's end) at a speed
    /// along the way under the walk-up's step 5 (5 / 6 of the body's cap, `jump::run_up_slow`'s k / 6 at step k): a slower
    /// press is another jump than the one flown, the slow press's counterpart of [`Self::Fast`]. v54's UP_THEN_DOWN presses
    /// replayed in the client's body (rig_real_v3 the same): four gap links flown at the cap, pressed at 2.2-2.9 m/s after the
    /// line-up held them (the due-hold probe: "not lined" in 26 of 27 such holds), came down short.
    Slow,
}

/// [A386] Whether this press of `ahead`'s link is off the flown one ([`FlownOff`]); None for a press as flown, and for a link
/// with no flown press (a ledge, an unflown gap link).
fn flown_press_off(ahead: &Ahead, pose: &Pose, along: f32) -> Option<FlownOff> {
    if !ahead.leap.flown() {
        return None;
    }
    if ahead.take_off_above.abs() > FLOWN_RUN_UP_HEIGHT_M {
        return Some(FlownOff::Height);
    }
    if ahead.side > FlownWindow::SIDE_M {
        return Some(FlownOff::Side);
    }
    // The key acts a step later ([`press_due`]): the jump's step 0 starts a step's travel on.
    let lead = match ahead.leap {
        Leap::Gap(GapPress { lead, .. }) | Leap::SprintGap(SprintPress { lead, .. }) => lead.metres(),
        Leap::Ledge | Leap::SprintLedge => 0.0,
    };
    if lead_off(ahead.before - along.max(0.0) * TICK_S, lead, ahead.leap.window()) {
        return Some(FlownOff::Lead);
    }
    match ahead.leap {
        Leap::Gap(GapPress { walk: WalkPress::Slow(k), .. }) if along >= f32::from(k + 1) / 6.0 * pose.walk_cap.ms() => Some(FlownOff::Fast),
        Leap::Gap(GapPress { walk: WalkPress::Cap, .. }) if along < 5.0 / 6.0 * pose.walk_cap.ms() => Some(FlownOff::Slow),
        _ => None,
    }
}

/// [F3, the coordinator's option (1)] Whether a jump whose first step starts `at` m before the take-off is off the leads its press
/// lands from: the stored window's span ([`mapdata::grid::gap::TakeoffWindow::lead_m`], the run of landing lead neighbours through
/// the press's own) on each side where it has width; on a side where it has none (the 0.1 m neighbour there does not land: a
/// knife edge the grid does not price yet) today's [`FlownWindow::LEAD_M`]. No window (unflown): today's either side.
fn lead_off(at: f32, lead: f32, window: Option<mapdata::grid::gap::TakeoffWindow>) -> bool {
    let (least, most) = window.map_or((lead, lead), |w| w.lead_m);
    let earlier = if most > lead + LEAD_WIDTH_EPS_M { most - lead } else { FlownWindow::LEAD_M };
    let later = if least < lead - LEAD_WIDTH_EPS_M { lead - least } else { FlownWindow::LEAD_M };
    let d = at - lead;
    d > earlier || -d > later
}

/// [loops] How far a body walking at `speed` m/s goes after every key is let go on this tick's decision, m: one step more on the
/// keys held before (the client's step ending at an input's stamp answers the input before it, `kin.rs` `StepInput::Previous`,
/// PROVEN; [`super::walk_off`]'s let-go), then the client's stop blend, 1 - k/6 of the last step over 6 steps
/// (`drop_check::released_rest`, the rig's `tapN` rows A1b was measured by): (5 + 4 + 3 + 2 + 1) / 6 of a step, which is
/// `jump::blend_steps_m(speed, 5)`. 0.61 m from the walk cap's 3.5 m/s, three times [`FlownWindow::LEAD_M`].
pub fn let_go_travel_m(speed: f32) -> f32 {
    speed * TICK_S + mapdata::controller::jump::blend_steps_m(speed, 5)
}

/// [map 91] The steps a slow press's rest is looked for at along the jump's line ([`rest_in_window`]), m: a fifth of the grid's
/// cell.
const REST_SEARCH_STEP_M: f32 = mapdata::CELL / 5.0;

/// [map 91] The farthest a slow press's rest is looked for from its run-up point along the line ([`rest_in_window`]), m: the
/// widest of the rest tests' windows ([`FlownWindow::LEAD_M`], [`LEDGE_STAND_LEAD_M`], [`AT_RUN_UP_M`]).
const REST_SEARCH_M: f32 = max_abs([FlownWindow::LEAD_M, LEDGE_STAND_LEAD_M, AT_RUN_UP_M]);

/// [map 91] Where a slow press rests when its run-up point (`at(run_up)`) has no line from the body: the point on the jump's line
/// nearest it, [`REST_SEARCH_STEP_M`] apart up to [`REST_SEARCH_M`] either way and never past the take-off, that the rest test
/// takes (`rest_near`) and the body walks to in a line (`clear`). The rest test decides, so a rest found is one the press is
/// walked up from. None when the window has no such point.
fn rest_in_window(run_up: f32, at: impl Fn(f32) -> Vec3, rest_near: &impl Fn(Vec3) -> bool, clear: &impl Fn(Vec3) -> bool) -> Option<Vec3> {
    let steps = (REST_SEARCH_M / REST_SEARCH_STEP_M).round() as i32;
    (1..=steps)
        .flat_map(|k| [-k, k])
        .map(|k| run_up + k as f32 * REST_SEARCH_STEP_M)
        .filter(|&m| m >= 0.0)
        .map(at)
        .find(|&p| rest_near(p) && clear(p))
}

/// [F3] A window side narrower than this has no width (the neighbours are 0.1 m apart; the stored leads are centimetres), m.
const LEAD_WIDTH_EPS_M: f32 = 0.005;

/// [A386] Why a flown press at the walk cap made now (a route riser's, `drive::riser_gait`) is off the window the grid flew it over
/// ([`FlownWindow`], as [`flown_press_off`] for a gap's), if it is: `before` the take-off along the way, m; `side` off the line, m;
/// `above` the take-off's height, m; `along` the speed along the way, m/s; `turn` off the way's heading, rad; `lead` the flown lead,
/// m. The key acts a step later ([`press_due`]), so the jump's first step starts a step's travel on.
#[allow(clippy::too_many_arguments)]
pub(super) fn cap_press_off(
    before: f32,
    side: f32,
    above: f32,
    along: f32,
    turn: f32,
    lead: f32,
    window: Option<mapdata::grid::gap::TakeoffWindow>,
) -> Option<CapPressOff> {
    if above.abs() > FLOWN_RUN_UP_HEIGHT_M {
        Some(CapPressOff::Height)
    } else if side > FlownWindow::SIDE_M {
        Some(CapPressOff::Side)
    } else if turn > FlownWindow::TURN_RAD {
        Some(CapPressOff::Turn)
    } else if lead_off(before - along.max(0.0) * TICK_S, lead, window) {
        Some(CapPressOff::Lead)
    } else {
        None
    }
}

/// [A386] Why a flown press at the walk cap is off its window ([`cap_press_off`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CapPressOff {
    /// The feet more than [`FLOWN_RUN_UP_HEIGHT_M`] off the take-off's height.
    Height,
    /// The feet farther than [`FlownWindow::SIDE_M`] off the line.
    Side,
    /// The heading farther than [`FlownWindow::TURN_RAD`] off the way.
    Turn,
    /// The jump's first step farther than [`FlownWindow::LEAD_M`] from the flown lead.
    Lead,
}

/// [A386] The gap and rim presses backed off from as not flown ([`flown_press_off`]): off the take-off's height, a slow press too
/// fast.
pub mod flown_presses {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

    pub(super) fn off(why: super::FlownOff) {
        COUNTS[why as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// Off the height, too fast, off the lead, off the line, too slow.
    pub fn counts() -> [u64; 5] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [A386] Why the motor leaves a route's jump.
#[derive(Clone, Copy, Debug, PartialEq)]
enum JumpEnd {
    /// Given up after [`JUMP_TRIES`] presses: the take-off ([`Walked::JumpFailed`]).
    Failed(Vec3),
    /// A sprint link the client refuses now, with no walking press: the take-off ([`Walked::JumpRefused`]).
    Refused(Vec3),
}

/// How the body approaches the face of a jump link: one of these, never a mixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Approach {
    /// A walking jump: lined up at a walk and pressed near the take-off.
    Walk,
    /// A sprint jump of a ledge (the grid's label): walked into with sprint held, pressed at speed.
    Sprint,
    /// A sprint gap link: with [`Feel::sprint_gaps`], run up at a sprint straight along the link's way from its
    /// run-up ([`mapdata::grid::gap::SPRINT_RUN_UP_M`] before the press, as the grid flew it: A386), lined up as a jump's line is.
    SprintGap,
    /// The sprint lift: run into the face at a sprint, no press ([`Feel::fight_lift`]).
    Lift,
    /// A walking jump kept at a sprint ([`Feel::sprint_through`]).
    Through,
    /// [fix-move, owner-16 row 29] A plain jump link up to the standing jump's top, pressed from a stand at its lead.
    Stand,
}

impl Approach {
    /// The sprint is held into the face.
    fn sprints(self) -> bool {
        !matches!(self, Approach::Walk | Approach::Stand)
    }

}

/// Why the motor pressed jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpBy {
    /// A jump link of the route ([`Motor::jump_key`]).
    Route,
    /// Caught on rising ground ([`Motor::hop_key`]).
    Hop,
}

/// The aim past a drop's landing when the look-ahead is cut to it, metres (the target is just past the landing's point).
const DROP_AIM_PAST_M: f32 = 0.05;
/// [step aim] An up-step on the route: its floor rises this much or more over [`STEP_WINDOW`] scans, m (a slope rises that
/// much over 0.25 m only past 31 degrees).
pub(super) const STEP_RISE_M: f32 = 0.15;
/// [step aim] The route's floor is read every this many metres ahead for an up-step ([`Motor::step_cap`]): half a cell.
const STEP_SCAN_M: f32 = 0.125;
/// [step aim] The scans an up-step's rise is read over (0.25 m).
const STEP_WINDOW: usize = 2;
/// [step aim] A scan within this of the step's highest reads as its top, m.
const STEP_TOP_SLACK_M: f32 = 0.02;
/// [step aim] The aim past an up-step's top when the look-ahead is cut to it, m: on the route's line just over the top.
const STEP_AIM_PAST_M: f32 = 0.15;
/// [step aim] The body is up the step once its feet are within this of the step's top in height, m.
const STEP_UP_M: f32 = 0.1;
/// A run of cut ticks longer than this, ticks (2 s), counts as the body staying above the drop.
#[cfg(test)]
const DROP_AIM_LONG_TICKS: u32 = 40;

/// How the view behaves while [`Motor::walk_route`] walks a route: along the course (optionally offset to a lane),
/// or held toward an external aim `(yaw, pitch)`.
enum WalkView<'a> {
    Course { lane: Option<LaneAim<'a>> },
    Aim((f32, f32)),
}

impl Motor {
    /// [body physics S3] The bench's missed-jump note: the route jump being made (take-off, landing, tries, pressed), if any.
    #[cfg(test)]
    pub(crate) fn bench_jump_try(&self) -> Option<(Vec3, Vec3, u32, bool)> {
        self.jump_try.map(|t| (t.take_off, t.landing, t.tries, t.pressed.is_some()))
    }

    pub fn new(feel: Feel, rng: &mut Rng) -> Self {
        Self {
            feel,
            rate: (0.0, 0.0),
            walking: false,
            sprinting: false,
            facing_ticks: 0,
            jump_try: None,
            link_tries: LinkTries::default(),
            lining: Lining::No,
            pressed: None,
            band_gave_up: None,
            band_watch: None,
            last_press: None,
            last_s: None,
            sprinted_drop: None,
            release: None,
            walk_off: super::walk_off::WalkOff::Idle,
            walk_off_line: None,
            held_line: None,
            hop_line: None,
            over_end: None,
            cast: None,
            cast_line: None,
            due_held: None,
            due_line: None,
            line_hold_line: None,
            cast_watch: None,
            watch_now: WatchNow::Off,
            held_up: None,
            cast_keys: None,
            phase: rng.range(0.0, 2.0 * PI),
            t: 0.0,
            look: None,
            lane_use: super::apart::LaneUse::Idle,
            turn_time: None,
            skill: 0.0,
            track: None,
            exact_end: None,
            drop_aim_run: 0,
            ahead_cap: None,
            precise: super::precise::Precise::Off,
            precise_kept: None,
            gauge: None,
            carrying: false,
            tired: false,
            reserve: None,
            released_by_bar: false,
            short_for: None,
            clock: 0,
            trail: VecDeque::new(),
            way: [0.0, 0.0],
            hopped: None,
            jump: None,
            jump_line: None,
            stay: Stay::Idle,
            links: super::link_time::Watch::default(),
            link_why: link_time::Why::Unknown,
            key_hold: None,
            picked_at: None,
            steer: None,
            #[cfg(test)]
            bench_held: None,
        }
    }

    /// Resets all per-life motion, jump, cast, and walk-off state on respawn while preserving
    /// match-wide knowledge (`feel`, `link_tries`, `phase`, `clock`). Returns `true` when
    /// active `stay` or `walk_off` state was cleared.
    pub fn new_life(&mut self) -> bool {
        let leaked_stay = !matches!(self.stay, Stay::Idle);
        let leaked_walk_off = !matches!(self.walk_off, super::walk_off::WalkOff::Idle);
        if leaked_stay || leaked_walk_off {
            log::debug!(
                "motor::new_life cleared active state: stay={:?} walk_off={:?}",
                self.stay,
                self.walk_off
            );
        }
        self.drop_aim_run = 0;
        self.rate = (0.0, 0.0);
        self.walking = false;
        self.sprinting = false;
        self.facing_ticks = 0;
        self.jump_try = None;
        self.lining = Lining::No;
        self.pressed = None;
        self.band_gave_up = None;
        self.band_watch = None;
        self.last_press = None;
        self.last_s = None;
        self.sprinted_drop = None;
        self.release = None;
        self.walk_off = super::walk_off::WalkOff::Idle;
        self.walk_off_line = None;
        self.held_line = None;
        self.hop_line = None;
        self.over_end = None;
        self.cast = None;
        self.cast_line = None;
        self.due_held = None;
        self.due_line = None;
        self.line_hold_line = None;
        self.cast_watch = None;
        self.watch_now = WatchNow::Off;
        self.held_up = None;
        self.cast_keys = None;
        self.look = None;
        self.lane_use = super::apart::LaneUse::Idle;
        self.turn_time = None;
        self.track = None;
        self.exact_end = None;
        self.ahead_cap = None;
        self.precise = super::precise::Precise::Off;
        self.precise_kept = None;
        self.gauge = None;
        self.carrying = false;
        self.tired = false;
        self.released_by_bar = false;
        self.short_for = None;
        self.trail.clear();
        self.way = [0.0, 0.0];
        self.hopped = None;
        self.jump = None;
        self.jump_line = None;
        self.stay = Stay::Idle;
        self.links = super::link_time::Watch::default();
        self.link_why = link_time::Why::Unknown;
        self.key_hold = None;
        self.picked_at = None;
        self.steer = None;
        #[cfg(test)]
        {
            self.bench_held = None;
        }
        leaked_stay || leaked_walk_off
    }

    /// [keys] Whether this tick's walk keys are the eight-way pick's ([`Motor::pick_keys`]), for the debug trace of where a key
    /// change comes from (`key_sources`).
    pub fn picked(&self) -> bool {
        self.picked_at == Some(self.clock)
    }

    /// [F5] How this tick's walk steered (its heading, the point and the route there, `walking`), if a walk decided this tick:
    /// the key trace's (`key_sources::Steer`). Decides nothing.
    pub fn steer(&self) -> Option<super::key_sources::Steer> {
        self.steer.filter(|&(at, _)| at == self.clock).map(|(_, steer)| steer)
    }

    /// The last walk tick's steer target and source, for the held watch line (decides nothing).
    pub fn last_steer(&self) -> Option<(Vec3, &'static str)> {
        self.steer.map(|(_, steer)| (steer.target, steer.source))
    }

    /// The walk keys for a way to go `relative` to the facing (positive to
    /// the left): the set of the eight nearest the way, held at least
    /// [`KEY_HOLD_TICKS`] unless the way swung round. The body moves where
    /// the keys point and the view turns on its own: a player's keys and
    /// mouse. (A dither between the two nearest sets for a mean track was
    /// tried: its minor holds weave the body 0.25 m off the line and it fell
    /// off ledges it walks with the nearest set alone.)
    fn pick_keys(&mut self, relative: f32, floor: Floor) -> u32 {
        use std::f32::consts::{FRAC_PI_4, FRAC_PI_8};
        let relative = wrap(relative);
        let nearest = (relative / FRAC_PI_4).round() as i32;
        let held = self
            .key_hold
            .filter(|hold| self.clock.wrapping_sub(hold.at) <= 2);
        // [keys] On open floors the longer hold and the band past the sector's edge.
        let (hold_ticks, band) = match floor {
            Floor::Open if !old_key_hold() => (KEY_HOLD_OPEN_TICKS, KEY_BAND_RAD),
            Floor::Open => (KEY_HOLD_TICKS, 0.0),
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
            None => super::key_sources::pick(super::key_sources::Pick::Fresh),
            Some(hold) if hold.sector != sector && hold.held < hold_ticks => super::key_sources::pick(super::key_sources::Pick::Forced),
            Some(hold) if hold.sector != sector => super::key_sources::pick(super::key_sources::Pick::AfterHold),
            Some(_) => {}
        }
        self.picked_at = Some(self.clock);
        self.key_hold = Some(KeyHold {
            sector,
            at: self.clock,
            held: ticks,
        });
        keys_toward(sector as f32 * FRAC_PI_4)
    }

    /// Whether the lift has reached its face and is held there ([`Feel::fight_lift`]).
    pub fn lift_at_face(&self) -> bool {
        self.jump_try.is_some_and(|t| {
            matches!(t.lift, LiftTry::Lifting { at_face: Some(_) }) && t.lift_seen == Some(self.clock)
        })
    }

    /// The route walked ended for this reason ([`link_time::Watch::route_ended`]).
    pub fn link_route_ended(&mut self, why: usize) {
        self.links.route_ended(why);
    }

    /// The jump this tick's decision pressed, and why.
    pub fn jumped(&self) -> Option<JumpBy> {
        self.jump
    }

    /// Whether this tick's body is on a route jump's line ([`Feel::straight_jumps`]): lined up for it within
    /// [`STRAIGHT_JUMP_M`] of its take-off, or in a route jump pressed within [`CARRY_S`]. A side key then turns the jump
    /// off its way: the client's jump goes the way of the keys at the press, and the air control follows the keys after it
    /// (`get_air_control_vector` 0x2D7990).
    pub fn on_jump_line(&self) -> bool {
        self.jump_line.is_some_and(|before| before <= STRAIGHT_JUMP_M)
            || self.jump == Some(JumpBy::Route)
            || self.last_press.is_some_and(|press| press.from == LandingFrom::Jump && self.since(press.at) < CARRY_S)
    }

    /// The route jump this tick's decision pressed, if any: where, which
    /// try, how lined up.
    pub fn route_press(&self) -> Option<RoutePress> {
        self.pressed
    }

    /// Whether this tick's walk lines up for a jump of the route, or is in
    /// one ([`Motor::jump_ahead`]): no crouch then.
    pub fn lining_up(&self) -> bool {
        self.lining != Lining::No
    }

    /// [take-off rest] Whether the press forecast holds the body at a route jump's take-off on purpose: coming to rest, brought onto
    /// the stored press's rest, or asked there (no key, or a tap's, for up to [`PLAN_DEADLINE_S`] a rest). A held-body watch
    /// counts this as the jump's approach, as [`Self::lining_up`] and [`Self::on_jump_line`].
    pub fn at_takeoff_rest(&self) -> bool {
        self.cast.as_ref().is_some_and(|cast| {
            matches!(
                cast.state,
                CastState::Stopping | CastState::Placing { .. } | CastState::Sizing(_) | CastState::Asking(_) | CastState::Creeping(_)
            )
        })
    }

    /// [#2081] Tests: a walking jump's line-up under way.
    #[cfg(test)]
    pub(crate) fn test_line_up(&mut self) {
        self.lining = Lining::Walk;
    }

    /// [press forecast] Tests: a forecast press in its flight ([`Self::press_flight`]).
    #[cfg(test)]
    pub(crate) fn test_press_flight(&mut self) {
        self.watch_now = WatchNow::Flight;
    }

    /// [spot suite] TEST ONLY: this tick's route jump went unpressed for `held` ([`Self::bench_link_text`]).
    #[cfg(test)]
    fn bench_hold(&mut self, held: PressHeld) {
        self.bench_held = Some((self.clock, held));
    }

    /// [spot suite] TEST ONLY: what the motor is doing with its route's link now, as one short line for the suite's notes
    /// (`tests/spot_suite.rs`): the line-up, the approach's state ([`link_time::Why`]), and the route jump being made with its
    /// tries, its wait at the press point ([`PressWait`], seconds), its band, lift and walk-up states, and what held its press
    /// last ([`PressHeld`], seconds ago). Decides nothing.
    #[cfg(test)]
    pub(crate) fn bench_link_text(&self) -> String {
        let lining = match self.lining {
            Lining::No => "none",
            Lining::Walk => "walk",
            Lining::Sprint => "sprint",
        };
        let mut text = format!("lining {lining}, approach {:?}", self.link_why);
        if self.carrying {
            text.push_str(", carrying");
        }
        let Some(jump) = self.jump_try else {
            text.push_str(", no route jump");
            return text;
        };
        let at = |v: Vec3| format!("({:.1}, {:.1}, {:.1})", v.x, v.y, v.z);
        text.push_str(&format!(
            ", jump {} to {} try {}{}",
            at(jump.take_off),
            at(jump.landing),
            jump.tries,
            if jump.back { " back" } else { "" }
        ));
        if let Some(wait) = jump.wait {
            text.push_str(&format!(", press wait {:.1} s", self.since(wait.since)));
        }
        if jump.band != BandTry::Approaching {
            text.push_str(&format!(", band {:?}", jump.band));
        }
        if jump.lift != LiftTry::Open {
            text.push_str(&format!(", lift {:?}", jump.lift));
        }
        if jump.walk_up != WalkUp::ToRest {
            text.push_str(&format!(", walk-up {:?}", jump.walk_up));
        }
        if let Some((tick, held)) = self.bench_held {
            text.push_str(&format!(", held {held:?} {:.1} s ago", self.since(tick)));
        }
        text
    }

    /// Whether a sprint-labelled link of `rise` is in the sprint band: over the walk jump's top, or ([`Feel::band_from_grid`])
    /// whatever the rise, the grid's label having said it is over the jump cap.
    fn over_walk_top(&self, rise: f32) -> bool {
        self.feel.band_from_grid || rise > WALK_JUMP_TOP_M
    }

    /// A new tick's decision begins.
    fn next_tick(&mut self) {
        self.clock = self.clock.wrapping_add(1);
        self.jump = None;
        self.pressed = None;
        self.lining = Lining::No;
        // [press forecast] Set again by a walk's `cast_watch_tick`; a tick with no walk has no forecast flight to leave nor hold.
        self.watch_now = WatchNow::Off;
        self.jump_line = None;
    }

    /// Whether this tick's lining up for a jump keeps the sprint (a sprint ledge under [`Feel::band_jump_gate`], or [sprint
    /// pass] a forecast press's sprint walk-in this tick): the driver lets go of it for a walking jump's lining up, but a sprint
    /// jump is run up to at a sprint.
    pub fn keeps_sprint(&self) -> bool {
        self.lining == Lining::Sprint
    }

    /// The keys a lining up lets through ([`Self::lining_up`]): no crouch (a crouched body seldom jumps: 9 route jumps of 12
    /// pressed crouched did in the owner's matches, 6 unstick jumps of 23, against 149 of 159 standing; `player_bots_stuck.md`
    /// §8.9), and no sprint unless the lining keeps it ([`Self::keeps_sprint`]). The drive's one rule for it, after every other
    /// stage: a forecast press's plan is flown with the keys this lets through, so its chain and the body's keys stay one.
    pub fn lined_keys(&self, keys: u32) -> u32 {
        match self.lining {
            Lining::No => keys,
            Lining::Walk => keys & !(key::CROUCH | key::SPRINT),
            Lining::Sprint => keys & !key::CROUCH,
        }
    }

    /// [sprint pass] This tick's keys are a forecast press's sprint walk-in (its line, its plan's chain or its press): the lining
    /// keeps the sprint ([`Self::lined_keys`]). The forecast presses gap and rim links alone, never a sprint link, so the lining
    /// was a walking jump's and the drive let the sprint go: the plan, flown with forward and the sprint, had the body off its
    /// chain on its first tick, every time (the combined checks of 2026-11-23: 55 sprint plans, none pressed).
    fn keep_cast_sprint(&mut self) {
        if self.lining == Lining::Walk {
            press_casts::count(press_casts::Slot::SprintKept);
        }
        self.lining = Lining::Sprint;
    }

    /// Seconds since the tick `at` of this motor's clock.
    fn since(&self, at: u32) -> f32 {
        self.clock.wrapping_sub(at) as f32 * TICK_S
    }

    /// The tick's turn toward `yaw` and `pitch` from the pose: eased, within
    /// the top speed and change of speed, never past the aim.
    fn turn_toward(&mut self, pose: &Pose, yaw: f32, pitch: f32) -> (f32, f32) {
        self.turn_fed(pose, yaw, pitch, (0.0, 0.0))
    }

    /// [`Self::turn_toward`] onto the aim, following its turn rate
    /// ([`Self::track`]).
    fn aim_toward(&mut self, pose: &Pose, yaw: f32, pitch: f32) -> (f32, f32) {
        let feed = self.track.unwrap_or((0.0, 0.0));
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
        let skill = self.skill;
        let turn_time = self.turn_time.unwrap_or(feel.turn_time_s).max(0.02);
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
        let (mut yaw_rate, mut pitch_rate) = self.rate;
        let turn = (
            ease(&mut yaw_rate, yaw_left, feed.0),
            ease(&mut pitch_rate, pitch_left, feed.1),
        );
        self.rate = (yaw_rate, pitch_rate);
        turn
    }

    fn sway(&mut self) -> f32 {
        self.t += TICK_S;
        self.feel.sway * (self.phase + self.t * 2.0 * PI / self.feel.sway_period_s).sin()
    }

    /// With [`Feel::drop_aim`], the look-ahead cut to the landing of a drop within it that the body (`feet`) is still
    /// above: the target is the landing, and the walk goes off the edge. A run of ticks it applies to is counted
    /// (`drop_aim`), and a long one (the body stays above the drop) is the harm.
    fn drop_cap(&mut self, route: &Route, s: f32, feet: Vec3, ahead: f32) -> f32 {
        if !self.feel.drop_aim {
            return ahead;
        }
        let cap = route
            .next_drop(s, ahead, self.feel.drop_truth)
            .filter(|&(_, landing)| feet.y - landing.y >= self.feel.drop_truth.above_m())
            .map(|(along, _)| (along - s).max(0.0) + DROP_AIM_PAST_M);
        match cap {
            Some(cap) if cap < ahead => {
                self.drop_aim_run += 1;
                #[cfg(test)]
                drop_aim::tick(self.drop_aim_run);
                cap
            }
            _ => {
                self.drop_aim_run = 0;
                ahead
            }
        }
    }

    /// [step aim] The look-ahead cut to just past the top of an up-step on the route within it ([`STEP_RISE_M`] or more
    /// between two of its floor's points [`STEP_SCAN_M`] apart) while the body (`feet`) is still below that top: the walk
    /// steers up the step on the route's own line, not across the step's side to the route's points past it. level_05 day
    /// 4: the step (-55.875, 8.278, 13.164) -> (-55.625, 8.495, 13.164), the route turning south-east past its top; the
    /// look-ahead aimed at (-55.1, 8.64, 12.6), across the step's corner, and the body pushed into the step's side at 0 m/s
    /// (v93: 16 stuck episodes in B, 8 in A); the exe walks the body up from those feet toward the top (port = exe).
    fn step_cap(route: &Route, s: f32, feet: Vec3, ahead: f32) -> f32 {
        let steps = (ahead / STEP_SCAN_M).ceil() as usize;
        let mut heights = Vec::with_capacity(steps + 1);
        heights.push(route.at(s, RouteHeight::Floor).y);
        for k in 1..=steps {
            let here = route.at(s + k as f32 * STEP_SCAN_M, RouteHeight::Floor).y;
            heights.push(here);
            // The rise over the last STEP_WINDOW scans: a step, not a slope.
            let low = heights[k.saturating_sub(STEP_WINDOW)..k].iter().copied().fold(f32::INFINITY, f32::min);
            if here - low >= STEP_RISE_M && here - feet.y > STEP_UP_M {
                // The step's top: the first scan of the window that reaches it.
                let top = (k.saturating_sub(STEP_WINDOW)..=k).find(|&j| heights[j] >= here - STEP_TOP_SLACK_M).unwrap_or(k);
                #[cfg(test)]
                step_aim::tick();
                return ahead.min(top as f32 * STEP_SCAN_M + STEP_AIM_PAST_M);
            }
        }
        ahead
    }

    /// The point of the route the walk steers at: `ahead` metres on from `s`, nearer by 0.6 while the body does not walk
    /// to it in a line (`clear`), down to [`MIN_AHEAD_M`]. Where even that is not clear the body is on the wrong side of
    /// something (a wall between it and the route's next legs): with [`Feel::unclear_aim`] off it steers at the unclear
    /// point all the same (into the wall); on, at the farthest route point it does walk to in a line, within
    /// [`BACK_AIM_M`] back of `s`, and with none the route is lost to it ([`Aim::None`]: off the route, planned again from
    /// where it stands). `feet`: the body's, for the route's risers within reach.
    fn aim_point(&self, route: &Route, s: f32, feet: Vec3, ahead: f32, clear: &impl Fn(Vec3) -> bool) -> Aim {
        // [walk lane] On a Walk link the client's walk tick makes only from a side line of the walk check (and the side step
        // onto it): that line, aimed past the feet's place on it as the check's walk aims ([`Route::lane_aim`]). The look-ahead
        // would cut it (batt-m3's floor 421325: the centre line stays under the riser).
        if let Some(aim) = route.lane_aim(feet) {
            return Aim::Clear(aim);
        }
        let (target, found) = self.look_ahead(route, s, ahead, clear, self.heights());
        if found {
            return Aim::Clear(target);
        }
        #[cfg(test)]
        counts::unclear();
        if !self.feel.unclear_aim {
            return Aim::Unclear(target);
        }
        // The heights of the line between the legs' ends can be what makes the points unclear (a hump of the floor
        // the leg crosses): the look-ahead again at the floor's.
        if self.heights() == RouteHeight::Chord {
            let (target, found) = self.look_ahead(route, s, ahead, clear, RouteHeight::Floor);
            if found {
                #[cfg(test)]
                counts::unclear_floor();
                return Aim::Clear(target);
            }
        }
        // The unclear point is no wall when the route itself leaves the ground within reach (a jump, a drop): a walk in a line
        // to the far side of a ledge does not exist (a 1.3-2 m drop: `clear` is right), and the route goes over it. The body
        // steers on as with the rule off (the drop's own aim and the lip guard act at the edge); stepping back along the
        // route would be away from the edge it is to take.
        let reach = ahead.max(self.feel.look_ahead_m) + MIN_AHEAD_M;
        if route.link_ahead(s, reach, mapdata::Body::client().step) {
            #[cfg(test)]
            counts::unclear_link();
            return Aim::Unclear(target);
        }
        // [fix-move S004] Nor where the route climbs a riser within reach ([`Route::riser_ahead`]: a Walk link up a face the
        // walking body is held by, sprinted into or jumped, `drive::riser_gait`): every point up it is over the face for a walk
        // in a line, so the look-ahead is cut to the body and the steps back reach the route under its own feet. Steering there
        // turned the body about at the face every tick it got there (the Vector Laboratory spawn exit, 1.1 m up), so the riser
        // gait's sprint, which needs the forward key into the face, never held. The body steers on up the riser's way.
        if route.riser_ahead(feet, reach).is_some() {
            #[cfg(test)]
            counts::unclear_riser();
            return Aim::Unclear(target);
        }
        let mut back = MIN_AHEAD_M;
        while back > -BACK_AIM_M {
            back -= 0.5;
            let point = route.at((s + back).max(0.0), RouteHeight::Floor);
            if clear(point) {
                #[cfg(test)]
                counts::unclear_back();
                return Aim::Clear(point);
            }
        }
        #[cfg(test)]
        counts::unclear_off();
        Aim::None
    }

    /// How high the route's points are taken for the walk's tests of the ground ([`Feel::floor_height_clear`]).
    pub(super) fn heights(&self) -> RouteHeight {
        if self.feel.floor_height_clear {
            RouteHeight::Floor
        } else {
            RouteHeight::Chord
        }
    }

    /// The point of the route `ahead` metres on from `s`, nearer by 0.6 while the body does not walk to it in a
    /// line, down to [`MIN_AHEAD_M`]; whether the one it came to is one.
    fn look_ahead(&self, route: &Route, s: f32, mut ahead: f32, clear: &impl Fn(Vec3) -> bool, height: RouteHeight) -> (Vec3, bool) {
        let mut target = route.at(s + ahead, height);
        let mut ok = clear(target);
        while ahead > MIN_AHEAD_M && !ok {
            #[cfg(test)]
            {
                counts::cut();
                if height == RouteHeight::Chord && clear(route.at(s + ahead, RouteHeight::Floor)) {
                    counts::cut_false();
                }
            }
            ahead *= 0.6;
            target = route.at(s + ahead, height);
            ok = clear(target);
        }
        (target, ok)
    }

    /// The steering point `target` moved over to the lane, when the route is plain ahead of the body and the shifted point is one the body walks to in a line and a floor the route
    /// chose (`lane.safe`); else `target` itself, with the reason in [`Self::lane_use`].
    #[allow(clippy::too_many_arguments)]
    fn laned(&mut self, route: &Route, s: f32, ahead: f32, feet: Vec3, target: Vec3, lane: LaneAim<'_>, clear: &impl Fn(Vec3) -> bool) -> Vec3 {
        use super::apart::LaneUse;
        let reach = ahead.max(self.feel.look_ahead_m) + LANE_ROUTE_M;
        if route.length() - s < LANE_END_M
            || route.gate_within(s, reach).is_some()
            || route.link_ahead(s, reach, mapdata::Body::client().step)
        {
            self.lane_use = LaneUse::RouteBusy;
            return target;
        }
        let (dx, dz) = (target.x - feet.x, target.z - feet.z);
        let len = dx.hypot(dz);
        if len < LANE_MIN_AIM_M {
            self.lane_use = LaneUse::RouteBusy;
            return target;
        }
        // The left of the way is a quarter turn: (-dz, dx).
        let shifted = Vec3::new(target.x - dz / len * lane.offset_m, target.y, target.z + dx / len * lane.offset_m);
        if let Err(why) = lane.body.and_then(|()| (lane.safe)(shifted, target)) {
            self.lane_use = LaneUse::UnsafeFloor(why);
            return target;
        }
        if !clear(shifted) {
            self.lane_use = LaneUse::NoRoom;
            return target;
        }
        self.lane_use = LaneUse::Applied;
        shifted
    }

    /// The decision of one tick that walks the route from `pose`. `off_m`:
    /// how far off the route the caller lets the body be before it plans
    /// again; `clear(point)`: whether the body walks to `point` in a line.
    pub fn walk(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
    ) -> (Decision, Walked) {
        self.walk_in_lane(route, pose, off_m, clear, None)
    }

    /// [`Self::walk`] on a lane (A175, `spacing.lane`): the point the walk steers at is moved sideways by `lane.offset_m` where that is safe, else it is the route's own.
    pub fn walk_in_lane(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
        lane: Option<LaneAim<'_>>,
    ) -> (Decision, Walked) {
        self.walk_with(route, pose, off_m, clear, lane, None)
    }

    /// [`Self::walk_in_lane`] with the body model to ask when to press a route jump ([`Feel::press_forecast`], [`PressFlyer`]).
    pub fn walk_with(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
        lane: Option<LaneAim<'_>>,
        flyer: Option<&mut dyn PressFlyer>,
    ) -> (Decision, Walked) {
        self.walk_route(route, pose, off_m, clear, WalkView::Course { lane }, flyer)
    }

    /// Track drop edges, drop-walk release landing, and sprinted-drop hard falls for this tick's progress `s`.
    fn track_drop_edge(&mut self, route: &Route, pose: &Pose, s: f32) {
        if self.last_s.replace(s).is_some_and(|before| route.left_drop_edge(before, s, self.feel.drop_truth)) {
            self.last_press = Some(LandingWatch { at: self.clock, counted: false, from: LandingFrom::Drop });
            if self.feel.drop_walk && self.sprinting {
                self.sprinted_drop = Some((self.clock, pose.feet.y));
            }
            if let Some(release) = self.release.as_mut()
                && release.edge.is_none()
            {
                release.edge = Some(Edge { at: self.clock, y: pose.feet.y, last_y: pose.feet.y, landed: None });
                drop_walks::edge_after(self.clock.wrapping_sub(release.start) as f32 * TICK_S, release.dist);
            }
        }
        if let Some(edge) = self.release.as_mut().and_then(|release| release.edge.as_mut()) {
            if edge.landed.is_none() && edge.y - pose.feet.y >= 0.5 && (edge.last_y - pose.feet.y).abs() < 0.03 {
                edge.landed = Some(self.clock);
            }
            edge.last_y = pose.feet.y;
        }
        if let Some((at, y)) = self.sprinted_drop {
            if y - pose.feet.y >= super::stuck::HARD_FALL_M {
                self.sprinted_drop = None;
                drop_walks::hard_fall_sprinted();
            } else if self.since(at) > DROP_SPRINTED_WATCH_S {
                self.sprinted_drop = None;
            }
        }
    }

    /// Choose this tick's steering target and diagnostic source, sharing look-ahead caps (`drop_cap`, `step_cap`,
    /// `gate_within`), `flown_drop_target`, `precise_line`, and optional lane offset between course and aimed walks.
    fn steer_target(
        &mut self,
        route: &Route,
        pose: &Pose,
        s: f32,
        jump: Option<Ahead>,
        lane: Option<LaneAim<'_>>,
        clear: &impl Fn(Vec3) -> bool,
    ) -> Option<(Vec3, &'static str)> {
        if let Some(jump) = jump {
            return Some((jump.aim, "jump"));
        }
        let mut ahead = self.feel.look_ahead_m + self.feel.look_ahead_per_speed * pose.speed;
        let mut cap_source = "aim_clear";
        ahead = ahead.min(self.ahead_cap.unwrap_or(f32::INFINITY));
        let after_drop = self.drop_cap(route, s, pose.feet, ahead);
        if after_drop < ahead {
            cap_source = "aim_clear_drop_cap";
        }
        ahead = after_drop;
        // [step aim] Up a step on the route's line, not across its side (`Motor::step_cap`).
        let after_step = Self::step_cap(route, s, pose.feet, ahead);
        if after_step < ahead {
            cap_source = "aim_clear_step_cap";
        }
        ahead = after_step;
        // A door gate on the way is steered at, not past (`Route::door_centred`).
        if let Some(gate) = route.gate_within(s, ahead) {
            ahead = (gate - s).max(MIN_AHEAD_M);
            cap_source = "aim_clear_gate";
        }
        // [retarget] On the leg of a drop flown along a grid way: along that way, as the builder walked it.
        if let Some(target) = route.flown_drop_target(s, pose.feet, ahead) {
            return Some((target, "flown_drop"));
        }
        match (self.aim_point(route, s, pose.feet, ahead, clear), self.precise.line()) {
            // [S5] Along a thin top: on its line.
            (Aim::Clear(_) | Aim::Unclear(_), Some((line, forward))) => Some((line.target(pose.feet, forward, ahead), "precise_line")),
            (Aim::Clear(target), None) => match lane {
                Some(lane) if !self.precise.holds_line() => {
                    let moved = self.laned(route, s, ahead, pose.feet, target, lane, clear);
                    let src = if moved != target { "aim_clear_laned" } else { cap_source };
                    Some((moved, src))
                }
                _ => Some((target, cap_source)),
            },
            (Aim::Unclear(target), None) => Some((target, "aim_unclear")),
            // No point of the route is one the body walks to in a line: it is off it.
            (Aim::None, _) => None,
        }
    }

    /// Unified route-walking pipeline shared by [`Self::walk_with`] and [`Self::walk_aiming_with`] so press forecasts,
    /// drop/step/gate caps, drop-edge tracking, lined sprint jumps, and landing holds stay identical across both paths.
    fn walk_route(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
        view: WalkView<'_>,
        flyer: Option<&mut dyn PressFlyer>,
    ) -> (Decision, Walked) {
        self.next_tick();
        let mut flyer = flyer;
        self.cast_watch_tick(pose, flyer.as_deref_mut());
        self.cast_keys = None;
        self.look = None;
        self.lane_use = super::apart::LaneUse::Idle;
        if matches!(view, WalkView::Aim(_)) {
            self.facing_ticks = 0;
        }
        self.under_jump(route, pose.feet);
        self.follow_band_press(pose.feet);
        self.follow_lift(pose.feet);
        self.links.tick(self.clock, pose.feet, pose.speed, self.link_why);
        route.set_below_walk(self.feel.off_walk_below_m);
        route.set_past_drop(self.feel.past_drop);
        let (s, off) = route.progress(pose.feet);
        self.track_drop_edge(route, pose, s);
        match self.end_arrival(route, s, pose.feet) {
            EndArrival::Arrived => {
                self.walking = false;
                self.sprinting = false;
                let turn = match view {
                    WalkView::Course { .. } => self.turn_toward(pose, pose.yaw, 0.0),
                    WalkView::Aim((yaw, pitch)) => self.aim_toward(pose, yaw, pitch),
                };
                return (Decision { keys: 0, turn }, Walked::Arrived);
            }
            EndArrival::Over(over) => self.over_end = Some((route.end(), over)),
            EndArrival::Short => {}
        }
        if off > off_m {
            let turn = match view {
                WalkView::Course { .. } => (0.0, 0.0),
                WalkView::Aim((yaw, pitch)) => self.aim_toward(pose, yaw, pitch),
            };
            return (Decision { keys: 0, turn }, Walked::Off(off));
        }
        let jump = self.jump_ahead(route, pose, s, &clear, flyer);
        self.jump_line = jump.filter(|jump| jump.lined).map(|jump| jump.before);
        let (aim, lane) = match view {
            WalkView::Course { lane } => (None, lane),
            WalkView::Aim(aim) => (Some(aim), None),
        };
        let Some((target, steer_source)) = self.steer_target(route, pose, s, jump, lane, &clear) else {
            let turn = match aim {
                None => (0.0, 0.0),
                Some((yaw, pitch)) => self.aim_toward(pose, yaw, pitch),
            };
            return (Decision { keys: 0, turn }, Walked::Off(off_m.max(off) + 0.01));
        };
        let (dx, dz) = (target.x - pose.feet.x, target.z - pose.feet.z);
        let lined_jump = jump.filter(|jump| jump.lined);
        let lined = lined_jump.is_some();
        let (turn, still, mut keys) = match aim {
            None => {
                // No sway lining up: the jump's line is narrow; nor on or onto a thin top ([S5]).
                let sway = if jump.is_some() || self.precise.holds_line() { 0.0 } else { self.sway() };
                let heading = if dx.abs() + dz.abs() < 1e-3 {
                    pose.yaw
                } else {
                    yaw_of([dx, dz]) + sway
                };
                // [press forecast] Turning to the line's way, then held: a locked plan's chain has no turn.
                let heading = match jump.and_then(|jump| jump.cast.map(|cast| (cast, jump.way))) {
                    Some((CastKeys::Walk(_) | CastKeys::Press(_) | CastKeys::Hold | CastKeys::Tap(_), _)) => pose.yaw,
                    // On the line (within [`LOCK_SIDE_M`]) the view turns to its way for the lock; off it the walk steers onto it (the aim).
                    Some((CastKeys::Line(_), way)) if jump.is_some_and(|jump| jump.side <= LOCK_SIDE_M) => yaw_of(way),
                    Some((CastKeys::Stand, way)) => yaw_of(way),
                    _ => heading,
                };
                let turn = self.turn_toward(pose, heading, 0.0);
                let relative = wrap(heading - (pose.yaw + turn.0));
                let still = relative.abs();

                // Walk while turning, the keys pointing where the way goes; let go
                // only for a way behind it (it turns on the spot), and on a jump's
                // line for a turn off its way: it stands and turns to it first.
                if jump.is_some_and(|jump| jump.stand) {
                    // [A386] A slow press's body comes to rest at its run-up point.
                    self.walking = false;
                } else if let Some(jump) = lined_jump {
                    self.walking = jump.walks_lined(still);
                } else if self.walking && still > self.feel.stop_turn {
                    self.walking = false;
                } else if !self.walking && still < self.feel.go_turn {
                    self.walking = true;
                }
                // [S5] Off a thin top's rest bar a stop slides the body off (F2): it walks on toward the line while it turns.
                if !lined && !self.walking && self.precise.line().is_some_and(|(line, _)| !line.may_stop(pose.feet)) {
                    super::precise::counts::add(super::precise::counts::Slot::WalkedOn);
                    self.walking = true;
                }
                self.update_link_why(jump, pose, lined);
                let facing = match self.feel.sprint_by {
                    SprintBy::Facing => SprintFacing::View { still },
                    SprintBy::Keys => SprintFacing::Keys { forward: still <= SPRINT_KEYS_RAD },
                };
                let (low, turns, straight) = self.sprint_gate(route, pose, s, jump, facing);
                self.activate_lined_sprint(jump, pose, still);
                // [F5] The key trace's steering of this tick (decides nothing).
                self.steer = Some((self.clock, super::key_sources::Steer {
                    heading,
                    yaw: wrap(pose.yaw + turn.0),
                    relative,
                    target,
                    dist: target.distance_xz(pose.feet),
                    s,
                    leg: route.segment(),
                    walking: self.walking,
                    aimed: false,
                    lined,
                    source: steer_source,
                }));
                let mut keys = 0;
                if self.walking {
                    // A jump's line is walked facing its way, forward only; any
                    // other walk by the key set nearest the way to go.
                    keys |= if lined {
                        self.key_hold = None;
                        key::FORWARD
                    } else {
                        self.pick_keys(relative, pose.floor)
                    };
                    if self.sprinting {
                        keys |= key::SPRINT;
                    }
                    if low {
                        keys |= key::CROUCH;
                    }
                    if turns.is_some() {
                        sprint_turns::walked(self.sprinting, straight, &self.feel);
                    }
                } else {
                    self.key_hold = None;
                }
                (turn, still, keys)
            }
            Some((aim_yaw, aim_pitch)) => {
                // On a jump's line the view turns to the jump's way (or holds yaw on a locked forecast chain):
                // a jump goes the way the body faces and its keys push (`bullet_character_controller::player_step`),
                // and a player looks where he jumps.
                let turn = match lined_jump {
                    Some(jump) => {
                        let yaw = match jump.cast {
                            Some(CastKeys::Walk(_) | CastKeys::Press(_) | CastKeys::Hold | CastKeys::Tap(_)) => pose.yaw,
                            Some(CastKeys::Line(_)) if jump.side > LOCK_SIDE_M && dx.abs() + dz.abs() >= 1e-3 => yaw_of([dx, dz]),
                            _ => yaw_of(jump.way),
                        };
                        self.turn_toward(pose, yaw, aim_pitch)
                    }
                    None => self.aim_toward(pose, aim_yaw, aim_pitch),
                };
                let heading = if dx.abs() + dz.abs() < 1e-3 { pose.yaw } else { yaw_of([dx, dz]) };
                let relative = wrap(heading - (pose.yaw + turn.0));
                let still = match lined_jump {
                    Some(jump) => wrap(yaw_of(jump.way) - (pose.yaw + turn.0)).abs(),
                    None => relative.abs(),
                };
                let mut keys;
                if jump.is_some_and(|jump| jump.stand) {
                    // [A386] A slow press's body comes to rest at its run-up point.
                    self.walking = false;
                    self.key_hold = None;
                    keys = 0;
                } else if let Some(jump) = lined_jump {
                    self.walking = jump.walks_lined(still);
                    self.key_hold = None;
                    keys = if self.walking { key::FORWARD } else { 0 };
                } else {
                    self.walking = true;
                    // The set nearest the way to go, and the other nearest in
                    // proportion ([`Motor::pick_keys`]): no steady bias.
                    keys = self.pick_keys(relative, pose.floor);
                }
                self.update_link_why(jump, pose, lined);
                // [F5] The key trace's steering of this tick (decides nothing).
                self.steer = Some((self.clock, super::key_sources::Steer {
                    heading,
                    yaw: wrap(pose.yaw + turn.0),
                    relative,
                    target,
                    dist: target.distance_xz(pose.feet),
                    s,
                    leg: route.segment(),
                    walking: self.walking,
                    aimed: true,
                    lined,
                    source: steer_source,
                }));
                if lined {
                    // On a jump's line the view faces the jump's way with forward held alone, so a sprint jump runs
                    // identically to a course walk unless the client actually blocks sprint (`pose.sprint_block`).
                    let facing = SprintFacing::Keys { forward: self.walking && still <= SPRINT_KEYS_RAD };
                    self.sprint_gate(route, pose, s, jump, facing);
                    self.activate_lined_sprint(jump, pose, still);
                    if self.sprinting && self.walking {
                        keys |= key::SPRINT;
                        log::trace!(
                            "walk_aiming lined sprint active: approach={:?} still={:.2} cast={:?}",
                            jump.map(|j| j.approach),
                            still,
                            jump.and_then(|j| j.cast)
                        );
                    }
                } else {
                    // [A416, human-steering part D] The sprint by the walk's own rules and the client's predicate on the key set
                    // (W, W+A, W+D: the way within 67.5 degrees of the view), not by facing the way. The client's own refusals
                    // (AIM, FIRE, CROUCH, a reload, the stagger) are the driver's strips.
                    let low = match self.feel.sprint_by {
                        SprintBy::Facing => {
                            self.sprinting = false;
                            jump.is_none() && route.low_ahead(s, LOW_AHEAD_M)
                        }
                        SprintBy::Keys => {
                            let (low, _, _) = self.sprint_gate(route, pose, s, jump, SprintFacing::Keys { forward: self.walking && forward_set(keys) });
                            if self.sprinting && self.walking && forward_set(keys) {
                                keys |= key::SPRINT;
                            }
                            low
                        }
                    };
                    if low {
                        keys |= key::CROUCH;
                    }
                }
                (turn, still, keys)
            }
        };
        if let Some(jump) = jump {
            match jump.end {
                Some(JumpEnd::Failed(take_off)) => return (Decision { keys: 0, turn }, Walked::JumpFailed(take_off)),
                Some(JumpEnd::Refused(take_off)) => {
                    log::debug!(
                        "route jump refused at {:?}: sprint_block={:?} tired={}",
                        take_off.to_array(),
                        pose.sprint_block,
                        self.tired
                    );
                    return (Decision { keys: 0, turn }, Walked::JumpRefused(take_off));
                }
                None => {}
            }
            keys |= self.jump_key(&jump, still, pose);
            // [press forecast] A forecast press's keys are its plan's: its gait's (forward, or forward and the sprint) and the press,
            // or none while it stops. [sprint pass] A sprint pass's walk-in onto the line sprints already: the plan's chain starts at
            // the sprint.
            match jump.cast {
                Some(CastKeys::Walk(gait) | CastKeys::Press(gait)) => {
                    self.sprinting = gait == CastGait::Sprint;
                    keys = gait.keys() | (keys & key::JUMP);
                    if gait == CastGait::Sprint {
                        self.keep_cast_sprint();
                    }
                }
                Some(CastKeys::Stand | CastKeys::Hold) => {
                    self.sprinting = false;
                    keys = 0;
                }
                // [take-off rest] A tap's move key alone: no jump, no sprint ([`CastState::Placing`]).
                Some(CastKeys::Tap(tap)) => {
                    self.sprinting = false;
                    keys = tap;
                }
                Some(CastKeys::Line(CastGait::Sprint)) if keys & key::FORWARD != 0 => {
                    self.sprinting = true;
                    keys |= key::SPRINT;
                    self.keep_cast_sprint();
                }
                Some(CastKeys::Approach | CastKeys::Line(_)) | None => {}
            }
        }
        keys = self.stay_keys(pose, keys);
        // [F2/F3] The drop's script plays on both course and aimed walks: walked over the edge and let go by the walk's keys alone.
        keys = self.walk_off_keys(route, pose, s, keys);
        // A landing run against the way is braked, not walked out ([item 10] not a held sprint's held steps).
        let mut braked = false;
        if !self.letting_go()
            && let Some(brake) = self.landing_brake(route, pose, s, &clear)
        {
            keys = (keys & !(key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT)) | brake;
            braked = true;
        }
        // A lift at its face that the motor itself asks no sprint or forward of: the bench's cause (`lifts::motor_off`).
        if self.lift_at_face() && keys & (key::SPRINT | key::FORWARD) != (key::SPRINT | key::FORWARD) {
            lifts::motor_off(if braked {
                lifts::MotorOff::Brake
            } else if !self.walking {
                lifts::MotorOff::Standing
            } else if pose.no_jump {
                lifts::MotorOff::NoJump
            } else if self.tired {
                lifts::MotorOff::Tired
            } else if keys & key::SPRINT == 0 {
                lifts::MotorOff::NotSprinting
            } else {
                lifts::MotorOff::NoForward
            });
        }
        // A hop goes the way the keys do: only with forward held.
        let may = keys & key::FORWARD != 0 && keys & key::BACK == 0 && !pose.no_jump;
        keys |= self.hop_key(route, s, pose.feet, unit(dx, dz), may, pose.held_short_m);
        // [item 10] A held sprint's held steps keep the heading it flew (`jump::held_flight` walks along it).
        let turn = self.held_turn(pose, turn);
        let keys = if self.holding_landing() { key::FORWARD } else { keys };
        // [press forecast] Held for a world after a forecast press ([`Self::press_hold`]): no move key and no jump.
        let keys = if self.press_hold() { keys & !(key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT | key::JUMP) } else { keys };
        (Decision { keys, turn }, Walked::OnTheWay)
    }

    fn update_link_why(&mut self, jump: Option<Ahead>, pose: &Pose, lined: bool) {
        self.link_why = if jump.is_none() {
            link_time::Why::Unknown
        } else if matches!(pose.sprint_block, Some(SprintBlock::Aiming | SprintBlock::Busy | SprintBlock::Reloading | SprintBlock::Staggered)) {
            link_time::Why::Fight
        } else if !lined {
            link_time::Why::Approach
        } else if !self.walking {
            link_time::Why::Turning
        } else {
            link_time::Why::Lined
        };
    }

    /// A sprint jump is walked into at a sprint, on its line and facing its way, unless the bar is spent: a tired body
    /// walks (the keys held through a lockout lengthen it, and the bar comes back walking).
    fn activate_lined_sprint(&mut self, jump: Option<Ahead>, pose: &Pose, still: f32) {
        if let Some(j) = jump
            && j.approach.sprints()
            && j.lined
            && self.walking
            && still < LINE_UP_GO
            && !pose.no_jump
        {
            if self.tired {
                super::stamina::counts::sprint_jump_kept_walking();
            } else {
                self.sprinting = true;
            }
        }
    }

    /// This life's bar reserve, drawn once at the spawn from the tuning's spans (none without them).
    pub fn reserve_for_life(&mut self, reserve: Option<&super::tuning::Reserve>, rng: &mut Rng) {
        self.reserve = reserve.map(|r| {
            let (stop_lo, stop_hi) = r.stop.get();
            let (gap_lo, gap_hi) = r.gap.get();
            let stop = rng.range(stop_lo, stop_hi);
            (stop, stop + rng.range(gap_lo, gap_hi))
        });
    }

    /// [A1b, F2/F3] A walk-off link's let-go ([`super::walk_off`]): a release's at its point, crouched on its leg; a walked-off drop's
    /// on its first step standing under the height it has left the take-off by (`drop_check::left_take_off`, `walk_off_rest`).
    /// Every move key let go from there until down and still. Both walks run it.
    fn walk_off_keys(&mut self, route: &Route, pose: &Pose, s: f32, keys: u32) -> u32 {
        let (walk_off, effect) = super::walk_off::step(
            self.walk_off,
            super::walk_off::Input {
                on_leg: route.walk_off_at(s, pose.feet),
                standing: pose.footing == Footing::Ground,
                feet: pose.feet,
                footing: pose.footing,
                speed: pose.speed,
                clock: self.clock,
            },
        );
        self.walk_off = walk_off;
        if let Some(ended) = effect.ended {
            self.walk_off_line = Some(super::walk_off::line(ended));
        }
        effect.keys(keys)
    }

    /// [A1b] Whether the body was let go at a walk-off's release and is not yet down and still ([`super::walk_off::WalkOff::LetGo`]),
    /// or [item 10] is in a held sprint's held steps ([`Stay::Held`]), or [press forecast] is held for a world after a forecast
    /// press ([`Self::press_hold`]), or [utd] is settling after a gap or rim link's let-go landing ([`Stay::Settling`]): the lip
    /// guard, the landing brake and the stuck and progress watches leave it be. A let-go landing stays as the grid flew it (the
    /// builder's flight, exe = port, A385-FORMAT §1); the guard's glide forecast braked it toward the take-off instead (the back
    /// key) and walked it off the top's near edge: v54's UP_THEN_DOWN presses replayed by their own keys, 28 of 44 that got up came
    /// back down, with no move keys from the landing on all 44 stay (port; rig_real_v3 the same).
    pub fn letting_go(&self) -> bool {
        matches!(self.walk_off, super::walk_off::WalkOff::LetGo { .. })
            || self.holding_landing()
            || self.press_hold()
            || matches!(self.stay, Stay::Settling { .. })
    }

    /// [A1b] The log line of the last walk-off at release that ended, once.
    pub fn take_walk_off_line(&mut self) -> Option<String> {
        self.walk_off_line.take()
    }

    /// Whether the sprint was let go of this tick at the life's reserve (the bar), not at the map.
    pub fn released_by_bar(&self) -> bool {
        self.released_by_bar
    }

    /// [`Feel::sprint_turns`] when it is on for legs of `gait`.
    fn sprint_turns_for(&self, gait: Gait) -> Option<SprintTurns> {
        let turns = self.feel.sprint_turns?;
        match (gait, turns.gaits) {
            (Gait::Run, _) | (Gait::Cruise, SprintGaits::RunAndCruise) => Some(turns),
            _ => None,
        }
    }

    /// The sprint by the turn ahead ([`Feel::sprint_turns`]): taken up, facing the way as before, with
    /// [`SprintTurns::min_run_m`] of way left before the point it is let go of, which is [`SprintTurns::release_m`] before
    /// the next turn sharper than [`SprintTurns::sharp_deg`] or a jump, or [`Feel::sprint_until_m`] before the route's end;
    /// kept through the turns under it while the view is within [`SprintTurns::keep_facing_deg`] of the way.
    fn sprint_by_the_turns(&mut self, route: &Route, s: f32, turns: SprintTurns, settled: bool, still: f32) {
        let (to, sharp) = route.sharp_ahead(s, turns.sharp_deg.get().to_radians(), turns.merge_m.get());
        let room = to - if sharp.is_some() { turns.release_m.get() } else { self.feel.sprint_until_m };
        if !self.sprinting {
            if settled && room >= turns.min_run_m.get() {
                self.sprinting = true;
            } else if settled {
                sprint_turns::no_room(sharp.is_some());
            }
            return;
        }
        let end = if !self.walking {
            Some(sprint_turns::End::Standing)
        } else if room < 0.0 {
            Some(if sharp.is_some() { sprint_turns::End::Sharp } else { sprint_turns::End::RouteEnd })
        } else if still > turns.keep_facing_deg.get().to_radians() {
            Some(sprint_turns::End::Facing)
        } else {
            None
        };
        if let Some(end) = end {
            self.sprinting = false;
            sprint_turns::ended(end);
        }
    }

    /// The sprint by the reckoned bar ([`Motor::gauge`]): let go of at an empty bar (the client walks it under the low flag
    /// whatever the keys, A364 P10) and not taken up again before the bar is back over [`stamina::CLEAR_ABOVE`]; and let go of
    /// when a jump of the route within [`STAMINA_LOOKAHEAD_M`] would find the bar short of what the sprint there, its
    /// run-up and the jump cost ([`stamina::Reckoning::covers`]): walking, the bar comes back.
    fn sprint_by_the_bar(&mut self, route: &Route, s: f32) {
        self.released_by_bar = false;
        let Some(gauge) = self.gauge else {
            self.tired = false;
            self.short_for = None;
            return;
        };
        let (stop, start) = self.reserve.unwrap_or((STAMINA_TIRED_AT, super::stamina::CLEAR_ABOVE));
        if gauge.low || gauge.value <= stop {
            self.tired = true;
        } else if gauge.value >= start {
            self.tired = false;
        }
        if !self.sprinting {
            return;
        }
        if self.tired {
            self.sprinting = false;
            self.released_by_bar = true;
            super::stamina::counts::released_low();
            return;
        }
        let Some((k, before)) = route.next_jump(s) else {
            self.short_for = None;
            return;
        };
        if before > STAMINA_LOOKAHEAD_M {
            return;
        }
        let points = route.points();
        let take_off = points[k - 1].at;
        let sprint_jump = route.sprint_ledge(k);
        // The run to the take-off is sprinted too: a sprint-band ledge's run-up, and a sprint gap link's own run.
        let gap = self.feel.sprint_gaps && matches!(points[k].jump, Some(Leap::SprintGap(_)));
        let run_up = if sprint_jump {
            SPRINT_RUN_UP_M
        } else if gap {
            mapdata::grid::gap::SPRINT_RUN_UP_M
        } else {
            0.0
        };
        let reckoning = super::stamina::Reckoning::of(gauge);
        if !reckoning.covers(before.max(0.0), run_up) {
            self.sprinting = false;
            super::stamina::counts::saved((TICK_S * 1000.0) as u32);
            if self.short_for.is_none_or(|at| at.distance_xz(take_off) > 0.3) {
                self.short_for = Some(take_off);
                super::stamina::counts::short_segment();
                if gap && reckoning.covers(before.max(0.0), 0.0) {
                    super::stamina::counts::gap_run_short();
                }
            }
        }
    }

    /// The keys against a landing run ([`Feel::landing_cancel_deg`]): in the window after a route jump's press
    /// ([`LANDING_FROM_S`] .. [`LANDING_TO_S`]), the body carried at [`LANDING_MIN_SPEED_MS`] or more, whose run
    /// goes into a wall within its coast ([`LANDING_COAST_S`]) or away from both the route's next leg
    /// ([`LANDING_LEG_M`] on) and the goal. Counted once per jump ([`landings`]), braked only when the feel
    /// says so. None when there is nothing to cancel.
    fn landing_brake(
        &mut self,
        route: &Route,
        pose: &Pose,
        s: f32,
        clear: &impl Fn(Vec3) -> bool,
    ) -> Option<u32> {
        let LandingWatch { at, counted, from } = self.last_press?;
        let t = self.since(at);
        let first = match from {
            LandingFrom::Jump => LANDING_FROM_S,
            LandingFrom::Drop => LANDING_DROP_FROM_S,
        };
        if !(first..LANDING_TO_S).contains(&t) {
            return None;
        }
        let [vx, vz] = pose.velocity;
        let speed = vx.hypot(vz);
        if speed < LANDING_MIN_SPEED_MS {
            return None;
        }
        let carried = yaw_of([vx, vz]);
        let off = |to: Vec3| wrap(yaw_of([to.x - pose.feet.x, to.z - pose.feet.z]) - carried).abs();
        let against = off(route.point_at(s + LANDING_LEG_M)).min(off(route.end()));
        let coast = LANDING_COAST_S * speed;
        let blocked = !clear(pose.feet + Vec3::new(vx / speed * coast, 0.0, vz / speed * coast));
        let limit = self.feel.landing_cancel_deg.to_radians();
        let may = match from {
            LandingFrom::Jump => true,
            LandingFrom::Drop => self.feel.landing_cancel_drops,
        };
        let cancel = may && limit > 0.0 && (blocked || against > limit);
        if !counted {
            self.last_press = Some(LandingWatch { at, counted: true, from });
            landings::seen(from, against, blocked, cancel);
        }
        cancel.then(|| keys_toward(wrap(carried + PI - pose.yaw)))
    }

    /// Whether the route is walked to its end: within [`Feel::arrive_m`] of
    /// it (an exact spot's own radius, [`Motor::exact_end`]), and not under it ([`ARRIVE_BELOW_M`]: an end up a ledge is jumped
    /// to; [`ARRIVE_ON_LANDING_M`] when the last leg is a jump: on its
    /// landing) nor, for an exact spot's end ([`Motor::exact_end`]), over it
    /// ([`ARRIVE_ABOVE_M`]), and for any end not over it by more than [`ARRIVE_OVER_M`] (T3).
    fn end_arrival(&self, route: &Route, s: f32, feet: Vec3) -> EndArrival {
        let end = route.end();
        let below = if route.points().last().is_some_and(|p| p.jump.is_some()) {
            ARRIVE_ON_LANDING_M
        } else {
            ARRIVE_BELOW_M
        };
        let radius = self.exact_end.unwrap_or(self.feel.arrive_m);
        let over = feet.y - end.y;
        if !(route.length() - s <= radius || feet.distance_xz(end) <= radius) || end.y - feet.y > below {
            EndArrival::Short
        } else if over > self.exact_end.map_or(ARRIVE_OVER_M, |_| ARRIVE_ABOVE_M) {
            EndArrival::Over(over)
        } else {
            EndArrival::Arrived
        }
    }

    /// [T3] The route end the feet stood over this walk, not arrived at ([`EndArrival::Over`]): for the driver's nav line, once.
    pub fn take_over_end(&mut self) -> Option<(Vec3, f32)> {
        self.over_end.take()
    }

    /// The decision of one tick that walks the route while the view looks
    /// at `aim` (yaw, pitch): the legs pick the key of the eight ways
    /// nearest the way to go, as a player strafes while looking off the course.
    pub fn walk_aiming(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
        aim: (f32, f32),
    ) -> (Decision, Walked) {
        self.walk_aiming_with(route, pose, off_m, clear, aim, None)
    }

    /// [`Self::walk_aiming`] with the body model to ask when to press a route jump ([`Feel::press_forecast`], [`PressFlyer`]).
    pub fn walk_aiming_with(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
        aim: (f32, f32),
        flyer: Option<&mut dyn PressFlyer>,
    ) -> (Decision, Walked) {
        self.walk_route(route, pose, off_m, clear, WalkView::Aim(aim), flyer)
    }

    /// The sprint's own rules for a walk, as [`Self::walk_in_lane`] has always had them: a long straight (or [`Feel::sprint_turns`]),
    /// no low passage, no jump's line-up, the reckoned bar, a planned drop walked off; and the way faced by `facing` ([`SprintFacing`]).
    /// Gives whether the leg ahead is low (crouched), the turn rule taken and the straight's length.
    fn sprint_gate(&mut self, route: &Route, pose: &Pose, s: f32, jump: Option<Ahead>, facing: SprintFacing) -> (bool, Option<SprintTurns>, f32) {
        // Sprint on a long straight stretch, facing the way.
        let (straight, _) = route.straight_ahead(s, self.feel.corner);
        if self.walking && facing.faced(&self.feel) {
            self.facing_ticks += 1;
        } else {
            self.facing_ticks = 0;
        }
        // Out of a blast the sprint needs neither the facing time nor a long straight (the walks are 2-10 m), only the way
        // faced as for any sprint.
        let escaping = pose.gait == Gait::Escape;
        let settled = if escaping || matches!(facing, SprintFacing::Keys { .. }) {
            self.walking && facing.faced(&self.feel)
        } else {
            self.facing_ticks as f32 * TICK_S >= self.feel.sprint_after_s
        };
        // The legs that may run, with `sprint_turns` on: by the turn ahead, not the straight way's length. At an edge the
        // old rule decides: a long straight to start, let go before a corner. So it does within `sprint_from_m` of a jump: the
        // jump's line-up and run-up are walked into as before (a sprint jump's press is timed on the run-up's speed; reached at
        // a sprint, it came a tick early and failed at every try).
        let near_jump = route.next_jump(s).is_some_and(|(_, to)| to < self.feel.sprint_from_m);
        let turns = match (self.sprint_turns_for(pose.gait), pose.floor) {
            (Some(_), Floor::Edge) => {
                sprint_turns::at_edge(self.sprinting);
                None
            }
            (Some(_), Floor::Open) if near_jump => {
                sprint_turns::near_jump(self.sprinting);
                None
            }
            (turns, _) => turns,
        };
        if let Some(turns) = turns {
            self.sprint_by_the_turns(route, s, turns, settled, facing.still());
        } else if !self.sprinting && settled && (escaping || straight >= self.feel.sprint_from_m) {
            self.sprinting = true;
        } else if self.sprinting
            && (!self.walking
                || (straight < self.feel.sprint_until_m && !escaping)
                || facing.off(&self.feel))
        {
            self.sprinting = false;
        }
        // The releases after the turn rule still win over a sprint it holds: counted when they let it go.
        let mut held = turns.is_some() && self.sprinting;
        // Crouched where a standing body does not fit (a low passage):
        // no sprint there. Lining up for a jump: neither (a crouched body
        // does not jump).
        let low = jump.is_none() && route.low_ahead(s, LOW_AHEAD_M);
        if low || jump.is_some() {
            self.sprinting = false;
        }
        if held && !self.sprinting {
            sprint_turns::overruled(if low { sprint_turns::Overrule::Low } else { sprint_turns::Overrule::Jump });
            held = false;
        }
        // The reckoned bar: let go of the sprint at the empty bar, and short of the bar for a jump ahead.
        self.sprint_by_the_bar(route, s);
        if held && !self.sprinting {
            sprint_turns::overruled(sprint_turns::Overrule::Bar);
            held = false;
        }
        // A planned drop is a link too: timed from the lining up to it.
        if let Some(&landing) = route.drop_landings(s, DROP_WALK_AHEAD_M, self.feel.drop_truth).first() {
            let link = link_time::Link { kind: link_time::Kind::Drop, take_off: pose.feet, landing, top: None };
            if self.links.idle() {
                self.links.begin(self.clock, link, pose.feet, pose.speed);
            }
        }
        // A planned drop just ahead is walked off, not sprinted into the air, unless its flight at a sprint comes down
        // within the harmless fall as well.
        if self.feel.drop_walk && self.sprinting && !route.drop_landings(s, DROP_WALK_AHEAD_M, self.feel.drop_truth).is_empty() {
            let record = route.drop_record(s, DROP_WALK_AHEAD_M, self.feel.drop_truth);
            match record {
                // A drop a sprint would not land within the harmless fall, or one nothing is known of.
                super::path::DropRecord::Unsafe | super::path::DropRecord::Unknown => {
                    self.sprinting = false;
                    drop_walks::released(record);
                    if self.release.is_none() {
                        let dist = route.next_drop_edge_along(s, DROP_WALK_AHEAD_M, self.feel.drop_truth).map_or(0.0, |edge| (edge - s).max(0.0));
                        self.release = Some(Release { start: self.clock, dist, edge: None });
                        drop_walks::episode(record);
                    }
                }
                // A drop the sprint lands as well.
                super::path::DropRecord::Safe => drop_walks::skipped_as_safe(),
                // A descent by walk links only (a ramp, stairs): no fall, the sprint goes on.
                super::path::DropRecord::Walk | super::path::DropRecord::None => drop_walks::skipped_as_descent(),
            }
        }
        if held && !self.sprinting {
            sprint_turns::overruled(sprint_turns::Overrule::Drop);
        }
        if let Some(release) = self.release {
            match release.edge {
                None if self.sprinting => {
                    drop_walks::unresolved(false);
                    self.release = None;
                }
                Some(edge) if self.sprinting => {
                    let from = |at: u32| self.clock.wrapping_sub(at) as f32 * TICK_S;
                    drop_walks::resumed(from(edge.at), edge.landed.map(from));
                    self.release = None;
                }
                _ if self.since(release.start) > DROP_RELEASE_WATCH_S => {
                    drop_walks::unresolved(release.edge.is_some());
                    self.release = None;
                }
                _ => {}
            }
        }
        (low, turns, straight)
    }

    /// The route's next jump, if its take-off is within [`LINE_UP_FROM_M`]
    /// along the route and the body is not up it yet: where to walk to line
    /// up for it. A player lines up first and jumps from the edge: a jump
    /// goes the way the body faces and its keys push, so a jump pressed
    /// short of the take-off while steering past it flew on along the
    /// approach where the jump's way turned from it (Cologne's battery 6,
    /// `player_bots_stuck.md` §8.8-8.9).
    ///
    /// - Off the jump's line, or after a try that did not get up, it walks
    ///   to the run-up ([`RUN_UP_M`] behind the take-off on the line, or
    ///   half that, or the take-off itself, whichever it walks to straight).
    /// - On the line ([`LINED_SIDE_M`]), and in the jump ([`CARRY_S`]), it
    ///   walks along the jump's way, past the landing: the caller walks
    ///   only facing it ([`LINE_UP_GO`]) and presses at the take-off
    ///   ([`Motor::jump_key`]).
    /// - [`JUMP_TRIES`] presses that did not get it up: given up on.
    /// - [A386] A gap or rim link is pressed as the grid flew it ([`GapPress`], [`SprintPress`]).
    fn jump_ahead(
        &mut self,
        route: &Route,
        pose: &Pose,
        s: f32,
        clear: &impl Fn(Vec3) -> bool,
        flyer: Option<&mut dyn PressFlyer>,
    ) -> Option<Ahead> {
        let Some((k, before_route)) = route.next_jump(s) else {
            self.links.lost(link_time::Lost::NoJump);
            return None;
        };
        let points = route.points();
        let (take_off, landing) = (points[k - 1].at, points[k].at);
        let flown = points[k].jump.unwrap_or(Leap::Ledge);
        // [A386] A sprint link the client would play no sprint jump on now ([`Self::sprint_refused`]) is pressed by its walking
        // press (A385-FORMAT §5); with none it is refused ([`JumpEnd::Refused`]) while the refusal lasts.
        let refused = self.feel.sprint_gaps && matches!(flown, Leap::SprintGap(_)) && self.sprint_refused(pose);
        let leap = match flown {
            Leap::SprintGap(sprint) if refused => sprint.walk.map_or(flown, Leap::Gap),
            leap => leap,
        };
        let refused = refused && matches!(leap, Leap::SprintGap(_));
        let sprint_ledge = route.sprint_ledge(k);
        let sprint_gap = self.feel.sprint_gaps && matches!(leap, Leap::SprintGap(_));
        let sprint = sprint_ledge || sprint_gap;
        let band = self.feel.band_jump_gate && sprint_ledge && self.over_walk_top(landing.y - take_off.y);
        // A body in a fight or a rush climbs a low top by the sprint lift ([`Feel::fight_lift`]); the face, the run and
        // the bar are asked below.
        let lift_open = self.feel.fight_lift
            && pose.urgent
            && !pose.no_jump
            && matches!(leap, Leap::Ledge | Leap::SprintLedge)
            && landing.y - take_off.y <= LIFT_MAX_RISE_M;
        // [fix-move, owner-16 row 29] A plain jump link (no press stored) up to the standing jump's top, walked to: pressed from a
        // stand at its lead ([`LEDGE_STAND_LEAD_M`]), as the slow press of A386 is (rest at the point, then the press).
        let stand_ledge = self.feel.ledge_press == LedgePress::Stand
            && matches!(leap, Leap::Ledge)
            && !sprint
            && !lift_open
            && landing.y - take_off.y <= STANDING_JUMP_M;
        let leap = if stand_ledge {
            Leap::Gap(GapPress {
                lead: mapdata::PressLead::from_metres(LEDGE_STAND_LEAD_M),
                walk: WalkPress::Slow(0),
                share: mapdata::Share::UNFLOWN,
                aim: PressAim::STRAIGHT,
                way: None,
            })
        } else {
            leap
        };
        // [press forecast] A gap or rim link walked at the cap (and the plain ledge from a stand) is pressed by the body model's
        // forecast ([`Feel::press_forecast`]); lined up from as far as a sprint jump, so its lock is [`LOCK_TICKS`] before the zone
        // and its run-up behind that.
        let flyer = flyer.filter(|flyer| self.feel.press_forecast && flyer.ready() && matches!(leap, Leap::Gap(_)) && !sprint);
        if before_route > if sprint || lift_open || flyer.is_some() { SPRINT_LINE_UP_FROM_M } else { LINE_UP_FROM_M } {
            self.links.lost(link_time::Lost::Far);
            return None;
        }
        // [retarget] The line the grid flew the press along (`Leap::press_way`): its stored grid way where the link's landing
        // lies off it, else the take-off to the landing. Everything after (the line-up, the press point, the gate, the window,
        // the log) is measured on it.
        let way = leap.press_way(take_off, landing)?;
        let feet = pose.feet;
        if is_up(feet, take_off, landing) {
            if sprint_ledge
                && let Some(t) = self.jump_try.as_mut()
                && t.tries > 0
                && !t.sprint_counted
                && (t.take_off - take_off).length() < 0.3
                && (t.landing - landing).length() < 0.3
            {
                t.sprint_counted = true;
                sprint_jumps::up(landing.y - take_off.y);
                band_jumps::face(take_off, landing.y - take_off.y, band_jumps::Event::Up);
            }
            if sprint_gap
                && let Some(t) = self.jump_try.as_mut()
                && t.tries > 0
                && !t.sprint_counted
                && (t.take_off - take_off).length() < 0.3
                && (t.landing - landing).length() < 0.3
            {
                t.sprint_counted = true;
                sprint_gaps::across();
            }
            #[cfg(test)]
            if let Some(t) = self.jump_try.as_mut()
                && t.tries > 0
                && !t.counted
                && (t.take_off - take_off).length() < 0.3
                && (t.landing - landing).length() < 0.3
            {
                t.counted = true;
                counts::up(t.tries);
            }
            return None;
        }
        if refused {
            sprint_gaps::refused();
            return Some(Ahead {
                aim: take_off,
                lined: false,
                way,
                before: 0.0,
                side: 0.0,
                going: false,
                end: Some(JumpEnd::Refused(take_off)),
                stand: false,
                let_go: false,
                leap,
                approach: Approach::SprintGap,
                rise: landing.y - take_off.y,
                take_off_above: take_off.y - feet.y,
                lead_m: 0.0,
                least_m: 0.0,
                run_up: 0.0,
                span: take_off.distance_xz(landing),
                cast: None,
            });
        }
        // The tries at this jump, kept over a route planned again to it.
        let same = |t: &JumpTry| {
            (t.take_off - take_off).length() < 0.3
                && (t.landing - landing).length() < 0.3
                && t.pressed.is_none_or(|at| self.since(at) < TRY_KEPT_S)
                && t.band.last().is_none_or(|at| self.since(at) < TRY_KEPT_S)
                && t.lift_seen.is_none_or(|at| self.since(at) < TRY_KEPT_S)
        };
        let mut jump = match self.jump_try {
            Some(t) if same(&t) => t,
            _ => JumpTry {
                take_off,
                landing,
                tries: self.link_tries.of(take_off, landing),
                pressed: None,
                back: false,
                #[cfg(test)]
                counted: false,
                sprint_counted: false,
                band: BandTry::Approaching,
                lift: LiftTry::Open,
                lift_noted: false,
                lift_seen: None,
                lift_refused_at_face: None,
                faced: false,
                walk_up: WalkUp::ToRest,
                wait: None,
                hold: None,
            },
        };
        let in_the_air = jump.pressed.is_some_and(|at| self.since(at) < CARRY_S);
        self.lining = if self.feel.band_jump_gate && (sprint_ledge || sprint_gap) { Lining::Sprint } else { Lining::Walk };
        if band && jump.tries == 0 && jump.band == BandTry::Approaching
            && let Some(gave_up) = self.band_gave_up
            && (gave_up.take_off - take_off).length() < 0.3
            && self.since(gave_up.at) < BAND_REPICK_S
        {
            band_jumps::repicked();
            self.band_gave_up = None;
        }
        if jump.tries >= JUMP_TRIES && !in_the_air {
            if sprint_ledge && !jump.sprint_counted {
                jump.sprint_counted = true;
                sprint_jumps::gave_up(landing.y - take_off.y);
                band_jumps::face(take_off, landing.y - take_off.y, band_jumps::Event::GaveUp);
                if band {
                    self.band_gave_up = Some(GaveUp { take_off, at: self.clock });
                }
            }
            if sprint_gap && !jump.sprint_counted {
                jump.sprint_counted = true;
                sprint_gaps::gave_up();
            }
            #[cfg(test)]
            if !jump.counted {
                jump.counted = true;
                counts::gave_up();
            }
            self.keep_try(jump);
            return Some(Ahead {
                aim: take_off,
                lined: false,
                way,
                before: 0.0,
                side: 0.0,
                going: false,
                end: Some(JumpEnd::Failed(take_off)),
                stand: false,
                let_go: false,
                leap,
                approach: if sprint { Approach::Sprint } else { Approach::Walk },
                rise: landing.y - take_off.y,
                take_off_above: take_off.y - feet.y,
                lead_m: 0.0,
                least_m: 0.0,
                run_up: 0.0,
                span: take_off.distance_xz(landing),
                cast: None,
            });
        }
        let lead_m = route.ledge_lead(k).unwrap_or(0.0);
        // [A386 R83/R94] The jump's line is the flight's: for a press aimed off the link's line, the line through its press point
        // along its heading ([`aimed_line`]); every point the lining, the press and its window measure from is on it. The link's
        // own take-off stays the jump's (is it up, its tries, its log).
        let (line_from, way) = aimed_line(take_off, way, leap);
        // [press forecast] The forecast plans a walk on the take-off's floor: a body off its height (under a take-off on a riser,
        // the suite's S276: 0.91 m) is the old path's (its line, run-up, gates and press at the face) until it is up there; one in
        // the air is the forecast's (its own press, followed to its rest).
        let level = (take_off.y - feet.y).abs() <= FLOWN_RUN_UP_HEIGHT_M;
        let forecast_here = flyer.is_some() && (level || in_the_air);
        // [press forecast] Its line moved sideways to the middle of the stored side window (design §3.1).
        let line_from = match (forecast_here, leap.window()) {
            (true, Some(window)) => {
                let shift = (window.side_m.1 - window.side_m.0) / 2.0;
                Vec3::new(line_from.x + way[1] * shift, line_from.y, line_from.z - way[0] * shift)
            }
            _ => line_from,
        };
        let at = |m: f32| Vec3::new(line_from.x - way[0] * m, line_from.y, line_from.z - way[1] * m);
        // Feet on a floor under the take-off, out of reach of the jump this approach makes: not lined up and not pressed;
        // the walk follows the route up to the take-off. The lining's run-up point and its line are at the take-off's height,
        // and a flat test took a body a floor below them for one on the line: Mamayev Kurgan's (-2.90, 29.58, 105.38), its
        // three walk steps up from 28.08 cut across, pressed from 1.5 m under the take-off again and again (nav-motor's
        // pull_walk trace, 2026-11-13; A198's presses 0.08-1.50 m under).
        let under = under_reach(
            // [fix-move] A plain ledge pressed from a stand is still a ledge for the floor under it.
            if stand_ledge { Leap::Ledge } else { leap },
            take_off.y - feet.y,
            landing.y - feet.y,
            if sprint || lift_open { SPRINT_JUMP_LOW_M } else { STANDING_JUMP_M },
        );
        // The sprint lift: up this face, with the top deep enough, a clear run before it and a body the client lets sprint.
        let mut lifting = lift_open && jump.lift != LiftTry::GaveUp;
        if lifting {
            let why = if !route.ledge_top(k).is_some_and(|depth| depth >= LIFT_TOP_M) {
                Some(lifts::Refused::TopShort)
            } else if pose.sprint_block.is_some() || self.tired {
                // The client takes no sprint now (aiming, firing, a reload, a hit, the bar, a battery), or the bar is spent for
                // the motor: the lift needs the sprint held against the face for the client's hold, so the jump is the way up.
                Some(lifts::Refused::Blocked)
            } else if !matches!(jump.lift, LiftTry::Lifting { at_face: Some(_) }) && !clear(at(LIFT_RUN_UP_M)) {
                // Asked before the face only: `clear` is the body's line to the point, and from the face the run is run (the
                // bench: half the lifts left at their face were left for this).
                Some(lifts::Refused::NoRunUp)
            } else {
                None
            };
            if let Some(why) = why {
                lifting = false;
                if matches!(jump.lift, LiftTry::Lifting { at_face: Some(_) }) {
                    jump.lift_refused_at_face = Some(why);
                } else if !jump.lift_noted {
                    jump.lift_noted = true;
                    lifts::refused(why);
                }
            } else {
                jump.lift_refused_at_face = None;
            }
        }
        // A running body keeps its sprint into a walking jump up a deep top: the sprint jump carries it up and on.
        let through = self.feel.sprint_through
            && !lifting
            && pose.gait.runs()
            && !pose.no_jump
            && pose.sprint_block.is_none()
            && leap == Leap::Ledge
            && route.ledge_top(k).is_some_and(|depth| depth >= mapdata::grid::SPRINT_TOP_M)
            && clear(at(SPRINT_RUN_UP_M));
        let sprint = sprint || lifting || through;
        if lifting || through {
            self.lining = Lining::Sprint;
        }
        // A gap link is pressed at its own point: the run-up starts
        // [`mapdata::grid::gap::GAP_RUN_UP_M`] behind it, or the jump is
        // walked into from wherever the line is clear (it presses there).
        let run_up = match leap {
            // A lift is run up to from the sprint jump's run where it is clear, else from the least the lift needs.
            Leap::Ledge | Leap::SprintLedge if lifting || through => {
                [SPRINT_RUN_UP_M, LIFT_RUN_UP_M].into_iter().find(|&m| clear(at(m))).unwrap_or(LIFT_RUN_UP_M)
            }
            // A band jump runs up over the grid's run (the floor it proved straight behind the take-off), not less. The
            // point of the run may be out of sight from where the body is (it arrives along the route, round a corner):
            // then the grid's run is taken and the route is followed to the take-off; only a body that has backed off
            // from the take-off and still has no clear run behind it gives the jump up, so the route is planned again.
            Leap::Ledge | Leap::SprintLedge if band => {
                let found = [SPRINT_RUN_UP_M, mapdata::grid::SPRINT_RUN_UP_M].into_iter().find(|&m| clear(at(m)));
                if found.is_none() && jump.band != BandTry::Approaching && jump.tries < JUMP_TRIES {
                    jump.tries = JUMP_TRIES;
                    band_jumps::no_run_up();
                    #[cfg(test)]
                    eprintln!(
                        "band-no-run-up take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2}) rise {:.2}; feet ({:.2}, {:.2}, {:.2}); the points {} m and {} m behind it: {:?} {:?}",
                        take_off.x, take_off.y, take_off.z, landing.x, landing.y, landing.z, landing.y - take_off.y,
                        feet.x, feet.y, feet.z,
                        SPRINT_RUN_UP_M, mapdata::grid::SPRINT_RUN_UP_M, at(SPRINT_RUN_UP_M), at(mapdata::grid::SPRINT_RUN_UP_M)
                    );
                }
                found.unwrap_or(mapdata::grid::SPRINT_RUN_UP_M)
            }
            Leap::Ledge | Leap::SprintLedge => {
                let base = if sprint { SPRINT_RUN_UP_M } else { RUN_UP_M };
                // A press farther before the take-off is walked into from farther back.
                (lead_m > 0.0)
                    .then_some(lead_m + LEAD_RUN_UP_M)
                    .into_iter()
                    .chain([base, 0.5 * base])
                    .find(|&m| clear(at(m)))
                    .unwrap_or(0.0)
            }
            // [A386] As the grid flew the press (A385-FORMAT §1): a walking press is walked into from the back-off
            // ([`mapdata::grid::gap::GAP_RUN_UP_M`] before it); a slow one from where its walk-up from a stand starts
            // (`jump::run_up_slow`: the walk-up's `steps` steps at k / 6 of the body's cap); a sprint one is run straight along
            // the link's way from the floor the grid guarantees before its press ([`mapdata::grid::gap::SPRINT_RUN_UP_M`]).
            Leap::Gap(press) => {
                let walk_up = match press.walk {
                    WalkPress::Cap => mapdata::grid::gap::GAP_RUN_UP_M,
                    WalkPress::Slow(steps) => mapdata::controller::jump::blend_steps_m(pose.walk_cap.ms(), steps),
                };
                let m = press.lead.metres() + walk_up;
                if clear(at(m)) { m } else { press.lead.metres() }
            }
            Leap::SprintGap(press) => {
                let m = press.lead.metres() + mapdata::grid::gap::SPRINT_RUN_UP_M;
                if clear(at(m)) { m } else { press.lead.metres() }
            }
        };
        // [press forecast] The zone and the lock (design §2.4, §3.2): from the stored lead window, at the walk cap; the run-up
        // behind the lock where it is clear, so a body from rest there walks in at the cap.
        // [sprint pass] Above the standing jump's top a walk-in sprints where the body may ([`CastLink::pass`]) and its run-up behind
        // the sprint's lock is clear; else the walk-in is at the cap, its run-up and lock as before.
        let may_sprint = !self.sprint_refused(pose) && !self.carrying;
        let learned = flyer.as_deref().map(|flyer| flyer.learned(take_off, landing, pose.walk_cap.ms())).unwrap_or_default();
        let cast_zone = forecast_here.then(|| {
            let lead = match leap {
                Leap::Gap(press) => press.lead.metres(),
                _ => 0.0,
            };
            let (least, most) = leap.window().map_or((lead, lead), |window| window.lead_m);
            let cap = pose.walk_cap.ms();
            let walk_zone = ((least - ZONE_NEAR_SLACK_M).max(0.0), most + cap * ZONE_LAG_S + ZONE_FAR_EXTRA_M);
            let sprint_lock = SPRINT_PASS_ZONE.1 + LOCK_TICKS as f32 * mapdata::controller::jump::Flight { cap, dy: 0.0 }.sprint_ms() * TICK_S;
            let may_sprint = may_sprint && clear(at(cast_run_up_m(sprint_lock)));
            let (gait, zone, pace) = CastLink::pass(landing.y - take_off.y, may_sprint, learned, walk_zone, cap);
            (zone, zone.1 + LOCK_TICKS as f32 * pace * TICK_S, cap, gait, pace)
        });
        let run_up = match cast_zone {
            Some((_, lock_from, ..)) => {
                let m = cast_run_up_m(lock_from);
                if clear(at(m)) { m } else { run_up }
            }
            None => run_up,
        };
        let (dx, dz) = (feet.x - line_from.x, feet.z - line_from.z);
        let along = dx * way[0] + dz * way[1];
        let side = (dx * way[1] - dz * way[0]).abs();
        if lifting {
            // The lift stands at the face while the client holds it, then goes up; one that is not up in time is a jump.
            let mut at_face = match jump.lift {
                LiftTry::Lifting { at_face } => at_face,
                _ => None,
            };
            if at_face.is_none() && -along <= LIFT_FACE_M {
                at_face = Some(self.clock);
                lifts::tried(landing.y - take_off.y);
            }
            jump.lift_seen = Some(self.clock);
            if at_face.is_some_and(|at| self.since(at) > LIFT_WAIT_S || pose.sprint_block.is_some()) {
                jump.lift = LiftTry::GaveUp;
                lifts::failed(landing.y - take_off.y, pose.sprint_block.is_some());
                lifting = false;
            } else {
                jump.lift = LiftTry::Lifting { at_face };
            }
        }
        let on_line =
            !under && side <= LINED_SIDE_M && along <= LINED_PAST_M && along >= -(run_up + LINED_BEHIND_M);
        if jump.back && !in_the_air {
            self.links.backing();
        }
        if jump.back && (at(run_up).distance_xz(feet) <= AT_RUN_UP_M || (run_up == 0.0 && on_line))
        {
            jump.back = false;
        }
        // [A386] A slow press: the body comes to rest at its run-up point (no move key, [`Ahead::stand`]), then walks up to the
        // press. A back-off or a jump in the air starts it again.
        let slow = matches!(leap, Leap::Gap(GapPress { walk: WalkPress::Slow(_), .. }));
        // The walk-up is the one from the rest at the run-up point: a body off the jump's line (gone round, pushed away, back
        // from a fight) comes to rest there again.
        if !slow || jump.back || in_the_air || !on_line {
            jump.walk_up = WalkUp::ToRest;
        }
        // [A386] A flown slow press rests within the flight's tested window of its run-up point ([`FlownWindow`]): the walk-up
        // carries a rest off the line on to the press.
        let rest_near_at = |p: Vec3| {
            let (dx, dz) = (p.x - line_from.x, p.z - line_from.z);
            let (along, side) = (dx * way[0] + dz * way[1], (dx * way[1] - dz * way[0]).abs());
            if leap.flown() {
                (along + run_up).abs() <= FlownWindow::LEAD_M && side <= FlownWindow::SIDE_M
            } else if stand_ledge {
                // [fix-move] Within the leads the exe landed from a stand ([`LEDGE_STAND_LEAD_M`] either side of the middle).
                (along + run_up).abs() <= LEDGE_STAND_LEAD_M && side <= LINED_SIDE_M
            } else {
                at(run_up).distance_xz(p) <= AT_RUN_UP_M
            }
        };
        let rest_near = rest_near_at(feet);
        let at_rest_point = slow && jump.walk_up == WalkUp::ToRest && !in_the_air && rest_near;
        if at_rest_point && pose.speed < STILL_MS {
            jump.walk_up = WalkUp::Walking;
        }
        // [loops] The keys are let go where the body comes to rest inside the window, not where the feet enter it: a body walked
        // in at the walk cap and let go only inside the window slid out of it before it was still (the owner's 3 matches on the
        // final build: 313 of 350 slow-press waits inside the window were at 0.3 m/s or more; LOOPS.md cause 1), and the slow
        // press was waited at forever. Its rest if every key goes now: [`let_go_travel_m`] along its last step's way.
        let travel = let_go_travel_m(pose.speed);
        let moving = pose.velocity[0].hypot(pose.velocity[1]).max(1e-6);
        let rest = Vec3::new(feet.x + pose.velocity[0] / moving * travel, feet.y, feet.z + pose.velocity[1] / moving * travel);
        let stops_near = slow && jump.walk_up == WalkUp::ToRest && !in_the_air && pose.speed >= STILL_MS && rest_near_at(rest);
        if stops_near && !rest_near && flyer.is_none() {
            slow_rests::let_go_early();
        }
        let stand = (at_rest_point || stops_near) && jump.walk_up == WalkUp::ToRest;
        // [A386] A route jump's landing stays ([`Stay`]): the move keys let go from its first ground step until the body is at
        // rest, then the route's walk goes on. [utd] Every route jump, the route's next corner on the same top or not: v54's
        // UP_THEN_DOWN presses replayed in the client's body by their own keys (rig_real_v3 the same on every step), 44 got up
        // and 28 of them came back down with the walk on at once and the lip guard braking it (the back key toward the take-off);
        // with no move keys from the landing on, all 44 stay; with the forward key held, 23 come down. Before, only a gap or rim
        // link whose route went on off the top let go.
        let let_go = true;
        // [press forecast] This tick's keys by the forecast ([`Self::cast_tick`]); the slow press's rest box and walk-up are not used.
        let cast = match (flyer, cast_zone) {
            (Some(flyer), Some((zone, lock_from, cap, gait, pace))) => {
                let link = CastLink {
                    take_off,
                    landing,
                    line_from,
                    way,
                    zone,
                    lock_from,
                    cap,
                    gait,
                    pace,
                    on_line,
                    side,
                    level,
                    in_the_air,
                    may_press: !pose.no_jump && !self.carrying && jump.pressed.is_none_or(|at| self.since(at) >= JUMP_AGAIN_S.max(CARRY_S)),
                    after: if let_go { super::body::AfterLanding::Hold } else { super::body::AfterLanding::WalkOn },
                    takeoff: match leap {
                        Leap::Gap(GapPress { lead, walk: WalkPress::Slow(steps), .. }) => Some(StoredRest {
                            lead: lead.metres() + mapdata::controller::jump::blend_steps_m(cap, steps),
                            steps: u32::from(steps),
                        }),
                        // A press flown at the walk cap is not made from rest; the others are not pressed by the forecast (`flyer`
                        // above: gap and rim links alone, not sprinting).
                        Leap::Gap(GapPress { walk: WalkPress::Cap, .. }) | Leap::Ledge | Leap::SprintLedge | Leap::SprintGap(_) => None,
                    },
                };
                Some(self.cast_tick(&mut jump, &link, pose, flyer))
            }
            _ => {
                self.cast = None;
                None
            }
        };
        self.cast_keys = cast;
        let stand = match cast {
            Some(cast) => matches!(cast, CastKeys::Stand | CastKeys::Hold),
            None => stand,
        };
        // A sprint gap link is lined up only over its last metres: the run before it follows the route and may turn onto
        // the jump's way (the run along a rail, the jump across it).
        // A lift that has reached its face is on the jump's line until it is up: the climb carries the body past the
        // take-off, which is no reason to turn it back to the run-up.
        let climbing = lifting && matches!(jump.lift, LiftTry::Lifting { at_face: Some(_) });
        let lined = in_the_air
            || climbing
            || match cast {
                Some(cast) => cast != CastKeys::Approach && on_line && !jump.back,
                None => on_line && !jump.back && (!slow || jump.walk_up == WalkUp::Walking),
            };
        let aim = if lined && matches!(cast, Some(CastKeys::Walk(_) | CastKeys::Press(_))) {
            // [press forecast] Locked: along the way from where the feet are (the plan's chain runs parallel to the line).
            let past = 3.0f32.max(take_off.distance_xz(landing) + 1.0);
            Vec3::new(feet.x + way[0] * past, landing.y, feet.z + way[1] * past)
        } else if lined && matches!(cast, Some(CastKeys::Line(_))) {
            // [press forecast] Onto the press's line (the side window's middle) before the lock: a point on it [`LINE_CONVERGE_M`]
            // ahead of the feet's own place along it. Map 91: bodies locked at their side came to rest 0.12-0.21 m to the left,
            // where the exe's presses come down short (#2277) and the forecast said so; no press was found from those rests.
            let m = along + LINE_CONVERGE_M;
            Vec3::new(line_from.x + way[0] * m, landing.y, line_from.z + way[1] * m)
        } else if lined {
            // Along the jump's way, past the landing (a gap link's lands
            // up to 2 m on).
            let past = 3.0f32.max(take_off.distance_xz(landing) + 1.0);
            Vec3::new(
                line_from.x + way[0] * past,
                landing.y,
                line_from.z + way[1] * past,
            )
        } else if let Some(m) = cast_zone
            .filter(|_| cast.is_some() && !jump.back && !under)
            .map(|(_, lock_from, ..)| lock_from)
            .filter(|&lock_from| along <= -lock_from && along >= -(run_up + LINED_BEHIND_M))
            .map(|lock_from| (along + LINE_CONVERGE_M.max(CAST_PURSUIT_SIDES * side)).min(-lock_from))
        {
            // [press forecast] Off the line between the run-up and the lock: onto the line ahead (pure pursuit), at most to the
            // lock. Aimed back at the run-up point, a body that came onto the line across it at the cap overshot past
            // [`LINED_SIDE_M`], turned back to the run-up, crossed again, and so on until the try's wait spent its tries (the
            // suite's S089 and S276: 14 s each, a run-up point 3.1-3.2 m out reached at 90 degrees to the line).
            Vec3::new(line_from.x + way[0] * m, landing.y, line_from.z + way[1] * m)
        } else if !under && clear(at(run_up)) {
            at(run_up)
        } else if let Some(rest) = (!under && slow && jump.walk_up == WalkUp::ToRest)
            .then(|| rest_in_window(run_up, at, &rest_near_at, &clear))
            .flatten()
        {
            // [map 91] A slow press's rest point the body has no line to (no floor there in the walk grid): the clear point
            // nearest it that the rest test takes ([`rest_in_window`]). The route's way ends at the take-off, out of the
            // window, and the rest was waited at forever: Mamayev Kurgan's rise (-22.60, 24.27, 57.88), its rest 0.4 m
            // behind on no grid floor, a raised floor 0.2-0.3 m behind in the window.
            rest
        } else {
            // The run-up not in a line yet (round a corner): the route, up
            // to the take-off.
            let ahead = self.feel.look_ahead_m.min(before_route.max(0.0));
            self.look_ahead(route, s, ahead, clear, self.heights()).0
        };
        // The way the feet went since the last tick (the hop's trail): a
        // body facing the way but still moving off it (back from the
        // run-up, the walk's blend) is not pressed for.
        let going = self
            .trail
            .back()
            .filter(|&&(at, _)| self.clock.wrapping_sub(at) <= 1)
            .is_none_or(|&(_, before)| {
                let (mx, mz) = (feet.x - before.x, feet.z - before.z);
                let moved = mx.hypot(mz);
                moved < STANDING_M || mx * way[0] + mz * way[1] >= GOING_TURN.cos() * moved
            });
        self.keep_try(jump);
        let kind = match leap {
            Leap::Ledge | Leap::SprintLedge if lifting => link_time::Kind::Lift,
            Leap::Ledge if through => link_time::Kind::Through,
            Leap::Ledge => link_time::Kind::Walking,
            Leap::SprintLedge => link_time::Kind::SprintBand,
            Leap::SprintGap(_) if self.feel.sprint_gaps => link_time::Kind::SprintGap,
            Leap::Gap(_) | Leap::SprintGap(_) => link_time::Kind::Gap,
        };
        let top = route.ledge_top(k);
        self.links.begin(self.clock, link_time::Link { kind, take_off, landing, top }, feet, pose.speed);
        Some(Ahead {
            aim,
            lined,
            way,
            before: -along,
            side,
            going,
            end: None,
            stand,
            let_go,
            leap,
            approach: if lifting {
                Approach::Lift
            } else if stand_ledge {
                Approach::Stand
            } else if through {
                Approach::Through
            } else if sprint_gap {
                Approach::SprintGap
            } else if sprint {
                Approach::Sprint
            } else {
                Approach::Walk
            },
            rise: landing.y - take_off.y,
            take_off_above: take_off.y - feet.y,
            lead_m,
            least_m: route.ledge_least(k).unwrap_or(0.0),
            run_up,
            span: take_off.distance_xz(landing),
            cast,
        })
    }

    /// The jump of this tick up the route's next ledge ([`Self::jump_ahead`]):
    /// on the jump's line, walking and facing its way within
    /// [`JUMP_FACING`] (`still`) and going it ([`Ahead::going`]), as the
    /// body walks over the take-off
    /// ([`JUMP_LEAD_S`] ahead at its `speed`), and not in a jump or within
    /// [`JUMP_AGAIN_S`] of the last press, nor hurt so it does not jump
    /// ([`Pose::no_jump`]: no press, so no try is spent on a jump the game
    /// would not take). Each press counts a try; the next waits for the
    /// run-up.
    ///
    /// [stuck watch] The motor owns a body lining up for a route jump (the stuck watch is paused then, `Motor::lining_up`), so
    /// every hold there has the try's own deadline: a tick that presses nothing with the walk held and the body still
    /// ([`STILL_MS`]) runs the try's wait as the press point's does ([`Self::hold_tick`]): pushing into a wall on the way to the
    /// take-off, under a take-off out of reach, against another body. After [`PRESS_WAIT_S`] the try is spent, and after
    /// [`JUMP_TRIES`] the link fails ([`JumpEnd::Failed`]), shut to the body's searches and told to the match
    /// (`Stuck::failed_jump`).
    fn jump_key(&mut self, ahead: &Ahead, still: f32, pose: &Pose) -> u32 {
        let keys = self.press_key(ahead, still, pose);
        // [press forecast] The forecast's own deadline covers a body at its lock; one walked to the line by the approach (not
        // locked: off the line, under the take-off's height) keeps the try's wait, as before.
        if keys & key::JUMP == 0
            && ahead.cast.is_none_or(|cast| matches!(cast, CastKeys::Approach | CastKeys::Line(_)))
            && self.walking
            && pose.speed < STILL_MS
            && let Some(mut jump) = self.jump_try
            && jump.pressed.is_none_or(|at| self.since(at) >= JUMP_AGAIN_S.max(CARRY_S))
        {
            let tries = jump.tries;
            self.hold_tick(&mut jump);
            press_waits::blocked();
            // [press forecast] A forecast try the wait spent before its lock writes its line too (the forecast's own spends do).
            if jump.tries != tries
                && let Some(cast) = self.cast.as_ref().filter(|cast| matches!(cast.state, CastState::Approach))
            {
                self.cast_line = Some(format!(
                    "{}press forecast: try {} spent by the try's wait (still {PRESS_WAIT_S:.1} s, not locked) at ({:.2}, {:.2}, {:.2}){}{}; take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2})",
                    super::nav_log::PREFIX,
                    jump.tries,
                    pose.feet.x,
                    pose.feet.y,
                    pose.feet.z,
                    if cast.notes.is_empty() { "" } else { "; plans: " },
                    cast.notes,
                    cast.take_off.x,
                    cast.take_off.y,
                    cast.take_off.z,
                    cast.landing.x,
                    cast.landing.y,
                    cast.landing.z
                ));
            }
        }
        self.line_hold_tick(keys & key::JUMP != 0, pose);
        keys
    }

    /// [T1] A line-up tick of the route jump's try ([`LineHold`]): one that pressed nothing, not in a press's flight, runs the try's
    /// hold; once it has lasted [`LINE_HOLD_S`] the try is spent as a back-off spends it, with a line ([`Self::take_line_hold_line`]).
    fn line_hold_tick(&mut self, pressed: bool, pose: &Pose) {
        let Some(mut jump) = self.jump_try else {
            return;
        };
        let flying = jump.pressed.is_some_and(|at| self.since(at) < JUMP_AGAIN_S.max(CARRY_S));
        if pressed || flying || jump.tries >= JUMP_TRIES {
            if jump.hold.take().is_some() {
                self.jump_try = Some(jump);
            }
            return;
        }
        let hold = match jump.hold {
            Some(hold) if hold.tries == jump.tries && self.since(hold.last) <= LINE_HOLD_GAP_S => LineHold { last: self.clock, ..hold },
            _ => LineHold { since: self.clock, last: self.clock, tries: jump.tries },
        };
        if self.since(hold.since) >= LINE_HOLD_S {
            jump.tries += 1;
            jump.back = true;
            jump.wait = None;
            jump.hold = None;
            self.links.backed_off();
            self.line_hold_line = Some(format!(
                "{}jump try {} spent by its line-up hold ({LINE_HOLD_S:.1} s, no press) at ({:.2}, {:.2}, {:.2}), speed {:.1} m/s; take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2})",
                super::nav_log::PREFIX,
                jump.tries,
                pose.feet.x,
                pose.feet.y,
                pose.feet.z,
                pose.speed,
                jump.take_off.x,
                jump.take_off.y,
                jump.take_off.z,
                jump.landing.x,
                jump.landing.y,
                jump.landing.z
            ));
        } else {
            jump.hold = Some(hold);
        }
        self.keep_try(jump);
    }

    /// [T1] The log line of the last try a line-up hold spent ([`Self::line_hold_tick`]), once (for the driver's nav log).
    pub fn take_line_hold_line(&mut self) -> Option<String> {
        self.line_hold_line.take()
    }

    /// [loops] A tick of the try's wait ([`PressWait`]): from its first tick at this try; once it has lasted [`PRESS_WAIT_S`]
    /// the try is spent as a back-off spends it, so the link fails after [`JUMP_TRIES`].
    fn hold_tick(&mut self, jump: &mut JumpTry) {
        let wait = match jump.wait {
            Some(wait) if wait.tries == jump.tries => wait,
            _ => PressWait { since: self.clock, tries: jump.tries },
        };
        if self.since(wait.since) >= PRESS_WAIT_S {
            jump.tries += 1;
            jump.back = true;
            jump.wait = None;
            self.links.backed_off();
            press_waits::spent();
        } else {
            jump.wait = Some(wait);
        }
        self.keep_try(*jump);
    }

    /// [press forecast] This tick of the forecast press of `link` ([`Feel::press_forecast`], design §2-§3): its keys. The state is the
    /// link's ([`PressCast`]), started again at each try; `jump`'s tries are spent here when the forecast finds no press.
    fn cast_tick(&mut self, jump: &mut JumpTry, link: &CastLink, pose: &Pose, flyer: &mut dyn PressFlyer) -> CastKeys {
        let Some(body) = flyer.body() else {
            return CastKeys::Approach;
        };
        let same_link = |cast: &PressCast| (cast.take_off - link.take_off).length() < 0.3 && (cast.landing - link.landing).length() < 0.3;
        let mut cast = match self.cast.take() {
            Some(cast) if same_link(&cast) => cast,
            _ => PressCast {
                take_off: link.take_off,
                landing: link.landing,
                tries: jump.tries,
                since: None,
                state: CastState::Approach,
                why: None,
                rests: Vec::new(),
                taps: 0,
                asks: 0,
                notes: String::new(),
            },
        };
        if cast.tries != jump.tries {
            cast.tries = jump.tries;
            cast.since = None;
            cast.state = CastState::Approach;
            cast.why = None;
            cast.taps = 0;
            cast.asks = 0;
            cast.notes.clear();
        }
        let keys = self.cast_step(&mut cast, jump, link, pose, &body, flyer);
        self.cast = Some(cast);
        keys
    }

    /// [`Self::cast_tick`]'s transition: from the cast's state and this tick's body, its next state and the keys.
    fn cast_step(&mut self, cast: &mut PressCast, jump: &mut JumpTry, link: &CastLink, pose: &Pose, body: &Estimate, flyer: &mut dyn PressFlyer) -> CastKeys {
        if jump.back || link.in_the_air {
            cast.state = CastState::Approach;
            return if jump.back { CastKeys::Approach } else { CastKeys::Line(link.gait) };
        }
        let before = link.before(body.feet);
        let at_lock = link.on_line && link.level && before <= link.lock_from;
        // [try deadline] The deadline runs from the body's last arrival at the lock: a body put back out of it (pushed back by a
        // teammate at a crowded take-off, off the line's band or off its level) starts it again when it is back. batt-m3's spawn
        // exit: tries spent "no press 2 s after the lock" 2-4 m out while teammates held the body back, then the landing shut.
        if !at_lock && cast.since.is_some() {
            cast.since = None;
            cast.note(&format!("deadline restarted: off the lock at {before:.2} m out (the lock from {:.2} m)", link.lock_from));
        }
        if at_lock && cast.since.is_none() {
            cast.since = Some(self.clock);
        }
        if cast.since.is_some_and(|since| self.since(since) > PLAN_DEADLINE_S) {
            self.cast_spend(cast, jump, link, body, CastWhy::Deadline);
            return CastKeys::Approach;
        }
        let speed = body.velocity[0].hypot(body.velocity[1]);
        // The body must come to rest short of the zone's near end from here on (design §3.4 step 1).
        let bail = before <= link.zone.0 + let_go_travel_m(speed) + speed * TICK_S;
        // [press forecast] What the match learned of the link (design §9.5): a walk-in with no run, or a rest that got up, skips
        // the walk-in; the body comes to rest at the learned rest, or at the bail-out, and asks from there. [sprint pass] A sprint
        // walk-in is skipped for neither: it is the human jump, and it is made only until one found no run here ([`CastLink::pass`]).
        let learned = flyer.learned(link.take_off, link.landing, link.cap);
        let skip_walk_in = link.gait == CastGait::Walk && (learned.walk_in == WalkIn::NoRun || learned.rest_lead.is_some());
        let line = CastKeys::Line(link.gait);
        let walk_in = match link.gait {
            CastGait::Walk => "walk-in",
            CastGait::Sprint => "sprint walk-in",
        };
        let state = std::mem::replace(&mut cast.state, CastState::Approach);
        let (state, keys) = match state {
            CastState::Approach if !link.on_line => (CastState::Approach, CastKeys::Approach),
            CastState::Approach if !at_lock || !link.may_press => (CastState::Approach, if at_lock && bail { CastKeys::Stand } else { line }),
            CastState::Approach if skip_walk_in => {
                let stop = learned.rest_lead.map_or(bail, |lead| before <= lead + let_go_travel_m(speed));
                if stop {
                    press_casts::count(press_casts::Slot::LearnedSkip);
                    cast.note(&format!(
                        "walk-in skipped ({}), stopping at {before:.2} m out",
                        learned.rest_lead.map_or(String::from("no run here this match"), |lead| format!("a rest at {lead:.2} m got up this match"))
                    ));
                    (CastState::Stopping, CastKeys::Stand)
                } else {
                    (CastState::Approach, line)
                }
            }
            CastState::Approach if link.side > LOCK_SIDE_M || wrap(yaw_of(link.way) - pose.yaw).abs() > LOCK_YAW_RAD => {
                if bail { (CastState::Stopping, CastKeys::Stand) } else { (CastState::Approach, line) }
            }
            CastState::Approach => match flyer.chain(body, link.gait.keys(), link.chain_ticks(before)) {
                None if bail => (CastState::Stopping, CastKeys::Stand),
                None => (CastState::Approach, line),
                Some(chain) => match Plan::new(self.clock, Ask::Moving { zone: link.zone, gait: link.gait }, press_casts::chained_with(chain), |p| link.before(p)) {
                    Some(plan) => {
                        press_casts::count(press_casts::Slot::Planned);
                        if link.gait == CastGait::Sprint {
                            press_casts::count(press_casts::Slot::SprintPlanned);
                        }
                        self.cast_planned(cast, link, body, plan, flyer, bail)
                    }
                    None => {
                        press_casts::count(press_casts::Slot::NoZone);
                        cast.note(&format!("{walk_in}: no tick in the zone from {before:.2} m out at {speed:.2} m/s"));
                        if bail { (CastState::Stopping, CastKeys::Stand) } else { (CastState::Approach, line) }
                    }
                },
            },
            CastState::Planned(plan) => self.cast_planned(cast, link, body, plan, flyer, bail),
            // At rest: the stop blend's last step leaves no speed (a body still creeping would leave the chain's first place).
            CastState::Stopping if speed > super::press_plan::SAME_VELOCITY_MS => (CastState::Stopping, CastKeys::Stand),
            // At rest: turned to the way first, so the walk-up goes along the line (the ask flies the body as it faces).
            CastState::Stopping if wrap(yaw_of(link.way) - pose.yaw).abs() > LOCK_YAW_RAD => (CastState::Stopping, CastKeys::Stand),
            // [take-off rest] The try's first rest is asked where the body came to it, as before; a later one (the first found no
            // press, [`Self::rest_found_none`]) is tapped onto the link's take-off rest first, and asked there.
            CastState::Stopping => match if cast.asks == 0 { first_ask(link, body.feet) } else { takeoff_need(link, body.feet, cast.taps, link.rest_at(cast.asks)) } {
                TakeOffNeed::Ask(_) if cast.rests.iter().any(|rest| rest.distance_xz(body.feet) < SAME_REST_M) => {
                    self.cast_spend(cast, jump, link, body, CastWhy::RestAgain);
                    (CastState::Approach, CastKeys::Approach)
                }
                TakeOffNeed::Move { keys, at } => (CastState::Sizing(Sizing::new(keys, at)), CastKeys::Stand),
                // [take-off rest] The stored press is its own rest's alone: off it after the taps, the try is spent, as the first
                // ask's refusal spent it before.
                TakeOffNeed::Ask(RestPlace::Off) if cast.asks >= 1 => {
                    self.cast_spend(cast, jump, link, body, CastWhy::OffStoredRest);
                    (CastState::Approach, CastKeys::Approach)
                }
                TakeOffNeed::Ask(place) => match flyer.chain(body, key::FORWARD, link.rest_ticks(cast.asks)) {
                    None => (CastState::Stopping, CastKeys::Stand),
                    Some(chain) => match Plan::new(self.clock, Ask::Rest, chain, |p| link.before(p)).map(|plan| link.stored_plan(plan, cast.asks)) {
                        Some(plan) => {
                            press_casts::count(press_casts::Slot::RestAsk);
                            press_casts::chained();
                            // [Slow(5)] A stored 5-step walk-up asked with its 6th step, the late neighbour.
                            if link.rest_ticks(cast.asks) > super::press_plan::REST_STEPS_MAX {
                                takeoff_rests::count(takeoff_rests::Slot::Slow5Asked);
                                cast.note("stored press Slow(5): asked with its 6th step, the late neighbour");
                            }
                            cast.asks += 1;
                            match place {
                                RestPlace::OnTakeOff => takeoff_rests::count(takeoff_rests::Slot::AskedOn),
                                RestPlace::Off => takeoff_rests::count(takeoff_rests::Slot::AskedOff),
                                RestPlace::Unplaced => {}
                            }
                            (CastState::Asking(plan), CastKeys::Hold)
                        }
                        None => (CastState::Stopping, CastKeys::Stand),
                    },
                },
            },
            // [take-off rest] A tap's length sized at rest, one forecast a poll; a body that moves meanwhile comes to rest again.
            CastState::Sizing(_) if speed > super::press_plan::SAME_VELOCITY_MS => (CastState::Stopping, CastKeys::Stand),
            CastState::Sizing(sizing) => match flyer.tap(body, sizing.keys, sizing.held) {
                None => (CastState::Sizing(sizing), CastKeys::Stand),
                Some(rest) => {
                    press_casts::chained();
                    match sizing.step(link, body.feet, rest.feet) {
                        SizeStep::Longer(next) => (CastState::Sizing(next), CastKeys::Stand),
                        SizeStep::Tap { held, to } => {
                            cast.taps += 1;
                            takeoff_rests::count(takeoff_rests::Slot::Taps);
                            cast.note(&format!(
                                "take-off rest: tap {} of {} {} for {held} ticks from {before:.2} m out, {:.2} m beside the line, to {:.2} m out, {:.2} m beside (the rest at {:.2} m)",
                                cast.taps,
                                TAKEOFF_TAPS_MAX,
                                key_name(sizing.keys),
                                link.side_of(body.feet),
                                link.before(to),
                                link.side_of(to),
                                sizing.at
                            ));
                            // [try deadline] A tap starts it again, as an arrival at the lock: the taps are bounded ([`TAKEOFF_TAPS_MAX`]).
                            cast.since = Some(self.clock);
                            (CastState::Placing { keys: sizing.keys, until: self.clock + held }, CastKeys::Tap(sizing.keys))
                        }
                        SizeStep::None { held, to } => {
                            cast.note(&format!(
                                "take-off rest: no {} tap brings the rest at {before:.2} m out, {:.2} m beside the line nearer (the nearest: {held} ticks to {:.2} m out, {:.2} m beside)",
                                key_name(sizing.keys),
                                link.side_of(body.feet),
                                link.before(to),
                                link.side_of(to)
                            ));
                            cast.taps = TAKEOFF_TAPS_MAX;
                            (CastState::Stopping, CastKeys::Stand)
                        }
                    }
                }
            },
            CastState::Placing { keys, until } if self.clock < until => (CastState::Placing { keys, until }, CastKeys::Tap(keys)),
            CastState::Placing { .. } => (CastState::Stopping, CastKeys::Stand),
            CastState::Asking(plan) if !same_body(body, plan.at(0)) && creeps(body, plan.at(0)) => {
                press_casts::count(press_casts::Slot::Creeps);
                cast.note(&format!(
                    "rest creeps off ({:.2}, {:.2}) by {:.3} m with no key: asked from the end of a hold",
                    plan.at(0).feet.x,
                    plan.at(0).feet.z,
                    body.feet.distance_xz(plan.at(0).feet)
                ));
                (CastState::Creeping(Creep::Seen), CastKeys::Hold)
            }
            CastState::Creeping(creep) => self.cast_creep(cast, jump, link, body, creep, flyer, bail),
            CastState::Asking(mut plan) => {
                if !same_body(body, plan.at(0)) {
                    press_casts::count(press_casts::Slot::Moved);
                    cast.note(&format!("rest moved off ({:.2}, {:.2}): asked again", plan.at(0).feet.x, plan.at(0).feet.z));
                    (CastState::Stopping, CastKeys::Stand)
                } else {
                    self.cast_fly(&mut plan, link, flyer);
                    match plan.decide(self.clock) {
                        Choice::Pending => (CastState::Asking(plan), CastKeys::Hold),
                        Choice::Press { .. } => {
                            cast.note(&format!("rest at ({:.2}, {:.2}, {:.2}), {:.2} m out: steps {}", body.feet.x, body.feet.y, body.feet.z, before, plan.text()));
                            plan.start(self.clock);
                            self.cast_planned(cast, link, body, plan, flyer, bail)
                        }
                        Choice::NoLanding { flown, longest, .. } => {
                            if (1..MIN_RUN).contains(&longest) {
                                press_casts::count(press_casts::Slot::Narrow);
                            }
                            cast.note(&format!("rest at ({:.2}, {:.2}, {:.2}), {:.2} m out: steps {}", body.feet.x, body.feet.y, body.feet.z, before, plan.text()));
                            cast.rests.push(body.feet);
                            if Self::rest_found_none(cast, link, body.feet) {
                                (CastState::Stopping, CastKeys::Stand)
                            } else {
                                self.cast_spend(cast, jump, link, body, CastWhy::NoPressFromRest { flown, longest });
                                (CastState::Approach, CastKeys::Approach)
                            }
                        }
                    }
                }
            }
        };
        cast.state = state;
        keys
    }

    /// [take-off rest] The try's rest ask at `feet` found no press: whether the try goes on to the link's next take-off rest
    /// ([`CastLink::rest_at`]) instead of being spent: there is one, the rest is off it, and the try has taps left. The rest
    /// asked is kept ([`CastWhy::RestAgain`] if a tap brings it nowhere).
    fn rest_found_none(cast: &mut PressCast, link: &CastLink, feet: Vec3) -> bool {
        let next = link.rest_at(cast.asks);
        let on = cast.taps < TAKEOFF_TAPS_MAX && next.is_some() && link.rest_place(feet, next) == RestPlace::Off;
        if let Some(at) = next.filter(|_| on) {
            takeoff_rests::count(takeoff_rests::Slot::ToTakeOff);
            cast.note(&format!(
                "take-off rest: no press where it came to rest, {:.2} m out: to the take-off rest at {at:.2} m",
                link.before(feet)
            ));
        }
        on
    }

    /// [press forecast, S108] A creeping rest's tick ([`Creep`]): the hold chained, the walk-up from its end chained and flown while
    /// the body holds along it, and pressed from the hold's end; a body off the hold (a world's fix, a push) is asked again.
    #[allow(clippy::too_many_arguments)]
    fn cast_creep(
        &mut self,
        cast: &mut PressCast,
        jump: &mut JumpTry,
        link: &CastLink,
        body: &Estimate,
        creep: Creep,
        flyer: &mut dyn PressFlyer,
        bail: bool,
    ) -> (CastState, CastKeys) {
        let held = |state: Creep| (CastState::Creeping(state), CastKeys::Hold);
        match creep {
            Creep::Seen => match flyer.chain(body, 0, CREEP_HOLD_TICKS) {
                None => held(Creep::Seen),
                Some(path) => held(Creep::Held(Hold { lock: self.clock, path: press_casts::chained_with(path) })),
            },
            Creep::Held(hold) | Creep::Asking(hold, _) if !hold.follows(body, self.clock) => {
                press_casts::count(press_casts::Slot::Moved);
                cast.note("creeping rest off its hold: asked again");
                held(Creep::Seen)
            }
            Creep::Held(hold) => match flyer.chain(hold.end(), key::FORWARD, link.rest_ticks(cast.asks)) {
                None => held(Creep::Held(hold)),
                Some(chain) => match Plan::new(hold.end_tick(), Ask::Rest, press_casts::chained_with(chain), |p| link.before(p))
                    .map(|plan| link.stored_plan(plan, cast.asks))
                {
                    Some(plan) => {
                        press_casts::count(press_casts::Slot::RestAsk);
                        cast.asks += 1;
                        held(Creep::Asking(hold, plan))
                    }
                    None => (CastState::Stopping, CastKeys::Stand),
                },
            },
            Creep::Asking(hold, mut plan) => {
                self.cast_fly(&mut plan, link, flyer);
                let end = *hold.end();
                let rest = |plan: &Plan| {
                    format!(
                        "rest at the hold's end ({:.2}, {:.2}, {:.2}), {:.2} m out: steps {}",
                        end.feet.x,
                        end.feet.y,
                        end.feet.z,
                        link.before(end.feet),
                        plan.text()
                    )
                };
                match plan.decide(self.clock) {
                    Choice::Press { .. } if self.clock == hold.end_tick() => {
                        cast.note(&rest(&plan));
                        plan.start(self.clock);
                        self.cast_planned(cast, link, body, plan, flyer, bail)
                    }
                    Choice::Press { .. } | Choice::Pending if self.clock < hold.end_tick() => held(Creep::Asking(hold, plan)),
                    Choice::Press { .. } | Choice::Pending => {
                        cast.note(&format!("creeping rest: the ask not flown by the hold's end ({}): asked again", plan.text()));
                        held(Creep::Seen)
                    }
                    Choice::NoLanding { flown, longest, .. } => {
                        if (1..MIN_RUN).contains(&longest) {
                            press_casts::count(press_casts::Slot::Narrow);
                        }
                        cast.note(&rest(&plan));
                        cast.rests.push(end.feet);
                        if Self::rest_found_none(cast, link, end.feet) {
                            (CastState::Stopping, CastKeys::Stand)
                        } else {
                            self.cast_spend(cast, jump, link, body, CastWhy::NoPressFromRest { flown, longest });
                            (CastState::Approach, CastKeys::Approach)
                        }
                    }
                }
            }
        }
    }

    /// [press forecast] A live plan's tick: the body where its chain put it, the next flight flown, and the press rule's word.
    fn cast_planned(&mut self, cast: &mut PressCast, link: &CastLink, body: &Estimate, mut plan: Plan, flyer: &mut dyn PressFlyer, bail: bool) -> (CastState, CastKeys) {
        let rest = plan.ask() == Ask::Rest;
        let gait = plan.gait();
        let walk_in = match gait {
            CastGait::Walk => "walk-in",
            CastGait::Sprint => "sprint walk-in",
        };
        if plan.expected(self.clock).is_none_or(|expected| !same_body(body, expected)) {
            press_casts::count(press_casts::Slot::Moved);
            cast.note(&format!(
                "{}: body off the chain at plan tick {} ({:.2} m out) {}",
                if rest { "rest walk-up" } else { walk_in },
                self.clock.wrapping_sub(plan.lock()),
                link.before(body.feet),
                plan.text()
            ));
            cast.why = Some(CastWhy::Moved);
            // [try deadline] Pushed off the plan's chain: the deadline starts again from here (the chain test above, no margin of
            // its own), as from a new arrival at the lock.
            cast.since = Some(self.clock);
            return if rest || bail { (CastState::Stopping, CastKeys::Stand) } else { (CastState::Approach, CastKeys::Line(link.gait)) };
        }
        self.cast_fly(&mut plan, link, flyer);
        let tick = self.clock.wrapping_sub(plan.lock());
        match plan.decide(self.clock) {
            Choice::Press { j, run } if j == tick => {
                if !link.may_press {
                    return (CastState::Stopping, CastKeys::Stand);
                }
                press_casts::count(press_casts::Slot::Pressed);
                if gait == CastGait::Sprint {
                    press_casts::count(press_casts::Slot::SprintPressed);
                }
                if rest {
                    if cast.asks >= 2 && link.rest_place(plan.at(0).feet, link.rest_at(cast.asks - 1)) == RestPlace::OnTakeOff {
                        takeoff_rests::count(takeoff_rests::Slot::PressedOn);
                        if cast.taps > 0 {
                            takeoff_rests::count(takeoff_rests::Slot::PressedAfterTaps);
                        }
                    }
                    if j == 0 {
                        takeoff_rests::count(takeoff_rests::Slot::Standing);
                    }
                    // [Slow(5)] Only a stored 5-step walk-up's plan reaches its 5th step with a late neighbour.
                    if j == super::press_plan::REST_STEPS_MAX {
                        takeoff_rests::count(takeoff_rests::Slot::Slow5Pressed);
                    }
                }
                let forecast = match plan.outcome(j) {
                    Some(PressOutcome::Lands { rest }) => Some(rest),
                    _ => None,
                };
                let notes = std::mem::take(&mut cast.notes);
                let text = format!(
                    "{}press forecast: try {} pressed{} at plan tick {j} (a run of {run}, {} flown, {}) from ({:.2}, {:.2}, {:.2}) at {:.2} m/s, {:.2} m before the take-off{}{notes}; take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2})",
                    super::nav_log::PREFIX,
                    cast.tries + 1,
                    match (rest, gait) {
                        (true, _) => " from rest",
                        (false, CastGait::Sprint) => " sprinting",
                        (false, CastGait::Walk) => "",
                    },
                    plan.flown(),
                    plan.text(),
                    body.feet.x,
                    body.feet.y,
                    body.feet.z,
                    body.velocity[0].hypot(body.velocity[1]),
                    link.before(body.feet),
                    if notes.is_empty() { "" } else { "; before it: " },
                    link.take_off.x,
                    link.take_off.y,
                    link.take_off.z,
                    link.landing.x,
                    link.landing.y,
                    link.landing.z
                );
                let rest_lead = rest.then(|| link.before(plan.at(0).feet));
                let watch = CastWatch {
                    at: self.clock,
                    take_off: link.take_off,
                    landing: link.landing,
                    forecast,
                    rest_lead,
                    cap: link.cap,
                    text,
                    phase: WatchPhase::Flying,
                };
                if let Some(old) = self.cast_watch.replace(watch) {
                    self.cast_line = Some(format!("{}; not followed to its rest", old.text));
                }
                (CastState::Approach, CastKeys::Press(gait))
            }
            Choice::Press { .. } => (CastState::Planned(plan), CastKeys::Walk(gait)),
            Choice::Pending if bail && !rest => {
                press_casts::count(press_casts::Slot::NotFlownInTime);
                cast.note(&format!("{walk_in}: not flown in time at {:.2} m out {}", link.before(body.feet), plan.text()));
                cast.why = Some(CastWhy::NotFlownInTime);
                (CastState::Stopping, CastKeys::Stand)
            }
            Choice::Pending => (CastState::Planned(plan), CastKeys::Walk(gait)),
            Choice::NoLanding { flown, unflown, longest } => {
                press_casts::count(press_casts::Slot::NoLanding);
                // [sprint pass] A sprint walk-in with no run is learned for the sprint alone: the next try walks in at the cap.
                match gait {
                    _ if rest || !plan.coarse_in_time() => {}
                    CastGait::Walk => {
                        press_casts::count(press_casts::Slot::LearnedNoRun);
                        flyer.learn(link.take_off, link.landing, link.cap, &mut |learned| learned.walk_in = WalkIn::NoRun);
                    }
                    CastGait::Sprint => {
                        press_casts::count(press_casts::Slot::SprintNoRun);
                        flyer.learn(link.take_off, link.landing, link.cap, &mut |learned| learned.sprint_in = WalkIn::NoRun);
                    }
                }
                if (1..MIN_RUN).contains(&longest) {
                    press_casts::count(press_casts::Slot::Narrow);
                }
                cast.note(&format!("{walk_in}: no run of {MIN_RUN} landing ticks (longest {longest}) {}", plan.text()));
                cast.why = Some(CastWhy::NoTickLands { flown, unflown, longest });
                (CastState::Stopping, CastKeys::Stand)
            }
        }
    }

    /// [press forecast] The plan's next flight, when the poll's forecast is free.
    fn cast_fly(&mut self, plan: &mut Plan, link: &CastLink, flyer: &mut dyn PressFlyer) {
        if let Some(j) = plan.next_flight(self.clock)
            && let Some(outcome) = flyer.fly(plan.at(j), &link.press(plan.gait()))
        {
            press_casts::count(press_casts::Slot::Flights);
            press_casts::flown();
            plan.record(j, outcome);
        }
    }

    /// [press forecast] The try spent for `why`: backed off to the run-up, and the nav line written.
    fn cast_spend(&mut self, cast: &mut PressCast, jump: &mut JumpTry, link: &CastLink, body: &Estimate, why: CastWhy) {
        jump.tries += 1;
        jump.back = true;
        self.links.backed_off();
        press_casts::count(match why {
            CastWhy::Deadline => press_casts::Slot::SpentDeadline,
            CastWhy::RestAgain => press_casts::Slot::SpentRestAgain,
            _ => press_casts::Slot::SpentNoPress,
        });
        self.cast_line = Some(format!(
            "{}press forecast: try {} spent: {}{} at ({:.2}, {:.2}, {:.2}), {:.2} m before the take-off{}{}; take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2})",
            super::nav_log::PREFIX,
            jump.tries,
            why.text(),
            cast.why.map_or(String::new(), |before| format!(" after {}", before.text())),
            body.feet.x,
            body.feet.y,
            body.feet.z,
            link.before(body.feet),
            if cast.notes.is_empty() { "" } else { "; plans: " },
            cast.notes,
            link.take_off.x,
            link.take_off.y,
            link.take_off.z,
            link.landing.x,
            link.landing.y,
            link.landing.z
        ));
        cast.since = None;
        cast.why = None;
        cast.notes.clear();
        cast.state = CastState::Approach;
    }

    /// [press forecast] Whether the last forecast press is in its flight this tick: from the press to the body's first step on the
    /// ground after the take-off, at most the forecast's flight. The lip guard leaves it (`drive::guard_keys`): the forecast flew it
    /// to its landing, and a brake in the air turns the air control back. A route jump's carry (`jump_carry`) lasts the short
    /// clip's air time only; a rest press up a metre is still in the air after it (the suite's S057/2: 0.75 s after the press,
    /// braked back and right, pulled back to the top's edge and walked off).
    pub fn press_flight(&self) -> bool {
        self.watch_now == WatchNow::Flight
    }

    /// [press forecast] Whether the last forecast press's body is held this tick ([`WatchPhase::Held`]): the reckoning has it down
    /// off the landing and no world since has shown where it is. The move keys and the jump are let go ([`Self::walk_with`]), and
    /// the lip guard, the landing brake and the stuck and progress watches leave it ([`Self::letting_go`]): they would act on that
    /// reckoning.
    pub fn press_hold(&self) -> bool {
        self.watch_now == WatchNow::Hold
    }

    /// [press forecast] Whether the forecast press stops the body this tick (no key, coming to rest: no press from this walk-in, the
    /// jump blocked at its tick): it coasts on up to [`let_go_travel_m`], so the lip guard judges it as any body (`drive::guard_keys`).
    /// A body walking a plan's chain or held at rest for its ask is not stopping.
    pub fn press_stops(&self) -> bool {
        self.cast_keys == Some(CastKeys::Stand)
    }

    /// [press forecast] The log line of the last forecast press or spent try, for the driver.
    pub fn take_cast_line(&mut self) -> Option<String> {
        self.cast_line.take()
    }

    /// [press forecast] Where a world showed a held press's body up on its landing ([`WatchPhase::Held`]), once: the reckoning had it
    /// down off the landing, so the route the walk followed on that reckoning is planned again from the body (`drive`), as after a
    /// world `REPLAN_ERROR_M` off it (the suite's S204/2: up 0.7 m from the reckoned fall, the walk on to the link's landing point,
    /// 0.3 m over the floor it lands on, held the forward key into the rim for 3.5 s).
    pub fn take_held_up(&mut self) -> Option<Vec3> {
        self.held_up.take()
    }

    /// [press forecast] A forecast press followed to [`CAST_WATCH_S`] after it: its line, with whether the body is up and how far
    /// it is from the forecast's rest (the reckoned body, the world's fixes in it).
    fn cast_watch_tick<'f>(&mut self, pose: &Pose, flyer: Option<&mut (dyn PressFlyer + 'f)>) {
        let clock = self.clock;
        let Some(watch) = self.cast_watch.as_mut() else {
            self.watch_now = WatchNow::Off;
            return;
        };
        let after = clock.wrapping_sub(watch.at) as f32 * TICK_S;
        // In its flight: from the press to its first step on the ground after the take-off's (the press tick's and the next may
        // still be on the ground), at most the forecast's own flight ([`super::body::PRESS_FLIGHT_STEPS`] and the press's step).
        let ticks = clock.wrapping_sub(watch.at);
        let flying = ticks <= super::body::PRESS_FLIGHT_STEPS + 1 && !(ticks >= 2 && pose.footing == Footing::Ground);
        // Judged by the landing: up on the link's landing on the ground, or not up in time.
        let up = pose.footing == Footing::Ground && is_up(pose.feet, watch.take_off, watch.landing);
        // Down off the landing on the reckoning: held until a world shows where the body is ([`WatchPhase::Held`]).
        if watch.phase == WatchPhase::Flying && !flying && !up && pose.footing == Footing::Ground {
            watch.phase = WatchPhase::Held { at: pose.known_at, tick: clock, feet: pose.feet };
            press_casts::count(press_casts::Slot::Held);
        }
        let held = match watch.phase {
            WatchPhase::Held { at, tick, .. } => !up && pose.seen_at < at && clock.wrapping_sub(tick) as f32 * TICK_S < HOLD_MOST_S,
            WatchPhase::Flying => false,
        };
        self.watch_now = if flying {
            WatchNow::Flight
        } else if held {
            WatchNow::Hold
        } else {
            WatchNow::Off
        };
        if held || (!up && after < CAST_WATCH_S) {
            return;
        }
        let Some(watch) = self.cast_watch.take() else {
            return;
        };
        press_casts::count(if up { press_casts::Slot::WatchedUp } else { press_casts::Slot::WatchedNotUp });
        // The hold's part of the line: where the reckoning had the body down, how long it was held, and the world that ended it.
        let hold = match watch.phase {
            WatchPhase::Held { at, tick, feet } => {
                let seen = pose.seen_at >= at;
                if up {
                    press_casts::count(press_casts::Slot::HeldUp);
                    if seen {
                        self.held_up = Some(pose.feet);
                    }
                }
                let world = match (seen, up) {
                    (true, _) => format!("the world of {} ms", pose.seen_at),
                    (false, true) => String::from("up on the reckoning before a world came"),
                    (false, false) => String::from("no world came"),
                };
                format!(
                    "; the reckoning had it down off the landing at ({:.2}, {:.2}, {:.2}) at {at} ms: held {:.2} s, {world}",
                    feet.x,
                    feet.y,
                    feet.z,
                    clock.wrapping_sub(tick) as f32 * TICK_S
                )
            }
            WatchPhase::Flying => String::new(),
        };
        // A rest that got up is the link's learned rest; one that did not is dropped from it (design §9.5).
        if let (Some(flyer), Some(lead)) = (flyer, watch.rest_lead) {
            if up {
                press_casts::count(press_casts::Slot::LearnedRest);
                flyer.learn(watch.take_off, watch.landing, watch.cap, &mut |learned| learned.rest_lead = Some(lead));
            } else {
                flyer.learn(watch.take_off, watch.landing, watch.cap, &mut |learned| {
                    learned.rest_lead = learned.rest_lead.filter(|old| (old - lead).abs() > SAME_LEAD_M);
                });
            }
        }
        let off = watch.forecast.map_or(String::from(", no forecast rest"), |rest| {
            let flat = rest.distance_xz(pose.feet);
            if flat > CAST_OFF_M {
                press_casts::count(press_casts::Slot::OffForecast);
            }
            format!(", {flat:.2} m flat and {:+.2} m in height off the forecast rest ({:.2}, {:.2}, {:.2})", pose.feet.y - rest.y, rest.x, rest.y, rest.z)
        });
        self.cast_line = Some(format!(
            "{}; {} {after:.2} s after at ({:.2}, {:.2}, {:.2}){off}{hold}",
            watch.text,
            if up { "landed up" } else { "not up" },
            pose.feet.x,
            pose.feet.y,
            pose.feet.z
        ));
    }

    /// [`Self::jump_key`]'s press: the gates in their order.
    fn press_key(&mut self, ahead: &Ahead, still: f32, pose: &Pose) -> u32 {
        let Some(mut jump) = self.jump_try else {
            return 0;
        };
        if pose.no_jump || self.carrying {
            #[cfg(test)]
            self.bench_hold(if pose.no_jump { PressHeld::NoJump } else { PressHeld::Carrying });
            return 0;
        }
        // [press forecast] The forecast decided this tick ([`Self::cast_tick`]): pressed on its plan's tick and on no other, and
        // none of the gates below (the due test, the flown window, the reach) is asked of it.
        let forecast = ahead.cast.is_some();
        if forecast && !matches!(ahead.cast, Some(CastKeys::Press(_))) {
            return 0;
        }
        // The sprint lift is no press: the sprint into the face carries the body up.
        if ahead.approach == Approach::Lift {
            #[cfg(test)]
            self.bench_hold(PressHeld::Lift);
            return 0;
        }
        // At the take-off's place (along the jump's way) under its floor, out of reach of any jump, and not in a jump:
        // another floor, so the jump is given up and the route planned again ([`Feel::press_in_reach`]).
        let landed = jump.pressed.is_none_or(|at| self.since(at) >= CARRY_S);
        let most = if ahead.approach.sprints() { SPRINT_JUMP_LOW_M } else { STANDING_JUMP_M };
        if !forecast && self.feel.press_in_reach && landed && ahead.before <= 0.0 && ahead.out_of_reach(most) {
            jump.tries = JUMP_TRIES;
            self.keep_try(jump);
            low_presses::gave_up();
            #[cfg(test)]
            self.bench_hold(PressHeld::GaveUpUnder);
            return 0;
        }
        // A sprint jump is pressed at speed with sprint held (or, past its take-off, as it is: the try counts).
        let band = self.feel.band_jump_gate
            && ahead.approach.sprints()
            && ahead.approach != Approach::SprintGap
            && self.over_walk_top(ahead.rise);
        let block = pose.sprint_block;
        let aligned = !band || press_aligned(pose.velocity, ahead.way);
        // [A386] The speed of the body's last step along the jump's way, m/s (on the jump's line the body goes the way).
        let along = pose.velocity[0] * ahead.way[0] + pose.velocity[1] * ahead.way[1];
        let sprinted = match ahead.approach {
            // [A386] The client plays a sprint link's sprint jump only with ALL of (A385-FORMAT §1, exactness 1): the last step's
            // horizontal speed (+334h) at or over the body's own walk cap (`initialize` 0x337040, the test at 0x33705A: strictly
            // under it the short jump), sprint and forward held with none of back, fire, crouch (`player_input::is_sprinting`
            // 0x2F1220: the motor's line holds forward only; a block or an aimed walk is fire or aim), and `can_sprint`
            // 0x2DBF40 ([`Pose::sprint_block`]).
            Approach::SprintGap => {
                self.sprinting && block.is_none() && pose.velocity[0].hypot(pose.velocity[1]) >= pose.walk_cap.ms()
            }
            _ => self.sprinting && pose.speed >= SPRINT_PRESS_SPEED_MS && (!band || (block.is_none() && aligned)),
        };
        // [A386] A sprint link not at the client's sprint at its press: no press (the short jump the client would play is not the
        // link's), and at the press a back-off for another run-up; the try is spent, so it is no loop ([`JUMP_TRIES`]).
        if ahead.approach == Approach::SprintGap && !sprinted {
            let lead = match ahead.leap {
                Leap::SprintGap(press) => press.lead.metres(),
                _ => 0.0,
            };
            if ahead.lined && press_due(ahead.before, lead, along) {
                jump.tries += 1;
                jump.back = true;
                self.keep_try(jump);
                self.links.backed_off();
                sprint_gaps::backed_off();
            }
            #[cfg(test)]
            self.bench_hold(PressHeld::SprintGapNotSprinted);
            return 0;
        }
        if ahead.approach.sprints() && !sprinted && (ahead.before > 0.0 || band) {
            if band && ahead.before.abs() <= BAND_FACE_M && pose.speed < STILL_MS {
                band_jumps::face_tick();
            }
            if !band || ahead.before > 0.0 {
                #[cfg(test)]
                self.bench_hold(PressHeld::SprintRunUp);
                return 0;
            }
        }
        let speed = pose.speed;
        let rested = jump
            .pressed
            .is_none_or(|at| self.since(at) >= JUMP_AGAIN_S.max(CARRY_S));
        // A jump link as it walks over the take-off; a gap link at its own
        // point (where the grid found the client's jump lands it).
        let near = match ahead.leap {
            Leap::Ledge | Leap::SprintLedge => ahead.before <= (JUMP_LEAD_S * speed + PRESS_M).max(ahead.lead_m),
            // [A386] A standing jump at its point, the body at rest there ([`WalkUp`]).
            Leap::Gap(GapPress { lead, walk: WalkPress::Slow(0), share, .. }) if share.flown().is_some() => {
                ahead.before <= lead.metres() + FlownWindow::LEAD_M
            }
            Leap::Gap(GapPress { lead, walk: WalkPress::Slow(0), .. }) => ahead.before <= lead.metres() + AT_RUN_UP_M,
            // [A386] On the tick whose jump step starts nearest the flown lead ([`press_due`]).
            Leap::Gap(GapPress { lead, .. }) | Leap::SprintGap(SprintPress { lead, .. }) => press_due(ahead.before, lead.metres(), along),
        };
        // [A386] A flown press faces its way within the flight's tested turn ([`FlownWindow::TURN_RAD`]); a body still turning
        // waits for it.
        let facing = ahead.press_facing();
        if !forecast && !(ahead.lined && ahead.going && self.walking && still <= facing && near && rested) {
            // [loops] At the press point and not pressing: the wait's clock, from its first tick at this try; once it has
            // lasted [`PRESS_WAIT_S`] the try is spent as a back-off spends it, so the link fails after [`JUMP_TRIES`]. Only
            // with the take-off within the feet's reach: a body a floor under it is held and walks the route's legs up, and
            // only [`Feel::press_in_reach`] gives that up (the reach test is its own).
            if near && rested && ahead.at_press_point() && !ahead.out_of_reach(most) {
                self.hold_tick(&mut jump);
            }
            // [due hold] A flown gap press due by its lead, held by another term: which, for the log (decision-neutral).
            if near && !forecast {
                let lead = match ahead.leap {
                    Leap::Gap(GapPress { lead, .. }) | Leap::SprintGap(SprintPress { lead, .. }) => Some(lead.metres()),
                    _ => None,
                };
                if let Some(lead) = lead {
                    let gate = if !ahead.lined {
                        0
                    } else if !ahead.going {
                        1
                    } else if !self.walking {
                        2
                    } else if still > facing {
                        3
                    } else {
                        4
                    };
                    let mut held = match self.due_held {
                        Some(h) if h.take_off == jump.take_off => h,
                        _ => DueHeld { take_off: jump.take_off, lead, first_before: ahead.before, since: self.clock, ticks: [0; DUE_GATES.len()] },
                    };
                    held.ticks[gate] += 1;
                    self.due_held = Some(held);
                }
            }
            #[cfg(test)]
            self.bench_hold(PressHeld::NotDue(if !ahead.lined {
                DueTerm::NotLined
            } else if !ahead.going {
                DueTerm::NotGoing
            } else if !self.walking {
                DueTerm::NotWalking
            } else if still > facing {
                DueTerm::Facing
            } else if !near {
                DueTerm::NotNear
            } else {
                DueTerm::Resting
            }));
            return 0;
        }
        // [A386] A gap or rim link is pressed only as the grid flew it ([`flown_press_off`]): else no press, a back-off for another
        // run-up (the try spent, so it is no loop).
        if let Some(off) = flown_press_off(ahead, pose, along).filter(|_| !forecast) {
            jump.tries += 1;
            jump.back = true;
            self.keep_try(jump);
            self.links.backed_off();
            flown_presses::off(off);
            #[cfg(test)]
            self.bench_hold(PressHeld::FlownOff(off));
            return 0;
        }
        if band && !sprinted {
            // At the take-off short of the speed the client asks of a sprint jump: a walk jump would not get up. Back
            // off for another run-up. A block that passes (aiming, a reload, a stagger, busy hands) is waited out
            // for [`BAND_HOLD_S`] without a try; anything else, and a wait that is over, spends one, so it is no loop
            // (`JUMP_TRIES`).
            let passes = matches!(
                block,
                Some(SprintBlock::Aiming | SprintBlock::Reloading | SprintBlock::Staggered | SprintBlock::Busy)
            );
            let waited = match jump.band {
                BandTry::Held { since, .. } => self.since(since),
                _ => 0.0,
            };
            if passes && waited <= BAND_HOLD_S {
                if !matches!(jump.band, BandTry::Held { .. }) {
                    jump.band = BandTry::Held { since: self.clock, refused: jump.band.refused() };
                    band_jumps::held_off();
                }
            } else {
                if passes {
                    band_jumps::hold_over();
                }
                jump.tries += 1;
                let refused = jump.band.refused() + 1;
                jump.band = BandTry::BackedOff { refused, at: self.clock };
                if refused >= BAND_REFUSALS {
                    // Backed off enough: the next arrival gives it up, the route is planned again.
                    jump.tries = JUMP_TRIES;
                }
            }
            jump.back = true;
            self.keep_try(jump);
            self.links.backed_off();
            band_jumps::refused(block, self.sprinting, self.sprinting && pose.speed >= SPRINT_PRESS_SPEED_MS && !aligned);
            band_jumps::face(jump.take_off, ahead.rise, band_jumps::Event::Refused);
            #[cfg(test)]
            self.bench_hold(PressHeld::Band);
            return 0;
        }
        // The landing out of reach of the jump this press makes, from where the feet are: no press while the walk goes on
        // up to the take-off. Only the give-up under it stays behind [`Feel::press_in_reach`] (A262: OFF).
        let reach = if sprinted && block.is_none() { SPRINT_JUMP_LOW_M } else { STANDING_JUMP_M };
        if !forecast && ahead.out_of_reach(reach) {
            low_presses::held();
            #[cfg(test)]
            self.bench_hold(PressHeld::OutOfReach);
            return 0;
        }
        // [A347a] A walking jump up onto a short top pressed later than its window's latest press carries the body off the
        // top's far side (Vector Laboratory's 0.905 m ledge: down from presses 0.15-0.38 m before the take-off, up from 0.53
        // and 0.63): back off to the run-up and come again, as a band jump backs off; the try is spent, so it is no loop
        // (`JUMP_TRIES`). Only where the planner set the window (`grid.press_window`).
        if ahead.approach == Approach::Walk && matches!(ahead.leap, Leap::Ledge) && ahead.least_m > 0.0 && ahead.before < ahead.least_m {
            jump.tries += 1;
            jump.back = true;
            self.keep_try(jump);
            self.links.backed_off();
            late_presses::backed_off();
            #[cfg(test)]
            self.bench_hold(PressHeld::LatePress);
            return 0;
        }
        // [A364 P6] A walking jump only with the walk that carries it to the landing ([`Feel::walk_jump_reach`]): the client's short
        // jump goes as the walk of the press, frozen, plus the air control; a press at rest at a face, from a turn or a blend still
        // building comes down short of the top (the bench with the client-true stand-in: batteries' failed jumps 18 -> 34).
        let short_clip = !(ahead.approach.sprints() && sprinted && block.is_none());
        // [A386] Not for a press the grid flew with the client's own flyer (a gap or rim link with a share, A385): that flight is
        // the landing's proof, and the model's carry is not.
        let flown = matches!(ahead.leap, Leap::Gap(GapPress { share, .. }) if share.flown().is_some());
        // [fix-move] Nor for a plain ledge pressed from a stand: the exe lands that press (owner-16 10b class (b/c)).
        if !forecast && self.feel.walk_jump_reach && short_clip && !matches!(ahead.approach, Approach::SprintGap | Approach::Stand) && !flown {
            // [A364] The carry counts the body's last move whatever its heading (player +0x334); the jump goes the way it faces.
            let speed = pose.velocity[0].hypot(pose.velocity[1]);
            if walk_jump_lands(speed, ahead.before.max(0.0), ahead.span, ahead.rise) {
                walk_reach::reached();
            } else {
                if ahead.run_up > 0.0 && !jump.faced {
                    jump.faced = true;
                    jump.back = true;
                    self.keep_try(jump);
                    self.links.backed_off();
                    walk_reach::backed_off();
                    #[cfg(test)]
                    self.bench_hold(PressHeld::WalkReach);
                    return 0;
                }
                walk_reach::pressed_short();
            }
        }
        if let BandTry::Held { refused, .. } = jump.band {
            band_jumps::pressed_after_hold();
            jump.band = if refused == 0 { BandTry::Approaching } else { BandTry::BackedOff { refused, at: self.clock } };
        }
        jump.tries += 1;
        jump.pressed = Some(self.clock);
        jump.back = true;
        #[cfg(test)]
        {
            self.bench_held = None;
        }
        self.keep_try(jump);
        self.links.pressed(self.clock, pose.feet, pose.speed);
        // [owner-5] A sprint link pressed without sprint: the gate that held it, for the log (decides nothing).
        // The order is `sprinted`'s own: the sprint on, the speed, then (a band face only) a block and the run's way.
        let gate = if !self.sprinting {
            SprintGate::NotSprinting
        } else if pose.speed < SPRINT_PRESS_SPEED_MS {
            SprintGate::Slow { speed: pose.speed }
        } else if let Some(block) = block {
            SprintGate::Block(block)
        } else {
            SprintGate::NotAligned
        };
        let sprint_gate = (ahead.approach.sprints() && !sprinted).then_some(gate);
        self.pressed = Some(RoutePress {
            take_off: jump.take_off,
            landing: jump.landing,
            tries: jump.tries,
            before: ahead.before,
            facing: still,
            sprint_gate,
            aim: ahead.leap.aim(),
            way: ahead.way,
            state: PressState {
                lead_m: ahead.before - along.max(0.0) * TICK_S,
                flown_lead_m: match ahead.leap {
                    Leap::Gap(GapPress { lead, .. }) | Leap::SprintGap(SprintPress { lead, .. }) => Some(lead.metres()),
                    Leap::Ledge | Leap::SprintLedge => None,
                },
                side_m: ahead.side,
                turn_rad: still,
                above_m: -ahead.take_off_above,
                along_ms: along,
                window: ahead.leap.window(),
            },
        });
        self.jump = Some(JumpBy::Route);
        // [item 10] A held sprint holds the forward key on after its landing whether or not the route goes on off the top; only
        // when the press goes out as the sprint jump the grid flew held (a short clip, a sprint link pressed without the sprint,
        // lands as any walking press: let go).
        let landing = match ahead.leap {
            Leap::SprintGap(SprintPress { after: AfterLanding::Held { steps }, .. }) if !short_clip => {
                let then = if ahead.let_go { AfterHeld::Settle } else { AfterHeld::WalkOn };
                Some(StayLanding::Held(HeldWalk { steps, heading: ahead.way, landing: jump.landing, then }))
            }
            _ => ahead.let_go.then_some(StayLanding::LetGo),
        };
        if let Some(landing) = landing {
            self.stay = Stay::Pressed { at: self.clock, landing };
        }
        self.last_press = Some(LandingWatch { at: self.clock, counted: false, from: LandingFrom::Jump });
        if matches!(ahead.leap, Leap::Ledge | Leap::SprintLedge) && ahead.rise <= LIFT_MAX_RISE_M {
            lifts::jumped(ahead.rise, pose.urgent);
        }
        if ahead.approach == Approach::Sprint {
            sprint_jumps::pressed(jump.landing.y - jump.take_off.y);
            if self.over_walk_top(ahead.rise) {
                band_jumps::pressed(speed, self.sprinting);
                band_jumps::face(jump.take_off, ahead.rise, band_jumps::Event::Press);
                // A press still followed when the next comes did not get up on its own.
                let watch = BandWatch {
                    at: self.clock,
                    landing: jump.landing,
                    #[cfg(test)]
                    from: pose.feet,
                    #[cfg(test)]
                    take_off: jump.take_off,
                    #[cfg(test)]
                    speed,
                    #[cfg(test)]
                    sprint: self.sprinting,
                };
                if let Some(_old) = self.band_watch.replace(watch) {
                    band_jumps::strict(false);
                    #[cfg(test)]
                    band_jumps::trace("second press", self.since(_old.at), &_old, pose.feet);
                }
            }
        }
        // The bench's press rows (`SRP_BENCH_PRESS_ROWS`, decision-neutral): each route press with its link's press as the route
        // carries it, the approach, where the feet are against the take-off, and the speeds.
        #[cfg(test)]
        if std::env::var_os("SRP_BENCH_PRESS_ROWS").is_some() {
            eprintln!(
                "pressrow\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:?}\t{:?}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{}\t{}\t{:.2}\t{:?}\t{:.3}\t{:.3}",
                jump.take_off.x,
                jump.take_off.y,
                jump.take_off.z,
                jump.landing.x,
                jump.landing.y,
                jump.landing.z,
                ahead.leap,
                ahead.approach,
                ahead.before,
                pose.feet.y - jump.take_off.y,
                speed,
                along,
                u8::from(self.sprinting),
                jump.tries,
                ahead.run_up,
                pose.sprint_block,
                ahead.side,
                still,
            );
        }
        if ahead.approach == Approach::SprintGap {
            sprint_gaps::pressed(speed);
            sprint_gaps::sprint_held(self.sprinting);
        }
        // [due hold] The press that ends a hold of its own take-off: its line (decision-neutral).
        if let Some(held) = self.due_held.take().filter(|h| h.take_off == jump.take_off) {
            self.due_line = Some(held.line(ahead.before, speed, self.clock));
        }
        key::JUMP
    }

    /// [due hold] The log line of the last flown gap press that was due by its lead and held by another term, once
    /// ([`DueHeld`]).
    pub fn take_due_line(&mut self) -> Option<String> {
        self.due_line.take()
    }

    /// A world showed the body still under the jump it last pressed (on the
    /// take-off's floor, near it, not up) while the reckoning had taken it
    /// up and the route on past it (`body::JUMP_AIR_MS`): the route is
    /// looked at from that jump's leg again, so the jump is lined up again
    /// instead of walked on from under it.
    /// The strict got-up count of the sprint-band press followed ([`BandWatch`]): on the landing's floor, near it, within
    /// [`BAND_UP_S`] of the press; else not up.
    /// A lift that has reached its face and finds the body up the ledge is a lift got up ([`lifts::up`]), whatever the
    /// route's progress is by then.
    /// [A386] The client plays no sprint jump now, whatever the run: `base_player::can_sprint` 0x2DBF40 refuses the sprint
    /// ([`Pose::sprint_block`]: ADS aiming, firing, a reload, a stagger, the bar, a battery), or the motor's bar is spent
    /// ([`Self::tired`]). Hip-looking off the course (`walk_aiming`) without a sprint block does not refuse sprint jumps.
    fn sprint_refused(&self, pose: &Pose) -> bool {
        pose.sprint_block.is_some() || self.tired
    }

    /// [A386] The keys after a gap or rim link's press ([`Stay`]): into the air on the reckoning; on its first step on the ground
    /// the move keys and the sprint let go until the body is at rest. A press the reckoning never takes into the air within
    /// [`CARRY_S`] is let be.
    fn stay_keys(&mut self, pose: &Pose, keys: u32) -> u32 {
        self.stay = match (self.stay, pose.footing) {
            (Stay::Pressed { landing, .. }, Footing::Air) => Stay::Flying { since: self.clock, landing },
            (Stay::Pressed { at, .. }, Footing::Ground) if self.since(at) > CARRY_S => Stay::Idle,
            (Stay::Flying { landing: StayLanding::LetGo, .. }, Footing::Ground) => Stay::Settling { since: self.clock },
            // [item 10] The landing tick is the first held step. The walk ends after its steps, or when the body leaves the
            // ground (then let go, as a let-go landing).
            (Stay::Flying { landing: StayLanding::Held(walk), .. }, Footing::Ground) => Stay::Held { walk, left: walk.steps },
            (Stay::Flying { since, .. }, Footing::Air) if self.since(since) >= STAY_FLYING_MAX_S => {
                log::debug!(
                    "motor Stay::Flying timed out after {:.2} s at ({:.2}, {:.2}, {:.2})",
                    self.since(since),
                    pose.feet.x,
                    pose.feet.y,
                    pose.feet.z
                );
                Stay::Idle
            }
            (Stay::Held { walk, left }, Footing::Ground) if left > 1 => Stay::Held { walk, left: left - 1 },
            (Stay::Held { walk, left }, footing) => {
                let off_ground = footing == Footing::Air;
                self.held_line = Some(stays::held(pose.feet, walk.landing, walk.steps - left + 1, off_ground));
                match walk.then {
                    _ if off_ground => Stay::Settling { since: self.clock },
                    AfterHeld::Settle => Stay::Settling { since: self.clock },
                    AfterHeld::WalkOn => Stay::Idle,
                }
            }
            (Stay::Settling { .. }, _) if pose.speed < STILL_MS => Stay::Idle,
            (Stay::Settling { since }, _) if self.since(since) >= STAY_SETTLING_MAX_S => {
                log::debug!(
                    "motor Stay::Settling timed out after {:.2} s (speed {:.2} m/s) at ({:.2}, {:.2}, {:.2})",
                    self.since(since),
                    pose.speed,
                    pose.feet.x,
                    pose.feet.y,
                    pose.feet.z
                );
                Stay::Idle
            }
            (stay, _) => stay,
        };
        match self.stay {
            Stay::Settling { .. } => {
                stays::let_go();
                keys & !(key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT)
            }
            // [item 10] The forward key alone, as the grid flew it (`jump::held_flight`: at the walk cap, the sprint flag down
            // through the landing; no jump, no side key).
            Stay::Held { .. } => key::FORWARD,
            _ => keys,
        }
    }

    /// [item 10] Whether the body is in a held sprint's held steps ([`Stay::Held`]).
    fn holding_landing(&self) -> bool {
        matches!(self.stay, Stay::Held { .. })
    }

    /// [item 10] From a held sprint's press through its flight and its held steps, the yaw toward the press's heading (pitch as
    /// `turn`): the grid flew it on one heading (`jump::held_flight` walks the held steps along it); else `turn`.
    fn held_turn(&self, pose: &Pose, turn: (f32, f32)) -> (f32, f32) {
        match self.stay {
            Stay::Pressed { landing: StayLanding::Held(walk), .. }
            | Stay::Flying { landing: StayLanding::Held(walk), .. }
            | Stay::Held { walk, .. } => (wrap(yaw_of(walk.heading) - pose.yaw), turn.1),
            _ => turn,
        }
    }

    /// [item 10] The log line of the last held sprint's walk that ended, once (for the driver's nav log).
    pub fn take_held_line(&mut self) -> Option<String> {
        self.held_line.take()
    }

    /// [fix-lip] The log line of the last hop kept off the route's drop, once.
    pub fn take_hop_line(&mut self) -> Option<String> {
        self.hop_line.take()
    }

    /// The route jump's try as it now is, its tries kept for the link ([`LinkTries`]).
    fn keep_try(&mut self, jump: JumpTry) {
        self.link_tries.set(jump.take_off, jump.landing, jump.tries);
        self.jump_try = Some(jump);
    }

    /// [A387] A world showed the body up the route jump from `take_off` to `landing` ([`on_top`]): the link's tries start again.
    pub fn link_up_seen(&mut self, take_off: Vec3, landing: Vec3) {
        self.link_tries.set(take_off, landing, 0);
        if let Some(t) = self.jump_try.as_mut()
            && (t.take_off - take_off).length() < 0.3
            && (t.landing - landing).length() < 0.3
        {
            t.tries = 0;
        }
    }

    fn follow_lift(&mut self, feet: Vec3) {
        let clock = self.clock;
        let since = |at: u32| clock.wrapping_sub(at) as f32 * TICK_S;
        if let Some(t) = self.jump_try.as_mut()
            && let LiftTry::Lifting { at_face: Some(_) } = t.lift
        {
            if is_up(feet, t.take_off, t.landing) {
                t.lift = LiftTry::Open;
                lifts::up(t.landing.y - t.take_off.y);
            } else if t.lift_seen.is_some_and(|at| since(at) > LIFT_RESUME_S) {
                // The walk has not asked for the lift at this face for a while (a refusal that stayed, or the route went
                // on to another leg): its outcome is counted and the jump is the way up.
                t.lift = LiftTry::GaveUp;
                lifts::left(t.landing.y - t.take_off.y, t.lift_refused_at_face);
            }
        }
    }

    fn follow_band_press(&mut self, feet: Vec3) {
        let Some(watch) = self.band_watch else {
            return;
        };
        if feet.distance_xz(watch.landing) <= BAND_UP_NEAR_M && (feet.y - watch.landing.y).abs() <= BAND_UP_FLOOR_M {
            band_jumps::strict(true);
            #[cfg(test)]
            band_jumps::trace("up", self.since(watch.at), &watch, feet);
            self.band_watch = None;
        } else if self.since(watch.at) > BAND_UP_S {
            band_jumps::strict(false);
            #[cfg(test)]
            band_jumps::trace("not up", self.since(watch.at), &watch, feet);
            self.band_watch = None;
        }
    }

    fn under_jump(&self, route: &mut Route, feet: Vec3) {
        let Some(jump) = self.jump_try else {
            return;
        };
        if jump.pressed.is_none_or(|at| self.since(at) >= TRY_KEPT_S)
            || is_up(feet, jump.take_off, jump.landing)
            || feet.distance_xz(jump.take_off) > UNDER_JUMP_M
            || (feet.y - jump.take_off.y).abs() > UP_M
        {
            return;
        }
        let leg = route
            .points()
            .iter()
            .position(|point| point.jump.is_some() && (point.at - jump.landing).length() < 0.3);
        if let Some(k) = leg.filter(|&k| k >= 1 && route.segment() >= k) {
            route.back_to(k - 1);
        }
    }

    /// The hop of this tick: a jump when a world has just put the body
    /// well behind where its keys took the reckoning ([`Self::stalled`])
    /// while the ground about it climbs a little ([`Self::rises`]): a lip,
    /// a step the grid walks up and the body caught on. Players jump over
    /// such things on the move; a bot's route jumps only at its jump
    /// links, and the stuck watch (`stuck.rs`) steps in only once the body
    /// has not moved for 1.5 s.
    ///
    /// The signal is the reckoned feet going back along the way from one
    /// tick to the next: the keys never move them back, only a world does
    /// (`body`: the world's feet and the inputs since played again), and by
    /// as much as the body was short of the reckoning (`last_error`, along
    /// the way). It is read from the poses the motor is given, and the
    /// ground from the floors the reckoning walked (the route's corners are
    /// far apart: a lip between two is not in its heights).
    ///
    /// `may`: walking the way, not turning hard, not hurt so it does not
    /// jump. None by a low floor (where
    /// it walks crouched), nor by a jump of the route or soon after one,
    /// nor within [`Feel::hop_every_s`] of the last. Both looked for from
    /// [`Feel::hop_look_m`] behind: a world may put the body back behind a
    /// corner the route has it past ([`Route::progress`] never goes back).
    /// Keeps the trail.
    fn hop_key(
        &mut self,
        route: &Route,
        s: f32,
        feet: Vec3,
        way: Option<[f32; 2]>,
        may: bool,
        held_short_m: f32,
    ) -> u32 {
        let feel = &self.feel;
        let fresh = self
            .trail
            .back()
            .is_some_and(|&(at, _)| self.clock.wrapping_sub(at) <= HOP_GAP_TICKS);
        if !fresh {
            self.trail.clear();
        }
        let cooled = self
            .hopped
            .is_none_or(|at| self.clock.wrapping_sub(at) as f32 * TICK_S >= feel.hop_every_s.get());
        let jumped = self
            .jump_try
            .and_then(|jump| jump.pressed)
            .is_some_and(|at| self.since(at) < feel.hop_after_jump_s);
        let from = (s - feel.hop_look_m).max(0.0);
        let low = route.low_ahead(from, feel.hop_look_m + LOW_AHEAD_M);
        let jump_near = route
            .next_jump(from)
            .is_some_and(|(_, before)| before <= 2.0 * feel.hop_look_m);
        // [fix-lip] And off the route's own drops: a drop's waypoint has no jump (`next_jump` passed it). In the spot suite (887697d4a)
        // S222 hopped 0.38 m before a drop's take-off (keys 0x11), and the hop flew the body 2.4 m past the drop's landing.
        // [fix-lip] Only a take-off ahead of the feet, or at most the capsule's hold radius behind them (a body standing at the rim may
        // project that far past it, `Body::hold_radius`, 0.311 m with the clients' numbers): the window starts `hop_look_m` back, and a
        // take-off further behind is a drop the body is past (the combined bench's tdm-m6-s2, a hop kept off 2.31 m past one).
        // The window's end stays where the jumps' is (`from` + 2 `hop_look_m`); a drop leg the feet are on already reads as its take-off.
        let back = (s - mapdata::Body::client().hold_radius()).max(from);
        let drop_edge = route
            .next_drop_edge_along(back, from + 2.0 * feel.hop_look_m - back, feel.drop_truth)
            .filter(|&edge| edge >= back);
        // [fix-lip] But not when the route climbs a hop's rise between the feet and that take-off ([`Self::climbs_before`]): the rise
        // the body is caught on lies before the drop, and the drop's top is out of reach until it is over it. The combined bench's
        // tdm-m5-s3 and batt-m5-s2 (d501b9da8): 5 bots held 2-3 s at a 0.35 m lip at (-56.0, 8.4, 11.3) whose top carries a drop's
        // take-off 0.96 m on, the hop kept off it ("stalls at a step"); the grid's floors on the way are 8.86-8.96 against the
        // feet's 8.45, and the game's own lip top is 8.735 (the capture, `under_feet_v1.py`). S222's hop was on the drop's top.
        let climb = drop_edge.is_some_and(|edge| self.climbs_before(route, s, edge, feet));
        let drop_near = drop_edge.filter(|_| !climb);
        let hop_but_drop = may
            && !self.carrying
            && cooled
            && !jumped
            && !low
            && !jump_near
            && self.stalled(feet, held_short_m)
            && self.rises(route, s, feet);
        let hop = hop_but_drop && drop_near.is_none();
        if hop && climb {
            hop_off_drops::climbed();
            self.hop_line = Some(format!(
                "{}hop over a rise before the route's drop: feet ({:.2}, {:.2}, {:.2}), its take-off {:.2} m on along the route",
                super::nav_log::PREFIX,
                feet.x,
                feet.y,
                feet.z,
                drop_edge.map_or(0.0, |edge| edge - s)
            ));
        }
        if hop_but_drop && let Some(edge) = drop_near {
            hop_off_drops::kept();
            self.hop_line = Some(format!(
                "{}hop kept off the route's drop: feet ({:.2}, {:.2}, {:.2}), its take-off {:.2} m on along the route",
                super::nav_log::PREFIX,
                feet.x,
                feet.y,
                feet.z,
                edge - s
            ));
        }
        self.trail.push_back((self.clock, feet));
        while self.trail.len() > HOP_TRAIL_TICKS {
            self.trail.pop_front();
        }
        if let Some(way) = way {
            self.way = way;
        }
        if hop {
            self.hopped = Some(self.clock);
            self.jump = Some(JumpBy::Hop);
            key::JUMP
        } else {
            0
        }
    }

    /// [fix-lip] Whether the route climbs by a hop's rise ([`Feel::hop_rise_m`]) from the feet to the take-off at `edge` metres along
    /// it: its highest point from `s` to `edge` (each [`HOP_CLIMB_STEP_M`]), against the feet's height.
    fn climbs_before(&self, route: &Route, s: f32, edge: f32, feet: Vec3) -> bool {
        let (low, high) = self.feel.hop_rise_m.get();
        let height = self.heights();
        let steps = ((edge - s).max(0.0) / HOP_CLIMB_STEP_M).ceil() as usize;
        let top = (0..=steps)
            .map(|k| route.at((s + k as f32 * HOP_CLIMB_STEP_M).min(edge.max(s)), height).y)
            .fold(f32::NEG_INFINITY, f32::max);
        let rise = top - feet.y;
        rise >= low && rise <= high
    }

    /// Whether the feet now are well behind the last tick's along the way
    /// the keys took them: by [`Feel::hop_behind_m`], and by
    /// [`Feel::hop_behind_share`] of the way the reckoning went since the
    /// correction before (a tick's move longer than a step is one).
    fn stalled(&self, feet: Vec3, held_short_m: f32) -> bool {
        let Some(&(_, before)) = self.trail.back() else {
            return false;
        };
        // [A318] The kept controller holds the reckoning where the body is (a step the grid walks up and the client's walk tick
        // does not), so no world puts it back: the grid's steps it was held short of since the last world are the same "behind"
        // (zero without the grid's walker, where this is as it was).
        let behind = ((before.x - feet.x) * self.way[0] + (before.z - feet.z) * self.way[1]).max(held_short_m);
        if behind < self.feel.hop_behind_m {
            return false;
        }
        let mut meant = held_short_m;
        let mut later = before;
        for &(_, at) in self.trail.iter().rev().skip(1) {
            let step = at.distance_xz(later);
            if step > HOP_STEP_M {
                break;
            }
            meant += step;
            later = at;
        }
        behind >= self.feel.hop_behind_share * meant
    }

    /// Whether the ground about the feet climbs along the way by
    /// [`Feel::hop_rise_m`] within [`Feel::hop_look_m`]: the floors the
    /// reckoning walked near the feet (behind and ahead: the inputs played
    /// again after a world may have taken the reckoning up the lip
    /// already), or the route's own heights ahead.
    fn rises(&self, route: &Route, s: f32, feet: Vec3) -> bool {
        let (low, high) = self.feel.hop_rise_m.get();
        let look = self.feel.hop_look_m;
        let within = |rise: f32| rise >= low && rise <= high;
        let height = self.heights();
        let base = route.at(s, height).y;
        let route_rise = (1..=3)
            .map(|k| route.at(s + look * k as f32 / 3.0, height).y - base)
            .fold(f32::NEG_INFINITY, f32::max);
        if within(route_rise) {
            return true;
        }
        let [wx, wz] = self.way;
        let mut ground: Vec<(f32, f32)> = self
            .trail
            .iter()
            .map(|&(_, at)| at)
            .chain([feet])
            .filter_map(|at| {
                let (dx, dz) = (at.x - feet.x, at.z - feet.z);
                let along = dx * wx + dz * wz;
                let side = (dx * wz - dz * wx).abs();
                (along.abs() <= look && side <= HOP_SIDE_M).then_some((along, at.y))
            })
            .collect();
        ground.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut rise = f32::NEG_INFINITY;
        for (k, &(along, y)) in ground.iter().enumerate() {
            for &(earlier, below) in &ground[..k] {
                if along - earlier <= look {
                    rise = rise.max(y - below);
                }
            }
        }
        within(rise)
    }

    /// The decision of one tick standing and looking at `aim`.
    pub fn aim_still(&mut self, pose: &Pose, aim: (f32, f32)) -> Decision {
        self.next_tick();
        self.walking = false;
        self.sprinting = false;
        self.facing_ticks = 0;
        self.look = None;
        let turn = self.aim_toward(pose, aim.0, aim.1);
        Decision { keys: 0, turn }
    }

    /// The decision of one tick that steps straight to `to`, a metre or
    /// two off, no route (a take's stand round a battery, or a step back
    /// out of a nook the walk grid has no line from): the legs pick the key
    /// of the eight ways nearest the way to go while the view turns to
    /// `aim`, else keeps its yaw; no sprint.
    pub fn step_to(&mut self, pose: &Pose, to: Vec3, aim: Option<(f32, f32)>) -> Decision {
        self.next_tick();
        // Moved by keys off any route: the hop's trail is not the way.
        self.trail.clear();
        self.sprinting = false;
        self.facing_ticks = 0;
        self.look = None;
        let turn = match aim {
            Some((yaw, pitch)) => self.aim_toward(pose, yaw, pitch),
            None => self.turn_toward(pose, pose.yaw, pose.pitch),
        };
        let (dx, dz) = (to.x - pose.feet.x, to.z - pose.feet.z);
        if dx.abs() + dz.abs() < 1e-3 {
            self.walking = false;
            return Decision { keys: 0, turn };
        }
        self.walking = true;
        let keys = keys_toward(wrap(yaw_of([dx, dz]) - (pose.yaw + turn.0)));
        Decision { keys, turn }
    }

    /// The decision of one tick standing still and looking about.
    pub fn stand(&mut self, pose: &Pose, rng: &mut Rng) -> Decision {
        self.next_tick();
        self.walking = false;
        self.sprinting = false;
        self.facing_ticks = 0;
        let (low, high) = self.feel.look_every_s;
        let (aim, ticks) = match self.look {
            Some((aim, ticks)) if ticks > 0 => (aim, ticks - 1),
            _ => (
                wrap(pose.yaw + rng.range(-self.feel.look_turn, self.feel.look_turn)),
                (rng.range(low, high) / TICK_S) as u32,
            ),
        };
        self.look = Some((aim, ticks));
        let turn = self.turn_toward(pose, aim, 0.0);
        Decision { keys: 0, turn }
    }

    /// Hands off: no keys, no turn (dead, or waiting for a world).
    pub fn rest(&mut self) -> Decision {
        self.next_tick();
        self.trail.clear();
        self.rate = (0.0, 0.0);
        self.walking = false;
        self.sprinting = false;
        self.facing_ticks = 0;
        self.look = None;
        Decision::default()
    }
}

/// Whether feet are up a jump from `take_off` to `landing`: within
/// [`UP_NEAR_M`] of the landing across, and under its floor by at most
/// [`UP_M`] and half the jump's rise (0.1 m for a jump that does not
/// rise), and past the jump's middle along its way (a jump over a gap is
/// made only across it).
/// [A387] The presses at each route jump no world has shown up yet, for the match: a link is the same within 0.3 m at both
/// ends (as a [`JumpTry`] is). A link retried after any time counts on, and [`JUMP_TRIES`] of them make it failed.
#[derive(Clone, Debug, Default)]
struct LinkTries(Vec<(Vec3, Vec3, u32)>);

impl LinkTries {
    fn of(&self, take_off: Vec3, landing: Vec3) -> u32 {
        self.0.iter().find(|&&(a, b, _)| (a - take_off).length() < 0.3 && (b - landing).length() < 0.3).map_or(0, |&(_, _, n)| n)
    }

    fn set(&mut self, take_off: Vec3, landing: Vec3, tries: u32) {
        match self.0.iter_mut().find(|(a, b, _)| (*a - take_off).length() < 0.3 && (*b - landing).length() < 0.3) {
            Some(link) => link.2 = tries,
            None if tries > 0 => self.0.push((take_off, landing, tries)),
            None => {}
        }
    }
}

/// [A387] Whether a world's `feet` stand on the top a route jump from `take_off` to `landing` leads to, judged on the walk grid:
/// the floor under the feet (within the capsule's radius) is one of the top's floors, those joined to the landing's floor by
/// Walk links without going under [`is_up`]'s height, no farther from the landing than a sprint goes in `since_s` (4.9587 m/s,
/// F5: a body up the jump cannot have gone farther by this world). [`is_up`] judged by a projection: past half the link and
/// within 1.5 m of the landing, so a body on a rim top wider than its landing floor was "short" (owner-5 R3: 20 of 35 presses
/// said "short" with the body up). Our judge: no client claim.
pub fn on_top(grid: &mapdata::WalkGrid, feet: Vec3, take_off: Vec3, landing: Vec3, since_s: f32) -> bool {
    let low = landing.y - UP_M.min((0.5 * (landing.y - take_off.y)).max(0.1));
    let reach = UP_NEAR_M.max(super::stamina::SPRINT_MPS * since_s);
    if feet.y < low || feet.distance_xz(landing) > reach {
        return false;
    }
    let near = grid.body().radius;
    let (Some(top), Some(at)) = (
        grid.locate_within(landing, near, super::kin::FIX_ABOVE_M),
        grid.locate_within(feet, near, super::kin::FIX_ABOVE_M),
    ) else {
        return false;
    };
    let on = |n: mapdata::NodeId| grid.position(n).y >= low && grid.position(n).distance_xz(landing) <= reach;
    on(at) && walk_joined(grid, top, at, on)
}

/// [fix-lip] Whether a world's `feet` stand on the floor a route jump down to `landing` lands on, judged on the walk grid: the floor
/// under the feet (within the capsule's radius) is joined to the landing's floor by Walk links, every floor on the way within [`UP_M`]
/// of the landing's height and no farther from it than a sprint goes in `since_s` (as [`on_top`]). [`on_landing`] asked for the feet
/// within [`UP_NEAR_M`] of the landing point, and a world comes every 2 s: a body that landed and walked on before the next world was
/// "not down" (the spot suite's S408 at 887697d4a: on the landing at 8.10-8.15 s, the world at 9.0 s 1.8 m on at the same level).
/// Read only by the jump's log line; decides nothing.
pub fn on_landing_floor(grid: &mapdata::WalkGrid, feet: Vec3, landing: Vec3, since_s: f32) -> bool {
    let level = |y: f32| (y - landing.y).abs() <= UP_M;
    let reach = UP_NEAR_M.max(super::stamina::SPRINT_MPS * since_s);
    if !level(feet.y) || feet.distance_xz(landing) > reach {
        return false;
    }
    let near = grid.body().radius;
    let (Some(floor), Some(at)) = (
        grid.locate_within(landing, near, super::kin::FIX_ABOVE_M),
        grid.locate_within(feet, near, super::kin::FIX_ABOVE_M),
    ) else {
        return false;
    };
    let on = |n: mapdata::NodeId| level(grid.position(n).y) && grid.position(n).distance_xz(landing) <= reach;
    on(floor) && on(at) && walk_joined(grid, floor, at, on)
}

/// Whether the floor `to` is reached from `from` by Walk links over floors `on` holds for.
fn walk_joined(grid: &mapdata::WalkGrid, from: mapdata::NodeId, to: mapdata::NodeId, on: impl Fn(mapdata::NodeId) -> bool) -> bool {
    let mut seen = std::collections::HashSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some(n) = queue.pop_front() {
        if n == to {
            return true;
        }
        for (m, kind) in grid.links(n) {
            if kind == mapdata::LinkKind::Walk && on(m) && seen.insert(m) {
                queue.push_back(m);
            }
        }
    }
    false
}

pub fn is_up(feet: Vec3, take_off: Vec3, landing: Vec3) -> bool {
    // [body physics S4] The one verdict: the shared model's (`UP_NEAR_M` and `UP_M` are its `LANDS_FLAT_M` and `UP_UNDER_M`).
    client_body::verdict::up(feet, take_off, landing)
}

/// Whether feet stand on a jump's landing: within [`UP_NEAR_M`] of it across and within [`UP_M`] of its floor's height either
/// way. Unlike [`is_up`] it has an upper bound, so feet still on the take-off of a jump down (a gap link to a lower floor) are
/// not on its landing (A293: 38 of 45 downward route jumps the log called `up` never left the top). Read only by the jump's log
/// line ([`super::nav_log`]); decides nothing.
pub fn on_landing(feet: Vec3, landing: Vec3) -> bool {
    feet.distance_xz(landing) <= UP_NEAR_M && (feet.y - landing.y).abs() <= UP_M
}

/// The unit vector of (`dx`, `dz`), if it is not (near) zero.
fn unit(dx: f32, dz: f32) -> Option<[f32; 2]> {
    let length = dx.hypot(dz);
    (length > 1e-3).then(|| [dx / length, dz / length])
}

/// The keys of the eight ways nearest `relative` (the way to go less the
/// view's yaw; a positive angle is to the left, `kin`).
pub fn keys_toward(relative: f32) -> u32 {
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

/// What a watched landing started from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LandingFrom {
    /// The press of a route jump.
    Jump,
    /// The take-off of a planned drop ([`Route::left_drop_edge`]).
    Drop,
}

/// The landing being watched ([`Motor::landing_brake`]): when it started, whether it is counted yet, and from what.
#[derive(Clone, Copy, Debug)]
struct LandingWatch {
    at: u32,
    counted: bool,
    from: LandingFrom,
}

/// The landings of route jumps and of planned drops by how far the carried run is from the way (the smaller of its
/// angle to the route's next leg and to the goal): 0-30, 30-60, 60-90, over 90 degrees, and those with a wall within
/// the coast; and how many of them were braked ([`Feel::landing_cancel_deg`], [`Feel::landing_cancel_drops`]).
pub mod landings {
    use super::LandingFrom;
    use std::sync::atomic::{AtomicU64, Ordering};

    pub const BANDS: usize = 4;
    /// By jump then drop: the bands, then the walls, of the landings seen; the same of those braked.
    static COUNTS: [[[AtomicU64; BANDS + 1]; 2]; 2] =
        [const { [const { [const { AtomicU64::new(0) }; BANDS + 1] }; 2] }; 2];

    /// A landing run at `against` radians from the way, into a wall or not, braked or not.
    pub(super) fn seen(from: LandingFrom, against: f32, wall: bool, braked: bool) {
        let band = if wall { BANDS } else { ((against.to_degrees() / 30.0) as usize).min(BANDS - 1) };
        let counts = &COUNTS[from as usize];
        counts[0][band].fetch_add(1, Ordering::Relaxed);
        if braked {
            counts[1][band].fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Seen and braked, by band (the last is the walls), of the route jumps.
    pub fn counts() -> [[u64; BANDS + 1]; 2] {
        counts_of(LandingFrom::Jump)
    }

    /// The same of the planned drops.
    pub fn drop_counts() -> [[u64; BANDS + 1]; 2] {
        counts_of(LandingFrom::Drop)
    }

    fn counts_of(from: LandingFrom) -> [[u64; BANDS + 1]; 2] {
        std::array::from_fn(|k| std::array::from_fn(|b| COUNTS[from as usize][k][b].load(Ordering::Relaxed)))
    }
}

/// The sprint by the turn ahead ([`Feel::sprint_turns`](super::Feel::sprint_turns), the route tally's `sprint_turns`):
/// of the walking ticks of the legs it is for, those it sprinted, those of them on a stretch the old rule does not sprint
/// (under `sprint_from_m` of straight way ahead, the old rule's start; under `sprint_until_m`, its release before a
/// corner); the sprints it let go of by why ([`End`]); the ticks it took none up for want of room before a sharp
/// turn or before the route's end; and the sprints it held that a later release let go of the same tick ([`Overrule`]).
pub mod sprint_turns {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::Feel;

    static COUNTS: [AtomicU64; 18] = [const { AtomicU64::new(0) }; 18];

    /// Why a sprint held under the rule was let go of.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum End {
        /// The walk stopped to turn on the spot.
        Standing = 4,
        /// The release before a sharp turn or a jump.
        Sharp = 5,
        /// Before the route's end.
        RouteEnd = 6,
        /// The view too far off the way.
        Facing = 7,
    }

    /// A release after the rule that let go of a sprint the rule held, the same tick (they must still win).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Overrule {
        /// A low passage ahead (crouched).
        Low = 10,
        /// Lining up for a jump of the route.
        Jump = 11,
        /// The reckoned bar ([`super::Motor`]'s reserve or a jump the bar is short for).
        Bar = 12,
        /// A planned drop unsafe at a sprint (`Feel::drop_walk`).
        Drop = 13,
    }

    fn add(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub fn overruled(by: Overrule) {
        add(by as usize);
    }

    /// A walking tick under the rule, with the sprint held or not, `straight` metres of the old rule's straight way ahead.
    pub fn walked(sprint: bool, straight: f32, feel: &Feel) {
        add(0);
        if sprint {
            add(1);
            if straight < feel.sprint_from_m {
                add(2);
            }
            if straight < feel.sprint_until_m {
                add(3);
            }
        }
    }

    pub fn ended(end: End) {
        add(end as usize);
    }

    /// A tick facing the way with no room for a sprint before a sharp turn (`sharp`) or before the route's end.
    pub fn no_room(sharp: bool) {
        add(if sharp { 8 } else { 9 });
    }

    /// A tick of the legs it is for on an edge's floor ([`super::Floor::Edge`]), left to the old rule, with a sprint on at
    /// its start or not.
    pub fn at_edge(sprinting: bool) {
        add(14);
        if sprinting {
            add(15);
        }
    }

    /// A tick of the legs it is for within [`super::Feel::sprint_from_m`] of a jump, left to the old rule, with a sprint on at
    /// its start or not.
    pub fn near_jump(sprinting: bool) {
        add(16);
        if sprinting {
            add(17);
        }
    }

    /// Walking ticks, sprinting, sprinting under the old start, sprinting under the old release; let go of standing, at a
    /// sharp turn, before the end, off the way; no room before a sharp turn, before the end; held by the rule and let go of
    /// the same tick for a low passage, a jump, the bar, a planned drop ([`Overrule`]); ticks at an edge left to the old
    /// rule, of them with a sprint on; the same within the old rule's straight of a jump.
    pub fn counts() -> [u64; 18] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The sprint at planned drops (`Feel::drop_walk`): the ticks it was let go of before one (by what the planner knows of
/// it: unsafe at a sprint, no record by the way the route was made, a descent by walk links only), the ticks the
/// release was skipped as the drop is safe at a sprint, the hard falls (`stuck::HARD_FALL_M` or more) within
/// [`DROP_SPRINTED_WATCH_S`] of a drop's edge crossed at a sprint (the harm); and the releases as episodes (the trace of
/// #671): the seconds and metres from the first tick to the edge, and the seconds from the edge, and from the landing,
/// to the sprint back, in bins.
pub mod drop_walks {
    use std::sync::atomic::{AtomicU64, Ordering};

    use crate::v026g::bots::path::DropRecord;

    /// Released ticks by kind (unsafe 0, unknown 1), skipped as safe 6, skipped as a descent by walk links 5, hard falls 7,
    /// no edge 14 and unresolved 15; the episodes by kind are apart.
    const HEAD: usize = 16;
    /// The bins: start to edge 0.1 s x 60, start to edge 0.25 m x 24, edge to sprint 0.1 s x 100, landing to sprint 0.1 s x 100.
    const T_EDGE: usize = 60;
    const D_EDGE: usize = 24;
    const T_SPRINT: usize = 100;
    const LEN: usize = HEAD + T_EDGE + D_EDGE + 2 * T_SPRINT;
    static COUNTS: [AtomicU64; LEN] = [const { AtomicU64::new(0) }; LEN];

    fn add(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    fn kind(record: DropRecord) -> usize {
        match record {
            DropRecord::Unsafe => 0,
            _ => 1,
        }
    }

    /// A tick the sprint was let go of.
    pub fn released(record: DropRecord) {
        add(kind(record));
    }

    /// A tick the release was skipped as the drops ahead are descents by walk links only.
    pub fn skipped_as_descent() {
        add(5);
    }

    pub fn skipped_as_safe() {
        add(6);
    }

    pub fn hard_fall_sprinted() {
        add(7);
    }

    /// A release begins.
    pub fn episode(record: DropRecord) {
        EPISODES[kind(record)].fetch_add(1, Ordering::Relaxed);
    }

    static EPISODES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// The edge crossed `seconds` after the release began, the drop's edge `metres` along then.
    pub fn edge_after(seconds: f32, metres: f32) {
        add(HEAD + ((seconds / 0.1) as usize).min(T_EDGE - 1));
        add(HEAD + T_EDGE + ((metres / 0.25) as usize).min(D_EDGE - 1));
    }

    /// The sprint is back `from_edge` seconds after the edge, and `from_landing` after the landing.
    pub fn resumed(from_edge: f32, from_landing: Option<f32>) {
        add(HEAD + T_EDGE + D_EDGE + ((from_edge / 0.1) as usize).min(T_SPRINT - 1));
        if let Some(seconds) = from_landing {
            add(HEAD + T_EDGE + D_EDGE + T_SPRINT + ((seconds / 0.1) as usize).min(T_SPRINT - 1));
        }
    }

    /// A release ended without the sprint back: before the edge (the route changed) or after it (10 s).
    pub fn unresolved(after_edge: bool) {
        add(if after_edge { 15 } else { 14 });
    }

    /// The counts: the head, then the four histograms.
    pub fn counts() -> Vec<u64> {
        COUNTS.iter().map(|c| c.load(Ordering::Relaxed)).collect()
    }

    /// The episodes by kind (unsafe, unknown).
    pub fn episodes() -> Vec<u64> {
        EPISODES.iter().map(|c| c.load(Ordering::Relaxed)).collect()
    }

    /// The `q` quantile of the bins `d` (each `width` wide, the last open), in the bins' unit.
    pub fn quantile(d: &[u64], width: f32, q: f32) -> f32 {
        let total: u64 = d.iter().sum();
        if total == 0 {
            return 0.0;
        }
        let mut seen = 0;
        for (k, &n) in d.iter().enumerate() {
            seen += n;
            if seen as f32 >= q * total as f32 {
                return (k as f32 + 0.5) * width;
            }
        }
        d.len() as f32 * width
    }

    /// The layout for the tally: the four histograms' slices of [`counts`].
    pub const SLICES: [(usize, usize); 4] = [
        (HEAD, T_EDGE),
        (HEAD + T_EDGE, D_EDGE),
        (HEAD + T_EDGE + D_EDGE, T_SPRINT),
        (HEAD + T_EDGE + D_EDGE + T_SPRINT, T_SPRINT),
    ];
}

/// The side keys on a route jump's line ([`Feel::straight_jumps`], [`Motor::on_jump_line`]), ticks: the reflex's side step
/// woven into the walk and the step apart from a teammate, each added (the switch off) and held off (on).
pub mod straight_jumps {
    use std::sync::atomic::{AtomicU64, Ordering};

    /// What a tick's side key on a jump's line was.
    #[derive(Clone, Copy, Debug)]
    pub enum Slot {
        WeaveAdded,
        WeaveHeld,
        ApartAdded,
        ApartHeld,
    }

    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    pub fn add(slot: Slot) {
        COUNTS[slot as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// The weave added / held off, the step apart added / held off.
    pub fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The sprint gap links of routes ([`Leap::SprintGap`], `Feel::sprint_gaps`): presses by the speed at the press (under
/// 3.5, 3.5-4.5, 4.5 and over m/s: the speed after the turn is a GUESS to read off this), and those given up.
pub mod sprint_gaps {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    /// [A386] A sprint link refused by the client's sprint gate with no walking press: the route planned again without it.
    pub fn refused() {
        COUNTS[7].fetch_add(1, Ordering::Relaxed);
    }

    /// [A386] A sprint link at its press short of the client's sprint jump (the speed under the body's cap, or the sprint not
    /// held): backed off for another run-up.
    pub fn backed_off() {
        COUNTS[8].fetch_add(1, Ordering::Relaxed);
    }

    /// A press with the sprint key held (4) or not (5): the lining up lets go of it with `band_jump_gate` off.
    pub fn sprint_held(held: bool) {
        COUNTS[if held { 4 } else { 5 }].fetch_add(1, Ordering::Relaxed);
    }

    /// A gap got across: the body is at the landing after a press.
    pub fn across() {
        COUNTS[6].fetch_add(1, Ordering::Relaxed);
    }

    pub fn pressed(speed: f32) {
        let band = if speed < 3.5 { 0 } else if speed < 4.5 { 1 } else { 2 };
        COUNTS[band].fetch_add(1, Ordering::Relaxed);
    }

    pub fn gave_up() {
        COUNTS[3].fetch_add(1, Ordering::Relaxed);
    }

    /// Pressed under 3.5 m/s, 3.5-4.5, 4.5 and over, given up, pressed with the sprint key held and not, got across; [A386]
    /// refused, backed off short of the sprint.
    pub fn counts() -> [u64; 9] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [A386] The ticks the move keys were let go after a gap or rim link's reckoned landing ([`Stay`]).
pub mod stays {
    use std::sync::atomic::{AtomicU64, Ordering};

    static LET_GO: AtomicU64 = AtomicU64::new(0);
    static HELD: AtomicU64 = AtomicU64::new(0);

    pub fn let_go() {
        LET_GO.fetch_add(1, Ordering::Relaxed);
    }

    pub fn count() -> u64 {
        LET_GO.load(Ordering::Relaxed)
    }

    /// [item 10] A held sprint's walk played (`Stay::Held`) and ended at `feet` after `steps` held steps (`off_ground`: the body
    /// left the ground): counted, and its nav line, the end against the link's `landing`.
    pub fn held(feet: mapdata::Vec3, landing: mapdata::Vec3, steps: u32, off_ground: bool) -> String {
        HELD.fetch_add(1, Ordering::Relaxed);
        // Up when the walk ended at the landing's height (within the grid's landing band, `mapdata::grid::LAND_HEIGHT_M`); a
        // miss ends under it (Rudnya day 2's: 0.35 m under the take-off, the try again from there).
        let up = (feet.y - landing.y).abs() <= mapdata::grid::LAND_HEIGHT_M;
        format!(
            "nav: held sprint {}: forward held {steps} steps{}, ended at ({:.2}, {:.2}, {:.2}), {:.2} m across and {:+.2} m from the landing ({:.2}, {:.2}, {:.2})",
            if up { "up" } else { "missed" },
            if off_ground { " (left the ground)" } else { "" },
            feet.x,
            feet.y,
            feet.z,
            feet.distance_xz(landing),
            feet.y - landing.y,
            landing.x,
            landing.y,
            landing.z
        )
    }

    /// [item 10] The held sprints' landings played.
    pub fn held_count() -> u64 {
        HELD.load(Ordering::Relaxed)
    }
}

/// The ledge jumps of routes whose landing was out of reach of the press from where the feet were ([`Feel::press_in_reach`],
/// [`Ahead::out_of_reach`]): pressed so (the switch off), the ticks held from the press (on), and the jumps given up at the
/// take-off's place under its floor (on).
pub mod low_presses {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub fn pressed() {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
    }

    pub fn held() {
        COUNTS[1].fetch_add(1, Ordering::Relaxed);
    }

    pub fn gave_up() {
        COUNTS[2].fetch_add(1, Ordering::Relaxed);
    }

    /// Pressed out of reach, ticks held, given up under the take-off.
    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [A347a] The walking jumps onto a short top backed off from: the press would have come later than the window's latest.
/// [A364 P6] Whether a walking (short-clip) jump pressed `before` metres short of its take-off, facing its way, by a body whose last
/// move was `speed` m/s gets the body to its landing `span` metres past the take-off and `rise` up: the game's steps from the press to
/// the last air step (`jump_arc::Clip::frame_after`, the twelve air steps: PROVEN) each move the body by the forward clip's travel x
/// its carry of the press's speed ([A364] `jump_arc::Clip::carry`, 0x337280: 0.833 x the speed, at least 0.833 m/s, PROVEN on 100 of
/// 100 short jumps), and in the air by the air control too (`air_control_speed` 1.0 m/s, `default.player`, PROVEN), and the face at
/// the take-off holds it while the clip's rise (`SHORT_F`'s root) is under the top. Reached: the feet within [`LANDING_SLACK_M`] of
/// the landing.
pub fn walk_jump_lands(speed: f32, before: f32, span: f32, rise: f32) -> bool {
    use super::jump_arc::{AIR_CONTROL_MS, Clip, Direction, TAKEOFF_FRAME};
    let clip = Clip::Short(Direction::Forward);
    let step_ms = TICK_S * 1000.0;
    let steps = (clip.air_end_ms() / step_ms).round() as u32;
    // The top is over the face once the root is at it, or at the highest root the steps reach (0.991 m, frame 16.5: the clip's apex
    // 0.998 at frame 16 falls between two steps) for a top up to it and a hair over: a +1.00 box is mounted 12 of 12 from a stand or
    // a walk (the 8f woodbox rows: PROVEN, [`WALK_JUMP_TOP_M`]'s note). Which tops a walking jump gets up at all is the grid's label.
    let root_at = |k: u32| clip.root(clip.frame_after(k as f32 * step_ms))[0];
    let clears = rise.min((1..=steps).map(root_at).fold(0.0f32, f32::max));
    let carry = clip.carry(speed);
    let (mut x, mut over) = (0.0f32, false);
    for k in 1..=steps {
        let (from, frame) = (clip.frame_after((k - 1) as f32 * step_ms), clip.frame_after(k as f32 * step_ms));
        let air = frame >= TAKEOFF_FRAME - 1e-3;
        x += (clip.root(frame)[1] - clip.root(from)[1]) * carry + if air { AIR_CONTROL_MS * TICK_S } else { 0.0 };
        // At the face: held while the feet are under the top; once over it, on it.
        if !over && x > before {
            if clip.root(frame)[0] >= clears - 1e-4 {
                over = true;
            } else {
                x = before;
            }
        }
    }
    x >= before + span - LANDING_SLACK_M
}

/// [A364 P6] A walking jump's landing counts as reached this short of it, metres: the capsule's lower sphere rests on an edge within
/// its radius (the client's standing capsule, 0.76 m wide: `startup.cfg`'s stand size).
const LANDING_SLACK_M: f32 = 0.38;

/// [A364 P6] Route presses whose walk would not carry the jump to its landing ([`Feel::walk_jump_reach`]): backed off to the run-up,
/// and pressed short all the same (a second arrival, or no run-up clear); and the presses whose walk reaches it.
pub mod walk_reach {
    use std::sync::atomic::{AtomicU64, Ordering};

    static REACHED: AtomicU64 = AtomicU64::new(0);
    static BACKED_OFF: AtomicU64 = AtomicU64::new(0);
    static PRESSED: AtomicU64 = AtomicU64::new(0);

    pub fn reached() {
        REACHED.fetch_add(1, Ordering::Relaxed);
    }

    pub fn backed_off() {
        BACKED_OFF.fetch_add(1, Ordering::Relaxed);
    }

    pub fn pressed_short() {
        PRESSED.fetch_add(1, Ordering::Relaxed);
    }

    /// Backed off, pressed short, pressed with the walk that reaches.
    pub fn counts() -> [u64; 3] {
        [BACKED_OFF.load(Ordering::Relaxed), PRESSED.load(Ordering::Relaxed), REACHED.load(Ordering::Relaxed)]
    }
}

/// [loops] The ticks a slow press's body was let go before its window, its rest predicted inside it ([`let_go_travel_m`]).
pub mod slow_rests {
    use std::sync::atomic::{AtomicU64, Ordering};

    static EARLY: AtomicU64 = AtomicU64::new(0);

    pub fn let_go_early() {
        EARLY.fetch_add(1, Ordering::Relaxed);
    }

    /// The ticks let go early.
    pub fn count() -> u64 {
        EARLY.load(Ordering::Relaxed)
    }
}

/// [loops] The waits at a route jump's press point that lasted [`PRESS_WAIT_S`] and spent a try ([`PressWait`]).
pub mod press_waits {
    use std::sync::atomic::{AtomicU64, Ordering};

    static SPENT: AtomicU64 = AtomicU64::new(0);
    static BLOCKED: AtomicU64 = AtomicU64::new(0);

    pub fn spent() {
        SPENT.fetch_add(1, Ordering::Relaxed);
    }

    /// [stuck watch] A tick at a route jump that pressed nothing with the walk held and the body still: its wait runs
    /// (`Motor::jump_key`).
    pub fn blocked() {
        BLOCKED.fetch_add(1, Ordering::Relaxed);
    }

    /// The tries spent by a wait.
    pub fn count() -> u64 {
        SPENT.load(Ordering::Relaxed)
    }

    /// The ticks a wait ran for a body held still with its walk held ([`blocked`]).
    pub fn blocked_count() -> u64 {
        BLOCKED.load(Ordering::Relaxed)
    }
}

/// [press forecast] The forecast presses' events ([`Feel::press_forecast`], `Motor::cast_tick`): decide nothing.
/// [take-off rest] The rests brought onto a jump link's take-off before their ask ([`super::CastLink::takeoff`]), since the last
/// match end: the match-end nav line ([`take_match_line`]) and the bench's.
pub mod takeoff_rests {
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Slot {
        /// A try's first rest (off the take-off rest) found no press: on to the take-off rest.
        ToTakeOff,
        /// A tap toward the take-off rest.
        Taps,
        /// A rest asked on the take-off rest.
        AskedOn,
        /// A later rest asked off it (no tap brought it nearer, or the taps spent).
        AskedOff,
        /// A press from a rest on the take-off rest.
        PressedOn,
        /// … of them, from a rest that taps brought there.
        PressedAfterTaps,
        /// A press from rest by the standing rule (step 0, [`super::super::press_plan::Plan::decide`]).
        Standing,
        /// [Slow(5)] A stored press's rest asked with its 5-step walk-up's late neighbour (`press_plan::STORED_EXTRA_STEPS`).
        Slow5Asked,
        /// … pressed at its 5th step.
        Slow5Pressed,
    }

    pub const SLOTS: [Slot; 9] = [
        Slot::ToTakeOff,
        Slot::Taps,
        Slot::AskedOn,
        Slot::AskedOff,
        Slot::PressedOn,
        Slot::PressedAfterTaps,
        Slot::Standing,
        Slot::Slow5Asked,
        Slot::Slow5Pressed,
    ];

    static MATCH: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
    static ALL: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    pub fn count(slot: Slot) {
        MATCH[slot as usize].fetch_add(1, Ordering::Relaxed);
        ALL[slot as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// Since the process started (the bench's lines).
    pub fn get(slot: Slot) -> u64 {
        ALL[slot as usize].load(Ordering::Relaxed)
    }

    /// The match-end nav line's text, and the counts since the last match end set to zero.
    pub fn take_match_line() -> String {
        let n: Vec<u64> = SLOTS.iter().map(|&slot| MATCH[slot as usize].swap(0, Ordering::Relaxed)).collect();
        format!(
            "take-off rests since the last match end (every match on this server): first rests with no press sent on to the take-off rest {}, taps {}, rests asked on the take-off {} and off it {}, presses from rest on the take-off {} ({} after taps: tries the first rest would have spent), standing presses from rest {}, stored 5-step presses asked with their 6th step {} and pressed {}",
            n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8]
        )
    }
}

pub mod press_casts {
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Slot {
        /// A moving plan made (a chain flown).
        Planned,
        /// A chain whose feet never enter the zone.
        NoZone,
        /// A candidate's flight.
        Flights,
        /// A press on the plan's tick.
        Pressed,
        /// A pass (walk-in or rest) whose longest run of landing ticks was one or two: no press ([`super::super::press_plan::MIN_RUN`]).
        Narrow,
        /// A moving pass with no landing tick.
        NoLanding,
        /// At the bail-out with flights to fly.
        NotFlownInTime,
        /// The body off the chain's place: planned again.
        Moved,
        /// A rest asked.
        RestAsk,
        /// A try spent: no press from the moving pass nor the rest.
        SpentNoPress,
        /// A try spent: at rest where the rest was asked.
        SpentRestAgain,
        /// A try spent: the deadline.
        SpentDeadline,
        /// A press followed to its rest: up on the landing.
        WatchedUp,
        /// … not up.
        WatchedNotUp,
        /// … its rest farther than `CAST_OFF_M` from the forecast's.
        OffForecast,
        /// A walk-in learned with no run (its coarse pass flown in time): later tries skip it.
        LearnedNoRun,
        /// A rest that got up, learned for the link.
        LearnedRest,
        /// A walk-in skipped for what the match learned.
        LearnedSkip,
        /// A press held for a world: the reckoning had the body down off the landing ([`super::WatchPhase::Held`]).
        Held,
        /// … and a world then showed it up on the landing.
        HeldUp,
        /// [S108] A rest that crept off its ask with no key: asked from the end of a hold ([`super::Creep`]).
        Creeps,
        /// [sprint pass] A sprint walk-in's plan made (in [`Slot::Planned`] too).
        SprintPlanned,
        /// … its press (in [`Slot::Pressed`] too).
        SprintPressed,
        /// … no run from it, learned for the link (later tries walk in at the cap).
        SprintNoRun,
        /// [sprint pass] A tick a sprint walk-in's keys kept their sprint through a walking jump's lining up
        /// ([`super::Motor::lined_keys`]).
        SprintKept,
    }

    pub const SLOTS: [Slot; 25] = [
        Slot::Planned,
        Slot::NoZone,
        Slot::Flights,
        Slot::Pressed,
        Slot::Narrow,
        Slot::NoLanding,
        Slot::NotFlownInTime,
        Slot::Moved,
        Slot::RestAsk,
        Slot::SpentNoPress,
        Slot::SpentRestAgain,
        Slot::SpentDeadline,
        Slot::WatchedUp,
        Slot::WatchedNotUp,
        Slot::OffForecast,
        Slot::LearnedNoRun,
        Slot::LearnedRest,
        Slot::LearnedSkip,
        Slot::Held,
        Slot::HeldUp,
        Slot::Creeps,
        Slot::SprintPlanned,
        Slot::SprintPressed,
        Slot::SprintNoRun,
        Slot::SprintKept,
    ];

    static COUNTS: [AtomicU64; 25] = [const { AtomicU64::new(0) }; 25];

    /// Since the last match end ([`take_match`]): the chains and the flights.
    static MATCH: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// A chain played (a plan made or a rest asked).
    pub fn chained() {
        MATCH[0].fetch_add(1, Ordering::Relaxed);
    }

    /// [`chained`], passing the chain through.
    pub fn chained_with<T>(chain: T) -> T {
        chained();
        chain
    }

    /// A flight flown.
    pub fn flown() {
        MATCH[1].fetch_add(1, Ordering::Relaxed);
    }

    /// The chains and the flights since the last call (the match-end CPU line).
    pub fn take_match() -> (u64, u64) {
        (MATCH[0].swap(0, Ordering::Relaxed), MATCH[1].swap(0, Ordering::Relaxed))
    }

    pub fn count(slot: Slot) {
        COUNTS[slot as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub fn get(slot: Slot) -> u64 {
        COUNTS[slot as usize].load(Ordering::Relaxed)
    }
}

pub mod late_presses {
    use std::sync::atomic::{AtomicU64, Ordering};

    static BACKED_OFF: AtomicU64 = AtomicU64::new(0);

    pub fn backed_off() {
        BACKED_OFF.fetch_add(1, Ordering::Relaxed);
    }

    /// The arrivals backed off from.
    pub fn count() -> u64 {
        BACKED_OFF.load(Ordering::Relaxed)
    }
}

/// The sprint-band ledge jumps (a rise over [`WALK_JUMP_TOP_M`], `Feel::band_jump_gate`): the presses by the ground speed
/// at the press and with the sprint key not held; the arrivals backed off from (refused) by reason, the links with no
/// clear run given up, the ticks the body stood at a face (within [`BAND_FACE_M`], under [`STILL_MS`]) with no press,
/// and the faces picked again after giving up. The jumps given up are in [`sprint_jumps`].
pub mod band_jumps {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::SprintBlock;

    /// The counters, by name.
    #[derive(Clone, Copy, Debug)]
    pub enum Slot {
        PressUnder35,
        Press35To40,
        Press40To45,
        Press45Up,
        PressNoSprint,
        RefusedSlow,
        RefusedNoKey,
        RefusedAiming,
        RefusedBusy,
        RefusedReloading,
        RefusedStaggered,
        RefusedTired,
        RefusedCarrying,
        RefusedDirection,
        NoRunUp,
        FaceStill,
        Repicked,
        StrictUp,
        StrictNotUp,
        HeldOff,
        HoldOver,
        PressedAfterHold,
    }

    pub const COUNT: usize = Slot::PressedAfterHold as usize + 1;
    static COUNTS: [AtomicU64; COUNT] = [const { AtomicU64::new(0) }; COUNT];

    fn add(slot: Slot) {
        COUNTS[slot as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub fn pressed(speed: f32, sprint_held: bool) {
        add(if !sprint_held {
            Slot::PressNoSprint
        } else if speed < 3.5 {
            Slot::PressUnder35
        } else if speed < 4.0 {
            Slot::Press35To40
        } else if speed < 4.5 {
            Slot::Press40To45
        } else {
            Slot::Press45Up
        });
    }

    /// An arrival backed off from, by the reason: a `block`, else the sprint key not held, else the speed short of the
    /// press speed, or (`crooked`) the speed enough but the run not along the jump's way.
    pub fn refused(block: Option<SprintBlock>, sprint_held: bool, crooked: bool) {
        add(match block {
            Some(SprintBlock::Aiming) => Slot::RefusedAiming,
            Some(SprintBlock::Busy) => Slot::RefusedBusy,
            Some(SprintBlock::Reloading) => Slot::RefusedReloading,
            Some(SprintBlock::Staggered) => Slot::RefusedStaggered,
            Some(SprintBlock::Tired) => Slot::RefusedTired,
            Some(SprintBlock::Carrying) => Slot::RefusedCarrying,
            None if !sprint_held => Slot::RefusedNoKey,
            None if crooked => Slot::RefusedDirection,
            None => Slot::RefusedSlow,
        });
    }

    pub fn no_run_up() {
        add(Slot::NoRunUp);
    }

    pub fn face_tick() {
        add(Slot::FaceStill);
    }

    pub fn repicked() {
        add(Slot::Repicked);
    }

    /// A hold off the face begun (a block that passes), one that ran out ([`super::BAND_HOLD_S`]: the try counts), a press
    /// made after a hold.
    pub fn held_off() {
        add(Slot::HeldOff);
    }

    pub fn hold_over() {
        add(Slot::HoldOver);
    }

    pub fn pressed_after_hold() {
        add(Slot::PressedAfterHold);
    }

    /// A band press followed to its end: on the landing's floor within 1.5 s with no second press (up), or not.
    pub fn strict(up: bool) {
        add(if up { Slot::StrictUp } else { Slot::StrictNotUp });
    }

    /// The counts, by [`Slot`].
    pub fn counts() -> [u64; COUNT] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }

    /// The first of each kind of ending of a band press, to stderr (the trace of #673): when, where from, where to, the
    /// speed and the sprint key at the press, and where the body is.
    #[cfg(test)]
    pub(super) fn trace(what: &str, seconds: f32, watch: &super::BandWatch, now: super::Vec3) {
        static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if SEEN.fetch_add(1, Ordering::Relaxed) < 60 {
            let (f, t, l) = (watch.from, watch.take_off, watch.landing);
            eprintln!(
                "band-press {what} after {seconds:.2} s: press at ({:.2}, {:.2}, {:.2}) speed {:.2} sprint {}; take-off ({:.2}, {:.2}, {:.2}); landing ({:.2}, {:.2}, {:.2}) rise {:.2}; now ({:.2}, {:.2}, {:.2})",
                f.x, f.y, f.z, watch.speed, watch.sprint, t.x, t.y, t.z, l.x, l.y, l.z, l.y - t.y, now.x, now.y, now.z
            );
        }
    }

    /// What happened at a face.
    #[derive(Clone, Copy, Debug)]
    pub enum Event {
        Press,
        Refused,
        Up,
        GaveUp,
    }

    /// Per face (the take-off's metre bin: x, z, y in 2 m), the presses, the arrivals backed off from, the times it was
    /// got up and given up; the faces of a rise over [`super::WALK_JUMP_TOP_M`] only. Test-only so production servers
    /// never accumulate unbounded entries across matches.
    #[cfg(test)]
    static FACES: std::sync::Mutex<std::collections::BTreeMap<(i32, i32, i32), [u32; 4]>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());

    #[cfg(test)]
    pub fn face(take_off: super::Vec3, rise: f32, event: Event) {
        if rise <= super::WALK_JUMP_TOP_M {
            return;
        }
        if let Ok(mut faces) = FACES.lock() {
            let key = (take_off.x.floor() as i32, take_off.z.floor() as i32, (take_off.y / 2.0).floor() as i32);
            faces.entry(key).or_default()[event as usize] += 1;
        }
    }

    #[cfg(not(test))]
    #[inline]
    pub fn face(_take_off: super::Vec3, _rise: f32, _event: Event) {}

    /// The `n` faces with the most presses and arrivals backed off from: ((x, z, y/2), [presses, refused, up, gave up]).
    #[cfg(test)]
    pub fn top_faces(n: usize) -> Vec<((i32, i32, i32), [u32; 4])> {
        let mut faces: Vec<_> = FACES.lock().map(|f| f.iter().map(|(&k, &v)| (k, v)).collect()).unwrap_or_default();
        faces.sort_by(|a, b| (b.1[0] + b.1[1]).cmp(&(a.1[0] + a.1[1])).then(a.0.cmp(&b.0)));
        faces.truncate(n);
        faces
    }
}

/// The sprint lift ([`Feel::fight_lift`]) and the jumps pressed up the same tops (a rise of [`LIFT_MAX_RISE_M`] or less),
/// by band of rise: up to 0.80 m (the client's step), 0.80-0.95, 0.95-1.05, 1.05-1.11. Lifts tried (the body stood at the
/// face), got up, given up for the jump after [`LIFT_WAIT_S`]; jumps pressed with the body calm and in a fight or a rush;
/// and the faces a body in a fight or a rush did not lift, by reason.
pub mod lifts {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub const BANDS: usize = 4;
    static COUNTS: [[AtomicU64; BANDS]; 6] = [const { [const { AtomicU64::new(0) }; BANDS] }; 6];
    static REFUSED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    /// Why a body in a fight or a rush did not lift a face of its route.
    #[derive(Clone, Copy, Debug)]
    pub enum Refused {
        /// The top is shallower than [`super::LIFT_TOP_M`], or was not measured.
        TopShort,
        /// The client lets the body take no sprint (tired, a battery, staggered).
        Blocked,
        /// Less than [`super::LIFT_RUN_UP_M`] of clear run before the face.
        NoRunUp,
    }

    fn band(rise: f32) -> usize {
        if rise <= 0.8 {
            0
        } else if rise <= 0.95 {
            1
        } else if rise <= 1.05 {
            2
        } else {
            3
        }
    }

    fn add(kind: usize, rise: f32) {
        COUNTS[kind][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn tried(rise: f32) {
        add(0, rise);
    }

    pub fn up(rise: f32) {
        add(1, rise);
    }

    /// What became of the sprint and forward keys of a lift at its face (the ticks), by the first thing that took them.
    #[derive(Clone, Copy, Debug)]
    pub enum Keys {
        /// The walk aims (a fight's target): the body faces the target, not the jump.
        AimedWalk,
        /// The motor itself asked for no sprint or no forward.
        MotorOff,
        /// The reflex's side step.
        SideStep,
        /// The lip guard.
        LipGuard,
        /// The play's pace is not a run, or it is crouched or sneaking.
        PaceOrStance,
        /// The reflex fires this tick.
        Fire,
        /// The reflex's aim, grenade, reload or crouch key.
        OverrideKeys,
        /// The lining up of a walking jump.
        Lining,
        /// Held to the client.
        Held,
    }

    /// Why the motor itself asked a lift at its face for no sprint or no forward (the ticks).
    #[derive(Clone, Copy, Debug)]
    pub enum MotorOff {
        /// The landing brake of an earlier jump.
        Brake,
        /// The walk stands (the view is not within the line-up turn of the jump's way, or no walk).
        Standing,
        /// The body may not jump now (hurt, or the bar under the jump's cost): no sprint is taken up.
        NoJump,
        /// The reckoned bar is spent (the motor's own tired state).
        Tired,
        /// Walking but no sprint: the lining up did not take it up.
        NotSprinting,
        /// Sprint held, no forward.
        NoForward,
    }

    static MOTOR_OFF: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

    pub fn motor_off(why: MotorOff) {
        MOTOR_OFF[why as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// The ticks of a lift at its face the motor asked no sprint or forward of, by [`MotorOff`].
    pub fn motor_off_counts() -> [u64; 6] {
        std::array::from_fn(|k| MOTOR_OFF[k].load(Ordering::Relaxed))
    }

    static KEYS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    pub fn keys(stage: Keys) {
        KEYS[stage as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// The ticks of a lift at its face by [`Keys`].
    pub fn key_counts() -> [u64; 9] {
        std::array::from_fn(|k| KEYS[k].load(Ordering::Relaxed))
    }

    /// A lift given up for the jump; `blocked`: the client took no sprint at the face (a shot, an aim), not the time.
    pub fn failed(rise: f32, blocked: bool) {
        add(2, rise);
        if blocked {
            add(5, rise);
        }
    }

    /// A jump pressed up a face a lift could climb, `urgent`: the body in a fight or a rush.
    pub fn jumped(rise: f32, urgent: bool) {
        add(if urgent { 4 } else { 3 }, rise);
    }

    pub fn refused(why: Refused) {
        REFUSED[why as usize].fetch_add(1, Ordering::Relaxed);
    }

    static LEFT: [[AtomicU64; BANDS]; 4] = [const { [const { AtomicU64::new(0) }; BANDS] }; 4];

    /// A lift that reached its face and was left for the jump with no outcome of its own: by what refused it there (top
    /// short, sprint blocked or the walk aims or the bar is spent, no run), or none (the route went on to another leg).
    pub fn left(rise: f32, why: Option<Refused>) {
        LEFT[why.map_or(3, |w| w as usize)][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    /// Lifts left, by [`left`]'s cause and band.
    pub fn left_counts() -> [[u64; BANDS]; 4] {
        std::array::from_fn(|k| std::array::from_fn(|b| LEFT[k][b].load(Ordering::Relaxed)))
    }

    /// Tried, up, failed, jumps calm, jumps in a fight or a rush: by band.
    pub fn counts() -> [[u64; BANDS]; 6] {
        std::array::from_fn(|k| std::array::from_fn(|b| COUNTS[k][b].load(Ordering::Relaxed)))
    }

    /// Faces not lifted: top short, sprint blocked, no run.
    pub fn refusals() -> [u64; 3] {
        std::array::from_fn(|k| REFUSED[k].load(Ordering::Relaxed))
    }
}

/// The sprint jumps of routes by 0.05 m band of rise from [`SPRINT_BAND_FROM_M`]: pressed, got up, given up, for the
/// bench's failed-jump counter.
pub mod sprint_jumps {
    use std::sync::atomic::{AtomicU64, Ordering};

    /// The bands: 0.95-1.00, 1.00-1.05 (the capped band), 1.05-1.10, 1.10-1.15, 1.15-1.20, 1.20-1.25, 1.25-1.30, 1.30 and over.
    pub const BANDS: usize = 8;
    static COUNTS: [[AtomicU64; BANDS]; 3] = [const { [const { AtomicU64::new(0) }; BANDS] }; 3];

    fn band(rise: f32) -> usize {
        (((rise - super::SPRINT_BAND_FROM_M) / 0.05).floor().max(0.0) as usize).min(BANDS - 1)
    }

    pub fn pressed(rise: f32) {
        COUNTS[0][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn up(rise: f32) {
        COUNTS[1][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn gave_up(rise: f32) {
        COUNTS[2][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    /// Pressed, up and given up, by band.
    pub fn counts() -> [[u64; BANDS]; 3] {
        std::array::from_fn(|k| std::array::from_fn(|b| COUNTS[k][b].load(Ordering::Relaxed)))
    }
}

#[cfg(test)]
/// [step aim] The walk ticks whose look-ahead was cut to an up-step's top (`Motor::step_cap`).
pub mod step_aim {
    use std::sync::atomic::{AtomicU64, Ordering};

    static TICKS: AtomicU64 = AtomicU64::new(0);

    pub fn tick() {
        TICKS.fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 1] {
        [TICKS.load(Ordering::Relaxed)]
    }
}


/// The bench's counts of the walk ticks whose look-ahead was cut to a drop's landing ([`Feel::drop_aim`]), and of
/// the ticks of a run that went on past [`DROP_AIM_LONG_TICKS`] (the body stays above the drop it aims off).
#[cfg(test)]
pub mod drop_aim {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub fn tick(run: u32) {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
        if run > super::DROP_AIM_LONG_TICKS {
            COUNTS[1].fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts (all matches of the run): the route jumps got up at
/// the first press and later, those given up ([`JUMP_TRIES`]), the cuts of
/// a look-ahead to a point a line is not clear to, and the fight's side
/// steps asked and refused (`Tactics::clear_step_for`).
/// [fix-lip] The hops the motor kept off the route's drop take-offs (`Motor::hop_key`).
pub mod hop_off_drops {
    use std::sync::atomic::{AtomicU64, Ordering};

    static KEPT: AtomicU64 = AtomicU64::new(0);
    static CLIMBED: AtomicU64 = AtomicU64::new(0);

    pub fn kept() {
        KEPT.fetch_add(1, Ordering::Relaxed);
    }

    /// [fix-lip] A hop let through by a drop ahead: the route climbs a hop's rise before its take-off.
    pub fn climbed() {
        CLIMBED.fetch_add(1, Ordering::Relaxed);
    }

    /// The hops kept off so far.
    #[cfg(test)]
    pub fn count() -> u64 {
        KEPT.load(Ordering::Relaxed)
    }

    /// [fix-lip] The hops let through over a rise before a drop so far.
    #[cfg(test)]
    pub fn climbed_count() -> u64 {
        CLIMBED.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
pub mod counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 15] = [const { AtomicU64::new(0) }; 15];

    fn add(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub fn up(presses: u32) {
        add(usize::from(presses > 1));
    }

    pub fn gave_up() {
        add(2);
    }

    pub fn cut() {
        add(3);
    }

    pub fn side_step(clear: bool) {
        add(if clear { 4 } else { 5 });
    }

    /// The lip guard: a tick's keys changed to ones that stop on the floor, and one with none that does.
    pub fn lip_guard(changed: bool) {
        add(if changed { 6 } else { 7 });
    }

    /// A walk tick whose look-ahead ended on a point the body does not walk to in a line.
    pub fn unclear() {
        add(8);
    }

    /// Of those, ticks that steered at a clear route point back of the progress instead.
    pub fn unclear_back() {
        add(9);
    }

    /// Of those, ticks with no clear route point at all: reported off the route.
    pub fn unclear_off() {
        add(10);
    }

    /// An ahead cut by a point that is not clear at the line between the legs' ends and is at the floor's height:
    /// the false clear tests of a hump ([`Feel::floor_height_clear`] off).
    pub fn cut_false() {
        add(11);
    }

    /// Of the unclear look-aheads (rule on), those with a planned jump or drop within reach: steered at, not back.
    pub fn unclear_link() {
        add(13);
    }

    /// Of the unclear look-aheads (rule on), those with a riser of the route within reach (none within reach planned): steered
    /// at, not back.
    pub fn unclear_riser() {
        add(14);
    }

    /// Of the unclear look-aheads (rule on), those clear at the floor's heights: steered at, not back.
    pub fn unclear_floor() {
        add(12);
    }

    static LIP_GAPS: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];

    /// The lip guard's gaps ([`Feel::lip_guard_full`]): 0 asked for a glide (no move key, speed), 1 of those a swap or brake, 2 asked
    /// only because of the floors about the reckoned feet, 3 of those a swap or brake, 4 a walk the shifted feet would have fallen from
    /// (held, the plain stop was safe), 5 given up (entered `GaveUp`), 6 watched again after moving or changing keys, 7 ticks
    /// asked for a glide only while given up, 8 walks changed while given up because their own forecast falls (`fall_after_give_up`), 9 such falls let go because they come down
    /// on the route's way.
    pub fn lip_gap(k: usize) {
        LIP_GAPS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub fn lip_gaps() -> [u64; 10] {
        std::array::from_fn(|k| LIP_GAPS[k].load(Ordering::Relaxed))
    }

    static OPEN_GUARD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// The lip guard asked only because of an open side (`kin::Edge::ClientWalksOff`, `WalkGrid::near_open_side`): asked, and of
    /// those a swap or brake.
    pub fn open_guard(changed: bool) {
        OPEN_GUARD[usize::from(changed)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn open_guards() -> [u64; 2] {
        std::array::from_fn(|k| OPEN_GUARD[k].load(Ordering::Relaxed))
    }

    /// What made the keys the lip guard changed (A269c): the route walked facing its way, the same with the lane's shifted steering
    /// point (`spacing.lane`), the route walked aiming (the eight keys), the reflex's side step, the step apart from a teammate, a walk
    /// by keys with no route, a glide with no move key.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum GuardFrom {
        Route,
        RouteLane,
        RouteAimed,
        SideStep,
        Apart,
        Keys,
        Glide,
    }

    const GUARD_FROMS: usize = 7;
    static GUARD_FROM: [AtomicU64; GUARD_FROMS * 3] = [const { AtomicU64::new(0) }; GUARD_FROMS * 3];

    /// A swap or brake of the lip guard by what made the keys, on `floor` (`drive::GUARD_FLOOR`: 0 a lip's floors, 1 only an open
    /// side's with a deep fall's route cost, 2 only an open side's with none).
    pub fn guard_from(from: GuardFrom, floor: usize) {
        GUARD_FROM[floor.min(2) * GUARD_FROMS + from as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// [`guard_from`]'s counts, by floor then by [`GuardFrom`].
    pub fn guard_froms() -> [u64; GUARD_FROMS * 3] {
        std::array::from_fn(|k| GUARD_FROM[k].load(Ordering::Relaxed))
    }

    static SLIDES: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    /// A refused side step of the reflex's own, asked the other side too: whether that side is clear (the
    /// step could slide to it) or both are refused (the bot stands), standing to aim or weaving a walk,
    /// from a floor in a lip's band or not.
    pub fn slide_asked(other_clear: bool, weave: bool, in_band: bool) {
        SLIDES[usize::from(!other_clear) * 4 + usize::from(weave) * 2 + usize::from(in_band)]
            .fetch_add(1, Ordering::Relaxed);
    }

    /// The step was taken to the other side (`clear_step_slides_along`).
    pub fn slid() {
        SLIDES[8].fetch_add(1, Ordering::Relaxed);
    }

    /// (other side clear: still out of the band, still in it, weave out, weave in; both refused: the same
    /// four; slid).
    pub fn slides() -> [u64; 9] {
        std::array::from_fn(|k| SLIDES[k].load(Ordering::Relaxed))
    }

    static KEYS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    /// One tick of the walk keys: whether the plan goes on from a tick
    /// before, whether the key set changed, and how long the set before
    /// was held.
    pub fn key(continued: bool, changed: bool, held: u32) {
        KEYS[0].fetch_add(1, Ordering::Relaxed);
        if continued && changed {
            KEYS[1].fetch_add(1, Ordering::Relaxed);
            KEYS[2].fetch_add(1, Ordering::Relaxed);
            if held <= 1 {
                KEYS[3].fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// (walk key ticks, set changes, holds ended, of them one tick long).
    pub fn keys() -> [u64; 4] {
        std::array::from_fn(|k| KEYS[k].load(Ordering::Relaxed))
    }

    /// (up at the first press, up later, given up, look-ahead cuts, side
    /// steps clear, side steps refused, lip guard changed, lip guard none, look-ahead ended unclear, of them steered back
    /// to a clear point, of them off the route, ahead cuts by a false clear at a hump, unclear look-aheads clear at the floor's
    /// heights, unclear look-aheads at a planned jump or drop, at a riser).
    pub fn counts() -> [u64; 15] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::kin::Kinematics;

    /// [walk lane] The walk steers a lane link's side line ([`Route::lane_aim`]): from the foot's centre and on the line, at
    /// the line past the feet by the walk check's aim (0.5 m), not at the look-ahead's point on the deck; off the lane walk,
    /// at the look-ahead's. The keys walk forward, no jump.
    #[test]
    fn the_walk_steers_the_lane_links_side_line() {
        let (grid, route) = crate::v026g::bots::path::lane_step_route(true);
        let (foot, top, lane) = route.lane_walks()[0];
        let (start, end) = lane.line(grid.position(foot), grid.position(top));
        let aim_of = |feet: Vec3| {
            let mut route = route.clone();
            let (s, _) = route.progress(feet);
            let mut rng = Rng::new(5);
            let motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
            match motor.aim_point(&route, s, feet, motor.feel.look_ahead_m, &|_| true) {
                Aim::Clear(p) => p,
                other => panic!("{other:?}"),
            }
        };
        // On the side step (halfway onto the line), at the line's start, and along it.
        let step = Vec3::new(grid.position(foot).x, 0.0, (grid.position(foot).z + start.z) / 2.0);
        for feet in [step, start, Vec3::new(start.x + 0.1, start.y, start.z)] {
            let aim = aim_of(feet);
            assert!((aim.z - start.z).abs() < 1e-4, "{feet:?}: {aim:?} off the line z {}", start.z);
            let past = feet.x.max(start.x) + mapdata::grid::controlled::AIM_PAST_M;
            assert!((aim.x - past.min(end.x + mapdata::grid::controlled::AIM_PAST_M)).abs() < 1e-3, "{feet:?}: {aim:?}");
        }
        // Back on the ground before the foot, the look-ahead's point.
        let before = Vec3::new(grid.position(foot).x - 3.0, 0.0, grid.position(foot).z);
        assert!((aim_of(before).z - grid.position(foot).z).abs() < 1e-3, "{:?}", aim_of(before));
        // The keys from the foot: forward, no jump.
        let mut walked = route.clone();
        let mut rng = Rng::new(5);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        let pose = Pose { feet: start, yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
        let (decision, how) = motor.walk(&mut walked, &pose, 5.0, |_| true);
        assert_eq!(how, Walked::OnTheWay);
        assert_eq!(decision.keys & key::JUMP, 0);
        assert_ne!(decision.keys & key::FORWARD, 0, "{:#x}", decision.keys);
    }

    /// [A387] Up a route jump judged on the top's floors: a world's feet anywhere on the top within a sprint's reach of the landing
    /// since the press are up, though [`is_up`]'s projection (past half the link, within 1.5 m of the landing) said no; feet on
    /// the ground under it, or on another top at the same height not joined to it, are not.
    #[test]
    fn up_is_judged_on_the_tops_floors() {
        use crate::v026g::bots::body::tests::{floor, wall_x};
        use mapdata::{Triangle, WalkGrid};
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        // A top 1.1 m up over x 10-14, z 0-10 (wide along the face), and another at the same height over x 16-20, apart.
        for (x0, x1) in [(10.0, 14.0), (16.0, 20.0)] {
            triangles.extend(floor(x0, 0.0, x1, 10.0, 1.1));
            for x in [x0, x1] {
                triangles.extend(wall_x(x, 0.0, 10.0).map(|mut t| {
                    t.v.iter_mut().for_each(|v| v.y = v.y.min(1.1));
                    t
                }));
            }
        }
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::default());
        let (take_off, landing) = (Vec3::new(9.6, 0.0, 5.0), Vec3::new(10.6, 1.1, 5.0));
        // On the top, 3 m along the face from the landing: the projection said no, the top's floors say up.
        let along = Vec3::new(10.6, 1.1, 8.0);
        assert!(!is_up(along, take_off, landing));
        assert!(on_top(&grid, along, take_off, landing, 1.0));
        // Not yet that far: a sprint for 0.3 s goes 1.49 m (the judge's least reach is 1.5 m).
        assert!(!on_top(&grid, along, take_off, landing, 0.3));
        // On the ground under the face, and on the other top: not up.
        assert!(!on_top(&grid, Vec3::new(9.6, 0.0, 6.0), take_off, landing, 1.0));
        assert!(!on_top(&grid, Vec3::new(16.6, 1.1, 5.0), take_off, landing, 2.0));
    }

    /// [A387] The tries at a link are kept for the match: a link pressed again long after counts on, and a world that shows the
    /// body up starts them again.
    #[test]
    fn a_links_tries_are_kept_for_the_match() {
        let mut tries = LinkTries::default();
        let (a, b) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(2.0, 1.0, 1.0));
        assert_eq!(tries.of(a, b), 0);
        tries.set(a, b, 2);
        assert_eq!(tries.of(a + Vec3::new(0.1, 0.0, 0.0), b), 2, "the same link within 0.3 m");
        assert_eq!(tries.of(a, b + Vec3::new(0.0, 0.0, 0.5)), 0, "another link");
        let mut rng = Rng::new(1);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        motor.link_tries = tries;
        motor.link_up_seen(a, b);
        assert_eq!(motor.link_tries.of(a, b), 0);
    }

    /// The label the planner gives a jump link up to height `y` from a take-off at 0: a sprint jump over the exe body's top.
    fn ledge_to(y: f32) -> Leap {
        if y > mapdata::Body::default().max_jump { Leap::SprintLedge } else { Leap::Ledge }
    }

    /// The feel with the owner's options off (the bots as they were): what a test of an option's effect starts from.
    fn walk_ledges() -> Feel {
        // [fix-move] The tests of the walking ledge jump's own rules (plain ledges pressed at the walk, as before row 29).
        Feel { ledge_press: LedgePress::Walk, ..Feel::default() }
    }

    fn feel_off() -> Feel {
        crate::v026g::bots::tuning::Tuning::all_off().feel
    }

    #[test]
    fn the_eight_ways_match_the_movement_model() {
        let kin = Kinematics::default();
        for k in -8..8 {
            let relative = k as f32 * 0.4;
            let keys = keys_toward(relative);
            let [x, z] = kin.target_velocity(keys, 0.0, 1.0);
            // The way the keys go is within 22.5 degrees of the asked one.
            let went = yaw_of([x, z]);
            assert!(
                wrap(went - relative).abs() <= std::f32::consts::FRAC_PI_8 + 1e-3,
                "{relative} -> {keys:#x}"
            );
        }
    }
    use crate::v026g::bots::path::Waypoint;

    fn route(points: &[(f32, f32)]) -> Route {
        Route::new(
            points
                .iter()
                .map(|&(x, z)| Waypoint {
                    at: Vec3::new(x, 0.0, z),
                    node: 0,
                    jump: None,
                    low: false,
                })
                .collect(),
        )
    }

    /// A route along x with waypoint 1 (at x = 5) up a ledge, and the leg
    /// to waypoint 2 low (from x = 5 to 10).
    fn ledge_then_low() -> Route {
        let p = |x: f32, jump: bool, low| Waypoint {
            at: Vec3::new(x, 0.0, 0.0),
            node: 0,
            jump: jump.then_some(Leap::Ledge),
            low,
        };
        Route::new(vec![
            p(0.0, false, false),
            p(5.0, true, false),
            p(10.0, false, true),
            p(20.0, false, false),
        ])
    }

    /// The keys of `ticks` ticks for a way to go `relative` to the facing,
    /// as the walk asks for them: the sets (as key bits).
    fn keys_for(motor: &mut Motor, relative: f32, ticks: usize) -> Vec<u32> {
        (0..ticks)
            .map(|_| {
                motor.next_tick();
                motor.pick_keys(relative, Floor::Edge)
            })
            .collect()
    }

    /// The walk keys point where the way goes: the nearest of the eight
    /// sets (the way is within 22.5 degrees of it), held and not changed
    /// for a steady way, so a set changes far less than the humans' 2.4 a
    /// second.
    #[test]
    fn steady_ways_are_followed_by_the_nearest_set() {
        let kin = Kinematics::default();
        for degrees in [0.0_f32, 3.0, 10.0, 17.0, 22.0, 34.0, 50.0, 80.0, -25.0] {
            let relative = degrees.to_radians();
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel::default(), &mut rng);
            let sets = keys_for(&mut motor, relative, 320);
            assert!(sets.windows(2).all(|w| w[0] == w[1]), "{degrees} deg: {sets:?}");
            let [x, z] = kin.target_velocity(sets[0], 0.0, 1.0);
            assert!(
                wrap(yaw_of([x, z]) - relative).abs() <= 24.0_f32.to_radians(),
                "{degrees} deg: the keys went {} deg",
                yaw_of([x, z]).to_degrees()
            );
        }
        // Straight ahead is forward alone, with no change at all.
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        assert!(keys_for(&mut motor, 0.0, 100).iter().all(|&k| k == key::FORWARD));
    }

    /// A way wobbling over the boundary between two sets does not make the
    /// keys chatter: a set is held two ticks or more (a human holds 100 ms
    /// or more in 92 % of his holds), and the set changes at most as often
    /// as the humans' 2.4 a second while the way is steady.
    #[test]
    fn a_way_at_a_boundary_does_not_chatter() {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let boundary = std::f32::consts::FRAC_PI_8;
        let sets: Vec<u32> = (0..400)
            .map(|k| {
                motor.next_tick();
                // 2 degrees either side of the boundary, every tick.
                let wobble = if k % 2 == 0 { 0.035 } else { -0.035 };
                motor.pick_keys(boundary + wobble, Floor::Edge)
            })
            .collect();
        let mut holds = Vec::new();
        let mut run = 1;
        for w in sets.windows(2) {
            if w[0] == w[1] {
                run += 1;
            } else {
                holds.push(run);
                run = 1;
            }
        }
        assert!(
            holds.iter().skip(1).all(|&hold| hold >= KEY_HOLD_TICKS),
            "holds {holds:?}"
        );
    }

    /// [keys] On an open floor a way that hovers at a boundary keeps one set (the band past its sector's edge), and a way past the
    /// band changes it after the open hold.
    #[test]
    fn on_an_open_floor_a_boundary_keeps_its_set() {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let boundary = std::f32::consts::FRAC_PI_8;
        let sets: Vec<u32> = (0..400)
            .map(|k| {
                motor.next_tick();
                let wobble = if k % 2 == 0 { 0.035 } else { -0.035 };
                motor.pick_keys(boundary + wobble, Floor::Open)
            })
            .collect();
        assert!(sets.windows(2).all(|w| w[0] == w[1]), "one set held");
        // Past the band: the nearest set, once the open hold is over.
        let past = boundary + KEY_BAND_RAD + 0.05;
        let mut motor = Motor::new(Feel::default(), &mut rng);
        motor.next_tick();
        assert_eq!(motor.pick_keys(0.0, Floor::Open), key::FORWARD);
        let next: Vec<u32> = (0..KEY_HOLD_OPEN_TICKS)
            .map(|_| {
                motor.next_tick();
                motor.pick_keys(past, Floor::Open)
            })
            .collect();
        assert_eq!(next[..KEY_HOLD_OPEN_TICKS as usize - 1], vec![key::FORWARD; KEY_HOLD_OPEN_TICKS as usize - 1][..]);
        assert_eq!(next[KEY_HOLD_OPEN_TICKS as usize - 1], key::FORWARD | key::LEFT);
    }

    /// A way that swings round (the facing turned a long way) changes the
    /// set at once, not after the two ticks' hold.
    #[test]
    fn a_swing_changes_the_set_at_once() {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        assert_eq!(keys_for(&mut motor, 0.0, 3), [key::FORWARD; 3]);
        let after = keys_for(&mut motor, 1.57, 1)[0];
        assert_eq!(after, key::LEFT, "a quarter turn to the left at once");
        let after = keys_for(&mut motor, -1.57, 1)[0];
        assert_eq!(after, key::RIGHT);
    }

    fn facing_x(feet: Vec3) -> Pose {
        Pose {
            feet,
            yaw: yaw_of([1.0, 0.0]),
            pitch: 0.0,
            speed: 0.0,
            ..Default::default()
        }
    }

    /// A ledge 0.9 m high whose face is `face` m along the jump's way from
    /// `take_off`, as the client has one: a body walks into its face and
    /// stops, and gets up only by a jump pressed within `reach` m of the
    /// face whose move crosses it along the jump's way (within 0.4 rad:
    /// the client's jump goes the way the body faces and its keys push) in
    /// [`body::JUMP_AIR_MS`](crate::v026g::bots::body::JUMP_AIR_MS); none
    /// if not `gets_up`.
    struct Ledge {
        take_off: Vec3,
        way: [f32; 2],
        face: f32,
        reach: f32,
        gets_up: bool,
        /// The client lifts a body that runs into the face at a sprint (not from a stand) and is held there with the
        /// sprint and forward keys for 0.3 s: up with no jump.
        lifts: bool,
    }

    /// What a body walked by the motor at a [`Ledge`] did.
    struct Climb {
        /// The pose at each press of the jump key, and the tick.
        presses: Vec<(usize, Pose)>,
        /// [owner-5] Each press's sprint gate for the log (`RoutePress::sprint_gate`).
        gates: Vec<Option<SprintGate>>,
        decisions: Vec<Decision>,
        poses: Vec<Pose>,
        walked: Walked,
        up: bool,
        /// The tick it got up.
        up_at: Option<usize>,
    }

    /// Walks a body that does what the keys and turns say (the movement
    /// model) by the motor along `route`, up to `ledge`; aiming at the way
    /// it faces at the start if `aiming`. Until it arrives, gives up or
    /// `ticks` pass.
    fn climb_ledge(
        route: &mut Route,
        ledge: &Ledge,
        start: Vec3,
        yaw: f32,
        ticks: usize,
        aiming: bool,
    ) -> Climb {
        climb_ledge_hurt(route, ledge, start, yaw, ticks, aiming, 0)
    }

    /// [`climb_ledge`], hurt so it does not jump for the first `hurt_ticks`.
    fn climb_ledge_hurt(
        route: &mut Route,
        ledge: &Ledge,
        start: Vec3,
        yaw: f32,
        ticks: usize,
        aiming: bool,
        hurt_ticks: usize,
    ) -> Climb {
        climb_ledge_feel(route, ledge, start, yaw, ticks, aiming, hurt_ticks, walk_ledges())
    }

    /// [`climb_ledge_hurt`] with the motor's `feel`.
    #[allow(clippy::too_many_arguments)]
    fn climb_ledge_feel(
        route: &mut Route,
        ledge: &Ledge,
        start: Vec3,
        yaw: f32,
        ticks: usize,
        aiming: bool,
        hurt_ticks: usize,
        feel: Feel,
    ) -> Climb {
        climb_ledge_urgent(route, ledge, start, yaw, ticks, aiming, hurt_ticks, feel, false)
    }

    /// [`climb_ledge_feel`] with the pose's `urgent` flag (a fight or a rush).
    #[allow(clippy::too_many_arguments)]
    fn climb_ledge_urgent(
        route: &mut Route,
        ledge: &Ledge,
        start: Vec3,
        yaw: f32,
        ticks: usize,
        aiming: bool,
        hurt_ticks: usize,
        feel: Feel,
        urgent: bool,
    ) -> Climb {
        let kin = Kinematics::default();
        let mut rng = Rng::new(17);
        let mut motor = Motor::new(feel, &mut rng);
        let mut pose = Pose {
            feet: start,
            yaw,
            pitch: 0.0,
            speed: 0.0,
            ..Default::default()
        };
        let mut blend = crate::v026g::bots::kin::Blend::default();
        let air_ticks = (crate::v026g::bots::body::JUMP_AIR_MS as f32 / 1000.0 / TICK_S) as usize;
        let landing_y = ledge.take_off.y + 0.9;
        let along = |at: Vec3| {
            (at.x - ledge.take_off.x) * ledge.way[0] + (at.z - ledge.take_off.z) * ledge.way[1]
        };
        let mut climb = Climb {
            presses: Vec::new(),
            gates: Vec::new(),
            decisions: Vec::new(),
            poses: Vec::new(),
            walked: Walked::OnTheWay,
            up: false,
            up_at: None,
        };
        let mut air: Option<usize> = None;
        // The ticks held against the face with the sprint and forward keys, and whether the body came to it at a sprint.
        let (mut held, mut came_fast) = (0usize, false);
        for tick in 0..ticks {
            pose.no_jump = tick < hurt_ticks;
            pose.urgent = urgent;
            pose.gait = Gait::Run;
            let (decision, walked) = if aiming {
                motor.walk_aiming(route, &pose, 5.0, |_| true, (yaw, 0.0))
            } else {
                motor.walk(route, &pose, 5.0, |_| true)
            };
            assert!(!matches!(walked, Walked::Off(_)), "{tick}: {pose:?}");
            assert_eq!(motor.jumped().is_some(), decision.keys & key::JUMP != 0);
            climb.decisions.push(decision);
            climb.poses.push(pose);
            climb.walked = walked;
            if walked != Walked::OnTheWay {
                break;
            }
            if decision.keys & key::JUMP != 0 {
                assert_eq!(motor.jumped(), Some(JumpBy::Route));
                climb.presses.push((tick, pose));
                climb.gates.push(motor.route_press().and_then(|press| press.sprint_gate));
                if ledge.face - along(pose.feet) <= ledge.reach {
                    air = Some(tick);
                }
            }
            pose.yaw = wrap(pose.yaw + decision.turn.0);
            pose.pitch += decision.turn.1;
            let local = blend.tick(kin.target_local(decision.keys, 1.0), kin.blend_ticks);
            let velocity = crate::v026g::bots::kin::to_world(local, pose.yaw);
            let mut to = Vec3::new(
                pose.feet.x + velocity[0] * TICK_S,
                pose.feet.y,
                pose.feet.z + velocity[1] * TICK_S,
            );
            if !climb.up && along(to) > ledge.face {
                let across = unit(velocity[0], velocity[1])
                    .is_some_and(|v| v[0] * ledge.way[0] + v[1] * ledge.way[1] >= 0.4_f32.cos());
                if ledge.gets_up && across && air.is_some_and(|at| tick - at <= air_ticks) {
                    climb.up = true;
                    climb.up_at = Some(tick);
                    to.y = landing_y;
                } else {
                    // Against the face.
                    let back = along(to) - ledge.face;
                    to.x -= ledge.way[0] * back;
                    to.z -= ledge.way[1] * back;
                    if held == 0 {
                        came_fast = pose.speed >= mapdata::controller::jump::WALK_CAP_MS;
                    }
                    let pushing = decision.keys & key::SPRINT != 0 && decision.keys & key::FORWARD != 0;
                    held = if pushing { held + 1 } else { 0 };
                    if ledge.lifts && came_fast && held as f32 * TICK_S >= 0.3 {
                        climb.up = true;
                        climb.up_at = Some(tick);
                        to.y = landing_y;
                        to.x += ledge.way[0] * 0.3;
                        to.z += ledge.way[1] * 0.3;
                    }
                }
            }
            pose.speed = (to - pose.feet).length() / TICK_S;
            pose.velocity = [(to.x - pose.feet.x) / TICK_S, (to.z - pose.feet.z) / TICK_S];
            pose.feet = to;
        }
        climb
    }

    /// A route along x to a take-off at x 4.6, up a 0.9 m ledge to x 5,
    /// and on along x up there; with the take-off at `(x, z)` and the
    /// jump's way turned to +z if `turned`.
    fn up_a_ledge(turned: bool) -> (Route, Ledge) {
        let p = |x: f32, y: f32, z: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, z),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let (points, way) = if turned {
            (
                vec![
                    p(0.0, 0.0, 0.0, false),
                    p(5.0, 0.0, 0.0, false),
                    p(5.0, 0.9, 0.4, true),
                    p(5.0, 0.9, 6.0, false),
                ],
                [0.0, 1.0],
            )
        } else {
            (
                vec![
                    p(0.0, 0.0, 0.0, false),
                    p(4.6, 0.0, 0.0, false),
                    p(5.0, 0.9, 0.0, true),
                    p(10.0, 0.9, 0.0, false),
                ],
                [1.0, 0.0],
            )
        };
        let take_off = points[1].at;
        let ledge = Ledge {
            take_off,
            way,
            face: 0.2,
            reach: 1.2,
            gets_up: true,
            lifts: false,
        };
        (Route::new(points), ledge)
    }

    /// A route whose last leg is a jump 0.5 m off and 0.3 m up (a pocket's
    /// rim, `escape.rs`) is not walked until the body is up on it: the
    /// motor presses the jump and gets up. The same end by a walk (no jump)
    /// is arrived at as before.
    #[test]
    fn a_near_low_jump_at_a_routes_end_is_pressed() {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let ledge = Ledge {
            take_off: Vec3::ZERO,
            way: [1.0, 0.0],
            face: 0.25,
            reach: 1.2,
            gets_up: true,
            lifts: false,
        };
        let mut route = Route::new(vec![p(0.0, 0.0, false), p(0.5, 0.3, true)]);
        let climb = climb_ledge(
            &mut route,
            &ledge,
            Vec3::ZERO,
            yaw_of([1.0, 0.0]),
            300,
            false,
        );
        assert!(!climb.presses.is_empty(), "{:?}", climb.poses.last());
        assert!(climb.up, "{:?}", climb.poses.last());
        assert_eq!(climb.walked, Walked::Arrived);
        let mut walk = Route::new(vec![p(0.0, 0.0, false), p(0.5, 0.3, false)]);
        let mut rng = Rng::new(17);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let (decision, walked) = motor.walk(&mut walk, &facing_x(Vec3::ZERO), 5.0, |_| true);
        assert_eq!(walked, Walked::Arrived);
        assert_eq!(decision.keys & key::JUMP, 0);
    }

    /// A cap on the look-ahead (on a lip's floors) keeps the walk to the leg it is on: a corner 0.5 m on is
    /// turned at, not cut by a heading to a point past it.
    #[test]
    fn a_capped_look_ahead_turns_at_the_corner_not_across_it() {
        let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let corner = || Route::new(vec![p(0.0, 0.0), p(3.0, 0.0), p(3.0, 4.0)]);
        let pose = Pose { feet: Vec3::new(2.5, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
        let heading = |cap: Option<f32>| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
            motor.ahead_cap = cap;
            let (decision, walked) = motor.walk(&mut corner(), &pose, 5.0, |_| true);
            assert_eq!(walked, Walked::OnTheWay);
            decision.turn.0.abs()
        };
        // Uncapped it heads for a point round the corner (a turn to the side); capped at 0.5 m the point is
        // the corner's, straight ahead.
        assert!(heading(Some(0.5)) < heading(None) * 0.5, "{} {}", heading(Some(0.5)), heading(None));
    }

    /// A door gate on the way (`Route::door_centred`) is steered at, not past: with the corner a gate the walk heads for it
    /// from 2 m, where the look-ahead would take it to a point round the corner; once the body is at the gate the aim goes
    /// on to the leg after it.
    #[test]
    fn the_walk_steers_at_a_door_gate_not_past_it() {
        let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let corner = |gate: bool| {
            let route = Route::new(vec![p(0.0, 0.0), p(3.0, 0.0), p(3.0, 4.0)]);
            if gate { route.with_gate(Vec3::new(3.0, 0.0, 0.0)) } else { route }
        };
        let heading = |gate: bool, x: f32| {
            let pose = Pose { feet: Vec3::new(x, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
            let (decision, walked) = motor.walk(&mut corner(gate), &pose, 5.0, |_| true);
            assert_eq!(walked, Walked::OnTheWay);
            decision.turn.0.abs()
        };
        // 2 m short of the corner the look-ahead (2.65 m) reaches round it; with the gate the aim is the corner, dead ahead.
        assert!(heading(true, 1.0) < heading(false, 1.0) * 0.5, "{} {}", heading(true, 1.0), heading(false, 1.0));
        // At the gate it is reached: the aim is as without one.
        assert_eq!(heading(true, 2.9), heading(false, 2.9));
    }

    /// A lane (A175) moves the steering point sideways on a plain stretch of the route, and keeps the route's own point where the shifted one is no room, is not the route's floor, or the
    /// route has its end, a gate or a jump near; each with its reason.
    #[test]
    fn a_lane_moves_the_steering_point_over_only_where_the_route_is_plain_and_the_ground_is_the_routes() {
        use super::super::apart::{LaneUse, Unsafe};
        let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let line = || Route::new(vec![p(0.0, 0.0), p(30.0, 0.0)]);
        let pose = Pose { feet: Vec3::new(1.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
        let walk = |route: &mut Route, pose: &Pose, lane: Option<(f32, bool, bool)>, clear: bool| {
            // `clear` false: the points off the route's line (across it by more than half a metre) are no room.
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
            let safe_floor = lane.is_some_and(|(_, _, safe)| safe);
            let safe = move |_: Vec3, _: Vec3| if safe_floor { Ok(()) } else { Err(Unsafe::OtherFloor) };
            let aim = lane.map(|(offset_m, body_ok, _)| LaneAim { offset_m, body: if body_ok { Ok(()) } else { Err(Unsafe::BodyAtEdge) }, safe: &safe });
            let (decision, walked) = motor.walk_in_lane(route, pose, 5.0, |p: Vec3| clear || p.z.abs() < 0.5, aim);
            assert_eq!(walked, Walked::OnTheWay);
            (decision.turn.0, motor.lane_use)
        };
        // Without a lane the point is dead ahead (no turn); with one it is 0.9 m to the left of the route's point, 2.6 m on: a turn to the left, and the other way for the right.
        let (straight, idle) = walk(&mut line(), &pose, None, true);
        assert_eq!((straight.abs() < 1e-4, idle), (true, LaneUse::Idle));
        let (left, used) = walk(&mut line(), &pose, Some((0.9, true, true)), true);
        let (right, _) = walk(&mut line(), &pose, Some((-0.9, true, true)), true);
        assert_eq!(used, LaneUse::Applied);
        assert!(left.abs() > 0.05 && right.abs() > 0.05 && left * right < 0.0, "{left} {right}");
        // The shifted point is not one the body walks to in a line: the route's own point, counted.
        assert_eq!(walk(&mut line(), &pose, Some((0.9, true, true)), false), (straight, LaneUse::NoRoom));
        // Not the route's floor, or the body itself at a lip: the route's own point.
        assert_eq!(walk(&mut line(), &pose, Some((0.9, true, false)), true), (straight, LaneUse::UnsafeFloor(Unsafe::OtherFloor)));
        assert_eq!(walk(&mut line(), &pose, Some((0.9, false, true)), true), (straight, LaneUse::UnsafeFloor(Unsafe::BodyAtEdge)));
        // The route's last stretch (6 m): its own line.
        let near_end = Pose { feet: Vec3::new(26.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
        assert_eq!(walk(&mut line(), &near_end, Some((0.9, true, true)), true).1, LaneUse::RouteBusy);
        // A gate within reach: its own line.
        let gated = || Route::new(vec![p(0.0, 0.0), p(5.0, 0.0), p(30.0, 0.0)]).with_gate(Vec3::new(5.0, 0.0, 0.0));
        assert_eq!(walk(&mut gated(), &pose, Some((0.9, true, true)), true).1, LaneUse::RouteBusy);
    }

    /// B8 (Vector Laboratory, match 223ad08c bot 3, 138-200 s): a Drop of 3.58 m over 0.35 m across whose later legs come
    /// back under the way in (the route is a hairpin on one line). The route's distance is across the ground, so at the
    /// take-off the look-ahead (about 2.5 m, even 0.8 m under the lip cap) reaches the lower legs, horizontally the way the
    /// bot came from: it turns 115-173 degrees and walks back along the upper floor instead of off the edge.
    /// `Feel::drop_aim` cuts the look-ahead to the landing.
    #[test]
    fn at_a_hairpin_drops_take_off_the_walk_aims_at_the_landing_only_with_drop_aim() {
        let p = |x, y, z| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
        let hairpin = || {
            Route::new(vec![
                p(10.01, 21.0, -22.04),
                p(6.51, 21.03, -22.54),
                p(6.01, 21.07, -23.04),
                p(5.76, 17.49, -23.29),
                p(6.0, 17.47, -22.8),
                p(6.51, 17.45, -22.29),
                p(8.76, 17.45, -21.54),
            ])
        };
        let landing = Vec3::new(5.76, 17.49, -23.29);
        // The body at the take-off, walking.
        let feet = Vec3::new(6.01, 21.07, -23.04);
        let yaw = yaw_of([landing.x - feet.x, landing.z - feet.z]);
        let pose = Pose { feet, yaw: yaw + std::f32::consts::PI, pitch: 0.0, speed: 2.5, ..Default::default() };
        let turn = |feel: Feel, cap: Option<f32>, pose: &Pose| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, ..feel }, &mut rng);
            motor.ahead_cap = cap;
            let (decision, walked) = motor.walk(&mut hairpin(), pose, 5.0, |_| true);
            assert_eq!(walked, Walked::OnTheWay);
            decision.turn.0
        };
        // Facing the landing already: with drop_aim the turn needed is nil; without, the aim lies behind and the
        // turn is the half circle.
        let facing = Pose { yaw, ..pose };
        let off = turn(feel_off(), None, &facing).abs();
        let capped = turn(feel_off(), Some(0.8), &facing).abs();
        let on = turn(Feel { drop_aim: true, ..feel_off() }, None, &facing).abs();
        println!("B8 turn when facing the landing: off {off:.3}, lip cap {capped:.3}, drop_aim {on:.3}");
        assert!(off > 0.05, "without the rule it turns away from the edge: {off}");
        assert!(capped > 0.05, "the lip cap alone still aims past the landing: {capped}");
        assert!(on < off * 0.3, "with drop_aim it stays on the landing: {on} {off}");
        // The rule changes nothing where there is no drop (a straight route).
        let straight = || Route::new(vec![p(0.0, 0.0, 0.0), p(5.0, 0.0, 0.0), p(10.0, 0.0, 0.0)]);
        let pose = Pose { feet: Vec3::new(1.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 3.0, ..Default::default() };
        let run = |drop_aim| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, drop_aim, ..feel_off() }, &mut rng);
            motor.walk(&mut straight(), &pose, 5.0, |_| true).0
        };
        assert_eq!(run(false), run(true));
    }

    /// A doorway in a thin wall (School's spawn room exit, x 24.04-25.91 in the wall strip z 182.62-183.07): the route goes
    /// through it and turns west along the wall's far side. A body on the near side, level with the far leg, has no
    /// route point ahead it walks to in a line: steering at the unclear one walks it into the wall; with
    /// `Feel::unclear_aim` it steers back to the doorway's near point.
    fn doorway() -> (Route, impl Fn(Vec3) -> bool + Copy) {
        let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let route = Route::new(vec![
            p(22.45, 179.72),
            p(24.45, 182.72),
            p(24.45, 182.97),
            p(23.95, 183.47),
            p(19.2, 183.72),
            p(16.2, 180.47),
        ]);
        // A line from `a` to `b` crosses the wall strip unless it does so in the doorway.
        let crosses = |a: Vec3, b: Vec3| {
            let (lo, hi) = (182.62, 183.07);
            if (a.z < lo) == (b.z < lo) && (a.z > hi) == (b.z > hi) && (a.z < lo || a.z > hi) {
                return false;
            }
            if (a.z - b.z).abs() < 1e-4 {
                return a.z > lo && a.z < hi;
            }
            [lo, hi].iter().any(|&z| {
                let t = (z - a.z) / (b.z - a.z);
                (0.0..=1.0).contains(&t) && {
                    let x = a.x + (b.x - a.x) * t;
                    !(24.04..=25.91).contains(&x)
                }
            })
        };
        (route, move |point: Vec3| !crosses(Vec3::new(21.5, 0.0, 182.3), point))
    }

    /// [step aim] A route up a 0.22 m step that turns 45 degrees past its top: below the top the look-ahead ends just past it
    /// (on the step's line); once the body is up, it is not cut.
    #[test]
    fn below_an_up_step_the_look_ahead_ends_just_past_its_top() {
        let point = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
        let route = Route::new(vec![point(0.0, 0.0, 0.0), point(1.0, 0.0, 0.0), point(1.25, 0.22, 0.0), point(3.25, 0.22, -2.0)]);
        let s = 0.9;
        let cut = Motor::step_cap(&route, s, Vec3::new(0.9, 0.0, 0.0), 3.0);
        assert!((0.35 + STEP_AIM_PAST_M - 0.13..1.0).contains(&cut), "cut to just past the top: {cut}");
        let aim = route.at(s + cut, RouteHeight::Floor);
        assert!(aim.z.abs() < 0.2, "on the step's line, not across its side: {aim:?}");
        assert_eq!(Motor::step_cap(&route, 1.3, Vec3::new(1.3, 0.22, 0.0), 3.0), 3.0, "up: no cut");
    }

    /// [step aim] A flat route or one with small rises (a ramp under STEP_RISE_M a scan) is not cut.
    #[test]
    fn a_flat_or_gently_rising_route_keeps_its_look_ahead() {
        let point = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
        let flat = Route::new(vec![point(0.0, 0.0), point(5.0, 0.0)]);
        assert_eq!(Motor::step_cap(&flat, 0.0, Vec3::ZERO, 3.0), 3.0);
        let ramp = Route::new(vec![point(0.0, 0.0), point(5.0, 1.0)]);
        assert_eq!(Motor::step_cap(&ramp, 0.0, Vec3::ZERO, 3.0), 3.0, "0.05 m a scan");
    }

    #[test]
    fn with_no_clear_point_ahead_the_walk_steers_back_to_the_doorway_not_into_the_wall() {
        let (mut route, clear) = doorway();
        let feet = Vec3::new(21.5, 0.0, 182.3);
        let (s, off) = route.progress(feet);
        assert!(off < 2.0, "{off}");
        let mut rng = Rng::new(3);
        let motor = Motor::new(Feel { sway: 0.0, ..feel_off() }, &mut rng);
        // The body is on the far leg's nearest segment: past the doorway by the progress.
        assert!(s > 5.0, "{s}");
        // Off (the default): the point it steers at is one the wall is across.
        match motor.aim_point(&route, s, Vec3::ZERO, 2.4, &clear) {
            Aim::Unclear(point) => assert!(!clear(point), "{point:?}"),
            other => panic!("{other:?}"),
        }
        // On: a clear point of the route, back of the progress.
        let on = Motor::new(Feel { sway: 0.0, unclear_aim: true, ..feel_off() }, &mut rng);
        match on.aim_point(&route, s, Vec3::ZERO, 2.4, &clear) {
            Aim::Clear(point) => assert!(clear(point) && point.z < 183.0, "{point:?}"),
            Aim::None => {}
            other => panic!("{other:?}"),
        }
    }

    /// Cologne's deck: one long leg between two low ends over a floor 1.6 m higher in the middle. The line between the
    /// leg's ends lies under the floor, and the grid finds no floor under a point more than a metre under one
    /// (`line_ends`): the test of a point at that height says "not clear" where the body walks.
    fn hump() -> (Route, impl Fn(Vec3) -> bool + Copy) {
        let p = |x, y| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
        let route = Route::over_floors(vec![p(0.0, 0.0), p(20.0, 0.0)], vec![(0.0, 0.0), (8.0, 1.6), (12.0, 1.6), (20.0, 0.0)]);
        let floor = |x: f32| (x.min(20.0 - x) * 0.2).clamp(0.0, 1.6);
        (route, move |point: Vec3| floor(point.x) - point.y <= 1.0)
    }

    #[test]
    fn a_hump_in_a_long_leg_is_not_a_wall_with_the_floor_heights() {
        let (route, clear) = hump();
        let motor = |feel: Feel| Motor::new(Feel { sway: 0.0, ..feel }, &mut Rng::new(3));
        let s = 9.0;
        // As it was (the chord's heights; the all-off arm keeps the floor's since A261): the point at the chord's height is
        // not clear, off and with the rule on its retry finds the floor's.
        let chord = Feel { floor_height_clear: false, ..feel_off() };
        assert!(matches!(motor(chord.clone()).aim_point(&route, s, Vec3::ZERO, 3.0, &clear), Aim::Unclear(_)));
        assert!(matches!(motor(Feel { unclear_aim: true, ..chord }).aim_point(&route, s, Vec3::ZERO, 3.0, &clear), Aim::Clear(_)));
        // The floor heights: clear at once, at the look-ahead's full length, with the rule off too.
        match motor(Feel { floor_height_clear: true, ..feel_off() }).aim_point(&route, s, Vec3::ZERO, 3.0, &clear) {
            Aim::Clear(point) => assert!((point.x - 12.0).abs() < 1e-3 && (point.y - 1.6).abs() < 1e-3, "{point:?}"),
            other => panic!("{other:?}"),
        }
        // Off the hump nothing differs: the same point either way.
        let flat = |feel| motor(feel).aim_point(&route, 2.0, Vec3::ZERO, 1.0, &|_| true);
        assert_ne!(flat(Feel { floor_height_clear: true, ..feel_off() }), Aim::None);
    }

    /// The Mamayev Kurgan spawn exits (smoke 2, `exit_on_grid`): the platform's lip cell has only a Drop link toward the
    /// route's next points, so `clear` is false for them and right to be; the route itself goes over the ledge. The
    /// unclear look-ahead steers on (not back along the route, not off it) while a planned jump or drop is within reach,
    /// and keeps its answers where the unclear point is a wall.
    #[test]
    fn an_unclear_look_ahead_is_no_wall_at_a_planned_drop() {
        let p = |x, y, z| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
        let aim = |feel: Feel, route: &Route, s: f32, clear: &dyn Fn(Vec3) -> bool| {
            Motor::new(Feel { sway: 0.0, ..feel }, &mut Rng::new(3)).aim_point(route, s, Vec3::ZERO, 0.8, &clear)
        };
        let ua = || Feel { unclear_aim: true, ..Feel::default() };
        // Team 1's exit: the platform (y 29.14) to the next floor 0.95 m down, then on down; a body on the platform walks
        // in a line to the platform's points only.
        let team1 = Route::new(vec![
            p(98.6, 29.88, 136.1),
            p(97.9, 29.14, 136.1),
            p(97.4, 28.19, 136.6),
            p(97.1, 28.08, 136.9),
            p(96.9, 27.97, 136.9),
            p(96.4, 27.83, 137.4),
        ]);
        let platform = |q: Vec3| q.y > 28.9;
        assert!(team1.link_ahead(0.9, 1.3, 0.8));
        assert!(matches!(aim(ua(), &team1, 0.9, &platform), Aim::Unclear(_)), "steers on at the edge");
        // Team 0's exit: a 3.9 m drop in the second leg after the lip.
        let team0 = Route::new(vec![p(-25.1, 39.0, 142.6), p(-22.6, 37.4, 143.4), p(-22.1, 33.5, 143.4), p(-20.1, 33.8, 145.4)]);
        let top = |q: Vec3| q.y > 36.0;
        assert!(matches!(aim(ua(), &team0, 2.5, &top), Aim::Unclear(_)));
        // The rule off answers the same.
        assert_eq!(aim(Feel::default(), &team1, 0.9, &platform), aim(ua(), &team1, 0.9, &platform));
        // No drop within reach: the walls of before. The same heights without the drop (a flat way, a wall at x > 97.5):
        // steered back to the clear point behind, or off the route when none is.
        let flat = Route::new(vec![p(98.6, 29.1, 136.1), p(97.9, 29.1, 136.1), p(97.4, 29.1, 136.6), p(97.1, 29.1, 136.9)]);
        let wall = |q: Vec3| q.x > 97.6;
        assert!(!flat.link_ahead(0.9, 1.3, 0.8));
        assert!(matches!(aim(ua(), &flat, 0.9, &wall), Aim::Clear(_)), "steered back");
        assert_eq!(aim(ua(), &flat, 0.9, &|_| false), Aim::None);
        // A drop further than the look-ahead reaches is not one in reach.
        let far = Route::new(vec![p(0.0, 5.0, 0.0), p(20.0, 5.0, 0.0), p(21.0, 3.0, 0.0)]);
        assert!(!far.link_ahead(0.0, 2.0, 0.8));
        assert!(far.link_ahead(0.0, 20.5, 0.8));
        // A jump is a planned link as well.
        let leap = Waypoint { jump: Some(Leap::Ledge), ..p(2.0, 6.0, 0.0) };
        let hop = Route::new(vec![p(0.0, 5.0, 0.0), leap]);
        assert!(hop.link_ahead(0.0, 2.5, 0.8));
    }

    /// [fix-move S004] The Vector Laboratory team 0 spawn exit: a Walk link 1.1 m up a face (a riser, sprinted into). At the face
    /// the body walks in a line to no point up the riser, so the look-ahead is cut to the body; the steps back took the route
    /// under its own feet and the body turned about at the face. With the riser within reach the walk steers on up its way and
    /// holds the forward key into the face; with no riser on the route the same walls answer as before.
    #[test]
    fn an_unclear_look_ahead_is_no_wall_at_a_route_riser() {
        let p = |x, y, z| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
        let climb = || Route::new(vec![p(0.0, 5.0, 0.0), p(1.0, 5.0, 0.0), p(1.5, 6.1, 0.0), p(3.0, 6.1, 0.0)]);
        let riser = crate::v026g::bots::path::RiserUp {
            top: Vec3::new(1.5, 6.1, 0.0),
            take_off: Vec3::new(1.0, 5.0, 0.0),
            press: crate::v026g::bots::path::RiserPress::Unflown,
        };
        // The lower floor only: the face holds a walk in a line.
        let below = |q: Vec3| q.y < 5.5;
        // At the face, a few centimetres off the route's line.
        let feet = Vec3::new(1.12, 5.0, 0.06);
        let ua = || Feel { sway: 0.0, unclear_aim: true, ..Feel::default() };
        let (s, _) = climb().progress(feet);
        let aim = |route: &Route| Motor::new(ua(), &mut Rng::new(3)).aim_point(route, s, feet, 0.8, &below);
        match aim(&climb().with_riser(riser)) {
            Aim::Unclear(target) => assert!(target.x > feet.x + 0.1, "up the riser's way: {target:?}"),
            other => panic!("steered on up the riser, not {other:?}"),
        }
        // No riser on the route: steered back to the route under the feet, as before.
        match aim(&climb()) {
            Aim::Clear(target) => assert!(target.x <= feet.x + 0.05, "back: {target:?}"),
            other => panic!("steered back, not {other:?}"),
        }
        // A riser that is climbed (its top under half a metre over the feet) is none ahead.
        let up = Vec3::new(1.6, 6.1, 0.0);
        assert!(climb().with_riser(riser).riser_ahead(up, 1.3).is_none());
        // The walk at the face, facing the riser's way: the forward key with the riser, turned about without it.
        let pose = Pose { feet, yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 0.5, ..Default::default() };
        let keys = |mut route: Route| {
            let mut motor = Motor::new(ua(), &mut Rng::new(3));
            let (decision, walked) = motor.walk(&mut route, &pose, 5.0, below);
            assert_eq!(walked, Walked::OnTheWay);
            decision.keys
        };
        assert_ne!(keys(climb().with_riser(riser)) & key::FORWARD, 0);
        assert_eq!(keys(climb()) & key::FORWARD, 0);
    }

    /// The walk reports the route lost (off it) when no route point back of the progress is clear either, so the drive
    /// plans again from where the body stands; and the rule changes nothing where the look-ahead is clear.
    #[test]
    fn a_clear_look_ahead_is_the_same_with_the_rule_on_and_off() {
        let p = |x, z| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let pose = Pose { feet: Vec3::new(1.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), pitch: 0.0, speed: 3.0, ..Default::default() };
        let decide = |unclear_aim: bool| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, unclear_aim, ..Feel::default() }, &mut rng);
            let mut route = Route::new(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]);
            let (decision, walked) = motor.walk(&mut route, &pose, 5.0, |_| true);
            (decision.keys, decision.turn.0.to_bits(), walked)
        };
        assert_eq!(decide(false), decide(true));
        // Nothing clear at all, the rule on: off the route; off: it walks on.
        let blocked = |unclear_aim: bool| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, unclear_aim, ..Feel::default() }, &mut rng);
            let mut route = Route::new(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]);
            motor.walk(&mut route, &pose, 5.0, |_| false).1
        };
        assert_eq!(blocked(false), Walked::OnTheWay);
        assert!(matches!(blocked(true), Walked::Off(_)));
    }

    /// Hurt so it does not jump (a broken leg: about 8 s) as it comes to a
    /// jump of its route, the body presses nothing and spends no try; once
    /// it may jump it makes the jump at the first try, walking or aiming.
    #[test]
    fn a_hurt_body_presses_no_jump_and_spends_no_try() {
        let hurt_ticks = (8.0 / TICK_S) as usize;
        for aiming in [false, true] {
            let (mut route, ledge) = up_a_ledge(false);
            let climb = climb_ledge_hurt(
                &mut route,
                &ledge,
                Vec3::ZERO,
                yaw_of([1.0, 0.0]),
                hurt_ticks + 300,
                aiming,
                hurt_ticks,
            );
            let label = format!("aiming {aiming}");
            assert!(
                climb.presses.iter().all(|&(tick, _)| tick >= hurt_ticks),
                "{label}: {:?}",
                climb.presses
            );
            assert!(climb.up, "{label}: {:?}", climb.poses.last());
            assert_eq!(climb.presses.len(), 1, "{label}: {:?}", climb.presses);
            assert_eq!(climb.walked, Walked::Arrived, "{label}");
        }
    }

    /// A leg's `leg_damage` affect, or a hit within the bots' hold, holds the jump; a leg pool at 0 alone does not (A364 P11: the
    /// client's gate is the affect, 8 s from the breaking hit); a hit time of 0 or after the world's is none.
    #[test]
    fn a_broken_leg_or_a_fresh_hit_holds_the_jump() {
        let now = 10_000;
        assert!(Hurt::default().may_jump(now));
        assert!(Hurt::of([Some(0.5), Some(0.2)], 0, now).may_jump(now));
        assert!(Hurt::of([Some(0.5), Some(0.0)], 0, now).may_jump(now));
        assert!(Hurt::of([Some(0.0), None], 0, now).leg_broken);
        assert!(Hurt::of([None, None], 0, now).may_jump(now));
        // [A325f] A `leg_damage` affect shuts the jump until it ends, whatever the pools show.
        let legs = super::super::legs::LegDamage::One { until: now + 1_000 };
        assert!(!Hurt::of([Some(0.5); 2], 0, now).with_leg_damage(legs).may_jump(now));
        assert!(Hurt::of([Some(0.5); 2], 0, now).with_leg_damage(legs).may_jump(now + 1_000));
        let hit = Hurt::of([Some(0.5); 2], now - 200, now);
        assert!(!hit.may_jump(now));
        assert!(hit.may_jump(now - 200 + HIT_JUMP_HOLD_MS));
        assert_eq!(Hurt::of([Some(0.5); 2], now + 50, now).last_hit_ms, None);
    }

    /// [A313] The legs' speed term: -0.1 a leg under 20 % of its 0.5 pool, -0.2 a leg at 0, nothing for a leg not shown.
    #[test]
    fn the_legs_factor_is_the_clients() {
        let f = |legs: [Option<f32>; 2]| Hurt::of(legs, 0, 1_000).legs_factor();
        assert_eq!(Hurt::default().legs_factor(), 1.0);
        assert_eq!(f([Some(0.5), Some(0.1)]), 1.0);
        assert!((f([Some(0.5), Some(0.09)]) - 0.9).abs() < 1e-6);
        assert!((f([Some(0.0), Some(0.5)]) - 0.8).abs() < 1e-6);
        assert!((f([Some(0.0), Some(0.05)]) - 0.7).abs() < 1e-6);
        assert!((f([Some(0.0), Some(0.0)]) - 0.6).abs() < 1e-6);
        assert_eq!(f([None, Some(0.5)]), 1.0);
    }

    /// A jump whose way turns from the approach (Cologne's battery 6) is
    /// lined up: the body walks to the run-up, stands and turns to the
    /// jump's way, and presses at the take-off facing it; the jump gets it
    /// up at the first try, walking or aiming. No sprint lining up.
    #[test]
    fn a_turned_jump_is_lined_up_and_made_at_the_first_try() {
        for aiming in [false, true] {
            for turned in [false, true] {
                let (mut route, ledge) = up_a_ledge(turned);
                let climb = climb_ledge(
                    &mut route,
                    &ledge,
                    Vec3::ZERO,
                    yaw_of([1.0, 0.0]),
                    300,
                    aiming,
                );
                let label = format!("aiming {aiming}, turned {turned}");
                assert!(climb.up, "{label}: {:?}", climb.poses.last());
                assert_eq!(
                    climb.presses.len(),
                    1,
                    "{label}: {:?}, up at {:?}",
                    climb.presses,
                    climb.up_at
                );
                assert_eq!(climb.walked, Walked::Arrived, "{label}");
                let (_, at) = climb.presses[0];
                let way = yaw_of(ledge.way);
                assert!(
                    wrap(at.yaw - way).abs() <= JUMP_FACING + 1e-3,
                    "{label}: {at:?}"
                );
                let (dx, dz) = (at.feet.x - ledge.take_off.x, at.feet.z - ledge.take_off.z);
                let side = (dx * ledge.way[1] - dz * ledge.way[0]).abs();
                assert!(
                    side <= 0.3 && at.feet.distance_xz(ledge.take_off) <= 0.9,
                    "{label}: {at:?}"
                );
                // No sprint from 2.5 m before the take-off up to the press (after the landing the walk on the top may sprint:
                // `feel.sprint_turns`).
                let pressed_at = climb.presses[0].0;
                for (pose, decision) in climb.poses.iter().zip(&climb.decisions).take(pressed_at + 1) {
                    if pose.feet.distance_xz(ledge.take_off) <= LINE_UP_FROM_M {
                        assert_eq!(decision.keys & key::SPRINT, 0, "{label}: {pose:?}");
                    }
                }
            }
        }
    }

    /// A landing run carried across the route's way and the goal is braked by the keys against it once the feel
    /// says so (`landing_cancel_deg`); one along the way is not; one into a wall (nothing clear within its coast) is;
    /// off, the walk's keys are the route's as always. Counted either way.
    #[test]
    fn a_landing_run_against_the_way_is_braked_only_when_the_feel_says_so() {
        let p = |x: f32| Waypoint { at: Vec3::new(x, 0.0, 0.0), node: 0, jump: None, low: false };
        let keys_of = |deg: f32, velocity: [f32; 2], open: bool| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, landing_cancel_deg: deg, ..feel_off() }, &mut rng);
            let at = motor.clock.wrapping_sub((0.8 / TICK_S) as u32);
            motor.last_press = Some(LandingWatch { at, counted: false, from: LandingFrom::Jump });
            let mut route = Route::new(vec![p(0.0), p(10.0)]);
            let pose = Pose {
                feet: Vec3::new(3.0, 0.0, 0.0),
                yaw: yaw_of([1.0, 0.0]),
                speed: velocity[0].hypot(velocity[1]),
                velocity,
                ..Default::default()
            };
            motor.walk(&mut route, &pose, 5.0, |_| open).0.keys
        };
        let before = landings::counts();
        // Across the way (z+ while the route goes x+): braked with the keys toward z-, no forward.
        let keys = keys_of(60.0, [0.0, 4.0], true);
        assert_eq!(keys & key::FORWARD, 0, "{keys:#x}");
        assert_ne!(keys & (key::LEFT | key::RIGHT), 0, "{keys:#x}");
        // Off: the route's keys.
        assert_ne!(keys_of(0.0, [0.0, 4.0], true) & key::FORWARD, 0);
        // Along the way: forward as ever.
        assert_ne!(keys_of(60.0, [4.0, 0.0], true) & key::FORWARD, 0);
        // Along the way but into a wall: braked, back.
        let keys = keys_of(60.0, [4.0, 0.0], false);
        assert_ne!(keys & key::BACK, 0, "{keys:#x}");
        assert_eq!(keys & key::FORWARD, 0, "{keys:#x}");
        // Too slow to be a run: no brake.
        assert_ne!(keys_of(60.0, [0.0, 1.0], true) & key::FORWARD, 0);
        let after = landings::counts();
        assert!(after[0].iter().sum::<u64>() >= before[0].iter().sum::<u64>() + 4);
        assert!(after[1].iter().sum::<u64>() >= before[1].iter().sum::<u64>() + 2);
    }

    /// The landing of a planned drop is watched from the take-off, counted either way, and braked like a jump's only
    /// with `landing_cancel_drops`: a run carried across the way (z while the route goes x) is braked, off the
    /// route's keys stay.
    #[test]
    fn a_drop_landing_run_against_the_way_is_braked_only_with_the_drop_switch() {
        let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
        let keys_of = |drops: bool| {
            let mut rng = Rng::new(3);
            let feel = Feel { sway: 0.0, landing_cancel_deg: 60.0, landing_cancel_drops: drops, ..Feel::default() };
            let mut motor = Motor::new(feel, &mut rng);
            let mut route = Route::new(vec![p(0.0, 0.0), p(5.0, 0.0), p(5.4, -2.0), p(12.0, -2.0)]);
            let at = |x: f32, y: f32, velocity: [f32; 2]| Pose {
                feet: Vec3::new(x, y, 0.0),
                yaw: yaw_of([1.0, 0.0]),
                speed: velocity[0].hypot(velocity[1]),
                velocity,
                ..Default::default()
            };
            // On the floor before the edge, then over it: the watch starts.
            motor.walk(&mut route, &at(4.9, 0.0, [2.0, 0.0]), 5.0, |_| true);
            motor.walk(&mut route, &at(5.1, 0.0, [2.0, 0.0]), 5.0, |_| true);
            assert!(motor.last_press.is_some_and(|w| w.from == LandingFrom::Drop));
            let mut keys = 0;
            for _ in 0..(0.8 / TICK_S) as u32 {
                keys = motor.walk(&mut route, &at(5.3, -1.5, [0.0, 4.0]), 5.0, |_| true).0.keys;
            }
            keys
        };
        let before = landings::drop_counts();
        let braked = keys_of(true);
        assert_eq!(braked & key::FORWARD, 0, "{braked:#x}");
        assert_ne!(braked & (key::LEFT | key::RIGHT), 0, "{braked:#x}");
        assert_ne!(keys_of(false) & key::FORWARD, 0);
        let after = landings::drop_counts();
        assert!(after[0].iter().sum::<u64>() >= before[0].iter().sum::<u64>() + 2);
        assert!(after[1].iter().sum::<u64>() > before[1].iter().sum::<u64>());
    }

    /// A jump link of 1.2 m (a sprint jump, only the clients' grid makes
    /// one) is lined up from further back, walked into at a sprint, and
    /// pressed only at speed; the press is counted.
    #[test]
    fn a_sprint_jump_is_walked_into_at_a_sprint_and_pressed_at_speed() {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let mut route = Route::new(vec![
            p(0.0, 0.0, false),
            p(8.0, 0.0, false),
            p(8.4, 1.2, true),
            p(14.0, 1.2, false),
        ]);
        let ledge = Ledge {
            take_off: Vec3::new(8.0, 0.0, 0.0),
            way: [1.0, 0.0],
            face: 0.2,
            reach: 1.5,
            gets_up: true,
            lifts: false,
        };
        let before = sprint_jumps::counts();
        let climb = climb_ledge(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 400, false);
        assert!(climb.up, "{:?}", climb.poses.last());
        assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
        let (_, at) = climb.presses[0];
        assert!(at.speed >= SPRINT_PRESS_SPEED_MS, "{at:?}");
        let sprinting = climb
            .poses
            .iter()
            .zip(&climb.decisions)
            .filter(|(pose, d)| {
                pose.feet.distance_xz(ledge.take_off) <= SPRINT_RUN_UP_M && d.keys & key::SPRINT != 0
            })
            .count();
        assert!(sprinting > 0, "sprint held on the run-up");
        let after = sprint_jumps::counts();
        assert!(after[0].iter().sum::<u64>() > before[0].iter().sum::<u64>(), "press counted");
    }

    /// The lift tests' route: a ledge 1.0 m high (the client's step is 0.8, the lift's ceiling 1.11), 0.6 m deep.
    fn lift_route() -> (Route, Ledge) {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.0, true), p(14.0, 1.0, false)])
            .with_ledge_top(Vec3::new(8.4, 1.0, 0.0), 0.6);
        let ledge = Ledge { take_off: Vec3::new(8.0, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.2, gets_up: true, lifts: true };
        (route, ledge)
    }

    /// A body in a fight runs at the face of a low top with the sprint held and presses no jump: the client lifts it
    /// (`Feel::fight_lift`). The lift is counted tried and up, by its band.
    #[test]
    fn a_body_in_a_fight_lifts_a_low_top_with_no_jump() {
        let (mut route, ledge) = lift_route();
        let before = lifts::counts();
        let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 400, false, 0, Feel { fight_lift: true, ..Feel::default() }, true);
        assert!(climb.presses.is_empty(), "no press: {:?}", climb.presses);
        assert!(climb.up, "{:?}", climb.poses.last());
        let after = lifts::counts();
        let band = 2; // 0.95-1.05
        assert!(after[0][band] > before[0][band], "tried");
        assert!(after[1][band] > before[1][band], "up");
    }

    /// A trace (not a check): a running body on a long straight to a 1.0 m ledge, speed and keys by tick, `--nocapture`.
    #[test]
    #[ignore = "a trace for reading, not a check"]
    fn trace_a_walking_jump_from_a_sprint() {
        let p = |x: f32, y: f32, jump: bool| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: jump.then_some(ledge_to(y)), low: false };
        let mut route = Route::new(vec![p(0.0, 0.0, false), p(20.0, 0.0, false), p(20.4, 1.0, true), p(40.0, 1.0, false)])
            .with_ledge_top(Vec3::new(20.4, 1.0, 0.0), 1.0);
        let ledge = Ledge { take_off: Vec3::new(20.0, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.6, gets_up: true, lifts: false };
        let feel = Feel { sprint_through: false, fight_lift: false, ..Feel::default() };
        let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 700, false, 0, feel, false);
        for (t, (pose, d)) in climb.poses.iter().zip(&climb.decisions).enumerate() {
            if pose.feet.x > 12.0 {
                eprintln!("t {t:3} x {:6.2} y {:4.2} speed {:4.2} sprint {} jump {} fwd {}", pose.feet.x, pose.feet.y, pose.speed,
                    u8::from(d.keys & key::SPRINT != 0), u8::from(d.keys & key::JUMP != 0), u8::from(d.keys & key::FORWARD != 0));
            }
        }
    }

    /// A running body keeps its sprint into a walking jump up a deep top and presses it on the move, at speed, 0.6 m or more
    /// before the face; a shallow top, or the switch off, is lined up at a walk as before.
    #[test]
    fn a_running_body_jumps_a_deep_top_at_a_sprint() {
        let (route, ledge) = lift_route();
        let pressed_at = |top: f32, through: bool| {
            let mut route = Route::new(route.points().to_vec()).with_ledge_top(Vec3::new(8.4, 1.0, 0.0), top);
            let feel = Feel { sprint_through: through, fight_lift: false, ..Feel::default() };
            let mut ledge = Ledge { lifts: false, ..ledge_copy(&ledge) };
            ledge.reach = 1.6;
            let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 500, false, 0, feel, false);
            assert!(climb.up, "top {top} through {through}: {:?}", climb.poses.last());
            climb.presses.first().map(|&(_, at)| (at.speed, ledge.take_off.x - at.feet.x))
        };
        let (speed, before) = pressed_at(3.5, true).expect("pressed");
        assert!(speed >= SPRINT_PRESS_SPEED_MS && before >= 0.6, "speed {speed} before {before}");
        let (slow, _) = pressed_at(3.5, false).expect("pressed");
        assert!(slow < SPRINT_PRESS_SPEED_MS, "walked into: {slow}");
        let (shallow, _) = pressed_at(1.0, true).expect("pressed");
        assert!(shallow < SPRINT_PRESS_SPEED_MS, "a shallow top is walked into: {shallow}");
    }

    fn ledge_copy(l: &Ledge) -> Ledge {
        Ledge { take_off: l.take_off, way: l.way, face: l.face, reach: l.reach, gets_up: l.gets_up, lifts: l.lifts }
    }

    /// A calm body jumps the same top as it always has, pressed before the face, and tries no lift.
    #[test]
    fn a_calm_body_jumps_a_low_top() {
        let (mut route, ledge) = lift_route();
        let before = lifts::counts();
        let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 400, false, 0, Feel::default(), false);
        assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
        let (_, at) = climb.presses[0];
        assert!(ledge.take_off.x - at.feet.x >= 0.6, "pressed at least 0.6 m before the face: {at:?}");
        assert!(climb.up);
        let after = lifts::counts();
        assert!(after[3][2] > before[3][2], "a calm jump");
    }

    /// With the switch off a body in a fight jumps too.
    #[test]
    fn a_fight_lift_switched_off_is_a_jump() {
        let (mut route, ledge) = lift_route();
        let feel = Feel { fight_lift: false, ..Feel::default() };
        let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 400, false, 0, feel, true);
        assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
        assert!(climb.up);
    }

    /// A top the planner did not find deep enough or did not measure, a body the client lets take no sprint: jumped, not
    /// lifted, and the refusal counted.
    #[test]
    fn a_fight_does_not_lift_what_the_client_does_not() {
        let jumped = |route: &mut Route, ledge: &Ledge, block: Option<SprintBlock>| {
            let mut rng = Rng::new(17);
            let mut motor = Motor::new(Feel { sway: 0.0, fight_lift: true, ..Feel::default() }, &mut rng);
            let mut pose = Pose { feet: Vec3::ZERO, yaw: yaw_of([1.0, 0.0]), urgent: true, sprint_block: block, ..Default::default() };
            let mut blend = crate::v026g::bots::kin::Blend::default();
            let kin = Kinematics::default();
            let mut pressed = false;
            for _ in 0..300 {
                let (decision, _) = motor.walk(route, &pose, 5.0, |_| true);
                pressed |= decision.keys & key::JUMP != 0;
                pose.yaw = wrap(pose.yaw + decision.turn.0);
                let local = blend.tick(kin.target_local(decision.keys, 1.0), kin.blend_ticks);
                let velocity = crate::v026g::bots::kin::to_world(local, pose.yaw);
                let x = (pose.feet.x + velocity[0] * TICK_S).min(ledge.take_off.x + ledge.face);
                pose.speed = (x - pose.feet.x).abs() / TICK_S;
                pose.velocity = velocity;
                pose.feet.x = x;
                if pressed {
                    break;
                }
            }
            pressed
        };
        let (route, ledge) = lift_route();
        let before = lifts::refusals();
        let mut shallow = Route::new(route.points().to_vec()).with_ledge_top(Vec3::new(8.4, 1.0, 0.0), 0.2);
        assert!(jumped(&mut shallow, &ledge, None), "a shallow top is jumped");
        let mut unknown = Route::new(route.points().to_vec());
        assert!(jumped(&mut unknown, &ledge, None), "an unmeasured top is jumped");
        let mut carried = route.clone();
        assert!(jumped(&mut carried, &ledge, Some(SprintBlock::Carrying)), "a carrier jumps");
        let after = lifts::refusals();
        assert!(after[0] >= before[0] + 2, "top short counted: {before:?} {after:?}");
        assert!(after[1] > before[1], "blocked counted: {before:?} {after:?}");
    }

    /// A body with no clear run before the face does not lift: the jump is pressed from where it stands.
    #[test]
    fn a_fight_with_no_run_before_the_face_jumps() {
        let (mut route, ledge) = lift_route();
        let mut rng = Rng::new(17);
        let mut motor = Motor::new(Feel { sway: 0.0, fight_lift: true, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let pose = Pose { feet: ledge.take_off, yaw: yaw_of([1.0, 0.0]), speed: 1.0, urgent: true, ..Default::default() };
        let before = lifts::refusals();
        let mut pressed = false;
        for _ in 0..60 {
            let (decision, _) = motor.walk(&mut route, &pose, 5.0, |p| p.x >= ledge.take_off.x - 0.5);
            pressed |= decision.keys & key::JUMP != 0;
        }
        assert!(pressed, "a body with no run jumps");
        assert!(lifts::refusals()[2] > before[2], "no run counted");
    }

    /// A lift that has stood at the face for [`LIFT_WAIT_S`] and is not up is given up for the jump, counted failed.
    #[test]
    fn a_lift_that_does_not_get_up_is_a_jump_after_a_second() {
        let (mut route, mut ledge) = lift_route();
        ledge.lifts = false; // the client does not lift here
        let before = lifts::counts();
        let climb = climb_ledge_urgent(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 600, false, 0, Feel { fight_lift: true, ..Feel::default() }, true);
        assert_eq!(climb.presses.len(), 1, "the jump is pressed after the lift: {:?}", climb.presses);
        assert!(climb.up, "and gets up: {:?}", climb.poses.last());
        let after = lifts::counts();
        assert!(after[2][2] > before[2][2], "failed");
        assert!(after[4][2] > before[4][2], "the jump pressed in a fight");
    }

    /// A lift that reached its face and is not asked for again (the walk aims, the route goes on) is left after
    /// [`LIFT_RESUME_S`]: counted left with its cause, the jump is the way up, and it is no longer a lift at its face.
    #[test]
    fn a_lift_not_asked_for_again_is_left_with_its_cause() {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let (take_off, landing) = (Vec3::new(8.0, 0.0, 0.0), Vec3::new(8.4, 1.0, 0.0));
        motor.jump_try = Some(JumpTry {
            take_off,
            landing,
            tries: 0,
            pressed: None,
            back: false,
            counted: false,
            sprint_counted: false,
            band: BandTry::Approaching,
            lift: LiftTry::Lifting { at_face: Some(0) },
            lift_noted: false,
            lift_seen: Some(0),
            lift_refused_at_face: Some(lifts::Refused::Blocked),
            faced: false,
            walk_up: WalkUp::ToRest,
            wait: None,
            hold: None,
        });
        let before = lifts::left_counts();
        let band = 2; // 0.95-1.05
        motor.follow_lift(take_off);
        assert_eq!(lifts::left_counts(), before, "just seen: not left yet");
        motor.clock = (LIFT_RESUME_S / TICK_S) as u32 + 2;
        assert!(!motor.lift_at_face(), "not seen this tick: no lift at its face");
        motor.follow_lift(take_off);
        let after = lifts::left_counts();
        assert_eq!(after[1][band], before[1][band] + 1, "left for a blocked sprint");
        assert_eq!(motor.jump_try.map(|t| t.lift), Some(LiftTry::GaveUp));
        motor.follow_lift(take_off);
        assert_eq!(lifts::left_counts(), after, "counted once");
    }

    /// A walking jump up a ledge with a short top is pressed farther before its take-off, when the route knows
    /// ([`Route::ledge_lead`]): the clip's root then ends nearer the face and the body stays on the top.
    #[test]
    fn a_ledge_with_a_short_top_is_pressed_farther_before_it() {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let ledge = Ledge { take_off: Vec3::new(8.0, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.2, gets_up: true, lifts: false };
        let press_at = |lead: Option<f32>| {
            let mut route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 0.9, true), p(14.0, 0.9, false)]);
            if let Some(lead) = lead {
                route = route.with_ledge_lead(Vec3::new(8.4, 0.9, 0.0), lead);
            }
            let climb = climb_ledge(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 400, false);
            climb.presses.first().map(|(_, at)| at.feet.distance_xz(ledge.take_off))
        };
        let usual = press_at(None).expect("the usual press");
        let early = press_at(Some(1.4)).expect("the early press");
        assert!(early > usual + 0.3 && early > 1.0, "usual {usual:.2} m before the take-off, early {early:.2} m");
    }

    /// [A347a] A walking jump onto a short top whose window's latest press is 0.55 m before the take-off (`Route::ledge_least`)
    /// is not pressed nearer: a body that comes onto the jump's line at the take-off backs off to the run-up and presses on the
    /// way back in, within the window; with no window it presses where it stands.
    #[test]
    fn a_short_top_is_not_pressed_past_its_windows_latest_press() {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let ledge = Ledge { take_off: Vec3::new(8.0, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.2, gets_up: true, lifts: false };
        let presses = |least: Option<f32>| {
            let mut route = Route::new(vec![p(7.9, 0.0, false), p(8.0, 0.0, false), p(8.4, 0.9, true), p(14.0, 0.9, false)]);
            if let Some(least) = least {
                route = route.with_ledge_window(Vec3::new(8.4, 0.9, 0.0), 0.85, least);
            }
            let climb = climb_ledge(&mut route, &ledge, Vec3::new(7.9, 0.0, 0.0), yaw_of([1.0, 0.0]), 400, false);
            climb.presses.iter().map(|(_, at)| ledge.take_off.x - at.feet.x).collect::<Vec<f32>>()
        };
        let none = presses(None);
        assert!(none.first().is_some_and(|&b| b < 0.55), "no window: pressed where it stands, {none:?}");
        let backed = late_presses::count();
        let windowed = presses(Some(0.55));
        assert!(!windowed.is_empty() && windowed.iter().all(|&b| b >= 0.55), "within the window: {windowed:?}");
        assert!(late_presses::count() > backed, "it backed off");
    }

    /// [A364 P6] Whether a walking jump's frozen walk and air control get it to its landing ([`walk_jump_lands`]): at rest at a 0.9 m
    /// face the hop clears the top at frame 12 and the control's last steps carry it 0.3 m on (a landing 0.4 m past the take-off: up;
    /// 1.2 m: short); walking at 3.5 m/s it is held at the face while under the top and goes on over it; a level gap of 2 m needs about
    /// 2 m/s; a 1.0 m top is never cleared by the short clip (0.998 m).
    #[test]
    fn a_walking_jump_lands_only_with_the_walk_that_carries_it() {
        assert!(walk_jump_lands(0.0, 0.0, 0.4, 0.9));
        assert!(!walk_jump_lands(0.0, 0.0, 1.2, 0.9));
        assert!(walk_jump_lands(3.5, 0.3, 1.2, 0.9));
        assert!(!walk_jump_lands(1.0, 0.0, 2.0, 0.0));
        assert!(walk_jump_lands(3.0, 0.0, 2.0, 0.0));
        // A +1.00 box from a stand (mounted 12 of 12 in the game): over at the steps' highest root, then a quarter of the clip's travel
        // ([A364] the carry of a standstill) and the air control: 0.46 m on.
        assert!(walk_jump_lands(0.0, 0.0, 0.4, 1.0));
        assert!(!walk_jump_lands(0.0, 0.0, 1.0, 1.0));
    }

    /// [A364 P6] A walking ledge jump whose landing its walk would not reach is not pressed at rest: the body backs off to its run-up
    /// once and presses walking into it (and gets up); off, it presses where it stands.
    #[test]
    fn a_walking_jump_too_slow_for_its_landing_backs_off_for_a_run() {
        let (_, ledge) = up_a_ledge(false);
        let climb = |gate: bool, start: Vec3| {
            let (mut route, _) = up_a_ledge(false);
            let feel = Feel { walk_jump_reach: gate, ..walk_ledges() };
            climb_ledge_feel(&mut route, &ledge, start, yaw_of([1.0, 0.0]), 400, false, 0, feel)
        };
        // At rest 0.6 m short of the take-off: the hop's control alone does not carry it 0.6 m on and over the 0.9 m face.
        let start = Vec3::new(ledge.take_off.x - 0.6, ledge.take_off.y, ledge.take_off.z);
        let before = walk_reach::counts();
        let on = climb(true, start);
        assert!(walk_reach::counts()[0] > before[0] || on.presses.first().is_some_and(|(_, at)| at.speed >= 1.0), "{:?}", on.presses);
        assert!(on.presses.first().is_some_and(|(_, at)| at.speed >= 1.0), "{:?}", on.presses);
        assert!(on.up, "{:?}", on.poses.last());
    }

    /// A sprint-band ledge jump (1.2 m, over the walk jump's 1.09) of a body that starts at the take-off, at rest: without
    /// `band_jump_gate` the old fallback presses it there at a walk (the client makes a walk jump of that, which
    /// does not get up); with it the body backs off for a run-up and presses only at speed with the sprint held.
    #[test]
    fn a_band_jump_is_not_pressed_at_a_walk_with_the_gate() {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let ledge = Ledge {
            take_off: Vec3::new(8.0, 0.0, 0.0),
            way: [1.0, 0.0],
            face: 0.2,
            reach: 1.5,
            gets_up: true,
            lifts: false,
        };
        let presses = |gate: bool| {
            let mut route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.2, true), p(14.0, 1.2, false)]);
            // The old fallback is the body as it was: no back-off from a press at rest at the face ([`Feel::carry_jumps`]).
            let feel = Feel { band_jump_gate: gate, carry_jumps: gate, walk_jump_reach: gate, ..Feel::default() };
            climb_ledge_feel(&mut route, &ledge, Vec3::new(8.0, 0.0, 0.0), yaw_of([1.0, 0.0]), 600, false, 0, feel)
        };
        let before = band_jumps::counts();
        let off = presses(false);
        assert!(off.presses.first().is_some_and(|(_, at)| at.speed < SPRINT_PRESS_SPEED_MS), "{:?}", off.presses);
        // [owner-5] The press at a walk names the gate that held the sprint, for the log.
        assert!(
            matches!(off.gates.first(), Some(Some(SprintGate::NotSprinting | SprintGate::Slow { .. }))),
            "{:?}",
            off.gates
        );
        let on = presses(true);
        assert!(!on.presses.is_empty(), "it runs up and jumps: {:?}", on.poses.last());
        assert!(on.presses.iter().all(|(_, at)| at.speed >= SPRINT_PRESS_SPEED_MS), "{:?}", on.presses);
        assert!(on.gates.iter().all(Option::is_none), "pressed at speed with the sprint: no gate, {:?}", on.gates);
        let after = band_jumps::counts();
        let refusals = band_jumps::Slot::RefusedSlow as usize..=band_jumps::Slot::RefusedDirection as usize;
        assert!(after[refusals.clone()].iter().sum::<u64>() > before[refusals].iter().sum::<u64>(), "the slow arrival was refused");
        assert!(on.up, "{:?}", on.poses.last());
    }

    /// A link the grid labels a sprint jump but of 1.07 m (over the grid's cap, under the walk jump's 1.09): without
    /// `band_from_grid` the gate leaves it to the old fallback, pressed at the take-off at a walk (0 of 53 such presses got up in
    /// the stand-in); with it the link is in the band, run up to and pressed only at speed with the sprint held.
    #[test]
    fn a_link_the_grid_calls_a_sprint_jump_is_in_the_band_whatever_its_rise() {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let ledge = Ledge { take_off: Vec3::new(8.0, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.2, gets_up: true, lifts: false };
        let presses = |from_grid: bool| {
            let mut route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.07, true), p(14.0, 1.07, false)]);
            assert_eq!(route.points()[2].jump, Some(Leap::SprintLedge));
            let feel = Feel { band_jump_gate: true, band_from_grid: from_grid, carry_jumps: from_grid, walk_jump_reach: from_grid, ..Feel::default() };
            climb_ledge_feel(&mut route, &ledge, Vec3::new(8.0, 0.0, 0.0), yaw_of([1.0, 0.0]), 600, false, 0, feel)
        };
        let old = presses(false);
        assert!(old.presses.first().is_some_and(|(_, at)| at.speed < SPRINT_PRESS_SPEED_MS), "{:?}", old.presses);
        let new = presses(true);
        assert!(!new.presses.is_empty(), "it runs up and jumps: {:?}", new.poses.last());
        assert!(new.presses.iter().all(|(_, at)| at.speed >= SPRINT_PRESS_SPEED_MS), "{:?}", new.presses);
    }

    /// At a band jump's take-off at speed with the sprint held, a block the client's `can_sprint` says (aiming here) holds
    /// the press, backs the body off (a try spent) and is counted by its reason; after `BAND_REFUSALS` the face is
    /// given up so the route is planned again; the lining up keeps the sprint under the switch only.
    #[test]
    fn a_band_jump_waits_for_what_can_sprint_asks_and_is_given_up_after_the_refusals() {
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let route = || Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.2, true), p(14.0, 1.2, false)]);
        let run = |gate: bool, block: Option<SprintBlock>| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { band_jump_gate: gate, sway: 0.0, ..Feel::default() }, &mut rng);
            let mut route = route();
            let mut keys = Vec::new();
            let mut walked = Walked::OnTheWay;
            for _ in 0..3 {
                motor.walking = true;
                motor.sprinting = true;
                motor.facing_ticks = 100;
                let pose = Pose {
                    feet: Vec3::new(8.0, 0.0, 0.0),
                    yaw: yaw_of([1.0, 0.0]),
                    speed: 5.0,
                    velocity: [5.0, 0.0],
                    sprint_block: block,
                    ..Default::default()
                };
                for _ in 0..30 {
                    let (decision, w) = motor.walk(&mut route, &pose, 5.0, |_| true);
                    keys.push(decision.keys);
                    walked = w;
                }
            }
            (keys, walked, motor.keeps_sprint())
        };
        let before = band_jumps::counts();
        let (open, _, _) = run(true, None);
        assert!(open.iter().any(|k| k & key::JUMP != 0), "at speed, no block: it jumps");
        let (blocked, _, _) = run(true, Some(SprintBlock::Aiming));
        assert!(blocked.iter().all(|k| k & key::JUMP == 0), "aiming: no sprint jump");
        let after = band_jumps::counts();
        let aiming = band_jumps::Slot::RefusedAiming as usize;
        assert!(after[aiming] > before[aiming], "counted as aiming: {after:?}");
        let (_, _, keeps) = run(true, None);
        assert!(keeps, "the sprint is kept for the lining up");
        assert!(!run(false, None).2, "off: as before");
    }

    /// A sprint gap link's lining up keeps the sprint under `band_jump_gate` (and only then).
    #[test]
    fn a_sprint_gap_keeps_the_sprint_through_the_lining_up_only_with_the_gate() {
        let p = |x: f32, y: f32, z: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, z),
            node: 0,
            jump: jump.then_some(Leap::SprintGap(SprintPress { lead: mapdata::PressLead::from_metres(0.5), share: mapdata::Share::FULL, walk: None, aim: PressAim::STRAIGHT, after: AfterLanding::LetGo, way: None })),
            low: false,
        };
        let keeps = |gate: bool| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sprint_gaps: true, band_jump_gate: gate, sway: 0.0, ..Feel::default() }, &mut rng);
            let mut route =
                Route::new(vec![p(0.0, 0.0, 20.0, false), p(0.0, 0.0, 0.0, false), p(3.0, -1.7, 0.0, true), p(6.0, -1.7, 0.0, false)]);
            motor.walking = true;
            motor.sprinting = true;
            let pose = Pose { feet: Vec3::new(0.0, 0.0, 2.0), yaw: yaw_of([0.0, -1.0]), speed: 5.0, ..Default::default() };
            motor.walk(&mut route, &pose, 5.0, |_| true);
            (motor.lining_up(), motor.keeps_sprint())
        };
        assert_eq!(keeps(true), (true, true));
        assert_eq!(keeps(false), (true, false));
    }

    /// With the reckoned bar the sprint is let go of at the empty bar and kept let go of until the bar is over 20,
    /// and for a sprint jump ahead that the bar could not pay (the sprint to it, its run-up, the jump, a margin);
    /// without the gauge, or with the bar full, it goes on.
    #[test]
    fn the_sprint_is_let_go_of_by_the_reckoned_bar() {
        use crate::v026g::bots::stamina::{Gauge, Rates};
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let route = Route::new(vec![p(0.0, 0.0, false), p(20.0, 0.0, false), p(20.4, 1.2, true), p(40.0, 1.2, false)]);
        let sprinting_after = |gauge: Option<Gauge>, tired: bool| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel::default(), &mut rng);
            motor.sprinting = true;
            motor.tired = tired;
            motor.gauge = gauge;
            motor.sprint_by_the_bar(&route, 0.0);
            motor.sprinting
        };
        let bar = |value: f32, low: bool| Some(Gauge { value, low, rates: Rates::LIGHT });
        assert!(sprinting_after(None, false), "no gauge: as before");
        assert!(sprinting_after(bar(100.0, false), false), "a full bar pays the 20 m, the run-up and the jump");
        assert!(!sprinting_after(bar(30.0, false), false), "30 - 22 is under the jump and the margin");
        assert!(!sprinting_after(bar(2.0, false), false), "empty for the sprint");
        assert!(!sprinting_after(bar(0.0, true), false), "locked out");
        assert!(!sprinting_after(bar(10.0, false), true), "tired until the bar is over 20");
        // The jump 20 m on is a sprint jump (1.2 m): with a walk jump (0.5 m) it wants no run-up.
        let walk = Route::new(vec![p(0.0, 0.0, false), p(20.0, 0.0, false), p(20.4, 0.5, true), p(40.0, 0.5, false)]);
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        motor.sprinting = true;
        motor.gauge = bar(40.0, false);
        motor.sprint_by_the_bar(&walk, 0.0);
        assert!(motor.sprinting, "40 - 20 pays a walk jump and the margin");
    }

    /// The life's reserve (`pace.reserve`) moves the lockout's 3 and 20: the sprint is let go of at the drawn stop, not taken up
    /// again before the bar is over stop + gap, and the draw is a life's own (two lives, two numbers; the same seed, the same).
    #[test]
    fn the_sprint_is_let_go_of_at_the_lifes_reserve_and_taken_up_over_its_gap() {
        use crate::v026g::bots::stamina::{Gauge, Rates};
        use crate::v026g::bots::tuning::Reserve;
        use crate::v026g::bots::tuning::Span;
        let route = Route::new(vec![
            Waypoint { at: Vec3::new(0.0, 0.0, 0.0), node: 0, jump: None, low: false },
            Waypoint { at: Vec3::new(60.0, 0.0, 0.0), node: 0, jump: None, low: false },
        ]);
        let bar = |value: f32| Some(Gauge { value, low: false, rates: Rates::LIGHT });
        let after = |reserve: Option<(f32, f32)>, value: f32, tired: bool| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel::default(), &mut rng);
            motor.sprinting = true;
            motor.tired = tired;
            motor.reserve = reserve;
            motor.gauge = bar(value);
            motor.sprint_by_the_bar(&route, 0.0);
            (motor.sprinting, motor.released_by_bar())
        };
        let reserve = Some((20.0, 45.0));
        assert_eq!(after(None, 15.0, false), (true, false), "the old lockout: 15 is over the 3");
        assert_eq!(after(reserve, 15.0, false), (false, true), "under the stop of 20");
        assert_eq!(after(reserve, 30.0, true), (false, true), "tired until the bar is over 45");
        assert_eq!(after(reserve, 50.0, true), (true, false), "back over the start");
        assert_eq!(after(reserve, 30.0, false), (true, false), "between: sprinting goes on");
        // The draw: inside the spans, repeatable, and a life's own.
        let tuning = Reserve { stop: Span::of(10.0, 25.0), gap: Span::of(15.0, 30.0) };
        let draw = |seed: u64| {
            let mut rng = Rng::new(seed);
            let mut motor = Motor::new(Feel::default(), &mut Rng::new(1));
            motor.reserve_for_life(Some(&tuning), &mut rng);
            motor.reserve.expect("drawn")
        };
        let (stop, start) = draw(5);
        assert!((10.0..25.0).contains(&stop) && (stop + 15.0..stop + 30.0).contains(&start), "{stop} {start}");
        assert_eq!(draw(5), (stop, start));
        assert_ne!(draw(6), (stop, start));
        let mut none = Motor::new(Feel::default(), &mut Rng::new(1));
        none.reserve_for_life(None, &mut Rng::new(5));
        assert_eq!(none.reserve, None);
    }

    /// A sprint-band press is aligned when the body's speed along the jump's way is the press speed or more, within 30
    /// degrees of it: 5 m/s straight on is, 5 m/s at 45 degrees (3.5 along) is not, and 4.2 m/s straight on is.
    #[test]
    fn a_band_press_needs_the_run_along_the_jumps_way() {
        let way = [1.0, 0.0];
        assert!(press_aligned([5.0, 0.0], way));
        assert!(press_aligned([4.2, 0.0], way));
        let d45 = 5.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert!(!press_aligned([d45, d45], way), "3.5 m/s of 5 along the way");
        let d25 = 25.0_f32.to_radians();
        assert!(press_aligned([5.0 * d25.cos(), 5.0 * d25.sin()], way), "25 degrees, 4.5 along");
        let d35 = 35.0_f32.to_radians();
        assert!(!press_aligned([6.0 * d35.cos(), 6.0 * d35.sin()], way), "35 degrees is over the 30");
        assert!(!press_aligned([3.9, 0.0], way), "too slow");
    }

    /// A tired body does not take the sprint up to walk into a sprint jump (it walks, the bar comes back); a rested one
    /// does. A sprint gap link's own run is priced like a ledge's run-up: a bar that pays the way to the gap but not
    /// its run lets the sprint go.
    #[test]
    fn a_tired_body_walks_into_a_sprint_jump_and_a_gap_run_is_priced() {
        use crate::v026g::bots::stamina::{Gauge, Rates};
        let ledge = |tired_bar: f32| {
            let p = |x: f32, y: f32, jump: bool| Waypoint {
                at: Vec3::new(x, y, 0.0),
                node: 0,
                jump: jump.then_some(ledge_to(y)),
                low: false,
            };
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
            motor.gauge = Some(Gauge { value: tired_bar, low: false, rates: Rates::LIGHT });
            motor.walking = true;
            let mut route = Route::new(vec![p(0.0, 0.0, false), p(8.0, 0.0, false), p(8.4, 1.2, true), p(14.0, 1.2, false)]);
            let pose = Pose { feet: Vec3::new(6.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 4.0, ..Default::default() };
            motor.walk(&mut route, &pose, 5.0, |_| true);
            motor.sprinting
        };
        assert!(ledge(100.0), "a full bar: the sprint is taken up for the sprint jump");
        assert!(!ledge(2.0), "a spent bar: it walks");
        let gap = |bar: f32| {
            let p = |x: f32, jump: bool| Waypoint {
                at: Vec3::new(x, if jump { -1.7 } else { 0.0 }, 0.0),
                node: 0,
                jump: jump.then_some(Leap::SprintGap(SprintPress { lead: mapdata::PressLead::from_metres(0.5), share: mapdata::Share::FULL, walk: None, aim: PressAim::STRAIGHT, after: AfterLanding::LetGo, way: None })),
                low: false,
            };
            let route = Route::new(vec![p(-20.0, false), p(0.0, false), p(3.0, true), p(6.0, false)]);
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sprint_gaps: true, sway: 0.0, ..Feel::default() }, &mut rng);
            motor.sprinting = true;
            motor.gauge = Some(Gauge { value: bar, low: false, rates: Rates::LIGHT });
            motor.sprint_by_the_bar(&route, 19.5);
            motor.sprinting
        };
        // 0.5 m to the take-off: the way costs 0.5, the gap's 1.5 m run 1.5 more, the jump and its margin 15.
        assert!(gap(18.0), "pays the way, the run and the jump");
        assert!(!gap(16.0), "pays the way and the jump, not the run");
    }

    /// With `drop_walk` the sprint is let go of 3 m before the edge of a planned drop, so the body is walked off it;
    /// far from the edge, or with the switch off, the sprint of a long straight stretch goes on.
    #[test]
    fn a_planned_drop_is_walked_off_not_sprinted_into_the_air() {
        let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
        let route = || Route::new(vec![p(0.0, 0.0), p(20.0, 0.0), p(20.5, -3.0), p(60.0, -3.0)]);
        let keys_at = |on: bool, x: f32| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { drop_walk: on, sway: 0.0, ..Feel::default() }, &mut rng);
            motor.walking = true;
            motor.sprinting = true;
            motor.facing_ticks = 100;
            let pose = Pose { feet: Vec3::new(x, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 5.0, ..Default::default() };
            motor.walk(&mut route(), &pose, 5.0, |_| true).0.keys
        };
        assert_ne!(keys_at(true, 5.0) & key::SPRINT, 0, "far from the edge the sprint goes on");
        assert_eq!(keys_at(true, 18.0) & key::SPRINT, 0, "3 m from the edge: walked off");
        assert_ne!(keys_at(false, 18.0) & key::SPRINT, 0, "off: as before");
    }

    /// A planned drop the planner found safe at a sprint is sprinted off (the release is skipped, counted), one it did
    /// not is walked off as before; a descent by walk links only (a ramp, stairs: a planner's route with no drop
    /// recorded) is no drop, the sprint goes on.
    #[test]
    fn a_drop_safe_at_a_sprint_is_sprinted_off() {
        let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
        let points = vec![p(0.0, 0.0), p(20.0, 0.0), p(20.5, -3.0), p(60.0, -3.0)];
        let keys_at = |safe: bool| {
            let mut route = Route::new(points.clone());
            if safe {
                route = route.with_sprint_safe(vec![Vec3::new(20.5, -3.0, 0.0)]);
            }
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { drop_walk: true, sway: 0.0, ..Feel::default() }, &mut rng);
            motor.walking = true;
            motor.sprinting = true;
            motor.facing_ticks = 100;
            let pose = Pose { feet: Vec3::new(18.0, 0.0, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 5.0, ..Default::default() };
            motor.walk(&mut route, &pose, 5.0, |_| true).0.keys
        };
        assert_ne!(keys_at(true) & key::SPRINT, 0, "safe at a sprint: the sprint goes on");
        assert_eq!(keys_at(false) & key::SPRINT, 0, "not known to be safe: walked off");
    }

    /// A descent by walk links only (a planner's route with no drop recorded: stairs, a ramp, 3 m down in 20 m) is no drop:
    /// with `drop_walk` the sprint goes on along it; a route nothing is known of (made by hand) is released as before.
    #[test]
    fn a_planned_descent_by_walk_links_keeps_the_sprint_with_drop_walk() {
        let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
        let keys_at = |planned: bool| {
            let mut route = Route::new(vec![p(0.0, 0.0), p(20.0, -3.0), p(60.0, -3.0)]);
            if planned {
                route = route.planned_by_walks();
            }
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { drop_walk: true, sway: 0.0, ..Feel::default() }, &mut rng);
            motor.walking = true;
            motor.sprinting = true;
            motor.facing_ticks = 100;
            let pose = Pose { feet: Vec3::new(8.0, -1.2, 0.0), yaw: yaw_of([1.0, 0.0]), speed: 5.0, ..Default::default() };
            motor.walk(&mut route, &pose, 5.0, |_| true).0.keys
        };
        assert_ne!(keys_at(true) & key::SPRINT, 0, "a descent by walk links: sprinted");
        assert_eq!(keys_at(false) & key::SPRINT, 0, "nothing known of the route: released as before");
    }

    /// [A386] A gap link's route: along +x to the take-off at the origin, the landing 3 m on and 1.7 m down.
    fn gap_route(leap: Leap) -> Route {
        let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
        Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(3.0, -1.7, Some(leap)), p(6.0, -1.7, None)])
    }

    /// [A386] One tick of a motor walking `route` with the body at `x` on the link's line facing +x, `speed` m/s along it.
    fn gap_tick(motor: &mut Motor, route: &mut Route, x: f32, speed: f32, block: Option<SprintBlock>) -> (u32, Walked) {
        let pose = Pose {
            feet: Vec3::new(x, 0.0, 0.0),
            yaw: yaw_of([1.0, 0.0]),
            speed,
            velocity: [speed, 0.0],
            sprint_block: block,
            ..Default::default()
        };
        let (decision, walked) = motor.walk(route, &pose, 5.0, |_| true);
        (decision.keys, walked)
    }

    fn sprint_link(walk: Option<GapPress>) -> Leap {
        Leap::SprintGap(SprintPress { lead: mapdata::PressLead::from_metres(0.5), share: mapdata::Share::FULL, walk, aim: PressAim::STRAIGHT, after: AfterLanding::LetGo, way: None })
    }

    /// [F3] The lead gate ([`lead_off`]): the stored window's span on each side where it has width, today's 0.2 m elsewhere.
    #[test]
    fn the_lead_gate_reads_the_stored_window_where_it_has_width() {
        use mapdata::grid::gap::{SpeedBand, TakeoffWindow};
        let window = |least: f32, most: f32| TakeoffWindow {
            lead_m: (least, most),
            side_m: (0.15, 0.15),
            turn_rad: (0.1, 0.1),
            aim_side_m: 0.0,
            aim_turn_rad: 0.0,
            speed: SpeedBand::Walk,
            fastest_kit: true,
        };
        let lead = 0.6;
        // None stored: today's 0.2 m either side.
        assert!(!lead_off(0.79, lead, None) && lead_off(0.81, lead, None) && !lead_off(0.41, lead, None) && lead_off(0.39, lead, None));
        // The 0.1 m earlier neighbour lands, the 0.2 m one does not: 0.1 m earlier; later the whole 0.2 m.
        let w = Some(window(0.4, 0.7));
        assert!(!lead_off(0.69, lead, w) && lead_off(0.71, lead, w));
        assert!(!lead_off(0.41, lead, w) && lead_off(0.39, lead, w));
        // No width later (the 0.1 m later neighbour does not land): today's 0.2 m that side, not a knife edge at the lead.
        let w = Some(window(0.6, 0.8));
        assert!(!lead_off(0.41, lead, w) && lead_off(0.39, lead, w) && !lead_off(0.79, lead, w));
    }

    /// [map 91] [`rest_in_window`]: a slow press's rest point with no line to it (Mamayev Kurgan's rise, the rest 0.4 m behind the
    /// take-off on no grid floor, a raised floor 0.2-0.3 m behind) rests at the nearest clear point the rest test takes; none
    /// when the window has none; never past the take-off.
    #[test]
    fn a_rest_with_no_line_is_the_nearest_clear_point_the_rest_test_takes() {
        // The take-off at x 0, the way +x: a point m behind it is at x -m.
        let at = |m: f32| Vec3::new(-m, 0.0, 0.0);
        let flown_window = |p: Vec3| (p.x + 0.4).abs() <= FlownWindow::LEAD_M + 1e-4;
        let floor_to_0_3 = |p: Vec3| -p.x <= 0.3 + 1e-4;
        let rest = rest_in_window(0.4, at, &flown_window, &floor_to_0_3).expect("the raised floor is in the window");
        assert!((rest.x + 0.3).abs() < 1e-4, "the clear point nearest the rest point: {rest:?}");
        // No clear point in the window: none, not a rest the press is not walked up from.
        assert_eq!(rest_in_window(0.4, at, &flown_window, &|p: Vec3| -p.x <= 0.15), None);
        // A clear point the rest test does not take is not a rest.
        assert_eq!(rest_in_window(0.4, at, &|p: Vec3| (p.x + 0.4).abs() <= 0.05, &floor_to_0_3), None);
        // Never past the take-off.
        assert_eq!(rest_in_window(0.1, at, &|_| true, &|p: Vec3| p.x > 0.0), None);
    }

    /// [A386] [`press_due`]: the key moves the body a step later (`StepInput::Previous`), so the press is the tick whose next
    /// step starts nearest the lead: at 5 m/s (0.25 m a step) the ticks from 0.875 m before the lead's point down.
    #[test]
    fn a_press_is_due_on_the_tick_whose_jump_step_starts_nearest_the_lead() {
        assert!(!press_due(1.4, 0.5, 5.0), "two steps' travel out: the next tick is nearer");
        assert!(press_due(0.87, 0.5, 5.0), "the next step starts 0.12 m past the lead, the one after 0.13 m short of it");
        assert!(press_due(0.5, 0.5, 0.0), "at rest at the lead");
        assert!(!press_due(0.6, 0.5, 0.0), "at rest short of it");
    }

    /// [A386] A sprint link (`Leap::SprintGap`, `Feel::sprint_gaps`) is run straight along its way from its run-up at a sprint,
    /// and pressed on the tick its jump step starts nearest the flown lead, only at the client's sprint jump: sprint held, no
    /// block and the last step's speed at or over the body's walk cap (0x33705A). Short of the cap at the press: no key, a
    /// back-off. Off: a walking gap jump, no sprint held.
    #[test]
    fn a_sprint_link_is_run_straight_and_pressed_only_at_the_clients_sprint_jump() {
        let motor = |on: bool| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sprint_gaps: on, sway: 0.0, ..Feel::default() }, &mut rng);
            motor.walking = true;
            motor
        };
        // On the line 2 m before the take-off at a sprint: forward and sprint, no press yet.
        let (run, _) = gap_tick(&mut motor(true), &mut gap_route(sprint_link(None)), -2.0, 5.0, None);
        assert_eq!(run & (key::FORWARD | key::SPRINT), key::FORWARD | key::SPRINT, "run straight at a sprint: {run:#x}");
        assert_eq!(run & key::JUMP, 0, "not yet");
        // 0.85 m before the take-off at 5 m/s: the next step starts 0.6 m before it, nearest the lead 0.5: the press.
        let (press, _) = gap_tick(&mut motor(true), &mut gap_route(sprint_link(None)), -0.85, 5.0, None);
        assert_ne!(press & key::JUMP, 0, "pressed: {press:#x}");
        // The same place under the body's walk cap (3.5 m/s at level 1): the client would play the short jump: no press.
        let mut slow = motor(true);
        let (short, _) = gap_tick(&mut slow, &mut gap_route(sprint_link(None)), -0.6, 3.0, None);
        assert_eq!(short & key::JUMP, 0, "under the cap: no press: {short:#x}");
        assert!(slow.jump_try.is_some_and(|t| t.back && t.tries == 1), "backed off, the try spent");
        // A body of a faster kit (level 1.1: cap 3.85 m/s) at 3.7 m/s: under its own cap.
        let mut fast_kit = motor(true);
        let pose = Pose {
            feet: Vec3::new(-0.6, 0.0, 0.0),
            yaw: yaw_of([1.0, 0.0]),
            speed: 3.7,
            velocity: [3.7, 0.0],
            walk_cap: WalkCap::of_level(1.1),
            ..Default::default()
        };
        fast_kit.sprinting = true;
        assert_eq!(fast_kit.walk(&mut gap_route(sprint_link(None)), &pose, 5.0, |_| true).0.keys & key::JUMP, 0, "under its own cap");
        // Off: no sprint held on the run.
        assert_eq!(gap_tick(&mut motor(false), &mut gap_route(sprint_link(None)), -2.0, 5.0, None).0 & key::SPRINT, 0);
    }

    /// [A386] A sprint link the client refuses now (`can_sprint` 0x2DBF40: here a reload) is pressed by its walking press when
    /// the link has one (A385-FORMAT §5), with no sprint; with none it is refused ([`Walked::JumpRefused`]), no try spent.
    #[test]
    fn a_refused_sprint_link_takes_its_walking_press_or_is_refused() {
        let walk = GapPress { lead: mapdata::PressLead::from_metres(0.8), walk: WalkPress::Cap, share: mapdata::Share::landed(9), aim: PressAim::STRAIGHT, way: None };
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sprint_gaps: true, sway: 0.0, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let reload = Some(SprintBlock::Reloading);
        // At the walk cap, the walking press's next step 0.8 m before the take-off: pressed, no sprint.
        let (keys, walked) = gap_tick(&mut motor, &mut gap_route(sprint_link(Some(walk))), -1.0, 3.5, reload);
        assert_eq!(walked, Walked::OnTheWay);
        assert_ne!(keys & key::JUMP, 0, "the walking press: {keys:#x}");
        assert_eq!(keys & key::SPRINT, 0, "no sprint: {keys:#x}");
        // No walking press: refused at once, nothing pressed, no try counted.
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sprint_gaps: true, sway: 0.0, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let (keys, walked) = gap_tick(&mut motor, &mut gap_route(sprint_link(None)), -2.0, 5.0, reload);
        assert_eq!(walked, Walked::JumpRefused(Vec3::ZERO));
        assert_eq!(keys, 0);
        assert!(motor.jump_try.is_none_or(|t| t.tries == 0), "no try spent");
    }

    /// [A386] A gap link's landing stays as flown: after the press the reckoned body goes into the air; on its first step on the
    /// ground the move keys and the sprint are let go until it is at rest, then the walk goes on. A route going on on the same
    /// top is walked on at once.
    #[test]
    fn a_route_jumps_landing_lets_go_until_at_rest_then_walks_on() {
        let walk = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.5), walk: WalkPress::Cap, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
        let run = |route_on_top: bool| {
            let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
            // The landing 3 m on, 1.7 m down; the next corner on its top, or a drop 2 m lower.
            let next = if route_on_top { p(6.0, -1.7, None) } else { p(6.0, -3.7, None) };
            let mut route = Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(3.0, -1.7, Some(walk)), next]);
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
            motor.walking = true;
            let pose = |x: f32, y: f32, speed: f32, footing: Footing| Pose {
                feet: Vec3::new(x, y, 0.0),
                yaw: yaw_of([1.0, 0.0]),
                speed,
                velocity: [speed, 0.0],
                footing,
                ..Default::default()
            };
            let (press, _) = motor.walk(&mut route, &pose(-0.7, 0.0, 3.5, Footing::Ground), 5.0, |_| true);
            assert_ne!(press.keys & key::JUMP, 0, "pressed: {:#x}", press.keys);
            motor.clock += 1;
            motor.walk(&mut route, &pose(0.5, 0.3, 3.5, Footing::Air), 5.0, |_| true);
            motor.clock += 1;
            let (landed, _) = motor.walk(&mut route, &pose(3.0, -1.7, 2.0, Footing::Ground), 5.0, |_| true);
            // [utd] While it lets go the lip guard, the landing brake and the watches leave it be (`Motor::letting_go`).
            let settling = motor.letting_go();
            motor.clock += 1;
            let (rest, _) = motor.walk(&mut route, &pose(3.1, -1.7, 0.0, Footing::Ground), 5.0, |_| true);
            (landed.keys, rest.keys, settling, motor.letting_go())
        };
        let moves = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
        // [utd] The same with the route going on along the landing's top: let go until at rest, then walked on (v54's replays:
        // walked on at once and braked by the lip guard, 28 of 44 came back down; let go, all 44 stay).
        for route_on_top in [false, true] {
            let (landed, rest, settling, after) = run(route_on_top);
            assert_eq!(landed & moves, 0, "let go on landing (route on top {route_on_top}): {landed:#x}");
            assert!(settling, "the let-go landing is left be (route on top {route_on_top})");
            assert_ne!(rest & moves, 0, "at rest: walks on (route on top {route_on_top}): {rest:#x}");
            assert!(!after, "at rest it is the walk's again (route on top {route_on_top})");
        }
    }

    /// [due hold] A flown gap press held past its lead by the due test's other terms is told once at its press: its lead, the
    /// ticks it was held and by which terms, where it was first due and where it went (logging only).
    #[test]
    fn a_gap_press_held_past_its_lead_is_told_at_its_press() {
        let held = DueHeld { take_off: Vec3::new(15.0, 2.0, 26.5), lead: 1.2, first_before: 1.25, since: 100, ticks: [0, 0, 0, 7, 2] };
        let line = held.line(0.05, 2.16, 109);
        assert!(line.contains("due at its lead 1.20 m held 9 ticks (not facing 7, resting 2)"), "{line}");
        assert!(line.contains("from 1.25 m before its take-off") && line.contains("pressed at 0.05 m, 2.16 m/s"), "{line}");
        assert!(!line.contains("not lined"), "a term that held no tick is not named: {line}");
    }

    /// [A386 R83/R94] An aimed press is lined up on the flight's own line: the point `lead` back from [`aimed_line`]'s origin is
    /// `controller::jump::press_point` with the aim's side, and its way is the flight's heading (the link's way turned `turn`
    /// counter-clockwise); a straight press keeps the link's take-off and way.
    #[test]
    fn an_aimed_press_is_lined_up_on_the_flights_own_line() {
        let take_off = Vec3::new(10.0, 2.0, -4.0);
        let way = [0.6, 0.8];
        let straight = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(1.2), walk: WalkPress::Cap, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
        assert_eq!(aimed_line(take_off, way, straight), (take_off, way));
        let aim = PressAim::new(-6, 4).expect("within the record's steps");
        let lead = mapdata::PressLead::from_metres(1.2);
        let aimed = Leap::SprintGap(SprintPress { lead, share: mapdata::Share::FULL, walk: None, aim, after: AfterLanding::LetGo, way: None });
        let (origin, heading) = aimed_line(take_off, way, aimed);
        let n = mapdata::controller::jump::Neighbour { lead: 0.0, side: aim.side_m(), turn: aim.turn_rad(), dy: 0.0, fastest: false };
        let flown = mapdata::controller::jump::press_point(take_off, (way[0], way[1]), lead.metres(), n);
        let pressed = Vec3::new(origin.x - heading[0] * lead.metres(), origin.y, origin.z - heading[1] * lead.metres());
        assert!(pressed.distance_xz(flown) < 1e-5 && (pressed.y - flown.y).abs() < 1e-6, "the press point is the flight's: {pressed:?} {flown:?}");
        let (sin, cos) = aim.turn_rad().sin_cos();
        let turned = [way[0] * cos - way[1] * sin, way[0] * sin + way[1] * cos];
        assert!((heading[0] - turned[0]).abs() < 1e-6 && (heading[1] - turned[1]).abs() < 1e-6, "the flight's heading: {heading:?}");
        assert!((aim.side_m() + 0.3).abs() < 1e-6 && (aim.turn_rad() - 0.2).abs() < 1e-6, "R83's aim in steps of 0.05");
        // #1899's widened set: walking leads down to 0.01 (a walk at the take-off is stored so, 0 being the walk-off's code) and
        // the aims (+-6, +-6), (+-3, +-4), (+-3, +-6): the same press point and heading as the flyer's at every one.
        for lead in [0.01, 0.1, 0.3] {
            let lead = mapdata::PressLead::from_metres(lead);
            for (side, turn) in [(6, 6), (-6, -6), (6, -6), (3, 4), (-3, -4), (3, -6), (-3, 6)] {
                let aim = PressAim::new(side, turn).expect("within the record's steps");
                let leap = Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share: mapdata::Share::FULL, aim, way: None });
                let (origin, heading) = aimed_line(take_off, way, leap);
                let n = mapdata::controller::jump::Neighbour { lead: 0.0, side: aim.side_m(), turn: aim.turn_rad(), dy: 0.0, fastest: false };
                let flown = mapdata::controller::jump::press_point(take_off, (way[0], way[1]), lead.metres(), n);
                let pressed = Vec3::new(origin.x - heading[0] * lead.metres(), origin.y, origin.z - heading[1] * lead.metres());
                assert!(pressed.distance_xz(flown) < 1e-5, "lead {} aim {side} {turn}: {pressed:?} {flown:?}", lead.metres());
                assert!((heading[0].hypot(heading[1]) - 1.0).abs() < 1e-5, "a unit heading");
            }
        }
    }

    /// [A386] A flown press is pressed only within the offsets the grid flew it over (`jump::neighbourhood`): its jump's first
    /// step within the lead's ±0.2 m, the feet within 0.15 m of the line; the window is the flyer's own constants.
    #[test]
    fn a_flown_press_is_pressed_only_within_its_flown_window() {
        assert_eq!(FlownWindow::LEAD_M, 0.2);
        assert_eq!(FlownWindow::SIDE_M, mapdata::controller::jump::NEIGHBOUR_SIDE_M);
        assert_eq!(FlownWindow::TURN_RAD, mapdata::controller::jump::NEIGHBOUR_TURN_RAD);
        let ahead = |before: f32, side: f32| Ahead {
            aim: Vec3::ZERO,
            lined: true,
            way: [1.0, 0.0],
            before,
            side,
            going: true,
            end: None,
            stand: false,
            let_go: false,
            leap: Leap::Gap(GapPress {
                lead: mapdata::PressLead::from_metres(0.4),
                walk: WalkPress::Slow(0),
                share: mapdata::Share::landed(14),
                aim: PressAim::STRAIGHT,
                way: None,
            }),
            approach: Approach::Walk,
            rise: 1.1,
            take_off_above: 0.0,
            lead_m: 0.0,
            least_m: 0.0,
            run_up: 0.4,
            span: 0.5,
            cast: None,
        };
        let pose = Pose::default();
        // A standing jump flown 0.4 m before the take-off: from rest at 0.25 to 0.55 it is in the window ...
        assert_eq!(flown_press_off(&ahead(0.25, 0.0), &pose, 0.0), None);
        assert_eq!(flown_press_off(&ahead(0.55, 0.1), &pose, 0.0), None);
        // ... at 0.17 or 0.64 (map 7's presses) it is not, nor 0.2 m off the line.
        assert_eq!(flown_press_off(&ahead(0.17, 0.0), &pose, 0.0), Some(FlownOff::Lead));
        assert_eq!(flown_press_off(&ahead(0.64, 0.0), &pose, 0.0), Some(FlownOff::Lead));
        assert_eq!(flown_press_off(&ahead(0.4, 0.2), &pose, 0.0), Some(FlownOff::Side));
        // A walking press at the cap: the jump's first step starts a step's travel on (0.575 m now at 3.5 m/s: 0.4 m).
        let walking = |before: f32| Ahead {
            leap: Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.4), walk: WalkPress::Cap, share: mapdata::Share::landed(14), aim: PressAim::STRAIGHT, way: None }),
            ..ahead(before, 0.0)
        };
        let cap = pose.walk_cap.ms();
        assert_eq!(flown_press_off(&walking(0.4 + cap * TICK_S), &pose, cap), None);
        assert_eq!(flown_press_off(&walking(0.1), &pose, cap), Some(FlownOff::Lead), "arrived past its lead");
        // Not flown: not asked.
        let ledge = Ahead { leap: Leap::Ledge, ..ahead(0.0, 0.5) };
        assert_eq!(flown_press_off(&ledge, &pose, 0.0), None);
    }

    /// [A386] A gap or rim link is pressed only as the grid flew it ([`flown_press_off`]): a slow press of k steps under its
    /// walk-up's step k + 1 ((k + 1) / 6 of the cap), and any flown press with the feet within the flight's run-up height of the
    /// take-off. Off it: no key, a back-off. A ledge or an unflown gap link is not asked.
    #[test]
    fn a_gap_link_is_pressed_only_at_its_flown_speed_and_height() {
        let ahead = |leap: Leap, take_off_above: f32| Ahead {
            aim: Vec3::ZERO,
            lined: true,
            way: [1.0, 0.0],
            before: 0.1,
            side: 0.0,
            going: true,
            end: None,
            stand: false,
            let_go: false,
            leap,
            approach: Approach::Walk,
            rise: 2.0,
            take_off_above,
            lead_m: 0.0,
            least_m: 0.0,
            run_up: 0.2,
            span: 0.5,
            cast: None,
        };
        let slow = |k: u8, share: mapdata::Share| {
            Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.1), walk: WalkPress::Slow(k), share, aim: PressAim::STRAIGHT, way: None })
        };
        let pose = Pose::default();
        let flown = mapdata::Share::landed(9);
        // Step 2 of the walk-up is 2 / 6 of 3.5 m/s: under 3 / 6 (1.75) it is the flown press.
        assert_eq!(flown_press_off(&ahead(slow(2, flown), 0.0), &pose, 1.2), None);
        assert_eq!(flown_press_off(&ahead(slow(2, flown), 0.0), &pose, 2.5), Some(FlownOff::Fast));
        // A standing jump: under 1 / 6 of the cap.
        assert_eq!(flown_press_off(&ahead(slow(0, flown), 0.0), &pose, 0.2), None);
        assert_eq!(flown_press_off(&ahead(slow(0, flown), 0.0), &pose, 2.8), Some(FlownOff::Fast));
        // [utd] A press flown at the cap: at the walk-up's end, not under its step 5 (5 / 6 of the cap).
        let cap = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.1), walk: WalkPress::Cap, share: flown, aim: PressAim::STRAIGHT, way: None });
        let cap_ms = pose.walk_cap.ms();
        assert_eq!(flown_press_off(&ahead(cap, 0.0), &pose, cap_ms), None);
        assert_eq!(flown_press_off(&ahead(cap, 0.0), &pose, 5.0 / 6.0 * cap_ms), None);
        assert_eq!(flown_press_off(&ahead(cap, 0.0), &pose, 2.2), Some(FlownOff::Slow), "v54's 2.2-2.9 m/s presses of cap links");
        // The feet 0.57 m under the take-off: no flight starts there.
        assert_eq!(flown_press_off(&ahead(slow(2, flown), 0.57), &pose, 1.0), Some(FlownOff::Height));
        // Not flown: not asked.
        assert_eq!(flown_press_off(&ahead(slow(2, mapdata::Share::UNFLOWN), 0.57), &pose, 3.0), None);
        assert_eq!(flown_press_off(&ahead(Leap::Ledge, 0.57), &pose, 3.0), None);
        // In a motor: a fast arrival at a standing jump's point is no press, and the walk-up starts again from rest.
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let mut route = gap_route(slow(0, flown));
        let (keys, _) = gap_tick(&mut motor, &mut route, -0.1, 0.0, None);
        assert_ne!(keys & key::JUMP, 0, "at rest at its point: the standing jump");
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let mut route = gap_route(slow(0, flown));
        // Once at rest on the line, then away off it, then back at its point at 2.8 m/s: no press.
        gap_tick(&mut motor, &mut route, -0.1, 0.0, None);
        motor.jump_try.as_mut().expect("a try").pressed = None;
        motor.jump_try.as_mut().expect("a try").walk_up = WalkUp::Walking;
        let (keys, _) = gap_tick(&mut motor, &mut route, -0.1, 2.8, None);
        assert_eq!(keys & key::JUMP, 0, "too fast for the standing jump: {keys:#x}");
    }

    /// [fix-move, owner-16 row 29] A plain jump link 0.9 m up (no press stored) is walked to its point [`LEDGE_STAND_LEAD_M`]
    /// before the take-off, stood at until the body is at rest (no move key, no press), and pressed from the stand; one over the
    /// standing jump's top keeps the walking jump (no stand).
    #[test]
    fn a_plain_ledge_up_to_the_standing_top_is_pressed_from_a_stand() {
        let route_up = |rise: f32| {
            let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
            Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(0.5, rise, Some(Leap::Ledge)), p(5.0, rise, None)])
        };
        let fresh = || {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
            motor.walking = true;
            motor
        };
        let mut motor = fresh();
        let mut route = route_up(0.9);
        let (keys, _) = gap_tick(&mut motor, &mut route, -LEDGE_STAND_LEAD_M, 2.0, None);
        assert_eq!(keys & (key::FORWARD | key::JUMP), 0, "at its point, still moving: stands: {keys:#x}");
        let (keys, _) = gap_tick(&mut motor, &mut route, -LEDGE_STAND_LEAD_M, 0.0, None);
        assert_ne!(keys & key::JUMP, 0, "at rest at its point: the standing press: {keys:#x}");
        // Past the leads the exe landed from a stand (0-0.5 m): no stand there, the body comes back to its point.
        let mut motor = fresh();
        let mut route = route_up(0.9);
        let (keys, _) = gap_tick(&mut motor, &mut route, 0.1, 0.0, None);
        assert_eq!(keys & key::JUMP, 0, "past the take-off at rest: no press: {keys:#x}");
        // Over the standing jump's top: the walking jump's approach, no stand short of the face.
        assert!(1.05 > STANDING_JUMP_M && 1.05 <= mapdata::Body::default().max_jump);
        let mut motor = fresh();
        let mut route = route_up(1.05);
        let (keys, _) = gap_tick(&mut motor, &mut route, -LEDGE_STAND_LEAD_M, 2.0, None);
        assert_ne!(keys & key::FORWARD, 0, "a 1.05 m ledge is walked into: {keys:#x}");
    }

    /// [A386] A slow link (`WalkPress::Slow`, `jump::Kind::Slow`) is walked to its run-up point (its walk-up from a stand before
    /// the lead), stood at until the body is at rest (no move key), then walked up and pressed; a standing jump (0 steps) at its
    /// point, at rest.
    #[test]
    fn a_slow_link_comes_to_rest_at_its_run_up_then_walks_up_and_presses() {
        let slow = |steps: u8| Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Slow(steps), share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
        let walk_up = mapdata::controller::jump::blend_steps_m(mapdata::controller::jump::WALK_CAP_MS, 3);
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let mut route = gap_route(slow(3));
        // At its run-up point, still moving: stands (no move key, no press).
        let (keys, _) = gap_tick(&mut motor, &mut route, -(0.6 + walk_up), 2.0, None);
        assert_eq!(keys & (key::FORWARD | key::JUMP), 0, "stands to come to rest: {keys:#x}");
        // At rest there: walks up.
        let (keys, _) = gap_tick(&mut motor, &mut route, -(0.6 + walk_up), 0.0, None);
        assert_ne!(keys & key::FORWARD, 0, "walks up: {keys:#x}");
        assert_eq!(keys & key::JUMP, 0);
        // The walk-up's press: 0.6 m before the take-off at 1.75 m/s (step 3's 3 / 6 of the cap).
        let (keys, _) = gap_tick(&mut motor, &mut route, -0.65, 1.75, None);
        assert_ne!(keys & key::JUMP, 0, "pressed on the walk-up: {keys:#x}");
        // A standing jump: at rest at its point, pressed.
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let mut route = gap_route(slow(0));
        let (keys, _) = gap_tick(&mut motor, &mut route, -0.6, 0.0, None);
        assert_ne!(keys & key::JUMP, 0, "the standing jump: {keys:#x}");
    }

    /// [loops] A slow press's body walked in at the walk cap is let go where it comes to rest inside the window
    /// ([`let_go_travel_m`]), not where its feet enter it; a slow body short of that walks on.
    #[test]
    fn a_slow_press_lets_go_where_the_body_comes_to_rest_in_its_window() {
        let slow = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Slow(0), share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
        let travel = let_go_travel_m(3.5);
        assert!((travel - 0.6125).abs() < 1e-4, "{travel}");
        let fresh = || {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
            motor.walking = true;
            motor
        };
        let moves = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
        // The run-up point at -0.6; its window -0.8..-0.4. At -1.3 at 3.5 m/s the rest is at -0.69: let go.
        let (mut motor, mut route) = (fresh(), gap_route(slow));
        let early = slow_rests::count();
        let (keys, _) = gap_tick(&mut motor, &mut route, -1.3, 3.5, None);
        assert_eq!(keys & moves, 0, "its rest is in the window: let go: {keys:#x}");
        assert!(slow_rests::count() > early);
        // At -1.3 at 0.5 m/s the rest is at -1.21, short of it: walks on.
        let (mut motor, mut route) = (fresh(), gap_route(slow));
        let (keys, _) = gap_tick(&mut motor, &mut route, -1.3, 0.5, None);
        assert_ne!(keys & key::FORWARD, 0, "short of the window: walks on: {keys:#x}");
        // At -1.6 at 3.5 m/s the rest is at -0.99, short of it: walks on.
        let (mut motor, mut route) = (fresh(), gap_route(slow));
        let (keys, _) = gap_tick(&mut motor, &mut route, -1.6, 3.5, None);
        assert_ne!(keys & key::FORWARD, 0, "short of the window: walks on: {keys:#x}");
    }

    /// [loops] A slow standing press whose body never comes to rest at its point (it arrives at 2 m/s every tick) is not waited
    /// at forever: each wait of [`PRESS_WAIT_S`] at the press point spends a try, none before it, and after [`JUMP_TRIES`] the
    /// link fails ([`Walked::JumpFailed`]) with no press made.
    #[test]
    fn a_wait_at_the_press_point_spends_a_try_and_the_link_fails() {
        let slow = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Slow(0), share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let mut route = gap_route(slow);
        let per_wait = (PRESS_WAIT_S / TICK_S).ceil() as usize;
        let spent = press_waits::count();
        for tick in 0..per_wait - 2 {
            let (keys, walked) = gap_tick(&mut motor, &mut route, -0.6, 2.0, None);
            assert_eq!(keys & key::JUMP, 0, "tick {tick}: not at rest, no press");
            assert_eq!(walked, Walked::OnTheWay, "tick {tick}");
        }
        assert_eq!(press_waits::count(), spent, "no try spent before {PRESS_WAIT_S} s");
        let mut failed = None;
        for tick in 0..per_wait * (JUMP_TRIES as usize + 1) {
            let (keys, walked) = gap_tick(&mut motor, &mut route, -0.6, 2.0, None);
            assert_eq!(keys & key::JUMP, 0, "tick {tick}: no press");
            if walked != Walked::OnTheWay {
                failed = Some(walked);
                break;
            }
        }
        assert!(matches!(failed, Some(Walked::JumpFailed(_))), "{failed:?}");
        assert!(press_waits::count() >= spent + u64::from(JUMP_TRIES), "each wait spent a try");
    }

    /// [stuck watch] A body lining up for a route jump that is held still with its walk held, short of the press point (a wall,
    /// another body, a take-off out of reach), has the try's deadline: each [`PRESS_WAIT_S`] spends a try, none before it, and
    /// after [`JUMP_TRIES`] the link fails ([`Walked::JumpFailed`]), as the stuck watch it is no longer left to would not make
    /// it. A body that walks on there (2 m/s) spends nothing.
    #[test]
    fn a_body_held_still_at_a_link_with_its_walk_held_spends_its_tries_and_the_link_fails() {
        let walking = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Cap, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
        let fresh = || {
            let mut rng = Rng::new(5);
            Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng)
        };
        let per_wait = (PRESS_WAIT_S / TICK_S).ceil() as usize;
        // Walking on 1.5 m before the take-off: lined up, no wait.
        let (mut motor, mut route) = (fresh(), gap_route(walking));
        let (spent, held) = (press_waits::count(), press_waits::blocked_count());
        for tick in 0..per_wait * 2 {
            let (keys, walked) = gap_tick(&mut motor, &mut route, -1.5, 2.0, None);
            assert_eq!(walked, Walked::OnTheWay, "tick {tick}");
            assert_eq!(keys & key::JUMP, 0, "tick {tick}");
        }
        assert!(motor.lining_up(), "the motor owns the body there");
        assert_eq!(press_waits::count(), spent, "walking on: no try spent");
        // Held still there with the walk held: no try before PRESS_WAIT_S, then a try a wait, then the link fails.
        let (mut motor, mut route) = (fresh(), gap_route(walking));
        for tick in 0..per_wait - 2 {
            let (keys, walked) = gap_tick(&mut motor, &mut route, -1.5, 0.0, None);
            assert_ne!(keys & key::FORWARD, 0, "tick {tick}: the walk held: {keys:#x}");
            assert_eq!(walked, Walked::OnTheWay, "tick {tick}");
        }
        assert!(press_waits::blocked_count() > held, "the wait runs for the held body");
        assert_eq!(press_waits::count(), spent, "no try spent before {PRESS_WAIT_S} s");
        let mut failed = None;
        for tick in 0..per_wait * (JUMP_TRIES as usize + 1) {
            let (keys, walked) = gap_tick(&mut motor, &mut route, -1.5, 0.0, None);
            assert_eq!(keys & key::JUMP, 0, "tick {tick}: no press");
            if walked != Walked::OnTheWay {
                failed = Some(walked);
                break;
            }
        }
        assert!(matches!(failed, Some(Walked::JumpFailed(_))), "{failed:?}");
        assert!(press_waits::count() >= spent + u64::from(JUMP_TRIES), "each wait spent a try");
    }

    /// A jump that does not get the body up is tried again only from the
    /// run-up, [`JUMP_TRIES`] times in all, each at the take-off; then it
    /// is given up on ([`Walked::JumpFailed`]). Walking or aiming. Held
    /// short of the take-off (a wall before it), it is never pressed.
    #[test]
    fn a_jump_that_did_not_get_up_is_tried_from_the_run_up_then_given_up() {
        for aiming in [false, true] {
            let (mut route, mut ledge) = up_a_ledge(false);
            ledge.gets_up = false;
            let climb = climb_ledge(
                &mut route,
                &ledge,
                Vec3::ZERO,
                yaw_of([1.0, 0.0]),
                800,
                aiming,
            );
            assert!(!climb.up);
            assert_eq!(
                climb.walked,
                Walked::JumpFailed(ledge.take_off),
                "aiming {aiming}"
            );
            let ticks: Vec<usize> = climb.presses.iter().map(|&(tick, _)| tick).collect();
            assert_eq!(
                ticks.len(),
                JUMP_TRIES as usize,
                "aiming {aiming}: {:?} then {:?}",
                climb.presses,
                &climb.poses[climb.poses.len().saturating_sub(5)..]
            );
            for &(_, at) in &climb.presses {
                assert!(
                    at.feet.x >= ledge.take_off.x - 0.9,
                    "aiming {aiming}: {at:?}"
                );
            }
            // Back at the run-up between two tries.
            for pair in ticks.windows(2) {
                let back = climb.poses[pair[0]..pair[1]]
                    .iter()
                    .any(|pose| pose.feet.x <= ledge.take_off.x - RUN_UP_M + AT_RUN_UP_M + 1e-3);
                assert!(
                    back,
                    "aiming {aiming}: {pair:?} {:?}",
                    climb.poses[pair[0]..pair[1]]
                        .iter()
                        .map(|pose| (pose.feet.x, pose.yaw))
                        .collect::<Vec<_>>()
                );
            }
            // A wall at x 3: never at the take-off, never pressed.
            let (mut route, mut ledge) = up_a_ledge(false);
            ledge.take_off.x = 3.0;
            ledge.face = 0.0;
            ledge.gets_up = false;
            let held = climb_ledge(
                &mut route,
                &ledge,
                Vec3::ZERO,
                yaw_of([1.0, 0.0]),
                200,
                aiming,
            );
            assert!(held.presses.is_empty(), "aiming {aiming}");
        }
    }

    /// [`Motor::on_jump_line`] ([`Feel::straight_jumps`]): far back from a ledge's take-off the body is not on its line; lined
    /// up within [`STRAIGHT_JUMP_M`] of it, it is, and so it stays through the press and the air (within [`CARRY_S`]); the
    /// motor's own keys there are forward alone.
    #[test]
    fn a_body_lined_up_near_a_take_off_is_on_the_jumps_line_through_the_air() {
        let (mut route, ledge) = up_a_ledge(false);
        let mut rng = Rng::new(31);
        let mut motor = Motor::new(walk_ledges(), &mut rng);
        motor.walk(&mut route, &facing_x(Vec3::new(0.5, 0.0, 0.0)), 5.0, |_| true);
        assert!(!motor.on_jump_line(), "4.1 m before the take-off");
        let climb = climb_ledge(&mut route, &ledge, Vec3::new(2.0, 0.0, 0.0), yaw_of([1.0, 0.0]), 300, false);
        assert_eq!(climb.presses.len(), 1, "{:?}", climb.presses);
        // Replay to the press: on the line from 2 m before it, forward alone, and still on it a few ticks after.
        let (mut route, _) = up_a_ledge(false);
        let mut rng = Rng::new(17);
        let mut motor = Motor::new(walk_ledges(), &mut rng);
        let press = climb.presses[0].0;
        for (tick, pose) in climb.poses.iter().enumerate().take(press + 5) {
            let (decision, _) = motor.walk(&mut route, pose, 5.0, |_| true);
            let before = ledge.take_off.x - pose.feet.x;
            if tick >= press || (motor.jump_line.is_some() && before <= STRAIGHT_JUMP_M - 0.05) {
                assert!(motor.on_jump_line(), "tick {tick}, {before:.2} m before");
                assert_eq!(decision.keys & (key::LEFT | key::RIGHT), 0, "tick {tick}");
            }
        }
    }

    /// A ledge whose take-off is 0.6 m over the floor the body walks (the route's take-off on a step the body is not
    /// on, as at Vostok Radar Station and Mamayev Kurgan, A198): the landing is 1.5 m over the feet, out of any jump's
    /// reach. It is never pressed, the switch on or off (the hold is always on); with `press_in_reach` it is given up at the
    /// take-off's place; off, the walk goes on up the route's legs, and a body held still there with its walk held has the
    /// try's deadline ([`Motor::jump_key`], the stuck watch left to the motor at a link): the link fails after [`JUMP_TRIES`]
    /// waits of [`PRESS_WAIT_S`], not before, where it was held forever. An ordinary ledge is climbed the same with the switch
    /// on and off.
    #[test]
    fn a_jump_out_of_reach_of_the_feet_is_not_pressed_with_press_in_reach() {
        let p = |x: f32, y: f32, jump: bool| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: jump.then_some(ledge_to(y)), low: false };
        let high = || {
            let route = Route::new(vec![p(0.0, 0.0, false), p(4.6, 0.6, false), p(5.0, 1.5, true), p(10.0, 1.5, false)]);
            let ledge = Ledge { take_off: Vec3::new(4.6, 0.0, 0.0), way: [1.0, 0.0], face: 0.2, reach: 1.2, gets_up: false, lifts: false };
            (route, ledge)
        };
        for on in [false, true] {
            let feel = Feel { press_in_reach: on, ..Feel::default() };
            let (mut route, ledge) = high();
            let climb = climb_ledge_feel(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 800, false, 0, feel.clone());
            assert!(climb.presses.is_empty(), "on {on}: {:?}", climb.presses);
            assert_eq!(climb.walked, Walked::JumpFailed(Vec3::new(4.6, 0.6, 0.0)), "on {on}: {:?}", climb.poses.last());
            if !on {
                let held_s = climb.poses.len() as f32 * TICK_S;
                assert!(held_s >= JUMP_TRIES as f32 * PRESS_WAIT_S, "the deadline's waits, not sooner: {held_s:.2} s");
            }
            let (mut route, ledge) = up_a_ledge(false);
            let climb = climb_ledge_feel(&mut route, &ledge, Vec3::ZERO, yaw_of([1.0, 0.0]), 300, false, 0, feel);
            assert!(climb.up, "on {on}: {:?}", climb.poses.last());
            assert_eq!(climb.presses.len(), 1, "on {on}: {:?}", climb.presses);
        }
    }

    /// A body a floor under a ledge jump's take-off (the route's walk steps up to it not yet walked), out of reach of the jump,
    /// is not lined up: it follows the route up the steps, and is not pressed for. Mamayev Kurgan's (-2.90, 29.58, 105.38): three
    /// walk steps from 28.08 up to the take-off, the bots aimed at the run-up point at the take-off's height across them and
    /// pressed 1.5 m under it. On the take-off's floor the same body is lined up.
    #[test]
    fn a_body_a_floor_under_the_take_off_follows_the_route_up_to_it() {
        let p = |x: f32, y: f32, jump: bool| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: jump.then_some(ledge_to(0.82)), low: false };
        let steps = || Route::new(vec![p(0.0, 0.0, false), p(0.75, 0.72, false), p(1.25, 1.5, false), p(1.75, 2.32, true), p(4.0, 2.32, false)]);
        let mut route = steps();
        let mut rng = Rng::new(1);
        let mut motor = Motor::new(walk_ledges(), &mut rng);
        let clear = |_: Vec3| true;
        let mut ahead_of = |motor: &mut Motor, feet: Vec3| {
            let pose = Pose { feet, yaw: 0.0, pitch: 0.0, speed: 0.0, ..Default::default() };
            let (s, _) = route.progress(feet);
            motor.jump_ahead(&route, &pose, s, &clear, None).expect("the jump is ahead")
        };
        // At the steps' foot, 0.6 m before the take-off on the ground and 1.5 m under it.
        let under = ahead_of(&mut motor, Vec3::new(0.65, 0.0, 0.0));
        assert!(!under.lined, "under the take-off: not on the jump's line");
        // The run-up point the lining aimed at: on the jump's line behind the take-off, at the take-off's height, over the ground.
        let run_up = Vec3::new(1.25 - RUN_UP_M, 1.5, 0.0);
        assert!((under.aim - run_up).length() > 0.3, "not the run-up point: {:?}", under.aim);
        let (_, off) = steps().progress(under.aim);
        assert!(off < 0.05, "the aim is on the route's legs: {:?} off {off}", under.aim);
        assert!(under.out_of_reach(STANDING_JUMP_M));
        // On the take-off's floor, on the jump's line: lined up.
        let mut rng = Rng::new(1);
        let mut motor = Motor::new(walk_ledges(), &mut rng);
        let on = ahead_of(&mut motor, Vec3::new(1.2, 1.5, 0.0));
        assert!(on.lined && !on.out_of_reach(STANDING_JUMP_M), "{on:?}");
    }

    /// [`Ahead::out_of_reach`]: the feet under the take-off and the landing above the reach: the bench's failed presses (A198)
    /// are out of reach of the jump each made, a body on the take-off's floor is not.
    #[test]
    fn out_of_reach_asks_both_the_floor_and_the_rise() {
        let ahead = |take_off_above: f32, rise: f32, leap: Leap| Ahead {
            aim: Vec3::ZERO,
            lined: true,
            way: [1.0, 0.0],
            before: 0.0,
            side: 0.0,
            going: true,
            end: None,
            stand: false,
            let_go: false,
            leap,
            approach: Approach::Walk,
            rise,
            take_off_above,
            lead_m: 0.0,
            least_m: 0.0,
            run_up: 0.0,
            span: 0.5,
            cast: None,
        };
        // Vostok Radar Station (8.41, 2.86, -16.51), up 0.95 m: walking jumps pressed 0.08-0.40 m under the take-off.
        for under in [0.08, 0.18, 0.30, 0.40] {
            assert!(ahead(under, 0.95, Leap::Ledge).out_of_reach(STANDING_JUMP_M), "{under}");
        }
        // Mamayev Kurgan (17.35, 29.82, 119.88), up 0.99 m, 0.48-0.56 m under; (63.60, 36.39, 121.12), 1.36-1.50 m under.
        assert!(ahead(0.48, 0.99, Leap::Ledge).out_of_reach(STANDING_JUMP_M));
        assert!(ahead(1.36, 0.87, Leap::Ledge).out_of_reach(SPRINT_JUMP_LOW_M));
        // On the take-off's floor or over it: pressed, whatever the rise.
        assert!(!ahead(0.0, 1.25, Leap::SprintLedge).out_of_reach(SPRINT_JUMP_LOW_M));
        assert!(!ahead(-0.3, 0.9, Leap::Ledge).out_of_reach(STANDING_JUMP_M));
        // Under the floor but within the jump's reach: pressed.
        assert!(!ahead(0.35, 0.6, Leap::Ledge).out_of_reach(STANDING_JUMP_M));
        assert!(!ahead(0.25, 0.9, Leap::SprintLedge).out_of_reach(SPRINT_JUMP_LOW_M));
        assert!(ahead(0.35, 0.7, Leap::Ledge).out_of_reach(STANDING_JUMP_M));
        // A gap link is pressed at its own point: not asked.
        assert!(!ahead(1.0, 1.0, Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.5), walk: WalkPress::Cap, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None })).out_of_reach(SPRINT_JUMP_LOW_M));
    }

    /// [map 91] [`Ahead::walks_lined`] and [`Ahead::at_press_point`] on Mamayev Kurgan's rise (a flown standing press, lead 0.4 m):
    /// the stand press's body walks only within its press's facing, so the walk starts on the press's tick; any other lined
    /// body within [`LINE_UP_GO`]. The press wait counts only at the press's point, not past the take-off on the landing's side.
    #[test]
    fn a_stand_press_walks_only_facing_its_press_and_waits_only_at_its_point() {
        let gap = |walk: WalkPress| Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.4), walk, share: mapdata::Share::FULL, aim: PressAim::STRAIGHT, way: None });
        let ahead = |leap: Leap, before: f32, side: f32| Ahead {
            aim: Vec3::ZERO,
            lined: true,
            way: [1.0, 0.0],
            before,
            side,
            going: true,
            end: None,
            stand: false,
            let_go: false,
            leap,
            approach: Approach::Walk,
            rise: 1.54,
            take_off_above: 0.0,
            lead_m: 0.0,
            least_m: 0.0,
            run_up: 0.4,
            span: 1.7,
            cast: None,
        };
        let stand = ahead(gap(WalkPress::Slow(0)), 0.31, 0.11);
        assert!(stand.leap.flown());
        // The trace's turns at rest 0.31 m before: 0.36, 0.16 and 0.11 rad off the way stand; within the flight's turn it walks.
        for still in [0.36, 0.16, 0.11] {
            assert!(!stand.walks_lined(still), "{still}");
        }
        assert!(stand.walks_lined(FlownWindow::TURN_RAD) && stand.walks_lined(0.05));
        // A walk-up of steps, a walking press and a ledge walk within LINE_UP_GO, as before.
        for leap in [gap(WalkPress::Slow(2)), gap(WalkPress::Cap), Leap::Ledge] {
            let a = ahead(leap, 0.31, 0.11);
            assert!(a.walks_lined(0.36) && !a.walks_lined(LINE_UP_GO));
        }
        // The wait: at the rest (0.31 m before) and to within the window past the press point (0.21 m before); not 1.95 m past the
        // take-off on the landing's side, nor 0.41 m off the line.
        assert!(stand.at_press_point());
        assert!(ahead(gap(WalkPress::Slow(0)), 0.21, 0.0).at_press_point());
        assert!(!ahead(gap(WalkPress::Slow(0)), -1.95, 0.0).at_press_point());
        assert!(!ahead(gap(WalkPress::Slow(0)), 0.47, 0.41).at_press_point());
        // A ledge's wait is as before.
        assert!(ahead(Leap::Ledge, -0.5, 0.5).at_press_point());
    }

    /// A route's end up a ledge is not arrived at from under it; up it, it
    /// is.
    #[test]
    fn an_end_up_a_ledge_is_arrived_at_only_up_it() {
        let mut rng = Rng::new(19);
        let p = |x: f32, y: f32, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(ledge_to(y)),
            low: false,
        };
        let route = || {
            Route::new(vec![
                p(0.0, 0.0, false),
                p(4.6, 0.0, false),
                p(5.0, 0.9, true),
            ])
        };
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let (_, walked) = motor.walk(
            &mut route(),
            &facing_x(Vec3::new(4.6, 0.0, 0.0)),
            5.0,
            |_| true,
        );
        assert_eq!(walked, Walked::OnTheWay);
        let (_, walked) = motor.walk(
            &mut route(),
            &facing_x(Vec3::new(5.0, 0.9, 0.0)),
            5.0,
            |_| true,
        );
        assert_eq!(walked, Walked::Arrived);
    }

    /// A walk to an exact spot that asks for 0.25 m does not end at 0.45 m (where every other walk ends, within 0.6 m): the
    /// body walks on until it is inside.
    #[test]
    fn a_walk_to_an_exact_spot_goes_on_to_the_radius_the_play_asked_for() {
        let mut rng = Rng::new(7);
        let p = |x: f32| Waypoint {
            at: Vec3::new(x, 0.0, 0.0),
            node: 0,
            jump: None,
            low: false,
        };
        let route = || Route::new(vec![p(0.0), p(5.0)]);
        let at = |x: f32| facing_x(Vec3::new(x, 0.0, 0.0));
        let mut motor = Motor::new(Feel::default(), &mut rng);
        // An ordinary walk ends within Feel::arrive_m (0.6 m) of its end.
        assert_eq!(motor.walk(&mut route(), &at(4.55), 5.0, |_| true).1, Walked::Arrived);
        // An exact spot asked within 0.25 m does not end at 0.45 m, and ends at 0.2 m.
        motor.exact_end = Some(0.25);
        assert_eq!(motor.walk(&mut route(), &at(4.55), 5.0, |_| true).1, Walked::OnTheWay);
        assert_eq!(motor.walk(&mut route(), &at(4.8), 5.0, |_| true).1, Walked::Arrived);
        // Without a radius of its own it ends where every walk ends.
        motor.exact_end = Some(motor.feel.arrive_m);
        assert_eq!(motor.walk(&mut route(), &at(4.55), 5.0, |_| true).1, Walked::Arrived);
    }

    /// A world that shows the body still under the jump it pressed, after
    /// the reckoning took it up and the route on, has the route looked at
    /// from the jump's leg again: it is not off the route, and lines up.
    #[test]
    fn under_a_jump_that_did_not_get_up_the_route_is_taken_back() {
        let mut rng = Rng::new(23);
        let (mut route, _) = up_a_ledge(false);
        // A body held still at the take-off (no back-off to a run-up at the face: [`Feel::carry_jumps`] off).
        let mut motor = Motor::new(Feel { carry_jumps: false, walk_jump_reach: false, ..Feel::default() }, &mut rng);
        // Pressed at the take-off.
        let mut pressed = false;
        for _ in 0..40 {
            let (decision, _) =
                motor.walk(&mut route, &facing_x(Vec3::new(4.6, 0.0, 0.0)), 5.0, |_| {
                    true
                });
            pressed |= decision.keys & key::JUMP != 0;
        }
        assert!(pressed);
        // Reckoned up and on.
        motor.walk(&mut route, &facing_x(Vec3::new(6.5, 0.9, 0.0)), 5.0, |_| {
            true
        });
        assert!(route.segment() >= 2);
        // A world: under it.
        let (_, walked) = motor.walk(&mut route, &facing_x(Vec3::new(4.7, 0.0, 0.0)), 5.0, |_| {
            true
        });
        assert_eq!(walked, Walked::OnTheWay);
        assert_eq!(route.segment(), 1);
        assert!(motor.lining_up());
    }

    /// A low leg is walked crouched, from a metre before it, and not
    /// sprinted; past it the body stands again.
    #[test]
    fn a_low_leg_is_walked_crouched() {
        let mut rng = Rng::new(5);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let mut route = ledge_then_low();
        let crouched = |motor: &mut Motor, route: &mut Route, x: f32| {
            let (decision, _) = motor.walk(route, &facing_x(Vec3::new(x, 0.0, 0.0)), 5.0, |_| true);
            decision.keys & key::CROUCH != 0
        };
        assert!(!crouched(&mut motor, &mut route, 2.0));
        assert!(crouched(&mut motor, &mut route, 4.5));
        assert!(crouched(&mut motor, &mut route, 7.0));
        let (decision, _) =
            motor.walk(&mut route, &facing_x(Vec3::new(7.0, 0.0, 0.0)), 5.0, |_| {
                true
            });
        assert_eq!(decision.keys & key::SPRINT, 0);
        assert!(!crouched(&mut motor, &mut route, 12.0));
        // Aiming too (a route of its own: a route keeps where the body was).
        let mut route = ledge_then_low();
        let (decision, _) = motor.walk_aiming(
            &mut route,
            &facing_x(Vec3::new(7.0, 0.0, 0.0)),
            5.0,
            |_| true,
            (0.0, 0.0),
        );
        assert_ne!(decision.keys & key::CROUCH, 0, "aiming too");
    }

    /// Out of a blast (register #30) the sprint is taken on a 6 m route, facing the way, with no 10 m straight stretch and no
    /// facing time to wait for; the same route at a walk is not sprinted before its end, nor a run (`Gait::Run`) under the old
    /// rule (the default); a run with `feel.sprint_turns` sprints it.
    #[test]
    fn an_escape_sprints_on_a_short_route_and_a_walk_does_not() {
        let sprinted = |gait: Gait, feel: Feel| {
            let mut route = route(&[(0.0, 0.0), (6.0, 0.0)]);
            let (decisions, _) = walk_feel(feel, &mut route, Vec3::new(0.0, 0.0, 0.0), yaw_of([1.0, 0.0]), 80, (gait, Floor::Open), &mut Vec::new());
            decisions.iter().filter(|d| d.keys & key::SPRINT != 0).count()
        };
        let old = Feel { sprint_turns: None, ..Feel::default() };
        let turns = Feel { sprint_turns: Some(SprintTurns::default()), ..Feel::default() };
        assert!(sprinted(Gait::Escape, old.clone()) >= 5, "an escape sprints: {}", sprinted(Gait::Escape, old.clone()));
        assert_eq!(sprinted(Gait::Walk, turns.clone()), 0);
        assert_eq!(sprinted(Gait::Run, old), 0, "a run needs the long straight under the old rule");
        assert!(sprinted(Gait::Run, turns) > 0, "with sprint_turns a run sprints the short leg");
    }

    /// An escape is the legs running: the sprint into a walking jump is kept as for `Gait::Run`.
    #[test]
    fn an_escape_and_a_run_both_run() {
        assert!(Gait::Escape.runs() && Gait::Run.runs() && !Gait::Walk.runs() && !Gait::Cruise.runs());
    }

    /// The ticks a body walking `points` from the first, faced along the first leg, holds the sprint keys within `near_m`
    /// of `at` on its way there (up to and with its nearest to `at`); and in all.
    fn sprinted_near(feel: &Feel, gait: Gait, points: &[(f32, f32)], at: (f32, f32), near_m: f32) -> (usize, usize) {
        sprinted_near_on(feel, (gait, Floor::Open), points, at, near_m)
    }

    /// [`sprinted_near`] on a floor of the kind given all the way.
    fn sprinted_near_on(feel: &Feel, legs: (Gait, Floor), points: &[(f32, f32)], at: (f32, f32), near_m: f32) -> (usize, usize) {
        let mut r = route(points);
        let mut feet = Vec::new();
        let yaw = yaw_of([points[1].0 - points[0].0, points[1].1 - points[0].1]);
        let start = Vec3::new(points[0].0, 0.0, points[0].1);
        let (decisions, _) = walk_feel(feel.clone(), &mut r, start, yaw, 400, legs, &mut feet);
        let at = Vec3::new(at.0, 0.0, at.1);
        let nearest = (0..feet.len()).min_by(|&a, &b| feet[a].distance_xz(at).total_cmp(&feet[b].distance_xz(at))).unwrap_or(0);
        let sprint = |k: &usize| decisions[*k].keys & key::SPRINT != 0;
        let near = (0..=nearest).filter(sprint).filter(|&k| feet[k].distance_xz(at) <= near_m).count();
        (near, (0..decisions.len()).filter(sprint).count())
    }

    /// A leg of `first` metres along +x, then a turn of `deg` degrees (to the left) and `then` metres on.
    fn turning(first: f32, deg: f32, then: f32) -> [(f32, f32); 3] {
        let a = deg.to_radians();
        [(0.0, 0.0), (first, 0.0), (first + then * a.cos(), then * a.sin())]
    }

    /// `feel.sprint_turns` (A207): a run, and the legs the pace gate decides, sprint a 6 m leg and on through a turn of 60
    /// degrees, and of 90; the walk does not, nor the gate's legs when the switch is for the run only, nor a run with the
    /// switch off (the old rule asks 10 m of straight way).
    #[test]
    fn with_sprint_turns_a_run_sprints_a_short_leg_and_through_a_turn() {
        let on = Feel { sprint_turns: Some(SprintTurns::default()), ..Feel::default() };
        let run_only = Feel {
            sprint_turns: Some(SprintTurns { gaits: SprintGaits::Run, ..SprintTurns::default() }),
            ..Feel::default()
        };
        for deg in [60.0, 90.0] {
            let points = turning(6.0, deg, 8.0);
            let near = |feel: &Feel, gait| sprinted_near(feel, gait, &points, points[1], 2.0).0;
            assert!(near(&on, Gait::Run) >= 5, "{deg}: a run into the turn: {}", near(&on, Gait::Run));
            assert!(near(&on, Gait::Cruise) >= 5, "{deg}: the gate's legs: {}", near(&on, Gait::Cruise));
            // And on through it: the second leg's first metres are sprinted too.
            let after = (points[1].0 + 1.5 * deg.to_radians().cos(), 1.5 * deg.to_radians().sin());
            assert!(sprinted_near(&on, Gait::Run, &points, after, 1.0).0 >= 1, "{deg}: through the turn");
            assert_eq!(near(&on, Gait::Walk), 0, "{deg}: a walk");
            assert_eq!(near(&run_only, Gait::Cruise), 0, "{deg}: the switch for the run only");
            assert_eq!(near(&Feel { sprint_turns: None, ..Feel::default() }, Gait::Run), 0, "{deg}: the old rule");
        }
    }

    /// `feel.sprint_turns`: a turn sharper than `sharp_deg` is not sprinted into: the sprint of the leg before it is let go
    /// of `release_m` before it; and the route's end keeps the old rule's release ([`Feel::sprint_until_m`]).
    #[test]
    fn with_sprint_turns_the_sprint_is_let_go_of_before_a_sharp_turn_and_the_end() {
        let on = Feel { sprint_turns: Some(SprintTurns::default()), ..Feel::default() };
        let points = turning(12.0, 150.0, 12.0);
        let (at_turn, all) = sprinted_near(&on, Gait::Run, &points, points[1], 0.8);
        assert!(all >= 20, "the leg before is sprinted: {all}");
        assert_eq!(at_turn, 0, "not into the sharp turn");
        let (at_end, _) = sprinted_near(&on, Gait::Run, &points, points[2], 2.5);
        assert_eq!(at_end, 0, "not into the route's end");
    }

    /// On an edge's floor ([`Floor::Edge`]) the old rule decides: the 6 m leg into a turn of 60 degrees is not sprinted, a
    /// leg of 14 m is, and let go of before its corner.
    #[test]
    fn with_sprint_turns_the_old_rule_decides_at_an_edge() {
        let on = Feel { sprint_turns: Some(SprintTurns::default()), ..Feel::default() };
        let short = turning(6.0, 60.0, 8.0);
        assert!(sprinted_near_on(&on, (Gait::Run, Floor::Open), &short, short[1], 2.0).0 >= 5, "open: sprinted");
        assert_eq!(sprinted_near_on(&on, (Gait::Run, Floor::Edge), &short, short[1], 2.0).1, 0, "edge: a short leg is walked");
        let long = turning(14.0, 60.0, 8.0);
        let (into, all) = sprinted_near_on(&on, (Gait::Run, Floor::Edge), &long, long[1], 2.0);
        assert!(all >= 10 && into == 0, "edge: the long leg is sprinted ({all}), let go before the corner ({into})");
    }

    /// A doorway's centre and the corner 1 m past it turn the way by 100 degrees together: one turn, read through
    /// `merge_m`; each alone is 50.
    #[test]
    fn two_corners_close_together_are_one_turn() {
        let a = 50f32.to_radians();
        let r = route(&[(0.0, 0.0), (6.0, 0.0), (6.0 + a.cos(), a.sin()), (6.0 + a.cos() + 8.0 * (2.0 * a).cos(), a.sin() + 8.0 * (2.0 * a).sin())]);
        assert!((r.turn_at(1).to_degrees() - 50.0).abs() < 0.5);
        assert!((r.turn_through(1, 2.0).to_degrees() - 100.0).abs() < 0.5, "{}", r.turn_through(1, 2.0).to_degrees());
        assert!((r.turn_through(1, 0.5).to_degrees() - 50.0).abs() < 0.5);
        let (to, k) = r.sharp_ahead(0.0, 80f32.to_radians(), 2.0);
        assert_eq!(k, Some(1));
        assert!((to - 6.0).abs() < 1e-3);
        assert_eq!(r.sharp_ahead(0.0, 80f32.to_radians(), 0.5).1, None);
    }

    /// Walks a body that does what the keys and turns say, with the
    /// movement model, until it arrives; returns the decisions.
    fn walk(route: &mut Route, start: Vec3, yaw: f32, ticks: usize) -> (Vec<Decision>, Pose) {
        walk_as(route, start, yaw, ticks, Gait::Walk)
    }

    /// [`walk`] with the legs asked to `gait`.
    fn walk_as(route: &mut Route, start: Vec3, yaw: f32, ticks: usize, gait: Gait) -> (Vec<Decision>, Pose) {
        walk_feel(Feel::default(), route, start, yaw, ticks, (gait, Floor::Open), &mut Vec::new())
    }

    /// [`walk_as`] with `feel`, each tick's feet put in `feet`.
    fn walk_feel(
        feel: Feel,
        route: &mut Route,
        start: Vec3,
        yaw: f32,
        ticks: usize,
        (gait, floor): (Gait, Floor),
        feet: &mut Vec<Vec3>,
    ) -> (Vec<Decision>, Pose) {
        let kin = Kinematics::default();
        let mut rng = Rng::new(7);
        let mut motor = Motor::new(feel, &mut rng);
        let mut pose = Pose {
            feet: start,
            yaw,
            pitch: 0.0,
            speed: 0.0,
            gait,
            floor,
            ..Default::default()
        };
        let mut blend = crate::v026g::bots::kin::Blend::default();
        let mut decisions = Vec::new();
        for _ in 0..ticks {
            let (decision, walked) = motor.walk(route, &pose, 5.0, |_| true);
            assert!(!matches!(walked, Walked::Off(_)), "{pose:?}");
            decisions.push(decision);
            feet.push(pose.feet);
            if walked == Walked::Arrived {
                break;
            }
            pose.yaw = wrap(pose.yaw + decision.turn.0);
            pose.pitch += decision.turn.1;
            let local = blend.tick(kin.target_local(decision.keys, 1.0), kin.blend_ticks);
            let velocity = crate::v026g::bots::kin::to_world(local, pose.yaw);
            pose.feet = Vec3::new(
                pose.feet.x + velocity[0] * TICK_S,
                0.0,
                pose.feet.z + velocity[1] * TICK_S,
            );
            pose.speed = velocity[0].hypot(velocity[1]);
            pose.velocity = velocity;
        }
        (decisions, pose)
    }

    #[test]
    fn a_body_walks_a_route_round_a_corner_smoothly_and_sprints_on_the_straight() {
        let feel = Feel::default();
        // 30 m along +z, a right angle, 20 m along +x; starting faced away.
        let mut r = route(&[(0.0, 0.0), (0.0, 30.0), (20.0, 30.0)]);
        let (decisions, pose) = walk(&mut r, Vec3::ZERO, PI * 0.9, 600);
        assert!(pose.feet.distance_xz(Vec3::new(20.0, 0.0, 30.0)) <= feel.arrive_m + 0.3);
        // Smooth: the turning speed changes by at most the top change a
        // tick, and never passes the top speed.
        let rates: Vec<f32> = decisions.iter().map(|d| d.turn.0 / TICK_S).collect();
        for pair in rates.windows(2) {
            assert!(
                (pair[1] - pair[0]).abs() <= feel.max_turn_accel * TICK_S + 1e-3
                    || pair[1] == 0.0
                    || pair[1].abs() < pair[0].abs(),
                "{pair:?}"
            );
        }
        assert!(rates.iter().all(|r| r.abs() <= feel.max_turn_speed + 1e-3));
        // It sprinted on the 30 m stretch, and not into the corner.
        let sprint = |d: &Decision| d.keys & key::SPRINT != 0;
        assert!(decisions.iter().any(sprint));
        // The about-turn at the start: forward let go, then taken up.
        assert_eq!(decisions[0].keys & key::FORWARD, 0);
        assert!(decisions.iter().any(|d| d.keys & key::FORWARD != 0));
        // 50 m at 3.3 to 5.25 m/s plus the turn: well under 20 s.
        assert!(decisions.len() < 400, "{}", decisions.len());
        // Keys change at the humans' rate or below (2.4 set changes a second
        // while moving), and the sprint does not flicker.
        let changes = decisions
            .windows(2)
            .filter(|w| w[0].keys != w[1].keys)
            .count();
        let seconds = decisions.len() as f32 * TICK_S;
        assert!(changes as f32 <= 2.4 * seconds, "{changes} in {seconds} s");
        let sprints = decisions
            .windows(2)
            .filter(|w| (w[0].keys ^ w[1].keys) & key::SPRINT != 0)
            .count();
        assert!(sprints <= 4, "{sprints}");
    }

    /// [A416, human-steering part D] An aimed walk (the view held off the course) down a 40 m straight sprints on a W+side key set:
    /// the view 40 degrees off the way, the keys W+A or W+D, SPRINT held after the straight's own rules; 90 degrees off (a side key
    /// alone) it does not: the client's own predicate, no facing wait.
    #[test]
    fn an_aimed_walk_sprints_on_a_forward_key_set_and_not_on_a_side_one() {
        let run = |off: f32| {
            let mut rng = Rng::new(5);
            let mut motor = Motor::new(Feel::default(), &mut rng);
            let mut r = route(&[(0.0, 0.0), (0.0, 40.0)]);
            let way = yaw_of([0.0, 1.0]);
            let mut keys = Vec::new();
            for tick in 0..20 {
                let pose = Pose {
                    feet: Vec3::new(0.0, 0.0, 0.5 + 0.17 * tick as f32),
                    yaw: way + off,
                    pitch: 0.0,
                    speed: 3.4,
                    velocity: [0.0, 3.4],
                    ..Default::default()
                };
                let (decision, walked) = motor.walk_aiming(&mut r, &pose, 5.0, |_| true, (way + off, 0.0));
                assert_eq!(walked, Walked::OnTheWay);
                keys.push(decision.keys);
            }
            keys
        };
        let off40 = run(40f32.to_radians());
        assert!(off40.iter().all(|&k| k & key::FORWARD != 0 && k & (key::LEFT | key::RIGHT) != 0), "{off40:x?}");
        assert!(off40.iter().any(|&k| k & key::SPRINT != 0), "W+side sprints: {off40:x?}");
        let off90 = run(90f32.to_radians());
        assert!(off90.iter().all(|&k| k & key::FORWARD == 0 && k & key::SPRINT == 0), "a side key alone: no sprint {off90:x?}");
    }

    /// [A416] The turn cap rises with the skill: a fast turn (a short turn time) at skill 0 stays under the humans' P95 (5.0 rad/s),
    /// at skill 1 it goes past it and stays under their P99 ([`Feel::max_turn_speed_top`]).
    #[test]
    fn the_turn_cap_rises_with_the_skill_to_the_humans_p99() {
        let fastest = |skill: f32| {
            let mut rng = Rng::new(3);
            let mut motor = Motor::new(Feel::default(), &mut rng);
            motor.skill = skill;
            motor.turn_time = Some(0.02);
            let mut pose = Pose { yaw: 0.0, ..Default::default() };
            let mut most = 0.0f32;
            for _ in 0..30 {
                let (turn, _) = motor.turn_toward(&pose, PI * 0.95, 0.0);
                pose.yaw += turn;
                most = most.max(turn.abs() / TICK_S);
            }
            most
        };
        let feel = Feel::default();
        assert!(fastest(0.0) <= feel.max_turn_speed + 1e-3, "{}", fastest(0.0));
        let top = fastest(1.0);
        assert!(top > feel.max_turn_speed + 1.0 && top <= feel.max_turn_speed_top + 1e-3, "{top}");
    }

    #[test]
    fn standing_it_looks_about_in_eased_turns() {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let mut pose = Pose {
            feet: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            speed: 0.0,
            ..Default::default()
        };
        let mut turned = 0.0_f32;
        for _ in 0..200 {
            let decision = motor.stand(&pose, &mut rng);
            assert_eq!(decision.keys, 0);
            assert!(decision.turn.0.abs() <= Feel::default().max_turn_speed * TICK_S + 1e-4);
            pose.yaw = wrap(pose.yaw + decision.turn.0);
            turned += decision.turn.0.abs();
        }
        assert!(turned > 1.0, "it looked about: {turned}");
    }

    /// The floor's height at `x`: a lip 0.4 m high at x = 5.
    fn lip(x: f32) -> f32 {
        if x >= 5.0 { 0.4 } else { 0.0 }
    }

    /// A body reckoned walking along x at a walk's 3.3 m/s from x = 2 for
    /// `ticks`, on floors as high as `ground` says; every `period` ticks a
    /// world puts the reckoning where `world` (the reckoned x, the tick)
    /// has it. The reckoning does not pass `reach` (the foot of a jump: it
    /// walks the grid and does not jump). Returns the ticks with a jump.
    fn reckoned_to(
        motor: &mut Motor,
        route: &mut Route,
        ground: impl Fn(f32) -> f32,
        mut world: impl FnMut(f32, usize) -> f32,
        (period, reach): (usize, f32),
        ticks: usize,
        aiming: bool,
    ) -> Vec<usize> {
        let step = 3.3 * TICK_S;
        let mut x = 2.0_f32;
        let mut jumps = Vec::new();
        for tick in 0..ticks {
            if tick > 0 && tick % period == 0 {
                x = world(x, tick);
            }
            let pose = Pose {
                feet: Vec3::new(x, ground(x), 0.0),
                yaw: yaw_of([1.0, 0.0]),
                pitch: 0.0,
                speed: 3.3,
                ..Default::default()
            };
            let (decision, walked) = if aiming {
                motor.walk_aiming(route, &pose, 5.0, |_| true, (pose.yaw, 0.0))
            } else {
                motor.walk(route, &pose, 5.0, |_| true)
            };
            assert_eq!(walked, Walked::OnTheWay, "{tick}: {pose:?}");
            if decision.keys & key::JUMP != 0 {
                assert!(motor.jumped().is_some());
                jumps.push(tick);
            }
            x = (x + step).min(reach);
        }
        jumps
    }

    fn reckoned(
        motor: &mut Motor,
        route: &mut Route,
        ground: impl Fn(f32) -> f32,
        world: impl FnMut(f32, usize) -> f32,
        ticks: usize,
        aiming: bool,
    ) -> Vec<usize> {
        reckoned_to(
            motor,
            route,
            ground,
            world,
            (30, f32::INFINITY),
            ticks,
            aiming,
        )
    }

    /// Caught at x = 4.6, before the lip: a world puts the reckoning back
    /// there (plus `replay`: the inputs since the world's tick played again).
    fn caught(replay: f32) -> impl FnMut(f32, usize) -> f32 {
        move |x, _| x.min(4.6 + replay)
    }

    /// A body caught at the foot of a lip the grid walks up (the route's
    /// corners far apart: flat in its heights) hops at the first world
    /// that shows it, walking or aiming, whether the inputs played again
    /// took the reckoning up the lip already or not; once.
    #[test]
    fn a_body_caught_at_a_lip_hops_once() {
        let mut rng = Rng::new(11);
        for aiming in [false, true] {
            for replay in [0.0, 0.8] {
                let mut motor = Motor::new(Feel::default(), &mut rng);
                let mut route = route(&[(0.0, 0.0), (30.0, 0.0)]);
                let jumps = reckoned(&mut motor, &mut route, lip, caught(replay), 100, aiming);
                assert_eq!(jumps, [30], "aiming {aiming}, replay {replay}");
            }
        }
    }

    /// Caught for 12 s: a hop at most every [`Feel::hop_every_s`].
    #[test]
    fn the_hop_cools_down() {
        let mut rng = Rng::new(12);
        let feel = Feel::default();
        let mut motor = Motor::new(feel.clone(), &mut rng);
        let mut route = route(&[(0.0, 0.0), (30.0, 0.0)]);
        let jumps = reckoned(&mut motor, &mut route, lip, caught(0.0), 240, false);
        // A world every 1.5 s: the first after the cool-down hops.
        assert_eq!(jumps, [30, 120, 210]);
        let every = (feel.hop_every_s.get() / TICK_S) as usize;
        assert!(jumps.windows(2).all(|w| w[1] - w[0] >= every), "{jumps:?}");
    }

    /// On flat ground no hop: walking (the movement model, round a corner,
    /// sprinting), caught (by another body, a wall: a jump does not help),
    /// or a little slower than reckoned up a ramp.
    #[test]
    fn flat_walking_never_hops() {
        let mut r = route(&[(0.0, 0.0), (0.0, 30.0), (20.0, 30.0)]);
        let (decisions, _) = walk(&mut r, Vec3::ZERO, PI * 0.9, 600);
        assert!(decisions.iter().all(|d| d.keys & key::JUMP == 0));
        let mut rng = Rng::new(13);
        for aiming in [false, true] {
            let straight = || route(&[(0.0, 0.0), (30.0, 0.0)]);
            let mut motor = Motor::new(Feel::default(), &mut rng);
            let jumps = reckoned(
                &mut motor,
                &mut straight(),
                |_| 0.0,
                caught(0.0),
                240,
                aiming,
            );
            assert!(
                jumps.is_empty(),
                "caught on flat ground, aiming {aiming}: {jumps:?}"
            );
            // Up a 10° ramp at 85 % of the reckoned speed, a world every
            // 3 s: 1.3 m behind at each, 15 % of the way meant.
            let mut motor = Motor::new(Feel::default(), &mut rng);
            let slower = |_, tick: usize| 2.0 + 0.85 * 3.3 * TICK_S * tick as f32;
            // The route up the ramp (a route of flat floor under it is off it).
            let mut ramp = straight().points().to_vec();
            for point in ramp.iter_mut() {
                point.at.y = point.at.x * 0.18;
            }
            let mut ramp = Route::new(ramp);
            let jumps = reckoned_to(
                &mut motor,
                &mut ramp,
                |x| x * 0.18,
                slower,
                (60, f32::INFINITY),
                150,
                aiming,
            );
            assert!(
                jumps.is_empty(),
                "slower up a ramp, aiming {aiming}: {jumps:?}"
            );
        }
    }

    /// No hop crouched under a low floor, nor near a jump of the route
    /// (its own jumps only, as without the hop), nor within
    /// [`Feel::hop_after_jump_s`] of one.
    #[test]
    fn no_hop_under_a_low_floor_or_by_a_planned_jump() {
        let mut rng = Rng::new(14);
        let point = |x: f32, jump: bool, low| Waypoint {
            at: Vec3::new(x, 0.0, 0.0),
            node: 0,
            jump: jump.then_some(Leap::Ledge),
            low,
        };
        for aiming in [false, true] {
            // The lip under a low floor (x 4-8).
            let mut motor = Motor::new(walk_ledges(), &mut rng);
            let mut route = Route::new(vec![
                point(0.0, false, false),
                point(4.0, false, false),
                point(8.0, false, true),
                point(30.0, false, false),
            ]);
            let jumps = reckoned(&mut motor, &mut route, lip, caught(0.0), 240, aiming);
            assert!(jumps.is_empty(), "low, aiming {aiming}: {jumps:?}");
            // Caught at the lip 1.2 m short of the route's own jump (at x
            // 5.8 to 6.2, up 0.9 m from the lip), which the reckoning walks
            // to: the jumps the route makes, and no more (whatever the time
            // since its last). 3 s: two tries, not given up yet.
            let high = |x: f32, y: f32, jump| Waypoint {
                at: Vec3::new(x, y, 0.0),
                ..point(x, jump, false)
            };
            let ledge = || {
                Route::new(vec![
                    point(0.0, false, false),
                    high(5.8, 0.4, false),
                    high(6.2, 1.3, true),
                    high(30.0, 1.3, false),
                ])
            };
            let feel = Feel {
                hop_after_jump_s: 0.0,
                ..walk_ledges()
            };
            let mut motor = Motor::new(feel, &mut rng);
            let jumps = reckoned_to(
                &mut motor,
                &mut ledge(),
                lip,
                caught(0.0),
                (30, 5.8),
                60,
                aiming,
            );
            let no_hop = Feel {
                hop_behind_m: f32::INFINITY,
                ..walk_ledges()
            };
            let mut motor = Motor::new(no_hop, &mut rng);
            let planned = reckoned_to(
                &mut motor,
                &mut ledge(),
                lip,
                caught(0.0),
                (30, 5.8),
                60,
                aiming,
            );
            assert!(!planned.is_empty());
            assert_eq!(jumps, planned, "by a planned jump, aiming {aiming}");
            // A jump of the route at x 2.6 to 3 (made at once), then caught
            // at the lip 1.5 s later: not then, at the next world. (Pressed at
            // rest 2.6 m short: the walk-reach gate would hold it for the walk.)
            let mut motor = Motor::new(Feel { walk_jump_reach: false, ..walk_ledges() }, &mut rng);
            let mut route = Route::new(vec![
                point(0.0, false, false),
                point(2.6, false, false),
                point(3.0, true, false),
                point(30.0, false, false),
            ]);
            let jumps = reckoned(&mut motor, &mut route, lip, caught(0.0), 100, aiming);
            assert_eq!(jumps, [0, 60], "after a planned jump, aiming {aiming}");
        }
    }

    /// [fix-lip] A body caught at the lip (x 5, 0.4 m) with a drop of the route ahead: no hop where the route's heights are flat
    /// to the drop's take-off (S222: a hop on the drop's top flew the body past its landing), and a hop where the route climbs the
    /// lip to a take-off on its top ([`Motor::climbs_before`]: the combined bench's map 5 lip, held at its foot).
    #[test]
    fn a_hop_is_kept_off_a_drop_unless_the_route_climbs_to_its_take_off() {
        let mut rng = Rng::new(15);
        let point = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
        for aiming in [false, true] {
            // Flat to the take-off at x 5.6 (the route's progress there when the world puts the body back at 4.6), down 2 m by x 6.
            let mut flat = Route::new(vec![point(0.0, 0.0), point(5.6, 0.0), point(6.0, -2.0), point(30.0, -2.0)]);
            let mut motor = Motor::new(Feel::default(), &mut rng);
            let jumps = reckoned(&mut motor, &mut flat, lip, caught(0.0), 100, aiming);
            assert!(jumps.is_empty(), "flat to the drop, aiming {aiming}: {jumps:?}");
            // Up the lip (0.4 m by x 5) to the take-off on its top at x 5.6, down 2.4 m by x 6.
            let mut up = Route::new(vec![
                point(0.0, 0.0),
                point(4.8, 0.0),
                point(5.0, 0.4),
                point(5.6, 0.4),
                point(6.0, -2.0),
                point(30.0, -2.0),
            ]);
            let before = hop_off_drops::climbed_count();
            let mut motor = Motor::new(Feel::default(), &mut rng);
            let jumps = reckoned(&mut motor, &mut up, lip, caught(0.0), 100, aiming);
            assert_eq!(jumps, [30], "up the lip to the drop, aiming {aiming}");
            assert!(hop_off_drops::climbed_count() > before, "its line's tally");
        }
    }

    /// [press forecast] A stub of the body model ([`PressFlyer`]): a body walking with the client's blend at the walk cap (k / 6 of
    /// it on its k-th step of forward, down by a sixth a step when let go), along its yaw after the tick's turn; a press from a
    /// body lands when `lands` says so. One chain or flight a poll while `free` (the match's token), and none on the polls `busy`
    /// names; the chains and flights counted.
    struct Stub<F: Fn(&Estimate) -> bool> {
        body: Estimate,
        lands: F,
        free: bool,
        busy: fn(u32) -> bool,
        poll: u32,
        chains: u32,
        flights: u32,
        learned: super::super::body::PressLearned,
        /// [S108] How far the body slides along x a step at rest with no key (a floor the client's walker creeps it down).
        creep: f32,
        /// [sprint pass] Whether the walk's sprint key is played (to the sprint's speed); else it is dropped, as before.
        sprints: bool,
        /// [sprint pass] The client's sprint refusal on the walk's pose ([`Pose::sprint_block`]).
        block: Option<SprintBlock>,
        /// [take-off rest] Whether the back key is played (the blend's sixth a step backwards along the yaw); else it is dropped.
        back: bool,
    }

    fn stub_step(at: &Estimate, keys: u32, turn: f32) -> Estimate {
        let yaw = wrap(at.yaw + turn);
        let cap = mapdata::controller::jump::WALK_CAP_MS;
        let sprint = mapdata::controller::jump::SPRINT_MS;
        let speed = at.velocity[0].hypot(at.velocity[1]);
        let speed = match keys & (key::FORWARD | key::SPRINT) {
            k if k == key::FORWARD | key::SPRINT => (speed + sprint / 6.0).min(sprint),
            key::FORWARD if speed > cap => (speed - cap / 6.0).max(cap),
            key::FORWARD => (speed + cap / 6.0).min(cap),
            _ => (speed - cap / 6.0).max(0.0),
        };
        let [fx, fz] = super::super::kin::forward(yaw);
        let velocity = [fx * speed, fz * speed];
        Estimate {
            time: at.time + 50,
            feet: at.feet + Vec3::new(velocity[0] * TICK_S, 0.0, velocity[1] * TICK_S),
            velocity,
            yaw,
            keys,
            ..*at
        }
    }

    impl<F: Fn(&Estimate) -> bool> Stub<F> {
        fn new(x: f32, speed: f32, lands: F) -> Self {
            let yaw = yaw_of([1.0, 0.0]);
            let [fx, fz] = super::super::kin::forward(yaw);
            let body = Estimate { velocity: [fx * speed, fz * speed], keys: if speed > 0.0 { key::FORWARD } else { 0 }, ..Estimate::at_rest(Vec3::new(x, 0.0, 0.0), yaw) };
            Self { body, lands, free: true, busy: |_| false, poll: 0, chains: 0, flights: 0, learned: Default::default(), creep: 0.0, sprints: false, block: None, back: false }
        }

        /// [`stub_step`] and the creep of a body at rest with no key.
        fn step(&self, at: &Estimate, keys: u32, turn: f32) -> Estimate {
            let mut next = if self.back { stub_back_step(at, keys, turn) } else { stub_step(at, keys, turn) };
            if keys & key::FORWARD == 0 && next.velocity == [0.0, 0.0] {
                next.feet.x += self.creep;
            }
            next
        }

        fn take(&mut self) -> bool {
            std::mem::take(&mut self.free)
        }
    }

    impl<F: Fn(&Estimate) -> bool> PressFlyer for Stub<F> {
        fn ready(&self) -> bool {
            true
        }

        fn body(&self) -> Option<Estimate> {
            Some(self.body)
        }

        fn chain(&mut self, from: &Estimate, keys: u32, ticks: u32) -> Option<Vec<Estimate>> {
            if !self.take() {
                return None;
            }
            self.chains += 1;
            let mut out = vec![*from];
            for _ in 0..ticks {
                let next = self.step(out.last().unwrap(), keys, 0.0);
                out.push(next);
            }
            Some(out)
        }

        fn learned(&self, take_off: Vec3, landing: Vec3, cap: f32) -> LinkLearned {
            self.learned.get(take_off, landing, cap)
        }

        fn learn(&mut self, take_off: Vec3, landing: Vec3, cap: f32, learn: &mut dyn FnMut(&mut LinkLearned)) {
            self.learned.learn(take_off, landing, cap, learn);
        }

        fn tap(&mut self, from: &Estimate, keys: u32, held: u32) -> Option<Estimate> {
            if !self.take() {
                return None;
            }
            self.chains += 1;
            let mut at = *from;
            for _ in 0..held {
                at = self.step(&at, keys, 0.0);
            }
            for _ in 0..super::super::body::TAP_STOP_TICKS {
                if at.velocity[0].hypot(at.velocity[1]) < super::super::press_plan::SAME_VELOCITY_MS {
                    break;
                }
                at = self.step(&at, 0, 0.0);
            }
            Some(at)
        }

        fn fly(&mut self, from: &Estimate, _plan: &super::super::body::PressPlan) -> Option<PressOutcome> {
            if !self.take() {
                return None;
            }
            self.flights += 1;
            Some(if (self.lands)(from) {
                PressOutcome::Lands { rest: Vec3::new(3.5, -1.7, 0.0) }
            } else {
                PressOutcome::Short { rest: Vec3::new(1.0, -1.7, 0.0) }
            })
        }
    }

    /// [press forecast] A gap link 0.6 m lead, no stored window (the zone 0.4-1.6 m before the take-off, the lock from 2.65 m).
    fn cast_route() -> Route {
        gap_route(Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Cap, share: mapdata::Share::UNFLOWN, aim: PressAim::STRAIGHT, way: None }))
    }

    fn cast_motor(on: bool) -> Motor {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sway: 0.0, press_forecast: on, ..Feel::default() }, &mut rng);
        motor.walking = true;
        motor
    }

    /// [press forecast] Walks the motor on `route` with the stub's body for at most `ticks` ticks: the press's body (feet, speed),
    /// if any, and the walk's ends. `push` moves the body on the tick it names.
    /// [take-off rest] [`stub_step`] with the speed signed along the yaw: forward and back blend toward the walk cap either way by a
    /// sixth of it a step; with no key the speed falls to rest over six steps from the speed it was let go at (the client's blend,
    /// [`let_go_travel_m`]'s), a sixth of that a step (kept in the stub body's `kick`, which nothing else reads here).
    fn stub_back_step(at: &Estimate, keys: u32, turn: f32) -> Estimate {
        let yaw = wrap(at.yaw + turn);
        let cap = mapdata::controller::jump::WALK_CAP_MS;
        let [fx, fz] = super::super::kin::forward(yaw);
        let along = at.velocity[0] * fx + at.velocity[1] * fz;
        let (along, fall) = match keys & (key::FORWARD | key::BACK) {
            key::FORWARD => ((along + cap / 6.0).min(cap), 0.0),
            key::BACK => ((along - cap / 6.0).max(-cap), 0.0),
            _ => {
                let fall = if at.kick > 0.0 { at.kick } else { along.abs() / 6.0 };
                let next = along - along.signum() * fall.min(along.abs());
                (next, if next.abs() < 1e-6 { 0.0 } else { fall })
            }
        };
        let velocity = [fx * along, fz * along];
        Estimate { time: at.time + 50, feet: at.feet + Vec3::new(velocity[0] * TICK_S, 0.0, velocity[1] * TICK_S), velocity, yaw, keys, kick: fall, ..*at }
    }

    fn cast_walk<F: Fn(&Estimate) -> bool>(motor: &mut Motor, route: &mut Route, stub: &mut Stub<F>, ticks: u32, push: Option<(u32, Vec3)>) -> (Option<(Vec3, f32)>, Vec<Walked>) {
        let mut ends = Vec::new();
        for tick in 0..ticks {
            stub.poll = tick;
            stub.free = !(stub.busy)(tick);
            if let Some((at, by)) = push
                && at == tick
            {
                stub.body.feet = stub.body.feet + by;
            }
            let b = stub.body;
            let speed = b.velocity[0].hypot(b.velocity[1]);
            let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, sprint_block: stub.block, ..Default::default() };
            let (decision, walked) = motor.walk_with(route, &pose, 5.0, |_| true, None, Some(stub));
            if walked != Walked::OnTheWay {
                ends.push(walked);
            }
            if decision.keys & key::JUMP != 0 {
                return (Some((b.feet, speed)), ends);
            }
            let played = if stub.sprints { key::FORWARD | key::SPRINT } else { key::FORWARD } | if stub.back { key::BACK } else { 0 };
            // The drive's lining rule after the motor (`drive_tick_inner`): the body plays what it lets through.
            stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & played, decision.turn.0);
        }
        (None, ends)
    }

    /// [press forecast] A body walking in at the cap is pressed on the middle tick of the forecast's run of landing ticks (x -1.25 to
    /// -0.725: ticks at -1.25, -1.075, -0.9, -0.725 from x -4.4; the middle, the earlier of two, -1.075), at the cap, one chain or
    /// flight a poll.
    #[test]
    fn a_forecast_press_is_made_on_the_middle_of_the_landing_ticks() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.71, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 60, None);
        let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
        assert!((-1.3..=-0.7).contains(&feet.x) && (speed - 3.71).abs() < 1e-3, "pressed at {feet:?} {speed}");
        assert!(stub.chains >= 1 && stub.flights >= 3, "{} {}", stub.chains, stub.flights);
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        assert!(line.contains("press forecast: try 1 pressed at plan tick") && line.contains("LLL"), "{line}");
    }

    /// [press forecast] After a press, one walk tick with the reckoned body at (`x`, `y`) on `footing`, the reckoning's time `known_at`
    /// and the newest world's `seen_at`: the keys sent.
    fn after_press(motor: &mut Motor, route: &mut Route, stub: &mut Stub<impl Fn(&Estimate) -> bool>, at: (f32, f32, Footing), known_at: u32, seen_at: u32) -> u32 {
        let (x, y, footing) = at;
        let pose = Pose { feet: Vec3::new(x, y, 0.0), yaw: yaw_of([1.0, 0.0]), footing, known_at, seen_at, ..Default::default() };
        motor.walk_with(route, &pose, 5.0, |_| true, None, Some(stub)).0.keys
    }

    /// [press forecast] A press whose reckoned body comes down off the landing (in the gap, at 5,150 ms) is held, no move key and
    /// no jump, and the lip guard, the landing brake and the stuck watches leave it, while the newest world is older than that; a
    /// world of that time showing the body up ends the hold, and the press is judged up with the hold in its line (the suite's
    /// S235/2: the press landed at the forecast's rest, the reckoning had it fall, and the walk on it took the body back off).
    #[test]
    fn a_press_the_reckoning_has_down_off_the_landing_is_held_for_a_world() {
        const MOVE_OR_JUMP: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT | key::JUMP;
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 60, None);
        assert!(pressed.is_some(), "no press: {ends:?}");
        for k in 0..3 {
            after_press(&mut motor, &mut route, &mut stub, (0.5 + k as f32 * 0.5, 0.3, Footing::Air), 5_000 + k * 50, 4_000);
            assert!(motor.press_flight() && !motor.press_hold(), "in the air, tick {k}");
        }
        for k in 0..30 {
            let keys = after_press(&mut motor, &mut route, &mut stub, (1.0, -3.0, Footing::Ground), 5_150 + k * 50, 4_000 + k * 30);
            assert!(motor.press_hold() && motor.letting_go(), "down, no world since, tick {k}");
            assert_eq!(keys & MOVE_OR_JUMP, 0, "held, tick {k}");
        }
        after_press(&mut motor, &mut route, &mut stub, (3.2, -1.7, Footing::Ground), 6_700, 5_150);
        assert!(!motor.press_hold());
        let line = motor.take_cast_line().unwrap_or_default();
        assert!(line.contains("landed up") && line.contains("held 1.50 s, the world of 5150 ms"), "{line}");
        assert_eq!(motor.take_held_up(), Some(Vec3::new(3.2, -1.7, 0.0)), "the driver plans again from the body");
        assert_eq!(motor.take_held_up(), None, "once");
    }

    /// [press forecast] A world at or after the reckoned landing that shows the body down too ends the hold: the walk goes on as
    /// before (the press is judged not up at its time).
    #[test]
    fn a_world_that_shows_the_press_down_ends_its_hold() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 60, None);
        assert!(pressed.is_some(), "no press: {ends:?}");
        for k in 0..3 {
            after_press(&mut motor, &mut route, &mut stub, (0.5 + k as f32 * 0.5, 0.3, Footing::Air), 5_000 + k * 50, 4_000);
        }
        after_press(&mut motor, &mut route, &mut stub, (1.0, -3.0, Footing::Ground), 5_150, 4_000);
        assert!(motor.press_hold());
        after_press(&mut motor, &mut route, &mut stub, (1.0, -3.0, Footing::Ground), 5_200, 5_200);
        assert!(!motor.press_hold() && !motor.letting_go());
        assert_eq!(motor.take_held_up(), None, "not up: the route goes on");
    }

    /// [press forecast] With the poll's forecast taken by another bot on every other poll, the flights come late: a candidate
    /// passed unflown is a miss, so the press is never made off the landing ticks (here none is made on the walk-in; the tries
    /// end in a press from rest in them or the link failing).
    #[test]
    fn late_flights_never_press_off_the_landing_ticks() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
        stub.busy = |tick| tick % 2 == 1;
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 600, None);
        match pressed {
            Some((feet, _)) => assert!((-1.3..=-0.7).contains(&feet.x), "pressed at {feet:?}"),
            None => assert!(matches!(ends.first(), Some(Walked::JumpFailed(_))), "{ends:?}"),
        }
    }

    /// [press forecast] No tick of the walk-in lands (only a press at under 0.6 m/s does): the body stops (no key), at rest asks its
    /// steps, and presses from the rest (step 0: it and step 1 land).
    #[test]
    fn a_forecast_with_no_landing_tick_stops_and_presses_from_its_rest() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
        let mut stub = Stub::new(-4.4, 3.71, slow);
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
        let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
        assert!((speed - 3.71 / 6.0).abs() < 1e-3 && (-2.0..=-0.4).contains(&feet.x), "pressed at {feet:?} {speed}");
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        assert!(line.contains("press forecast: try 1 pressed from rest at plan tick 1") && line.contains("walk-in: no run of 3 landing ticks"), "{line}");
    }

    /// [press forecast, S108] The same rest on a floor that creeps the body 0.0037 m a step with no key (the client's walker on the
    /// level_05 gap, the exe and the stand-in alike): the rest ask's body moves off every tick, so the rest is asked from the end
    /// of a hold of no key, chained, and pressed from there; the press is the forecast's, from that very body.
    #[test]
    fn a_creeping_rest_is_asked_from_the_end_of_its_hold() {
        let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
        let run = |creep: f32| {
            let mut motor = cast_motor(true);
            let mut route = cast_route();
            let mut stub = Stub::new(-4.4, 3.71, slow);
            stub.creep = creep;
            let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
            let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
            (pressed, ends, line)
        };
        let (still, _, line) = run(0.0);
        assert!(still.is_some() && !line.contains("creeps"), "{line}");
        let (pressed, ends, line) = run(-0.0037);
        let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
        assert!((speed - 3.71 / 6.0).abs() < 1e-3 && (-2.0..=-0.4).contains(&feet.x), "pressed at {feet:?} {speed}");
        assert!(line.contains("pressed from rest at plan tick 1") && line.contains("with no key: asked from the end of a hold"), "{line}");
        assert!(line.contains("rest at the hold's end"), "{line}");
    }

    /// [take-off rest] [`cast_walk`] with the motor's nav lines of every tick (each try's line) kept.
    fn cast_walk_lines<F: Fn(&Estimate) -> bool>(motor: &mut Motor, route: &mut Route, stub: &mut Stub<F>, ticks: u32) -> (Option<(Vec3, f32)>, Vec<Walked>, Vec<String>) {
        let (mut ends, mut lines) = (Vec::new(), Vec::new());
        for tick in 0..ticks {
            stub.poll = tick;
            stub.free = !(stub.busy)(tick);
            let b = stub.body;
            let speed = b.velocity[0].hypot(b.velocity[1]);
            let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, sprint_block: stub.block, ..Default::default() };
            let (decision, walked) = motor.walk_with(route, &pose, 5.0, |_| true, None, Some(stub));
            lines.extend(motor.take_cast_line());
            if walked != Walked::OnTheWay {
                ends.push(walked);
            }
            if decision.keys & key::JUMP != 0 {
                return (Some((b.feet, speed)), ends, lines);
            }
            let played = key::FORWARD | if stub.back { key::BACK } else { 0 };
            stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & played, decision.turn.0);
        }
        (None, ends, lines)
    }

    /// [take-off rest] Only a press from a stand or a step's walk-up 0-0.2 m before the take-off lands (the rev-75 climbs, the exe's
    /// standing window): a body there slower than 0.7 m/s.
    fn on_the_take_off(at: &Estimate) -> bool {
        at.velocity[0].hypot(at.velocity[1]) < 0.7 && (-0.2..=0.0).contains(&at.feet.x)
    }

    /// [take-off rest] A gap link whose stored press is a standing one 0.1 m before its take-off (`Slow(0)`, as the builder stores
    /// a plain ledge's).
    fn stand_route() -> Route {
        gap_route(Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.1), walk: WalkPress::Slow(0), share: mapdata::Share::UNFLOWN, aim: PressAim::STRAIGHT, way: None }))
    }

    /// [take-off rest] A link whose stored press is a standing one ([`stand_route`]) and whose presses land only from a stand on
    /// its take-off: no walk-in lands, the first rest (where the stop left the body) finds none, and the try is not spent: the body
    /// taps forward onto the stored press's rest, asks there for that press alone and presses it (steps 0 and 1 land, step 2 not:
    /// no run of three). Before, the first rest's ask spent the try, each try alike, and the link failed.
    #[test]
    fn a_first_rest_with_no_press_is_tapped_onto_the_take_off_and_pressed_from_a_stand() {
        let mut motor = cast_motor(true);
        let mut route = stand_route();
        let mut stub = Stub::new(-4.4, 3.5, on_the_take_off);
        stub.back = true;
        let (to_take_off, pressed_on) = (takeoff_rests::get(takeoff_rests::Slot::ToTakeOff), takeoff_rests::get(takeoff_rests::Slot::PressedOn));
        let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 300);
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {:?} {line} {lines:#?}", ends.first()));
        assert!((-0.2..=0.0).contains(&feet.x) && speed < 1e-3, "pressed at {feet:?} {speed}: {line}");
        assert!(line.contains("try 1 pressed from rest at plan tick 0"), "{line}");
        assert!(line.contains("take-off rest: no press where it came to rest") && line.contains("take-off rest: tap 1 of 4 forward"), "{line}");
        assert!(takeoff_rests::get(takeoff_rests::Slot::ToTakeOff) > to_take_off && takeoff_rests::get(takeoff_rests::Slot::PressedOn) > pressed_on);
    }

    /// [take-off rest] A first rest 0.12 m past the take-off (the rev-75 rests 0.07-0.13 m past Vector Laboratory's 1.12 m climb
    /// flew `SSSSSS`) taps back onto the take-off rest and presses from a stand.
    #[test]
    fn a_first_rest_past_the_take_off_is_tapped_back_onto_it() {
        let mut motor = cast_motor(true);
        let mut route = stand_route();
        let mut stub = Stub::new(0.12, 0.0, on_the_take_off);
        stub.back = true;
        let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 300);
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {:?} {line} {lines:#?}", ends.first()));
        assert!((-0.2..=0.0).contains(&feet.x) && speed < 1e-3, "pressed at {feet:?} {speed}: {line}");
        assert!(line.contains("take-off rest: tap 1 of 4 back"), "{line}");
    }

    /// [take-off rest] A link flown at the walk cap ([`cast_route`]) has no stored press from rest: a first rest that finds no
    /// press spends the try there, as before, with no tap onto the take-off (the 96-match bench of 2026-11-29: such re-asks pressed
    /// where the forecast had refused).
    #[test]
    fn a_link_flown_at_the_cap_is_not_tapped_onto_its_take_off() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.5, on_the_take_off);
        stub.back = true;
        let (pressed, _, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 300);
        let all = lines.join("\n");
        assert!(all.contains("spent: no press from rest"), "{all}");
        assert!(!all.contains("take-off rest: no press where it came to rest") && !all.contains("take-off rest: tap"), "{all}");
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        assert!(pressed.is_none_or(|_| !line.contains("from rest at plan tick 0")), "no standing press: {line}");
    }

    /// [take-off rest] A first rest that presses is pressed there, as before: no tap (the creeping and slow-press tests above are
    /// the same rests; here the count of taps does not move).
    #[test]
    fn a_first_rest_that_presses_is_not_moved() {
        let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.71, slow);
        let (pressed, ends, lines) = cast_walk_lines(&mut motor, &mut route, &mut stub, 80);
        assert!(pressed.is_some(), "{ends:?} {lines:#?}");
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        assert!(line.contains("try 1 pressed from rest at plan tick 1") && !line.contains("take-off rest"), "{line}");
    }

    /// [sprint pass] A gap link up 1.1 m (over the standing jump's top) with a walking press stored, its landing 1 m on.
    fn rising_cast_route() -> Route {
        let leap = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.6), walk: WalkPress::Cap, share: mapdata::Share::UNFLOWN, aim: PressAim::STRAIGHT, way: None });
        let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
        Route::new(vec![p(-10.0, 0.0, None), p(0.0, 0.0, None), p(1.0, 1.1, Some(leap)), p(4.0, 1.1, None)])
    }

    /// [sprint pass] Up a link over the standing jump's top the walk-in sprints onto the line, its plan is chained and flown with
    /// forward and the sprint, and the press is made sprinting on the middle of the landing ticks (here only a press at over 4 m/s
    /// lands, x -2 to -1). The same link with the sprint refused (the bar) walks in at the cap, as before.
    #[test]
    fn a_rise_over_the_standing_jump_is_walked_in_and_pressed_at_a_sprint() {
        let fast = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) > 4.0 && (-2.0..=-1.0).contains(&at.feet.x);
        let mut motor = cast_motor(true);
        let mut route = rising_cast_route();
        let mut stub = Stub::new(-6.0, 3.5, fast);
        stub.sprints = true;
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
        let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
        assert!((-2.0..=-1.0).contains(&feet.x) && speed > 4.0, "pressed at {feet:?} {speed}");
        assert_eq!(stub.body.keys & (key::FORWARD | key::SPRINT), key::FORWARD | key::SPRINT, "sprinting into the press");
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        assert!(line.contains("press forecast: try 1 pressed sprinting at plan tick"), "{line}");
        // The sprint refused (the bar): no sprint pass, the walk-in at the cap (no press: only a sprint lands here).
        let mut motor = cast_motor(true);
        let mut route = rising_cast_route();
        let mut stub = Stub::new(-6.0, 3.5, fast);
        stub.sprints = true;
        stub.block = Some(SprintBlock::Tired);
        let (pressed, _) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
        assert_eq!(pressed, None, "a walk-in at the cap");
    }

    /// [sprint pass] A sprint walk-in with no landing tick (only a slow press lands): the body stops and presses from its rest as
    /// before, and the link is learned for the sprint alone (the next try walks in at the cap).
    #[test]
    fn a_sprint_walk_in_with_no_run_falls_back_to_the_rest_and_is_learned() {
        let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
        let mut motor = cast_motor(true);
        let mut route = rising_cast_route();
        let mut stub = Stub::new(-6.0, 3.71, slow);
        stub.sprints = true;
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 120, None);
        let (feet, speed) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
        assert!((speed - 3.71 / 6.0).abs() < 1e-3 && (-2.0..=-0.4).contains(&feet.x), "pressed at {feet:?} {speed}");
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        assert!(line.contains("pressed from rest") && line.contains("sprint walk-in: no run of 3 landing ticks"), "{line}");
        let learned = stub.learned.get(Vec3::ZERO, Vec3::new(1.0, 1.1, 0.0), Pose::default().walk_cap.ms());
        assert_eq!((learned.sprint_in, learned.walk_in), (WalkIn::NoRun, WalkIn::Unknown));
    }

    /// [press forecast] A walk-in that found no run (every candidate flown) is learned for the match: the next bot at the link (a
    /// fresh motor, the same match's store) skips the walk-in, stops and presses from its rest, with fewer flights.
    #[test]
    fn a_walk_in_with_no_run_is_skipped_on_the_next_crossing() {
        let slow = |at: &Estimate| at.velocity[0].hypot(at.velocity[1]) < 1.3 && (-2.0..=-0.4).contains(&at.feet.x);
        let mut stub = Stub::new(-4.4, 3.71, slow);
        let mut route = cast_route();
        let (pressed, ends) = cast_walk(&mut cast_motor(true), &mut route, &mut stub, 80, None);
        assert!(pressed.is_some(), "{ends:?}");
        let (take_off, landing) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(3.0, -1.7, 0.0));
        assert_eq!(stub.learned.get(take_off, landing, 3.71).walk_in, WalkIn::NoRun);
        let first = stub.flights + stub.chains;
        let learned = std::mem::take(&mut stub.learned);
        let mut stub = Stub::new(-4.4, 3.71, slow);
        stub.learned = learned;
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 80, None);
        assert!(pressed.is_some(), "{ends:?}");
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        assert!(line.contains("walk-in skipped (no run here this match)") && !line.contains("walk-in: no run"), "{line}");
        assert!(stub.flights + stub.chains < first, "{} against {first}", stub.flights + stub.chains);
    }

    /// [press forecast] No press from anywhere lands: each try is spent (backed off to the run-up, walked in again) and after
    /// [`JUMP_TRIES`] the link fails, no press made.
    #[test]
    fn a_forecast_that_never_lands_spends_its_tries_and_the_link_fails() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.5, |_: &Estimate| false);
        let spent = press_casts::get(press_casts::Slot::SpentNoPress) + press_casts::get(press_casts::Slot::SpentRestAgain) + press_casts::get(press_casts::Slot::SpentDeadline);
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 600, None);
        assert_eq!(pressed, None);
        assert!(matches!(ends.first(), Some(Walked::JumpFailed(_))), "{ends:?}");
        let now = press_casts::get(press_casts::Slot::SpentNoPress) + press_casts::get(press_casts::Slot::SpentRestAgain) + press_casts::get(press_casts::Slot::SpentDeadline);
        assert!(now - spent >= u64::from(JUMP_TRIES), "{}", now - spent);
    }

    /// [press forecast] A body pushed off the chain's place (2 cm sideways after the lock, inside [`LOCK_SIDE_M`]) is planned again from where it is, and
    /// still pressed in the landing ticks.
    #[test]
    fn a_pushed_body_is_planned_again() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.71, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
        let moved = press_casts::get(press_casts::Slot::Moved);
        let (pressed, ends) = cast_walk(&mut motor, &mut route, &mut stub, 60, Some((10, Vec3::new(0.0, 0.0, 0.02))));
        let (feet, _) = pressed.unwrap_or_else(|| panic!("no press: {ends:?}"));
        assert!((-1.3..=-0.7).contains(&feet.x), "pressed at {feet:?}");
        assert!(press_casts::get(press_casts::Slot::Moved) > moved, "planned again");
        assert!(stub.chains >= 2, "{}", stub.chains);
    }

    /// [try deadline] batt-m3's spawn exit: a body that teammates push back out of the lock (here 2.65 m before the take-off,
    /// held back to 3.4 m whenever it gets to 2.0 m, for 5 s) spends no try by the deadline: the deadline runs from its last
    /// arrival at the lock, and each push starts it again (the try's line says so). Let go, it is pressed in the landing
    /// ticks on its first try.
    #[test]
    fn a_body_pushed_back_out_of_the_lock_spends_no_try_by_the_deadline() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
        let mut pushes = 0;
        let mut pressed = None;
        for tick in 0..200 {
            stub.poll = tick;
            stub.free = true;
            if tick < 100 && stub.body.feet.x > -2.0 {
                stub.body.feet.x = -3.4;
                pushes += 1;
            }
            let b = stub.body;
            let speed = b.velocity[0].hypot(b.velocity[1]);
            let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, ..Default::default() };
            let (decision, walked) = motor.walk_with(&mut route, &pose, 5.0, |_| true, None, Some(&mut stub));
            assert!(!matches!(walked, Walked::JumpFailed(_)), "tick {tick}: the link failed");
            if decision.keys & key::JUMP != 0 {
                pressed = Some((tick, b.feet));
                break;
            }
            stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & key::FORWARD, decision.turn.0);
        }
        assert!(pushes >= 5, "{pushes} pushes");
        let (tick, feet) = pressed.expect("no press after the pushes");
        assert!(tick >= 100 && (-1.3..=-0.7).contains(&feet.x), "pressed at tick {tick} at {feet:?}");
        // Try 1: no try was spent while the body was held back; the pushes' restarts are in its line.
        let line = motor.cast_watch.as_ref().map(|watch| watch.text.clone()).unwrap_or_default();
        assert!(line.contains("try 1 pressed") && line.contains("deadline restarted: off the lock"), "{line}");
    }

    /// [press forecast] With the switch off no forecast is asked: the press is the motor's own as before.
    #[test]
    fn with_the_switch_off_no_forecast_is_asked() {
        let mut motor = cast_motor(false);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.5, |_: &Estimate| true);
        let _ = cast_walk(&mut motor, &mut route, &mut stub, 60, None);
        assert_eq!((stub.chains, stub.flights), (0, 0));
        assert_eq!(motor.take_cast_line(), None);
    }

    #[test]
    fn motor_new_life_resets_transient_state_and_preserves_link_tries() {
        let mut rng = Rng::new(7);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        let take_off = Vec3::new(1.0, 0.0, 2.0);
        let landing = Vec3::new(3.0, 1.0, 2.0);
        motor.link_tries.set(take_off, landing, 2);
        motor.stay = Stay::Settling { since: 10 };
        motor.walk_off = super::super::walk_off::WalkOff::LetGo {
            link: super::super::path::WalkOffRelease {
                take_off,
                landing,
                let_go: super::super::path::LetGo::Standing,
                crouched: false,
                line: super::super::path::DropLine::ToLanding,
            },
            since: 10,
            from: take_off,
            along: 0.2,
            step: 0.1,
        };
        motor.key_hold = Some(KeyHold { sector: 1, at: 10, held: 3 });
        motor.last_s = Some(4.5);
        motor.tired = true;
        motor.trail.push_back((10, take_off));
        motor.watch_now = WatchNow::Hold;

        assert!(motor.new_life(), "should report active stay/walk_off cleared");
        assert_eq!(motor.stay, Stay::Idle);
        assert_eq!(motor.walk_off, super::super::walk_off::WalkOff::Idle);
        assert!(motor.key_hold.is_none());
        assert!(motor.last_s.is_none());
        assert!(!motor.tired);
        assert!(motor.trail.is_empty());
        assert_eq!(motor.watch_now, WatchNow::Off);
        assert!(!motor.letting_go());
        // Cross-life match knowledge (A387) is preserved.
        assert_eq!(motor.link_tries.of(take_off, landing), 2);
        // Second call with clean state reports no leaked active state.
        assert!(!motor.new_life());
    }

    #[test]
    fn stay_flying_and_settling_time_out_instead_of_hanging_forever() {
        let mut rng = Rng::new(9);
        let mut motor = Motor::new(Feel::default(), &mut rng);
        motor.clock = 100;
        motor.stay = Stay::Pressed { at: 100, landing: StayLanding::LetGo };
        let air_pose = Pose { footing: Footing::Air, speed: 3.0, ..Default::default() };

        // Enter Flying at clock 100.
        let _ = motor.stay_keys(&air_pose, key::FORWARD);
        assert_eq!(motor.stay, Stay::Flying { since: 100, landing: StayLanding::LetGo });

        // Still Flying at 1.95 s (39 ticks).
        motor.clock = 139;
        let _ = motor.stay_keys(&air_pose, key::FORWARD);
        assert_eq!(motor.stay, Stay::Flying { since: 100, landing: StayLanding::LetGo });

        // At 2.0 s (40 ticks): times out back to Idle.
        motor.clock = 140;
        let _ = motor.stay_keys(&air_pose, key::FORWARD);
        assert_eq!(motor.stay, Stay::Idle);

        // Now test Settling timeout on a sliding slope (speed stays >= STILL_MS).
        motor.clock = 200;
        motor.stay = Stay::Flying { since: 195, landing: StayLanding::LetGo };
        let sliding_pose = Pose { footing: Footing::Ground, speed: 1.2, ..Default::default() };
        let keys = motor.stay_keys(&sliding_pose, key::FORWARD | key::SPRINT);
        assert_eq!(motor.stay, Stay::Settling { since: 200 });
        assert_eq!(keys, 0, "Settling strips move keys while active");
        assert!(motor.letting_go());

        // Still Settling at 0.95 s (19 ticks).
        motor.clock = 219;
        let keys = motor.stay_keys(&sliding_pose, key::FORWARD | key::SPRINT);
        assert_eq!(motor.stay, Stay::Settling { since: 200 });
        assert_eq!(keys, 0);

        // At 1.0 s (20 ticks): times out to Idle and stops stripping keys.
        motor.clock = 220;
        let keys = motor.stay_keys(&sliding_pose, key::FORWARD | key::SPRINT);
        assert_eq!(motor.stay, Stay::Idle);
        assert_eq!(keys, key::FORWARD | key::SPRINT);
        assert!(!motor.letting_go());
    }

    /// [NAV-5] A hip-look (`walk_aiming_with` with `sprint_block: None`) during a press-forecast approach
    /// and locked plan does not wipe `self.cast`, does not turn off the locked chain, and presses cleanly on try 1.
    #[test]
    fn walk_aiming_with_preserves_press_forecast_across_hip_glances() {
        let mut motor = cast_motor(true);
        let mut route = cast_route();
        let mut stub = Stub::new(-4.4, 3.5, |at: &Estimate| (-1.3..=-0.7).contains(&at.feet.x));
        let mut pressed = None;
        let mut aimed_ticks = 0u32;
        let mut lined_glances = 0u32;
        for tick in 0..80 {
            stub.poll = tick;
            stub.free = true;
            let b = stub.body;
            let speed = b.velocity[0].hypot(b.velocity[1]);
            let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, ..Default::default() };
            let (decision, walked) = if tick % 2 == 1 {
                aimed_ticks += 1;
                // Once lined up for the forecast press, glance 45 deg off-course: lined forecast must hold yaw and cast.
                let glance = if motor.jump_line.is_some() {
                    lined_glances += 1;
                    b.yaw + 0.8
                } else {
                    b.yaw
                };
                motor.walk_aiming_with(&mut route, &pose, 5.0, |_| true, (glance, 0.0), Some(&mut stub))
            } else {
                motor.walk_with(&mut route, &pose, 5.0, |_| true, None, Some(&mut stub))
            };
            assert_eq!(walked, Walked::OnTheWay, "tick {tick}: {walked:?}");
            if tick >= 5 {
                assert!(motor.cast.is_some(), "tick {tick}: walk_aiming_with wiped self.cast");
            }
            if decision.keys & key::JUMP != 0 {
                pressed = Some(b.feet);
                break;
            }
            stub.body = stub.step(&stub.body, motor.lined_keys(decision.keys) & key::FORWARD, decision.turn.0);
        }
        let feet = pressed.expect("forecast press should fire despite hip-look ticks");
        assert!(aimed_ticks >= 5 && lined_glances >= 3, "aimed={aimed_ticks}, lined_glances={lined_glances}");
        assert!((-1.3..=-0.7).contains(&feet.x), "pressed in window: {feet:?}");
        assert_eq!(stub.chains, 1, "forecast plan should not be reset by walk_aiming_with");
    }

    /// [NAV-5] `walk_aiming_with` without `pose.sprint_block` executes lined `SprintGap` jumps instead of
    /// returning `Walked::JumpRefused`; with `pose.sprint_block = Some(SprintBlock::Aiming)` it still refuses.
    #[test]
    fn walk_aiming_with_runs_sprint_gap_without_block_and_refuses_with_block() {
        let mut rng = Rng::new(3);
        let mut motor = Motor::new(Feel { sprint_gaps: true, sway: 0.0, ..Feel::default() }, &mut rng);
        motor.walking = true;
        let yaw = yaw_of([1.0, 0.0]);
        let run_pose = Pose {
            feet: Vec3::new(-2.0, 0.0, 0.0),
            yaw,
            speed: 5.0,
            velocity: [5.0, 0.0],
            ..Default::default()
        };
        let (run, walked) = motor.walk_aiming_with(&mut gap_route(sprint_link(None)), &run_pose, 5.0, |_| true, (yaw + 0.9, 0.0), None);
        assert_eq!(walked, Walked::OnTheWay, "hip-look without sprint_block must not refuse SprintGap");
        assert_eq!(run.keys & (key::FORWARD | key::SPRINT), key::FORWARD | key::SPRINT, "lined sprint jump sprints: {:#x}", run.keys);

        let press_pose = Pose {
            feet: Vec3::new(-0.85, 0.0, 0.0),
            yaw,
            speed: 5.0,
            velocity: [5.0, 0.0],
            ..Default::default()
        };
        let (press, walked) = motor.walk_aiming_with(&mut gap_route(sprint_link(None)), &press_pose, 5.0, |_| true, (yaw + 0.9, 0.0), None);
        assert_eq!(walked, Walked::OnTheWay);
        assert_ne!(press.keys & key::JUMP, 0, "hip-look SprintGap presses jump at lead: {:#x}", press.keys);

        // Actual ADS sprint block still refuses a sprint-only SprintGap.
        let mut rng = Rng::new(3);
        let mut blocked = Motor::new(Feel { sprint_gaps: true, sway: 0.0, ..Feel::default() }, &mut rng);
        blocked.walking = true;
        let ads_pose = Pose { sprint_block: Some(SprintBlock::Aiming), ..run_pose };
        let (dec, walked) = blocked.walk_aiming_with(&mut gap_route(sprint_link(None)), &ads_pose, 5.0, |_| true, (yaw + 0.9, 0.0), None);
        assert_eq!(walked, Walked::JumpRefused(Vec3::ZERO));
        assert_eq!(dec.keys, 0);
    }

    /// [NAV-5] `walk_aiming_with` applies `step_cap` look-ahead capping and respects `press_hold()`.
    #[test]
    fn walk_aiming_with_applies_step_cap_and_press_hold() {
        let mut rng = Rng::new(11);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        let p = |x: f32, y: f32| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump: None, low: false };
        let mut route = Route::new(vec![p(0.0, 0.0), p(1.0, 0.0), p(1.2, 0.25), p(5.0, 0.25)]);
        let pose = Pose {
            feet: Vec3::new(0.5, 0.0, 0.0),
            yaw: yaw_of([1.0, 0.0]),
            speed: 3.0,
            velocity: [3.0, 0.0],
            ..Default::default()
        };
        let (_, walked) = motor.walk_aiming_with(&mut route, &pose, 5.0, |_| true, (pose.yaw + 0.5, 0.0), None);
        assert_eq!(walked, Walked::OnTheWay);
        assert_eq!(motor.last_steer().map(|(_, src)| src), Some("aim_clear_step_cap"));

        // While a forecast press watch is in Held phase (reckoning down off landing, awaiting a world),
        // walk_aiming_with must strip move and jump keys just like walk_with.
        let mut rng = Rng::new(11);
        let mut motor = Motor::new(Feel { sway: 0.0, ..Feel::default() }, &mut rng);
        motor.clock = 100;
        motor.cast_watch = Some(CastWatch {
            at: 80,
            take_off: Vec3::ZERO,
            landing: Vec3::new(2.0, 1.0, 0.0),
            cap: 3.5,
            rest_lead: None,
            forecast: None,
            text: String::new(),
            phase: WatchPhase::Held { at: 500, tick: 95, feet: Vec3::new(0.5, 0.0, 0.0) },
        });
        let hold_pose = Pose {
            feet: Vec3::new(0.5, 0.0, 0.0),
            yaw: yaw_of([1.0, 0.0]),
            footing: Footing::Ground,
            known_at: 550,
            seen_at: 400,
            ..Default::default()
        };
        let (dec, walked) = motor.walk_aiming_with(&mut route, &hold_pose, 5.0, |_| true, (hold_pose.yaw + 0.5, 0.0), None);
        assert_eq!(walked, Walked::OnTheWay);
        assert!(motor.press_hold(), "cast_watch_tick must run in walk_aiming_with");
        assert_eq!(dec.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT | key::JUMP), 0);
    }

    #[test]
    fn look_ahead_calls_clear_once_per_candidate_target() {
        let mut rng = Rng::new(7);
        let motor = Motor::new(Feel::default(), &mut rng);
        let p = |x: f32| Waypoint { at: Vec3::new(x, 0.0, 0.0), node: 0, jump: None, low: false };
        let route = Route::new(vec![p(0.0), p(10.0)]);
        // Clear at initial look-ahead: `clear` must be invoked exactly once (no trailing duplicate call).
        let calls = std::cell::Cell::new(0u32);
        let (target, ok) = motor.look_ahead(
            &route,
            0.0,
            4.0,
            &|_| {
                calls.set(calls.get() + 1);
                true
            },
            RouteHeight::Floor,
        );
        assert!(ok);
        assert!((target.x - 4.0).abs() < 1e-4);
        assert_eq!(calls.get(), 1, "clear initial look-ahead must call `clear` once, not twice");

        // Blocked past 1.5 m, clear within 1.5 m: each step calls `clear` once, no extra call on exit.
        let calls = std::cell::Cell::new(0u32);
        let (target, ok) = motor.look_ahead(
            &route,
            0.0,
            4.0,
            &|pt| {
                calls.set(calls.get() + 1);
                pt.x <= 1.5
            },
            RouteHeight::Floor,
        );
        assert!(ok);
        assert!(target.x <= 1.5);
        // 4.0 (false) -> 2.4 (false) -> 1.44 (true) = 3 calls total.
        assert_eq!(calls.get(), 3, "shortening look-ahead must call `clear` once per candidate");
    }
}
