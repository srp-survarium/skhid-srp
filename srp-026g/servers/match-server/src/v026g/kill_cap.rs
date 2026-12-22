//! Conservative payment limits for repeated kills of a passive opponent.
//! The games say who killed whom (exe patch 165's table, `srp_validate::world::Deaths`,
//! checked with the rest of a world), so every kill of an enemy counts against that
//! enemy, in a match of two teams and in one each plays alone. An opponent's combat
//! activity raises the allowance, so small, contested matches are not treated as feeding.

use srp_validate::Place;
use survarium::v026g::maps::Sides;
use survarium::v026g::match_msgs::snapshot::{Statistics, event};

use super::battery_cap::cut;
use super::registry;

/// Base allowance against an opponent with no enemy kills.
pub(crate) const MOST_PAID: u32 = 10;
const PER_VICTIM_KILL: u32 = 2;

/// The kill and the kinds of kill that score besides it: cut together, in
/// the same proportion.
const KILL_KINDS: [usize; 5] = [
    event::KILL,
    event::HEADSHOT_KILL,
    event::MELEE_KILL,
    event::SILENT_KILL,
    event::GRENADE_KILL,
];

/// By killer's place, its kills above the allowance of an opponent who is not fighting
/// back. A world without the table of deaths names no killer: nothing is above it.
fn unpaid(statistics: &Statistics, sides: Sides, places: &[registry::Place]) -> Vec<u32> {
    let mut unpaid = vec![0_u32; statistics.players.len()];
    let deaths = statistics.deaths.iter().flatten();
    for (victim, (died, player)) in deaths.zip(&statistics.players).enumerate() {
        let allowed = MOST_PAID + PER_VICTIM_KILL * player.total(event::KILL);
        for (by, counts) in died.hands() {
            let killer = by.map(Place::index).filter(|&killer| registry::enemies(sides, places, killer, victim));
            if let Some(unpaid) = killer.and_then(|killer| unpaid.get_mut(killer)) {
                *unpaid += u32::from(counts.deaths()).saturating_sub(allowed);
            }
        }
    }
    unpaid
}

/// A player's kills cut: the place, its kills and the kills it is paid.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Cut {
    pub place: usize,
    pub counted: u32,
    pub paid: u32,
}

/// Pay ten kills of each opponent, plus two per enemy kill that opponent made, in a match of
/// `sides` with the roster `places`.
pub(crate) fn cap(statistics: &mut Statistics, sides: Sides, places: &[registry::Place]) -> Vec<Cut> {
    // Of the original totals of every victim, before any is cut: roster order must not
    // change what a player is paid.
    let unpaid = unpaid(statistics, sides, places);
    let mut cuts = Vec::new();
    for (place, (player, unpaid)) in statistics.players.iter_mut().zip(unpaid).enumerate() {
        let counted = player.total(event::KILL);
        let paid = counted.saturating_sub(unpaid);
        if paid == counted {
            continue;
        }
        for kind in KILL_KINDS {
            let had = player.total(kind);
            if had > 0 {
                let keep = u64::from(had) * u64::from(paid) / u64::from(counted);
                cut(&mut player.events[kind], keep as u32);
            }
        }
        cuts.push(Cut {
            place,
            counted,
            paid,
        });
    }
    cuts
}

#[cfg(test)]
mod tests;
