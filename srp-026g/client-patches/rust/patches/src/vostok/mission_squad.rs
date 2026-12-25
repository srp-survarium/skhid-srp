//! The native side of a mission's squad: what a player holds, looks at and has been hit with, and his input
//! as it comes.

use super::context::Context;
use super::freeze::{clear, player_at};
use super::input::ActionMask;
use super::world::{Player, read};
use crate::raw;

/// Where a player's eye is, and which way it looks (a unit vector).
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: [f32; 3],
    pub look: [f32; 3],
}

/// Whom the hit at `player.hit_dead` has killed.
pub fn hit_dead<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the site's EBX, the live victim.
    Player::of(ctx, unsafe { raw::site::player_hit_dead::victim(ctx) })
}

impl Player<'_> {
    /// The view the use scan goes by (detect_usable_object 0x2D84FF: from +47Ch along +46Ch).
    pub fn view(&self) -> View {
        let eye = self.eye_transform();
        View { eye: [eye[12], eye[13], eye[14]], look: [eye[8], eye[9], eye[10]] }
    }

    /// Whether a hit was deadly and the death is still to come (+33Dh, on_affect 0x2DA49A).
    pub fn hit_dead(&self) -> bool {
        // SAFETY: a live player's byte.
        unsafe { read(self.this.pending_death()) != 0 }
    }

    /// Who plays at `place` of his match now; nobody at one that is out of it.
    pub fn mate(&self, place: srp_validate::Place) -> Option<Self> {
        // SAFETY: a live player's world, which its places' players live with.
        let this = player_at(unsafe { self.this.world_core() }?, place)?;
        Some(Player { this, thread: self.thread })
    }

    /// Whether nothing of the map stands between him and the one at `place`, who is near.
    pub fn is_clear_to(&self, place: srp_validate::Place) -> bool {
        // SAFETY: as `mate`.
        let core = unsafe { self.this.world_core() };
        core.zip(srp_validate::Place::new(self.place())).is_some_and(|(core, own)| clear(core, own, place))
    }

    /// Whether the input he goes by has the use key down.
    pub fn holds_use(&self) -> bool {
        // SAFETY: a live player's word.
        ActionMask::from_bits(unsafe { read(self.this.actions()) }).intersection(ActionMask::USE) != ActionMask::NONE
    }
}

/// A player's input, at `carry.input` (base_player::set_input's entry).
pub struct Input<'t> {
    pub player: Player<'t>,
    /// It has the bit of the key that kills one's own player.
    pub gives_up: bool,
}

impl<'t> Input<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<Input<'t>> {
        use raw::site::carry_input as site;
        // SAFETY: the site's: ECX the live player, the frame its caller's arguments, the input among them.
        let (player, actions) = unsafe { (site::player(ctx), read(site::frame(ctx)?.input()?.actions())) };
        let gives_up = ActionMask::from_bits(actions).intersection(ActionMask::SUICIDE) != ActionMask::NONE;
        Some(Input { player: Player::of(ctx, player)?, gives_up })
    }
}
