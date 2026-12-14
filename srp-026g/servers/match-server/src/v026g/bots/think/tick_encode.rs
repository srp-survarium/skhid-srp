//! The tick's decision into the input a client would send.

use super::super::{Bot, Decision};
use super::sent;
use super::tick::Encoded;

/// The reflex's notes of the tick, then its decision encoded, and the kick as sent.
pub(super) fn encode(bot: &mut Bot, time: u32, decision: Decision) -> Encoded {
    if let Some(line) = bot.reflex.take_friend_note() {
        bot.logs.traced.push(line);
    }
    bot.logs.traced.extend(bot.reflex.take_gate_note());
    bot.logs.traced.extend(bot.reflex.take_burst_note());
    let (input, turn) = bot.encoder.encode(time, decision);
    let keys = bot.encoder.keys();
    // [recoil] The part of the pitch turn the kick takes, and the
    // tick's shots: the base pitch moves by the rest.
    let taken = sent(bot, time, keys, turn.1);
    #[cfg(test)]
    {
        if bot.bench.bench_mirror.len() == 8 {
            bot.bench.bench_mirror.pop_front();
        }
        bot.bench.bench_mirror.push_back((time, bot.reflex.seen()));
    }
    Encoded { input, keys, turn, taken }
}
