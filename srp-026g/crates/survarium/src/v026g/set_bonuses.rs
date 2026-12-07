//! The armour sets with a bonus (`docs/notes/set-bonuses.md`): the game data's table ([`PATH`],
//! made by `scripts/content-edit/sets.tsv`; its header says each key).
//!
//! A kit that wears every piece of a set carries the set's bonus in its 68 player modifiers
//! ([`super::skills`]), beside its skills': the lobby, a match, a late join and a replay read that
//! block, so nothing else of the game knows of sets. A bonus is modifications of
//! [`super::modifications`] (their texts, icons and values are the items' own), each a plain add to
//! one of the 68. A copy or another form of a piece counts as the piece; the mask is never one; a
//! slot the set has no piece for is free (an exoskeleton's suit is one piece and leaves the back
//! and the legs empty).
//!
//! The table is read in two steps: [`SetsTable`] is what it says (names), [`SetBonuses`] is that
//! held to the data ([`SetBonuses::resolve`]), which refuses what cannot be a set: an unknown
//! piece or one that is a copy, a piece of two sets, pieces of different item levels or of one
//! slot, pieces that are not the ones "Equip whole set" puts on ([`super::armour_sets`]), a bonus
//! that is no plain add to a player modifier or that opens a slot. [`super::tables::check`] runs
//! it, so `srp` and `srp-check-game-data` refuse such data.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use binary_config_parser::tree::ConfigValue;

use super::armour_sets;
use super::dictionary::{self, Dictionary};
use super::game_data::{self, GameDataError, GameFiles};
use super::item_params::{self, ItemParams};
use super::localization::{Language, Localization};
use super::modifications::{self, MODIFIER_ADD, Modifications};
use super::skills::{self, MODIFIERS, slot_modifier};

/// Its path in the game's files.
pub const PATH: &str = "gameplay/srp/sets.options";

/// The player modifiers no bonus may change. The first six open or close a kit's slots, pockets
/// and ammo bags: a kit that takes a piece off would drop what they hold. The others hold a
/// skill tree's ranks packed as one integer (the artefact tree's 40, the medical tree's 43 and
/// 45, the technical tree's 47): a sum would read as other ranks.
const REFUSED: [usize; 10] = [
    slot_modifier::ARTEFACT_SLOTS,
    slot_modifier::POCKET_SLOTS,
    slot_modifier::AMMO_BAGS,
    slot_modifier::POCKET_SLOT_SIZE,
    slot_modifier::USE_TWO_DOUBLE_HANDED_WEAPONS,
    slot_modifier::DISABLE_SECOND_WEAPON,
    40,
    slot_modifier::MEDICAL_RANKS,
    45,
    47,
];

/// A set as the table says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetRow {
    /// Its key in the table (`zubr_um4`).
    pub key: String,
    /// The localization key of its name.
    pub name: String,
    /// Its pieces, each an `items_dict` name.
    pub pieces: Vec<String>,
    /// Its bonus, each a modification's id.
    pub bonus: Vec<u32>,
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
        fn list<'a>(at: &str, value: Option<&'a ConfigValue>) -> Result<&'a [ConfigValue], String> {
            match value {
                Some(ConfigValue::Indexed(items)) if !items.is_empty() => Ok(items),
                Some(other) => Err(format!("{PATH}: `{at}` is {other:?}, not a list")),
                None => Err(format!("{PATH}: no `{at}`")),
            }
        }
        let mut sets = Vec::with_capacity(entries.len());
        for (key, set) in entries {
            let ConfigValue::Named(keys) = set else {
                return Err(format!("{PATH}: `{key}` is {set:?}, not a set"));
            };
            if let Some((unknown, _)) = keys
                .iter()
                .find(|(name, _)| !["name", "pieces", "bonus"].contains(&name.as_str()))
            {
                return Err(format!("{PATH}: `{key}/{unknown}` is no key of a set"));
            }
            let name = match set.get("name") {
                Some(ConfigValue::String(name)) => name.clone(),
                Some(other) => return Err(format!("{PATH}: `{key}/name` is {other:?}, not a text's key")),
                None => return Err(format!("{PATH}: no `{key}/name`")),
            };
            let pieces = list(&format!("{key}/pieces"), set.get("pieces"))?
                .iter()
                .enumerate()
                .map(|(i, piece)| match piece {
                    ConfigValue::String(name) => Ok(name.clone()),
                    other => Err(format!("{PATH}: `{key}/pieces[{i}]` is {other:?}, not an item's name")),
                })
                .collect::<Result<_, _>>()?;
            let bonus = list(&format!("{key}/bonus"), set.get("bonus"))?
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    match id {
                        ConfigValue::Integer(id) => u32::try_from(*id).ok(),
                        _ => None,
                    }
                    .ok_or_else(|| format!("{PATH}: `{key}/bonus[{i}]` is {id:?}, not a modification's id"))
                })
                .collect::<Result<_, _>>()?;
            sets.push(SetRow { key: key.clone(), name, pieces, bonus });
        }
        Ok(Self { sets })
    }
}

/// A piece of a set: the plain item, and the profile slot it is worn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub dict_id: u16,
    /// One of [`armour_sets::SLOTS`].
    pub slot: u8,
}

/// A set with a bonus, held to the game data ([`SetBonuses::resolve`]).
#[derive(Clone, Debug, PartialEq)]
pub struct BonusSet {
    key: String,
    name_key: String,
    pieces: Vec<Piece>,
    bonus: Vec<u32>,
    /// What each modification of `bonus` adds to a kit's modifiers, `(index, value)`, in its
    /// order: a bonus changes one player modifier.
    modifiers: Vec<(usize, f32)>,
}

impl BonusSet {
    /// Its key in the table (`zubr_um4`).
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The localization key of its name.
    pub fn name_key(&self) -> &str {
        &self.name_key
    }

    /// Its pieces, in the table's order: each worn (itself, a copy or another form of it) is
    /// the whole set.
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Its bonus: modifications, in the table's order.
    pub fn bonus(&self) -> &[u32] {
        &self.bonus
    }

    /// What each modification of [`Self::bonus`] adds to a kit's modifiers, in its order: the
    /// player modifier's index ([`skills::MODIFIER_NAMES`]) and the value.
    pub fn adds(&self) -> &[(usize, f32)] {
        &self.modifiers
    }

    /// `modifiers` with the bonus: each of its values added, as a skill's is.
    pub fn add_to(&self, modifiers: &mut [f32; MODIFIERS]) {
        for &(index, value) in &self.modifiers {
            modifiers[index] += value;
        }
    }
}

/// The sets with a bonus of the game data.
#[derive(Clone, Debug, PartialEq)]
pub struct SetBonuses {
    sets: Vec<BonusSet>,
    /// Every item that counts as a piece (the piece, its copies and its other forms), by
    /// `dict_id`: the set's index and the piece's in it.
    members: BTreeMap<u16, (usize, usize)>,
}

impl SetBonuses {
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
        let level_of = |dict_id: u16| {
            params
                .binary_search_by_key(&dict_id, |row| row.dict_id)
                .ok()
                .map(|at| params[at].item_level)
        };
        // "Equip whole set"'s sets: each plain piece's set there.
        let equipped: BTreeMap<u16, String> = armour_sets::pieces(dictionary, params, english)
            .into_iter()
            .filter(|piece| dictionary.item(piece.dict_id).is_some_and(is_plain))
            .map(|piece| (piece.dict_id, piece.set))
            .collect();
        let mut sets: Vec<BonusSet> = Vec::new();
        for row in &table.sets {
            let key = &row.key;
            if english.get(&row.name).is_none() {
                wrong.push(format!("`{key}/name`: no text `{}`", row.name));
            }
            let mut pieces: Vec<Piece> = Vec::new();
            for name in &row.pieces {
                let Some(item) = dictionary.item_named(name) else {
                    wrong.push(format!("`{key}`: no item `{name}`"));
                    continue;
                };
                if !is_plain(item) {
                    wrong.push(format!("`{key}`: `{name}` is a copy or a form of another item: name that one"));
                    continue;
                }
                let Some(slot) = armour_sets::SLOTS.into_iter().find(|&slot| dictionary.fits(item.dict_id, slot)) else {
                    wrong.push(format!("`{key}`: `{name}` is worn in no slot of a set"));
                    continue;
                };
                if pieces.iter().any(|piece| piece.slot == slot) {
                    wrong.push(format!("`{key}`: `{name}` is its second piece of slot {slot}: no kit wears both"));
                }
                if sets.iter().any(|set| set.pieces.iter().any(|piece| piece.dict_id == item.dict_id))
                    || pieces.iter().any(|piece| piece.dict_id == item.dict_id)
                {
                    wrong.push(format!("`{key}`: `{name}` is a piece twice"));
                }
                pieces.push(Piece { dict_id: item.dict_id, slot });
            }
            if pieces.len() != row.pieces.len() {
                continue;
            }
            let mut levels: Vec<u8> = pieces.iter().filter_map(|piece| level_of(piece.dict_id)).collect();
            levels.sort_unstable();
            levels.dedup();
            if levels.len() != 1 {
                wrong.push(format!("`{key}`: its pieces are of item levels {levels:?}, not of one"));
            }
            // The pieces "Equip whole set" puts on: all of one set there, and all of that set.
            match equipped.get(&pieces[0].dict_id) {
                None => wrong.push(format!("`{key}`: \"Equip whole set\" knows no set of `{}`", row.pieces[0])),
                Some(set) => {
                    let mut theirs: Vec<u16> =
                        equipped.iter().filter(|(_, of)| *of == set).map(|(&dict_id, _)| dict_id).collect();
                    let mut ours: Vec<u16> = pieces.iter().map(|piece| piece.dict_id).collect();
                    theirs.sort_unstable();
                    ours.sort_unstable();
                    if theirs != ours {
                        let names = |ids: &[u16]| -> Vec<&str> {
                            ids.iter().filter_map(|&id| dictionary.item(id)).map(|item| item.name.as_str()).collect()
                        };
                        wrong.push(format!(
                            "`{key}`: its pieces are {:?}, \"Equip whole set\" puts on {:?}",
                            names(&ours),
                            names(&theirs)
                        ));
                    }
                }
            }
            let mut modifiers = Vec::new();
            for &id in &row.bonus {
                let Some(modification) = modifications.modification(id) else {
                    wrong.push(format!("`{key}`: no modification {id}"));
                    continue;
                };
                if row.bonus.iter().filter(|&&other| other == id).count() > 1 {
                    wrong.push(format!("`{key}`: modification {id} twice"));
                }
                let added = match modification.modifiers.as_slice() {
                    [modifier] if modifier.kind == MODIFIER_ADD => {
                        player_modifier(&modifier.path).filter(|index| !REFUSED.contains(index))
                    }
                    _ => None,
                };
                match added {
                    Some(index) => modifiers.push((index, modification.modifiers[0].value)),
                    None => {
                        let changes: Vec<String> = modification
                            .modifiers
                            .iter()
                            .map(|modifier| format!("`{}` (type {})", modifier.path, modifier.kind))
                            .collect();
                        wrong.push(format!(
                            "`{key}`: modification {id} changes {}: a bonus is a plain add to one of the game's \
                             player modifiers, and none that opens a slot or holds a tree's ranks",
                            changes.join(", ")
                        ));
                    }
                }
            }
            sets.push(BonusSet {
                key: key.clone(),
                name_key: row.name.clone(),
                pieces,
                bonus: row.bonus.clone(),
                modifiers,
            });
        }
        if !wrong.is_empty() {
            wrong.dedup();
            return Err(wrong);
        }
        let mut members = BTreeMap::new();
        for item in &dictionary.items {
            let plain = armour_sets::plain(dictionary, item).dict_id;
            let of = sets.iter().enumerate().find_map(|(set, of)| {
                let piece = of.pieces.iter().position(|piece| piece.dict_id == plain)?;
                Some((set, piece))
            });
            if let Some(at) = of {
                members.insert(item.dict_id, at);
            }
        }
        Ok(Self { sets, members })
    }

    /// The sets of `files` ([`PATH`] held to their dictionary, items, modifications and English
    /// texts), or why they are none.
    pub fn of_files<F: GameFiles + ?Sized>(files: &F) -> Result<Self, GameDataError> {
        let needed = |path: &str| files.file(path).ok_or_else(|| GameDataError(format!("no {path}")));
        let at = |path: &str, cause: String| GameDataError(format!("{path}: {cause}"));
        let dictionary =
            Dictionary::parse(needed(dictionary::PATH)?).map_err(|cause| at(dictionary::PATH, cause.0))?;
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
        Self::resolve(&table, &dictionary, &params, &modifications, &english).map_err(refused)
    }

    /// The sets of the game's files ([`game_data::shared`]), read when first used; `srp` reads
    /// and checks them at start ([`super::tables::check`]).
    pub fn shared() -> &'static Self {
        static SHARED: OnceLock<SetBonuses> = OnceLock::new();
        SHARED.get_or_init(|| {
            let table = SetsTable::parse(game_data::file(PATH)).unwrap_or_else(|why| panic!("{why}"));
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
    pub fn sets(&self) -> &[BonusSet] {
        &self.sets
    }

    /// The set `dict_id` counts for and its piece there ([`BonusSet::pieces`]): the piece
    /// itself, a copy or another form of it.
    pub fn piece(&self, dict_id: u16) -> Option<(&BonusSet, Piece)> {
        let &(set, piece) = self.members.get(&dict_id)?;
        Some((&self.sets[set], self.sets[set].pieces[piece]))
    }

    /// The set a kit that wears the items `worn` (their `dict_id`s) wears whole: every piece of
    /// it, each itself, a copy or another form. No two sets can be whole at once (a slot has one
    /// item, a piece is of one set).
    pub fn whole(&self, worn: impl IntoIterator<Item = u16>) -> Option<&BonusSet> {
        let mut found: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for dict_id in worn {
            if let Some(&(set, piece)) = self.members.get(&dict_id) {
                let pieces = found.entry(set).or_default();
                if !pieces.contains(&piece) {
                    pieces.push(piece);
                }
            }
        }
        found
            .into_iter()
            .find(|(set, pieces)| pieces.len() == self.sets[*set].pieces.len())
            .map(|(set, _)| &self.sets[set])
    }

    /// `modifiers` with the bonus of the set `worn` wears whole ([`Self::whole`]), if any.
    pub fn add_to(&self, worn: impl IntoIterator<Item = u16>, modifiers: &mut [f32; MODIFIERS]) {
        if let Some(set) = self.whole(worn) {
            set.add_to(modifiers);
        }
    }
}

/// Whether `item` is no copy and no other form of another item.
fn is_plain(item: &dictionary::Item) -> bool {
    item.like.is_none() && item.form_of.is_none()
}

/// The player modifier a modification's `path` is the key of (`parameters/<name>_modifier`, one
/// of [`skills::MODIFIER_NAMES`]): an item's value there is what a kit's block holds.
fn player_modifier(path: &str) -> Option<usize> {
    skills::modifier_index(path.strip_prefix("parameters/")?)
}

/// The error for a table the data refuses.
pub(super) fn refused(wrong: Vec<String>) -> GameDataError {
    GameDataError(format!("{PATH}: {}. Change scripts/content-edit/sets.tsv", wrong.join("; ")))
}

#[cfg(test)]
mod tests;
