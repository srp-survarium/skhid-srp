//! What changes a 0.26g item: its modifications and defects, the upgrade
//! ("craft") and modification change ("reroll") prices and chances
//! (`docs/notes/data.md` "Durability, repair and modding").
//!
//! The game's own files, embedded as they are in 0.26g's `resources.db`:
//!
//! - `gameplay/items/modifications/modifications.options`: 158
//!   `modifications`, 20 `defects` and 3 `defect_slots` (not read: no item
//!   gets a defect, as nothing wears);
//! - `gameplay/items/craft/craft.options`: prices by item level (its
//!   chances are not read: an upgrade always succeeds);
//! - `gameplay/items/reroll/reroll.options`: prices by item level (its
//!   multiplier is not used: every change costs the same);
//!
//! and, from every item's config, what each item may carry ([`ItemMods`]:
//! `available_modifications_mask`, `available_defects_mask`,
//! `camo_available`, `decal_available`). All of them are the players' own
//! files ([`super::game_data`]).
//!
//! **What the client knows of this** (0.26g exe, PROVEN by its strings and
//! readers): each modification's and defect's `id`, `modifiers`, `ui_desc`,
//! `lobby_info`, and a defect's three `fix_*` values (loader 0x2C9E31..;
//! tables at dictionary +0x140 modifications, +0x148 defects, 0x2C a row),
//! and the items' `default_modifications`. An item's modification on the
//! wire is `{id, state}`: **state 0 is a modification, anything else a
//! defect**, and the id is looked up in that table with no check for a
//! miss (0x229A98..0x229F3B: a NULL row is read at 0x229AC4). The lobby
//! shows state 1 as damage ("critical damages", `MessageRepair`), counts
//! the state 0 entries as the item's rank (`InventoryList.getItemRank`) and
//! lets only those be changed. The item's `default_modifications` are not
//! on the wire: the client adds them from the item's config.
//!
//! **What only the server knew**: `drop_weight`, `type_mask`,
//! `type_requirements_mask`, `required_modifications`, `defect_slots`, the
//! items' two masks, and all of the craft and reroll files (none of these
//! strings is in the exe; the craft tables reach the lobby in 0x9B and the
//! reroll prices in `83 46 06`). So every roll here is srp's reading of
//! that data:
//!
//! - A modification's `type_mask` has one character set: its **type**
//!   (1..=40 in the stock data; 41 srp's Artifact-master cooldown, 45 to 50
//!   srp's armour rolls, armour-bonuses-1.json, backpedal-speed-1.json,
//!   blast-protection-1.json and quiet-steps-1.json), five
//!   strengths of a type sharing it with `drop_weight` 10, 8, 6.4, 5.12,
//!   4.096 in the stock data; three in srp's since 2026-12-04, its three
//!   highest distinct values at 10, 8, 6.4 (three-grades-1.json,
//!   [`super::retired_rolls::REMOVED`]). An item may get the types its
//!   `available_modifications_mask` names; the item's mask is one character
//!   shorter, its character `j` standing for type `j + 1` [PROVEN by the
//!   data: only so do bolt-action rifles get "chamber a round" and automatic
//!   ones the rate of fire, and the same shift makes the defects' masks
//!   agree]. Types with a `drop_weight` of 0 (pockets, artefact slots, ammo
//!   bags, the boosters' and premium items' bonuses) are only ever
//!   `default_modifications`; in srp's data one ammo bag (1050, type 17)
//!   rolls on body armour and on backpacks without bags of their own, a
//!   single strength (the owner, 2026-12-06 and 2026-12-19;
//!   `docs/notes/built-in-bonuses.md`), and the premium items' pay bonuses
//!   roll, a single strength each (types 35 to 40, the owner, 2026-12-07):
//!   silver (1230) on guns, experience (1240) and reputation with the
//!   piece's faction (1250..=1280) on body armour and trousers.
//! - [srp] An item rolls no type it comes with built in, but a modification
//!   whose row has `srp_stacks_with_built_in` (the one ammo bag, the owner,
//!   2026-12-06: "ammo +1 should be rollable on items which have builtin
//!   ammo"): a roll gives it beside the item's own of that type, and the two
//!   add up as any two modifications of one key ([`Modifications::candidates`]).
//! - An item holds one modification of a type at most [LIKELY: the types
//!   are the lobby's rows], and three in all (the lobby's rank 3,
//!   `st_craft_message_modifers_count`).
//! - A roll picks among the modifications of the allowed types the item
//!   does not hold, by `drop_weight` [LIKELY: the name, and 0.21d's drops
//!   used the same key so]. Reliability (types 10 and 32, which changed only
//!   wear) is gone from srp's data and from every item's mask (the owner,
//!   2026-12-04; [`super::retired_rolls::REMOVED_KINDS`]).
//! - `type_requirements_mask` equals `type_mask` in every row; it is not
//!   used.
//! - A defect needs its type in the item's `available_defects_mask` and,
//!   when it has `required_modifications: [low, high]`, a modification of
//!   the item (a default one counts) with an id in that range [LIKELY: the
//!   three such defects take a pocket, an artefact slot or an ammo bag away
//!   and name the ids of the modifications that give one].
//! - `defect_slots`: three slots, `condition: [0.9, 0]`, `[0.5, 0]`,
//!   `[0.1, 0]` and `probability: [0.1, 0.5]`, `[0.3, 0.7]`, `[0.5, 1]`
//!   [LIKELY: slot `n` opens under its first condition]. srp rolls no
//!   defect: items wear nothing and nothing repairs them (the owner,
//!   2026-11-08). The defect rows are read for what the client knows of
//!   them ([`Modifications::is_known`]).
//! - A modifier's `type` 0 sets the key, 1 adds its value and 2 multiplies by
//!   `max(0, 1 + sum)` of all the item's changes to that key, once
//!   ([`apply`]; PROVEN, 0x357F10 / 0x357F80 / 0x358010: armour and slot
//!   counts are type 1 with absolute steps, damage, weight and wear type 2
//!   with small fractions).

use binary_config_parser::tree::{ConfigError, ConfigValue};

use super::dictionary::{Dictionary, OwnCamouflages};
use super::drops::Rng;
use super::game_data::{GameDataError, GameFiles};
use super::item_params::item_params;
use super::prices::GOLD_IN_SILVER;
use super::scopes::SCOPE_SLOT;
use super::weapon_kit::{GRIP_SLOT, MUZZLE_SLOT, SECOND_SIGHT_SLOT};
use super::weapon_modules::{Kind, Modules};

/// The paths of the three files in the archive.
pub const MODIFICATIONS_PATH: &str = "gameplay/items/modifications/modifications.options";
pub const CRAFT_PATH: &str = "gameplay/items/craft/craft.options";
pub const REROLL_PATH: &str = "gameplay/items/reroll/reroll.options";

/// The modifications of its own an item holds at most: the lobby's highest
/// rank (`MessageCraftItem`: "rank >= 3" is refused).
pub const MAX_RANK: usize = 3;
/// The item levels the craft and reroll price tables have.
pub const PRICE_LEVELS: usize = 16;
/// The modifications a reroll offers at most (`83 46 07`).
pub const REROLL_CHOICES: usize = 3;

/// What a reroll offers in place of a modification: one to
/// [`REROLL_CHOICES`] modifications, none twice, in the order shown (a
/// choice is its place, `46 08`). Fewer than three when the item's rules
/// allow no more (an item that holds every type it rolls is offered the
/// other grades of the replaced one's type alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RerollChoices {
    ids: [u32; REROLL_CHOICES],
    len: usize,
}

impl RerollChoices {
    /// `ids` as an offer: `None` for none, more than [`REROLL_CHOICES`] or
    /// one twice.
    pub fn new(ids: &[u32]) -> Option<Self> {
        let distinct = ids.iter().enumerate().all(|(at, id)| !ids[..at].contains(id));
        if ids.is_empty() || ids.len() > REROLL_CHOICES || !distinct {
            return None;
        }
        let mut choices = Self {
            ids: [0; REROLL_CHOICES],
            len: ids.len(),
        };
        choices.ids[..ids.len()].copy_from_slice(ids);
        Some(choices)
    }

    /// The offered ones, in their places.
    pub fn ids(&self) -> &[u32] {
        &self.ids[..self.len]
    }

    /// The one at place `place`.
    pub fn get(&self, place: usize) -> Option<u32> {
        self.ids().get(place).copied()
    }
}

/// The upgrade slots of an item: decals in 0 and 1 (the lobby shows two
/// for `decal_available`, 0x28779F; a weapon's, [`WEAPON_DECAL_SLOTS`]), the camouflage in 3
/// (`DragRegion.as`: `relocate_upgrade_item(item, camo, 3)`).
pub const DECAL_SLOTS: [u8; 2] = [0, 1];
/// [srp] A weapon's two decal slots, as armour's: a weapon holds up to six
/// upgrades in logical slots (decals 0 and 1, camouflage 2, scope 3, muzzle
/// 4, grip 5, [`super::weapon_kit`]), which go to the client packed into at
/// most three records (the client keeps three an item, `limits::UPGRADES`;
/// client patch 68 reads the kit). Patch 47 bakes both decals.
pub const WEAPON_DECAL_SLOTS: [u8; 2] = [0, 1];
/// [srp] A helmet's one decal slot (the owner, 2026-12-17: "a single decal on
/// helmet"; `docs/notes/helmet-decals.md`). The lobby shows one
/// (`UpgradeWindow.as`, `HELMET_DECALS`).
pub const HELMET_DECAL_SLOTS: [u8; 1] = [0];
pub const CAMO_SLOT: u8 = 3;
/// [srp] The camouflage's slot on a weapon (one whose config has
/// `camo_available`, `srp-026g/scripts/weapon-camo`): 2, since a weapon's 3
/// holds its scope ([`SCOPE_SLOT`]). The client keeps a record whatever its
/// slot; a weapon wears every upgrade's modification (0x2F14C0), and patch
/// 44 bakes the camouflage it names.
pub const WEAPON_CAMO_SLOT: u8 = 2;

/// The slot a camouflage goes into on an item of type `kind`
/// ([`ItemParams::kind`](super::item_params::ItemParams::kind)): a weapon's
/// (`wpn_*`) [`WEAPON_CAMO_SLOT`], any other item's [`CAMO_SLOT`].
pub fn camo_slot(kind: &str) -> u8 {
    if is_weapon_kind(kind) {
        WEAPON_CAMO_SLOT
    } else {
        CAMO_SLOT
    }
}

/// The decal slots of an item of type `kind` whose config has
/// `decal_available`: a helmet's (`arm_hlmt`) [`HELMET_DECAL_SLOTS`], a
/// weapon's [`WEAPON_DECAL_SLOTS`], any other item's [`DECAL_SLOTS`].
pub fn decal_slots(kind: &str) -> &'static [u8] {
    if kind == "arm_hlmt" {
        &HELMET_DECAL_SLOTS
    } else if is_weapon_kind(kind) {
        &WEAPON_DECAL_SLOTS
    } else {
        &DECAL_SLOTS
    }
}

/// An item of type `kind` is a weapon (`wpn_*`): its camouflage is in
/// [`WEAPON_CAMO_SLOT`], and the lobby builds it again with a decal's new
/// place only from the account the server sends after `46 05` (patch 47).
pub fn is_weapon_kind(kind: &str) -> bool {
    kind.starts_with("wpn_")
}

/// What an item may be modified with, from its config ([`all_item_mods`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemMods {
    pub dict_id: u16,
    /// Bit `t`: modifications of type `t` may be on the item.
    pub modifications: u64,
    /// Bit `t`: defects of type `t` may be on the item.
    pub defects: u32,
    /// The item takes a camouflage / decals.
    pub camo: bool,
    pub decal: bool,
}

/// One change a modification makes to the item's config.
#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    /// Where in the item's config, e.g. `parameters/bullet_damage`.
    pub path: String,
    pub value: f32,
    /// The client's `type` ([`apply`]): 0 sets, 1 adds, 2 multiplies by
    /// `max(0, 1 + sum)`. PROVEN, 0x357F10 / 0x357F80 / 0x358010.
    pub kind: u8,
}

/// A modifier sets the config value to the last of its values.
pub const MODIFIER_SET: u8 = 0;
/// A modifier adds to the config value.
pub const MODIFIER_ADD: u8 = 1;
/// A modifier multiplies the config value by `1 + value`.
pub const MODIFIER_MULTIPLY: u8 = 2;

/// An item config value `base` after the changes `modifiers` make to its key,
/// the way the client applies them (PROVEN, the per-key apply 0x3585D0..0x3586B0
/// reads the `type` of the first node and sums over all nodes of the key):
/// type 0 ([`MODIFIER_SET`], 0x357F10) gives the last value; type 1
/// ([`MODIFIER_ADD`], `apply_add_modifiers` 0x357F80) `base + sum`; type 2
/// ([`MODIFIER_MULTIPLY`], `apply_multiply_modifiers` 0x358010)
/// `base * max(0, 1 + sum)`. So several changes to one key add their values
/// first and take effect once, and nothing but the floor of 0 caps them. Types
/// that are mixed on one key are not handled by the client: the first one's
/// rule is the only one. No changes leave `base`.
pub fn apply(base: f32, modifiers: &[&Modifier]) -> f32 {
    let Some(first) = modifiers.first() else {
        return base;
    };
    let sum: f32 = modifiers.iter().map(|modifier| modifier.value).sum();
    match first.kind {
        MODIFIER_SET => modifiers.last().map_or(base, |modifier| modifier.value),
        MODIFIER_ADD => base + sum,
        MODIFIER_MULTIPLY => base * (1.0 + sum).max(0.0),
        _ => base,
    }
}

/// A row of `modifications`.
#[derive(Clone, Debug, PartialEq)]
pub struct Modification {
    pub id: u32,
    /// The character of `type_mask` that is set, 1..=63.
    pub kind: u8,
    pub drop_weight: f32,
    /// The localization key of its name (`ui_desc.name`).
    pub name: String,
    pub modifiers: Vec<Modifier>,
    /// `lobby_info`: what the lobby shows it changes, by its own names.
    pub lobby_info: Vec<(String, f32)>,
    /// What the lobby prints for it.
    pub shown: Shown,
    /// [srp] `srp_stacks_with_built_in`: a roll gives it to an item that comes
    /// with a modification of its type built in, beside that one (an ammo bag
    /// on a vest with ammo bags of its own); any other modification is not
    /// rolled onto such an item ([`Modifications::candidates`]).
    pub stacks_with_built_in: bool,
}

/// A modification's line in the lobby: `ui_desc.props_list`'s one row, a
/// property of [`super::ui_properties`] and the value printed beside it,
/// and its icon (`ui_desc.icon`, a cell of the lobby's `modifiers` atlas).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub property: u32,
    pub value: f32,
    pub icon: u32,
}

impl Modification {
    /// A roll may give it: it has a drop weight. Every roll (a drop, an
    /// upgrade, a reroll's offer) picks from [`Modifications::candidates`],
    /// which asks this.
    pub fn rolls(&self) -> bool {
        self.drop_weight > 0.0
    }

    /// It changes a match's pay, nothing of play: silver, experience or
    /// reputation ([`Modifications::bonuses`]).
    pub fn pays(&self) -> bool {
        self.modifiers.iter().any(|modifier| {
            matches!(
                modifier.path.as_str(),
                "parameters/money_bonus" | "parameters/experience_bonus" | "parameters/reputation_bonus"
            )
        })
    }
}

/// A row of `defects`.
#[derive(Clone, Debug, PartialEq)]
pub struct Defect {
    pub id: u32,
    /// The character of `type_mask` that is set, 1..=20.
    pub kind: u8,
    pub drop_weight: f32,
    pub name: String,
    /// `required_modifications`: the item must hold a modification with an
    /// id in `low..=high`.
    pub required_modifications: Option<(u32, u32)>,
    pub modifiers: Vec<Modifier>,
}

/// `craft.options`, in silver: gold is gone [the owner, 2026-11-08], and the
/// one upgrade left is the game's gold one (`craft_price_premium` times
/// [`GOLD_IN_SILVER`]; the silver table, `craft_price_general`, is not read).
/// [the owner, 2026-11-08: "make it 100% always"] An upgrade always adds a
/// modification, so the file's chances are not read either.
#[derive(Clone, Debug, PartialEq)]
pub struct Craft {
    /// Silver by the item's level.
    pub price: [u16; PRICE_LEVELS],
}

impl Craft {
    /// The price for an item of `item_level`. A level past the table costs
    /// the table's last.
    pub fn price(&self, item_level: u8) -> u32 {
        u32::from(self.price[usize::from(item_level).min(PRICE_LEVELS - 1)])
    }

    /// What 0x9B carries: the twelve chances as the lobby indexes them
    /// (`MessageCraftItem.updateCraftChance`: row = the difference in
    /// rank, then success and failure in silver, success and failure in
    /// gold), and the silver and gold price tables. The exe still reads
    /// the chances (the lobby movie no longer shows them): 100 % success in
    /// silver for every row, the rest 0; the gold prices are 0.
    pub fn tables(&self) -> ([f32; 12], [u16; PRICE_LEVELS], [u16; PRICE_LEVELS]) {
        let mut chances = [0.0; 12];
        for row in 0..3 {
            chances[row * 4] = 100.0;
        }
        (chances, self.price, [0; PRICE_LEVELS])
    }
}

/// `reroll.options`, in silver: `reroll_price_premium` times
/// [`GOLD_IN_SILVER`] (gold is gone [the owner, 2026-11-08]; the silver
/// table, `reroll_price_general`, is not read). Its
/// `reroll_modificator_multiplicator` (1.1) is not read either: [srp, the
/// owner's rule of 2026-10-25] every change costs the same
/// (`docs/notes/flat-reroll.md`).
#[derive(Clone, Debug, PartialEq)]
pub struct Reroll {
    pub price: [u16; PRICE_LEVELS],
}

impl Reroll {
    /// The price of a change of a modification on an item of `item_level`:
    /// the table's, however many changes the item had (the owner's rule of
    /// 2026-10-25).
    pub fn price(&self, item_level: u8) -> u32 {
        u32::from(self.price[usize::from(item_level).min(PRICE_LEVELS - 1)])
    }
}

/// What the modifications of the items a kit wears add to a match's pay
/// (`money_bonus`, `experience_bonus` and `reputation_bonus` of the item
/// configs, which only modifications 1230..=1280 change): fractions, 0.1 is
/// 10 % more.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bonuses {
    pub money: f32,
    pub experience: f32,
    /// By lobby faction, 1..=4 at index 0..=3.
    pub reputation: [f32; 4],
}

/// Magazine-specific timing and optional hand clips. The native reload
/// state and server prediction read the same modifier entries. Each pair
/// is [tactical, empty], with the second pair for a turned magazine.
#[derive(Clone, Debug, PartialEq)]
pub struct MagazineReload {
    pub factor: f32,
    pub hands: Option<[[String; 2]; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
struct WeaponPart {
    gun: u16,
    item: u16,
    reload: Option<MagazineReload>,
}

fn magazine_reload(row: &ConfigValue) -> Result<Option<MagazineReload>, ConfigError> {
    use ConfigValue::{Indexed, Integer, String as Text};

    let invalid = || ConfigError("invalid weapon part reload modifiers".into());
    let mut factor = None;
    let mut hands = [None; 8];
    for change in row.req("modifiers")?.children() {
        let Indexed(path) = change.req("path")? else { return Err(invalid()) };
        match path.as_slice() {
            [Text(section)] if section == "parameters" => {
                let Indexed(pair) = change.req("value")? else { return Err(invalid()) };
                let [Text(key), value] = pair.as_slice() else { return Err(invalid()) };
                if key != "srp_reload_factor" {
                    continue;
                }
                let value = value.as_f32().filter(|v| v.is_finite() && *v > 0.0).ok_or_else(invalid)?;
                if change.i32_at("type")? != 3 || factor.replace(value).is_some() {
                    return Err(invalid());
                }
            }
            [Text(states), Text(reload), Text(clips), Integer(index)]
                if states == "states" && reload == "reload" && clips == "user_animations" =>
            {
                let index = usize::try_from(*index).map_err(|_| invalid())?;
                let clip = change.str_at("value")?;
                let slot = hands.get_mut(index).ok_or_else(invalid)?;
                if change.i32_at("type")? != 0 || clip.is_empty() || slot.replace(clip).is_some() {
                    return Err(invalid());
                }
            }
            _ => {}
        }
    }
    let hands = match hands {
        [None, None, None, None, None, None, None, None] => None,
        [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f), Some(g), Some(h)]
            if [a, b, c, d] == [e, f, g, h] && factor.is_some() =>
        {
            Some([[a.into(), b.into()], [c.into(), d.into()]])
        }
        _ => return Err(invalid()),
    };
    Ok(factor.map(|factor| MagazineReload { factor, hands }))
}

/// Everything of the three files.
#[derive(Clone, Debug, PartialEq)]
pub struct Modifications {
    /// Wire-only modifiers. Excluded from rolls, rerolls, defects and rank.
    parts: std::collections::BTreeMap<u32, WeaponPart>,
    /// By `id`.
    pub modifications: Vec<Modification>,
    /// By `id`.
    pub defects: Vec<Defect>,
    pub craft: Craft,
    pub reroll: Reroll,
}

/// What an item has room for, as masks of types: those its mask takes, those
/// of its own modifications and those of the ones it comes with.
#[derive(Clone, Copy)]
struct Places {
    takes: u64,
    own: u64,
    built_in: u64,
}

impl Places {
    /// Whether `row` has a place: its type is one the item takes, none of the
    /// item's own is of it (one of a type among them), and none it comes with
    /// either, unless the row stacks with a built-in one
    /// ([`Modification::stacks_with_built_in`]).
    fn has(&self, row: &Modification) -> bool {
        let kind = 1 << row.kind;
        self.takes & kind != 0
            && self.own & kind == 0
            && (self.built_in & kind == 0 || row.stacks_with_built_in)
    }
}

fn number(value: &ConfigValue) -> Result<u32, ConfigError> {
    value
        .as_i32()
        .and_then(|number| u32::try_from(number).ok())
        .ok_or_else(|| ConfigError("a modifications number is not one".into()))
}

/// The one character of a mask that is set.
fn kind_of(row: &ConfigValue) -> Result<u8, ConfigError> {
    let mask = row.str_at("type_mask")?;
    let mut set = mask.bytes().enumerate().filter(|&(_, byte)| byte == b'1');
    match (set.next(), set.next()) {
        (Some((index, _)), None) if (1..64).contains(&index) => Ok(index as u8),
        _ => Err(ConfigError(format!("type_mask `{mask}` is not one type"))),
    }
}

fn modifiers(row: &ConfigValue) -> Result<Vec<Modifier>, ConfigError> {
    row.req("modifiers")?
        .children()
        .into_iter()
        .map(|modifier| {
            let path: Vec<&str> = modifier
                .req("path")?
                .children()
                .into_iter()
                .filter_map(ConfigValue::as_str)
                .collect();
            Ok(Modifier {
                path: path.join("/"),
                value: modifier.f32_at("value")?,
                kind: number(modifier.req("type")?)? as u8,
            })
        })
        .collect()
}

/// A row's `srp_stacks_with_built_in`: a boolean, `false` for a row without it
/// (every row of the stock data).
fn stacks_with_built_in(row: &ConfigValue) -> Result<bool, ConfigError> {
    match row.get("srp_stacks_with_built_in") {
        None => Ok(false),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| ConfigError("`srp_stacks_with_built_in` is not a boolean".into())),
    }
}

fn name_of(row: &ConfigValue) -> Result<String, ConfigError> {
    Ok(row.req("ui_desc")?.str_at("name")?.to_owned())
}

/// `ui_desc.props_list`: one row, its `prop_value` a number as text.
fn shown_of(row: &ConfigValue) -> Result<Shown, ConfigError> {
    let props = row.req("ui_desc")?.req("props_list")?.children();
    let [prop] = props[..] else {
        return Err(ConfigError(format!(
            "`ui_desc.props_list` has {} rows, not one",
            props.len()
        )));
    };
    let value = prop.req("prop_value")?;
    let value = value
        .as_str()
        .and_then(|text| text.trim().parse::<f32>().ok())
        .or_else(|| value.as_f32())
        .ok_or_else(|| ConfigError("`prop_value` is not a number".into()))?;
    Ok(Shown {
        property: number(prop.req("prop_id")?)?,
        value,
        icon: number(row.req("ui_desc")?.req("icon")?)?,
    })
}

/// A table of gold prices, `key`, in silver ([`GOLD_IN_SILVER`] a gold): what
/// the wire carries, a u16 each (0x9B), or an error.
fn silver_prices(root: &ConfigValue, key: &str) -> Result<[u16; PRICE_LEVELS], ConfigError> {
    let list: Vec<u16> = root
        .req(key)?
        .children()
        .into_iter()
        .map(|price| {
            number(price).and_then(|gold: u32| {
                gold.checked_mul(GOLD_IN_SILVER)
                    .and_then(|silver| u16::try_from(silver).ok())
                    .ok_or_else(|| ConfigError(format!("`{key}` in silver is over a u16")))
            })
        })
        .collect::<Result<_, _>>()?;
    list.try_into()
        .map_err(|_| ConfigError(format!("`{key}` has not {PRICE_LEVELS} prices")))
}

/// A `drop_weight` as a whole weight for [`Rng::pick`] (4.096 is the
/// finest).
pub(super) fn weight(drop_weight: f32) -> u32 {
    (drop_weight * 1000.0).round().max(0.0) as u32
}

/// Cursor owned by one gear instance, shared with the lobby movie. Wrapping arithmetic
/// is identical to the movie's uint conversion (the product fits an exact Number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemRoll(pub u32);

impl ItemRoll {
    pub fn next(self) -> Self {
        Self(self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223))
    }

    fn draw(self, pool: &[&Modification], count: usize) -> Vec<u32> {
        let mut state = Self(self.0 ^ 0xa511_e9b3);
        let mut result = Vec::new();
        let mut kinds = 0_u64;
        for _ in 0..count {
            let available = |row: &&Modification| !result.contains(&row.id);
            let fresh = pool.iter().copied().filter(available).any(|r| kinds & (1 << r.kind) == 0);
            let candidates = || pool.iter().copied().filter(available)
                .filter(|r| !fresh || kinds & (1 << r.kind) == 0);
            let total: u32 = candidates().map(|r| weight(r.drop_weight)).sum();
            if total == 0 { break; }
            state = state.next();
            let mut draw = state.0 % total;
            let Some(pick) = candidates().find(|r| {
                let w = weight(r.drop_weight);
                if draw < w { true } else { draw -= w; false }
            }) else { break };
            kinds |= 1 << pick.kind;
            result.push(pick.id);
        }
        result
    }
}

/// What `dict_id` may be modified with; `None` for an item that takes
/// nothing (stacks, cosmetics, boosters).
pub fn item_mods(dict_id: u16) -> Option<&'static ItemMods> {
    let all = all_item_mods();
    all.binary_search_by_key(&dict_id, |item| item.dict_id)
        .ok()
        .map(|index| &all[index])
}

/// What each item may be modified with, by `dict_id`; an item that takes
/// nothing has no row ([`derive_item_mods`]).
pub fn all_item_mods() -> &'static [ItemMods] {
    static SHARED: std::sync::OnceLock<Vec<ItemMods>> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        derive_item_mods(super::game_data::shared(), Dictionary::shared())
            .expect("the item configs read")
    })
}

/// A row for each item of `dictionary` whose config (in `data`) lets it
/// take anything, by `dict_id`.
pub fn derive_item_mods<F: GameFiles + ?Sized>(
    data: &F,
    dictionary: &Dictionary,
) -> Result<Vec<ItemMods>, GameDataError> {
    let mut rows = Vec::new();
    for item in &dictionary.items {
        let path = item.cfg_name.as_str();
        let config = super::game_data::config(data, path)?.ok_or_else(|| {
            GameDataError(format!(
                "item {} `{}` has no {path}",
                item.dict_id, item.name
            ))
        })?;
        if let Some(row) = ItemMods::from_config(item.dict_id, &config)
            .map_err(|cause| GameDataError(format!("{path}: {}", cause.0)))?
        {
            rows.push(row);
        }
    }
    rows.sort_by_key(|row| row.dict_id);
    Ok(rows)
}

/// A mask of an item's config as a number: character `j` is bit `j + 1`
/// (`modifications.options`' `type_mask`s have one character more in
/// front).
fn mask_bits(mask: &str, key: &str) -> Result<u64, ConfigError> {
    let mut bits = 0_u64;
    for (j, byte) in mask.bytes().enumerate() {
        match byte {
            b'0' => {}
            b'1' if j + 1 < 64 => bits |= 1 << (j + 1),
            _ => {
                return Err(ConfigError(format!(
                    "`parameters.{key}` `{mask}` is not a mask"
                )));
            }
        }
    }
    Ok(bits)
}

impl ItemMods {
    /// The row of an item's config: `parameters.available_modifications_mask`
    /// and `available_defects_mask`, `camo_available` and
    /// `decal_available`; `None` for an item with nothing set.
    pub fn from_config(dict_id: u16, config: &ConfigValue) -> Result<Option<Self>, ConfigError> {
        let p = config.get("parameters");
        let mask = |key: &str| -> Result<u64, ConfigError> {
            match p.and_then(|p| p.get(key)) {
                None => Ok(0),
                Some(value) => {
                    let text = value.as_str().ok_or_else(|| {
                        ConfigError(format!("`parameters.{key}` is not a string"))
                    })?;
                    mask_bits(text, key)
                }
            }
        };
        let flag =
            |key: &str| p.and_then(|p| p.get(key)).and_then(ConfigValue::as_bool) == Some(true);
        let modifications = mask("available_modifications_mask")?;
        let defects = mask("available_defects_mask")?;
        let defects = u32::try_from(defects).map_err(|_| {
            ConfigError("`parameters.available_defects_mask` is over 31 types".into())
        })?;
        let (camo, decal) = (flag("camo_available"), flag("decal_available"));
        if modifications == 0 && defects == 0 && !camo && !decal {
            return Ok(None);
        }
        Ok(Some(Self {
            dict_id,
            modifications,
            defects,
            camo,
            decal,
        }))
    }
}

/// The upgrade slots `upgrade_dict_id` may go into on `host_dict_id`, by
/// the game data's modules table ([`upgrade_slots_with`]).
pub fn upgrade_slots(host_dict_id: u16, upgrade_dict_id: u16) -> &'static [u8] {
    upgrade_slots_with(Modules::shared(), host_dict_id, upgrade_dict_id)
}

/// The upgrade slots `upgrade_dict_id` may go into on `host_dict_id`: a
/// scope, a muzzle device, a grip or a second sight the weapon takes by the
/// modules table ([`Modules::kinds`]) into the kit's slot of each kind it is
/// ([`super::weapon_modules::slot_of`]: [`SCOPE_SLOT`], [`MUZZLE_SLOT`],
/// [`GRIP_SLOT`], [`SECOND_SIGHT_SLOT`]; an optic may be both a scope and a
/// second sight); a camouflage (category 25, the kinds
/// `*_camo`) into [`CAMO_SLOT`] of an item with `camo_available`
/// ([`WEAPON_CAMO_SLOT`] of a weapon, [`camo_slot`]), a decal (category 26,
/// `*_decl`) into the [`DECAL_SLOTS`] of one with `decal_available`. Empty:
/// it does not go on. [srp] A camouflage `items_compatibility` pairs with
/// weapons or armour pieces is theirs alone ([`OwnCamouflages`](super::dictionary::OwnCamouflages));
/// that pair allows the item's own look even without `camo_available`.
///
/// An upgrade's record holds the upgrade item's own dict id, so these are
/// also the slots a record of that dict id may be in.
pub fn upgrade_slots_with(
    modules: &Modules,
    host_dict_id: u16,
    upgrade_dict_id: u16,
) -> &'static [u8] {
    match modules.kinds(host_dict_id, upgrade_dict_id)[..] {
        [] => {}
        [Kind::Scope] => return &[SCOPE_SLOT],
        [Kind::Muzzle] => return &[MUZZLE_SLOT],
        [Kind::Grip] => return &[GRIP_SLOT],
        [Kind::SecondSight] => return &[SECOND_SIGHT_SLOT],
        [Kind::Scope, Kind::SecondSight] => return &[SCOPE_SLOT, SECOND_SIGHT_SLOT],
        // one module as a muzzle device and a scope: no table has one
        _ => return &[],
    }
    let (Some(host), Some(upgrade)) = (item_mods(host_dict_id), item_params(upgrade_dict_id))
    else {
        return &[];
    };
    if upgrade.modification == 0 {
        return &[];
    }
    let host_kind = item_params(host_dict_id).map_or("", |params| params.kind);
    cosmetic_slots(
        host,
        host_kind,
        upgrade.kind,
        upgrade_dict_id,
        &Dictionary::shared().own_camouflages,
    )
}

/// The slots a cosmetic of type `upgrade_kind` goes into on `host`, an item
/// of type `host_kind`: a camouflage (`*_camo`) into [`CAMO_SLOT`] of one
/// with `camo_available` or an explicit pair ([`WEAPON_CAMO_SLOT`] on a weapon, [`camo_slot`]),
/// a decal (`*_decl`) into the [`decal_slots`] of one with
/// `decal_available`.
fn cosmetic_slots(
    host: &ItemMods,
    host_kind: &str,
    upgrade_kind: &str,
    upgrade_id: u16,
    looks: &OwnCamouflages,
) -> &'static [u8] {
    if upgrade_kind.ends_with("_camo") && looks.goes_on(upgrade_id, host.dict_id, host.camo) {
        if camo_slot(host_kind) == WEAPON_CAMO_SLOT {
            &[WEAPON_CAMO_SLOT]
        } else {
            &[CAMO_SLOT]
        }
    } else if upgrade_kind.ends_with("_decl") && host.decal {
        decal_slots(host_kind)
    } else {
        &[]
    }
}

impl Modifications {
    /// The players' files ([`super::game_data`]), parsed once.
    pub fn shared() -> &'static Self {
        static SHARED: std::sync::OnceLock<Modifications> = std::sync::OnceLock::new();
        SHARED.get_or_init(|| {
            use super::game_data::file;
            Self::parse(
                file(MODIFICATIONS_PATH),
                file(CRAFT_PATH),
                file(REROLL_PATH),
            )
            .expect("the modification files parse")
        })
    }

    pub fn parse(modifications: &[u8], craft: &[u8], reroll: &[u8]) -> Result<Self, ConfigError> {
        let root = ConfigValue::parse(modifications)?;
        let mut parts = std::collections::BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        let entries = root.req("modifications")?.children();
        for row in &entries {
            let id = number(row.req("id")?)?;
            if !seen.insert(id) {
                return Err(ConfigError(format!("duplicate modification {id}")));
            }
            if row.get("srp_part").is_some() {
                let key = |name| u16::try_from(row.i32_at(name)?)
                    .map_err(|_| ConfigError(format!("invalid {name} for modification {id}")));
                if row.f32_at("drop_weight")? != 0.0 {
                    return Err(ConfigError(format!("weapon part {id} is rollable")));
                }
                parts.insert(id, WeaponPart {
                    gun: key("srp_base")?,
                    item: key("srp_part")?,
                    reload: magazine_reload(row)?,
                });
            }
        }
        let mut list: Vec<Modification> = entries.into_iter()
            .filter(|row| row.get("srp_part").is_none())
            .map(|row| {
                Ok(Modification {
                    id: number(row.req("id")?)?,
                    kind: kind_of(row)?,
                    drop_weight: row.f32_at("drop_weight")?,
                    name: name_of(row)?,
                    modifiers: modifiers(row)?,
                    lobby_info: row
                        .req("lobby_info")?
                        .entries()
                        .iter()
                        .filter_map(|(name, value)| Some((name.clone(), value.as_f32()?)))
                        .collect(),
                    shown: shown_of(row)?,
                    stacks_with_built_in: stacks_with_built_in(row)?,
                })
            })
            .collect::<Result<_, ConfigError>>()?;
        list.sort_by_key(|modification| modification.id);
        let mut defects: Vec<Defect> = root
            .req("defects")?
            .children()
            .into_iter()
            .map(|row| {
                let required = match row.get("required_modifications") {
                    Some(range) => match range.children()[..] {
                        [low, high] => Some((number(low)?, number(high)?)),
                        _ => return Err(ConfigError("required_modifications is no pair".into())),
                    },
                    None => None,
                };
                Ok(Defect {
                    id: number(row.req("id")?)?,
                    kind: kind_of(row)?,
                    drop_weight: row.f32_at("drop_weight")?,
                    name: name_of(row)?,
                    required_modifications: required,
                    modifiers: modifiers(row)?,
                })
            })
            .collect::<Result<_, ConfigError>>()?;
        defects.sort_by_key(|defect| defect.id);

        let craft = ConfigValue::parse(craft)?;
        let craft = craft.req("parameters")?;
        let reroll = ConfigValue::parse(reroll)?;
        let reroll = reroll.req("parameters")?;
        Ok(Self {
            parts,
            modifications: list,
            defects,
            craft: Craft {
                price: silver_prices(craft, "craft_price_premium")?,
            },
            reroll: Reroll {
                price: silver_prices(reroll, "reroll_price_premium")?,
            },
        })
    }

    /// Every modification the server may send has to exist for this exact
    /// gun and part. The native config cook assumes a successful lookup.
    pub fn check_parts(&self, dictionary: &Dictionary) -> Result<(), ConfigError> {
        let mut count = 0;
        for set in &dictionary.part_sets {
            for (&part, fit) in &set.fits {
                if self.weapon_part(set.base(), fit.modification) != Some(part)
                    || self.magazine_reload(set.base(), fit.modification).is_some() != fit.magazine.is_some()
                {
                    return Err(ConfigError(format!("incorrect part modification for {} and {part}", set.base())));
                }
                count += 1;
            }
        }
        if self.parts.len() != count {
            return Err(ConfigError("weapon part modifications disagree with srp_module_sets".into()));
        }
        Ok(())
    }

    pub fn weapon_part(&self, host: u16, id: u32) -> Option<u16> {
        self.parts.get(&id).filter(|p| p.gun == host).map(|p| p.item)
    }

    pub fn magazine_reload(&self, host: u16, id: u32) -> Option<&MagazineReload> {
        self.parts.get(&id).filter(|p| p.gun == host)?.reload.as_ref()
    }

    pub fn known_on(&self, host: u16, id: u32, state: bool) -> bool {
        self.is_known(id, state) || (!state && self.weapon_part(host, id).is_some())
    }

    /// Check a complete native item descriptor, returning its first invalid
    /// (id, state). Stock rolls and defects use their respective global
    /// tables. Generated rows write a gun-specific key (e.g. srp_part_7)
    /// exactly once. Applying two rows for that key can mix magazine clips,
    /// capacity and timing even when both rows exist.
    pub fn check_on(
        &self,
        dictionary: &Dictionary,
        host: u16,
        changes: impl IntoIterator<Item = (u32, bool)>,
    ) -> Result<(), (u32, bool)> {
        let mut occupied = 0u16;
        for (index, row @ (id, state)) in changes.into_iter().enumerate() {
            if index >= srp_validate::messages::MAX_MODIFICATIONS {
                return Err(row);
            }
            if self.is_known(id, state) {
                continue;
            }
            if state {
                return Err(row);
            }
            let part = self.weapon_part(host, id).ok_or(row)?;
            let fit = dictionary.part_fit(host, part).ok_or(row)?;
            let bit = 1u16 << (fit.slot as u8);
            if fit.modification != id || occupied & bit != 0 {
                return Err(row);
            }
            occupied |= bit;
        }
        Ok(())
    }

    pub fn modification(&self, id: u32) -> Option<&Modification> {
        self.modifications
            .binary_search_by_key(&id, |modification| modification.id)
            .ok()
            .map(|index| &self.modifications[index])
    }

    pub fn defect(&self, id: u32) -> Option<&Defect> {
        self.defects
            .binary_search_by_key(&id, |defect| defect.id)
            .ok()
            .map(|index| &self.defects[index])
    }

    /// Whether the client has the row an item's `{id, state}` names: a
    /// modification for a state of false, a defect for true. One it lacks
    /// crashes it (0x229AC4).
    pub fn is_known(&self, id: u32, state: bool) -> bool {
        if state {
            self.defect(id).is_some()
        } else {
            self.modification(id).is_some()
        }
    }

    /// The types of the modifications in `ids` (ids of no row are
    /// skipped), as a mask.
    fn kinds_of(&self, ids: impl IntoIterator<Item = u32>) -> u64 {
        ids.into_iter()
            .filter_map(|id| self.modification(id))
            .fold(0, |mask, modification| mask | 1 << modification.kind)
    }

    /// Whether `modification` may be put on `dict_id` beside `held` (the
    /// item's own modifications; its defaults are counted too): its type
    /// is one the item takes and holds none of (`Places::has`).
    pub fn fits(&self, dict_id: u16, held: &[u32], modification: u32) -> bool {
        let (Some(item), Some(row)) = (item_mods(dict_id), self.modification(modification)) else {
            return false;
        };
        let defaults = item_params(dict_id).map_or(&[][..], |params| params.default_modifications);
        self.places(item, held.iter().copied(), defaults).has(row)
    }

    /// The modifications a roll for `dict_id` picks among: of the types
    /// the item takes and holds none of (`held` and its defaults), with a
    /// drop weight ([`Modification::rolls`]).
    /// The one pool of every roll: [`Self::roll`] (drops, upgrades) and
    /// [`Self::reroll_choices`].
    pub fn candidates(&self, dict_id: u16, held: &[u32]) -> Vec<&Modification> {
        let Some(item) = item_mods(dict_id) else {
            return Vec::new();
        };
        let defaults = item_params(dict_id).map_or(&[][..], |params| params.default_modifications);
        self.rolling(item, held.iter().copied(), defaults).collect()
    }

    /// The places of `item`, which holds `held` of its own and comes with
    /// `defaults`.
    fn places(
        &self,
        item: &ItemMods,
        held: impl IntoIterator<Item = u32>,
        defaults: &[u32],
    ) -> Places {
        Places {
            takes: item.modifications,
            own: self.kinds_of(held),
            built_in: self.kinds_of(defaults.iter().copied()),
        }
    }

    /// The rule of [`Self::candidates`] for the item `item` that holds `held`
    /// of its own and comes with `defaults`: the modifications that roll and
    /// have a place on it ([`Places::has`]). Every roll's, and the lobby's
    /// ([`lobby_rolls`]).
    fn rolling<'a>(
        &'a self,
        item: &ItemMods,
        held: impl IntoIterator<Item = u32>,
        defaults: &[u32],
    ) -> impl Iterator<Item = &'a Modification> + 'a {
        let places = self.places(item, held, defaults);
        self.modifications
            .iter()
            .filter(move |row| row.rolls() && places.has(row))
    }

    /// One more modification for `dict_id`, which holds `held`: by drop
    /// weight. `None` when the item takes no more.
    pub fn roll(&self, dict_id: u16, held: &[u32], rng: &mut Rng) -> Option<u32> {
        if held.len() >= MAX_RANK {
            return None;
        }
        let candidates = self.candidates(dict_id, held);
        let weights: Vec<u32> = candidates
            .iter()
            .map(|row| weight(row.drop_weight))
            .collect();
        rng.pick(&weights).map(|index| candidates[index].id)
    }

    /// One paid operation advances the gear cursor once, independently of the number of choices.
    pub fn seeded_offers(&self, seed: ItemRoll, dict: u16, held: &[u32], replaced: Option<u32>) -> Option<RerollChoices> {
        let others: Vec<_> = held.iter().copied().filter(|id| Some(*id) != replaced).collect();
        let pool: Vec<_> = self.candidates(dict, &others).into_iter().filter(|r| Some(r.id) != replaced).collect();
        RerollChoices::new(&seed.draw(&pool, if replaced.is_some() { REROLL_CHOICES } else { 1 }))
    }

    /// The modifications of a new item of `rarity` (a drop's rarity is how
    /// many it has: the lobby's rank, `min(3, base + count)`): that many,
    /// each of another type; fewer when the item takes fewer.
    pub fn roll_for_rarity(&self, dict_id: u16, rarity: u8, rng: &mut Rng) -> Vec<u32> {
        let mut held = Vec::new();
        for _ in 0..usize::from(rarity).min(MAX_RANK) {
            match self.roll(dict_id, &held, rng) {
                Some(id) => held.push(id),
                None => break,
            }
        }
        held
    }

    /// The modifications offered in place of `replaced` on an item that
    /// holds `held` (`replaced` among them): of the types the item's other
    /// modifications and its defaults leave free, the replaced one's own
    /// type included but not `replaced` itself; by drop weight, three
    /// different types while there are, then other grades of the types
    /// offered. Three when the item has them, else every one it has: an
    /// item that holds all of the (three) types it rolls has only the other
    /// grades of the replaced one's type, two with three grades a type (the
    /// owner, 2026-12-04: an offer of fewer is allowed). `None` when there is
    /// none.
    pub fn reroll_choices(
        &self,
        dict_id: u16,
        held: &[u32],
        replaced: u32,
        rng: &mut Rng,
    ) -> Option<RerollChoices> {
        let others: Vec<u32> = held.iter().copied().filter(|&id| id != replaced).collect();
        let mut pool: Vec<&Modification> = self
            .candidates(dict_id, &others)
            .into_iter()
            .filter(|row| row.id != replaced)
            .collect();
        let mut choices = Vec::with_capacity(REROLL_CHOICES);
        let mut offered: u64 = 0;
        while choices.len() < REROLL_CHOICES {
            let fresh: Vec<&Modification> = pool
                .iter()
                .copied()
                .filter(|row| offered & (1 << row.kind) == 0)
                .collect();
            let from = if fresh.is_empty() { &pool } else { &fresh };
            let weights: Vec<u32> = from.iter().map(|row| weight(row.drop_weight)).collect();
            let Some(at) = rng.pick(&weights) else { break };
            let picked = from[at];
            choices.push(picked.id);
            offered |= 1 << picked.kind;
            pool.retain(|row| row.id != picked.id);
        }
        RerollChoices::new(&choices)
    }

    /// `base`, a number at `path` of an item's config (`parameters/reload_time`),
    /// after the changes of the item's `modifications` (its `{id, state}`,
    /// defects too) to that key ([`apply`]). The item's default modifications
    /// are not counted: [`WeaponParams::with_mods`](super::weapons::WeaponParams::with_mods)
    /// is the caller, and no weapon's defaults touch the keys it reads.
    pub fn modified(&self, modifications: &[(u32, bool)], path: &str, base: f32) -> f32 {
        let changes: Vec<&Modifier> = modifications
            .iter()
            .filter_map(|&(id, state)| {
                if state {
                    self.defect(id).map(|row| &row.modifiers)
                } else {
                    self.modification(id).map(|row| &row.modifiers)
                }
            })
            .flatten()
            .filter(|modifier| modifier.path == path)
            .collect();
        apply(base, &changes)
    }

    /// What the modifications of one item add to a match's pay: its own
    /// and its defaults.
    pub fn bonuses(&self, dict_id: u16, modifications: &[(u32, bool)]) -> Bonuses {
        let defaults = item_params(dict_id).map_or(&[][..], |params| params.default_modifications);
        let own = modifications
            .iter()
            .filter(|&&(_, state)| !state)
            .map(|&(id, _)| id);
        let mut bonuses = Bonuses::default();
        for row in own
            .chain(defaults.iter().copied())
            .filter_map(|id| self.modification(id))
        {
            for modifier in row.modifiers.iter().filter(|modifier| modifier.kind == 1) {
                match modifier.path.as_str() {
                    "parameters/money_bonus" => bonuses.money += modifier.value,
                    "parameters/experience_bonus" => bonuses.experience += modifier.value,
                    // One parameter for the four factions: which one is in
                    // the modification's `lobby_info` name.
                    "parameters/reputation_bonus" => {
                        let faction = row.lobby_info.iter().find_map(|(name, _)| {
                            ["scav_", "bm_", "ren_", "edge_"]
                                .iter()
                                .position(|prefix| name.starts_with(prefix))
                        });
                        if let Some(faction) = faction {
                            bonuses.reputation[faction] += modifier.value;
                        }
                    }
                    _ => {}
                }
            }
        }
        bonuses
    }
}

/// The lobby's tables of what each item can roll
/// (`docs/notes/possible-bonuses.md`), derived from `files` with the
/// server's rule ([`Modifications::candidates`] of an item that holds
/// nothing), as the lobby's build takes them (`flash/lobby_menu/movie.json`,
/// `derived`), each `(file name, tab-separated text)`:
///
/// - `ItemRolls.tsv`: a row an item that rolls anything, its `dict_id` and
///   its kinds (`type_mask`), in the kinds' order;
/// - `RollKinds.tsv`: a row a kind of some item's mask with modifications of
///   a drop weight (those a roll gives), the property its line shows, its icon
///   (`ui_desc.icon`) and those modifications' values as the cards print
///   them (`ui_desc.props_list`), the most common (the weakest) first. The
///   lobby's possible bonuses read the kinds of `ItemRolls`; its gold for the
///   best roll (`ModificationRolls.isBest`) and the reroll window's range read
///   them all by property;
/// - `RollRows.tsv`: a row a modification, rolled or not, in the table's
///   order: what the lobby's reroll preview draws from, and where its gold
///   reads the most a property that does not roll gets
///   (`ModificationRolls.isMost`).
///
/// An item, a kind, a mask or a value the data changes is the lobby's at its
/// next build: nothing of it is kept by hand.
pub fn lobby_rolls<F: GameFiles + ?Sized>(
    files: &F,
) -> Result<[(&'static str, String); 3], GameDataError> {
    let file = |path: &str| {
        files
            .file(path)
            .ok_or_else(|| GameDataError(format!("no {path}")))
    };
    let parsed = |what: &str, cause: ConfigError| GameDataError(format!("{what}: {}", cause.0));
    let dictionary = Dictionary::parse(file(super::dictionary::PATH)?)
        .map_err(|cause| parsed(super::dictionary::PATH, cause))?;
    let table = Modifications::parse(
        file(MODIFICATIONS_PATH)?,
        file(CRAFT_PATH)?,
        file(REROLL_PATH)?,
    )
    .map_err(|cause| parsed(MODIFICATIONS_PATH, cause))?;
    let params = super::item_params::derive(files, &dictionary)?;
    let mut items = String::from("dict_id\tkinds\n");
    let mut taken: u64 = 0;
    for item in derive_item_mods(files, &dictionary)? {
        taken |= item.modifications;
        let defaults = params
            .iter()
            .find(|row| row.dict_id == item.dict_id)
            .map_or(&[][..], |row| row.default_modifications);
        let kinds = table
            .rolling(&item, [], defaults)
            .fold(0_u64, |kinds, row| kinds | 1 << row.kind);
        if kinds == 0 {
            continue;
        }
        let kinds: Vec<String> = (0..64)
            .filter(|kind| kinds & 1 << kind != 0)
            .map(|kind| kind.to_string())
            .collect();
        items.push_str(&format!("{}\t{}\n", item.dict_id, kinds.join(" ")));
    }
    let mut kinds = String::from("kind\tprop\ticon\tvalues\n");
    for kind in (0..64_u8).filter(|kind| taken & 1 << kind != 0) {
        let mut rows: Vec<&Modification> = table
            .modifications
            .iter()
            .filter(|row| row.kind == kind && row.drop_weight > 0.0)
            .collect();
        if rows.is_empty() {
            continue;
        }
        rows.sort_by(|a, b| b.drop_weight.total_cmp(&a.drop_weight).then(a.id.cmp(&b.id)));
        // The lobby draws by kind (`ItemRolls`, `RerollPreview`): a kind an item comes with
        // is all rolled beside the built-in one, or not at all.
        if let Some(other) = rows
            .iter()
            .find(|row| row.stacks_with_built_in != rows[0].stacks_with_built_in)
        {
            return Err(GameDataError(format!(
                "modifications {} and {} roll one kind ({kind}), one of them beside a built-in one",
                rows[0].id, other.id
            )));
        }
        let shown = rows[0].shown;
        if let Some(other) = rows.iter().find(|row| row.shown.property != shown.property) {
            return Err(GameDataError(format!(
                "modifications {} and {} roll one kind ({kind}) but show the properties {} and {}",
                rows[0].id, other.id, shown.property, other.shown.property
            )));
        }
        let values: Vec<String> = rows.iter().map(|row| row.shown.value.to_string()).collect();
        kinds.push_str(&format!(
            "{kind}\t{}\t{}\t{}\n",
            shown.property,
            shown.icon,
            values.join(" ")
        ));
    }
    let mut draws = String::from("list\tid:int\tkind:int\tweight:int\ticon:int\tprop:int\tvalue:String\n");
    for r in &table.modifications {
        draws.push_str(&format!("rows\t{}\t{}\t{}\t{}\t{}\t{}\n", r.id, r.kind, weight(r.drop_weight), r.shown.icon, r.shown.property, r.shown.value));
    }
    Ok([("ItemRolls.tsv", items), ("RollKinds.tsv", kinds), ("RollRows.tsv", draws)])
}

#[cfg(test)]
mod tests;
