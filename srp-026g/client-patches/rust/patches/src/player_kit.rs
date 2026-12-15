//! Patch 308: another player's kit in the lobby's information window carries its pockets' size and
//! the skills that change what its items take of them (docs/notes/client_patch.md "Another
//! player's pockets").
//!
//! lobby_menu::fill_victory_screen_player gives the movie each kit with its pockets and containers
//! (`item_slots`, `artifact_slots`) and nothing of a pocket's units. The movie drew another
//! player's pocket at five units with the viewer's skills: an RGD-5 in a pocket of two showed one
//! cell, an empty one and three red ones, where the player's own lobby shows one cell, one red and
//! three empty. Each kit's object now gets `pocket_size` (the kit's modifier 11h worked out as
//! for the player's own kit, root.set_quick_slot_size) and the three pocket skills of the kit's
//! modifiers, as the movie's PocketRules reads them. Only the lobby: nothing a match computes.
#![forbid(unsafe_code)]

use technical_skills::{Stack, StackUnits};

use crate::vostok::{Context, Flow, NoExit, player_kit};

/// fill_victory_screen_player after a kit's counts: the kit's pockets, before its items.
pub fn on_kit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(kit) = player_kit::shown(ctx) {
        let technical = kit.technical();
        let heavy = |stack| technical.stack_units(stack) == StackUnits::OneAndHalf;
        kit.set_uint(c"pocket_size", u32::from(kit.pocket_size()));
        kit.set_bool(c"additional_medicine", kit.medical().additional_medicine());
        kit.set_bool(c"heavy_grenades", heavy(Stack::Grenades));
        kit.set_bool(c"heavy_traps", heavy(Stack::Traps));
    }
    Flow::Continue
}
