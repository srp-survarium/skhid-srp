use std::ops::ControlFlow;

use super::super::Bots;
use super::WorldFix;

impl Bots {
    /// A mission's man's way goes no further than the world has him (`keep_apart::leg`): where the reckoning took him
    /// past a corner and the world did not, he goes back to the leg that leads round it. An ordinary match's bots have
    /// no duty, and go as before.
    pub(super) fn fix_leg_behind(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, .. } = *ctx;
        let (Some(feet), Some(Some(bot))) = (feet, self.bots.get_mut(place)) else {
            return ControlFlow::Continue(());
        };
        let Some((route, _)) = bot.routing.route.as_mut().filter(|_| bot.playing.duty.is_some()) else {
            return ControlFlow::Continue(());
        };
        let points = route.points();
        let ground = |k: usize| [points[k].at.x, points[k].at.z];
        let walk = |k: usize| points[k + 1].jump.is_none() && (points[k].at.y - points[k + 1].at.y).abs() < mapdata::grid::LIP_DROP_M;
        let leg = route.segment().min(points.len().saturating_sub(2));
        if points.len() < 2 {
            return ControlFlow::Continue(());
        }
        let walked = keep_apart::leg::walked_by(leg, [feet.x, feet.z], ground, walk);
        if walked < leg {
            route.back_to(walked);
            bot.note(&mut ctx.notes, time, format!("back to leg {walked} of its route from leg {leg}: the world has it short of there"));
        }
        ControlFlow::Continue(())
    }
}
