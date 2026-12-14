//! The tick's first stage: the bot's reckoned body, as the decision takes it.

use super::super::Bot;
use super::tick::{Reckoned, TickCtx};

impl<'a> TickCtx<'a> {
    /// The bot's body at this tick: where it is reckoned, how it walks and stands, and whether it may jump.
    pub(super) fn reckon(&self, bot: &mut Bot, time: u32) -> Reckoned<'a> {
        let view = self.view;
        let estimate = self
            .tracker
            .body(bot.place)
            .and_then(|body| body.estimate().copied());
        bot.reckoning.held_short_m = self.tracker.body(bot.place).map_or(0.0, |body| body.held_short_since_fix());
        bot.reckoning.walk_cap = self.tracker.body(bot.place).map_or_else(super::super::motor::WalkCap::default, |body| super::super::motor::WalkCap::of_level(body.level()));
        bot.reckoning.footing = self.tracker.body(bot.place).and_then(|body| body.estimate()).map_or(super::super::motor::Footing::Ground, |at| {
            if at.in_jump() || at.fall != super::super::body::Fall::Ground { super::super::motor::Footing::Air } else { super::super::motor::Footing::Ground }
        });
        let me = view.place(bot.place).filter(|p| p.alive);
        // [A318] Whether a jump this tick would go, before the drive spends the bar: the client's gate (`kin.jump_arc`).
        // The client's jump gate has no held-item test (0x2FC230..0x2FC293, PROVEN: a carrier jumps): the bar and the legs.
        let may_jump = bot.effort.stamina.may_jump() && bot.hits.hurt.may_jump(time);
        Reckoned { estimate, me, may_jump }
    }
}
