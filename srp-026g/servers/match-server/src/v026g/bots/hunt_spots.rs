//! Artifact Hunt on a built map: whether the bots can play it there, and what a reader should know of the map before it is offered
//! ([`check_built`], run by `srp-build-maps` on every project of the mode). It decides nothing in a match: the stands are the ones a match's
//! load makes (`plays::press::stands_for`, kept in `plays::memo`), and no file or key hangs on it.
//!
//! **The build fails** when
//! - one side's spawns alone reach a stand of a place where the artefact appears (a floor bots walk to, from which USE takes it);
//! - a base has no stand, or its own side's spawns reach none: a base whose box is larger, or farther from its place, than the search
//!   looks is found here and not in a match;
//! - a side has no way home from a place it can take the artefact at, zones or not, for a body that cannot sprint, as its carrier cannot
//!   ([`Tactics::carrier_static_way`]), or no lane, by which its escorts go ahead of him and its enemies come before him
//!   ([`lane_draw::carrier_lanes`]). Home is where the plays bring it ([`base_ground`]);
//! - no bot goes for more than one place in three ([`MOST_LEFT`]).
//!
//! No bot goes for a place in zones that are on all match, from which no man in full health in any of the bots' kits would come home
//! ([`HealthyMan::fetches`]: the plays ask each bot the same), for one with more of such zones round it than a carrier's search walks out of,
//! nor for one without a stand that any side reaches: people get there by a jump the grid lacks. It is no fault of the map by itself: the
//! artefact lies there for its time and is gone.
//!
//! **The report** says, and does not judge,
//! - of each place in such zones, in how many of the bots' kits a man in full health fetches the artefact from there, for each side;
//! - of each place, whether no bot of either side reaches a stand of it;
//! - of each place and each base, how many of its stands lie in ground closed to a side (the other side's spawn area);
//! - of each place and side, how long the walk home is, how much of it goes through zones that are on all match, and whether another passage
//!   leads there too: where there is none, nobody can be sent to a carrier's next-best way;
//! - of each side, the ground closed to the other one in which a man stands unseen from all ground that is open to it: there he can keep the
//!   artefact with no bot to see him.

use std::collections::BTreeMap;
use std::sync::Arc;

use mapdata::{NodeId, Vec3};
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::maps::MapMode;

use super::lane_draw::{self, TwoLanes};
use super::maps::Maps;
use super::nav_log::at as said;
use super::plays::collect::HealthyMan;
use super::plays::memo::Memo;
use super::plays::press::{PressFor, Stand, base_ground, spawn_floors, stands_for};
use super::side::{TEAMS, Team};
use super::tactics::{Tactics, WayTo};
use super::tuning::Tuning;
use super::unit_spots::built_tactics;
use super::view::{CHEST, HuntMap, PutRule, TakeRule, still_eye};
use super::zone_cost::ZoneArmour;

/// Ground closed to a side is looked at a man a cell of this size, metres: what is over a man's head is another cell ([`STOREY_M`]).
const CELL_M: f32 = 1.0;
/// ... from one floor of the open ground a cell of this size, metres.
const EYES_CELL_M: f32 = 2.0;
const STOREY_M: f32 = 2.0;
/// A man is seen from as far as this, metres: a rifle's fight (GUESS).
const SEEN_FROM_M: f32 = 60.0;
/// Where most unseen men stand together is said by those within this, metres.
const TOGETHER_M: f32 = 5.0;

/// Of the places the bots may leave alone at most this share (GUESS): the artefact comes to each as often.
const MOST_LEFT: f32 = 1.0 / 3.0;

/// The check of the built map in `maps` for a match of `map`, one of its project's configs of the mode. The report's lines, or why the map is
/// no map for the bots.
pub fn check_built(maps: &Maps, map: &MapMode) -> Result<Vec<String>, String> {
    let hunt = HuntMap::of_map(map).ok_or("no config of Artifact Hunt")?;
    check(&built_tactics(maps, map.project)?, hunt.take_rule(), hunt.carrier_pace())
}

/// What the bots wear: every kit of every role, by the levels of the rooms.
pub(super) fn bots_armours() -> Vec<Arc<ZoneArmour>> {
    let mut armours = Vec::new();
    for tier in [BotTier::Low, BotTier::Six, BotTier::Mid, BotTier::High] {
        for role in BotRole::ALL {
            let profile = bot_profile(0, 0, role, BotEquipment::of(tier, RusherKits::owners()));
            armours.extend((0..profile.kits.len()).map(|kit| Arc::new(ZoneArmour::of_profile(&profile, kit))));
        }
    }
    armours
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

    /// Whether only a walk through zones that are on all match leads to it.
    fn in_zones(&self) -> bool {
        self.stands.iter().any(|(_, stand)| stand.through_zones)
    }

    /// Its stands on ground that `team` may enter.
    fn open_to(&self, tactics: &Tactics, team: Team) -> impl Iterator<Item = &(NodeId, Stand)> {
        self.stands.iter().filter(move |&&(node, _)| tactics.spawn_ok(node, Some(PutRule::side_of(team)), false))
    }

    /// Where the plays bring the artefact, if it is a base ([`base_ground`]).
    fn ground(&self, tactics: &Tactics) -> Option<Vec3> {
        let PressFor::Put(put) = self.press else {
            return None;
        };
        base_ground(tactics, put, &self.stands.iter().map(|&(_, stand)| stand).collect::<Vec<_>>())
    }

    /// How many of its stands lie in ground closed to a side, for the report: nothing where none does.
    fn closed_line(&self, tactics: &Tactics) -> String {
        let closed = TEAMS.map(|team| (team, self.stands.len() - self.open_to(tactics, team).count()));
        closed.iter().filter(|(_, count)| *count > 0).map(|(team, count)| format!(", {count} closed to side {}", team.index())).collect()
    }
}

/// How many of `spot`'s stands `team` walks to from a spawn point of its own: a place's whatever ground is closed to it, for that is the
/// report's to say; a base's as its carrier walks.
fn reached(tactics: &Tactics, team: Team, spot: &Spot) -> usize {
    let (side, closed_too) = (Some(PutRule::side_of(team)), matches!(spot.press, PressFor::Take { .. }));
    let spawns = spawn_floors(tactics, side);
    let leads = |from: NodeId, to: NodeId| tactics.reach(from, side, closed_too).way(to) != WayTo::Never;
    spot.stands.iter().filter(|&&(node, _)| spawns.iter().any(|&from| leads(from, node))).count()
}

/// [`check_built`] on a map at hand, whose artefact leaves its carrier `pace` of his walk.
fn check(tactics: &Tactics, rule: TakeRule, pace: f32) -> Result<Vec<String>, String> {
    let (mut report, mut wrong) = (Vec::new(), Vec::new());
    let spots = PressFor::of_map(rule).into_iter().map(|press| Spot::of(tactics, press));
    let (places, bases): (Vec<Spot>, Vec<Spot>) = spots.partition(|spot| matches!(spot.press, PressFor::Take { .. }));
    let bases: [Spot; 2] = bases.try_into().map_err(|_| "a mode with no base a team".to_owned())?;

    // The sides of `teams` that reach none of the stands of `spot`, each as the check says it.
    let mut look = |name: &str, spot: &Spot, teams: &[Team]| -> Vec<String> {
        let where_ = said(spot.press.middle());
        let counts: Vec<(usize, usize)> = teams.iter().map(|&team| (team.index(), reached(tactics, team, spot))).collect();
        let reach: Vec<String> = counts.iter().map(|(side, count)| format!("side {side} reaches {count}")).collect();
        let (all, sure) = (spot.stands.len(), spot.stands.iter().filter(|(_, stand)| stand.sure).count());
        let zones = if spot.in_zones() { ", all of them through zones" } else { "" };
        report.push(format!("{name} at {where_}: {all} stands ({sure} sure){zones}, {}{}", reach.join(", "), spot.closed_line(tactics)));
        let none = counts.iter().filter(|&&(_, count)| count == 0);
        none.map(|(side, _)| format!("side {side} reaches none of the {all} stands of {name} at {where_}")).collect()
    };
    let mut out_of_reach = Vec::new();
    for (k, place) in places.iter().enumerate() {
        let shut_out = look(&format!("place {k}"), place, &TEAMS);
        out_of_reach.push(shut_out.len() == TEAMS.len());
        if shut_out.len() < TEAMS.len() {
            wrong.extend(shut_out);
        }
    }
    for (team, base) in TEAMS.into_iter().zip(&bases) {
        wrong.extend(look(&format!("base {}", team.index()), base, &[team]));
    }

    let men = HealthyMen { armours: bots_armours(), pace, tuning: Tuning::default(), memo: Memo::default() };
    let mut left = 0;
    for (k, place) in places.iter().enumerate() {
        if out_of_reach[k] {
            report.push(format!("place {k}: no bot goes there, for no floor that a side walks to takes it"));
            left += 1;
            continue;
        }
        // By how many of each side's men.
        let mut fetched = [0; 2];
        for (team, base) in TEAMS.into_iter().zip(&bases) {
            let name = format!("home from place {k} for side {}", team.index());
            // No stand its men walk to, or none they may enter: said above.
            let (Some(ground), Some(_)) = (base.ground(tactics), place.open_to(tactics, team).next()) else { continue };
            match way_home(tactics, team, place, ground) {
                Some(way) => {
                    report.push(format!("{name}: {}", way.line()));
                    if way.lanes.is_none() {
                        wrong.push(format!("no lane {name}"));
                    }
                    fetched[team.index()] = men.fetching(tactics, team, place, ground);
                }
                None if only_zones_shut(&sprinters_ways_home(tactics, team, place, ground)) => {
                    report.push(format!("{name}: only through more of the zones that are on all match than a carrier walks through"));
                }
                None => wrong.push(format!("no way {name}")),
            }
        }
        if place.in_zones() {
            let ([first, second], of) = (fetched, men.armours.len());
            report.push(format!("place {k} fetched by a man in full health: side 0 in {first} of {of} kits, side 1 in {second}"));
        }
        left += usize::from(fetched == [0, 0]);
    }
    // Why else nobody goes for a place is said above.
    if wrong.is_empty() && left as f32 > places.len() as f32 * MOST_LEFT {
        wrong.push(format!("no bot goes for {left} of the {} places", places.len()));
    }
    for team in TEAMS {
        report.push(closed_ground(tactics, team).line(team));
    }
    if wrong.is_empty() { Ok(report) } else { Err(format!("{}. The report: {}", wrong.join("; "), report.join("; "))) }
}

/// Men in full health, one in each of the bots' kits.
struct HealthyMen {
    armours: Vec<Arc<ZoneArmour>>,
    /// What the artefact leaves its carrier of his walk.
    pace: f32,
    tuning: Tuning,
    memo: Memo,
}

impl HealthyMen {
    /// How many of them fetch the artefact from `place` to the `ground` at `team`'s base, where a way leads there: all, from open ground.
    fn fetching(&self, tactics: &Tactics, team: Team, place: &Spot, ground: Vec3) -> usize {
        if !place.in_zones() {
            return self.armours.len();
        }
        let side = Some(PutRule::side_of(team));
        let fetches = |armour: &&Arc<ZoneArmour>| {
            let man = HealthyMan { armour, tuning: &self.tuning, pace: self.pace };
            place.open_to(tactics, team).any(|(_, stand)| man.fetches(&self.memo, tactics, stand.feet, ground, side))
        };
        self.armours.iter().filter(fetches).count()
    }
}

/// A carrier's way home.
struct WayHome {
    metres: f32,
    /// Of them those over floors that zones on all match mark.
    zone_metres: f32,
    lanes: Option<TwoLanes>,
}

impl WayHome {
    fn line(&self) -> String {
        let zones = if self.zone_metres > 0.0 { format!(", {:.0} m of it through zones that are on all match", self.zone_metres) } else { String::new() };
        let second = self.lanes.as_ref().and_then(|lanes| lanes.second.as_ref().map(|second| second.cost / lanes.first.cost.max(1.0)));
        let second = second.map_or_else(|| "no other passage".to_owned(), |ratio| format!("another passage {:+.0} %", (ratio - 1.0) * 100.0));
        format!("{:.0} m{zones}, {second}", self.metres)
    }
}

/// `team`'s way from `place` to the `ground` at its base for a body that cannot sprint, from the first of its stands that has one. On open ground
/// one of each region is asked, for those of a region reach each other; in zones each is, for how far a carrier's search walks out of them
/// counts from his own stand.
fn way_home(tactics: &Tactics, team: Team, place: &Spot, ground: Vec3) -> Option<WayHome> {
    let (grid, regions, side) = (&tactics.world.grid, tactics.regions(), Some(PutRule::side_of(team)));
    let mut seen = std::collections::BTreeSet::new();
    let asked = place.open_to(tactics, team).filter(|(node, stand)| stand.through_zones || seen.insert(regions.of(*node)));
    let (from, way) =
        asked.map(|(_, stand)| stand.feet).find_map(|from| Some((from, tactics.carrier_static_way(from, ground, side, true)??)))?;
    let in_zones = |at: Vec3| grid.locate(at, 0.1).is_some_and(|node| tactics.hazards.fixed_at(node));
    let legs = || way.windows(2).map(|leg| (leg[1], (leg[1] - leg[0]).length()));
    Some(WayHome {
        metres: legs().map(|(_, metres)| metres).sum(),
        zone_metres: legs().filter(|&(to, _)| in_zones(to)).map(|(_, metres)| metres).sum(),
        lanes: lane_draw::carrier_lanes(tactics, tactics.route_endpoints(from, ground)?.into(), side),
    })
}

/// How a body of `team` that may sprint gets from each of `place`'s stands to the `ground` at its base.
fn sprinters_ways_home(tactics: &Tactics, team: Team, place: &Spot, ground: Vec3) -> Vec<WayTo> {
    let side = Some(PutRule::side_of(team));
    let ends = place.open_to(tactics, team).filter_map(|(_, stand)| tactics.route_endpoints(stand.feet, ground));
    ends.map(|(from, home)| tactics.reach(from, side, false).way(home)).collect()
}

/// Whether zones that are on all match are all that keeps a carrier with no [`way_home`] from it, by the [`sprinters_ways_home`] from the same
/// stands. Where one of those goes round the zones, a jump keeps him from it.
fn only_zones_shut(ways: &[WayTo]) -> bool {
    ways.contains(&WayTo::CrossingOnly) && !ways.contains(&WayTo::Plain)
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
    let (grid, enemy) = (&tactics.world.grid, Some(PutRule::side_of(team.other())));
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
pub(super) mod tests;
