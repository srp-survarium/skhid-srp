//! A one-sided run (`SRP_BENCH_ONE_SIDE`, the head-to-head benches) gives team 1 another tuning. Every decision of a team reads
//! its own team's (`SideStates::tuning`): a read of team 0's for team 1's bots would mix the rules of the two sides without a
//! sound. These tests give team 1 a setting that team 0 does not have, at each place that reads a tuning, and look for it
//! in team 1's results only. The plays and the reflex take the `&Tuning` that the think and the commander hand them
//! (`Ctx::tuning`, `Reflex::think_with`), so the think and the commander are their inputs here.

use super::*;
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::pools::LimbMax;

use crate::v026g::bots::tuning::CrewTunings;

fn tunings(team0: Tuning, team1: Tuning) -> CrewTunings {
    let mut tunings = CrewTunings::new(Arc::new(team0));
    tunings.give_second(Arc::new(team1));
    tunings
}

/// Two bots a side on the soak field, in play, each reckoned alive by the bots' own tracker, with one poll made.
fn after_one_poll(team0: Tuning, team1: Tuning) -> (Bots, u32) {
    let teams = [0u8, 0, 1, 1];
    let mut bots = Bots::new_with(
        0x7EA3,
        Mode::Teams(TeamMode::TeamDeathmatch),
        0,
        &Side::of_bytes(&teams),
        &[true; 4],
        &[None; 4],
        tunings(team0, team1),
        Trace::none(0),
    );
    bots.map_ready(soak_world());
    let spots = [(10.0, 30.0), (14.0, 30.0), (70.0, 30.0), (72.0, 34.0)];
    for (place, (x, z)) in spots.into_iter().enumerate() {
        bots.entered(place, true, 0);
        let fix = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            time: 1_000,
            alive: true,
            inserted: 100,
            feet: Some(Vec3::new(x, 0.0, z)),
            yaw: 0.0,
            pitch: 0.0,
            keys: 0,
            speed: Some(0.0),
        };
        bots.fixed(place, fix, Some(1.0));
    }
    let now = 1_100;
    bots.poll(Clock { clock: now, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    (bots, now)
}

/// The commander's pass, the bots' think and the drive each run on their own team's tuning.
#[test]
fn the_commander_the_think_and_the_drive_use_their_teams_tuning() {
    let mut team0 = Tuning::default();
    team0.think.commander_ms = 2_000;
    team0.think.think_ms = (100, 100);
    let mut team1 = team0.clone();
    team1.think.commander_ms = 9_000;
    team1.think.think_ms = (700, 700);
    let (bots, now) = after_one_poll(team0, team1);
    // The commander (`commander.rs`): when its team's next pass is.
    assert_eq!(bots.sides.of(Side::FIRST).clock.next, now + 2_000);
    assert_eq!(bots.sides.of(Side::SECOND).clock.next, now + 9_000);
    // The think (`think::schedule`): when each bot's next think is.
    for place in [0, 1] {
        assert_eq!(bots.bots[place].as_ref().unwrap().clocks.next_think, now + 100, "team 0 bot {place}");
    }
    for place in [2, 3] {
        assert_eq!(bots.bots[place].as_ref().unwrap().clocks.next_think, now + 700, "team 1 bot {place}");
    }
    // The drive (`drive_tick`, from `START_AFTER_MS` past the bot's entry on): every bot has its stamina gauge.
    let mut bots = bots;
    for clock in (now + 100..=2_900).step_by(100) {
        bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    }
    for place in 0..4 {
        assert!(bots.bots[place].as_ref().unwrap().motor.bar.gauge.is_some(), "bot {place} has stamina");
    }
}

/// When both teams share the same commander cadence, team 1's second tick is staggered by half a period
/// so the two teams' commander passes do not land on the same poll, then resumes full cadence.
#[test]
fn matching_cadence_commanders_stagger_team_1_by_half_period() {
    let mut team0 = Tuning::default();
    team0.think.commander_ms = 500;
    let team1 = team0.clone();
    let (mut bots, now) = after_one_poll(team0, team1);
    assert_eq!(bots.sides.of(Side::FIRST).clock.next, now + 500);
    assert_eq!(bots.sides.of(Side::SECOND).clock.next, now + 250);
    bots.poll(Clock { clock: now + 250, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    assert_eq!(bots.sides.of(Side::FIRST).clock.next, now + 500, "team 0 unchanged at +250 ms");
    assert_eq!(bots.sides.of(Side::SECOND).clock.next, now + 750, "team 1 advances by full 500 ms");
}

/// A simultaneous wake-up (`next_commander = time` on both teams) after the opening pass defers team 1
/// off team 0's poll by one tick instead of running both commanders together, then re-staggers team 1
/// by half a period; mixed cadences are not deferred.
#[test]
fn simultaneous_wakeup_defers_team_1_off_team_0_tick_and_restaggers() {
    let mut team0 = Tuning::default();
    team0.think.commander_ms = 500;
    let team1 = team0.clone();
    let (mut bots, now) = after_one_poll(team0, team1);
    assert_eq!(bots.sides.of(Side::FIRST).clock.last, Some(now));
    assert_eq!(bots.sides.of(Side::SECOND).clock.last, Some(now));

    let wake = now + 200;
    bots.sides.of_mut(Side::FIRST).clock.next = wake;
    bots.sides.of_mut(Side::SECOND).clock.next = wake;
    bots.poll(Clock { clock: wake, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    assert_eq!(bots.sides.of(Side::FIRST).clock.last, Some(wake), "team 0 runs on the wake-up poll");
    assert_eq!(bots.sides.of(Side::FIRST).clock.next, wake + 500);
    assert_eq!(bots.sides.of(Side::SECOND).clock.last, Some(now), "team 1 must not collide with team 0 on the same poll");
    assert_eq!(
        bots.sides.of(Side::SECOND).clock.next,
        wake + survarium::v026g::match_msgs::TICK_MS,
        "team 1 deferred by one tick"
    );

    let next_tick = wake + survarium::v026g::match_msgs::TICK_MS;
    bots.poll(Clock { clock: next_tick, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    assert_eq!(bots.sides.of(Side::FIRST).clock.last, Some(wake), "team 0 does not re-run at +50 ms");
    assert_eq!(bots.sides.of(Side::SECOND).clock.last, Some(next_tick), "team 1 runs on the next tick");
    assert_eq!(
        bots.sides.of(Side::SECOND).clock.next,
        next_tick + 500 - 250,
        "team 1 re-staggers by half a period off team 0's next tick"
    );

    // Mixed cadences: simultaneous wake-up runs both without deferral.
    let mut mixed0 = Tuning::default();
    mixed0.think.commander_ms = 500;
    let mut mixed1 = mixed0.clone();
    mixed1.think.commander_ms = 1_000;
    let (mut mixed, mnow) = after_one_poll(mixed0, mixed1);
    let mwake = mnow + 200;
    mixed.sides.of_mut(Side::FIRST).clock.next = mwake;
    mixed.sides.of_mut(Side::SECOND).clock.next = mwake;
    mixed.poll(Clock { clock: mwake, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    assert_eq!(mixed.sides.of(Side::FIRST).clock.last, Some(mwake));
    assert_eq!(mixed.sides.of(Side::SECOND).clock.last, Some(mwake), "mixed cadence is not deferred");
}

/// The commanders' passes of two teams, poll by poll, as the code before the clock's two arms ran them (recorded from it): the
/// commanders alone (`Bots::commanders`, no think, so only the clock and the wake-ups below decide), a poll a tick. Equal
/// cadences: team 1's first pass pulled half a period early off team 0's next; a wake-up of both, team 1 put off a tick and then
/// pulled half a period early (the stagger of a real match's first playing poll); team 0 woken three polls running while team 1
/// is due, team 1 put off twice at most, then both in one poll. Then cadences of their own: never put off.
#[test]
fn the_teams_commanders_run_as_recorded() {
    use crate::v026g::bots::commander::Wake;
    let tick = survarium::v026g::match_msgs::TICK_MS;
    let run = |team1_ms: u32, wakes: &[(u32, Side)], to: u32| {
        let mut team0 = Tuning::default();
        team0.think.commander_ms = 500;
        let mut team1 = team0.clone();
        team1.think.commander_ms = team1_ms;
        let (mut bots, now) = after_one_poll(team0, team1);
        let mut passes: Vec<(u32, Side)> = [Side::FIRST, Side::SECOND]
            .into_iter()
            .filter(|&side| bots.sides.of(side).clock.last == Some(now))
            .map(|side| (now, side))
            .collect();
        let mut notes = Vec::new();
        for clock in (now + tick..=to).step_by(tick as usize) {
            for &(_, side) in wakes.iter().filter(|&&(at, _)| at == clock) {
                bots.sides.of_mut(side).clock.wake(Wake::At(clock));
            }
            let clock = Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true };
            let world = bots.tactics.as_ref().map(|t| t.world.clone());
            let view = bots.tracker.view(&clock, &bots.sides.match_wide().kin, world.as_deref());
            bots.commanders(PlayNow::On, &view, |bots, slot| {
                passes.push((clock.clock, bots.sides.side(slot).side));
                bots.commander(slot, &view, &mut notes);
            });
        }
        passes
    };
    let (first, second) = (Side::FIRST, Side::SECOND);
    let equal = run(
        500,
        &[(2_200, first), (2_200, second), (3_300, first), (3_300, second), (3_350, first), (3_400, first)],
        4_500,
    );
    let recorded: &[(u32, Side)] = &[
        (1_100, first), (1_100, second), // `after_one_poll`'s pass: team 1's next pulled half a period early, onto 1_350
        (1_350, second), (1_600, first), (1_850, second), (2_100, first),
        (2_200, first), (2_250, second), // both woken at 2_200: team 1 put off a tick, then pulled half a period early
        (2_500, second), (2_700, first), (3_000, second), (3_200, first),
        (3_300, first), (3_350, first), (3_400, first), (3_400, second), // team 1 put off twice, then with team 0
        (3_650, second), (3_900, first), (4_150, second), (4_400, first),
    ];
    assert_eq!(equal, recorded);
    let own = run(1_000, &[(2_300, first), (2_300, second)], 2_700);
    let recorded: &[(u32, Side)] =
        &[(1_100, first), (1_100, second), (1_600, first), (2_100, first), (2_100, second), (2_300, first), (2_300, second)];
    assert_eq!(own, recorded);
}

/// The bots of a team are made of its tuning: the skill a tier starts at, and the motor's feel (`Bots::new_with`).
#[test]
fn the_bots_of_team_1_are_made_of_team_1s_tuning() {
    let mut team1 = Tuning::default();
    team1.feel.lip_guard_ticks += 3;
    let lip = team1.feel.lip_guard_ticks;
    let teams = [0u8, 1];
    let bots = Bots::new_with(
        0x7EA4,
        Mode::Teams(TeamMode::TeamDeathmatch),
        0,
        &Side::of_bytes(&teams),
        &[true; 2],
        &[None; 2],
        tunings(Tuning::default(), team1),
        Trace::none(0),
    );
    assert_ne!(bots.bots[0].as_ref().unwrap().motor.feel.lip_guard_ticks, lip);
    assert_eq!(bots.bots[1].as_ref().unwrap().motor.feel.lip_guard_ticks, lip);
}

/// The bench gives the tracker every body's pockets from its profile (`bench_throws`), as the live server does: each
/// is a bot's pockets, and the frags it can throw are the frags its first kit holds, so the bots' frag rolls go by
/// them (`aim.combat.grenade_kit_cap`) and not by an assumed frag.
#[test]
fn the_bench_reads_every_bodys_pockets_from_its_profile() {
    use crate::v026g::bots::live_grenades::Throws;
    use survarium::v026g::loadouts::{BotEquipment, BotTier, RusherKits, bot_equipment_of, bot_kits_kit, grenades_in};
    let teams = [0u8, 0, 0, 0, 1, 1, 1, 1];
    let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
    let tunings = tunings(Tuning::default(), Tuning::default());
    let roster = bench_roster(&Seat::of_teams(&teams), equipment, &tunings);
    let throws = crate::v026g::bots::tests::bench::bench_throws(&roster, &tunings);
    assert_eq!(throws.len(), teams.len());
    for (place, (throws, profile)) in throws.iter().zip(&roster.profiles).enumerate() {
        assert!(matches!(throws, Throws::Bot(_)), "place {place}: {throws:?}");
        let (equipment, role) = bot_equipment_of(profile).expect("a bot");
        let first = bot_kits_kit(equipment, role, tunings.of_side(Side::of_byte(teams[place])).kit.pockets())[0];
        // The frags: the kit's grenades but its smoke (`kit.smoke`, radio_place by default), thrown with its own key.
        let dictionary = survarium::v026g::dictionary::Dictionary::shared();
        let smokes: u32 = first
            .items
            .iter()
            .filter(|item| dictionary.item(item.dict_id).is_some_and(|row| row.name == "rdg-m"))
            .map(|item| item.count)
            .sum();
        assert_eq!(throws.frags_left(), Some((grenades_in(first) - smokes) as u16), "place {place} {role:?}");
    }
    let mut bots = facing_bots(Tuning::default(), Tuning::default(), 0x5E10);
    let throws = crate::v026g::bots::tests::bench::bench_throws(&bench_roster(&Seat::of_teams(&[0, 0, 1, 1]), equipment, &tunings), &tunings);
    for (place, throws) in throws.into_iter().enumerate() {
        bots.set_throws(place, throws);
    }
    assert!((0..4).all(|place| bots.tracker.frags_left(place).is_some()));
    // The bench's own poll tells each bot's grenade logic what its kit holds, as `Bots::poll` does (it did not:
    // the bench's bots rolled frags their kit did not hold).
    let mut times = crate::v026g::bots::tests::bench::Times::default();
    crate::v026g::bots::tests::bench::timed_poll(&mut bots, Clock { clock: 1_100, time_left_s: 600.0, total_s: 900.0, match_runs: true }, &mut times);
    for place in 0..4 {
        let bot = bots.bots[place].as_ref().unwrap();
        assert_eq!(bot.reflex.frags_left(), bots.tracker.frags_left(place), "place {place}");
    }
}

/// The kits of a bench team are built with the pocket store of 100: profiles store stacks behind the slot, and the
/// stand-in's drugs and the bots' prior follow them.
#[test]
fn the_kits_are_built_with_the_pocket_store() {
    use crate::v026g::bots::stock::{Drug, Pantry};
    use survarium::v026g::loadouts::{BotEquipment, BotTier, RusherKits};
    let teams = [0u8, 0, 1, 1];
    let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
    let roster = bench_roster(&Seat::of_teams(&teams), equipment, &tunings(Tuning::default(), Tuning::default()));
    for place in 0..teams.len() {
        let pantry = Pantry::of_profile(&roster.profiles[place]);
        assert_eq!(pantry.total(Drug::Medkit), 100, "place {place}");
        let heal = crate::v026g::bots::tests::standin_heal::Heal::of_profile(&roster.profiles[place]);
        assert_eq!(heal.store_of(Drug::Medkit), 100, "place {place}");
        for kits in &roster.grenades[place] {
            assert!(kits.stored == 0 || kits.stored == 100, "place {place} {kits:?}");
        }
    }
}

/// What each team's avoidance made of the throw keys of its first bots, with `throws` given to every place: both teams' first
/// bots press the throw key, a mate of each stands where it comes to rest.
fn grenade_probe(throws: impl Fn() -> crate::v026g::bots::live_grenades::Throws) -> [[crate::v026g::bots::grenade_threat::AvoidStats; 4]; 2] {
    use crate::v026g::bots::live_grenades::Phase;
    use crate::v026g::drive::key;
    let (mut bots, mut now) = after_one_poll(Tuning::default(), Tuning::default());
    for place in 0..4 {
        bots.set_throws(place, throws());
    }
    let fix = |time: u32, feet: Vec3, keys: u32| Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        time,
        alive: true,
        inserted: 100,
        feet: Some(feet),
        yaw: 0.0,
        pitch: 0.0,
        keys,
        speed: Some(0.0),
    };
    for thrower in [0usize, 2] {
        bots.tracker.input(thrower, now, key::GRENADE, (0.0, 0.0), 0.0, &crate::v026g::bots::kin::Kinematics::default(), None);
    }
    assert_eq!(bots.tracker.live_grenades().len(), 2, "both throw keys are listed");
    let mut placed = [false; 2];
    while now < 8_000 {
        now += 100;
        bots.poll(Clock { clock: now, time_left_s: 600.0, total_s: 900.0, match_runs: true });
        for (i, (thrower, mate)) in [(0usize, 1usize), (2, 3)].into_iter().enumerate() {
            let flying = bots.tracker.live_grenades().iter().find(|g| g.by == thrower).map(|g| g.phase);
            if let (false, Some(Phase::Flying { rest, .. })) = (placed[i], flying) {
                bots.fixed(mate, fix(now - 100, rest, 0), Some(1.0));
                placed[i] = true;
            }
        }
    }
    assert_eq!(placed, [true, true], "both grenades flew");
    bots.grenade_counts()
}

/// An assumed grenade (from a bot's throw key with pockets read and empty) is refused by both teams.
#[test]
fn an_assumed_grenade_is_refused_by_bots_reading_pockets() {
    use crate::v026g::bots::live_grenades::{Pocketed, Pockets, Throws, Whose};
    let medkit = || Throws::Bot(Pockets::new([Some((Pocketed::Other, 1)), None, None, None, None, None]).into());
    let counts = grenade_probe(medkit);
    let assumed = Whose::Assumed.index();
    let noticed = |team: usize| counts[team].iter().map(|a| a.noticed.iter().sum::<u32>()).sum::<u32>();
    for team in 0..2 {
        assert_eq!(noticed(team), 0, "team {team} reads the bots' pockets: it knows of none");
        assert!(counts[team][assumed].refused >= 1, "team {team} counts what it refused: {counts:?}");
    }
}

/// A throw key of a bot whose pockets were never read (the bench's bots, which do not call `set_throws`) may throw a frag: every
/// team dodges it, and none is counted as refused.
#[test]
fn a_grenade_of_a_bot_with_unread_pockets_is_dodged_by_every_team() {
    use crate::v026g::bots::live_grenades::{Throws, Whose};
    let counts = grenade_probe(|| Throws::GrenadeKeyIsFrag);
    let unread = Whose::Unread.index();
    for team in 0..2 {
        assert!(counts[team][unread].noticed_mate >= 1, "team {team} knows of its mate's: {counts:?}");
        assert_eq!(counts[team][unread].refused, 0, "team {team} refuses none");
        assert_eq!(counts[team][Whose::Assumed.index()].refused, 0);
    }
}

/// The frag cap's wiring through `Bots::poll`: each poll hands every bot the frags its kit holds (`Throws::frags_left`), none for
/// a kit nobody read.
#[test]
fn the_frags_a_kit_holds_reach_the_reflex_of_each_bot() {
    use crate::v026g::bots::live_grenades::{Pocketed, Pockets, Throws};
    let (mut bots, now) = after_one_poll(Tuning::default(), Tuning::default());
    let medkit = || Throws::Bot(Pockets::new([Some((Pocketed::Other, 1)), None, None, None, None, None]).into());
    let frags = || Throws::Bot(Pockets::new([None, Some((Pocketed::Frag, 2)), None, None, None, None]).into());
    for (place, throws) in [medkit(), frags(), medkit(), Throws::GrenadeKeyIsFrag].into_iter().enumerate() {
        bots.set_throws(place, throws);
    }
    bots.poll(Clock { clock: now + 100, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    let held: Vec<_> = (0..4).map(|place| bots.bots[place].as_ref().unwrap().reflex.frags_left()).collect();
    assert_eq!(held, [Some(0), Some(2), Some(0), None]);
}

/// The facts of a world (`facts.rs`): a team whose battery cheat is on has no HUD of the batteries. Team 1's dropped battery is
/// on team 1's HUD (as in `a_dropped_battery_put_back_after_a_fall_stays_on_its_teams_hud`) when team 1's cheat is off, and not
/// when it is on, whatever team 0's is.
#[test]
fn the_facts_read_the_battery_cheat_of_the_team_they_are_for() {
    let hud_of_team_1 = |cheat0: bool, cheat1: bool| {
        let (mut team0, mut team1) = (Tuning::default(), Tuning::default());
        team0.cheats.batteries = cheat0;
        team1.cheats.batteries = cheat1;
        let mut bots = Bots::new_with(
            0x7EA5,
            Mode::Teams(TeamMode::Batteries),
            0,
            &[Side::FIRST, Side::SECOND],
            &[true, true],
            &[None; 2],
            tunings(team0, team1),
            Trace::none(0),
        );
        for place in 0..2 {
            bots.entered(place, true, 100);
        }
        let lying = |time: u32, at: Vec3, mask: u32| WorldFacts {
            time,
            batteries: vec![BatteryState::Free(at)],
            marks: vec![mask],
            ..WorldFacts::default()
        };
        bots.facts(lying(1_000, Vec3::new(-14.0, 21.7, -61.4), 0));
        bots.facts(WorldFacts { time: 2_000, batteries: vec![BatteryState::Carried(None)], marks: vec![0], ..WorldFacts::default() });
        bots.facts(lying(3_000, Vec3::new(-43.58, 19.55, 3.80), 2));
        bots.sides.of(Side::SECOND).knowledge.battery(0).is_some_and(|k| k.hud)
    };
    assert!(hud_of_team_1(true, false), "team 1's cheat is off: its HUD shows the battery");
    assert!(!hud_of_team_1(false, true), "team 1's cheat is on: no HUD, whatever team 0's is");
}

/// The cover rule's spot cost is a team's tuning: team 1 and team 0 each read their own `cover.spot_cost`.
#[test]
fn the_cover_rule_is_the_rule_of_the_team_that_asks() {
    let (mut team0, mut team1) = (Tuning::default(), Tuning::default());
    team0.cover.spot_cost = crate::v026g::bots::tuning::SpotCost::of(0.5);
    team1.cover.spot_cost = crate::v026g::bots::tuning::SpotCost::of(1.0);
    let (bots, _) = after_one_poll(team0, team1);
    let costs = [0u8, 1].map(|team| bots.tuning_of(Side::of_byte(team)).cover.rule().spot_cost.get());
    assert_eq!(costs, [0.5, 1.0], "each team's own spot cost");
}

/// Two bots a side, 30 m apart across x = 35 on the soak field, each facing the other team, in play.
fn facing_bots(team0: Tuning, team1: Tuning, seed: u32) -> Bots {
    use crate::v026g::bots::kin::yaw_of;
    let teams = [0u8, 0, 1, 1];
    let mut bots = Bots::new_with(
        seed,
        Mode::Teams(TeamMode::TeamDeathmatch),
        0,
        &Side::of_bytes(&teams),
        &[true; 4],
        &[None; 4],
        tunings(team0, team1),
        Trace::none(0),
    );
    bots.map_ready(soak_world());
    let spots = [(20.0, 28.0), (20.0, 32.0), (50.0, 28.0), (50.0, 32.0)];
    for (place, (x, z)) in spots.into_iter().enumerate() {
        bots.entered(place, true, 0);
        let yaw = yaw_of([if teams[place] == 0 { 1.0 } else { -1.0 }, 0.0]);
        let fix = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            time: 1_000,
            alive: true,
            inserted: 100,
            feet: Some(Vec3::new(x, 0.0, z)),
            yaw,
            pitch: 0.0,
            keys: 0,
            speed: Some(0.0),
        };
        bots.fixed(place, fix, Some(1.0));
    }
    bots
}

/// A cloud across the middle (35, 30) poured at `pours`: it hides from `pours` + 0.7 s.
fn across_middle(pours: u32) -> crate::v026g::bots::smoke::Cloud {
    use crate::v026g::bots::smoke::{Cloud, MatchMs, SmokeGrenade};
    Cloud {
        by: 2,
        side: Side::SECOND,
        placed: crate::v026g::bots::smoke::Placed::Arc,
        centre: Vec3::new(35.0, 0.0, 30.0),
        thrown: MatchMs(pours.saturating_sub(4_000)),
        pours: MatchMs(pours),
        shape: SmokeGrenade::RDG_M.cloud,
    }
}

/// Smoke blocks sight for both teams when a cloud lies between them.
#[test]
fn a_cloud_blocks_sight_between_teams() {
    let mut bots = facing_bots(Tuning::default(), Tuning::default(), 0x5E0C);
    bots.tracker.add_cloud(across_middle(0));
    for clock in (1_100..=4_000).step_by(100) {
        bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    }
    let seen = |place: usize| {
        let bot = bots.bots[place].as_ref().unwrap();
        bot.memory.all_seen(4_000, 4_000).iter().map(|t| t.who()).collect::<Vec<_>>()
    };
    for place in 0..4 {
        assert!(seen(place).is_empty(), "bot {place} saw {:?} through the smoke", seen(place));
    }
}

/// The smoke counts are wired (`smoke::tally`, read by the `smoke` owner topic): both teams read smoke; they see each
/// other and fire for 2 s in the open, then a cloud pours between them. Each team's bots lose their live sights to it
/// (a look), the aim's target (its look), sights they never begin (the other enemy), and spray at the last point.
#[test]
fn the_smoke_counts_fire_when_a_cloud_comes_between_two_fighting_teams() {
    use crate::v026g::bots::smoke::tally::{self, Event};
    let before = tally::counts();
    let mut bots = facing_bots(Tuning::default(), Tuning::default(), 0x5E0D);
    for clock in (1_100..=3_000).step_by(25) {
        bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    }
    // It hides from 3.1 s, the forming time of the defaults' rule before it.
    let shape = crate::v026g::bots::smoke::SmokeGrenade::RDG_M.cloud;
    let formed = crate::v026g::bots::smoke::Forming::of(&Tuning::default().smoke).ms(&shape);
    bots.tracker.add_cloud(across_middle(3_100 - formed));
    for clock in (3_025..=5_000).step_by(25) {
        bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    }
    let after = tally::counts();
    let got = |team: usize, e: Event| after[team][e as usize] - before[team][e as usize];
    for team in [0, 1] {
        let counts: Vec<(Event, u64)> = [Event::SightLost, Event::NotSeen, Event::AimLost, Event::Spray]
            .into_iter()
            .map(|e| (e, got(team, e)))
            .collect();
        println!("team {team}: {counts:?}");
        assert!(counts.iter().all(|&(_, n)| n > 0), "team {team}: {counts:?}");
    }
}

/// The spacing switches are a team's too: team 1 and team 0 each read their own `spacing.lane_draw`.
#[test]
fn the_spacing_switches_are_the_switches_of_the_team_that_asks() {
    let (team0, mut team1) = (Tuning::default(), Tuning::default());
    team1.spacing.lane_draw = None;
    let (bots, _) = after_one_poll(team0, team1);
    assert_eq!([0u8, 1].map(|team| bots.tuning_of(Side::of_byte(team)).spacing.lane_draw.is_some()), [true, false]);
}

/// The gang-up cap (PR C item 20) is a team's switch: team 0 as today (on), team 1 without it. The commander of a team builds
/// the rule from its own `tuning_of(team)`; what the rule does is in the tests of `team.rs`.
#[test]
fn the_gang_up_switch_is_the_switch_of_the_team_that_asks() {
    let (team0, mut team1) = (Tuning::default(), Tuning::default());
    team1.threat.gang_up = None;
    let (bots, _) = after_one_poll(team0, team1);
    assert_eq!([0u8, 1].map(|team| bots.tuning_of(Side::of_byte(team)).threat.gang_rule().is_some()), [true, false]);
}

/// Edge watch through the real poll: a cloud of each team between them from the start, nobody sees anybody.
/// Each team watches only the other team's cloud, looking at the edge on the cloud's floor (a note per bot).
#[test]
fn each_team_watches_only_the_other_teams_clouds_near_edge() {
    use crate::v026g::bots::smoke::tally::{self, Event};
    let before = tally::counts();
    let mut bots = facing_bots(Tuning::default(), Tuning::default(), 0x5E0F);
    // Team 1's cloud (thrown by place 2) across the middle; team 0's (place 0) beside it.
    bots.tracker.add_cloud(across_middle(0));
    bots.tracker.add_cloud(crate::v026g::bots::smoke::Cloud {
        by: 0,
        side: Side::FIRST,
        centre: Vec3::new(35.0, 0.0, 42.0),
        ..across_middle(0)
    });
    let mut notes = Vec::new();
    for clock in (1_100..=6_000).step_by(100) {
        let (_, polled) = bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
        notes.extend(polled);
    }
    let after = tally::counts();
    let watched = [0, 1].map(|team| after[team][Event::EdgeWatch as usize] - before[team][Event::EdgeWatch as usize]);
    let edges: Vec<String> = notes.iter().filter(|n| n.text.contains("watches the edge")).map(|n| n.text.clone()).collect();
    assert!(watched[0] > 0 && watched[1] > 0, "{watched:?}");
    assert!(edges.iter().any(|e| e.contains("player 2's smoke") && e.contains(", 0.0, ")), "{edges:?}");
    assert!(edges.iter().any(|e| e.contains("player 0's smoke") && e.contains(", 0.0, ")), "{edges:?}");
}

/// The kit smoke (`kit.smoke`) of a bench team is built with its own tuning: team 1 on carries a `rdg-m` in its profiles,
/// team 0's kits are those without the smoke.
#[test]
fn only_the_kits_of_the_team_whose_tuning_has_kit_smoke_carry_a_smoke() {
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::loadouts::{BotEquipment, BotPocketKit, BotTier, RusherKits, bot_kits_kit, bot_equipment_of};
    let mut team1 = Tuning::default();
    team1.kit.smoke = survarium::v026g::loadouts::KitSmoke::RadioPlace;
    let teams = [0u8, 0, 1, 1];
    let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
    // radio_place by default: team 0's kit smoke off.
    let mut team0 = Tuning::default();
    team0.kit.smoke = survarium::v026g::loadouts::KitSmoke::Off;
    let roster = bench_roster(&Seat::of_teams(&teams), equipment, &tunings(team0, team1));
    let dictionary = Dictionary::shared();
    let mut carried = 0;
    for (place, &team) in teams.iter().enumerate() {
        let profile = &roster.profiles[place];
        let smokes = profile
            .items
            .iter()
            .filter(|item| dictionary.item(item.dict_id).is_some_and(|row| row.name == "rdg-m"))
            .count();
        if team == 0 {
            assert_eq!(smokes, 0, "place {place}");
            let (equipment, role) = bot_equipment_of(profile).expect("a bot");
            let plain = bot_kits_kit(equipment, role, BotPocketKit::default());
            let ids: Vec<Vec<u16>> = plain.iter().map(|kit| kit.items.iter().map(|item| item.dict_id).collect()).collect();
            let held: Vec<Vec<u16>> = profile
                .kits
                .iter()
                .map(|kit| kit.slots.iter().flatten().map(|&(index, _)| profile.items[usize::from(index)].dict_id).collect())
                .collect();
            for (want, have) in ids.iter().zip(&held) {
                let (mut want, mut have) = (want.clone(), have.clone());
                want.sort_unstable();
                have.sort_unstable();
                assert_eq!(want, have, "place {place}: the kits without the smoke");
            }
        } else {
            carried += smokes;
        }
    }
    assert!(carried > 0, "team 1's kits carry a smoke");
}

/// The kit frags (`kit.frags`) of a bench team are built with its own tuning, and the bench's tracker reads them from the profiles.
/// With the owner's kit (`SRP_BOT_KIT=1`) and `support_and_camper` on team 1: its supports carry two frags and its campers one, team
/// 0's kits are the owner's (the support's one, the camper none). With the old kit (the default of a test run) the choice changes
/// nothing: every role carries two, in both teams. Run it with `SRP_BOT_KIT=1` for the first half.
#[test]
fn only_the_team_whose_tuning_has_kit_frags_carries_them() {
    use crate::v026g::bots::live_grenades::Throws;
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, KitFrags, RusherKits, new_kit};
    let mut team0 = Tuning::default();
    team0.kit.frags = KitFrags::Off;
    let mut team1 = Tuning::default();
    team1.kit.frags = KitFrags::SupportAndCamper;
    let teams: Vec<u8> = (0..16).map(|k| u8::from(k >= 8)).collect();
    let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
    let tunings = tunings(team0, team1);
    assert_eq!((tunings.of_side(Side::FIRST).kit.frags, tunings.of_side(Side::SECOND).kit.frags), (KitFrags::Off, KitFrags::SupportAndCamper));
    let roster = bench_roster(&Seat::of_teams(&teams), equipment, &tunings);
    let throws = crate::v026g::bots::tests::bench::bench_throws(&roster, &tunings);
    let roles = survarium::v026g::loadouts::bot_roles(&teams);
    let mut units = [[0u16; 2]; 2]; // [team][support, camper]
    for (place, throws) in throws.iter().enumerate() {
        let Throws::Bot(pockets) = throws else { panic!("place {place}: {throws:?}") };
        let team = usize::from(teams[place]);
        if !new_kit() {
            assert_eq!(pockets.frags(), 1, "place {place}: the old kit gives every role one (an RGD-5 takes two units of a pocket), whatever the choice");
            continue;
        }
        match roles[place] {
            BotRole::Support => units[team][0] += pockets.frags(),
            BotRole::Camper => units[team][1] += pockets.frags(),
            _ => assert_eq!(pockets.frags(), 0, "place {place}: only the support and the camper carry"),
        }
    }
    if new_kit() {
        let count = |role| roles[..8].iter().filter(|&&r| r == role).count() as u16;
        let (supports, campers) = (count(BotRole::Support), count(BotRole::Camper));
        assert_eq!(units[0], [supports, 0], "team 0 is the owner's kit");
        // The support's "two" is one: a pocket of two holds one RGD-5 (`KitFrags::units`).
        assert_eq!(units[1], [supports, campers], "team 1 carries the choice");
    }
}

/// A bot's lives are counted when they begin (`FragLives::spawn`): lives with pockets read, those carrying a frag, the units; a
/// bot whose pockets nobody read counts nothing.
#[test]
fn the_frags_a_life_begins_with_are_counted_and_an_unread_kit_is_not() {
    use crate::v026g::bots::live_grenades::FragLives;
    let mut lives = FragLives::default();
    lives.spawn(Some(2));
    lives.spawn(Some(0));
    lives.spawn(None);
    lives.spawn(Some(1));
    assert_eq!((lives.lives, lives.carrying, lives.carried), (3, 2, 3));
}

/// The team jobs on held spots (K2, `commander/threat_jobs.rs`) open by their own team's `threat.job_kills`: one enemy's two
/// kills from one spot are a hold to team 1 (2, the default) and not to team 0 (3).
#[test]
fn the_team_jobs_open_by_their_teams_job_kills() {
    let mut team0 = Tuning::default();
    team0.threat.job_kills = 3;
    let (mut bots, now) = after_one_poll(team0, Tuning::default());
    // Each team's two deaths to one enemy on a spot south of it, out of its bots' sight of it (42 m and more off) and its
    // lanes (the bots stand 40 degrees and more off them).
    let spot = Vec3::new(40.0, 0.0, 0.0);
    for (team, shooter) in [(0usize, 2), (1, 0)] {
        let rules = crate::v026g::bots::threat::SpotRules::of(&bots.tuning_of(Side::of_byte(team as u8)).threat);
        for (i, victim) in [Vec3::new(40.0, 0.0, 20.0), Vec3::new(43.0, 0.0, 20.0)].into_iter().enumerate() {
            bots.sides.of_mut(Side::of_byte(team as u8)).features.threat.spots.died(victim, shooter, spot, now, now + i as u32, rules);
        }
    }
    for clock in (now + 100..=now + 1_500).step_by(100) {
        bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
    }
    assert!(bots.sides.of(Side::FIRST).features.threat.jobs.is_empty(), "team 0: two kills are no hold by its job_kills 3");
    assert_eq!(bots.sides.of(Side::SECOND).features.threat.jobs.len(), 1, "team 1: a hold by its job_kills 2");
}

/// The worth of a seen enemy (`worth.rs`): a hit is the team's by its own tuning's `worth.credit_ms`. A bot of each team fired at the
/// other 500 ms before the world that shows the pools down; team 1's window is 1 ms, team 0's the default. (The target choice, the
/// push and the flank glance take the `&AimTuning` the think hands the reflex, as the probes above.)
#[test]
fn a_hit_is_a_teams_own_by_its_own_credit_window() {
    let mut other = Tuning::default();
    other.aim.combat.worth.credit_ms = 1;
    let mut bots = Bots::new_with(
        0x7EA6,
        Mode::Teams(TeamMode::Batteries),
        6,
        &[Side::FIRST, Side::SECOND],
        &[true, true],
        &[None, None],
        tunings(Tuning::default(), other),
        Trace::none(0),
    );
    // Each bot fired at the other 500 ms before the bullet hit that the world shows, and its hit marker went ([Gap 9]:
    // its enemy hits rose since the world before).
    bots.bots[0].as_mut().unwrap().reflex.fired_on(1, 9_500);
    bots.bots[1].as_mut().unwrap().reflex.fired_on(0, 9_500);
    bots.hit_markers(&[0, 0]);
    bots.hit_markers(&[1, 1]);
    for place in [0, 1] {
        bots.bullet_hit(place, 10_000);
    }
    // Team 0 (the default window) saw the hit on bot 1; team 1 (1 ms) did not see the one on bot 0.
    assert!(bots.sides.of(Side::FIRST).knowledge.enemies.wounds.hurt(1, 0, 10_000, 0, 400) > 0.0);
    assert_eq!(bots.sides.of(Side::SECOND).knowledge.enemies.wounds.hurt(0, 0, 10_000, 1, 400), 0.0);
    // A bullet that left long after the hit is not the hit's: no credit for a second one.
    let one = bots.sides.of(Side::FIRST).knowledge.enemies.wounds.hurt(1, 0, 10_500, 0, 400);
    bots.bots[0].as_mut().unwrap().reflex.fired_on(1, 12_000);
    bots.bullet_hit(1, 10_500);
    assert_eq!(bots.sides.of(Side::FIRST).knowledge.enemies.wounds.hurt(1, 0, 10_500, 0, 400), one);
    // [Gap 9] A hit its marker did not show (a zone's, a fall's, a mate's): fired at him just before, still no credit.
    bots.hit_markers(&[1, 1]);
    let before = bots.sides.of(Side::FIRST).knowledge.enemies.wounds.hurt(1, 0, 14_000, 0, 400);
    bots.bots[0].as_mut().unwrap().reflex.fired_on(1, 13_900);
    bots.bullet_hit(1, 14_000);
    assert_eq!(bots.sides.of(Side::FIRST).knowledge.enemies.wounds.hurt(1, 0, 14_000, 0, 400), before);
}

/// [Gap 14] A bot's fight decisions go by its last hit only when the worlds show it was an enemy's (its received damage
/// grew in that world's interval): a zone's or a fall's hit leaves the last enemy hit as it was.
#[test]
fn a_bots_fight_hit_is_an_enemys_by_its_received_damage() {
    use crate::v026g::bots::motor::Hurt;
    let mut bots = Bots::new_with(
        0x14A,
        Mode::Teams(TeamMode::Batteries),
        6,
        &[Side::FIRST, Side::SECOND],
        &[true, true],
        &[None, None],
        tunings(Tuning::default(), Tuning::default()),
        Trace::none(0),
    );
    let world = |bots: &mut Bots, time: u32, last_hit: u32, received: [f32; 2]| {
        bots.received_damage(Some(received.to_vec()));
        for place in [0, 1] {
            bots.hurt(place, Hurt::of([None, None], LimbMax::NATIVE, last_hit, time));
            bots.hit_kind(place, time);
        }
    };
    let fight_hit = |bots: &Bots, place: usize| bots.bots[place].as_ref().unwrap().hits.fight_hit_ms;
    world(&mut bots, 2_000, 0, [0.0, 0.0]);
    // A bullet at 3.1 s: the received damage grew.
    world(&mut bots, 4_000, 3_100, [20.0, 20.0]);
    assert_eq!((fight_hit(&bots, 0), fight_hit(&bots, 1)), (Some(3_100), Some(3_100)));
    // A zone's hit at 5.5 s: no growth. Both bots keep the enemy's hit.
    world(&mut bots, 6_000, 5_500, [20.0, 20.0]);
    assert_eq!((fight_hit(&bots, 0), fight_hit(&bots, 1)), (Some(3_100), Some(3_100)));
    // A world with no statistics: that world's last hit is taken as any hit, and the world counted.
    bots.received_damage(None);
    bots.hurt(0, Hurt::of([None, None], LimbMax::NATIVE, 7_000, 8_000));
    bots.hit_kind(0, 8_000);
    assert_eq!(fight_hit(&bots, 0), Some(7_000));
    assert_eq!(bots.hit_kinds(), (2, 2, 1));
}

/// [A334] The server's poll and the bench's timed copy of it start a poll with the same budgets (`Bots::poll_budgets`): the
/// pulled legs' walk budget is set to `PULL_WALK_TICKS_A_POLL` by both, so the bench measures the server's bound.
#[test]
fn the_server_poll_and_the_bench_poll_set_the_same_walk_budget() {
    use crate::v026g::bots::path::PULL_WALK_TICKS_A_POLL;
    use mapdata::grid::controlled::{pull_walk_budget_left, set_pull_walk_budget};
    let clock = Clock { clock: 1_100, time_left_s: 600.0, total_s: 900.0, match_runs: true };
    let mut bots = facing_bots(Tuning::default(), Tuning::default(), 0xB0D6);
    set_pull_walk_budget(0);
    bots.poll(clock.clone());
    let by_server = pull_walk_budget_left();
    let mut bots = facing_bots(Tuning::default(), Tuning::default(), 0xB0D6);
    set_pull_walk_budget(0);
    let mut times = crate::v026g::bots::tests::bench::Times::default();
    crate::v026g::bots::tests::bench::timed_poll(&mut bots, clock, &mut times);
    let by_bench = pull_walk_budget_left();
    // The soak field's grid walks no pulled leg, so the budget is the one the poll set.
    assert_eq!(by_server, PULL_WALK_TICKS_A_POLL);
    assert_eq!(by_bench, by_server);
}

/// A side whose dead come back no more plays it safe against one whose dead do, and as ever once neither side's do.
#[test]
fn a_side_out_of_respawns_is_cautious_only_while_the_enemys_dead_come_back() {
    let aggression = |can_respawn: [bool; 2]| {
        let (mut bots, now) = after_one_poll(Tuning::default(), Tuning::default());
        let clock = Clock { clock: now + 10_000, time_left_s: 590.0, total_s: 900.0, match_runs: true };
        let world = bots.tactics.as_ref().map(|t| t.world.clone());
        let mut view = bots.tracker.view(&clock, &bots.sides.match_wide().kin, world.as_deref());
        view.standing.set_can_respawn(can_respawn);
        [Side::FIRST, Side::SECOND].map(|side| {
            bots.commander(bots.sides.slot_of(side), &view, &mut Vec::new());
            bots.sides.of(side).mods.aggression
        })
    };
    let even = aggression([true, true]);
    assert!(even.iter().all(|&aggression| aggression > 0.2), "{even:?}");
    assert_eq!(aggression([false, true]), [0.2, even[1]]);
    assert_eq!(aggression([true, false]), [even[0], 0.2]);
    assert_eq!(aggression([false, false]), even);
}
