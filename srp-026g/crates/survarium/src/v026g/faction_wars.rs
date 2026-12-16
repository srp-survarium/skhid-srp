//! Faction Wars supplies combat and anomaly kits per faction. The draw belongs
//! to the match, including late joins.

#![forbid(unsafe_code)]

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::sync::OnceLock;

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
use super::roulette::{self, Band, Dealt, Piece, Pool};

const KIT_COUNT: usize = 2;
type Choice = (u8, u8); // category and original grade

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

struct Uniform {
    faction: &'static Faction,
    grade: u8,
    armour: [Option<Piece>; 7],
    isolation: f32,
    protection: f32,
    kits: BTreeMap<Choice, roulette::Gun>,
}

impl Uniform {
    fn of(set: &ArmourSet) -> Option<Self> {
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
        Self::equipped(faction, set.level(), armour)
    }

    fn equipped(
        faction: &'static Faction, grade: u8, armour: [Option<Piece>; 7],
    ) -> Option<Self> {
        let dictionary = Dictionary::shared();
        let torso = armour[2]?.piece;
        let chest = armour::all().iter().find(|row| row.dict_id == torso)?;
        let rating = |kind| chest.protection.iter()
            .find(|&&(part, hit, _)| part == BodyPart::Front && hit == kind)
            .map_or(0.0, |&(_, _, value)| value);
        let band = Band::ALL.into_iter().find(|b| b.equipment_level() == EquipmentLevel::from_grade(grade))?;
        let mut kits = BTreeMap::new();
        for main in Pool::shared().band(band).guns() {
            let gun = item_params(main.gun)?;
            let class = dictionary.item(main.gun)?.category;
            if gun.faction != faction.id || class == category::PISTOLS {
                continue;
            }
            kits.entry((class, gun.match_making_level)).or_insert(*main);
        }
        (!kits.is_empty()).then_some(Self {
            faction, grade, armour, kits,
            isolation: rating(HitType::Fire),
            protection: rating(HitType::Ranged),
        })
    }

    fn same_pool(&self, other: &Self) -> bool {
        self.faction.id == other.faction.id
            && EquipmentLevel::from_grade(self.grade) == EquipmentLevel::from_grade(other.grade)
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
            if item.like.is_some() || item.form_of.is_some() || item.is_premium || !dictionary.fits(id, 3)
                || self.armour[3].is_some_and(|p| p.piece == id)
                || covered_slots(id).iter().any(|&slot| self.armour[usize::from(slot)].is_some())
            {
                return None;
            }
            let params = item_params(id)?;
            if (params.faction != 0 && params.faction != self.faction.id)
                || EquipmentLevel::from_grade(params.match_making_level) != EquipmentLevel::from_grade(self.grade)
            {
                return None;
            }
            let mut armour = self.armour;
            armour[3] = Some(Piece { piece: id, bonuses: Default::default() });
            Self::equipped(self.faction, self.grade, armour)
        }).collect()
    }

    fn deal(&self, pockets: Supplies) -> BTreeMap<Choice, Dealt> {
        self.kits.iter().filter_map(|(&key, &main)| {
            let kit = roulette::relieved(Dealt { main, armour: self.armour, pockets });
            kit.fits().then_some((key, kit))
        }).collect()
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

fn balanced(kits: [&Dealt; 4]) -> bool {
    let stats = kits.map(Ratings::of);
    stats.iter().enumerate().all(|(i, a)| {
        stats[i + 1..].iter().all(|b| a.comparable(b))
    })
}

struct Roles {
    faction: &'static Faction,
    grade: u8,
    combat: BTreeMap<Choice, Dealt>,
    anomaly: BTreeMap<Choice, Dealt>,
    variation: Variation,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Variation {
    Uniform,
    Backpack,
}

impl Roles {
    fn deal(combat: &Uniform, anomaly: &Uniform, supplies: &Provisions) -> Self {
        Self {
            faction: combat.faction,
            grade: combat.grade,
            combat: combat.deal(supplies.attack),
            anomaly: anomaly.deal(supplies.support),
            variation: if combat.armour[2] == anomaly.armour[2] { Variation::Backpack } else { Variation::Uniform },
        }
    }
}

struct Side {
    faction: &'static Faction,
    kits: [Dealt; KIT_COUNT],
}

struct Pair {
    level: EquipmentLevel,
    sides: [Side; 2],
}

/// Both factions must be able to carry the corresponding choice with
/// that role's actual uniform. Prefer two classes over repeating one.
fn choices(
    grade: u8,
    combat: impl Iterator<Item = Choice>,
    anomaly: impl Iterator<Item = Choice> + Clone,
) -> Option<[Choice; KIT_COUNT]> {
    combat.flat_map(|a| anomaly.clone().filter(move |&b| b != a).map(move |b| [a, b]))
        .min_by_key(|&[a, b]| (a.0 == b.0, a.1.abs_diff(grade), Reverse(b.1)))
}

impl Pair {
    fn of(left: &Roles, right: &Roles) -> Option<Self> {
        let grade = left.grade;
        if grade != right.grade || left.faction.id == right.faction.id {
            return None;
        }
        let combat = left.combat.keys().copied().filter(|key| right.combat.contains_key(key));
        let anomaly = left.anomaly.keys().copied().filter(|key| right.anomaly.contains_key(key));
        let [first, second] = choices(grade, combat.clone(), anomaly.clone()).or_else(|| {
            // A single uniform may have only one matching primary. The
            // backpack still changes and both teams keep the exact grade.
            if left.variation == Variation::Uniform && right.variation == Variation::Uniform {
                return None;
            }
            combat.filter(|key| anomaly.clone().any(|k| k == *key))
                .min_by_key(|&(_, tier)| tier.abs_diff(grade)).map(|key| [key; KIT_COUNT])
        })?;
        let sides = [left, right].map(|roles| Side {
            faction: roles.faction,
            kits: [roles.combat[&first], roles.anomaly[&second]],
        });
        let [a, b] = &sides;
        balanced([&a.kits[0], &a.kits[1], &b.kits[0], &b.kits[1]])
            .then_some(Self { level: EquipmentLevel::from_grade(grade), sides })
    }

    fn all() -> Result<&'static [Self], GameDataError> {
        static PAIRS: OnceLock<Result<Vec<Pair>, GameDataError>> = OnceLock::new();
        PAIRS.get_or_init(|| {
            let provisions = Provisions::load(game_data::shared())?;
            let uniforms: Vec<_> = ArmourSets::shared().sets().iter().filter_map(Uniform::of).collect();
            let mut roles = Vec::new();
            for combat in &uniforms {
                let supplies = &provisions[&EquipmentLevel::from_grade(combat.grade)];
                let pool = uniforms.iter().filter(|u| combat.same_pool(u));
                if pool.clone().count() == 1 {
                    for pack in combat.backpacks() {
                        roles.push(Roles::deal(combat, &pack, supplies));
                    }
                    continue;
                }
                // Reserve the most insulated suit for anomaly play. Break
                // ties by leaving the better protected one for combat.
                if let Some(anomaly) = pool.max_by(|a, b| a.isolation.total_cmp(&b.isolation)
                    .then_with(|| b.protection.total_cmp(&a.protection)))
                    && anomaly.armour[2] != combat.armour[2]
                {
                    roles.push(Roles::deal(combat, anomaly, supplies));
                }
            }
            let mut pairs = Vec::new();
            for (i, left) in roles.iter().enumerate() {
                for right in &roles[i + 1..] {
                    pairs.extend(Pair::of(left, right));
                }
            }
            Ok(pairs)
        }).as_deref().map_err(Clone::clone)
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
    /// Pick one of the eligible pairings in the match's band, then
    /// assign its sides at random. A level-zero starter uses the low band.
    pub fn draw(level: u16, seed: u32) -> Option<Self> {
        let level = EquipmentLevel::from_match(level);
        let mut choices = Pair::all().ok()?.iter().filter(|pair| pair.level == level);
        let mut rng = Rng::new(u64::from(seed));
        let index = rng.below(choices.clone().count() as u32);
        let [left, right] = &choices.nth(index as usize)?.sides;
        Some(Self(if rng.below(2) == 0 { [left, right] } else { [right, left] }))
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
        for level in EquipmentLevel::ALL {
            if !Pair::all()?.iter().any(|pair| pair.level == level) {
                return Err(GameDataError(format!(
                    "{}: no combat and anomaly matchup at level {}", data.origin, level.number()
                )));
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
        let class_level = |id| {
            let item = Dictionary::shared().item(id).unwrap();
            let level = item_params(id).unwrap().match_making_level;
            assert_eq!(EquipmentLevel::from_grade(level), band);
            (item.category, level)
        };
        for (a, b) in left.kits.iter().zip(&right.kits) {
            assert_eq!(class_level(a.main.gun), class_level(b.main.gun));
            assert_ne!(class_level(a.main.gun).0, category::PISTOLS);
            class_level(a.armour[2].unwrap().piece);
            class_level(b.armour[2].unwrap().piece);
            assert!(a.fits() && b.fits());
        }
        assert_eq!(
            class_level(left.kits[0].armour[2].unwrap().piece),
            class_level(right.kits[0].armour[2].unwrap().piece),
        );
        for (team, side) in teams.0.iter().enumerate() {
            let provisions = Provisions::load(game_data::shared()).unwrap();
            let preset = &provisions[&band];
            assert_eq!(side.kits[0].pockets, preset.attack);
            assert_eq!(side.kits[1].pockets, preset.support);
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
            if combat.armour[2] == anomaly.armour[2] {
                assert_ne!(combat.armour[3], anomaly.armour[3]);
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
                assert!(id == side.faction.id || dict.is_stack(item.dict_id) || (id == 0 && dict.fits(item.dict_id, 3)));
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
    fn choices_match_each_role_and_require_two_distinct_primaries() {
        let rifle = (category::ASSAULT_RIFLES, 6);
        let smg = (category::SMGS, 2);
        let other = (category::ASSAULT_RIFLES, 4);
        let pick = |a: &[Choice], b: &[Choice]| choices(6, a.iter().copied(), b.iter().copied());
        assert_eq!(pick(&[rifle], &[other, smg]), Some([rifle, smg]));
        assert_eq!(pick(&[rifle, smg], &[rifle]), Some([smg, rifle]));
        assert_eq!(pick(&[rifle], &[other]), Some([rifle, other]));
        assert_eq!(pick(&[rifle], &[rifle]), None);
    }

    #[test]
    fn two_distinct_uniforms_and_matched_choices_per_side() {
        for grade in [0, 6, 7, 10] {
            verify(Teams::draw(grade, 123).expect("two playable factions"), EquipmentLevel::from_match(grade));
        }
        // The small test archive has no second high-level Fringe set.
        assert!(Teams::draw(11, 123).is_none());
    }

    #[test]
    #[ignore = "needs SRP_GAME_DATA, run alone with the players' data"]
    fn all_live_pairings() {
        crate::v026g::game_data::init().unwrap();
        let dictionary = Dictionary::shared();
        let mut army_fringe = false;
        for level in EquipmentLevel::ALL {
            let mut count = 0;
            for pair in Pair::all().unwrap().iter().filter(|p| p.level == level) {
                let [left, right] = &pair.sides;
                let choices = left.kits.map(|kit| {
                    let id = kit.main.gun;
                    (Dictionary::shared().item(id).unwrap().category, item_params(id).unwrap().match_making_level)
                });
                println!("level {}: {} vs {} {choices:?}", pair.level.number(), left.faction.name, right.faction.name);
                for side in &pair.sides {
                    for (n, kit) in side.kits.iter().enumerate() {
                        let worn = kit.armour.iter().flatten().map(|piece| piece.piece);
                        let set = ArmourSets::shared().whole(worn).map_or("backpack", |set| set.key());
                        let slots = kit.slots(&[0.0; skills::MODIFIERS]);
                        let items: Vec<_> = slots.iter().enumerate().filter_map(|(slot, &held)| {
                            let (id, count) = held?;
                            Some(format!("{slot}:{}:{count}", dictionary.item(id)?.name))
                        }).collect();
                        println!("  {} kit {} {}", set, n + 1, items.join(" "));
                    }
                }
                if pair.level == EquipmentLevel::One {
                    for (a, b) in left.kits.iter().zip(&right.kits) {
                        let names = [a, b].map(|kit| dictionary.item(kit.main.gun).unwrap().name.as_str());
                        if names.contains(&"akmn") && names.contains(&"sks") {
                            army_fringe = true;
                        }
                    }
                }
                verify(Teams([left, right]), level);
                verify(Teams([right, left]), level);
                count += 1;
            }
            assert!(count > 0, "no matchup in {level:?}");
        }
        assert!(army_fringe, "missing the level 1 Army AKM and Fringe SKS matchup");
    }
}
