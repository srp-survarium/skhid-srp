//! Write the tables of the lobby's items as values of the types in
//! `src/native/lobby_menu/catalogue/tables.rs`, where each is described.
use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};

type Row<'a> = BTreeMap<&'a str, &'a str>;

pub struct Sources<'a> {
    /// By the last part of a table's name.
    pub tables: BTreeMap<&'a str, &'a str>,
    /// Without the game data its tables are not there, and stay empty.
    pub game_data: bool,
}

impl<'a> Sources<'a> {
    fn rows(&self, table: &str) -> Vec<Row<'a>> {
        let Some(text) = self.tables.get(table) else {
            assert!(!self.game_data, "no table {table}");
            return Vec::new();
        };
        let mut lines = text
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| line.split('\t'));
        let header = lines.next().expect("table header");
        let names: Vec<_> = header.map(|name| name.split(':').next().unwrap()).collect();
        lines
            .map(|cells| names.iter().copied().zip(cells).collect())
            .collect()
    }

    /// The rows of one of a table's lists.
    fn list(&self, table: &str, list: &str) -> Vec<Row<'a>> {
        let mut rows = self.rows(table);
        rows.retain(|row| row["list"] == list);
        rows
    }
}

fn whole(cell: &str) -> u32 {
    cell.parse().unwrap_or_else(|_| panic!("{cell:?}: no uint"))
}

fn real(cell: &str) -> String {
    let number: f64 = cell
        .parse()
        .unwrap_or_else(|_| panic!("{cell:?}: no number"));
    assert!(number.is_finite());
    format!("{number:?}")
}

fn dict(cell: &str) -> String {
    format!("dict({})", whole(cell))
}

fn property(cell: &str) -> String {
    format!("PropertyId({})", whole(cell))
}

fn place(cell: &str) -> String {
    format!("part_place({})", whole(cell))
}

/// A list in one cell.
fn several(cell: &str, between: char, item: impl Fn(&str) -> String) -> String {
    let items = cell.split(between).filter(|item| !item.is_empty());
    format!("&[{}]", items.map(item).collect::<Vec<_>>().join(", "))
}

fn option(value: Option<String>) -> String {
    value.map_or("None".into(), |value| format!("Some({value})"))
}

/// `AMMO_BAGS` as a variant's name.
fn variant(constant: &str) -> String {
    let word = |word: &str| word[..1].to_owned() + &word[1..].to_lowercase();
    constant.split('_').map(word).collect()
}

struct Code(String);

impl Code {
    fn table(&mut self, name: &str, row: &str, rows: impl IntoIterator<Item = String>) {
        let rows: Vec<_> = rows.into_iter().map(|row| row + ",\n").collect();
        let rows = rows.concat();
        writeln!(self.0, "pub(crate) static {name}: &[{row}] = &[\n{rows}];").unwrap();
    }
}

fn filters(code: &mut Code, sources: &Sources<'_>) {
    let rows = sources.rows("ShopFilters");
    let rows = rows.iter().map(|row| {
        format!(
            "FilterButton {{ tab: {}, filter: {}, icon: {}, tip: {:?} }}",
            row["list"], row["sucat"], row["icon"], row["tip"]
        )
    });
    code.table("FILTER_BUTTONS", "FilterButton", rows);
}

/// Attachments, and what of them goes on which weapon.
fn attachments(code: &mut Code, sources: &Sources<'_>) {
    let slots = sources.list("PartSlots", "slots");
    let mut kinds = BTreeMap::new();
    for (list, kind) in [("muzzle", "Muzzle"), ("grip", "Grip")] {
        for row in sources.list("ModuleKinds", list) {
            kinds.insert(whole(row["dict"]), format!("Attachment::{kind}"));
        }
    }
    let mut places = BTreeMap::new();
    for row in &slots {
        for part in row["parts"].split(',') {
            let before = places.insert(part, row["slot"]);
            assert!(
                before.is_none_or(|before| before == row["slot"]),
                "part {part} goes in two places"
            );
            let kind = format!("Attachment::Part({})", place(row["slot"]));
            kinds.insert(whole(part), kind);
        }
    }
    let rows = kinds
        .iter()
        .map(|(id, kind)| format!("(dict({id}), {kind})"));
    code.table("ATTACHMENTS", "(DictId, Attachment)", rows);

    let rows = slots.iter().map(|row| {
        format!(
            "PartSlot {{ weapon: {}, place: {}, label: {:?} }}",
            dict(row["set"]),
            place(row["slot"]),
            row["label"]
        )
    });
    code.table("PART_SLOTS", "PartSlot", rows);

    let rows = sources.list("PartMods", "mods");
    let rows = rows.iter().map(|row| {
        let magazine = (row["capacity"] != "0").then(|| {
            assert!(row["reload_ms"] != "0" && row["reload_empty_ms"] != "0");
            format!(
                "Magazine {{ rounds: {}, reload_ms: {}, empty_reload_ms: {} }}",
                row["capacity"], row["reload_ms"], row["reload_empty_ms"]
            )
        });
        format!(
            "WeaponPart {{ weapon: {}, modification: ModifierId({}), part: {}, place: {}, \
             magazine: {} }}",
            dict(row["gun"]),
            row["modification"],
            dict(row["part"]),
            place(places[row["part"]]),
            option(magazine)
        )
    });
    code.table("WEAPON_PARTS", "WeaponPart", rows);

    let lists = [("excludes", "Excludes"), ("needs", "Carries")];
    let rows = lists.into_iter().flat_map(|(list, effect)| {
        let rows = sources.list("PartExcludes", list);
        rows.into_iter().map(move |row| (effect, row))
    });
    let rows = rows.map(|(effect, row)| {
        format!(
            "PartRule {{ weapon: {}, part: {}, part_place: {}, effect: PartEffect::{effect}, \
             thing: {}, place: weapon_place({}) }}",
            dict(row["set"]),
            dict(row["part"]),
            place(places[row["part"]]),
            dict(row["thing"]),
            row["slot"]
        )
    });
    code.table("PART_RULES", "PartRule", rows);

    let rows = sources.list("SecondSights", "fits");
    let rows = rows.iter().map(|row| {
        format!(
            "SecondSight {{ weapon: {}, sight: {}, sides: sides({}) }}",
            dict(row["weapon"]),
            dict(row["optic"]),
            row["sides"]
        )
    });
    code.table("SECOND_SIGHTS", "SecondSight", rows);

    let rows = sources.list("AttachmentStats", "stats");
    let rows = rows.iter().map(|row| {
        // A line with no property is its text alone.
        let effect = if row["prop"] == "0" {
            format!("ModuleEffect::Text({:?})", row["label"])
        } else {
            format!(
                "ModuleEffect::Bonus {{ property: {}, share: {}, named: {} }}",
                property(row["prop"]),
                real(row["share"]),
                property(row["words"])
            )
        };
        format!(
            "ModuleLine {{ module: {}, icon: {}, effect: {effect} }}",
            dict(row["dict"]),
            row["icon"]
        )
    });
    code.table("MODULE_LINES", "ModuleLine", rows);

    let rows = sources.list("PairedReload", "times");
    let rows = rows.iter().map(|row| {
        format!(
            "PairedReload {{ icon: {}, label: {:?}, frames: {}, single_frames: {} }}",
            row["icon"], row["label"], row["frames"], row["baseFrames"]
        )
    });
    code.table("PAIRED_RELOADS", "PairedReload", rows);
}

/// Forms, bonuses and the modifications an item can get.
fn items(code: &mut Code, sources: &Sources<'_>) {
    let rows = sources.list("ItemCopies", "form");
    let rows = rows.iter().map(|row| {
        format!(
            "OtherForm {{ form: {}, of: {}, name: {:?} }}",
            dict(row["dict"]),
            dict(row["of"]),
            row["name"]
        )
    });
    code.table("OTHER_FORMS", "OtherForm", rows);

    let rows = sources.list("BonusOrder", "lines");
    let rows = rows.iter().map(|row| {
        format!(
            "BonusLine {{ property: {}, group: BonusGroup::{}, name: {:?}, words: {:?}, \
             tip: {:?} }}",
            property(row["prop"]),
            variant(row["group"]),
            row["name"],
            row["words"],
            row["tip"]
        )
    });
    code.table("BONUS_ORDER", "BonusLine", rows);

    let kind = |cell: &str| format!("RollKindId({})", whole(cell));
    let rows = sources.rows("ItemRolls");
    let rows = rows.iter().map(|row| {
        format!(
            "ItemRolls {{ item: {}, kinds: {} }}",
            dict(row["dict_id"]),
            several(row["kinds"], ' ', kind)
        )
    });
    code.table("ITEM_ROLLS", "ItemRolls", rows);

    let rows = sources.rows("RollKinds");
    let rows = rows.iter().map(|row| {
        format!(
            "RollKind {{ id: {}, property: {}, icon: {}, values: {} }}",
            kind(row["kind"]),
            property(row["prop"]),
            row["icon"],
            several(row["values"], ' ', real)
        )
    });
    code.table("ROLL_KINDS", "RollKind", rows);

    let rows = sources.list("RollRows", "rows");
    let rows = rows.iter().map(|row| {
        format!(
            "Modification {{ id: ModifierId({}), kind: {}, weight: {}, icon: {}, property: {}, \
             value: {} }}",
            row["id"],
            kind(row["kind"]),
            row["weight"],
            row["icon"],
            property(row["prop"]),
            real(row["value"])
        )
    });
    code.table("MODIFICATIONS", "Modification", rows);
}

fn armour_sets(code: &mut Code, sources: &Sources<'_>) {
    let bonuses = sources.list("SetBonusLines", "rows");
    let sets = sources.rows("Sets");
    let rows = sets.iter().map(|row| {
        let points = (row["points"] != "0").then(|| {
            format!(
                "SkillPoints {{ tree: tree({}), points: {} }}",
                row["tree"], row["points"]
            )
        });
        let bonuses = bonuses.iter().filter(|bonus| bonus["set"] == row["set"]);
        let bonuses = bonuses.map(|bonus| {
            format!(
                "SetBonus {{ icon: {}, property: {}, value: {}, modifier: {}, adds: {} }}",
                bonus["icon"],
                property(bonus["prop"]),
                real(bonus["value"]),
                bonus["index"],
                real(bonus["add"])
            )
        });
        format!(
            "ArmourSet {{ name: {:?}, pieces: {}, skill_points: {}, bonuses: &[{}] }}",
            row["set"],
            several(row["pieces"], ' ', dict),
            option(points),
            bonuses.collect::<Vec<_>>().join(", ")
        )
    });
    code.table("ARMOUR_SETS", "ArmourSet", rows);

    let piece = |cell: &str| format!("piece({cell})");
    let rows = sources.rows("ArmourSets");
    let rows = rows.iter().map(|row| {
        let set = sets.iter().position(|set| set["set"] == row["set"]);
        format!(
            "SetPiece {{ item: {}, set: &ARMOUR_SETS[{}], piece: {}, covers: {} }}",
            dict(row["dict_id"]),
            set.expect("a set with pieces"),
            piece(row["slot"]),
            several(row["covers"], ' ', piece)
        )
    });
    code.table("SET_PIECES", "SetPiece", rows);
}

fn shots(code: &mut Code, sources: &Sources<'_>) {
    let rows = sources.rows("BulletPierce");
    for (name, item) in [("WEAPON_PIERCING", "weapon"), ("ROUND_PIERCING", "round")] {
        let rows = rows.iter().filter(|row| row["item"] == item).map(|row| {
            format!(
                "Piercing {{ item: {}, pierce: {}, wall: {} }}",
                dict(row["dict_id"]),
                real(row["pierce"]),
                real(row["wall"])
            )
        });
        code.table(name, "Piercing", rows);
    }

    let rows = sources.rows("WallTiers");
    let rows = rows.iter().enumerate().map(|(rank, row)| {
        assert_eq!(rank, whole(row["rank"]) as usize, "the wall tiers' order");
        format!(
            "WallTier {{ name: {:?}, armour: {} }}",
            row["key"],
            real(row["armour"])
        )
    });
    code.table("WALL_TIERS", "WallTier", rows);

    let rows = sources.rows("ShotReach");
    let rows = rows.iter().map(|row| {
        let muzzle = Some(row["muzzle"]).filter(|cell| !cell.is_empty());
        format!(
            "ShotReach {{ weapon: {}, metres: {}, with_muzzle: {} }}",
            dict(row["dict_id"]),
            whole(row["clear"]),
            option(muzzle.map(|cell| whole(cell).to_string()))
        )
    });
    code.table("SHOT_REACHES", "ShotReach", rows);

    let rows = sources.rows("Regeneration");
    let body = rows.iter().find(|row| row["pool"] == "body");
    assert!(
        body.is_some() || !sources.game_data,
        "no body to regenerate"
    );
    let number = |name| body.map_or("0.0".into(), |row| real(row[name]));
    writeln!(
        code.0,
        "pub(crate) static BODY_REGENERATION: Regeneration = \
         Regeneration {{ delay: {}, speed: {}, limit: {} }};",
        number("delay"),
        number("speed"),
        number("limit")
    )
    .unwrap();
}

pub fn compile(sources: &Sources<'_>) {
    let mut code = Code(String::new());
    for part in [filters, attachments, items, armour_sets, shots] {
        part(&mut code, sources);
    }
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("item_tables.rs");
    fs::write(dest, code.0).unwrap();
}
