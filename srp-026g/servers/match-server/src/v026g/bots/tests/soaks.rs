use super::objective::LoneMode;
use super::side::Relations;
use super::standin_ffa::Goal;
use super::standin_race::RaceRule;
use super::*;
use crate::v026g::bots::{push::Push, tdm_strike::TdmStrike};
use survarium::v026g::lobby::rooms::RoomSize;

/// A short run every build: two minutes of 4 against 4, fights and no
/// input out of the rules.
#[test]
pub(crate) fn a_short_soak_has_fights_and_keeps_the_input_rules() {
    let out = soak(4, 3, 0, 120, 3);
    assert!(
        out.kills[0] + out.kills[1] >= 2,
        "{:?} ({} hits of {} shots)",
        out.kills,
        out.hits,
        out.shots
    );
    assert!(out.least_moved_m > 20.0, "{}", out.least_moved_m);
    // Never through the world (`aimpoint`): before it, 48 of 416 shots
    // went into a wall short of the target or at one of whom nothing
    // showed; the few left are a tick's turn or step.
    // (With the sight refresh on, `sight.rs` runs the same limit: at the default grace, 250 ms, seed 3
    // gives 2 of 500 shots, 16 seeds 43 of 11,189 against 67 of 11,121 without it. At a grace of 150 ms
    // seed 3 gives 16 of 460, over this limit.)
    // The limit is over seeds 1 to 4 together: one encounter at a corner (a burst of seven shots at a target that ducked out of sight, within the
    // sight hold) is 12 of seed 3's 336 shots with the scopes' zoom and the aim's settling on (A182 #29), and the same limit over 16 seeds reads 0.41 %
    // of 10,152 shots with them against 0.57 % of 10,799 without, so a single seed is a chance of one encounter.
    let (mut walled, mut hidden, mut shots) = (out.walled, out.hidden, out.shots);
    for seed in [1, 2, 4] {
        let more = soak(4, 3, 0, 120, seed);
        (walled, hidden, shots) = (walled + more.walled, hidden + more.hidden, shots + more.shots);
    }
    assert!(
        walled + hidden <= shots / 33,
        "{walled} into a wall, {hidden} at a hidden target, of {shots} shots (seeds 1 to 4)"
    );
}

/// The short run with a tiny search budget: nearly every route search goes
/// on over several polls ([`Searching`]), its bot walking the way so far,
/// and the bots still move, fight and keep the input rules.
#[test]
pub(crate) fn a_short_soak_with_its_searches_in_slices_still_plays() {
    let before = super::path::searches();
    let mut tuning = Tuning::default();
    tuning.think.search_floors_per_poll = 300;
    let out = soak_tuned(4, 3, 0, None, 120, 3, tuning);
    let after = super::path::searches();
    assert!(
        after.sliced - before.sliced >= 50,
        "{} of {} searches sliced",
        after.sliced - before.sliced,
        after.searches - before.searches
    );
    assert!(
        out.kills[0] + out.kills[1] >= 2,
        "{:?} ({} hits of {} shots)",
        out.kills,
        out.hits,
        out.shots
    );
    assert!(out.least_moved_m > 20.0, "{}", out.least_moved_m);
    // Its bots are gone, and with them this thread's search arrays.
    assert_eq!(mapdata::search_memory_bytes(), 0);
}

/// Through the start countdown the game holds the players where they
/// stand: the bots rest (their inputs keep the clock going, with no key
/// and no turn) and go only when play begins.
#[test]
pub(crate) fn the_bots_rest_through_the_start_countdown() {
    let world = soak_world();
    let teams: Vec<u8> = (0..4).map(|p| u8::from(p >= 2)).collect();
    let mut bots = Bots::new(
        0x50AC,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &Side::of_bytes(&teams),
        &[true; 4],
        &[None; 4],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    bots.map_ready(world.clone());
    let mut game = Game::new(world, &teams, 1, None, None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    (0..teams.len()).for_each(|place| bots.entered(place, true, 0));
    let start: Vec<Vec3> = game.bodies.iter().map(|body| body.feet).collect();
    let play_from = 15_000;
    let (mut clock, mut next_world) = (0, 1_000);
    let mut going = 0;
    while clock < play_from + 10_000 {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300)
            {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
        }
        let playing = clock >= play_from;
        if clock == play_from {
            for (body, start) in game.bodies.iter().zip(&start) {
                assert!(
                    body.feet.distance_xz(*start) < 0.1,
                    "{:?} from {start:?}",
                    body.feet
                );
            }
        }
        let (made, _) = bots.poll(Clock {
            clock,
            time_left_s: 600.0,
            total_s: 600.0,
            match_runs: playing,
        });
        for made in made {
            let moves =
                made.input.actions & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0;
            if playing {
                going += usize::from(moves);
            } else {
                assert_eq!(made.input.actions, 0, "{made:?}");
                assert!(made.input.rotation.iter().all(|&b| b == 0), "{made:?}");
            }
            let r = made.input.rotation;
            let turn = (
                half_value(u16::from_le_bytes([r[0], r[1]])),
                half_value(u16::from_le_bytes([r[2], r[3]])),
            );
            game.inputs[made.place].push_back((
                made.time,
                made.input.actions,
                turn,
                None,
                Arms::fallback().primary.0,
            ));
        }
    }
    assert!(going > 100, "{going} inputs that move after the start");
}

/// The whole match (minutes of play: `cargo test --release -- --ignored`).
#[test]
#[ignore = "a whole match; run in release"]
pub(crate) fn four_bots_a_side_fight_and_bring_batteries_to_a_win() {
    let out = soak(4, 3, 0, 900, 1);
    eprintln!("{}", out.decisions.line());
    let total = out.kills[0] + out.kills[1];
    assert!(
        total >= 4,
        "they fought: {:?} kills, {} hits of {} shots",
        out.kills,
        out.hits,
        out.shots
    );
    assert!(
        out.delivered[0] + out.delivered[1] >= 1,
        "batteries brought: {:?}",
        out.delivered
    );
    assert!(
        out.least_moved_m > 30.0,
        "every bot moved: {}",
        out.least_moved_m
    );
    assert!(out.winner.is_some(), "a winner in {} s: {out:?}", out.end_s);
}

#[test]
#[ignore = "a whole match; run in release"]
pub(crate) fn a_team_deathmatch_of_bots_is_fought_to_the_last_ticket() {
    // 25 tickets a side: the endgame (no respawns, the hunt) comes.
    let out = soak(4, 0, 25, 900, 2);
    eprintln!("{}", out.decisions.line());
    assert!(
        out.winner.is_some(),
        "a winner in {} s: {:?}",
        out.end_s,
        out.kills
    );
    assert!(out.end_s < 899.0, "ended by the tickets: {} s", out.end_s);
    assert!(
        out.kills[0] > 0 && out.kills[1] > 0,
        "{:?} ({} hits, {} shots)",
        out.kills,
        out.hits,
        out.shots
    );
    assert!(out.least_moved_m > 20.0, "{}", out.least_moved_m);
}

/// No shot through a teammate (`friends`): Team Deathmatch matches of 6 a
/// side with the check off and on, the same seeds. Off, a bot fires
/// through a teammate as it did live (2026-10-20..23: 7,250 team kills to
/// 27,088 kills); on, far fewer team hits, and the enemy still dies about
/// as often.
/// A take waits for the fight while an enemy sees the taker, unless he
/// reloads or a teammate covers ([`Ctx::exposed_to`]): the battery soaks
/// (4 a side to 3, seeds 1-8, the battery cheat off and on) with the wait
/// off (`exposed_m` 0) and on. Prints the batteries taken and brought,
/// the carriers killed within [`TAKEN_KILLED_MS`] of their take, and the
/// wins; batteries are still brought with it on.
///
/// [`Ctx::exposed_to`]: super::plays::Ctx::exposed_to
#[test]
#[ignore = "whole matches; run in release"]
pub(crate) fn a_take_waits_for_the_fight_unless_covered() {
    let mut totals = Vec::new();
    for on in [false, true] {
        let (mut taken, mut killed, mut brought, mut won, mut runs) = (0, 0, 0, 0, 0);
        let mut draws = Vec::new();
        for cheat in [false, true] {
            for seed in 1..=16 {
                let mut tuning = Tuning::default();
                tuning.cheats.batteries = cheat;
                if !on {
                    let mut play = super::plays::default_tuning(PlayKind::Collect);
                    play.numbers.insert(plays::collect::n::EXPOSED_M.name().into(), 0.0);
                    tuning.plays.insert(PlayKind::Collect, play);
                }
                let out = soak_tuned(4, 3, 0, None, 900, seed, tuning);
                taken += out.taken;
                killed += out.taken_killed;
                brought += out.delivered[0] + out.delivered[1];
                won += u32::from(out.delivered.iter().any(|&d| d >= 3));
                if out.winner.is_none() {
                    draws.push((cheat, seed));
                }
                runs += 1;
            }
        }
        eprintln!(
            "take waits {on}: taken {taken}, killed within 3 s of a take {killed}, brought {brought}, won by batteries {won} of {runs}; draws (cheat, seed) {draws:?}"
        );
        totals.push((taken, killed, brought));
    }
    let (_, _, brought_on) = totals[1];
    let (_, _, brought_off) = totals[0];
    assert!(
        brought_on * 10 >= brought_off * 8,
        "batteries still brought: {brought_on} against {brought_off}"
    );
}

#[test]
#[ignore = "whole matches; run in release"]
pub(crate) fn bots_hold_fire_while_a_teammate_is_in_the_line_of_fire() {
    let tuning = bench_tuning();
    let (mut kills, mut team_kills, mut hits, mut team_hits, mut shots) = (0, 0, 0, 0, 0);
    for seed in 1..=6 {
        let out = soak_tuned(6, 0, 60, None, 600, seed, tuning.clone());
        kills += out.kills[0] + out.kills[1];
        team_kills += out.team_kills;
        hits += out.hits;
        team_hits += out.team_hits;
        shots += out.shots;
    }
    eprintln!(
        "friends: kills {kills}, team kills {team_kills}; hits {hits}, team hits {team_hits} of {shots} shots"
    );
    assert!(kills > 0, "matches still produce kills");
    assert!(team_hits * 20 <= shots.max(1), "team hits stay rare: {team_hits} of {shots}");
}

/// The raids (play 24) of whole battery matches, the battery cheat off
/// and on, `SRP_RAID_SEEDS` seeds each (default 8): how many are taken,
/// how long they run, how near their container they come, the uses, the
/// steals, and the matches' deliveries and winners. A measurement: it
/// asserts nothing.
#[test]
#[ignore = "whole matches; run in release"]
pub(crate) fn raids_in_whole_battery_matches() {
    let seeds: u64 = std::env::var("SRP_RAID_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    for cheat in [false, true] {
        let mut tuning = bench_tuning();
        tuning.cheats.batteries = cheat;
        let mut runs: Vec<RaidRun> = Vec::new();
        let (mut stolen, mut delivered, mut wins, mut decided) = (0, 0, [0u32; 2], 0);
        for seed in 1..=seeds {
            let out = soak_tuned(4, 3, 0, None, 900, seed, tuning.clone());
            stolen += out.stolen;
            delivered += out.delivered[0] + out.delivered[1];
            if let Some(winner) = out.winner {
                wins[team_of(winner)] += 1;
                decided += u32::from(out.end_s < 899.0);
            }
            eprintln!(
                "  cheat {cheat} seed {seed}: winner {:?} at {:.0} s, delivered {:?}, stolen {}, raids {}, raid steals {}; kills {:?}; {}",
                out.winner,
                out.end_s,
                out.delivered,
                out.stolen,
                out.raids.len(),
                out.raids.iter().filter(|r| r.stole).count(),
                out.kills,
                out.carry.line(out.taken)
            );
            runs.extend(out.raids);
        }
        eprintln!(
            "cheat {cheat}: {}; all steals {stolen}, delivered {delivered}, wins {wins:?} ({decided} by the points)",
            raid_line(&runs)
        );
    }
}

/// Timed batteries: they come by the stations over time; bots wait there
/// and bring them home.
#[test]
#[ignore = "a whole match; run in release"]
pub(crate) fn timed_batteries_are_waited_for_at_the_stations_and_brought_home() {
    let out = soak_mode(4, 4, 0, Some(20), 900, 4);
    eprintln!("{}", out.decisions.line());
    assert!(
        out.delivered[0] + out.delivered[1] >= 2,
        "{:?}",
        out.delivered
    );
    assert!(
        out.notes.iter().any(|n| n.text.contains("takes Station")),
        "no station waits"
    );
    assert!(out.winner.is_some());
}

/// With the battery cheat off: the bots look for the batteries at the
/// spawners, find them and bring them home.
#[test]
pub(crate) fn a_short_soak_without_the_battery_cheat_finds_and_brings_batteries() {
    let mut tuning = Tuning::default();
    tuning.cheats.batteries = false;
    let out = soak_tuned(4, 3, 0, None, 150, 3, tuning);
    assert!(
        out.notes
            .iter()
            .any(|n| n.text.contains("takes Collect Spawner")),
        "no spawner looked at"
    );
    assert!(
        out.notes
            .iter()
            .any(|n| n.text.contains("takes Collect Battery")),
        "no battery fetched"
    );
    assert!(
        out.delivered[0] + out.delivered[1] >= 1,
        "batteries brought: {:?}",
        out.delivered
    );
}

/// [`four_bots_a_side_fight_and_bring_batteries_to_a_win`] and
/// [`timed_batteries_are_waited_for_at_the_stations_and_brought_home`]
/// with the battery cheat on (off by default).
#[test]
#[ignore = "whole matches; run in release"]
pub(crate) fn with_the_battery_cheat_whole_matches_are_won_by_batteries() {
    let mut tuning = Tuning::default();
    tuning.cheats.batteries = true;
    // Seed 2: a match of these may end level (1 of 32 with the rule of
    // `a_take_waits_for_the_fight_unless_covered` and without it); seed 1
    // did with it, 1-1 after 900 s.
    let out = soak_tuned(4, 3, 0, None, 900, 2, tuning.clone());
    eprintln!("{}", out.decisions.line());
    assert!(
        out.delivered[0] + out.delivered[1] >= 1,
        "batteries brought: {:?}",
        out.delivered
    );
    assert!(out.winner.is_some(), "a winner in {} s: {out:?}", out.end_s);
    let out = soak_tuned(4, 4, 0, Some(20), 900, 4, tuning);
    eprintln!("{}", out.decisions.line());
    assert!(
        out.delivered[0] + out.delivered[1] >= 2,
        "{:?}",
        out.delivered
    );
    assert!(out.winner.is_some());
}

/// The near margin of the line of fire (`friends::FriendlyFireTuning::
/// near_m`) off and on, `SRP_NEAR_SEEDS` seeds (default 8): whole TDM
/// (6 against 6) and battery (4 against 4) matches, kills and team hits
/// per seed. A measurement: it asserts nothing (friends.rs has the numbers).
#[test]
#[ignore = "whole matches; run in release"]
pub(crate) fn friends_near_margin_off_and_on() {
    let seeds: u64 = std::env::var("SRP_NEAR_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    for seed in 1..=seeds {
        for near in [0.0, bench_tuning().aim.friends.near_m] {
            let mut tuning = bench_tuning();
            tuning.aim.friends.near_m = near;
            let tdm = soak_tuned(6, 0, 60, None, 600, seed, tuning.clone());
            let batteries = soak_tuned(4, 3, 0, None, 600, seed, tuning);
            for (mode, out) in [("tdm", tdm), ("batteries", batteries)] {
                eprintln!(
                    "{mode} seed {seed} near_m {near}: kills {}, team kills {}; hits {}, team hits {} of {} shots; winner {:?}",
                    out.kills[0] + out.kills[1],
                    out.team_kills,
                    out.hits,
                    out.team_hits,
                    out.shots,
                    out.winner
                );
            }
        }
    }
}

/// The bots' tunings of a soak of lone players: the bench's, one crew.
fn lone_tunings() -> super::tuning::CrewTunings {
    super::tuning::CrewTunings::new(Arc::new(bench_tuning()))
}

/// What no match of lone players may show, whatever it plays: a bot that knows it lives without a play past its commander's period, a
/// life stranded, a hit on a mate, more than two commander passes or two searches under way in a poll.
fn lone_zeros(what: &str, out: &Outcome, game: &Game) {
    let cell = LoneCell { map: what.into(), seed: 0, arms: "one", twist: None, played_s: out.end_s as u32, seats: &seats_of(game), roles: Vec::new(), side_state_bytes: None, holds: None, holder: None };
    let line = out.lone.as_ref().expect("a lone match's counts").json(game, &cell);
    eprintln!("lone soak {what}: {line}");
    for crew in line["by_crew"].as_array().expect("the crews") {
        assert_eq!((crew["no_play_runs"].as_u64(), crew["stranded"].as_u64()), (Some(0), Some(0)), "{what}: {line}");
    }
    assert_eq!((game.team_hits, game.team_kills), (0, 0), "{what}: a lone player has no mate to hit");
    // Counted, and no more: some poll ran a pass.
    assert!(line["commander_passes_max"].as_u64().is_some_and(|passes| (1..=2).contains(&passes)), "{what}: {line}");
    assert!(line["searches_under_way_max"].as_u64().is_some_and(|searches| searches <= 2), "{what}: {line}");
}

/// The match ended by its race: one player has exactly the kills that win, and nobody else has them.
fn won_by_kills(what: &str, out: &Outcome, game: &Game) {
    let Some(Side::Lone(winner)) = out.winner else {
        panic!("{what}: no winner in {} s, kills {:?}", out.end_s, game.stats);
    };
    assert_eq!(game.stats[winner].0, standin_ffa::KILLS_TO_WIN, "{what}: {:?}", game.stats);
    let others = game.stats.iter().enumerate().filter(|(place, _)| *place != winner);
    assert!(others.map(|(_, stats)| stats.0).all(|kills| kills < standin_ffa::KILLS_TO_WIN), "{what}: {:?}", game.stats);
}

/// Rooms of 8 and of 10 lone players play to the kills that win. One of them wins with exactly those kills, every death is one other
/// player's kill, and no side is told anything: no callout but its own, no cheat, nothing of what only a team has.
#[test]
pub(crate) fn lone_players_race_to_the_kills_that_win() {
    for (places, seed) in [(8, 1), (10, 2)] {
        let (out, mut bots, game) = lone_soak(LonePlay::Mode(LoneMode::FreeForAll), RoomSize::InAll(places), 900, seed, lone_tunings());
        won_by_kills("free for all", &out, &game);
        assert_eq!(out.kills, [game.stats.iter().map(|stats| stats.0).sum(), 0], "one crew has them all");
        lone_zeros("free for all", &out, &game);
        for state in bots.sides.iter_mut() {
            let Side::Lone(place) = state.side() else { panic!("{} in a match of lone players", state.side()) };
            assert!(state.cheats.is_none(), "{}", state.side());
            assert_eq!(state.knowledge.heard_by(place, game.tick), [], "{}: another player's callout", state.side());
            assert_eq!(state.knowledge.stolen.thefts_match, 0, "{}", state.side());
            // What only the stages that need mates or a base write (`Runs::With`) is as it began.
            let (orders, fights) = (&state.knowledge.orders, &state.knowledge.fights);
            assert!(orders.breaches.is_empty() && fights.fighting.is_empty() && fights.answers.is_empty(), "{}", state.side());
            assert!(state.features.threat.jobs.is_empty(), "{}", state.side());
            assert_eq!(state.knowledge.running, super::super::know::PlaysRunning::default(), "{}", state.side());
            assert_eq!((&orders.push, &orders.tdm_strike), (&super::super::push::Push::Idle, &super::super::tdm_strike::TdmStrike::Idle), "{}", state.side());
        }
    }
}

/// Three parties fight each other for four minutes, five men, four, and one alone. Each works with its own mates and has nothing of a
/// team's: no push and no strike, no cheat, nobody's battery.
#[test]
pub(crate) fn parties_fight_each_other_beside_their_mates() {
    let (_, bots, game) = party_soak(&[0, 1, 1, 1, 1, 1, 4, 4, 4, 4], Relations::default(), 240, 5);
    for party in [1, 4].map(Side::party) {
        let kills: u32 = game.bodies.iter().zip(&game.stats).filter(|(body, _)| body.side == party).map(|(_, stats)| stats.0).sum();
        assert!(kills > 0, "{party}: {:?}", game.stats);
        let paired = bots.bots.iter().flatten().filter(|bot| bot.side == party && bot.playing.partner.is_some()).count();
        assert!(paired > 1, "{party}: {paired} with a partner");
    }
    assert_eq!(bots.sides.iter().map(|state| state.side()).collect::<Vec<_>>(), [0, 1, 4].map(Side::party));
    for state in bots.sides.iter() {
        let (side, orders) = (state.side(), &state.knowledge.orders);
        assert_eq!((&orders.push, &orders.tdm_strike), (&Push::Idle, &TdmStrike::Idle), "{side}");
        assert!(state.cheats.is_none() && state.knowledge.stolen.thefts_match == 0, "{side}");
    }
}

/// A man whom both sides leave alone lives through their fight in its midst, and fires at nobody; as everybody's foe he falls.
#[test]
pub(crate) fn a_man_at_peace_with_both_sides_lives_through_their_fight() {
    let parties = [0, 0, 0, 1, 1, 1, 5];
    let fight = |relations: Relations| {
        let (_, _, game) = party_soak(&parties, relations, 180, 7);
        let falls: u32 = game.stats[..6].iter().map(|stats| stats.1).sum();
        assert!(falls > 3, "the two sides fight: {:?}", game.stats);
        (game.stats[6].0, game.stats[6].1)
    };
    assert_eq!(fight(Relations::at_peace_for_test(&[[0, 5], [1, 5]])), (0, 0));
    assert!(fight(Relations::default()).1 > 0);
}

/// The seats of a game's bodies.
fn seats_of(game: &Game) -> Vec<Seat> {
    game.bodies.iter().map(Body::seat).collect()
}

/// Free for All with the kits of each twist.
#[test]
pub(crate) fn lone_players_play_every_twist_to_the_kills_that_win() {
    let mut twists: Vec<survarium::v026g::twist::Armed> = Vec::new();
    for twist in super::kits::twists::every_twist(1) {
        if twists.iter().all(|other| other.twist() != twist.twist()) {
            twists.push(twist);
        }
    }
    assert_eq!(twists.len(), 4, "{twists:?}");
    for (seed, twist) in (10..).zip(twists) {
        let what = format!("{twist:?}");
        let (out, _, game) = lone_soak(LonePlay::Twist(twist), RoomSize::InAll(8), 1_800, seed, lone_tunings());
        won_by_kills(&what, &out, &game);
        lone_zeros(&what, &out, &game);
    }
}

/// The two arms of one room are two crews by place: each place's kills are in its arm's column.
#[test]
pub(crate) fn two_arms_of_a_room_are_counted_apart() {
    let mut tunings = lone_tunings();
    tunings.split_by_place(super::tuning::FirstHas::Odd);
    let (out, bots, game) = lone_soak(LonePlay::Mode(LoneMode::FreeForAll), RoomSize::InAll(8), 900, 3, tunings);
    won_by_kills("two arms", &out, &game);
    lone_zeros("two arms", &out, &game);
    let kills = |first: usize| -> u32 { game.stats.iter().skip(first).step_by(2).map(|stats| stats.0).sum() };
    assert_eq!(out.kills, [kills(1), kills(0)], "the odd places are the first arm");
    assert!(out.kills.iter().all(|&kills| kills > 0), "{:?}", out.kills);
    assert_eq!(bots.sides.crews().count(), 2);
}

/// Arms Race on the field: the ladder is climbed by kills with the rung's own gun alone, the bots learn their new gun from the next
/// world, and the first to strike with the battery wins.
#[test]
pub(crate) fn lone_players_climb_the_ladder_and_one_wins_by_the_strike() {
    let (out, bots, game) = lone_soak(LonePlay::Mode(LoneMode::ArmsRace), RoomSize::InAll(8), 1_800, 4, lone_tunings());
    let lone = game.lone.as_ref().expect("a lone match");
    let Goal::Race(race) = &lone.goal else { panic!("{:?}", lone.goal) };
    let ladder_kills: Vec<u32> = (0..8).map(|place| u32::from(race.ladder_kills(place))).collect();
    let Some(Side::Lone(winner)) = out.winner else {
        panic!("no winner in {} s, on the ladder {ladder_kills:?}, {:?}", out.end_s, race.climbed);
    };
    assert_eq!(ladder_kills[winner], RaceRule::GOAL);
    for (place, &kills) in ladder_kills.iter().enumerate() {
        assert!(kills <= game.stats[place].0, "place {place}: {kills} on the ladder, {:?}", game.stats[place]);
        assert!(place == winner || kills < RaceRule::GOAL);
        // A gun it has had for two seconds or more its bot knows of.
        let has = race.arms_of(place).primary.0;
        if race.gun_at(place, game.tick) == race.gun_at(place, game.tick - 2_000) {
            let held = bots.bots[place].as_ref().expect("a bot").reflex.held_gun();
            assert_eq!(held.item, has.item, "place {place}, {kills} on the ladder");
        }
    }
    assert!(race.climbed[winner].strikes_landed == 1 && race.battery_rung_at.is_some());
    lone_zeros("arms race", &out, &game);
}

/// Catch the Artifact on the field: the artefact is taken, lost with a life and taken again, and whoever has had it for the goal wins
/// by the rule's own count.
#[test]
pub(crate) fn lone_players_take_the_artefact_and_one_wins_by_holding_it() {
    let (out, _, game) = lone_soak(LonePlay::Mode(LoneMode::CatchTheBattery), RoomSize::InAll(8), 1_800, 5, lone_tunings());
    let lone = game.lone.as_ref().expect("a lone match");
    let Goal::Catch(rule) = &lone.goal else { panic!("{:?}", lone.goal) };
    let held_s: Vec<u32> = (0..8).map(|place| rule.held_ms(place) / 1000).collect();
    let Some(Side::Lone(winner)) = out.winner else {
        panic!("no winner in {} s, held {held_s:?} s, {} takes, kills {:?}", out.end_s, rule.holds.len(), game.stats);
    };
    assert_eq!(held_s[winner], rule.goal_s(), "{held_s:?}");
    assert!(held_s.iter().enumerate().all(|(place, &held)| place == winner || held < rule.goal_s()), "{held_s:?}");
    assert!(rule.holds.iter().any(|hold| hold.died), "a carrier's death drops it: {:?}", rule.holds);
    lone_zeros("the artefact", &out, &game);
}
