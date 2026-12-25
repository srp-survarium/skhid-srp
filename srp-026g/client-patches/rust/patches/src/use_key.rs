//! Whose the use key is.
//!
//! More than one thing can ask for it from where a player stands and looks. Here, and here alone, stands who goes before
//! whom: [`claim`] for what his own game shows him and makes of his press, and [`a_mate_goes_first`] for what every game
//! computes of it. The movies show one prompt, that of whoever has the key.
#![forbid(unsafe_code)]

use crate::mission_squad::Medkit;
use crate::use_scan::rule::Found;
use crate::vostok::Context;
use crate::vostok::world::Player;
use crate::{
    artefact_carry, artefact_hunt, catch_battery, mission_panel, mission_squad, range_desk, technical_return_to_sender,
    use_scan, weapon_pickup,
};

/// Who has the key, the first in this order that asks for it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// A fallen mate whom he can help up (patch 609). He dies if he waits; whatever lies beside him does not run away.
    Mate,
    /// What the prompt of a mission's story names: the match server hears the key itself.
    Story,
    /// The artefact of Artifact Hunt or of Catch the Artifact, whose own patch tells its prompt.
    Round,
    /// A live grenade to throw back (patch 180): it is about to explode.
    Grenade(technical_return_to_sender::Prompt),
    /// An artefact that a teammate holds out, or that lies there (patch 78).
    Artefact,
    /// A dropped gun (patch 85). Before it goes what the game's own scan takes, a battery, a container, a crate or a
    /// trap: [`is_the_games`], which is asked only where there is a gun or a desk, for it shoots a ray.
    Gun(weapon_pickup::Prompt),
    /// The shooting range's desk, behind the game's own scan too.
    Desk,
}

/// Who has the key of this game's own `player`, at the hud's frame. Who is behind the first is told that there is nothing
/// to take, so a press is no command of his.
pub fn claim(ctx: &Context<'_>, player: Option<&Player<'_>>) -> Option<Claim> {
    let thread = ctx.thread();
    technical_return_to_sender::aim(ctx, None);
    weapon_pickup::aim(ctx, None);
    range_desk::aimed(thread, None);
    let player = player?;
    if a_mate_goes_first(player) {
        return Some(Claim::Mate);
    }
    if mission_panel::prompts(thread) {
        return Some(Claim::Story);
    }
    if artefact_hunt::offers(player) || catch_battery::offers(player) {
        return Some(Claim::Round);
    }
    if let Some(grenade) = technical_return_to_sender::aim(ctx, Some(player)) {
        return Some(Claim::Grenade(grenade));
    }
    if artefact_carry::offers(ctx, player) {
        return Some(Claim::Artefact);
    }
    if let Some(gun) = weapon_pickup::aim(ctx, Some(player)) {
        return Some(Claim::Gun(gun));
    }
    let desk = range_desk::aims(thread, Some(player))?;
    range_desk::aimed(thread, Some(desk));
    Some(Claim::Desk)
}

/// Whether `player` could help a fallen mate up with the key now. Every game comes to the same for every player.
pub fn a_mate_goes_first(player: &Player<'_>) -> bool {
    mission_squad::could_help(player).is_some_and(|(_, medkit)| medkit != Medkit::Nobodys)
}

/// Whether the key would take something of the game's own.
pub fn is_the_games(player: &Player<'_>) -> bool {
    matches!(use_scan::detect(player), Some(Found::Usable(_)))
}
