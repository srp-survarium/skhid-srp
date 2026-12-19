//! Kit presets (`presets`, `docs/notes/presets.md`): the Character panel's
//! list and its choice of the active preset, which the kits are (every kit
//! change is the active preset's), and a room join that offers a preset
//! ("Enter anyway" / "Exit" or "Switch and enter"), "Switch and enter"
//! choosing it before the join.

use session::v026g::{matchmaking, quests};
use survarium::v026g::lobby::presets::{PERK_BASE, PRESET_CHOOSE_BASE, PRESETS_FIRST, SKILL_BUILD_BASE, SKILL_ICON_BASE};
use survarium::v026g::lobby::rooms::{
    ROOM_JOIN_BASE, ROOM_LEAVE, ROOM_MEMBERS_BASE, ROOM_OFFER_BASE, ROOM_PIN_BASE, ROOM_PLAY,
    ROOM_PRESET_BASE, ROOM_QUEUE_BASE, ROOM_STATE, ROOMS_LIST, RoomSpec,
};

use super::pvb_tests::with_gear;
use super::rooms_tests::{create, rows, spec};
use super::*;

/// What a `3B` at `start` is answered with, through the client: the names
/// of the rows of each `91`, and every message.
fn asked(world: &mut World, index: usize, start: u32) -> (Vec<Vec<String>>, Vec<Decoded>) {
    // Earlier answers (`rows` hands its request to the lobby directly)
    // reach the client first.
    world.settle();
    world.take(index);
    world.ask(index, request::ranking(start, 1));
    let decoded = world.take(index);
    let lists = decoded
        .iter()
        .filter_map(|message| match message {
            Decoded::EloList(rows) => Some(rows.iter().map(|row| row.0.clone()).collect()),
            _ => None,
        })
        .collect();
    (lists, decoded)
}

/// The header of the presets' list a choice of `preset` is answered with.
fn choose(world: &mut World, index: usize, preset: u8) -> Vec<String> {
    let (lists, _) = asked(world, index, PRESET_CHOOSE_BASE + u32::from(preset));
    lists[0].clone()
}

/// The kits worn kept as preset `preset` too, then that one chosen: the
/// kits stay as they are (an empty preset would start empty).
fn copied_into(world: &mut World, index: usize, preset: u8) {
    world.change(index, |account| {
        account.presets[usize::from(preset - 1)] = session::v026g::presets::snapshot(account);
    });
    choose(world, index, preset);
}

/// The `U;` rows of a list: every item a preset uses, with its presets (an entry's number less
/// the kits that hold the item, its bits from 5 up).
fn uses(list: &[String]) -> Vec<(u32, u8)> {
    list.iter()
        .filter_map(|row| row.strip_prefix("U;"))
        .flat_map(|row| row.split(','))
        .map(|entry| {
            let (item, uses) = entry.split_once(':').unwrap();
            (item.parse().unwrap(), uses.parse::<u8>().unwrap() & 31)
        })
        .collect()
}

fn gear(world: &World, index: usize) -> u8 {
    matchmaking::gear_level(&world.account(index), quests::now())
}

fn sent_account(decoded: &[Decoded]) -> bool {
    decoded
        .iter()
        .any(|message| matches!(message, Decoded::Account(_)))
}

fn kits(world: &World, index: usize) -> Vec<[Option<session::v026g::account::KitSlot>; 23]> {
    world
        .account(index)
        .kits
        .iter()
        .map(|kit| kit.slots)
        .collect()
}

#[test]
fn the_title_lists_the_presets_and_chooses_the_active_one() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let (pistol, rounds) = {
        let account = world.account(alice);
        (
            account.kits[0].slots[7].unwrap().item_id,
            account.kits[0].slots[8].unwrap().item_id,
        )
    };
    // Preset 1 active: the starter kit, level 0; the others empty. The
    // items preset 1 uses follow, for the sale's question.
    let (lists, _) = asked(&mut world, alice, PRESETS_FIRST);
    assert_eq!(
        lists[0][..6],
        [
            "P2;L;0;0;1;0;-1",
            "1;1;0;1",
            "2;0;-1;1",
            "3;0;-1;1",
            "4;0;-1;1",
            "5;0;-1;1"
        ]
    );
    assert_eq!(uses(&lists[0]), [(pistol, 1), (rounds, 1)]);
    let starter = kits(&world, alice);
    let inventory = world.account(alice).inventory.clone();

    // An empty preset chosen starts empty (the owner's of 2026-10-23): the
    // kits emptied, every item still owned as it was, preset 1 keeps them.
    let (lists, decoded) = asked(&mut world, alice, PRESET_CHOOSE_BASE + 2);
    assert_eq!(
        lists[0][..6],
        [
            "P2;L;1;2;2;16;-1",
            "1;1;0;1",
            "2;0;-1;1",
            "3;0;-1;1",
            "4;0;-1;1",
            "5;0;-1;1"
        ]
    );
    assert_eq!(uses(&lists[0]), [(pistol, 1), (rounds, 1)]);
    assert!(sent_account(&decoded));
    assert!(kits(&world, alice).iter().flatten().all(Option::is_none));
    assert_eq!(world.account(alice).inventory, inventory);
    // Chosen again: nothing changes.
    let before = world.account(alice).clone();
    assert_eq!(choose(&mut world, alice, 2)[0], "P2;L;1;2;2;16;-1");
    assert_eq!(*world.account(alice), before);

    // Back to 1: the starter exactly. Then a copy of it as preset 2, changed
    // there (as a match's results change an account): its level follows,
    // preset 1 stays as it was left.
    assert_eq!(choose(&mut world, alice, 1)[0], "P2;L;1;1;1;0;-1");
    assert_eq!(kits(&world, alice), starter);
    copied_into(&mut world, alice, 2);
    with_gear(&mut world, alice, 5);
    let geared = kits(&world, alice);
    let inventory = world.account(alice).inventory.clone();
    let (lists, _) = asked(&mut world, alice, PRESETS_FIRST);
    assert_eq!(lists[0][..3], ["P2;L;0;0;2;0;-1", "1;1;0;1", "2;1;5;1"]);
    let ammo = world.account(alice).kits[0].slots[9].unwrap().item_id;
    // By item id: the 5.45 round's (dict 7) before the pistol's (dict 50).
    assert_eq!(uses(&lists[0]), [(pistol, 3), (ammo, 2), (rounds, 3)]);

    // Back to 1, then 2: each its own kits, nothing bought, sold or made.
    assert_eq!(choose(&mut world, alice, 1)[0], "P2;L;1;1;1;0;-1");
    assert_eq!(kits(&world, alice), starter);
    assert_eq!(gear(&world, alice), 0);
    choose(&mut world, alice, 2);
    assert_eq!(kits(&world, alice), geared);
    assert_eq!(gear(&world, alice), 5);
    assert_eq!(world.account(alice).inventory, inventory);
    world.assert_clean();
}

/// Play with the kits of an empty preset (nothing worn): today's refusal,
/// no weapon, and no kit given.
#[test]
fn play_with_an_empty_preset_is_refused() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    choose(&mut world, alice, 3);
    world.settle();
    world.take(alice);
    let before = world.account(alice).clone();
    world.ask(alice, request::play(1));
    let decoded = world.take(alice);
    assert!(
        decoded.iter().any(|message| matches!(
            message,
            Decoded::Denied { text, .. } if text == "st_profile_check_failed_weapon"
        )),
        "{decoded:?}"
    );
    assert_eq!(*world.account(alice), before);
    assert_eq!(gear(&world, alice), 0);
}

/// A move of the lobby (`46 00`) in the active preset is kept with it: away
/// and back, the kits are as the move left them.
#[test]
fn a_move_in_the_kits_is_the_active_presets() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    copied_into(&mut world, alice, 2);
    let (pistol, tt33) = {
        let account = world.account(alice);
        let pistol = account.kits[0].slots[7].unwrap().item_id;
        (pistol, account.item(pistol).unwrap().dict_id)
    };
    world.ask(
        alice,
        request::move_item(1, pistol, tt33, 7, INVENTORY_SLOT, 1),
    );
    assert_eq!(world.account(alice).kits[0].slots[7], None);
    let moved = kits(&world, alice);
    choose(&mut world, alice, 1);
    assert!(world.account(alice).kits[0].slots[7].is_some());
    choose(&mut world, alice, 2);
    assert_eq!(kits(&world, alice), moved);
    world.assert_clean();
}

/// A sold item's slot is just empty when its preset is chosen: no count of
/// it in the list, nothing else said (the owner's of 2026-10-23). Before
/// the sale, the list said preset 2 used the pistol (the lobby asks then).
#[test]
fn a_sold_item_leaves_its_slot_empty_and_nothing_is_said() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    // Preset 2 the starter too; preset 1 sells the pistol.
    copied_into(&mut world, alice, 2);
    choose(&mut world, alice, 1);
    let pistol = world.account(alice).kits[0].slots[7].unwrap().item_id;
    let (lists, _) = asked(&mut world, alice, PRESETS_FIRST);
    assert!(uses(&lists[0]).contains(&(pistol, 3)));
    world.ask(alice, request::sell(pistol, 1));
    assert!(world.account(alice).item(pistol).is_none());
    let silver = world.account(alice).generic_money;
    let (lists, decoded) = asked(&mut world, alice, PRESET_CHOOSE_BASE + 2);
    // Preset 2 now can not play (no weapon); the header is a plain choice.
    assert_eq!(lists[0][..3], ["P2;L;1;2;2;16;-1", "1;1;-1;1", "2;1;-1;1"]);
    assert!(!uses(&lists[0]).iter().any(|(item, _)| *item == pistol));
    assert!(
        !decoded
            .iter()
            .any(|message| matches!(message, Decoded::Denied { .. })),
        "{decoded:?}"
    );
    assert_eq!(world.account(alice).kits[0].slots[7], None);
    assert_eq!(world.account(alice).generic_money, silver);
}

#[test]
fn gear_over_the_max_level_offers_the_highest_preset_that_fits() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let key = create(
        &mut world,
        alice,
        RoomSpec {
            max_level: 3,
            ..spec(8)
        },
        None,
    );
    // Bob: preset 1 his starter kit (level 0); he plays preset 2, level 5.
    copied_into(&mut world, bob, 2);
    with_gear(&mut world, bob, 5);
    assert_eq!(
        rows(&mut world, bob, ROOM_OFFER_BASE + key, 1),
        [format!("S1;O;{key};2;1;0;5;3;0")]
    );
    // "Exit": nothing asked; the join itself is refused as before.
    assert_eq!(
        rows(&mut world, bob, ROOM_JOIN_BASE + key, 1),
        ["S1;N;12;0;0"]
    );
    // "Switch and enter": preset 1 active, then the join.
    let (lists, decoded) = asked(&mut world, bob, ROOM_PRESET_BASE + key);
    assert!(sent_account(&decoded));
    assert_eq!(lists[0][0], "P2;L;1;1;1;0;-1");
    let state = &lists[1];
    assert!(state[0].starts_with(&format!("S1;R;{key};")), "{state:?}");
    assert_eq!(gear(&world, bob), 0);
    world.assert_clean();
}

#[test]
fn a_room_allowing_more_than_the_kits_offers_a_higher_preset() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let carol = world.connect("Carol");
    let frank = world.connect("Frank");
    let key = create(
        &mut world,
        alice,
        RoomSpec {
            max_level: 10,
            ..spec(8)
        },
        None,
    );
    let open = create(&mut world, frank, spec(8), None);
    // Carol made preset 3 of level 2, and plays preset 1, her starter.
    copied_into(&mut world, carol, 3);
    with_gear(&mut world, carol, 9);
    choose(&mut world, carol, 1);
    assert_eq!(gear(&world, carol), 0);
    assert_eq!(
        rows(&mut world, carol, ROOM_OFFER_BASE + key, 1),
        [format!("S1;O;{key};1;3;9;0;10;0")]
    );
    // A room of any max level offers nothing.
    assert_eq!(
        rows(&mut world, carol, ROOM_OFFER_BASE + open, 1),
        [format!("S1;O;{open};0;0;0;0;0;0")]
    );
    // "Enter anyway": the plain join, the kits as they are.
    let state = rows(&mut world, carol, ROOM_JOIN_BASE + key, 1);
    assert!(state[0].starts_with(&format!("S1;R;{key};")), "{state:?}");
    assert_eq!(gear(&world, carol), 0);
}

/// A private room has no max level (the owner's of 2026-10-26): its join
/// offers no preset for the gear, over its window's max level or under it,
/// and goes in with the kits as they are.
#[test]
fn a_private_room_offers_no_preset_for_the_gear() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let carol = world.connect("Carol");
    let key = create(
        &mut world,
        alice,
        RoomSpec {
            max_level: 3,
            ..spec(8)
        },
        Some(1234),
    );
    // Bob plays preset 2, level 5 (over the window's 3); preset 1 is his
    // starter kit.
    copied_into(&mut world, bob, 2);
    with_gear(&mut world, bob, 5);
    assert_eq!(
        rows(&mut world, bob, ROOM_OFFER_BASE + key, 1),
        [format!("S1;O;{key};0;0;0;5;0;0")]
    );
    // Carol made preset 3 of level 5 and plays her starter: nothing higher.
    copied_into(&mut world, carol, 3);
    with_gear(&mut world, carol, 5);
    choose(&mut world, carol, 1);
    assert_eq!(
        rows(&mut world, carol, ROOM_OFFER_BASE + key, 1),
        [format!("S1;O;{key};0;0;0;0;0;0")]
    );
    rows(&mut world, bob, ROOM_PIN_BASE + 1234, 1);
    let state = rows(&mut world, bob, ROOM_JOIN_BASE + key, 1);
    assert!(state[0].starts_with(&format!("S1;R;{key};")), "{state:?}");
    assert_eq!(gear(&world, bob), 5);
}

#[test]
fn no_preset_that_fits_keeps_the_refusal() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let dave = world.connect("Dave");
    let key = create(
        &mut world,
        alice,
        RoomSpec {
            max_level: 3,
            ..spec(8)
        },
        None,
    );
    // Only presets over the max: the active one, level 5.
    with_gear(&mut world, dave, 5);
    assert_eq!(
        rows(&mut world, dave, ROOM_OFFER_BASE + key, 1),
        [format!("S1;O;{key};0;0;0;5;3;0")]
    );
    assert_eq!(
        rows(&mut world, dave, ROOM_JOIN_BASE + key, 1),
        ["S1;N;12;0;0"]
    );
    // "Switch and enter" while its game is on its way to a match: nothing
    // changes, no join (code 14).
    let addr = world.clients[dave].0;
    world.core.player_mut(addr).unwrap().in_match = Some(1);
    let before = world.account(dave).clone();
    let (lists, decoded) = asked(&mut world, dave, ROOM_PRESET_BASE + 100_000 + key);
    assert_eq!(lists, [["S1;N;14;0;0"]]);
    assert!(!sent_account(&decoded));
    assert_eq!(*world.account(dave), before);
    world.core.player_mut(addr).unwrap().in_match = None;
    assert_eq!(rows(&mut world, dave, ROOM_STATE, 1), ["S1;N;0;0;0"]);
}

#[test]
fn play_offers_a_preset_for_the_room_it_would_take() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let erin = world.connect("Erin");
    let key = create(
        &mut world,
        alice,
        RoomSpec {
            max_level: 10,
            ..spec(8)
        },
        None,
    );
    // Erin: preset 2 of level 2; she plays preset 1, her starter.
    copied_into(&mut world, erin, 2);
    with_gear(&mut world, erin, 9);
    choose(&mut world, erin, 1);
    assert_eq!(
        rows(&mut world, erin, ROOM_OFFER_BASE, 1),
        [format!("S1;O;{key};1;2;9;0;10;0")]
    );
    // "Switch and enter": preset 2 active, then Play, which takes that room.
    let (lists, _) = asked(&mut world, erin, ROOM_PRESET_BASE + 100_000);
    assert_eq!(lists[0][0], "P2;L;1;2;2;0;-1");
    assert!(
        lists[1][0].starts_with(&format!("S1;R;{key};")),
        "{lists:?}"
    );
    assert_eq!(gear(&world, erin), 9);
    // In a room: Play offers nothing.
    assert_eq!(
        rows(&mut world, erin, ROOM_OFFER_BASE, 1),
        ["S1;O;0;0;0;0;9;0;0"]
    );
}

/// The review's case: preset 2's kit 1 is empty and its kit 2 plays; the
/// popup offers it and "Switch and enter" plays kit 2, so the member is fit
/// for the room's match (not taken out at its start).
#[test]
fn switch_and_enter_plays_a_kit_of_the_preset_that_can_play() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let key = create(
        &mut world,
        alice,
        RoomSpec {
            max_level: 3,
            ..spec(8)
        },
        None,
    );
    // Preset 2: kit 1 empty, the starter pistol and rounds in kit 2.
    copied_into(&mut world, bob, 2);
    world.change(bob, |account| {
        let starter = account.kits[0].slots;
        account.kits[0].slots = [None; 23];
        account.kits[1].slots[7] = starter[7];
        account.kits[1].slots[8] = starter[8];
    });
    // Preset 1 plays kit 1, level 5.
    choose(&mut world, bob, 1);
    with_gear(&mut world, bob, 5);
    assert_eq!(world.account(bob).active_kit, 1);
    assert_eq!(
        rows(&mut world, bob, ROOM_OFFER_BASE + key, 1),
        [format!("S1;O;{key};2;2;0;5;3;0")]
    );
    let (lists, _) = asked(&mut world, bob, ROOM_PRESET_BASE + 100_000 + key);
    assert_eq!(lists[0][0], "P2;L;1;2;2;0;-1");
    assert!(
        lists[1][0].starts_with(&format!("S1;R;{key};")),
        "{lists:?}"
    );
    assert_eq!(world.account(bob).active_kit, 2);
    // Bob's row in the room: fit to play (`P;<i>;<gear>;<owner>;<me>;
    // <in match>;<fit>;...`).
    let me = lists[1]
        .iter()
        .find(|row| row.starts_with("P;") && row.split(';').nth(4) == Some("1"))
        .unwrap()
        .clone();
    assert_eq!(me.split(';').nth(6), Some("0"), "{me}");
    world.assert_clean();
}

/// Every room entry refuses a kit that can not play (an empty loadout), at
/// the door, silently for the player (code 15, which the movie does not
/// show; it greys the buttons by the list's `playable`): Play with no open
/// room and with one, the list's Join, a full room's queue (a friend's
/// "Join room" is one of the two) and a join with a PIN. No room is made or
/// joined, nothing changes on the account.
#[test]
fn every_room_entry_refuses_kits_that_can_not_play() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    choose(&mut world, bob, 4);
    let (lists, _) = asked(&mut world, bob, PRESETS_FIRST);
    assert_eq!(lists[0][0], "P2;L;0;0;4;16;-1");
    let before = world.account(bob).clone();
    let refused = ["S1;N;15;0;0"];

    // Play, no open room: none made.
    assert_eq!(rows(&mut world, bob, ROOM_PLAY, 1), refused);
    assert_eq!(rows(&mut world, alice, ROOMS_LIST, 1).len(), 1);
    // Play with an open room, the list's Join, a PIN's join.
    let open = create(&mut world, alice, spec(8), None);
    assert_eq!(rows(&mut world, bob, ROOM_PLAY, 1), refused);
    assert_eq!(rows(&mut world, bob, ROOM_JOIN_BASE + open, 1), refused);
    let carol = world.connect("Carol");
    let closed = create(&mut world, carol, spec(8), Some(1234));
    rows(&mut world, bob, ROOM_PIN_BASE + 1234, 1);
    assert_eq!(rows(&mut world, bob, ROOM_JOIN_BASE + closed, 1), refused);
    // A full room's queue (a friend's room joins by Join or by it).
    let dave = world.connect("Dave");
    let full = create(&mut world, dave, RoomSpec { size: 1, ..spec(1) }, None);
    let erin = world.connect("Erin");
    rows(&mut world, erin, ROOM_JOIN_BASE + full, 1);
    assert_eq!(rows(&mut world, bob, ROOM_QUEUE_BASE + full, 1), refused);

    assert_eq!(*world.account(bob), before);
    for room in [open, closed, full] {
        let members = rows(&mut world, alice, ROOM_MEMBERS_BASE + room, 1);
        assert!(
            !members.iter().any(|row| row.contains("Bob")),
            "{members:?}"
        );
    }
    world.assert_clean();
}

/// Kits that can not play and another loadout that can: the join popup
/// offers it ("Exit" / "Switch and enter", kind 3), any max level too, and
/// "Switch and enter" joins with it. The active loadout is never offered.
#[test]
fn kits_that_can_not_play_are_offered_a_loadout_that_can() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let key = create(&mut world, alice, spec(8), None);
    // Bob: preset 1 his starter (level 0); he plays preset 2, empty.
    choose(&mut world, bob, 2);
    assert_eq!(
        rows(&mut world, bob, ROOM_OFFER_BASE + key, 1),
        [format!("S1;O;{key};3;1;0;0;0;0")]
    );
    let (lists, _) = asked(&mut world, bob, ROOM_PRESET_BASE + key);
    assert_eq!(lists[0][0], "P2;L;1;1;1;0;-1");
    assert!(
        lists[1][0].starts_with(&format!("S1;R;{key};")),
        "{lists:?}"
    );
    // No loadout that can play: no offer, and the join is refused.
    let carol = world.connect("Carol");
    world.change(carol, |account| {
        for kit in &mut account.kits {
            kit.slots = [None; 23];
        }
    });
    assert_eq!(
        rows(&mut world, carol, ROOM_OFFER_BASE + key, 1),
        [format!("S1;O;{key};0;0;0;0;0;0")]
    );
    assert_eq!(
        rows(&mut world, carol, ROOM_JOIN_BASE + key, 1),
        ["S1;N;15;0;0"]
    );
}

/// The maintenance rule is one of the list's reasons (bit 32, with the
/// minutes): at 30 minutes, the rooms' own window (`maintenance_is_near`),
/// not at 31; the minutes come with it whenever one is planned.
#[test]
fn the_maintenance_rule_is_a_reason_at_30_minutes_not_31() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let header = |world: &mut World| {
        let (lists, _) = asked(world, alice, PRESETS_FIRST);
        lists[0][0].clone()
    };
    assert_eq!(header(&mut world), "P2;L;0;0;1;0;-1");
    world
        .core
        .store
        .set_maintenance(Some(quests::now() + 31 * 60));
    assert_eq!(header(&mut world), "P2;L;0;0;1;0;31");
    world
        .core
        .store
        .set_maintenance(Some(quests::now() + 30 * 60));
    assert_eq!(header(&mut world), "P2;L;0;0;1;32;30");
    // With kits that can not play: both reasons.
    choose(&mut world, alice, 2);
    assert_eq!(header(&mut world), "P2;L;0;0;2;48;30");
}

/// A public room of `gear`'s bracket made by Play and filled with 16: its
/// key. The others join with their starter kits (any gear may join a
/// room of a higher max level).
fn full_room(world: &mut World, label: &str, gear: u8) -> u32 {
    let first = world.connect(&format!("{label}0"));
    with_gear(world, first, gear);
    rows(world, first, ROOM_PLAY, 1);
    let key = world.core.rooms.key_of(world.ids[first].0).unwrap();
    for n in 1..16 {
        let member = world.connect(&format!("{label}{n}"));
        rows(world, member, ROOM_JOIN_BASE + key, 1);
    }
    assert!(world.core.rooms.get(key).unwrap().is_full());
    key
}

/// A public room of `gear`'s bracket made by Play, one in it: its key.
fn open_room(world: &mut World, label: &str, gear: u8) -> u32 {
    let first = world.connect(label);
    with_gear(world, first, gear);
    rows(world, first, ROOM_PLAY, 1);
    world.core.rooms.key_of(world.ids[first].0).unwrap()
}

/// Preset 2 of gear `saved`, preset 1 (active) of gear `active`.
fn two_presets(world: &mut World, index: usize, active: u8, saved: u8) {
    copied_into(world, index, 2);
    with_gear(world, index, saved);
    choose(world, index, 1);
    with_gear(world, index, active);
}

fn mixed_world() -> World {
    let mut world = super::pvb_tests::world_with(5);
    world.core.settings.pvb.bot_maps = crate::v026g::pvb::MAPS.to_vec();
    world
}

#[test]
fn play_offers_a_populated_lower_room_instead_of_an_empty_one() {
    let mut world = mixed_world();
    let low = open_room(&mut world, "Low", 5);
    let pat = world.connect("Pat");
    two_presets(&mut world, pat, 15, 5);
    assert_eq!(
        rows(&mut world, pat, ROOM_OFFER_BASE, 1),
        [format!("S1;O;{low};2;2;5;15;6;2;1")]
    );
    assert_eq!(gear(&world, pat), 15);
    rows(&mut world, pat, ROOM_PLAY, 1);
    let high = world.core.rooms.level_room(15).unwrap().key;
    assert_eq!(world.core.rooms.key_of(world.ids[pat].0), Some(high));
    assert_eq!(gear(&world, pat), 15);
    rows(&mut world, pat, ROOM_LEAVE, 1);
    asked(&mut world, pat, ROOM_PRESET_BASE + 100_000 + low);
    assert_eq!(gear(&world, pat), 5);
    assert_eq!(world.core.rooms.key_of(world.ids[pat].0), Some(low));
}

#[test]
fn no_saved_preset_still_explains_the_busy_rooms_gear_limit() {
    let mut world = mixed_world();
    let low = full_room(&mut world, "Low", 5);
    let pat = world.connect("Pat");
    with_gear(&mut world, pat, 15);
    assert_eq!(
        rows(&mut world, pat, ROOM_OFFER_BASE, 1),
        [format!("S1;O;{low};4;0;0;15;6;3;16")]
    );
    rows(&mut world, pat, ROOM_PLAY, 1);
    assert_eq!(gear(&world, pat), 15);
    assert_eq!(world.core.rooms.of(world.ids[pat].0).unwrap().max_level(), 15);
}

#[test]
fn full_alternate_room_offers_a_queue_in_both_directions() {
    for (cap, active, saved, kind) in [(15, 5, 14, 1), (6, 15, 5, 2)] {
        let mut world = mixed_world();
        let full = full_room(&mut world, "Full", cap);
        let pat = world.connect("Pat");
        two_presets(&mut world, pat, active, saved);
        assert_eq!(
            rows(&mut world, pat, ROOM_OFFER_BASE, 1),
            [format!("S1;O;{full};{kind};2;{saved};{active};{cap};3;16")]
        );
        assert_eq!(gear(&world, pat), active);
        assert_eq!(world.core.rooms.queue_place(world.ids[pat].0), None);
        asked(&mut world, pat, ROOM_PRESET_BASE + 100_000 + full);
        assert_eq!(gear(&world, pat), saved);
        assert_eq!(world.core.rooms.queue_place(world.ids[pat].0), Some((full, 1)));
    }
}

/// The owner's of 2026-10-30: Play that would queue for a full level-15
/// room offers, as a Join of it would, a level-10 room with a place and
/// the saved loadout that fits it ("Queue" or "Switch and enter").
#[test]
fn play_into_a_full_bracket_offers_a_lower_rooms_place_as_join_does() {
    let mut world = World::new();
    let high = full_room(&mut world, "High", 15);
    let low = open_room(&mut world, "Low", 5);
    let pat = world.connect("Pat");
    two_presets(&mut world, pat, 15, 10);
    // The same offer as a Join of the low room, about Play's queue.
    assert_eq!(
        rows(&mut world, pat, ROOM_OFFER_BASE + low, 1),
        [format!("S1;O;{low};2;2;10;15;10;0")]
    );
    assert_eq!(
        rows(&mut world, pat, ROOM_OFFER_BASE, 1),
        [format!("S1;O;{low};2;2;10;15;10;1")]
    );
    // "Queue": Play as before, into the high room's queue.
    rows(&mut world, pat, ROOM_PLAY, 1);
    assert_eq!(
        world.core.rooms.queue_place(world.ids[pat].0),
        Some((high, 1))
    );
    // "Switch and enter": preset 2 chosen, then Play takes the low room
    // (out of the queue).
    let (lists, _) = asked(&mut world, pat, ROOM_PRESET_BASE + 100_000);
    assert_eq!(lists[0][0], "P2;L;1;2;2;0;-1");
    assert!(
        lists[1][0].starts_with(&format!("S1;R;{low};")),
        "{lists:?}"
    );
    assert_eq!(gear(&world, pat), 10);
    assert_eq!(world.core.rooms.queue_place(world.ids[pat].0), None);
}

/// The reverse: Play that would queue for a full level-10 room offers a
/// level-15 room with a place and a saved loadout above 10 ("Queue" or
/// "Switch and enter"), Join's "higher" offer.
#[test]
fn play_into_a_full_bracket_offers_a_higher_rooms_place_as_join_does() {
    let mut world = World::new();
    full_room(&mut world, "Low", 5);
    let high = open_room(&mut world, "High", 15);
    let quin = world.connect("Quin");
    two_presets(&mut world, quin, 5, 14);
    assert_eq!(
        rows(&mut world, quin, ROOM_OFFER_BASE, 1),
        [format!("S1;O;{high};1;2;14;5;15;1")]
    );
    let (lists, _) = asked(&mut world, quin, ROOM_PRESET_BASE + 100_000);
    assert_eq!(lists[0][0], "P2;L;1;2;2;0;-1");
    assert!(
        lists[1][0].starts_with(&format!("S1;R;{high};")),
        "{lists:?}"
    );
    assert_eq!(gear(&world, quin), 14);
}

/// Where a Join of the other bracket's room offers nothing, or only a
/// loadout that keeps Play in its own bracket, Play offers nothing and
/// queues as before: a gear-5 player with no loadout above 10 (a Join
/// would let it into the level-15 room as it is; Play keeps to its
/// bracket), and none when Play would make its bracket's first room.
#[test]
fn play_offers_no_other_bracket_where_join_would_not_take_it_there() {
    let mut world = World::new();
    let low = full_room(&mut world, "Low", 5);
    let high = open_room(&mut world, "High", 15);
    let rae = world.connect("Rae");
    two_presets(&mut world, rae, 5, 9);
    // A Join of the high room offers preset 2 (level 9): Play does not.
    assert_eq!(
        rows(&mut world, rae, ROOM_OFFER_BASE + high, 1),
        [format!("S1;O;{high};1;2;9;5;15;0")]
    );
    assert_eq!(
        rows(&mut world, rae, ROOM_OFFER_BASE, 1),
        ["S1;O;0;0;0;0;5;0;0"]
    );
    rows(&mut world, rae, ROOM_PLAY, 1);
    assert_eq!(
        world.core.rooms.queue_place(world.ids[rae].0),
        Some((low, 1))
    );
    // No room of its bracket at all: Play makes one, nothing offered.
    let mut world = World::new();
    open_room(&mut world, "Low", 5);
    let sam = world.connect("Sam");
    two_presets(&mut world, sam, 15, 10);
    assert_eq!(
        rows(&mut world, sam, ROOM_OFFER_BASE, 1),
        ["S1;O;0;0;0;0;15;0;0"]
    );
}

/// The owner's of 2026-11-01: a full room's Queue offers what a Join of
/// that room would. A full level-15 room, a gear-10 player with a level-15
/// loadout: Join's "higher" offer. "Queue" keeps the queue as it is;
/// "Switch and enter" chooses the loadout, then queues (its place kept),
/// and the player goes in with it when a place frees.
#[test]
fn a_full_rooms_queue_offers_a_preset_as_join_does() {
    let mut world = World::new();
    let high = full_room(&mut world, "High", 15);
    let pat = world.connect("Pat");
    two_presets(&mut world, pat, 10, 15);
    assert_eq!(
        rows(&mut world, pat, ROOM_OFFER_BASE + high, 1),
        [format!("S1;O;{high};1;2;15;10;15;0")]
    );
    // "Queue": the queue, the kits as they are.
    assert_eq!(
        rows(&mut world, pat, ROOM_QUEUE_BASE + high, 1),
        [format!("S1;N;0;{high};1")]
    );
    assert_eq!(gear(&world, pat), 10);
    // "Switch and enter": preset 2 chosen, the same place in the queue.
    let (lists, _) = asked(&mut world, pat, ROOM_PRESET_BASE + 100_000 + high);
    assert_eq!(lists[0][0], "P2;L;1;2;2;0;-1");
    assert_eq!(lists[1], [format!("S1;N;0;{high};1")]);
    assert_eq!(gear(&world, pat), 15);
    // Straight from the offer, not queued first: behind Pat.
    let quin = world.connect("Quin");
    two_presets(&mut world, quin, 10, 15);
    let (lists, _) = asked(&mut world, quin, ROOM_PRESET_BASE + 100_000 + high);
    assert_eq!(lists[0][0], "P2;L;1;2;2;0;-1");
    assert_eq!(lists[1], [format!("S1;N;0;{high};2")]);
    // A place frees: Pat goes in with the loadout chosen.
    let first = world.core.rooms.get(high).unwrap().members[0];
    let member = world.ids.iter().position(|id| id.0 == first).unwrap();
    rows(&mut world, member, ROOM_LEAVE, 1);
    world.advance(Duration::from_secs(1));
    assert_eq!(world.core.rooms.key_of(world.ids[pat].0), Some(high));
    assert_eq!(gear(&world, pat), 15);
    assert_eq!(
        world.core.rooms.queue_place(world.ids[quin].0),
        Some((high, 1))
    );
}

/// A full room's Queue offers nothing where a Join would offer nothing (no
/// saved loadout above the gear): the queue as before.
#[test]
fn a_full_rooms_queue_offers_nothing_where_join_would_not() {
    let mut world = World::new();
    let high = full_room(&mut world, "High", 15);
    let rae = world.connect("Rae");
    two_presets(&mut world, rae, 10, 5);
    let offer = rows(&mut world, rae, ROOM_OFFER_BASE + high, 1);
    assert_eq!(offer[0].split(';').nth(3), Some("0"), "{offer:?}");
    assert_eq!(
        rows(&mut world, rae, ROOM_QUEUE_BASE + high, 1),
        [format!("S1;N;0;{high};1")]
    );
}

/// A perk's slot (`artefact-skills.md`, `medical-skills.md`): a click asks for a kit's slot as
/// the perk's or the one it replaced, answered with the account (the kit's new slots) and the
/// list, whose `K` row says every kit's choice of each perk; without the skill nothing changes
/// and the row says none.
#[test]
fn a_kit_takes_or_declines_a_perks_slot() {
    use session::v026g::account::{ARTIFACT_CONTAINER, DEEP_POCKETS, KitPerks, PerkSlot, SlotPerk};
    let mut world = World::new();
    let alice = world.connect("Alice");
    let k_row = |list: &[String]| list.iter().find(|row| row.starts_with("K;")).cloned();

    // Each switch's list names it (`done` 3 set or 4 refused, `preset` the request), so the
    // movie takes no other list (one it asked at an account, say) as that click's answer.
    let header = |list: &[String]| list[0].split(';').take(4).collect::<Vec<_>>().join(";");
    let (lists, decoded) = asked(&mut world, alice, PERK_BASE + 10 + 2);
    assert_eq!(k_row(&lists[0]).as_deref(), Some("K;1:0:0,2:0:0,3:0:0"));
    assert_eq!(header(&lists[0]), "P2;L;4;12");
    assert!(!sent_account(&decoded));

    world.change(alice, |account| *account.skills_mut() = vec![(ARTIFACT_CONTAINER, 1), (DEEP_POCKETS, 1)]);
    let (lists, decoded) = asked(&mut world, alice, PERK_BASE + 10 + 2);
    assert_eq!(k_row(&lists[0]).as_deref(), Some("K;1:1:1,2:2:1,3:1:1"));
    assert_eq!(header(&lists[0]), "P2;L;3;12");
    // The switch's account goes before its answer: the movie's hold ends on the answer with
    // the new pockets already counted.
    let account = decoded
        .iter()
        .position(|m| matches!(m, Decoded::Account(_)));
    let list = decoded
        .iter()
        .position(|m| matches!(m, Decoded::EloList(_)));
    assert!(account.is_some() && account < list, "{decoded:?}");
    let (lists, _) = asked(&mut world, alice, PERK_BASE + 4);
    assert_eq!(k_row(&lists[0]).as_deref(), Some("K;1:1:2,2:2:1,3:1:1"));
    assert_eq!(
        world.account(alice).kits[0].perks,
        KitPerks::ALL_TAKEN.with(SlotPerk::WeaponPocket, PerkSlot::Declined)
    );

    // Asked again: nothing to change, nothing sent but the list, which says it is so.
    let (lists, decoded) = asked(&mut world, alice, PERK_BASE + 10 + 2);
    assert!(!sent_account(&decoded));
    assert_eq!(header(&lists[0]), "P2;L;3;12");
    let (lists, _) = asked(&mut world, alice, PERK_BASE + 10 + 1);
    assert_eq!(k_row(&lists[0]).as_deref(), Some("K;1:1:2,2:1:1,3:1:1"));
}

/// The skills window's build tabs (`skill-loadouts.md`): the active loadout carries the build
/// asked; the client gets the account (the kits' modifier blocks, which a match takes as its
/// static info) and the skills (`8C`) before the list naming the request; the list carries each
/// loadout's build and each build's ranks. Refused, nothing changed, while on its way to a match.
#[test]
fn a_loadout_carries_the_skill_build_asked() {
    use survarium::v026g::skills::{BuildId, modifier_index};
    let aim = modifier_index("aim_time").unwrap();
    let mut world = World::new();
    let alice = world.connect("Alice");
    world.change(alice, |account| {
        account.exp_total = 1_000_000;
        session::v026g::rules::set_skills(account, &[(101, 5)], &[]).unwrap();
    });
    let header = |list: &[String]| list[0].split(';').take(4).collect::<Vec<_>>().join(";");
    let builds = |list: &[String]| -> Vec<String> {
        list.iter().filter(|row| row.starts_with("S;")).cloned().collect()
    };
    let kit_aim = |decoded: &[Decoded]| {
        decoded.iter().find_map(|message| match message {
            Decoded::Account(account) => Some(account.body.kits[0].modifiers[aim]),
            _ => None,
        })
    };
    let (lists, _) = asked(&mut world, alice, PRESETS_FIRST);
    assert_eq!(lists[0][1], "1;1;0;1");
    assert_eq!(builds(&lists[0]), ["S;1;0;101.5", "S;2;0;", "S;3;0;", "S;4;0;", "S;5;0;"]);
    // A build named by a skill's icon: kept, listed, nothing else sent; a skill the tree lacks is
    // refused; 0 is none chosen again.
    let (lists, decoded) = asked(&mut world, alice, SKILL_ICON_BASE + 1000 + 102);
    assert_eq!(header(&lists[0]), "P2;L;9;1");
    assert_eq!(builds(&lists[0])[0], "S;1;102;101.5");
    assert!(!sent_account(&decoded));
    let (lists, _) = asked(&mut world, alice, SKILL_ICON_BASE + 1000 + 999);
    assert_eq!(header(&lists[0]), "P2;L;10;1");
    assert_eq!(builds(&lists[0])[0], "S;1;102;101.5");
    let (lists, _) = asked(&mut world, alice, SKILL_ICON_BASE + 1000);
    assert_eq!(builds(&lists[0])[0], "S;1;0;101.5");

    let (lists, decoded) = asked(&mut world, alice, SKILL_BUILD_BASE + 2);
    assert_eq!(header(&lists[0]), "P2;L;7;2");
    assert_eq!(lists[0][1], "1;1;0;2");
    assert_eq!(world.account(alice).active_build(), BuildId::ALL[1]);
    assert_eq!(kit_aim(&decoded), Some(0.0));
    // The static info a match gives every game (late joiners and replays read the same): each
    // kit's block is the build's.
    let profile = |world: &World| crate::v026g::match_profile(&world.account(alice), 1, 0, 1_000);
    assert!(profile(&world).kits.iter().all(|kit| kit.modifiers[aim] == 0.0));
    let skills = decoded.iter().position(|m| matches!(m, Decoded::Skills { skills, .. } if skills.is_empty()));
    let list = decoded.iter().position(|m| matches!(m, Decoded::EloList(_)));
    assert!(skills.is_some() && skills < list, "{decoded:?}");

    // Back to build 1: its ranks in the kits' blocks again.
    let (lists, decoded) = asked(&mut world, alice, SKILL_BUILD_BASE + 1);
    assert_eq!(header(&lists[0]), "P2;L;7;1");
    let back = kit_aim(&decoded).unwrap();
    assert!((back + 0.10).abs() < 1e-6, "{back}");
    assert!(profile(&world).kits.iter().all(|kit| (kit.modifiers[aim] + 0.10).abs() < 1e-6));
    // The same again: nothing to change, nothing sent but the list.
    let (lists, decoded) = asked(&mut world, alice, SKILL_BUILD_BASE + 1);
    assert_eq!(header(&lists[0]), "P2;L;7;1");
    assert!(!sent_account(&decoded));

    // On its way to a match: refused, nothing changes.
    let addr = world.clients[alice].0;
    world.core.player_mut(addr).unwrap().in_match = Some(1);
    let before = world.account(alice).clone();
    let (lists, decoded) = asked(&mut world, alice, SKILL_BUILD_BASE + 3);
    assert_eq!(header(&lists[0]), "P2;L;8;3");
    assert!(!sent_account(&decoded));
    assert_eq!(*world.account(alice), before);
    world.core.player_mut(addr).unwrap().in_match = None;

    // A loadout chosen brings its build: loadout 2 carries build 3.
    choose(&mut world, alice, 2);
    asked(&mut world, alice, SKILL_BUILD_BASE + 3);
    let (lists, decoded) = asked(&mut world, alice, PRESET_CHOOSE_BASE + 1);
    assert_eq!(lists[0][1..3], ["1;1;0;1".to_string(), "2;0;-1;3".to_string()]);
    assert!(decoded.iter().any(|m| matches!(m, Decoded::Skills { skills, .. } if *skills == [(101, 5)])));
}
