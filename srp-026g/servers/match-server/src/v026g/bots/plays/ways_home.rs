//! The ways home of a side's carriers that the map keeps ([`kept`]). The side's own traps stay off them (`traps/spot.rs`).

use std::sync::Arc;

use super::Vec3;
use super::memo::Memo;
use super::press::PressFor;
use crate::v026g::bots::objective::Home;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::view::{ArtefactOnMap, BatteryState, MatchView};

/// The ways home of `side`'s carriers (map side `map_side`) that the map keeps (`Tactics::carrier_static_way`, read only: none is
/// searched here), from every stand where the mode's item is taken.
pub(in super::super) fn kept(memo: &Memo, tactics: &Tactics, view: &MatchView, side: Side, map_side: Option<i32>) -> Vec<Arc<Vec<Vec3>>> {
    let (Some(home), Some(to)) = (view.objective().home(), memo.home_of(tactics, view, side)) else { return Vec::new() };
    let stands = match home {
        Home::Container => battery_stands(tactics, view),
        Home::Base => artefact_stands(memo, tactics, view),
    };
    let mut ways: Vec<Arc<Vec<Vec3>>> = Vec::new();
    for stand in stands {
        if !tactics.carrier_key(stand, to, map_side).is_some_and(|key| tactics.carrier_way_kept(key)) {
            continue;
        }
        if let Some(Some(way)) = tactics.carrier_static_way(stand, to, map_side, false)
            && !ways.iter().any(|w| Arc::ptr_eq(w, &way))
        {
            ways.push(way);
        }
    }
    ways
}

/// The stands at the battery spawners and at every battery that lies now.
fn battery_stands(tactics: &Tactics, view: &MatchView) -> Vec<Vec3> {
    let spawners = tactics.world.map.battery_spawners.iter().map(|spawner| spawner.item);
    let lying = view.batteries.iter().filter_map(|battery| match battery {
        BatteryState::Free(at) => Some(*at),
        BatteryState::Carried(_) | BatteryState::Home(_) => None,
    });
    spawners.chain(lying).filter_map(|at| tactics.stand_to_take(at)).collect()
}

/// The stands at the places of Artifact Hunt's artefact and where it lies now.
fn artefact_stands(memo: &Memo, tactics: &Tactics, view: &MatchView) -> Vec<Vec3> {
    let Some(hunt) = view.hunt else { return Vec::new() };
    let rule = hunt.map.take_rule();
    let lying = match view.artefact() {
        Some(ArtefactOnMap::Lying { at, .. }) => Some(at),
        Some(ArtefactOnMap::Carried { .. }) | None => None,
    };
    let mut stands = Vec::new();
    for at in rule.places().into_iter().chain(lying) {
        stands.extend(memo.press_stands(tactics, PressFor::Take { at, rule }).iter().map(|stand| stand.feet));
    }
    stands
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::view::{HuntArtefact, RoundShown};

    /// Where the item lies on the field.
    const AT: Vec3 = Vec3::new(40.0, 0.13, 30.0);

    /// A way home is told once the map keeps it, from a battery's stand and from the artefact's alike, for the side that goes it alone; and none
    /// where nothing is brought home.
    #[test]
    fn a_kept_way_home_is_told_for_a_battery_and_for_the_artefact() {
        for mode in [TeamMode::Batteries, TeamMode::ArtefactHunt, TeamMode::TeamDeathmatch] {
            let mut s = Scenario::field(Mode::Teams(mode));
            s.bot(0, 0, Vec3::new(30.0, 0.0, 30.0));
            let rule = s.view.hunt.map(|hunt| hunt.map.take_rule());
            if let (Some(hunt), Some(take)) = (&mut s.view.hunt, rule) {
                let RoundShown::Play { of, .. } = &mut hunt.round else { panic!("a round is played") };
                *of = HuntArtefact::OnMap(ArtefactOnMap::Lying { at: AT, until: 900_000, take });
            } else {
                s.view.batteries = vec![BatteryState::Free(AT)];
            }
            let ways = |s: &Scenario| kept(&s.memo, &s.tactics, &s.view, Side::FIRST, s.side);
            assert!(ways(&s).is_empty(), "{mode:?}: none searched yet");
            let home = s.memo.home_of(&s.tactics, &s.view, Side::FIRST);
            assert_eq!(home.is_none(), mode == TeamMode::TeamDeathmatch, "{mode:?}");
            let Some(home) = home else { continue };
            let stand = match rule {
                Some(rule) => s.memo.press_stands(&s.tactics, PressFor::Take { at: AT, rule })[0].feet,
                None => s.tactics.stand_to_take(AT).expect("a stand"),
            };
            let way = s.tactics.carrier_static_way(stand, home, s.side, true).flatten().expect("a way home");
            assert_eq!(ways(&s), [way], "{mode:?}");
            assert!(kept(&s.memo, &s.tactics, &s.view, Side::SECOND, Some(1)).is_empty(), "{mode:?}: the other side goes elsewhere");
        }
    }
}
