//! Patch 520: a player's part of a world is saved and loaded in Rust (docs/PLAN-RUST-ENGINE.md, part 2p). Here is its order:
//! the records of other patches are among the game's own bytes, each where every game looks for it.

#![forbid(unsafe_code)]

use crate::vostok::Context;
use crate::vostok::player_rows;
use crate::vostok::player_state::{Reading, Writing};
use crate::{artefact_carry, artefact_skills, observer_turn, second_sights, srp_modifiers, weapon_pickup};

/// A world keeps what they are.
pub fn on_save(ctx: &mut Context<'_>) {
    let to = Writing::of(ctx);
    let pickup = weapon_pickup::on_save(&to);
    to.everything();
    observer_turn::on_save(&to);
    artefact_carry::on_save(&to);
    second_sights::on_save(&to);
    artefact_skills::on_movement_save(&to);
    // the first stage of a player's kept state in rows: gathered beside the save, and held against it (a switch)
    player_rows::on_saved(&to, pickup);
}

/// They are as a world has them.
pub fn on_load(ctx: &mut Context<'_>) {
    let from = Reading::of(ctx);
    from.begin();
    // Their guns first: what is in their hands is one of them.
    weapon_pickup::on_load(&from);
    let hands = from.life();
    srp_modifiers::on_kit_emptied(&from.player);
    from.kit();
    weapon_pickup::on_animation_restored(&from);
    from.body(hands);
    observer_turn::on_load(&from);
    artefact_carry::on_load(&from);
    second_sights::on_load(&from);
    artefact_skills::on_movement_load(&from);
    from.bodies();
}
