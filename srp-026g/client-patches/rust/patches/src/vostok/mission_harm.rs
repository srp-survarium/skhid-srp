//! What patch 613 reads of a hit.

use super::context::Context;
use super::world::Player;
use crate::raw;

/// Who is hit.
pub fn victim<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the site's EBX, the live victim.
    Player::of(ctx, unsafe { raw::site::player_hit_begins::victim(ctx) })
}
