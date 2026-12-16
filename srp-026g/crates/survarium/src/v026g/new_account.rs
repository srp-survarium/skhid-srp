//! What a new account is given at its first sign-in, the game data's
//! table ([`PATH`], made by `scripts/content-edit/new-account.tsv`; its
//! header says each key): [`NewAccount`], which `session::v026g::tutorial`
//! gives (`docs/notes/no-tutorial.md`). [`super::tables::check`] parses it
//! and [`super::game_data::init`] checks it against the data
//! ([`NewAccount::check`]), so that `srp` and `srp-check-game-data` refuse
//! data without it, or with a grant it cannot give.

use std::sync::OnceLock;

use binary_config_parser::tree::ConfigValue;

use super::dictionary::{CAMOUFLAGE_CATEGORY, Dictionary};
use super::game_data;
use super::loadouts::{self, KitLayout, Loadout, POCKET_SLOTS};
use super::lobby::limits::{KIT_SLOTS, KITS};
use super::lobby::rooms::PRESET_COUNT;
use super::modifications::{self, MAX_RANK, Modifications};
use super::quests::FACTIONS;
use super::skills::{MODIFIERS, SkillsTree};

/// Its path in the game's files.
pub const PATH: &str = "gameplay/srp/new_account.options";

/// An item worn in a kit, `(slot, item)`: the item by its `items_dict` name.
pub type Worn = (u8, String);

/// A faction whose quests the lobby shows ([`FACTIONS`]): the one a new
/// account takes quests from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestFaction(u8);

impl QuestFaction {
    pub fn id(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for QuestFaction {
    type Error = u8;

    fn try_from(id: u8) -> Result<Self, u8> {
        if FACTIONS.contains(&id) {
            Ok(Self(id))
        } else {
            Err(id)
        }
    }
}

/// What a preset's three kits wear (`preset_<n>` of [`PATH`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    /// What each kit wears: one item, worn by all of them; none: nothing
    /// every kit wears.
    pub all_kits: Vec<Worn>,
    /// What each kit wears more, kit by kit: its weapons and their ammo.
    pub kits: [Vec<Worn>; KITS],
    /// The units of a pocket: each pocket's item has what a pocket of so
    /// many units holds of it ([`Self::pocket_units_of`]).
    pub pocket_units: u32,
}

impl Preset {
    /// The units of `dict_id` a pocket of the preset holds: its
    /// [`Self::pocket_units`], fewer of an item that takes more of a pocket
    /// (one booster, which fills a pocket alone).
    pub fn pocket_units_of(&self, dict_id: u16) -> u32 {
        loadouts::pocket_share(dict_id).units_in(self.pocket_units)
    }

    /// What kit `kit` (0 on) wears: [`Self::all_kits`], then its own.
    pub fn kit(&self, kit: usize) -> impl Iterator<Item = (u8, &str)> {
        self.all_kits
            .iter()
            .chain(&self.kits[kit])
            .map(|(slot, name)| (*slot, name.as_str()))
    }

    /// What its kits wear, kit by kit.
    fn worn(&self) -> impl Iterator<Item = &str> {
        (0..KITS).flat_map(|kit| self.kit(kit).map(|(_, name)| name))
    }
}

/// What a new account is given ([`PATH`]): [`shared`]. Its items are
/// names; that the game data has each, that it fits its slot and that the
/// pockets take what they are given is [`Self::check`]'s, at start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewAccount {
    /// The level it starts at, one point short of the next.
    pub level: u8,
    /// `(skill id, points)`, each with points; the tree allows them at
    /// [`Self::level`] ([`Self::check`]).
    pub skills: Vec<(u16, u8)>,
    /// Its money, silver (gold is gone, the owner's of 2026-11-08).
    pub silver: u32,
    /// The rounds it owns of every ammo.
    pub rounds: u32,
    /// The faction it takes quests from, at [`Self::reputation_level`].
    pub faction: QuestFaction,
    pub reputation_level: u8,
    /// What it owns besides the kits, `(item, units)`: units of a stack,
    /// else that many items. The kits' pockets take theirs from these
    /// stacks.
    pub own: Vec<(String, u32)>,
    /// Preset 1 (`preset_1`): the kits, the active preset.
    pub active: Preset,
    /// Presets 2 on (`preset_2`, ...), in order: kept with the account,
    /// put on when the player chooses one (`session::v026g::presets`).
    pub saved: Vec<Preset>,
    /// Modifications of their own the items it is given have, worn or
    /// owned, `(item, modification)`: an item of several, a row each.
    pub modifications: Vec<(String, u32)>,
    /// The camouflages items it is given wear, `(item, camouflage)`: it
    /// owns one of each camouflage, worn in its camouflage slot by every
    /// item of that name it is given (a piece's own look, the owner's of
    /// 2026-12-07: the Keeper of the Sun's on the plain Keeper vest and
    /// trousers).
    pub camouflages: Vec<(String, String)>,
}

impl NewAccount {
    /// The grant of `config` ([`PATH`]); a key missing or unknown, a value
    /// that is not of its key, a preset after one missing, or a faction
    /// whose quests the lobby does not show, is an error naming it.
    pub fn parse(config: &[u8]) -> Result<Self, String> {
        let root = ConfigValue::parse(config).map_err(|cause| format!("{PATH}: {}", cause.0))?;
        let ConfigValue::Named(entries) = &root else {
            return Err(format!("{PATH}: not a table of keys"));
        };
        let at = |key: &str| root.get(key).ok_or_else(|| format!("{PATH}: no `{key}`"));
        fn number<T: TryFrom<i32>>(key: &str, value: &ConfigValue) -> Result<T, String> {
            match value {
                ConfigValue::Integer(n) => {
                    T::try_from(*n).map_err(|_| format!("{PATH}: `{key}` is {n}, out of range"))
                }
                other => Err(format!("{PATH}: `{key}` is {other:?}, not a whole number")),
            }
        }
        fn table<'a>(
            key: &str,
            value: &'a ConfigValue,
        ) -> Result<&'a [(String, ConfigValue)], String> {
            match value {
                ConfigValue::Named(entries) => Ok(entries),
                other => Err(format!("{PATH}: `{key}` is {other:?}, not a table")),
            }
        }
        fn text(key: &str, value: &ConfigValue) -> Result<String, String> {
            match value {
                ConfigValue::String(text) => Ok(text.clone()),
                other => Err(format!("{PATH}: `{key}` is {other:?}, not an item's name")),
            }
        }
        let worn = |key: &str, value: &ConfigValue| -> Result<Vec<Worn>, String> {
            table(key, value)?
                .iter()
                .map(|(slot, item)| {
                    let at = format!("{key}/{slot}");
                    let slot = slot
                        .parse::<u8>()
                        .ok()
                        .filter(|&slot| usize::from(slot) < KIT_SLOTS)
                        .ok_or_else(|| format!("{PATH}: `{at}`: no slot of a kit"))?;
                    Ok((slot, text(&at, item)?))
                })
                .collect()
        };
        let preset = |key: &str, value: &ConfigValue| -> Result<Preset, String> {
            let mut all_kits = Vec::new();
            let mut pocket_units = None;
            let mut kits: [Vec<Worn>; KITS] = Default::default();
            for (name, value) in table(key, value)? {
                let at = format!("{key}/{name}");
                let kit = name
                    .strip_prefix("kit_")
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|n| (1..=KITS).contains(n));
                match (name.as_str(), kit) {
                    (_, Some(n)) => kits[n - 1] = worn(&at, value)?,
                    ("all_kits", None) => all_kits = worn(&at, value)?,
                    ("pocket_units", None) => pocket_units = Some(number(&at, value)?),
                    _ => return Err(format!("{PATH}: `{at}` is no key of it")),
                }
            }
            Ok(Preset {
                all_kits,
                kits,
                pocket_units: pocket_units
                    .ok_or_else(|| format!("{PATH}: no `{key}/pocket_units`"))?,
            })
        };
        // `preset_<n>`, 1 to PRESET_COUNT.
        let mut presets: Vec<(u8, Preset)> = Vec::new();
        for (key, value) in entries {
            let number = key
                .strip_prefix("preset_")
                .and_then(|n| n.parse::<u8>().ok())
                .filter(|n| (1..=PRESET_COUNT).contains(n));
            match (key.as_str(), number) {
                (_, Some(n)) => presets.push((n, preset(key, value)?)),
                (
                    "level" | "skills" | "silver" | "rounds" | "faction" | "reputation_level"
                    | "own" | "own_modifications" | "camouflages",
                    None,
                ) => {}
                _ => return Err(format!("{PATH}: `{key}` is no key of it")),
            }
        }
        presets.sort_by_key(|(n, _)| *n);
        if let Some(gap) = (1..).zip(&presets).find(|(n, (at, _))| n != at) {
            return Err(format!("{PATH}: no `preset_{}`", gap.0));
        }
        let mut presets = presets.into_iter().map(|(_, preset)| preset);
        let active = presets
            .next()
            .ok_or_else(|| format!("{PATH}: no `preset_1`"))?;
        let num = |key: &str| at(key).and_then(|value| number::<u32>(key, value));
        let byte = |key: &str| at(key).and_then(|value| number::<u8>(key, value));
        let skills = table("skills", at("skills")?)?
            .iter()
            .map(|(id, points)| {
                let at = format!("skills/{id}");
                let id = id
                    .parse::<u16>()
                    .map_err(|_| format!("{PATH}: `{at}`: not a skill's id"))?;
                match number::<u8>(&at, points)? {
                    0 => Err(format!("{PATH}: `{at}` is 0: leave it out")),
                    points => Ok((id, points)),
                }
            })
            .collect::<Result<_, String>>()?;
        let by_item = |key: &str| -> Result<Vec<(String, u32)>, String> {
            table(key, at(key)?)?
                .iter()
                .map(|(item, value)| Ok((item.clone(), number(&format!("{key}/{item}"), value)?)))
                .collect()
        };
        Ok(Self {
            level: byte("level")?,
            skills,
            silver: num("silver")?,
            rounds: num("rounds")?,
            faction: QuestFaction::try_from(byte("faction")?).map_err(|id| {
                format!(
                    "{PATH}: `faction` is {id}, not one whose quests the lobby shows ({FACTIONS:?})"
                )
            })?,
            reputation_level: byte("reputation_level")?,
            own: by_item("own")?,
            active,
            saved: presets.collect(),
            modifications: table("own_modifications", at("own_modifications")?)?
                .iter()
                .map(|(item, ids)| {
                    let key = format!("own_modifications/{item}");
                    let ConfigValue::Indexed(ids) = ids else {
                        return Err(format!("{PATH}: `{key}` is {ids:?}, not a list of ids"));
                    };
                    ids.iter()
                        .enumerate()
                        .map(|(i, id)| Ok((item.clone(), number(&format!("{key}[{i}]"), id)?)))
                        .collect::<Result<Vec<_>, String>>()
                })
                .collect::<Result<Vec<_>, String>>()?
                .concat(),
            camouflages: table("camouflages", at("camouflages")?)?
                .iter()
                .map(|(item, camouflage)| Ok((item.clone(), text(&format!("camouflages/{item}"), camouflage)?)))
                .collect::<Result<_, String>>()?,
        })
    }

    /// Its presets, preset 1 (the active one) first.
    pub fn presets(&self) -> impl Iterator<Item = &Preset> {
        std::iter::once(&self.active).chain(&self.saved)
    }

    /// Whether it is given an item of `name`, worn or owned.
    fn given(&self, name: &str) -> bool {
        self.own.iter().any(|(own, _)| own == name) || self.presets().flat_map(Preset::worn).any(|worn| worn == name)
    }

    /// The modifications of its own the grant gives `name`.
    pub fn modifications_of<'a>(&'a self, name: &'a str) -> impl Iterator<Item = u32> + 'a {
        self.modifications
            .iter()
            .filter(move |(item, _)| item == name)
            .map(|&(_, id)| id)
    }

    /// What of the grant `dictionary`, `modifications` and `skills` lack or
    /// do not take, each in a line: skills the tree does not allow at the
    /// level; an item; a slot it does not fit; a pocket the kit does not
    /// open (its worn items' modifications, their defaults and the grant's),
    /// that takes fewer units, or whose item is not owned with as many; a
    /// modification, of a type its item does not take, on a stack or on an
    /// item it is not given (worn or owned), or more than [`MAX_RANK`] on an
    /// item with those it comes with; a camouflage its item does not take
    /// (no `camo_available`, another item's own) or on an item it is not
    /// given; the faction's level.
    pub fn check(
        &self,
        dictionary: &Dictionary,
        modifications: &Modifications,
        skills: &SkillsTree,
    ) -> Vec<String> {
        let mut wrong: Vec<String> = Vec::new();
        let mut names: Vec<&str> = self.own.iter().map(|(name, _)| name.as_str()).collect();
        names.extend(self.presets().flat_map(Preset::worn));
        names.extend(self.modifications.iter().map(|(name, _)| name.as_str()));
        names.extend(
            self.camouflages
                .iter()
                .flat_map(|(item, camouflage)| [item.as_str(), camouflage.as_str()]),
        );
        for name in names {
            let line = format!("no item `{name}`");
            if dictionary.item_named(name).is_none() && !wrong.contains(&line) {
                wrong.push(line);
            }
        }
        if !wrong.is_empty() {
            return wrong;
        }
        for (number, preset) in (1..).zip(self.presets()) {
            for kit in 0..KITS {
                let at = format!("preset {number} kit {}", kit + 1);
                let loadout = match Loadout::from_names(dictionary, preset.kit(kit)) {
                    Ok(loadout) => loadout,
                    Err(why) => {
                        wrong.push(format!("{at}: {}", why.0));
                        continue;
                    }
                };
                // Each item with the grant's modifications of it (`from_names` keeps the order).
                let worn = loadout.items.iter().zip(preset.kit(kit)).map(|(item, (_, name))| {
                    (item.dict_id, self.modifications_of(name).map(|id| (id, false)))
                });
                let layout = KitLayout::of_kit(worn, &[0.0; MODIFIERS]);
                let (count, size) = (layout.pockets(), layout.pocket_size());
                for item in loadout
                    .items
                    .iter()
                    .filter(|item| POCKET_SLOTS.contains(&item.slot))
                {
                    let name = dictionary
                        .item(item.dict_id)
                        .map_or("?", |item| item.name.as_str());
                    let open = POCKET_SLOTS[..count as usize].contains(&item.slot);
                    let takes = loadouts::pocket_share(item.dict_id).units_in(size);
                    let asked = preset.pocket_units_of(item.dict_id);
                    if !open || asked > takes {
                        wrong.push(format!(
                            "{at}: slot {}: the gear opens {count} pockets of {size} units, \
                             {asked} of `{name}` asked",
                            item.slot,
                        ));
                    }
                    let owned = self
                        .own
                        .iter()
                        .find(|(own, _)| own == name)
                        .map_or(0, |&(_, units)| units);
                    if owned < asked {
                        wrong.push(format!(
                            "{at}: slot {}: {asked} of `{name}` asked, {owned} owned (`own/{name}`)",
                            item.slot
                        ));
                    }
                }
            }
        }
        for (name, id) in &self.modifications {
            let item = dictionary.item_named(name).expect("checked above");
            // Of a type the item takes; beside a default of that type too
            // (the owner's choice of 2026-11-02).
            let takes = modifications.modification(*id).is_some_and(|row| {
                modifications::item_mods(item.dict_id)
                    .is_some_and(|mods| mods.modifications & 1 << row.kind != 0)
            });
            if modifications.modification(*id).is_none() {
                wrong.push(format!("no modification {id}"));
            } else if !takes || item.is_stack {
                wrong.push(format!("modification {id} is none `{name}` takes"));
            }
            if !self.given(name) {
                wrong.push(format!(
                    "modification {id} of `{name}`, which it is not given"
                ));
            }
        }
        for (name, camouflage) in &self.camouflages {
            let item = dictionary.item_named(name).expect("checked above");
            let look = dictionary.item_named(camouflage).expect("checked above");
            let takes = modifications::item_mods(item.dict_id)
                .is_some_and(|mods| dictionary.own_camouflages.goes_on(look.dict_id, item.dict_id, mods.camo));
            if look.category != CAMOUFLAGE_CATEGORY {
                wrong.push(format!("`{camouflage}` is no camouflage"));
            } else if !takes {
                wrong.push(format!("camouflage `{camouflage}` is none `{name}` takes"));
            }
            if !self.given(name) {
                wrong.push(format!("camouflage `{camouflage}` of `{name}`, which it is not given"));
            }
        }
        // With those it comes with, an item holds at most MAX_RANK.
        let mut named: Vec<&str> = self.modifications.iter().map(|(n, _)| n.as_str()).collect();
        named.sort_unstable();
        named.dedup();
        for name in named {
            let item = dictionary.item_named(name).expect("checked above");
            let own = self.modifications_of(name).count();
            if item.start.len() + own > MAX_RANK {
                wrong.push(format!(
                    "`{name}`: {own} modifications of its own and the {} it comes with, more \
                     than {MAX_RANK}",
                    item.start.len()
                ));
            }
        }
        let level = dictionary
            .factions
            .iter()
            .find(|faction| faction.id == self.faction.id())
            .and_then(|faction| faction.levels.get(usize::from(self.reputation_level)));
        if level.is_none() {
            wrong.push(format!(
                "no faction {} with a reputation level {}",
                self.faction.id(),
                self.reputation_level
            ));
        }
        if let Err(why) = skills.validate(self.level, &self.skills) {
            wrong.push(format!("level {}: {why}", self.level));
        }
        wrong
    }
}

/// The grant of the game's files ([`game_data::shared`]), read when first
/// used; `srp` reads and checks it at start ([`check_data`]).
pub fn shared() -> &'static NewAccount {
    static GRANT: OnceLock<NewAccount> = OnceLock::new();
    GRANT.get_or_init(|| {
        NewAccount::parse(game_data::file(PATH)).unwrap_or_else(|why| panic!("{why}"))
    })
}

/// [`NewAccount::check`] of the grant of this process's data, as
/// [`super::game_data::init`] runs it; an error names each problem. Not in
/// [`super::tables::check`]: the test data predates items the grant names
/// (the Keeper of the Sun, the Novice's backpack, the Saiga-12...).
pub fn check_data(data: &game_data::GameData) -> Result<(), game_data::GameDataError> {
    let wrong = shared().check(
        Dictionary::shared(),
        Modifications::shared(),
        SkillsTree::shared(),
    );
    if wrong.is_empty() {
        return Ok(());
    }
    Err(game_data::GameDataError(format!(
        "{}: {PATH}: {}. Build the data with every patch released (srp-game-data build), or \
         change scripts/content-edit/new-account.tsv",
        data.origin,
        wrong.join(", ")
    )))
}

#[cfg(test)]
mod tests;
