use super::*;
use crate::v026g::game_data::{TEST_SETS, key_value_config};
use crate::v026g::localization;

fn dict(name: &str) -> u16 {
    Dictionary::shared()
        .item_named(name)
        .unwrap_or_else(|| panic!("no {name}"))
        .dict_id
}

/// The Zubr UM-4's five pieces, a set of the test data ([`TEST_SETS`]).
const ZUBR: [&str; 5] = [
    "ren_helmet_6",
    "ren_torso_6",
    "ren_legs_6",
    "ren_gloves_6",
    "ren_boots_6",
];

/// The repository's table.
const SETS_TSV: &str = include_str!("../../../../../scripts/content-edit/sets.tsv");

fn worn(names: &[&str]) -> Vec<u16> {
    names.iter().map(|name| dict(name)).collect()
}

/// A key/value table of sets held to the test data.
fn resolved(table: &str) -> Result<ArmourSets, Vec<String>> {
    let table = SetsTable::parse(&key_value_config(table)).unwrap();
    ArmourSets::resolve(
        &table,
        Dictionary::shared(),
        item_params::all(),
        Modifications::shared(),
        localization::shared(Language::English),
    )
}

/// What `set`'s bonus adds to a kit of no skills.
fn added(set: &ArmourSet) -> [f32; MODIFIERS] {
    let mut modifiers = [0.0; MODIFIERS];
    set.bonus().unwrap().add_to(&mut modifiers);
    modifiers
}

/// The whole set: its bonus, each modification's value on its player modifier, added to what the
/// kit has. One piece off, or another set's piece in its place: nothing.
#[test]
fn the_whole_set_gives_its_bonus_and_one_piece_off_gives_none() {
    let sets = ArmourSets::shared();
    let set = sets.whole(worn(&ZUBR)).expect("the whole set");
    assert_eq!((set.key(), set.level()), ("zubr_um4", 15));
    let bonus = set.bonus().unwrap();
    assert_eq!(bonus.modifications(), [1124, 1113]);
    let indices: Vec<Target> = bonus.lines().iter().map(|line| line.target).collect();
    assert_eq!(indices, [Target::Player(5), Target::Player(4)]);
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
    sets.add_bonus(worn(&ZUBR), &mut modifiers);
    assert_eq!(modifiers[carry], 5.0 + value(1124));

    for off in 0..ZUBR.len() {
        let mut kit = worn(&ZUBR);
        kit.remove(off);
        assert!(
            sets.whole(kit.iter().copied()).is_none(),
            "without {}",
            ZUBR[off]
        );
        let mut modifiers = [0.0; MODIFIERS];
        sets.add_bonus(kit, &mut modifiers);
        assert_eq!(modifiers, [0.0; MODIFIERS]);
    }
    let mut mixed = worn(&ZUBR);
    mixed[4] = dict("edge_boots_6");
    assert!(sets.whole(mixed).is_none());
    assert!(sets.whole([]).is_none());
    // A whole set with no bonus adds nothing.
    let keeper = worn(&[
        "edge_helmet_5",
        "edge_torso_5",
        "edge_back_5",
        "edge_legs_5",
        "edge_gloves_5",
        "edge_boots_5",
    ]);
    let set = sets.whole(keeper.iter().copied()).expect("the Keeper's");
    assert_eq!((set.key(), set.bonus()), ("keeper", None));
    let mut modifiers = [0.0; MODIFIERS];
    sets.add_bonus(keeper, &mut modifiers);
    assert_eq!(modifiers, [0.0; MODIFIERS]);
}

/// A mask no set lists is no piece, and what a kit wears where the set has no piece (a mask, a
/// backpack, weapons, pockets) changes nothing.
#[test]
fn the_slots_the_set_has_no_piece_for_are_free() {
    let sets = ArmourSets::shared();
    assert!(sets.piece(dict("ren_mask_5")).is_none());
    let (set, piece) = sets.piece(dict("ren_boots_6")).unwrap();
    assert_eq!((set.key(), piece.slot), ("zubr_um4", 6));
    assert!(
        sets.sets()
            .iter()
            .all(|set| set.pieces().iter().all(|piece| SLOTS.contains(&piece.slot)))
    );
    let mut kit = worn(&ZUBR);
    kit.extend(worn(&[
        "ren_mask_5",
        "scav_back_1",
        "tt_33",
        "ammo_7.62x25",
        "medkit",
    ]));
    assert_eq!(sets.whole(kit).map(ArmourSet::key), Some("zubr_um4"));
    // The mask alone in place of a piece does not make it whole.
    let mut masked = worn(&ZUBR[1..]);
    masked.push(dict("ren_mask_5"));
    assert!(sets.whole(masked).is_none());
}

#[test]
fn the_helmet_selects_one_bonus_on_a_shared_suit() {
    // The test dictionary has neither exoskeleton. Give two level 15 helmets and
    // a vest their closed mask and full-body coverage to exercise the resolver.
    let mut params = item_params::all().to_vec();
    let body = dict("ren_torso_6");
    let original = dict("ren_helmet_6");
    let wrap = dict("edge_helmet_5");
    let level = params.iter().find(|row| row.dict_id == body).unwrap().item_level;
    for row in &mut params {
        if row.dict_id == body {
            row.covered_slots = &[3, 4, 5, 6];
        } else if [original, wrap].contains(&row.dict_id) {
            row.covered_slots = &[1];
            row.item_level = level;
        }
    }
    let table = SetsTable::parse(&key_value_config(concat!(
        "key\tvalue\n",
        "original/name\tst_ren_torso_6_name\noriginal/pieces[0]\tren_helmet_6\n",
        "original/pieces[1]\tren_torso_6\noriginal/bonus[0]\t1124\n",
        "wrap/name\tst_ren_torso_6_name\nwrap/pieces[0]\tren_torso_6\n",
        "wrap/pieces[1]\tedge_helmet_5\nwrap/bonus[0]\t1113\n",
    ))).unwrap();
    let resolve = |params: &[ItemParams]| ArmourSets::resolve(
        &table, Dictionary::shared(), params, Modifications::shared(),
        localization::shared(Language::English),
    );
    let sets = resolve(&params).unwrap();
    let keys: Vec<_> = sets.memberships(body).map(|(set, _)| set.key()).collect();
    assert_eq!(keys, ["original", "wrap"]);
    for (helmet, reward) in [(original, 1124), (wrap, 1113)] {
        for kit in [[body, helmet], [helmet, body]] {
            let whole = sets.whole(kit).unwrap();
            assert_eq!(whole.bonus().unwrap().modifications(), [reward]);
        }
        assert!(sets.whole([helmet]).is_none());
    }
    assert!(sets.whole([body, body]).is_none());
    assert!(sets.whole([body, dict("ren_helmet_5")]).is_none());
    params.iter_mut().find(|row| row.dict_id == wrap).unwrap().covered_slots = &[];
    assert!(resolve(&params).is_err(), "an open helmet cannot claim the full suit");
}

/// A mask a set lists is a piece in the mask's slot, as the Heavy armour's armored mask (the owner,
/// 2026-12-07): the set is whole only with it. Here the OZK-18KB with its level's gas mask
/// (`ren_mask_5`), whose helmet leaves the mask's slot free.
#[test]
fn a_mask_the_set_lists_is_a_piece() {
    let table = TEST_SETS.replace(
        "ozk_18kb/pieces[5]\tren_boots_5\n",
        "ozk_18kb/pieces[5]\tren_boots_5\nozk_18kb/pieces[6]\tren_mask_5\n",
    );
    let sets = resolved(&table).unwrap();
    let (set, piece) = sets.piece(dict("ren_mask_5")).unwrap();
    assert_eq!((set.key(), piece.slot), ("ozk_18kb", 1));
    let suit = [
        "ren_helmet_5",
        "ren_torso_5",
        "ren_back_5",
        "ren_legs_5",
        "ren_gloves_5",
        "ren_boots_5",
    ];
    assert!(sets.whole(worn(&suit)).is_none());
    let mut with_mask = worn(&suit);
    with_mask.push(dict("ren_mask_5"));
    assert_eq!(sets.whole(with_mask).map(ArmourSet::key), Some("ozk_18kb"));
}

/// An exoskeleton's set is four pieces: its suit is one, worn in the vest's slot, and leaves the
/// backpack's and the pants' slots empty. The four worn are the whole set (the ids are the live
/// data's Duty pieces: the test data has no exoskeleton; `on_the_live_data` holds the table to it).
#[test]
fn a_suit_that_fills_several_slots_is_one_piece() {
    let (helmet, gloves, boots, suit) = (1800, 1803, 1804, 1805);
    let pieces = [(helmet, 0), (suit, 2), (gloves, 5), (boots, 6)];
    let breath = skills::modifier_index("breath_vibration").unwrap();
    let sets = ArmourSets {
        sets: vec![ArmourSet {
            key: "duty".into(),
            name_key: "st_srp_set_duty".into(),
            level: 15,
            pieces: pieces
                .iter()
                .map(|&(dict_id, slot)| Piece { dict_id, slot })
                .collect(),
            bonus: Some(Bonus {
                lines: vec![BonusLine {
                    modification: 1211,
                    target: Target::Player(breath),
                    value: -0.1,
                }],
                srp: SetLines::Empty,
            }),
            skill_points: None,
        }],
        members: pieces
            .iter()
            .enumerate()
            .map(|(piece, &(dict_id, _))| {
                let covers = if dict_id == suit { vec![3, 4] } else { Vec::new() };
                (dict_id, Member { set: 0, piece, alternatives: Vec::new(), covers })
            })
            .collect(),
    };
    // Slots 3 and 4 hold nothing: the suit covers them.
    let set = sets
        .whole([helmet, suit, gloves, boots])
        .expect("the whole set");
    assert_eq!(set.pieces().len(), 4);
    assert_eq!(added(set)[breath], -0.1);
    assert!(sets.whole([helmet, suit, gloves]).is_none());
    assert!(sets.whole([suit]).is_none());
}

/// A piece's slot covered by a worn piece of its set counts as the piece worn: the Keeper's closed
/// helmet, a form of its helmet, covers the mask's, so the Keeper is whole with the closed helmet
/// and no mask, as with the open one and the mask (the owner, 2026-12-07). The ids are the live
/// data's (the test data has no closed helmet).
#[test]
fn a_slot_a_worn_piece_covers_counts_as_its_piece_worn() {
    let (open, closed, mask, vest, boots) = (202, 1820, 1210, 205, 210);
    let pieces = [(open, 0), (mask, 1), (vest, 2), (boots, 6)];
    let set = |dict_id: u16| pieces.iter().position(|&(id, _)| id == dict_id).unwrap();
    let sets = ArmourSets {
        sets: vec![ArmourSet {
            key: "keeper".into(),
            name_key: "st_srp_set_keeper".into(),
            level: 14,
            pieces: pieces
                .iter()
                .map(|&(dict_id, slot)| Piece { dict_id, slot })
                .collect(),
            bonus: None,
            skill_points: None,
        }],
        members: [(open, set(open), vec![]), (closed, set(open), vec![1]), (mask, set(mask), vec![]), (vest, set(vest), vec![]), (boots, set(boots), vec![])]
            .into_iter()
            .map(|(dict_id, piece, covers)| (dict_id, Member { set: 0, piece, alternatives: Vec::new(), covers }))
            .collect(),
    };
    let keeper = Some("keeper");
    assert_eq!(sets.whole([open, mask, vest, boots]).map(ArmourSet::key), keeper);
    assert_eq!(sets.whole([closed, vest, boots]).map(ArmourSet::key), keeper);
    // The open helmet covers nothing: the mask is missing.
    assert!(sets.whole([open, vest, boots]).is_none());
    // The covered slot alone is no set: the other pieces are still needed.
    assert!(sets.whole([closed, vest]).is_none());
    assert!(sets.whole([closed]).is_none());
    // A covering item of no set covers nothing of this one.
    assert!(sets.whole([open, vest, boots, 1800]).is_none());
}

/// What cannot be a set is refused, naming the row.
#[test]
fn a_table_that_is_no_set_is_refused() {
    let edited = |from: &str, to: &str| {
        assert!(TEST_SETS.contains(from), "{from}");
        resolved(&TEST_SETS.replacen(from, to, 1))
            .unwrap_err()
            .join("; ")
    };
    assert!(resolved(TEST_SETS).is_ok());
    for (from, to, why) in [
        ("ren_boots_6", "ren_boots_66", "no item `ren_boots_66`"),
        ("ren_boots_6", "ren_boots_5", "of item levels"),
        (
            "ren_boots_6",
            "ren_helmet_6",
            "`ren_helmet_6` dresses slot 0, as `ren_helmet_6` does",
        ),
        (
            "ren_boots_6",
            "edge_helmet_6",
            "`edge_helmet_6` dresses slot 0, as `ren_helmet_6` does",
        ),
        ("ren_boots_6", "tt_33", "worn in no slot of a set"),
        // The Zubr's closed helmet dresses the mask's slot: no mask goes with it.
        (
            "ren_boots_6",
            "ren_mask_5",
            "`ren_mask_5` dresses slot 1, as `ren_helmet_6` does",
        ),
        ("ren_boots_6", "scav_torso_4_premium", "no item `scav_torso_4_premium`"),
        ("\t1113", "\t999999", "no modification 999999"),
        ("\t1113", "\t1124", "modification 1124 twice"),
        // A pocket, an ammo bag, armour and an item's weight: no bonus.
        (
            "\t1113",
            "\t1030",
            "modification 1030 changes `parameters/pocket_slots_modifier`",
        ),
        (
            "\t1113",
            "\t1050",
            "modification 1050 changes `parameters/ammo_bags_modifier`",
        ),
        ("\t1113", "\t1001", "modification 1001 changes"),
        (
            "\t1113",
            "\t1062",
            "modification 1062 changes `parameters/weight` (type 2)",
        ),
        (
            "st_ren_torso_6_name",
            "st_no_such_text",
            "no text `st_no_such_text`",
        ),
    ] {
        let wrong = edited(from, to);
        assert!(wrong.contains(why), "{from} -> {to}: {wrong}");
    }
    // A piece of two sets.
    let second = TEST_SETS.replace("zubr_um4/", "again/");
    let twice = format!(
        "{TEST_SETS}{}",
        second.strip_prefix("key\tvalue\n").unwrap()
    );
    assert!(
        resolved(&twice)
            .unwrap_err()
            .join("; ")
            .contains("`again`: `ren_helmet_6` is a piece of `zubr_um4` too")
    );
    // A set of one slot.
    let alone = "key\tvalue\nalone/name\tst_ren_torso_6_name\nalone/pieces[0]\tren_torso_6\n";
    assert_eq!(
        resolved(alone).unwrap_err(),
        ["`alone` dresses the slots [2]: a set dresses two or more"]
    );
}

/// The table's own keys: a set is its name, its pieces and maybe a bonus, each of its kind.
#[test]
fn a_table_of_other_keys_is_refused_naming_them() {
    let parse = |table: &str| SetsTable::parse(&key_value_config(table)).map(|table| table.sets);
    assert_eq!(parse(TEST_SETS).map(|sets| sets.len()), Ok(11));
    let without = |row: &str| -> String {
        TEST_SETS
            .lines()
            .filter(|line| !line.starts_with(row))
            .map(|line| format!("{line}\n"))
            .collect()
    };
    assert_eq!(
        parse(&without("zubr_um4/name")),
        Err(format!("{PATH}: no `zubr_um4/name`"))
    );
    assert_eq!(
        parse(&without("zubr_um4/pieces")),
        Err(format!("{PATH}: no `zubr_um4/pieces`"))
    );
    // The bonus is the set's own pick.
    let sets = parse(&without("zubr_um4/bonus")).unwrap();
    assert_eq!(sets[0].bonus, None);
    assert_eq!(parse(TEST_SETS).unwrap()[0].bonus, Some(vec![1124, 1113]));
    assert_eq!(
        parse(&format!("{TEST_SETS}zubr_um4/tier\t4\n")),
        Err(format!("{PATH}: `zubr_um4/tier` is no key of a set"))
    );
    assert!(
        parse(&TEST_SETS.replace("\t1113", "\tmovement"))
            .unwrap_err()
            .contains("`zubr_um4/bonus[1]`")
    );
    assert!(
        parse(&TEST_SETS.replace("\tren_legs_6", "\t318"))
            .unwrap_err()
            .contains("`zubr_um4/pieces[2]`")
    );
}

/// "Equip whole set" (the lobby's `ArmourSets.tsv`): a row a piece, its copies and its other forms,
/// with the set's key and the slot each goes to; the back pieces of the Keeper's and the
/// OZK-18KB's go on with them, the Zubr has none; a mask no set lists is in none.
#[test]
fn equip_whole_set_puts_on_the_tables_pieces() {
    let [(name, text), ..] = lobby_armour_sets(game_data::shared()).unwrap();
    assert_eq!(name, "ArmourSets.tsv");
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("dict_id\tset\tslot\tcovers"));
    let mut covers: BTreeMap<u16, String> = BTreeMap::new();
    let rows: BTreeMap<u16, (String, u8)> = lines
        .map(|row| {
            let cells: Vec<&str> = row.split('\t').collect();
            let dict_id = cells[0].parse().unwrap();
            covers.insert(dict_id, cells[3].to_owned());
            (dict_id, (cells[1].to_owned(), cells[2].parse().unwrap()))
        })
        .collect();
    // The Zubr's helmet covers the mask's slot, its vest nothing.
    assert_eq!(covers[&dict("ren_helmet_6")], "1");
    assert_eq!(covers[&dict("ren_torso_6")], "");
    let slots_of = |set: &str| -> Vec<u8> {
        let mut slots: Vec<u8> = rows
            .values()
            .filter(|(of, _)| of == set)
            .map(|&(_, slot)| slot)
            .collect();
        slots.sort_unstable();
        slots.dedup();
        slots
    };
    assert_eq!(slots_of("keeper"), [0, 2, 3, 4, 5, 6]);
    assert_eq!(slots_of("ozk_18kb"), [0, 2, 3, 4, 5, 6]);
    assert_eq!(slots_of("zubr_um4"), [0, 2, 4, 5, 6]);
    for (back, set) in [("edge_back_5", "keeper"), ("ren_back_5", "ozk_18kb")] {
        assert_eq!(rows[&dict(back)], (set.to_owned(), 3), "{back}");
    }
    assert!(!rows.contains_key(&dict("ren_mask_5")));
    // Every copy or form of a piece has its piece's row; nothing else is in it.
    let dictionary = Dictionary::shared();
    let sets = ArmourSets::shared();
    for item in &dictionary.items {
        let of = plain(dictionary, item);
        let row = sets
            .piece(of.dict_id)
            .map(|(set, piece)| (set.key().to_owned(), piece.slot));
        assert_eq!(rows.get(&item.dict_id).cloned(), row, "{}", item.name);
    }
}

/// The lobby's other tables of the test data: every set with its pieces, a bonus's lines
/// with what the cards print and what each adds, none for the sets of no bonus.
#[test]
fn the_lobbys_tables_are_the_sets() {
    let [_, (sets_name, sets), (lines_name, lines)] =
        lobby_armour_sets(game_data::shared()).unwrap();
    assert_eq!((sets_name, lines_name), ("Sets.tsv", "SetBonusLines.tsv"));
    let ids = |names: &[&str]| -> String {
        let ids: Vec<String> = worn(names).iter().map(u16::to_string).collect();
        ids.join(" ")
    };
    let keeper = ids(&[
        "edge_helmet_5",
        "edge_torso_5",
        "edge_back_5",
        "edge_legs_5",
        "edge_gloves_5",
        "edge_boots_5",
    ]);
    let ozk = ids(&[
        "ren_helmet_5",
        "ren_torso_5",
        "ren_back_5",
        "ren_legs_5",
        "ren_gloves_5",
        "ren_boots_5",
    ]);
    assert_eq!(
        sets,
        format!(
            "set\tpieces\ttree\tpoints\nzubr_um4\t{}\t0\t0\nkeeper\t{keeper}\t0\t0\nozk_18kb\t{ozk}\t0\t0\n\
             survivor\t{}\t1\t5\nthug\t{}\t0\t0\nscout\t{}\t0\t0\nexplorer\t{}\t0\t0\n\
             chemical\t{}\t0\t0\nmarodeur\t{}\t0\t0\nshturm\t{}\t0\t0\nstalker\t{}\t0\t0\n",
            ids(&ZUBR),
            ids(&["scav_torso_4", "scav_legs_4"]),
            ids(&["bm_torso_2", "bm_legs_2"]),
            ids(&["ren_torso_3", "ren_legs_3"]),
            ids(&["edge_torso_3", "edge_legs_3"]),
            ids(&["scav_torso_2", "scav_legs_2"]),
            ids(&["bm_torso_5", "bm_legs_5"]),
            ids(&["ren_torso_2", "ren_legs_2"]),
            ids(&["edge_torso_2", "edge_legs_2"])
        )
    );
    let line = |set: &str, id: u32, index: usize| {
        let modification = Modifications::shared().modification(id).unwrap();
        let shown = modification.shown;
        format!(
            "rows\t{set}\t{id}\t{}\t{}\t{}\t\t{index}\t{}\n",
            shown.icon, shown.property, shown.value, modification.modifiers[0].value
        )
    };
    // The movie build requires the exact column order. Its empty harness
    // tables have to follow the same schema as the generated game rows.
    let movie: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../flash/lobby_menu/movie.json")).unwrap();
    let fields = movie["derived"]["survarium/data/SetBonusLines"]["rows"]
        .as_array().unwrap().iter().map(|field| field.as_str().unwrap()).collect::<Vec<_>>();
    let header = format!("list\t{}", fields.join("\t"));
    for fixture in [
        include_str!("../../../../../scripts/range-sandbox/derived/SetBonusLines.tsv"),
        include_str!("../../../../../scripts/weapon-kit/derived/SetBonusLines.tsv"),
    ] {
        assert_eq!(fixture.lines().find(|line| !line.starts_with('#')), Some(header.as_str()));
    }
    assert_eq!(
        lines,
        format!(
            "{header}\n{}{}{}",
            line("zubr_um4", 1124, 5),
            line("zubr_um4", 1113, 4),
            line("ozk_18kb", 1170, slot_modifier::POCKET_SLOT_SIZE)
        )
    );
}

/// The repository's table (`scripts/content-edit/sets.tsv`) reads as a table of sets, each named
/// in all 12 dictionaries of `client-patches/localization`. Only the shared body repeats. The data
/// it is held to is the live one
/// (`on_the_live_data_the_repositorys_table_is_its_sets`).
#[test]
fn the_repositorys_table_reads() {
    let table = SetsTable::parse(&key_value_config(SETS_TSV)).unwrap();
    let mut owners = BTreeMap::<_, Vec<_>>::new();
    for set in &table.sets {
        for name in &set.pieces {
            owners.entry(name.as_str()).or_default().push(set.key.as_str());
        }
    }
    owners.retain(|_, sets| sets.len() > 1);
    assert_eq!(owners, BTreeMap::from([("m02l_body", vec!["monolith02l", "monolith04l"])]));
    assert!(table.sets.iter().all(|set| set.pieces.len() > 1));
    for set in &table.sets {
        assert!(
            set.bonus.as_ref().is_some_and(|lines| !lines.is_empty()) || set.skill_points.is_some(),
            "no full-set reward for {}",
            set.key
        );
    }
    let dictionaries = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../client-patches/localization"
    );
    for language in [
        "english",
        "ukrainian",
        "russian",
        "german",
        "polish",
        "serbian",
        "czech",
        "hungarian",
        "finnish",
        "belarusian",
        "croatian",
        "portuguese",
    ] {
        let path = format!("{dictionaries}/{language}.tsv");
        let texts = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{path}: {why}"));
        for set in &table.sets {
            let row = texts
                .lines()
                .find_map(|line| line.strip_prefix(&format!("{}\t", set.name)));
            assert!(
                row.is_some_and(|text| !text.trim().is_empty()),
                "{language}: {}",
                set.name
            );
        }
    }
}

/// On the game data in use (`SRP_GAME_DATA`: the server game data of a release or of this tree's
/// content): the repository's table is held to its items and modifications (the names to
/// `client-patches`' English, which a content build lays over the game's), and printed, a line a
/// set; an exoskeleton's set is whole with its four pieces, whose suit covers the backpack's and
/// the pants' slots; the Heavy armour's with its mask.
#[test]
#[ignore = "needs SRP_GAME_DATA: the server game data of a release or of this tree's content"]
fn on_the_live_data_the_repositorys_table_is_its_sets() {
    let data = game_data::from_env().unwrap();
    let dictionary = Dictionary::parse(data.file(dictionary::PATH).unwrap()).unwrap();
    let params = item_params::derive(&data, &dictionary).unwrap();
    let modifications = Modifications::parse(
        data.file(modifications::MODIFICATIONS_PATH).unwrap(),
        data.file(modifications::CRAFT_PATH).unwrap(),
        data.file(modifications::REROLL_PATH).unwrap(),
    )
    .unwrap();
    let texts = include_str!("../../../../../client-patches/localization/english.tsv");
    let names: String = texts
        .lines()
        .filter(|line| line.starts_with("st_srp_set_"))
        .map(|line| format!("strings/{line}\n"))
        .collect();
    let english = Localization::parse(&key_value_config(&format!("key\tvalue\n{names}"))).unwrap();
    let table = SetsTable::parse(&key_value_config(SETS_TSV)).unwrap();
    let sets = ArmourSets::resolve(&table, &dictionary, &params, &modifications, &english)
        .unwrap_or_else(|wrong| panic!("{}", refused(wrong)));
    let game = localization::of(&data, Language::English)
        .unwrap()
        .unwrap_or_default();
    for set in sets.sets() {
        let pieces: Vec<String> = set
            .pieces()
            .iter()
            .map(|piece| {
                let row = &params[params
                    .binary_search_by_key(&piece.dict_id, |row| row.dict_id)
                    .unwrap()];
                let shown = row.name_key.and_then(|key| game.get(key)).unwrap_or("?");
                format!(
                    "{} ({})",
                    shown.trim(),
                    dictionary.item(piece.dict_id).unwrap().name
                )
            })
            .collect();
        let bonus = set.bonus().map(Bonus::modifications);
        println!(
            "{}\t{}\t{}\t{}\t{bonus:?}",
            english.get(set.name_key()).unwrap(),
            set.key(),
            set.level(),
            pieces.join(", ")
        );
        let whole = sets.whole(set.pieces().iter().map(|piece| piece.dict_id));
        assert_eq!(whole.map(ArmourSet::key), Some(set.key()));
    }
    for suit in ["duty_exo_suit", "freedom_exo_suit"] {
        let suit = dictionary.item_named(suit).unwrap().dict_id;
        let (set, piece) = sets.piece(suit).unwrap();
        let covered = params
            .iter()
            .find(|row| row.dict_id == suit)
            .unwrap()
            .covered_slots;
        assert_eq!((piece.slot, set.pieces().len()), (2, 4), "{}", set.key());
        assert!(
            covered.contains(&3) && covered.contains(&4),
            "{}: covers {covered:?}",
            set.key()
        );
    }
    let mut block = [0.0; MODIFIERS];
    for (items, packed) in [
        (vec![1937, 1936], 2817.0), (vec![1936, 1938], 3298.0), (vec![1938], 0.0),
        (vec![1936, 1930], 0.0), (vec![1938, 1936], 3298.0), (vec![1936, 1937], 2817.0),
    ] {
        sets.add_bonus(items, &mut block);
        assert_eq!(block[SET_MODIFIER], packed);
    }
    // The Heavy armour is whole with its armored mask, in the mask's slot.
    let id = |name: &str| dictionary.item_named(name).unwrap().dict_id;
    let (set, piece) = sets.piece(id("eq046_bm_mask_10")).unwrap();
    assert_eq!((set.key(), piece.slot, set.pieces().len()), ("heavy_armour", 1, 7));
    // The Keeper: whole with its mask under the open helmet, and with the closed helmet, a form
    // of it that covers the mask's slot, without one.
    let keeper = sets.sets().iter().find(|set| set.key() == "keeper").unwrap();
    let mask = id("edge_mask_5");
    assert!(keeper.pieces().iter().any(|piece| piece.dict_id == mask));
    let others = || {
        keeper
            .pieces()
            .iter()
            .map(|piece| piece.dict_id)
            .filter(move |&dict_id| dict_id != mask && dict_id != id("edge_helmet_5"))
    };
    let closed = others().chain([id("edge_helmet_5_closed")]);
    assert_eq!(sets.whole(closed).map(ArmourSet::key), Some("keeper"));
    assert!(sets.whole(others().chain([id("edge_helmet_5")])).is_none());
}

/// The test data's modifications and srp's own of `rows` (`(id, key, value)`, plain adds as
/// `modifications.tsv` makes them): the stock data has none of srp's.
fn with_srp_rows(rows: &[(u32, &str, f32)]) -> Modifications {
    let mut modifications = Modifications::shared().clone();
    let like = modifications.modification(1124).unwrap().clone();
    for &(id, key, value) in rows {
        let mut row = like.clone();
        row.id = id;
        row.modifiers[0].path = format!("parameters/{key}");
        row.modifiers[0].value = value;
        modifications.modifications.push(row);
    }
    modifications.modifications.sort_by_key(|row| row.id);
    modifications
}

/// The repository's rows of srp's own a set's bonus names (`modifications.tsv`).
const SRP_ROWS: [(u32, &str, f32); 4] = [
    (1404, "srp_blast_damage_modifier", -0.15),
    (1412, "srp_quiet_steps_modifier", 0.1),
    (1330, "srp_melee_knockback_modifier", 15.0),
    (1384, "srp_crouch_speed_modifier", 0.12),
];

fn resolved_with(table: &str, modifications: &Modifications) -> Result<ArmourSets, Vec<String>> {
    ArmourSets::resolve(
        &SetsTable::parse(&key_value_config(table)).unwrap(),
        Dictionary::shared(),
        item_params::all(),
        modifications,
        localization::shared(Language::English),
    )
}

/// A whole set's lines of srp's own modifiers go into the kit's block packed in modifier 37,
/// beside its lines of the 68 (added as before), where patch 229 reads them; one piece off, or no
/// set, leaves 37 at 0 and the 68 as the skills have them.
#[test]
fn a_whole_set_carries_srp_modifiers_in_modifier_37() {
    let modifications = with_srp_rows(&SRP_ROWS);
    let table = TEST_SETS
        .replace("zubr_um4/bonus[1]\t1113", "zubr_um4/bonus[1]\t1404\nzubr_um4/bonus[2]\t1412");
    let sets = resolved_with(&table, &modifications).unwrap();
    let bonus = sets.whole(worn(&ZUBR)).and_then(ArmourSet::bonus).unwrap();
    assert_eq!(
        bonus.lines().iter().map(|line| line.target).collect::<Vec<_>>(),
        [
            Target::Player(5),
            Target::Srp(SrpModifier::BlastDamage),
            Target::Srp(SrpModifier::QuietSteps)
        ]
    );
    assert_eq!(bonus.modifications(), [1124, 1404, 1412]);
    let carry = skills::modifier_index("max_carried_weight").unwrap();
    let mut modifiers = [0.0; MODIFIERS];
    modifiers[carry] = 5.0;
    sets.add_bonus(worn(&ZUBR), &mut modifiers);
    let carried = SetLines::parse(modifiers[SET_MODIFIER]).unwrap();
    assert_eq!(carried, bonus.srp());
    assert_eq!(
        (carried.get(SrpModifier::BlastDamage), carried.get(SrpModifier::QuietSteps)),
        (-0.15, 0.1)
    );
    assert_eq!(modifiers[carry], 5.0 + modifications.modification(1124).unwrap().modifiers[0].value);
    let mut expected = [0.0; MODIFIERS];
    expected[carry] = modifiers[carry];
    expected[SET_MODIFIER] = modifiers[SET_MODIFIER];
    assert_eq!(modifiers, expected);
    // One piece off: no line of either kind; no set at all: the same.
    for kit in [worn(&ZUBR[1..]), worn(&ZUBR[..4]), Vec::new()] {
        let mut modifiers = [0.0; MODIFIERS];
        sets.add_bonus(kit, &mut modifiers);
        assert_eq!(modifiers, [0.0; MODIFIERS]);
    }
    // The lobby's line of an srp modifier names modifier 37, which no total shows.
    assert_eq!(Target::Srp(SrpModifier::QuietSteps).block_index(), 37);
}

/// srp's own modifiers in a bonus: two lines at most, each a whole number of half percents in
/// -64 % to +63.5 % (the melee knockback's 15 is not one); modifier 37 itself is no bonus.
#[test]
fn a_bonus_of_srp_modifiers_the_block_cannot_carry_is_refused() {
    let modifications = with_srp_rows(&SRP_ROWS);
    let edited = |to: &str| {
        resolved_with(&TEST_SETS.replacen("zubr_um4/bonus[1]\t1113", to, 1), &modifications)
            .unwrap_err()
            .join("; ")
    };
    assert!(edited("zubr_um4/bonus[1]\t1330").contains(
        "modification 1330 changes `parameters/srp_melee_knockback_modifier` (type 1)"
    ));
    assert!(
        edited("zubr_um4/bonus[0]\t1404\nzubr_um4/bonus[1]\t1412\nzubr_um4/bonus[2]\t1384")
            .contains("`zubr_um4`: 3 lines of srp's own modifiers: a kit's block carries 2 at most")
    );
    let carrier = with_srp_rows(&[(1999, "use_artefact_modifier", 1.0)]);
    let wrong = resolved_with(&TEST_SETS.replacen("\t1113", "\t1999", 1), &carrier).unwrap_err();
    assert!(wrong.join("; ").contains("modification 1999 changes `parameters/use_artefact_modifier`"));
}

/// No skill of the tree changes modifier 37: a whole set's srp lines are the only thing there.
#[test]
fn no_skill_writes_the_sets_modifier() {
    let tree = skills::SkillsTree::shared();
    for skill in &tree.skills {
        let block = tree.modifiers(&[(skill.id, 5)]);
        assert_eq!(block[SET_MODIFIER], 0.0, "skill {}", skill.id);
    }
}

/// A mode that deals a kit other items (Roulette, Pistols, Arms Race: `loadouts::match_kit_skills`
/// then `loadouts::kit_block` of the dealt items): a lobby kit in a set with srp lines dealt items
/// of no set has modifier 37 at 0, and a lobby kit of no set dealt the whole set has its lines. A
/// block made for other items never keeps them: [`ArmourSets::add_bonus`] writes 37 from the items
/// worn.
#[test]
fn a_dealt_kit_carries_the_srp_lines_of_the_set_it_is_dealt_only() {
    let modifications = with_srp_rows(&SRP_ROWS);
    let table = TEST_SETS.replace("zubr_um4/bonus[1]\t1113", "zubr_um4/bonus[1]\t1404");
    let sets = resolved_with(&table, &modifications).unwrap();
    let zubr = sets.whole(worn(&ZUBR)).and_then(ArmourSet::bonus).unwrap();
    let other = worn(&["scav_torso_4", "scav_legs_4", "ren_boots_5"]);
    let carry = skills::modifier_index("max_carried_weight").unwrap();
    let mut skills = [0.0; MODIFIERS];
    skills[carry] = 5.0;
    let block = |worn: &[u16], from: [f32; MODIFIERS]| {
        let mut block = from;
        sets.add_bonus(worn.iter().copied(), &mut block);
        block
    };

    // The lobby's kit in the whole Zubr, dealt other items.
    let lobby = block(&worn(&ZUBR), skills);
    assert_ne!(lobby[SET_MODIFIER], 0.0);
    let mut taken = lobby;
    zubr.take_from(&mut taken);
    assert_eq!(taken, skills);
    assert_eq!(block(&other, taken), skills);
    // A block of the set's items made again for other items, nothing taken out first: 37 is not kept.
    assert_eq!(block(&other, lobby)[SET_MODIFIER], 0.0);

    // The lobby's kit in no set, dealt the whole Zubr.
    let lobby = block(&other, skills);
    assert_eq!(lobby, skills);
    let dealt = block(&worn(&ZUBR), lobby);
    assert_eq!(SetLines::parse(dealt[SET_MODIFIER]), Ok(zubr.srp()));
    assert_eq!(zubr.srp().get(SrpModifier::BlastDamage), -0.15);
}

/// An artefact container is a bonus (the owner, 2026-12-07, the Pilgrim's: "just give +1
/// container"): the whole set adds one to modifier 14 of the block, which the lobby and the match
/// open as a container more; one piece off, the block has none (nothing to give back: a kit holds
/// nothing in a container outside a match). A pocket and an ammo bag stay refused.
#[test]
fn an_artefact_container_is_a_bonus_of_the_whole_set_only() {
    let rows = with_srp_rows(&[(1490, "srp_artefact_power_modifier", 0.15)]);
    let table = TEST_SETS.replace("zubr_um4/bonus[1]\t1113", "zubr_um4/bonus[1]\t1040\nzubr_um4/bonus[2]\t1490");
    let sets = resolved_with(&table, &rows).unwrap();
    let mut whole = [0.0; MODIFIERS];
    sets.add_bonus(worn(&ZUBR), &mut whole);
    assert_eq!(whole[slot_modifier::ARTEFACT_SLOTS], 1.0);
    assert_eq!(SetLines::parse(whole[SET_MODIFIER]).unwrap().get(SrpModifier::ArtefactPower), 0.15);
    for off in 0..ZUBR.len() {
        let mut kit = worn(&ZUBR);
        kit.remove(off);
        let mut broken = [0.0; MODIFIERS];
        sets.add_bonus(kit, &mut broken);
        assert_eq!(broken[slot_modifier::ARTEFACT_SLOTS], 0.0, "without {}", ZUBR[off]);
        assert_eq!(broken[SET_MODIFIER], 0.0);
    }
    for refused in [1030, 1050] {
        let table = TEST_SETS.replace("zubr_um4/bonus[1]\t1113", &format!("zubr_um4/bonus[1]\t{refused}"));
        assert!(resolved(&table).is_err(), "{refused}");
    }
}
