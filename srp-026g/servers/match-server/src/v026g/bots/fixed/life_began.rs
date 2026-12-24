use std::ops::ControlFlow;

use super::super::commander::Wake;
use super::super::{Bots, Note, Place, Rng, RouteEnd, Vec3, signals};
use super::WorldFix;

impl Bots {
    /// A new life: the bot starts afresh, and nothing after this stage runs.
    pub(super) fn fix_life_began(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, new_life, .. } = *ctx;
        if !matches!(self.bots.get(place), Some(Some(_))) {
            return ControlFlow::Break(());
        }
        if new_life && let Some(feet) = feet {
            self.begin_life(place, time, feet, &mut ctx.notes);
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    /// The bot at `place`, if one plays there, starts a life at `feet`: nothing of the last one is left but what a bot keeps over its lives.
    pub(in super::super) fn begin_life(&mut self, place: Place, time: u32, feet: Vec3, notes: &mut Vec<Note>) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        let slot = self.sides.slot_of(bot.side);
        bot.jump_followed(time, None, "a new life");
        bot.effort.stamina.spawn(time);
        bot.keying.sent_keys = 0;
        bot.end_route(RouteEnd::NewLife, time);
        bot.new_life(self.sides.crew_of(slot).life_skill(), self.tactics.as_ref(), feet);
        bot.life.life_key = signals::life_key(self.static_seed, place, time);
        bench!(bot.bench.life_began(time));
        // [A362] The life has no play: the commander chooses one at its next poll, not at its own tick.
        self.sides.side_mut(slot).clock.wake(Wake::By(time));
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
            notes,
            time,
            format!("is alive at {:?} (side {:?})", feet.to_array(), bot.map_side),
        );
    }
}
