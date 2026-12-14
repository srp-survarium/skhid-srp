use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, JUMP_WATCH_MS, motor, unstick_replay_at};

/// The jump watched, and getting unstuck: the replay's keys end the tick.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, tuning, time, ref mut route_prog, here, .. } = *ctx;
    // [body physics] The reckoned body up the route jump watched (the log's word only).
    bot.jump_reckoned(me.known_at, me.feet, bot.reckoning.footing == motor::Footing::Ground);
    if bot
        .jumping.jump_watch
        .as_ref()
        .is_some_and(|watch| time >= watch.at + JUMP_WATCH_MS)
    {
        bot.jump_followed(time, Some(me.feet), "went on");
    }
    // Getting unstuck overrides the rest: the keys for a few ticks, the
    // jump on the first. Cancel any unpressed frag/smoke throw so the bot
    // does not turn back into the stuck obstacle once unstick finishes.
    if let Some(decision) = unstick_replay_at(bot, me, here, tactics, tuning, time, route_prog) {
        bot.reflex.cancel_unpressed_throw("unstick");
        return ControlFlow::Break(decision);
    }
    ControlFlow::Continue(())
}
