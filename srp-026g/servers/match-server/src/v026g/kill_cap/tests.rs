use srp_validate::world::death_block::Table;
use srp_validate::world::{Death, PlaceDeaths};
use survarium::v026g::match_msgs::snapshot::PlayerStatistics;

use super::*;

/// Places 0 and 1 on team 0, 2 and 3 on team 1.
const TEAMS: [u8; 4] = [0, 0, 1, 1];
/// Four places, each playing alone.
const ALONE: [u8; 4] = [own_side(0), own_side(1), own_side(2), own_side(3)];

/// `times` that `by` (none: the world, or its own hand) killed `victim`.
#[derive(Clone, Copy)]
struct Killed {
    by: Option<u8>,
    victim: u8,
    times: u16,
}

fn killed(by: u8, victim: u8, times: u16) -> Killed {
    Killed { by: Some(by), victim, times }
}

/// What the games' last world says of a match of `teams` with these kills, all on
/// kit 0: its counters (an enemy's kill and a teammate's are other events) and its
/// table of who killed whom.
fn statistics(teams: &[u8], kills: &[Killed]) -> Statistics {
    let mut players = vec![PlayerStatistics::default(); teams.len()];
    let mut table = Table::NONE;
    for &Killed { by, victim, times } in kills {
        let of = usize::from(victim);
        players[of].events[event::DEATH][0] += times;
        if let Some(by) = by.map(usize::from) {
            let kill = if teams[by] == teams[of] { event::TEAM_KILL } else { event::KILL };
            players[by].events[kill][0] += times;
        }
        for _ in 0..times {
            table.count(Place::new(victim).unwrap(), Death { killer: by.and_then(Place::new), ..Death::default() });
        }
    }
    let deaths: Vec<PlaceDeaths> = table.places()[..teams.len()].to_vec();
    Statistics { players, deaths: Some(deaths), ..Statistics::default() }
}

/// What `cap` cuts of a match of `teams` with these kills: (place, counted, paid).
fn cuts(teams: &[u8], kills: &[Killed]) -> Vec<(usize, u32, u32)> {
    let mut played = statistics(teams, kills);
    let cuts = cap(&mut played, teams);
    for cut in &cuts {
        assert_eq!(played.players[cut.place].total(event::KILL), cut.paid);
    }
    cuts.into_iter().map(|cut| (cut.place, cut.counted, cut.paid)).collect()
}

#[test]
fn killing_the_same_enemy_pays_ten_kills() {
    // Place 0 kills place 2 fifteen times and place 3 twice.
    let mut played = statistics(&TEAMS, &[killed(0, 2, 15), killed(0, 3, 2)]);
    played.players[0].events[event::HEADSHOT_KILL][0] = 4;
    let cuts = cap(&mut played, &TEAMS);
    assert_eq!(
        cuts,
        [Cut {
            place: 0,
            counted: 17,
            paid: 12
        }]
    );
    assert_eq!(played.players[0].total(event::KILL), 12);
    // The headshots in the same proportion, 4 x 12 / 17.
    assert_eq!(played.players[0].total(event::HEADSHOT_KILL), 2);
    // The deaths are as they were.
    assert_eq!(played.players[2].total(event::DEATH), 15);
}

/// Places 0 and 1 both kill place 2 twelve times, at the same moments: what two worlds two
/// seconds apart could not tell apart, and paid whole until the table was read.
#[test]
fn kills_that_come_together_are_each_their_killers() {
    assert_eq!(cuts(&TEAMS, &[killed(0, 2, 12), killed(1, 2, 12)]), [(0, 12, 10), (1, 12, 10)]);
}

/// Each time place 0 kills place 2, place 1 dies too, to a grenade of place 3: the same.
#[test]
fn another_death_beside_a_kill_does_not_hide_it() {
    assert_eq!(cuts(&TEAMS, &[killed(0, 2, 12), killed(3, 1, 10)]), [(0, 12, 10)]);
}

#[test]
fn a_death_at_a_teammates_hand_or_at_nobodys_is_no_enemys_kill() {
    // Place 0 kills an enemy six times and its teammate fifteen; place 2 falls to its death
    // twenty times.
    let fell = Killed { by: None, victim: 2, times: 20 };
    assert_eq!(cuts(&TEAMS, &[killed(0, 2, 6), killed(0, 1, 15), fell]), []);
}

#[test]
fn ten_kills_of_each_enemy_are_paid_whole() {
    let kills = [killed(0, 2, 10), killed(0, 3, 10)];
    assert_eq!(cuts(&TEAMS, &kills), []);
    assert_eq!(statistics(&TEAMS, &kills).players[0].total(event::KILL), 20);
}

#[test]
fn an_active_opponent_in_a_small_match_is_not_a_passive_feeder() {
    // Even six enemy kills by the victim raise the allowance to 22, so
    // all eighteen kills pay. The audited 18/8 case's opponent had 19.
    let fell = Killed { by: None, victim: 0, times: 2 };
    assert_eq!(cuts(&TEAMS, &[killed(0, 2, 18), killed(2, 0, 6), fell]), []);
}

#[test]
fn victim_activity_raises_an_allowance_but_does_not_remove_it() {
    assert_eq!(cuts(&TEAMS, &[killed(0, 2, 40), killed(2, 1, 3)]), [(0, 40, 16)]);
}

#[test]
fn allowances_use_original_activity_independently_of_roster_order() {
    assert_eq!(cuts(&TEAMS, &[killed(0, 2, 50), killed(2, 1, 20)]), [(2, 20, 10)]);
    // Reverse roster order; the victim now gets its own pay cut first.
    assert_eq!(cuts(&TEAMS, &[killed(2, 0, 50), killed(0, 3, 20)]), [(0, 20, 10)]);
}

#[test]
fn unknown_teams_are_not_evidence_of_enemy_kills() {
    let mut played = statistics(&TEAMS, &[killed(0, 2, 20)]);
    for teams in [&[0, 0, 255, 1][..], &[255, 0, 1, 1], &[0, 0], &[0, 0, own_side(3), 1]] {
        assert!(cap(&mut played, teams).is_empty(), "{teams:?}");
    }
}

/// Everyone is everyone's enemy in a match each plays alone: the same ten and two.
#[test]
fn the_cap_holds_where_each_plays_alone() {
    // Place 1 is fed on fifteen times and kills nobody; place 2 dies as often but fights back; place 3
    // has ten deaths at each of two hands.
    let kills = [killed(0, 1, 15), killed(0, 2, 15), killed(2, 0, 5), killed(0, 3, 10), killed(1, 3, 10)];
    // Place 1's ten kills raise what is paid for killing it: nothing is cut.
    assert_eq!(cuts(&ALONE, &kills), []);
    assert_eq!(cuts(&ALONE, &kills[..4]), [(0, 40, 35)]);
    // The two who would be a team in another match are none here.
    assert_eq!(cuts(&ALONE, &[killed(2, 3, 30)]), [(2, 30, 10)]);
}

/// The world of a game that keeps no such table names no killer: every kill is paid.
#[test]
fn a_world_without_the_table_cuts_nothing() {
    let mut played = statistics(&TEAMS, &[killed(0, 2, 40)]);
    played.deaths = None;
    assert!(cap(&mut played, &TEAMS).is_empty());
}
