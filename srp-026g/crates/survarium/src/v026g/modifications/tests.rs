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
    assert_eq!(data.modifications.len(), 158);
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
    // The last type, 40: the Fringe Settlers' reputation.
    let edge = data.modification(1280).unwrap();
    assert_eq!((edge.kind, edge.drop_weight), (40, 0.0));
    // 40 types, 1..=40.
    let mut kinds: Vec<u8> = data.modifications.iter().map(|m| m.kind).collect();
    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(kinds, (1..=40).collect::<Vec<u8>>());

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
    // j + 1.
    let rifle = item_mods(dict("ak_74m")).unwrap();
    assert_eq!(rifle.modifications, 0b1_1111_1011_1110);
    assert_eq!(rifle.defects, 0b1011_1110);
    assert!(!rifle.camo && !rifle.decal);
    // A bolt-action rifle chambers a round (6) and has no rate of fire
    // (4); an automatic one the other way round.
    let bolt = item_mods(dict("mosin_nagant")).unwrap();
    assert_eq!(bolt.modifications & 0b101_0000, 0b100_0000);
    assert_eq!(rifle.modifications & 0b101_0000, 0b001_0000);
    // A vest: armour and the like, and it takes a camouflage and decals.
    let vest = item_mods(dict("edge_torso_2")).unwrap();
    assert_eq!(vest.modifications, 0x1_31E7_E000);
    assert!(vest.camo && vest.decal);
    // Nothing for ammo or a camouflage itself.
    assert_eq!(item_mods(dict("ammo_7.62x25")), None);
    assert_eq!(item_mods(dict("camo_city")), None);
    // 47 items take cosmetics: the vests and the trousers.
    assert_eq!(all_item_mods().iter().filter(|item| item.camo).count(), 47);
    assert!(all_item_mods().iter().all(|item| item.camo == item.decal));
    assert!(
        all_item_mods()
            .windows(2)
            .all(|pair| pair[0].dict_id < pair[1].dict_id)
    );
    // No item names a type that has no modification or defect.
    for item in all_item_mods() {
        assert_eq!(item.modifications >> 41, 0);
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
    assert_eq!(cosmetic_slots(&rifle, "wpn_aslt", "drp_decl"), [0, 1]);
    assert_eq!(cosmetic_slots(&rifle, "wpn_pistol", "prm_decl"), [0, 1]);
    assert_eq!(
        cosmetic_slots(&rifle, "wpn_aslt", "drp_camo"),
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
    assert_eq!(cosmetic_slots(&vest, "arm_tors", "drp_decl"), DECAL_SLOTS);
    assert_eq!(cosmetic_slots(&vest, "arm_tors", "drp_camo"), [CAMO_SLOT]);
    let plain = ItemMods {
        camo: false,
        decal: false,
        ..rifle
    };
    assert!(cosmetic_slots(&plain, "wpn_aslt", "drp_decl").is_empty());
    assert!(cosmetic_slots(&plain, "wpn_aslt", "drp_camo").is_empty());
    assert!(cosmetic_slots(&rifle, "wpn_aslt", "wpn_aslt").is_empty());
    assert!(is_weapon_kind("wpn_smg") && !is_weapon_kind("arm_tors") && !is_weapon_kind(""));
}

#[test]
fn a_scope_goes_on_a_weapon_the_modules_table_fits_it_to() {
    use crate::v026g::scopes::fixtures::{self, COBRA, LONE_SCOPE, PSO_1};
    use crate::v026g::weapon_modules::Modules;
    let modules = fixtures::modules();
    let (ak, ak_premium, svd) = (dict("ak_74n"), dict("ak_74n_premium"), dict("svd"));
    let (vest, camo) = (dict("edge_torso_2"), dict("camo_city"));
    for weapon in [ak, ak_premium] {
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
    // Types 1..=5, 7..=9 and 12: 11 has no drop weight, 6 is a bolt
    // action's, 10 (reliability) never rolls (2026-10-23).
    assert_eq!(
        seen.into_iter().collect::<Vec<u8>>(),
        [1, 2, 3, 4, 5, 7, 8, 9, 12]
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
        let id = data.roll(rifle, &[], &mut rng).unwrap();
        counts[(id % 10) as usize] += 1;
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
    // A backpack takes three types that roll in the data (18, 24, 32; as
    // Skhid's Marauder backpack and Bandit balaclava take three), and 32 is
    // reliability, which never rolls (the owner's rule of 2026-10-23): with
    // one of its own, the replaced one's type and the other are left, two
    // types, so another strength fills the offer; with two, only the
    // replaced one's type.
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
            assert_ne!(kind(choice), kind(1201), "reliability");
            assert!(data.fits(backpack, &[], choice));
            kinds_seen.insert(kind(choice));
        }
        // Both types left are offered before a second strength of one.
        let kinds: std::collections::BTreeSet<u8> = choices.iter().map(|&id| kind(id)).collect();
        assert_eq!(kinds.len(), 2);
    }
    assert_eq!(kinds_seen, [kind(1062), kind(1120)].into());
    for held in [&[1062, 1120][..], &[1062, 1120, 1201]] {
        let choices = data
            .reroll_choices(backpack, held, 1062, &mut rng)
            .expect("an offer");
        assert!(
            choices
                .ids()
                .iter()
                .all(|&id| kind(id) == kind(1062) && id != 1062)
        );
    }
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
    // A full backpack's reliability: none.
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

/// The lobby shows the premium bonuses (the golden weapons' silver, the
/// premium armour's experience and reputation) in gold as the most there
/// is (`ModificationRolls.isPremium`, by `ItemFactory.BONUS_UI`'s property
/// and value; docs/notes/max-bonus.md). True while no modification gives
/// that property more, and none rolls it (its `RollKinds` row would decide then).
#[test]
fn the_premium_bonuses_are_the_most_their_property_gives() {
    use std::collections::BTreeMap;

    let source = include_str!("../../../../../flash/lobby_menu/src/survarium/item/ItemFactory.as");
    let start = source
        .find("BONUS_UI:Array = [")
        .expect("the lobby's BONUS_UI");
    let rows = &source[start..];
    let rows = &rows[rows.find('\n').unwrap() + 1..rows.find("\n      ];").unwrap()];
    // Its values: modifications.tsv's, as the movie reads them
    // (`ItemFactory.bonusValue`, the build's ModificationValues).
    let table = include_str!("../../../../../scripts/content-edit/modifications.tsv");
    let value_of = |id: &str| -> f64 {
        table
            .lines()
            .find_map(|line| {
                let cells: Vec<&str> = line.split('\t').collect();
                (cells[0] == id).then(|| cells[2].parse().unwrap())
            })
            .unwrap_or_else(|| panic!("modifications.tsv: no {id}"))
    };
    // `[<id>,<icon>,<prop id>], // <name>` a line.
    let premium: BTreeMap<u32, f64> = rows
        .lines()
        .map(|line| {
            let row = line.split("//").next().unwrap().trim();
            let row = row.trim_end_matches(',').trim_start_matches('[');
            let fields: Vec<&str> = row.trim_end_matches(']').split(',').collect();
            let [id, _, prop_id] = fields[..] else {
                panic!("a BONUS_UI row: {line}")
            };
            (prop_id.trim().parse().unwrap(), value_of(id.trim()))
        })
        .collect();
    // Silver, experience and the four factions' reputation.
    assert_eq!(premium.len(), 6, "{premium:?}");

    let data = Modifications::shared();
    let taken = all_item_mods()
        .iter()
        .fold(0u64, |mask, item| mask | item.modifications);
    let root = ConfigValue::parse(super::super::game_data::file(MODIFICATIONS_PATH)).unwrap();
    let mut seen = 0;
    for row in root.req("modifications").unwrap().children() {
        let id = number(row.req("id").unwrap()).unwrap();
        let Some(props) = row
            .req("ui_desc")
            .and_then(|desc| desc.req("props_list"))
            .ok()
        else {
            continue;
        };
        for prop in props.children() {
            let prop_id = u32::try_from(prop.i32_at("prop_id").unwrap()).unwrap();
            let Some(&best) = premium.get(&prop_id) else {
                continue;
            };
            seen += 1;
            let value = prop.req("prop_value").unwrap();
            let value = value
                .as_str()
                .and_then(|text| text.parse::<f64>().ok())
                .or_else(|| value.as_f32().map(f64::from))
                .unwrap_or_else(|| panic!("modification {id}: a prop_value"));
            assert!(
                value.abs() <= best.abs() + 1e-9,
                "modification {id} gives property {prop_id} {value}, more than the premium {best}"
            );
            let modification = data.modification(id).unwrap();
            assert!(
                modification.drop_weight <= 0.0 || taken & (1 << modification.kind) == 0,
                "modification {id} rolls property {prop_id}: its RollKinds row decides it"
            );
        }
    }
    assert!(seen >= premium.len(), "{seen}");
}

/// The ids of the "reliability" modifications ("Надежность"): those that
/// change nothing but wear.
fn reliability_ids(data: &Modifications) -> Vec<u32> {
    data.modifications
        .iter()
        .filter(|row| row.only_changes_wear())
        .map(|row| row.id)
        .collect()
}

/// The owner's rule of 2026-10-23 (docs/notes/no-reliability-roll.md):
/// which modifications are reliability, by the data.
#[test]
fn reliability_is_the_ten_rows_that_only_change_wear() {
    let data = Modifications::shared();
    let ids = reliability_ids(data);
    let expected: Vec<u32> = (1200..=1204).chain(2090..=2094).collect();
    assert_eq!(ids, expected);
    for &id in &ids {
        let row = data.modification(id).unwrap();
        assert_eq!(row.name, "st_modify_reliability");
        assert!(row.drop_weight > 0.0 && !row.rolls(), "{id}");
        assert_eq!(row.lobby_info.len(), 1);
        assert_eq!(row.lobby_info[0].0, "reliability");
    }
    // The lobby names a modification by its property: reliability's (123,
    // `st_multiplicative_reliability_modifier`, "Reliability" /
    // "Надійність" / "Надежность") is shown by these ten and no other.
    let root = ConfigValue::parse(super::super::game_data::file(MODIFICATIONS_PATH)).unwrap();
    let mut showing = Vec::new();
    for row in root.req("modifications").unwrap().children() {
        let id = number(row.req("id").unwrap()).unwrap();
        let props = row
            .req("ui_desc")
            .and_then(|desc| desc.req("props_list"))
            .unwrap()
            .children();
        if props
            .iter()
            .any(|prop| prop.i32_at("prop_id").unwrap() == 123)
        {
            showing.push(id);
        }
    }
    showing.sort_unstable();
    assert_eq!(showing, expected);
    // Only these change wear, and every other row with a drop weight rolls.
    for row in &data.modifications {
        let wear = row
            .modifiers
            .iter()
            .any(|modifier| WEAR_PARAMETERS.contains(&modifier.path.as_str()));
        assert_eq!(wear, ids.contains(&row.id), "{}", row.id);
        if !ids.contains(&row.id) {
            assert_eq!(row.rolls(), row.drop_weight > 0.0, "{}", row.id);
        }
    }
}

/// No roll of any item gives reliability: a drop's, an upgrade's (both
/// [`Modifications::roll`]) and a reroll's offer, whatever the item holds,
/// reliability included.
#[test]
fn no_roll_gives_reliability() {
    let data = Modifications::shared();
    let reliability = reliability_ids(data);
    let mut rng = Rng::new(23);
    let (mut weapons, mut gear) = (0, 0);
    for item in all_item_mods() {
        if item.modifications == 0 {
            continue;
        }
        let dict_id = item.dict_id;
        let kind = item_params(dict_id).map_or("", |params| params.kind);
        if is_weapon_kind(kind) {
            weapons += 1;
        } else {
            gear += 1;
        }
        // The reliability this item could hold, as one from before.
        let own: Vec<u32> = reliability
            .iter()
            .copied()
            .filter(|&id| data.fits(dict_id, &[], id))
            .take(1)
            .collect();
        for held in [&[][..], &own] {
            assert!(
                data.candidates(dict_id, held)
                    .iter()
                    .all(|row| !reliability.contains(&row.id)),
                "{dict_id}"
            );
        }
        for _ in 0..20 {
            let rolled = data.roll_for_rarity(dict_id, 3, &mut rng);
            assert!(
                rolled.iter().all(|id| !reliability.contains(id)),
                "{dict_id}"
            );
            let mut held = own.clone();
            if let Some(id) = data.roll(dict_id, &held, &mut rng) {
                assert!(!reliability.contains(&id), "{dict_id}");
                held.push(id);
            }
            for &replaced in &held {
                if let Some(choices) = data.reroll_choices(dict_id, &held, replaced, &mut rng) {
                    for &choice in choices.ids() {
                        assert!(!reliability.contains(&choice), "{dict_id}");
                        assert_ne!(choice, replaced);
                        let others: Vec<u32> =
                            held.iter().copied().filter(|&id| id != replaced).collect();
                        assert!(data.fits(dict_id, &others, choice), "{dict_id}");
                    }
                }
            }
        }
    }
    assert!(
        weapons >= 50 && gear >= 100,
        "{weapons} weapons, {gear} gear"
    );

    // A rifle's reliability rerolls into another, valid modification.
    let rifle = dict("ak_74m");
    for _ in 0..200 {
        let choices = data
            .reroll_choices(rifle, &[2090, 2000], 2090, &mut rng)
            .expect("an offer");
        for &choice in choices.ids() {
            assert!(!reliability.contains(&choice));
            assert!(data.fits(rifle, &[2000], choice));
        }
    }
}

/// The stock data, before the edit lists of release/content.tsv: the items
/// for which reliability was one of three types that roll (backpacks, masks
/// and respirators, oxygen packs) have two left, so they reach two
/// modifications of their own by rolls, and none is left to offer for the
/// reliability of a full one. No item that took a roll before has none now.
/// On live, `armor.tsv`'s masks give them a third type
/// ([`every_item_rolls_three_types_with_the_tables_masks`]).
#[test]
fn items_of_few_types_roll_two() {
    let data = Modifications::shared();
    let reliability = reliability_ids(data);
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

    // A full backpack: its reliability has nothing to turn into, its
    // others another strength of their own type.
    let backpack = dict("scav_back_1");
    let full = [1062, 1120, 1201];
    assert_eq!(data.reroll_choices(backpack, &full, 1201, &mut rng), None);
    assert!(data.candidates(backpack, &[1062, 1120]).is_empty());
    assert_eq!(data.roll(backpack, &[1062, 1120], &mut rng), None);
    let choices = data
        .reroll_choices(backpack, &full, 1120, &mut rng)
        .unwrap();
    for &choice in choices.ids() {
        assert!(!reliability.contains(&choice));
        assert_eq!(data.modification(choice).unwrap().kind, 24);
    }
}

/// The types a roll may give an item with this `available_modifications_mask`
/// (as bits) that holds nothing: those with a modification that rolls
/// ([`Modification::rolls`]), less the types of its defaults.
fn rollable_types(data: &Modifications, mask: u64, defaults: &[u32]) -> u32 {
    let rolling = data
        .modifications
        .iter()
        .filter(|row| row.rolls())
        .fold(0_u64, |kinds, row| kinds | 1 << row.kind);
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

/// The owner's rule of 2026-10-23 (docs/notes/no-reliability-roll.md): with
/// reliability out, every item that rolls has at least three types once
/// `armor.tsv`'s masks are on (masks Armor, oxygen packs Weight limit and
/// Energy costs, the Pilgrim container Energy costs), so an upgrade is never
/// refused for nothing to roll and a full item's reliability always has
/// another type to turn into. The stock test archive's items with the table's
/// masks laid on.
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
    let mut rolling = 0;
    for entry in &dictionary.items {
        let Some(item) = item_mods(entry.dict_id) else {
            continue;
        };
        let mask = masks
            .get(&entry.cfg_name)
            .map_or(item.modifications, |mask| bits(mask));
        let types = rollable_types(data, mask, defaults_of(&entry.cfg_name));
        assert!(
            types == 0 || types >= 3,
            "{} rolls {types} types",
            entry.name
        );
        rolling += usize::from(types > 0);
    }
    assert!(rolling > 150, "{rolling}");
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
        let types = rollable_types(data, bits(mask), &[]);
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
        let types = rollable_types(&table, item.modifications, defaults);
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
    assert_eq!(lines.next(), Some("list\tprop:int\tname:String\twords:String"));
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
    let [(_, items), (_, kinds)] = lobby_rolls(super::super::game_data::shared()).unwrap();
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
    assert!(listed.len() > 150, "{}", listed.len());
    // Every kind listed has its row.
    let rows: Vec<&str> = kinds.lines().skip(1).collect();
    for kind in listed.values().flatten() {
        assert!(rows.iter().any(|row| row.split('\t').next() == Some(&kind.to_string())), "{kind}");
    }
}
