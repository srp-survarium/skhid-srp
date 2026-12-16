//! Research: which of the team's bots guard its units (the Research bots' design 5.4, `UnitGuard`).
//!
//! Humans leave an owned unit with nobody of theirs inside or within 10 m 53 % of its owned time, and guard the middle unit
//! most (unguarded 42 % of its time, the home 58 %, the far 56 %); a guarded unit has under one player by it on average
//! (0.66 inside or within 10 m). So:
//!
//! - **how many:** the bots the team's plan and its answers leave (`spare`: the living, less the plan's slots and the
//!   answerers sent), at most `per_unit` a unit;
//! - **which units:** ours with no attack on them, the middle first (the one whose ways to the two homes are the most
//!   alike), then the others by the same measure; a unit under attack keeps its guards (they defend it) and gets no new
//!   one (the answers' bots go);
//! - **who:** a unit's guards keep it; then the nearest of the team's living bots not on a unit's stand nor answering an
//!   attack.
//!
//! `per_unit` is the number the bench fits to the table, the same for every tier (`plays::unit_guard`'s). The commander
//! makes the posts each pass (`commander/unit_guards.rs`, after the answers) into `TeamOrders::guards`; the team's
//! UnitGuards read them.

use mapdata::Vec3;

use super::know::{Side, UnitBelief};
use super::view::Place;

/// What the posts read of the team's tuning (`plays::unit_guard::guard_tuning`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GuardTuning {
    /// At most this many guards a unit.
    pub(crate) per_unit: usize,
}

/// The two teams' homes: the middle of each side's spawns (what every player knows of a map).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Homes {
    pub(crate) ours: Vec3,
    pub(crate) theirs: Vec3,
}

/// What the posts are made of: the team's belief of its units and its bots.
pub(crate) struct GuardInput<'a> {
    /// The units as the team believes them, in the config's order.
    pub(crate) units: &'a [UnitBelief],
    /// The units' stations, in the config's order.
    pub(crate) stations: &'a [Vec3],
    pub(crate) homes: Homes,
    /// The team's living bots that may guard (none on a unit's stand nor answering an attack), with their feet.
    pub(crate) free: &'a [(Place, Vec3)],
    /// The team's bots guarding now, each with its unit's index: they keep it.
    pub(crate) guarding: &'a [(Place, u8)],
    /// The bots the plan and the answers leave: the posts' most.
    pub(crate) spare: usize,
    pub(crate) tuning: GuardTuning,
}

/// The team's guards, each with its unit's index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Guards {
    posted: Vec<(u8, Place)>,
}

impl Guards {
    /// Whether the bot at `place` guards unit `unit`.
    pub(crate) fn posts(&self, unit: u8, place: Place) -> bool {
        self.posted.contains(&(unit, place))
    }

    /// The posts, each its unit and its bot (the log's).
    pub(crate) fn posted(&self) -> impl Iterator<Item = (u8, Place)> + '_ {
        self.posted.iter().copied()
    }
}

/// The team's guards now.
pub(crate) fn guards(input: &GuardInput) -> Guards {
    let GuardInput { units, stations, homes, free, guarding, spare, tuning } = *input;
    // Ours, the middle first: the one whose ways to the two homes are the most alike.
    let mut ours: Vec<(usize, Vec3, bool)> = units
        .iter()
        .zip(stations)
        .enumerate()
        .filter(|(_, (unit, _))| unit.owner == Some(Side::Ours))
        .map(|(index, (unit, &station))| (index, station, unit.attack.is_some()))
        .collect();
    let lean = |station: Vec3| (station.distance_xz(homes.ours) - station.distance_xz(homes.theirs)).abs();
    ours.sort_by(|a, b| lean(a.1).total_cmp(&lean(b.1)).then(a.0.cmp(&b.0)));
    let mut posted: Vec<(u8, Place)> = Vec::new();
    // A unit's guards keep it, under attack too.
    for &(index, _, _) in &ours {
        let index = index as u8;
        let kept = guarding.iter().filter(|&&(_, unit)| unit == index).take(tuning.per_unit);
        posted.extend(kept.map(|&(place, _)| (index, place)));
    }
    posted.truncate(spare);
    // Then the nearest free bots, a unit with no attack at a time, the middle first.
    for &(index, station, attacked) in &ours {
        let index = index as u8;
        let have = posted.iter().filter(|&&(unit, _)| unit == index).count();
        if attacked || have >= tuning.per_unit {
            continue;
        }
        let mut near: Vec<(Place, f32)> = free
            .iter()
            .filter(|&&(place, _)| !posted.iter().any(|&(_, p)| p == place) && !guarding.iter().any(|&(p, _)| p == place))
            .map(|&(place, at)| (place, at.distance_xz(station)))
            .collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        for (place, _) in near.into_iter().take(tuning.per_unit - have) {
            if posted.len() >= spare {
                break;
            }
            posted.push((index, place));
        }
    }
    Guards { posted }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::know::TeamKnowledge;
    use crate::v026g::bots::view::UnitsShown;
    use crate::v026g::bots::view::research::tests::{inside, params, rule};
    use research_rule as rr;

    const ONE: GuardTuning = GuardTuning { per_unit: 1 };
    /// A at our home, B in the middle, C at theirs.
    const STATIONS: [Vec3; 3] = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(50.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0)];
    const HOMES: Homes = Homes { ours: Vec3::new(-20.0, 0.0, 0.0), theirs: Vec3::new(120.0, 0.0, 0.0) };

    /// The team's belief: the units of `owners` (0 ours, 1 theirs) full, with one of theirs inside our `attacked`.
    fn units(owners: [Option<u8>; 3], attacked: Option<usize>) -> Vec<UnitBelief> {
        let mut r = rule([0, 0]);
        for (unit, owner) in r.units.iter_mut().zip(owners) {
            if let Some(owner) = owner {
                unit.owner = owner;
                unit.taking = owner;
                unit.progress = rr::FULL;
            }
        }
        if let Some(z) = attacked {
            inside(&mut r, z, 1, 5, 1);
        }
        let mut team = TeamKnowledge::default();
        team.units.read(0, &UnitsShown::of(&r, &params()).unwrap(), 10_000);
        team.units.units().to_vec()
    }

    fn input<'a>(units: &'a [UnitBelief], free: &'a [(Place, Vec3)], guarding: &'a [(Place, u8)], spare: usize) -> GuardInput<'a> {
        GuardInput { units, stations: &STATIONS, homes: HOMES, free, guarding, spare, tuning: ONE }
    }

    fn posted(guards: &Guards) -> Vec<(u8, Place)> {
        guards.posted().collect()
    }

    /// With A and B ours, the middle unit B is guarded first, by its nearest free bot, then A by its own; a unit not ours
    /// is never; the spare bots bound them, and none spare, none.
    #[test]
    fn the_middle_unit_is_guarded_first_by_the_spare_bots() {
        let units = units([Some(0), Some(0), Some(1)], None);
        let x = |x: f32| Vec3::new(x, 0.0, 0.0);
        let free = [(1, x(5.0)), (2, x(45.0)), (3, x(95.0))];
        assert_eq!(posted(&guards(&input(&units, &free, &[], 3))), [(1, 2), (0, 1)]);
        assert_eq!(posted(&guards(&input(&units, &free, &[], 1))), [(1, 2)]);
        assert_eq!(guards(&input(&units, &free, &[], 0)), Guards::default());
        // Two a unit: B takes its two nearest.
        let two = GuardInput { tuning: GuardTuning { per_unit: 2 }, ..input(&units, &free, &[], 2) };
        assert_eq!(posted(&guards(&two)), [(1, 2), (1, 1)]);
    }

    /// A guard keeps its unit over a nearer bot, under attack too; an attacked unit gets no new guard.
    #[test]
    fn guards_keep_their_unit_and_an_attacked_one_gets_no_new_guard() {
        let x = |x: f32| Vec3::new(x, 0.0, 0.0);
        let free = [(1, x(5.0)), (2, x(45.0)), (3, x(60.0))];
        let quiet = units([Some(0), Some(0), Some(1)], None);
        assert_eq!(posted(&guards(&input(&quiet, &free, &[(3, 1)], 3))), [(1, 3), (0, 1)]);
        let attacked = units([Some(0), Some(0), Some(1)], Some(1));
        assert!(attacked[1].attack.is_some());
        assert_eq!(posted(&guards(&input(&attacked, &free, &[(3, 1)], 3))), [(1, 3), (0, 1)]);
        assert_eq!(posted(&guards(&input(&attacked, &free, &[], 3))), [(0, 1)]);
    }
}
