//! Faction Wars supplies combat and anomaly kits per faction. A room card owns
//! the two factions. The match owns their equipment, including for late joins.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::OnceLock;

use binary_config_parser::tree::ConfigValue;

use super::armour::{self, BodyPart, HitType};
use super::armour_sets::{ArmourSet, ArmourSets};
use super::dictionary::{CAMOUFLAGE_CATEGORY, Dictionary, Faction};
use super::drops::Rng;
use super::equipment_level::EquipmentLevel;
use super::game_data::{self, GameData, GameDataError};
use super::item_params::{covered_slots, item_params};
use super::loadouts::{self, KitLayout, POCKET_SLOTS, category};
use super::{bot_skills, prices, skills};
use super::lobby::rooms::RULES_PATH;
use super::match_msgs::static_info::{MatchKit, MatchProfile, Upgrade};
use super::modifications::{self, Modification, Modifications};
use super::roulette::{self, Band, Dealt, Piece, Pool};
use super::weapon::Weapon;

const KIT_COUNT: usize = 2;
const BACK: usize = 3;
/// The owner, 2026-12-17: "single medkit is just too low, for comfortable play there should at
/// least be 2, preferrably 3". Every issued kit's pockets are this deep before personal skills,
/// or the least where the kit would not be carried so.
const POCKET_DEPTH: u32 = 3;
const POCKET_DEPTH_LEAST: u32 = 2;
/// Each role needs at least one container, regardless of which pack it wears.
const MIN_CONTAINERS: u32 = 1;
/// When the two roles' classes differ, Attack takes the one listed first.
const ATTACK_CLASSES: [u8; 5] = [
    category::ASSAULT_RIFLES, category::MACHINE_GUNS, category::SHOTGUNS, category::SMGS, category::SNIPER_RIFLES,
];
const POCKET_DEPTH_PATH: &str = "parameters/pocket_slot_size_modifier";
const CONTAINERS_PATH: &str = "parameters/artefact_slots_modifier";

type Supplies = [Option<u16>; roulette::POCKET_KINDS];

struct Provisions {
    attack: Supplies,
    support: Supplies,
}

impl Provisions {
    fn parse(list: &str) -> Result<Supplies, GameDataError> {
        let dictionary = Dictionary::shared();
        let mut supplies = [None; roulette::POCKET_KINDS];
        for (i, name) in list.split_ascii_whitespace().enumerate() {
            let item = dictionary.item_named(name)
                .ok_or_else(|| GameDataError(format!("unknown Faction Wars supply {name}")))?;
            if i >= supplies.len() || !item.is_stack || !dictionary.fits(item.dict_id, POCKET_SLOTS[i])
                || (i == 0) != roulette::is_medkit(item) || supplies.contains(&Some(item.dict_id))
            {
                return Err(GameDataError(format!("invalid Faction Wars pocket {} ({name})", i + 1)));
            }
            supplies[i] = Some(item.dict_id);
        }
        if supplies[0].is_none() {
            return Err(GameDataError("Faction Wars requires one medkit per kit".into()));
        }
        Ok(supplies)
    }

    fn load(data: &GameData) -> Result<BTreeMap<EquipmentLevel, Self>, GameDataError> {
        let config = game_data::config(data, RULES_PATH)?;
        let supplies = config.as_ref().and_then(|cfg| cfg.get("faction_wars"));
        EquipmentLevel::ALL.into_iter().map(|level| {
            let key = format!("level_{}", level.number());
            let read = |role: &str| {
                let list = supplies.and_then(|table| table.get(&key)?.get(role)?.as_str())
                    .ok_or_else(|| GameDataError(format!("{RULES_PATH}: missing faction_wars/{key}/{role}")))?;
                Self::parse(list)
            };
            Ok((level, Self { attack: read("attack")?, support: read("support")? }))
        }).collect()
    }
}

/// The guns the owner named as each other's match, whatever the factions (2026-12-17: "it
/// should always be socom vs g3"): `faction_wars/counterparts` of the rules, `gun=gun` a pair.
/// `None` for a pair with a gun this game data does not have ([`check`] refuses it where the
/// mode is played).
fn counterparts(data: &GameData) -> Result<Vec<Option<[u16; 2]>>, GameDataError> {
    let config = game_data::config(data, RULES_PATH)?;
    let list = config.as_ref()
        .and_then(|cfg| cfg.get("faction_wars")?.get("counterparts")?.as_str())
        .unwrap_or_default();
    list.split_ascii_whitespace().map(|pair| {
        let gun = |name: &str| Dictionary::shared().item_named(name).map(|item| item.dict_id);
        pair.split_once('=')
            .map(|(a, b)| Some([gun(a)?, gun(b)?]))
            .ok_or_else(|| GameDataError(format!("{RULES_PATH}: invalid Faction Wars counterparts {pair}")))
    }).collect()
}

/// The modifications every issued armour piece has where it takes them (the owner, 2026-12-17,
/// after playing the mode: "they felt slow, I think everyone should get +3 speed on all armor that
/// can get it"): `faction_wars/armour_bonuses[]` of the rules, modifications' ids.
fn given(data: &GameData) -> Result<Vec<u32>, GameDataError> {
    let config = game_data::config(data, RULES_PATH)?;
    let bad = || GameDataError(format!("{RULES_PATH}: faction_wars/armour_bonuses is no list of modifications"));
    match config.as_ref().and_then(|cfg| cfg.get("faction_wars")?.get("armour_bonuses")) {
        None => Ok(Vec::new()),
        Some(ConfigValue::Indexed(ids)) => ids.iter().map(|id| match id {
            ConfigValue::Integer(id) => u32::try_from(*id).ok()
                .filter(|&id| Modifications::shared().modification(id).is_some())
                .ok_or_else(bad),
            _ => Err(bad()),
        }).collect(),
        Some(_) => Err(bad()),
    }
}

/// The short name of a faction in the rules' keys: `renaissance` of `st_renaissance_faction`.
fn short(faction: &Faction) -> &str {
    faction.name.trim_start_matches("st_").trim_end_matches("_faction")
}

/// The owner's own guns for two factions at a level, which replace the computed ones
/// (2026-12-17: the Fringe carries the SCAR-H against the AK-12, the Remington faces the SV-98):
/// `faction_wars/level_<n>/<a>_vs_<b>` of the rules, `gun=gun gun=gun`, Attack's two then
/// Support's, the first of each `<a>`'s. Any primary of the game, of any level and faction.
/// Returned with `left`'s guns first. `None` without the row, and for a row with a gun this
/// game data does not have unless `strict` ([`check`], where the mode is played).
fn picked(
    data: &GameData, level: EquipmentLevel, left: &Faction, right: &Faction, arsenal: &[(roulette::Gun, Handling)],
    strict: bool,
) -> Result<Option<[[roulette::Gun; 2]; 2]>, GameDataError> {
    let config = game_data::config(data, RULES_PATH)?;
    let rows = config.as_ref().and_then(|cfg| cfg.get("faction_wars")?.get(&format!("level_{}", level.number())));
    let row = |a: &Faction, b: &Faction| {
        let key = format!("{}_vs_{}", short(a), short(b));
        Some((key.clone(), rows?.get(&key)?.as_str()?))
    };
    let Some((key, list, swapped)) = row(left, right).map(|(key, list)| (key, list, false))
        .or_else(|| row(right, left).map(|(key, list)| (key, list, true)))
    else {
        return Ok(None);
    };
    let bad = |why: &str| GameDataError(format!("{RULES_PATH}: faction_wars/level_{}/{key}: {why}", level.number()));
    let gun = |name: &str| arsenal.iter().find(|(gun, _)| {
        Dictionary::shared().item(gun.gun).is_some_and(|item| item.name == name)
    }).map(|(gun, _)| *gun);
    let mut duels = Vec::new();
    for pair in list.split_ascii_whitespace() {
        let (a, b) = pair.split_once('=').ok_or_else(|| bad("a duel is gun=gun"))?;
        match (gun(a), gun(b)) {
            (Some(a), Some(b)) => duels.push(if swapped { [b, a] } else { [a, b] }),
            _ if strict => return Err(bad(&format!("{pair} names no primary"))),
            _ => return Ok(None),
        }
    }
    <[[roulette::Gun; 2]; 2]>::try_from(duels).map(Some).map_err(|_| bad("two duels, Attack's then Support's"))
}

/// What makes two guns of one class play alike (the owner, 2026-12-17: the SVD faces the SVU,
/// not the Vychlop).
#[derive(Clone, Copy)]
struct Handling {
    class: u8,
    grade: u8,
    level: EquipmentLevel,
    /// 0 for no faction's own.
    faction: u8,
    ammo: u16,
    damage: f32,
    rate: f32,
    magazine: f32,
}

impl Handling {
    fn of(gun: &roulette::Gun, weapons: &[Weapon], level: EquipmentLevel) -> Option<Self> {
        let shot = weapons.iter().find(|weapon| weapon.dict_id == gun.gun)?;
        let handling = Self {
            class: Dictionary::shared().item(gun.gun)?.category,
            grade: item_params(gun.gun)?.match_making_level,
            level,
            faction: item_params(gun.gun)?.faction,
            ammo: gun.ammo.ammo,
            damage: shot.damage?,
            rate: shot.rounds_per_minute?,
            magazine: shot.magazine? as f32,
        };
        (handling.damage > 0.0 && handling.rate > 0.0 && handling.magazine > 0.0).then_some(handling)
    }

    /// "Something properly automatic" (the owner, 2026-12-17, of a side with an Ash-12 and an
    /// SVU): a rifle, a submachine gun or a machine gun of 600 rounds a minute and a magazine
    /// of 20.
    fn automatic(&self) -> bool {
        matches!(self.class, category::ASSAULT_RIFLES | category::SMGS | category::MACHINE_GUNS)
            && self.rate >= 600.0
            && self.magazine >= 20.0
    }

    /// Zero for the same handling: the ratios of damage, rate of fire and magazine, and one
    /// whole step for another cartridge.
    fn apart(&self, other: &Self) -> f32 {
        let ratio = |a: f32, b: f32| (a / b).ln().abs();
        f32::from(u8::from(self.ammo != other.ammo))
            + ratio(self.damage, other.damage)
            + ratio(self.rate, other.rate)
            + ratio(self.magazine, other.magazine)
    }
}

/// Every primary of the game with its equipment level: the Roulette pools' guns but the pistols.
fn arsenal(weapons: &[Weapon]) -> Vec<(roulette::Gun, Handling)> {
    Band::ALL.into_iter().flat_map(|band| {
        Pool::shared().band(band).guns()
            .filter_map(move |main| Some((*main, Handling::of(main, weapons, band.equipment_level())?)))
    }).filter(|(_, handling)| handling.class != category::PISTOLS).collect()
}

struct Uniform {
    faction: &'static Faction,
    camouflage: Option<u16>,
    grade: u8,
    armour: [Option<Piece>; 7],
    packs: [Option<Piece>; KIT_COUNT],
    isolation: f32,
    protection: f32,
    /// The faction's primaries of this equipment level.
    guns: Vec<(roulette::Gun, Handling)>,
}

impl Uniform {
    fn of(set: &ArmourSet, arsenal: &[(roulette::Gun, Handling)]) -> Option<Self> {
        let torso = set.pieces().iter().find(|piece| piece.slot == 2)?;
        let id = item_params(torso.dict_id)?.faction;
        let dictionary = Dictionary::shared();
        let faction = dictionary.factions.iter().find(|f| f.id == id && id != 0)?;
        let mut armour = [None; 7];
        for piece in set.pieces() {
            if item_params(piece.dict_id)?.faction != id {
                return None;
            }
            armour[usize::from(piece.slot)] = Some(Piece {
                piece: piece.dict_id,
                bonuses: Default::default(),
            });
        }
        // Its own of this level, and the neutral ones: taken as a named counterpart, or where
        // its own leave a side one gun for both kits.
        let level = EquipmentLevel::from_grade(set.level());
        let guns: Vec<_> = arsenal.iter().copied()
            .filter(|(_, gun)| gun.level == level && (gun.faction == id || gun.faction == 0))
            .collect();
        let chest = armour::all().iter().find(|row| row.dict_id == torso.dict_id)?;
        let rating = |kind| chest.protection.iter()
            .find(|&&(part, hit, _)| part == BodyPart::Front && hit == kind)
            .map_or(0.0, |&(_, _, value)| value);
        (!guns.is_empty()).then_some(Self {
            faction, camouflage: None, grade: set.level(), packs: [armour[BACK].take(); KIT_COUNT], armour, guns,
            isolation: rating(HitType::Fire),
            protection: rating(HitType::Ranged),
        })
    }

    fn level(&self) -> EquipmentLevel {
        EquipmentLevel::from_grade(self.grade)
    }

    /// A suit that covers the legs too: Duty's and Freedom's are one model in two paints, and
    /// "at a distance they all look the same" (the owner, 2026-12-17: "we can go without
    /// exoskletetons at all in this mode"). No uniform of the mode.
    fn exoskeleton(&self) -> bool {
        self.armour[2].is_some_and(|suit| covered_slots(suit.piece).contains(&4))
    }

    /// Keep a second pocket for the role's own supplies beside the common medkit.
    fn has_second_pocket(&self) -> bool {
        let worn = self.armour.iter().flatten().chain(&self.packs[0]).map(|p| (p.piece, p.bonuses.modifications()));
        KitLayout::of_kit(worn, &[0.0; skills::MODIFIERS]).pockets() >= 2
    }

    /// The two role packs replace the set's back piece. Keep the faction's own
    /// gear or neutral gear of the same equipment level, never another faction's.
    fn with_packs(mut self, names: &str) -> Result<Self, GameDataError> {
        let dictionary = Dictionary::shared();
        let bad = || GameDataError(format!("{RULES_PATH}: invalid Faction Wars backpacks for {}: {names}", short(self.faction)));
        let level = self.level();
        let mut words = names.split_ascii_whitespace();
        for pack in &mut self.packs {
            let item = words.next().and_then(|name| dictionary.item_named(name)).ok_or_else(bad)?;
            let params = item_params(item.dict_id).ok_or_else(bad)?;
            if !dictionary.fits(item.dict_id, BACK as u8)
                || (params.faction != 0 && params.faction != self.faction.id)
                || EquipmentLevel::from_grade(params.match_making_level) != level
            {
                return Err(bad());
            }
            *pack = Some(Piece { piece: item.dict_id, bonuses: Default::default() });
        }
        if words.next().is_some() || self.packs[0] == self.packs[1] {
            return Err(bad());
        }
        Ok(self)
    }

    /// The back piece belongs to the role. Relief on any other slot applies
    /// to both roles, so the common armour has exactly one set of rolls.
    fn issue(&self, attack: roulette::Gun, support: roulette::Gun, supplies: &Provisions) -> Option<Side> {
        let roles = [
            Role { main: attack, pockets: supplies.attack },
            Role { main: support, pockets: supplies.support },
        ];
        (POCKET_DEPTH_LEAST..=POCKET_DEPTH).rev().find_map(|depth| {
            let mut side = Side {
                faction: self.faction, camouflage: self.camouflage, armour: self.armour, packs: self.packs, roles,
            };
            for i in 0..KIT_COUNT {
                let kit = raised(side.kit(i), POCKET_DEPTH_PATH, depth, pocket_depth)?;
                let kit = raised(kit, CONTAINERS_PATH, MIN_CONTAINERS, containers)?;
                let mut armour = carried(kit)?.armour;
                side.packs[i] = armour[BACK].take();
                side.armour = armour;
            }
            side.carried().then_some(side)
        })
    }
}

/// The heaviest uniforms can exceed even the regular +3 kg carry rolls.
/// Retry with the game's +5 kg bonus on as few compatible pieces as possible.
/// Start each retry from the original kit so the two grades never stack.
fn carried(mut kit: Dealt) -> Option<Dealt> {
    loop {
        let light = roulette::relieved(kit);
        if light.fits() {
            return Some(light);
        }
        let carry = roulette::modification_of("parameters/max_carried_weight_modifier", 5.0)?;
        kit = granted(kit, carry)?;
    }
}

fn worn(kit: &Dealt) -> impl Iterator<Item = (u16, Vec<(u32, bool)>)> + Clone + '_ {
    kit.armour.iter().flatten().map(|p| (p.piece, p.bonuses.modifications()))
}

/// Before personal skills, as the wiki shows it.
fn pocket_depth(kit: &Dealt) -> u32 {
    KitLayout::of_kit(worn(kit), &[0.0; skills::MODIFIERS]).pocket_size()
}

fn stat(kit: &Dealt, key: &str) -> f32 {
    let set = loadouts::kit_block(&[0.0; skills::MODIFIERS], worn(kit).map(|(id, _)| id));
    set[skills::modifier_index(key).expect("player modifier")]
        + worn(kit).map(|(id, mods)| bot_skills::item_added(id, &mods, key)).sum::<f32>()
}

fn containers(kit: &Dealt) -> u32 {
    stat(kit, "artefact_slots_modifier").round().max(0.0) as u32
}

/// `kit` with `count` brought to `least` by the game's own modifications of `path` (+2, +1),
/// each on the first piece that takes it, the pack and the vest before the rest.
fn raised(mut kit: Dealt, path: &str, least: u32, count: fn(&Dealt) -> u32) -> Option<Dealt> {
    loop {
        let have = count(&kit);
        if have >= least {
            return Some(kit);
        }
        let steps: &[f32] = if least - have >= 2 { &[2.0, 1.0] } else { &[1.0] };
        kit = steps.iter().find_map(|&step| granted(kit, roulette::modification_of(path, step)?))?;
        if count(&kit) <= have {
            return None;
        }
    }
}

fn granted(mut kit: Dealt, id: u32) -> Option<Dealt> {
    for slot in [3, 2, 4, 1, 0, 5, 6] {
        if let Some(piece) = kit.armour[slot].as_mut()
            && let Some(bonuses) = piece.bonuses.with(piece.piece, id)
        {
            piece.bonuses = bonuses;
            return Some(kit);
        }
    }
    None
}

#[derive(Clone, Copy)]
struct Role {
    main: roulette::Gun,
    pockets: Supplies,
}

#[derive(Clone, Copy)]
struct Side {
    faction: &'static Faction,
    camouflage: Option<u16>,
    armour: [Option<Piece>; 7],
    packs: [Option<Piece>; KIT_COUNT],
    roles: [Role; KIT_COUNT],
}

impl Side {
    fn kit(&self, i: usize) -> Dealt {
        let Role { main, pockets } = self.roles[i];
        let mut armour = self.armour;
        armour[BACK] = self.packs[i];
        Dealt { main, pockets, armour }
    }

    fn kits(&self) -> [Dealt; KIT_COUNT] {
        std::array::from_fn(|i| self.kit(i))
    }

    fn carried(&self) -> bool {
        self.kits().iter().all(Dealt::fits)
    }

    /// Apply a common roll to every compatible pack, then fill any remaining
    /// places separately. Extra ammo bags must still fit with the role's gun.
    fn granted_at(mut self, slot: usize, id: u32) -> Option<Self> {
        let pieces = if slot == BACK { &mut self.packs[..] } else { std::slice::from_mut(&mut self.armour[slot]) };
        let mut changed = false;
        for piece in pieces.iter_mut().flatten() {
            if let Some(bonuses) = piece.bonuses.with(piece.piece, id) {
                piece.bonuses = bonuses;
                changed = true;
            }
        }
        (changed && self.carried()).then_some(self)
    }

    fn rollable(&self, slot: usize) -> Vec<&'static Modification> {
        let pieces = if slot == BACK { &self.packs[..] } else { std::slice::from_ref(&self.armour[slot]) };
        let mut choices: Vec<&Modification> = Vec::new();
        for piece in pieces.iter().flatten() {
            let held: Vec<u32> = piece.bonuses.modifications().into_iter().map(|(id, _)| id).collect();
            for row in Modifications::shared().candidates(piece.piece, &held) {
                if !row.pays() && !choices.iter().any(|other| other.id == row.id) && self.granted_at(slot, row.id).is_some() {
                    choices.push(row);
                }
            }
        }
        choices
    }
}

/// Compare the uniforms as issued, with their actual modifications and
/// set bonuses, independently of personal skills and the primary choice.
/// Each component is oriented so a larger value is an advantage.
struct Ratings {
    protection: BTreeMap<(BodyPart, HitType), f32>,
    utility: [f32; 11],
}

impl Ratings {
    fn of(kit: &Dealt) -> Self {
        let worn = kit.armour.iter().flatten().map(|p| (p.piece, p.bonuses.modifications()));
        let mut protection = BTreeMap::new();
        let mut weight = 0.0;
        let mut oxygen = 0.0;
        for (id, mods) in worn.clone() {
            weight += bot_skills::item_weight(id, 1, &mods);
            if let Some(row) = armour::all().iter().find(|row| row.dict_id == id) {
                for &(part, hit, value) in &row.protection {
                    *protection.entry((part, hit)).or_default() += value;
                }
                oxygen += row.oxygen.unwrap_or_default();
            }
        }
        let no_skills = [0.0; skills::MODIFIERS];
        let layout = KitLayout::of_kit(worn.clone(), &no_skills);
        let bonus = loadouts::kit_block(&no_skills, worn.clone().map(|(id, _)| id));
        let stat = |key| {
            let base = bonus[skills::modifier_index(key).expect("player modifier")];
            base + worn.clone().map(|(id, mods)| bot_skills::item_added(id, &mods, key)).sum::<f32>()
        };
        Self {
            protection,
            utility: [
                -weight, stat("max_carried_weight_modifier"), oxygen,
                layout.pockets() as f32, layout.pocket_size() as f32, layout.ammo_bags() as f32,
                stat("artefact_slots_modifier"), -stat("artefact_search_time_modifier"),
                stat("movement_speed_modifier"), stat("stamina_regeneration_speed_modifier"),
                -stat("respawn_time_modifier"),
            ],
        }
    }

    fn advantage_over(&self, other: &Self) -> bool {
        self.utility.iter().zip(other.utility).any(|(&a, b)| a > b + 0.0001)
            || self.protection.iter().any(|(key, &a)| a > other.protection.get(key).copied().unwrap_or_default() + 0.0001)
    }

    fn comparable(&self, other: &Self) -> bool {
        self.advantage_over(other) == other.advantage_over(self)
    }
}

const PAINTED: [usize; 2] = [2, 4]; // Vest and trousers, shared by both roles.

/// A faction keeps one colour across opponents and levels. Resolve the names
/// and check each outfit once, before dealing any cards.
fn paint_uniforms(
    uniforms: &mut BTreeMap<(EquipmentLevel, u8), Uniform>, table: Option<&ConfigValue>,
) -> Result<(), GameDataError> {
    let dictionary = Dictionary::shared();
    let Some(table) = table else {
        // Before the colour table, a faction used its first shop camo if it had one.
        for uniform in uniforms.values_mut() {
            uniform.camouflage = prices::price_list().iter().find(|row| {
                row.faction_id == uniform.faction.id && dictionary.item(row.dict_id).zip(item_params(row.dict_id))
                    .is_some_and(|(item, params)| prices::is_shop_camo(item, params))
            }).map(|row| row.dict_id);
        }
        return Ok(());
    };
    let mut colours = BTreeMap::new();
    for (name, value) in table.entries() {
        let bad = || GameDataError(format!("{RULES_PATH}: invalid Faction Wars camouflage for {name}"));
        let faction = uniforms.values().find(|u| short(u.faction) == name).ok_or_else(bad)?.faction.id;
        let item = value.as_str().and_then(|key| dictionary.item_named(key))
            .filter(|item| item.category == CAMOUFLAGE_CATEGORY
                && dictionary.own_camouflages.hosts(item.dict_id).next().is_none())
            .ok_or_else(bad)?;
        if colours.values().any(|&id| id == item.dict_id) || colours.insert(faction, item.dict_id).is_some() {
            return Err(GameDataError(format!("{RULES_PATH}: repeated Faction Wars camouflage for {name}")));
        }
    }
    for uniform in uniforms.values_mut() {
        let name = short(uniform.faction);
        let &id = colours.get(&uniform.faction.id)
            .ok_or_else(|| GameDataError(format!("{RULES_PATH}: missing Faction Wars camouflage for {name}")))?;
        for slot in PAINTED {
            let fits = uniform.armour[slot].is_some_and(|piece| {
                modifications::upgrade_slots(piece.piece, id).contains(&modifications::CAMO_SLOT)
            });
            if !fits {
                return Err(GameDataError(format!(
                    "{RULES_PATH}: camouflage {id} does not fit {name} level {} slot {slot}", uniform.level().number()
                )));
            }
        }
        uniform.camouflage = Some(id);
    }
    Ok(())
}

/// A shared paint and the faction's first-rank badge. Armour record ids count
/// down, weapon records count up from RECORD_IDS.
fn mark_uniform(profile: &mut MatchProfile, side: &Side) {
    let badge = prices::price_list().iter().find(|row| {
        row.faction_id == side.faction.id && row.level == 1
            && Dictionary::shared().item(row.dict_id).zip(item_params(row.dict_id))
                .is_some_and(|(item, params)| prices::is_badge(item, params))
    }).map(|row| row.dict_id);
    let markings = [
        (side.camouflage, PAINTED, modifications::CAMO_SLOT),
        (badge, [0, 2], modifications::DECAL_SLOTS[0]),
    ];
    // Both kits share their armour records.
    for (n, (cosmetic, slots, param)) in markings.into_iter().enumerate() {
        let Some(cosmetic) = cosmetic else { continue };
        for slot in slots {
            let Some((index, _)) = profile.kits[0].slots[slot] else { continue };
            let host = &mut profile.items[usize::from(index)];
            if modifications::upgrade_slots(host.dict_id, cosmetic).contains(&param) {
                host.upgrades.push(Upgrade {
                    id: roulette::RECORD_IDS - n as u32,
                    unknown_4: cosmetic.into(),
                    unknown_8: 0,
                    param,
                });
            }
        }
    }
}

struct Pair {
    level: EquipmentLevel,
    sides: [Side; 2],
}

/// Two guns, one of each side: how far their original grades are below the highest of the two
/// factions' guns, and how far apart they play.
#[derive(Clone, Copy)]
struct Duel {
    guns: [roulette::Gun; 2],
    classes: [u8; 2],
    /// Named each other's match in the rules.
    named: bool,
    neutral: u8,
    automatic: [bool; 2],
    off: u8,
    apart: f32,
}

fn duels(left: &Uniform, right: &Uniform, named: &[[u16; 2]]) -> Vec<Duel> {
    let top = left.guns.iter().chain(&right.guns).map(|(_, gun)| gun.grade).max().unwrap_or(0);
    left.guns.iter().flat_map(|(a, ours)| {
        right.guns.iter().map(move |(b, theirs)| Duel {
            guns: [*a, *b],
            classes: [ours.class, theirs.class],
            named: named.contains(&[a.gun, b.gun]) || named.contains(&[b.gun, a.gun]),
            neutral: u8::from(ours.faction == 0) + u8::from(theirs.faction == 0),
            automatic: [ours.automatic(), theirs.automatic()],
            off: (top - ours.grade) + (top - theirs.grade),
            apart: ours.apart(theirs),
        })
    }).collect()
}

impl Pair {
    /// The owner's own guns for the two factions where the rules have them ([`picked`]). Else:
    /// the two kits of a side carry different guns, one of them properly automatic
    /// ([`Handling::automatic`]). A named counterpart comes before any other
    /// pair of guns, and a faction's own guns before a neutral one that is no named counterpart.
    /// In each role both sides play the same class: the first before the second where the
    /// factions share one class only. Then two classes before one class twice, Attack's class
    /// before Support's in [`ATTACK_CLASSES`], the guns of the highest original grades, and the
    /// two that play most alike. The first such plan whose four kits are carried and balanced.
    fn of(
        left: &Uniform, right: &Uniform, supplies: &Provisions, named: &[[u16; 2]],
        picked: Option<[[roulette::Gun; 2]; 2]>,
    ) -> Option<Self> {
        let level = left.level();
        if level != right.level() || left.faction.id == right.faction.id {
            return None;
        }
        let rank = |class: u8| ATTACK_CLASSES.iter().position(|&each| each == class);
        let choices = duels(left, right, named);
        let mut plans: Vec<(Duel, Duel)> = choices.iter()
            .flat_map(|&attack| choices.iter().map(move |&support| (attack, support)))
            .collect();
        plans.sort_by(|a, b| {
            let key = |(attack, support): &(Duel, Duel)| (
                (0..2).filter(|&side| attack.guns[side] == support.guns[side]).count(),
                (0..2).filter(|&side| !attack.automatic[side] && !support.automatic[side]).count(),
                [attack, support].into_iter().filter(|duel| !duel.named).count(),
                [attack, support].into_iter().filter(|duel| !duel.named).map(|duel| duel.neutral).sum::<u8>(),
                [attack, support].into_iter().filter(|duel| duel.classes[0] != duel.classes[1]).count(),
                attack.classes == support.classes,
                rank(attack.classes[0]) > rank(support.classes[0]),
                attack.off + support.off,
            );
            key(a).cmp(&key(b)).then_with(|| (a.0.apart + a.1.apart).total_cmp(&(b.0.apart + b.1.apart)))
        });
        let plans: Vec<[[roulette::Gun; 2]; 2]> = match picked {
            Some(guns) => vec![guns],
            None => plans.into_iter().map(|(attack, support)| [attack.guns, support.guns]).collect(),
        };
        plans.into_iter().find_map(|[attack, support]| {
            let a = left.issue(attack[0], support[0], supplies)?;
            let b = right.issue(attack[1], support[1], supplies)?;
            a.kits().iter().zip(b.kits()).all(|(ours, theirs)| Ratings::of(ours).comparable(&Ratings::of(&theirs)))
                .then_some(Self { level, sides: [a, b] })
        })
    }

    /// Every armour piece fully modified, the same for everyone (the owner, 2026-12-17: "everyone
    /// should get +3 speed on all armor that can get it and another bonuses at random (but for
    /// everone the same)"): first `given` ([`given`]) on every piece that takes it, then each
    /// free place of a piece a modification it rolls ([`Side::rollable`]), by drop weight, from a
    /// generator seeded by the level and the two factions, so a matchup's kits are the same in
    /// every match and on the wiki. The two sides' pieces of one slot draw together, the same
    /// modification, while both take one; then each fills its places alone. After the balance
    /// check, which judges the uniforms themselves.
    fn dressed(mut self, given: &[u32]) -> Self {
        let [a, b] = self.factions();
        let seed = (u64::from(self.level.number()) << 16) | (u64::from(a) << 8) | u64::from(b);
        let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        for slot in 0..7 {
            for &id in given {
                for side in &mut self.sides {
                    if let Some(modified) = side.granted_at(slot, id) {
                        *side = modified;
                    }
                }
            }
        }
        for slot in 0..7 {
            loop {
                let [ours, theirs] = [0, 1].map(|side| self.sides[side].rollable(slot));
                let both: Vec<_> = ours.iter().copied().filter(|row| theirs.iter().any(|other| other.id == row.id)).collect();
                let (pool, drawn) = match (both.is_empty(), ours.is_empty(), theirs.is_empty()) {
                    (false, _, _) => (both, [true, true]),
                    (true, false, _) => (ours, [true, false]),
                    (true, true, false) => (theirs, [false, true]),
                    (true, true, true) => break,
                };
                let weights: Vec<u32> = pool.iter().map(|row| modifications::weight(row.drop_weight)).collect();
                let id = pool[rng.pick(&weights).expect("rolled modifications weigh")].id;
                for (side, draws) in self.sides.iter_mut().zip(drawn) {
                    if draws {
                        *side = side.granted_at(slot, id).expect("a rollable modification");
                    }
                }
            }
        }
        for side in &mut self.sides {
            for role in &mut side.roles {
                role.main.attachments = roulette::Attachments::issued(role.main.gun, &mut rng);
            }
        }
        self
    }

    fn all() -> Result<&'static [Self], GameDataError> {
        static PAIRS: OnceLock<Result<Vec<Pair>, GameDataError>> = OnceLock::new();
        PAIRS.get_or_init(|| {
            let provisions = Provisions::load(game_data::shared())?;
            let given = given(game_data::shared())?;
            let named: Vec<_> = counterparts(game_data::shared())?.into_iter().flatten().collect();
            let arsenal = arsenal(&super::weapon::derive(game_data::shared(), Dictionary::shared())?);
            let config = game_data::config(game_data::shared(), RULES_PATH)?;
            let rules = config.as_ref().and_then(|cfg| cfg.get("faction_wars"));
            let outfits = rules.and_then(|rows| rows.get("uniforms"));
            let sets = ArmourSets::shared().sets();
            let mut wardrobes: BTreeMap<(EquipmentLevel, u8), Uniform> = BTreeMap::new();
            if let Some(table) = outfits {
                for (key, value) in table.entries() {
                    let bad = || GameDataError(format!("{RULES_PATH}: invalid Faction Wars uniform {key}"));
                    let set = sets.iter().find(|set| set.key() == key).ok_or_else(bad)?;
                    let uniform = Uniform::of(set, &arsenal).filter(|u| !u.exoskeleton()).ok_or_else(bad)?
                        .with_packs(value.as_str().ok_or_else(bad)?)?;
                    if wardrobes.insert((uniform.level(), uniform.faction.id), uniform).is_some() {
                        return Err(GameDataError(format!("{RULES_PATH}: duplicate Faction Wars uniform {key}")));
                    }
                }
            } else {
                // Older data and the small test archive predate the role backpacks.
                for uniform in sets.iter().filter_map(|set| Uniform::of(set, &arsenal)).filter(|u| !u.exoskeleton()) {
                    let key = (uniform.level(), uniform.faction.id);
                    if wardrobes.get(&key).is_none_or(|current| {
                        uniform.has_second_pocket().cmp(&current.has_second_pocket())
                            .then_with(|| uniform.isolation.total_cmp(&current.isolation))
                            .then_with(|| current.protection.total_cmp(&uniform.protection)).is_gt()
                    }) {
                        wardrobes.insert(key, uniform);
                    }
                }
            }
            paint_uniforms(&mut wardrobes, rules.and_then(|rows| rows.get("camouflages")))?;
            let teams = wardrobes.values().collect::<Vec<_>>();
            let mut pairs = Vec::new();
            for (n, &left) in teams.iter().enumerate() {
                let level = left.level();
                for &right in teams[n + 1..].iter().filter(|other| other.level() == level) {
                    let picked = picked(
                        game_data::shared(), level, left.faction, right.faction, &arsenal, false,
                    )?;
                    if let Some(pair) = Pair::of(left, right, &provisions[&level], &named, picked) {
                        pairs.push(pair.dressed(&given));
                    }
                }
            }
            Ok(pairs)
        }).as_deref().map_err(Clone::clone)
    }

    fn factions(&self) -> [u8; 2] {
        let mut ids = [self.sides[0].faction.id, self.sides[1].faction.id];
        ids.sort_unstable();
        ids
    }
}

/// The two emblems on a room card, in team order. Every equipment level has
/// every meeting (checked at startup), so no roster is needed to deal a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Matchup([u8; 2]);

impl Matchup {
    pub fn factions(self) -> [u8; 2] {
        self.0
    }

    fn meetings(draws: impl Iterator<Item = &'static Pair>) -> Vec<[u8; 2]> {
        // A meeting with more than one eligible uniform is no more likely.
        let mut meetings: Vec<_> = draws.map(Pair::factions).collect();
        meetings.sort_unstable();
        meetings.dedup();
        meetings
    }

    pub(super) fn deal(below: &mut impl FnMut(usize) -> usize) -> Option<Self> {
        let meetings = Self::meetings(Pair::all().ok()?.iter());
        if meetings.is_empty() {
            return None;
        }
        let mut ids = meetings[below(meetings.len())];
        if below(2) != 0 {
            ids.swap(0, 1);
        }
        Some(Self(ids))
    }
}

#[derive(Clone, Copy)]
pub struct Teams([&'static Side; 2]);

/// All the match's possible draws in one public level. The wiki uses the
/// same profile writer as a joining player, with no personal skills.
pub fn previews(level: EquipmentLevel) -> impl Iterator<Item = [(u8, MatchProfile); 2]> {
    Pair::all().into_iter().flatten().filter(move |pair| pair.level == level).map(|pair| {
        let [left, right] = &pair.sides;
        let teams = Teams([left, right]);
        [0, 1].map(|team| {
            let mut profile = MatchProfile::from_loadout(
                "", team, loadouts::starter(), [0.0; skills::MODIFIERS], Dictionary::shared(), 1,
            );
            teams.arm(&mut profile);
            (teams.0[usize::from(team)].faction.id, profile)
        })
    })
}

/// Every Faction Wars kit gets full Athlete and Packrat. Top up only the
/// personal part of each modifier so a set bonus still applies, and an
/// already trained player or a returning profile never gets a second grant.
/// Neither skill changes equipment slots or ammunition counts.
fn train(profile: &mut MatchProfile) {
    let tree = skills::SkillsTree::shared();
    let ranks = [209, 202].map(|id| (id, tree.skill(id).expect("physical skill").levels_amount));
    let full = tree.modifiers(&ranks);
    let carry = bot_skills::MAX_CARRIED_WEIGHT;
    let penalty = skills::modifier_index("overweight_penalty").expect("Packrat modifier");
    for kit in &mut profile.kits {
        let own = loadouts::match_kit_skills(kit, &profile.items);
        kit.modifiers[carry] += (full[carry] - own[carry]).max(0.0);
        kit.modifiers[penalty] += (full[penalty] - own[penalty]).min(0.0);
    }
}

impl Teams {
    /// A match without a ballot (Player vs Bots) draws its own factions.
    pub fn draw(level: u16, seed: u32) -> Option<Self> {
        Self::for_match(level, seed, None)
    }

    /// Choose the kits at launch, when the roster determines their level.
    /// A voted meeting keeps both sides even if the data lists them in reverse.
    pub fn for_match(level: u16, seed: u32, matchup: Option<Matchup>) -> Option<Self> {
        let level = EquipmentLevel::from_match(level);
        let draws = Pair::all().ok()?.iter().filter(|pair| pair.level == level);
        let mut rng = Rng::new(u64::from(seed));
        let meeting = match matchup {
            Some(Matchup(mut ids)) => {
                ids.sort_unstable();
                ids
            }
            None => {
                let meetings = Matchup::meetings(draws.clone());
                *meetings.get(rng.below(meetings.len() as u32) as usize)?
            }
        };
        let mut choices = draws.filter(|pair| pair.factions() == meeting);
        let index = rng.below(choices.clone().count() as u32);
        let [left, right] = &choices.nth(index as usize)?.sides;
        let left_first = match matchup {
            Some(Matchup([first, _])) => left.faction.id == first,
            None => rng.below(2) == 0,
        };
        Some(Self(if left_first { [left, right] } else { [right, left] }))
    }

    /// The two teams' factions, team 0's and team 1's: the match's options carry them
    /// (`static_info::MatchOptions::factions`), and each game's hud heads its Tab list with them.
    pub fn factions(self) -> [u8; 2] {
        self.0.map(|side| side.faction.id)
    }

    /// Replace the match profile only. Retain personal skills and bring
    /// Athlete and Packrat up to the same rank for both roles.
    pub fn arm(self, profile: &mut MatchProfile) {
        // The options writer refuses invalid team numbers.
        let Some(team) = self.0.get(usize::from(profile.team)) else { return };
        profile.kits.truncate(KIT_COUNT);
        for index in profile.kits.len()..KIT_COUNT {
            profile.kits.push(MatchKit::empty(index as u32 + 1, ""));
        }
        let kits = team.kits();
        roulette::arm_kits(profile, |n| kits.get(n));
        train(profile);
        mark_uniform(profile, team);
        let name = format!("st_srp_hud_{}", team.faction.name.trim_start_matches("st_"));
        for kit in &mut profile.kits {
            kit.name.clone_from(&name);
        }
    }
}

pub fn check(data: &GameData) -> Result<(), GameDataError> {
    if super::maps::playable_in(super::maps::GameMode::FactionWars).next().is_some() {
        if counterparts(data)?.contains(&None) {
            return Err(GameDataError(format!("{}: {RULES_PATH}: a Faction Wars counterpart is no item", data.origin)));
        }
        // The owner, 2026-12-17: "all factions should fight all others too".
        // Of the factions that field a uniform at any level.
        let mut factions: Vec<u8> = Pair::all()?.iter().flat_map(Pair::factions).collect();
        factions.sort_unstable();
        factions.dedup();
        let arsenal = arsenal(&super::weapon::derive(data, Dictionary::shared())?);
        let faction = |id: u8| Dictionary::shared().factions.iter().find(|f| f.id == id).expect("a draw's faction");
        for level in EquipmentLevel::ALL {
            for (n, &left) in factions.iter().enumerate() {
                for &right in &factions[n + 1..] {
                    picked(data, level, faction(left), faction(right), &arsenal, true)?;
                    if !Pair::all()?.iter().any(|pair| pair.level == level && pair.factions() == [left, right]) {
                        return Err(GameDataError(format!(
                            "{}: Faction Wars has no draw of faction {left} against {right} at level {}",
                            data.origin, level.number()
                        )));
                    }
                }
            }
            if factions.len() < 2 {
                return Err(GameDataError(format!("{}: Faction Wars has no draw at level {}", data.origin, level.number())));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::match_msgs::static_info::{KIT_USABLE, MatchItem, WAR_FACTIONS};
    use crate::v026g::weapon_modules::{self, Fitted, Kind, Modules};
    use crate::v026g::{lobby, weapon_kit, weapons};

    /// Check the packed records a game receives, including coexistence of the modules.
    fn verify_gun(item: &MatchItem) {
        let gun = item.dict_id;
        let records = item.upgrades.iter().map(|record| lobby::Upgrade {
            id: record.id, a: record.unknown_4, value: record.unknown_8, param: record.param,
        }).collect::<Vec<_>>();
        let mut fitted = Fitted::default();
        for held in weapon_kit::unpack(&records).unwrap() {
            let kind = weapon_modules::kind_of_slot(held.param).unwrap();
            let module = u16::try_from(held.a).unwrap();
            assert!(Dictionary::shared().item(module).is_some());
            fitted = fitted.with(kind, Some(module));
        }
        let modules = Modules::shared();
        modules.check(gun, fitted).unwrap();
        let stock_scope = weapons::weapon(gun).is_some_and(|w| matches!(w.optic, weapons::Optic::Scope { .. }));
        if stock_scope {
            assert!(fitted.scope.is_none());
        }
        for (module, kind) in modules.fits(gun) {
            if kind == Kind::SecondSight || (stock_scope && kind == Kind::Scope) {
                continue;
            }
            if Dictionary::shared().item(module).is_some() && modules.check(gun, fitted.with(kind, Some(module))).is_ok() {
                assert!(fitted.of(kind).is_some(), "{gun} missing {kind:?}");
            }
        }
    }

    fn verify(teams: Teams, band: EquipmentLevel) {
        let [left, right] = teams.0;
        assert_ne!(left.faction.id, right.faction.id);
        // A gun the rules name for a matchup may be of another level; a uniform never is.
        for kit in left.kits().iter().chain(&right.kits()) {
            assert_ne!(Dictionary::shared().item(kit.main.gun).unwrap().category, category::PISTOLS);
            let suit = item_params(kit.armour[2].unwrap().piece).unwrap();
            assert_eq!(EquipmentLevel::from_grade(suit.match_making_level), band);
            assert!(kit.fits());
        }
        for (team, side) in teams.0.iter().enumerate() {
            let provisions = Provisions::load(game_data::shared()).unwrap();
            let preset = &provisions[&band];
            let kits = side.kits();
            assert_eq!(kits[0].pockets, preset.attack);
            assert_eq!(kits[1].pockets, preset.support);
            assert!(kits.iter().all(|kit| pocket_depth(kit) >= POCKET_DEPTH_LEAST));
            assert!(containers(&kits[1]) >= MIN_CONTAINERS);
            let mut profile = MatchProfile::from_loadout("member", team as u8, loadouts::starter(),
                [0.0; skills::MODIFIERS], Dictionary::shared(), 55);
            let mut late = profile.clone();
            late.name = "late".to_owned();
            late.kits.extend([MatchKit::empty(2, "second"), MatchKit::empty(3, "third")]);
            teams.arm(&mut profile);
            teams.arm(&mut late);
            assert_eq!(late.kits, profile.kits);
            assert_eq!(late.items, profile.items);
            assert_eq!(late.name, "late");
            assert_eq!(profile.kits.len(), KIT_COUNT);
            let [combat, anomaly] = kits;
            for slot in (0..7).filter(|&slot| slot != BACK) {
                assert_eq!(combat.armour[slot], anomaly.armour[slot]);
                assert_eq!(profile.kits[0].slots[slot], profile.kits[1].slots[slot]);
            }
            for (kit, supplied) in profile.kits.iter().zip(&kits) {
                assert_eq!(kit.state, KIT_USABLE);
                let carry = bot_skills::kit_carry(&profile.items, &kit.slots, &kit.modifiers);
                assert!(carry.weight < carry.capacity, "sprinting requires spare capacity: {carry:?}");
                assert!(kit.name.starts_with("st_srp_hud_") && kit.name.ends_with("_faction"));
                assert!(kit.slots[2].is_some() && kit.slots[8].is_some());
                let slots = kit.slots.map(|slot| slot.map(|(i, _)| profile.items[usize::from(i)].dict_id));
                assert_eq!(slots[7], Some(supplied.main.gun));
                verify_gun(&profile.items[usize::from(kit.slots[7].unwrap().0)]);
                assert_eq!(slots[usize::from(POCKET_SLOTS[0])], supplied.pockets[0]);
                for (slot, expected) in POCKET_SLOTS.into_iter().zip(supplied.pockets) {
                    if let Some(id) = slots[usize::from(slot)] {
                        assert_eq!(Some(id), expected);
                    }
                }
                for (id, piece) in slots[..7].iter().zip(supplied.armour) {
                    assert_eq!(*id, piece.map(|p| p.piece));
                }
            }
            for &(index, _) in profile.kits[0].slots[..7].iter().flatten() {
                let item = &profile.items[usize::from(index)];
                for held in &item.upgrades {
                    let mark = u16::try_from(held.unknown_4).unwrap();
                    if held.param == modifications::CAMO_SLOT {
                        assert_eq!(Some(mark), side.camouflage);
                    } else {
                        assert!(prices::sellers(mark).iter().any(|row| row.faction_id == side.faction.id));
                    }
                    assert!(modifications::upgrade_slots(item.dict_id, mark).contains(&held.param));
                }
            }
            for item in &profile.items {
                let id = item_params(item.dict_id).unwrap().faction;
                let dict = Dictionary::shared();
                // The rules may name another faction's gun for a matchup; what is worn is its own.
                let gun = kits.iter().any(|kit| kit.main.gun == item.dict_id);
                assert!(id == side.faction.id || id == 0 || gun || dict.is_stack(item.dict_id));
            }
        }
    }

    #[test]
    fn an_edge_on_one_stat_requires_a_tradeoff_somewhere_else() {
        let mut a = Ratings { utility: [0.0; 11], protection: BTreeMap::new() };
        let mut b = Ratings { utility: [0.0; 11], protection: BTreeMap::new() };
        assert!(a.comparable(&b));
        a.protection.insert((BodyPart::Front, HitType::Ranged), 0.6);
        assert!(!b.comparable(&a));
        b.utility[0] = 1.0;
        assert!(b.comparable(&a));
        a.utility[0] = 1.0;
        assert!(!a.comparable(&b));
        b.protection.insert((BodyPart::Front, HitType::Fire), 0.4);
        assert!(a.comparable(&b));
    }

    #[test]
    fn one_medkit_first_and_no_duplicate_supply() {
        assert!(Provisions::parse("medkit bandages base_trap").is_ok());
        for invalid in ["", "bandages medkit", "medkit medkit", "medkit bandages bandages", "medkit absent"] {
            assert!(Provisions::parse(invalid).is_err());
        }
    }

    #[test]
    fn issued_training_tops_up_partial_ranks_once_and_preserves_other_skills() {
        let teams = Teams::draw(15, 123).unwrap();
        let tree = skills::SkillsTree::shared();
        let full = [209, 202].map(|id| (id, tree.skill(id).unwrap().levels_amount));
        for ranks in [[(209, 0), (202, 0)], [(209, 2), (202, 3)], full] {
            let mut own = tree.modifiers(&ranks);
            let mut expected = tree.modifiers(&full);
            let speed = skills::modifier_index("movement_speed").unwrap();
            own[speed] = 0.05;
            expected[speed] = 0.05;
            let mut profile = MatchProfile::from_loadout("member", 0, loadouts::starter(),
                own, Dictionary::shared(), 55);
            profile.kits.truncate(1);
            teams.arm(&mut profile);
            let first = profile.kits.clone();
            teams.arm(&mut profile);
            assert_eq!(profile.kits, first);
            for (index, kit) in profile.kits.iter().enumerate() {
                let actual = loadouts::match_kit_skills(kit, &profile.items);
                for (i, &value) in actual.iter().enumerate() {
                    let want = if index > 0 && i == speed { 0.0 } else { expected[i] };
                    assert!((value - want).abs() < 1e-5, "kit {index} modifier {i}: {value} vs {want}");
                }
            }
        }
    }

    /// The small archive has Scavengers versus Black Market at level 1 and
    /// Renaissance versus Fringe at 2 and 3. Check every available pairing,
    /// including the refusal to silently substitute another pair.
    #[test]
    fn ballots_keep_the_advertised_factions_or_refuse_unavailable_kits() {
        let draws = Pair::all().unwrap();
        let meetings = Matchup::meetings(draws.iter());
        assert!(!meetings.is_empty());
        for (index, [a, b]) in meetings.into_iter().enumerate() {
            for (flip, order) in [[a, b], [b, a]].into_iter().enumerate() {
                let mut picks = [index, flip].into_iter();
                let matchup = Matchup::deal(&mut |_| picks.next().unwrap()).unwrap();
                assert_eq!(matchup.factions(), order);
                for grade in [0, 6, 7, 10, 11, 15] {
                    let level = EquipmentLevel::from_match(grade);
                    let teams = Teams::for_match(grade, u32::from(grade) + 1, Some(matchup));
                    if draws.iter().any(|pair| pair.level == level && pair.factions() == [a, b]) {
                        let teams = teams.expect("an advertised pair with kits at this level");
                        assert_eq!(teams.factions(), order);
                        verify(teams, level);
                    } else {
                        assert!(teams.is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn uniform_colours_are_distinct_and_cover_every_faction() {
        let dictionary = Dictionary::shared();
        let guns = arsenal(&crate::v026g::weapon::derive(game_data::shared(), dictionary).unwrap());
        let mut uniforms: BTreeMap<_, _> = ArmourSets::shared().sets().iter()
            .filter_map(|set| Uniform::of(set, &guns))
            .filter(|u| matches!(short(u.faction), "scavengers" | "black_market"))
            .map(|u| ((u.level(), u.faction.id), u)).collect();
        // Stock data lacks the atlas. Use two ordinary paints from another faction's shop.
        let paints = |scav: &str, market: &str| ConfigValue::Named(vec![
            ("scavengers".into(), ConfigValue::String(scav.into())),
            ("black_market".into(), ConfigValue::String(market.into())),
        ]);
        let valid = paints("camo_denim", "camo_camouflage_green");
        paint_uniforms(&mut uniforms, Some(&valid)).unwrap();
        for uniform in uniforms.values() {
            let expected = valid.get(short(uniform.faction)).unwrap().as_str().unwrap();
            assert_eq!(uniform.camouflage, Some(dictionary.item_named(expected).unwrap().dict_id));
        }
        for invalid in [
            paints("camo_denim", "camo_denim"),
            paints("camo_denim", "medkit"),
            paints("unknown", "camo_denim"),
            ConfigValue::Named(vec![("scavengers".into(), ConfigValue::String("camo_denim".into()))]),
            ConfigValue::Named(vec![("unknown".into(), ConfigValue::String("camo_denim".into()))]),
        ] {
            assert!(paint_uniforms(&mut uniforms, Some(&invalid)).is_err());
        }
    }

    #[test]
    fn both_roles_share_their_factions_uniform() {
        for grade in [0, 6, 7, 10, 11, 15] {
            verify(Teams::draw(grade, 123).expect("two playable factions"), EquipmentLevel::from_match(grade));
        }
    }

    #[test]
    #[ignore = "needs SRP_GAME_DATA, run alone with the players' data"]
    fn all_live_pairings() {
        crate::v026g::game_data::init().unwrap();
        ballots_keep_the_advertised_factions_or_refuse_unavailable_kits();
        let dictionary = Dictionary::shared();
        let rules = game_data::config(game_data::shared(), RULES_PATH).unwrap().unwrap();
        let paints = rules.get("faction_wars").unwrap().get("camouflages");
        let mut colours = BTreeMap::new();
        for level in EquipmentLevel::ALL {
            let mut count = 0;
            let mut uniforms = BTreeMap::new();
            for pair in Pair::all().unwrap().iter().filter(|p| p.level == level) {
                let [left, right] = &pair.sides;
                let guns = |side: &Side| side.kits().map(|kit| dictionary.item(kit.main.gun).unwrap().name.as_str());
                println!("level {}: {} {:?} vs {} {:?}", pair.level.number(), left.faction.name, guns(left),
                    right.faction.name, guns(right));
                for (n, side) in pair.sides.iter().enumerate() {
                    let mut profile = MatchProfile::from_loadout("member", n as u8, loadouts::starter(),
                        [0.0; skills::MODIFIERS], dictionary, 1);
                    Teams([left, right]).arm(&mut profile);
                    let look = profile.kits[0].slots[..7].iter().map(|slot| {
                        let item = &profile.items[usize::from(slot.as_ref()?.0)];
                        Some((item.dict_id, item.upgrades.clone()))
                    }).collect::<Vec<_>>();
                    let faction = side.faction.id;
                    if let Some(paints) = paints {
                        let name = paints.get(short(side.faction)).unwrap().as_str().unwrap();
                        let colour = dictionary.item_named(name).unwrap().dict_id;
                        assert_eq!(*colours.entry(faction).or_insert(colour), colour);
                        for slot in PAINTED {
                            let (_, upgrades) = look[slot].as_ref().expect("vest and trousers");
                            let paint = upgrades.iter().filter(|r| r.param == modifications::CAMO_SLOT)
                                .map(|r| r.unknown_4).collect::<Vec<_>>();
                            assert_eq!(paint, [u32::from(colour)]);
                        }
                        println!("  {} vest and trousers: {name}", short(side.faction));
                    }
                    let bags = side.packs.map(|p| p.expect("each role has a backpack").piece);
                    assert_ne!(bags[0], bags[1]);
                    if let Some(previous) = uniforms.insert(faction, (look.clone(), bags)) {
                        assert_eq!(previous, (look.clone(), bags), "uniform changed with opponent");
                    }
                    let badge = look[2].as_ref().unwrap().1.iter().find(|r| r.param == modifications::DECAL_SLOTS[0])
                        .expect("a faction badge on the vest");
                    if let Some((_, helmet)) = &look[0] {
                        assert_eq!(helmet.as_slice(), &[*badge]);
                    }
                    assert_ne!(side.roles[0].main.gun, side.roles[1].main.gun);
                    for (n, kit) in side.kits().iter().enumerate() {
                        let set = ArmourSets::shared().piece(kit.armour[2].unwrap().piece).unwrap().0.key();
                        let slots = kit.slots(&[0.0; skills::MODIFIERS]);
                        let items: Vec<_> = slots.iter().enumerate().filter_map(|(slot, &held)| {
                            let (id, count) = held?;
                            Some(format!("{slot}:{}:{count}", dictionary.item(id)?.name))
                        }).collect();
                        println!("  {} kit {} depth {} containers {} {} {:?}", set, n + 1, pocket_depth(kit), containers(kit), items.join(" "), kit.main.attachments);
                    }
                }
                verify(Teams([left, right]), level);
                verify(Teams([right, left]), level);
                count += 1;
            }
            let factions = WAR_FACTIONS.count();
            assert_eq!(uniforms.len(), factions);
            assert_eq!(count, factions * (factions - 1) / 2, "missing matchup in {level:?}");
        }
        if paints.is_some() {
            assert_eq!(colours.values().collect::<std::collections::BTreeSet<_>>().len(), WAR_FACTIONS.count());
        }
    }
}

