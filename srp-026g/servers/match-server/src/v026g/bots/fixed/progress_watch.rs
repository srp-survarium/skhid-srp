use std::ops::ControlFlow;

use super::super::{Bots, RouteEnd, stuck};
use super::{OnRoute, WorldFix};

impl Bots {
    /// The progress watch: a body that walks without getting further along its route plans again, and nothing after this stage runs.
    pub(super) fn fix_progress_watch(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, keys, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(OnRoute { feet, leg_held, .. }) = ctx.on_route else {
            return ControlFlow::Break(());
        };
        #[cfg(test)]
        bot.stuck.watch_drop(time, feet, false);
        // The progress watch (`UnstickTuning::progress_ms`): a body that walks without getting further along its route.
        if bot.control.reacts()
            && !leg_held
            && !bot.motor.letting_go()
            && let Some(window_ms) = self.sides.tuning_of(bot.scope()).unstick.progress_ms
            && let Some((route, goal)) = bot.routing.route.as_ref()
        {
            let length = route.length();
            let (s, off) = route.progress_readonly(feet);
            if off < stuck::PROGRESS_OFF_M {
                // On the floor the route walks: the spot kept clear of is compared with the floor heights of a route (`Stuck::clear`).
                let leg = route.floor_point((s + stuck::PROGRESS_LEG_M).min(length));
                if bot.stuck.no_progress(time, s, keys, *goal, length, window_ms, leg) {
                    bot.note(
                        &mut ctx.notes,
                        time,
                        format!("makes no progress: {s:.1} of {length:.1} m along its route in {window_ms} ms; keeps clear of {:?} and plans again", leg.to_array()),
                    );
                    bot.end_route(RouteEnd::NoProgress, time);
                    return ControlFlow::Break(());
                }
            }
        }
        ControlFlow::Continue(())
    }
}
