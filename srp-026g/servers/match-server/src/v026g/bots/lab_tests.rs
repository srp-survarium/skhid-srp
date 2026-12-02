//! The bots of a weapon lab match (`docs/notes/weapon-lab.md`, "Bots").

use std::sync::Arc;

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::maps::RuleMode;
use weapon_lab::wire::{Place, SaveId};
use weapon_lab::{Entry, Stat, Table, Version, WeaponId};

use super::guns::gun;
use super::recoil::kick_of;
use super::trace::Trace;
use super::tuning::Tuning;
use super::view::Clock;
use super::{Bots, START_AFTER_MS};
use crate::v026g::weapon_lab::{Event, Lab, Places};

/// A flanker bot (the Uzi) at place 0, entered at 100 ms.
fn bots() -> Bots {
    let mut bots = Bots::new(
        0x1AB,
        RuleMode::Batteries,
        0,
        &[0, 1],
        &[true, false],
        &[Some("flanker"), None],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    bots.entered(0, true, 100);
    bots
}

fn clock(clock: u32) -> Clock {
    Clock {
        clock,
        time_left_s: 600.0,
        total_s: 900.0,
        playing: false,
    }
}

/// A table of (weapon item, value, number) entries.
pub(super) fn table(entries: &[(&str, Stat, f32)]) -> Table {
    let mut table = Table::EMPTY;
    for &(name, stat, value) in entries {
        let weapon = WeaponId::new(Dictionary::shared().item_named(name).unwrap().dict_id).unwrap();
        table.insert(Entry::new(weapon, stat, value).unwrap()).unwrap();
    }
    table
}

/// A lab whose version 1, `table`, is switched to at `at`.
fn lab_of(table: Table, at: u32) -> Lab {
    let mut lab = Lab::default();
    let saver = Place::new(1).unwrap();
    lab.step(
        Event::Saved {
            place: saver,
            save: SaveId(1),
            table: Box::new(table),
        },
        Places::default(),
    );
    lab.step(Event::Switched { place: saver, at }, Places::default());
    lab
}

/// The Uzi at 900 a minute, 10 rounds, a 4 s reload, switched at `at`.
fn lab(at: u32) -> Lab {
    lab_of(
        table(&[
            ("uzi", Stat::Rpm, 900.0),
            ("uzi", Stat::Magazine, 10.0),
            ("uzi", Stat::Reload, 4.0),
        ]),
        at,
    )
}

#[test]
fn a_lab_bot_fires_by_the_values_in_force_at_the_tick_it_plays() {
    let start = 100 + START_AFTER_MS;
    let at = start + 1_000;
    let lab = lab(at);
    let mut bots = bots();
    // Its ticks up to two past the clock: before the switch, the game
    // data's (its kick the game data's too).
    bots.poll_lab(clock(at - 200), Some(&lab));
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!(bot.lab, Some(Version::GAME_DATA));
    let uzi = *gun("uzi").unwrap();
    let held = bot.reflex.held_gun();
    assert_eq!(
        (held.rpm, held.magazine, held.reload_ms(0, 32)),
        (600, 32, uzi.reload_ms(0, 32))
    );
    assert_eq!(held.kick(), kick_of("uzi"));
    assert_eq!(
        (
            bot.reflex.hands().primary.rounds,
            bot.reflex.hands().primary.spare
        ),
        (32, 568)
    );
    // From the switch tick: the table's; the magazine holds 10, the ammo
    // stays.
    bots.poll_lab(clock(at), Some(&lab));
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!(bot.lab, Some(Version::new(1)));
    let held = bot.reflex.held_gun();
    assert_eq!(
        (held.rpm, held.magazine, held.reload_ms(0, 10)),
        (900, 10, 4_000)
    );
    assert_eq!(held.kick().interval_s(), 60.0 / 900.0);
    assert_eq!(
        (
            bot.reflex.hands().primary.rounds,
            bot.reflex.hands().primary.spare
        ),
        (10, 568)
    );
    // Its kits too: its next life loads 10.
    assert_eq!(bot.kits[0].0.primary.0.magazine, 10);
    bot.new_life(0.5, None, mapdata::Vec3::ZERO);
    assert_eq!(bot.reflex.hands().primary.rounds, 10);
}

/// Outside a lab match the bots' weapons are today's, never touched.
#[test]
fn a_bot_of_any_other_match_keeps_todays_weapons() {
    let mut bots = bots();
    for now in (2_000..6_000).step_by(500) {
        bots.poll(clock(now));
    }
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!(bot.lab, None);
    assert_eq!(bot.reflex.held_gun(), *gun("uzi").unwrap());
    assert_eq!(bot.kits[0].0.primary.0, *gun("uzi").unwrap());
    assert_eq!(*bot.reflex.hands(), super::guns::Hands::of(&bot.kits[0].0));
}
