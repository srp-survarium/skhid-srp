use std::collections::BTreeSet;
use std::time::Duration;

use super::{Ballot, May, Outcome, Squad, Stands};

const NOW: Duration = Duration::from_secs(100);

fn after(seconds: u64) -> Duration {
    NOW + Duration::from_secs(seconds)
}

fn squad(standing: &[usize], near: &[usize]) -> Squad {
    Squad {
        standing: standing.iter().copied().collect(),
        near: near.iter().copied().collect(),
    }
}

/// A question up since now that takes 5 s to read, so it is open 20 s.
fn ballot() -> Ballot {
    Ballot::new(NOW, Duration::from_secs(5))
}

/// A vote that all of these are near for.
fn open(places: &[usize]) -> (Ballot, Squad) {
    let (mut ballot, squad) = (ballot(), squad(places, places));
    assert_eq!(ballot.look(NOW, &squad), None);
    (ballot, squad)
}

fn picks(ballot: &mut Ballot, squad: &Squad, picks: &[(usize, usize)]) -> Option<Outcome> {
    for &(place, answer) in picks {
        ballot.cast(NOW, place, answer, squad);
    }
    ballot.look(NOW, squad)
}

#[test]
fn a_player_alone_decides_with_his_pick() {
    let (mut ballot, squad) = open(&[0]);
    assert_eq!(picks(&mut ballot, &squad, &[(0, 2)]), Some(Outcome::Won(2)));
}

#[test]
fn of_two_the_owners_pick_ends_it_and_the_others_alone_does_not() {
    let (mut ballot, squad) = open(&[0, 1]);
    assert_eq!(picks(&mut ballot, &squad, &[(1, 2)]), None);
    assert_eq!(picks(&mut ballot, &squad, &[(0, 1)]), Some(Outcome::Won(1)));
}

#[test]
fn of_three_two_alike_end_it_and_the_owners_pick_alone_does_not() {
    let (mut ballot, squad) = open(&[0, 1, 2]);
    assert_eq!(picks(&mut ballot, &squad, &[(0, 1)]), None);
    assert_eq!(picks(&mut ballot, &squad, &[(1, 2)]), None);
    assert_eq!(picks(&mut ballot, &squad, &[(2, 2)]), Some(Outcome::Won(2)));
}

#[test]
fn of_four_a_tie_is_the_owners() {
    let (mut ballot, squad) = open(&[0, 1, 2, 3]);
    assert_eq!(picks(&mut ballot, &squad, &[(1, 1), (2, 1), (3, 2)]), None);
    assert_eq!(picks(&mut ballot, &squad, &[(0, 2)]), Some(Outcome::Won(2)));
}

#[test]
fn a_pick_can_be_changed_while_the_vote_is_open() {
    let (mut ballot, squad) = open(&[0, 1, 2]);
    picks(&mut ballot, &squad, &[(1, 1), (1, 2)]);
    assert_eq!(ballot.picked(1).count(), 0);
    assert_eq!(picks(&mut ballot, &squad, &[(2, 2)]), Some(Outcome::Won(2)));
}

#[test]
fn when_the_time_is_up_the_votes_given_count() {
    let (mut ballot, squad) = open(&[0, 1, 2]);
    picks(&mut ballot, &squad, &[(2, 2)]);
    assert_eq!(ballot.look(after(19), &squad), None);
    assert_eq!(ballot.look(after(20), &squad), Some(Outcome::Won(2)));
}

#[test]
fn a_tie_without_the_owner_and_no_pick_at_all_come_to_nothing() {
    let (mut ballot, three) = open(&[0, 1, 2]);
    assert_eq!(ballot.look(after(20), &three), Some(Outcome::NoResult));
    let (mut ballot, three) = open(&[0, 1, 2]);
    picks(&mut ballot, &three, &[(1, 1), (2, 2)]);
    assert_eq!(ballot.look(after(20), &three), Some(Outcome::NoResult));
}

#[test]
fn after_no_result_the_next_pick_asks_anew() {
    let (mut ballot, squad) = open(&[0, 1, 2]);
    ballot.lapse();
    assert_eq!(ballot.look(after(40), &squad), None);
    assert_eq!(ballot.stands(after(40), &squad), Stands::Idle);
    ballot.cast(after(40), 1, 1, &squad);
    assert_eq!(ballot.look(after(40), &squad), None);
    assert!(ballot.is_open());
}

#[test]
fn a_vote_waits_for_who_is_not_near_and_opens_when_he_comes_with_the_picks_given() {
    let (mut ballot, apart) = (ballot(), squad(&[0, 1, 2], &[0, 1]));
    assert_eq!(picks(&mut ballot, &apart, &[(0, 1), (1, 1)]), None);
    assert_eq!(ballot.stands(NOW, &apart), Stands::Waiting { may: May::Nobody });
    let together = squad(&[0, 1, 2], &[0, 1, 2]);
    assert_eq!(ballot.look(after(30), &together), Some(Outcome::Won(1)));
}

#[test]
fn after_a_minute_the_owner_alone_may_vote_without_the_absent() {
    let (mut ballot, apart) = (ballot(), squad(&[0, 1, 2], &[0, 1]));
    assert_eq!(ballot.may_start_without(after(59), &apart), May::Nobody);
    assert_eq!(ballot.may_start_without(after(60), &apart), May::Owner);
    ballot.start_without(after(60), 1, &apart);
    assert!(!ballot.is_open());
    ballot.start_without(after(60), 0, &apart);
    let open = Stands::Open {
        until: after(80),
        lasts: Duration::from_secs(20),
        decides: 0,
        voters: 2,
    };
    assert_eq!(ballot.stands(after(60), &apart), open);
    assert_eq!(picks(&mut ballot, &apart, &[(0, 2)]), Some(Outcome::Won(2)));
}

#[test]
fn when_the_owner_is_the_one_away_any_near_may_start_and_who_starts_decides_a_tie() {
    let (mut ballot, apart) = (ballot(), squad(&[0, 1, 2], &[1, 2]));
    assert_eq!(ballot.may_start_without(after(60), &apart), May::AnyNear);
    ballot.start_without(after(60), 2, &apart);
    ballot.cast(after(60), 1, 1, &apart);
    assert_eq!(ballot.look(after(60), &apart), None);
    ballot.cast(after(60), 2, 2, &apart);
    assert_eq!(ballot.look(after(60), &apart), Some(Outcome::Won(2)));
}

#[test]
fn who_dies_or_leaves_no_longer_counts() {
    let (mut ballot, three) = open(&[0, 1, 2]);
    picks(&mut ballot, &three, &[(1, 1), (2, 2)]);
    let without_him = squad(&[0, 1], &[0, 1]);
    assert_eq!(ballot.look(after(1), &without_him), None);
    assert_eq!(ballot.picked(2).collect::<BTreeSet<_>>(), BTreeSet::new());
    ballot.cast(after(1), 0, 2, &without_him);
    assert_eq!(ballot.look(after(1), &without_him), Some(Outcome::Won(2)));
}

#[test]
fn who_is_not_near_does_not_pick() {
    let (mut ballot, apart) = (ballot(), squad(&[0, 1], &[0]));
    ballot.cast(NOW, 1, 1, &apart);
    assert_eq!(ballot.picked(1).count(), 0);
}
