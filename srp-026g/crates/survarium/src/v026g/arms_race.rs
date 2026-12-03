//! Arms Race (mode 20, "FFA: Arms Race"; `docs/notes/arms-race.md`): every player climbs the
//! match's ladder of 15 guns, strongest first, two kills each, then one kill with the battery.
//!
//! The rule is `srp_validate::arms_race_rule`, the one definition of its state, its bytes and the
//! options' ladder entry for the game, the world check and srp. Here: what srp makes and reads of
//! it. The ladder's draw ([`draw`]), the profiles armed with it ([`arm`]), the rule's state in a
//! trusted snapshot ([`read_back`]) and the ranking key ([`progress`]).

use std::cmp::Reverse;

pub use srp_validate::arms_race_rule::{
    GUNS, Gun, Ladder, LadderGun, MAX_ITEMS, Outcome, Place, RUNGS, Rule, Rung,
};

use super::dictionary::Dictionary;
use super::game_data::{GameData, GameDataError};
use super::item_params::{self, ItemClass};
use super::loadouts::{AMMO_SLOTS, POCKET_SLOTS, category};
use super::match_msgs::static_info::{FULL_CONDITION, MatchItem, MatchKit, MatchProfile};
use super::racket::free_bags;
use super::roulette::{Band, Pool, pick};
use super::twist::STORE_LIVES;

/// The rule's resource class (`arms-race.md`, "The rule in the world"): Catch the Artifact's 482, whose
/// cook the exe hands to Arms Race by the options' entry 11. Mode 19 and mode 20 are told apart by
/// their configs' `mode.mode` alone, never by the class or the rule's bytes.
pub const RULE_CLASS: u16 = super::catch_battery::RULE_CLASS;

/// The rule classes an Arms Race config loads (`mode.rules`), in its world's order: the timelimit
/// (93), the respawn rule (91), the rule ([`RULE_CLASS`]), the kd stats (94). The configs' are
/// `scripts/mode-maps/make.py`'s `AR_RULES`.
pub const RULE_CLASSES: &[u16] = &[93, 91, RULE_CLASS, 94];

/// The batteries a config's gather cook makes (`parameters.victory_items_count`): one a place.
pub const BATTERIES: u32 = srp_validate::arms_race_rule::PLACES as u32;

/// The ladder's classes in its order, strongest first, and how many guns each gives (the owner,
/// 2026-12-03: "15 weapons from stronger to weaker"; the classes and counts mine).
pub const CLASSES: [(u8, usize); 6] = [
    (category::MACHINE_GUNS, 2),
    (category::ASSAULT_RIFLES, 3),
    (category::SNIPER_RIFLES, 2),
    (category::SHOTGUNS, 2),
    (category::SMGS, 3),
    (category::PISTOLS, 3),
];

/// A gun the ladder may draw, with its ammunition and its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate {
    gun: super::roulette::Gun,
    level: u8,
}

/// Every gun Roulette deals from (any band: whole items, no golden or premium copy, a pistol one
/// held in one hand), each once, by the ladder's class.
fn candidates(dictionary: &Dictionary) -> [Vec<Candidate>; CLASSES.len()] {
    let pool = Pool::shared();
    let mut seen = Vec::new();
    let mut classes: [Vec<Candidate>; CLASSES.len()] = Default::default();
    for band in Band::ALL {
        for &gun in pool.band(band).guns() {
            if seen.contains(&gun.gun) {
                continue;
            }
            seen.push(gun.gun);
            let Some(item) = dictionary.item(gun.gun) else { continue };
            let Some(at) = CLASSES.iter().position(|&(class, _)| class == item.category) else {
                continue;
            };
            let level = item_params::item_params(gun.gun).map_or(0, |params| params.match_making_level);
            classes[at].push(Candidate { gun, level });
        }
    }
    for class in &mut classes {
        class.sort_by_key(|candidate| candidate.gun.gun);
    }
    classes
}

/// The match's ladder, each choice one of `below`'s rolls (`below(n)` is under `n`): each class of
/// [`CLASSES`] in order gives its count of its guns at random (a class with fewer gives what it has
/// and the next gives the rest), each class's guns by level, highest first (the lower dict id of
/// two alike); gun `n` is every profile's item `n`, the ammunitions each once after the guns.
/// `None` when the game data has too few guns ([`check`] refuses such data at start).
pub fn draw(below: &mut impl FnMut(usize) -> usize) -> Option<Ladder> {
    let classes = candidates(Dictionary::shared());
    let mut drawn: Vec<super::roulette::Gun> = Vec::with_capacity(GUNS);
    let mut owed = 0;
    for (mut class, &(_, count)) in classes.into_iter().zip(&CLASSES) {
        let wanted = count + owed;
        let mut taken = Vec::new();
        while taken.len() < wanted && !class.is_empty() {
            taken.push(class.remove(pick(class.len(), below)));
        }
        owed = wanted - taken.len();
        taken.sort_by_key(|candidate| (Reverse(candidate.level), candidate.gun.gun));
        drawn.extend(taken.into_iter().map(|candidate| candidate.gun));
    }
    if drawn.len() != GUNS {
        return None;
    }
    let mut ammo: Vec<u16> = Vec::new();
    let guns: Vec<LadderGun> = drawn
        .iter()
        .enumerate()
        .map(|(at, gun)| {
            let stack = gun.ammo.ammo;
            let ammo_at = ammo.iter().position(|&kind| kind == stack).unwrap_or_else(|| {
                ammo.push(stack);
                ammo.len() - 1
            });
            LadderGun { gun: gun.gun, ammo: stack, gun_item: at as u8, ammo_item: (GUNS + ammo_at) as u8 }
        })
        .collect();
    Ladder::new(guns.try_into().ok()?).ok()
}

/// The game data has a ladder to draw: srp refuses to start otherwise.
pub fn check(data: &GameData) -> Result<(), GameDataError> {
    let total: usize = candidates(Dictionary::shared()).iter().map(Vec::len).sum();
    let mut rolls = 0usize;
    match draw(&mut |n| {
        rolls += 1;
        rolls % n
    }) {
        Some(_) => Ok(()),
        None => Err(GameDataError(format!(
            "{}: Arms Race: the guns of its classes are {total}, the ladder takes {GUNS}",
            data.origin
        ))),
    }
}

/// The weapon slots and the slot of a weapon 1's rounds.
const GUN_SLOT: usize = 7;
const SECOND_GUN_SLOT: usize = 10;
const GUN_AMMO_SLOT: usize = 8;

/// The kinds the ladder leaves out of the kits: grenades and traps (they never move a player).
fn left_out(dict_id: u16) -> bool {
    matches!(
        item_params::item_params(dict_id).map(|params| params.class),
        Some(ItemClass::GrenadeSet | ItemClass::TrapSet)
    )
}

/// `profile` armed for a match of `ladder`: its items begin with the ladder's (gun `n` item `n`,
/// the ammunitions after them, [`Ladder`]), then its kits' own; each kit its own armour, pockets
/// and artefacts, but no gun, no ammunition, no grenade and no trap, then the first gun in slot 7
/// and its ammunition in slot 8, as many clips as the kit's ammo bags take; each ammunition's store
/// the most any kit takes of it for any gun [`STORE_LIVES`] times. A profile that would hold more
/// than [`MAX_ITEMS`] leaves out the last kits' pocket items until it fits.
pub fn arm(profile: &mut MatchProfile, ladder: &Ladder) {
    let dictionary = Dictionary::shared();
    for kit in &mut profile.kits {
        let mut slots = kit.slots;
        for slot in [GUN_SLOT, SECOND_GUN_SLOT].into_iter().chain(AMMO_SLOTS.map(usize::from)) {
            slots[slot] = None;
        }
        for slot in POCKET_SLOTS.map(usize::from) {
            let held = slots[slot].and_then(|(index, _)| profile.items.get(usize::from(index)));
            if held.is_some_and(|item| left_out(item.dict_id)) {
                slots[slot] = None;
            }
        }
        kit.slots = slots;
    }
    profile.drop_unheld();
    let ammo_kinds = ladder.guns().map(|(_, rung)| usize::from(rung.ammo_item) + 1).max().unwrap_or(GUNS);
    let head = ammo_kinds;
    while head + profile.items.len() > usize::from(MAX_ITEMS) {
        let Some(kit) = profile.kits.iter_mut().rev().find(|kit| {
            POCKET_SLOTS.into_iter().any(|slot| kit.slots[usize::from(slot)].is_some())
        }) else {
            break;
        };
        if let Some(slot) = POCKET_SLOTS.into_iter().rev().find(|&slot| kit.slots[usize::from(slot)].is_some()) {
            kit.slots[usize::from(slot)] = None;
        }
        profile.drop_unheld();
    }
    let next_id = profile.items.iter().map(|item| item.instance_id).max().unwrap_or(0);
    let mut items: Vec<MatchItem> = (0..head)
        .map(|at| MatchItem { instance_id: next_id + 1 + at as u32, ..MatchItem::default() })
        .collect();
    for (_, rung) in ladder.guns() {
        items[usize::from(rung.gun_item)].dict_id = rung.gun;
        items[usize::from(rung.gun_item)].condition_or_stack = FULL_CONDITION;
        items[usize::from(rung.ammo_item)].dict_id = rung.ammo;
    }
    let own = std::mem::take(&mut profile.items);
    for kit in &mut profile.kits {
        for (index, _) in kit.slots.iter_mut().flatten() {
            *index += head as u16;
        }
    }
    items.extend(own);
    let first = ladder.gun(Gun::FIRST);
    let rounds_of = |kit: &MatchKit, items: &[MatchItem], rung: LadderGun| -> u32 {
        let bags = free_bags(kit, items);
        item_params::item_params(rung.ammo)
            .filter(|params| params.clip_size > 0 && params.required_bags > 0)
            .map_or(0, |params| bags / params.required_bags * params.clip_size)
    };
    for kit in &mut profile.kits {
        if kit.state == super::match_msgs::static_info::KIT_NOT_LOADED {
            continue;
        }
        let rounds = rounds_of(kit, &items, first).max(1);
        kit.slots[GUN_SLOT] = Some((u16::from(first.gun_item), 1));
        kit.slots[GUN_AMMO_SLOT] = Some((u16::from(first.ammo_item), u16::try_from(rounds).unwrap_or(u16::MAX)));
        *kit = MatchKit::ordered(kit.state, kit.id, std::mem::take(&mut kit.name), kit.slots, kit.modifiers, kit.quick_order);
    }
    for (_, rung) in ladder.guns() {
        let most = profile.kits.iter().map(|kit| rounds_of(kit, &items, rung)).max().unwrap_or(0).max(1);
        let store = &mut items[usize::from(rung.ammo_item)].condition_or_stack;
        *store = (*store).max(most.saturating_mul(STORE_LIVES));
    }
    debug_assert!(items.iter().take(head).all(|item| dictionary.item(item.dict_id).is_some()));
    profile.items = items;
}

/// The ladder's 15 guns as the world check walks a slot-7 gun (`srp_validate::world::Inventory::ladder`):
/// what a ladder pick (client patch 85's record, `weapon_pickup::Recipe::Ladder`) puts in its holder's slot 7.
/// Gun `n` at index `n`; its ammo list the picker's game's own, as any pick's.
pub fn ladder_items(ladder: &Ladder) -> Result<Vec<srp_validate::world::Item<'static>>, String> {
    use srp_validate::world::{Ammo, Body, Gun as Shape, Item, Measure};
    ladder
        .guns()
        .map(|(_, rung)| {
            let gun = item_params::item_params(rung.gun)
                .and_then(|params| params.gun)
                .ok_or_else(|| format!("the ladder's gun {} has no states", rung.gun))?;
            Ok(Item {
                slot: GUN_SLOT as u8,
                measure: Measure::Condition,
                body: Body::Weapon(Shape { states: gun.states, chamber: gun.chamber, ammo: Ammo::Picked }),
            })
        })
        .collect()
}

/// The stacks the ladder gives, which its match never charges (`session::v026g::autobuy`): its
/// ammunitions, nobody's.
pub fn gives(ladder: &Ladder) -> Vec<u16> {
    let mut stacks: Vec<u16> = ladder.guns().map(|(_, rung)| rung.ammo).collect();
    stacks.sort_unstable();
    stacks.dedup();
    stacks
}

/// The rule's state from a rules section's bytes between the timelimit and the kd stats
/// (`middle`), read from its end ([`Rule::read_back`]): where the respawn rule's points end (Free
/// for all's spawn history lies between them and the rule), the spawn history's bytes, and the
/// rule; `None` when they do not read.
pub fn read_back(middle: &[u8]) -> Option<(usize, &[u8], Rule)> {
    let read = Rule::read_back(middle).ok()?;
    let points_end = read.at.checked_sub(super::catch_battery::SPAWN_HISTORY_LEN)?;
    Some((points_end, &middle[points_end..read.at], read.rule))
}

/// How far a place climbed in a match: what its result carries (the match server's and the lobby's
/// `PlayerResult::climb`) and what the winners and the ranking are judged by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Climb {
    /// Still climbing: the ladder kills made to reach its rung (0 to 30, [`Rung::progress`]).
    Climbing { progress: u8 },
    /// Its battery strike won the match.
    Won,
}

impl Climb {
    /// A place's climb in `rule`.
    pub fn of(rule: &Rule, place: Place) -> Self {
        match rule.outcome() {
            Outcome::Won(winner) if winner == place => Climb::Won,
            _ => Climb::Climbing { progress: rule.rung(place).progress() },
        }
    }

    /// What it ranks by: the progress, the win above the battery's 30.
    pub const fn key(self) -> u8 {
        match self {
            Climb::Climbing { progress } => progress,
            Climb::Won => GUNS as u8 * srp_validate::arms_race_rule::KILLS_A_GUN + 1,
        }
    }

    /// The rung the results screen shows, 1 to [`RUNGS`] (`arms-race.md`, "Tab and results").
    pub fn rung_number(self) -> u8 {
        match self {
            Climb::Climbing { progress } => Rung::of_byte(progress).map_or(1, Rung::number),
            Climb::Won => RUNGS,
        }
    }
}

/// The winners' climb: the highest of `climbs`, the winners all who have it; `None` when nobody
/// made a ladder kill (`arms-race.md`: "the leaders win: the most ladder kills made, at least
/// one; ties share").
pub fn top_climb(climbs: impl IntoIterator<Item = Climb>) -> Option<Climb> {
    climbs.into_iter().max_by_key(|climb| climb.key()).filter(|climb| climb.key() > 0)
}

/// What a place ranks by first in Arms Race (`arms-race.md`, "Ranking"): the ladder kills made to
/// reach its rung, 0 to 30. Then Free for all's order.
pub fn progress(rule: &Rule, place: usize) -> u8 {
    u8::try_from(place).ok().and_then(Place::new).map_or(0, |place| rule.rung(place).progress())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rolls(seed: u64) -> impl FnMut(usize) -> usize {
        let mut state = seed;
        move |n| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as usize) % n.max(1)
        }
    }

    /// The test data's ladders: 15 guns, each once, by class in the ladder's order, each class's by
    /// level, highest first; the ammunitions each once after the guns.
    #[test]
    fn a_ladder_is_its_classes_in_order_strongest_first() {
        let dictionary = Dictionary::shared();
        let classes = candidates(dictionary);
        for seed in 0..50 {
            let ladder = draw(&mut rolls(seed)).expect("the test data has a ladder");
            let guns: Vec<LadderGun> = ladder.guns().map(|(_, rung)| rung).collect();
            let class_of = |dict_id: u16| {
                let category = dictionary.item(dict_id).unwrap().category;
                CLASSES.iter().position(|&(class, _)| class == category).unwrap()
            };
            for pair in guns.windows(2) {
                let (a, b) = (class_of(pair[0].gun), class_of(pair[1].gun));
                assert!(a <= b, "{guns:?}");
                assert_ne!(pair[0].gun, pair[1].gun);
                if a == b {
                    let level = |gun: u16| item_params::item_params(gun).unwrap().match_making_level;
                    assert!(level(pair[0].gun) >= level(pair[1].gun));
                }
            }
            for (at, rung) in guns.iter().enumerate() {
                assert_eq!(usize::from(rung.gun_item), at);
                assert!(usize::from(rung.ammo_item) >= GUNS);
                assert!(dictionary.compatible(rung.gun, rung.ammo), "{rung:?}");
            }
        }
        assert!(classes.iter().all(|class| !class.is_empty()), "every class has guns in the test data");
    }

    /// A profile armed for a ladder (here a Roulette hand's three full kits, grenades and all, as an
    /// account's): the ladder's items first, the first gun in slot 7 with its ammunition, slot 10
    /// empty, no grenade or trap, its armour kept, under the game's item limit, and sent as the
    /// static info sends a profile.
    #[test]
    fn a_profile_armed_holds_the_ladder_and_its_own_armour() {
        use super::super::match_msgs::static_info::{self, MatchKit, NO_PROTECTION};
        use super::super::roulette::Hand;
        let dictionary = Dictionary::shared();
        for seed in 0..20 {
            let ladder = draw(&mut rolls(seed)).unwrap();
            let mut profile = MatchProfile {
                team: 4,
                name: "racer".to_owned(),
                clan_tag: String::new(),
                protection: NO_PROTECTION,
                kits: (1..=3).map(|id| MatchKit::empty(id, "")).collect(),
                items: Vec::new(),
                squad: 0,
                face: crate::v026g::faces::Face::DEFAULT,
                notice: static_info::Notice::Skipped,
            };
            super::super::roulette::arm(&mut profile, &Hand::deal(Band::High, &mut rolls(seed + 100)));
            let armour: Vec<Vec<Option<u16>>> = profile
                .kits
                .iter()
                .map(|kit| (0..7).map(|slot| kit.slots[slot].map(|(at, _)| profile.items[usize::from(at)].dict_id)).collect())
                .collect();
            arm(&mut profile, &ladder);
            assert!(profile.items.len() <= usize::from(MAX_ITEMS), "{}", profile.items.len());
            for (gun, rung) in ladder.guns() {
                assert_eq!(profile.items[usize::from(rung.gun_item)].dict_id, rung.gun, "{gun:?}");
                assert_eq!(profile.items[usize::from(rung.ammo_item)].dict_id, rung.ammo, "{gun:?}");
                assert!(profile.items[usize::from(rung.ammo_item)].condition_or_stack >= STORE_LIVES);
            }
            let first = ladder.gun(Gun::FIRST);
            for (kit, armour) in profile.kits.iter().zip(&armour) {
                assert_eq!(kit.slots[GUN_SLOT].map(|(at, _)| at), Some(u16::from(first.gun_item)));
                assert_eq!(kit.slots[GUN_AMMO_SLOT].map(|(at, _)| at), Some(u16::from(first.ammo_item)));
                assert_eq!(kit.slots[SECOND_GUN_SLOT], None);
                let kept: Vec<Option<u16>> =
                    (0..7).map(|slot| kit.slots[slot].map(|(at, _)| profile.items[usize::from(at)].dict_id)).collect();
                assert_eq!(&kept, armour);
                for (at, _) in kit.slots.iter().flatten() {
                    assert!(!left_out(profile.items[usize::from(*at)].dict_id));
                }
            }
            static_info::check_sent(0, &profile, dictionary).unwrap();
        }
    }

    /// The same rolls, the same ladder; others, another.
    #[test]
    fn a_ladder_is_drawn_from_the_rolls_alone() {
        assert_eq!(draw(&mut rolls(7)), draw(&mut rolls(7)));
        assert!((0..20).any(|seed| draw(&mut rolls(seed)) != draw(&mut rolls(7))));
    }
}
