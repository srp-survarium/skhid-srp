//! A squad mate's look. Every request that changes what a mate's lobby character is built from (equipment, profile,
//! preset, weapon skin, camouflage / decals, modules, upgrades, face / name) sends the other members an AE whose record
//! carries the new profile version (their client then asks `33` itself). Held back while the mate is in a match or the
//! squad is a PvE squad, and sent when that ends; requests that change nothing a mate sees send none.

mod support;

use accounts::{public_id, AccountId, UID_BASE};
use game_data::GameData;
use protocol::c2s::{Account48, EquipEntry, Event53, Inventory45 as Q45, ModuleAction, Play5B, Presets58, Pve5F, Request, Shop46 as Q46, Squad49, Workshop60};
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

fn up(e: &mut Env, name: &str) -> Client {
    let mut c = e.client(name);
    e.sign_in(&mut c);
    c
}

/// `who` invites `target`, the target accepts, the inviter's client sends 49 02 (squads.rs tests).
fn join(e: &mut Env, who: &mut Client, target: &mut Client) {
    let (pw, pt) = (public_id(who.account), public_id(target.account));
    who.send(Request::People { id: pt, kind: 2, text: String::new() });
    e.pump(&mut [&mut *who, &mut *target]);
    target.take();
    target.send(Request::People { id: pw, kind: 3, text: String::new() });
    e.pump(&mut [&mut *who, &mut *target]);
    who.take();
    who.send(Request::Squad(Squad49::Accepted { player: pt }));
    e.pump(&mut [&mut *who, &mut *target]);
    who.take();
    target.take();
    assert_eq!(e.server.registry.squads.squad_of(who.account).map(|s| s.members.len()), Some(2));
}

/// The profile version the AE / 88 carry for `a` now.
fn version(e: &Env, a: AccountId) -> u32 {
    let p = e.store.load_profile(a).unwrap();
    let name = e.store.account(a).unwrap().unwrap().name;
    lobby_server::build::wire_version(&gd(), &p, &name)
}

/// The record of `of` in the last AE of a batch: (profile version, name).
fn mate_record(m: &[S2c], of: AccountId) -> Option<(u32, String)> {
    let s = m.iter().rev().find_map(|x| if let S2c::Squad(s) = x { Some(s.clone()) } else { None })?;
    s.squad?.members.iter().find(|r| r.account_id == public_id(of)).map(|r| (r.profile_version, r.name.clone()))
}

fn aes(m: &[S2c]) -> usize {
    m.iter().filter(|x| matches!(x, S2c::Squad(_))).count()
}

/// `a` sends `reqs`; the mate `b` gets exactly one AE whose record for `a` carries `a`'s new version (different from the
/// one before), and `a` itself gets none.
fn changes_look(e: &mut Env, a: &mut Client, b: &mut Client, reqs: Vec<Request>, what: &str) {
    a.take();
    b.take();
    let before = version(e, a.account);
    for r in reqs {
        a.send(r);
        e.pump(&mut [&mut *a, &mut *b]);
    }
    let m = b.take();
    let now = version(e, a.account);
    assert_ne!(now, before, "{what}: the version changed");
    assert_eq!(aes(&m), 1, "{what}: one AE to the mate: {m:?}");
    assert_eq!(mate_record(&m, a.account).map(|r| r.0), Some(now), "{what}: the AE carries the new version");
    assert_eq!(aes(&a.take()), 0, "{what}: no AE to the changer");
}

/// `a` sends `reqs`; the mate `b` gets no AE.
fn no_ae(e: &mut Env, a: &mut Client, b: &mut Client, reqs: Vec<Request>, what: &str) {
    a.take();
    b.take();
    for r in reqs {
        a.send(r);
        e.pump(&mut [&mut *a, &mut *b]);
    }
    assert_eq!(aes(&b.take()), 0, "{what}: no AE to the mate");
}

fn equip(item: u32, dict: u16, from: u8, to: u8) -> Request {
    Request::Inventory(Q45::Equip { profile: 1, entries: vec![EquipEntry { item, dict, from, to, count: 0, x: 1 }], c1: 1, c2: 1 })
}

fn squad_of_two(e: &mut Env) -> (Client, Client) {
    let (mut a, mut b) = (up(e, "alpha"), up(e, "bravo"));
    e.handshake(&mut a);
    e.handshake(&mut b);
    join(e, &mut a, &mut b);
    (a, b)
}

#[test]
fn equipment_profiles_presets_and_the_face_reach_the_squad_mate() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let (mut a, mut b) = squad_of_two(&mut e);
    // 45 00: the torso off, and on again (slot 2 <-> inventory 100)
    changes_look(&mut e, &mut a, &mut b, vec![equip(UID_BASE + 2, 31, 2, 100)], "45 00 unequip");
    changes_look(&mut e, &mut a, &mut b, vec![equip(UID_BASE + 2, 31, 100, 2)], "45 00 equip");
    // 58 load: a preset with the torso, the torso off, then the preset brings it back
    a.send(Request::Presets(Presets58::Create { name: "Rush".into(), profile: 1 }));
    a.send(equip(UID_BASE + 2, 31, 2, 100));
    e.pump(&mut [&mut a, &mut b]);
    let pid = e.store.presets(a.account).unwrap()[0].id;
    changes_look(&mut e, &mut a, &mut b, vec![Request::Presets(Presets58::Load { profile: 1, preset: pid })], "58 preset load");
    // 48 03 buys a profile slot: the worn profile does not change, the mate sees nothing new
    no_ae(&mut e, &mut a, &mut b, vec![Request::Account(Account48::BuyPreset { a: 1 })], "48 03 buy");
    // 48 02 switches to it (empty), 48 01 disables it: back to profile 1
    changes_look(&mut e, &mut a, &mut b, vec![Request::Account(Account48::ProfileChanged { profile: 2 })], "48 02 switch");
    changes_look(&mut e, &mut a, &mut b, vec![Request::Account(Account48::EnableProfile { profile: 2, enable: 0 })], "48 01 disable the current");
    // 48 05 nickname + face (paid with gold): no 87 goes out, the AE still does, with the new name
    e.store.update_profile(a.account, |p| Ok::<_, ()>(p.gold = 100_000)).unwrap();
    changes_look(&mut e, &mut a, &mut b, vec![Request::Account(Account48::NicknameChange { name: "Alpha2".into(), a: 3, b: 0 })], "48 05 rename + face");
    a.send(Request::Account(Account48::NicknameChange { name: "Alpha3".into(), a: 4, b: 0 }));
    e.pump(&mut [&mut a, &mut b]);
    assert_eq!(mate_record(&b.take(), a.account).map(|r| r.1), Some("Alpha3".to_string()), "the mate's list shows the new name");
    // controls: a purchase into the inventory and a lone player's change send no AE
    no_ae(&mut e, &mut a, &mut b, vec![Request::Shop(Q46::Buy { dict: 3, count: 1, slot: 100, profile: 1, flag: 0 })], "46 buy");
    let mut c = up(&mut e, "charlie");
    c.take();
    c.send(equip(UID_BASE + 2, 31, 2, 100));
    e.pump(&mut [&mut a, &mut b, &mut c]);
    assert_eq!(aes(&a.take()) + aes(&b.take()) + aes(&c.take()), 0, "no squad: no AE");
}

#[test]
fn skins_decals_modules_and_upgrades_reach_the_squad_mate() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let g = gd();
    let (mut a, mut b) = squad_of_two(&mut e);
    // 45 11: a skin on the worn primary weapon (an SR-2M put in slot 7; owning the variant 1240 unlocks the skin)
    let sr = e
        .store
        .update_profile(a.account, |p| {
            let w = p.add_item(1225, 1225);
            p.add_item(1240, 1225);
            p.slots.insert(7, w);
            Ok::<_, ()>(w)
        })
        .unwrap();
    changes_look(&mut e, &mut a, &mut b, vec![Request::Inventory(Q45::Skin { item: sr, skin: 1240 })], "45 11 skin");
    // a skin on a weapon in the inventory: nothing a mate sees
    e.store.update_profile(a.account, |p| Ok::<_, ()>(p.slots.insert(7, UID_BASE))).unwrap();
    no_ae(&mut e, &mut a, &mut b, vec![Request::Inventory(Q45::Skin { item: sr, skin: 1225 })], "45 11 skin on a weapon in the inventory");
    // 45 01 / 45 04 / 45 02: a decal on the worn torso, its placement, its removal
    let decal = e.store.update_profile(a.account, |p| Ok::<_, ()>(p.add_item(718, 718))).unwrap();
    let torso = UID_BASE + 2;
    changes_look(&mut e, &mut a, &mut b, vec![Request::Inventory(Q45::RelocateUpgrade { a: torso, b: decal, c: 1, d: 2.5f64.to_bits() })], "45 01 decal");
    changes_look(&mut e, &mut a, &mut b, vec![Request::Inventory(Q45::Decal { a: torso, b: decal, c: 7.0f64.to_bits(), d: 1 })], "45 04 placement");
    changes_look(&mut e, &mut a, &mut b, vec![Request::Inventory(Q45::DropUpgrade { a: torso, b: decal, c: 1 })], "45 02 drop");
    // 60 01: a seeded module of the worn Mosin into one of its own slots, then out again
    let p = e.store.load_profile(a.account).unwrap();
    let (module, slot) = p
        .items
        .iter()
        .filter(|i| g.items.is_module(i.dict_id) && p.owner_of(i.uid).is_none() && g.modules.is_candidate(i.dict_id, 107))
        .find_map(|i| {
            let set = g.modules.slot_set(107, |s| g.modules.default_in(107, s));
            g.modules.attach_slots(i.dict_id, 107).find(|s| set.get(s).is_some_and(|x| x.accept && x.parent.is_none())).map(|s| (*i, s.to_string()))
        })
        .expect("a seeded module for the Mosin");
    let act = |kind: u8, slot: Option<String>| ModuleAction { kind, f24: 0, module_uid: module.uid, module_dict: module.dict_id, slot, cost: 0, f2d: 0, bound: 0 };
    changes_look(&mut e, &mut a, &mut b, vec![Request::Workshop(Workshop60::Save { weapon: UID_BASE, weapon_dict: 107, actions: vec![act(0, Some(slot))] })], "60 01 attach");
    changes_look(&mut e, &mut a, &mut b, vec![Request::Workshop(Workshop60::Save { weapon: UID_BASE, weapon_dict: 107, actions: vec![act(1, None)] })], "60 01 detach");
    // 45 07 + 45 08: an upgrade modifier on the worn Mosin (the record's modifiers change)
    e.store.update_profile(a.account, |p| Ok::<_, ()>(p.gold = 100_000)).unwrap();
    a.send(Request::Inventory(Q45::Craft { item: UID_BASE, pay: 0xFF }));
    e.pump(&mut [&mut a, &mut b]);
    changes_look(&mut e, &mut a, &mut b, vec![Request::Inventory(Q45::CraftPick { item: UID_BASE, index: 0 })], "45 08 upgrade");
}

#[test]
fn a_mate_in_a_match_gets_the_look_ae_back_in_the_lobby() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let (mut a, mut b) = squad_of_two(&mut e);
    // bravo plays a local match: presence in a match
    b.send(Request::Play(Play5B::Play { map: 4, mode: 1, weather: 2 }));
    e.pump(&mut [&mut a, &mut b]);
    b.take();
    no_ae(&mut e, &mut a, &mut b, vec![equip(UID_BASE + 2, 31, 2, 100)], "a mate in a match");
    assert!(e.server.registry.squads.look_pending(b.account));
    let now = version(&e, a.account);
    // the match ends (53 flush after the minimum time): 85 00, then the held AE
    e.wait(&mut [&mut a, &mut b], 31);
    b.take();
    b.send(Request::Events(vec![Event53 { id: 5, x: 0, value: 0, time: 0 }]));
    e.pump(&mut [&mut a, &mut b]);
    let m = b.take();
    let idle = m.iter().position(|x| matches!(x, S2c::QueueState(q) if q.state == 0)).expect("85 00 at the end");
    let ae = m.iter().position(|x| matches!(x, S2c::Squad(_))).expect("the held AE");
    assert!(idle < ae, "the AE after the 85 00");
    assert_eq!(mate_record(&m, a.account).map(|r| r.0), Some(now));
    assert!(!e.server.registry.squads.look_pending(b.account));
}

/// The `88`s of a batch: (the version, the body's name).
fn unsolicited_88(m: &[S2c]) -> Vec<(u32, String)> {
    m.iter().filter_map(|x| if let S2c::MemberProfile(p) = x { Some((p.version, p.body.name.clone())) } else { None }).collect()
}

/// In a PvE squad an AE (type 1) would reset the PvE seat locks and reopen the preview, so a mate gets an unsolicited
/// `88` with the new version instead, once his client acked his last AE (which lists the member) and no earlier AE was in
/// flight when it was queued; otherwise an AE. A mate in a match gets the 88 back in the lobby, also after a match of the
/// PvE squad (the squad stays a PvE squad).
#[test]
fn a_pve_squad_mate_gets_an_unsolicited_88_and_no_ae() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let (mut a, mut b) = squad_of_two(&mut e);
    // the commander's 5F 00 makes it a PvE squad (AE type 1 to both); bravo's datagrams are lost meanwhile
    a.send(Request::Pve(Pve5F::Settings { map: 15, difficulty: 2 }));
    e.pump(&mut [&mut a]);
    assert!(e.server.registry.squads.squad_of(a.account).unwrap().is_pve());
    // bravo's client has not acked that AE: an AE, no 88
    a.take();
    a.send(equip(UID_BASE + 2, 31, 2, 100));
    e.pump(&mut [&mut a]);
    e.pump(&mut [&mut a, &mut b]);
    let m = b.take();
    assert_eq!(unsolicited_88(&m).len(), 0, "an unacked AE: no 88: {m:?}");
    // the resent 5F AE and the look AE may come in either order: one of them carries the new version
    let now = version(&e, a.account);
    let carries = |x: &S2c| matches!(x, S2c::Squad(s) if s.squad.as_ref().is_some_and(|q| q.members.iter().any(|r| r.account_id == public_id(a.account) && r.profile_version == now)));
    assert!(m.iter().any(carries), "an AE with the new version: {m:?}");
    // that AE was queued while the 5F one was in flight (it could have arrived first): AE again, now with nothing in flight
    a.take();
    a.send(equip(UID_BASE + 2, 31, 100, 2));
    e.pump(&mut [&mut a, &mut b]);
    let m = b.take();
    assert_eq!((aes(&m), unsolicited_88(&m).len()), (1, 0), "after an AE queued behind another: AE again: {m:?}");
    // acked and clean: the 88 alone, with the new version, under alpha's name
    a.take();
    a.send(equip(UID_BASE + 2, 31, 2, 100));
    e.pump(&mut [&mut a, &mut b]);
    let m = b.take();
    assert_eq!(aes(&m), 0, "no AE in a PvE squad: {m:?}");
    assert_eq!(unsolicited_88(&m), vec![(version(&e, a.account), "alpha".to_string())]);
    assert_eq!(unsolicited_88(&a.take()).len(), 0, "nothing to the changer");
    // bravo in a local match: held back, then the 88 after his 85 00 (the squad is still a PvE squad)
    b.send(Request::Play(Play5B::Play { map: 4, mode: 1, weather: 2 }));
    e.pump(&mut [&mut a, &mut b]);
    b.take();
    a.send(equip(UID_BASE + 2, 31, 100, 2));
    e.pump(&mut [&mut a, &mut b]);
    let m = b.take();
    assert_eq!((aes(&m), unsolicited_88(&m).len()), (0, 0), "held back in the match");
    assert!(e.server.registry.squads.look_pending(b.account));
    e.wait(&mut [&mut a, &mut b], 31);
    b.take();
    b.send(Request::Events(vec![Event53 { id: 5, x: 0, value: 0, time: 0 }]));
    e.pump(&mut [&mut a, &mut b]);
    let m = b.take();
    let idle = m.iter().position(|x| matches!(x, S2c::QueueState(q) if q.state == 0)).expect("85 00 at the end");
    let at88 = m.iter().position(|x| matches!(x, S2c::MemberProfile(_))).expect("the held 88");
    assert!(idle < at88, "the 88 after the 85 00");
    assert_eq!(unsolicited_88(&m), vec![(version(&e, a.account), "alpha".to_string())]);
    assert_eq!(aes(&m), 0);
    assert!(!e.server.registry.squads.look_pending(b.account));
}

/// A mate whose game restarts (a new sign-in replaces his connection; he stays in the squad): his new client has an
/// empty squad list until its own handshake AE, so a look change reaches him as an AE, never as an unsolicited `88`,
/// until the new client acked that AE. The last list of his old connection does not count, and neither does an AE his
/// client acked while it still loads the lobby (two changes during the load: AE both times).
#[test]
fn a_re_signed_in_pve_mate_gets_no_88_before_his_new_client_acked_its_ae() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let (mut a, mut b) = squad_of_two(&mut e);
    a.send(Request::Pve(Pve5F::Settings { map: 15, difficulty: 2 }));
    e.pump(&mut [&mut a, &mut b]);
    a.take();
    b.take();
    a.send(equip(UID_BASE + 2, 31, 2, 100));
    e.pump(&mut [&mut a, &mut b]);
    assert_eq!(unsolicited_88(&b.take()).len(), 1, "the old connection: 88");
    // bravo's game restarts: a new connection signs in with the session (the old one is replaced), no lobby load yet
    let mut b2 = e.reconnect(&b);
    e.sign_in(&mut b2);
    assert_eq!(e.server.registry.squads.squad_of(b.account).map(|s| s.members.len()), Some(2), "still in the squad");
    for (i, (from, to)) in [(100, 2), (2, 100)].into_iter().enumerate() {
        a.take();
        a.send(equip(UID_BASE + 2, 31, from, to));
        e.pump(&mut [&mut a, &mut b2]);
        let m = b2.take();
        assert_eq!(unsolicited_88(&m).len(), 0, "change {i} during the lobby load: no 88: {m:?}");
        assert_eq!(aes(&m), 1, "change {i}: an AE instead");
    }
    // the lobby load: its handshake AE, acked; then the 88 again
    e.handshake(&mut b2);
    a.take();
    a.send(equip(UID_BASE + 2, 31, 100, 2));
    e.pump(&mut [&mut a, &mut b2]);
    let m = b2.take();
    assert_eq!((aes(&m), unsolicited_88(&m)), (0, vec![(version(&e, a.account), "alpha".to_string())]), "{m:?}");
}

/// A look update held back for a mate in a match is dropped with his connection (nothing is kept per account that left).
#[test]
fn a_held_look_update_is_forgotten_when_the_mate_is_gone() {
    game_data::require_tables!();
    let (_d, mut e) = env();
    let (mut a, mut b) = squad_of_two(&mut e);
    b.send(Request::Play(Play5B::Play { map: 4, mode: 1, weather: 2 }));
    e.pump(&mut [&mut a, &mut b]);
    no_ae(&mut e, &mut a, &mut b, vec![equip(UID_BASE + 2, 31, 2, 100)], "a mate in a match");
    assert!(e.server.registry.squads.look_pending(b.account));
    b.t.initiate_disconnect();
    e.pump(&mut [&mut a, &mut b]);
    assert!(e.server.registry.addr_of(b.account).is_none(), "bravo is gone");
    assert!(!e.server.registry.squads.look_pending(b.account), "nothing held for him any more");
}
