//! The route's next jump before it is pressed ([`Motor::jump_ahead`]): where it is lined up from, its run-up, and what the walk
//! does toward it.

use mapdata::Vec3;
use mapdata::grid::{SPRINT_JUMP_LOW_M, STANDING_JUMP_M};

use super::super::body::is_up;
use super::super::kin::TICK_S;
use super::super::path::{AfterLanding, GapPress, Leap, PressAim, Route, SprintPress, WalkPress};
use super::super::press_plan::CastGait;
use super::{Motor, Pose};
use super::forecast::{CastKeys, CastLink, LOCK_TICKS, PressFlyer, StoredRest};
use super::landing::LandingFrom;
use super::press::{BandTry, CARRY_S, GaveUp, JUMP_AGAIN_S, JUMP_TRIES, JumpBy, JumpTry, STILL_MS, TRY_KEPT_S, WalkUp};
#[cfg(test)]
use super::super::link_time;
#[cfg(test)]
use super::counters::{band_jumps, counts, slow_rests, sprint_gaps, sprint_jumps};

/// A jump of the route is lined up from this far before its take-off along
/// the route, metres ([`Motor::jump_ahead`]).
pub(super) const LINE_UP_FROM_M: f32 = 2.5;
/// The run-up: the jump is walked into from this far behind the take-off on
/// the jump's line, metres (or half that, or none, where the way back is
/// not clear).
pub(super) const RUN_UP_M: f32 = 0.8;

/// A sprint jump is lined up from this far before its take-off along the route, metres (the run is 2 m and the
/// take-off's lead), and walked into from this far behind the take-off on its line: a sprint from rest is at speed
/// by 2 m (the 8e rows).
pub(crate) const SPRINT_LINE_UP_FROM_M: f32 = 4.5;
pub(super) const SPRINT_RUN_UP_M: f32 = 2.0;

/// A route jump's line is kept free of side keys from this far before its take-off, metres ([`Feel::straight_jumps`]): the
/// press lead is up to 0.85 m at a walk (`JUMP_LEAD_S` x 3.5 + `PRESS_M`) and the live players press about 1 m before
/// (fx-cover, A198); 2 m is the lining up's last stretch.
pub(super) const STRAIGHT_JUMP_M: f32 = 2.0;
/// The least depth of a top the lift is tried up, metres: a 0.33 m rail head-on lifted 0 of 20 (PROVEN); 0.35 is the owner's
/// bar (LIKELY).
#[cfg(test)]
pub(crate) const LIFT_TOP_M: f32 = 0.35;
/// The least clear run before the face for a lift, metres: the box +1.00 lifted 19 of 20 from 1, 2, 3 and 4 m (PROVEN).
/// The run is walked into from [`SPRINT_RUN_UP_M`] behind the take-off where that is clear, else from this.
const LIFT_RUN_UP_M: f32 = 1.0;
/// A lift that has stood at the face this long, seconds, and is not up is given up for the jump; so is one whose sprint the
/// client no longer takes (a shot, an aim). [fix-move] PROVEN on the exe (rig_real_v3, the game's own objects, 2026-11-22): a
/// sprinting body at a face was lifted within 0.85 s at each of the 13 faces it was lifted at (S219 from 0.2 m back at its
/// tick 10, S262 on the bot's own keys at tick 17), and never later in runs of 2-3 s; S284 and S008 were held for the whole
/// run. The riser gait gives its sprint up after the same wait (`drive::RISER_LIFT_WAIT_MS`).
pub(crate) const LIFT_WAIT_S: f32 = 1.0;

/// On the jump's line: within this of it to a side, metres …
const LINED_SIDE_M: f32 = 0.3;
/// … from this far behind the run-up …
const LINED_BEHIND_M: f32 = 0.5;
/// … to this far past the take-off (a body pressed to the ledge's face is
/// about a tenth of a metre past it: the face is about the landing's cell
/// centre, `player_bots_stuck.md` §8.9).
const LINED_PAST_M: f32 = 0.15;
/// The run-up is reached this near, metres.
pub(super) const AT_RUN_UP_M: f32 = 0.3;

/// [fix-move, owner-16 row 29] A plain jump link (`Leap::Ledge`, no press stored) up to the standing jump's top
/// ([`STANDING_JUMP_M`], 0.998, PROVEN) is pressed from a stand this far before its take-off, m, the body at rest within this of
/// that point (so at leads 0-0.5 m). The exe (the game's own tick on its captured collision objects, `rig_real_v2`; owner-16
/// report 10b, class (b/c), 27 plain 0.82-0.97 m links the bots failed): the standing press at leads 0-0.5 m lands 5 of 5 at 22
/// of the 27, the walk at the cap lands at 2 of 8 leads or fewer at 16, the sprint jump at none of 10 at 21.
pub(super) const LEDGE_STAND_LEAD_M: f32 = 0.25;
/// On the jump's line it walks only facing within this of the jump's way,
/// radians (else it stands and turns) …
pub(super) const LINE_UP_GO: f32 = 0.45;
/// … and presses jump facing within this.
pub(crate) const JUMP_FACING: f32 = 0.2;

/// A walking jump pressed farther before its take-off than the usual lead ([`Route::ledge_lead`]) is walked into from this
/// much farther back than the press, metres.
const LEAD_RUN_UP_M: f32 = 0.4;
/// A body moving less than this a tick, m, is standing ([`Ahead::going`]).
const STANDING_M: f32 = 0.02;

/// A face given up and picked again within this, seconds, is counted ([`band_jumps::repicked`]).
const BAND_REPICK_S: f32 = 10.0;

/// Moving within this of the jump's way, radians, it goes the way
/// ([`Ahead::going`]).
const GOING_TURN: f32 = 0.6;

/// [press forecast, sprint pass] A sprint walk-in's press zone, m before the take-off: the builder's sprint presses, from the take-off
/// to [`mapdata::grid::gap::SPRINT_PRESS_MAX_M`] before it (`grid::gap`'s sprint press sweep: the client's sprint jump runs its
/// prepare on the ground after the press, so its presses lie up to 3 m out).
pub(super) const SPRINT_PASS_ZONE: (f32, f32) = (0.0, mapdata::grid::gap::SPRINT_PRESS_MAX_M);
/// [press forecast, sprint pass] Minimum horizontal span, m, of a level, rising, or shallow-drop gap link that tries a sprint
/// walk-in before falling back to a walk-in or rest ([`CastLink::pass`]). Steep drops (`rise < WIDE_GAP_MIN_RISE_M`) carry
/// far enough on a walking jump and stay on `CastGait::Walk`.
const WIDE_GAP_SPRINT_M: f32 = 2.2;
const WIDE_GAP_MIN_RISE_M: f32 = -1.0;

/// [press forecast] A forecast press's run-up point, m before the take-off, for its lock `lock_from`: [`CAST_RUN_UP_M`] behind it,
/// within the line-up's reach.
fn cast_run_up_m(lock_from: f32) -> f32 {
    (lock_from + CAST_RUN_UP_M).min(SPRINT_LINE_UP_FROM_M - AT_RUN_UP_M - LINED_BEHIND_M)
}
/// [press forecast, sprint pass] Minimum clear run-up behind the take-off, m, for the `stored_sprint_zone` fallback when
/// the full `SPRINT_PASS_ZONE` run-up is blocked: the stored lead plus [`mapdata::grid::gap::SPRINT_RUN_UP_M`], never exceeding
/// [`cast_run_up_m`]. Avoids clamping both full and stored run-ups to 3.70 m on shorter balconies.
fn stored_sprint_run_up_m(most: f32, stored_lock: f32) -> f32 {
    (most + mapdata::grid::gap::SPRINT_RUN_UP_M).min(cast_run_up_m(stored_lock))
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

/// [press forecast] The walk onto the press's line aims this far ahead along it, m (a 0.2 m offset closes in about 0.3 s at the cap).
const LINE_CONVERGE_M: f32 = 1.0;
/// [press forecast] A body off the line before the lock aims at least this many times its distance off it ahead along it (the
/// pursuit's look-ahead): it meets the line at under 27 degrees (atan 1/2), so its turn at the cap is made before it crosses.
const CAST_PURSUIT_SIDES: f32 = 2.0;

/// What a lining up is for ([`Motor::lining`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Lining {
    /// No jump of the route ahead.
    #[default]
    No,
    /// A walking jump: no crouch, no sprint.
    Walk,
    /// A sprint jump (a sprint ledge or a sprint gap link) under [`Feel::band_jump_gate`]: it is run up to at a sprint.
    Sprint,
}

/// What the jump ahead asks of this tick's walk ([`Motor::jump_ahead`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct Ahead {
    /// The point to walk toward.
    pub(super) aim: Vec3,
    /// On the jump's line (or in the jump): walk only facing its way, and
    /// press near the take-off.
    pub(super) lined: bool,
    /// The jump's way, unit (map x/z).
    pub(super) way: [f32; 2],
    /// How far before the take-off along the way the feet are.
    pub(super) before: f32,
    /// How far the feet are off the jump's line (the take-off's line along the way) to either side, metres.
    pub(super) side: f32,
    /// Not moving against the jump's way (since the last tick: standing,
    /// or within [`GOING_TURN`] of it).
    pub(super) going: bool,
    /// Given up on, or refused ([`JumpEnd`]).
    pub(super) end: Option<JumpEnd>,
    /// [A386] A slow press's body stands (no move key) to come to rest at its run-up point ([`WalkUp::ToRest`]).
    pub(super) stand: bool,
    /// [A386] The landing is let go on ([`Stay`]): a gap or rim link whose route goes on off the landing's top.
    pub(super) let_go: bool,
    /// How it is pressed.
    pub(super) leap: Leap,
    /// How the face is approached.
    pub(super) approach: Approach,
    /// The jump's rise, metres; over [`WALK_JUMP_TOP_M`] only the sprint jump gets up ([`Feel::band_jump_gate`]).
    pub(super) rise: f32,
    /// How far the take-off is above the feet, metres (under them: below 0); a body on the take-off's floor reads about 0.
    pub(super) take_off_above: f32,
    /// A walking jump up a short top is pressed this far before the take-off ([`Route::ledge_lead`]); 0 is the usual lead.
    pub(super) lead_m: f32,
    /// [A347a] The latest press of a walking jump onto a short top, metres before the take-off (`Route::ledge_least`); 0 for none.
    pub(super) least_m: f32,
    /// The run-up walked into the jump from, metres behind the take-off; 0: none is clear (pressed from where it stands).
    pub(super) run_up: f32,
    /// From the take-off to the landing, flat, metres.
    pub(super) span: f32,
    /// [press forecast] This tick's keys as the forecast press has them ([`Motor::cast_tick`]); none: pressed as before.
    pub(super) cast: Option<CastKeys>,
}

impl Ahead {
    /// Whether the landing is out of reach of a press from where the feet are: the feet under the take-off and the landing
    /// above them by more than `reach`, the most the jump the press makes rises (the client's jump rises from where it is
    /// pressed, PROVEN, the jump study).
    pub(super) fn out_of_reach(&self, reach: f32) -> bool {
        under_reach(self.leap, self.take_off_above, self.take_off_above + self.rise, reach)
    }

    /// The turn off the jump's way a press is made within, radians: a flown press's tested turn ([`FlownWindow::TURN_RAD`]),
    /// else [`JUMP_FACING`].
    pub(super) fn press_facing(&self) -> f32 {
        if self.leap.flown() { FlownWindow::TURN_RAD } else { JUMP_FACING }
    }

    /// [map 91] Whether a body on the jump's line `still` off its way walks: within [`LINE_UP_GO`]; a press from a stand (a slow
    /// gap press with no walk-up steps, `WalkPress::Slow(0)`) only within its press's own facing ([`Self::press_facing`]), so
    /// the walk starts on the tick of the press: the body at rest, the jump with forward held, as the grid flew it (the
    /// exe's stand presses). A walk started within [`LINE_UP_GO`] carried the body out of the press's window while it still
    /// turned (Mamayev Kurgan's rise: at rest 0.31 m before the take-off, facing within the press's turn at 0.23 m and 1.1 m/s,
    /// off the stored leads, backed off).
    pub(super) fn walks_lined(&self, still: f32) -> bool {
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
    pub(super) fn at_press_point(&self) -> bool {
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

/// [A386] The height band of a flown press's run-up: the flyer's run-up ends with the feet within this of the press point's
/// height, which is the take-off's (`controller::jump::run_up` / `run_up_slow`'s own test, `jump::press_point`), metres.
pub(super) const FLOWN_RUN_UP_HEIGHT_M: f32 = 0.35;

/// [A386 R83/R94] The line a press is lined up and pressed along, as the grid flew it: its origin and its way (flat, unit). A
/// straight press's is the link's take-off and way. An aimed one ([`PressAim`]) is pressed at the flight's press point
/// (`controller::jump::press_point`: `lead` back along the link's way and `side` to its right) and run up along the heading, the
/// way turned `turn` counter-clockwise. The origin is then the point `lead` on along the heading from the press point, so a point
/// `m` back from it along the heading is the flight's run-up at `m`, and its press is at `lead`. The flyer's neighbourhood
/// ([`FlownWindow`]) is scored around this press, so the window is measured on this line too.
pub(super) fn aimed_line(take_off: Vec3, way: [f32; 2], leap: Leap) -> (Vec3, [f32; 2]) {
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
pub(super) struct FlownWindow;

impl FlownWindow {
    /// The lead earlier or later: the largest of `jump::NEIGHBOUR_LEADS_M`, metres.
    pub(super) const LEAD_M: f32 = max_abs(mapdata::controller::jump::NEIGHBOUR_LEADS_M);
    /// The line moved to either side (`jump::NEIGHBOUR_SIDE_M`), metres.
    pub(super) const SIDE_M: f32 = mapdata::controller::jump::NEIGHBOUR_SIDE_M;
    /// The heading turned either way about the press (`jump::NEIGHBOUR_TURN_RAD`), radians.
    pub(super) const TURN_RAD: f32 = mapdata::controller::jump::NEIGHBOUR_TURN_RAD;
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

/// [loops] How far a body walking at `speed` m/s goes after every key is let go on this tick's decision, m: one step more on the
/// keys held before (the client's step ending at an input's stamp answers the input before it, `kin.rs` `StepInput::Previous`,
/// PROVEN; [`super::walk_off`]'s let-go), then the client's stop blend, 1 - k/6 of the last step over 6 steps
/// (`drop_check::released_rest`, the rig's `tapN` rows A1b was measured by): (5 + 4 + 3 + 2 + 1) / 6 of a step, which is
/// `jump::blend_steps_m(speed, 5)`. 0.61 m from the walk cap's 3.5 m/s, three times [`FlownWindow::LEAD_M`].
pub(super) fn let_go_travel_m(speed: f32) -> f32 {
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
pub(super) fn rest_in_window(run_up: f32, at: impl Fn(f32) -> Vec3, rest_near: &impl Fn(Vec3) -> bool, clear: &impl Fn(Vec3) -> bool) -> Option<Vec3> {
    let steps = (REST_SEARCH_M / REST_SEARCH_STEP_M).round() as i32;
    (1..=steps)
        .flat_map(|k| [-k, k])
        .map(|k| run_up + k as f32 * REST_SEARCH_STEP_M)
        .filter(|&m| m >= 0.0)
        .map(at)
        .find(|&p| rest_near(p) && clear(p))
}

/// [A386] Why the motor leaves a route's jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum JumpEnd {
    /// Given up after [`JUMP_TRIES`] presses: the take-off ([`Walked::JumpFailed`]).
    Failed(Vec3),
    /// A sprint link the client refuses now, with no walking press: the take-off ([`Walked::JumpRefused`]).
    Refused(Vec3),
}

/// How the body approaches the face of a jump link: one of these, never a mixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Approach {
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
    pub(super) fn sprints(self) -> bool {
        !matches!(self, Approach::Walk | Approach::Stand)
    }

}

impl Motor {
    /// Whether this tick's body is on a route jump's line ([`Feel::straight_jumps`]): lined up for it within
    /// [`STRAIGHT_JUMP_M`] of its take-off, or in a route jump pressed within [`CARRY_S`]. A side key then turns the jump
    /// off its way: the client's jump goes the way of the keys at the press, and the air control follows the keys after it
    /// (`get_air_control_vector` 0x2D7990).
    pub(crate) fn on_jump_line(&self) -> bool {
        self.decision.jump_line.is_some_and(|before| before <= STRAIGHT_JUMP_M)
            || self.decision.jump == Some(JumpBy::Route)
            || self.landing.last_press.is_some_and(|press| press.from == LandingFrom::Jump && self.since(press.at) < CARRY_S)
    }

    /// Whether this tick's walk lines up for a jump of the route, or is in
    /// one ([`Motor::jump_ahead`]): no crouch then.
    pub(crate) fn lining_up(&self) -> bool {
        self.decision.lining != Lining::No
    }

    /// [#2081] Tests: a walking jump's line-up under way.
    #[cfg(test)]
    pub(crate) fn test_line_up(&mut self) {
        self.decision.lining = Lining::Walk;
    }

    /// Tests: the route jump from `take_off` to `landing` given up, its tries spent for the match.
    #[cfg(test)]
    pub(crate) fn test_spend_jump(&mut self, take_off: Vec3, landing: Vec3) {
        self.route_jump.link_tries.set(take_off, landing, JUMP_TRIES);
        self.route_jump.jump_try = None;
    }

    /// Tests: on a jump's straight line within [`STRAIGHT_JUMP_M`] ([`Self::on_jump_line`]).
    #[cfg(test)]
    pub(crate) fn test_on_jump_line(&mut self) {
        self.decision.jump_line = Some(0.5);
    }

    /// Whether this tick's lining up for a jump keeps the sprint (a sprint ledge under [`Feel::band_jump_gate`], or [sprint
    /// pass] a forecast press's sprint walk-in this tick): the driver lets go of it for a walking jump's lining up, but a sprint
    /// jump is run up to at a sprint.
    pub(crate) fn keeps_sprint(&self) -> bool {
        self.decision.lining == Lining::Sprint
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
    pub(super) fn jump_ahead(
        &mut self,
        route: &Route,
        pose: &Pose,
        s: f32,
        clear: &impl Fn(Vec3) -> bool,
        flyer: Option<&mut dyn PressFlyer>,
    ) -> Option<Ahead> {
        let next = route.next_jump(s);
        bench!(if next.is_none() {
            self.timing.links.lost(link_time::Lost::NoJump)
        });
        let (k, before_route) = next?;
        let points = route.points();
        let (take_off, landing) = (points[k - 1].at, points[k].at);
        let flown = points[k].jump.unwrap_or(Leap::Ledge);
        // [A386] A sprint link the client would play no sprint jump on now ([`Self::sprint_refused`]) is pressed by its walking
        // press (A385-FORMAT §5); with none it is refused ([`JumpEnd::Refused`]) while the refusal lasts.
        let refused = matches!(flown, Leap::SprintGap(_)) && self.sprint_refused(pose);
        let leap = match flown {
            Leap::SprintGap(sprint) if refused => sprint.walk.map_or(flown, Leap::Gap),
            leap => leap,
        };
        let refused = refused && matches!(leap, Leap::SprintGap(_));
        let sprint_ledge = route.sprint_ledge(k);
        let sprint_gap = matches!(leap, Leap::SprintGap(_));
        let sprint = sprint_ledge || sprint_gap;
        let band = sprint_ledge;
        // [fix-move, owner-16 row 29] A plain jump link (no press stored) up to the standing jump's top, walked to: pressed from a
        // stand at its lead ([`LEDGE_STAND_LEAD_M`]), as the slow press of A386 is (rest at the point, then the press).
        let stand_ledge = matches!(leap, Leap::Ledge)
            && !sprint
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
        // forecast ([`PressFlyer`]); lined up from as far as a sprint jump, so its lock is [`LOCK_TICKS`] before the zone
        // and its run-up behind that.
        let flyer = flyer.filter(|flyer| flyer.ready() && matches!(leap, Leap::Gap(_)) && !sprint);
        if before_route > if sprint || flyer.is_some() { SPRINT_LINE_UP_FROM_M } else { LINE_UP_FROM_M } {
            bench!(self.timing.links.lost(link_time::Lost::Far));
            return None;
        }
        // [retarget] The line the grid flew the press along (`Leap::press_way`): its stored grid way where the link's landing
        // lies off it, else the take-off to the landing. Everything after (the line-up, the press point, the gate, the window,
        // the log) is measured on it.
        let way = leap.press_way(take_off, landing)?;
        let feet = pose.feet;
        if is_up(feet, take_off, landing) {
            if sprint_ledge
                && let Some(t) = self.route_jump.jump_try.as_mut()
                && t.tries > 0
                && !t.sprint_counted
                && (t.take_off - take_off).length() < 0.3
                && (t.landing - landing).length() < 0.3
            {
                t.sprint_counted = true;
                bench!(sprint_jumps::up(landing.y - take_off.y));
                bench!(band_jumps::face(take_off, landing.y - take_off.y, band_jumps::Event::Up));
            }
            if sprint_gap
                && let Some(t) = self.route_jump.jump_try.as_mut()
                && t.tries > 0
                && !t.sprint_counted
                && (t.take_off - take_off).length() < 0.3
                && (t.landing - landing).length() < 0.3
            {
                t.sprint_counted = true;
                bench!(sprint_gaps::across());
            }
            #[cfg(test)]
            if let Some(t) = self.route_jump.jump_try.as_mut()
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
            bench!(sprint_gaps::refused());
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
        };
        let mut jump = match self.route_jump.jump_try {
            Some(t) if same(&t) => t,
            _ => JumpTry {
                take_off,
                landing,
                tries: self.route_jump.link_tries.of(take_off, landing),
                pressed: None,
                back: false,
                #[cfg(test)]
                counted: false,
                sprint_counted: false,
                band: BandTry::Approaching,
                faced: false,
                walk_up: WalkUp::ToRest,
                wait: None,
                hold: None,
                none_lands: false,
            },
        };
        let in_the_air = jump.pressed.is_some_and(|at| self.since(at) < CARRY_S);
        self.decision.lining = if sprint_ledge || sprint_gap { Lining::Sprint } else { Lining::Walk };
        if band && jump.tries == 0 && jump.band == BandTry::Approaching
            && let Some(gave_up) = self.route_jump.band_gave_up
            && (gave_up.take_off - take_off).length() < 0.3
            && self.since(gave_up.at) < BAND_REPICK_S
        {
            bench!(band_jumps::repicked());
            self.route_jump.band_gave_up = None;
        }
        if jump.tries >= JUMP_TRIES && !in_the_air {
            if sprint_ledge && !jump.sprint_counted {
                jump.sprint_counted = true;
                bench!(sprint_jumps::gave_up(landing.y - take_off.y));
                bench!(band_jumps::face(take_off, landing.y - take_off.y, band_jumps::Event::GaveUp));
                if band {
                    self.route_jump.band_gave_up = Some(GaveUp { take_off, at: self.decision.clock });
                }
            }
            if sprint_gap && !jump.sprint_counted {
                jump.sprint_counted = true;
                bench!(sprint_gaps::gave_up());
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
            if sprint { SPRINT_JUMP_LOW_M } else { STANDING_JUMP_M },
        );
        // A running body keeps its sprint into a walking jump up a deep top: the sprint jump carries it up and on.
        let through = pose.gait.runs()
            && !pose.no_jump
            && pose.sprint_block.is_none()
            && leap == Leap::Ledge
            && route.ledge_top(k).is_some_and(|depth| depth >= mapdata::grid::SPRINT_TOP_M)
            && clear(at(SPRINT_RUN_UP_M));
        let sprint = sprint || through;
        if through {
            self.decision.lining = Lining::Sprint;
        }
        // A gap link is pressed at its own point: the run-up starts
        // [`mapdata::grid::gap::GAP_RUN_UP_M`] behind it, or the jump is
        // walked into from wherever the line is clear (it presses there).
        let run_up = match leap {
            Leap::Ledge | Leap::SprintLedge if through => {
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
                    bench!(band_jumps::no_run_up());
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
        let may_sprint = !self.sprint_refused(pose) && !self.route_jump.carrying;
        let learned = flyer.as_deref().map(|flyer| flyer.learned(take_off, landing, pose.walk_cap.ms())).unwrap_or_default();
        let cast_zone = forecast_here.then(|| {
            let lead = match leap {
                Leap::Gap(press) => press.lead.metres(),
                Leap::SprintGap(press) => press.lead.metres(),
                _ => 0.0,
            };
            let (least, most) = leap.window().map_or((lead, lead), |window| window.lead_m);
            let cap = pose.walk_cap.ms();
            let sprint_ms = mapdata::controller::jump::Flight { cap, dy: 0.0 }.sprint_ms();
            let rise = landing.y - take_off.y;
            let span = take_off.distance_xz(landing);
            let wide_gap = span >= WIDE_GAP_SPRINT_M && rise >= WIDE_GAP_MIN_RISE_M;
            let walk_zone = ((least - ZONE_NEAR_SLACK_M).max(0.0), most + cap * ZONE_LAG_S + ZONE_FAR_EXTRA_M);
            let full_lock = SPRINT_PASS_ZONE.1 + LOCK_TICKS as f32 * sprint_ms * TICK_S;
            let full_run_up = cast_run_up_m(full_lock);
            let (sprint_zone, sprint_clear, sprint_run_up) = if clear(at(full_run_up)) {
                (SPRINT_PASS_ZONE, true, full_run_up)
            } else if rise > STANDING_JUMP_M || wide_gap {
                let far = (most + sprint_ms * ZONE_LAG_S + ZONE_FAR_EXTRA_M).min(SPRINT_PASS_ZONE.1);
                let stored_sprint_zone = ((least - ZONE_NEAR_SLACK_M).clamp(0.0, far), far);
                let stored_lock = stored_sprint_zone.1 + LOCK_TICKS as f32 * sprint_ms * TICK_S;
                let max_stored = cast_run_up_m(stored_lock);
                let min_stored = stored_sprint_run_up_m(most, stored_lock);
                let best_run_up = [max_stored, (most + SPRINT_RUN_UP_M).min(max_stored), min_stored]
                    .into_iter()
                    .find(|&m| clear(at(m)));
                (stored_sprint_zone, best_run_up.is_some(), best_run_up.unwrap_or(min_stored))
            } else {
                (SPRINT_PASS_ZONE, false, full_run_up)
            };
            let may_sprint = may_sprint && sprint_clear;
            let (gait, zone, pace) = CastLink::pass(rise, wide_gap, may_sprint, learned, walk_zone, sprint_zone, cap);
            (zone, zone.1 + LOCK_TICKS as f32 * pace * TICK_S, cap, gait, pace, sprint_run_up)
        });
        let run_up = match cast_zone {
            Some((_, _, _, CastGait::Sprint, _, sprint_run_up)) => {
                if clear(at(sprint_run_up)) { sprint_run_up } else { run_up }
            }
            Some((_, lock_from, ..)) => {
                let m = cast_run_up_m(lock_from);
                if clear(at(m)) { m } else { run_up }
            }
            None => run_up,
        };
        let (dx, dz) = (feet.x - line_from.x, feet.z - line_from.z);
        let along = dx * way[0] + dz * way[1];
        let side = (dx * way[1] - dz * way[0]).abs();
        let on_line =
            !under && side <= LINED_SIDE_M && along <= LINED_PAST_M && along >= -(run_up + LINED_BEHIND_M);
        #[cfg(test)]
        if jump.back && !in_the_air {
            self.timing.links.backing();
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
        #[cfg(test)]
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
            (Some(flyer), Some((zone, lock_from, cap, gait, pace, _))) => {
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
                    may_press: !pose.no_jump && !self.route_jump.carrying && jump.pressed.is_none_or(|at| self.since(at) >= JUMP_AGAIN_S.max(CARRY_S)),
                    after: match leap {
                        Leap::SprintGap(SprintPress { after: AfterLanding::Held { steps }, .. }) if gait == CastGait::Sprint => {
                            super::super::body::AfterLanding::Held { steps }
                        }
                        _ if let_go => super::super::body::AfterLanding::Hold,
                        _ => super::super::body::AfterLanding::WalkOn,
                    },
                    takeoff: match leap {
                        Leap::Gap(GapPress { lead, walk: WalkPress::Slow(steps), share, .. })
                            if share != mapdata::Share::UNFLOWN =>
                        {
                            Some(StoredRest {
                                lead: lead.metres() + mapdata::controller::jump::blend_steps_m(cap, steps),
                                steps: u32::from(steps),
                            })
                        }
                        // Unflown synthetic `stand_ledge` links, walk-cap presses, and non-forecast links have no stored rest.
                        Leap::Gap(_) | Leap::Ledge | Leap::SprintLedge | Leap::SprintGap(_) => None,
                    },
                };
                Some(self.cast_tick(&mut jump, &link, pose, flyer))
            }
            _ => {
                self.forecast.cast = None;
                None
            }
        };
        self.forecast.cast_keys = cast;
        let stand = match cast {
            Some(cast) => matches!(cast, CastKeys::Stand | CastKeys::Hold),
            None => stand,
        };
        // A sprint gap link is lined up only over its last metres: the run before it follows the route and may turn onto
        // the jump's way (the run along a rail, the jump across it).
        let lined = in_the_air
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
            .hops.trail
            .back()
            .filter(|&&(at, _)| self.decision.clock.wrapping_sub(at) <= 1)
            .is_none_or(|&(_, before)| {
                let (mx, mz) = (feet.x - before.x, feet.z - before.z);
                let moved = mx.hypot(mz);
                moved < STANDING_M || mx * way[0] + mz * way[1] >= GOING_TURN.cos() * moved
            });
        self.keep_try(jump);
        #[cfg(test)]
        {
            let kind = match leap {
                Leap::Ledge if through => link_time::Kind::Through,
                Leap::Ledge => link_time::Kind::Walking,
                Leap::SprintLedge => link_time::Kind::SprintBand,
                Leap::SprintGap(_) => link_time::Kind::SprintGap,
                Leap::Gap(_) => link_time::Kind::Gap,
            };
            let top = route.ledge_top(k);
            self.timing.links.begin(self.decision.clock, link_time::Link { kind, take_off, landing, top }, feet, pose.speed);
        }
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
            approach: if stand_ledge {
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
}
