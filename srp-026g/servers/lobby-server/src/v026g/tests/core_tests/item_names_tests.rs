//! Equipment's and loadouts' names (`item_names`, `docs/notes/item-names.md`):
//! a rename's answer, the sign-in's names, a weapon sold, the names of the
//! kits another player looks at, before its `93`, and the loadouts'.

use session::v026g::items_rules::is_weapon;
use survarium::v026g::lobby::GEAR_BY_PLACE;
use session::v026g::item_names::Renamable;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::item_names::{LOADOUT_NAMES, OWN_NAMES, VIEWED_NAMES, viewed_place};

use super::*;

/// The rows of each `91` of names at `place` the client took, in order.
fn names_at(decoded: &[Decoded], place: u32) -> Vec<Vec<(String, u32)>> {
    decoded
        .iter()
        .filter_map(|message| match message {
            Decoded::EloList(rows) if rows.first().is_some_and(|row| row.1 == place) => {
                Some(rows.iter().map(|row| (row.0.clone(), row.1)).collect())
            }
            _ => None,
        })
        .collect()
}

/// The account's weapons, by item id.
fn weapons(world: &World, index: usize) -> Vec<u32> {
    world
        .account(index)
        .inventory
        .iter()
        .filter(|item| is_weapon(item.dict_id))
        .map(|item| item.item_id)
        .collect()
}

#[test]
fn a_rename_is_answered_with_the_names_and_kept_over_a_relog() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    // The sign-in: no names yet, a reset.
    assert!(names_at(&world.take(alice), OWN_NAMES).contains(&vec![("N1;0;0;1".into(), OWN_NAMES)]));
    let guns = weapons(&world, alice);
    let (pkp, other) = (guns[0], guns[1]);

    // Two weapons take the same name (a tag); each rename is answered.
    world.ask(alice, request::rename_item(pkp, " feather "));
    world.ask(alice, request::rename_item(other, "перо"));
    let answers = names_at(&world.take(alice), OWN_NAMES);
    assert_eq!(
        answers,
        [
            vec![("N1;1;0;1".into(), OWN_NAMES), ("feather".into(), pkp)],
            vec![("N1;1;0;1".into(), OWN_NAMES), ("feather".into(), pkp), ("перо".into(), other)],
        ]
    );
    // A refusal (no such item, a stack) is answered with the names as
    // they are (the movie takes its guess back), then says why in the
    // lobby's message box (`84 49`).
    let ammo = world
        .account(alice)
        .inventory
        .iter()
        .find(|item| Dictionary::shared().is_stack(item.dict_id))
        .unwrap()
        .item_id;
    world.ask(alice, request::rename_item(ammo, "x"));
    world.ask(alice, request::rename_item(9999, "x"));
    let decoded = world.take(alice);
    let refused = names_at(&decoded, OWN_NAMES);
    assert_eq!(refused.len(), 2);
    assert_eq!(refused[0], answers[1]);
    let boxes: Vec<(u8, &str)> = decoded
        .iter()
        .filter_map(|message| match message {
            Decoded::Denied { op, text } => Some((*op, text.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(boxes, [(0x49, "st_srp_item_rename_refused"); 2]);
    let last_names = decoded
        .iter()
        .rposition(|message| matches!(message, Decoded::EloList(rows) if rows[0].1 == OWN_NAMES))
        .unwrap();
    assert!(matches!(decoded.last(), Some(Decoded::Denied { .. })) && last_names < decoded.len() - 1);
    assert!(world.account(alice).item_names.get(ammo).is_none());

    // A relog: the names come with the sign-in.
    let ids = world.ids[alice];
    let again = world.connect_session((ids.0, world.new_session(ids.0)));
    let signed_in = names_at(&world.take(again), OWN_NAMES);
    assert_eq!(
        signed_in,
        [vec![("N1;0;0;1".into(), OWN_NAMES), ("feather".into(), pkp), ("перо".into(), other)]]
    );

    // An empty name: the stock name again.
    world.ask(again, request::rename_item(other, ""));
    assert_eq!(
        names_at(&world.take(again), OWN_NAMES),
        [vec![("N1;1;0;1".into(), OWN_NAMES), ("feather".into(), pkp)]]
    );
}

/// A weapon named and sold: the names come without it, unasked.
#[test]
fn a_named_weapon_sold_takes_its_name_with_it() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let gun = *weapons(&world, alice).last().unwrap();
    world.ask(alice, request::rename_item(gun, "feather"));
    world.take(alice);
    world.ask(alice, request::sell(gun, 1));
    let pushed = names_at(&world.take(alice), OWN_NAMES);
    assert_eq!(pushed, [vec![("N1;2;0;1".into(), OWN_NAMES)]]);
}

/// Bob looks at Alice's kits: the names of her named weapons in them, by kit
/// and slot, right before the `93`; a weapon named but in no kit is not in it.
#[test]
fn another_player_sees_the_names_of_the_weapons_in_the_kits() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    world.account(alice).rating = 5000;
    let bob = world.connect("Bob");
    let (kit_index, slot, worn) = {
        let account = world.account(alice);
        account
            .kits
            .iter()
            .enumerate()
            .find_map(|(k, kit)| {
                kit.slots.iter().enumerate().find_map(|(s, held)| {
                    let held = held.as_ref()?;
                    let item = account.item(held.item_id)?;
                    is_weapon(item.dict_id).then_some((k, s, held.item_id))
                })
            })
            .expect("a weapon in a kit")
    };
    let loose = weapons(&world, alice).into_iter().find(|id| *id != worn).unwrap();
    world.ask(alice, request::rename_item(worn, "feather"));
    world.ask(alice, request::rename_item(loose, "spare"));
    world.take(alice);

    world.ask(bob, request::ranking(0, 10));
    world.take(bob);
    world.ask(bob, request::player_details(GEAR_BY_PLACE, 1));
    let decoded = world.take(bob);
    let viewed = names_at(&decoded, VIEWED_NAMES);
    assert_eq!(
        viewed,
        [vec![("N2;0;1".into(), VIEWED_NAMES), ("feather".into(), viewed_place(kit_index, slot))]]
    );
    let names = decoded
        .iter()
        .position(|message| matches!(message, Decoded::EloList(rows) if rows[0].1 == VIEWED_NAMES))
        .unwrap();
    let details = decoded
        .iter()
        .position(|message| matches!(message, Decoded::PlayerDetails { .. }))
        .unwrap();
    assert!(names < details, "the names come before the kits");
    world.assert_clean();
}

/// A piece of armour takes a name as a weapon does, and another player sees
/// it in the kits.
#[test]
fn armour_is_named_as_weapons_are() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    world.take(alice);
    let vest_dict = Dictionary::shared()
        .items
        .iter()
        .find(|item| Renamable::of(item) == Some(Renamable::BodyArmour))
        .unwrap()
        .dict_id;
    let vest = world.account(alice).add_item(vest_dict, 1_000_000);
    world.ask(alice, request::rename_item(vest, "Lucky vest"));
    let decoded = world.take(alice);
    assert_eq!(
        names_at(&decoded, OWN_NAMES),
        [vec![("N1;1;0;1".into(), OWN_NAMES), ("Lucky vest".into(), vest)]]
    );
    assert!(!decoded.iter().any(|message| matches!(message, Decoded::Denied { .. })));
}

/// A loadout's rename is answered with the loadouts' names, kept over a
/// relog; an empty name is "Loadout N" again.
#[test]
fn a_loadout_rename_is_answered_and_kept_over_a_relog() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    // The sign-in: no loadout named, a reset.
    assert_eq!(names_at(&world.take(alice), LOADOUT_NAMES), [vec![("N3;0;0;1".into(), LOADOUT_NAMES)]]);
    world.ask(alice, request::rename_loadout(2, " Snipers "));
    world.ask(alice, request::rename_loadout(5, "Bots"));
    assert_eq!(
        names_at(&world.take(alice), LOADOUT_NAMES),
        [
            vec![("N3;1;0;1".into(), LOADOUT_NAMES), ("Snipers".into(), 2)],
            vec![("N3;1;0;1".into(), LOADOUT_NAMES), ("Snipers".into(), 2), ("Bots".into(), 5)],
        ]
    );
    let ids = world.ids[alice];
    let again = world.connect_session((ids.0, world.new_session(ids.0)));
    assert_eq!(
        names_at(&world.take(again), LOADOUT_NAMES),
        [vec![("N3;0;0;1".into(), LOADOUT_NAMES), ("Snipers".into(), 2), ("Bots".into(), 5)]]
    );
    world.ask(again, request::rename_loadout(2, ""));
    assert_eq!(
        names_at(&world.take(again), LOADOUT_NAMES),
        [vec![("N3;1;0;1".into(), LOADOUT_NAMES), ("Bots".into(), 5)]]
    );
    // The movie's ask (started anew): both lists, as at a sign-in.
    world.ask(again, request::ranking(OWN_NAMES, 1));
    let decoded = world.take(again);
    assert_eq!(names_at(&decoded, LOADOUT_NAMES), [vec![("N3;0;0;1".into(), LOADOUT_NAMES), ("Bots".into(), 5)]]);
    assert_eq!(names_at(&decoded, OWN_NAMES).len(), 1);
}
