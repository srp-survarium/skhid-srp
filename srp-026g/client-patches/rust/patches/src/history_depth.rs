//! Patch 353: a game keeps the last second of its world, 21 states, where it
//! kept half a second, 11.
//!
//! A game keeps a state of its world for each 50 ms tick and plays again
//! from one of them when something changes a tick it has played: another
//! player's input that came after its tick, or the server's word that an
//! input of its own was refused or moved. The game takes that word only
//! while it still has the state from before the input (`discard_input`
//! 0x27D820, `move_input` 0x27D2D0: "cannot find game state"); past it the
//! input stays in its world and in no other, and the game is resynced.
//! Live, 2026-12-10: where a line lost 4 to 8 datagrams in a row, a game's
//! inputs reached the server 370 to 520 ms late, were refused, and the word
//! reached the game 450 to 600 ms after their tick, past its 11 states.
//!
//! The count is one number, made where the match's world is sized
//! (`pvp_match_core_cook::on_resources_loaded`, 0x2CBFDC..0x2CC012): 128
//! with `-debug_hash_mismatch`, 1 on a server, and on a game
//! (`max_ping_time_in_ms` + 250) / 50 + 1, 11. The states' pool takes its
//! capacity from the bytes that count makes (0x2D3EA0), in the cook's own
//! room of 112 MiB, which holds the 128. The event horizon (500 ms: which
//! tick is hashed and uploaded, and past which a relayed input is moved)
//! is another number and stays.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, Reg};

/// The states a game keeps: a second of ticks and the state they start
/// from. A verdict on an own input lands 950 ms after its tick at the
/// latest with the server's `DROP_ORDER_LIFE`.
const STATES: u32 = 21;

/// What the cook counted for this world.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kept {
    /// A server's one state: it never plays a tick again.
    Server,
    /// A game's states.
    Game(u32),
}

impl Kept {
    fn of(counted: u32) -> Kept {
        match counted {
            0 | 1 => Kept::Server,
            states => Kept::Game(states),
        }
    }
}

/// The count a game's world is built with: a second at least.
fn widened(states: u32) -> u32 {
    states.max(STATES)
}

pub fn on_history_sized(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Kept::Game(states) = Kept::of(ctx.reg(Reg::Edx)) {
        ctx.set_reg(Reg::Edx, widened(states));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_keeps_a_second_and_never_fewer_than_it_counted() {
        assert_eq!(Kept::of(11), Kept::Game(11));
        assert_eq!(widened(11), 21);
        assert_eq!(widened(26), 26);
        assert_eq!(widened(128), 128);
    }

    #[test]
    fn a_servers_one_state_is_not_a_games() {
        assert_eq!(Kept::of(1), Kept::Server);
    }
}
