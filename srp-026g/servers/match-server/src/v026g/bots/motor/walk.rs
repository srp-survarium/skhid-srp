//! The walk of a route, one tick ([`Motor::walk`], [`Motor::walk_aiming`], both `walk_route`): its arrival at the end, the
//! sprint's gates and the stamina bar it goes by, and the route's planned drops and walk-offs.

use mapdata::Vec3;

use super::super::encode::Decision;
use super::super::kin::{wrap, yaw_of};
use super::super::path::{Leap, Route};
use super::super::press_plan::CastGait;
use super::super::rng::Rng;
use super::{Footing, Gait, Motor, Pose, Walked};
use super::forecast::{CastKeys, LOCK_SIDE_M, PressFlyer};
use super::jump_ahead::{Ahead, JumpEnd, LINE_UP_GO, SPRINT_RUN_UP_M};
use super::keys::forward_set;
use super::landing::{LandingFrom, LandingWatch, Stay};
use super::steer::LaneAim;
use crate::v026g::drive::key;
#[cfg(test)]
use super::super::link_time;
#[cfg(test)]
use super::super::kin::TICK_S;
#[cfg(test)]
use super::counters::drop_walks;

/// [A416] The way within this of the view is a W, W+A or W+D key set ([`Motor::pick_keys`]'s nearest sector 0 or 1): 67.5 degrees.
const SPRINT_KEYS_RAD: f32 = 3.0 * std::f32::consts::FRAC_PI_8;

/// The sprint is let go of this far before the edge of a planned drop, metres (`Feel::drop_walk`): 0.6 s of a sprint.
const DROP_WALK_AHEAD_M: f32 = 3.0;
/// A drop crossed at a sprint is watched this long for a hard fall (`stuck::HARD_FALL_M`), seconds.
const DROP_SPRINTED_WATCH_S: f32 = 4.0;
/// A release of the sprint before a planned drop is followed this long, seconds, for the sprint to come back.
const DROP_RELEASE_WATCH_S: f32 = 10.0;

/// A release of the sprint before a planned drop, from its first tick till the sprint is back (the trace of #671).
#[derive(Clone, Copy, Debug)]
pub(super) struct Release {
    start: u32,
    /// How far along the route the drop's edge was at the start, metres.
    #[cfg(test)]
    dist: f32,
    edge: Option<Edge>,
}

/// The edge of a release's drop, once crossed: the tick, the height there and at the tick before, and the tick the
/// body landed (the height steady again, 0.5 m or more down).
#[derive(Clone, Copy, Debug)]
struct Edge {
    #[cfg(test)]
    at: u32,
    y: f32,
    last_y: f32,
    landed: Option<u32>,
}

/// A jump of the route this far on or nearer is priced by the bar ([`Motor::sprint_by_the_bar`]), metres.
const STAMINA_LOOKAHEAD_M: f32 = 40.0;
/// A bar at this or under is empty for the sprint: let go before the lockout, units.
const STAMINA_TIRED_AT: f32 = 3.0;

/// A route's end higher than the feet by more than this is not arrived at
/// (the end up a ledge: it is jumped to), metres.
pub(crate) const ARRIVE_BELOW_M: f32 = 0.5;
/// An exact spot's route end ([`Motor::exact_end`]) lower than the feet by
/// more than this is not arrived at (the bot is over it: on an overhang, a
/// box top, the top of a drop; it walks on by the route), metres. GUESS:
/// over a step or stair's rise the grid walks, under a storey. Collect's
/// Fetch→Take uses the same rule. Cologne CG-17: a bot on the overhang over
/// battery 2's stand was "there". Every route's end at first: the batt
/// bench's stuck rose +1.5 to +2.7 (about 2 SE) for it.
pub(crate) const ARRIVE_ABOVE_M: f32 = 0.6;
/// [T3] Any route's end lower than the feet by more than this is not arrived at (the feet on another floor over it: the top of
/// a drop down to it, an overhang), metres: the spot suite's own height for a goal reached. The 887 final round's timeouts
/// "stops at the top" (S023, S039, S248, S279, S341, S206, S045) ended within 1 m across of the goal and 1.3-5.7 m over it,
/// "arrived" at the drop's take-off with the drop not walked. An exact spot's end keeps [`ARRIVE_ABOVE_M`].
pub(crate) const ARRIVE_OVER_M: f32 = 1.0;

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
/// [`Motor::end_arrival`]'s rule, for a route end `end` with `left_m` metres of the route left to it and the feet at `feet`:
/// short when neither the route left nor the feet across are within `radius`, or the end is more than `below` over the feet;
/// over when the feet are more than `over_max` over the end; arrived otherwise.
fn end_arrival_at(left_m: f32, feet: Vec3, end: Vec3, radius: f32, below: f32, over_max: f32) -> EndArrival {
    let over = feet.y - end.y;
    if !(left_m <= radius || feet.distance_xz(end) <= radius) || end.y - feet.y > below {
        EndArrival::Short
    } else if over > over_max {
        EndArrival::Over(over)
    } else {
        EndArrival::Arrived
    }
}

/// [OB2 pit entry] Whether the motor ends a walk to the exact spot `end` with its exact end `radius`
/// ([`Motor::exact_end`]) where the feet are at `feet`, `left_m` metres of the route left: [`Motor::end_arrival`]'s own rule
/// ([`end_arrival_at`]) for a route whose last leg is no jump ([`ARRIVE_BELOW_M`], [`ARRIVE_ABOVE_M`]). A play that asks for
/// the spot (collect's fetch of a zone take's entry) asks this, so it and the motor agree on where the walk ends.
pub(crate) fn exact_end_arrived(left_m: f32, feet: Vec3, end: Vec3, radius: f32) -> bool {
    end_arrival_at(left_m, feet, end, radius, ARRIVE_BELOW_M, ARRIVE_ABOVE_M) == EndArrival::Arrived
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
pub(super) const LOW_AHEAD_M: f32 = 1.0;

/// How the view behaves while [`Motor::walk_route`] walks a route: along the course (optionally offset to a lane),
/// or held toward an external aim `(yaw, pitch)`.
enum WalkView<'a> {
    Course { lane: Option<LaneAim<'a>> },
    Aim((f32, f32)),
}

impl Motor {
    /// The decision of one tick that walks the route from `pose`. `off_m`:
    /// how far off the route the caller lets the body be before it plans
    /// again; `clear(point)`: whether the body walks to `point` in a line.
    #[cfg(test)]
    pub(crate) fn walk(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
    ) -> (Decision, Walked) {
        self.walk_in_lane(route, pose, off_m, clear, None)
    }

    /// [`Self::walk`] on a lane (A175, `spacing.lane`): the point the walk steers at is moved sideways by `lane.offset_m` where that is safe, else it is the route's own.
    #[cfg(test)]
    pub(super) fn walk_in_lane(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
        lane: Option<LaneAim<'_>>,
    ) -> (Decision, Walked) {
        self.walk_with(route, pose, off_m, clear, lane, None)
    }

    /// [`Self::walk_in_lane`] with the body model to ask when to press a route jump ([`PressFlyer`]).
    pub(crate) fn walk_with(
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
        if self.drops.last_s.replace(s).is_some_and(|before| route.left_drop_edge(before, s)) {
            self.landing.last_press = Some(LandingWatch { at: self.decision.clock, counted: false, from: LandingFrom::Drop });
            if self.gait.sprinting {
                self.drops.sprinted_drop = Some((self.decision.clock, pose.feet.y));
            }
            if let Some(release) = self.drops.release.as_mut()
                && release.edge.is_none()
            {
                release.edge = Some(Edge {
                    #[cfg(test)]
                    at: self.decision.clock,
                    y: pose.feet.y,
                    last_y: pose.feet.y,
                    landed: None,
                });
                bench!(drop_walks::edge_after(self.decision.clock.wrapping_sub(release.start) as f32 * TICK_S, release.dist));
            }
        }
        if let Some(edge) = self.drops.release.as_mut().and_then(|release| release.edge.as_mut()) {
            if edge.landed.is_none() && edge.y - pose.feet.y >= 0.5 && (edge.last_y - pose.feet.y).abs() < 0.03 {
                edge.landed = Some(self.decision.clock);
            }
            edge.last_y = pose.feet.y;
        }
        if let Some((at, y)) = self.drops.sprinted_drop {
            if y - pose.feet.y >= super::super::stuck::HARD_FALL_M {
                self.drops.sprinted_drop = None;
                bench!(drop_walks::hard_fall_sprinted());
            } else if self.since(at) > DROP_SPRINTED_WATCH_S {
                self.drops.sprinted_drop = None;
            }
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
        self.forecast.cast_keys = None;
        self.view.look = None;
        self.steering.lane_use = super::super::apart::LaneUse::Idle;
        if matches!(view, WalkView::Aim(_)) {
            self.gait.facing_ticks = 0;
        }
        self.under_jump(route, pose.feet);
        self.follow_band_press(pose.feet);
        bench!(self.timing.links.tick(self.decision.clock, pose.feet, pose.speed, self.timing.link_why));
        route.set_below_walk(self.feel.off_walk_below_m);
        let (s, off) = route.progress(pose.feet);
        self.track_drop_edge(route, pose, s);
        match self.end_arrival(route, s, pose.feet) {
            EndArrival::Arrived => {
                self.gait.walking = false;
                self.gait.sprinting = false;
                let turn = match view {
                    WalkView::Course { .. } => self.turn_toward(pose, pose.yaw, 0.0),
                    WalkView::Aim((yaw, pitch)) => self.aim_toward(pose, yaw, pitch),
                };
                return (Decision { keys: 0, turn }, Walked::Arrived);
            }
            EndArrival::Over(over) => self.steering.over_end = Some((route.end(), over)),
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
        self.decision.jump_line = jump.filter(|jump| jump.lined).map(|jump| jump.before);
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
                let sway = if jump.is_some() || self.steering.precise.holds_line() { 0.0 } else { self.sway() };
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
                    self.gait.walking = false;
                } else if let Some(jump) = lined_jump {
                    self.gait.walking = jump.walks_lined(still);
                } else if self.gait.walking && still > self.feel.stop_turn {
                    self.gait.walking = false;
                } else if !self.gait.walking && still < self.feel.go_turn {
                    self.gait.walking = true;
                }
                // [S5] Off a thin top's rest bar a stop slides the body off (F2): it walks on toward the line while it turns.
                if !lined && !self.gait.walking && self.steering.precise.line().is_some_and(|(line, _)| !line.may_stop(pose.feet)) {
                    super::super::precise::counts::add(super::super::precise::counts::Slot::WalkedOn);
                    self.gait.walking = true;
                }
                bench!(self.update_link_why(jump, pose, lined));
                let low = self.sprint_gate(route, pose, s, jump, still <= SPRINT_KEYS_RAD);
                self.activate_lined_sprint(jump, pose, still);
                // [F5] The key trace's steering of this tick (decides nothing).
                self.steering.steer = Some((self.decision.clock, super::super::key_sources::Steer {
                    heading,
                    yaw: wrap(pose.yaw + turn.0),
                    relative,
                    target,
                    dist: target.distance_xz(pose.feet),
                    s,
                    leg: route.segment(),
                    walking: self.gait.walking,
                    aimed: false,
                    lined,
                    source: steer_source,
                }));
                let mut keys = 0;
                if self.gait.walking {
                    // A jump's line is walked facing its way, forward only; any
                    // other walk by the key set nearest the way to go.
                    keys |= if lined {
                        self.key_pick.key_hold = None;
                        key::FORWARD
                    } else {
                        self.pick_keys(relative, pose.floor)
                    };
                    if self.gait.sprinting {
                        keys |= key::SPRINT;
                    }
                    if low {
                        keys |= key::CROUCH;
                    }
                } else {
                    self.key_pick.key_hold = None;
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
                    self.gait.walking = false;
                    self.key_pick.key_hold = None;
                    keys = 0;
                } else if let Some(jump) = lined_jump {
                    self.gait.walking = jump.walks_lined(still);
                    self.key_pick.key_hold = None;
                    keys = if self.gait.walking { key::FORWARD } else { 0 };
                } else {
                    self.gait.walking = true;
                    // The set nearest the way to go, and the other nearest in
                    // proportion ([`Motor::pick_keys`]): no steady bias.
                    keys = self.pick_keys(relative, pose.floor);
                }
                bench!(self.update_link_why(jump, pose, lined));
                // [F5] The key trace's steering of this tick (decides nothing).
                self.steering.steer = Some((self.decision.clock, super::super::key_sources::Steer {
                    heading,
                    yaw: wrap(pose.yaw + turn.0),
                    relative,
                    target,
                    dist: target.distance_xz(pose.feet),
                    s,
                    leg: route.segment(),
                    walking: self.gait.walking,
                    aimed: true,
                    lined,
                    source: steer_source,
                }));
                if lined {
                    // On a jump's line the view faces the jump's way with forward held alone, so a sprint jump runs
                    // identically to a course walk unless the client actually blocks sprint (`pose.sprint_block`).
                    self.sprint_gate(route, pose, s, jump, self.gait.walking && still <= SPRINT_KEYS_RAD);
                    self.activate_lined_sprint(jump, pose, still);
                    if self.gait.sprinting && self.gait.walking {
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
                    let low = self.sprint_gate(route, pose, s, jump, self.gait.walking && forward_set(keys));
                    if self.gait.sprinting && self.gait.walking && forward_set(keys) {
                        keys |= key::SPRINT;
                    }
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
                        self.bar.tired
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
                    self.gait.sprinting = gait == CastGait::Sprint;
                    keys = gait.keys() | (keys & key::JUMP);
                    if gait == CastGait::Sprint {
                        self.keep_cast_sprint();
                    }
                }
                Some(CastKeys::Stand | CastKeys::Hold) => {
                    self.gait.sprinting = false;
                    keys = 0;
                }
                // [take-off rest] A tap's move key alone: no jump, no sprint ([`CastState::Placing`]).
                Some(CastKeys::Tap(tap)) => {
                    self.gait.sprinting = false;
                    keys = tap;
                }
                Some(CastKeys::Line(CastGait::Sprint)) if keys & key::FORWARD != 0 => {
                    self.gait.sprinting = true;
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
        if !self.letting_go()
            && let Some(brake) = self.landing_brake(route, pose, s, &clear)
        {
            keys = (keys & !(key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT)) | brake;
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

    /// A sprint jump is walked into at a sprint, on its line and facing its way, unless the bar is spent: a tired body
    /// walks (the keys held through a lockout lengthen it, and the bar comes back walking).
    fn activate_lined_sprint(&mut self, jump: Option<Ahead>, pose: &Pose, still: f32) {
        if let Some(j) = jump
            && j.approach.sprints()
            && j.lined
            && self.gait.walking
            && still < LINE_UP_GO
            && !pose.no_jump
        {
            if self.bar.tired {
                bench!(super::super::stamina::counts::sprint_jump_kept_walking());
            } else {
                self.gait.sprinting = true;
            }
        }
    }

    /// This life's bar reserve, drawn once at the spawn from the tuning's spans (none without them).
    pub(crate) fn reserve_for_life(&mut self, reserve: Option<&super::super::tuning::Reserve>, rng: &mut Rng) {
        self.bar.reserve = reserve.map(|r| {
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
        self.step_walk_off(route.walk_off_at(s, pose.feet), pose, keys)
    }

    /// Advances the walk-off state machine even off any route (`on_leg: None`), so an active `WalkOff::LetGo` still
    /// finishes cleanly instead of suspending when `bot.route` becomes `None`.
    pub(super) fn step_walk_off(
        &mut self,
        on_leg: Option<(super::super::path::WalkOffRelease, f32)>,
        pose: &Pose,
        keys: u32,
    ) -> u32 {
        let input = super::super::walk_off::Input {
            on_leg,
            standing: pose.footing == Footing::Ground,
            feet: pose.feet,
            footing: pose.footing,
            speed: pose.speed,
            velocity: pose.velocity,
            clock: self.decision.clock,
        };
        let (walk_off, effect) = super::super::walk_off::step(self.drops.walk_off, input);
        self.drops.walk_off = walk_off;
        let (caught, failed) = super::super::walk_off::Caught::step(self.drops.caught, effect.ended, &input);
        self.drops.caught = caught;
        self.drops.failed_drop = failed.or(self.drops.failed_drop);
        if let Some(ended) = effect.ended {
            self.drops.walk_off_line = Some(super::super::walk_off::line(ended));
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
    pub(crate) fn letting_go(&self) -> bool {
        matches!(self.drops.walk_off, super::super::walk_off::WalkOff::LetGo { .. })
            || self.holding_landing()
            || self.press_hold()
            || matches!(self.landing.stay, Stay::Settling { .. })
    }

    /// [A1b] The log line of the last walk-off at release that ended, once.
    pub(crate) fn take_walk_off_line(&mut self) -> Option<String> {
        self.drops.walk_off_line.take()
    }

    /// The drop it walked off and did not get down ([`super::super::walk_off::Caught`]), once.
    pub(crate) fn take_failed_drop(&mut self) -> Option<super::super::path::WalkOffRelease> {
        self.drops.failed_drop.take()
    }

    /// Whether the sprint was let go of this tick at the life's reserve (the bar), not at the map.
    pub(crate) fn released_by_bar(&self) -> bool {
        self.bar.released_by_bar
    }

    /// The sprint by the reckoned bar ([`Motor::gauge`]): let go of at an empty bar (the client walks it under the low flag
    /// whatever the keys, A364 P10) and not taken up again before the bar is back over [`stamina::CLEAR_ABOVE`]; and let go of
    /// when a jump of the route within [`STAMINA_LOOKAHEAD_M`] would find the bar short of what the sprint there, its
    /// run-up and the jump cost ([`stamina::Reckoning::covers`]): walking, the bar comes back.
    pub(super) fn sprint_by_the_bar(&mut self, route: &Route, s: f32) {
        self.bar.released_by_bar = false;
        let Some(gauge) = self.bar.gauge else {
            self.bar.tired = false;
            self.bar.short_for = None;
            return;
        };
        let (stop, start) = self.bar.reserve.unwrap_or((STAMINA_TIRED_AT, super::super::stamina::CLEAR_ABOVE));
        if gauge.low || gauge.value <= stop {
            self.bar.tired = true;
        } else if gauge.value >= start {
            self.bar.tired = false;
        }
        if !self.gait.sprinting {
            return;
        }
        if self.bar.tired {
            self.gait.sprinting = false;
            self.bar.released_by_bar = true;
            bench!(super::super::stamina::counts::released_low());
            return;
        }
        let Some((k, before)) = route.next_jump(s) else {
            self.bar.short_for = None;
            return;
        };
        if before > STAMINA_LOOKAHEAD_M {
            return;
        }
        let points = route.points();
        let take_off = points[k - 1].at;
        let sprint_jump = route.sprint_ledge(k);
        // The run to the take-off is sprinted too: a sprint-band ledge's run-up, and a sprint gap link's own run.
        let gap = matches!(points[k].jump, Some(Leap::SprintGap(_)));
        let run_up = if sprint_jump {
            SPRINT_RUN_UP_M
        } else if gap {
            mapdata::grid::gap::SPRINT_RUN_UP_M
        } else {
            0.0
        };
        let reckoning = super::super::stamina::Reckoning::of(gauge);
        if !reckoning.covers(before.max(0.0), run_up) {
            self.gait.sprinting = false;
            bench!(super::super::stamina::counts::saved((TICK_S * 1000.0) as u32));
            if self.bar.short_for.is_none_or(|at| at.distance_xz(take_off) > 0.3) {
                self.bar.short_for = Some(take_off);
                bench!(super::super::stamina::counts::short_segment());
                #[cfg(test)]
                if gap && reckoning.covers(before.max(0.0), 0.0) {
                    super::super::stamina::counts::gap_run_short();
                }
            }
        }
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
        let radius = self.steering.exact_end.unwrap_or(self.feel.arrive_m);
        end_arrival_at(route.length() - s, feet, end, radius, below, self.steering.exact_end.map_or(ARRIVE_OVER_M, |_| ARRIVE_ABOVE_M))
    }

    /// [T3] The route end the feet stood over this walk, not arrived at ([`EndArrival::Over`]): for the driver's nav line, once.
    pub(crate) fn take_over_end(&mut self) -> Option<(Vec3, f32)> {
        self.steering.over_end.take()
    }

    /// The decision of one tick that walks the route while the view looks
    /// at `aim` (yaw, pitch): the legs pick the key of the eight ways
    /// nearest the way to go, as a player strafes while looking off the course.
    #[cfg(test)]
    pub(super) fn walk_aiming(
        &mut self,
        route: &mut Route,
        pose: &Pose,
        off_m: f32,
        clear: impl Fn(Vec3) -> bool,
        aim: (f32, f32),
    ) -> (Decision, Walked) {
        self.walk_aiming_with(route, pose, off_m, clear, aim, None)
    }

    /// [`Self::walk_aiming`] with the body model to ask when to press a route jump ([`PressFlyer`]).
    pub(crate) fn walk_aiming_with(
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

    /// The sprint's own rules for a walk: a long straight,
    /// no low passage, no jump's line-up, the reckoned bar, a planned drop walked off; and the key set `forward` (W, W+A, W+D).
    /// Gives whether the leg ahead is low (crouched).
    fn sprint_gate(&mut self, route: &Route, pose: &Pose, s: f32, jump: Option<Ahead>, forward: bool) -> bool {
        // Sprint on a long straight stretch, facing the way.
        let (straight, _) = route.straight_ahead(s, self.feel.corner);
        if self.gait.walking && forward {
            self.gait.facing_ticks += 1;
        } else {
            self.gait.facing_ticks = 0;
        }
        // Out of a blast the sprint needs no long straight (the walks are 2-10 m), only the way
        // faced as for any sprint.
        let escaping = pose.gait == Gait::Escape;
        let settled = self.gait.walking && forward;
        if !self.gait.sprinting && settled && (escaping || straight >= self.feel.sprint_from_m) {
            self.gait.sprinting = true;
        } else if self.gait.sprinting
            && (!self.gait.walking
                || (straight < self.feel.sprint_until_m && !escaping)
                || !forward)
        {
            self.gait.sprinting = false;
        }
        // Crouched where a standing body does not fit (a low passage):
        // no sprint there. Lining up for a jump: neither (a crouched body
        // does not jump).
        let low = jump.is_none() && route.low_ahead(s, LOW_AHEAD_M);
        if low || jump.is_some() {
            self.gait.sprinting = false;
        }
        // The reckoned bar: let go of the sprint at the empty bar, and short of the bar for a jump ahead.
        self.sprint_by_the_bar(route, s);
        // A planned drop is a link too: timed from the lining up to it.
        #[cfg(test)]
        if let Some(&landing) = route.drop_landings(s, DROP_WALK_AHEAD_M).first() {
            let link = link_time::Link { kind: link_time::Kind::Drop, take_off: pose.feet, landing, top: None };
            if self.timing.links.idle() {
                self.timing.links.begin(self.decision.clock, link, pose.feet, pose.speed);
            }
        }
        // A planned drop just ahead is walked off, not sprinted into the air, unless its flight at a sprint comes down
        // within the harmless fall as well.
        if self.gait.sprinting && !route.drop_landings(s, DROP_WALK_AHEAD_M).is_empty() {
            let record = route.drop_record(s, DROP_WALK_AHEAD_M);
            match record {
                // A drop a sprint would not land within the harmless fall, or one nothing is known of.
                super::super::path::DropRecord::Unsafe | super::super::path::DropRecord::Unknown => {
                    self.gait.sprinting = false;
                    bench!(drop_walks::released(record));
                    if self.drops.release.is_none() {
                        self.drops.release = Some(Release {
                            start: self.decision.clock,
                            #[cfg(test)]
                            dist: route.next_drop_edge_along(s, DROP_WALK_AHEAD_M).map_or(0.0, |edge| (edge - s).max(0.0)),
                            edge: None,
                        });
                        bench!(drop_walks::episode(record));
                    }
                }
                // A drop the sprint lands as well.
                super::super::path::DropRecord::Safe => {
                    bench!(drop_walks::skipped_as_safe());
                }
                // A descent by walk links only (a ramp, stairs): no fall, the sprint goes on.
                super::super::path::DropRecord::None => {
                    bench!(drop_walks::skipped_as_descent());
                }
            }
        }
        if let Some(release) = self.drops.release {
            match release.edge {
                None if self.gait.sprinting => {
                    bench!(drop_walks::unresolved(false));
                    self.drops.release = None;
                }
                Some(_edge) if self.gait.sprinting => {
                    #[cfg(test)]
                    {
                        let from = |at: u32| self.decision.clock.wrapping_sub(at) as f32 * TICK_S;
                        drop_walks::resumed(from(_edge.at), _edge.landed.map(from));
                    }
                    self.drops.release = None;
                }
                _ if self.since(release.start) > DROP_RELEASE_WATCH_S => {
                    bench!(drop_walks::unresolved(release.edge.is_some()));
                    self.drops.release = None;
                }
                _ => {}
            }
        }
        low
    }
}

/// The unit vector of (`dx`, `dz`), if it is not (near) zero.
pub(super) fn unit(dx: f32, dz: f32) -> Option<[f32; 2]> {
    let length = dx.hypot(dz);
    (length > 1e-3).then(|| [dx / length, dz / length])
}
