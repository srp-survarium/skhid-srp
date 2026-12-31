//! The start of one match: the bots seated, the stand-in game set up, every tally at zero, the stand-in people in place.

use super::*;
use super::game::{head_start, stand_in_game};
use super::seat::Seats;
use survarium::v026g::lobby::rooms::RoomSize;
use survarium::v026g::maps::RuleMode;

impl<'a> MatchBench<'a> {
    pub(super) fn open(run: &'a Run, map: &'a MapBench, size: RoomSize) -> Self {
        let Run { seed, .. } = *run;
        let MapBench { level, mode, ref project, limit_s, ref world, .. } = *map;
        let mut seated = Seats::take(run, map, size);
        let room = room_label(size);
        let fight = fight_tally::FightTally::default();
        let mut game = stand_in_game(run, map, size, &mut seated);
        let start = head_start(&mut game, mode);
        let Seats { seats, roster, mut bots, ping_ms, summary, late_map, ready_ms, ready_mb, protection_on, .. } = seated;
        for place in 0..seats.len() {
            bots.entered(place, true, 0);
        }
        let times = Times::default();
        // [CPU] The ticks' split and the clock's own reads from here: this match's.
        let _ = crate::v026g::bots::bench_cpu::take();
        let clock_reads_before = crate::v026g::bots::cpu_time::calls();
        let decisions = Decisions::default();
        super::super::path::reset_worst();
        let searches_before = super::super::path::searches();
        let carrier_before = super::super::carrier_home::cpu::ns();
        let crossings_before = super::super::crossing::counts();
        let rays_before = super::super::aimpoint::rays_cast();
        let limit_ms = limit_s * 1000;
        // How often a world reaches the bots: on the server's rule (`game::world_period`: its refresh, at most this
        // while bots play, at most 1 s while one waits to see its body), this being the server's own default unless
        // `SRP_BENCH_WORLD_MS` says otherwise (`settings::bench_world_ms`).
        let world_ms = super::super::settings::bench_world_ms(bench_settings());
        let refresh = crate::v026g::Timing::default().refresh;
        let (clock, next_world) = (0, world_ms);
        let worlds = Worlds::start(world_ms, refresh, next_world, seats.len());
        let by = ByPlay::start(&game);
        threat::new_match();
        let threat_searches_before = threat::searches();
        let threat_checks_before = threat::checks();
        let threat_spent_before = threat::spents();
        let raids = RaidTally::default();
        let mut events = BenchEvents::open(level, mode.number(), size);
        let fingerprint = super::super::fingerprint::Fingerprint::open(level, mode.number(), size, seed);
        crate::v026g::bots::hazards::damage_zone_fixes::compare_full(bench_settings().flag("SRP_BENCH_CROSSING_CHEAPER"));
        events.containers(&game);
        let carry = CarryTally::new(format!("{project}-{room}"));
        let routes = Some(RouteTally::start(game.bodies.len()));
        let push = Some(PushTally::start(world, game.bodies.len()));
        let perch_before = super::super::plays::goals::perch_counts();
        let human = HumanTally::start();
        let smoke_habit = human.as_ref().and_then(|h| standin_smoke::SmokeHabit::start(h.place, seed, level, mode.number(), usize::from(size.number())));
        let trap_habit = human.as_ref().and_then(|h| standin_trap_habit::TrapHabit::start(h.place, seed, level, mode.number(), usize::from(size.number())));
        bots.bench_human = human.as_ref().map(|h| h.place);
        // [design 5.6] `SRP_BENCH_HUMAN_PLAY`: the stand-in human goes for units, or for the artefact.
        let play = HumanPlay::from_env();
        assert!(play == HumanPlay::Bot || bots.bench_human.is_some(), "SRP_BENCH_HUMAN_PLAY needs SRP_BENCH_HUMAN=<place>");
        match play {
            HumanPlay::Bot | HumanPlay::Hunter => {}
            HumanPlay::Capture => bots.bench_human_takes = super::super::plays::PlayKind::Capture,
            HumanPlay::Carrier => bots.bench_human_takes = super::super::plays::PlayKind::Grab,
        }
        bots.bench_human_dial = bench_settings().var("SRP_BENCH_HUMAN_DIAL").as_deref() == Ok("on");
        bots.bench_enemy_lanes = EnemyLanes::from_env();
        let blocks = BlockTally::default();
        // `SRP_BENCH_VIEW_ERROR=1`: every world fix the bots are given of a body not a bot is moved by the live error
        // (view_error.rs); a bot's own body never is.
        let view_error = ViewError::from_env(game.bodies.len(), seed);
        let hits = HitTally::default();
        let mut owner = owner::OwnerTally::new(game.bodies.len());
        owner.set_pings(ping_ms);
        game.set_grenade_kits(&roster.grenades);
        game.set_heal_kits(&roster.profiles);
        game.set_radio_kits(&roster.profiles);
        game.set_zone_armours(&roster.profiles);
        set_speed_levels(&roster, &mut bots, &mut game);
        let camper_start_spot = set_camper(run, map, size, &mut bots, &mut game, &mut owner);
        let stood = Stood::start(seats.len());
        let lone = game.lone.is_some().then(|| LoneTally::start(seats.len(), bench_tier(), bots.bench_human));
        let zones = start_zones(world, &mut game);
        Self {
            run,
            map,
            room,
            seats,
            protection_on,
            roster,
            bots,
            game,
            start,
            late_map,
            summary,
            ready_ms,
            ready_mb,
            limit_ms,
            clock,
            camper_start_spot,
            times,
            decisions,
            fight,
            raids,
            events,
            fingerprint,
            carry,
            routes,
            push,
            human,
            lone,
            smoke_habit,
            trap_habit,
            blocks,
            view_error,
            hits,
            owner,
            before: Before {
                clock_reads_before,
                searches_before,
                carrier_before,
                crossings_before,
                rays_before,
                threat_searches_before,
                threat_checks_before,
                threat_spent_before,
                perch_before,
            },
            worlds,
            takes: Takes::default(),
            stood,
            by,
            collects: Collects::default(),
            holders: Holders::default(),
            lives: Lives::default(),
            zones,
        }
    }
}

/// `SRP_BENCH_STAND_IN_LEVEL` (on by default): the bodies go at their kit's level and the bots' tracker starts there too, as the server hands it.
fn set_speed_levels(roster: &BenchRoster, bots: &mut Bots, game: &mut Game) {
    if standin_level::enabled() {
        let levels = standin_level::levels(&roster.upgrades, bots.bench_human);
        game.set_speed_levels(&levels);
        for (place, &level) in levels.iter().enumerate() {
            bots.set_speed_level(place, level);
        }
        // [A331] The kit's computed speed factors, as the server hands them (`game/driven.rs`); the stand-in human has its own.
        for (place, profile) in roster.profiles.iter().enumerate() {
            if Some(place) != bots.bench_human
                && let Some(candidates) = survarium::v026g::bot_skills::profile_movement_candidates(profile, 0)
            {
                bots.set_speed_candidates(place, candidates);
            }
        }
    }
}

/// The stand-in camper plays by his own tuning (`human_tuning`: the build's defaults with the human aim of
/// `camper_human_aim.json`) whatever his team's tuning is, so that the two runs of a head-to-head bench face the same
/// opponent, and a change of the bots' aim does not move him.
/// [A302] `SRP_BENCH_CAMPER_AIM=hunter`: the hunter's tuning instead, a camping owner.
fn set_camper(run: &Run, map: &MapBench, size: RoomSize, bots: &mut Bots, game: &mut Game, owner: &mut owner::OwnerTally) -> bool {
    let Run { seed, .. } = *run;
    let MapBench { mode, ref project, ref world, .. } = *map;
    let camper_options = camper::CamperOptions::from_env();
    // [patch 179] The A/B's "before" arm: the shot rule off (`SRP_BENCH_SHOT_RULE=off`).
    crate::v026g::bots::protection::held::SHOT_RULE_OFF.store(
        bench_settings().var("SRP_BENCH_SHOT_RULE").ok().as_deref() == Some("off"),
        std::sync::atomic::Ordering::Relaxed,
    );
    let camper_aim = bench_settings().var("SRP_BENCH_CAMPER_AIM").ok();
    let camper_plays_by = Arc::new(camper_tuning(camper_aim.as_deref()).unwrap_or_else(|e| panic!("{e}")));
    bots.bench_camper = bench_settings()
        .number_or_refuse::<Place>("SRP_BENCH_CAMPER")
        .map(|place| BenchCamper::new(camper_options.side.place(place, usize::from(size.number()), seed), camper_options, seed, camper_plays_by));
    let camper_place = bots.bench_camper.as_ref().map(BenchCamper::place);
    owner.set_camper(camper_place);
    // [A320 B3g] The isolated flank test: only the job flankers hurt the stand-in camper.
    if bench_settings().flag("SRP_BENCH_CAMPER_FLANK_ONLY") {
        game.flank_only = camper_place;
    }
    // [A290] `SRP_BENCH_HUMAN_PLAY=hunter` and `=carrier`: the stand-in human plays by his own fixed tuning, on the camper's hooks
    // (`standin_hunter.rs`); he is no camper to the tallies.
    let on_his_hooks = match HumanPlay::from_env() {
        HumanPlay::Hunter => Some((CamperState::Hunting(Box::default()), hunter_tuning())),
        HumanPlay::Carrier => {
            assert!(mode == RuleMode::ArtefactHunt, "SRP_BENCH_HUMAN_PLAY=carrier carries Artifact Hunt's artefact: mode {mode}");
            Some((CamperState::Playing, human_tuning()))
        }
        HumanPlay::Bot | HumanPlay::Capture => None,
    };
    if let Some((state, tuning)) = on_his_hooks {
        let place = bots.bench_human.expect("the stand-in human has a place");
        assert!(camper_place.is_none(), "SRP_BENCH_HUMAN_PLAY=hunter and =carrier ride on the camper's hooks: not with SRP_BENCH_CAMPER");
        bots.bench_camper = Some(BenchCamper::human(place, state, seed, Arc::new(tuning)));
    }
    // [shot origin] The stand-in human and the stand-in camper stand for clients: their shot lines start at the eye, with
    // none of the bots' position scatter (`standin_hitbox::ShotOrigin`).
    for place in [bots.bench_human, camper_place].into_iter().flatten() {
        game.set_shot_origin(place, standin_hitbox::ShotOrigin::Own);
    }
    // [A318] The stand-in camper's body reckoned by his own kin (his pinned tuning), whatever the arm's, on the match's one
    // world: every world-built id (regions, cells, links, sight) comes from that one world. A world of his own was tried
    // and dropped: his drive read team state built on the arm's world (`threat::free_regions` out of bounds).
    if let Some(camper) = bots.bench_camper.as_ref() {
        let (place, kin) = (camper.place(), camper.tuning().kin.clone());
        bots.bench_pin_place(place, kin, world.clone());
    }
    owner.set_scoreboard(format!("{project} {} seed {seed}", room_label(size)), mode, bots.bench_human, camper_place);
    if let Some(place) = camper_place
        && camper_options.long_gun
    {
        bots.arm_camper_long(place, bench_tier());
    }
    // `SRP_BENCH_CAMPER_START=spot`: each of his lives starts on his spot (the one his own think takes, `camper_spot_at`), and
    // his map side is named for him: his first feet lie near the other team's spawns, which would name theirs (`Tactics::side_at`).
    let camper_start_spot = camper_place.is_some() && matches!(camper_options.start, CamperStart::Spot(_));
    if let Some(place) = camper_place
        && camper_start_spot
    {
        let side = i32::from(game.bodies[place].side.byte());
        if let Some((at, _)) = bots.tactics.as_ref().and_then(|tactics| camper_move::camper_spot_at(tactics, side, &camper_options)) {
            game.placed_start = Some(PlacedStart { place, at, walk_ms: 0 });
            game.spawn(place);
            if let Some(bot) = bots.bots[place].as_mut() {
                bot.map_side = Some(side);
            }
        }
    }
    camper_start_spot
}

/// The zones as the run has them ([`Zones`]), and the game's own switches of them.
fn start_zones(world: &Arc<World>, game: &mut Game) -> Zones {
    let zone_damage = bench_settings().var("SRP_BENCH_ZONE_DAMAGE").is_ok_and(|v| v == "1");
    let anomaly_energy = bench_settings().var("SRP_BENCH_ANOMALY_ENERGY").is_ok_and(|v| v == "1");
    game.zone_routed = true;
    // The client's zone rule (a hit at the body's place in the zone, the interval included; bots in live lose exactly
    // that): on unless `SRP_BENCH_ZONE_INTENSITY=0` (the flat full hit the stand-in had).
    game.zone_intensity = bench_settings().var("SRP_BENCH_ZONE_INTENSITY").is_ok_and(|v| v != "0");
    let inside = Hazards::build(world, 0.0);
    let (zone_takes, zone_spots) = (0u32, Vec::<Vec3>::new());
    Zones { zone_damage, anomaly_energy, inside, zone_takes, zone_spots, catches_read: 0 }
}
