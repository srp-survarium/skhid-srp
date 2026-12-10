use super::*;

/// The grant's table with `edit` made to its keys.
fn edited(edit: impl FnOnce(&mut Vec<(String, ConfigValue)>)) -> Result<NewAccount, String> {
    let mut entries = match ConfigValue::parse(game_data::file(PATH)).unwrap() {
        ConfigValue::Named(entries) => entries,
        other => panic!("{other:?}"),
    };
    edit(&mut entries);
    NewAccount::parse(&ConfigValue::Named(entries).to_bytes().unwrap())
}

/// A key missing, one it has not, a slot no kit has, a preset after one
/// missing: refused, named.
#[test]
fn a_table_of_other_keys_is_refused_naming_them() {
    let table = |entries: Vec<(&str, ConfigValue)>| {
        let entries = entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect();
        NewAccount::parse(&ConfigValue::Named(entries).to_bytes().unwrap())
    };
    assert_eq!(
        table(vec![("silver", ConfigValue::Integer(1))]),
        Err(format!("{PATH}: no `preset_1`"))
    );
    assert_eq!(
        table(vec![("kit_1", ConfigValue::Named(Vec::new()))]),
        Err(format!("{PATH}: `kit_1` is no key of it"))
    );
    assert_eq!(
        table(vec![("preset_6", ConfigValue::Named(Vec::new()))]),
        Err(format!("{PATH}: `preset_6` is no key of it"))
    );
    let worn = ConfigValue::Named(vec![("23".into(), ConfigValue::String("ppsh".into()))]);
    assert_eq!(
        table(vec![(
            "preset_1",
            ConfigValue::Named(vec![("kit_1".into(), worn)])
        )]),
        Err(format!("{PATH}: `preset_1/kit_1/23`: no slot of a kit"))
    );
    assert_eq!(
        table(vec![(
            "preset_1",
            ConfigValue::Named(vec![("kit_4".into(), ConfigValue::Named(Vec::new()))])
        )]),
        Err(format!("{PATH}: `preset_1/kit_4` is no key of it"))
    );
    // Preset 2 named preset 3: preset 2 is missing.
    let renamed = edited(|entries| {
        entries
            .iter_mut()
            .find(|(key, _)| key == "preset_2")
            .unwrap()
            .0 = "preset_3".into();
    });
    assert_eq!(renamed, Err(format!("{PATH}: no `preset_2`")));
    let without = edited(|entries| {
        let ConfigValue::Named(preset) = &mut entries
            .iter_mut()
            .find(|(key, _)| key == "preset_2")
            .unwrap()
            .1
        else {
            panic!()
        };
        preset.retain(|(key, _)| key != "pocket_units");
    });
    assert_eq!(without, Err(format!("{PATH}: no `preset_2/pocket_units`")));
}

/// Pockets the gear does not open, or that take fewer units than the
/// table gives, are named: preset 1's three pockets of three, with the
/// oxygen tank on the back, two pockets of two.
#[test]
fn pockets_the_gear_does_not_give_are_named() {
    let mut grant = on_the_test_data();
    grant.active.pocket_units = 3;
    grant.active.all_kits.push((15, "antitoxin".into()));
    let table = Modifications::shared();
    let wrong = grant.check(Dictionary::shared(), table, SkillsTree::shared());
    assert_eq!(wrong.len(), 3 * 3, "{wrong:?}");
    assert!(
        wrong.contains(
            &"preset 1 kit 1: slot 15: the gear opens 2 pockets of 2 units, 3 of `antitoxin` asked"
                .into()
        )
    );
}

/// A modification of the grant opens a pocket as the item's own do: a
/// preset 2 kit's "Wanderer" container given a pocket of its own (1030;
/// the released data has it built in, the test data does not) opens the
/// third, beside the Keeper vest's (1030). Without it the antitoxins'
/// pocket is shut.
#[test]
fn a_pocket_a_modification_of_the_grant_opens_is_open() {
    let table = Modifications::shared();
    let mut grant = on_the_test_data();
    grant.own.push(("speed_booster".into(), 10));
    grant.saved = vec![Preset {
        all_kits: Vec::new(),
        kits: [
            Vec::new(),
            worn(&[
                (0, "edge_helmet_5"),
                (1, "edge_mask_5"),
                (2, "edge_torso_5"),
                (3, "edge_back_5"),
                (5, "edge_gloves_5"),
                (6, "edge_boots_5"),
                (13, "medkit"),
                (14, "speed_booster"),
                (15, "antitoxin"),
            ]),
            Vec::new(),
        ],
        pocket_units: 2,
    }];
    grant.modifications.push(("edge_back_5".into(), 1030));
    assert_eq!(
        grant.check(Dictionary::shared(), table, SkillsTree::shared()),
        Vec::<String>::new()
    );
    grant
        .modifications
        .retain(|(name, id)| !(name == "edge_back_5" && *id == 1030));
    let wrong = grant.check(Dictionary::shared(), table, SkillsTree::shared());
    assert_eq!(
        wrong,
        ["preset 2 kit 2: slot 15: the gear opens 2 pockets of 2 units, 2 of `antitoxin` asked"]
    );
}

/// The grant on the test data: refused, naming the items of patches it
/// predates; the released data has them.
#[test]
fn the_test_data_lacks_items_of_the_grant() {
    let error = check_data(game_data::shared()).unwrap_err().to_string();
    assert!(
        error.contains("gameplay/srp/new_account.options: no item `akmsu`, "),
        "{error}"
    );
}

/// A faction whose quests the lobby does not show (5, 6 or none) is
/// refused at load: a sign-up could not choose it.
#[test]
fn a_faction_without_quests_is_refused() {
    assert_eq!(QuestFaction::try_from(1).map(QuestFaction::id), Ok(1));
    for id in [0, 5, 6] {
        assert_eq!(QuestFaction::try_from(id), Err(id));
    }
    let grant = edited(|entries| {
        entries
            .iter_mut()
            .find(|(key, _)| key == "faction")
            .unwrap()
            .1 = ConfigValue::Integer(5);
    });
    assert_eq!(
        grant,
        Err(format!(
            "{PATH}: `faction` is 5, not one whose quests the lobby shows ([1, 2, 3, 4])"
        ))
    );
}

/// An item's modifications are a list of ids, one or more; a single id is
/// refused, naming the key.
#[test]
fn an_items_modifications_are_a_list() {
    let grant = edited(|entries| {
        entries
            .iter_mut()
            .find(|(key, _)| key == "own_modifications")
            .unwrap()
            .1 = ConfigValue::Named(vec![
            (
                "edge_mask_5".into(),
                ConfigValue::Indexed(vec![ConfigValue::Integer(1064)]),
            ),
            ("edge_gloves_5".into(), ConfigValue::Integer(1004)),
        ]);
    });
    assert_eq!(
        grant,
        Err(format!(
            "{PATH}: `own_modifications/edge_gloves_5` is Integer(1004), not a list of ids"
        ))
    );
}

/// `(slot, item)` pairs as a kit's worn items.
fn worn(items: &[(u8, &str)]) -> Vec<Worn> {
    items.iter().map(|&(slot, name)| (slot, name.to_owned())).collect()
}

/// A grant of items the test data has, its own (not the released table's,
/// which names items of later patches): preset 1 the Scavengers' chemical
/// gear with the oxygen tank on the back, two pockets of two, three kits
/// of one weapon; skills of the test data's tree alone (it predates the
/// medical tree). What it checks of what it owns and of its modifications.
fn on_the_test_data() -> NewAccount {
    NewAccount {
        level: 15,
        skills: vec![(101, 5), (102, 2)],
        silver: 1000,
        rounds: 1000,
        faction: QuestFaction::try_from(1).unwrap(),
        reputation_level: 5,
        own: [("tt_33", 1), ("medkit", 50), ("antitoxin", 50), ("bandages", 20)]
            .map(|(name, units)| (name.to_owned(), units))
            .to_vec(),
        active: Preset {
            all_kits: worn(&[
                (1, "scav_resp_1"),
                (2, "scav_torso_4"),
                (3, "scav_oxygen_1"),
                (4, "scav_legs_2"),
                (5, "scav_gloves_2"),
                (6, "scav_boots_2"),
                (13, "medkit"),
                (14, "bandages"),
            ]),
            kits: [
                worn(&[(7, "ak_74n"), (8, "ammo_5.45x39_7n6m")]),
                worn(&[(7, "rem_700"), (8, "ammo_7.62x51")]),
                worn(&[(7, "mp_153"), (8, "ammo_12mm_buck")]),
            ],
            pocket_units: 2,
        },
        saved: Vec::new(),
        modifications: vec![
            ("scav_resp_1".into(), 1183),
            ("scav_gloves_2".into(), 1133),
        ],
        camouflages: vec![("scav_torso_4".into(), "camo_city".into())],
    }
}

/// A camouflage its item does not take (no `camo_available`), an item that is no camouflage, and
/// one on an item it is not given are named; the jacket's passes.
#[test]
fn a_camouflage_its_item_does_not_take_is_named() {
    let grant = on_the_test_data();
    let with = |item: &str, camouflage: &str| {
        let mut grant = grant.clone();
        grant.camouflages = vec![(item.to_owned(), camouflage.to_owned())];
        grant.check(Dictionary::shared(), Modifications::shared(), SkillsTree::shared())
    };
    assert_eq!(with("scav_torso_4", "camo_city"), Vec::<String>::new());
    assert_eq!(with("medkit", "camo_city"), ["camouflage `camo_city` is none `medkit` takes"]);
    assert_eq!(with("scav_torso_4", "medkit"), ["`medkit` is no camouflage"]);
    assert_eq!(
        with("edge_torso_5", "camo_city"),
        ["camouflage `camo_city` of `edge_torso_5`, which it is not given"]
    );
}

/// A pocket's item must be owned with at least a pocket's units: the
/// pockets take theirs from what it owns.
#[test]
fn a_pocket_of_an_item_not_owned_is_named() {
    let table = Modifications::shared();
    let mut grant = on_the_test_data();
    assert_eq!(
        grant.check(Dictionary::shared(), table, SkillsTree::shared()),
        Vec::<String>::new()
    );
    grant.own.retain(|(name, _)| name != "bandages");
    let wrong = grant.check(Dictionary::shared(), table, SkillsTree::shared());
    assert_eq!(wrong.len(), 3, "{wrong:?}");
    assert_eq!(
        wrong[0],
        "preset 1 kit 1: slot 14: 2 of `bandages` asked, 0 owned (`own/bandages`)"
    );
}

/// A modification of a type its item does not take, on a stack, or on an
/// item it is not given, is named; one on an item it owns but no kit wears
/// passes, and one beside a default of its type (the gloves' 1133 with
/// their 1130) is the owner's choice and passes.
#[test]
fn a_modification_its_item_does_not_take_is_named() {
    let table = Modifications::shared();
    let grant = on_the_test_data();
    let with = |item: &str, id: u32| {
        let mut grant = grant.clone();
        grant.modifications = vec![(item.to_owned(), id)];
        grant.check(Dictionary::shared(), table, SkillsTree::shared())
    };
    assert_eq!(with("scav_gloves_2", 1133), Vec::<String>::new());
    assert_eq!(
        with("scav_gloves_2", 1183),
        ["modification 1183 is none `scav_gloves_2` takes"]
    );
    assert_eq!(
        with("medkit", 1133),
        ["modification 1133 is none `medkit` takes"]
    );
    // The TT-33 is owned, unworn.
    assert_eq!(
        with("tt_33", 1133),
        ["modification 1133 is none `tt_33` takes"]
    );
    assert_eq!(
        with("edge_gloves_5", 1004),
        ["modification 1004 of `edge_gloves_5`, which it is not given"]
    );
    // The Keeper mask takes no armour.
    let mut keeper = grant.clone();
    keeper.own.push(("edge_mask_5".into(), 1));
    keeper.modifications = vec![("edge_mask_5".into(), 1004)];
    assert_eq!(
        keeper.check(Dictionary::shared(), table, SkillsTree::shared()),
        ["modification 1004 is none `edge_mask_5` takes"]
    );
}

/// An item holds at most [`MAX_RANK`] modifications of its own, with those
/// it comes with (items.tsv `start`).
#[test]
fn more_modifications_than_an_item_holds_are_named() {
    let mut grant = on_the_test_data();
    grant.own.push(("edge_helmet_5".into(), 1));
    grant.modifications = [1004, 1024, 1064, 1003]
        .map(|id| ("edge_helmet_5".to_owned(), id))
        .to_vec();
    assert_eq!(
        grant.check(
            Dictionary::shared(),
            Modifications::shared(),
            SkillsTree::shared()
        ),
        ["`edge_helmet_5`: 4 modifications of its own and the 0 it comes with, more than 3"]
    );
    grant.modifications.pop();
    assert_eq!(
        grant.check(
            Dictionary::shared(),
            Modifications::shared(),
            SkillsTree::shared()
        ),
        Vec::<String>::new()
    );
}

/// Skills the tree does not allow at the level are named.
#[test]
fn skills_past_the_level_are_named() {
    let mut grant = on_the_test_data();
    grant.level = 6;
    assert_eq!(
        grant.check(
            Dictionary::shared(),
            Modifications::shared(),
            SkillsTree::shared()
        ),
        ["level 6: 7 points spent at level 6"]
    );
}
