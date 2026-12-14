use std::ops::ControlFlow;

use super::super::{Bots, Rng, RouteEnd, signals, stamina};
#[cfg(test)]
use super::super::life_start;
use super::WorldFix;

impl Bots {
    /// A new life: the bot starts afresh, and nothing after this stage runs.
    pub(super) fn fix_life_began(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, new_life, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let team = usize::from(bot.team & 1);
        if new_life && let Some(feet) = feet {
            bot.jump_followed(time, None, "a new life");
            bot.effort.stamina.spawn(time);
            bot.keying.sent_keys = 0;
            bot.end_route(RouteEnd::NewLife, time);
            bot.new_life(self.teams[team].skill.skill, self.tactics.as_ref(), feet);
            bot.life.life_key = signals::life_key(self.static_seed, place, time);
            #[cfg(test)]
            {
                bot.bench.bench_life = Some(life_start::Life::new(time));
            }
            // [A362] The life has no play: the commander chooses one at its next poll, not at its own tick.
            {
                let state = &mut self.teams[team];
                state.next_commander = state.next_commander.min(time);
            }
            // The bar's rates of the kit this life is in; the light kit's by default.
            bot.effort.stamina.set_rates(bot.gear.kit_rates.get(bot.gear.kit).copied().unwrap_or(stamina::Rates::LIGHT));
            // The sprint's gate and this life's bar reserve (`pace.rs`).
            bot.effort.pace.new_life();
            // Drawn from a stream of its own (the spawn's time and the place), so the bot's own random numbers, which every decision shares, are the same with or without the reserve.
            let mut draw = Rng::new(u64::from(time).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ place as u64);
            bot.motor.reserve_for_life(Some(&self.tunings.of(bot.team).pace.reserve), &mut draw);
            // A life begins: the frags its kit in use holds (the tracker refilled it with the world that began the life).
            bot.measured.frag_lives.spawn(self.tracker.frags_left(place));
            bot.note(
                &mut ctx.notes,
                time,
                format!("is alive at {:?} (side {:?})", feet.to_array(), bot.side),
            );
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}
