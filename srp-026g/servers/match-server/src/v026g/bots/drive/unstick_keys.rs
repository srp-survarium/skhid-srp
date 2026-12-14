//! The unstick's way clear ([`unstick_step`]) and the tick of a replay under way ([`unstick_replay_at`]).

use super::jumps::jumping;
use super::lip::lip_ok_of;
use super::ctx::DriveTick;
use super::lip_keys::guard_keys_at;
use super::route_rules::RouteProgressCache;
use super::side_steps::STRAFE_CLEAR_M;
use super::super::{Bot, Decision, NodeId, PlaceView, Tactics, Tuning, Vec3, key, kin, motor, traps};

/// The way the walk keys `keys` move a body facing `yaw`, on the ground,
/// [`STRAFE_CLEAR_M`] long (the fight's side step's test): for the stuck
/// watch's keys (`Tactics::zone_free_step`).
pub(in crate::v026g::bots) fn unstick_step(keys: u32, yaw: f32) -> Vec3 {
    let [fx, fz] = kin::forward(yaw);
    let [lx, lz] = kin::forward(yaw + std::f32::consts::FRAC_PI_2);
    let ahead =
        f32::from(u8::from(keys & key::FORWARD != 0)) - f32::from(u8::from(keys & key::BACK != 0));
    let left =
        f32::from(u8::from(keys & key::LEFT != 0)) - f32::from(u8::from(keys & key::RIGHT != 0));
    let (x, z) = (ahead * fx + left * lx, ahead * fz + left * lz);
    let length = x.hypot(z);
    if length < 1e-3 {
        return Vec3::ZERO;
    }
    Vec3::new(
        x / length * STRAFE_CLEAR_M,
        0.0,
        z / length * STRAFE_CLEAR_M,
    )
}

/// Horizontal distance from the unstick start position past which [`unstick_replay`] exits early, m.
const UNSTICK_CLEAR_M: f32 = 0.6;

/// The unstick replay's tick, if one is under way: its keys for a few ticks, the jump on the first. Exits early once
/// the body moves more than [`UNSTICK_CLEAR_M`] from where unstick started. For [`super::UnstickKind::Floor`] replays,
/// runs `guard_keys` so unstick cannot walk off a ledge (cancelling the replay if the lip guard brakes or swaps keys).
/// [#2081] Its move keys pass the own-trap guard (a jump press left to the route, as everywhere).
#[cfg(test)]
pub(super) fn unstick_replay(bot: &mut Bot, me: &PlaceView, tactics: &Tactics, tuning: &Tuning, time: u32) -> Option<Decision> {
    let here = tactics.world.grid.locate(me.feet, 1.5);
    let mut route_prog = RouteProgressCache::default();
    unstick_replay_at(bot, me, here, tactics, tuning, time, &mut route_prog)
}

pub(super) fn unstick_replay_at(
    bot: &mut Bot,
    me: &PlaceView,
    here: Option<NodeId>,
    tactics: &Tactics,
    tuning: &Tuning,
    time: u32,
    route_prog: &mut RouteProgressCache,
) -> Option<Decision> {
    let unstick = bot.freeing.unstick?;
    if unstick.keys == 0 {
        bot.freeing.unstick = None;
        return None;
    }
    let moved = me.feet.distance_xz(unstick.start);
    if moved > UNSTICK_CLEAR_M {
        log::debug!(
            "bot {} unstick_replay exited early after moving {:.2} m ({} ticks left)",
            bot.place,
            moved,
            unstick.ticks
        );
        // [NV1] A hop not yet pressed (still turning or waiting for the ground) and the body off its start: no hop, and its
        // turn stopped.
        if let super::super::UnstickPress::Facing { yaw, .. } = unstick.press {
            bot.motor.stop_turn();
            bot.logs.nav_log.push(
                super::super::nav_log::Kind::Jump,
                time,
                format!(
                    "{}unstick: hop along {:.0} deg dropped with no key: the body {moved:.2} m off its start at ({:.2}, {:.2}, {:.2})",
                    super::super::nav_log::PREFIX,
                    yaw.to_degrees(),
                    me.feet.x,
                    me.feet.y,
                    me.feet.z
                ),
            );
        }
        bot.freeing.unstick = None;
        return None;
    }
    // [NV1] A hop along a turned way: the view turns to it first, with no key, at the bots' own turn limits; its keys go out on
    // the first tick it faces the way with the body on the ground (as the lip guard tells it), its hold counted from there. A
    // body off the ground (the catch's world showed it on the spot; it has walked off since: the bench's two hops that "fell"
    // of 2026-12-05 were pressed 6 ticks into such a fall) waits. A turn or a wait not done within its ticks presses nothing.
    if let super::super::UnstickPress::Facing { yaw, turn_ticks } = unstick.press
        && (kin::wrap(yaw - me.yaw).abs() > super::super::stuck::HOP_FACE_RAD
            || bot.reckoning.footing != motor::Footing::Ground
            || bot.reckoning.reckoned_kept.is_some_and(|kept| kept.airborne()))
    {
        if turn_ticks == 0 {
            bot.motor.stop_turn();
            bot.logs.nav_log.push(
                super::super::nav_log::Kind::Jump,
                time,
                format!(
                    "{}unstick: hop along {:.0} deg given up with no key: {} at ({:.2}, {:.2}, {:.2})",
                    super::super::nav_log::PREFIX,
                    yaw.to_degrees(),
                    if kin::wrap(yaw - me.yaw).abs() > super::super::stuck::HOP_FACE_RAD { "not faced in its ticks" } else { "off the ground" },
                    me.feet.x,
                    me.feet.y,
                    me.feet.z
                ),
            );
            bot.freeing.unstick = None;
            return None;
        }
        bot.freeing.unstick = Some(super::super::Unstick { press: super::super::UnstickPress::Facing { yaw, turn_ticks: turn_ticks - 1 }, ..unstick });
        let pose = motor::Pose { feet: me.feet, yaw: me.yaw, pitch: me.pitch, ..Default::default() };
        bot.motor.view.turn_time = None;
        bot.motor.view.track = None;
        let turn = bot.motor.turn_to(&pose, yaw);
        bot.reflex.skipped_tick(time);
        let keys = jumping(bot, 0, None, me.feet, time);
        return Some(Decision { keys, turn });
    }
    // [NV1] The hop goes out this tick: the spot's hop is made (a world off the spot after it tells it freed the body).
    if let super::super::UnstickPress::Facing { yaw, turn_ticks } = unstick.press {
        bot.stuck.hopped(time, unstick.start);
        bot.logs.nav_log.push(
            super::super::nav_log::Kind::Jump,
            time,
            format!(
                "{}unstick: hop pressed along {:.0} deg ({} turn ticks left) at ({:.2}, {:.2}, {:.2})",
                super::super::nav_log::PREFIX,
                yaw.to_degrees(),
                turn_ticks,
                me.feet.x,
                me.feet.y,
                me.feet.z
            ),
        );
    }
    bot.freeing.unstick = (unstick.ticks > 1).then_some(super::super::Unstick {
        keys: unstick.keys & !key::JUMP,
        ticks: unstick.ticks - 1,
        start: unstick.start,
        kind: unstick.kind,
        press: super::super::UnstickPress::Now,
    });
    // [S5] Along a thin top (last tick's mode) only the escape keys that step along its line, by their way in the world (the
    // keys are the view's); on or onto one with no line to judge by, no move key at all: a step off the line is off the top.
    const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
    let kept = match bot.motor.steering.precise {
        super::super::precise::Precise::Steer { line, .. } => line.keys_along(unstick.keys, me.yaw),
        super::super::precise::Precise::Guard => unstick.keys & !MOVES,
        super::super::precise::Precise::Off => unstick.keys,
    };
    if kept != unstick.keys {
        super::super::precise::counts::add(super::super::precise::counts::Slot::Escape);
    }
    let keys = kept;
    bot.motor.view.turn_time = None;
    bot.motor.view.track = None;
    let mut decision = Decision { keys, ..bot.motor.rest() };
    if unstick.kind == super::super::UnstickKind::Floor && decision.keys & key::JUMP == 0 {
        let before = decision.keys;
        guard_keys_at(bot, &mut decision, DriveTick { me, tactics, tuning, time }, here, route_prog);
        if decision.keys != before {
            log::debug!(
                "bot {} unstick_replay cancelled by lip_guard ({:#x} -> {:#x}) at ({:.2}, {:.2}, {:.2})",
                bot.place,
                before,
                decision.keys,
                me.feet.x,
                me.feet.y,
                me.feet.z
            );
            bot.freeing.unstick = None;
        }
    }
    let by = (decision.keys & key::JUMP != 0 && !bot.motor.route_jump.carrying).then_some("unstick");
    bot.reflex.skipped_tick(time);
    let keys = if decision.keys & key::JUMP != 0 {
        decision.keys
    } else {
        let lip_ok = lip_ok_of(me, here, tactics, tuning, decision.turn.0, route_prog);
        traps::guard_own_traps_at(bot, decision.keys, decision.turn.0, me, here, tuning, &tactics.world.grid, lip_ok, time).unwrap_or(decision.keys)
    };
    let keys = jumping(bot, keys, by, me.feet, time);
    Some(Decision { keys, ..decision })
}
