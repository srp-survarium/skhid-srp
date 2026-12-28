mod apart_step;
mod arrival;
mod at_doors;
#[cfg(test)]
mod bench_hooks;
pub(super) mod calm;
mod carrier_keep;
mod ctx;
mod fight_legs;
mod gait;
mod goal_step;
mod grenade_avoid;
mod jump_keys;
mod jumps;
mod key_guards;
mod leg_check;
mod lip;
mod lip_keys;
mod look;
mod make_way;
mod motor_keys;
pub(super) mod on_foot;
mod pincer_tick;
mod pocket_escape;
mod queue;
mod reflex_keys;
mod reflex_tick;
mod riser;
mod route_due;
mod route_rules;
mod route_search;
mod route_walk;
mod side_steps;
mod stance;
mod strafe_step;
mod strike;
mod trap_habit;
mod unstick;
mod unstick_keys;
mod walk_end;
mod walk_pace;
mod watches;
mod ways_out;
mod zone_exit;
mod zone_run;

use std::ops::ControlFlow;

use super::pitch::Pitch;
use super::plays::USE_LOOK_M;
use super::reflex::{Legs, LegsWhy};
use super::hazards::ZoneSet;
use super::unreachable::HoldWhy;
use super::{
    Arc, Bot, Decision, EscapeWhy, Go, Intent, JumpBy, Look, MatchView, NodeId, Pace,
    Pending, PlaceView, PlayKind, Pose, RouteEnd, RouteFilter, Searching, Tactics, Tuning,
    Vec3, Walked, apart, body, carrier_strike, contact, crossing, escape, geom, grenade_threat, jump_carry, key, kin, know,
    lane_draw, long_kept, motor, pace, path, plays, reflex, stuck, threat, trap_react, traps, view_schedule,
};
#[cfg(test)]
use super::{Route, UnstickKind, arc, search, smoke, tactics, team, view};

pub(in crate::v026g) use calm::STANDS_MPS;
use gait::{
    apply_calm_sprint_gate, carrier_keys, crossing_held_line, held_line_dash_override, slow_pace, sprint_block, sprint_link_pace,
    tick_sprint_block, urgent,
};
pub(super) use ctx::{DriveShared, DriveTick};
pub(super) use gait::pace_gate;
#[cfg(test)]
pub(super) use gait::sprint_link_counts;
use jumps::{JUMP_WATCH_MS, PressFlyer};
pub(super) use jumps::{JumpWatch, Landed, jumping};
#[cfg(test)]
pub(super) use jumps::{failed_landing_counts, in_flight_counts, press_gate};
#[cfg(test)]
pub(super) use jumps::JUMP_HOLD_MS;
use lip::lip_ok_of;
pub(super) use lip::{LIP_GLIDE_MPS, LipMemo, LipWatch, lip_repeats};
#[cfg(test)]
use lip::{GUARD_FLOOR, GUARD_WHY};
#[cfg(test)]
pub(super) use lip::{GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, LipGuard, RimWalk, gave_up_landing, lip_guard_with};
use lip_keys::{floor_kind_of, guard_keys_at, lip_held, on_ground};
pub(super) use lip_keys::{JumpAir, LipHold};
#[cfg(test)]
pub(super) use lip_keys::{jump_air_left, walk_off_guards};
use pincer_tick::{end_pincer, pincer_tick};
use riser::{RiserStep, riser_gait, sights_yield};
pub(super) use riser::RiserFace;
#[cfg(test)]
pub(super) use riser::riser_counts;
use route_rules::{
    IN_FLIGHT_HOLD_MS, RouteProgressCache, RouteStart, apply_leg_relay, apply_own_trap_checked, body_reach,
    corridor_keeps_plain_exposure, door_route, drive_hard_filter, log_dead_drops_kept, log_falls_closed, replan_moved_m,
    route_start, route_trap_ends, stranded_leg, unshut_route_filter,
};
pub(super) use route_rules::{NoWayRetries, OffSpin, no_way_line};
pub(super) use side_steps::{Step, choose_step, side_step, weave};
#[cfg(test)]
use side_steps::other_side;
use unstick_keys::unstick_replay_at;
pub(super) use unstick_keys::unstick_step;
use walk_end::{Arrival, can_there_step, exact_end_radius, goal_is_on_landing, goals_floor_is_landing};
use watches::{creep_watch, crouch_climb_watch, held_watch, steady_creep};
pub(super) use watches::steady_creeps;
pub(super) use watches::{Held, climb_over, crossing_steps};
#[cfg(test)]
pub(super) use watches::held_counts;
use ways_out::{AVOID_ARRIVE_M, BlastAround, escape_legs, resolve_escape_and_traps, zone_way_out};

/// The own eye is led at most this far past its last decided tick
/// (`CombatTuning::lead_own`): a tick, or two after a skipped one.
const LEAD_OWN_MOST_MS: u32 = 100;

/// A body farther than this off its route plans again, metres.
const OFF_ROUTE_M: f32 = 3.0;

/// A goal that moved this much is planned to again, metres.
pub(super) const REPLAN_MOVED_M: f32 = 2.0;

/// A world that puts the body this far from its reckoning plans again.
pub(super) const REPLAN_ERROR_M: f32 = 2.0;

/// [measure, #25b] The places of the enemies the bot knows of from its own senses and its team's calls (`Track::own`)
/// within `ms` (the bench's detour path counts; nothing decides by it).
#[cfg(test)]
fn known_enemies(bot: &Bot, time: u32, ms: u32) -> Vec<Vec3> {
    bot.memory
        .tracks()
        .iter()
        .filter_map(|track| track.own.filter(|&(_, when)| time.wrapping_sub(when) <= ms).map(|(at, _)| at))
        .collect()
}

/// One drive tick: the bot's stamina reckoning follows the keys of its last decision ([`stamina`]); with
/// `think.stamina` the motor is told the bar and a jump the bar cannot pay is not pressed.
pub(super) fn drive_tick(bot: &mut Bot, tick: DriveTick<'_>, view: &MatchView, shared: &mut DriveShared<'_>, threat: &threat::Picture) -> Decision {
    let DriveTick { me, tactics, tuning, time } = tick;
    // [A364 P10] The bar is spent only in the sprint state: its own reload refuses it (`can_sprint`).
    let reloading = bot.reflex.reload_state().is_some_and(|(at, until)| at <= time && time < until);
    bot.effort.stamina.tick(time, bot.keying.sent_keys, !me.carried.sprints(), reloading);
    bot.motor.bar.gauge = Some(bot.effort.stamina.gauge());
    // [2d] In a carried route jump no other jump is pressed (`jump_carry`).
    bot.motor.route_jump.carrying = bot.jumping.carry.holds(time);
    // [S6] The closed drops of this bot's searches only; also cleared on every exit path.
    let _falls_scope = super::search::FallsClosedScope::enter();
    bot.keying.key_tick = super::key_sources::Tick::default();
    // [held watch] Its reckoning held with a walk key down: the line and count of a hold that ended (decides nothing).
    held_watch(bot, &tactics.world.grid, time);
    #[cfg(test)]
    {
        use super::intent_counts::{MOVING, TICKS, count, set_stale};
        let stale = !bot.intent_is_current();
        if stale {
            count(TICKS);
            if matches!(bot.playing.intent.go, Go::To { .. }) {
                count(MOVING);
            }
        }
        set_stale(stale);
    }
    let mut route_prog = RouteProgressCache::default();
    let mut decision = drive_tick_inner(bot, tick, view, shared, threat, &mut route_prog);
    bench!(super::intent_counts::set_stale(false));
    // [lane draw] Its walk's claim follows its held lane and ends with the walk; a teammate's under way whose walker is dead
    // died now (`lane_draw::TeamLanes::walking`).
    if tuning.spacing.lane_draw.is_some() {
        let keep_ms = (tuning.number(plays::roam::n::FRESH_S) * 1000.0) as u32;
        shared.lanes.walking(bot.place, bot.features.lane.walking(), time, keep_ms, |p| view.mates_of(me.scope()).any(|mate| mate.place == p));
        // [pincer] Its route's facts for a teammate's pincer, and its own pincer's phases (`pincer`).
        pincer_tick(bot, tick, view, shared.lanes, &mut route_prog);
    }
    // [keys] The unstick replay's keys skip the stages (`key_sources`).
    bot.keying.key_tick.begun_or(super::key_sources::Stage::Unstick, decision.keys);
    log_falls_closed(bot, &tactics.world.grid, time);
    // The motor turned the view's elevation; the input carries the game's pitch unit (`pitch.rs`).
    decision.turn.1 = Pitch::view(me.pitch, bot.reflex.kick_before()).turn_for(decision.turn.1);
    // [A277] At the clip end of the shot that emptied the weapon: the count's reload and its key, the sprint taken off.
    decision.keys = bot.reflex.keys_sent(time, decision.keys);
    bot.keying.key_tick.after(super::key_sources::Stage::Sent, decision.keys);
    // [2d] A route jump that went out this tick is carried through the client's clip, and the carry has the last word on the
    // walk's keys and the view's yaw, whatever path of the tick made them (`jump_carry`).
    // Who stands fast cancels any carried route jump so it cannot inject forward motion or yaw turn.
    if time < bot.features.alert.stands_fast_until {
        bot.jumping.carry = jump_carry::JumpCarry::Free;
    } else {
        let press = bot
            .jumping.jump_watch
            .filter(|watch| watch.at == time && watch.by == "route")
            .and_then(|watch| watch.route)
            .map(|route| jump_carry::Press::of_route(time, &route, decision.keys, me.speed(), bot.jumping.jump_hold));
        bot.jumping.carry = bot.jumping.carry.next(time, press);
        // [jump start] The reflex's aim turning the carried view off the flown way in the air (decision-neutral): once a press.
        if let Some(off) = bot.jumping.carry.fired_off(time, me.yaw, decision)
            && let Some(watch) = bot.jumping.jump_watch.filter(|watch| watch.by == "route")
        {
            let line = format!(
                "{}jump carry: the reflex's aim turns the view {off:+.2} rad off the flown way in the air at ({:.2}, {:.2}, {:.2}), {} ms after the press",
                super::nav_log::PREFIX,
                me.feet.x,
                me.feet.y,
                me.feet.z,
                time.saturating_sub(watch.at)
            );
            bot.logs.nav_log.push_once(super::nav_log::Kind::Jump, super::nav_log::key(("carry fired", watch.at)), time, line);
        }
        decision = bot.jumping.carry.hold(time, me.yaw, decision);
    }
    bot.keying.key_tick.after(super::key_sources::Stage::Carry, decision.keys);
    // [A325f] The legs' `leg_damage` gate (`kin.leg_damage`; the world's affects, `legs`): the bot does not ask for a move, sprint
    // or jump its legs refuse (two legs held: none until the first ends; one: no sprint, no jump), on every path of the tick (an
    // unstick's keys too). Its own reckoned body takes the same keys.
    // [F42] Both legs broken: the client forces the crouch and a crouched body walks with the crouch key and a move key held
    // (exactness L30, PROVEN: 0x2FBDF0 / 0x2FBE50; 16 of 16 pairs of worlds moved): a move is asked with the crouch key.
    if bot.hits.hurt.leg_damage.at(time) == super::legs::LegGate::Stand && decision.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0 {
        decision.keys |= key::CROUCH;
        decision = steady_creep(bot, decision, time);
    }
    decision.keys = bot.hits.hurt.leg_damage.at(time).keys(decision.keys);
    bot.keying.key_tick.after(super::key_sources::Stage::Legs, decision.keys);
    creep_watch(bot, me, decision.keys, time);
    // [keys] Where this tick's change of the keys came from: a debug trace that decides nothing (`key_sources`).
    let traced = bot.logs.tracing.then_some(&mut bot.logs.traced);
    bot.keying.key_trail.sent(&bot.keying.key_tick, decision.keys, time, decision.keys & key::FIRE != 0, bot.place, traced);
    bot.keying.sent_keys = decision.keys;
    crouch_climb_watch(bot, me, decision.keys, time);
    decision
}

#[cfg(test)]
mod held_tests;

/// One step of the tick ([`STAGES`]); it breaks with the tick's decision where the stages after it are not to run.
type Stage = fn(&mut ctx::DriveCtx<'_>) -> ControlFlow<Decision>;

/// The tick's stages, one a file, in the order they run: the order is behaviour.
const STAGES: &[Stage] = &[
    unstick::run,
    reflex_tick::run,
    look::run,
    strike::run,
    trap_habit::run,
    fight_legs::run,
    carrier_keep::run,
    grenade_avoid::run,
    zone_run::run,
    arrival::run,
    zone_exit::run,
    pocket_escape::run,
    goal_step::run,
    route_due::run,
    route_search::run,
    walk_pace::run,
    leg_check::run,
    route_walk::run,
    motor_keys::run,
    strafe_step::run,
    apart_step::run,
    queue::run,
    calm::run,
    make_way::run,
    key_guards::run,
    stance::run,
    reflex_keys::run,
    jump_keys::run,
];

fn drive_tick_inner(
    bot: &mut Bot,
    tick: DriveTick<'_>,
    view: &MatchView,
    shared: &mut DriveShared<'_>,
    threat: &threat::Picture,
    route_prog: &mut RouteProgressCache,
) -> Decision {
    if tick.time < bot.features.alert.stands_fast_until {
        // Keep weapon recoil/life/in-hand mirror in sync without advancing reflex, motor look, or door steps.
        bot.reflex.weapon_tick(tick.me, tick.time);
        bot.motor.steering.exact_end = None;
        bot.end_route(RouteEnd::NoGoal, tick.time);
        let mut decision = bot.motor.rest();
        if let Some((at, left)) = bot.features.alert.wake_yaw
            && tick.time >= at
        {
            // Above encode::MIN_TURN (2e-4) so PlayerInput is relayed and clients apply the teleported yaw (~0.03 deg), then undone next tick.
            decision.turn.0 = if left == 2 { 5e-4 } else { -5e-4 };
            bot.features.alert.wake_yaw = (left > 1).then_some((at, left - 1));
        }
        if bot.features.alert.sits.is_some() || (bot.intent_is_current() && bot.playing.intent.crouch) {
            decision.keys |= key::CROUCH;
        }
        return decision;
    }
    let mut ctx = ctx::DriveCtx::open(bot, tick, view, shared, threat, route_prog);
    ctx.bot.walking.shut_doors = ctx.tactics.doors.shut_to(ctx.bot.place);
    ctx.bot.walking.door_tolls = ctx.tactics.doors.tolls_of(ctx.bot.place);
    let ended = STAGES.iter().find_map(|stage| stage(&mut ctx).break_value());
    let mut decision = ended.unwrap_or(ctx.decision);
    at_doors::hold(ctx.bot, &ctx.me, &ctx.tactics.doors, ctx.time, &mut decision);
    at_doors::work(ctx.bot, &ctx.me, view.clock, &mut decision);
    decision
}

/// USE for a mode's artefact is pressed again this long after a press while the play still asks, ms: the bots' view runs ahead of the game's,
/// so a press may be lost, most often as the body comes to a stand, and it stands by then.
const PRESS_AGAIN_MS: u32 = 500;

/// [take.on_the_move, phase 2 #11, take.press_on_meet] USE pressed on every tick the view ray meets the box of the battery the
/// play names ([`Intent::use_on_meet`]), the key let go on the tick after each press: the client starts a use only on the key's
/// down edge with the ray on the object and no use running (`apply_new_input` 0x2D86E0, the edge 0x2D88B1..0x2D88DF;
/// `detect_usable_object` 0x2D84C0, PROVEN), whatever the movement, so a take walked in at the route's pace presses as it
/// passes through the use's reach, not only at a play step (250-325 ms apart: a body coasting past its stop crossed the reach
/// between two). A press while a take is running starts nothing and ends nothing: a battery's use goes on with no key, no look
/// and no stance test while the start's eye stays within 1.80 m of its point, and letting the key go does not end it
/// (`update_use` 0x2D86A0 asking `victory_item_core` 0x300830, PROVEN; `docs/notes/using_the_world.md`). So the presses go on
/// while the ray meets, and a press the client's own view missed (the bots' view runs ahead of the client's at a press) is
/// followed by another two ticks later instead of a take's 1.2 s wait. The view is this tick's (`me`: the base pitch and the
/// kick, as an elevation): the client's ray starts at the pose's "Item" bone transform (player+44Ch: the bone times the
/// player's +40Ch, written only by 0x2DA4B0; +47Ch along +46Ch), which the frame before computed with the look's pitch and
/// the weapon's kick (`look_pitch` 0x2E0F60), and `apply_new_input` tests the use's down edge (0x2D88B1) having only stored
/// this input's rotation (+32Ch; 0x2D8BB0 between is `process_quick_slots`; the rotation is applied after, 0x2D8AD0), so this
/// tick's turn is not in it and the kick is. Only while the play asks, and never for a carrier; a tick with the key down
/// from the tick before lets it go and casts no ray. The press is kept for the play once it is in the tick's keys
/// ([`keep_use_press`]). Each press is logged with its tick and the ray's distance; the ticks the ray met, the let-go ticks, a
/// tick whose eye had the box within the use ray and whose view passed it by, and a meeting ray while the view is held for a
/// throw ([`Gates::using`]: no press) are counted (`take_counts`).
///
/// A mode's artefact ([`plays::UseOn::Press`]) is taken by the same press from the same eye, with the mode's own test
/// ([`plays::press::PressFor::done_within`]), and put into a base so; pressed again after [`PRESS_AGAIN_MS`] while the play still asks. The
/// ray's counts are the batteries' alone.
fn press_on_meet(bot: &mut Bot, me: &PlaceView, eye: Vec3, intent: &Intent, using: bool, tactics: &Tactics, time: u32) -> Option<plays::UseOn> {
    use plays::collect::{RayMeets, take_counts};
    // Full hands take nothing more (`can_use` 0x300710 refuses a battery to a carrier of one): no test.
    if me.carried.hands_full() {
        return None;
    }
    let key_down = bot.keying.sent_keys & key::USE != 0;
    let on = intent.use_on_meet?;
    match on {
        // Down on the tick before: let go now, so the next press is a down edge; no ray test on such a tick.
        plays::UseOn::Battery(_) if key_down => {
            take_counts::count(take_counts::Count::MeetLetGo);
            None
        }
        plays::UseOn::Battery(at) => {
            match plays::collect::view_ray_meets_at(&tactics.world.sight, me.feet, eye, me.yaw, me.pitch, at, tactics.use_ray_m) {
                // The view held for a grenade between its press and its launch: no use then (`Gates::using`).
                RayMeets::Meets if !using => {
                    take_counts::count(take_counts::Count::MeetTick);
                    take_counts::count(take_counts::Count::OnTheMoveRefused);
                    log::debug!("player {} (the server's bot) at {} ms: take's press refused: the view is held for a throw", me.place, time);
                    None
                }
                RayMeets::Meets => {
                    take_counts::count(take_counts::Count::MeetTick);
                    bot.keying.press |= key::USE;
                    Some(on)
                }
                RayMeets::Missed => {
                    take_counts::count(take_counts::Count::OnTheMoveRayMissed);
                    None
                }
                RayMeets::Out => None,
            }
        }
        plays::UseOn::Press { press, margin_m } => {
            let pressed = bot.playing.use_pressed.is_some_and(|p| p.were_at(press.place()) && time < p.last + PRESS_AGAIN_MS);
            let view = super::geom::view_dir(me.yaw, me.pitch);
            let meets = !key_down && !pressed && using && press.done_within(&tactics.world.grid, eye, view, margin_m);
            meets.then(|| {
                bot.keying.press |= key::USE;
                on
            })
        }
    }
}

/// [take.press_on_meet] [`press_on_meet`]'s press at what `on` says, kept for the play (`Bot::use_pressed`) only
/// once it is in the tick's keys (`keys`): one the escape's strip took back (`resolve_escape_and_traps`) was never sent.
fn keep_use_press(bot: &mut Bot, me: &PlaceView, eye: Vec3, on: Option<plays::UseOn>, keys: u32, time: u32) {
    use plays::collect::{UsePresses, take_counts};
    let (at, what) = match on.filter(|_| keys & key::USE != 0) {
        Some(plays::UseOn::Battery(at)) => {
            take_counts::count(take_counts::Count::PressOnTheMove);
            (at, "battery")
        }
        Some(plays::UseOn::Press { press, .. }) => (press.place(), press.word()),
        None => return,
    };
    bot.playing.use_pressed = Some(UsePresses::pressed(bot.playing.use_pressed, at, time));
    log::debug!(
        "player {} (the server's bot) at {} ms: take pressed on the tick its view ray met the {what} at ({:.1}, {:.1}, {:.1}), {:.2} m from the eye (press {} of this take)",
        me.place,
        time,
        at.x,
        at.y,
        at.z,
        (at - eye).length(),
        bot.playing.use_pressed.map_or(0, |p| p.count)
    );
}

/// Whether a tick's look is urgent and bypasses [`view_schedule::View`] (`ViewRule::Schedule`): a use, a shot,
/// aimed sights, a seen target, an active/pinned frag or smoke throw (so the schedule never wipes throw aim), or a place where it
/// expects a man.
fn is_look_urgent(using: bool, over: &reflex::Override, has_target: bool, view_held: bool, look: Look) -> bool {
    using
        || over.fire
        || over.keys & key::AIM != 0
        || has_target
        || view_held
        || over.legs.is_some_and(|l| matches!(l.why, LegsWhy::Throwing | LegsWhy::ThrowStep | LegsWhy::ThrowingSmoke))
        || matches!(look, Look::Use(_) | Look::Watch(_))
}

/// What the flags of a play's [`Intent`] allow this tick, each as one rule in one place: `drive_tick` reads
/// the answers, so a play's override of a default (fire while carrying, stand in a zone, walk by keys,
/// arrive at an exact spot) is one field on `Intent` and one rule here.
struct Gates;

impl Gates {
    /// Whether the reflex may fire. Full hands never do (a new fire press drops the battery), unless the
    /// play let go of it (`Intent::let_go`): the view shows it carried up to 2 s late.
    fn may_fire(intent: &Intent, hands_full: bool) -> bool {
        intent.fire && (!hands_full || intent.let_go)
    }

    /// Whether a bot with `goal` (None: nothing to walk to) looks for the way out of a zone it stands in:
    /// only with no goal, and not when standing there is the play's own choice (`Intent::zone_ok`).
    fn wants_zone_way_out(intent: &Intent, goal: Option<Vec3>) -> bool {
        goal.is_none() && !intent.zone_ok
    }

    /// Whether a body on a floor a zone hurts on now (`hurt`) escapes (`HazardTuning::run_out`, `Pace::Escape(EscapeWhy::Zone)`):
    /// whenever it is not already escaping (a grenade escape takes priority) and the reflex's legs are free (or only standing),
    /// overriding crouch and sneak so a crouched or sneaking body still sprints out of a hurting zone.
    fn runs_out(pace: Pace, hurt: bool, legs_free: bool) -> bool {
        hurt && legs_free && !matches!(pace, Pace::Escape(_))
    }

    /// Whether a play deliberately standing or crouching to use in a hurting zone (`Intent::zone_ok`)
    /// preserves its stance and walk pace instead of letting [`Self::runs_out`] stand it up to sprint.
    /// Upright transit (`Go::To` without `crouch`) and all non-`zone_ok` intents still run out.
    fn keeps_zone_take_stance(intent: &Intent) -> bool {
        intent.zone_ok
            && (matches!(intent.go, Go::Stay)
                || (intent.crouch && matches!(intent.look, Look::Use(_))))
    }

    /// Whether the walk is by keys with no route (`Intent::straight`): not when a zone's way out is the goal.
    fn straight(straight: bool, zone_out: bool) -> bool {
        straight && !zone_out
    }

    /// Whether the play's use is within reach and takes the view: the use is of something within
    /// `USE_LOOK_M` of the eye, and not while the reflex holds the view for a grenade between its press and
    /// its launch (the use waits that second and a half: the grenade leaves along the view then, and a use
    /// look at a battery by the thrower's feet sent it there, 0.8 m from him, in a smoke).
    fn using(intent: &Intent, eye: Vec3, view_held: bool) -> bool {
        !view_held && matches!(intent.look, Look::Use(p) if (p - eye).length() <= USE_LOOK_M)
    }

    /// The play's own exact spot (a goal within 0), whose route is not arrived at from over its end.
    fn exact_spot(intent: &Intent) -> Option<Vec3> {
        match intent.go {
            Go::To { at, within_m: 0.0 } => Some(at),
            _ => None,
        }
    }

    /// Whether the reflex's fight stand ([`LegsWhy::Stand`], `stand_strafe`) gives way to the play's own walk: objective work, as
    /// `goals::keep_apart` counts it (a use look, a straight step to a take's stand, a press, the way into their base), and the
    /// whole walk of a play that goes to pick something up (`play`: a take, a raid of their pile, a resupply), whose walk in
    /// looks along its path until the last step, and of an intercept, whose walk cuts a carrier or a thief off (standing, the
    /// interceptor fought from where it was and the battery he dropped lay farther than another), and of a carrier's way home with free
    /// hands. The bot still aims and fires on its way.
    fn stand_yields(legs: &Legs, intent: &Intent, play: Option<PlayKind>) -> bool {
        matches!(legs.why, LegsWhy::Stand)
            && (intent.objective
                || intent.straight
                || intent.press != 0
                || matches!(intent.look, Look::Use(_))
                || matches!(play, Some(PlayKind::Collect | PlayKind::Raid | PlayKind::Resupply | PlayKind::Intercept | PlayKind::Bring)))
    }

    /// Whether the route stays while the legs stand with no goal: standing to throw a smoke, with
    /// `smoke.throw_keeps_route` (the walk goes on along the route its crossing was planned for), and holding for a
    /// cloud short of the crossing (`smoke.wait_for_cloud`: the walk goes on through it).
    fn keeps_route(legs: Option<Legs>) -> bool {
        legs.is_some_and(|legs| matches!(legs.why, LegsWhy::ThrowingSmoke | LegsWhy::WaitingForCloud | LegsWhy::PincerHold))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod carrier_tests;
