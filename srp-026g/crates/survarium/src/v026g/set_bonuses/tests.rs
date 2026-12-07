use super::*;
use crate::v026g::game_data::{TEST_SETS, key_value_config};
use crate::v026g::localization;

fn dict(name: &str) -> u16 {
    Dictionary::shared().item_named(name).unwrap_or_else(|| panic!("no {name}")).dict_id
}

/// The Zubr UM-4's five pieces, the test data's set ([`TEST_SETS`]).
const ZUBR: [&str; 5] = ["ren_helmet_6", "ren_torso_6", "ren_legs_6", "ren_gloves_6", "ren_boots_6"];

fn worn(names: &[&str]) -> Vec<u16> {
    names.iter().map(|name| dict(name)).collect()
}

/// A key/value table of sets held to the test data.
fn resolved(table: &str) -> Result<SetBonuses, Vec<String>> {
    let table = SetsTable::parse(&key_value_config(table)).unwrap();
    SetBonuses::resolve(
        &table,
        Dictionary::shared(),
        item_params::all(),
        Modifications::shared(),
        localization::shared(Language::English),
    )
}

/// What `set` adds to a kit of no skills.
fn added(set: &BonusSet) -> [f32; MODIFIERS] {
    let mut modifiers = [0.0; MODIFIERS];
    set.add_to(&mut modifiers);
    modifiers
}

/// The whole set: its bonus, each modification's value on its player modifier, added to what the
/// kit has. One piece off, or another set's piece in its place: nothing.
#[test]
fn the_whole_set_gives_its_bonus_and_one_piece_off_gives_none() {
    let sets = SetBonuses::shared();
    let set = sets.whole(worn(&ZUBR)).expect("the whole set");
    assert_eq!(set.key(), "zubr_um4");
    assert_eq!(set.bonus(), [1124, 1113]);
    let indices: Vec<usize> = set.adds().iter().map(|&(index, _)| index).collect();
    assert_eq!(indices, [5, 4]);
    let value = |id: u32| Modifications::shared().modification(id).unwrap().modifiers[0].value;
    let carry = skills::modifier_index("max_carried_weight").unwrap();
    let movement = skills::modifier_index("movement_speed").unwrap();
    let mut expected = [0.0; MODIFIERS];
    expected[carry] = value(1124);
    expected[movement] = value(1113);
    assert_eq!(added(set), expected);
    // Beside a skill's value of the same modifier: the two add up.
    let mut modifiers = [0.0; MODIFIERS];
    modifiers[carry] = 5.0;
    sets.add_to(worn(&ZUBR), &mut modifiers);
    assert_eq!(modifiers[carry], 5.0 + value(1124));

    for off in 0..ZUBR.len() {
        let mut kit = worn(&ZUBR);
        kit.remove(off);
        assert!(sets.whole(kit.iter().copied()).is_none(), "without {}", ZUBR[off]);
        let mut modifiers = [0.0; MODIFIERS];
        sets.add_to(kit, &mut modifiers);
        assert_eq!(modifiers, [0.0; MODIFIERS]);
    }
    let mut mixed = worn(&ZUBR);
    mixed[4] = dict("edge_boots_6");
    assert!(sets.whole(mixed).is_none());
    assert!(sets.whole([]).is_none());
}

/// The mask is no piece, and what a kit wears where the set has no piece (a backpack, weapons,
/// pockets) changes nothing.
#[test]
fn the_mask_and_the_slots_the_set_has_no_piece_for_are_free() {
    let sets = SetBonuses::shared();
    assert!(sets.piece(dict("ren_mask_5")).is_none());
    let (set, piece) = sets.piece(dict("ren_boots_6")).unwrap();
    assert_eq!((set.key(), piece.slot), ("zubr_um4", 6));
    assert!(set.pieces().iter().all(|piece| piece.slot != 1 && armour_sets::SLOTS.contains(&piece.slot)));
    let mut kit = worn(&ZUBR);
    assert!(sets.whole(kit.iter().copied()).is_some());
    kit.extend(worn(&["ren_mask_5", "ren_back_5", "tt_33", "ammo_7.62x25", "medkit"]));
    assert_eq!(sets.whole(kit).map(BonusSet::key), Some("zubr_um4"));
    // The mask alone in place of a piece does not make it whole.
    let mut masked = worn(&ZUBR[1..]);
    masked.push(dict("ren_mask_5"));
    assert!(sets.whole(masked).is_none());
}

/// A premium copy of a piece counts as the piece: the Survivor's vest and pants with their
/// premium copies (`scav_torso_4_premium`, `scav_legs_4_premium`: items.tsv's `like`).
#[test]
fn a_copy_of_a_piece_counts_as_the_piece() {
    let survivor = "key\tvalue\n\
        survivor/name\tst_ren_torso_6_name\n\
        survivor/pieces[0]\tscav_torso_4\n\
        survivor/pieces[1]\tscav_legs_4\n\
        survivor/bonus[0]\t1072\n";
    let sets = resolved(survivor).unwrap();
    let dictionary = Dictionary::shared();
    assert_eq!(dictionary.item_named("scav_torso_4_premium").unwrap().like, Some(dict("scav_torso_4")));
    for kit in [
        ["scav_torso_4", "scav_legs_4"],
        ["scav_torso_4_premium", "scav_legs_4"],
        ["scav_torso_4_premium", "scav_legs_4_premium"],
    ] {
        assert_eq!(sets.whole(worn(&kit)).map(BonusSet::key), Some("survivor"), "{kit:?}");
    }
    let (set, piece) = sets.piece(dict("scav_torso_4_premium")).unwrap();
    assert_eq!((set.key(), piece), ("survivor", Piece { dict_id: dict("scav_torso_4"), slot: 2 }));
    // The copy and its plain piece are one piece: the two together are not the pants too.
    assert!(sets.whole(worn(&["scav_torso_4", "scav_torso_4_premium"])).is_none());
}

/// An exoskeleton's set is four pieces: its suit is one, worn in the vest's slot, and leaves the
/// backpack's and the pants' slots empty. The four worn are the whole set (the ids are the live
/// data's Duty pieces: the test data has no exoskeleton; `on_the_live_data` holds the table to it).
#[test]
fn a_suit_that_fills_several_slots_is_one_piece() {
    let (helmet, gloves, boots, suit) = (1800, 1803, 1804, 1805);
    let pieces = [(helmet, 0), (suit, 2), (gloves, 5), (boots, 6)];
    let sets = SetBonuses {
        sets: vec![BonusSet {
            key: "duty".into(),
            name_key: "st_srp_set_duty".into(),
            pieces: pieces.iter().map(|&(dict_id, slot)| Piece { dict_id, slot }).collect(),
            bonus: vec![1211],
            modifiers: vec![(skills::modifier_index("breath_vibration").unwrap(), -0.1)],
        }],
        members: pieces.iter().enumerate().map(|(piece, &(dict_id, _))| (dict_id, (0, piece))).collect(),
    };
    // Slots 3 and 4 hold nothing: the suit covers them.
    let set = sets.whole([helmet, suit, gloves, boots]).expect("the whole set");
    assert_eq!(set.pieces().len(), 4);
    assert_eq!(added(set)[skills::modifier_index("breath_vibration").unwrap()], -0.1);
    assert!(sets.whole([helmet, suit, gloves]).is_none());
    assert!(sets.whole([suit]).is_none());
}

/// What cannot be a set is refused, naming the row.
#[test]
fn a_table_that_is_no_set_is_refused() {
    let edited = |from: &str, to: &str| {
        assert!(TEST_SETS.contains(from), "{from}");
        resolved(&TEST_SETS.replace(from, to)).unwrap_err().join("; ")
    };
    assert!(resolved(TEST_SETS).is_ok());
    for (from, to, why) in [
        ("ren_boots_6", "ren_boots_66", "no item `ren_boots_66`"),
        // Of another level, and not the boots "Equip whole set" puts on.
        ("ren_boots_6", "ren_boots_5", "of item levels"),
        ("ren_boots_6", "ren_boots_5", "\"Equip whole set\" puts on"),
        ("ren_boots_6", "ren_helmet_6", "is a piece twice"),
        ("ren_boots_6", "edge_helmet_6", "its second piece of slot 0"),
        ("ren_boots_6", "ren_mask_5", "worn in no slot of a set"),
        ("ren_boots_6", "scav_torso_4_premium", "is a copy or a form"),
        ("\t1113", "\t999999", "no modification 999999"),
        ("\t1113", "\t1124", "modification 1124 twice"),
        // A pocket, an ammo bag, armour and an item's weight: no bonus.
        ("\t1113", "\t1030", "modification 1030 changes `parameters/pocket_slots_modifier`"),
        ("\t1113", "\t1050", "modification 1050 changes `parameters/ammo_bags_modifier`"),
        ("\t1113", "\t1001", "modification 1001 changes"),
        ("\t1113", "\t1062", "modification 1062 changes `parameters/weight` (type 2)"),
        ("st_ren_torso_6_name", "st_no_such_text", "no text `st_no_such_text`"),
    ] {
        let wrong = edited(from, to);
        assert!(wrong.contains(why), "{from} -> {to}: {wrong}");
    }
    // A set short of a piece "Equip whole set" puts on.
    let short = TEST_SETS.replace("zubr_um4/pieces[4]\tren_boots_6\n", "");
    assert!(resolved(&short).unwrap_err().join("; ").contains("\"Equip whole set\" puts on"));
    // A piece of two sets.
    let second = TEST_SETS.replace("zubr_um4/", "again/");
    let twice = format!("{TEST_SETS}{}", second.strip_prefix("key\tvalue\n").unwrap());
    assert!(resolved(&twice).unwrap_err().join("; ").contains("`again`: `ren_helmet_6` is a piece twice"));
}

/// The table's own keys: a set is its name, its pieces and its bonus, each of its kind.
#[test]
fn a_table_of_other_keys_is_refused_naming_them() {
    let parse = |table: &str| SetsTable::parse(&key_value_config(table)).map(|table| table.sets.len());
    assert_eq!(parse(TEST_SETS), Ok(1));
    let without = |row: &str| -> String {
        TEST_SETS.lines().filter(|line| !line.starts_with(row)).map(|line| format!("{line}\n")).collect()
    };
    assert_eq!(parse(&without("zubr_um4/name")), Err(format!("{PATH}: no `zubr_um4/name`")));
    assert_eq!(parse(&without("zubr_um4/pieces")), Err(format!("{PATH}: no `zubr_um4/pieces`")));
    assert_eq!(parse(&without("zubr_um4/bonus")), Err(format!("{PATH}: no `zubr_um4/bonus`")));
    assert_eq!(
        parse(&format!("{TEST_SETS}zubr_um4/tier\t4\n")),
        Err(format!("{PATH}: `zubr_um4/tier` is no key of a set"))
    );
    assert!(parse(&TEST_SETS.replace("\t1113", "\tmovement")).unwrap_err().contains("`zubr_um4/bonus[1]`"));
    assert!(parse(&TEST_SETS.replace("\tren_legs_6", "\t318")).unwrap_err().contains("`zubr_um4/pieces[2]`"));
}

/// The repository's table (`scripts/content-edit/sets.tsv`) reads as a table of sets; the data
/// it is held to is the live one (`on_the_live_data_the_table_is_its_sets`).
#[test]
fn the_repositorys_table_reads() {
    let table = include_str!("../../../../../scripts/content-edit/sets.tsv");
    let table = SetsTable::parse(&key_value_config(table)).unwrap();
    assert!(!table.sets.is_empty());
}

/// On the game data in use (`SRP_GAME_DATA`, a build of this tree's content): the table is held
/// to it, and an exoskeleton's set is whole with its four pieces, whose suit covers the
/// backpack's and the pants' slots.
#[test]
#[ignore = "needs SRP_GAME_DATA: the server game data of this tree's content"]
fn on_the_live_data_the_table_is_its_sets() {
    let data = game_data::from_env().unwrap();
    let sets = SetBonuses::of_files(&data).unwrap();
    let dictionary = Dictionary::parse(data.file(dictionary::PATH).unwrap()).unwrap();
    let params = item_params::derive(&data, &dictionary).unwrap();
    for set in sets.sets() {
        let names: Vec<&str> =
            set.pieces().iter().map(|piece| dictionary.item(piece.dict_id).unwrap().name.as_str()).collect();
        println!("{}: {names:?} bonus {:?} adds {:?}", set.key(), set.bonus(), set.modifiers);
        assert_eq!(sets.whole(set.pieces().iter().map(|piece| piece.dict_id)).map(BonusSet::key), Some(set.key()));
        // What a piece covers is no slot of another piece: the whole set can be worn.
        for piece in set.pieces() {
            let covered = params.iter().find(|row| row.dict_id == piece.dict_id).unwrap().covered_slots;
            assert!(set.pieces().iter().all(|other| !covered.contains(&other.slot)), "{}: {names:?}", set.key());
        }
    }
    for suit in ["duty_exo_suit", "freedom_exo_suit"] {
        let suit = dictionary.item_named(suit).unwrap().dict_id;
        let (set, piece) = sets.piece(suit).unwrap();
        let covered = params.iter().find(|row| row.dict_id == suit).unwrap().covered_slots;
        assert_eq!((piece.slot, set.pieces().len()), (2, 4), "{}", set.key());
        assert!(covered.contains(&3) && covered.contains(&4), "{}: covers {covered:?}", set.key());
    }
}
