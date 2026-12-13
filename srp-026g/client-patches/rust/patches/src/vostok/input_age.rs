//! The states a world keeps of itself, and an input's age against them
//! (patch 354).
//!
//! game_world_core keeps a state of its world a tick (`history_item`: the
//! list at +2FB8h, +2FC0h its newest, each state's +0C0BA8h the one a tick
//! older) and plays again from one of them when an input comes for a tick
//! it has played. `change_input` first asks whether the input is older than
//! the event horizon (+18FB4h, 500 ms), and moves one that is to a tick of
//! this game's own. [`InputAge`] is an input at that test.
use super::world::read;
use super::{Context, Reg};
use crate::raw;

/// The most states walked in a search: twice the most a world keeps (128,
/// with -debug_hash_mismatch).
const WALK: usize = 256;

/// An input at `change_input`'s test of its age.
#[derive(Clone, Copy)]
pub struct InputAge {
    core: raw::CoreWorld,
    time: u32,
    from_network: bool,
}

impl InputAge {
    /// `change_input.player_age`: EBX the core, EDI the input's time, the
    /// frame's sixth argument whether it came from the network.
    pub fn player(ctx: &Context<'_>) -> Option<InputAge> {
        // SAFETY: at the site EBX is the core change_input was called on and
        // EBP the function's frame, both alive for the call; a byte read once.
        unsafe {
            let core = raw::site::change_input_player_age::core(ctx)?;
            let frame = raw::site::change_input_player_age::frame(ctx)?;
            Some(InputAge { core, time: ctx.reg(Reg::Edi), from_network: read(frame.from_network()) != 0 })
        }
    }

    /// `change_input.profile_age`: EDI the core, ESI the input's time.
    pub fn profile(ctx: &Context<'_>) -> Option<InputAge> {
        // SAFETY: as `player`, with the profile input's registers and frame.
        unsafe {
            let core = raw::site::change_input_profile_age::core(ctx)?;
            let frame = raw::site::change_input_profile_age::frame(ctx)?;
            Some(InputAge { core, time: ctx.reg(Reg::Esi), from_network: read(frame.from_network()) != 0 })
        }
    }

    /// The input's time (ms).
    pub fn time(&self) -> u32 {
        self.time
    }

    /// Whether it came from the server (a relay, or an own input the server
    /// moved), not from this game's keys or a replay.
    pub fn from_network(&self) -> bool {
        self.from_network
    }

    /// The world's present: the newest time it has played.
    pub fn now(&self) -> u32 {
        // SAFETY: the live core's plain word.
        unsafe { read(self.core.maximum_time()) }
    }

    /// The world's event horizon (ms).
    pub fn horizon(&self) -> u32 {
        // SAFETY: the live core's plain word.
        unsafe { read(self.core.event_horizon()) }
    }

    /// Whether the world keeps a state from before the input's time: one it
    /// can go back to and play the input from (the search `discard_input`
    /// makes, 0x27E6B0).
    pub fn has_state_before(&self) -> bool {
        // SAFETY: the history's states are the core's own, linked from the
        // newest to the oldest, alive and unchanged for the hook on the
        // world's thread; each a plain word read.
        unsafe {
            let mut state = self.core.newest_state();
            for _ in 0..WALK {
                let Some(item) = state else { return false };
                if read(item.time()) < self.time {
                    return true;
                }
                state = item.older();
            }
            false
        }
    }
}
