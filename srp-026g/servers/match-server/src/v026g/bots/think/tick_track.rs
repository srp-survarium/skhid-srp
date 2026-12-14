//! The tick's input into the bot's own reckoned body, and out to the match.

#[cfg(test)]
use super::super::key;
use super::super::{Bot, Made};
use super::tick::{Encoded, TickCtx};

impl TickCtx<'_> {
    /// The tracker moves the bot's body by the keys and the turn as sent, under the bot's own gates.
    pub(super) fn track(&mut self, bot: &mut Bot, time: u32, may_jump: bool, encoded: &Encoded) {
        let Self { tuning, world, .. } = *self;
        let Encoded { keys, turn, taken, .. } = *encoded;
        self.tracker.set_may_jump(bot.place, may_jump);
        // [2e] The bot's own sprint gates for its reckoned body: its reload and its gun's aim time (`kin.sprint_gates`).
        self.tracker.set_own_gates(
            bot.place,
            bot.reflex.reload_note().map(|reload| (reload.at, reload.until)),
            bot.reflex.held_gun().aim_ms,
            bot.effort.stamina.low(),
        );
        #[cfg(test)]
        let input_span = super::super::bench_cpu::Span::begin();
        self.tracker.input(
            bot.place,
            time,
            keys,
            (turn.0, turn.1 + taken),
            bot.reflex.kick(),
            &tuning.kin,
            world,
        );
        #[cfg(test)]
        input_span.end(super::super::bench_cpu::Part::Input);
        #[cfg(test)]
        if keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0
            && let Some(life) = bot.bench.bench_life.take()
        {
            super::super::life_start::moved(life, time);
        }
    }

    /// The input, if one is needed, to the poll's.
    pub(super) fn send(&mut self, bot: &Bot, time: u32, encoded: Encoded) {
        let Encoded { input, .. } = encoded;
        if let Some(input) = input {
            self.made.push(Made {
                place: bot.place,
                time,
                input,
            });
        }
    }
}
