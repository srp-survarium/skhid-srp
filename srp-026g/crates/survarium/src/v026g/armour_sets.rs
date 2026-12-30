//! The armour sets: the game data's table of them ([`PATH`], made by
//! `scripts/content-edit/sets.tsv`; its header says each key), the one definition of a set. The
//! lobby's "Equip whole set" (the movie's `ArmourSets`, [`lobby_armour_sets`]), the server and a
//! set's bonus (`docs/notes/set-bonuses.md`) read it; nothing of a set is in code.
//!
//! A set is its pieces, an item each, of one item level (a set never changes a kit's level), worn
//! in the profile slots [`SLOTS`]. A piece dresses the slot it is worn in and those it covers
//! (`data.additional_model_slots`: an exoskeleton's suit, worn in the vest's, covers the
//! backpack's and the pants'); no two pieces of a set dress one slot, and a set dresses two or
//! more. Two-piece suits that cover all seven slots may share a torso. Their different
//! helmets select the bonus. Another form of a piece (the dictionary's `srp_form`) counts as the piece. A set may carry a bonus: modifications of [`super::modifications`] (their texts, icons
//! and values are the items' own), each a plain add to one of the 68 player modifiers or to one of
//! srp's own ([`SrpModifier`]). A kit that wears every piece ([`ArmourSets::whole`], the one rule
//! of it) carries the bonus in its block beside its skills' ([`super::skills`]): a line of the 68
//! added to its modifier, srp's own packed into modifier [`SET_MODIFIER`] ([`SetLines`]), where
//! exe patch 229 adds them to what the worn items carry. The lobby, a match, a late join and a
//! replay read that block, so nothing else of the game knows of sets.
//!
//! The table is read in two steps: [`SetsTable`] is what it says (names), [`ArmourSets`] is that
//! held to the data ([`ArmourSets::resolve`]), which refuses what cannot be a set, naming the row.
//! [`super::tables::check`] runs it, so `srp` and `srp-check-game-data` refuse such data, and the
//! lobby's build (`srp-lobby-tables`) does.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use binary_config_parser::tree::ConfigValue;

use super::dictionary::{self, Dictionary, Item};
use super::game_data::{self, GameDataError, GameFiles};
use super::item_params::{self, ItemParams};
use super::localization::{Language, Localization};
use super::modifications::{self, MODIFIER_ADD, Modifications};
use srp_modifier_kinds::{SET_MODIFIER, SetLine, SetLines, SrpModifier};
use super::skills::{self, MODIFIERS, slot_modifier};
use super::ui_properties::{self, UiProperties};

/// Its path in the game's files.
pub const PATH: &str = "gameplay/srp/sets.options";

/// The profile slots a set dresses: helmet, mask, torso, back, legs, gloves, boots (the owner,
/// 2026-12-06; the mask 2026-12-07). A closed helmet dresses the mask's slot too, so its set has
/// no mask; a form of a helmet that covers it (the Keeper's closed one) stands for the set's mask
/// ([`ArmourSets::whole`]).
pub const SLOTS: [u8; 7] = [0, 1, 2, 3, 4, 5, 6];

/// The player modifiers no bonus may change. The first four open or close a kit's pockets, ammo
/// bags and weapon slots (a kit that takes a piece off would drop what they hold). Pocket depth is
/// a bonus: a kit's layout counts it of the gear it is laid out with (`loadouts::KitLayout::of_kit`),
/// so a piece taken off brings a pocket down to what the smaller one holds, as a backpack taken off
/// does, and the units stay owned. An artefact container is one too: a kit holds nothing in one
/// outside a match (an artefact is found in it), so a piece taken off takes the container as the
/// container's own piece taken off does, and the game opens what the block says
/// (`inventory::setup_from_profile`, the lobby's `artifact_slots`). The others hold a skill tree's
/// ranks packed as one integer (the artefact tree's 40, the medical tree's 43 and 45, the
/// technical tree's 47): a sum would read as other ranks.
const REFUSED: [usize; 8] = [
    slot_modifier::POCKET_SLOTS,
    slot_modifier::AMMO_BAGS,
    slot_modifier::USE_TWO_DOUBLE_HANDED_WEAPONS,
    slot_modifier::DISABLE_SECOND_WEAPON,
    40,
    slot_modifier::MEDICAL_RANKS,
    45,
    47,
];

/// The most skill points a set gives: what `48 00` carries of a tree's set ranks is the movie's
/// spending of them, and five is the owner's number (`set-skill-points.md`).
pub const MOST_SKILL_POINTS: u8 = 5;

/// Skill points a whole set gives, to spend in one tree only (`docs/notes/set-skill-points.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillPoints {
    /// The tree: its skills' branch ([`skills::Skill::branch`]: 3 survival, 4 technical, 5 the
    /// artefact tree).
    pub tree: u16,
    /// 1 to [`MOST_SKILL_POINTS`].
    pub points: u8,
}

/// The text of each tree's skill points, the set card's, the wiki's and the site's line ("Technical
/// skill points  +5"). srp's own texts: the lobby movie is given srp's texts and those its table
/// maps, and the skills tabs' names are not among them (the exe hands the tabs their names,
/// `fill_skills_progress` 0x224828). The movie's copy: `ArmourSet.POINTS_TEXTS`.
const SKILL_POINTS_TEXTS: [(u16, &str); 3] = [
    (3, "st_srp_skill_points_survival"),
    (4, "st_srp_skill_points_technical"),
    (5, "st_srp_skill_points_anomalies"),
];

impl SkillPoints {
    /// The localization key of their line ([`SKILL_POINTS_TEXTS`]); none for a tree without one.
    pub fn text(self) -> Option<&'static str> {
        SKILL_POINTS_TEXTS.iter().find(|&&(tree, _)| tree == self.tree).map(|&(_, key)| key)
    }
}

/// A set as the table says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetRow {
    /// Its key in the table (`zubr_um4`).
    pub key: String,
    /// The localization key of its name.
    pub name: String,
    /// Its pieces, each an `items_dict` name.
    pub pieces: Vec<String>,
    /// Its bonus, if it has one: modifications' ids, at least one.
    pub bonus: Option<Vec<u32>>,
    /// The skill points it gives, if any: beside its bonus or instead of it.
    pub skill_points: Option<SkillPoints>,
}

/// The table as it is written ([`PATH`]): names, not yet held to the data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetsTable {
    pub sets: Vec<SetRow>,
}

impl SetsTable {
    /// The table of `config`; a key missing or unknown, or a value that is not of its key, is an
    /// error naming it.
    pub fn parse(config: &[u8]) -> Result<Self, String> {
        let root = ConfigValue::parse(config).map_err(|cause| format!("{PATH}: {}", cause.0))?;
        let ConfigValue::Named(entries) = &root else {
            return Err(format!("{PATH}: not a table of sets"));
        };
        fn list<'a>(at: &str, value: &'a ConfigValue) -> Result<&'a [ConfigValue], String> {
            match value {
                ConfigValue::Indexed(items) if !items.is_empty() => Ok(items),
                other => Err(format!("{PATH}: `{at}` is {other:?}, not a list")),
            }
        }
        let mut sets = Vec::with_capacity(entries.len());
        for (key, set) in entries {
            let ConfigValue::Named(keys) = set else {
                return Err(format!("{PATH}: `{key}` is {set:?}, not a set"));
            };
            if let Some((unknown, _)) = keys
                .iter()
                .find(|(name, _)| {
                    !["name", "pieces", "bonus", "skill_points"].contains(&name.as_str())
                })
            {
                return Err(format!("{PATH}: `{key}/{unknown}` is no key of a set"));
            }
            let name = match set.get("name") {
                Some(ConfigValue::String(name)) => name.clone(),
                Some(other) => {
                    return Err(format!(
                        "{PATH}: `{key}/name` is {other:?}, not a text's key"
                    ));
                }
                None => return Err(format!("{PATH}: no `{key}/name`")),
            };
            let at = format!("{key}/pieces");
            let pieces = set
                .get("pieces")
                .ok_or_else(|| format!("{PATH}: no `{at}`"))
                .and_then(|pieces| list(&at, pieces))?
                .iter()
                .enumerate()
                .map(|(i, piece)| match piece {
                    ConfigValue::String(name) => Ok(name.clone()),
                    other => Err(format!(
                        "{PATH}: `{key}/pieces[{i}]` is {other:?}, not an item's name"
                    )),
                })
                .collect::<Result<_, _>>()?;
            let bonus = match set.get("bonus") {
                None => None,
                Some(bonus) => Some(
                    list(&format!("{key}/bonus"), bonus)?
                        .iter()
                        .enumerate()
                        .map(|(i, id)| {
                            match id {
                                ConfigValue::Integer(id) => u32::try_from(*id).ok(),
                                _ => None,
                            }
                            .ok_or_else(|| {
                                format!(
                                    "{PATH}: `{key}/bonus[{i}]` is {id:?}, not a modification's id"
                                )
                            })
                        })
                        .collect::<Result<_, _>>()?,
                ),
            };
            let skill_points = match set.get("skill_points") {
                None => None,
                Some(points) => Some(skill_points(key, points)?),
            };
            sets.push(SetRow {
                key: key.clone(),
                name,
                pieces,
                bonus,
                skill_points,
            });
        }
        Ok(Self { sets })
    }
}

/// The set `key`'s `skill_points`: its `tree` and its `points`, both whole numbers; else an error
/// naming the row. Held to the skills tree and to the other sets by [`ArmourSets::resolve`] and
/// [`ArmourSets::check_trees`]. Their icon is the tree's tab emblem (`set-skill-points.md`).
fn skill_points(key: &str, value: &ConfigValue) -> Result<SkillPoints, String> {
    let at = format!("{key}/skill_points");
    let ConfigValue::Named(keys) = value else {
        return Err(format!("{PATH}: `{at}` is {value:?}, not a tree and points"));
    };
    if let Some((unknown, _)) = keys.iter().find(|(name, _)| !["tree", "points"].contains(&name.as_str())) {
        return Err(format!("{PATH}: `{at}/{unknown}` is no key of a set's skill points"));
    }
    let number = |name: &str| match value.get(name) {
        Some(ConfigValue::Integer(number)) => Ok(*number),
        Some(other) => Err(format!("{PATH}: `{at}/{name}` is {other:?}, not a whole number")),
        None => Err(format!("{PATH}: no `{at}/{name}`")),
    };
    let tree = number("tree")?;
    let points = number("points")?;
    let tree = u16::try_from(tree).map_err(|_| format!("{PATH}: `{at}/tree` {tree} is no tree"))?;
    let points = u8::try_from(points)
        .ok()
        .filter(|points| (1..=MOST_SKILL_POINTS).contains(points))
        .ok_or_else(|| format!("{PATH}: `{at}/points` {points}: a set gives 1 to {MOST_SKILL_POINTS}"))?;
    Ok(SkillPoints { tree, points })
}

/// A piece of a set: the plain item, and the profile slot it is worn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub dict_id: u16,
    /// One of [`SLOTS`].
    pub slot: u8,
}

/// A line of a set's bonus: a modification and what it adds to one player modifier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BonusLine {
    /// Its id in [`super::modifications`].
    pub modification: u32,
    pub target: Target,
    pub value: f32,
}

/// The modifier a bonus line adds to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// One of the game's 68, by its index ([`skills::MODIFIER_NAMES`]).
    Player(usize),
    /// One of srp's own, which the kit's block carries packed in [`SET_MODIFIER`].
    Srp(SrpModifier),
}

impl Target {
    /// The kit block's modifier that holds the line: its own, or [`SET_MODIFIER`] for srp's.
    pub fn block_index(self) -> usize {
        match self {
            Target::Player(index) => index,
            Target::Srp(_) => SET_MODIFIER,
        }
    }
}

/// What a whole set gives a kit: a line or more, in the table's order.
#[derive(Clone, Debug, PartialEq)]
pub struct Bonus {
    lines: Vec<BonusLine>,
    /// Its lines of srp's own modifiers, as the kit's block carries them.
    srp: SetLines,
}

impl Bonus {
    pub fn lines(&self) -> &[BonusLine] {
        &self.lines
    }

    /// Its modifications' ids, in its order.
    pub fn modifications(&self) -> Vec<u32> {
        self.lines.iter().map(|line| line.modification).collect()
    }

    /// Its lines of srp's own modifiers.
    pub fn srp(&self) -> SetLines {
        self.srp
    }

    /// `modifiers` with the bonus: each value of the 68 added, as a skill's is, and
    /// [`SET_MODIFIER`] its srp lines, written whole (nothing else writes it: no skill, no config).
    pub fn add_to(&self, modifiers: &mut [f32; MODIFIERS]) {
        for line in &self.lines {
            if let Target::Player(index) = line.target {
                modifiers[index] += line.value;
            }
        }
        modifiers[SET_MODIFIER] = self.srp.modifier();
    }

    /// `modifiers` without the bonus, [`Self::add_to`] undone: each value of the 68 taken out and
    /// [`SET_MODIFIER`] 0 (a kit a mode deals other items: `loadouts::match_kit_skills`).
    pub fn take_from(&self, modifiers: &mut [f32; MODIFIERS]) {
        for line in &self.lines {
            if let Target::Player(index) = line.target {
                modifiers[index] -= line.value;
            }
        }
        modifiers[SET_MODIFIER] = 0.0;
    }
}

/// A set, held to the game data ([`ArmourSets::resolve`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ArmourSet {
    key: String,
    name_key: String,
    level: u8,
    pieces: Vec<Piece>,
    bonus: Option<Bonus>,
    skill_points: Option<SkillPoints>,
}

impl ArmourSet {
    /// The skill points the whole set gives a kit, in their tree (`set-skill-points.md`).
    pub fn skill_points(&self) -> Option<SkillPoints> {
        self.skill_points
    }

    /// Its key in the table (`zubr_um4`).
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The localization key of its name.
    pub fn name_key(&self) -> &str {
        &self.name_key
    }

    /// The item level of its pieces.
    pub fn level(&self) -> u8 {
        self.level
    }

    /// Its pieces, in the table's order: each worn (itself or another form of it) is
    /// the whole set.
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// What the whole set gives a kit, if anything.
    pub fn bonus(&self) -> Option<&Bonus> {
        self.bonus.as_ref()
    }
}

/// The armour sets of the game data.
#[derive(Clone, Debug, PartialEq)]
pub struct ArmourSets {
    sets: Vec<ArmourSet>,
    /// Every item that counts as a piece (the piece, its copies and its other forms), by
    /// `dict_id`.
    members: BTreeMap<u16, Member>,
}

/// An item that counts as a piece of a set: the piece itself or another form of it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Member {
    /// The set's index.
    set: usize,
    /// The piece's index in the set.
    piece: usize,
    /// Other (set, piece) positions for the same torso, in table order.
    alternatives: Vec<(usize, usize)>,
    /// The slots of [`SLOTS`] the item covers besides its own (`additional_model_slots`): the
    /// Keeper's closed helmet, a form of its helmet, the mask's. A piece of its set in a slot it
    /// covers is worn by it ([`ArmourSets::whole`]).
    covers: Vec<u8>,
}

impl Member {
    fn positions(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        std::iter::once((self.set, self.piece)).chain(self.alternatives.iter().copied())
    }
}

impl ArmourSets {
    /// `table` held to the data; else what is wrong with it, a line each. `params` are the
    /// items' ([`item_params::derive`]), `english` the game's English texts.
    pub fn resolve(
        table: &SetsTable,
        dictionary: &Dictionary,
        params: &[ItemParams],
        modifications: &Modifications,
        english: &Localization,
    ) -> Result<Self, Vec<String>> {
        let mut wrong = Vec::new();
        let params_of = |dict_id: u16| {
            params
                .binary_search_by_key(&dict_id, |row| row.dict_id)
                .ok()
                .map(|at| &params[at])
        };
        let mut sets: Vec<ArmourSet> = Vec::new();
        for row in &table.sets {
            let key = &row.key;
            if english.get(&row.name).is_none() {
                wrong.push(format!("`{key}/name`: no text `{}`", row.name));
            }
            let mut pieces: Vec<Piece> = Vec::new();
            // Each slot the set's pieces dress, and the piece that dresses it.
            let mut dressed: BTreeMap<u8, &str> = BTreeMap::new();
            let mut levels: Vec<u8> = Vec::new();
            for name in &row.pieces {
                let Some(item) = dictionary.item_named(name) else {
                    wrong.push(format!("`{key}`: no item `{name}`"));
                    continue;
                };
                if item.form_of.is_some() {
                    wrong.push(format!(
                        "`{key}`: `{name}` is a form of another item: name that one"
                    ));
                    continue;
                }
                let Some(slot) = SLOTS
                    .into_iter()
                    .find(|&slot| dictionary.fits(item.dict_id, slot))
                else {
                    wrong.push(format!("`{key}`: `{name}` is worn in no slot of a set"));
                    continue;
                };
                let Some(row) = params_of(item.dict_id) else {
                    wrong.push(format!("`{key}`: `{name}` has no parameters"));
                    continue;
                };
                let covered = row
                    .covered_slots
                    .iter()
                    .copied()
                    .filter(|slot| SLOTS.contains(slot));
                for dresses in std::iter::once(slot).chain(covered) {
                    if let Some(other) = dressed.insert(dresses, name) {
                        wrong.push(format!(
                            "`{key}`: `{name}` dresses slot {dresses}, as `{other}` does: no kit \
                             wears both"
                        ));
                    }
                }
                levels.push(row.item_level);
                pieces.push(Piece {
                    dict_id: item.dict_id,
                    slot,
                });
            }
            if pieces.len() != row.pieces.len() {
                continue;
            }
            // Only an all-in-one torso paired with a closed helmet may be shared.
            // A kit has one head slot, so the two rewards are mutually exclusive.
            let paired = |parts: &[Piece]| {
                parts.len() == 2
                    && parts.iter().any(|piece| piece.slot == 0)
                    && parts.iter().any(|piece| piece.slot == 2)
                    && SLOTS.iter().all(|slot| {
                        parts.iter().any(|part| {
                            part.slot == *slot || params_of(part.dict_id)
                                .is_some_and(|row| row.covered_slots.contains(slot))
                        })
                    })
            };
            for (piece, name) in pieces.iter().zip(&row.pieces) {
                for other in sets.iter().filter(|set| set.pieces.contains(piece)) {
                    if piece.slot != 2 || !paired(&pieces) || !paired(&other.pieces) {
                        wrong.push(format!(
                            "`{key}`: `{name}` is a piece of `{}` too", other.key
                        ));
                    }
                }
            }
            levels.sort_unstable();
            levels.dedup();
            let level = match levels[..] {
                [level] => level,
                _ => {
                    wrong.push(format!(
                        "`{key}`: its pieces are of item levels {levels:?}, not of one"
                    ));
                    continue;
                }
            };
            if dressed.len() < 2 {
                wrong.push(format!(
                    "`{key}` dresses the slots {:?}: a set dresses two or more",
                    dressed.keys().collect::<Vec<_>>()
                ));
            }
            let bonus = row.bonus.as_ref().map(|ids| {
                let lines: Vec<BonusLine> = ids
                    .iter()
                    .filter_map(|&id| bonus_line(key, id, ids, modifications, &mut wrong))
                    .collect();
                let srp: Vec<SetLine> = lines
                    .iter()
                    .filter_map(|line| match line.target {
                        Target::Srp(kind) => SetLine::new(kind, line.value),
                        Target::Player(_) => None,
                    })
                    .collect();
                let srp = SetLines::of(&srp).unwrap_or_else(|| {
                    wrong.push(format!(
                        "`{key}`: {} lines of srp's own modifiers: a kit's block carries {} at most",
                        srp.len(),
                        SetLines::MOST
                    ));
                    SetLines::Empty
                });
                Bonus { lines, srp }
            });
            let skill_points = row.skill_points;
            if let Some(points) = skill_points
                && let Some((other, theirs)) = sets
                    .iter()
                    .filter_map(|set| Some((set, set.skill_points?)))
                    .find(|(_, theirs)| theirs.tree == points.tree && theirs.points != points.points)
            {
                wrong.push(format!(
                    "`{key}/skill_points`: {} points in tree {}, `{}` gives {}: the sets of a tree give one number",
                    points.points, points.tree, other.key, theirs.points
                ));
            }
            sets.push(ArmourSet {
                key: key.clone(),
                name_key: row.name.clone(),
                level,
                pieces,
                bonus,
                skill_points,
            });
        }
        if !wrong.is_empty() {
            wrong.dedup();
            return Err(wrong);
        }
        let mut members = BTreeMap::new();
        for item in &dictionary.items {
            let plain = plain(dictionary, item).dict_id;
            let mut positions = sets.iter().enumerate().filter_map(|(set, of)| {
                let piece = of.pieces.iter().position(|piece| piece.dict_id == plain)?;
                Some((set, piece))
            });
            if let Some((set, piece)) = positions.next() {
                let covers = params_of(item.dict_id)
                    .map_or(&[][..], |row| row.covered_slots)
                    .iter()
                    .copied()
                    .filter(|slot| SLOTS.contains(slot))
                    .collect();
                members.insert(item.dict_id, Member {
                    set,
                    piece,
                    alternatives: positions.collect(),
                    covers,
                });
            }
        }
        Ok(Self { sets, members })
    }

    /// The sets of `files` ([`PATH`] held to their dictionary, items, modifications and English
    /// texts) and the modifications their bonuses are rows of, or why they are none.
    pub fn of_files<F: GameFiles + ?Sized>(
        files: &F,
    ) -> Result<(Self, Modifications), GameDataError> {
        let needed = |path: &str| {
            files
                .file(path)
                .ok_or_else(|| GameDataError(format!("no {path}")))
        };
        let at = |path: &str, cause: String| GameDataError(format!("{path}: {cause}"));
        let dictionary = Dictionary::parse(needed(dictionary::PATH)?)
            .map_err(|cause| at(dictionary::PATH, cause.0))?;
        let params = item_params::derive(files, &dictionary)?;
        let path = modifications::MODIFICATIONS_PATH;
        let modifications = Modifications::parse(
            needed(path)?,
            needed(modifications::CRAFT_PATH)?,
            needed(modifications::REROLL_PATH)?,
        )
        .map_err(|cause| at(path, cause.0))?;
        let path = Language::English.path();
        let english = Localization::parse(needed(path)?).map_err(|cause| at(path, cause.0))?;
        let table = SetsTable::parse(needed(PATH)?).map_err(GameDataError)?;
        let sets = Self::resolve(&table, &dictionary, &params, &modifications, &english)
            .map_err(refused)?;
        Ok((sets, modifications))
    }

    /// The sets of the game's files ([`game_data::shared`]), read when first used; `srp` reads
    /// and checks them at start ([`super::tables::check`]).
    pub fn shared() -> &'static Self {
        static SHARED: OnceLock<ArmourSets> = OnceLock::new();
        SHARED.get_or_init(|| {
            let table =
                SetsTable::parse(game_data::file(PATH)).unwrap_or_else(|why| panic!("{why}"));
            Self::resolve(
                &table,
                Dictionary::shared(),
                item_params::all(),
                Modifications::shared(),
                super::localization::shared(Language::English),
            )
            .unwrap_or_else(|wrong| panic!("{}", refused(wrong)))
        })
    }

    /// The sets, in the config's order.
    pub fn sets(&self) -> &[ArmourSet] {
        &self.sets
    }

    /// The skill points the sets of `tree` give (one number a tree, [`Self::resolve`]); none: no
    /// set gives points in it.
    pub fn tree_points(&self, tree: u16) -> Option<u8> {
        self.sets
            .iter()
            .filter_map(ArmourSet::skill_points)
            .find(|points| points.tree == tree)
            .map(|points| points.points)
    }

    /// Whether every set's skill points name a tree `tree` has skills of; else what is wrong, a line
    /// a set (`tables::check`, beside [`Self::resolve`], which has no tree).
    pub fn check_trees(&self, tree: &skills::SkillsTree) -> Result<(), Vec<String>> {
        let mut wrong = Vec::new();
        for (set, points) in self.sets.iter().filter_map(|set| Some((set, set.skill_points?))) {
            if !tree.skills.iter().any(|skill| skill.branch() == points.tree) {
                wrong.push(format!("`{}/skill_points`: the skills tree has no tree {}", set.key, points.tree));
            }
        }
        if wrong.is_empty() { Ok(()) } else { Err(wrong) }
    }

    /// All set memberships of an item, its copies and its forms, in table order.
    pub fn memberships(&self, dict_id: u16) -> impl Iterator<Item = (&ArmourSet, Piece)> {
        self.members.get(&dict_id).into_iter().flat_map(Member::positions).map(|(index, piece)| {
            let set = &self.sets[index];
            (set, set.pieces[piece])
        })
    }

    /// The primary set for a label that has room for just one.
    pub fn piece(&self, dict_id: u16) -> Option<(&ArmourSet, Piece)> {
        self.memberships(dict_id).next()
    }

    /// The set a kit that wears the items `worn` (their `dict_id`s) wears whole: every piece of
    /// it, each itself or another form, or its slot covered by a worn piece of the set
    /// (the Keeper's closed helmet, a form of its helmet, covers the mask's: the Keeper is whole
    /// with it and no mask, as with the open one and the mask). No two sets can be whole at once
    /// (a shared torso requires a different helmet in each set).
    pub fn whole(&self, worn: impl IntoIterator<Item = u16>) -> Option<&ArmourSet> {
        // Of each set a worn item counts for: its pieces worn, and the slots they cover.
        let mut found: BTreeMap<usize, (Vec<usize>, Vec<u8>)> = BTreeMap::new();
        for dict_id in worn {
            if let Some(member) = self.members.get(&dict_id) {
                for (set, piece) in member.positions() {
                    let (pieces, covered) = found.entry(set).or_default();
                    pieces.push(piece);
                    covered.extend_from_slice(&member.covers);
                }
            }
        }
        found
            .into_iter()
            .find(|(set, (pieces, covered))| {
                self.sets[*set]
                    .pieces
                    .iter()
                    .enumerate()
                    .all(|(at, piece)| pieces.contains(&at) || covered.contains(&piece.slot))
            })
            .map(|(set, _)| &self.sets[set])
    }

    /// `modifiers` with the bonus of the set `worn` wears whole ([`Self::whole`]), if it has one.
    /// [`SET_MODIFIER`] is always that set's srp lines, 0 for none: whatever `modifiers` held there
    /// (a block made for other items) never outlives the items worn.
    pub fn add_bonus(&self, worn: impl IntoIterator<Item = u16>, modifiers: &mut [f32; MODIFIERS]) {
        modifiers[SET_MODIFIER] = 0.0;
        if let Some(bonus) = self.whole(worn).and_then(ArmourSet::bonus) {
            bonus.add_to(modifiers);
        }
    }
}

/// The line of the modification `id` in the bonus `ids` of the set `key`; else `None`, and what
/// is wrong with it into `wrong`.
fn bonus_line(
    key: &str,
    id: u32,
    ids: &[u32],
    modifications: &Modifications,
    wrong: &mut Vec<String>,
) -> Option<BonusLine> {
    let Some(modification) = modifications.modification(id) else {
        wrong.push(format!("`{key}`: no modification {id}"));
        return None;
    };
    if ids.iter().filter(|&&other| other == id).count() > 1 {
        wrong.push(format!("`{key}`: modification {id} twice"));
    }
    let line = match modification.modifiers.as_slice() {
        [modifier] if modifier.kind == MODIFIER_ADD => target(&modifier.path, modifier.value)
            .map(|target| BonusLine {
                modification: id,
                target,
                value: modifier.value,
            }),
        _ => None,
    };
    if line.is_none() {
        let changes: Vec<String> = modification
            .modifiers
            .iter()
            .map(|modifier| format!("`{}` (type {})", modifier.path, modifier.kind))
            .collect();
        wrong.push(format!(
            "`{key}`: modification {id} changes {}: a bonus is a plain add to one of the game's \
             player modifiers, none that opens a slot or holds a tree's ranks, or to one of srp's \
             own by a whole number of half percents from -64 % to +63.5 %",
            changes.join(", ")
        ));
    }
    line
}

/// The piece `item` is a form of, else itself.
fn plain<'a>(dictionary: &'a Dictionary, item: &'a Item) -> &'a Item {
    item.form_of.and_then(|dict_id| dictionary.item(dict_id)).unwrap_or(item)
}

/// The modifier a modification's `path` adds `value` to, if a set's bonus may: a player modifier
/// (`parameters/<name>_modifier`, one of [`skills::MODIFIER_NAMES`]: an item's value there is what
/// a kit's block holds) but those [`REFUSED`] and [`SET_MODIFIER`], or one of srp's own
/// (`parameters/srp_<name>_modifier`) by a value [`SetLines`] carries.
fn target(path: &str, value: f32) -> Option<Target> {
    let key = path.strip_prefix("parameters/")?;
    if let Some(kind) = SrpModifier::from_key(key) {
        return SetLine::new(kind, value).map(|_| Target::Srp(kind));
    }
    skills::modifier_index(key)
        .filter(|index| !REFUSED.contains(index) && *index != SET_MODIFIER)
        .map(Target::Player)
}

/// The error for a table the data refuses.
pub(super) fn refused(wrong: Vec<String>) -> GameDataError {
    GameDataError(format!(
        "{PATH}: {}. Change scripts/content-edit/sets.tsv",
        wrong.join("; ")
    ))
}

/// The lobby's tables of the sets of the game's files (`flash/lobby_menu/movie.json`, `derived`;
/// `srp-lobby-tables`), each `(file name, tab-separated text)`:
///
/// - `ArmourSets.tsv`: a row an item that counts as a piece of a set ([`ArmourSets::piece`]: the
///   piece, its copies and its other forms), its set's key, the slot it is worn in and the set's
///   slots it covers, space-separated (the Keeper's closed helmet the mask's: [`ArmourSets::whole`]);
/// - `Sets.tsv`: a row a set, in the table's order: its key, its pieces' `dict_id`s, and the tree,
///   points ([`SkillPoints`]) of its skill points (`set-skill-points.md`; 0 and 0 for none);
/// - `SetBonusLines.tsv`: a row a line of a set's bonus, in the table's order: its modification,
///   the line the cards print for one (its icon, property and value, as `RollRows` has them) and
///   what it adds to the kit's block (the player modifier's index, the value), which the lobby
///   takes out of the kit's own floats to name the set's bonus as their source. A line of srp's
///   own modifiers has [`SET_MODIFIER`]'s index, which no total of the lobby shows.
pub fn lobby_armour_sets<F: GameFiles + ?Sized>(
    files: &F,
) -> Result<[(&'static str, String); 3], GameDataError> {
    let (sets, modifications) = ArmourSets::of_files(files)?;
    let path = ui_properties::PATH;
    let properties = UiProperties::parse(
        files.file(path).ok_or_else(|| GameDataError(format!("no {path}")))?,
    ).map_err(|cause| GameDataError(format!("{path}: {cause}")))?;
    let mut members = String::from("dict_id\tset\tslot\tcovers\n");
    for (&dict_id, member) in &sets.members {
        let keys: Vec<_> = sets.memberships(dict_id).map(|(set, _)| set.key()).collect();
        let covers: Vec<String> = member.covers.iter().map(u8::to_string).collect();
        members.push_str(&format!(
            "{dict_id}\t{}\t{}\t{}\n",
            keys.join(" "),
            sets.sets[member.set].pieces[member.piece].slot,
            covers.join(" ")
        ));
    }
    let mut names = String::from("set\tpieces\ttree\tpoints\n");
    let mut lines = String::from(
        "list\tset:String\tid:int\ticon:int\tprop:int\tvalue:String\tvalueText:String\tindex:int\tadd:String\n",
    );
    for set in &sets.sets {
        let ids: Vec<String> = set
            .pieces
            .iter()
            .map(|piece| piece.dict_id.to_string())
            .collect();
        let (tree, points) = set.skill_points.map_or((0, 0), |points| (points.tree, points.points));
        names.push_str(&format!("{}\t{}\t{tree}\t{points}\n", set.key, ids.join(" ")));
        for line in set.bonus().map_or(&[][..], Bonus::lines) {
            let shown = modifications
                .modification(line.modification)
                .expect("a bonus line is a modification of the table")
                .shown;
            let property = properties.get(shown.property).ok_or_else(|| {
                GameDataError(format!("{path}: missing property {} of set {}", shown.property, set.key))
            })?;
            let text = property.rule.as_ref().map_or("", |rule| rule.value_text.as_str());
            lines.push_str(&format!(
                "rows\t{}\t{}\t{}\t{}\t{}\t{text}\t{}\t{}\n",
                set.key,
                line.modification,
                shown.icon,
                shown.property,
                shown.value,
                line.target.block_index(),
                line.value
            ));
        }
    }
    Ok([
        ("ArmourSets.tsv", members),
        ("Sets.tsv", names),
        ("SetBonusLines.tsv", lines),
    ])
}

#[cfg(test)]
mod tests;
