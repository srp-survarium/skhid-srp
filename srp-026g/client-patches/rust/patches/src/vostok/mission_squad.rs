//! The native side of a mission's squad: what a player holds, looks at and has been hit with, and his input
//! as it comes.

use super::context::Context;
use super::input::ActionMask;
use super::world::{Player, read};
use crate::raw;

/// Where a player's eye is, and which way it looks (a unit vector).
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: [f32; 3],
    pub look: [f32; 3],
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
