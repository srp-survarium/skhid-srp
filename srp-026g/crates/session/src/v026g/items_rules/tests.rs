//! The item rules, each answer read by the strict client model
//! (`survarium::v026g::lobby::client_model`): after the answer the client
//! must hold what the account does.

use survarium::v026g::lobby::client_model::Client;
use survarium::v026g::lobby::{self, FULL_CONDITION, ItemDescr, ServerMessage};

use super::*;
use crate::v026g::account::{KitSlot, Reroll};
use crate::v026g::wire;

fn dict(name: &str) -> u16 {
    Dictionary::shared().item_named(name).unwrap().dict_id
}

fn decal() -> u16 {
    Dictionary::shared()
        .items
        .iter()
        .find(|item| item.category == 26)
        .unwrap()
        .dict_id
}

/// An account with money and nothing but what a test adds.
/// The AK-74M's reroll price, as the server takes it from the game data.
fn ak_reroll() -> u32 {
    Modifications::shared().reroll.price(item_level(dict("ak_74m")))
}

fn rich() -> Account {
    let mut account = Account::new("Alice");
    account.generic_money = 1_000_000;
    account
}

/// A whole item of `name` with these modifications.
fn give(account: &mut Account, name: &str, modifications: &[u32]) -> u32 {
    let item_id = account.add_item(dict(name), FULL_CONDITION);
    account.item_mut(item_id).unwrap().modifications =
        modifications.iter().map(|&id| (id, false)).collect();
    item_id
}

/// A client that holds the account.
fn client_of(account: &Account) -> Client {
    let mut client = Client::signed_in();
    client
        .receive_all(&wire::after_change(account).unwrap())
        .unwrap();
    client
}

fn bytes(message: &ServerMessage) -> Vec<u8> {
    let mut out = vec![message.id_byte()];
    out.extend_from_slice(message.body());
    out
}

/// The client takes `message` and then holds the account's items, then every round.
#[track_caller]
fn takes(client: &mut Client, message: &ServerMessage, account: &Account) {
    client.receive(message).unwrap();
    let held: Vec<ItemDescr> = account
        .inventory
        .iter()
        .chain(crate::v026g::rounds::all())
        .map(wire::item_descr)
        .collect();
    let mut seen = client.inventory().to_vec();
    // The order of an item's upgrades is the client's own.
    let by_slot = |items: &mut Vec<ItemDescr>| {
        for item in items {
            item.upgrades.sort_by_key(|upgrade| upgrade.param);
        }
    };
    let mut held = held;
    by_slot(&mut held);
    by_slot(&mut seen);
    assert_eq!(seen, held);
}

#[test]
fn cosmetics_go_on_and_come_off() {
    let mut account = rich();
    let vest = give(&mut account, "edge_torso_2", &[]);
    let other = give(&mut account, "bm_torso_1", &[]);
    let rifle = give(&mut account, "ak_74m", &[]);
    let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
    let first = account.add_item(decal(), FULL_CONDITION);
    let second = account.add_item(decal(), FULL_CONDITION);
    account.kits[0].slots[1] = None;
    let torso_slot = (0..23)
        .find(|&slot| Dictionary::shared().fits(dict("edge_torso_2"), slot))
        .unwrap();
    account.kits[0].slots[usize::from(torso_slot)] = Some(KitSlot {
        item_id: vest,
        count: 1,
    });
    let revision = account.kits[0].revision;
    let mut client = client_of(&account);

    // The camouflage into slot 3, byte for byte.
    let attached = attach_upgrade(&mut account, vest, camo, 3).unwrap();
    assert_eq!(
        attached,
        Attached {
            host_item_id: vest,
            upgrade_item_id: camo,
            slot: 3,
            value: 0,
            detach_first: false
        }
    );
    let message = lobby::permitted_upgrade_attached(vest, camo, 3, 0, false);
    let mut expected = vec![0x83, 0x46, 0x01];
    expected.extend(vest.to_le_bytes());
    expected.extend(camo.to_le_bytes());
    expected.extend([3, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(bytes(&message), expected);
    takes(&mut client, &message, &account);
    assert_eq!(
        account.item(vest).unwrap().upgrades,
        [Upgrade {
            id: camo,
            a: dict("camo_city").into(),
            value: 0,
            param: 3
        }]
    );
    // The kit that wears the vest shows another one.
    assert_eq!(account.kits[0].revision, revision + 1);
    assert_eq!(account.kits[1].revision, 1);
    // It is still an item of the inventory.
    assert!(account.item(camo).is_some());

    // Two decals; a third has no slot, and a decal is no camouflage.
    for (decal, slot) in [(first, 0), (second, 1)] {
        attach_upgrade(&mut account, vest, decal, slot).unwrap();
        let message = lobby::permitted_upgrade_attached(vest, decal, slot, 0, false);
        takes(&mut client, &message, &account);
    }
    assert_eq!(account.item(vest).unwrap().upgrades.len(), 3);
    for (upgrade, slot) in [(first, 3), (camo, 0), (first, 2), (rifle, 0)] {
        assert_eq!(
            attach_upgrade(&mut account, vest, upgrade, slot),
            Err(ItemError::Upgrade("it does not go into that slot"))
        );
    }
    // Nothing goes on a rifle, on itself, or from nowhere.
    assert!(attach_upgrade(&mut account, rifle, camo, 3).is_err());
    assert!(attach_upgrade(&mut account, vest, vest, 3).is_err());
    assert!(attach_upgrade(&mut account, vest, 999, 3).is_err());
    assert!(attach_upgrade(&mut account, 999, camo, 3).is_err());
    assert_eq!(ItemError::Upgrade("").text_key(), "st_cannot_upgrade_item");

    // A decal moved to the other slot comes off the first and takes the
    // place of the one there.
    let before_move = account.kits[0].revision;
    let moved = attach_upgrade(&mut account, vest, first, 1).unwrap();
    assert_eq!(account.kits[0].revision, before_move + 1);
    assert!(moved.detach_first);
    let message = lobby::permitted_upgrade_attached(vest, first, 1, 0, true);
    takes(&mut client, &message, &account);
    let slots: Vec<(u32, u8)> = account
        .item(vest)
        .unwrap()
        .upgrades
        .iter()
        .map(|upgrade| (upgrade.id, upgrade.param))
        .collect();
    assert_eq!(slots, [(camo, 3), (first, 1)]);
    // Placed, then moved back: its place goes with it, in the answer too.
    place_upgrade(&mut account, vest, first, 0x8130_4601_2008_6E4E).unwrap();
    let back = attach_upgrade(&mut account, vest, first, 0).unwrap();
    assert!(back.detach_first);
    assert_eq!(back.value, 0x8130_4601_2008_6E4E);
    let message = lobby::permitted_upgrade_attached(vest, first, 0, 0x8130_4601_2008_6E4E, true);
    takes(&mut client, &message, &account);
    let moved = attach_upgrade(&mut account, vest, first, 1).unwrap();
    let message = lobby::permitted_upgrade_attached(vest, first, 1, moved.value, true);
    takes(&mut client, &message, &account);
    assert_eq!(moved.value, 0x8130_4601_2008_6E4E);

    // The camouflage onto the other vest too: this one keeps it.
    let shared = attach_upgrade(&mut account, other, camo, 3).unwrap();
    assert!(!shared.detach_first);
    let message = lobby::permitted_upgrade_attached(other, camo, 3, 0, false);
    takes(&mut client, &message, &account);
    assert_eq!(account.item(vest).unwrap().upgrades.len(), 2);
    assert_eq!(account.item(other).unwrap().upgrades[0].id, camo);
    // Again into the same slot: nothing changes.
    let again = attach_upgrade(&mut account, other, camo, 3).unwrap();
    assert!(!again.detach_first);
    assert_eq!(account.item(other).unwrap().upgrades.len(), 1);

    // The decal editor's value (a vest: nothing to send).
    assert_eq!(
        place_upgrade(&mut account, vest, first, 0x0102_0304_0506_0708).unwrap(),
        Placed::Upgrade { weapon: false }
    );
    let held = |account: &Account, host: u32, upgrade: u32| {
        account
            .item(host)
            .unwrap()
            .upgrades
            .iter()
            .find(|held| held.id == upgrade)
            .copied()
    };
    assert_eq!(
        held(&account, vest, first).unwrap().value,
        0x0102_0304_0506_0708
    );
    assert!(place_upgrade(&mut account, other, first, 1).is_err());
    assert!(place_upgrade(&mut account, 999, first, 1).is_err());
    // The client wrote it itself: the next inventory agrees with it.
    client
        .receive_all(&wire::after_change(&account).unwrap())
        .unwrap();

    // Off the other vest, byte for byte; the first keeps it.
    assert_eq!(detach_upgrade(&mut account, other, camo), Ok(Detached::Off));
    let message = lobby::permitted_upgrade_detached(camo, other);
    let mut expected = vec![0x83, 0x46, 0x02];
    expected.extend(camo.to_le_bytes());
    expected.extend(other.to_le_bytes());
    assert_eq!(bytes(&message), expected);
    takes(&mut client, &message, &account);
    assert!(held(&account, vest, camo).is_some());
    assert_eq!(
        detach_upgrade(&mut account, other, camo),
        Err(ItemError::Upgrade("the cosmetic is not on that item"))
    );
    assert!(detach_upgrade(&mut account, 999, camo).is_err());

    // A cosmetic that is sold is on no item any more, and `46 02` for it
    // (Flash's on_item_sold sends it after the sale) does nothing.
    crate::v026g::rules::sell(&mut account, first, 1).unwrap();
    assert!(held(&account, vest, first).is_none());
    let before = account.clone();
    assert_eq!(
        detach_upgrade(&mut account, vest, first),
        Ok(Detached::Gone)
    );
    assert_eq!(account, before);
}

#[test]
fn one_cosmetic_is_worn_by_many_items() {
    let mut account = rich();
    let vests: Vec<u32> = ["edge_torso_2", "bm_torso_1", "edge_torso_2"]
        .into_iter()
        .map(|name| give(&mut account, name, &[]))
        .collect();
    let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
    let decal = account.add_item(decal(), FULL_CONDITION);
    let mut client = client_of(&account);
    let items = account.inventory.len();
    for &vest in &vests {
        for (upgrade, slot) in [(camo, 3), (decal, 0)] {
            let attached = attach_upgrade(&mut account, vest, upgrade, slot).unwrap();
            assert!(!attached.detach_first);
            let message = lobby::permitted_upgrade_attached(vest, upgrade, slot, 0, false);
            takes(&mut client, &message, &account);
        }
    }
    // No item more: the same two are on each vest.
    assert_eq!(account.inventory.len(), items);
    // Each vest has its own slot and place for the decal.
    attach_upgrade(&mut account, vests[1], decal, 1).unwrap();
    for (index, &vest) in vests.iter().enumerate() {
        place_upgrade(&mut account, vest, decal, index as u64 + 1).unwrap();
    }
    let decal_on = |account: &Account, vest: u32| {
        account
            .item(vest)
            .unwrap()
            .upgrades
            .iter()
            .find(|held| held.id == decal)
            .map(|held| (held.param, held.value))
    };
    assert_eq!(decal_on(&account, vests[0]), Some((0, 1)));
    assert_eq!(decal_on(&account, vests[1]), Some((1, 2)));
    assert_eq!(decal_on(&account, vests[2]), Some((0, 3)));
    client
        .receive_all(&wire::after_change(&account).unwrap())
        .unwrap();
    // Off one: the others keep it.
    assert_eq!(
        detach_upgrade(&mut account, vests[0], decal),
        Ok(Detached::Off)
    );
    takes(
        &mut client,
        &lobby::permitted_upgrade_detached(decal, vests[0]),
        &account,
    );
    assert_eq!(decal_on(&account, vests[0]), None);
    assert_eq!(decal_on(&account, vests[2]), Some((0, 3)));
    // The camouflage sold: off every vest, paid once.
    let money = account.generic_money;
    crate::v026g::rules::sell(&mut account, camo, 1).unwrap();
    assert!(account.generic_money > money);
    for &vest in &vests {
        assert!(
            account
                .item(vest)
                .unwrap()
                .upgrades
                .iter()
                .all(|held| held.id != camo)
        );
    }
    assert_eq!(decal_on(&account, vests[2]), Some((0, 3)));
}

/// What a load does to an account (`Account::repair`, with `make_safe` for
/// each item, and `sync_kits`) keeps a cosmetic worn by many items on each.
#[test]
fn a_cosmetic_on_many_items_is_kept_by_the_load() {
    let mut account = rich();
    let vests: Vec<u32> = ["edge_torso_2", "bm_torso_1", "edge_torso_2"]
        .into_iter()
        .map(|name| give(&mut account, name, &[]))
        .collect();
    let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
    let decal = account.add_item(decal(), FULL_CONDITION);
    for (index, &vest) in vests.iter().enumerate() {
        attach_upgrade(&mut account, vest, camo, 3).unwrap();
        attach_upgrade(&mut account, vest, decal, (index % 2) as u8).unwrap();
        place_upgrade(&mut account, vest, decal, index as u64 + 1).unwrap();
    }
    let worn = account.clone();
    assert!(!account.repair());
    assert!(!account.sync_kits());
    assert_eq!(account, worn);
    for &vest in &vests {
        assert_eq!(account.item(vest).unwrap().upgrades.len(), 2);
    }
    client_of(&account);
}

#[test]
fn a_cosmetic_put_on_another_item_stays_on_the_first() {
    for (cosmetic_dict, cosmetic_slot) in [(dict("camo_city"), 3), (decal(), 0)] {
        for equip_destination in [false, true] {
            let mut account = rich();
            let source = give(&mut account, "edge_torso_2", &[]);
            let destination = give(&mut account, "bm_torso_1", &[]);
            let cosmetic = account.add_item(cosmetic_dict, FULL_CONDITION);
            let torso = (0..23)
                .find(|&slot| Dictionary::shared().fits(dict("edge_torso_2"), slot))
                .unwrap() as usize;
            // Two alternate kits share the source; the third either wears
            // the destination or is unrelated and must keep its revision.
            for kit in &mut account.kits[..2] {
                kit.slots[torso] = Some(KitSlot {
                    item_id: source,
                    count: 1,
                });
            }
            if equip_destination {
                account.kits[2].slots[torso] = Some(KitSlot {
                    item_id: destination,
                    count: 1,
                });
            }
            attach_upgrade(&mut account, source, cosmetic, cosmetic_slot).unwrap();
            let before: Vec<_> = account.kits.iter().map(|kit| kit.revision).collect();
            let shared =
                attach_upgrade(&mut account, destination, cosmetic, cosmetic_slot).unwrap();
            assert!(!shared.detach_first);
            assert_eq!(account.item(source).unwrap().upgrades[0].id, cosmetic);
            assert_eq!(account.item(destination).unwrap().upgrades[0].id, cosmetic);
            // Only the kits wearing the destination show another item.
            assert_eq!(account.kits[0].revision, before[0]);
            assert_eq!(account.kits[1].revision, before[1]);
            assert_eq!(
                account.kits[2].revision,
                before[2] + u32::from(equip_destination)
            );
        }
    }
}

/// The scopes of these tests. The test data has no modules table (nothing
/// fits anything), so the table is made up over items the dictionary has,
/// which the wire needs for an owned item and a record's dict id
/// (`wire::item_descr`): 0.26g's own Leupold (69) and PSO-1 (304) stand for
/// two shop scopes. The AK-74N and its premium copy take both, the SVD the
/// first; the AK-74M is no gun of the table.
const SCOPE: u16 = 69;
const OTHER_SCOPE: u16 = 304;
/// A scope variant's dict id, as a record saved up to release 68 held one
/// (0.26g's 1P69 stands for it: an item of the dictionary nobody fits).
const VARIANT: u16 = 362;

fn scope_table() -> Modules {
    use survarium::v026g::weapon_modules::Kind::Scope;
    weapon_modules::fixtures::modules(&[
        (dict("ak_74n"), SCOPE, Scope),
        (dict("ak_74n"), OTHER_SCOPE, Scope),
        (dict("ak_74n_premium"), SCOPE, Scope),
        (dict("ak_74n_premium"), OTHER_SCOPE, Scope),
        (dict("svd"), SCOPE, Scope),
    ])
}

/// The record of the scope item `scope_item_id` holding `dict_id`: the
/// scope's own, or (saved up to release 68) a variant's.
fn scope_record(scope_item_id: u32, dict_id: u16) -> Upgrade {
    Upgrade {
        id: scope_item_id,
        a: dict_id.into(),
        value: 0,
        param: 3,
    }
}

/// The records on `host`.
fn records(account: &Account, host: u32) -> Vec<Upgrade> {
    account.item(host).unwrap().upgrades.clone()
}

/// The `weapon-modules` crate's sample table (its guns and modules carry
/// 0.69d0's dict ids): the AK-74M 3 takes the PSO-1 1755 as a scope, the
/// DTK-3 1415 as a muzzle device and the MIKI grip 1438; the P90 1220 takes
/// the flash hider 1395 on its barrel's own thread and the grip through a
/// forend that takes that thread.
fn modules_table() -> Modules {
    Modules::parse(
        include_bytes!("../../../../weapon-modules/tests/sample-v4.srpm").to_vec(),
    )
    .unwrap()
}

#[test]
fn a_muzzle_device_and_a_grip_go_on_by_the_modules_table() {
    const DTK3: u16 = 1415;
    const MIKI: u16 = 1438;
    const P90: u16 = 1220;
    const P90_HIDER: u16 = 1395;
    let modules = modules_table();
    let mut account = rich();
    let ak = give(&mut account, "ak_74m", &[]);
    assert_eq!(account.item(ak).unwrap().dict_id, 3);
    let svd = give(&mut account, "svd", &[]);
    let p90 = account.add_item(P90, FULL_CONDITION);
    let brake = account.add_item(DTK3, FULL_CONDITION);
    let grip = account.add_item(MIKI, FULL_CONDITION);
    let hider = account.add_item(P90_HIDER, FULL_CONDITION);
    let attach = |account: &mut Account, host, upgrade, slot| {
        attach_upgrade_with(account, &modules, host, upgrade, slot).map(|done| done.slot)
    };

    // each in the slot of its kind, holding its own dict id
    assert_eq!(attach(&mut account, ak, brake, 4), Ok(4));
    assert_eq!(attach(&mut account, ak, grip, 5), Ok(5));
    let held: Vec<(u32, u8)> = records(&account, ak).iter().map(|held| (held.a, held.param)).collect();
    assert_eq!(held, [(DTK3.into(), 4), (MIKI.into(), 5)]);
    // not in another kind's slot, not on a gun that does not take it
    assert!(attach(&mut account, ak, grip, 4).is_err());
    assert!(attach(&mut account, ak, brake, 3).is_err());
    assert!(attach(&mut account, svd, brake, 4).is_err());
    // the P90: the device of its own thread, then the grip whose forend
    // takes that thread: the second is refused, whichever it is
    assert_eq!(attach(&mut account, p90, hider, 4), Ok(4));
    assert_eq!(
        attach(&mut account, p90, grip, 5),
        Err(ItemError::Unfit)
    );
    assert_eq!(records(&account, p90).len(), 1);
    // the load: the pair the P90 cannot hold loses its grip; the AK-74M's
    // two stay; a device in the grip's slot comes off
    let load = |host: u32, held: &[(u32, u16, u8)]| {
        let mut item = account.item(host).unwrap().clone();
        item.upgrades = held.iter().map(|&(id, dict, param)| Upgrade { id, a: dict.into(), value: 0, param }).collect();
        make_safe_with(&mut item, &modules);
        item.upgrades.iter().map(|held| held.param).collect::<Vec<u8>>()
    };
    assert_eq!(load(p90, &[(hider, P90_HIDER, 4), (grip, MIKI, 5)]), [4]);
    assert_eq!(load(ak, &[(brake, DTK3, 4), (grip, MIKI, 5)]), [4, 5]);
    assert_eq!(load(ak, &[(brake, DTK3, 5)]), [] as [u8; 0]);
    // and a game data without the table takes neither
    let mut bare = rich();
    let ak = give(&mut bare, "ak_74m", &[]);
    let brake = bare.add_item(DTK3, FULL_CONDITION);
    assert!(attach_upgrade_with(&mut bare, &Modules::NONE, ak, brake, 4).is_err());
}

/// The three kinds on one gun, each in its own slot with its own dict id,
/// whichever goes on first; the load keeps all three.
#[test]
fn a_scope_goes_on_together_with_a_device_and_a_grip() {
    const PSO1: u16 = 1755;
    const DTK3: u16 = 1415;
    const MIKI: u16 = 1438;
    let modules = modules_table();
    for order in [[PSO1, DTK3, MIKI], [MIKI, DTK3, PSO1]] {
        let mut account = rich();
        let ak = give(&mut account, "ak_74m", &[]);
        for dict_id in order {
            let module = account.add_item(dict_id, FULL_CONDITION);
            let slot = modifications::upgrade_slots_with(&modules, 3, dict_id)[0];
            assert_eq!(
                attach_upgrade_with(&mut account, &modules, ak, module, slot).map(|done| done.slot),
                Ok(slot)
            );
        }
        let mut held: Vec<(u32, u8)> = records(&account, ak).iter().map(|held| (held.a, held.param)).collect();
        held.sort_unstable_by_key(|&(_, slot)| slot);
        assert_eq!(held, [(PSO1.into(), 3), (DTK3.into(), 4), (MIKI.into(), 5)]);
        let mut item = account.item(ak).unwrap().clone();
        make_safe_with(&mut item, &modules);
        assert_eq!(item.upgrades, records(&account, ak));
        assert!(drop_gone_upgrades(&mut account.inventory).is_empty());
    }
}

#[test]
fn a_scope_is_bought_once_and_put_on_many_weapons() {
    let table = scope_table();
    let mut account = rich();
    let ak = give(&mut account, "ak_74n", &[]);
    let ak_premium = give(&mut account, "ak_74n_premium", &[]);
    let svd = give(&mut account, "svd", &[]);
    let rifle = give(&mut account, "ak_74m", &[]);
    let vest = give(&mut account, "edge_torso_2", &[]);
    let scope = account.add_item(SCOPE, FULL_CONDITION);
    let other = account.add_item(OTHER_SCOPE, FULL_CONDITION);
    let mut client = client_of(&account);
    let items = account.inventory.len();

    // On three weapons, each holding the scope's own dict id; the scope
    // stays one item of the inventory.
    for host in [ak, ak_premium, svd] {
        let attached = attach_upgrade_with(&mut account, &table, host, scope, 3).unwrap();
        assert_eq!(
            attached,
            Attached {
                host_item_id: host,
                upgrade_item_id: scope,
                slot: 3,
                value: 0,
                detach_first: false
            }
        );
        assert_eq!(records(&account, host), [scope_record(scope, SCOPE)]);
        // The client's own copy after `83 46 01` holds the scope item's
        // dict id (0x275671), which is what the account's record holds:
        // the inventory that follows every answer (`after_change`) says
        // the same.
        client
            .receive(&lobby::permitted_upgrade_attached(host, scope, 3, 0, false))
            .unwrap();
        let held = |client: &Client| {
            let item = client.inventory().iter().find(|item| item.item_id == host);
            item.unwrap().upgrades[0].a
        };
        assert_eq!(held(&client), u32::from(SCOPE));
        client
            .receive_all(&wire::after_change(&account).unwrap())
            .unwrap();
        assert_eq!(held(&client), u32::from(SCOPE));
    }
    assert_eq!(account.inventory.len(), items);
    assert!(account.item(scope).unwrap().upgrades.is_empty());
    // Again on the same weapon: nothing changes.
    let again = attach_upgrade_with(&mut account, &table, ak, scope, 3).unwrap();
    assert!(!again.detach_first);
    assert_eq!(records(&account, ak), [scope_record(scope, SCOPE)]);

    // A weapon that is no gun of the table, a scope the gun does not take,
    // another slot, a vest, the scope on itself: refused, nothing changes.
    let before = account.clone();
    for (host, upgrade, slot) in [
        (rifle, scope, 3),
        (svd, other, 3),
        (vest, scope, 3),
        (ak, scope, 0),
        (ak, scope, 1),
        (ak, scope, 4),
        (scope, scope, 3),
    ] {
        assert!(
            attach_upgrade_with(&mut account, &table, host, upgrade, slot).is_err(),
            "{host} {upgrade} {slot}"
        );
    }
    assert_eq!(account, before);
    // And on nothing at all while the game data has no table.
    assert!(attach_upgrade(&mut account, ak, scope, 3).is_err());
    assert_eq!(account, before);

    // A second scope on a weapon replaces the first there, only there.
    let replaced = attach_upgrade_with(&mut account, &table, ak, other, 3).unwrap();
    assert!(!replaced.detach_first);
    assert_eq!(records(&account, ak), [scope_record(other, OTHER_SCOPE)]);
    assert_eq!(records(&account, ak_premium), [scope_record(scope, SCOPE)]);
    assert_eq!(records(&account, svd), [scope_record(scope, SCOPE)]);

    // Off one weapon: the others keep it (on that one the default optic
    // comes back: the client builds it from its plain config).
    assert_eq!(detach_upgrade(&mut account, svd, scope), Ok(Detached::Off));
    assert!(records(&account, svd).is_empty());
    assert_eq!(records(&account, ak_premium), [scope_record(scope, SCOPE)]);
    client
        .receive(&lobby::permitted_upgrade_detached(scope, svd))
        .unwrap();
    takes(
        &mut client,
        &wire::inventory(&account).unwrap(),
        &account,
    );

    // The scope gone (sold): off every weapon; the other scope stays.
    attach_upgrade_with(&mut account, &table, svd, scope, 3).unwrap();
    account.inventory.retain(|item| item.item_id != scope);
    let mut stripped = drop_gone_upgrades(&mut account.inventory);
    stripped.sort_unstable();
    assert_eq!(stripped, [ak_premium, svd]);
    assert!(records(&account, ak_premium).is_empty());
    assert!(records(&account, svd).is_empty());
    assert_eq!(records(&account, ak), [scope_record(other, OTHER_SCOPE)]);
    assert!(drop_gone_upgrades(&mut account.inventory).is_empty());
}

/// A client without patch 30 (every released revision, and the owner's test
/// exe of 2026-10-17: "неможливо перемістити приціл") takes a scope off
/// with `46 02 <kit> <upgrade>`, no weapon: the server takes it off the
/// first item of the inventory holding it, as the client does on the
/// answer. On the SVD that is the bought scope coming off: its record goes,
/// and the weapon is built from its plain config, with its default PSO-1.
#[test]
fn a_client_without_patch_30_takes_a_scope_off_its_first_holder() {
    let table = scope_table();
    let mut account = rich();
    let svd = give(&mut account, "svd", &[]);
    let ak = give(&mut account, "ak_74n", &[]);
    let scope = account.add_item(SCOPE, FULL_CONDITION);
    let mut client = client_of(&account);
    for host in [svd, ak] {
        attach_upgrade_with(&mut account, &table, host, scope, 3).unwrap();
    }
    client
        .receive_all(&wire::after_change(&account).unwrap())
        .unwrap();

    // The SVD comes first in the inventory: it loses the scope.
    assert_eq!(detach_upgrade(&mut account, 0, scope), Ok(Detached::Off));
    assert!(records(&account, svd).is_empty());
    assert_eq!(records(&account, ak), [scope_record(scope, SCOPE)]);
    // The stock client's own answer handling agrees, before the inventory
    // that follows.
    takes(
        &mut client,
        &lobby::permitted_upgrade_detached(scope, 0),
        &account,
    );
    // Then the AK, and then there is nothing to take off.
    assert_eq!(detach_upgrade(&mut account, 0, scope), Ok(Detached::Off));
    assert!(records(&account, ak).is_empty());
    assert_eq!(
        detach_upgrade(&mut account, 0, scope),
        Err(ItemError::Upgrade("the cosmetic is not on that item"))
    );
}

#[test]
fn a_wrong_scope_record_is_taken_off() {
    let table = scope_table();
    let mut account = rich();
    let ak = give(&mut account, "ak_74n", &[]);
    let svd = give(&mut account, "svd", &[]);
    let rifle = give(&mut account, "ak_74m", &[]);
    let scope = account.add_item(SCOPE, FULL_CONDITION);
    let other = account.add_item(OTHER_SCOPE, FULL_CONDITION);
    let good = scope_record(scope, SCOPE);

    // The load (`make_safe`): a scope the weapon does not take, a retired
    // variant's id, a scope out of its slot, two in the slot, any on a
    // weapon that is no gun of the table.
    let check = |host: u32, held: Vec<Upgrade>, kept: &[Upgrade]| {
        let mut item = account.item(host).unwrap().clone();
        item.upgrades = held;
        make_safe_with(&mut item, &table);
        assert_eq!(item.upgrades, kept, "{host}");
    };
    check(ak, vec![good], &[good]);
    check(svd, vec![good], &[good]);
    check(svd, vec![scope_record(other, OTHER_SCOPE)], &[]);
    check(ak, vec![scope_record(scope, VARIANT)], &[]);
    check(ak, vec![Upgrade { param: 0, ..good }], &[]);
    check(ak, vec![good, scope_record(other, OTHER_SCOPE)], &[good]);
    check(rifle, vec![good], &[]);
    // Game data without the modules table: every scope record goes (none
    // can be made there in the first place).
    let mut item = account.item(ak).unwrap().clone();
    item.upgrades = vec![good];
    make_safe(&mut item);
    assert!(item.upgrades.is_empty());

    // After a change of the inventory (`drop_gone_upgrades`): a record
    // that does not hold its own item's dict id (the first scope's under
    // the other scope's item) goes; a right one stays.
    account.item_mut(ak).unwrap().upgrades = vec![scope_record(other, SCOPE)];
    account.item_mut(svd).unwrap().upgrades = vec![good];
    assert_eq!(drop_gone_upgrades(&mut account.inventory), [ak]);
    assert!(records(&account, ak).is_empty());
    assert_eq!(records(&account, svd), [good]);
    // Cosmetics keep their own rule.
    let vest = give(&mut account, "edge_torso_2", &[]);
    let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
    attach_upgrade_with(&mut account, &table, vest, camo, 3).unwrap();
    assert!(drop_gone_upgrades(&mut account.inventory).is_empty());
    assert_eq!(records(&account, vest).len(), 1);
}

/// An account saved up to release 68: a scope's record held a variant's
/// dict id. The load gives it the scope's own, and the repairs then keep
/// it where the modules table has the pair.
#[test]
fn a_released_variant_record_becomes_the_scopes_own_id_at_load_and_stays_on() {
    let table = scope_table();
    let mut account = rich();
    let ak = give(&mut account, "ak_74n", &[]);
    let svd = give(&mut account, "svd", &[]);
    let scope = account.add_item(SCOPE, FULL_CONDITION);
    // one scope item on two weapons, each record its weapon's variant
    account.item_mut(ak).unwrap().upgrades = vec![scope_record(scope, VARIANT)];
    account.item_mut(svd).unwrap().upgrades = vec![scope_record(scope, VARIANT + 1)];
    assert_eq!(scope_records_to_own_ids(&mut account), 2);
    for host in [ak, svd] {
        assert_eq!(records(&account, host), [scope_record(scope, SCOPE)]);
        let mut item = account.item(host).unwrap().clone();
        make_safe_with(&mut item, &table);
        assert_eq!(item.upgrades, [scope_record(scope, SCOPE)]);
    }
    assert!(drop_gone_upgrades(&mut account.inventory).is_empty());
    // a second load has nothing to rewrite
    let loaded = account.clone();
    assert_eq!(scope_records_to_own_ids(&mut account), 0);
    assert_eq!(account, loaded);
}

/// A released pair the modules table does not have: the record, rewritten
/// to the scope's own id, is taken off by the load's repair; the player
/// still owns the scope item and may put it on a weapon that takes it.
#[test]
fn a_released_record_whose_pair_the_table_lacks_comes_off_and_the_scope_stays_owned() {
    let table = scope_table();
    let mut account = rich();
    // the SVD does not take the other scope; the AK-74M is no gun of the table
    let svd = give(&mut account, "svd", &[]);
    let rifle = give(&mut account, "ak_74m", &[]);
    let ak = give(&mut account, "ak_74n", &[]);
    let other = account.add_item(OTHER_SCOPE, FULL_CONDITION);
    let scope = account.add_item(SCOPE, FULL_CONDITION);
    account.item_mut(svd).unwrap().upgrades = vec![scope_record(other, VARIANT)];
    account.item_mut(rifle).unwrap().upgrades = vec![scope_record(scope, VARIANT)];
    let saved = account.clone();
    assert_eq!(scope_records_to_own_ids(&mut account), 2);
    for item in &mut account.inventory {
        make_safe_with(item, &table);
    }
    assert!(records(&account, svd).is_empty() && records(&account, rifle).is_empty());
    assert!(account.item(other).is_some() && account.item(scope).is_some());
    // the log's lines name each record as it was saved
    let gone = upgrades_taken_off(&saved, &account);
    assert_eq!(gone.len(), 2);
    assert!(gone.iter().all(|&(_, record, _)| record.a == u32::from(VARIANT)));
    assert_eq!(
        attach_upgrade_with(&mut account, &table, ak, other, 3).map(|done| done.slot),
        Ok(3)
    );
}

/// The migration is the scopes' alone: armour's slot 3 holds a camouflage
/// (its item is no scope), and a weapon's records in other slots are as
/// they were, whatever they hold.
#[test]
fn an_armours_slot_3_camouflage_record_is_untouched_by_the_scopes_migration() {
    let mut account = rich();
    let vest = give(&mut account, "edge_torso_2", &[]);
    let ak = give(&mut account, "ak_74n", &[]);
    let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
    let scope = account.add_item(SCOPE, FULL_CONDITION);
    attach_upgrade(&mut account, vest, camo, 3).unwrap();
    // a weapon's camouflage (slot 2) and a record in the scope's slot whose
    // item is gone or is no scope
    account.item_mut(ak).unwrap().upgrades = vec![
        Upgrade { id: camo, a: dict("camo_city").into(), value: 0, param: 2 },
        Upgrade { id: 9_999, a: VARIANT.into(), value: 0, param: 3 },
    ];
    account.item_mut(scope).unwrap().upgrades = vec![Upgrade { id: camo, a: VARIANT.into(), value: 0, param: 3 }];
    let before = account.clone();
    assert_eq!(scope_records_to_own_ids(&mut account), 0);
    assert_eq!(account, before);
    assert_eq!(
        records(&account, vest),
        [Upgrade { id: camo, a: dict("camo_city").into(), value: 0, param: 3 }]
    );
}

/// Only what the gun takes goes on, and only by the gun's own rules: a
/// scope of another gun, a scope on a weapon with no record in the table,
/// and anything while the data has no table are refused with the client's
/// text, and nothing changes.
#[test]
fn an_attach_of_a_scope_the_gun_does_not_take_is_refused() {
    let table = scope_table();
    let mut account = rich();
    let svd = give(&mut account, "svd", &[]);
    let rifle = give(&mut account, "ak_74m", &[]);
    let other = account.add_item(OTHER_SCOPE, FULL_CONDITION);
    let before = account.clone();
    let why = ItemError::Upgrade("it does not go into that slot");
    assert_eq!(attach_upgrade_with(&mut account, &table, svd, other, 3), Err(why));
    assert_eq!(attach_upgrade_with(&mut account, &table, rifle, other, 3), Err(why));
    assert_eq!(attach_upgrade_with(&mut account, &Modules::NONE, svd, other, 3), Err(why));
    assert_eq!(why.text_key(), "st_cannot_upgrade_item");
    assert_eq!(account, before);
}

/// One scope a weapon: a second replaces the first in the slot, and the
/// first stays an item of the inventory, free for another weapon.
#[test]
fn a_second_scope_replaces_the_first() {
    let table = scope_table();
    let mut account = rich();
    let ak = give(&mut account, "ak_74n", &[]);
    let first = account.add_item(SCOPE, FULL_CONDITION);
    let second = account.add_item(OTHER_SCOPE, FULL_CONDITION);
    attach_upgrade_with(&mut account, &table, ak, first, 3).unwrap();
    let replaced = attach_upgrade_with(&mut account, &table, ak, second, 3).unwrap();
    assert!(!replaced.detach_first);
    assert_eq!(records(&account, ak), [scope_record(second, OTHER_SCOPE)]);
    assert!(account.item(first).is_some());
    // and back
    attach_upgrade_with(&mut account, &table, ak, first, 3).unwrap();
    assert_eq!(records(&account, ak), [scope_record(first, SCOPE)]);
}

#[test]
fn a_modification_is_changed_for_one_of_three() {
    let mut account = rich();
    // The rifle's change costs the reroll table's price for its level.
    let rifle = give(&mut account, "ak_74m", &[2000, 2010]);
    let mut client = client_of(&account);

    // The window of an item nothing was changed on.
    let window = reroll_window(&account, rifle).unwrap();
    assert_eq!(
        window,
        RerollWindow {
            item_id: rifle,
            cost: ak_reroll(),
            changed: None,
            offer: None
        }
    );
    let message = lobby::permitted_reroll_window(rifle, ak_reroll(), 0, None);
    let mut expected = vec![0x83, 0x46, 0x06];
    expected.extend(rifle.to_le_bytes());
    expected.extend([0xB0, 0x04, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(bytes(&message), expected);
    takes(&mut client, &message, &account);
    assert!(reroll_window(&account, 999).is_err());

    // A modification it has not, and a defect's id.
    assert_eq!(
        reroll(&mut account, rifle, 2020),
        Err(ItemError::Reroll("the item has no such modification"))
    );
    // Not without the silver.
    let mut poor = account.clone();
    poor.generic_money = ak_reroll() - 1;
    assert_eq!(
        reroll(&mut poor, rifle, 2000),
        Err(ItemError::NotEnoughMoney)
    );
    assert_eq!(poor, {
        let mut same = account.clone();
        same.generic_money = ak_reroll() - 1;
        same
    });

    // Paid in silver: three are offered, and silver does not wait (the owner's rule of 2026-10-22).
    let rolled = reroll(&mut account, rifle, 2000).unwrap();
    assert_eq!(rolled.paid, ak_reroll());
    assert_eq!(rolled.reroll_seconds, 0);
    assert_eq!(account.generic_money, 1_000_000 - ak_reroll());
    let table = Modifications::shared();
    for &choice in rolled.choices.ids() {
        assert!(table.fits(dict("ak_74m"), &[2010], choice));
        assert_ne!(choice, 2000);
    }
    let item = account.item(rifle).unwrap();
    assert_eq!(
        item.reroll,
        Reroll {
            modification: 2000,
            offer: Some((2000, rolled.choices))
        }
    );
    // Nothing of the item changed yet.
    assert_eq!(own_modifications(item), [2000, 2010]);
    let message = lobby::permitted_reroll_result(rifle, rolled.choices, rolled.reroll_seconds);
    let mut expected = vec![0x83, 0x46, 0x07];
    expected.extend(rifle.to_le_bytes());
    for &choice in rolled.choices.ids() {
        expected.extend(choice.to_le_bytes());
    }
    expected.extend([0, 0, 0, 0]);
    assert_eq!(bytes(&message), expected);
    takes(&mut client, &message, &account);

    // Asked again before the choice (the client came back): the same
    // three, and nothing more is taken.
    let again = reroll(&mut account, rifle, 2000).unwrap();
    assert_eq!(again.choices, rolled.choices);
    assert_eq!(again.paid, 0);
    assert_eq!(again.reroll_seconds, 0);
    assert_eq!(account.generic_money, 1_000_000 - ak_reroll());
    let window = reroll_window(&account, rifle).unwrap();
    assert_eq!(window.offer, Some(rolled.choices));
    assert_eq!(window.changed, Some((2000, 0)));

    // The choice: by its place among the three; the old one is named.
    assert_eq!(
        choose_modifier(&mut account, rifle, 2010, 1),
        Err(ItemError::Reroll("another modification is being changed"))
    );
    assert_eq!(
        choose_modifier(&mut account, rifle, 2000, 4),
        Err(ItemError::Reroll("no such choice"))
    );
    let chosen = choose_modifier(&mut account, rifle, 2000, 1).unwrap();
    assert_eq!(chosen.old_modification, 2000);
    assert_eq!(chosen.new_modification, rolled.choices.ids()[1]);
    // The next change costs the same (the owner's rule of 2026-10-25).
    assert_eq!(
        chosen.window,
        RerollWindow {
            item_id: rifle,
            cost: ak_reroll(),
            changed: Some((rolled.choices.ids()[1], 0)),
            offer: None
        }
    );
    let item = account.item(rifle).unwrap();
    // In the old one's place.
    assert_eq!(own_modifications(item), [rolled.choices.ids()[1], 2010]);
    assert_eq!(item.reroll.offer, None);
    let message =
        lobby::permitted_modifier_chosen(rifle, 2000, chosen.new_modification, [ak_reroll(), 0, 0]);
    let mut expected = vec![0x83, 0x46, 0x08];
    expected.extend(rifle.to_le_bytes());
    expected.extend(2000_u32.to_le_bytes());
    expected.extend(chosen.new_modification.to_le_bytes());
    expected.extend([0xB0, 0x04, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(bytes(&message), expected);
    takes(&mut client, &message, &account);
    assert_eq!(
        choose_modifier(&mut account, rifle, 2000, 0),
        Err(ItemError::Reroll("nothing was offered"))
    );

    // The new one may be changed again at once (no
    // wait: the owner's rule of 2026-10-22); so may the others
    // (`every_modification_of_an_item_may_be_changed`).
    let new = chosen.new_modification;
    let rolled = reroll(&mut account, rifle, new).unwrap();
    assert_eq!(rolled.paid, ak_reroll());
    assert_eq!(account.generic_money, 1_000_000 - 2 * ak_reroll());
    assert_eq!(rolled.reroll_seconds, 0);
    let chosen = choose_modifier(&mut account, rifle, new, 0).unwrap();
    assert_eq!(chosen.window.cost, ak_reroll());
    // Silver pays again at once.
    assert_eq!(reroll_window(&account, rifle).unwrap().changed, {
        Some((chosen.new_modification, 0))
    });
    let rolled = reroll(
        &mut account,
        rifle,
        chosen.new_modification,)
    .unwrap();
    assert_eq!(rolled.paid, ak_reroll());

    // A stack can not be changed.
    let mut account = rich();
    let ammo = account.kits[0].slots[8].unwrap().item_id;
    assert!(reroll(&mut account, ammo, 2000).is_err());
}

/// `docs/notes/reroll-keep-old.md`.
#[test]
fn a_change_may_be_given_up_for_the_old_one() {
    let mut account = rich();
    let rifle = give(&mut account, "ak_74m", &[2000, 2010]);
    let mut client = client_of(&account);

    // Paid when the three are offered; the item keeps the old one until
    // the choice.
    let rolled = reroll(&mut account, rifle, 2000).unwrap();
    assert_eq!(rolled.paid, ak_reroll());
    let paid = account.generic_money;
    assert_eq!(paid, 1_000_000 - ak_reroll());
    let item = account.item(rifle).unwrap();
    assert_eq!(own_modifications(item), [2000, 2010]);
    takes(
        &mut client,
        &lobby::permitted_reroll_result(rifle, rolled.choices, rolled.reroll_seconds),
        &account,
    );

    // A pending offer is saved with the item and kept by the load (a
    // restart, the client gone): the same three come back, and no second
    // change is made or paid for until it is answered.
    let mut loaded = account.item(rifle).unwrap().clone();
    make_safe(&mut loaded);
    assert_eq!(loaded.reroll.offer, Some((2000, rolled.choices)));
    // (Whichever modification is named: the window shows the offer.)
    for modification in [2000, 2000, 2010] {
        let again = reroll(&mut account, rifle, modification).unwrap();
        assert_eq!(again.choices, rolled.choices);
        assert_eq!(again.paid, 0);
    }
    assert_eq!(account.generic_money, paid);

    // Keep the old one: named as the one being changed.
    assert_eq!(
        choose_modifier(&mut account, rifle, 2010, KEEP_OLD_MODIFICATION),
        Err(ItemError::Reroll("another modification is being changed"))
    );
    let before = account.clone();
    let kept = choose_modifier(&mut account, rifle, 2000, KEEP_OLD_MODIFICATION).unwrap();
    assert_eq!(kept.old_modification, 2000);
    assert_eq!(kept.new_modification, 2000);
    // The same price for the next change; no wait.
    assert_eq!(
        kept.window,
        RerollWindow {
            item_id: rifle,
            cost: ak_reroll(),
            changed: Some((2000, 0)),
            offer: None
        }
    );
    let item = account.item(rifle).unwrap();
    assert_eq!(own_modifications(item), [2000, 2010]);
    assert_eq!(
        item.reroll,
        Reroll {
            modification: 2000,
            offer: None
        }
    );
    // Nothing is given back, and nothing else of the account changed.
    assert_eq!(account.generic_money, paid);
    let mut expected = before.clone();
    expected.item_mut(rifle).unwrap().reroll.offer = None;
    assert_eq!(account, expected);
    // The client's copies stay as they were.
    let message = lobby::permitted_modifier_chosen(rifle, 2000, 2000, [ak_reroll(), 0, 0]);
    takes(&mut client, &message, &account);

    // Answered once: neither a choice nor keeping it again.
    for choice in [0, KEEP_OLD_MODIFICATION] {
        assert_eq!(
            choose_modifier(&mut account, rifle, 2000, choice),
            Err(ItemError::Reroll("nothing was offered"))
        );
    }
    assert_eq!(account, expected);

    // The next change is paid again, and its
    // choice takes the new one in the old one's place.
    let rolled = reroll(&mut account, rifle, 2000).unwrap();
    assert_eq!(rolled.paid, ak_reroll());
    let chosen = choose_modifier(&mut account, rifle, 2000, 2).unwrap();
    assert_eq!(chosen.new_modification, rolled.choices.ids()[2]);
    assert_eq!(
        own_modifications(account.item(rifle).unwrap()),
        [rolled.choices.ids()[2], 2010]
    );
    assert_eq!(account.generic_money, paid - ak_reroll());
}

/// The owner's rule of 2026-10-22: any modification of an item may be
/// changed, each any number of times; the one changed before locks
/// nothing (`docs/notes/reroll-keep-old.md`). Every change of the item, of
/// whichever modification, kept or not, costs the same (the owner's rule of
/// 2026-10-25, `docs/notes/flat-reroll.md`).
#[test]
fn every_modification_of_an_item_may_be_changed() {
    let mut account = rich();
    // The rifle's change costs the reroll table's price for its level.
    let rifle = give(&mut account, "ak_74m", &[2000, 2010, 2020]);
    let mut client = client_of(&account);
    let table = Modifications::shared();
    let change = |account: &mut Account, client: &mut Client, old: u32, choice| {
        let rolled = reroll(account, rifle, old).unwrap();
        let others: Vec<u32> = own_modifications(account.item(rifle).unwrap())
            .into_iter()
            .filter(|&id| id != old)
            .collect();
        for &offered in rolled.choices.ids() {
            assert!(table.fits(dict("ak_74m"), &others, offered));
            assert_ne!(offered, old);
        }
        takes(
            client,
            &lobby::permitted_reroll_result(rifle, rolled.choices, rolled.reroll_seconds),
            account,
        );
        let chosen = choose_modifier(account, rifle, old, choice).unwrap();
        let window = chosen.window;
        takes(
            client,
            &lobby::permitted_modifier_chosen(
                rifle,
                old,
                chosen.new_modification,
                [window.cost, 0, 0],
            ),
            account,
        );
        (rolled.paid, chosen.new_modification, window)
    };

    // The first: 2000, in silver.
    let (paid, first, window) = change(&mut account, &mut client, 2000, 0);
    assert_eq!(paid, ak_reroll());
    assert_eq!(window.changed, Some((first, 0)));
    assert_eq!(window.cost, ak_reroll());

    // The second, another one: not locked out, and the same price.
    let (paid, second, window) = change(&mut account, &mut client, 2010, 1);
    assert_eq!(paid, ak_reroll());
    assert_eq!(window.changed, Some((second, 0)));
    assert_eq!(window.cost, ak_reroll());
    assert_eq!(
        own_modifications(account.item(rifle).unwrap()),
        [first, second, 2020]
    );

    // The third, kept: paid all the same.
    let (paid, kept, window) = change(&mut account, &mut client, 2020, KEEP_OLD_MODIFICATION);
    assert_eq!(paid, ak_reroll());
    assert_eq!(kept, 2020);
    assert_eq!(window.changed, Some((2020, 0)));
    assert_eq!(window.cost, ak_reroll());
    assert_eq!(
        own_modifications(account.item(rifle).unwrap()),
        [first, second, 2020]
    );

    // The first changed again. While it is offered, naming another one
    // shows the same three and takes nothing: one offer at a time.
    let rolled = reroll(&mut account, rifle, first).unwrap();
    assert_eq!(rolled.paid, ak_reroll());
    let again = reroll(&mut account, rifle, second).unwrap();
    assert_eq!((again.choices, again.paid), (rolled.choices, 0));
    assert_eq!((rolled.replaced, rolled.again), (first, false));
    assert_eq!((again.replaced, again.again), (first, true));
    assert_eq!(
        choose_modifier(&mut account, rifle, second, 0),
        Err(ItemError::Reroll("another modification is being changed"))
    );
    let chosen = choose_modifier(&mut account, rifle, first, 2).unwrap();
    assert_eq!(chosen.new_modification, rolled.choices.ids()[2]);
    assert_eq!(
        own_modifications(account.item(rifle).unwrap()),
        [rolled.choices.ids()[2], second, 2020]
    );
    assert_eq!(chosen.window.cost, ak_reroll());

    // Four changes, each paid once.
    let item = account.item(rifle).unwrap();
    assert_eq!(
        item.reroll,
        Reroll {
            modification: rolled.choices.ids()[2],
            offer: None
        }
    );
    assert_eq!(account.generic_money, 1_000_000 - 4 * ak_reroll());
}

/// The owner's rule of 2026-10-25 (`docs/notes/flat-reroll.md`): the
/// Nth change costs what the first did, and the window shows what is
/// taken.
#[test]
fn every_change_costs_the_first_ones_price() {
    let mut account = rich();
    let rifle = give(&mut account, "ak_74m", &[2000, 2010]);
    for _ in 0..5 {
        let window = reroll_window(&account, rifle).unwrap();
        assert_eq!(window.cost, ak_reroll());
        let before = account.generic_money;
        let rolled = reroll(&mut account, rifle, 2000).unwrap();
        let taken = before - account.generic_money;
        assert_eq!((rolled.paid, taken), (window.cost, window.cost));
        choose_modifier(&mut account, rifle, 2000, KEEP_OLD_MODIFICATION).unwrap();
    }
    // Not a coin short.
    let mut poor = rich();
    let rifle = give(&mut poor, "ak_74m", &[2000, 2010]);
    poor.generic_money = ak_reroll() - 1;
    assert!(reroll(&mut poor, rifle, 2000).is_err());
    assert_eq!(poor.generic_money, ak_reroll() - 1);
}

#[test]
fn an_item_is_upgraded_with_a_donor() {
    let table = Modifications::shared();
    // An item with one modification and a donor with none: always one more
    // (the owner, 2026-11-08: "make it 100% always").
    for seed in 0..40 {
        let mut account = rich();
        let rifle = give(&mut account, "ak_74m", &[2000]);
        let donor = give(&mut account, "ak_74m", &[]);
        let mut client = client_of(&account);
        account.item_mut(rifle).unwrap().roll_seed = seed * 7 + 1;
        let crafted = craft(&mut account, rifle, donor, false).unwrap();
        // The price of a level 10 item (its 50 gold), and the donor is gone.
        assert_eq!(account.generic_money, 1_000_000 - 5_000);
        assert!(account.item(donor).is_none());
        let held = own_modifications(account.item(rifle).unwrap());
        let Crafted::Added {
            consumed_item_id,
            modification,
        } = crafted
        else {
            panic!("{crafted:?}");
        };
        assert_eq!(consumed_item_id, donor);
        assert_eq!(held, [2000, modification]);
        assert!(table.fits(dict("ak_74m"), &[2000], modification));
        let message = lobby::permitted_crafted(rifle, crafted);
        takes(&mut client, &message, &account);
    }

    // With as many modifications as the donor: always one more.
    let mut account = rich();
    let rifle = give(&mut account, "ak_74m", &[2000]);
    let donor = give(&mut account, "ak_74m", &[2011]);
    let crafted = craft(&mut account, rifle, donor, false).unwrap();
    let Crafted::Added { modification, .. } = crafted else {
        panic!("{crafted:?}");
    };
    assert_eq!(account.generic_money, 1_000_000 - 5_000);
    // Byte for byte: mode 1, the item, the donor, the modification.
    let mut expected = vec![0x83, 0x46, 0x09, 1];
    expected.extend(rifle.to_le_bytes());
    expected.extend(donor.to_le_bytes());
    expected.extend(modification.to_le_bytes());
    assert_eq!(
        bytes(&lobby::permitted_crafted(rifle, crafted)),
        expected
    );
}

/// The owner's rules of 2026-10-23 ("remove chance for bonus removal during
/// combination") and 2026-11-08 ("make it 100% always"): whatever the item
/// holds (one or two, a golden weapon's silver bonus, premium
/// armour's bonuses) and the donor's difference, the donor and the price go,
/// exactly, and the item keeps every modification it had and gains one.
#[test]
fn an_upgrade_always_adds_a_modification_and_takes_none() {
    let table = Modifications::shared();
    let (golden_rifle, premium_legs) = (dict("ak_74n_premium"), dict("bm_legs_4_premium"));
    // (item, its modifications, the donor's): the item's own ones are
    // given after its bonuses.
    let cases: [(u16, &[u32], &[u32]); 7] = [
        (dict("ak_74m"), &[2000], &[]),
        (dict("ak_74m"), &[2000], &[2011]),
        (dict("ak_74m"), &[2000, 2010], &[]),
        (dict("ak_74m"), &[2000, 2010], &[2021]),
        (dict("ak_74m"), &[2000, 2010], &[2021, 2031]),
        (golden_rifle, &[], &[]),
        (premium_legs, &[], &[]),
    ];
    for (dict_id, own, donor_held) in cases {
        {
            for seed in 0..20 {
                let mut account = rich();
                let item_id = account.add_item(dict_id, FULL_CONDITION);
                account
                    .item_mut(item_id)
                    .unwrap()
                    .modifications
                    .extend(own.iter().map(|&id| (id, false)));
                let donor_dict = if dict_id == golden_rifle {
                    dict("ak_74n")
                } else if dict_id == premium_legs {
                    dict("bm_legs_4")
                } else {
                    dict_id
                };
                let donor = account.add_item(donor_dict, FULL_CONDITION);
                account.item_mut(donor).unwrap().modifications =
                    donor_held.iter().map(|&id| (id, false)).collect();
                account.item_mut(item_id).unwrap().roll_seed = seed * 11 + 3;
                let before = account.clone();
                let item_before = before.item(item_id).unwrap().clone();
                let held_before = own_modifications(&item_before);
                let price = table.craft.price(item_level(dict_id));
                let mut client = client_of(&account);
                let crafted = craft(&mut account, item_id, donor, false).unwrap();

                // The price, and nothing else.
                assert_eq!(account.generic_money, before.generic_money - price);
                // The donor is gone; nothing else is made or lost.
                assert!(account.item(donor).is_none());
                assert_eq!(account.inventory.len(), before.inventory.len() - 1);
                for other in &before.inventory {
                    if other.item_id != item_id && other.item_id != donor {
                        assert_eq!(account.item(other.item_id), Some(other));
                    }
                }
                // The item keeps every modification it had, in its place.
                let item = account.item(item_id).unwrap();
                let held = own_modifications(item);
                assert_eq!(held[..held_before.len()], held_before[..]);
                let mut expected = item_before.clone();
                let Crafted::Added {
                    consumed_item_id,
                    modification,
                } = crafted
                else {
                    panic!("{dict_id} {own:?} {donor_held:?}: {crafted:?}");
                };
                assert_eq!(consumed_item_id, donor);
                assert!(!held_before.contains(&modification));
                expected.roll_seed = modifications::ItemRoll(expected.roll_seed).next().0;
                expected.modifications.push((modification, false));
                assert_eq!(item, &expected);
                let message = lobby::permitted_crafted(item_id, crafted);
                takes(&mut client, &message, &account);
            }
        }
    }
}

#[test]
fn a_craft_the_lobby_would_not_offer_is_refused() {
    let mut account = rich();
    let rifle = give(&mut account, "ak_74m", &[2000]);
    let donor = give(&mut account, "ak_74m", &[]);
    let before = account.clone();
    let refused = |account: &mut Account, item, donor, queued| {
        let result = craft(account, item, donor, queued);
        result.expect_err("refused")
    };
    assert_eq!(
        refused(&mut account, rifle, rifle, false),
        "an item is its own donor"
    );
    assert_eq!(
        refused(&mut account, rifle, 999, false),
        "no such donor"
    );
    assert_eq!(
        refused(&mut account, 999, donor, false),
        "no such item"
    );
    // Another item as the donor, and things that take no modifications.
    let pistol = account.kits[0].slots[7].unwrap().item_id;
    let ammo = account.kits[0].slots[8].unwrap().item_id;
    assert_eq!(
        refused(&mut account, rifle, pistol, false),
        "the donor is another item"
    );
    assert_eq!(
        refused(&mut account, ammo, ammo + 100, false),
        "no such donor"
    );
    assert_eq!(
        refused(&mut account, ammo, rifle, false),
        "not an item with modifications"
    );
    // A donor with more modifications.
    let better = give(&mut account, "ak_74m", &[2000, 2010]);
    assert_eq!(
        refused(&mut account, rifle, better, false),
        "the donor has more modifications"
    );
    // Three is the most.
    let full = give(&mut account, "ak_74m", &[2000, 2010, 2020]);
    assert_eq!(
        refused(&mut account, full, donor, false),
        "the most modifications already"
    );
    assert_eq!(
        refused(&mut account, full, full - 1, false),
        "the most modifications already"
    );
    // An equipped item while the account waits for a match.
    let slot = (0..23)
        .find(|&slot| Dictionary::shared().fits(dict("ak_74m"), slot))
        .unwrap();
    account.kits[1].slots[usize::from(slot)] = Some(KitSlot {
        item_id: donor,
        count: 1,
    });
    assert_eq!(
        refused(&mut account, rifle, donor, true),
        "an equipped item while waiting for a match"
    );
    // No money.
    account.generic_money = 4_999;
    assert_eq!(
        refused(&mut account, rifle, donor, false),
        "not enough money"
    );
    // Nothing was taken by any of it.
    account.generic_money = before.generic_money;
    assert_eq!(account.item(rifle), before.item(rifle));
    assert_eq!(account.item(donor), before.item(donor));

    // Out of the queue the equipped donor is used, and its slot empties.
    let crafted = craft(
        &mut account,
        rifle,
        donor,
        false,);
    assert!(crafted.is_ok());
    assert_eq!(account.kits[1].slots[usize::from(slot)], None);

    // The client is told with mode 0xFE: the item and nothing else.
    let message = lobby::permitted_crafted(rifle, Crafted::Failed);
    let mut expected = vec![0x83, 0x46, 0x09, 0xFE];
    expected.extend(rifle.to_le_bytes());
    assert_eq!(bytes(&message), expected);
    let mut client = client_of(&account);
    takes(&mut client, &message, &account);
}

#[test]
fn drops_and_pay_follow_the_modifications() {
    let mut rng = Rng::new(4);
    let mut account = rich();

    // A drop of rarity n has n modifications, and that is its rank.
    for rarity in 0..=3 {
        let item_id = account.add_item(dict("ak_74m"), FULL_CONDITION);
        let shown = roll_modifications(&mut account, item_id, rarity, &mut rng);
        assert_eq!(shown, rarity);
        let item = account.item(item_id).unwrap();
        assert_eq!(rank(item), usize::from(rarity));
    }
    // A camouflage takes none.
    let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
    assert_eq!(roll_modifications(&mut account, camo, 3, &mut rng), 0);
    assert!(account.item(camo).unwrap().modifications.is_empty());
    // And the client takes all of it.
    client_of(&account);

    // A kit with a golden rifle and premium trousers (their bonuses their
    // own modifications, as new ones have them): 10 % silver, 5 %
    // experience and 5 % reputation with the Black Market.
    let premium = account.add_item(dict("ak_74n_premium"), FULL_CONDITION);
    let trousers = account.add_item(dict("bm_legs_4_premium"), FULL_CONDITION);
    let dictionary = Dictionary::shared();
    for item_id in [premium, trousers] {
        let dict_id = account.item(item_id).unwrap().dict_id;
        let slot = (0..23)
            .find(|&slot| dictionary.fits(dict_id, slot))
            .unwrap();
        account.kits[1].slots[usize::from(slot)] = Some(KitSlot { item_id, count: 1 });
    }
    assert_eq!(kit_bonuses(&account, 0), Bonuses::default());
    let bonuses = kit_bonuses(&account, 1);
    assert!((bonuses.money - 0.1).abs() < 1e-6);
    assert!((bonuses.experience - 0.05).abs() < 1e-6);
    assert!((bonuses.reputation[1] - 0.05).abs() < 1e-6);
    assert_eq!(bonuses.reputation[0], 0.0);
    assert_eq!(kit_bonuses(&account, 9), Bonuses::default());
}

// ------------------------------------------------- few types, no reliability

/// What the account holds, money and items, for the sums.
fn holdings(account: &Account) -> (u32, usize) {
    (account.generic_money, account.inventory.len())
}

/// A backpack of the stock data (the unit tests' archive, without the edit
/// lists that give it a third type on live) rolls two types: with one of its
/// own the other is gained; with both held an upgrade is refused and takes
/// nothing, and the client is told as for any refusal.
#[test]
fn an_upgrade_of_an_item_with_nothing_left_to_roll_takes_nothing() {
    let table = Modifications::shared();
    for seed in 0..100 {
        let mut account = rich();
        let backpack = give(&mut account, "scav_back_1", &[1062]);
        let donor = give(&mut account, "scav_back_1", &[1063]);
        let before = holdings(&account);
        account.item_mut(backpack).unwrap().roll_seed = seed;
        let crafted = craft(&mut account, backpack, donor, false).unwrap();
        let Crafted::Added { modification, .. } = crafted else {
            panic!("{crafted:?}");
        };
        assert_eq!(table.modification(modification).unwrap().kind, 24);
        assert_eq!(holdings(&account).1, before.1 - 1);
    }
    let mut account = rich();
    let backpack = give(&mut account, "scav_back_1", &[1062, 1120]);
    let donor = give(&mut account, "scav_back_1", &[1063]);
    let before = account.clone();
    assert_eq!(
        craft(&mut account, backpack, donor, false),
        Err("nothing left to roll for the item")
    );
    assert_eq!(account, before);
    let mut client = client_of(&account);
    takes(
        &mut client,
        &lobby::permitted_crafted(backpack, Crafted::Failed),
        &account,
    );
    // Its others are offered other strengths of their own type.
    let rolled = reroll(&mut account, backpack, 1120).unwrap();
    assert!(
        rolled
            .choices
            .ids()
            .iter()
            .all(|&choice| table.modification(choice).unwrap().kind == 24)
    );
}

/// The owner, 2026-12-04: with three grades a type (live since
/// `three-grades-1.json`; here the test data, each type of five less its
/// two lowest), a helmet that holds all three of its types has two to offer
/// in place of one. Both are offered for the usual price; the client takes
/// the offer of two; a choice takes one of the two, a third place is none,
/// and Cancel keeps the old one. A rifle holding three of its many types is
/// offered three.
#[test]
fn a_reroll_offers_two_when_the_item_has_two() {
    let mut table = Modifications::shared().clone();
    let removed: Vec<u32> = (0..64)
        .flat_map(|kind| {
            let grades: Vec<u32> = table
                .modifications
                .iter()
                .filter(|row| row.kind == kind && row.drop_weight > 0.0)
                .map(|row| row.id)
                .collect();
            if grades.len() == 5 { grades[..2].to_vec() } else { Vec::new() }
        })
        .collect();
    table.modifications.retain(|row| !removed.contains(&row.id));
    let helmet_dict = dict("edge_helmet_5");
    let mut held: Vec<u32> = Vec::new();
    for row in table.candidates(helmet_dict, &[]) {
        let kind = |id: u32| table.modification(id).unwrap().kind;
        if held.iter().all(|&id| kind(id) != row.kind) {
            held.push(row.id);
        }
    }
    assert_eq!(held.len(), 3, "{held:?}");

    let mut account = rich();
    let helmet = give(&mut account, "edge_helmet_5", &held);
    let mut client = client_of(&account);
    let money = account.generic_money;
    let rolled = reroll_by(&table, &mut account, helmet, held[0]).unwrap();
    assert_eq!(rolled.choices.ids().len(), 2, "{:?}", rolled.choices);
    for &choice in rolled.choices.ids() {
        assert_ne!(choice, held[0]);
        let kind = |id: u32| table.modification(id).unwrap().kind;
        assert_eq!(kind(choice), kind(held[0]));
    }
    let price = table.reroll.price(item_level(helmet_dict));
    assert_eq!(rolled.paid, price);
    assert_eq!(account.generic_money, money - price);
    takes(
        &mut client,
        &lobby::permitted_reroll_result(helmet, rolled.choices, rolled.reroll_seconds),
        &account,
    );
    assert_eq!(reroll_window(&account, helmet).unwrap().offer, Some(rolled.choices));
    assert_eq!(
        choose_modifier(&mut account, helmet, held[0], 2),
        Err(ItemError::Reroll("no such choice"))
    );
    let chosen = choose_modifier(&mut account, helmet, held[0], 1).unwrap();
    assert_eq!(chosen.new_modification, rolled.choices.ids()[1]);
    assert_eq!(
        own_modifications(account.item(helmet).unwrap()),
        [rolled.choices.ids()[1], held[1], held[2]]
    );
    // Another of its types, kept by Cancel.
    let rolled = reroll_by(&table, &mut account, helmet, held[2]).unwrap();
    assert_eq!(rolled.choices.ids().len(), 2);
    let kept = choose_modifier(&mut account, helmet, held[2], KEEP_OLD_MODIFICATION).unwrap();
    assert_eq!(kept.new_modification, held[2]);
    assert_eq!(account.generic_money, money - 2 * price);

    let rifle = give(&mut account, "ak_74m", &[2002, 2012, 2022]);
    let rolled = reroll_by(&table, &mut account, rifle, 2012).unwrap();
    assert_eq!(rolled.choices.ids().len(), 3);
}

/// An item of few types (a backpack) gets two modifications at rarity 3,
/// and its rank says so.
#[test]
fn a_drop_of_an_item_of_few_types_has_what_it_rolls() {
    let mut rng = Rng::new(10);
    for _ in 0..200 {
        let mut account = rich();
        for (name, most) in [("ak_74m", 3), ("scav_back_1", 2), ("edge_torso_2", 3)] {
            let item_id = account.add_item(dict(name), FULL_CONDITION);
            let shown = roll_modifications(&mut account, item_id, 3, &mut rng);
            let held = own_modifications(account.item(item_id).unwrap());
            assert_eq!(held.len(), most, "{name}");
            assert_eq!(usize::from(shown), most, "{name}");
        }
        client_of(&account);
    }
}

/// The kinds of the item's own modifications, each once: `None` when one
/// is held twice.
fn own_kinds(item: &Item) -> Option<Vec<u8>> {
    let table = Modifications::shared();
    let mut kinds: Vec<u8> = own_modifications(item)
        .iter()
        .map(|&id| table.modification(id).expect("a row").kind)
        .collect();
    let all = kinds.len();
    kinds.sort_unstable();
    kinds.dedup();
    (kinds.len() == all).then_some(kinds)
}

/// The owner, 2026-12-04: reliability is gone from the game ("replace with
/// something, doesn't matter what ... make sure we don't duplicate bonuses").
/// At the load an owned one becomes the lowest grade of a kind the item rolls
/// and holds none of, the same for the same item every load; the item keeps
/// its rank, never holds a kind twice, and the client takes it. With no kind
/// left (a stock backpack holding its two kinds) it goes. The one changed
/// last follows it; a waiting offer keeps the choices that still fit, and is
/// drawn again when none is left or the one it replaces was reliability.
#[test]
fn a_reliability_bonus_becomes_another_kind_at_the_load() {
    let table = Modifications::shared();
    let mut kinds_given = std::collections::BTreeSet::new();
    for filler in 0..150 {
        let mut account = rich();
        account.next_item_id += filler;
        // Gold: reliability and two others; with the one changed last.
        let rifle = give(&mut account, "ak_74m", &[2000, 2093, 2010]);
        account.item_mut(rifle).unwrap().reroll.modification = 2093;
        // Its reliability being changed: the offer follows it.
        let pistol = give(&mut account, "ak_74m", &[2092, 2020]);
        account.item_mut(pistol).unwrap().reroll.offer =
            Some((2092, RerollChoices::new(&[2000, 2011, 2031]).unwrap()));
        // Another being changed, offered reliability (an offer from before
        // 2026-10-23): the other two stay offered.
        let offered = give(&mut account, "ak_74m", &[2000, 2010]);
        account.item_mut(offered).unwrap().reroll = Reroll {
            modification: 2000,
            offer: Some((2000, RerollChoices::new(&[2090, 2021, 2031]).unwrap())),
        };
        // Offered reliability alone: drawn again.
        let redrawn = give(&mut account, "ak_74m", &[2000, 2010]);
        account.item_mut(redrawn).unwrap().reroll = Reroll {
            modification: 2000,
            offer: Some((2000, RerollChoices::new(&[2091]).unwrap())),
        };
        // Gear: one other kind left, then none.
        let backpack = give(&mut account, "scav_back_1", &[1062, 1204]);
        let full = give(&mut account, "scav_back_1", &[1062, 1120, 1201]);
        let plain = give(&mut account, "ak_74m", &[2000]);
        let before = account.clone();

        let replaced = replace_retired_rolls(&mut account).unwrap();
        assert_eq!(replaced.len(), 4, "{replaced:?}");
        for item in &account.inventory {
            let own = own_modifications(item);
            assert!(own.iter().all(|&id| !retired_rolls::of_removed_kind(id)), "{own:?}");
            assert!(own_kinds(item).is_some(), "a kind twice: {own:?}");
            for &id in &own {
                let others: Vec<u32> = own.iter().copied().filter(|&other| other != id).collect();
                assert!(table.fits(item.dict_id, &others, id), "{id} on {own:?}");
            }
            if let Some((modification, choices)) = item.reroll.offer {
                assert!(own.contains(&modification));
                let others: Vec<u32> =
                    own.iter().copied().filter(|&id| id != modification).collect();
                for &choice in choices.ids() {
                    assert!(table.fits(item.dict_id, &others, choice), "{choice}");
                }
            }
        }
        // Each in place, the lowest grade of its kind; the rank kept.
        let rifle_own = own_modifications(account.item(rifle).unwrap());
        assert_eq!((rifle_own[0], rifle_own[2]), (2000, 2010));
        let new = rifle_own[1];
        let row = table.modification(new).unwrap();
        assert_eq!(
            table.modifications.iter().find(|other| other.kind == row.kind && other.rolls()).unwrap().id,
            new
        );
        kinds_given.insert(row.kind);
        assert_eq!(rank(account.item(rifle).unwrap()), 3);
        assert_eq!(account.item(rifle).unwrap().reroll.modification, new);
        let pistol_item = account.item(pistol).unwrap();
        assert_eq!(pistol_item.reroll.offer.unwrap().0, own_modifications(pistol_item)[0]);
        let offer = account.item(offered).unwrap().reroll.offer.unwrap();
        assert_eq!((offer.0, offer.1.ids()), (2000, &[2021, 2031][..]));
        let offer = account.item(redrawn).unwrap().reroll.offer.unwrap();
        assert_eq!(offer.0, 2000);
        assert!(!offer.1.ids().contains(&2091));
        assert_eq!(own_kinds(account.item(backpack).unwrap()).unwrap().len(), 2);
        // No kind left: taken off, the rank one fewer.
        assert_eq!(own_modifications(account.item(full).unwrap()), [1062, 1120]);
        assert!(replaced.contains(&Replaced { item_id: full, old: 1201, new: None }));
        assert_eq!(account.item(plain), before.item(plain));
        // The same every load, and a second run changes nothing.
        let mut again = before.clone();
        replace_retired_rolls(&mut again).unwrap();
        assert_eq!(again, account);
        let settled = account.clone();
        assert!(replace_retired_rolls(&mut account).unwrap().is_empty());
        assert_eq!(account, settled);
        assert!(!account.repair());
        client_of(&account);
    }
    // The draw reaches more than one kind.
    assert!(kinds_given.len() > 3, "{kinds_given:?}");
}

#[test]
fn a_loaded_item_is_made_safe() {
    let mut account = rich();
    let vest = give(&mut account, "edge_torso_2", &[]);
    let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
    let item = account.item_mut(vest).unwrap();
    // An id of no table, a defect's id as a modification and the other
    // way round, one twice, and four of its own.
    item.modifications = vec![
        (7, false),
        (3000, false),
        (1000, true),
        (1000, false),
        (1000, false),
        (4000, true),
        (1020, false),
        (1060, false),
        (1090, false),
    ];
    item.reroll = Reroll {
        modification: 2000,
        offer: Some((2000, RerollChoices::new(&[1, 2, 3]).unwrap())),
    };
    // A camouflage in a decal's slot, two in one slot, and a rifle.
    let camo_dict = u32::from(dict("camo_city"));
    let upgrade = |param| Upgrade {
        id: camo,
        a: camo_dict,
        value: 0,
        param,
    };
    item.upgrades = vec![upgrade(0), upgrade(3), upgrade(3)];
    assert!(account.repair());
    let item = account.item(vest).unwrap();
    assert_eq!(
        item.modifications,
        [(1000, false), (4000, true), (1020, false), (1060, false)]
    );
    assert_eq!(
        item.reroll,
        Reroll {
            modification: 0,
            offer: None
        }
    );
    assert_eq!(item.upgrades, [upgrade(3)]);
    // And it is stable, and the client takes it.
    assert!(!account.repair());
    client_of(&account);

    // An upgrade whose cosmetic is gone goes with it.
    account.inventory.retain(|item| item.item_id != camo);
    account.sync_kits();
    assert!(account.item(vest).unwrap().upgrades.is_empty());
}

// ------------------------------------------------------- golden weapons

const SILVER: u32 = golden::SILVER_BONUS;

#[test]
fn a_new_golden_weapon_has_the_silver_bonus_as_its_first_modification() {
    let mut account = rich();
    let rifle = account.add_item(dict("ak_74n_premium"), FULL_CONDITION);
    let item = account.item(rifle).unwrap();
    assert_eq!(item.modifications, [(SILVER, false)]);
    // The lobby's rank 1 (no base rarity), so it can be upgraded.
    assert_eq!(rank(item), 1);
    assert_eq!(item_params(item.dict_id).unwrap().base_rarity_level, 0);
    // The client takes it as it is.
    let client = client_of(&account);
    let shown = client
        .inventory()
        .iter()
        .find(|item| item.item_id == rifle)
        .unwrap();
    let shown: Vec<(u32, bool)> = shown
        .modifications
        .iter()
        .map(|m| (m.id, m.state))
        .collect();
    assert_eq!(shown, [(SILVER, false)]);
    // A plain rifle has none.
    let plain = account.add_item(dict("ak_74n"), FULL_CONDITION);
    assert!(account.item(plain).unwrap().modifications.is_empty());
    // Were one to drop, its rarity would count the silver bonus.
    let mut rng = Rng::new(5);
    let dropped = account.add_item(dict("ak_74n_premium"), FULL_CONDITION);
    assert_eq!(roll_modifications(&mut account, dropped, 2, &mut rng), 2);
    let held = own_modifications(account.item(dropped).unwrap());
    assert_eq!((held.len(), held[0]), (2, SILVER));
}

#[test]
fn a_golden_weapon_is_upgraded_like_its_plain_weapon() {
    let table = Modifications::shared();
    let (golden_rifle, plain_rifle) = (dict("ak_74n_premium"), dict("ak_74n"));
    // The plain weapon's price: the same item level.
    assert_eq!(item_level(golden_rifle), item_level(plain_rifle));
    let price = table.craft.price(item_level(plain_rifle));
    // The golden rifle (the silver bonus: rank 1) with a plain one as the
    // donor (rank 0): always one more, the silver bonus kept.
    for seed in 0..40 {
        let mut account = rich();
        let rifle = account.add_item(golden_rifle, FULL_CONDITION);
        let donor = account.add_item(plain_rifle, FULL_CONDITION);
        let mut client = client_of(&account);
        account.item_mut(rifle).unwrap().roll_seed = seed * 7 + 1;
        let crafted = craft(&mut account, rifle, donor, false).unwrap();
        assert_eq!(account.generic_money, 1_000_000 - price);
        assert!(account.item(donor).is_none());
        // It stays the golden rifle.
        let item = account.item(rifle).unwrap();
        assert_eq!(item.dict_id, golden_rifle);
        let held = own_modifications(item);
        let Crafted::Added { modification, .. } = crafted else {
            panic!("{crafted:?}");
        };
        assert_eq!(held, [SILVER, modification]);
        assert!(table.fits(plain_rifle, &[], modification));
        let message = lobby::permitted_crafted(rifle, crafted);
        takes(&mut client, &message, &account);
    }

    let mut account = rich();
    // A plain rifle takes a golden one as its donor too (the owner's rule of
    // 2026-10-22): the golden one is used up, the rifle stays plain.
    let plain = give(&mut account, "ak_74n", &[2000]);
    let golden = account.add_item(golden_rifle, FULL_CONDITION);
    assert!(craft(&mut account, plain, golden, false).is_ok());
    assert!(account.item(golden).is_none());
    assert_eq!(account.item(plain).unwrap().dict_id, dict("ak_74n"));
    // Two golden rifles, as two plain ones.
    let golden = account.add_item(golden_rifle, FULL_CONDITION);
    let other = account.add_item(golden_rifle, FULL_CONDITION);
    assert!(craft(&mut account, golden, other, false).is_ok());
    // Another weapon's plain copy is not its kin.
    let golden = account.add_item(golden_rifle, FULL_CONDITION);
    let ak_74m = give(&mut account, "ak_74m", &[]);
    assert_eq!(
        craft(&mut account, golden, ak_74m, false),
        Err("the donor is another item")
    );
    // The silver bonus counts as a modification: a donor with two is
    // more, and two more make three, the most.
    let better = give(&mut account, "ak_74n", &[2000, 2010]);
    assert_eq!(
        craft(&mut account, golden, better, false),
        Err("the donor has more modifications")
    );
    let full = account.add_item(golden_rifle, FULL_CONDITION);
    account
        .item_mut(full)
        .unwrap()
        .modifications
        .extend([(2000, false), (2010, false)]);
    assert_eq!(
        craft(&mut account, full, ak_74m, false),
        Err("the donor is another item")
    );
    let donor = give(&mut account, "ak_74n", &[]);
    assert_eq!(
        craft(&mut account, full, donor, false),
        Err("the most modifications already")
    );
}

#[test]
fn the_silver_bonus_of_a_golden_weapon_rerolls_like_any_modification() {
    let table = Modifications::shared();
    let mut account = rich();
    let rifle = account.add_item(dict("ak_74n_premium"), FULL_CONDITION);
    // The plain weapon's prices.
    let level = item_level(dict("ak_74n"));
    let window = reroll_window(&account, rifle).unwrap();
    assert_eq!(window.cost, table.reroll.price(level));
    let mut client = client_of(&account);
    let rolled = reroll(&mut account, rifle, SILVER).unwrap();
    // Three of the plain weapon's, none of them the silver bonus (the one
    // row of its kind, which it replaces; it rolls since 2026-12-07).
    for &choice in rolled.choices.ids() {
        assert_ne!(choice, SILVER);
        assert!(table.fits(dict("ak_74n"), &[], choice), "{choice}");
    }
    let message = lobby::permitted_reroll_result(rifle, rolled.choices, rolled.reroll_seconds);
    takes(&mut client, &message, &account);
    let chosen = choose_modifier(&mut account, rifle, SILVER, 2).unwrap();
    assert_eq!(chosen.new_modification, rolled.choices.ids()[2]);
    let item = account.item(rifle).unwrap();
    assert_eq!(own_modifications(item), [rolled.choices.ids()[2]]);
    // And without it, no more silver.
    assert_eq!(table.bonuses(item.dict_id, &item.modifications).money, 0.0);
}

// ------------------------------------------------------- premium armour

const EXPERIENCE: u32 = golden::EXPERIENCE_BONUS;
const BM_REPUTATION: u32 = golden::BLACK_MARKET_REPUTATION_BONUS;

#[test]
fn a_new_premium_armour_piece_has_its_bonuses_as_its_own_modifications() {
    let table = Modifications::shared();
    let mut account = rich();
    let jacket = account.add_item(dict("bm_torso_4_premium"), FULL_CONDITION);
    let item = account.item(jacket).unwrap();
    assert_eq!(
        item.modifications,
        [(EXPERIENCE, false), (BM_REPUTATION, false)]
    );
    // The lobby's rank 2 (no base rarity): one more place to craft.
    assert_eq!(rank(item), 2);
    assert_eq!(item_params(item.dict_id).unwrap().base_rarity_level, 0);
    // It pays as before: 5 % experience, 5 % with the Black Market; its
    // plain piece's default (a pocket) is still the config's.
    let bonuses = table.bonuses(item.dict_id, &item.modifications);
    assert!((bonuses.experience - 0.05).abs() < 1e-6);
    assert!((bonuses.reputation[1] - 0.05).abs() < 1e-6);
    assert_eq!(bonuses.money, 0.0);
    assert_eq!(
        item_params(item.dict_id).unwrap().default_modifications,
        item_params(dict("bm_torso_4"))
            .unwrap()
            .default_modifications
    );
    // The client takes it as it is.
    let client = client_of(&account);
    let shown = client
        .inventory()
        .iter()
        .find(|item| item.item_id == jacket)
        .unwrap();
    let shown: Vec<u32> = shown.modifications.iter().map(|m| m.id).collect();
    assert_eq!(shown, [EXPERIENCE, BM_REPUTATION]);
    // The plain piece has none of its own.
    let plain = account.add_item(dict("bm_torso_4"), FULL_CONDITION);
    assert!(account.item(plain).unwrap().modifications.is_empty());
}

#[test]
fn a_premium_armour_piece_is_upgraded_and_rerolled_like_its_plain_piece() {
    let table = Modifications::shared();
    let (premium, plain) = (dict("bm_legs_4_premium"), dict("bm_legs_4"));
    assert_eq!(item_level(premium), item_level(plain));
    // Its plain piece as the donor: it stays the premium piece.
    let mut seen_added = false;
    for seed in 0..40 {
        let mut account = rich();
        let legs = account.add_item(premium, FULL_CONDITION);
        let donor = account.add_item(plain, FULL_CONDITION);
        account.item_mut(legs).unwrap().roll_seed = seed * 5 + 2;
        let crafted = craft(&mut account, legs, donor, false).unwrap();
        assert!(account.item(donor).is_none());
        let item = account.item(legs).unwrap();
        assert_eq!(item.dict_id, premium);
        if let Crafted::Added { modification, .. } = crafted {
            seen_added = true;
            assert_eq!(
                own_modifications(item),
                [EXPERIENCE, BM_REPUTATION, modification]
            );
            assert!(table.fits(plain, &[], modification));
        }
    }
    assert!(seen_added);
    // The premium piece is a donor for its plain one too (used up), never
    // another piece. As any donor it may hold no more modifications than the
    // item (the game's own rule): the plain piece holds as many here.
    let mut account = rich();
    let legs = account.add_item(premium, FULL_CONDITION);
    let plain_legs = account.add_item(plain, FULL_CONDITION);
    let held = account.item(legs).unwrap().modifications.clone();
    account.item_mut(plain_legs).unwrap().modifications = held;
    let crafted = craft(&mut account, plain_legs, legs, false);
    assert!(crafted.is_ok(), "{crafted:?}");
    assert!(account.item(legs).is_none());
    let legs = account.add_item(premium, FULL_CONDITION);
    let other = give(&mut account, "scav_legs_4", &[]);
    assert_eq!(
        craft(&mut account, legs, other, false),
        Err("the donor is another item")
    );

    // A premium bonus rerolls like any modification: three of the plain
    // piece's offered, never a premium bonus (drop weight 0).
    let mut client = client_of(&account);
    let rolled = reroll(&mut account, legs, BM_REPUTATION).unwrap();
    for &choice in rolled.choices.ids() {
        assert!(choice != EXPERIENCE && choice != BM_REPUTATION);
        assert!(table.fits(plain, &[], choice), "{choice}");
    }
    let message = lobby::permitted_reroll_result(legs, rolled.choices, rolled.reroll_seconds);
    takes(&mut client, &message, &account);
    choose_modifier(&mut account, legs, BM_REPUTATION, 0).unwrap();
    let item = account.item(legs).unwrap();
    assert_eq!(own_modifications(item), [EXPERIENCE, rolled.choices.ids()[0]]);
    assert_eq!(
        table.bonuses(item.dict_id, &item.modifications).reputation[1],
        0.0
    );
}

#[test]
fn a_decal_placed_on_a_weapon_asks_for_the_account() {
    let mut account = rich();
    let rifle = give(&mut account, "ak_74m", &[]);
    let decal_id = account.add_item(decal(), FULL_CONDITION);
    // A decal on the rifle (the data patch gives weapons `decal_available`).
    account.item_mut(rifle).unwrap().upgrades.push(Upgrade {
        id: decal_id,
        a: u32::from(decal()),
        value: 0,
        param: 0,
    });
    let revision = account.kits[0].revision;
    account.kits[0].slots[7] = Some(KitSlot {
        item_id: rifle,
        count: 1,
    });
    assert_eq!(
        place_upgrade(&mut account, rifle, decal_id, 0x0102_0304_0506_0708).unwrap(),
        Placed::Upgrade { weapon: true }
    );
    let held = account.item(rifle).unwrap().upgrades[0];
    assert_eq!((held.value, held.param), (0x0102_0304_0506_0708, 0));
    assert_ne!(account.kits[0].revision, revision);
}

/// A weapon's upgrades are the weapon kit's (`survarium::v026g::weapon_kit`):
/// six logical slots kept in the account, at most three records on the
/// wire, which the strict client model holds; an account saved before the
/// kit (a rifle's decal in 0, its camouflage in 2, its scope in 3: the
/// logical slots are those it was saved in) needs no rewrite, it is sent
/// packed. Armour keeps three records sent as they are.
#[test]
fn a_weapons_upgrades_go_to_the_client_packed_in_the_weapon_kit() {
    use survarium::v026g::weapon_kit::{self, KIT_MAGIC};
    let mut account = rich();
    let rifle = give(&mut account, "ak_74m", &[]);
    let vest = give(&mut account, "edge_torso_2", &[]);
    assert!(is_weapon(dict("ak_74m")) && !is_weapon(dict("edge_torso_2")));
    assert_eq!(upgrade_capacity(dict("ak_74m")), 7);
    assert_eq!(upgrade_capacity(dict("edge_torso_2")), limits::UPGRADES);
    let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
    let scope = account.add_item(69, FULL_CONDITION);
    let first = account.add_item(decal(), FULL_CONDITION);
    let saved = vec![
        Upgrade {
            id: first,
            a: decal().into(),
            value: 0x0102_0304,
            param: 0,
        },
        Upgrade {
            id: camo,
            a: dict("camo_city").into(),
            value: 0,
            param: 2,
        },
        Upgrade {
            id: scope,
            a: 362,
            value: 0,
            param: 3,
        },
    ];
    account.item_mut(rifle).unwrap().upgrades = saved.clone();
    account.item_mut(vest).unwrap().upgrades = vec![Upgrade {
        id: camo,
        a: dict("camo_city").into(),
        value: 0,
        param: 3,
    }];
    let sent = wire::item_descr(account.item(rifle).unwrap()).upgrades;
    let kit = u64::from(KIT_MAGIC) << 56 | 3 << 48 | u64::from(dict("camo_city"));
    assert_eq!(
        sent.iter()
            .map(|u| (u.id, u.a, u.value, u.param))
            .collect::<Vec<_>>(),
        [
            (first, u32::from(decal()), 0x0102_0304, 0),
            (scope, 362, kit, 3)
        ]
    );
    // unpacked: the account's own, the camouflage named by its dict id
    let logical = weapon_kit::unpack(&sent).expect("a kit the client takes");
    assert_eq!(
        logical.iter().map(|u| (u.a, u.param)).collect::<Vec<_>>(),
        [
            (u32::from(decal()), 0),
            (u32::from(dict("camo_city")), 2),
            (362, 3)
        ]
    );
    // the vest's camouflage as it is (slot 3, value 0: no kit)
    let vest_sent = wire::item_descr(account.item(vest).unwrap()).upgrades;
    assert_eq!((vest_sent[0].param, vest_sent[0].value), (3, 0));
    assert!(!weapon_kit::is_kit(&vest_sent[0]));
    // the client takes it; the account was not rewritten
    let client = client_of(&account);
    let held = client
        .inventory()
        .iter()
        .find(|item| item.item_id == rifle)
        .unwrap();
    assert_eq!(held.upgrades, sent);
    assert_eq!(account.item(rifle).unwrap().upgrades, saved);
}

/// Two items of one camouflage, the higher on a scoped rifle: the window
/// shows the lowest item of that dict id (the kit names the dict id alone,
/// `docs/notes/weapon-kit.md`), and taking it off takes off the one the
/// rifle holds. Armour still needs the item it holds.
#[test]
fn a_weapons_camouflage_named_by_its_kit_comes_off_by_its_dict_id() {
    let mut account = rich();
    let rifle = give(&mut account, "ak_74m", &[]);
    let vest = give(&mut account, "edge_torso_2", &[]);
    let lower = account.add_item(dict("camo_city"), FULL_CONDITION);
    let worn = account.add_item(dict("camo_city"), FULL_CONDITION);
    let scope = account.add_item(69, FULL_CONDITION);
    assert!(lower < worn);
    let camo = |id| Upgrade {
        id,
        a: dict("camo_city").into(),
        value: 0,
        param: 2,
    };
    let scoped = Upgrade {
        id: scope,
        a: 362,
        value: 0,
        param: 3,
    };
    account.item_mut(rifle).unwrap().upgrades = vec![scoped, camo(worn)];
    account.item_mut(vest).unwrap().upgrades = vec![Upgrade {
        param: 3,
        ..camo(worn)
    }];
    assert_eq!(
        detach_upgrade(&mut account, rifle, lower),
        Ok(Detached::Off)
    );
    assert_eq!(account.item(rifle).unwrap().upgrades, [scoped]);
    // the vest keeps it; on armour another item of its dict id is refused
    assert_eq!(
        detach_upgrade(&mut account, vest, lower),
        Err(ItemError::Upgrade("the cosmetic is not on that item"))
    );
    assert_eq!(account.item(vest).unwrap().upgrades.len(), 1);
    // nothing of that dict id on the rifle any more: refused
    assert_eq!(
        detach_upgrade(&mut account, rifle, lower),
        Err(ItemError::Upgrade("the cosmetic is not on that item"))
    );
    // the item itself still comes off by its id
    account.item_mut(rifle).unwrap().upgrades = vec![scoped, camo(worn)];
    assert_eq!(detach_upgrade(&mut account, rifle, worn), Ok(Detached::Off));
    assert_eq!(account.item(rifle).unwrap().upgrades, [scoped]);
}

/// A retired copy's look (the owner, 2026-12-06) is given once to an
/// account, however many copies it had: the two made plain share one, which
/// stays in the inventory when the gun takes no camouflage (the test data's
/// guns take none); a second run changes nothing.
#[test]
fn a_retired_copys_look_is_given_once() {
    let mut dictionary = Dictionary::shared().clone();
    let (copy, plain, look) = (dict("sr3m_premium"), dict("sr3m"), dict("camo_city"));
    let entry = dictionary.items.iter_mut().find(|item| item.dict_id == copy).unwrap();
    entry.retired_for = Some(survarium::v026g::dictionary::Retired { plain, look: Some(look) });
    let mut account = Account::new("Alice");
    let guns = [account.add_item(copy, FULL_CONDITION), account.add_item(copy, FULL_CONDITION)];
    let done = retired_items_to_plain_with(&mut account, &dictionary);
    assert_eq!(done.made.iter().map(|made| made.item_id).collect::<Vec<_>>(), guns);
    let [given] = &done.looks[..] else { panic!("one look: {:?}", done.looks) };
    assert_eq!((given.dict_id, given.owned, given.worn_by.as_slice()), (look, false, &[][..]));
    assert_eq!(account.inventory.iter().filter(|item| item.dict_id == look).count(), 1);
    assert!(account.inventory.iter().all(|item| item.dict_id != copy));
    assert_eq!(retired_items_to_plain_with(&mut account, &dictionary), Retirement::default());
}

/// A retired armour copy's look (the owner, 2026-12-07) goes into the plain
/// piece's camouflage slot (3, not a weapon's 2) where it is empty; a piece
/// that wears another camouflage keeps it, and the look stays in the
/// inventory for it.
#[test]
fn a_retired_armour_copys_look_goes_on_the_piece() {
    let mut dictionary = Dictionary::shared().clone();
    let (copy, plain, look) = (dict("bm_torso_4_premium"), dict("bm_torso_4"), dict("camo_city"));
    let entry = dictionary.items.iter_mut().find(|item| item.dict_id == copy).unwrap();
    entry.retired_for = Some(survarium::v026g::dictionary::Retired { plain, look: Some(look) });
    let mut account = Account::new("Alice");
    let bare = account.add_item(copy, FULL_CONDITION);
    let dressed = account.add_item(copy, FULL_CONDITION);
    let desert = account.add_item(dict("camo_desert"), FULL_CONDITION);
    assert!(attach_upgrade(&mut account, dressed, desert, modifications::CAMO_SLOT).is_ok());
    let done = retired_items_to_plain_with(&mut account, &dictionary);
    assert_eq!(done.made.iter().map(|made| made.item_id).collect::<Vec<_>>(), [bare, dressed]);
    let [given] = &done.looks[..] else { panic!("one look: {:?}", done.looks) };
    assert_eq!((given.dict_id, given.owned, given.worn_by.as_slice()), (look, false, &[bare][..]));
    let worn = |item: u32| -> Vec<(u32, u8)> {
        account.item(item).unwrap().upgrades.iter().map(|held| (held.a, held.param)).collect()
    };
    assert_eq!(worn(bare), [(u32::from(look), modifications::CAMO_SLOT)]);
    assert_eq!(worn(dressed), [(u32::from(dict("camo_desert")), modifications::CAMO_SLOT)]);
    assert!([bare, dressed].iter().all(|&item| account.item(item).unwrap().dict_id == plain));
    assert_eq!(retired_items_to_plain_with(&mut account, &dictionary), Retirement::default());
}

/// `46 05` with a scope item as host and upgrade: its reticle, held against its lists; anything
/// else refused with nothing changed.
#[test]
fn a_scope_items_reticle_is_set_through_46_05() {
    use survarium::v026g::reticles::fixtures;
    const LEUPOLD: u16 = 69;
    const PSO: u16 = 304;
    let reticles = fixtures::reticles(&[LEUPOLD]);
    let modules = Modules::shared();
    let mut account = Account::new("Reticle");
    let scope = account.add_item(LEUPOLD, FULL_CONDITION);
    let plain = account.add_item(PSO, FULL_CONDITION);
    let numbers = |pattern, size, colour, brightness| Numbers {
        pattern,
        size,
        colour,
        brightness,
    };
    let value = |n: Numbers| n.value();
    let chosen = numbers(1, 3, 1, 10);
    assert_eq!(
        place_upgrade_with(&mut account, modules, &reticles, scope, scope, value(chosen)),
        Ok(Placed::Reticle)
    );
    assert_eq!(account.reticles.of(scope).numbers(), chosen);
    let before = account.clone();
    for (item, raw) in [
        // past a list, or a brightness over 10
        (scope, value(numbers(2, 0, 0, 6))),
        (scope, value(numbers(0, 4, 0, 6))),
        (scope, value(numbers(0, 0, 2, 6))),
        (scope, value(numbers(0, 0, 0, 11))),
        // no mark, or bytes past the four
        (scope, 0x0000_0000_0100_0101),
        (scope, value(chosen) | 1 << 40),
        // a scope item with no lists, an item the account lacks
        (plain, value(numbers(0, 0, 0, 6))),
        (999, value(numbers(0, 0, 0, 6))),
    ] {
        assert!(
            place_upgrade_with(&mut account, modules, &reticles, item, item, raw).is_err(),
            "{item} {raw:#x}"
        );
        assert_eq!(account, before);
    }
    // The default again: no choice is kept.
    let default = survarium::v026g::reticles::Reticle::DEFAULT.value();
    assert_eq!(
        place_upgrade_with(&mut account, modules, &reticles, scope, scope, default),
        Ok(Placed::Reticle)
    );
    assert_eq!(account.reticles.chosen().count(), 0);
}
