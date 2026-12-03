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

use super::dictionary::{Dictionary, PROFILE_SLOTS};
use super::game_data::{GameData, GameDataError};
use super::item_params;
use super::loadouts::{AMMO_SLOTS, category};
use super::match_msgs::static_info::{FULL_CONDITION, KIT_USABLE, MatchItem, MatchKit, MatchProfile};
use super::racket::free_bags;
pub use super::roulette::Band;
use super::roulette::{Dealt, POCKET_KINDS, Pool, pick};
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

/// How many levels weaker a pistol counts on the ladder (the owner, 2026-12-03: "gun race should
/// treat all classes as the same except for pistols, which are counted two levels weaker").
pub const PISTOL_HANDICAP: i16 = 2;

/// A gun the ladder may draw, with its ammunition and its strength on the ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate {
    gun: super::roulette::Gun,
    /// Its `match_making_level`, a pistol's less [`PISTOL_HANDICAP`].
    strength: i16,
}

/// Every gun Roulette deals from, each once (any band: whole items, no golden or premium copy of
/// another, one the shop offers an ammunition for; a pistol held in one hand, the Kashtan none), in
/// dict id order: one pool, every class alike.
fn candidates(dictionary: &Dictionary) -> Vec<Candidate> {
    let pool = Pool::shared();
    let mut out: Vec<Candidate> = Vec::new();
    for band in Band::ALL {
        for &gun in pool.band(band).guns() {
            if out.iter().any(|candidate| candidate.gun.gun == gun.gun) {
                continue;
            }
            let Some(item) = dictionary.item(gun.gun) else { continue };
            let level = item_params::item_params(gun.gun).map_or(0, |params| params.match_making_level);
            let handicap = if item.category == category::PISTOLS { PISTOL_HANDICAP } else { 0 };
            out.push(Candidate { gun, strength: i16::from(level) - handicap });
        }
    }
    out.sort_by_key(|candidate| candidate.gun.gun);
    out
}

/// The match's ladder, each choice one of `below`'s rolls (`below(n)` is under `n`; the owner,
/// 2026-12-03: "randomized though the same per match"): the pool ([`candidates`]) shuffled, then
/// ordered by strength, strongest first (so the guns of one strength are in a random order), cut
/// into [`GUNS`] bands as even as can be (the first ones the smaller), and one gun drawn from each;
/// so the ladder spans the strongest to the weakest and never climbs. Gun `n` is every profile's
/// item `n`, the ammunitions each once after the guns. `None` when the game data has fewer than
/// [`GUNS`] guns ([`check`] refuses such data at start).
pub fn draw(below: &mut impl FnMut(usize) -> usize) -> Option<Ladder> {
    let mut pool = candidates(Dictionary::shared());
    for at in (1..pool.len()).rev() {
        pool.swap(at, pick(at + 1, below));
    }
    pool.sort_by_key(|candidate| Reverse(candidate.strength));
    if pool.len() < GUNS {
        return None;
    }
    let drawn: Vec<super::roulette::Gun> = (0..GUNS)
        .map(|band| {
            let (from, to) = (band * pool.len() / GUNS, (band + 1) * pool.len() / GUNS);
            pool[from + pick(to - from, below)].gun
        })
        .collect();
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

/// The pocket items every Arms Race kit holds, by the dictionary's names: the plain medkit and the
/// bandages (no grenade, no trap, nothing else: the owner, 2026-12-03, "no traps or grenades").
const POCKETS: [&str; 2] = ["medkit", "bandages"];

/// An Arms Race match's equipment: one kit, every player's (the owner, 2026-12-03: "Everyone gets
/// the same kit, also random one, no traps or grenades"), drawn with the ladder from the match's
/// seed: the armour of one level band ([`Band`], drawn as Roulette's from those the room allows),
/// slot by slot as Roulette's ([`super::roulette::BandPool::dressed`]: under a player's carry
/// limit), each piece whole and bare (no rolled bonus); the [`POCKETS`]; the ladder's first gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Race {
    ladder: Ladder,
    band: Band,
    kit: Dealt,
}

impl Race {
    /// The ladder ([`draw`]) and the kit of `band`, each choice one of `below`'s rolls. `None`
    /// when the game data has no ladder or no pocket item of [`POCKETS`] ([`check`]).
    pub fn draw(band: Band, below: &mut impl FnMut(usize) -> usize) -> Option<Self> {
        let ladder = draw(below)?;
        let first = ladder.gun(Gun::FIRST).gun;
        let mut main = candidates(Dictionary::shared()).into_iter().find(|c| c.gun.gun == first)?.gun;
        main.second = None;
        let mut pockets = [None; POCKET_KINDS];
        for (pocket, name) in pockets.iter_mut().zip(POCKETS) {
            *pocket = Some(Dictionary::shared().item_named(name)?.dict_id);
        }
        let kit = Pool::shared().band(band).dressed(main, pockets, below);
        Some(Self { ladder, band, kit })
    }

    pub const fn ladder(&self) -> &Ladder {
        &self.ladder
    }

    pub const fn band(&self) -> Band {
        self.band
    }

    /// Its armour, slot by slot (helmet, mask, torso, back, legs, gloves, boots; a slot another
    /// piece covers is empty).
    pub fn armour(&self) -> [Option<u16>; 7] {
        self.kit.armour.map(|piece| piece.map(|piece| piece.piece))
    }

    /// The stacks it gives, which its match never charges (`session::v026g::autobuy`): the ladder's
    /// ammunitions and the pocket items, nobody's.
    pub fn gives(&self) -> Vec<u16> {
        let mut stacks: Vec<u16> = self.ladder.guns().map(|(_, rung)| rung.ammo)
            .chain(self.kit.pockets.into_iter().flatten())
            .collect();
        stacks.sort_unstable();
        stacks.dedup();
        stacks
    }
}

/// The game data has a ladder and a kit to draw: srp refuses to start otherwise.
pub fn check(data: &GameData) -> Result<(), GameDataError> {
    let total = candidates(Dictionary::shared()).len();
    let mut rolls = 0usize;
    let mut below = |n: usize| {
        rolls += 1;
        rolls % n
    };
    let missing = POCKETS.into_iter().find(|name| Dictionary::shared().item_named(name).is_none());
    match (Race::draw(Band::Low, &mut below), missing) {
        (Some(_), None) => Ok(()),
        (_, Some(name)) => Err(GameDataError(format!("{}: Arms Race: no item named {name}", data.origin))),
        (None, None) => Err(GameDataError(format!(
            "{}: Arms Race: the guns it may draw are {total}, the ladder takes {GUNS}",
            data.origin
        ))),
    }
}

/// The weapon slots and the slot of a weapon 1's rounds.
const GUN_SLOT: usize = 7;
const GUN_AMMO_SLOT: usize = 8;

/// `profile` armed for `race`: nothing of its own but its kits' ids, names and skills. Its items
/// are the ladder's (gun `n` item `n`, the ammunitions after them, [`Ladder`]), then the kit's
/// armour and pocket items, each once, whole; every kit of the profile the race's kit (each with
/// its own skills, held to the layout they give: its pockets, its ammo bags), the first gun in slot
/// 7 and its ammunition in slot 8, as many clips as the kit's ammo bags take; each stack's store
/// the most any kit takes of it [`STORE_LIVES`] times (an ammunition's for any gun of the ladder).
pub fn arm(profile: &mut MatchProfile, race: &Race) {
    let dictionary = Dictionary::shared();
    let ladder = &race.ladder;
    let head = ladder.guns().map(|(_, rung)| usize::from(rung.ammo_item) + 1).max().unwrap_or(GUNS);
    let mut items: Vec<MatchItem> = (0..head)
        .map(|at| MatchItem { instance_id: at as u32 + 1, ..MatchItem::default() })
        .collect();
    for (_, rung) in ladder.guns() {
        items[usize::from(rung.gun_item)].dict_id = rung.gun;
        items[usize::from(rung.gun_item)].condition_or_stack = FULL_CONDITION;
        items[usize::from(rung.ammo_item)].dict_id = rung.ammo;
    }
    let first = ladder.gun(Gun::FIRST);
    let rounds_of = |kit: &MatchKit, items: &[MatchItem], rung: LadderGun| -> u32 {
        let bags = free_bags(kit, items);
        item_params::item_params(rung.ammo)
            .filter(|params| params.clip_size > 0 && params.required_bags > 0)
            .map_or(0, |params| bags / params.required_bags * params.clip_size)
    };
    for kit in &mut profile.kits {
        let mut slots = [None; PROFILE_SLOTS];
        for (slot, held) in race.kit.slots(&kit.modifiers).into_iter().enumerate() {
            let Some((dict_id, units)) = held else { continue };
            if slot == GUN_SLOT || AMMO_SLOTS.contains(&(slot as u8)) {
                continue;
            }
            let at = items.iter().skip(head).position(|item| item.dict_id == dict_id).map(|at| at + head)
                .unwrap_or_else(|| {
                    let stack = dictionary.is_stack(dict_id);
                    items.push(MatchItem {
                        instance_id: items.len() as u32 + 1,
                        dict_id,
                        condition_or_stack: if stack { 0 } else { FULL_CONDITION },
                        ..MatchItem::default()
                    });
                    items.len() - 1
                });
            if dictionary.is_stack(dict_id) {
                let store = &mut items[at].condition_or_stack;
                *store = (*store).max(units.saturating_mul(STORE_LIVES));
            }
            slots[slot] = Some((at as u16, u16::try_from(units).unwrap_or(u16::MAX)));
        }
        slots[GUN_SLOT] = Some((u16::from(first.gun_item), 1));
        let name = std::mem::take(&mut kit.name);
        *kit = MatchKit::new(KIT_USABLE, kit.id, name, slots, kit.modifiers);
        let rounds = rounds_of(kit, &items, first).max(1);
        kit.slots[GUN_AMMO_SLOT] = Some((u16::from(first.ammo_item), u16::try_from(rounds).unwrap_or(u16::MAX)));
    }
    for (_, rung) in ladder.guns() {
        let most = profile.kits.iter().map(|kit| {
            let mut bare = kit.clone();
            bare.slots[GUN_AMMO_SLOT] = None;
            rounds_of(&bare, &items, rung)
        }).max().unwrap_or(0).max(1);
        let store = &mut items[usize::from(rung.ammo_item)].condition_or_stack;
        *store = (*store).max(most.saturating_mul(STORE_LIVES));
    }
    debug_assert!(items.iter().all(|item| dictionary.item(item.dict_id).is_some()));
    debug_assert!(items.len() <= usize::from(MAX_ITEMS));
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
    use super::super::match_msgs::static_info::{self, NO_PROTECTION};
    use super::super::roulette::Hand;

    fn rolls(seed: u64) -> impl FnMut(usize) -> usize {
        let mut state = seed;
        move |n| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as usize) % n.max(1)
        }
    }

    fn strength(dict_id: u16) -> i16 {
        candidates(Dictionary::shared()).into_iter().find(|c| c.gun.gun == dict_id).unwrap().strength
    }

    /// The test data's ladders: 15 different guns of every class, strongest first and never
    /// climbing, a pistol two levels under its level, gun `k` from the `k`-th fifteenth of the
    /// pool by strength; the ammunitions each once after the guns.
    #[test]
    fn a_ladder_is_one_pool_by_strength_strongest_first() {
        let dictionary = Dictionary::shared();
        let mut pool: Vec<i16> = candidates(dictionary).iter().map(|c| c.strength).collect();
        pool.sort_unstable_by_key(|&s| Reverse(s));
        for seed in 0..50 {
            let ladder = draw(&mut rolls(seed)).expect("the test data has a ladder");
            let guns: Vec<LadderGun> = ladder.guns().map(|(_, rung)| rung).collect();
            for pair in guns.windows(2) {
                assert!(strength(pair[0].gun) >= strength(pair[1].gun), "{guns:?}");
            }
            for (k, rung) in guns.iter().enumerate() {
                let (from, to) = (k * pool.len() / GUNS, (k + 1) * pool.len() / GUNS);
                assert!((pool[to - 1]..=pool[from]).contains(&strength(rung.gun)), "gun {k} of {guns:?}");
                assert_eq!(usize::from(rung.gun_item), k);
                assert!(usize::from(rung.ammo_item) >= GUNS);
                assert!(dictionary.compatible(rung.gun, rung.ammo), "{rung:?}");
                assert!(guns.iter().filter(|other| other.gun == rung.gun).count() == 1);
            }
        }
        let pistol = candidates(dictionary).into_iter()
            .find(|c| dictionary.item(c.gun.gun).unwrap().category == category::PISTOLS).unwrap();
        let level = item_params::item_params(pistol.gun.gun).unwrap().match_making_level;
        assert_eq!(pistol.strength, i16::from(level) - PISTOL_HANDICAP);
    }

    fn profile(name: &str) -> MatchProfile {
        MatchProfile {
            team: 4,
            name: name.to_owned(),
            clan_tag: String::new(),
            protection: NO_PROTECTION,
            kits: (1..=3).map(|id| MatchKit::empty(id, "")).collect(),
            items: Vec::new(),
            squad: 0,
            face: crate::v026g::faces::Face::DEFAULT,
            notice: static_info::Notice::Skipped,
        }
    }

    /// Two profiles of their own different kits (Roulette hands, grenades and all, as accounts')
    /// armed for one race wear exactly its kit: the ladder's items first, the same armour of its
    /// band, a medkit and bandages and nothing else in the pockets, the first gun in slot 7 and its
    /// ammunition in slot 8, slot 10 empty, under the game's item limit, sent as the static info
    /// sends a profile.
    #[test]
    fn every_profile_wears_the_races_one_kit() {
        let dictionary = Dictionary::shared();
        check(super::super::game_data::shared()).unwrap();
        for seed in 0..20 {
            for band in Band::ALL {
                let race = Race::draw(band, &mut rolls(seed)).unwrap();
                assert_eq!(Race::draw(band, &mut rolls(seed)), Some(race), "the same rolls, the same race");
                let worn: Vec<Vec<Option<u16>>> = (0..2).map(|n| {
                    let mut profile = profile(&format!("racer {n}"));
                    super::super::roulette::arm(&mut profile, &Hand::deal(band, &mut rolls(seed + 100 + n)));
                    arm(&mut profile, &race);
                    assert!(profile.items.len() <= usize::from(MAX_ITEMS));
                    static_info::check_sent(0, &profile, dictionary).unwrap();
                    for (_, rung) in race.ladder().guns() {
                        assert_eq!(profile.items[usize::from(rung.gun_item)].dict_id, rung.gun);
                        assert_eq!(profile.items[usize::from(rung.ammo_item)].dict_id, rung.ammo);
                    }
                    let first = race.ladder().gun(Gun::FIRST);
                    let kits: Vec<Vec<Option<u16>>> = profile.kits.iter().map(|kit| {
                        assert_eq!(kit.state, KIT_USABLE);
                        assert_eq!(kit.slots[GUN_SLOT].map(|(at, _)| at), Some(u16::from(first.gun_item)));
                        assert_eq!(kit.slots[GUN_AMMO_SLOT].map(|(at, _)| at), Some(u16::from(first.ammo_item)));
                        assert_eq!(kit.slots[10], None);
                        let dict = |slot: usize| kit.slots[slot].map(|(at, _)| profile.items[usize::from(at)].dict_id);
                        for slot in 0..PROFILE_SLOTS {
                            let Some(id) = dict(slot) else { continue };
                            let class = item_params::item_params(id).map(|p| p.class);
                            assert!(!matches!(class, Some(item_params::ItemClass::GrenadeSet | item_params::ItemClass::TrapSet)));
                        }
                        (0..PROFILE_SLOTS).map(|slot| if slot == GUN_AMMO_SLOT { None } else { dict(slot) }).collect()
                    }).collect();
                    assert!(kits.windows(2).all(|pair| pair[0] == pair[1]), "three kits alike");
                    kits[0].clone()
                }).collect();
                assert_eq!(worn[0], worn[1], "every player the same kit");
                let pockets: Vec<u16> = super::super::loadouts::POCKET_SLOTS.into_iter()
                    .filter_map(|slot| worn[0][usize::from(slot)]).collect();
                let named = |name: &str| dictionary.item_named(name).unwrap().dict_id;
                // As many as the kit opens (its armour's pockets), the medkit first.
                assert!([named("medkit"), named("bandages")].starts_with(&pockets), "{pockets:?}");
                for piece in race.armour().into_iter().flatten() {
                    let level = item_params::item_params(piece).unwrap().match_making_level;
                    assert!((band.levels().0..=band.levels().1).contains(&level), "{band:?}: {piece} at {level}");
                }
                assert!(race.gives().contains(&named("medkit")) && race.gives().contains(&race.ladder().gun(Gun::FIRST).ammo));
            }
        }
    }

    /// The same rolls, the same ladder; others, another.
    #[test]
    fn a_ladder_is_drawn_from_the_rolls_alone() {
        assert_eq!(draw(&mut rolls(7)), draw(&mut rolls(7)));
        assert!((0..20).any(|seed| draw(&mut rolls(seed)) != draw(&mut rolls(7))));
    }

    /// An example race of the game data `SRP_GAME_DATA` names (a build's server-game-data.db):
    /// `SRP_GAME_DATA=... cargo test -p survarium -- --ignored an_example_race --nocapture`.
    #[test]
    #[ignore = "needs SRP_GAME_DATA"]
    fn an_example_race() {
        // Older data may fail a later table's check: the files are set all the same.
        if let Err(why) = super::super::game_data::init() {
            println!("(the data's checks: {why:?})");
        }
        let dictionary = Dictionary::shared();
        let name = |id: u16| dictionary.item(id).map_or(String::from("?"), |item| item.name.clone());
        let mut below = rolls(20261203);
        let race = Race::draw(Band::Mid, &mut below).unwrap();
        for (gun, rung) in race.ladder().guns() {
            println!("gun {:2}: {} (level {}, strength {}), ammo {}", gun.get(), name(rung.gun),
                     item_params::item_params(rung.gun).unwrap().match_making_level, strength(rung.gun), name(rung.ammo));
        }
        for (slot, piece) in race.armour().into_iter().enumerate() {
            println!("armour slot {slot}: {}", piece.map_or(String::from("-"), |id| {
                format!("{} (level {})", name(id), item_params::item_params(id).unwrap().match_making_level)
            }));
        }
        println!("pockets: {:?}", race.kit.pockets.into_iter().flatten().map(name).collect::<Vec<_>>());
    }
}
