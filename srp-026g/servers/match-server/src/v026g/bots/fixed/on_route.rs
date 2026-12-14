use std::ops::ControlFlow;

use super::super::{Bots, escape, legs};
#[cfg(test)]
use super::super::stuck;
use super::{OnRoute, WorldFix};

impl Bots {
    /// What the watches after it go by ([`OnRoute`]); a body with no feet or no route has none, and nothing after this stage runs.
    pub(super) fn fix_on_route(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(feet) = feet else {
            return ControlFlow::Break(());
        };
        let Some((_, goal)) = bot.routing.route.as_ref() else {
            return ControlFlow::Break(());
        };
        let goal = *goal;
        let meant = self.tracker.body(place).and_then(|body| body.last_meant());
        let meant_net = self.tracker.body(place).and_then(|body| body.last_meant_net());
        // The time since the world before: a long one is noted with the notes that follow it and counted.
        let gap = self.tracker.body(place).and_then(|body| body.gap_of(time));
        #[cfg(test)]
        let after_gap = gap.is_some_and(|gap| gap >= stuck::FIX_GAP_MS);
        #[cfg(test)]
        if after_gap {
            stuck::fix_gaps::count(0);
        }
        // [pockets] A try at a pocket's exit runs up to its rim and jumps:
        // not stuck, and the try has its own clock (`escape::TRY_MS`). No
        // note, no spot for the team, no recovery fighting the try.
        let trying = bot
            .stuck
            .escape
            .as_ref()
            .is_some_and(escape::Escape::trying);
        // [A325f] Both legs holding `leg_damage`: the client stands it whatever its keys until the first ends (`legs`): not
        // stuck, and no watch counts the stand (the walk watch, the progress watch).
        let leg_held = bot.hits.hurt.leg_damage.at(time) == legs::LegGate::Stand;
        ctx.on_route = Some(OnRoute { feet, goal, meant, meant_net, gap, trying, leg_held });
        ControlFlow::Continue(())
    }
}
