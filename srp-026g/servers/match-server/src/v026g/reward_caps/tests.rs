use super::*;
use session::v026g::match_kind::{BotsFrom, Entry};
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, event};

fn feeder() -> (Statistics, kill_cap::Pairs) {
    let mut played = Statistics {
        players: vec![PlayerStatistics::default(); 2],
        ..Statistics::default()
    };
    let mut pairs = kill_cap::Pairs::default();
    for count in 1..=23 {
        let before = played.clone();
        played.players[0].events[event::KILL][0] = count;
        played.players[1].events[event::DEATH][0] = count;
        pairs.observe(Some(&before), &played, &[0, 1]);
    }
    played.players[0].events[event::RESEARCH_CAPTURE][0] = 2100;
    played.players[0].events[event::RESEARCH_NEUTRALISE][0] = 2000;
    (played, pairs)
}

#[test]
fn unpaid_feeding_kills_do_not_buy_objective_allowance_and_originals_survive() {
    let (played, pairs) = feeder();
    let payment = Payment::of(&played, &pairs, Objectives::Research, Farming::Capped);
    assert_eq!(payment.kills[0].paid, 10);
    assert_eq!(payment.objectives[0].paid, 600); // 200 + 40 * 10, not 1120.
    assert_eq!(played.players[0].total(event::KILL), 23);
    assert_eq!(played.players[0].total(event::RESEARCH_CAPTURE), 2100);
}

#[test]
fn one_human_against_bots_keeps_its_payment_counters() {
    let (played, pairs) = feeder();
    let payment = Payment::of(&played, &pairs, Objectives::Research, Farming::Alone);
    assert!(payment.kills.is_empty());
    assert!(payment.objectives.is_empty());
    assert_eq!(payment.statistics, played);
}

#[test]
fn objectives_in_other_modes_are_not_reinterpreted_as_research() {
    let (played, pairs) = feeder();
    let payment = Payment::of(&played, &pairs, Objectives::None, Farming::Capped);
    assert_eq!(payment.kills[0].paid, 10);
    assert!(payment.objectives.is_empty());
    assert_eq!(
        payment.statistics.players[0].total(event::RESEARCH_CAPTURE),
        2100
    );
}

#[test]
fn a_match_with_bots_is_capped_once_a_second_human_is_in_it() {
    let play = MatchKind::WithBots(BotsFrom::Play);
    let room = MatchKind::WithBots(BotsFrom::Room(Entry::Pin));
    assert_eq!(Farming::of(play, 1), Farming::Alone);
    assert_eq!(Farming::of(room, 1), Farming::Alone);
    // A room with bots that humans filled, bots in it or none.
    assert_eq!(Farming::of(room, 2), Farming::Capped);
    assert_eq!(Farming::of(room, 10), Farming::Capped);
    assert_eq!(Farming::of(MatchKind::Normal, 1), Farming::Capped);
    assert_eq!(Farming::of(MatchKind::PrivateRoom, 2), Farming::Capped);
}
