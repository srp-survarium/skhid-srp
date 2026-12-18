//! The players' files against the dump of 0.26g's `resources.db`
//! (`tools/re-kit/v026g/data/items/gameplay_items_modifications_*.txt`,
//! `..._craft_craft.options.txt`, `..._reroll_reroll.options.txt` and the
//! item configs beside them).

use super::*;
use crate::v026g::dictionary::Dictionary;
use crate::v026g::scopes::SCOPE_SLOT;

fn dict(name: &str) -> u16 {
    Dictionary::shared().item_named(name).unwrap().dict_id
}

#[test]
fn the_three_files_parse_to_what_the_dump_shows() {
    let data = Modifications::shared();
    // The test archive's 148 rows plus the starter boots' armour bonus.
    assert_eq!(data.modifications.len(), 149);
    let boots = data.modification(1374).unwrap();
    assert_eq!(boots.kind, 46);
    assert_eq!(boots.shown.property, 180);
    assert_eq!(data.defects.len(), 20);
    // Sorted by id, each once.
    assert!(
        data.modifications
            .windows(2)
            .all(|pair| pair[0].id < pair[1].id)
    );
    assert!(data.defects.windows(2).all(|pair| pair[0].id < pair[1].id));

    // 2000: the first strength of the barrel's quality, 1 % more damage.
    let barrel = data.modification(2000).unwrap();
    assert_eq!(barrel.kind, 1);
    assert_eq!(barrel.drop_weight, 10.0);
    assert_eq!(barrel.name, "st_modify_barrel_quality");
    assert_eq!(
        barrel.modifiers,
        [Modifier {
            path: "parameters/bullet_damage".into(),
            value: 0.01,
            kind: 2
        }]
    );
    assert_eq!(barrel.lobby_info, [("bullet_damage".to_owned(), 0.01)]);
    // The five strengths of a type weigh 10, 8, 6.4, 5.12 and 4.096.
    let weights: Vec<f32> = (2000..=2004)
        .map(|id| data.modification(id).unwrap().drop_weight)
        .collect();
    assert_eq!(weights, [10.0, 8.0, 6.4, 5.12, 4.096]);
    // Armour: 76 changes (19 body parts, 4 kinds of hit), each adding 0.02.
    let armour = data.modification(1000).unwrap();
    assert_eq!(armour.kind, 13);
    assert_eq!(armour.modifiers.len(), 76);
    assert!(
        armour
            .modifiers
            .iter()
            .all(|m| m.kind == 1 && m.value == 0.02)
    );
    assert_eq!(
        armour.modifiers[0].path,
        "hit_params/body/hit_types/ranged/armor"
    );
    // The last stock type, 40: the Fringe Settlers' reputation, which their body
    // armour and trousers roll (2026-12-07).
    let edge = data.modification(1280).unwrap();
    assert_eq!((edge.kind, edge.drop_weight), (40, 6.4));
    // Stock types except reliability (10, 32), plus the starter boots.
    let mut kinds: Vec<u8> = data.modifications.iter().map(|m| m.kind).collect();
    kinds.sort_unstable();
    kinds.dedup();
    let expected: Vec<u8> = (1..=40).filter(|kind| ![10, 32].contains(kind)).chain([46]).collect();
    assert_eq!(kinds, expected);

    let defect = data.defect(3000).unwrap();
    assert_eq!(defect.name, "st_defect_barrel_deformation");
    assert_eq!(defect.kind, 1);
    assert_eq!(defect.required_modifications, None);
    assert_eq!(defect.modifiers[0].value, -0.1);
    // The three defects that take away what a modification gave.
    let required: Vec<(u32, Option<(u32, u32)>)> = data
        .defects
        .iter()
        .filter(|defect| defect.required_modifications.is_some())
        .map(|defect| (defect.id, defect.required_modifications))
        .collect();
    assert_eq!(
        required,
        [
            (4030, Some((1030, 1039))),
            (4040, Some((1040, 1049))),
            (4050, Some((1050, 1059)))
        ]
    );
    let mut kinds: Vec<u8> = data.defects.iter().map(|d| d.kind).collect();
    kinds.sort_unstable();
    assert_eq!(kinds, (1..=20).collect::<Vec<u8>>());
    assert!(data.defects.iter().all(|d| d.drop_weight == 10.0));

    // In silver, the game's gold prices (the owner, 2026-11-08): its silver
    // ones, twice the price, are not read; nor are its chances.
    #[rustfmt::skip]
    assert_eq!(
        data.craft.price,
        [200, 200, 400, 800, 1200, 1700, 2200, 2700, 3300, 4000, 5000, 6000, 7000, 8000, 9000, 10000]
    );
    #[rustfmt::skip]
    assert_eq!(
        data.reroll.price,
        [100, 100, 200, 200, 300, 400, 500, 600, 800, 1000, 1200, 1400, 1600, 1900, 2200, 2500]
    );
}

#[test]
fn the_client_is_asked_only_for_rows_it_has() {
    let data = Modifications::shared();
    assert!(data.is_known(2000, false));
    assert!(data.is_known(3000, true));
    // A defect's id is no modification, and the other way round.
    assert!(!data.is_known(3000, false));
    assert!(!data.is_known(2000, true));
    assert!(!data.is_known(0, false));
    assert!(!data.is_known(0x0A0B_0C0D, true));
    // Every default modification of every item is a row.
    for item in crate::v026g::item_params::all() {
        for &id in item.default_modifications {
            assert!(data.is_known(id, false), "{} has {id}", item.dict_id);
        }
    }
}

#[test]
fn the_item_masks_are_the_configs() {
    // ak_74m: "1111101111110..." and "11111010...": character j is type
    // j + 1; 35, silver received, srp's (weapon-stats.tsv).
    let rifle = item_mods(dict("ak_74m")).unwrap();
    assert_eq!(rifle.modifications, 0b1_1011_1011_1110 | 1 << 35);
    assert_eq!(rifle.defects, 0b1011_1110);
    assert!(!rifle.camo && !rifle.decal);
    // A bolt-action rifle chambers a round (6) and has no rate of fire
    // (4); an automatic one the other way round.
    let bolt = item_mods(dict("mosin_nagant")).unwrap();
    assert_eq!(bolt.modifications & 0b101_0000, 0b100_0000);
    assert_eq!(rifle.modifications & 0b101_0000, 0b001_0000);
    // A vest: armour and the like (experience, 36, and its faction's
    // reputation, 40, srp's), and it takes a camouflage and decals.
    let vest = item_mods(dict("edge_torso_2")).unwrap();
    assert_eq!(vest.modifications, 0x31E7_E000 | 1 << 36 | 1 << 40);
    assert!(vest.camo && vest.decal);
    // Nothing for ammo or a camouflage itself.
    assert_eq!(item_mods(dict("ammo_7.62x25")), None);
    assert_eq!(item_mods(dict("camo_city")), None);
    // 43 items take cosmetics: the vests and the trousers.
    assert_eq!(all_item_mods().iter().filter(|item| item.camo).count(), 43);
    assert!(all_item_mods().iter().all(|item| item.camo == item.decal));
    assert!(
        all_item_mods()
            .windows(2)
            .all(|pair| pair[0].dict_id < pair[1].dict_id)
    );
    // The starter boots' bonus (46) must survive saving and loading.
    assert_ne!(item_mods(dict("edge_boots_5")).unwrap().modifications & (1 << 46), 0);
    // No item names a type that has no modification or defect, including
    // the holes left by retired kinds below the last stock type.
    let available = Modifications::shared().modifications.iter()
        .fold(0_u64, |mask, row| mask | (1 << row.kind));
    for item in all_item_mods() {
        assert_eq!(item.modifications & !available, 0, "item {}", item.dict_id);
        assert_eq!(item.defects >> 21, 0);
        assert_eq!(item.modifications & 1, 0);
    }
}

#[test]
fn cosmetics_go_into_their_slots() {
    let vest = dict("edge_torso_2");
    let camo = dict("camo_city");
    let decal = Dictionary::shared()
        .items
        .iter()
        .find(|item| item.category == 26)
        .unwrap()
        .dict_id;
    assert_eq!(upgrade_slots(vest, camo), [CAMO_SLOT]);
    assert_eq!(upgrade_slots(vest, decal), DECAL_SLOTS);
    // Not on a rifle, and a rifle is no upgrade.
    assert!(upgrade_slots(dict("ak_74m"), camo).is_empty());
    assert!(upgrade_slots(vest, dict("ak_74m")).is_empty());
    assert!(upgrade_slots(vest, 9999).is_empty());
}

#[test]
fn a_weapon_wears_its_camouflage_beside_its_scope() {
    for kind in [
        "wpn_aslt",
        "wpn_smg",
        "wpn_sniper",
        "wpn_shotgun",
        "wpn_pistol",
    ] {
        assert_eq!(camo_slot(kind), WEAPON_CAMO_SLOT);
    }
    for kind in ["arm_tors", "arm_legs", "arm_head", ""] {
        assert_eq!(camo_slot(kind), CAMO_SLOT);
    }
    assert_ne!(WEAPON_CAMO_SLOT, SCOPE_SLOT);
    assert!(!DECAL_SLOTS.contains(&WEAPON_CAMO_SLOT));
}

#[test]
fn a_weapon_wears_two_decals_beside_its_camouflage_and_scope() {
    // A weapon config with `camo_available` and `decal_available` (the data
    // patches of weapon-camo-1 and weapon-decals-1).
    let rifle = ItemMods {
        dict_id: 1,
        modifications: 0,
        defects: 0,
        camo: true,
        decal: true,
    };
    let looks = OwnCamouflages::default();
    let generic = |host, kind, upgrade| cosmetic_slots(host, kind, upgrade, 2800, &looks);
    assert_eq!(generic(&rifle, "wpn_aslt", "drp_decl"), [0, 1]);
    assert_eq!(generic(&rifle, "wpn_pistol", "prm_decl"), [0, 1]);
    assert_eq!(
        generic(&rifle, "wpn_aslt", "drp_camo"),
        [WEAPON_CAMO_SLOT]
    );
    // The window's four slots are apart, logical slots of the weapon kit,
    // and go to the client in at most three records (super::weapon_kit).
    let mut slots = vec![SCOPE_SLOT, WEAPON_CAMO_SLOT];
    slots.extend(WEAPON_DECAL_SLOTS);
    slots.sort_unstable();
    assert_eq!(slots, [0, 1, 2, 3]);
    assert!(
        slots
            .iter()
            .all(|slot| crate::v026g::weapon_kit::WEAPON_SLOTS.contains(slot))
    );
    // Armour as before; nothing without the config's flags.
    let vest = ItemMods {
        dict_id: 2,
        ..rifle
    };
    assert_eq!(generic(&vest, "arm_tors", "drp_decl"), DECAL_SLOTS);
    assert_eq!(generic(&vest, "arm_hlmt", "drp_decl"), HELMET_DECAL_SLOTS);
    assert_eq!(generic(&vest, "arm_tors", "drp_camo"), [CAMO_SLOT]);
    let plain = ItemMods {
        camo: false,
        decal: false,
        ..rifle
    };
    assert!(generic(&plain, "wpn_aslt", "drp_decl").is_empty());
    assert!(generic(&plain, "wpn_aslt", "drp_camo").is_empty());
    assert!(generic(&rifle, "wpn_aslt", "wpn_aslt").is_empty());
    assert!(is_weapon_kind("wpn_smg") && !is_weapon_kind("arm_tors") && !is_weapon_kind(""));
}

#[test]
fn an_unpaintable_piece_takes_only_its_own_look() {
    let dictionary = Dictionary::shared();
    let gloves = dictionary.items.iter().find(|item| item.category == 6).unwrap();
    let skin = dictionary.items.iter().find(|item| item.category == 25).unwrap();
    let looks = OwnCamouflages::derive(&dictionary.items, &[(gloves.dict_id, skin.dict_id)]);
    let host = ItemMods {
        dict_id: gloves.dict_id,
        camo: false,
        decal: false,
        ..*item_mods(gloves.dict_id).unwrap()
    };
    let slots = |id| cosmetic_slots(&host, "arm_hand", "drp_camo", id, &looks);
    assert_eq!(slots(skin.dict_id), [CAMO_SLOT]);
    assert!(slots(skin.dict_id + 1).is_empty());
}

#[test]
fn a_scope_goes_on_a_weapon_the_modules_table_fits_it_to() {
    use crate::v026g::scopes::fixtures::{self, COBRA, LONE_SCOPE, PSO_1};
    use crate::v026g::weapon_modules::Modules;
    let modules = fixtures::modules();
    let (ak, aks, svd) = (dict("ak_74n"), dict("ak_74u"), dict("svd"));
    let (vest, camo) = (dict("edge_torso_2"), dict("camo_city"));
    for weapon in [ak, aks] {
        assert_eq!(upgrade_slots_with(modules, weapon, PSO_1), [SCOPE_SLOT]);
        assert_eq!(upgrade_slots_with(modules, weapon, COBRA), [SCOPE_SLOT]);
    }
    // On a weapon with a default optic too.
    assert_eq!(upgrade_slots_with(modules, svd, COBRA), [SCOPE_SLOT]);
    // A scope the weapon does not take, a weapon that is no gun of the
    // table, a scope no weapon takes, a retired variant's id, 0.26g's own
    // PSO-1 as the item, a vest as the host: nothing.
    for (host, upgrade) in [
        (svd, PSO_1),
        (dict("ak_74m"), PSO_1),
        (ak, LONE_SCOPE),
        (ak, 2001),
        (ak, 304),
        (vest, PSO_1),
    ] {
        assert!(
            upgrade_slots_with(modules, host, upgrade).is_empty(),
            "{host} {upgrade}"
        );
    }
    // Cosmetics as before.
    assert_eq!(upgrade_slots_with(modules, vest, camo), [CAMO_SLOT]);
    // Game data without the table: no scope goes on anything.
    assert!(upgrade_slots_with(&Modules::NONE, ak, PSO_1).is_empty());
    assert!(upgrade_slots(svd, 304).is_empty());
    assert!(upgrade_slots(dict("rem_700"), 69).is_empty());
}

#[test]
fn a_roll_gives_what_the_item_takes() {
    let data = Modifications::shared();
    let rifle = dict("ak_74m");
    let mut rng = Rng::new(7);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..2000 {
        let rolled = data.roll_for_rarity(rifle, 3, &mut rng);
        assert_eq!(rolled.len(), 3);
        let kinds: Vec<u8> = rolled
            .iter()
            .map(|&id| data.modification(id).unwrap().kind)
            .collect();
        // Three types, each the rifle's.
        assert!(kinds[0] != kinds[1] && kinds[1] != kinds[2] && kinds[0] != kinds[2]);
        for (index, &id) in rolled.iter().enumerate() {
            let mut others = rolled.clone();
            others.remove(index);
            assert!(data.fits(rifle, &others, id));
        }
        seen.extend(kinds);
    }
    // Types 1..=5, 7..=9, 12 and 35 (silver received, 2026-12-07): 11 has
    // no drop weight, 6 is a bolt action's, 10 (reliability) is gone
    // (2026-12-04).
    assert_eq!(
        seen.into_iter().collect::<Vec<u8>>(),
        [1, 2, 3, 4, 5, 7, 8, 9, 12, 35]
    );
    assert!(data.roll_for_rarity(rifle, 0, &mut rng).is_empty());
    // An item that takes nothing gets nothing.
    assert!(
        data.roll_for_rarity(dict("camo_city"), 3, &mut rng)
            .is_empty()
    );
    // A full item takes no more.
    assert_eq!(data.roll(rifle, &[2000, 2010, 2020], &mut rng), None);
    // A type held is not rolled again: the trousers' ammo bags are a
    // default.
    let trousers = dict("bm_legs_4");
    assert!(!data.fits(trousers, &[], 1051));
    assert!(!data.fits(rifle, &[2001], 2000));
    assert!(data.fits(rifle, &[2001], 2010));
    assert!(!data.fits(rifle, &[], 1000));
    // The stronger a modification, the rarer.
    let mut counts = [0_u32; 5];
    for _ in 0..20_000 {
        // The stock kinds' five grades (srp's silver has three).
        let id = data.roll(rifle, &[], &mut rng).unwrap();
        if id >= 2000 {
            counts[(id % 10) as usize] += 1;
        }
    }
    assert!(
        counts.windows(2).all(|pair| pair[0] > pair[1]),
        "{counts:?}"
    );
}

#[test]
fn a_reroll_offers_three_other_modifications() {
    let data = Modifications::shared();
    let rifle = dict("ak_74m");
    let mut rng = Rng::new(3);
    let mut same_type = false;
    for _ in 0..500 {
        let choices = data
            .reroll_choices(rifle, &[2000, 2010], 2000, &mut rng)
            .unwrap();
        let choices = choices.ids();
        assert_eq!(choices.len(), 3);
        let kinds: Vec<u8> = choices
            .iter()
            .map(|&id| data.modification(id).unwrap().kind)
            .collect();
        assert!(kinds[0] != kinds[1] && kinds[1] != kinds[2] && kinds[0] != kinds[2]);
        for &choice in choices {
            // Not what it replaces, not the type the item keeps, and it
            // fits in its place.
            assert_ne!(choice, 2000);
            assert!(data.fits(rifle, &[2010], choice));
        }
        same_type |= kinds.contains(&1);
    }
    // Another strength of the replaced type may be offered.
    assert!(same_type);
    assert_eq!(
        data.reroll_choices(dict("camo_city"), &[], 2000, &mut rng),
        None
    );
}

#[test]
fn a_reroll_offers_three_on_an_item_of_few_types() {
    // A backpack of the stock data takes two types that roll (18, 24; 32,
    // reliability, is gone, 2026-12-04): with one of its own, the replaced
    // one's type and the other are left, two types, so another strength
    // fills the offer; with two, only the replaced one's type.
    let data = Modifications::shared();
    let backpack = dict("scav_back_1");
    let mut rng = Rng::new(5);
    let kind = |id: u32| data.modification(id).unwrap().kind;
    let mut kinds_seen = std::collections::BTreeSet::new();
    for _ in 0..300 {
        let choices = data
            .reroll_choices(backpack, &[1062], 1062, &mut rng)
            .expect("an offer");
        let choices = choices.ids();
        assert_eq!(choices.len(), 3);
        for &choice in choices {
            assert_ne!(choice, 1062);
            assert!(data.fits(backpack, &[], choice));
            kinds_seen.insert(kind(choice));
        }
        // Both types left are offered before a second strength of one.
        let kinds: std::collections::BTreeSet<u8> = choices.iter().map(|&id| kind(id)).collect();
        assert_eq!(kinds.len(), 2);
    }
    assert_eq!(kinds_seen, [kind(1062), kind(1120)].into());
    {
        let choices = data
            .reroll_choices(backpack, &[1062, 1120], 1062, &mut rng)
            .expect("an offer");
        assert!(
            choices
                .ids()
                .iter()
                .all(|&id| kind(id) == kind(1062) && id != 1062)
        );
    }
}

/// The pay bonuses roll (the owner, 2026-12-07; `modifications.tsv`, the
/// masks of `weapon-stats.tsv` and `armor.tsv`), each the one row of its kind: silver +10 % (1230) on every gun; experience
/// +20 % (1240) and +50 % reputation with the piece's own faction (1250 to
/// 1280) on body armour and trousers. A piece holding one rolls no other of
/// its kind.
#[test]
fn the_pay_bonuses_roll_on_guns_and_on_body_armour_and_trousers() {
    let data = Modifications::shared();
    let pay = |item: u16| -> Vec<u32> {
        data.candidates(item, &[]).iter().map(|row| row.id).filter(|id| (1230..=1280).contains(id)).collect()
    };
    for id in [1230, 1240, 1250, 1260, 1270, 1280] {
        assert_eq!(data.modification(id).unwrap().drop_weight, 6.4, "{id}");
    }
    let rifle = dict("ak_74m");
    assert_eq!(pay(rifle), [1230]);
    assert!(!data.fits(rifle, &[1230], 1230));

    let dictionary = Dictionary::shared();
    let (mut guns, mut pieces) = (0, 0);
    for item in &dictionary.items {
        let Some(params) = item_params(item.dict_id) else { continue };
        let path = item.cfg_name.as_str();
        let expected: Vec<u32> = if path.starts_with("gameplay/items/weapons/wpn_") {
            guns += 1;
            vec![1230]
        } else if path.starts_with("gameplay/items/armour/torso/") || path.starts_with("gameplay/items/armour/legs/") {
            pieces += 1;
            let mut ids = vec![1240];
            ids.extend((params.faction > 0).then(|| 1240 + 10 * u32::from(params.faction)));
            ids
        } else {
            Vec::new()
        };
        let rolls: Vec<u32> = data
            .candidates(item.dict_id, &[])
            .iter()
            .map(|row| row.id)
            .filter(|id| (1230..=1280).contains(id))
            .collect();
        if item_mods(item.dict_id).is_some() {
            assert_eq!(rolls, expected, "{}", item.name);
        }
    }
    assert!(guns >= 40 && pieces >= 40, "{guns} {pieces}");
    // A Black Market jacket: experience and the Black Market's reputation.
    assert_eq!(pay(dict("bm_torso_4")), [1240, 1260]);

    // Drops: a gun of three finds silver, a jacket experience and reputation.
    let mut rng = Rng::new(11);
    let found = |item: u16, id: u32, rng: &mut Rng| {
        (0..2000).filter(|_| data.roll_for_rarity(item, 3, rng).contains(&id)).count()
    };
    assert!(found(rifle, 1230, &mut rng) > 50);
    assert!(found(dict("bm_torso_4"), 1240, &mut rng) > 50);
    assert!(found(dict("bm_torso_4"), 1260, &mut rng) > 50);

    // A reroll of a gun's silver offers no silver: its kind has no other row.
    for _ in 0..300 {
        let choices = data.reroll_choices(rifle, &[1230, 2002], 1230, &mut rng).unwrap();
        assert!(choices.ids().iter().all(|&id| id != 1230 && data.fits(rifle, &[2002], id)));
    }
}

/// [srp] A modification that stacks with a built-in one (`srp_stacks_with_built_in`; live, the one
/// ammo bag, `modifications.tsv`) is rolled onto an item that comes with its type; among an item's
/// own it is still the only one of its type, and no other row gets past a built-in one. The
/// trousers come with two ammo bags (1051) and their stock mask takes the type.
#[test]
fn a_stacking_modification_rolls_beside_a_built_in_one() {
    use crate::v026g::loadouts::KitLayout;
    use crate::v026g::skills::MODIFIERS;

    let trousers = dict("bm_legs_4");
    let mut table = Modifications::shared().clone();
    fn bag(table: &mut Modifications) -> &mut Modification {
        table.modifications.iter_mut().find(|row| row.id == 1050).unwrap()
    }
    let rolls = |table: &Modifications, held: &[u32]| {
        table.candidates(trousers, held).iter().any(|row| row.id == 1050)
    };
    bag(&mut table).drop_weight = 6.4;
    assert!(!table.fits(trousers, &[], 1050) && !rolls(&table, &[]));
    bag(&mut table).stacks_with_built_in = true;
    assert!(table.fits(trousers, &[], 1050) && rolls(&table, &[]));
    assert!(!table.fits(trousers, &[], 1051));
    assert!(!table.fits(trousers, &[1050], 1050) && !rolls(&table, &[1050]));
    // The kit's bags add up: the player's, the built-in ones and the one rolled.
    let built_in = crate::v026g::loadouts::default_modifier(trousers, "ammo_bags_modifier") as u32;
    let worn = [(trousers, [(1050, false)])];
    let bags = KitLayout::of_kit(worn, &[0.0; MODIFIERS]).ammo_bags();
    assert_eq!(bags, crate::v026g::item_params::player().ammo_bags_count + built_in + 1);
}

/// The test data with three grades a rolled type, as live has since
/// `three-grades-1.json`: each type of five loses its two lowest.
fn three_grades(data: &Modifications) -> Modifications {
    let mut table = data.clone();
    let mut removed = Vec::new();
    for kind in 0..64 {
        let grades: Vec<u32> = data
            .modifications
            .iter()
            .filter(|row| row.kind == kind && row.drop_weight > 0.0)
            .map(|row| row.id)
            .collect();
        if grades.len() == 5 {
            removed.extend_from_slice(&grades[..2]);
        }
    }
    table.modifications.retain(|row| !removed.contains(&row.id));
    table
}

/// The owner, 2026-12-04: with three grades a type, an item that holds
/// every one of the three types it rolls has two to offer in place of one
/// (the other grades of its type): both are offered, in either order. An
/// item of more types is offered three; one with none to offer, none.
#[test]
fn a_reroll_offers_every_one_there_is_up_to_three() {
    let data = three_grades(Modifications::shared());
    let helmet = dict("edge_helmet_5");
    let kinds: std::collections::BTreeSet<u8> = data
        .candidates(helmet, &[])
        .iter()
        .map(|row| row.kind)
        .collect();
    assert_eq!(kinds.len(), 3, "{kinds:?}");
    let mut held = Vec::new();
    for &kind in &kinds {
        let row = data
            .modifications
            .iter()
            .find(|row| row.kind == kind && row.rolls())
            .unwrap();
        held.push(row.id);
    }
    let mut rng = Rng::new(7);
    let mut orders = std::collections::BTreeSet::new();
    for &replaced in &held {
        let kind = data.modification(replaced).unwrap().kind;
        let others: Vec<u32> = data
            .modifications
            .iter()
            .filter(|row| row.kind == kind && row.rolls() && row.id != replaced)
            .map(|row| row.id)
            .collect();
        assert_eq!(others.len(), 2);
        for _ in 0..50 {
            let choices = data
                .reroll_choices(helmet, &held, replaced, &mut rng)
                .expect("an offer of two");
            let mut ids = choices.ids().to_vec();
            orders.insert(ids.clone());
            ids.sort_unstable();
            assert_eq!(ids, others);
        }
    }
    assert_eq!(orders.len(), 6, "each type's two in both orders: {orders:?}");

    // A rifle holding three of its many types: three.
    let rifle = dict("ak_74m");
    let full = [2002, 2012, 2022];
    for &replaced in &full {
        let choices = data.reroll_choices(rifle, &full, replaced, &mut rng).unwrap();
        assert_eq!(choices.ids().len(), 3);
    }
    // A backpack holding both its kinds, for a third that is no row (its
    // reliability, gone): none.
    let backpack = dict("scav_back_1");
    assert_eq!(
        data.reroll_choices(backpack, &[1062, 1122, 1201], 1201, &mut rng),
        None
    );
}

#[test]
fn an_offer_is_one_to_three_different_modifications() {
    assert_eq!(RerollChoices::new(&[]), None);
    assert_eq!(RerollChoices::new(&[1, 2, 3, 4]), None);
    assert_eq!(RerollChoices::new(&[1, 2, 1]), None);
    let two = RerollChoices::new(&[5, 4]).unwrap();
    assert_eq!(two.ids(), [5, 4]);
    assert_eq!((two.get(1), two.get(2)), (Some(4), None));
    assert_eq!(RerollChoices::new(&[7]).unwrap().ids(), [7]);
}

/// The modifications the live edit lists add (release/content.tsv's `edit`
/// rows, content-edit's `append_entry` to `modifications.options`), with
/// the list that adds each.
fn appended_modifications() -> Vec<(String, serde_json::Value)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let manifest = std::fs::read_to_string(root.join("release/content.tsv")).unwrap();
    let mut rows = Vec::new();
    for line in manifest.lines().filter(|line| !line.starts_with('#')) {
        let cells: Vec<&str> = line.split('\t').collect();
        if cells.first() != Some(&"edit") || !cells[1].ends_with(".json") {
            continue;
        }
        let path = root.join("srp-026g/scripts/content-edit").join(cells[1]);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let edits: serde_json::Value = serde_json::from_str(&text).unwrap();
        let Some(entries) = edits.get("append_entry").and_then(|value| value.as_array()) else {
            continue;
        };
        for entry in entries {
            if entry["file"] == "gameplay/items/modifications/modifications.options"
                && entry["list"] == "modifications"
            {
                rows.push((cells[1].to_owned(), entry["value"].clone()));
            }
        }
    }
    rows
}

/// The stock data, before the edit lists of release/content.tsv, without
/// reliability: the items for which it was one of three types (backpacks,
/// masks and respirators, oxygen packs) have two left, so they reach two
/// modifications of their own by rolls. No item that took a roll before has
/// none now. On live, `armor.tsv`'s masks give them a third type
/// ([`every_item_rolls_three_types_with_the_tables_masks`]).
#[test]
fn items_of_few_types_roll_two() {
    let data = Modifications::shared();
    let mut rng = Rng::new(4);
    let mut two = Vec::new();
    for item in all_item_mods() {
        let dict_id = item.dict_id;
        let rolled_before = data
            .modifications
            .iter()
            .any(|row| row.drop_weight > 0.0 && item.modifications & (1 << row.kind) != 0);
        let pool = data.candidates(dict_id, &[]);
        assert_eq!(rolled_before, !pool.is_empty(), "{dict_id}: an empty pool");
        let kinds: std::collections::BTreeSet<u8> = pool.iter().map(|row| row.kind).collect();
        if kinds.len() < MAX_RANK && !kinds.is_empty() {
            assert_eq!(kinds.len(), 2, "{dict_id}");
            two.push(dict_id);
            assert_eq!(data.roll_for_rarity(dict_id, 3, &mut rng).len(), 2);
        }
    }
    let names: Vec<&str> = two
        .iter()
        .map(|&dict_id| item_params(dict_id).unwrap().kind)
        .collect();
    assert_eq!(two.len(), 19, "{names:?}");
    assert!(
        names
            .iter()
            .all(|kind| ["arm_back", "arm_mask", "arm_oxy"].contains(kind)),
        "{names:?}"
    );
    assert!(two.contains(&dict("bandit_026_mask")));

    // A full backpack: each of its two another strength of its own type.
    let backpack = dict("scav_back_1");
    let full = [1062, 1120];
    assert!(data.candidates(backpack, &full).is_empty());
    assert_eq!(data.roll(backpack, &full, &mut rng), None);
    let choices = data
        .reroll_choices(backpack, &full, 1120, &mut rng)
        .unwrap();
    for &choice in choices.ids() {
        assert_eq!(data.modification(choice).unwrap().kind, 24);
    }
}

/// The types of `data`'s modifications that roll ([`Modification::rolls`]).
fn rolling_kinds(data: &Modifications) -> u64 {
    data.modifications
        .iter()
        .filter(|row| row.rolls())
        .fold(0_u64, |kinds, row| kinds | 1 << row.kind)
}

/// The types that roll on live: the test archive's and those of the rows the
/// live edit lists append with a drop weight ([`appended_modifications`]:
/// back armour, crate refill time and srp's other kinds the stock data lacks).
fn live_rolling_kinds(data: &Modifications) -> u64 {
    appended_modifications()
        .iter()
        .filter(|(_, row)| row["drop_weight"].as_f64().is_some_and(|weight| weight > 0.0))
        .map(|(_, row)| row["type_mask"].as_str().unwrap().find('1').unwrap())
        .fold(rolling_kinds(data), |kinds, kind| kinds | 1 << kind)
}

/// The types a roll may give an item with this `available_modifications_mask`
/// (as bits) that holds nothing: those of `rolling`, less the types of its
/// defaults.
fn rollable_types(data: &Modifications, rolling: u64, mask: u64, defaults: &[u32]) -> u32 {
    (mask & rolling & !data.kinds_of(defaults.iter().copied())).count_ones()
}

/// The masks of `armor.tsv` (its `mods` column), by config.
fn table_masks() -> std::collections::BTreeMap<String, String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text =
        std::fs::read_to_string(root.join("srp-026g/scripts/content-edit/armor.tsv")).unwrap();
    let mut lines = text.lines().filter(|line| !line.starts_with('#'));
    let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
    let mods = head.iter().position(|column| *column == "mods").unwrap();
    lines
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .map(|row| {
            (
                format!("gameplay/items/armour/{}.options", row[0]),
                row[mods].to_owned(),
            )
        })
        .collect()
}

/// The owner's rule of 2026-10-23 (docs/notes/reliability-removed.md): with
/// reliability out, every item that rolls has at least three types once
/// `armor.tsv`'s masks are on (masks Armor, oxygen packs Weight limit and
/// Energy costs, the Pilgrim container Energy costs), so an upgrade is never
/// refused for nothing to roll. The stock test archive's items with the
/// table's masks laid on.
#[test]
fn every_item_rolls_three_types_with_the_tables_masks() {
    let data = Modifications::shared();
    let masks = table_masks();
    let bits = |mask: &str| mask_bits(mask, "available_modifications_mask").unwrap();
    let dictionary = Dictionary::shared();
    let defaults_of = |file: &str| {
        dictionary
            .items
            .iter()
            .find(|entry| entry.cfg_name == file)
            .and_then(|entry| item_params(entry.dict_id))
            .map_or(&[][..], |params| params.default_modifications)
    };
    let live = live_rolling_kinds(data);
    let mut rolling = 0;
    for entry in &dictionary.items {
        let Some(item) = item_mods(entry.dict_id) else {
            continue;
        };
        let mask = masks
            .get(&entry.cfg_name)
            .map_or(item.modifications, |mask| bits(mask));
        let types = rollable_types(data, live, mask, defaults_of(&entry.cfg_name));
        assert!(
            types == 0 || types >= 3,
            "{} rolls {types} types",
            entry.name
        );
        rolling += usize::from(types > 0);
    }
    assert!(rolling > 140, "{rolling}");
    // The pieces the packs add (not in the test archive): their table masks alone.
    let known: std::collections::BTreeSet<&str> = dictionary
        .items
        .iter()
        .map(|entry| entry.cfg_name.as_str())
        .collect();
    let mut packs = 0;
    // The Duty exoskeleton's old back piece: no dictionary row names it (the body moved to torso/).
    let unnamed = "gameplay/items/armour/back/duty_exo_026.options";
    for (file, mask) in masks
        .iter()
        .filter(|(file, _)| !known.contains(file.as_str()) && file.as_str() != unnamed)
    {
        let types = rollable_types(data, live, bits(mask), &[]);
        assert!(types == 0 || types >= 3, "{file} rolls {types} types");
        packs += 1;
    }
    assert!(packs > 50, "{packs}");
}

/// [`every_item_rolls_three_types_with_the_tables_masks`] on a server game
/// data file as `release/build-content` makes it (`SRP_TEST_GAME_DATA`):
/// every item that rolls there has three types or more.
#[test]
#[ignore = "needs SRP_TEST_GAME_DATA: a server-game-data.db made by release/build-content"]
fn every_item_of_the_built_game_data_rolls_three_types() {
    use super::super::game_data::GameData;
    let path = std::env::var_os("SRP_TEST_GAME_DATA").expect("SRP_TEST_GAME_DATA");
    let data = GameData::open(std::path::Path::new(&path)).unwrap();
    let file = |path: &str| data.file(path).unwrap_or_else(|| panic!("no {path}"));
    let dictionary = Dictionary::parse(file(super::super::dictionary::PATH)).unwrap();
    let table = Modifications::parse(
        file(MODIFICATIONS_PATH),
        file(CRAFT_PATH),
        file(REROLL_PATH),
    )
    .unwrap();
    let params = super::super::item_params::derive(&data, &dictionary).unwrap();
    let mut short = Vec::new();
    let mut rolling = 0;
    for item in derive_item_mods(&data, &dictionary).unwrap() {
        let params = params.iter().find(|row| row.dict_id == item.dict_id);
        let defaults = params.map_or(&[][..], |params| params.default_modifications);
        let types = rollable_types(&table, rolling_kinds(&table), item.modifications, defaults);
        rolling += usize::from(types > 0);
        if types > 0 && types < 3 {
            let name = &dictionary.item(item.dict_id).unwrap().name;
            short.push(format!("{name}: {types}"));
        }
    }
    assert!(rolling > 150, "{rolling}");
    assert!(short.is_empty(), "fewer than three types: {short:?}");
}

fn change(kind: u8, value: f32) -> Modifier {
    Modifier {
        path: "parameters/k".into(),
        value,
        kind,
    }
}

fn applied(base: f32, changes: &[Modifier]) -> f32 {
    apply(base, &changes.iter().collect::<Vec<_>>())
}

/// The client's rule (0x357F10 / 0x357F80 / 0x358010): the changes to one key
/// add, then take effect once; the floor is 0.
#[test]
fn changes_to_a_key_apply_by_the_clients_rule() {
    assert_eq!(applied(10.0, &[]), 10.0);
    // Type 2: -5 % and -10 % are -15 %, not 0.95 x 0.9.
    let both = applied(10.0, &[change(2, -0.05), change(2, -0.10)]);
    assert!((both - 8.5).abs() < 1e-5, "{both}");
    // The floor is 0; nothing caps a rise.
    assert_eq!(applied(10.0, &[change(2, -0.8), change(2, -0.5)]), 0.0);
    assert!((applied(10.0, &[change(2, 3.0)]) - 40.0).abs() < 1e-4);
    // Type 1 adds, type 0 sets to the last value.
    assert_eq!(applied(10.0, &[change(1, 2.0), change(1, -5.0)]), 7.0);
    assert_eq!(applied(10.0, &[change(0, 1.0), change(0, 4.0)]), 4.0);
}

/// A weapon's mod and a defect on one key add their fractions before they
/// multiply; a key the mod does not touch stays.
#[test]
fn a_mod_and_a_defect_on_one_key_add_before_they_multiply() {
    let data = Modifications::shared();
    let defect = data
        .defects
        .iter()
        .find(|row| {
            row.modifiers
                .iter()
                .any(|modifier| modifier.path == "parameters/reload_time")
        })
        .expect("a defect slows the reload");
    let slower = defect
        .modifiers
        .iter()
        .find(|modifier| modifier.path == "parameters/reload_time")
        .unwrap();
    assert_eq!(slower.kind, 2);
    // 2044: the reload time -15 %.
    let alone = data.modified(&[(2044, false)], "parameters/reload_time", 3.167);
    assert!((alone - 3.167 * 0.85).abs() < 1e-5, "{alone}");
    let with = data.modified(
        &[(2044, false), (defect.id, true)],
        "parameters/reload_time",
        3.167,
    );
    assert!(
        (with - 3.167 * (1.0 - 0.15 + slower.value)).abs() < 1e-4,
        "{with}"
    );
    assert_eq!(
        data.modified(&[(2044, false)], "parameters/rounds_per_minute", 600.0),
        600.0
    );
}

/// The properties of the lobby's one order of a card's built-in lines
/// (`BonusOrder.tsv`, `ItemInfoRenderer.inBonusOrder`), each once.
fn lobby_bonus_order() -> Vec<u32> {
    let table =
        include_str!("../../../../../flash/lobby_menu/tables/survarium/data/BonusOrder.tsv");
    let mut lines = table.lines().filter(|line| !line.starts_with('#'));
    assert_eq!(
        lines.next(),
        Some(
            "list\tprop:int\tname:String\twords:String\tgroup:survarium.constants.BonusGroup\ttip:String"
        )
    );
    let props: Vec<u32> = lines
        .map(|line| line.split('\t').nth(1).unwrap().parse().unwrap())
        .collect();
    let mut once = props.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), props.len(), "BonusOrder.tsv: a property twice");
    props
}

/// The modifications of `data` whose card line has no place in the
/// lobby's order: the card stops on one built in (`inBonusOrder`).
fn without_a_bonus_place(data: &Modifications) -> Vec<String> {
    let order = lobby_bonus_order();
    data.modifications
        .iter()
        .filter(|modification| !order.contains(&modification.shown.property))
        .map(|modification| format!("{} ({})", modification.id, modification.shown.property))
        .collect()
}

#[test]
fn every_modification_line_has_a_place_in_the_lobbys_bonus_order() {
    let mut missing = without_a_bonus_place(Modifications::shared());
    let order = lobby_bonus_order();
    for (list, row) in appended_modifications() {
        for prop in row["ui_desc"]["props_list"].as_array().unwrap() {
            let id = u32::try_from(prop["prop_id"].as_u64().unwrap()).unwrap();
            if !order.contains(&id) {
                missing.push(format!("{list}: {} ({id})", row["id"]));
            }
        }
    }
    assert!(missing.is_empty(), "no row in BonusOrder.tsv: {missing:?}");
}

/// [`every_modification_line_has_a_place_in_the_lobbys_bonus_order`] on a
/// server game data file as `release/build-content` makes it
/// (`SRP_TEST_GAME_DATA`): srp's own modifications too.
#[test]
#[ignore = "needs SRP_TEST_GAME_DATA: a server-game-data.db made by release/build-content"]
fn every_modification_line_of_the_built_game_data_has_a_place_in_the_bonus_order() {
    use super::super::game_data::GameData;
    let path = std::env::var_os("SRP_TEST_GAME_DATA").expect("SRP_TEST_GAME_DATA");
    let data = GameData::open(std::path::Path::new(&path)).unwrap();
    let file = |path: &str| data.file(path).unwrap_or_else(|| panic!("no {path}"));
    let table = Modifications::parse(
        file(MODIFICATIONS_PATH),
        file(CRAFT_PATH),
        file(REROLL_PATH),
    )
    .unwrap();
    assert!(table.modifications.len() > 160, "{}", table.modifications.len());
    let missing = without_a_bonus_place(&table);
    assert!(missing.is_empty(), "no row in BonusOrder.tsv: {missing:?}");
}

/// The lobby's tables of what each item can roll (`lobby_rolls`, made at
/// the lobby's build) give every item the kinds the server's rolls pick
/// from for it ([`Modifications::candidates`] holding nothing), and each kind
/// its row.
#[test]
fn the_lobbys_tables_are_the_servers_rolls() {
    let data = Modifications::shared();
    let [(_, items), (_, kinds), _] = lobby_rolls(super::super::game_data::shared()).unwrap();
    let listed: std::collections::BTreeMap<u16, Vec<u8>> = items
        .lines()
        .skip(1)
        .map(|line| {
            let (dict_id, kinds) = line.split_once('\t').unwrap();
            (
                dict_id.parse().unwrap(),
                kinds.split(' ').map(|kind| kind.parse().unwrap()).collect(),
            )
        })
        .collect();
    for item in all_item_mods() {
        let mut expected: Vec<u8> = data
            .candidates(item.dict_id, &[])
            .iter()
            .map(|row| row.kind)
            .collect();
        expected.sort_unstable();
        expected.dedup();
        assert_eq!(
            listed.get(&item.dict_id).cloned().unwrap_or_default(),
            expected,
            "{}",
            item.dict_id
        );
    }
    assert!(listed.len() > 140, "{}", listed.len());
    // Every kind listed has its row.
    let rows: Vec<&str> = kinds.lines().skip(1).collect();
    for kind in listed.values().flatten() {
        assert!(rows.iter().any(|row| row.split('\t').next() == Some(&kind.to_string())), "{kind}");
    }
}

#[test]
fn magazine_reload_uses_the_cooked_factor_and_complete_animation_pairs() {
    use ConfigValue::{Float, Indexed, Integer, Named, String as Text};
    let changes = |factor, count| {
        let mut entries = vec![Named(vec![
            ("type".into(), Integer(3)),
            ("path".into(), Indexed(vec![Text("parameters".into())])),
            ("value".into(), Indexed(vec![Text("srp_reload_factor".into()), Float(factor)])),
        ])];
        for i in 0..count {
            entries.push(Named(vec![
                ("type".into(), Integer(0)),
                ("path".into(), Indexed(vec![
                    Text("states".into()), Text("reload".into()), Text("user_animations".into()), Integer(i),
                ])),
                ("value".into(), Text(format!("hands_{}", i % 4))),
            ]));
        }
        Named(vec![("modifiers".into(), Indexed(entries))])
    };
    let reload = magazine_reload(&changes(0.83, 8)).unwrap().unwrap();
    assert_eq!(reload.factor, 0.83);
    assert_eq!(reload.hands.unwrap()[1], ["hands_2", "hands_3"]);
    assert_eq!(magazine_reload(&changes(1.25, 0)).unwrap().unwrap().hands, None);
    assert!(magazine_reload(&changes(1.0, 7)).is_err());
    assert!(magazine_reload(&changes(1.0, 9)).is_err());
    assert!(magazine_reload(&changes(f32::NAN, 8)).is_err());
}
