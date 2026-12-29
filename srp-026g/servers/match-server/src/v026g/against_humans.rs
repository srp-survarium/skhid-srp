//! What the humans of a public match against the server's bots did to each
//! other (`docs/notes/kd-balance.md`, "What a match counts"): the K/D the sides
//! are made with and the site's totals count those kills and deaths of it
//! alone, none of its bots' (the owner, 2026-12-14: "bots should almost not
//! exist in stats").
//!
//! The games say who killed whom: every death is in the world's statistics
//! by its victim and the place the game credits with it (exe patch 165's
//! table, `srp_validate::world::Deaths`, checked with the rest of a world).
//! A death counts here when both are humans of different sides: a kill for
//! the one, with how it was dealt, a death for the other. The game counts a
//! kill for an enemy alone, so a teammate's is none; the world's and a
//! place's own hand are nobody's.

use session::v026g::level_stats::AgainstHumans;
use srp_validate::world::PlaceDeaths;
use survarium::v026g::maps::Sides;

use super::registry::{Place, enemies};

/// By roster place, what it did to the match's other humans: `deaths` is a
/// trusted world's table, by victim, `places` who plays each place of a match
/// of `sides`. `None` for a place that killed no human and died at no human's
/// hand, a bot's too.
pub(crate) fn of(deaths: &[PlaceDeaths], sides: Sides, places: &[Place]) -> Vec<Option<AgainstHumans>> {
    let mut fights = vec![AgainstHumans::default(); places.len()];
    for (victim, died) in deaths.iter().enumerate() {
        for (by, counts) in died.hands() {
            let Some(killer) = by.map(srp_validate::Place::index) else {
                continue;
            };
            let (Some(of), Some(by)) = (places.get(victim), places.get(killer)) else {
                continue;
            };
            if of.is_bot() || by.is_bot() || !enemies(sides, places, killer, victim) {
                continue;
            }
            if let Some(fights) = fights.get_mut(victim) {
                fights.deaths += u32::from(counts.deaths());
            }
            if let Some(fights) = fights.get_mut(killer) {
                fights.kills += u32::from(counts.deaths());
                fights.headshots += u32::from(counts.headshots());
                fights.melee_kills += u32::from(counts.melee());
                fights.grenade_kills += u32::from(counts.grenade());
            }
        }
    }
    fights
        .into_iter()
        .map(|fights| Some(fights).filter(|fights| fights.kills > 0 || fights.deaths > 0))
        .collect()
}

#[cfg(test)]
mod tests;
