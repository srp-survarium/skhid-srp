use std::ops::ControlFlow;

use super::super::{Bots, nav_log};
use super::WorldFix;

impl Bots {
    /// A walk step shut to it that this world shows crossed.
    pub(super) fn fix_walk_passed(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, before, new_life, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(feet) = feet else {
            return ControlFlow::Continue(());
        };
        let world = &ctx.world;
        // [held fail-fast] A walk step shut to it (its own or the match's dead walk) that the way since the world before
        // crossed: a walk the client makes, opened (`Stuck::walk_passed`; the match hears it made, `DeadLinks::made`).
        if !new_life
            && let Some(world) = world.as_deref()
            && let Some((from_time, from)) = before
        {
            let passed = bot.stuck.walk_passed(&world.grid, from_time, from, feet);
            if passed > 0 {
                let text = format!(
                    "{}walk passed: the way from {} to {} crossed {passed} walk step(s) shut to it: opened",
                    nav_log::PREFIX,
                    nav_log::at(from),
                    nav_log::at(feet)
                );
                bot.logs.nav_log.push(nav_log::Kind::Held, time, text);
            }
        }
        ControlFlow::Continue(())
    }
}
