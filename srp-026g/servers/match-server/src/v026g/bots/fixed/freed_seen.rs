use std::ops::ControlFlow;

use super::super::Bots;
use super::WorldFix;

impl Bots {
    /// The body's fall lock, and the stuck spots this world shows it off.
    pub(super) fn fix_freed_seen(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(feet) = feet else {
            return ControlFlow::Continue(());
        };
        bot.stuck.track_fall(time, feet, true);
        // [NV2] The stuck spots the body is off; [NV1] a hop that got it off its spot.
        if let Some(freed) = bot.stuck.seen(time, feet) {
            bot.note(
                &mut ctx.notes,
                time,
                format!(
                    "unstick: freed by its hop: {:.1} m off the spot {:.1} s after it",
                    freed.moved_m,
                    f64::from(freed.after_ms) / 1_000.0
                ),
            );
        }
        ControlFlow::Continue(())
    }
}
