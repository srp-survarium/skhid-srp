//! The cheapest ways into the zones on all match, on the real maps. The search for them (`zone_search::cheapest_entry`) leaves out the dry ground
//! round a zone, for no way over it is cheaper than one from its rim: here it is held to a search that looks at that ground too.

use mapdata::NodeId;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::maps::{self, MapMode};

use super::super::cpu_time;
use super::super::hazards::HurtTest;
use super::super::maps::AtLoad;
use super::super::plays::collect::{ENTRY_WITHIN_M, needs_crossing_at};
use super::super::tactics::Tactics;
use super::super::tuning::Tuning;
use super::super::unit_spots::{Ground, UnitSpots, built_tactics};
use super::super::zone_search::{EntrySearch, EntryStep, EntrySteps, PopBudget};
use super::real_maps;

/// So many of the floors in a map's zones, spread over all of them, are asked for beside its modes' own places: a battery may drop on any.
const DROPS: usize = 8;

/// The way a search found, how many floors it looked at and the thread's time it took.
struct Searched {
    way: Option<Vec<NodeId>>,
    floors: u64,
    ms: f32,
}

fn searched(tactics: &Tactics, (goal, side): (NodeId, i32), mut steps: EntrySteps, price: &impl Fn(NodeId) -> f32) -> Searched {
    let (mut budget, began) = (PopBudget::Left(u64::MAX), cpu_time::thread());
    let ended = EntrySearch::asked(tactics, goal, Some(side)).run(tactics, &mut steps, price, &mut budget);
    let ms = (cpu_time::thread() - began).as_secs_f32() * 1000.0;
    let (EntryStep::Done(way), PopBudget::Left(left)) = (ended, budget) else { panic!("a search ends within all the floors there are") };
    Searched { way, floors: u64::MAX - left, ms }
}

/// The floors that a match on the map asks a way through zones to: where the bots stand to take its batteries, those that drop in a zone among
/// them, and the stands at its Research units.
fn asked_for(tactics: &Tactics, modes: &[&MapMode]) -> Vec<NodeId> {
    let grid = &tactics.world.grid;
    let units = modes.iter().filter_map(|map| map.research).flat_map(|rule| UnitSpots::build(tactics, rule).units);
    let captures = units.flat_map(|unit| unit.stands).filter(|stand| matches!(stand.ground, Ground::Priced { .. })).map(|stand| stand.at);
    let in_zones: Vec<NodeId> = (0..grid.len() as NodeId).filter(|&node| tactics.hazards.only_fixed_at(node) && grid.can_stand(node)).collect();
    let drops = in_zones.iter().step_by((in_zones.len() / DROPS).max(1)).map(|&node| grid.position(node));
    let spawners = tactics.world.map.battery_spawners.iter().map(|spawner| spawner.item);
    let batteries = spawners.chain(drops).filter_map(|at| tactics.stand_to_take(at));
    let places = batteries.chain(captures).filter(|&at| needs_crossing_at(tactics, at));
    let mut floors: Vec<NodeId> = places.filter_map(|at| grid.locate(at, 3.0)).collect();
    floors.sort_unstable();
    floors.dedup();
    floors
}

/// On every map of the folder that is built and has teams, for each team from its spawn: floor for floor the way of the search over the dry
/// ground too. Prints a line a map with what the longest of both searches took.
#[test]
#[ignore = "needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built maps); run alone"]
fn the_ways_into_zones_are_those_of_a_search_over_the_dry_ground_too() {
    real_maps::game_data();
    let dir = real_maps::dir().expect("SRP_MAPDATA_DIR");
    let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
    let tuning = Tuning::default();
    let suit = crate::v026g::game::zone_armour_of(&bot_profile(0, 0, BotRole::ALL[0], BotEquipment::of(BotTier::Mid, RusherKits::owners())), 0);
    let mut of_project: std::collections::BTreeMap<&str, Vec<&MapMode>> = std::collections::BTreeMap::new();
    for map in maps::all() {
        of_project.entry(map.project).or_default().push(map);
    }
    of_project.retain(|project, _| dir.join(mapdata::format::file_name(project)).exists());
    let (mut ways, mut others) = (0, Vec::new());
    for (project, modes) in of_project {
        // A store of its own a map, so one map is held at a time.
        let store = crate::v026g::bot_maps(dir.clone(), 1, 1, Some(built.clone().into()), &tuning, AtLoad::Refuse);
        let tactics = match built_tactics(&store, project) {
            Ok(tactics) => tactics,
            Err(why) => {
                println!("{project}: {why}");
                continue;
            }
        };
        let (grid, sides) = (&tactics.world.grid, tactics.spawns.sides());
        // Players who are alone have no side, and only a side's spawn begins such a search.
        if sides.len() < 2 {
            continue;
        }
        let hurt = HurtTest::of(&tuning.hazard, grid.body().radius);
        let price = |node| tactics.hazards.leg_cost_per_s(grid, node, Some(&suit), hurt).most();
        let goals = asked_for(&tactics, &modes);
        let (mut here, mut longest) = (0, [(0.0f32, 0u64); 2]);
        for side in sides {
            let Some(from) = tactics.spawns.of_side(Some(side)).next().and_then(|spawn| grid.locate(spawn.position, 3.0)) else { continue };
            for &goal in &goals {
                let steps = || EntrySteps::new(from, goal, Some(side), ENTRY_WITHIN_M);
                // The one the other is held to comes second: it finds the floors in the processor's cache, not the one whose time counts.
                let [now, too] = [steps(), steps().over_dry_ground_too()].map(|steps| searched(&tactics, (goal, side), steps, &price));
                for (longest, search) in longest.iter_mut().zip([&too, &now]) {
                    *longest = (longest.0.max(search.ms), longest.1.max(search.floors));
                }
                here += usize::from(now.way.is_some());
                if now.way != too.way {
                    let floors = [&too.way, &now.way].map(|way| way.as_ref().map(Vec::len));
                    others.push(format!("{project}, side {side}, to {:?}: {floors:?} floors", grid.position(goal)));
                }
            }
        }
        ways += here;
        let [(too_ms, too_floors), (now_ms, now_floors)] = longest;
        println!("{project}: {} places, {here} ways; the longest {too_ms:.1} ms and {too_floors} floors over the dry ground too, {now_ms:.1} ms and {now_floors} floors", goals.len());
    }
    println!("{ways} ways in all, {} of them other ones", others.len());
    assert!(ways > 0 && others.is_empty(), "{others:#?}");
}
