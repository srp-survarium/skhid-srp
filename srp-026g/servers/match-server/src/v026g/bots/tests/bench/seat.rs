//! The bots of one match as the lobby and the live server give them, before the stand-in game is set up.

use super::*;
use std::time::Instant;
use survarium::v026g::lobby::rooms::RoomSize;
use survarium::v026g::maps::{Sides, SpawnProtection};

/// The seated bots, and what the match is set up from besides.
pub(super) struct Seats {
    pub(super) seats: Vec<Seat>,
    pub(super) roster: BenchRoster,
    pub(super) bots: Bots,
    /// Each place's ping, ms (`SRP_BENCH_PING`; empty: none).
    pub(super) ping_ms: Vec<u32>,
    /// `SRP_BENCH_PROTECTION`, and the map's spawn protection by team.
    pub(super) protection_on: bool,
    pub(super) spawn_protection: SpawnProtection,
    /// How the bots got the map, and the map held back with its time ([`give_map`]).
    pub(super) summary: String,
    pub(super) late_map: Option<(u32, Arc<super::super::tactics::TacticsBase>)>,
    pub(super) ready_ms: f32,
    /// The process's memory with the bots' tactics, MB.
    pub(super) ready_mb: Option<f64>,
}

impl Seats {
    pub(super) fn take(run: &Run, map: &MapBench, size: RoomSize) -> Self {
        let Run { seed, .. } = *run;
        let MapBench { level, mode, ref world, .. } = *map;
        // One-sided (`SRP_BENCH_ONE_SIDE`): team 1 by the
        // `SRP_BENCH_SIDE1_*` numbers, so a change given to team 0
        // alone shows in its K/D. A room of lone players in two arms (`SRP_BENCH_ARMS`): the second arm by them.
        let mut tunings = super::super::tuning::CrewTunings::new(Arc::new(bench_tuning()));
        if two_tunings(bench_settings()) {
            tunings.give_second(Arc::new(bench_tuning_of(true)));
        }
        if let Some(first_has) = bench_arms(bench_settings()) {
            tunings.split_by_place(first_has);
        }
        let seats = Seat::of_room(size, &tunings);
        let driven = vec![true; seats.len()];
        // The bots as the lobby gives them (`bench_roster`): each its role and the tier's kits, read back from its
        // profile as the match server does, built with its team's pocket store.
        let mut roster = bench_roster(&seats, bench_equipment(), &tunings);
        // Faction Wars: its tier, the profiles armed anew.
        let factions = bench_settings().is_on("SRP_BENCH_FACTION_WARS");
        if factions {
            arm_factions(&mut roster, level, seed);
        }
        let throws = bench_throws(&roster, &tunings);
        let mut bots = Bots::new_with(
            0xBE7C + u32::from(size.number()) + seed * 1000,
            super::game::bots_rules(level, mode),
            level,
            &seats.iter().map(|seat| seat.side).collect::<Vec<_>>(),
            &driven,
            &roster.identities,
            tunings,
            bench_trace(level, mode.number(), size, seed),
        );
        // Every bot of one tier (`SRP_BENCH_TIER=4-5|9-10|13-15`): its
        // kits and its skill; in Faction Wars, where every player is alone, and with `kit.issued`, the issued kits, as
        // `game/driven.rs` gives them.
        let own_kits = factions || size.sides() == Sides::Own;
        bots = if own_kits || bots.match_wide_tuning().kit.issued {
            bots.with_issued_kits(&roster.identities, &roster.profiles).expect("a bot can use every issued kit")
        } else {
            bots.with_tiers(&roster.identities)
        };
        bots = bots.with_client_sway(bench_client_sway());
        bots.set_pantries(roster.profiles.iter().map(super::super::stock::Pantry::of_profile).collect());
        // The tracker reads every body's pockets from its profile, as the live server does for its bots
        // (`game/driven.rs`): a throw key lists a frag only from a kit that holds one, and the bots' frag rolls go by
        // the frags their kit holds (`aim.combat.grenade_kit_cap`).
        bots.set_throws(throws);
        let ping_ms = see_late(&mut bots, seats.len(), seed);
        give_map_data(&mut bots, run, map);
        give_weapons(&mut bots, &roster, own_kits);
        // [Gap 8, patch 179] `SRP_BENCH_PROTECTION` (on unless `off`): the map's spawn protection, as the live
        // server gives it (`game/driven.rs`), each bot's protected enemies after every world (`Bots::share_protection`),
        // and the stand-in's damage model's protection (`standin_protection.rs`: the spawn, the bases, a shot's end).
        let protection_on = bench_settings().is_on("SRP_BENCH_PROTECTION");
        let spawn_protection = survarium::v026g::maps::find(level, survarium::v026g::maps::weather::DAY, mode.into())
            .map_or(SpawnProtection::none(mode.sides()), |row| row.spawn_protection);
        if protection_on {
            bots.set_spawn_protection(spawn_protection);
            eprintln!("  spawn protection: {spawn_protection:?} ms");
        }
        give_zone_armour(&mut bots, &roster);
        // Research: the units of the match's config, as the live server gives them (`game/driven.rs`): the map's load makes
        // their spots.
        bots.set_research_units(super::game::research_units(level, mode));
        let started = Instant::now();
        let (summary, late_map) = give_map(&mut bots, world);
        let ready_ms = started.elapsed().as_secs_f32() * 1e3;
        let ready_mb = memory_mb().map(|(now, _)| now);
        reset_peak_memory();
        Self { seats, roster, bots, ping_ms, protection_on, spawn_protection, summary, late_map, ready_ms, ready_mb }
    }
}

/// A Faction Wars match (`SRP_BENCH_FACTION_WARS`): the roster's profiles armed by the server's own draw and arming
/// (`faction_wars::Teams`, as `registry::Equipment` draws and arms a match without a ballot), after each bot's role and tier
/// were read from the lobby's gear, and what the roster says of the profiles read again. The meeting goes by the map and the
/// seed.
fn arm_factions(roster: &mut BenchRoster, level: u8, seed: u32) {
    let tier = roster.identities.iter().flatten().map(|bot| bot.equipment.tier).max().unwrap_or_default();
    let match_level = u16::from(*tier.levels().end());
    let teams = survarium::v026g::faction_wars::Teams::draw(match_level, u32::from(level) * 1000 + seed)
        .expect("SRP_BENCH_FACTION_WARS: the game data has no Faction Wars draw at the bots' level");
    for profile in &mut roster.profiles {
        teams.arm(profile);
    }
    roster.upgrades = roster.profiles.iter().map(Upgrades::of).collect();
    roster.grenades = roster.profiles.iter().map(frags_of).collect();
    let sides: Vec<String> = (0u8..)
        .zip(teams.factions())
        .filter_map(|(team, faction)| {
            let profile = roster.profiles.iter().find(|profile| profile.team == team)?;
            let guns: Vec<&str> = (0..profile.kits.len()).filter_map(|kit| primary_of(profile, kit)).collect();
            Some(format!("team {team} faction {faction} {guns:?}"))
        })
        .collect();
    // run-ab.sh takes a `factions` cell for one only with this line in its log.
    eprintln!("  faction wars: tier {tier}, match level {match_level}, {}", sides.join(", "));
}

/// The name of the weapon 1 a profile's kit holds.
fn primary_of(profile: &survarium::v026g::match_msgs::static_info::MatchProfile, kit: usize) -> Option<&'static str> {
    let (index, _) = profile.kits.get(kit)?.slots[7]?;
    let item = profile.items.get(usize::from(index))?;
    survarium::v026g::dictionary::Dictionary::shared().item(item.dict_id).map(|item| item.name.as_str())
}

/// The frag grenades of a profile's kits, as [`BenchRoster::grenades`] has them of the role's: none for a kit it lacks.
fn frags_of(profile: &survarium::v026g::match_msgs::static_info::MatchProfile) -> [standin_grenade::KitGrenades; 3] {
    let pockets = crate::v026g::bots::pockets::ProfilePockets::of_profile(profile, true);
    std::array::from_fn(|kit| {
        let slots = pockets.as_ref().and_then(|pockets| pockets.kits().get(kit)).into_iter().flatten().flatten();
        slots.filter(|pocket| crate::v026g::bots::arc::Grenade::named(pocket.name).is_some()).fold(
            standin_grenade::KitGrenades::default(),
            |sum, pocket| standin_grenade::KitGrenades {
                count: sum.count + u32::from(pocket.units),
                stored: sum.stored + pocket.stored.unwrap_or(0),
            },
        )
    })
}

/// Every body seen as a live human is (`SRP_BENCH_PING=<lo>-<hi>`,
/// ms): known to the clock less a ping drawn for each place, and
/// reckoned on from there (`Tracker::seen_late`). Off, the
/// bench's bots know each other to their decided ticks, up to
/// 100 ms past the clock, which no live human gives them.
/// `SRP_BENCH_PING_JITTER=<ms>`: each place's ping off by up to
/// that either way, anew every tick (a late input arriving in
/// bursts; with no `SRP_BENCH_PING`, around none).
fn see_late(bots: &mut Bots, places: usize, seed: u32) -> Vec<u32> {
    let jitter = bench_settings()
        .number::<u32>("SRP_BENCH_PING_JITTER")
        .unwrap_or(0);
    let pings = bench_pings(places, seed)
        .or_else(|| (jitter > 0).then(|| vec![0; places]));
    let ping_ms = pings.clone().unwrap_or_default();
    if let Some(pings) = pings {
        // The relay discards an input later than 425 ms less the
        // largest round trip of the other players (twice a ping
        // here, which is taken as the lateness itself:
        // `Game::late_relay_reach`); a body so late is shown with
        // no error, for the input never came.
        bots.tracker.seen_reach = (0..pings.len())
            .map(|place| {
                let others = pings.iter().enumerate().filter(|&(p, _)| p != place);
                425u32.saturating_sub(2 * others.map(|(_, &ping)| ping).max().unwrap_or(0))
            })
            .collect();
        bots.tracker.seen_late = Some(pings);
        bots.tracker.seen_jitter = (jitter, seed);
    }
    ping_ms
}

/// The map's routes, bushes and grass, as the run has them.
fn give_map_data(bots: &mut Bots, run: &Run, map: &MapBench) {
    let Run { ref dir, ref table, .. } = *run;
    let MapBench { ref project, .. } = *map;
    if let Some(table) = table {
        bots.set_routes(table);
    }
    // The bushes a sight line crosses (`SRP_BOT_FOLIAGE`, else `bot-foliage.json` of the mapdata folder).
    if let super::super::foliage::Source::Set(path) | super::super::foliage::Source::Default(path) = super::super::foliage::Source::choose(
        bench_settings().var_os("SRP_BOT_FOLIAGE").as_deref(),
        Some(dir),
    ) {
        bots.set_foliage(super::super::foliage::Foliage::load(&path, project).unwrap());
    }
    // The grass (`SRP_BOT_GRASS`, else `bot-grass.json` of the mapdata folder).
    if let super::super::grass::Source::Set(path) | super::super::grass::Source::Default(path) = super::super::grass::Source::choose_file(
        bench_settings().var_os("SRP_BOT_GRASS").as_deref(),
        Some(dir),
        super::super::grass::DEFAULT_FILE,
    ) {
        bots.set_grass(super::super::grass::Grass::load(&path, project).unwrap());
    }
}

/// What each bot's weapon is to the others: its kind, its shot reach, its shots.
fn give_weapons(bots: &mut Bots, roster: &BenchRoster, own_kits: bool) {
    // Every place's weapon known as a live match knows it (the
    // weapon 1 of its role; an issued kit's by the game data): play 11's matchup against the enemy's.
    if bench_settings().is_on("SRP_BENCH_WEAPONS") {
        let weapons = bots
            .bots
            .iter()
            .map(|bot| {
                let bot = bot.as_ref()?;
                if own_kits {
                    let kit = bot.gear.kits[0]?;
                    return Some(super::super::reflex::WeaponKind::of_class(kit.arms.primary.0.class));
                }
                super::super::reflex::WeaponKind::of_role(&bot.personality(bots.sides.tuning_of(bot.side)).name)
            })
            .collect();
        bots.set_weapons(weapons);
    }
    // Every bot's weapon 1 shot reach (H1c, `shot_reach`; read only
    // when `SenseTuning::shots` is by weapon).
    let reach = bots
        .bots
        .iter()
        .map(|bot| {
            let bot = bot.as_ref()?;
            let gun = bot.gear.worn()?.arms.primary.0;
            super::super::shot_reach::reach_of(&format!("wpn_{}", gun.item))
        })
        .collect();
    bots.set_shot_reach(reach);
    // [FT1] Every bot's weapon 1 and its ammunition, from its profile as the live server reads it (`game/driven.rs`).
    bots.set_enemy_shots(roster.profiles.iter().map(|p| super::super::reflex::EnemyShot::of_profile(p, 0, 7)).collect());
}

/// The armour each bot wears against a zone's hits, as the live server gives it (`game/driven.rs`): its profile's kit's
/// (`game::zone_armour_of`, the kit's items and its skills' modifiers), the stand-in's body wearing the same
/// ([`super::super::standin::Game::set_zone_armours`]), and every kit's for the crossings asked at the map's load. Read only
/// with `HazardTuning::zone_pools` routed, which also makes the stand-in's zones hurt the pools their hits take from.
fn give_zone_armour(bots: &mut Bots, roster: &BenchRoster) {
    for (place, profile) in roster.profiles.iter().enumerate() {
        let Some(kit) = bots.bots.get(place).and_then(Option::as_ref).map(|bot| bot.gear.kit) else {
            continue;
        };
        bots.set_zone_armour(place, crate::v026g::game::zone_armour_of(profile, kit));
        bots.set_kit_armours(place, (0..profile.kits.len()).map(|kit| crate::v026g::game::zone_armour_of(profile, kit)).collect());
    }
}

/// A map built cold (`SRP_BENCH_MAP_LATE_MS`): its tactics are built now and given to the bots that many ms
/// into the match, after their first spawn, as the live server gives a map that was not cached.
fn give_map(bots: &mut Bots, world: &Arc<World>) -> (String, Option<(u32, Arc<super::super::tactics::TacticsBase>)>) {
    match bench_settings().number::<u32>("SRP_BENCH_MAP_LATE_MS") {
        Some(late_ms) => {
            (format!("the map held to {late_ms} ms"), Some((late_ms, bots.base_on(world.clone()))))
        }
        None => (bots.map_ready_in_polls(world.clone(), 5), None),
    }
}

/// The frags read from a profile are those the roster has of the role's own kits, for every role and tier.
#[test]
fn the_frags_of_a_profile_are_the_kits_own() {
    use survarium::v026g::loadouts::{BotEquipment, BotTier, RusherKits};
    let tunings = super::super::tuning::CrewTunings::new(Arc::new(Tuning::default()));
    for tier in BotTier::ALL {
        let roster = bench_roster(&Seat::of_teams(&[0, 0, 0, 0]), BotEquipment::of(tier, RusherKits::default()), &tunings);
        let read: Vec<_> = roster.profiles.iter().map(frags_of).collect();
        assert_eq!(read, roster.grenades, "{tier}");
    }
}
