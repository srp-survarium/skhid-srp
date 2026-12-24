use super::*;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// The kept mission. Its people are the players' own side, two of them without a name of their own, and it offers the
/// level `normal`.
fn kept() -> Mission {
    Mission::load(include_str!(
        "../../../mission-content/src/compile/first.json"
    ))
    .unwrap()
}

/// So many men are in the group in a match with so many `players`, of a line with this count and so many more for each
/// player. The level has this `factor`.
fn men(line: (i64, Option<f64>), factor: f64, players: u8, side: &str) -> usize {
    let mut mission = kept();
    let level = name("normal");
    mission.shared.difficulties.get_mut(&level).unwrap().count = factor;
    let group = mission.cast.groups.get_mut(&name("villagers")).unwrap();
    group.side = name(side);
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
    mission.cast.men().len()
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
            men(line, factor, players, "millers"),
            count,
            "{line:?} times {factor} for {players}"
        );
    }
}

#[test]
fn the_levels_factor_is_not_for_the_players_own_side() {
    assert_eq!(men((4, Some(1.0)), 2.0, 3, "locals"), 6);
    assert_eq!(men((4, Some(1.0)), 2.0, 3, "millers"), 12);
}

#[test]
fn a_match_has_a_level_that_the_mission_offers() {
    let hard = name("hard");
    assert_eq!(kept().for_match(&hard, 1), Err(NotOffered(hard)));
    let mission = kept().for_match(&name("normal"), 1).unwrap();
    assert_eq!(*mission.draw(&mut |_| 0).level(), name("normal"));
}
