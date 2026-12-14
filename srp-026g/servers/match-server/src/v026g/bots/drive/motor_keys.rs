use std::ops::ControlFlow;

use super::ctx::{DriveCtx, LIFT_WANTS};
use super::Decision;

/// The tick's keys as the motor made them, noted for the key trail and the lift's count.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, time, decision, .. } = *ctx;
    // [A1b] A walk-off at release that ended: drain outside `Some((route, _))` so completion lines off-route are never dropped.
    if let Some(line) = bot.motor.take_walk_off_line() {
        bot.logs.nav_log.push(super::super::nav_log::Kind::WalkOff, time, line);
    }
    #[cfg(test)]
    {
        bot.bench.bench_motor_keys = decision.keys;
    }
    // [keys] The tick's keys as the motor made them (`key_sources`).
    bot.keying.key_tick.begin(if bot.motor.picked() { super::super::key_sources::Stage::MotorPick } else { super::super::key_sources::Stage::MotorOther }, decision.keys);
    // [F5] With the motor's steering of the tick, for the key-chatter records (decides nothing).
    bot.keying.key_tick.steered(bot.motor.steer());
    // A lift at its face asks sprint and forward held: where those keys go (`lifts::keys`).
    let lift_face = bot.motor.lift_at_face();
    let lift_asked = decision.keys & LIFT_WANTS == LIFT_WANTS;
    ctx.lift.face = lift_face;
    ctx.lift.asked = lift_asked;
    ControlFlow::Continue(())
}
