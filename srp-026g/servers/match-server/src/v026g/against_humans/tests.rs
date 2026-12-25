use srp_validate::world::death_block::Table;
use srp_validate::world::{Death, Section};
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, Statistics, WeaponCounts, event};

use super::*;

const ALICE: u8 = 0;
const BOB: u8 = 1;
const BOBS_BOT: u8 = 2;
const ALICES_BOT: u8 = 3;

/// Alice against Bob, each with one of the server's bots on its side.
fn places() -> Vec<Place> {
    [(ALICE, 0, false), (BOB, 1, false), (BOBS_BOT, 1, true), (ALICES_BOT, 0, true)]
        .into_iter()
        .map(|(place, team, driven)| Place {
            session_id: u32::from(place) + 1,
            account_id: if driven { 0 } else { u32::from(place) + 100 },
            name: format!("place {place}"),
            team,
            bot: false,
            driven,
            bot_identity: None,
            language: None,
            called: Default::default(),
        })
        .collect()
}

fn place(place: u8) -> srp_validate::Place {
    srp_validate::Place::new(place).unwrap()
}

/// `victim` dies at `killer`'s hand.
fn kill(table: &mut Table, killer: u8, victim: u8, how: Death) {
    table.count(place(victim), Death { killer: Some(place(killer)), ..how });
}

fn fights(table: &Table) -> Vec<Option<AgainstHumans>> {
    of(table.places(), Sides::Teams, &places())
}

/// Alice kills Bob twice (once by a headshot) and Bob's bot five times;
/// Bob's bot kills her once, Bob kills her bot. Alice counts 2 kills and no
/// death, Bob 2 deaths, and nothing of the bots is in either.
#[test]
fn a_human_counts_the_humans_it_killed_and_died_to_never_the_bots() {
    let mut table = Table::NONE;
    kill(&mut table, ALICE, BOB, Death { headshot: true, ..Death::default() });
    for _ in 0..5 {
        kill(&mut table, ALICE, BOBS_BOT, Death { headshot: true, ..Death::default() });
    }
    kill(&mut table, ALICE, BOB, Death::default());
    kill(&mut table, BOBS_BOT, ALICE, Death::default());
    kill(&mut table, BOB, ALICES_BOT, Death { grenade: true, ..Death::default() });
    let alice = AgainstHumans { kills: 2, headshots: 1, ..AgainstHumans::default() };
    let bob = AgainstHumans { deaths: 2, ..AgainstHumans::default() };
    assert_eq!(fights(&table), [Some(alice), Some(bob), None, None]);
}

/// What the comparison of two worlds two seconds apart could not tell, and
/// dropped: Alice kills Bob and Bob's bot between the same two worlds. The
/// world says who died at whose hand, through the bytes a game uploads and
/// the check every world passes: her kill of Bob counts, the bot's does not.
#[test]
fn a_human_and_a_bot_killed_in_the_same_two_seconds_are_told_apart() {
    let mut table = Table::NONE;
    kill(&mut table, ALICE, BOB, Death { melee: true, ..Death::default() });
    kill(&mut table, ALICE, BOBS_BOT, Death::default());
    // The world's statistics: Alice's two kills, a death each for Bob and
    // his bot, under the weapons they were made with.
    let mut players = vec![PlayerStatistics::default(); 4];
    players[usize::from(ALICE)].events[event::KILL][0] = 2;
    players[usize::from(ALICE)].events[event::MELEE_KILL][0] = 1;
    players[usize::from(BOB)].events[event::DEATH][0] = 1;
    players[usize::from(BOBS_BOT)].events[event::DEATH][0] = 1;
    let died = vec![WeaponCounts { deaths: 1, ..WeaponCounts::default() }];
    let statistics = Statistics {
        players,
        weapons: Some(vec![
            vec![WeaponCounts { dict_id: 21, kills: 2, ..WeaponCounts::default() }],
            died.clone(),
            died,
            Vec::new(),
        ]),
        deaths: Some(table.places()[..4].to_vec()),
        ..Statistics::default()
    };
    let bytes = statistics.encode();
    let section = Section { at: 0, bytes: &bytes };
    assert!(srp_validate::world::Statistics::read(&section, 4, 0).is_ok());
    let read = Statistics::decode(&bytes, 4, 0).unwrap();
    let alice = AgainstHumans { kills: 1, melee_kills: 1, ..AgainstHumans::default() };
    let bob = AgainstHumans { deaths: 1, ..AgainstHumans::default() };
    assert_eq!(
        of(read.deaths.as_deref().unwrap(), Sides::Teams, &places()),
        [Some(alice), Some(bob), None, None]
    );
}

/// Where each plays alone every other human is an enemy, and the bots still count for nothing.
#[test]
fn every_other_human_counts_where_each_plays_alone() {
    let mut places = places();
    for (place, roster) in places.iter_mut().enumerate() {
        roster.team = srp_validate::own_side(place);
    }
    // Bob's bot of the other tests is a third human here.
    places[usize::from(BOBS_BOT)].driven = false;
    let mut table = Table::NONE;
    kill(&mut table, ALICE, BOB, Death::default());
    kill(&mut table, BOB, BOBS_BOT, Death::default());
    kill(&mut table, ALICE, ALICES_BOT, Death::default());
    let alice = AgainstHumans { kills: 1, ..AgainstHumans::default() };
    let bob = AgainstHumans { kills: 1, deaths: 1, ..AgainstHumans::default() };
    let third = AgainstHumans { deaths: 1, ..AgainstHumans::default() };
    assert_eq!(of(table.places(), Sides::Own, &places), [Some(alice), Some(bob), Some(third), None]);
}

/// A death at no enemy human's hand is none of this: the world's and a
/// place's own (nobody's), a teammate's, a bot's.
#[test]
fn only_an_enemy_humans_kill_counts() {
    let mut table = Table::NONE;
    // Bob falls, and dies of his own grenade.
    table.count(place(BOB), Death::default());
    kill(&mut table, BOB, BOB, Death { grenade: true, ..Death::default() });
    // A second human on Alice's side kills her.
    let mut places = places();
    places.push(Place { team: 0, driven: false, account_id: 104, ..places[0].clone() });
    kill(&mut table, 4, ALICE, Death::default());
    kill(&mut table, ALICES_BOT, BOB, Death::default());
    assert_eq!(of(table.places(), Sides::Teams, &places), [None; 5]);
    // He kills Bob by a grenade: a kill of his, a death of Bob's.
    kill(&mut table, 4, BOB, Death { grenade: true, ..Death::default() });
    let killer = AgainstHumans { kills: 1, grenade_kills: 1, ..AgainstHumans::default() };
    let bob = AgainstHumans { deaths: 1, ..AgainstHumans::default() };
    assert_eq!(of(table.places(), Sides::Teams, &places), [None, Some(bob), None, None, Some(killer)]);
}
