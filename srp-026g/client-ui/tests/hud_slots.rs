//! The HUD's quick slots beside the converted panels, over the strip at the
//! bottom of the screen they stand in. The game says what a cell's item does
//! and then what lies in the cell, each at a change; an artefact's cell and
//! an empty one it says again at every tick.
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{End, Middle},
    Region,
    Step::{self, Advance, Call, Resize},
    hud_area,
};
use skhid_ui::{Movie, Value};

const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1080)];

/// Under the chat, whose box is never empty.
fn strip(screen: (u32, u32)) -> Vec<Region> {
    vec![hud_area(screen, (Middle(-360.), 720.), (End(-140.), 140.))]
}

fn the_same(sizes: &[(u32, u32)], script: impl Fn() -> Vec<Step>) {
    let outcome = compare::against_panels_in(Movie::Hud, sizes, strip, compare::silent, &script);
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, sizes.len() * script().len());
}

fn numbers(path: &'static str, values: &[u32]) -> Step {
    Call(path, values.iter().map(|&n| n.into()).collect())
}

fn shown(path: &'static str, shown: bool) -> Step {
    Call(path, vec![shown.into()])
}

/// What a cell has, as the game describes it: the row and the column of its
/// icon, and whether it is an artefact's container.
#[derive(Clone, Copy)]
struct Thing {
    icon: (u32, u32),
    artefact: bool,
}

const fn stack(row: u32, column: u32) -> Thing {
    Thing {
        icon: (row, column),
        artefact: false,
    }
}

const fn artefact(row: u32, column: u32) -> Thing {
    Thing {
        icon: (row, column),
        artefact: true,
    }
}

const MEDKIT: Thing = stack(15, 1);
const BANDAGES: Thing = stack(2, 2);
const MILITARY_MEDKIT: Thing = stack(16, 3);
const SCIENCE_MEDKIT: Thing = stack(18, 3);
const GRENADE: Thing = stack(6, 3);
const TANK: Thing = stack(14, 1);
const SPRING: Thing = artefact(18, 1);
const ONYX: Thing = artefact(22, 1);
/// A container without an artefact.
const EMPTY: Thing = artefact(0, 0);

/// A cell's row. The game works `enabled` out from the other two.
struct Cell {
    slot: u32,
    thing: Thing,
    count: u32,
    cooldown: u32,
    timer: u32,
    key: Option<&'static str>,
}

const fn cell(slot: u32, thing: Thing, count: u32) -> Cell {
    const KEYS: [&str; 7] = ["3", "4", "5", "6", "7", "8", "Z"];
    Cell {
        slot,
        thing,
        count,
        cooldown: 0,
        timer: 0,
        key: Some(KEYS[slot as usize]),
    }
}

impl Cell {
    const fn times(self, cooldown: u32, timer: u32) -> Self {
        Self {
            cooldown,
            timer,
            ..self
        }
    }

    const fn key(self, key: Option<&'static str>) -> Self {
        Self { key, ..self }
    }

    fn fill(self) -> Step {
        let (row, column) = self.thing.icon;
        let mut fields: Vec<(&str, Value)> = vec![
            ("slot_id", self.slot.into()),
            ("icon_row", row.into()),
            ("icon_column", column.into()),
            ("count", self.count.into()),
            ("cooldown", self.cooldown.into()),
            ("timer", self.timer.into()),
            ("is_artefact", u32::from(self.thing.artefact).into()),
            ("enabled", (self.count > 0 || self.thing.artefact).into()),
        ];
        fields.extend(self.key.map(|key| ("hotkey", key.into())));
        let fields = fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value));
        Call("root.fill_slot", vec![Value::Object(fields.collect())])
    }
}

fn fill(slot: u32, thing: Thing, count: u32) -> Step {
    cell(slot, thing, count).fill()
}

/// What the game's reset of its cells sends for each.
fn cleared(slot: u32) -> Step {
    cell(slot, stack(0, 0), 0).fill()
}

fn does(slot: u32, phase: u32, left: u32, whole: u32) -> Step {
    numbers("root.set_quick_slot_activity", &[slot, phase, left, whole])
}

fn idle(slot: u32) -> Step {
    does(slot, 0, 0, 0)
}

/// The copy's id is its cell's here.
fn worn(slot: u32, master: bool, uses: u32, power: u32) -> Step {
    let phase = if master { 6 } else { 5 };
    let args = [slot, phase, uses, slot + 20, power];
    numbers("root.set_quick_slot_activity", &args)
}

fn held(place: u32, permille: u32) -> Step {
    numbers("root.srp_hold_charge", &[place, permille])
}

/// The movie's clock, not in step with its frames.
fn wait(count: usize) -> impl Iterator<Item = Step> {
    [17, 23, 41, 9, 33, 58]
        .into_iter()
        .cycle()
        .take(count)
        .map(Advance)
}

/// The movie lays its parts out at its first frame. The cells show from the
/// moment the player has a body.
fn alive() -> Vec<Step> {
    vec![
        Advance(40),
        Call("root.reset", vec![]),
        shown("root.show_slots", true),
        Advance(40),
    ]
}

/// Drugs taken: the delay, the effect, what a bullet does to it, and the
/// last one of a stack, which keeps its cell until its work is done.
fn medicines() -> Vec<Step> {
    let mut steps = alive();
    steps.extend([
        fill(0, MEDKIT, 3),
        fill(1, MILITARY_MEDKIT, 1),
        fill(2, BANDAGES, 12),
        Advance(40),
    ]);
    // What it does, then what is left of it, as the game says it.
    for (slot, thing, left, stopped) in [
        (0, MEDKIT, 2, false),
        (1, MILITARY_MEDKIT, 0, false),
        (0, MEDKIT, 1, true),
        (0, MEDKIT, 0, true),
    ] {
        steps.extend([does(slot, 1, 1500, 1500), fill(slot, thing, left)]);
        for at in [1463, 1100, 751, 750, 333, 15, 1] {
            steps.push(does(slot, 1, at, 1500));
            steps.extend(wait(2));
        }
        steps.push(does(slot, 2, 3400, 3500));
        steps.extend(wait(6));
        for at in [3001, 3000, 2999, 1200, 40] {
            steps.push(does(slot, 2, at, 3500));
            steps.extend(wait(1));
            if stopped && at < 3000 {
                steps.push(does(slot, 3, 0, 0));
                steps.extend(wait(3));
                break;
            }
        }
        steps.push(idle(slot));
        steps.extend(wait(1));
    }
    // The other way round: the cell first, then what its item does.
    steps.extend([
        fill(0, SCIENCE_MEDKIT, 0),
        does(0, 1, 900, 0),
        Advance(33),
        does(0, 2, 13_000, 13_000),
        Advance(33),
        fill(0, SCIENCE_MEDKIT, 2),
        does(0, 3, 0, 0),
        Advance(33),
        cell(0, SCIENCE_MEDKIT, 2).times(35, 8).fill(),
        idle(0),
        Advance(33),
        cell(0, SCIENCE_MEDKIT, 2).times(35, 0).fill(),
        cell(0, SCIENCE_MEDKIT, 2).fill(),
        Advance(33),
        // Told before the cell was ever filled.
        does(4, 1, 700, 1400),
        Advance(33),
        fill(4, SCIENCE_MEDKIT, 0),
        Advance(33),
        idle(4),
        fill(4, SCIENCE_MEDKIT, 1),
        Advance(33),
    ]);
    steps
}

#[test]
fn a_drug_waits_works_and_is_stopped() {
    the_same(&SIZES, medicines);
}

/// An artefact works, cools down and rests: its countdown lights the icon
/// each second, and each use wears it.
fn artefacts() -> Vec<Step> {
    let mut steps = alive();
    steps.extend([
        worn(2, false, 0, 1_150_000),
        fill(2, SPRING, 1),
        worn(3, true, 1, 900_000),
        fill(3, ONYX, 1),
        fill(4, EMPTY, 0),
        fill(5, EMPTY, 0),
        Advance(40),
    ]);
    for (uses, power) in [(1, 920_000), (2, 736_000)] {
        // Paid for at the press, told when it cools down.
        for second in [4, 3, 2, 1] {
            steps.extend([
                worn(2, false, uses, power),
                cell(2, SPRING, 1).times(0, second).fill(),
                fill(4, EMPTY, 0),
            ]);
            // Past the light's ten frames and past its rest.
            steps.extend(wait(if second == 3 { 16 } else { 3 }));
        }
        for left in [100, 99, 72, 50, 26, 25, 10, 3, 1] {
            steps.extend([
                worn(2, false, uses, power + (100 - left) * 300),
                cell(2, SPRING, 1).times(left, 0).fill(),
            ]);
            steps.extend(wait(4));
        }
        // The loss is told for 1.2 seconds, to the tick after them.
        steps.push(fill(2, SPRING, 1));
        for _ in 0..30 {
            steps.extend([worn(2, false, uses, power + 30_000), Advance(17)]);
        }
    }
    // One switches another off, whatever it does.
    steps.extend([
        does(3, 7, 0, 0),
        fill(3, ONYX, 1),
        Advance(33),
        cell(3, ONYX, 1).times(80, 0).fill(),
        Advance(33),
        cell(3, ONYX, 1).times(0, 6).fill(),
        Advance(33),
        worn(3, true, 1, 1_006_000),
        cell(3, ONYX, 1).times(44, 0).fill(),
        Advance(33),
        // The pressed one is used again at once.
        worn(3, true, 2, 931_500),
        worn(3, true, 3, 838_350),
        worn(3, true, 3, 838_350),
        Advance(33),
        // Its holder is no Artifact-master any more, then another copy.
        worn(3, false, 3, 838_350),
        Advance(33),
        numbers("root.set_quick_slot_activity", &[3, 5, 21, 8, 9223]),
        fill(3, ONYX, 1),
        Advance(33),
        idle(3),
        Advance(33),
        // Taken out of its container, and another put in.
        fill(3, EMPTY, 0),
        Advance(33),
        cell(5, SPRING, 1).times(0, 0).key(Some("Hold G")).fill(),
        cell(5, SPRING, 3).times(0, 9).fill(),
        Advance(33),
    ]);
    steps.extend(wait(12));
    steps
}

#[test]
fn an_artefact_works_cools_down_and_wears() {
    the_same(&SIZES, artefacts);
}

/// Every icon the game's items have, in colour, cooling down, with its
/// seconds, used up, and switched off if it is an artefact's.
fn icons() -> Vec<Step> {
    let mut steps = alive();
    let artefacts = [(18, 1), (19, 1), (20, 1), (21, 1), (22, 1), (1, 2)];
    let tanks = [(14, 1), (21, 2), (2, 4), (9, 4), (1, 6), (4, 6), (17, 14)];
    let others = [
        (15, 1),
        (16, 1),
        (10, 1),
        (2, 2),
        (13, 1),
        (6, 3),
        (7, 3),
        (17, 1),
        (11, 1),
        (12, 1),
        (8, 3),
        (9, 3),
        (10, 3),
        (16, 3),
        (17, 3),
        (18, 3),
        // Not in the sheet.
        (5, 5),
    ];
    for (row, column) in artefacts {
        let thing = artefact(row, column);
        steps.extend([
            fill(1, thing, 1),
            cell(1, thing, 1).times(60, 0).fill(),
            fill(1, thing, 1),
            does(1, 7, 0, 0),
            idle(1),
        ]);
    }
    steps.push(cleared(1));
    for (row, column) in tanks {
        let thing = stack(row, column);
        steps.extend([
            cell(6, thing, 1).times(0, 126).fill(),
            does(6, 4, 0, 0),
            cell(6, thing, 1).times(0, 45).fill(),
            Advance(33),
            cell(6, thing, 1).times(30, 44).fill(),
            idle(6),
            cell(6, thing, 1).times(0, 7).fill(),
            // No air left, and some again.
            fill(6, thing, 1),
            Advance(33),
            cell(6, thing, 1).times(0, 1).fill(),
        ]);
    }
    steps.push(cleared(6));
    for (row, column) in others {
        let thing = stack(row, column);
        steps.extend([fill(0, thing, 1), cell(0, thing, 1).times(60, 0).fill()]);
    }
    steps
}

#[test]
fn every_item_has_its_icon_and_its_grey() {
    the_same(&SIZES, icons);
}

/// The seven cells come and go, under other sizes of the screen, the key
/// that hides the interface, a death, a mode's hold and another match.
fn rows() -> Vec<Step> {
    let things = [
        (MEDKIT, 3),
        (BANDAGES, 12),
        (GRENADE, 2),
        (SPRING, 1),
        (ONYX, 1),
        (EMPTY, 0),
        (TANK, 1),
    ];
    let row = |slot: usize| {
        let (thing, count) = things[slot];
        fill(slot as u32, thing, count)
    };
    let mut steps = alive();
    // In the game's order, one taken out of the middle and put back.
    steps.extend((0..7).map(row));
    steps.extend([Advance(33), cleared(1), Advance(33), row(1), Advance(33)]);
    for size in [
        (1024, 768),
        (3440, 1440),
        (1366, 768),
        (1997, 1080),
        (1280, 720),
    ] {
        steps.extend([
            Resize(size.0, size.1),
            fill(0, MEDKIT, size.0 % 5 + 1),
            Advance(33),
        ]);
    }
    // A light runs out before its cell goes, here and below: the movie left
    // it at its place in the row, to the next cell.
    steps.extend(wait(14));
    steps.extend((0..7).map(cleared));
    // From the last one to the first.
    steps.extend((0..7).rev().map(row));
    steps.extend([
        shown("root.hide_interface", true),
        Advance(33),
        fill(0, MEDKIT, 2),
        Advance(33),
        shown("root.hide_interface", false),
        Advance(33),
        // Dead: gone at once, filled again for the next life.
        shown("root.show_slots", false),
        Advance(33),
    ]);
    steps.extend((0..7).map(cleared));
    steps.extend([0, 3, 6].map(row));
    steps.extend([shown("root.show_slots", true), Advance(33)]);
    // With something of everything going on, the match ends.
    steps.extend([
        does(0, 1, 500, 1500),
        worn(3, false, 0, 1_000_000),
        cell(6, TANK, 1).times(0, 30).fill(),
        does(6, 4, 0, 0),
        held(3, 500),
        Advance(33),
        Call("root.reset", vec![]),
        Advance(33),
        held(6, 0),
        shown("root.show_slots", true),
        Advance(33),
    ]);
    steps.extend((0..7).map(row));
    steps.extend(wait(3));
    // Blackout shows them with the Tab list alone.
    steps.extend([
        numbers("root.set_game_type", &[2]),
        shown("root.force_interface_hidden", true),
        Advance(33),
        shown("root.show_player_list", true),
        Advance(33),
        fill(0, MEDKIT, 1),
        cleared(2),
        does(6, 4, 0, 0),
    ]);
    steps.extend(wait(3));
    steps.extend([
        shown("root.show_player_list", false),
        Advance(33),
        shown("root.force_interface_hidden", false),
        Advance(33),
    ]);
    steps
}

#[test]
fn the_cells_stand_in_the_order_of_their_keys() {
    the_same(&SIZES, rows);
}

/// Names of keys of every length, and counts, on their one line.
fn lines() -> Vec<Step> {
    let mut steps = alive();
    steps.push(fill(1, GRENADE, 1));
    for key in [
        "F1",
        "Hold G",
        "Hold F11",
        "Mouse 5",
        "Hold Mouse 5",
        "Утримувати G",
        "Утримувати праву кнопку миші",
        "NumPad Enter",
        "Page Down",
        "W",
        "",
    ] {
        let key = Some(key);
        steps.extend([
            cell(0, MEDKIT, 1).key(key).fill(),
            cell(1, GRENADE, 1).key(key).fill(),
        ]);
    }
    steps.push(cell(0, MEDKIT, 1).key(None).fill());
    for count in [2, 10, 99, 100, 1234, 65_535] {
        steps.push(fill(0, MEDKIT, count));
        steps.extend(wait(2));
    }
    for timer in [1, 9, 10, 99, 100, 754, 3600, 0] {
        steps.push(cell(0, MEDKIT, 3).times(0, timer).fill());
    }
    steps.extend([
        fill(4, ONYX, 1),
        worn(4, false, 0, 1_322_500),
        worn(4, false, 1, 1_058_000),
        cell(4, ONYX, 1).times(90, 0).fill(),
        worn(4, false, 1, 1_058_000),
        Advance(33),
        // The least a power says.
        worn(4, false, 30, 9_999),
        worn(4, false, 30, 9_999),
        worn(4, false, 30, 10_000),
    ]);
    steps
}

#[test]
fn a_text_stays_on_one_line_inside_its_cell() {
    the_same(&SIZES, lines);
}

/// Round the crosshair, where a charge goes that has no cell.
fn strip_and_crosshair(screen: (u32, u32)) -> Vec<Region> {
    let mut regions = strip(screen);
    regions.push(hud_area(screen, (Middle(-60.), 120.), (Middle(-60.), 120.)));
    regions
}

/// Keys with a hold charge on the cell they will use, and flash.
fn holds() -> Vec<Step> {
    let mut steps = alive();
    steps.extend([
        fill(0, MEDKIT, 2),
        fill(1, GRENADE, 1),
        fill(3, SPRING, 1),
        Advance(33),
    ]);
    for (place, last) in [(0, 1000), (3, 0), (1, 1000)] {
        for permille in [1, 90, 333, 500, 742, 999, last] {
            steps.push(held(place, permille));
            steps.extend(wait(2));
        }
        // The flash goes by itself.
        steps.push(held(6, 0));
        steps.extend(wait(4));
    }
    steps.extend(wait(20));
    steps.extend([
        // Another press takes the flash's place, on another cell.
        held(0, 1000),
        Advance(33),
        held(1, 40),
        Advance(33),
        // The crosshair's, and one for a cell without an item, which goes
        // round the crosshair too.
        held(6, 700),
        held(2, 700),
        held(1, 1000),
        Advance(33),
        held(6, 700),
        Advance(33),
        held(1, 1000),
        // The hold used up what it was for: it flashes on where it was.
        cleared(1),
    ]);
    steps.extend(wait(7));
    steps.extend([held(3, 1000), Advance(33), cleared(3)]);
    steps.extend(wait(20));
    steps
}

#[test]
fn a_held_key_charges_on_the_cell_it_will_use() {
    let outcome = compare::against_panels_without(
        Movie::Hud,
        // The use prompt, not written yet, lies over the crosshair.
        &["contextInfo"],
        &SIZES,
        strip_and_crosshair,
        compare::silent,
        holds,
    );
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, SIZES.len() * holds().len());
}
