use super::{
    Arrival, Bot, Decision, Go, Intent, MatchView, NodeId, PlaceView, Pose, RouteProgressCache, Searching, Tactics, Tuning, Vec3,
    body, floor_kind_of, key, kin, lane_draw, motor, path, reflex, sprint_block, threat, trap_react, traps,
};
use super::super::pitch::Pitch;
#[cfg(any(test, feature = "client-test"))]
use super::super::reflex::Legs;

/// One drive tick under way: what it was given, and what its stages (`super::STAGES`, in that order) hand on. A field a stage
/// sets holds its neutral value until then; no earlier stage reads it.
pub(super) struct DriveCtx<'a> {
    pub(super) bot: &'a mut Bot,
    /// The bot as the geometry reckons it: the pitch an elevation, the kick taken off.
    pub(super) me: PlaceView,
    pub(super) view: &'a MatchView,
    pub(super) tactics: &'a Tactics,
    pub(super) tuning: &'a Tuning,
    pub(super) time: u32,
    pub(super) searching: &'a mut Searching,
    pub(super) press: &'a mut body::PressMatch,
    pub(super) lanes: &'a mut lane_draw::TeamLanes,
    pub(super) threat: &'a threat::Picture,
    pub(super) route_prog: &'a mut RouteProgressCache,
    /// The floor under its feet.
    pub(super) here: Option<NodeId>,
    /// The play's intent, as the stages change it: the reaction to a trap, the reflex's legs, an escape.
    pub(super) intent: Intent,
    pub(super) pose: Pose,
    /// [`super::reflex_tick`]: what the reflex wishes; an escape lets go of parts of it.
    pub(super) over: reflex::Override,
    /// [`super::reflex_tick`]: the legs the reflex wished, before the control's filter.
    #[cfg(any(test, feature = "client-test"))]
    pub(super) wished_legs: Option<Legs>,
    /// [`super::reflex_tick`]: the eye where this tick's move puts it.
    pub(super) eye: Vec3,
    /// [`super::look`]: the `go` that `cached_arrival` was worked out for.
    pub(super) cached_go: Go,
    pub(super) cached_arrival: Arrival,
    /// [`super::look`]: a use within its reach has the view.
    pub(super) using: bool,
    /// [`super::look`]: the battery whose take was pressed on the move.
    pub(super) pressed_on_meet: Option<Vec3>,
    /// [`super::look`]: the yaw and pitch the view turns to, if it leaves the course.
    pub(super) aim: Option<(f32, f32)>,
    /// [`super::trap_habit`]: whether the control lets the bot react.
    pub(super) reacts: bool,
    pub(super) trap: Option<traps::TrapDrive>,
    pub(super) react: Option<trap_react::ReactDrive>,
    pub(super) trap_reacting: bool,
    pub(super) trap_legs: traps::TrapLegs,
    /// [`super::fight_legs`]: it keeps to its spot.
    pub(super) held: bool,
    pub(super) keeps_route: bool,
    pub(super) reflex_legs: bool,
    /// [`super::zone_run`]: no fight has the legs but to stand.
    pub(super) zone_legs_free: bool,
    /// [`super::zone_exit`]: the way out walked as the goal.
    pub(super) zone_out: Option<Vec3>,
    /// [`super::arrival`], [`super::zone_exit`], [`super::pocket_escape`]: where it walks to.
    pub(super) goal: Option<Vec3>,
    /// [`super::goal_step`]: the walk to a goal by a route; none: the motor has decided already.
    pub(super) plan: Option<RoutePlan>,
    /// [`super::goal_step`], [`super::route_walk`]: standing to aim (no way to walk): the reflex's side step may move it.
    pub(super) aiming_still: bool,
    /// [`super::route_walk`]: walking a route while it aims: the step weaves the walk ([`super::weave`], `strafe_walking`).
    pub(super) walking_aimed: bool,
    /// The tick's keys and turn: the motor's, then each later stage's changes.
    pub(super) decision: Decision,
    pub(super) lift: LiftKeys,
    /// [`super::strafe_step`]: on a fallback route by a team trap (`traps::walks_tight`).
    pub(super) tight: bool,
    pub(super) jump_line: bool,
    /// [`super::apart_step`]: the step away from a teammate was taken.
    pub(super) stepped: bool,
}

/// The walk to a goal by a route, this tick ([`super::goal_step`]): whether it is planned again and why ([`super::route_due`]),
/// and why there is no route, if there is none ([`super::route_search`]).
#[derive(Clone, Copy)]
pub(super) struct RoutePlan {
    pub(super) at: Vec3,
    /// On a crossing to this goal.
    pub(super) crossing: bool,
    pub(super) aborted: bool,
    pub(super) shut: bool,
    pub(super) threat_ahead: bool,
    /// The way ahead exposed and left (m), for the bench's judgment of a replan.
    #[cfg(test)]
    pub(super) ahead: Option<(f32, f32)>,
    pub(super) replan: bool,
    pub(super) in_flight: bool,
    /// Its goal had no way lately.
    pub(super) no_way: bool,
    pub(super) no_route: path::NoRoute,
}

impl RoutePlan {
    pub(super) fn to(at: Vec3, replan: bool) -> Self {
        Self {
            at,
            crossing: false,
            aborted: false,
            shut: false,
            threat_ahead: false,
            #[cfg(test)]
            ahead: None,
            replan,
            in_flight: false,
            no_way: false,
            no_route: path::NoRoute::Searched,
        }
    }
}

/// The keys a lift at its face asks held.
pub(super) const LIFT_WANTS: u32 = key::SPRINT | key::FORWARD;

/// Whether the motor had a lift at its face, and which stages left [`LIFT_WANTS`] held (`motor::lifts::keys`).
#[derive(Clone, Copy, Default)]
pub(super) struct LiftKeys {
    pub(super) face: bool,
    pub(super) asked: bool,
    pub(super) stepped: bool,
    pub(super) guarded: bool,
    pub(super) paced: bool,
    pub(super) fired: bool,
    pub(super) overridden: bool,
}

/// The yaw and the elevation from `eye` to `p`.
pub(super) fn aim_from(eye: Vec3, p: Vec3) -> (f32, f32) {
    let (dx, dz) = (p.x - eye.x, p.z - eye.z);
    (kin::yaw_of([dx, dz]), (p.y - eye.y).atan2(dx.hypot(dz)))
}

impl<'a> DriveCtx<'a> {
    /// The tick begins: the weapon's update, the bot's view of itself, its intent, the floor under it and its pose.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn open(
        bot: &'a mut Bot,
        me: &PlaceView,
        view: &'a MatchView,
        tactics: &'a Tactics,
        tuning: &'a Tuning,
        time: u32,
        searching: &'a mut Searching,
        press: &'a mut body::PressMatch,
        lanes: &'a mut lane_draw::TeamLanes,
        threat: &'a threat::Picture,
        route_prog: &'a mut RouteProgressCache,
    ) -> Self {
        // [recoil] The weapon's update first, as the client's; the view is the
        // base pitch and the kick the last tick left (the reflex takes back
        // this tick's rise itself, `Override::pull`).
        let kick = bot.reflex.weapon_tick(me, time);
        bot.reflex.gate_mirror(true);
        // Only this tick's walk to the play's own exact spot sets it (below).
        bot.motor.steering.exact_end = None;
        // The view's pitch is the game's unit; the geometry below reckons in elevations (`pitch.rs`).
        let me = PlaceView {
            pitch: Pitch::view(me.pitch, kick).elevation(),
            capsule_crouched: me.capsule_crouched || bot.hits.hurt.leg_damage.at(time) == super::super::legs::LegGate::Stand,
            ..me.clone()
        };
        // [stale intent] An intent made for a play before the one it has now goes nowhere: no search, no walk for the old goal
        // (its look, fire and keys are kept) until a think puts the new play's in place.
        let intent = if bot.intent_is_current() { bot.playing.intent } else { Intent { go: Go::Stay, ..bot.playing.intent } };
        #[cfg(test)]
        {
            bot.bench.bench_walk = 0;
            if bot.bench.bench_est.len() == 10 {
                bot.bench.bench_est.pop_front();
            }
            bot.bench.bench_est.push_back((me.known_at, me.feet));
        }
        // Cache the floor under `me.feet` once for this tick (`me` is immutable throughout `drive_tick_inner`).
        let here = tactics.world.grid.locate(me.feet, 1.5);
        let pose = Pose {
            feet: me.feet,
            yaw: me.yaw,
            pitch: me.pitch,
            speed: me.speed(),
            velocity: me.velocity,
            no_jump: !bot.hits.hurt.may_jump(time) || !bot.effort.stamina.may_jump(),
            sprint_block: sprint_block(bot, &me, time, true),
            urgent: false,
            gait: motor::Gait::Walk,
            // [keys] The floor under the feet, for the motor's key hold (`Motor::pick_keys`): open only where the grid knows it is away
            // from a lip and a fall; a body off the grid is taken at an edge.
            floor: floor_kind_of(&tactics.world.grid, here),
            held_short_m: bot.reckoning.held_short_m,
            walk_cap: bot.reckoning.walk_cap,
            footing: bot.reckoning.footing,
            known_at: me.known_at,
            seen_at: me.seen_at,
        };
        Self {
            bot,
            me,
            view,
            tactics,
            tuning,
            time,
            searching,
            press,
            lanes,
            threat,
            route_prog,
            here,
            intent,
            pose,
            over: reflex::Override::default(),
            #[cfg(any(test, feature = "client-test"))]
            wished_legs: None,
            eye: Vec3::ZERO,
            cached_go: Go::Stay,
            cached_arrival: Arrival::Rests,
            using: false,
            pressed_on_meet: None,
            aim: None,
            reacts: false,
            trap: None,
            react: None,
            trap_reacting: false,
            trap_legs: traps::TrapLegs::Walk,
            held: false,
            keeps_route: false,
            reflex_legs: false,
            zone_legs_free: false,
            zone_out: None,
            goal: None,
            plan: None,
            aiming_still: false,
            walking_aimed: false,
            decision: Decision::default(),
            lift: LiftKeys::default(),
            tight: false,
            jump_line: false,
            stepped: false,
        }
    }
}
