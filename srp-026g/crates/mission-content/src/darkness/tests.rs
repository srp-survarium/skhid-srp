use super::*;

const DARK: Change<&str> = Change::Sky(Some("dark"));
const LIGHT: Change<&str> = Change::Sky(None);
const GIVEN: Change<&str> = Change::NightVision(true);
const TAKEN: Change<&str> = Change::NightVision(false);

fn stage(rules: &[&[Change<&'static str>]], ways: &[usize]) -> Stage<&'static str> {
    Stage { rules: rules.iter().map(|rule| rule.to_vec()).collect(), ways: ways.to_vec() }
}

/// The stages in which the story that begins by moonlight can be in the dark unseeing.
fn unseeing(stages: &[Stage<&'static str>]) -> Vec<usize> {
    unseen(stages, 0, None).into_iter().map(|unseen| unseen.stage).collect()
}

#[test]
fn a_darkness_after_night_vision_is_seen_through() {
    assert_eq!(unseeing(&[stage(&[&[GIVEN]], &[1]), stage(&[&[DARK]], &[])]), [0; 0]);
    assert_eq!(unseeing(&[stage(&[&[GIVEN, DARK]], &[])]), [0; 0]);
}

#[test]
fn a_darkness_before_night_vision_is_told_where_it_stands() {
    assert_eq!(unseeing(&[stage(&[&[DARK]], &[1]), stage(&[&[GIVEN]], &[])]), [0, 1]);
    assert_eq!(unseeing(&[stage(&[&[DARK, GIVEN]], &[])]), [0]);
    let begins = unseen(&[stage(&[], &[])], 0, Some("dark"));
    assert_eq!(begins, BTreeSet::from([Unseen { stage: 0, light: "dark" }]));
}

#[test]
fn night_vision_taken_away_in_the_dark_is_told_and_by_light_it_is_not() {
    let stages = [stage(&[&[GIVEN, DARK]], &[1]), stage(&[&[TAKEN]], &[])];
    assert_eq!(unseeing(&stages), [1]);
    let stages = [stage(&[&[GIVEN, DARK]], &[1]), stage(&[&[LIGHT, TAKEN]], &[])];
    assert_eq!(unseeing(&stages), [0; 0]);
}

#[test]
fn one_way_round_the_giving_is_enough() {
    let stages = [stage(&[], &[1, 2]), stage(&[&[GIVEN]], &[3]), stage(&[], &[3]), stage(&[&[DARK]], &[])];
    assert_eq!(unseeing(&stages), [3]);
}

#[test]
fn stages_that_come_again_end_the_search() {
    let stages = [stage(&[&[DARK], &[LIGHT]], &[1]), stage(&[&[GIVEN], &[TAKEN]], &[0, 1])];
    assert_eq!(unseeing(&stages), [0, 1]);
    assert_eq!(unseen(&stages, 7, None), BTreeSet::new(), "a stage that is not there");
}
