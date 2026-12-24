//! Patch 180: the technical tree's skills the exe computes (docs/notes/technical-skills.md).
//! Every skill travels packed in kit modifier 47 (`spot_enemy_traps`), parsed once by the
//! `technical-skills` crate, which srp shares.
#![forbid(unsafe_code)]

use crate::vostok::{
    Context, Flow, NoExit,
    technical::{self, KitParameter},
};

/// A full removal can rewind a predicted spawn into another kit.
pub fn on_kit_remove(ctx: &mut Context<'_>) -> Flow<NoExit> {
    use crate::vostok::pickup::{self, Site};
    if pickup::removing(ctx) && let Some(player) = pickup::player(ctx, Site::Remove) {
        technical::stop_kit_tank(&player);
    }
    Flow::Continue
}

/// Tank Pocket (413) or Tank Depth (414) at the lobby's kit parameter: a kit with an oxygen tank
/// among its worn items gets the ranks that tank supports. Every kit pocket count of the game is the
/// lobby's (the match takes the kit's pockets as the lobby filled them).
pub fn on_kit_parameter(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(site) = technical::kit_parameter(ctx) else {
        return Flow::Continue;
    };
    let (pockets, size) = site.skills.tank_harness().pockets(site.oxygen_tank);
    let added = match site.parameter {
        KitParameter::Pockets => pockets,
        KitParameter::PocketSize => size,
    };
    if added > 0 {
        technical::add_to_kit_parameter(ctx, f32::from(added));
    }
    Flow::Continue
}

/// Oxygen Rush's end, every simulation tick of every player.
pub fn on_tick(player: &crate::vostok::world::Player<'_>) {
    technical::oxygen_rush_tick(player);
}

/// A new tank has no boost, and its own modifiers' nodes.
pub fn on_tank_construct(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical::tank_construct(ctx);
    Flow::Continue
}
pub fn on_tank_unmade(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical::tank_unmade(ctx);
    Flow::Continue
}

/// Dexterous Hands (401): the take animation of a skilled taker plays faster.
pub fn on_battery_take(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical::battery_take(ctx);
    Flow::Continue
}

/// Dexterous Hands (401): a skilled player's time at an ammo crate counts faster.
pub fn on_resupply_time(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical::resupply_time(ctx);
    Flow::Continue
}

/// Scavenger (443): a grenade kill gives the grenade back.
pub fn on_killed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical::scavenger(ctx);
    Flow::Continue
}
