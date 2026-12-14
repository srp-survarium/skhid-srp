use std::ops::ControlFlow;

use super::super::Bots;
#[cfg(test)]
use super::super::stuck;
use super::WorldFix;

impl Bots {
    /// A blind stop ended by this world.
    pub(super) fn fix_blind_ended(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        // A world ends a blind stop (`UnstickTuning::blind_stop_ms`); its reckoning is put right by the world itself.
        if bot.clocks.blind_since.is_some() && self.tracker.body(place).and_then(|body| body.fix()).is_some_and(|last| last.time == time) {
            bot.clocks.blind_since = None;
            #[cfg(test)]
            {
                stuck::blind::count(1);
                if self.tracker.body(place).and_then(|body| body.last_error()).is_some_and(|error| error < stuck::BLIND_NEEDLESS_M) {
                    stuck::blind::count(2);
                }
            }
        }
        ControlFlow::Continue(())
    }
}
