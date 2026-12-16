//! Faction Wars supplies one uniform per side. Both teams get three
//! matching choices. The draw belongs to the match, including late joins.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::OnceLock;

use super::armour_sets::{ArmourSet, ArmourSets};
use super::dictionary::{Dictionary, Faction};
use super::drops::Rng;
use super::game_data::{GameData, GameDataError};
use super::item_params::{ItemClass, item_params};
use super::loadouts::{POCKET_SLOTS, category};
use super::match_msgs::static_info::{MAX_KITS, MatchKit, MatchProfile};
use super::roulette::{self, Band, Dealt, Piece, Pool};

const BANDS: [RangeInclusive<u8>; 3] = [1..=6, 7..=10, 11..=15];

type Supplies = [Option<u16>; roulette::POCKET_KINDS];

fn supplies() -> Supplies {
    let dictionary = Dictionary::shared();
    let mut pockets = [None; roulette::POCKET_KINDS];
    for item in &dictionary.items {
        if !item.is_stack || item.like.is_some() || !dictionary.fits(item.dict_id, POCKET_SLOTS[0]) {
            continue;
        }
        let Some(params) = item_params(item.dict_id) else { continue };
        if params.faction == 0 {
            if roulette::is_medkit(item) {
                pockets[0].get_or_insert(item.dict_id);
            } else if params.class == ItemClass::GrenadeSet {
                pockets[1].get_or_insert(item.dict_id);
            }
        }
    }
    pockets
}

struct Uniform {
    faction: &'static Faction,
    level: u8,
    /// One carried choice per (class, level), with this whole set.
    kits: BTreeMap<(u8, u8), Dealt>,
}

impl Uniform {
    fn of(set: &ArmourSet, pockets: Supplies) -> Option<Self> {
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
        let level = set.level();
        let band = BANDS.into_iter().find(|band| band.contains(&level))?;
        let mut kits = BTreeMap::new();
        // Roulette's boundary at 5 differs. Use its catalogue and carrying
        // rules, then group by the Faction Wars bands.
        for main in Band::ALL.into_iter().flat_map(|band| Pool::shared().band(band).guns()) {
            let gun = item_params(main.gun)?;
            let class = dictionary.item(main.gun)?.category;
            if gun.faction != id || !band.contains(&gun.match_making_level) {
                continue;
            }
            let kit = roulette::relieved(Dealt { main: *main, armour, pockets });
            if kit.fits() {
                kits.entry((class, gun.match_making_level)).or_insert(kit);
            }
        }
        (kits.len() >= MAX_KITS).then_some(Self { faction, level, kits })
    }
}

struct Side {
    faction: &'static Faction,
    kits: [Dealt; MAX_KITS],
}

struct Pair {
    level: u8,
    sides: [Side; 2],
}

/// Fill the three slots from the intersection of both factions' catalogues.
/// Prefer distinct primary classes, then a second level of a shared class.
/// Only a missing third slot can use a pistol pair. This admits the low
/// Army/Fringe matchup without displacing any existing primary choice.
fn choices(level: u8, common: impl Iterator<Item = (u8, u8)>) -> Option<[(u8, u8); MAX_KITS]> {
    let (pistols, mut primaries): (Vec<_>, Vec<_>) = common.partition(|&(class, _)| class == category::PISTOLS);
    primaries.sort_by_key(|&(_, tier)| tier.abs_diff(level));
    let mut picks = Vec::with_capacity(MAX_KITS);
    for &(class, tier) in &primaries {
        if !picks.iter().any(|&(picked, _)| picked == class) {
            picks.push((class, tier));
        }
    }
    for key in primaries {
        if !picks.contains(&key) {
            picks.push(key);
        }
    }
    if picks.len() == MAX_KITS - 1 {
        picks.push(pistols.into_iter().min_by_key(|&(_, tier)| tier.abs_diff(level))?);
    }
    picks.truncate(MAX_KITS);
    picks.try_into().ok()
}

impl Pair {
    fn of(left: &Uniform, right: &Uniform) -> Option<Self> {
        if left.level != right.level || left.faction.id == right.faction.id {
            return None;
        }
        let common = left.kits.keys().copied().filter(|key| right.kits.contains_key(key));
        let keys = choices(left.level, common)?;
        let sides = [left, right].map(|uniform| Side {
            faction: uniform.faction,
            kits: keys.map(|key| uniform.kits[&key]),
        });
        Some(Self { level: left.level, sides })
    }

    fn all() -> &'static [Self] {
        static PAIRS: OnceLock<Vec<Pair>> = OnceLock::new();
        PAIRS.get_or_init(|| {
            let pockets = supplies();
            let uniforms: Vec<_> = ArmourSets::shared().sets().iter()
                .filter_map(|set| Uniform::of(set, pockets))
                .collect();
            let mut pairs = Vec::new();
            for (i, left) in uniforms.iter().enumerate() {
                for right in &uniforms[i + 1..] {
                    pairs.extend(Pair::of(left, right));
                }
            }
            pairs
        })
    }
}

#[derive(Clone, Copy)]
pub struct Teams([&'static Side; 2]);

impl Teams {
    /// Pick one of the eligible pairings in the match's band, then
    /// assign its sides at random. A level-zero starter uses the low band.
    pub fn draw(level: u16, seed: u32) -> Option<Self> {
        let level = level.clamp(1, 15) as u8;
        let band = BANDS.into_iter().find(|band| band.contains(&level))?;
        let mut choices = Pair::all().iter().filter(|pair| band.contains(&pair.level));
        let mut rng = Rng::new(u64::from(seed));
        let index = rng.below(choices.clone().count() as u32);
        let [left, right] = &choices.nth(index as usize)?.sides;
        Some(Self(if rng.below(2) == 0 { [left, right] } else { [right, left] }))
    }

    /// Replace the match profile only. Keep the skills of each existing
    /// profile and offer all three choices even to a one-kit account.
    pub fn arm(self, profile: &mut MatchProfile) {
        // The options writer refuses invalid team numbers.
        let Some(team) = self.0.get(usize::from(profile.team)) else { return };
        for index in profile.kits.len()..MAX_KITS {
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
        for band in BANDS {
            if !Pair::all().iter().any(|pair| band.contains(&pair.level)) {
                return Err(GameDataError(format!(
                    "{}: no two factions have three matching kits at levels {band:?}", data.origin
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::{loadouts, match_msgs::static_info::KIT_USABLE, skills};

    fn verify(teams: Teams, band: RangeInclusive<u8>) {
        let [left, right] = teams.0;
        assert_ne!(left.faction.id, right.faction.id);
        let class_level = |id| {
            let item = Dictionary::shared().item(id).unwrap();
            let level = item_params(id).unwrap().match_making_level;
            assert!(band.contains(&level));
            (item.category, level)
        };
        for (a, b) in left.kits.iter().zip(&right.kits) {
            assert_eq!(class_level(a.main.gun), class_level(b.main.gun));
            assert_eq!(class_level(a.armour[2].unwrap().piece), class_level(b.armour[2].unwrap().piece));
        }
        for (team, side) in teams.0.iter().enumerate() {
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
            assert_eq!(profile.kits.len(), MAX_KITS);
            let mut guns = std::collections::BTreeSet::new();
            for kit in &profile.kits {
                assert_eq!(kit.state, KIT_USABLE);
                assert!(kit.name.starts_with("st_srp_hud_") && kit.name.ends_with("_faction"));
                assert!(kit.slots[2].is_some() && kit.slots[8].is_some());
                let slots = kit.slots.map(|slot| slot.map(|(i, _)| profile.items[usize::from(i)].dict_id));
                assert!(guns.insert(slots[7].unwrap()));
                for (id, piece) in slots[..7].iter().zip(side.kits[0].armour) {
                    assert_eq!(*id, piece.map(|p| p.piece));
                }
            }
            for item in &profile.items {
                let id = item_params(item.dict_id).unwrap().faction;
                assert!(id == side.faction.id || (id == 0 && Dictionary::shared().is_stack(item.dict_id)));
            }
        }
    }

    #[test]
    fn a_matched_pistol_only_fills_a_missing_third_choice() {
        let rifle = (category::ASSAULT_RIFLES, 6);
        let smg = (category::SMGS, 2);
        let pistol = (category::PISTOLS, 6);
        let other = (category::ASSAULT_RIFLES, 4);
        assert_eq!(choices(6, [rifle, smg, pistol].into_iter()), Some([rifle, smg, pistol]));
        assert_eq!(choices(6, [rifle, smg, other, pistol].into_iter()), Some([rifle, smg, other]));
        assert_eq!(choices(6, [rifle, pistol, (category::PISTOLS, 3)].into_iter()), None);
        assert_eq!(choices(6, [rifle, smg].into_iter()), None);
    }

    #[test]
    fn one_uniform_and_three_class_and_level_matches_for_each_side() {
        for (level, band) in [(0, 1..=6), (6, 1..=6), (7, 7..=10), (10, 7..=10)] {
            verify(Teams::draw(level, 123).expect("two playable factions"), band);
        }
        // The small test archive has no third matching high-level class.
        assert!(Teams::draw(11, 123).is_none());
    }

    #[test]
    #[ignore = "needs SRP_GAME_DATA, run alone with the players' data"]
    fn all_live_pairings() {
        crate::v026g::game_data::init().unwrap();
        let dictionary = Dictionary::shared();
        let mut army_fringe = false;
        for band in BANDS {
            let mut count = 0;
            for pair in Pair::all().iter().filter(|p| band.contains(&p.level)) {
                let [left, right] = &pair.sides;
                let choices = left.kits.map(|kit| {
                    let id = kit.main.gun;
                    (Dictionary::shared().item(id).unwrap().category, item_params(id).unwrap().match_making_level)
                });
                println!("level {}: {} vs {} {choices:?}", pair.level, left.faction.name, right.faction.name);
                for side in &pair.sides {
                    let worn = side.kits[0].armour.iter().flatten().map(|piece| piece.piece);
                    let set = ArmourSets::shared().whole(worn).unwrap();
                    for (n, kit) in side.kits.iter().enumerate() {
                        let slots = kit.slots(&[0.0; skills::MODIFIERS]);
                        let items: Vec<_> = slots.iter().enumerate().filter_map(|(slot, &held)| {
                            let (id, count) = held?;
                            Some(format!("{slot}:{}:{count}", dictionary.item(id)?.name))
                        }).collect();
                        println!("  {} kit {} {}", set.key(), n + 1, items.join(" "));
                    }
                }
                if pair.level <= 6 {
                    for (a, b) in left.kits.iter().zip(&right.kits) {
                        let names = [a, b].map(|kit| dictionary.item(kit.main.gun).unwrap().name.as_str());
                        if names.contains(&"akmn") && names.contains(&"sks") {
                            army_fringe = true;
                        }
                    }
                }
                verify(Teams([left, right]), band.clone());
                verify(Teams([right, left]), band.clone());
                count += 1;
            }
            assert!(count > 0, "no matchup in {band:?}");
        }
        assert!(army_fringe, "missing the level 1–6 Army AKM and Fringe SKS matchup");
    }
}
