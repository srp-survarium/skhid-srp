use std::ops::ControlFlow;

use super::super::{Bots, REPLAN_ERROR_M, RouteEnd, stuck};
use super::{OnRoute, WorldFix};

impl Bots {
    /// A reckoning this world shows too far off: the route is planned again.
    pub(super) fn fix_reckoning_off(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(OnRoute { goal, gap, .. }) = ctx.on_route else {
            return ControlFlow::Break(());
        };
        #[cfg(test)]
        let after_gap = gap.is_some_and(|gap| gap >= stuck::FIX_GAP_MS);
        let error = self
            .tracker
            .body(place)
            .and_then(|body| body.last_error())
            .unwrap_or(0.0);
        if error > REPLAN_ERROR_M {
            #[cfg(test)]
            if after_gap {
                stuck::fix_gaps::count(2);
            }
            bot.note(
                &mut ctx.notes,
                time,
                format!(
                    "was {error:.1} m off its reckoning; plans again to {:?}{}",
                    goal.to_array(),
                    stuck::gap_note(gap)
                ),
            );
            bot.end_route(RouteEnd::ReckoningError, time);
        }
        ControlFlow::Continue(())
    }
}
