//! Another player's kit in the lobby's information window (patch 308, crate::player_kit):
//! lobby_menu::fill_victory_screen_player (0x29E2C0) gives the movie an object a kit, with its
//! pockets (`item_slots`) and containers (`artifact_slots`) but not their size, which
//! on_profile_changed gives the player's own kit (root.set_quick_slot_size, 0x222BF0).
use core::{ffi::CStr, marker::PhantomData};

use super::Context;
use super::ui::{set_bool_member, set_uint_member};
use super::world::read;
use crate::{medical_skills, raw};

/// Kit modifier 11h, `pocket_slot_size`: a pocket's units (on_profile_changed's 0x222A93).
const POCKET_SIZE: u32 = 0x11;

/// The kits a profile has (player_profile 0x2F7C50 makes three).
const KITS: u8 = 3;

/// The kit at `lobby_menu.player_kit` (0x29E685): its object in the movie's array, after its
/// counts. Lives for the hook.
pub struct ShownKit<'c> {
    menu: raw::LobbyMenu,
    profile: raw::PlayerProfile,
    kit: u8,
    object: raw::GfxValue,
    hook: PhantomData<&'c Context<'c>>,
}

/// The site's kit; none when the frame holds no profile or a kit index past its three.
pub fn shown<'c>(ctx: &'c Context<'_>) -> Option<ShownKit<'c>> {
    use raw::site::lobby_menu_player_kit as site;
    // SAFETY: the site is fill_victory_screen_player's own, on the lobby's thread: EBX the lobby
    // menu, ESP its frame, the profile its argument and the kit's object made at 0x29E332 and held
    // through the kit's items.
    unsafe {
        let (menu, frame) = (site::menu(ctx)?, site::frame(ctx)?);
        let kit = read(frame.kit_index());
        if kit >= KITS {
            return None;
        }
        Some(ShownKit { menu, profile: frame.profile()?, kit, object: frame.kit(), hook: PhantomData })
    }
}

impl ShownKit<'_> {
    /// The kit's pocket size as the game works out the own kit's: apply_kit_parameter of modifier
    /// 11h on the player's pocket_slot_size (base, skills, worn items and the patches at its
    /// epilogue), its low byte kept (0x222A7D..0x222A87).
    pub fn pocket_size(&self) -> u8 {
        // SAFETY: the hook's lobby menu, its game and the game's dictionary live while the lobby
        // runs; the profile is the frame's, whose kit `self.kit` (below three) apply_kit_parameter
        // reads as fill_victory_screen_player's own calls do (0x29E530).
        unsafe {
            let base = f32::from(read(self.menu.pocket_slot_size()));
            let dictionary = self.menu.game().and_then(|game| game.dictionary());
            let value = raw::engine_apply_kit_parameter(u32::from(self.kit), POCKET_SIZE, base, Some(self.profile), dictionary);
            value as i32 as u8
        }
    }

    /// The kit's technical skills (modifier 47).
    pub fn technical(&self) -> technical_skills::Skills {
        // SAFETY: the frame's profile has three kits, and `self.kit` is below that.
        unsafe { super::technical::parse(self.profile.kits().at(usize::from(self.kit)).modifiers()) }
    }

    /// The kit's medical skills (modifiers 43 and 45).
    pub fn medical(&self) -> medical_skills::Skills {
        // SAFETY: as `technical`.
        unsafe {
            let modifiers = self.profile.kits().at(usize::from(self.kit)).modifiers();
            medical_skills::Skills::parse(read(modifiers.medical_ranks()), read(modifiers.combo_ranks())).unwrap_or_default()
        }
    }

    /// The kit's object's member `name` is the uint `value`; whether it was set.
    pub fn set_uint(&self, name: &CStr, value: u32) -> bool {
        // SAFETY: the kit's object, live for the hook, of the lobby's movie on its thread.
        unsafe { set_uint_member(self.object, name, value) }
    }

    /// The kit's object's member `name` is the bool `value`; whether it was set.
    pub fn set_bool(&self, name: &CStr, value: bool) -> bool {
        // SAFETY: as `set_uint`.
        unsafe { set_bool_member(self.object, name, value) }
    }
}
