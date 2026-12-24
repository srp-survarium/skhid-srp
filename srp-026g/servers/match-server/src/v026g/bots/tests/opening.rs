//! A111 `roam.fresh_claims` at the start countdown: the commander picks the opening plays while `Clock::playing` is false, each
//! Roam draw seeing the picks before it, the bots stay at rest, the claims go with the runs. Without a countdown (a respawn, a
//! joiner) the same rule runs at the commander's pass in play.

use super::*;

use crate::v026g::bots::plays::{PlayKind, Rank, Running, default_tuning};
use crate::v026g::bots::routes::HumanRoute;
use crate::v026g::bots::view::{HuntArtefact, HuntMap, NextRound, RestartShown, RestartStep, RoundClock, RoundShown};

/// Six bots of team 0 (three pairs: the leaders draw routes, the followers follow) and one of team 1 on the field with two routes for side 0.
fn bots_on(seed: u32) -> (Bots, Game, Arc<World>) {
    bots_in(survarium::v026g::maps::RuleMode::TeamDeathmatch, seed)
}

/// [`bots_on`] in a match of `mode`.
fn bots_in(mode: survarium::v026g::maps::RuleMode, seed: u32) -> (Bots, Game, Arc<World>) {
    let world = soak_world();
    let mut tuning = Tuning::all_off();
    // The field's exits make the hold plays the best picks: Roam is put first so the picks are route draws.
    let roam = tuning.plays.entry(PlayKind::Roam).or_insert_with(|| default_tuning(PlayKind::Roam));
    roam.rank = Rank::Alarm;
    let teams = [0u8, 0, 0, 0, 0, 0, 1];
    let mut bots = Bots::new(0xA111 + seed, mode, 0, &Side::of_bytes(&teams), &[true; 7], &[None; 7], Arc::new(tuning), Trace::none(0));
    bots.map_ready(world.clone());
    let route = |reward: f32, points: &[(f32, f32)]| HumanRoute {
        team: 0,
        lives: 20,
        reward,
        fight: reward,
        points: points.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
        ..Default::default()
    };
    bots.tactics.as_mut().unwrap().set_routes(vec![
        route(3.0, &[(20.0, 30.0), (35.0, 33.0), (50.0, 33.0)]),
        route(1.0, &[(20.0, 8.0), (30.0, 5.0), (52.0, 5.0)]),
    ]);
    let mut game = Game::new(world.clone(), &teams, u64::from(seed), None, None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    for place in 0..teams.len() {
        bots.entered(place, true, 0);
    }
    (bots, game, world)
}

/// One poll at `clock`; the worlds are fed every second.
fn poll(bots: &mut Bots, game: &mut Game, clock: u32, playing: bool) -> Vec<String> {
    poll_shown(bots, game, clock, playing, |_| None).1
}

/// [`poll`] whose worlds show Artifact Hunt as `shown` has it at their time; the inputs made too.
fn poll_shown(bots: &mut Bots, game: &mut Game, clock: u32, playing: bool, shown: impl Fn(u32) -> Option<RoundShown<HuntArtefact>>) -> (Vec<Made>, Vec<String>) {
    while game.tick + TICK_MS <= clock {
        game.step();
    }
    if clock.is_multiple_of(1_000)
        && clock > 0
        && let Some((_, fixes, health, mut facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300)
    {
        for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
            bots.fixed(place, fix, Some(health));
        }
        facts.hunt = shown(facts.time);
        bots.facts(facts);
    }
    let (made, notes) = bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: playing });
    (made, notes.into_iter().map(|n| n.text).collect())
}

/// The side-0 routes the team-0 bots run along, by bot (a follower runs none).
fn routes_run(bots: &Bots) -> Vec<Option<usize>> {
    (0..6)
        .map(|p| bots.bots[p].as_ref().and_then(|b| b.playing.running.as_ref()).and_then(Running::route_claim).map(|(route, _)| route))
        .collect()
}

fn claimed(bots: &Bots, now: u32) -> usize {
    (0..2)
        .map(|route| bots.sides.of(Scope::FIRST).knowledge.route_claims_of_others(usize::MAX, 0, route, now, 600_000).count())
        .sum()
}

#[test]
fn the_commander_picks_the_opening_plays_in_the_countdown_and_the_bots_rest() {
    let (mut bots, mut game, _) = bots_on(1);
    let mut notes = Vec::new();
    for clock in (0..=3_000).step_by(25) {
        notes.extend(poll(&mut bots, &mut game, clock, false));
    }
    let drawn = notes.iter().filter(|n| n.contains("(opening pass in the countdown)")).count();
    assert!(drawn >= 3, "the log says which path drew the routes: {notes:?}");
    let runs = routes_run(&bots);
    let leaders = runs.iter().flatten().count();
    assert!(leaders >= 3, "the three leaders run routes: {runs:?}");
    assert_eq!(claimed(&bots, 3_000), leaders, "each pick is claimed");
    for place in 0..6 {
        let intent = &bots.bots[place].as_ref().unwrap().playing.intent;
        assert_eq!(format!("{intent:?}"), format!("{:?}", crate::v026g::bots::plays::Intent::stay()), "bot {place} rests before go");
    }
}

#[test]
fn the_opening_picks_spread_over_the_routes_each_seeing_the_picks_before_it() {
    let all_one = (0..40)
        .filter(|&seed| {
            let (mut bots, mut game, _) = bots_on(seed);
            for clock in (0..=3_000).step_by(25) {
                poll(&mut bots, &mut game, clock, false);
            }
            poll(&mut bots, &mut game, 3_025, true);
            let runs = routes_run(&bots);
            let routes: Vec<usize> = runs.into_iter().flatten().collect();
            routes.len() >= 3 && routes.iter().all(|r| *r == routes[0])
        })
        .count();
    assert!(all_one < 12, "all leaders on one route in {all_one} of 40 openings");
}

#[test]
fn the_claims_go_with_the_runs() {
    let (mut bots, mut game, _) = bots_on(3);
    for clock in (0..=3_000).step_by(25) {
        poll(&mut bots, &mut game, clock, false);
    }
    let leaders = routes_run(&bots).iter().flatten().count();
    assert_eq!(claimed(&bots, 3_000), leaders);
    // Play begins; a run ended by the bot (a new play, an arrival, a replan all end the run the same way).
    poll(&mut bots, &mut game, 3_025, true);
    let mut notes = Vec::new();
    let ender = routes_run(&bots).iter().position(Option::is_some).unwrap();
    bots.bots[ender].as_mut().unwrap().end_play(3_050, "test", &mut notes);
    poll(&mut bots, &mut game, 3_050, true);
    let held: Vec<bool> = (0..6)
        .map(|p| bots.sides.of(Scope::FIRST).knowledge.route_claims_of_others(usize::MAX - 1, 0, 0, 3_050, 600_000).any(|c| c.who == p)
            || bots.sides.of(Scope::FIRST).knowledge.route_claims_of_others(usize::MAX - 1, 0, 1, 3_050, 600_000).any(|c| c.who == p))
        .collect();
    assert!(!held[ender], "the bot that ended its run holds no route: {held:?}");
}

#[test]
fn without_a_countdown_the_same_rule_runs_at_the_commanders_pass_in_play() {
    let (mut bots, mut game, _) = bots_on(2);
    let mut notes = Vec::new();
    for clock in (25..=1_500).step_by(25) {
        notes.extend(poll(&mut bots, &mut game, clock, true));
    }
    let leaders = routes_run(&bots).iter().flatten().count();
    assert!(leaders >= 3, "{leaders}");
    assert_eq!(claimed(&bots, 1_500), leaders);
    assert!(notes.iter().any(|n| n.contains("(fresh claim in play)")), "{notes:?}");
}

/// Artifact Hunt over one restart, by match time: a round, its end told at 6 s, the fade at 9 s, the countdown from 10 s to 15 s, a round.
fn over_a_restart(time: u32) -> Option<RoundShown<HuntArtefact>> {
    let restart = |step, until| RoundShown::Restart(RestartShown { step, until });
    Some(match time {
        0..6_000 | 15_000.. => RoundShown::Play { clock: RoundClock::Regular { next_wave: 20_000, every_ms: 20_000 }, of: HuntArtefact::Awaited },
        6_000..9_000 => restart(RestartStep::Decided, 9_000),
        9_000..10_000 => restart(RestartStep::Fade, 10_000),
        10_000..15_000 => restart(RestartStep::Countdown { next: NextRound::Regular }, 15_000),
    })
}

/// A round restarts: the bots play on for its first seconds and rest from the fade to the end the countdown told, though the match's clock
/// runs on. The sides forget the round before when a world shows everyone at a spawn point, where the game spawned every body in the fade,
/// and each opens the next round once, in the countdown.
#[test]
fn a_new_round_is_opened_once_in_its_countdown_while_the_bots_rest() {
    let (mut bots, mut game, _) = bots_in(survarium::v026g::maps::RuleMode::ArtefactHunt, 4);
    // The artefact appears where each of the two routes ends, so both are walked.
    let places = [Vec3::new(50.0, 0.0, 33.0), Vec3::new(52.0, 0.0, 5.0)];
    bots.tracker.set_hunt(HuntMap::with_places(&places, [Vec3::new(16.0, 0.0, 30.0), Vec3::new(64.0, 0.0, 30.0)]));
    for clock in (0..=3_000).step_by(25) {
        poll_shown(&mut bots, &mut game, clock, false, over_a_restart);
    }
    let passes = |bots: &Bots| [Side::FIRST, Side::SECOND].map(|side| bots.sides.of(Scope::whole(side)).clock.last);
    let (mut held, mut moved) = (Vec::new(), [false; 2]);
    let (mut taken_at, mut drawn_at) = (Vec::new(), Vec::new());
    for clock in (3_025..=17_000).step_by(25) {
        if clock == 10_000 {
            let knowledge = &mut bots.sides.of_mut(Scope::FIRST).knowledge;
            knowledge.combat.danger.push(crate::v026g::bots::know::DangerSpot { at: Vec3::ZERO, time: clock, victim: 0 });
            knowledge.trapping.traps.promise(0, Vec3::new(20.0, 0.0, 30.0), clock);
        }
        if clock == 9_750 {
            // The restart's respawn.
            (0..7).for_each(|place| game.spawn(place));
        }
        let before = passes(&bots);
        let (made, notes) = poll_shown(&mut bots, &mut game, clock, true, over_a_restart);
        // An input is made for a step ahead of the poll: the hold is asked for that step.
        for made in made.iter().filter(|made| made.input.actions & !(1 << 31) != 0) {
            assert!(!(9_000..15_000).contains(&made.time), "at {clock} bot {} presses for {}, in the hold", made.place, made.time);
            moved[usize::from(made.time >= 15_000)] = true;
        }
        if (9_000..15_000).contains(&clock) {
            held.extend((0..2).filter(|&team| passes(&bots)[team] != before[team]).map(|team| (clock, team)));
        }
        let times = |what: &'static str| notes.iter().filter(move |note| note.contains(what)).map(move |_| clock);
        taken_at.extend(times("takes ").filter(|at| (9_000..15_000).contains(at)));
        drawn_at.extend(times("(opening pass in the countdown)"));
    }
    assert_eq!(moved, [true; 2], "the bots play in the restart's first seconds and once the countdown is over");
    // The first world of the countdown is the one of 10.7 s, which comes at 11 s.
    assert_eq!(held, [(11_000, 0), (11_000, 1)], "one pass a side, from the spawn points");
    assert_eq!(taken_at, [11_000; 7], "every bot is given its play anew there");
    assert!(!drawn_at.is_empty() && drawn_at.iter().all(|&at| at == 11_000), "the leaders draw their routes there: {drawn_at:?}");
    let knowledge = &bots.sides.of(Scope::FIRST).knowledge;
    assert!(knowledge.combat.danger.iter().all(|spot| spot.time > 11_000), "the last round's danger is gone");
    assert_eq!(knowledge.trapping.traps.all().len(), 1, "the trap stands");
}
