//! The words of a trial, each played on the open floor.

use mission::condition::Condition;
use mission::map::Ground;
use mission::trial::Expect;
use mission::{Metres, Percent, Seconds};
use mission_rule::Stance;

use super::*;

const RINGS: &str = "\n    on use=bridge prompt=\"Ring\" {\n        win\n    }";

/// The bell, hung before the players, in a story of one stage with these rules; `bank` is a small area round it.
fn yard(rules: &str, humans: u8) -> Mission {
    let mut mission = Bell { stages: &[("yard", rules)], humans: Some((humans, humans)), ..Bell::default() }.compiled();
    mission.map.points.get_mut(&bell()).expect("the bell").position.y = 0.9;
    if let Some(bank) = mission.map.areas.get_mut(&name("bank")) {
        bank.ground = Ground::Circle { at: bell(), r: Metres(3.0) };
    }
    mission
}

fn rings() -> Hint {
    Hint::Use(Whereabouts::At(Spot::Point(bell())))
}

fn run(mission: Mission, trial: &Trial) -> Outcome {
    play(missions_map(), mission, trial, open_floor())
}

fn run_of(mission: Mission, humans: i64, hints: Vec<Hint>) -> Outcome {
    let trial = trial_of(&mission, humans, hints);
    run(mission, &trial)
}

#[test]
fn a_player_who_is_to_be_idle_does_nothing_for_so_long() {
    let outcome = run_of(yard(RINGS, 1), 1, vec![Hint::Idle(Seconds(8.0)), rings()]);
    assert!(outcome.verdict == Some(Verdict::Won) && outcome.after_s >= 10.0, "{outcome:?}");
}

#[test]
fn a_player_defends_an_area_until_no_foe_has_lived_for_a_while() {
    let rules = format!("{RINGS}\n    on enter=bank {{\n        say radio \"In.\"\n    }}");
    let outcome = run_of(yard(&rules, 1), 1, vec![Hint::Defend(name("bank")), rings()]);
    assert!(outcome.verdict == Some(Verdict::Won) && outcome.after_s >= 20.0, "{outcome:?}");
}

/// The baker stands at the bell, and the story is won by whoever comes near.
#[test]
fn a_player_keeps_near_a_friend() {
    let keeps = Hint::KeepNear { character: name("baker"), within: Metres(2.0) };
    let outcome = run_of(yard("\n    on enter=bank {\n        win\n    }", 1), 1, vec![keeps]);
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
}

#[test]
fn a_character_is_hurt_as_the_trial_says() {
    let mission = yard("\n    on when=\"health(baker) < 50\" {\n        win\n    }", 1);
    let mut trial = trial_of(&mission, 1, Vec::new());
    trial.acts = vec![Act::Hurt { character: name("baker"), to: Percent(25.0) }];
    let outcome = run(mission, &trial);
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
}

#[test]
fn the_players_are_killed_as_the_trial_says_and_go_on_when_they_are_back() {
    let mission = yard(RINGS, 1);
    let mut trial = trial_of(&mission, 1, vec![Hint::Idle(Seconds(5.0)), rings()]);
    trial.acts = vec![Act::KillHumans];
    let outcome = run(mission, &trial);
    assert!(outcome.verdict == Some(Verdict::Won) && outcome.deaths == 1, "{outcome:?}");
}

#[test]
fn a_player_who_went_away_comes_back_and_plays_on() {
    let mission = yard(RINGS, 2);
    let mut trial = trial_of(&mission, 2, vec![Hint::Idle(Seconds(10.0)), rings()]);
    trial.acts = vec![Act::Disconnect { player: 2, away: Seconds(3.0) }];
    let outcome = run(mission, &trial);
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
}

/// The first player is down before anybody does anything: nobody here shoots.
#[test]
fn a_player_helps_up_a_mate_who_is_down() {
    let mission = yard(RINGS, 2);
    let trial = trial_of(&mission, 2, vec![Hint::Help { player: 1 }, rings()]);
    let mut has_fallen = false;
    let outcome = play_with(missions_map(), mission, &trial, open_floor(), |game| {
        if !has_fallen && game.story().1.is_some() && (0..2).all(|player| game.game.bodies[player].alive) {
            game.downs(0);
            has_fallen = true;
        }
    });
    assert!(outcome.verdict == Some(Verdict::Won) && outcome.deaths == 0, "{outcome:?}");
}

/// The game takes the deadly mark back as the help is done, so a deadly hit that reaches him while he gets up is a new
/// one: it fells him once, and he is helped again.
#[test]
fn a_player_who_is_hit_as_he_gets_up_falls_once_and_is_helped_again() {
    let mission = yard(RINGS, 2);
    let trial = trial_of(&mission, 2, vec![Hint::Help { player: 1 }, rings()]);
    let (mut hits, mut falls, mut lay) = (0, 0, false);
    let outcome = play_with(missions_map(), mission, &trial, open_floor(), |game| {
        if game.story().1.is_none() || !(0..2).all(|player| game.game.bodies[player].alive) {
            return;
        }
        let stance = game.stance(0);
        let lies = matches!(stance, Stance::Down { .. });
        falls += u32::from(lies && !lay);
        lay = lies;
        let is_to_be_hit = match hits {
            0 => stance == Stance::Stands,
            1 => matches!(stance, Stance::Rising { .. }),
            _ => false,
        };
        if is_to_be_hit {
            game.downs(0);
            hits += 1;
        }
    });
    assert!(outcome.verdict == Some(Verdict::Won) && outcome.deaths == 0, "{outcome:?}");
    assert_eq!((hits, falls), (2, 2));
}

/// The baker is a foe here, and the story is won once somebody lies.
#[test]
fn a_player_lets_a_foe_shoot_him_down() {
    let mission = with_a_foe(yard("\n    on when=\"humans-down() > 0\" {\n        win\n    }", 2));
    let trial = trial_of(&mission, 2, vec![Hint::Fall { player: 1 }]);
    let mut first_stands = true;
    let outcome = play_with(missions_map(), mission, &trial, open_floor(), |game| {
        if game.story().1.is_some() {
            first_stands = game.stance(0) == Stance::Stands;
        }
    });
    assert!(outcome.verdict == Some(Verdict::Won) && !first_stands, "{outcome:?}");
}

#[test]
fn what_a_trial_expects_is_asked_of_the_run() {
    let mission = yard(RINGS, 1);
    let mut trial = trial_of(&mission, 1, vec![rings()]);
    let normal = Condition::Difficulty(name("normal"));
    trial.expect = vec![Expect {
        result: Some(TestResult::Won),
        within: None,
        deaths: Some(0),
        stage: Some(name("yard")),
        restarts_used: Some(0),
        never: Some(Never::CommandLost),
        holds: Some(normal.clone()),
    }];
    let outcome = run(mission, &trial);
    assert!(is_met(&trial, &outcome), "{outcome:?}");
    trial.expect[0].holds = Some(Condition::Not(Box::new(normal)));
    let outcome = run(yard(RINGS, 1), &trial);
    assert!(!is_met(&trial, &outcome), "{outcome:?}");
}

#[test]
fn what_must_not_happen_is_told_by_what_the_run_showed() {
    let quiet = Outcome {
        verdict: Some(Verdict::Won),
        after_s: 1.0,
        deaths: 0,
        gave_up: None,
        stages: BTreeSet::new(),
        restarts_used: 0,
        holds: Vec::new(),
        standstill: Duration::ZERO,
        never_came: 0,
        commands_lost: 0,
        longest_poll: POLL_BUDGET,
        worst_second: SECOND_BUDGET,
    };
    let tells = |outcome: &Outcome| [Never::ShortageOfBodies, Never::Stuck, Never::CommandLost, Never::OverBudget].map(|never| happened(never, outcome));
    assert_eq!(tells(&quiet), [false; 4]);
    let showed = Outcome { never_came: 1, standstill: STUCK_AFTER, ..quiet };
    assert_eq!(tells(&showed), [true, true, false, false]);
    let showed = Outcome { commands_lost: 1, longest_poll: POLL_BUDGET + Duration::from_millis(1), never_came: 0, standstill: Duration::ZERO, ..showed };
    assert_eq!(tells(&showed), [false, false, true, true]);
}
