//! What may still take keys out of the tick's decision: the jump test, and a blind bot's stop.

use super::super::{Bot, Decision, stuck};
use super::tick::TickCtx;

impl TickCtx<'_> {
    /// The decision, less the keys it may not send.
    pub(super) fn gate(&mut self, bot: &mut Bot, time: u32, mut decision: Decision) -> Decision {
        let tuning = self.tuning;
        #[cfg(feature = "jump-test")]
        if let Some(test) = self.jump_test.as_mut() {
            test.quiet(bot.place, &mut decision);
            test.motor_seen(bot, time, decision.keys);
        }
        // Blind: the last world is older than the tuned limit; the reckoning alone does not walk it on.
        if let Some(limit) = tuning.unstick.blind_stop_ms
            && self.tracker.body(bot.place).and_then(|body| body.fix()).is_some_and(|fix| time.saturating_sub(fix.time) >= limit)
            && decision.keys & stuck::BLIND_KEYS != 0
        {
            decision.keys &= !stuck::BLIND_KEYS;
            bot.clocks.blind_since.get_or_insert(time);
            #[cfg(test)]
            stuck::blind::count(0);
        }
        decision
    }
}
