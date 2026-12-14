use std::ops::ControlFlow;

use super::super::{Bots, nav_log};
use super::WorldFix;

impl Bots {
    /// A fall between the two worlds that no route planned, for the log.
    pub(super) fn fix_fall_seen(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, before, reckoned, new_life, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(feet) = feet else {
            return ControlFlow::Continue(());
        };
        let world = &ctx.world;
        if !new_life
            && let Some(fall) = before.and_then(|before| nav_log::Fall::between(before, (time, feet), reckoned))
            && fall.planned() != Some(true)
        {
            // [owner-5 R4] The route's word on it: planned by a drop at that edge or the model going down it, and
            // the route's next link.
            // [A388] And both bodies' word on the edge at the world before it (decision-neutral).
            let fall = match world.as_deref() {
                Some(world) => {
                    let edge = nav_log::EdgeWord::at(&world.grid, fall.from, None);
                    nav_log::Fall { edge: Some(edge), ..fall.of_route(&world.grid, bot.routing.route.as_ref().map(|(route, _)| route)) }
                }
                None => fall,
            };
            bot.logs.nav_log.push(nav_log::Kind::Fall, time, fall.line());
        }
        ControlFlow::Continue(())
    }
}
