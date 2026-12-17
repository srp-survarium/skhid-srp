//! Faction Wars supplies combat and anomaly kits per faction. The draw belongs
//! to the match, including late joins.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::OnceLock;

use binary_config_parser::tree::ConfigValue;

use super::armour::{self, BodyPart, HitType};
use super::armour_sets::{ArmourSet, ArmourSets};
use super::dictionary::{Dictionary, Faction};
use super::drops::Rng;
use super::equipment_level::EquipmentLevel;
use super::game_data::{self, GameData, GameDataError};
use super::item_params::{covered_slots, item_params};
use super::loadouts::{self, KitLayout, POCKET_SLOTS, category};
use super::{bot_skills, skills};
use super::lobby::rooms::RULES_PATH;
use super::match_msgs::static_info::{MatchKit, MatchProfile};
use super::modifications::{self, Modification, Modifications};
use super::roulette::{self, Band, Dealt, Piece, Pool};
use super::weapon::Weapon;

const KIT_COUNT: usize = 2;
/// The owner, 2026-12-17: "single medkit is just too low, for comfortable play there should at
/// least be 2, preferrably 3". Every issued kit's pockets are this deep before personal skills,
/// or the least where the kit would not be carried so.
const POCKET_DEPTH: u32 = 3;
const POCKET_DEPTH_LEAST: u32 = 2;
/// A Support kit carries artifacts: at least this many containers (the owner, 2026-12-17, on a
/// Support of none against one of two; "it is fine for firefighter to be less on artifacts"
/// than Pilgrim's three).
const SUPPORT_CONTAINERS: u32 = 1;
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

#[derive(Clone)]
struct Uniform {
    faction: &'static Faction,
    grade: u8,
    armour: [Option<Piece>; 7],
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
        Self::equipped(faction, set.level(), armour, guns)
    }

    fn equipped(
        faction: &'static Faction, grade: u8, armour: [Option<Piece>; 7], guns: Vec<(roulette::Gun, Handling)>,
    ) -> Option<Self> {
        let torso = armour[2]?.piece;
        let chest = armour::all().iter().find(|row| row.dict_id == torso)?;
        let rating = |kind| chest.protection.iter()
            .find(|&&(part, hit, _)| part == BodyPart::Front && hit == kind)
            .map_or(0.0, |&(_, _, value)| value);
        (!guns.is_empty()).then_some(Self {
            faction, grade, armour, guns,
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

    /// Keep a single-set faction recognizable. Only its own or neutral packs
    /// in this equipment level can replace its back piece. The normal layout
    /// calculation removes a set bonus if the original pack was required.
    fn backpacks(&self) -> Vec<Self> {
        if self.armour.iter().flatten().any(|p| covered_slots(p.piece).contains(&3)) {
            return Vec::new();
        }
        let dictionary = Dictionary::shared();
        dictionary.items.iter().filter_map(|item| {
            let id = item.dict_id;
            if item.form_of.is_some() || item.is_premium || !dictionary.fits(id, 3)
                || self.armour[3].is_some_and(|p| p.piece == id)
                || covered_slots(id).iter().any(|&slot| self.armour[usize::from(slot)].is_some())
            {
                return None;
            }
            let params = item_params(id)?;
            if (params.faction != 0 && params.faction != self.faction.id)
                || EquipmentLevel::from_grade(params.match_making_level) != self.level()
            {
                return None;
            }
            let mut armour = self.armour;
            armour[3] = Some(Piece { piece: id, bonuses: Default::default() });
            Self::equipped(self.faction, self.grade, armour, self.guns.clone())
        }).collect()
    }

    /// The kit as issued: pockets [`POCKET_DEPTH`] deep, else [`POCKET_DEPTH_LEAST`],
    /// `containers` artifact containers at least, then carried ([`roulette::relieved`]). `None`
    /// when its pieces cannot take that.
    fn kit(&self, main: roulette::Gun, pockets: Supplies, containers: u32) -> Option<Dealt> {
        (POCKET_DEPTH_LEAST..=POCKET_DEPTH).rev().find_map(|depth| {
            let kit = raised(Dealt { main, armour: self.armour, pockets }, POCKET_DEPTH_PATH, depth, pocket_depth)?;
            let kit = roulette::relieved(raised(kit, CONTAINERS_PATH, containers, self::containers)?);
            kit.fits().then_some(kit)
        })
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

/// `kit` with `id` on its piece in `slot`, where the piece takes it beside what it holds and the
/// kit is still carried.
fn granted_at(mut kit: Dealt, slot: usize, id: u32) -> Option<Dealt> {
    let piece = kit.armour[slot].as_mut()?;
    piece.bonuses = piece.bonuses.with(piece.piece, id)?;
    kit.fits().then_some(kit)
}

/// What a draw may give the piece in `slot` of `kit`: a modification it rolls
/// ([`Modifications::candidates`]) that pays nothing (the mode's pay counts no worn item) and
/// leaves the kit carried (an ammo bag's rounds weigh).
fn rollable(kit: &Dealt, slot: usize) -> Vec<&'static Modification> {
    let Some(piece) = kit.armour[slot] else { return Vec::new() };
    let held: Vec<u32> = piece.bonuses.modifications().into_iter().map(|(id, _)| id).collect();
    Modifications::shared().candidates(piece.piece, &held).into_iter()
        .filter(|row| !row.pays() && granted_at(*kit, slot, row.id).is_some())
        .collect()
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

fn balanced(kits: [&Dealt; 4]) -> bool {
    let stats = kits.map(Ratings::of);
    stats.iter().enumerate().all(|(i, a)| {
        stats[i + 1..].iter().all(|b| a.comparable(b))
    })
}


/// A faction's two uniforms of one draw: Attack's, and Support's.
struct Roles {
    combat: Uniform,
    anomaly: Uniform,
}

struct Side {
    faction: &'static Faction,
    kits: [Dealt; KIT_COUNT],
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
        left: &Roles, right: &Roles, supplies: &Provisions, named: &[[u16; 2]],
        picked: Option<[[roulette::Gun; 2]; 2]>,
    ) -> Option<Self> {
        let level = left.combat.level();
        if level != right.combat.level() || left.combat.faction.id == right.combat.faction.id {
            return None;
        }
        let rank = |class: u8| ATTACK_CLASSES.iter().position(|&each| each == class);
        let anomaly = duels(&left.anomaly, &right.anomaly, named);
        let mut plans: Vec<(Duel, Duel)> = duels(&left.combat, &right.combat, named).into_iter()
            .flat_map(|attack| anomaly.iter().map(move |&support| (attack, support)))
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
            let side = |roles: &Roles, n: usize| Some(Side {
                faction: roles.combat.faction,
                kits: [
                    roles.combat.kit(attack[n], supplies.attack, 0)?,
                    roles.anomaly.kit(support[n], supplies.support, SUPPORT_CONTAINERS)?,
                ],
            });
            let sides = [side(left, 0)?, side(right, 1)?];
            let [a, b] = &sides;
            balanced([&a.kits[0], &a.kits[1], &b.kits[0], &b.kits[1]]).then_some(Self { level, sides })
        })
    }

    /// Every armour piece fully modified, the same for everyone (the owner, 2026-12-17: "everyone
    /// should get +3 speed on all armor that can get it and another bonuses at random (but for
    /// everone the same)"): first `given` ([`given`]) on every piece that takes it, then each
    /// free place of a piece a modification it rolls ([`rollable`]), by drop weight, from a
    /// generator seeded by the level and the two factions, so a matchup's kits are the same in
    /// every match and on the wiki. A role's two pieces of one slot draw together, the same
    /// modification, while both take one; then each fills its places alone. After the balance
    /// check, which judges the uniforms themselves.
    fn dressed(mut self, given: &[u32]) -> Self {
        let [a, b] = self.factions();
        let seed = (u64::from(self.level.number()) << 16) | (u64::from(a) << 8) | u64::from(b);
        let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        for role in 0..KIT_COUNT {
            for slot in 0..7 {
                for &id in given {
                    for side in &mut self.sides {
                        if let Some(kit) = granted_at(side.kits[role], slot, id) {
                            side.kits[role] = kit;
                        }
                    }
                }
            }
            for slot in 0..7 {
                loop {
                    let [ours, theirs] = [0, 1].map(|side| rollable(&self.sides[side].kits[role], slot));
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
                            side.kits[role] = granted_at(side.kits[role], slot, id).expect("a rollable modification");
                        }
                    }
                }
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
            let uniforms: Vec<_> = ArmourSets::shared().sets().iter()
                .filter_map(|set| Uniform::of(set, &arsenal))
                .filter(|uniform| !uniform.exoskeleton())
                .collect();
            // One pair of uniforms for a faction at a level, to balance and to keep in the head
            // (the owner, 2026-12-17): Support wears its most insulated set, the less protected
            // on a tie, Attack its highest-grade set of the others, the better protected on a
            // tie. Each further Attack set stands in only where the one before it has no draw.
            let mut wardrobes: BTreeMap<(EquipmentLevel, u8), Vec<&Uniform>> = BTreeMap::new();
            for uniform in &uniforms {
                wardrobes.entry((uniform.level(), uniform.faction.id)).or_default().push(uniform);
            }
            let teams: Vec<(EquipmentLevel, Vec<Roles>)> = wardrobes.into_iter().map(|((level, _), mut sets)| {
                if let [only] = sets[..] {
                    return (level, only.backpacks().into_iter()
                        .map(|pack| Roles { combat: only.clone(), anomaly: pack }).collect());
                }
                sets.sort_by(|a, b| b.isolation.total_cmp(&a.isolation).then_with(|| a.protection.total_cmp(&b.protection)));
                let anomaly = sets.remove(0);
                sets.sort_by(|a, b| b.grade.cmp(&a.grade).then_with(|| b.protection.total_cmp(&a.protection)));
                (level, sets.into_iter().map(|combat| Roles { combat: combat.clone(), anomaly: anomaly.clone() }).collect())
            }).collect();
            let mut pairs = Vec::new();
            for (n, (level, ours)) in teams.iter().enumerate() {
                for (_, theirs) in teams[n + 1..].iter().filter(|(other, _)| other == level) {
                    let (Some(left), Some(right)) = (ours.first(), theirs.first()) else { continue };
                    let picked = picked(
                        game_data::shared(), *level, left.combat.faction, right.combat.faction, &arsenal, false,
                    )?;
                    let mut meetings: Vec<(usize, usize)> = (0..ours.len())
                        .flat_map(|i| (0..theirs.len()).map(move |j| (i, j))).collect();
                    meetings.sort_by_key(|&(i, j)| (i + j, i));
                    pairs.extend(meetings.into_iter().find_map(|(i, j)| {
                        Pair::of(&ours[i], &theirs[j], &provisions[level], &named, picked)
                    }).map(|pair| pair.dressed(&given)));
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

impl Teams {
    /// Pick two factions of the match's band, each pairing of factions as likely as another,
    /// then one of their draws, then assign its sides at random. A level-zero starter uses the
    /// low band.
    pub fn draw(level: u16, seed: u32) -> Option<Self> {
        let level = EquipmentLevel::from_match(level);
        let draws = || Pair::all().ok().into_iter().flatten().filter(move |pair| pair.level == level);
        let mut factions: Vec<[u8; 2]> = draws().map(Pair::factions).collect();
        factions.sort_unstable();
        factions.dedup();
        let mut rng = Rng::new(u64::from(seed));
        let meeting = *factions.get(rng.below(factions.len() as u32) as usize)?;
        let mut choices = draws().filter(|pair| pair.factions() == meeting);
        let index = rng.below(choices.clone().count() as u32);
        let [left, right] = &choices.nth(index as usize)?.sides;
        Some(Self(if rng.below(2) == 0 { [left, right] } else { [right, left] }))
    }

    /// The two teams' factions, team 0's and team 1's: the match's options carry them
    /// (`static_info::MatchOptions::factions`), and each game's hud heads its Tab list with them.
    pub fn factions(self) -> [u8; 2] {
        self.0.map(|side| side.faction.id)
    }

    /// Replace the match profile only. Keep the skills of each existing
    /// profile and offer the same two choices to every account.
    pub fn arm(self, profile: &mut MatchProfile) {
        // The options writer refuses invalid team numbers.
        let Some(team) = self.0.get(usize::from(profile.team)) else { return };
        profile.kits.truncate(KIT_COUNT);
        for index in profile.kits.len()..KIT_COUNT {
            profile.kits.push(MatchKit::empty(index as u32 + 1, ""));
        }
        roulette::arm_kits(profile, |n| team.kits.get(n));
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
    use crate::v026g::match_msgs::static_info::KIT_USABLE;

    fn verify(teams: Teams, band: EquipmentLevel) {
        let [left, right] = teams.0;
        assert_ne!(left.faction.id, right.faction.id);
        // A gun the rules name for a matchup may be of another level; a uniform never is.
        for kit in left.kits.iter().chain(&right.kits) {
            assert_ne!(Dictionary::shared().item(kit.main.gun).unwrap().category, category::PISTOLS);
            let suit = item_params(kit.armour[2].unwrap().piece).unwrap();
            assert_eq!(EquipmentLevel::from_grade(suit.match_making_level), band);
            assert!(kit.fits());
        }
        for (team, side) in teams.0.iter().enumerate() {
            let provisions = Provisions::load(game_data::shared()).unwrap();
            let preset = &provisions[&band];
            assert_eq!(side.kits[0].pockets, preset.attack);
            assert_eq!(side.kits[1].pockets, preset.support);
            assert!(side.kits.iter().all(|kit| pocket_depth(kit) >= POCKET_DEPTH_LEAST));
            assert!(containers(&side.kits[1]) >= SUPPORT_CONTAINERS);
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
            let [combat, anomaly] = side.kits;
            let worn = combat.armour.iter().flatten().map(|piece| piece.piece);
            assert!(ArmourSets::shared().whole(worn).is_some());
            let piece = |kit: &Dealt, slot: usize| kit.armour[slot].map(|p| p.piece);
            if piece(&combat, 2) == piece(&anomaly, 2) {
                assert_ne!(piece(&combat, 3), piece(&anomaly, 3));
                let mut changed = combat.armour.map(|p| p.map(|x| x.piece));
                changed[3] = anomaly.armour[3].map(|p| p.piece);
                assert_eq!(changed, anomaly.armour.map(|p| p.map(|x| x.piece)));
            } else {
                let worn = anomaly.armour.iter().flatten().map(|piece| piece.piece);
                assert!(ArmourSets::shared().whole(worn).is_some());
            }
            for (kit, supplied) in profile.kits.iter().zip(&side.kits) {
                assert_eq!(kit.state, KIT_USABLE);
                assert!(kit.name.starts_with("st_srp_hud_") && kit.name.ends_with("_faction"));
                assert!(kit.slots[2].is_some() && kit.slots[8].is_some());
                let slots = kit.slots.map(|slot| slot.map(|(i, _)| profile.items[usize::from(i)].dict_id));
                assert_eq!(slots[7], Some(supplied.main.gun));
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
            for item in &profile.items {
                let id = item_params(item.dict_id).unwrap().faction;
                let dict = Dictionary::shared();
                // The rules may name another faction's gun for a matchup; what is worn is its own.
                let gun = side.kits.iter().any(|kit| kit.main.gun == item.dict_id);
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
    fn two_distinct_uniforms_and_matched_choices_per_side() {
        for grade in [0, 6, 7, 10, 11, 15] {
            verify(Teams::draw(grade, 123).expect("two playable factions"), EquipmentLevel::from_match(grade));
        }
    }

    #[test]
    #[ignore = "needs SRP_GAME_DATA, run alone with the players' data"]
    fn all_live_pairings() {
        crate::v026g::game_data::init().unwrap();
        let dictionary = Dictionary::shared();
        for level in EquipmentLevel::ALL {
            let mut count = 0;
            for pair in Pair::all().unwrap().iter().filter(|p| p.level == level) {
                let [left, right] = &pair.sides;
                let guns = |side: &Side| side.kits.map(|kit| dictionary.item(kit.main.gun).unwrap().name.as_str());
                println!("level {}: {} {:?} vs {} {:?}", pair.level.number(), left.faction.name, guns(left),
                    right.faction.name, guns(right));
                for side in &pair.sides {
                    for (n, kit) in side.kits.iter().enumerate() {
                        let worn = kit.armour.iter().flatten().map(|piece| piece.piece);
                        let set = ArmourSets::shared().whole(worn).map_or("backpack", |set| set.key());
                        let slots = kit.slots(&[0.0; skills::MODIFIERS]);
                        let items: Vec<_> = slots.iter().enumerate().filter_map(|(slot, &held)| {
                            let (id, count) = held?;
                            Some(format!("{slot}:{}:{count}", dictionary.item(id)?.name))
                        }).collect();
                        println!("  {} kit {} depth {} containers {} {}", set, n + 1, pocket_depth(kit), containers(kit), items.join(" "));
                    }
                }
                verify(Teams([left, right]), level);
                verify(Teams([right, left]), level);
                count += 1;
            }
            assert!(count > 0, "no matchup in {level:?}");
        }
    }
}

