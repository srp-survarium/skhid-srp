//! The weapon lab's flow (`weapon-lab.md`, "How a change reaches every game"): a save
//! announced to every game, the saver told when each holds it, its switch relayed.

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::match_msgs::ServerMessage;
use survarium::v026g::match_msgs::static_info::WeaponLab;
use weapon_lab::wire::{self, Answer, Message, SaveId, Serial};
use weapon_lab::{Entry, Stat, Table, Version, WeaponId};

use super::client::Client;
use super::{Bench, MAP_BATTERIES};
use crate::v026g::Settings;
use crate::v026g::registry::static_id;

const SWITCH: u8 = wire::INPUT;

fn weapon(nth: usize) -> WeaponId {
    let item = Dictionary::shared()
        .items
        .iter()
        .filter(|item| item.cfg_name.starts_with("gameplay/items/weapons/wpn_"))
        .nth(nth)
        .expect("a weapon of the dictionary");
    WeaponId::new(item.dict_id).unwrap()
}

fn table(damage: f32) -> Table {
    let mut table = Table::EMPTY;
    table.insert(Entry::new(weapon(0), Stat::Damage, damage).unwrap()).unwrap();
    table.insert(Entry::new(weapon(1), Stat::Magazine, 12.0).unwrap()).unwrap();
    table
}

fn save(bench: &mut Bench, place: usize, save: u32, table: &Table) {
    let match_id = static_id(bench.match_id);
    for part in 0..wire::parts_of(table) {
        let (bytes, len) = wire::save_part(table, match_id, SaveId(save), part).unwrap();
        bench.clients[place].send(survarium::v026g::match_msgs::id::LEAVE, &bytes[..len], true);
    }
}

fn holds(bench: &mut Bench, place: usize, serial: Serial) {
    let bytes = wire::holds(static_id(bench.match_id), serial);
    bench.clients[place].send(survarium::v026g::match_msgs::id::LEAVE, &bytes, true);
}

/// The tables announced to a game: (serial, version, saver, table).
fn tables(client: &Client) -> Vec<(u32, u32, u8, Table)> {
    client
        .lab
        .iter()
        .filter_map(|message| match message {
            Message::Table { serial, version, saver, table } => Some((serial.get(), version.get(), saver.get(), *table)),
            _ => None,
        })
        .collect()
}

fn switches(client: &Client) -> Vec<(u32, u32)> {
    client
        .lab
        .iter()
        .filter_map(|message| match message {
            Message::Switch { serial, version } => Some((serial.get(), version.get())),
            _ => None,
        })
        .collect()
}

fn answers(client: &Client) -> Vec<(u32, Answer)> {
    client
        .lab
        .iter()
        .filter_map(|message| match message {
            Message::Answer { save, answer } => Some((save.0, *answer)),
            _ => None,
        })
        .collect()
}

fn relayed_switches(client: &Client) -> Vec<u8> {
    let mut relays = client.got(|message| match message {
        ServerMessage::ProfileInputRelay { player, value: SWITCH, tick } => Some((*tick, *player)),
        _ => None,
    });
    relays.dedup();
    relays.into_iter().map(|(_, player)| player).collect()
}

fn serial(n: u32) -> Serial {
    Serial::new(n).unwrap()
}

fn in_force(bench: &Bench) -> (Version, Table) {
    let (version, table) = bench.game().lab.as_ref().expect("a lab match").in_force();
    (version, *table)
}

fn lab_match(players: usize) -> Bench {
    let mut bench = Bench::lab(players, MAP_BATTERIES, Settings::default());
    bench.join_all();
    bench.run(2_000);
    bench
}

#[test]
fn a_save_reaches_every_game_and_its_saver_switches_them_all() {
    let mut bench = lab_match(2);
    for client in &bench.clients {
        assert_eq!(client.model.options.as_ref().unwrap().weapon_lab, WeaponLab::On);
    }
    let mut tuned = table(0.42);
    let piece = Dictionary::shared().items.iter()
        .find(|item| item.cfg_name.starts_with("gameplay/items/armour/")).unwrap();
    let id = WeaponId::new(piece.dict_id).unwrap();
    tuned.insert(Entry::new(id, Stat::Weight, 2.5).unwrap()).unwrap();
    let set = survarium::v026g::armour_sets::ArmourSets::lab_sets().iter()
        .find(|set| set.name() == b"set.zubr_um4").unwrap();
    tuned.insert(Entry::new(set.id(), Stat::SetCarry, 4.0).unwrap()).unwrap();
    save(&mut bench, 0, 1, &tuned);
    bench.run(300);
    for client in &bench.clients {
        assert_eq!(tables(client), [(1, 1, 0, tuned)]);
    }
    holds(&mut bench, 0, serial(1));
    bench.run(300);
    assert!(switches(&bench.clients[0]).is_empty(), "the other game has not answered");
    // Another place's switch, or one before every game holds the table: not relayed.
    bench.clients[1].profile_input(SWITCH);
    bench.run(300);
    assert!(relayed_switches(&bench.clients[0]).is_empty());
    holds(&mut bench, 1, serial(1));
    bench.run(300);
    assert_eq!(switches(&bench.clients[0]), [(1, 1)]);
    assert!(switches(&bench.clients[1]).is_empty());
    assert_eq!(in_force(&bench).0, Version::GAME_DATA);

    bench.clients[0].profile_input(SWITCH);
    bench.run(300);
    assert_eq!(relayed_switches(&bench.clients[1]), [0]);
    assert_eq!(in_force(&bench), (Version::new(1), tuned));
    // The same switch again is no second change.
    bench.clients[0].profile_input(SWITCH);
    bench.run(300);
    assert_eq!(relayed_switches(&bench.clients[1]), [0]);
    bench.assert_no_faults();
}

#[test]
fn overlapping_player_saves_keep_the_other_players_aimed_edit_on_both_clients() {
    let mut bench = lab_match(2);
    let aimed = |value| Entry::new(weapon(0), Stat::AimedRecoil, value).unwrap();
    let mut first = table(0.4);
    first.insert(aimed(0.7)).unwrap();
    save(&mut bench, 0, 1, &first);
    bench.run(300);

    let mut second = Table::EMPTY;
    second.insert(aimed(0.0)).unwrap();
    save(&mut bench, 1, 1, &second);
    bench.run(300);
    // Place 0 still sees 0.7 in the editor. Only their damage changed.
    for (save_id, damage) in [(2, 0.5), (3, 0.6)] {
        let mut next = table(damage);
        next.insert(aimed(0.7)).unwrap();
        save(&mut bench, 0, save_id, &next);
        bench.run(300);
    }
    assert_eq!(answers(&bench.clients[1]), [(1, Answer::Waits)]);
    assert!(answers(&bench.clients[0]).contains(&(2, Answer::Replaced)));

    let switch = |bench: &mut Bench, version, editor, expected| {
        for client in &bench.clients {
            assert_eq!(tables(client).last(), Some(&(version, version, editor, expected)));
        }
        for place in 0..2 {
            holds(bench, place, serial(version));
        }
        bench.run(300);
        assert_eq!(switches(&bench.clients[usize::from(editor)]).last(), Some(&(version, version)));
        bench.clients[usize::from(editor)].profile_input(SWITCH);
        bench.run(300);
        assert_eq!(in_force(bench), (Version::new(version), expected));
    };
    switch(&mut bench, 1, 0, first);
    let mut combined = table(0.4);
    combined.insert(aimed(0.0)).unwrap();
    switch(&mut bench, 2, 1, combined);
    let mut final_table = table(0.6);
    final_table.insert(aimed(0.0)).unwrap();
    switch(&mut bench, 3, 0, final_table);
    assert_eq!(relayed_switches(&bench.clients[0]), [1]);
    assert_eq!(relayed_switches(&bench.clients[1]), [0, 0]);

    // Reverting one player's file to defaults leaves the other's overrides.
    save(&mut bench, 1, 2, &Table::EMPTY);
    bench.run(300);
    switch(&mut bench, 4, 1, table(0.6));
    let (bytes, len) = wire::reset(static_id(bench.match_id), SaveId(3)).unwrap();
    bench.clients[1].send(survarium::v026g::match_msgs::id::LEAVE, &bytes[..len], true);
    bench.run(300);
    switch(&mut bench, 5, 1, Table::EMPTY);
    bench.assert_no_faults();
}

#[test]
fn a_saver_that_leaves_ends_its_change_and_the_next_takes_its_version() {
    let mut bench = lab_match(3);
    save(&mut bench, 0, 1, &table(0.4));
    bench.run(300);
    save(&mut bench, 1, 1, &table(0.5));
    bench.run(300);
    holds(&mut bench, 0, serial(1));
    holds(&mut bench, 1, serial(1));
    bench.run(300);
    bench.clients[0].leave();
    bench.run(1_000);
    // Version 1 switched nowhere: the waiting save takes it, under a new serial.
    for client in &bench.clients[1..] {
        assert_eq!(tables(client).last(), Some(&(2, 1, 1, table(0.5))));
    }
    holds(&mut bench, 1, serial(2));
    holds(&mut bench, 2, serial(2));
    bench.run(300);
    assert_eq!(switches(&bench.clients[1]), [(2, 1)]);
    bench.clients[1].profile_input(SWITCH);
    bench.run(300);
    assert_eq!(in_force(&bench), (Version::new(1), table(0.5)));
    bench.assert_no_faults();
}

#[test]
fn a_table_of_an_item_that_is_no_weapon_is_refused() {
    let mut bench = lab_match(2);
    let other = Dictionary::shared()
        .items
        .iter()
        .find(|item| !item.cfg_name.starts_with("gameplay/items/weapons/wpn_"))
        .unwrap();
    let mut wrong = Table::EMPTY;
    let item = WeaponId::new(other.dict_id).unwrap();
    wrong.insert(Entry::new(item, Stat::Rpm, 600.0).unwrap()).unwrap();
    save(&mut bench, 1, 7, &wrong);
    bench.run(300);
    assert_eq!(answers(&bench.clients[1]), [(7, Answer::NotAWeapon(item))]);
    assert!(tables(&bench.clients[0]).is_empty());
    bench.assert_no_faults();
}

#[test]
fn a_game_that_loads_again_gets_the_tables_in_force_and_under_way() {
    let mut bench = lab_match(2);
    save(&mut bench, 0, 1, &table(0.4));
    bench.run(300);
    for place in 0..2 {
        holds(&mut bench, place, serial(1));
    }
    bench.run(300);
    bench.clients[0].profile_input(SWITCH);
    bench.run(300);
    save(&mut bench, 0, 2, &table(0.7));
    bench.run(300);
    // Player 1's game starts anew: it loads, gets both tables, and the
    // change waits for it.
    bench.restart(1);
    bench.join(1);
    bench.run(300);
    assert_eq!(tables(&bench.clients[1]), [(1, 1, 0, table(0.4)), (2, 2, 0, table(0.7))]);
    holds(&mut bench, 0, serial(2));
    bench.run(300);
    assert!(switches(&bench.clients[0]).iter().all(|&(serial, _)| serial == 1));
    holds(&mut bench, 1, serial(2));
    bench.run(300);
    assert_eq!(switches(&bench.clients[0]).last(), Some(&(2, 2)));
    bench.assert_no_faults();
}

#[test]
fn a_match_that_is_no_lab_match_takes_nothing_of_it() {
    let mut bench = Bench::new(2, MAP_BATTERIES, Settings::default());
    bench.join_all();
    bench.run(2_000);
    assert_eq!(bench.clients[0].model.options.as_ref().unwrap().weapon_lab, WeaponLab::Off);
    save(&mut bench, 0, 1, &table(0.4));
    bench.clients[0].profile_input(SWITCH);
    bench.run(500);
    assert!(bench.clients.iter().all(|client| client.lab.is_empty()));
    assert!(relayed_switches(&bench.clients[1]).is_empty());
    assert!(bench.game().lab.is_none());
    bench.assert_no_faults();
}
