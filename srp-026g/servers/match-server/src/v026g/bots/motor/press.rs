//! The press of a route jump ([`Motor::jump_key`], [`Motor::press_key`]): its gates in their order, and the jump's tries with
//! their waits and line-up holds.

use mapdata::Vec3;
use mapdata::grid::{SPRINT_JUMP_LOW_M, STANDING_JUMP_M};

use super::super::body::is_up;
use super::super::kin::TICK_S;
use super::super::path::{AfterLanding, GapPress, Leap, PressAim, Route, SprintPress, WalkPress};
use super::{Motor, Pose, SprintBlock};
use super::forecast::{CastKeys, CastState};
use super::jump_ahead::{AT_RUN_UP_M, Ahead, Approach, FLOWN_RUN_UP_HEIGHT_M, FlownWindow};
use super::landing::{AfterHeld, HeldWalk, LandingFrom, LandingWatch, Stay, StayLanding, UP_M};
use crate::v026g::drive::key;
#[cfg(test)]
use super::super::link_time;
#[cfg(test)]
use super::counters::{
    band_jumps, flown_presses, late_presses, lifts, low_presses, press_waits, sprint_gaps, sprint_jumps, walk_reach,
};
#[cfg(test)]
use super::jump_ahead::Lining;

/// A jump not yet up its ledge is pressed again no sooner than this,
/// seconds (the game's jump is over 0.8 s after the press,
/// `body::JUMP_AIR_MS`).
pub(super) const JUMP_AGAIN_S: f32 = 1.0;

/// A sprint jump is pressed at this ground speed at least, m/s (a sprint is 5.0-5.1 m/s). The client's own bar is
/// lower: the walk cap, 3.5 m/s times (1 + the movement modifiers), 3.32-3.70 (PROVEN, `get_move_direction` and the
/// speed test at 0x33705A, the sprint-jump RE §1.2); this is the margin above it for the speed the body reckons.
pub(super) const SPRINT_PRESS_SPEED_MS: f32 = 4.0;
/// The highest rise a jump pressed without the sprint jump was taken to reach, metres, under `Feel::band_from_grid` off: its
/// apex 1.0 and a settle onto the top, +1.08-1.09. The 8f woodbox rows (PROVEN: a +1.00 box mounted 12 of 12, a +1.36 face
/// 0 of 12, from a stand or a walk) read +1.06-1.08 on the top in every row, but the press row itself reads +0.07
/// before the clip's rise has begun (the jump event is at frame 7), so the +0.07 is an offset of the rows' height, not a
/// settle (LIKELY): the walk jump's top is the clip's apex, [`mapdata::grid::STANDING_JUMP_M`] 0.998. With the switch on
/// the motor reads the grid's label instead of this number.
#[cfg(test)]
pub(crate) const WALK_JUMP_TOP_M: f32 = 1.09;
/// The highest rise the sprint lift carries a body up, metres: the owner's sprint-step limit (2026-10-26), a margin under
/// the client's ceiling (the J0 box +1.00 lifted 19 of 20, a +1.12 face failed about 1 in 4 at any run-in, PROVEN).
#[cfg(test)]
pub(crate) const LIFT_MAX_RISE_M: f32 = 1.11;

/// A sprint-band press needs the body's velocity within this of the jump's way, degrees, and its speed along that way
/// at the press speed ([`SPRINT_PRESS_SPEED_MS`]): a body moving at 45 degrees to the way carries 3.5 m/s of 5 into the
/// face. Quetoo's bot jumps only when its velocity points within 30 degrees of the target node
/// (<https://github.com/jdolan/quetoo/pull/1108>).
const BAND_PRESS_ALIGN_DEG: f32 = 30.0;

/// Whether a body moving with `velocity` (x, z) is carried along the jump's `way` (a unit vector) fast enough for a
/// sprint-band press: its speed along the way is the press speed or more, and within [`BAND_PRESS_ALIGN_DEG`] of the way.
pub(super) fn press_aligned(velocity: [f32; 2], way: [f32; 2]) -> bool {
    let along = velocity[0] * way[0] + velocity[1] * way[1];
    along >= SPRINT_PRESS_SPEED_MS && along >= velocity[0].hypot(velocity[1]) * BAND_PRESS_ALIGN_DEG.to_radians().cos()
}

/// The game's jump rises from about 0.2 s after the press (the worlds,
/// `body::JUMP_AIR_MS`): it is pressed that long before the body walks
/// over the take-off at its speed …
const JUMP_LEAD_S: f32 = 0.2;
/// … and this much more, metres.
const PRESS_M: f32 = 0.15;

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

/// A body this near a band jump's take-off along its way, metres, and under [`STILL_MS`], is standing at its face.
const BAND_FACE_M: f32 = 0.6;
/// A body slower than this, m/s, is standing.
pub(super) const STILL_MS: f32 = 0.3;

/// After a press the body is kept walking on the jump's line this long,
/// seconds: the jump's 0.8 s and a tick.
pub(super) const CARRY_S: f32 = 0.85;

/// A jump is pressed at most this many times while it does not get the body
/// up; then the motor gives up on it ([`Walked::JumpFailed`]). In the
/// owner's matches a jump that did not get up at once got up at the next
/// press 29 times in 124, at the one after 15 times
/// (`player_bots_stuck.md` §8.9).
pub(crate) const JUMP_TRIES: u32 = 3;
/// Cap on retries spent by non-pressing waits/holds (`PressWait` / `LineHold`) where the bot never even jumped,
/// so a blocked line-up bails out and replans a detour faster while actual jumped misses still get [`JUMP_TRIES`].
pub(super) const NO_PRESS_TRIES: u32 = 2;
/// [loops] How long a wait at a route jump's press point lasts before it spends a try ([`PressWait`]), s.
pub(super) const PRESS_WAIT_S: f32 = 2.8;
/// [T1] A try's line-up hold ([`LineHold`]) spends the try after this, seconds: past [`PRESS_WAIT_S`] and the line-up walk so
/// no try a press point's wait would end comes to it first, while capping non-pressing stalls before detour replanning.
const LINE_HOLD_S: f32 = 4.0;
/// [T1] A line-up hold not ticked for this long (the route left the jump, a press's flight) starts again, seconds.
const LINE_HOLD_GAP_S: f32 = 1.0;
/// The press's own state (its band hold, its lift, the carry after it) is kept over a route planned again to the jump within
/// this, seconds. The TRIES at a link are kept for the match ([`LinkTries`], A387): a link retried more than 10 s apart was
/// never counted failed (owner-5 R3: one bot pressed a Mamayev Kurgan link 14 times in 190 s).
pub(crate) const TRY_KEPT_S: f32 = 10.0;
/// A world that shows the body at most this far from the take-off of the
/// jump it last pressed, on its floor, and not up, has it still under that
/// jump: the route is looked at from that jump's leg again, metres.
const UNDER_JUMP_M: f32 = 1.5;

/// A jump of the route being made: its take-off and landing (the
/// waypoints), the presses made at it and the tick of the last, and
/// whether the next press waits for the run-up ([`RUN_UP_M`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct JumpTry {
    pub(super) take_off: Vec3,
    pub(super) landing: Vec3,
    pub(super) tries: u32,
    pub(super) pressed: Option<u32>,
    pub(super) back: bool,
    /// Its outcome is in the bench's counts ([`counts`]).
    #[cfg(test)]
    pub(super) counted: bool,
    /// A sprint jump's outcome is counted ([`sprint_jumps`]).
    pub(super) sprint_counted: bool,
    /// A sprint-band jump's own state ([`BandTry`]).
    pub(super) band: BandTry,
    /// This try was backed off from once for a walk that would not carry the jump to its landing ([`Feel::walk_jump_reach`]).
    pub(super) faced: bool,
    /// [A386] A slow press's walk-up from a stand ([`WalkPress::Slow`]).
    pub(super) walk_up: WalkUp,
    /// [loops] The wait at the press point under way, if any ([`PressWait`]).
    pub(super) wait: Option<PressWait>,
    /// [T1] The try's line-up hold under way, if any ([`LineHold`]).
    pub(super) hold: Option<LineHold>,
    /// [keep off] In a try at least the forecast flew every press from the body's rest and found none that lands.
    pub(super) none_lands: bool,
}

/// [T1] A try's hold at its route jump: from the first line-up tick of try `tries` that pressed nothing (motor tick `since`), its
/// last such tick `last`. Unlike [`PressWait`] it runs on every such tick, the body moving or not, lined or not, at the press
/// point or short of it; once it has lasted [`LINE_HOLD_S`] the try is spent as a back-off spends it, so the link fails after
/// [`JUMP_TRIES`]. The press point's wait runs only on a still body or at the press point lined, and a sprint gap's back-off only
/// lined at its due press: the 887 final round's NotDue(NotLined) and SprintGapNotSprinted holds spent none (S209 40 s at one
/// take-off, S187 23 s; 76 failing starts in 62 spots held one try over 6 s), with the stuck watch paused for the line-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LineHold {
    since: u32,
    last: u32,
    tries: u32,
}

/// [loops] A wait at a route jump's press point: begun at motor tick `since`, at try `tries`. A wait at the press point that
/// lasts [`PRESS_WAIT_S`] spends a try as a back-off does, so a press the body never makes ends in [`JUMP_TRIES`] and the link
/// fails ([`JumpEnd::Failed`], its landing shut to the searches) instead of being waited at forever (the owner's 3 matches on
/// the final build: 300 of 507 stuck lines and 30 of 40 loop places were waits at slow presses that spent no try).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PressWait {
    since: u32,
    tries: u32,
}

/// [spot suite] TEST ONLY: what held a route jump's press at the last tick [`Motor::jump_key`] did not press (the first of its
/// tests that refused, in its order), for the suite's notes ([`Motor::bench_link_text`]). Decides nothing.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PressHeld {
    /// The body cannot jump now ([`Pose::no_jump`]).
    NoJump,
    /// A route jump is carried through its clip ([`Motor::carrying`]).
    Carrying,
    /// The sprint lift: no press.
    Lift,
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
pub(super) struct DueHeld {
    pub(super) take_off: Vec3,
    pub(super) lead: f32,
    pub(super) first_before: f32,
    pub(super) since: u32,
    pub(super) ticks: [u32; DUE_GATES.len()],
}

/// [due hold] The due test's terms other than the lead, in the order the test reads them ([`DueHeld::ticks`]).
const DUE_GATES: [&str; 5] = ["not lined", "not going", "not walking", "not facing", "resting"];

impl DueHeld {
    /// The log line of the press that ends the hold: pressed `before` m before the take-off at `speed` m/s, motor tick `now`.
    pub(super) fn line(&self, before: f32, speed: f32, now: u32) -> String {
        let gates: Vec<String> = DUE_GATES.iter().zip(self.ticks).filter(|&(_, n)| n > 0).map(|(g, n)| format!("{g} {n}")).collect();
        format!(
            "nav: gap press due at its lead {:.2} m held {} ticks ({}) from {:.2} m before its take-off {}; pressed at {:.2} m, {:.2} m/s",
            self.lead,
            now.saturating_sub(self.since),
            gates.join(", "),
            self.first_before,
            super::super::nav_log::at(self.take_off),
            before,
            speed
        )
    }
}

/// [spot suite] TEST ONLY: the term of [`Motor::jump_key`]'s due test that held the press ([`PressHeld::NotDue`]).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DueTerm {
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
pub(super) enum WalkUp {
    /// Coming to the run-up point, or standing there until the body is at rest ([`STILL_MS`]).
    #[default]
    ToRest,
    /// At rest there once: walking up to the press.
    Walking,
}

/// Where a sprint-band ledge jump stands as to the speed the client asks of it ([`Feel::band_jump_gate`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum BandTry {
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
    pub(super) fn last(self) -> Option<u32> {
        match self {
            Self::Approaching => None,
            Self::BackedOff { at, .. } => Some(at),
            Self::Held { since, .. } => Some(since),
        }
    }
}

/// A sprint-band press followed for [`BAND_UP_S`]: the tick, the landing it is for and the take-off.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BandWatch {
    at: u32,
    pub(super) landing: Vec3,
    /// The feet and the take-off at the press, the speed and the sprint key then (the trace of #673).
    #[cfg(test)]
    pub(super) from: Vec3,
    #[cfg(test)]
    pub(super) take_off: Vec3,
    #[cfg(test)]
    pub(super) speed: f32,
    #[cfg(test)]
    pub(super) sprint: bool,
}

/// A sprint-band jump given up: its take-off and the tick.
#[derive(Clone, Copy, Debug)]
pub(super) struct GaveUp {
    pub(super) take_off: Vec3,
    pub(super) at: u32,
}

/// A press of a route jump, for the trace: the jump's take-off and landing,
/// which try, how far before the take-off along the jump's way the feet
/// were (negative past it), and how far from the way the heading was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoutePress {
    pub(crate) take_off: Vec3,
    pub(crate) landing: Vec3,
    pub(crate) tries: u32,
    pub(crate) before: f32,
    pub(crate) facing: f32,
    /// [owner-5] A sprint gap or rim link pressed without sprint: the gate that held the sprint (the log's line).
    pub(crate) sprint_gate: Option<SprintGate>,
    /// [A386 R83/R94] The press's aim off the link's line ([`PressAim`]; the log's line says it when not straight).
    pub(crate) aim: PressAim,
    /// [jump start] The way the press was lined up and pressed along (map x/z, unit): the flight's heading, the link's press way
    /// turned by its aim ([`aimed_line`]); the take-off to landing line only for a straight press along its own line. The jump's
    /// carry holds the view on it (`jump_carry`).
    pub(crate) way: [f32; 2],
    /// [F3] The body at the press, against the window the grid flew (the log's line of a jump that missed).
    pub(crate) state: PressState,
}

/// [F3] The body at a route press, as the entry gate measures it ([`flown_press_off`], [`lead_off`]), and the window the grid
/// stored for the link's press ([`path::Leap::window`]): decides nothing, the log's line of a jump that missed its landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PressState {
    /// Where the jump's first step starts, m before the take-off (the key acts a step later: [`press_due`]).
    pub(crate) lead_m: f32,
    /// The lead the grid flew the press from, m (none for a ledge).
    pub(crate) flown_lead_m: Option<f32>,
    /// The feet off the jump's line, m.
    pub(crate) side_m: f32,
    /// The view off the jump's way, rad.
    pub(crate) turn_rad: f32,
    /// The feet over the take-off's height, m.
    pub(crate) above_m: f32,
    /// The speed along the jump's way, m/s.
    pub(crate) along_ms: f32,
    /// The stored window, if the link has one.
    pub(crate) window: Option<mapdata::grid::gap::TakeoffWindow>,
}

impl PressState {
    /// The state as the log writes it.
    pub(crate) fn text(&self) -> String {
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
pub(crate) enum SprintGate {
    Block(SprintBlock),
    NotSprinting,
    Slow { speed: f32 },
    NotAligned,
}

impl SprintGate {
    /// The gate as the log writes it.
    pub(crate) fn text(self) -> String {
        match self {
            Self::Block(block) => format!("sprint blocked ({block:?})"),
            Self::NotSprinting => "sprint not on".to_string(),
            Self::Slow { speed } => format!("speed {speed:.2} m/s under {SPRINT_PRESS_SPEED_MS:.2}"),
            Self::NotAligned => "run not along the jump's way".to_string(),
        }
    }
}

/// [A386] Whether this tick's input is the press of a jump flown with the body `lead` metres before the take-off, the body
/// `before` metres before it now and going `speed` m/s along the way: the key moves the body on the step after this tick's
/// (`kin::StepInput::Previous`: the step from input N's tick moves with input N-1's keys, PROVEN), so the jump's step 0 starts
/// a step's travel (`speed` x [`TICK_S`]) further on, and the press is the tick whose step 0 starts nearest `lead`.
pub(crate) fn press_due(before: f32, lead: f32, speed: f32) -> bool {
    let step = speed.max(0.0) * TICK_S;
    before - step <= lead + 0.5 * step
}

/// [A386] Why a press now is not the one the grid flew for a gap or rim link, if it is not (A385-FORMAT §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlownOff {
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
pub(super) fn flown_press_off(ahead: &Ahead, pose: &Pose, along: f32) -> Option<FlownOff> {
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
pub(super) fn lead_off(at: f32, lead: f32, window: Option<mapdata::grid::gap::TakeoffWindow>) -> bool {
    let (least, most) = window.map_or((lead, lead), |w| w.lead_m);
    let earlier = if most > lead + LEAD_WIDTH_EPS_M { most - lead } else { FlownWindow::LEAD_M };
    let later = if least < lead - LEAD_WIDTH_EPS_M { lead - least } else { FlownWindow::LEAD_M };
    let d = at - lead;
    d > earlier || -d > later
}

/// [F3] A window side narrower than this has no width (the neighbours are 0.1 m apart; the stored leads are centimetres), m.
const LEAD_WIDTH_EPS_M: f32 = 0.005;

/// [A386] Why a flown press at the walk cap made now (a route riser's, `drive::riser_gait`) is off the window the grid flew it over
/// ([`FlownWindow`], as [`flown_press_off`] for a gap's), if it is: `before` the take-off along the way, m; `side` off the line, m;
/// `above` the take-off's height, m; `along` the speed along the way, m/s; `turn` off the way's heading, rad; `lead` the flown lead,
/// m. The key acts a step later ([`press_due`]), so the jump's first step starts a step's travel on.
pub(crate) fn cap_press_off(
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
pub(crate) enum CapPressOff {
    /// The feet more than [`FLOWN_RUN_UP_HEIGHT_M`] off the take-off's height.
    Height,
    /// The feet farther than [`FlownWindow::SIDE_M`] off the line.
    Side,
    /// The heading farther than [`FlownWindow::TURN_RAD`] off the way.
    Turn,
    /// The jump's first step farther than [`FlownWindow::LEAD_M`] from the flown lead.
    Lead,
}

/// Why the motor pressed jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JumpBy {
    /// A jump link of the route ([`Motor::jump_key`]).
    Route,
    /// Caught on rising ground ([`Motor::hop_key`]).
    Hop,
}

impl Motor {
    /// [body physics S3] The bench's missed-jump note: the route jump being made (take-off, landing, tries, pressed), if any.
    #[cfg(test)]
    pub(crate) fn bench_jump_try(&self) -> Option<(Vec3, Vec3, u32, bool)> {
        self.route_jump.jump_try.map(|t| (t.take_off, t.landing, t.tries, t.pressed.is_some()))
    }

    /// The route walked ended for this reason ([`link_time::Watch::route_ended`]).
    #[cfg(test)]
    pub(crate) fn link_route_ended(&mut self, why: usize) {
        self.timing.links.route_ended(why);
    }

    /// The jump this tick's decision pressed, and why.
    pub(crate) fn jumped(&self) -> Option<JumpBy> {
        self.decision.jump
    }

    /// The route jump this tick's decision pressed, if any: where, which
    /// try, how lined up.
    pub(crate) fn route_press(&self) -> Option<RoutePress> {
        self.decision.pressed
    }

    /// [spot suite] TEST ONLY: this tick's route jump went unpressed for `held` ([`Self::bench_link_text`]).
    #[cfg(test)]
    fn bench_hold(&mut self, held: PressHeld) {
        self.route_jump.bench_held = Some((self.decision.clock, held));
    }

    /// [spot suite] TEST ONLY: what the motor is doing with its route's link now, as one short line for the suite's notes
    /// (`tests/spot_suite.rs`): the line-up, the approach's state ([`link_time::Why`]), and the route jump being made with its
    /// tries, its wait at the press point ([`PressWait`], seconds), its band, lift and walk-up states, and what held its press
    /// last ([`PressHeld`], seconds ago). Decides nothing.
    #[cfg(test)]
    pub(crate) fn bench_link_text(&self) -> String {
        let lining = match self.decision.lining {
            Lining::No => "none",
            Lining::Walk => "walk",
            Lining::Sprint => "sprint",
        };
        let mut text = format!("lining {lining}, approach {:?}", self.timing.link_why);
        if self.route_jump.carrying {
            text.push_str(", carrying");
        }
        let Some(jump) = self.route_jump.jump_try else {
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
        if jump.walk_up != WalkUp::ToRest {
            text.push_str(&format!(", walk-up {:?}", jump.walk_up));
        }
        if let Some((tick, held)) = self.route_jump.bench_held {
            text.push_str(&format!(", held {held:?} {:.1} s ago", self.since(tick)));
        }
        text
    }

    #[cfg(test)]
    pub(super) fn update_link_why(&mut self, jump: Option<Ahead>, pose: &Pose, lined: bool) {
        self.timing.link_why = if jump.is_none() {
            link_time::Why::Unknown
        } else if matches!(pose.sprint_block, Some(SprintBlock::Aiming | SprintBlock::Busy | SprintBlock::Reloading | SprintBlock::Staggered)) {
            link_time::Why::Fight
        } else if !lined {
            link_time::Why::Approach
        } else if !self.gait.walking {
            link_time::Why::Turning
        } else {
            link_time::Why::Lined
        };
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
    pub(super) fn jump_key(&mut self, ahead: &Ahead, still: f32, pose: &Pose) -> u32 {
        let keys = self.press_key(ahead, still, pose);
        // [press forecast] The forecast's own deadline covers a body at its lock; one walked to the line by the approach (not
        // locked: off the line, under the take-off's height) keeps the try's wait, as before.
        if keys & key::JUMP == 0
            && !pose.no_jump
            && ahead.cast.is_none_or(|cast| matches!(cast, CastKeys::Approach | CastKeys::Line(_)))
            && self.gait.walking
            && pose.speed < STILL_MS
            && let Some(mut jump) = self.route_jump.jump_try
            && jump.pressed.is_none_or(|at| self.since(at) >= JUMP_AGAIN_S.max(CARRY_S))
        {
            let spent_try = self.hold_tick(&mut jump);
            bench!(press_waits::blocked());
            // [press forecast] A forecast try the wait spent before its lock writes its line too (the forecast's own spends do).
            if let Some(spent_try) = spent_try
                && let Some(cast) = self.forecast.cast.as_ref().filter(|cast| matches!(cast.state, CastState::Approach))
            {
                self.forecast.cast_line = Some(format!(
                    "{}press forecast: try {} spent by the try's wait (still {PRESS_WAIT_S:.1} s, not locked) at ({:.2}, {:.2}, {:.2}){}{}; take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2})",
                    super::super::nav_log::PREFIX,
                    spent_try,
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
        let forecast_active = ahead
            .cast
            .is_some_and(|cast| !matches!(cast, CastKeys::Approach | CastKeys::Line(_)));
        self.line_hold_tick(keys & key::JUMP != 0, pose, forecast_active);
        keys
    }

    /// [T1] A line-up tick of the route jump's try ([`LineHold`]): one that pressed nothing, not in a press's flight, not hurt
    /// (`pose.no_jump`), and not inside an active forecast deadline runs the try's hold; once it has lasted [`LINE_HOLD_S`] the
    /// try is spent as a back-off spends it, with a line ([`Self::take_line_hold_line`]).
    fn line_hold_tick(&mut self, pressed: bool, pose: &Pose, forecast_active: bool) {
        let Some(mut jump) = self.route_jump.jump_try else {
            return;
        };
        let flying = jump.pressed.is_some_and(|at| self.since(at) < JUMP_AGAIN_S.max(CARRY_S));
        if pressed || flying || pose.no_jump || forecast_active || jump.tries >= JUMP_TRIES {
            if jump.hold.take().is_some() {
                self.route_jump.jump_try = Some(jump);
            }
            return;
        }
        let hold = match jump.hold {
            Some(hold) if hold.tries == jump.tries && self.since(hold.last) <= LINE_HOLD_GAP_S => LineHold { last: self.decision.clock, ..hold },
            _ => LineHold { since: self.decision.clock, last: self.decision.clock, tries: jump.tries },
        };
        if self.since(hold.since) >= LINE_HOLD_S {
            jump.tries += 1;
            let spent_try = jump.tries;
            if jump.pressed.is_none() && jump.tries >= NO_PRESS_TRIES {
                jump.tries = JUMP_TRIES;
            }
            jump.back = true;
            jump.wait = None;
            jump.hold = None;
            bench!(self.timing.links.backed_off());
            self.route_jump.line_hold_line = Some(format!(
                "{}jump try {} spent by its line-up hold ({LINE_HOLD_S:.1} s, no press) at ({:.2}, {:.2}, {:.2}), speed {:.1} m/s; take-off ({:.2}, {:.2}, {:.2}) landing ({:.2}, {:.2}, {:.2})",
                super::super::nav_log::PREFIX,
                spent_try,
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
    pub(crate) fn take_line_hold_line(&mut self) -> Option<String> {
        self.route_jump.line_hold_line.take()
    }

    /// [loops] A tick of the try's wait ([`PressWait`]): from its first tick at this try; once it has lasted [`PRESS_WAIT_S`]
    /// the try is spent as a back-off spends it, capping non-pressing links at [`NO_PRESS_TRIES`]. Returns the try number spent.
    fn hold_tick(&mut self, jump: &mut JumpTry) -> Option<u32> {
        let wait = match jump.wait {
            Some(wait) if wait.tries == jump.tries => wait,
            _ => PressWait { since: self.decision.clock, tries: jump.tries },
        };
        let spent = if self.since(wait.since) >= PRESS_WAIT_S {
            jump.tries += 1;
            let spent_try = jump.tries;
            if jump.pressed.is_none() && jump.tries >= NO_PRESS_TRIES {
                jump.tries = JUMP_TRIES;
            }
            jump.back = true;
            jump.wait = None;
            bench!(self.timing.links.backed_off());
            bench!(press_waits::spent());
            Some(spent_try)
        } else {
            jump.wait = Some(wait);
            None
        };
        self.keep_try(*jump);
        spent
    }

    /// [`Self::jump_key`]'s press: the gates in their order.
    fn press_key(&mut self, ahead: &Ahead, still: f32, pose: &Pose) -> u32 {
        let Some(mut jump) = self.route_jump.jump_try else {
            return 0;
        };
        if pose.no_jump || self.route_jump.carrying {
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
        let most = if ahead.approach.sprints() { SPRINT_JUMP_LOW_M } else { STANDING_JUMP_M };
        // A sprint jump is pressed at speed with sprint held (or, past its take-off, as it is: the try counts).
        let band = ahead.approach.sprints() && ahead.approach != Approach::SprintGap;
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
                self.gait.sprinting && block.is_none() && pose.velocity[0].hypot(pose.velocity[1]) >= pose.walk_cap.ms()
            }
            _ => self.gait.sprinting && pose.speed >= SPRINT_PRESS_SPEED_MS && (!band || (block.is_none() && aligned)),
        };
        // [A386] A sprint link not at the client's sprint at its press: no press (the short jump the client would play is not the
        // link's), and at the press a back-off for another run-up; the try is spent, so it is no loop ([`JUMP_TRIES`]).
        if ahead.approach == Approach::SprintGap && !sprinted {
            if self.sprint_refused(pose) {
                #[cfg(test)]
                self.bench_hold(PressHeld::SprintGapNotSprinted);
                return 0;
            }
            let lead = match ahead.leap {
                Leap::SprintGap(press) => press.lead.metres(),
                _ => 0.0,
            };
            if ahead.lined && press_due(ahead.before, lead, along) {
                jump.tries += 1;
                jump.back = true;
                self.keep_try(jump);
                bench!(self.timing.links.backed_off());
                bench!(sprint_gaps::backed_off());
            }
            #[cfg(test)]
            self.bench_hold(PressHeld::SprintGapNotSprinted);
            return 0;
        }
        if ahead.approach.sprints() && !sprinted && (ahead.before > 0.0 || band) {
            if band && ahead.before.abs() <= BAND_FACE_M && pose.speed < STILL_MS {
                bench!(band_jumps::face_tick());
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
        if !forecast && !(ahead.lined && ahead.going && self.gait.walking && still <= facing && near && rested) {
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
                    } else if !self.gait.walking {
                        2
                    } else if still > facing {
                        3
                    } else {
                        4
                    };
                    let mut held = match self.route_jump.due_held {
                        Some(h) if h.take_off == jump.take_off => h,
                        _ => DueHeld { take_off: jump.take_off, lead, first_before: ahead.before, since: self.decision.clock, ticks: [0; DUE_GATES.len()] },
                    };
                    held.ticks[gate] += 1;
                    self.route_jump.due_held = Some(held);
                }
            }
            #[cfg(test)]
            self.bench_hold(PressHeld::NotDue(if !ahead.lined {
                DueTerm::NotLined
            } else if !ahead.going {
                DueTerm::NotGoing
            } else if !self.gait.walking {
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
        if let Some(_off) = flown_press_off(ahead, pose, along).filter(|_| !forecast) {
            jump.tries += 1;
            jump.back = true;
            self.keep_try(jump);
            bench!(self.timing.links.backed_off());
            bench!(flown_presses::off(_off));
            #[cfg(test)]
            self.bench_hold(PressHeld::FlownOff(_off));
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
                    jump.band = BandTry::Held { since: self.decision.clock, refused: jump.band.refused() };
                    bench!(band_jumps::held_off());
                }
            } else {
                #[cfg(test)]
                if passes {
                    band_jumps::hold_over();
                }
                jump.tries += 1;
                let refused = jump.band.refused() + 1;
                jump.band = BandTry::BackedOff { refused, at: self.decision.clock };
                if refused >= BAND_REFUSALS {
                    // Backed off enough: the next arrival gives it up, the route is planned again.
                    jump.tries = JUMP_TRIES;
                }
            }
            jump.back = true;
            self.keep_try(jump);
            bench!(self.timing.links.backed_off());
            bench!(band_jumps::refused(block, self.gait.sprinting, self.gait.sprinting && pose.speed >= SPRINT_PRESS_SPEED_MS && !aligned));
            bench!(band_jumps::face(jump.take_off, ahead.rise, band_jumps::Event::Refused));
            #[cfg(test)]
            self.bench_hold(PressHeld::Band);
            return 0;
        }
        // The landing out of reach of the jump this press makes, from where the feet are: no press while the walk goes on
        // up to the take-off. Only the give-up under it stays behind [`Feel::press_in_reach`] (A262: OFF).
        let reach = if sprinted && block.is_none() { SPRINT_JUMP_LOW_M } else { STANDING_JUMP_M };
        if !forecast && ahead.out_of_reach(reach) {
            bench!(low_presses::held());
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
            bench!(self.timing.links.backed_off());
            bench!(late_presses::backed_off());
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
        if !forecast && short_clip && !matches!(ahead.approach, Approach::SprintGap | Approach::Stand) && !flown {
            // [A364] The carry counts the body's last move whatever its heading (player +0x334); the jump goes the way it faces.
            let speed = pose.velocity[0].hypot(pose.velocity[1]);
            if walk_jump_lands(speed, ahead.before.max(0.0), ahead.span, ahead.rise) {
                bench!(walk_reach::reached());
            } else {
                if ahead.run_up > 0.0 && !jump.faced {
                    jump.faced = true;
                    jump.back = true;
                    self.keep_try(jump);
                    bench!(self.timing.links.backed_off());
                    bench!(walk_reach::backed_off());
                    #[cfg(test)]
                    self.bench_hold(PressHeld::WalkReach);
                    return 0;
                }
                bench!(walk_reach::pressed_short());
            }
        }
        if let BandTry::Held { refused, .. } = jump.band {
            bench!(band_jumps::pressed_after_hold());
            jump.band = if refused == 0 { BandTry::Approaching } else { BandTry::BackedOff { refused, at: self.decision.clock } };
        }
        jump.tries += 1;
        jump.pressed = Some(self.decision.clock);
        jump.back = true;
        #[cfg(test)]
        {
            self.route_jump.bench_held = None;
        }
        self.keep_try(jump);
        bench!(self.timing.links.pressed(self.decision.clock, pose.feet, pose.speed));
        // [owner-5] A sprint link pressed without sprint: the gate that held it, for the log (decides nothing).
        // The order is `sprinted`'s own: the sprint on, the speed, then (a band face only) a block and the run's way.
        let gate = if !self.gait.sprinting {
            SprintGate::NotSprinting
        } else if pose.speed < SPRINT_PRESS_SPEED_MS {
            SprintGate::Slow { speed: pose.speed }
        } else if let Some(block) = block {
            SprintGate::Block(block)
        } else {
            SprintGate::NotAligned
        };
        let sprint_gate = (ahead.approach.sprints() && !sprinted).then_some(gate);
        self.decision.pressed = Some(RoutePress {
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
        self.decision.jump = Some(JumpBy::Route);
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
            self.landing.stay = Stay::Pressed { at: self.decision.clock, landing };
        }
        self.landing.last_press = Some(LandingWatch { at: self.decision.clock, counted: false, from: LandingFrom::Jump });
        #[cfg(test)]
        if matches!(ahead.leap, Leap::Ledge | Leap::SprintLedge) && ahead.rise <= LIFT_MAX_RISE_M {
            lifts::jumped(ahead.rise, pose.urgent);
        }
        if ahead.approach == Approach::Sprint {
            bench!(sprint_jumps::pressed(jump.landing.y - jump.take_off.y));
            {
                bench!(band_jumps::pressed(speed, self.gait.sprinting));
                bench!(band_jumps::face(jump.take_off, ahead.rise, band_jumps::Event::Press));
                // A press still followed when the next comes did not get up on its own.
                let watch = BandWatch {
                    at: self.decision.clock,
                    landing: jump.landing,
                    #[cfg(test)]
                    from: pose.feet,
                    #[cfg(test)]
                    take_off: jump.take_off,
                    #[cfg(test)]
                    speed,
                    #[cfg(test)]
                    sprint: self.gait.sprinting,
                };
                if let Some(_old) = self.route_jump.band_watch.replace(watch) {
                    bench!(band_jumps::strict(false));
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
                u8::from(self.gait.sprinting),
                jump.tries,
                ahead.run_up,
                pose.sprint_block,
                ahead.side,
                still,
            );
        }
        if ahead.approach == Approach::SprintGap {
            bench!(sprint_gaps::pressed(speed));
            bench!(sprint_gaps::sprint_held(self.gait.sprinting));
        }
        // [due hold] The press that ends a hold of its own take-off: its line (decision-neutral).
        if let Some(held) = self.route_jump.due_held.take().filter(|h| h.take_off == jump.take_off) {
            self.route_jump.due_line = Some(held.line(ahead.before, speed, self.decision.clock));
        }
        key::JUMP
    }

    /// [due hold] The log line of the last flown gap press that was due by its lead and held by another term, once
    /// ([`DueHeld`]).
    pub(crate) fn take_due_line(&mut self) -> Option<String> {
        self.route_jump.due_line.take()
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
    pub(super) fn sprint_refused(&self, pose: &Pose) -> bool {
        pose.sprint_block.is_some() || self.bar.tired
    }

    /// The route jump's try as it now is, its tries kept for the link ([`LinkTries`]).
    pub(super) fn keep_try(&mut self, jump: JumpTry) {
        self.route_jump.link_tries.set(jump.take_off, jump.landing, jump.tries);
        self.route_jump.jump_try = Some(jump);
    }

    /// [A387] A world showed the body up the route jump from `take_off` to `landing` ([`on_top`]): the link's tries start again.
    pub(crate) fn link_up_seen(&mut self, take_off: Vec3, landing: Vec3) {
        self.route_jump.link_tries.set(take_off, landing, 0);
        if let Some(t) = self.route_jump.jump_try.as_mut()
            && (t.take_off - take_off).length() < 0.3
            && (t.landing - landing).length() < 0.3
        {
            t.tries = 0;
        }
    }

    /// [keep off] Whether the jump from `take_off`, given up, was not pressed once in this approach, and in a try at least for want of a
    /// press that lands: the forecast flew them all from the body's rest. For a body that jumps as the others do that is a word on the
    /// link: its landing is narrower than the motor's rule asks (`press_plan::MIN_RUN`). Of 484 such links in 150 matches somebody got
    /// up 10 later in the match.
    pub(crate) fn no_press_lands(&self, take_off: Vec3) -> bool {
        self.route_jump
            .jump_try
            .is_some_and(|jump| (jump.take_off - take_off).length() < 0.3 && jump.none_lands && jump.pressed.is_none())
    }

    pub(super) fn follow_band_press(&mut self, feet: Vec3) {
        let Some(watch) = self.route_jump.band_watch else {
            return;
        };
        if feet.distance_xz(watch.landing) <= BAND_UP_NEAR_M && (feet.y - watch.landing.y).abs() <= BAND_UP_FLOOR_M {
            bench!(band_jumps::strict(true));
            #[cfg(test)]
            band_jumps::trace("up", self.since(watch.at), &watch, feet);
            self.route_jump.band_watch = None;
        } else if self.since(watch.at) > BAND_UP_S {
            bench!(band_jumps::strict(false));
            #[cfg(test)]
            band_jumps::trace("not up", self.since(watch.at), &watch, feet);
            self.route_jump.band_watch = None;
        }
    }

    pub(super) fn under_jump(&self, route: &mut Route, feet: Vec3) {
        let Some(jump) = self.route_jump.jump_try else {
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
}

/// [A387] The presses at each route jump no world has shown up yet, for the match: a link is the same within 0.3 m at both
/// ends (as a [`JumpTry`] is). A link retried after any time counts on, and [`JUMP_TRIES`] of them make it failed.
#[derive(Clone, Debug, Default)]
pub(super) struct LinkTries(Vec<(Vec3, Vec3, u32)>);

impl LinkTries {
    pub(super) fn of(&self, take_off: Vec3, landing: Vec3) -> u32 {
        self.0.iter().find(|&&(a, b, _)| (a - take_off).length() < 0.3 && (b - landing).length() < 0.3).map_or(0, |&(_, _, n)| n)
    }

    pub(super) fn set(&mut self, take_off: Vec3, landing: Vec3, tries: u32) {
        match self.0.iter_mut().find(|(a, b, _)| (*a - take_off).length() < 0.3 && (*b - landing).length() < 0.3) {
            Some(link) => link.2 = tries,
            None if tries > 0 => self.0.push((take_off, landing, tries)),
            None => {}
        }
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
pub(super) fn walk_jump_lands(speed: f32, before: f32, span: f32, rise: f32) -> bool {
    use super::super::jump_arc::{AIR_CONTROL_MS, Clip, Direction, TAKEOFF_FRAME};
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
