//! Pocket capacity. The armour's 173 / 174 grades and the learned skills' block (62 / 63) open pockets and cells,
//! the config caps each group; a `45 00` pocket entry that does not fit is refused (as the client popup refuses it), and
//! pockets left over the capacity by an armour change, a skill reset or old stored data are lowered, with an 87.

mod support;

use accounts::{AccountId, UID_BASE};
use game_data::GameData;
use protocol::c2s::{EquipEntry, Inventory45 as Q45, Request};
use protocol::s2c::*;
use support::*;

fn gd() -> GameData {
    game_data::testing::tables()
}

fn env() -> (tempfile::TempDir, Env) {
    let dir = tempfile::tempdir().unwrap();
    let e = Env::new(&dir.path().join("srp.sqlite"));
    (dir, e)
}

fn entry(item: u32, dict: u16, from: u8, to: u8, count: u32) -> EquipEntry {
    EquipEntry { item, dict, from, to, count, x: 1 }
}

fn equip(c: &mut Client, e: &mut Env, entries: Vec<EquipEntry>) -> Vec<S2c> {
    c.send(Request::Inventory(Q45::Equip { profile: 1, entries, c1: 1, c2: 1 }));
    e.pump(&mut [&mut *c]);
    c.take()
}

/// The pockets of the current profile: slot -> (dict, units).
fn pockets(e: &Env, a: AccountId) -> Vec<(u8, u16, u32)> {
    let p = e.store.load_profile(a).unwrap();
    p.slots
        .iter()
        .filter(|(s, _)| (13..=20).contains(*s))
        .map(|(s, u)| (*s, p.item(*u).unwrap().dict_id, p.slot_rounds.get(s).copied().unwrap_or(1)))
        .collect()
}

/// The pocket slots and units the last 87 of a batch shows for profile 1.
fn shown(m: &[S2c]) -> Vec<(u8, u16)> {
    let a = m.iter().rev().find_map(|x| if let S2c::Account(a) = x { Some(a) } else { None }).expect("an 87");
    a.body.profiles[0].slots.iter().filter(|(s, _)| (13..=20).contains(*s)).map(|(s, (_, n))| (*s, *n)).collect()
}

/// The starter torso (31: 173 grade 1, 174 grade 2 = one pocket, two cells) plus the "Wanderer" container (199: 173 / 174
/// grade 1 each = one more pocket, one more cell) in its slot; stacks of two drug items (66, 65: one cell each).
/// Returns (container uid, its slot, 66 uid, 65 uid).
fn wanderer(e: &Env, a: AccountId) -> (u32, u8, u32, u32) {
    let g = gd();
    let slot = (0..=6u8).find(|s| g.slot_allows(*s, 199)).expect("a slot for the container");
    e.store
        .update_profile(a, |p| {
            let bag = p.add_item(199, 199);
            p.slots.insert(slot, bag);
            let (b, m) = (p.add_item(66, 5), p.add_item(65, 5));
            Ok::<_, ()>((bag, slot, b, m))
        })
        .unwrap()
}

#[test]
fn the_armour_opens_the_pockets_and_a_pocket_that_does_not_fit_is_refused() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let mut c = e.client("test");
    e.sign_in(&mut c);
    let (bag, slot, b, m) = wanderer(&e, c.account);
    // two pockets, three cells: 66 x 2 and 65 x 1 fit
    equip(&mut c, &mut e, vec![entry(b, 66, 100, 13, 2), entry(m, 65, 100, 14, 1)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2), (14, 65, 1)]);
    // a third pocket: no free pocket; one more unit in pocket 14: over the depth
    let msgs = equip(&mut c, &mut e, vec![entry(m, 65, 100, 15, 1)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2), (14, 65, 1)], "refused");
    assert_eq!(shown(&msgs), vec![(13, 2), (14, 1)], "the 87 shows the real pockets");
    equip(&mut c, &mut e, vec![entry(m, 65, 14, 14, 2)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2), (14, 65, 1)], "over the depth: refused");
    // controls: moving a pocket and lowering a count are fine
    equip(&mut c, &mut e, vec![entry(m, 65, 14, 15, 1)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2), (15, 65, 1)]);
    // the container comes off: one pocket, two cells left: the second pocket is emptied, 87 shows it (a container taken off)
    let msgs = equip(&mut c, &mut e, vec![entry(bag, 199, slot, 100, 0)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2)]);
    assert_eq!(shown(&msgs), vec![(13, 2)]);
    assert!(e.store.load_profile(c.account).unwrap().item(m).is_some_and(|i| i.count == 5), "the items stay in the inventory");
    // one request that puts the container on and fills the second pocket: judged on the armour it leaves on
    equip(&mut c, &mut e, vec![entry(m, 65, 100, 14, 1), entry(bag, 199, 100, slot, 0)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2), (14, 65, 1)]);
}

#[test]
fn a_group_keeps_its_cell_cap() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let g = gd();
    let mut c = e.client("test");
    e.sign_in(&mut c);
    // enough pockets and depth from crafted 173 / 174 grades on the torso; grenades (5, 733) hold 2 cells together
    let (a, b) = e
        .store
        .update_profile(c.account, |p| {
            p.mods.insert(UID_BASE + 2, vec![(173, 3), (174, 6)]);
            Ok::<_, ()>((p.add_item(5, 5), p.add_item(733, 5)))
        })
        .unwrap();
    assert_eq!(g.craft.pocket_group(5).unwrap().0.name, "grenade");
    equip(&mut c, &mut e, vec![entry(a, 5, 100, 13, 1), entry(b, 733, 100, 14, 2)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 5, 1), (14, 733, 1)], "the second grenade pocket is lowered to the group's 2 cells");
    // the group is full: a third grenade pocket is refused, a drug pocket still fits
    let d = e.store.update_profile(c.account, |p| Ok::<_, ()>(p.add_item(66, 5))).unwrap();
    equip(&mut c, &mut e, vec![entry(a, 5, 100, 15, 1)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 5, 1), (14, 733, 1)], "refused");
    equip(&mut c, &mut e, vec![entry(d, 66, 100, 15, 1)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 5, 1), (14, 733, 1), (15, 66, 1)]);
}

#[test]
fn supply_pocket_opens_one_more_pocket_and_its_reset_lowers_the_pockets() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let mut c = e.client("test");
    // 353 Supply Pocket learned (20 points in branch 3 first), the container worn
    e.store
        .update_profile(c.account, |p| {
            p.xp = 50_000_000;
            for (s, n) in [(312u16, 5u8), (313, 5), (331, 5), (332, 5), (353, 1)] {
                p.skills.insert(s, n);
            }
            Ok::<_, ()>(())
        })
        .unwrap();
    e.sign_in(&mut c);
    let (_, _, b, m) = wanderer(&e, c.account);
    let x = e.store.update_profile(c.account, |p| Ok::<_, ()>(p.add_item(66, 5))).unwrap();
    // three pockets now (1 + 1 + skill 62), three cells
    equip(&mut c, &mut e, vec![entry(b, 66, 100, 13, 1), entry(m, 65, 100, 14, 1), entry(x, 66, 100, 15, 1)]);
    assert_eq!(pockets(&e, c.account).len(), 3, "the third pocket of Supply Pocket");
    // the reset of branch 3 (wire branch 2): two pockets again, the third is emptied; one 87, already lowered
    c.send(Request::SkillReset { branch: 2, payment: 0 });
    e.pump(&mut [&mut c]);
    let msgs = c.take();
    assert_eq!(pockets(&e, c.account).len(), 2);
    assert_eq!(msgs.iter().filter(|x| x.id() == 0x87).count(), 1, "one 87: {:?}", msgs.iter().map(|x| x.id()).collect::<Vec<_>>());
    assert_eq!(shown(&msgs).len(), 2, "the 87 shows two pockets");
}

/// A request is judged on the slot table it leaves, not on the order of its entries: with both pockets full, one
/// request that fills a third slot and empties another fits; placing first and taking out after is the same request.
#[test]
fn a_request_is_judged_on_its_final_pockets_whatever_the_entry_order() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let mut c = e.client("test");
    e.sign_in(&mut c);
    let (_, _, b, m) = wanderer(&e, c.account);
    equip(&mut c, &mut e, vec![entry(b, 66, 100, 13, 2), entry(m, 65, 100, 14, 1)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2), (14, 65, 1)], "two pockets, three cells: full");
    // place into 15 first, take 14 out after
    equip(&mut c, &mut e, vec![entry(m, 65, 100, 15, 1), entry(m, 65, 14, 100, 0)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2), (15, 65, 1)], "the final table fits");
    // a request whose final table does not fit: the entry is lowered to what fits (one cell left: 2 asked -> 1)
    equip(&mut c, &mut e, vec![entry(m, 65, 15, 100, 0), entry(m, 65, 100, 14, 2)]);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2), (14, 65, 1)], "lowered to the one cell left");
}

#[test]
fn pockets_stored_over_the_capacity_are_lowered_at_sign_in() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let mut c = e.client("test");
    // the starter torso only (one pocket, two cells), five units in two pockets stored by an older server
    e.store
        .update_profile(c.account, |p| {
            let b = p.add_item(66, 9);
            p.slots.insert(13, b);
            p.slot_rounds.insert(13, 5);
            p.slots.insert(14, b);
            p.slot_rounds.insert(14, 1);
            // a pocket the lobby does not draw and the match does not load (slots 18, 19): it only takes capacity
            p.slots.insert(18, b);
            p.slot_rounds.insert(18, 1);
            Ok::<_, ()>(())
        })
        .unwrap();
    let msgs = e.sign_in(&mut c);
    assert_eq!(pockets(&e, c.account), vec![(13, 66, 2)]);
    assert_eq!(shown(&msgs), vec![(13, 2)], "the login 87 shows the lowered pocket");
}
