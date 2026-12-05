//! How far a replay reads its records this frame (`replay.read_until`, read_replay_to 0x1EDEF0):
//! the game reads every record before `(frame time / 50 + 1) * 50` and applies each at once, at
//! its own time (replay_sur.md, "Playing"). A lower bound leaves the later records for a later
//! frame, whose world is then past them: each is applied in the past, as a late input in a match
//! (change_input -> insert_impl 0x2D1100 lowers the valid mark; game_world_core::move 0x2D2E40
//! loads the kept world before it at 0x2D2FF0 and plays the ticks again).
use super::{Context, Reg};
use crate::raw;

/// The match time (ms) the replay reads its records up to, this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadUntil(u32);

impl ReadUntil {
    /// At `replay.read_until`.
    pub fn at(ctx: &Context<'_>) -> ReadUntil {
        use raw::site::replay_read_until as site;
        // SAFETY: the site's EDX, a plain u32 the function just computed.
        ReadUntil(unsafe { site::until(ctx) })
    }

    pub fn ms(self) -> u32 {
        self.0
    }

    /// The records read up to `ms` instead (never later than the game's own bound: a record read
    /// early is applied early, which this is not for).
    pub fn lower_to(self, ctx: &mut Context<'_>, ms: u32) {
        if ms < self.0 {
            ctx.set_reg(Reg::Edx, ms);
        }
    }
}
