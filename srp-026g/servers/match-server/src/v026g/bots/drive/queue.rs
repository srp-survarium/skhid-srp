use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, Pace, apart, key};

/// Behind a teammate just ahead: the sprint let go, or the walk.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tuning, time, intent, over, using, stepped, ref mut decision, .. } = *ctx;
    // [spacing.queue] A212: a teammate just ahead on the bot's way is not walked into (`apart::queue`, Reynolds' queuing): the sprint is dropped inside `gap_m`, forward too
    // inside `stop_m`. Not on a jump of the route (a sprint jump needs its run-up), not while the fight holds the keys, not in an escape. It only lets keys go: the lip guard
    // below still has the last word.
    #[cfg(test)]
    {
        bot.bench.bench_queue = apart::QueueUse::Idle;
    }
    {
        let queue = tuning.spacing.queue;
        let (next_hold, give) = apart::queue_step(
            bot.walking.queue_hold,
            me,
            view,
            apart::QueueParams {
                gap_m: queue.gap_m.get(),
                stop_m: queue.stop_m.get(),
                cone_deg: queue.cone_deg.get(),
                stepped,
                intended_keys: decision.keys,
                now: time,
            },
        );
        if give != apart::Give::None {
            let used = if bot.motor.lining_up() || bot.motor.jumped().is_some() {
                bot.walking.queue_hold = apart::QueueHold::Free;
                apart::QueueUse::RefusedJump
            } else if intent.hold != 0 || over.strafe != 0 || over.fire || using {
                bot.walking.queue_hold = apart::QueueHold::Free;
                apart::QueueUse::RefusedHeld
            } else if matches!(intent.pace, Pace::Escape(_)) {
                bot.walking.queue_hold = apart::QueueHold::Free;
                apart::QueueUse::RefusedEscape
            } else {
                bot.walking.queue_hold = next_hold;
                let sprinting = decision.keys & key::SPRINT != 0;
                match give {
                    apart::Give::Slow => {
                        decision.keys &= !key::SPRINT;
                        if sprinting { apart::QueueUse::SlowDropped } else { apart::QueueUse::SlowNoSprint }
                    }
                    apart::Give::Stop { abreast } => {
                        decision.keys &= !(key::FORWARD | key::SPRINT);
                        if abreast { apart::QueueUse::Yield } else { apart::QueueUse::Stop }
                    }
                    apart::Give::None => apart::QueueUse::Idle,
                }
            };
            #[cfg(test)]
            {
                bot.bench.bench_queue = used;
            }
            #[cfg(not(test))]
            let _ = used;
        } else {
            bot.walking.queue_hold = next_hold;
        }
    }
    bot.keying.key_tick.after(super::super::key_sources::Stage::Queue, decision.keys);
    ControlFlow::Continue(())
}
