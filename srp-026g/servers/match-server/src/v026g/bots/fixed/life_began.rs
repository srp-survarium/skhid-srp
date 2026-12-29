use std::ops::ControlFlow;

use super::super::commander::Wake;
use super::super::{Bots, Rng, RouteEnd, signals};
use super::WorldFix;

impl Bots {
    /// A new life: the bot starts afresh, and nothing after this stage runs.
    pub(super) fn fix_life_began(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, new_life, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let slot = self.sides.slot_of(bot.scope());
        if new_life && let Some(feet) = feet {
            bot.jump_followed(time, None, "a new life");
            bot.effort.stamina.spawn(time);
            bot.keying.sent_keys = 0;
            bot.end_route(RouteEnd::NewLife, time);
            let kind = bot.features.alert.kind();
            let mut skill = self.sides.crew_of(slot).life_skill_of(kind.skill);
            skill.aim = (skill.aim * kind.aim_skill_scale.get()).clamp(0.0, 1.0);
            bot.new_life(skill, self.tactics.as_ref(), feet);
            bot.reflex.set_aim_spread(kind.aim_spread);
            bot.reflex.set_panic_bloom(kind.panic_bloom);
            bot.life.life_key = signals::life_key(self.static_seed, place, time);
            bench!(bot.bench.life_began(time));
            // [A362] The life has no play: the commander chooses one at its next poll, not at its own tick.
            self.sides.state_mut(slot).clock.wake(Wake::By(time));
            // The bar's rates of the kit this life is in; the light kit's by default.
            bot.effort.stamina.set_rates(bot.gear.rates());
            // The sprint's gate and this life's bar reserve (`pace.rs`).
            bot.effort.pace.new_life();
            // Drawn from a stream of its own (the spawn's time and the place), so the bot's own random numbers, which every decision shares, are the same with or without the reserve.
            let mut draw = Rng::new(u64::from(time).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ place as u64);
            bot.motor.reserve_for_life(Some(&self.sides.tuning(slot).pace.reserve), &mut draw);
            // A life begins: the frags its kit in use holds (the tracker refilled it with the world that began the life).
            bot.measured.frag_lives.spawn(self.tracker.frags_left(place));
            bot.note(
                &mut ctx.notes,
                time,
                format!("is alive at {:?} (side {:?})", feet.to_array(), bot.map_side),
            );
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}
