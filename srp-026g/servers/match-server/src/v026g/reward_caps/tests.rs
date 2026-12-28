use super::*;
use session::v026g::match_kind::{BotsFrom, Entry, MissionLevel};
use srp_validate::world::{Death, death_block::Table};
use srp_validate::{Place, own_side};
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, event};

/// A place on each of two teams.
fn teams() -> [registry::Place; 2] {
    [0, 1].map(registry::Place::on_team)
}

/// Place 0 kills place 1, who kills nobody, twenty-three times.
fn feeder() -> Statistics {
    let mut table = Table::NONE;
    for _ in 0..23 {
        table.count(Place::new(1).unwrap(), Death { killer: Place::new(0), ..Death::default() });
    }
    let mut played = Statistics {
        players: vec![PlayerStatistics::default(); 2],
        deaths: Some(table.places()[..2].to_vec()),
        ..Statistics::default()
    };
    played.players[0].events[event::KILL][0] = 23;
    played.players[1].events[event::DEATH][0] = 23;
    played.players[0].events[event::RESEARCH_CAPTURE][0] = 2100;
    played.players[0].events[event::RESEARCH_NEUTRALISE][0] = 2000;
    played
}

#[test]
fn unpaid_feeding_kills_do_not_buy_objective_allowance_and_originals_survive() {
    let played = feeder();
    let payment = Payment::of(&played, Sides::Teams, &teams(), Objectives::Research, Farming::Capped);
    assert_eq!(payment.kills[0].paid, 10);
    assert_eq!(payment.objectives[0].paid, 600); // 200 + 40 * 10, not 1120.
    assert_eq!(played.players[0].total(event::KILL), 23);
    assert_eq!(played.players[0].total(event::RESEARCH_CAPTURE), 2100);
}

#[test]
fn one_human_against_bots_keeps_its_payment_counters() {
    let played = feeder();
    let payment = Payment::of(&played, Sides::Teams, &teams(), Objectives::Research, Farming::Alone);
    assert!(payment.kills.is_empty());
    assert!(payment.objectives.is_empty());
    assert_eq!(payment.statistics, played);
}

#[test]
fn objectives_in_other_modes_are_not_reinterpreted_as_research() {
    let played = feeder();
    let payment = Payment::of(&played, Sides::Teams, &teams(), Objectives::None, Farming::Capped);
    assert_eq!(payment.kills[0].paid, 10);
    assert!(payment.objectives.is_empty());
    assert_eq!(
        payment.statistics.players[0].total(event::RESEARCH_CAPTURE),
        2100
    );
}

/// A match each plays alone has no objective of teams, but its repeated kills are held to the same limit.
#[test]
fn a_match_each_plays_alone_is_held_to_the_kill_cap() {
    let played = feeder();
    let alone = [own_side(0), own_side(1)].map(registry::Place::on_team);
    let payment = Payment::of(&played, Sides::Own, &alone, Objectives::None, Farming::Capped);
    assert_eq!(payment.kills, [kill_cap::Cut { place: 0, counted: 23, paid: 10 }]);
    assert_eq!(payment.statistics.players[0].total(event::KILL), 10);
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
    // A mission is as a match against bots.
    let mission = MatchKind::Mission { level: MissionLevel::default() };
    assert_eq!((Farming::of(mission, 1), Farming::of(mission, 2)), (Farming::Alone, Farming::Capped));
}
