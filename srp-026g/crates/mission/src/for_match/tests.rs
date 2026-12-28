use std::collections::BTreeSet;

use super::*;
use crate::Seconds;
use crate::condition::{Condition, Quantity, Reading};
use crate::kept_mission;
use crate::story::{Deed, Pressure, Step, Tally, Timing};
use crate::words::Relation;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// The kept mission. Its people are the players' own side, two of them without a name of their own, and it offers the
/// level `normal`.
fn kept() -> Mission {
    kept_mission()
}

/// So many men are in the group in a match with so many `players`, of a line with this count and so many more for each
/// player. The level has this `factor`, and the group is of a side that `stands` so to the players; allied: their own.
fn men(line: (i64, Option<f64>), factor: f64, players: u8, stands: Relation) -> usize {
    let mut mission = kept();
    let level = name("normal");
    mission.shared.difficulties.get_mut(&level).unwrap().count = factor;
    mission.cast.relations[0].relation = stands;
    let group = mission.cast.groups.get_mut(&name("villagers")).unwrap();
    let is_own = stands == Relation::Allied;
    group.side = name(if is_own { "locals" } else { "millers" });
    group
        .people
        .retain(|people| matches!(people, People::Unnamed { .. }));
    let [
        People::Unnamed {
            count, per_player, ..
        },
    ] = &mut group.people[..]
    else {
        panic!("one line of the kept mission has people without a name");
    };
    (*count, *per_player) = line;
    let mission = mission.for_match(&level, players).unwrap();
    let men = mission.cast.men();
    let villagers = men.iter().filter(|man| man.group.as_str() == "villagers");
    villagers.count()
}

#[test]
fn a_line_has_more_men_for_more_players_and_then_the_levels_factor() {
    for (line, factor, players, count) in [
        ((4, None), 1.0, 3, 4),
        ((4, Some(1.0)), 1.0, 1, 4),
        ((4, Some(1.0)), 1.0, 3, 6),
        ((2, Some(0.5)), 1.0, 2, 3),
        ((2, Some(0.5)), 1.0, 3, 3),
        ((6, None), 1.2, 1, 7),
        ((2, None), 0.8, 1, 2),
        // Rounded both times: 2.5 to 3, and 4.5 to 5.
        ((2, Some(0.5)), 1.5, 2, 5),
        // On paper 103.5.
        ((90, None), 1.15, 1, 104),
        ((1, None), 0.3, 1, 1),
    ] {
        assert_eq!(
            men(line, factor, players, Relation::Hostile),
            count,
            "{line:?} times {factor} for {players}"
        );
    }
}

#[test]
fn the_levels_factor_is_for_those_who_are_hostile_at_the_start() {
    for (stands, count) in [
        (Relation::Hostile, 12),
        (Relation::Neutral, 6),
        (Relation::Allied, 6),
    ] {
        assert_eq!(men((4, Some(1.0)), 2.0, 3, stands), count, "{stands:?}");
    }
}

#[test]
fn a_match_has_a_level_that_the_mission_offers() {
    let hard = name("hard");
    assert_eq!(kept().for_match(&hard, 1), Err(NotOffered(hard)));
    let mission = kept().for_match(&name("normal"), 1).unwrap();
    assert_eq!(*mission.draw(&mut |_, _| 0).level(), name("normal"));
}

/// The kept mission, which has the group `raiders` of two shares of one kind and one of another, and a wave of them in a
/// stage (four, one more for each further player). A wave of one is added to a talk, and one to an encounter.
fn with_waves() -> Mission {
    let mut mission = kept();
    let wave = Step::Deed(Deed::Wave {
        wave: 9,
        group: name("raiders"),
        from: vec![name("bridge")],
        after: None,
        entry_wait: Seconds(20.0),
        wait_at_most: Seconds(30.0),
        timing: Timing::Now,
        order: None,
        count: 1,
        per_player: None,
    });
    let talk = mission.talks.values_mut().next().unwrap();
    talk.leave.steps.push(wave.clone());
    let encounter = mission.encounters.values_mut().next().unwrap();
    encounter.tasks[0].done.push(wave);
    mission.number_waves();
    mission
}

#[test]
fn a_waves_people_are_in_the_cast_of_a_match_by_the_shares_of_its_mix() {
    let men = |players| {
        let mission = with_waves().for_match(&name("normal"), players).unwrap();
        let men = mission.cast.men();
        let raiders = men.iter().filter(|man| man.group.as_str() == "raiders");
        let raiders =
            raiders.map(|man| (man.wave.unwrap(), man.person.profile.as_str().to_owned()));
        raiders.collect::<Vec<_>>()
    };
    let of = |wave, profile: &str, count| vec![(wave, profile.to_owned()); count];
    // Four in shares of 2 to 1 are 2.67 and 1.33: the one man left over goes to the kind that was cut the most.
    assert_eq!(
        men(1),
        [
            of(0, "raider", 3),
            of(0, "scout", 1),
            of(1, "raider", 1),
            of(2, "raider", 1)
        ]
        .concat()
    );
    // Five are 3.33 and 1.67; the stage's wave is numbered before the talk's, and that before the encounter's.
    assert_eq!(
        men(2),
        [
            of(0, "raider", 3),
            of(0, "scout", 2),
            of(1, "raider", 1),
            of(2, "raider", 1)
        ]
        .concat()
    );
}

/// A wave on either side of an "if", and on a side of an "if" within one, has a number of its own, and its men are in the
/// match like anybody's.
#[test]
fn a_wave_behind_an_if_brings_its_men_too() {
    let mut mission = with_waves();
    let talk = mission.talks.values().next().unwrap();
    let wave = talk.leave.steps.last().unwrap().clone();
    let branch = |then, otherwise| Step::If {
        only_if: Condition::All(Vec::new()),
        then,
        otherwise,
    };
    let inner = branch(vec![wave.clone()], Vec::new());
    let stage = mission.stages.values_mut().next().unwrap();
    stage.rules[0]
        .steps
        .push(branch(vec![wave.clone()], vec![wave, inner]));
    mission.number_waves();
    let mission = mission.for_match(&name("normal"), 1).unwrap();
    let men = mission.cast.men();
    let waves: Vec<u16> = men.iter().filter_map(|man| man.wave).collect();
    let numbered: BTreeSet<u16> = waves.iter().copied().collect();
    // Four of the stage's own wave and one of each other: the talk's, the encounter's and the three of the branches.
    assert_eq!((numbered, waves.len()), ((0..6).collect(), 9));
}

#[test]
#[should_panic(expected = "which is no group of the cast")]
fn a_wave_of_nobody_is_not_lost_in_silence() {
    let mut mission = with_waves();
    mission.cast.groups.remove(&name("raiders"));
    let _ = mission.for_match(&name("normal"), 1);
}

/// The raiders are the players' foes: how many a pressure keeps in the fight grows with the players and takes the level's
/// factor, as a count of men does, and how many come at most takes neither.
#[test]
fn a_pressure_keeps_more_men_of_a_harder_level_and_never_brings_more() {
    let mut mission = with_waves();
    let level = name("normal");
    mission.shared.difficulties.get_mut(&level).unwrap().count = 2.0;
    let talk = mission.talks.values_mut().next().unwrap();
    let Some(Step::Deed(Deed::Wave { timing, count, .. })) = talk.leave.steps.last_mut() else {
        panic!("the talk's wave");
    };
    let pressure = Pressure { name: Name::new("callers").expect("a name"), keep: 2, per_player: Some(1.0), holds: Condition::All(Vec::new()), every: None };
    (*timing, *count) = (Timing::Pressure(pressure), 7);
    let mission = mission.for_match(&level, 2).unwrap();
    let mut kept = Vec::new();
    mission.every_step(|step| {
        if let Step::Deed(Deed::Wave { timing: Timing::Pressure(pressure), .. }) = step {
            kept.push((pressure.keep, pressure.per_player));
        }
    });
    assert_eq!(kept, [(6, None)]);
    assert_eq!(mission.cast.men().iter().filter(|man| man.wave == Some(1)).count(), 7);
}

#[test]
fn a_counted_task_asks_more_of_more_players_and_the_same_at_every_level() {
    let mut mission = kept_mission();
    let level = name("normal");
    mission.shared.difficulties.get_mut(&level).unwrap().count = 2.0;
    let task = mission.objectives.values_mut().next().unwrap();
    task.count = Some(Tally {
        of: 3,
        per_player: Some(1.0),
        counts: Quantity::Reading(Reading::HumansDown),
    });
    let order = task.order;
    let mission = mission.for_match(&level, 3).unwrap();
    let task = mission.objectives.values().find(|task| task.order == order).unwrap();
    let count = task.count.as_ref().unwrap();
    assert_eq!((count.of, count.per_player), (5, None));
}
