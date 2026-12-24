//! Artifact Hunt on a built map: whether the bots can play it there, and what a reader should know of the map before it is offered
//! ([`check_built`], run by `srp-build-maps` on every project of the mode). It decides nothing in a match: the stands are the ones a match's
//! load makes (`plays::grab::stands_for`, kept in `plays::memo`), and no file or key hangs on it.
//!
//! **The build fails** when
//! - a place where the artefact appears has no stand (a floor bots walk to, from which USE takes it), or a side's spawns reach none of them;
//! - a base has no stand, or its own side's spawns reach none: a base whose box is larger, or farther from its place, than the search
//!   looks is found here and not in a match;
//! - a side has no way home from a place it can take the artefact at, for a body that cannot sprint, as its carrier cannot
//!   ([`Tactics::carrier_static_way`]).
//!
//! **The report** says, and does not judge,
//! - of each place and each base, how many of its stands lie in ground closed to a side (the other side's spawn area);
//! - of each place and side, how long the walk home is, and whether another passage leads there too (`lane_draw::two_lanes`): where there is
//!   none, nobody can be sent to a carrier's next-best way;
//! - of each side, the ground closed to the other one in which a man stands unseen from all ground that is open to it: there he can keep the
//!   artefact with no bot to see him.

use std::collections::BTreeMap;

use mapdata::{NodeId, Vec3};

use super::lane_draw::{self, TwoLanes};
use super::maps::Maps;
use super::nav_log::at as said;
use super::plays::grab::{PressFor, Stand, stands_for};
use super::side::Team;
use super::tactics::{Tactics, WayTo};
use super::unit_spots::built_tactics;
use super::view::{CHEST, TakeRule, still_eye};

/// The two teams. A map's side has its team's number: the content puts each base on its own team's side (`scripts/mode-maps/make.py`,
/// `check_sides`).
const TEAMS: [Team; 2] = [Team::First, Team::Second];

/// A spawn's floor is found within this across, metres (as the grid's build finds it).
const FLOOR_M: f32 = 1.5;
/// Ground closed to a side is looked at a man a cell of this size, metres: what is over a man's head is another cell ([`STOREY_M`]).
const CELL_M: f32 = 1.0;
/// ... from one floor of the open ground a cell of this size, metres.
const EYES_CELL_M: f32 = 2.0;
const STOREY_M: f32 = 2.0;
/// A man is seen from as far as this, metres: a rifle's fight (GUESS).
const SEEN_FROM_M: f32 = 60.0;
/// Where most unseen men stand together is said by those within this, metres.
const TOGETHER_M: f32 = 5.0;

/// The check of `project`'s built map in `maps` for a match by `params`, one of the project's configs. The report's lines, or why the map is
/// no map for the bots.
pub fn check_built(maps: &Maps, project: &str, params: &'static artefact_hunt_rule::Params) -> Result<Vec<String>, String> {
    check(&built_tactics(maps, project)?, TakeRule::Hunt(params))
}

/// The number of `team`'s side on the map.
fn side_of(team: Team) -> i32 {
    team.index() as i32
}

/// What USE is pressed for at one place, and the stands there.
struct Spot {
    press: PressFor,
    stands: Vec<(NodeId, Stand)>,
}

impl Spot {
    fn of(tactics: &Tactics, press: PressFor) -> Self {
        let grid = &tactics.world.grid;
        let on_floor = |stand: Stand| (grid.locate(stand.feet, 0.1).expect("a floor's own place"), stand);
        Self { press, stands: stands_for(tactics, press).into_iter().map(on_floor).collect() }
    }

    /// Its stands on ground that `team` may enter.
    fn open_to(&self, tactics: &Tactics, team: Team) -> impl Iterator<Item = &(NodeId, Stand)> {
        self.stands.iter().filter(move |&&(node, _)| tactics.spawn_ok(node, Some(side_of(team)), false))
    }

    /// How many of its stands lie in ground closed to a side, for the report: nothing where none does.
    fn closed_line(&self, tactics: &Tactics) -> String {
        let closed = TEAMS.map(|team| (team, self.stands.len() - self.open_to(tactics, team).count()));
        closed.iter().filter(|(_, count)| *count > 0).map(|(team, count)| format!(", {count} closed to side {}", team.index())).collect()
    }
}

/// The floors of `team`'s spawn points.
fn spawns_of(tactics: &Tactics, team: Team) -> Vec<NodeId> {
    let points = tactics.spawns.of_side(Some(side_of(team)));
    points.filter_map(|spawn| tactics.world.grid.locate(spawn.position, FLOOR_M)).collect()
}

/// How many of `spot`'s stands `team` walks to from a spawn point of its own, whatever ground is closed to it: that is the report's to say.
fn reached(tactics: &Tactics, team: Team, spot: &Spot) -> usize {
    let spawns = spawns_of(tactics, team);
    let leads = |from: NodeId, to: NodeId| tactics.reach(from, Some(side_of(team)), true).way(to) != WayTo::Never;
    spot.stands.iter().filter(|&&(node, _)| spawns.iter().any(|&from| leads(from, node))).count()
}

/// [`check_built`] on a map at hand.
fn check(tactics: &Tactics, rule: TakeRule) -> Result<Vec<String>, String> {
    let (mut report, mut wrong) = (Vec::new(), Vec::new());
    let spots = PressFor::of_map(rule).into_iter().map(|press| Spot::of(tactics, press));
    let (places, bases): (Vec<Spot>, Vec<Spot>) = spots.partition(|spot| matches!(spot.press, PressFor::Take { .. }));
    let bases: [Spot; 2] = bases.try_into().map_err(|_| "a mode with no base a team".to_owned())?;

    let mut look = |name: &str, spot: &Spot, teams: &[Team]| {
        let where_ = said(spot.press.middle());
        let counts: Vec<(usize, usize)> = teams.iter().map(|&team| (team.index(), reached(tactics, team, spot))).collect();
        let reach: Vec<String> = counts.iter().map(|(side, count)| format!("side {side} reaches {count}")).collect();
        let (all, sure) = (spot.stands.len(), spot.stands.iter().filter(|(_, stand)| stand.sure).count());
        let zones = if spot.stands.iter().any(|(_, stand)| stand.through_zones) { ", all of them through zones" } else { "" };
        report.push(format!("{name} at {where_}: {all} stands ({sure} sure){zones}, {}{}", reach.join(", "), spot.closed_line(tactics)));
        if all == 0 {
            wrong.push(format!("{name} at {where_} has no stand"));
        } else {
            let none = counts.iter().filter(|&&(_, count)| count == 0);
            wrong.extend(none.map(|(side, _)| format!("side {side} reaches none of the {all} stands of {name} at {where_}")));
        }
    };
    for (k, place) in places.iter().enumerate() {
        look(&format!("place {k}"), place, &TEAMS);
    }
    for (team, base) in TEAMS.into_iter().zip(&bases) {
        look(&format!("base {}", team.index()), base, &[team]);
    }

    for (k, place) in places.iter().enumerate() {
        for (team, base) in TEAMS.into_iter().zip(&bases) {
            let name = format!("home from place {k} for side {}", team.index());
            // No stand, or none it may enter: said above.
            if base.stands.is_empty() || place.open_to(tactics, team).next().is_none() {
                continue;
            }
            match way_home(tactics, team, place, base) {
                Some(way) => report.push(format!("{name}: {}", way.line())),
                None => wrong.push(format!("no way {name}")),
            }
        }
    }
    for team in TEAMS {
        report.push(closed_ground(tactics, team).line(team));
    }
    if wrong.is_empty() { Ok(report) } else { Err(format!("{}. The report: {}", wrong.join("; "), report.join("; "))) }
}

/// A carrier's way home.
struct WayHome {
    metres: f32,
    lanes: Option<TwoLanes>,
}

impl WayHome {
    fn line(&self) -> String {
        let second = self.lanes.as_ref().and_then(|lanes| lanes.second.as_ref().map(|second| second.cost / lanes.first.cost.max(1.0)));
        let second = second.map_or_else(|| "no other passage".to_owned(), |ratio| format!("another passage {:+.0} %", (ratio - 1.0) * 100.0));
        format!("{:.0} m, {second}", self.metres)
    }
}

/// `team`'s way home from `place` to its `base` for a body that cannot sprint, by the first pair of their stands that has one: one stand of
/// each region, for those of a region reach each other.
fn way_home(tactics: &Tactics, team: Team, place: &Spot, base: &Spot) -> Option<WayHome> {
    let (regions, side) = (tactics.regions(), Some(side_of(team)));
    let of_each_region = |spot: &Spot| {
        let mut seen = std::collections::BTreeSet::new();
        let stands = spot.open_to(tactics, team).filter(|(node, _)| seen.insert(regions.of(*node)));
        stands.map(|&(node, stand)| (node, stand.feet)).collect::<Vec<_>>()
    };
    let (from, to) = (of_each_region(place), of_each_region(base));
    let mut pairs = to.iter().flat_map(|to| from.iter().map(move |from| (from, to)));
    let (way, ends) = pairs.find_map(|(from, to)| {
        let way = tactics.carrier_static_way(from.1, to.1, side, true)??;
        Some((way, [from.0, to.0]))
    })?;
    // The ground his way may cross: off the other side's spawn area and the zones that are on all match.
    let open = |region: u32| {
        let middle = regions.middle(region);
        tactics.spawn_ok(middle, side, false) && !tactics.hazards.fixed_at(middle)
    };
    Some(WayHome {
        metres: way.windows(2).map(|leg| (leg[1] - leg[0]).length()).sum(),
        lanes: lane_draw::two_lanes(tactics, ends, lane_draw::LANE_TEST_M, &open),
    })
}

/// The ground closed to a team's enemies, a man a cell ([`CELL_M`]).
struct ClosedGround {
    men: usize,
    /// Those nobody sees from ground that is open to the enemies.
    unseen: Vec<Vec3>,
}

/// One floor of each cell of `size_m` across and [`STOREY_M`] high, of those `floors` gives.
fn one_a_cell(floors: impl Iterator<Item = Vec3>, size_m: f32) -> Vec<Vec3> {
    let cell = |at: Vec3| [at.x / size_m, at.y / STOREY_M, at.z / size_m].map(|c| c.floor() as i32);
    let mut kept = BTreeMap::new();
    for at in floors {
        kept.entry(cell(at)).or_insert(at);
    }
    kept.into_values().collect()
}

/// `team`'s ground that is closed to the other side.
fn closed_ground(tactics: &Tactics, team: Team) -> ClosedGround {
    let (grid, enemy) = (&tactics.world.grid, Some(side_of(team.other())));
    let floors = |closed: bool| {
        let nodes = (0..grid.len() as NodeId).filter(move |&node| tactics.walkable(node) && tactics.spawn_ok(node, enemy, false) != closed);
        nodes.map(move |node| grid.position(node))
    };
    let (men, eyes) = (one_a_cell(floors(true), CELL_M), one_a_cell(floors(false), EYES_CELL_M));
    let seen = |at: Vec3| {
        let chest = at + Vec3::new(0.0, CHEST, 0.0);
        eyes.iter().any(|&from| from.distance_xz(at) <= SEEN_FROM_M && tactics.sees(still_eye(from, false), chest))
    };
    ClosedGround { men: men.len(), unseen: men.into_iter().filter(|&at| !seen(at)).collect() }
}

impl ClosedGround {
    fn line(&self, team: Team) -> String {
        let together = |at: Vec3| self.unseen.iter().filter(|other| (**other - at).length() <= TOGETHER_M).count();
        let most = self.unseen.iter().map(|&at| (together(at), at)).max_by_key(|&(count, _)| count);
        let most = most.map_or_else(String::new, |(count, at)| format!(", most of them ({count}) within {TOGETHER_M} m of {}", said(at)));
        format!(
            "the ground of side {} that is closed to the other: a man on {} square metres, on {} of them seen from no open ground within {SEEN_FROM_M} m{most}",
            team.index(),
            self.men,
            self.unseen.len()
        )
    }
}

#[cfg(test)]
mod tests;
