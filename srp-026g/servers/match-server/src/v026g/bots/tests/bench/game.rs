//! The stand-in game of one match, as the run's settings have it.

use super::arming::Kits;
use super::seat::Seats;
use super::*;
use survarium::v026g::lobby::rooms::RoomSize;
use survarium::v026g::maps::{self, MapMode, RuleMode, Sides};

use super::super::standin_catch::CatchRule;
use super::super::standin_ffa::{Goal, LoneRule};
use super::super::standin_hunt::{Begun, HuntRule};
use super::super::standin_race::RaceRule;
use crate::v026g::bots::objective::{Mode, ModeRules, Score};

/// Timed batteries by the game's rule (`standin_timed.rs`): the stations in play and the batteries' spawners
/// drawn from a match id of this run, the period and its give from the mode's config. Map data with no draw
/// (before version 9, or a station the draw cannot use) keeps the stand-in's old rule: one battery every 20 s
/// by the stations in turn.
pub(super) fn timed_rule(run: &Run, map: &MapBench, size: RoomSize) -> Option<standin_timed::TimedRule> {
    let Run { seed, .. } = *run;
    let MapBench { level, mode, ref world, .. } = *map;
    (mode == RuleMode::TimedBatteries).then(|| {
        let row = survarium::v026g::maps::find(level, survarium::v026g::maps::weather::DAY, mode.into())
            .expect("the timed batteries' config of the map");
        let match_id = crate::v026g::registry::static_id(u32::from(size.number()).wrapping_add(seed.wrapping_mul(1000)).wrapping_mul(0x9E37_79B9));
        match mapdata::stations::draw(&world.map.stations, match_id, row.spawn_points_count, row.victory_items_count as usize) {
            Some(drawn) => {
                eprintln!("  timed batteries: match id {match_id:#x}, stations in play {:?}", drawn.in_play);
                let places: Vec<Vec3> = world.map.battery_spawners.iter().map(|s| s.item).collect();
                super::super::standin_timed::TimedRule::Drawn(super::super::standin_timed::TimedSpawns::new(
                    drawn,
                    &places,
                    row.vi_spawn_time * 1000,
                    row.vi_spawn_variation * 1000,
                ))
            }
            None => {
                eprintln!("  timed batteries: no stations' draw in this map data (before version 9): one every 20 s by the stations in turn");
                super::super::standin_timed::TimedRule::InTurn(super::super::standin_timed::InTurn::new(
                    world.map.stations.iter().map(|s| s.position).collect(),
                    20_000,
                ))
            }
        }
    })
}

/// Research by the game's rule (`standin_research.rs`): the units and numbers of the map's config, every player entered.
pub(super) fn research_rule(map: &MapBench, size: RoomSize) -> Option<super::super::standin_research::ResearchRule> {
    let MapBench { level, mode, .. } = *map;
    (mode == RuleMode::Research).then(|| {
        let params = research_units(level, mode).expect("the Research config of the map, with its units");
        eprintln!("  research: {} units, goal {} points", params.zone_count, params.target / research_rule::MICRO);
        super::super::standin_research::ResearchRule::new(params, size.places())
    })
}

/// The units of the map's config of `mode` (none but in Research: `MapMode::research`).
pub(super) fn research_units(level: u8, mode: RuleMode) -> Option<&'static research_rule::Params> {
    survarium::v026g::maps::find(level, survarium::v026g::maps::weather::DAY, mode.into()).and_then(|row| row.research)
}

/// Artifact Hunt by the game's rule (`standin_hunt.rs`): the points, the bases and the numbers of the map's config, the match begun as
/// `SRP_BENCH_HUNT_START` says. The rule's draws go by the map, the size and the run's seed, as each live match's go by its id.
fn hunt_rule(run: &Run, map: &MapBench, size: RoomSize, seats: &[Seat]) -> Option<HuntRule> {
    let MapBench { level, mode, .. } = *map;
    (mode == RuleMode::ArtefactHunt).then(|| {
        let row = map_row(level, mode);
        let numbers = row.artefact_hunt.zip(row.artefact_carrier_movement);
        let (params, carrier_term) = numbers.expect("the config of the mode has its rule's numbers");
        let begun = Begun::of(bench_settings());
        eprintln!("  artifact hunt: {} points, {} rounds win; {begun:?}", params.spawner_count(), params.goal());
        // The rule draws by a plain generator, which gives the points in turn to seeds in a row: the cell's bits are spread first.
        let cell = u64::from(run.seed) << 32 | u64::from(level) << 8 | u64::from(size.number());
        let seed = Rng::new(cell).next_u64() as u32;
        let sides: Vec<_> = seats.iter().map(|seat| seat.side).collect();
        HuntRule::new(params, carrier_term, &sides, seed, begun)
    })
}

/// The rules the bots play by: a mode of two teams as the stock configs have it, with the tickets the match is played with, a lone
/// mode by its map's own config, as the server gives them (the kills that win are what a bot's place in the race is read against).
pub(super) fn bots_rules(level: u8, mode: RuleMode) -> ModeRules {
    let known = Mode::of_rules(mode).unwrap_or_else(|why| panic!("mode {mode}: {why}"));
    match mode.sides() {
        Sides::Teams => match ModeRules::from(known) {
            ModeRules::Teams { mode: team_mode, score: Score::Tickets { .. }, respawn, items } => {
                let full = tickets(bench_settings(), map_row(level, mode).tickets_count);
                ModeRules::Teams { mode: team_mode, score: Score::Tickets { full }, respawn, items }
            }
            rules => rules,
        },
        Sides::Own => ModeRules::of(map_row(level, mode)).unwrap_or_else(|why| panic!("mode {mode} on level {level}: {why}")),
    }
}

/// The config of the map of `mode` on `level`.
pub(super) fn map_row(level: u8, mode: RuleMode) -> &'static MapMode {
    maps::find(level, maps::weather::DAY, mode.into()).unwrap_or_else(|| panic!("level {level}: the game data has no map of mode {mode}"))
}

/// The rule of a match of lone players, by the map's config and the match's kits; none in a mode of two teams.
fn lone_rule(run: &Run, map: &MapBench, size: RoomSize, seated: &Seats) -> Option<LoneRule> {
    let MapBench { level, mode, ref world, .. } = *map;
    let seed = u64::from(run.seed);
    let (goal, what) = match mode {
        RuleMode::FreeForAll => {
            let to_win = map_row(level, mode).kills_to_win;
            (Goal::Kills { to_win }, format!("{to_win} kills win"))
        }
        RuleMode::CatchTheBattery => {
            let rule = CatchRule::new(map_row(level, mode).catch_battery.expect("the config of the mode has its rule's numbers"), seed);
            let what = format!("the artefact held {} s wins", rule.goal_s());
            (Goal::Catch(rule), what)
        }
        RuleMode::ArmsRace => match &seated.kits {
            Kits::Race(ladder) => {
                let made = bench_settings().number_or_refuse("SRP_BENCH_RACE_KILLS").unwrap_or(0);
                let rule = RaceRule::new(*ladder, &seated.roster.profiles).after_kills(made);
                (Goal::Race(rule), format!("{} ladder kills win, {made} made", RaceRule::GOAL))
            }
            Kits::Lobbys | Kits::Factions | Kits::Twist(_) => panic!("an Arms Race with no ladder"),
        },
        RuleMode::Batteries
        | RuleMode::TimedBatteries
        | RuleMode::TeamDeathmatch
        | RuleMode::Research
        | RuleMode::FreezeTag
        | RuleMode::ArtefactHunt
        | RuleMode::Mission => return None,
    };
    eprintln!("  every player alone: {} places, {what}", size.places());
    Some(LoneRule::new(&world.map, size.places(), goal, seed))
}

/// The stand-in game, with the match's rules and the run's models.
pub(super) fn stand_in_game(run: &Run, map: &MapBench, size: RoomSize, seated: &mut Seats) -> Game {
    let lone = lone_rule(run, map, size, seated);
    let Seats { ref seats, ref mut bots, protection_on, spawn_protection, .. } = *seated;
    let Run { live_data, seed, .. } = *run;
    let MapBench { level, mode, ref world, .. } = *map;
    let timed = timed_rule(run, map, size);
    // The stations the minimap shows from the start, as the live server hands them (`game/driven.rs`).
    if let Some(in_play) = timed.as_ref().and_then(|timed| timed.in_play()) {
        bots.set_stations_in_play(crate::v026g::bots::view::StationsInPlay::of(in_play));
    }
    let tickets = (mode == RuleMode::TeamDeathmatch).then(|| tickets(bench_settings(), map_row(level, mode).tickets_count));
    if let Some(tickets) = tickets {
        eprintln!("  team deathmatch: {tickets} tickets a team");
    }
    let mut game = Game::seated(
        world.clone(),
        seats,
        u64::from(size.number()) + u64::from(seed) * 1000,
        tickets,
        timed,
        lone,
    );
    game.research = research_rule(map, size);
    game.hunt = hunt_rule(run, map, size, seats);
    if let Some(hunt) = &game.hunt {
        game.points = hunt.score();
    }
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    game.use_line = bench_settings().flag("SRP_BENCH_USE_LINE");
    if protection_on {
        game.protection = Some(super::super::standin_protection::Rule {
            points: spawn_protection,
            bases: crate::v026g::bots::protection::Base::of_map(&world.map),
        });
    }
    // The respawn delay from the live data's mode config and the radio.
    if live_data {
        game.respawn_rule = respawn_rule_from_data(level, survarium::v026g::maps::weather::DAY, mode);
        eprintln!(
            "  respawn from the game data: {:?} ms with the radio",
            game.respawn_rule.map(|(time_s, modifier)| respawn_ms_of(time_s, modifier))
        );
    }
    if let Some(m) = bench_settings().number("SRP_BENCH_TAKE_M")
    {
        game.take_m = m;
    }
    if let Some(n) = bench_settings().number("SRP_BENCH_UNTAKEABLE")
    {
        game.untakeable = n;
    }
    game.camp_m = bench_settings().number("SRP_BENCH_CAMP");
    game.nudge = bench_settings().number("SRP_BENCH_NUDGE")
        .map(|m| (m, NUDGE_EVERY_MS));
    game.spread = bench_settings().flag("SRP_BENCH_SPREAD");
    game.gates = super::super::bench_spread::ClientGates {
        sprint_ms: bench_settings().number("SRP_BENCH_SPRINT_GATE"),
        jump_ms: bench_settings().number("SRP_BENCH_JUMP_GATE"),
    };
    // [A241] The client's aim sway on the stand-in's aimed automatic shots.
    game.aim_sway = bench_client_sway();
    game.volume = HitVolume::bench();
    // The client's bullet flies (standin.rs `nearest_shape_flown`) in every hit model that tests shapes, unless `SRP_BENCH_HIT_FLIGHT=0`.
    game.flight = standin_hitbox::BulletPath::bench();
    // Bullets go through cover by the client's rule when either side's cover tests go by it (the stand-in's physics
    // is shared by both sides of a head-to-head); with `cover.pierce` off on both, the first surface stops them.
    game.pierce = true;
    drawn_batteries(&mut game, run, map, size);
    game
}

/// A team's tickets at the start of a Team Deathmatch (`SRP_BENCH_TICKETS`): the bench's own, or `of_map`, the map's as live.
fn tickets(settings: &BenchSettings, of_map: u32) -> u32 {
    match settings.var("SRP_BENCH_TICKETS").ok().as_deref() {
        None | Some("") => 60,
        Some("map") => of_map,
        Some(other) => panic!("SRP_BENCH_TICKETS={other:?}: map, or unset for the bench's 60"),
    }
}

/// As the game does (`gather_victory_items_rule::select_spawners`):
/// this many batteries at spawners drawn at random (the mode's
/// count is 10), not one at every spawner.
fn drawn_batteries(game: &mut Game, run: &Run, map: &MapBench, size: RoomSize) {
    let Run { seed, .. } = *run;
    let MapBench { mode, ref world, .. } = *map;
    if let Some(count) = bench_settings().number::<usize>("SRP_BENCH_BATTERIES")
        && mode != RuleMode::TimedBatteries
        && mode != RuleMode::TeamDeathmatch
    {
        let mut items: Vec<Vec3> =
            world.map.battery_spawners.iter().map(|s| s.item).collect();
        let mut draw = Rng::new(0x5EED + u64::from(size.number()) + u64::from(seed) * 1000);
        for i in (1..items.len()).rev() {
            let j = draw.below(i + 1);
            items.swap(i, j);
        }
        items.truncate(count);
        game.batteries = items.into_iter().map(|at| Lying::Free(at, 0)).collect();
    }
}

/// One side behind from the start (F0): `SRP_BENCH_START=a,b`
/// puts `a` of the lying batteries in team 0's container and
/// `b` in team 1's, with the points, the rest left lying.
pub(super) fn head_start(game: &mut Game, mode: RuleMode) -> [u32; 2] {
    let start: [u32; 2] = bench_settings().var("SRP_BENCH_START")
        .ok()
        .and_then(|s| {
            let (a, b) = s.split_once(',')?;
            Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
        })
        .filter(|_| mode != RuleMode::TeamDeathmatch)
        .unwrap_or([0, 0]);
    let mut lying = 0..game.batteries.len();
    for team in 0..2u8 {
        let Some(id) = game.containers.iter().position(|(side, _)| *side == Side::of_byte(team)) else {
            continue;
        };
        for _ in 0..start[usize::from(team)] {
            let Some(battery) = lying.next() else {
                break;
            };
            game.batteries[battery] = Lying::Home(id as u8);
            game.points[usize::from(team)] += 1;
        }
    }
    game.points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_team_deathmatch_has_the_benchs_tickets_or_the_maps() {
        let of = |pairs: &[(&str, &str)]| tickets(&BenchSettings::from_pairs(pairs), 150);
        assert_eq!((of(&[]), of(&[("SRP_BENCH_TICKETS", "")]), of(&[("SRP_BENCH_TICKETS", "map")])), (60, 60, 150));
        assert!(std::panic::catch_unwind(|| of(&[("SRP_BENCH_TICKETS", "100")])).is_err());
    }
}
