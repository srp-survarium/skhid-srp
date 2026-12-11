//! Patch 354: a relayed input that comes after the event horizon is played
//! at its tick while the world still keeps a state from before it.
//!
//! The server relays every input at one tick to every game. A game that
//! gets a relay more than its event horizon (500 ms) after the tick does
//! not play it there: `change_input` moves it to a tick of this game's own
//! ("input is moved", 0x1FAD4D), so its world differs from every other from
//! that tick on, and it is resynced. That was all the game could do while
//! it kept the horizon's 11 states. It keeps 21 (patch 353): a relay up to
//! 950 ms old still has the state it needs, and is played at its tick, as
//! in every other game.
//!
//! Only an input from the server. This game's own input, made late after a
//! long frame, is still moved: the server has not seen it at that tick.
//! Past the kept states the relay is moved, as before. Nothing here says
//! how late an input may be relayed at its tick: that is the server's rule.
#![forbid(unsafe_code)]

use crate::vostok::input_age::InputAge;
use crate::vostok::{Context, Flow, NoExit, Reg};

/// What `change_input` does with an input by its age.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// The game's own test, against the event horizon.
    Horizon,
    /// A relayed input older than the horizon that the world can still be
    /// played again from: it stays at its tick, `age` ms back.
    Kept { age: u32 },
}

fn verdict(now: u32, horizon: u32, time: u32, from_network: bool, has_state_before: impl FnOnce() -> bool) -> Verdict {
    let older = time.saturating_add(horizon) <= now;
    if from_network && older && has_state_before() {
        Verdict::Kept { age: now - time }
    } else {
        Verdict::Horizon
    }
}

/// The game's test keeps an input at its tick when its time and what EAX
/// holds here are past the present; EAX is the horizon in the game's code.
fn apply(ctx: &mut Context<'_>, input: Option<InputAge>) -> Flow<NoExit> {
    let Some(input) = input else { return Flow::Continue };
    match verdict(input.now(), input.horizon(), input.time(), input.from_network(), || input.has_state_before()) {
        Verdict::Horizon => Flow::Continue,
        Verdict::Kept { age } => {
            ctx.set_reg(Reg::Eax, age.saturating_add(1));
            Flow::Skip
        }
    }
}

pub fn on_player_age(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let input = InputAge::player(ctx);
    apply(ctx, input)
}

pub fn on_profile_age(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let input = InputAge::profile(ctx);
    apply(ctx, input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relay_inside_the_horizon_is_the_games_own_matter() {
        assert_eq!(verdict(10_000, 500, 9_550, true, || true), Verdict::Horizon);
        assert_eq!(verdict(10_000, 500, 10_200, true, || true), Verdict::Horizon);
    }

    #[test]
    fn a_relay_past_the_horizon_stays_at_its_tick_while_a_state_before_it_is_kept() {
        assert_eq!(verdict(10_000, 500, 9_500, true, || true), Verdict::Kept { age: 500 });
        assert_eq!(verdict(10_020, 500, 9_100, true, || true), Verdict::Kept { age: 920 });
        assert_eq!(verdict(10_000, 500, 9_000, true, || false), Verdict::Horizon);
    }

    #[test]
    fn an_own_input_is_never_kept_past_the_horizon() {
        assert_eq!(verdict(10_000, 500, 9_300, false, || true), Verdict::Horizon);
    }
}
