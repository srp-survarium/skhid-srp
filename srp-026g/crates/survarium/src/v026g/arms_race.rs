//! Arms Race (mode 20, "FFA: Arms Race"; `docs/notes/arms-race.md`): every player climbs the
//! match's ladder of 15 guns, strongest first, two kills each, then one kill with the battery.
//!
//! The rule is `srp_validate::arms_race_rule`, the one definition of its state, its bytes and the
//! options' ladder entry for the game, the world check and srp. Here: what srp makes and reads of
//! it. The ladder's draw ([`draw`]), the profiles armed with it ([`arm`]), the rule's state in a
//! trusted snapshot ([`read_back`]) and the ranking key ([`progress`]).


pub use srp_validate::arms_race_rule::{
    GUNS, Gun, Ladder, LadderGun, MAX_ITEMS, Outcome, Place, RUNGS, Rule, Rung,
};

use super::dictionary::{Dictionary, PROFILE_SLOTS};
use super::drops::Rng;
use super::equipment_level::EquipmentLevel;
use super::game_data::{GameData, GameDataError};
use super::item_params;
use super::loadouts::{self, AMMO_SLOTS, category};
use super::match_msgs::static_info::{FULL_CONDITION, KIT_NOT_LOADED, KIT_USABLE, MatchItem, MatchKit, MatchProfile, Upgrade};
use super::modifications::{MAX_RANK, Modifications};
use super::racket::free_bags;
use super::roulette::Band;
use super::roulette::{BandPool, Dealt, POCKET_KINDS, Pool, RECORD_IDS, is_medkit, module_weight, pick, pick_weighted, sold_ammo};
use super::twist::STORE_LIVES;
use super::weapon_kit;
use super::weapon_modules::{self, Fitted, Kind, Modules, Side};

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

/// The kit's armour grades, every room's (the owner, 2026-12-05: "in gun race everyone gets the
/// same set of lvl3-5"; a room capped at 10 the same, mine): all of equipment level 1. The
/// backpack has more ([`Tier::backpacks`]).
pub const ARMOUR: std::ops::RangeInclusive<u8> = 3..=5;

/// The kit slot of the backpack.
const BACK_SLOT: usize = 3;

/// The guns of a part of a ladder of three (the owner, 2026-12-05: "for first 10 kills everyone gets
/// random one from lvl11-15 band, for next 10 kills from lvl5-10, for next 10 kills from lvl0-5",
/// at [`srp_validate::arms_race_rule::KILLS_A_GUN`] kills a gun).
pub const GUNS_A_PART: usize = GUNS / 3;

/// A part of a ladder: how many guns it has, of which strengths, in the order drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub guns: usize,
    pub strengths: std::ops::RangeInclusive<i16>,
}

/// The parts of a ladder, strongest first: all its guns.
const fn ladder_of<const PARTS: usize>(parts: [Part; PARTS]) -> [Part; PARTS] {
    let (mut guns, mut at) = (0, 0);
    while at < PARTS {
        guns += parts[at].guns;
        at += 1;
    }
    assert!(guns == GUNS, "a ladder's parts have all its guns");
    parts
}

/// What a room's Arms Race is dealt with, by the room's level cap: the highest whose guns all fit
/// under the cap. The caps in use are the equipment levels' own (6, 10, 15).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tier {
    /// A room of any level or of level 15 (equipment level 3): the ladder's parts of strengths 11
    /// to 15, 5 to 10, and 5 and under.
    Full,
    /// A room capped at level 10 to 14 (equipment level 2; the owner, 2026-12-26: "in lvl2 rooms
    /// lvl2 weapons (first half) then half is lvl1"): 8 guns of strengths 7 to 10, then 7 of 6 and
    /// under (8 and 7 a pick).
    Ten,
    /// A room capped at level 6 to 9 (equipment level 1; the owner, 2026-12-26: "in lvl1 rooms it
    /// should be just lvl1 weapons"): three parts of strengths 4 to 6, 2 and 3, and 1 and under
    /// (the bounds a pick).
    Six,
}

impl Tier {
    /// The tier of a room that lets in equipment up to `max_level` (0: any); none under level 6
    /// (no Arms Race is dealt there; no room has such a cap).
    pub const fn of_room(max_level: u8) -> Option<Self> {
        match max_level {
            0 | 15.. => Some(Self::Full),
            10.. => Some(Self::Ten),
            6.. => Some(Self::Six),
            _ => None,
        }
    }

    /// Its ladder's parts, in the ladder's order. The last takes the pistols counted under 0 (a
    /// TT-33 of level 0 is -2).
    pub const fn parts(self) -> &'static [Part] {
        const fn third(strengths: std::ops::RangeInclusive<i16>) -> Part {
            Part { guns: GUNS_A_PART, strengths }
        }
        const FULL: &[Part] = &ladder_of([third(11..=15), third(5..=10), third(i16::MIN..=5)]);
        const TEN: &[Part] =
            &ladder_of([Part { guns: 8, strengths: 7..=10 }, Part { guns: 7, strengths: i16::MIN..=6 }]);
        const SIX: &[Part] = &ladder_of([third(4..=6), third(2..=3), third(i16::MIN..=1)]);
        match self {
            Self::Full => FULL,
            Self::Ten => TEN,
            Self::Six => SIX,
        }
    }

    /// The highest level of a gun its ladder may draw.
    pub const fn top_gun(self) -> u8 {
        match self {
            Self::Full => 15,
            Self::Ten => 10,
            Self::Six => 6,
        }
    }

    /// The grades of its kit's backpack (the owner, 2026-12-26: "should allow for lvl2-3
    /// backpacks too"): the kit's own ([`ARMOUR`]), and every one of equipment levels 2 and 3 its
    /// room lets in, as its guns ([`Self::top_gun`]; a pick): none of them in a room of level 1.
    /// Level 1's other grades stay out.
    pub const fn backpacks(self) -> [std::ops::RangeInclusive<u8>; 2] {
        [ARMOUR, EquipmentLevel::Two.grades().0..=self.top_gun()]
    }

    /// Whether its kit may wear a piece of `grade` in the armour slot `slot`.
    fn wears(self, slot: usize, grade: u8) -> bool {
        match slot {
            BACK_SLOT => self.backpacks().iter().any(|grades| grades.contains(&grade)),
            _ => ARMOUR.contains(&grade),
        }
    }

    /// What its kit's armour is drawn from, each piece of a slot as likely.
    fn armour(self) -> BandPool {
        Pool::shared().with_armour_where(Band::High, |slot, grade| self.wears(slot, grade))
    }

    pub const ALL: [Self; 3] = [Self::Full, Self::Ten, Self::Six];
}

/// A gun the ladder may draw, with its ammunition and its strength on the ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate {
    gun: super::roulette::Gun,
    /// Its `match_making_level`, a pistol's less [`PISTOL_HANDICAP`].
    strength: i16,
}

/// Every gun Roulette deals from, each once (any band: one the shop offers an ammunition for; a pistol held in one hand, the Kashtan none) of
/// `tier`'s levels ([`Tier::top_gun`] at most), in dict id order: one pool, every class alike.
fn candidates(dictionary: &Dictionary, tier: Tier) -> Vec<Candidate> {
    let pool = Pool::shared();
    let mut out: Vec<Candidate> = Vec::new();
    for band in Band::ALL {
        for &gun in pool.band(band).guns() {
            if out.iter().any(|candidate| candidate.gun.gun == gun.gun) {
                continue;
            }
            let Some(item) = dictionary.item(gun.gun) else { continue };
            let level = item_params::item_params(gun.gun).map_or(0, |params| params.match_making_level);
            if level > tier.top_gun() {
                continue;
            }
            let handicap = if item.category == category::PISTOLS { PISTOL_HANDICAP } else { 0 };
            out.push(Candidate { gun, strength: i16::from(level) - handicap });
        }
    }
    out.sort_by_key(|candidate| candidate.gun.gun);
    out
}

/// The match's ladder, each choice one of `below`'s rolls (`below(n)` is under `n`; the owner,
/// 2026-12-03: "randomized though the same per match"): for each of `tier`'s parts
/// ([`Tier::parts`]), in order, its guns of its strengths drawn from `tier`'s pool
/// ([`candidates`]) without replacement, each as likely, in the order drawn; a gun is never drawn
/// twice (a level-5 gun drawn in the second part is not in the third's). Each gun's ammunition one
/// of those the shop sells for it, each as likely (the owner, 2026-12-05: "that weapon had
/// different ammo types"). Gun `n` is every profile's item `n`, the ammunitions each once after the
/// guns. `None` when a part has fewer guns than it deals ([`check`] refuses such data at start).
pub fn draw(tier: Tier, below: &mut impl FnMut(usize) -> usize) -> Option<Ladder> {
    let pool = candidates(Dictionary::shared(), tier);
    let mut drawn: Vec<u16> = Vec::with_capacity(GUNS);
    for part in tier.parts() {
        let mut left: Vec<u16> = pool.iter()
            .filter(|candidate| part.strengths.contains(&candidate.strength) && !drawn.contains(&candidate.gun.gun))
            .map(|candidate| candidate.gun.gun)
            .collect();
        if left.len() < part.guns {
            return None;
        }
        for _ in 0..part.guns {
            drawn.push(left.remove(pick(left.len(), below)));
        }
    }
    let mut ammo: Vec<u16> = Vec::new();
    let mut guns: Vec<LadderGun> = Vec::with_capacity(GUNS);
    for (at, &gun) in drawn.iter().enumerate() {
        let sold = sold_ammo(gun);
        let stack = sold.get(pick(sold.len().max(1), below))?.ammo;
        let ammo_at = ammo.iter().position(|&kind| kind == stack).unwrap_or_else(|| {
            ammo.push(stack);
            ammo.len() - 1
        });
        guns.push(LadderGun { gun, ammo: stack, gun_item: at as u8, ammo_item: (GUNS + ammo_at) as u8 });
    }
    Ladder::new(guns.try_into().ok()?).ok()
}

/// The ladder gun's modifications and attachments, drawn with the race and worn by every
/// profile's copy of the gun ([`arm`]) as its modifications and records, so each game's cook of
/// the gun (from the profile, `weapon_pickup::Recipe::Ladder`) builds it so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Dress {
    /// Its rolled modifications, in the order rolled.
    bonuses: [Option<u32>; MAX_RANK],
    /// Its modules: a scope, a muzzle device, a grip, a second sight and its side.
    fitted: Fitted,
}

impl Dress {
    /// `gun`'s, each choice one of `below`'s rolls, its modifications from `rng`:
    /// - for each kind of module in [`Kind::ALL`]'s order, one of those it takes that fit beside
    ///   the ones drawn before it ([`Modules::check`]), by [`module_weight`] (a scope of 4x or
    ///   more a third as likely as another, as Roulette's), a second sight on either side it may
    ///   go on; nothing only where none fits. A sniper rifle's scope is its own (the one its
    ///   config names), as Roulette's;
    /// - [`MAX_RANK`] modifications ("gold"), each of another type, by the drops' weights
    ///   ([`Modifications::roll_for_rarity`]); fewer when it takes fewer types.
    fn draw(gun: u16, below: &mut impl FnMut(usize) -> usize, rng: &mut Rng) -> Self {
        let dictionary = Dictionary::shared();
        let modules = Modules::shared();
        let sniper = dictionary.item(gun).is_some_and(|item| item.category == category::SNIPER_RIFLES);
        let is_item = |id: u16| dictionary.item(id).is_some();
        let fits = modules.fits(gun);
        let mut fitted = Fitted::default();
        for kind in Kind::ALL {
            if sniper && kind == Kind::Scope {
                continue;
            }
            let candidates: Vec<(Fitted, u32)> = fits.iter()
                // An optic it holds as its scope is not its second sight too: the kit names a
                // module once (`weapon_kit::Malformed::DictTwice`), as an account holds an item once.
                .filter(|&&(module, of)| of == kind && is_item(module) && !Kind::ALL.into_iter().any(|k| fitted.of(k) == Some(module)))
                .flat_map(|&(module, _)| {
                    let with = fitted.with(kind, Some(module));
                    let weight = module_weight(kind, module);
                    match kind {
                        Kind::SecondSight => vec![(with.on_side(Side::Left), weight), (with.on_side(Side::Right), weight)],
                        _ => vec![(with, weight)],
                    }
                })
                .filter(|&(with, _)| modules.check(gun, with).is_ok())
                .collect();
            if !candidates.is_empty() {
                let weights: Vec<u32> = candidates.iter().map(|&(_, weight)| weight).collect();
                fitted = candidates[pick_weighted(&weights, below)].0;
            }
        }
        let mut bonuses = [None; MAX_RANK];
        let rolled = Modifications::shared().roll_for_rarity(gun, MAX_RANK as u8, rng);
        for (bonus, id) in bonuses.iter_mut().zip(rolled) {
            *bonus = Some(id);
        }
        Self { bonuses, fitted }
    }

    /// Its modifications, `(id, defect)`.
    pub fn modifications(&self) -> Vec<(u32, bool)> {
        self.bonuses.iter().flatten().map(|&id| (id, false)).collect()
    }

    pub const fn fitted(&self) -> Fitted {
        self.fitted
    }

    /// Its records as the client is sent them (`weapon_kit::pack`, as an account's weapon's): the
    /// modules in their slots, a second sight's value its side; the records' item
    /// ids from `ids` (no item of the profile, as Roulette's modules).
    fn records(&self, ids: &mut impl FnMut() -> u32) -> Vec<Upgrade> {
        let modules = Kind::ALL.into_iter().filter_map(|kind| {
            let value = match (kind, self.fitted.second_sight) {
                (Kind::SecondSight, Some((_, side))) => weapon_modules::side_value(side),
                _ => 0,
            };
            Some((self.fitted.of(kind)?, weapon_modules::slot_of(kind), value))
        });
        let held: Vec<super::lobby::Upgrade> = modules
            .map(|(dict_id, param, value)| super::lobby::Upgrade { id: ids(), a: u32::from(dict_id), value, param })
            .collect();
        weapon_kit::pack(&held).into_iter()
            .map(|record| Upgrade { id: record.id, unknown_4: record.a, unknown_8: record.value, param: record.param })
            .collect()
    }
}

/// Stackable items the player can equip in a pocket and use without dealing damage.
fn pocket_items() -> Vec<u16> {
    use item_params::ItemClass;
    let dictionary = Dictionary::shared();
    dictionary.items.iter()
        .filter(|item| item.is_stack && dictionary.fits(item.dict_id, super::loadouts::POCKET_SLOTS[0]))
        .filter(|item| match item_params::item_params(item.dict_id).map(|p| p.class) {
            Some(ItemClass::Medkit { .. } | ItemClass::Booster) => true,
            Some(ItemClass::GrenadeSet) => super::weapons::grenade_named(&item.name)
                .is_some_and(|g| g.splash_max_damage == 0.0 && g.splash_min_damage == 0.0),
            _ => false,
        })
        .map(|item| item.dict_id)
        .collect()
}

/// The kit's pocket items in the order the pockets take them, each one of `below`'s rolls: a
/// medkit first, each as likely (the owner, 2026-12-05: "make sure players always have medkits
/// too"), then distinct others of [`pocket_items`] (another medkit among them). `None` when the
/// game data has no medkit or too few items ([`check`]).
fn pockets(below: &mut impl FnMut(usize) -> usize) -> Option<[Option<u16>; POCKET_KINDS]> {
    let dictionary = Dictionary::shared();
    let mut pool = pocket_items();
    let medkits: Vec<u16> = pool.iter().copied()
        .filter(|&id| dictionary.item(id).is_some_and(is_medkit))
        .collect();
    if medkits.is_empty() || pool.len() < POCKET_KINDS {
        return None;
    }
    let medkit = medkits[pick(medkits.len(), below)];
    pool.retain(|&id| id != medkit);
    Some(std::array::from_fn(|at| match at {
        0 => Some(medkit),
        _ => Some(pool.swap_remove(pick(pool.len(), below))),
    }))
}

/// One seeded kit for the match, with its tier's armour ([`Tier::wears`]), a medkit and distinct
/// non-damaging pocket items and the first ladder gun. Every ladder gun has its own dress.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Race {
    ladder: Ladder,
    tier: Tier,
    kit: Dealt,
    dress: [Dress; GUNS],
}

impl Race {
    /// The ladder of `tier` ([`draw`]), its kit ([`Tier::armour`]) and the guns' dress ([`Dress::draw`], in the
    /// ladder's order, their modifications from a generator seeded by two rolls), each choice one
    /// of `below`'s rolls. `None` when the game data has no ladder or too few distinct pocket items ([`check`]).
    pub fn draw(tier: Tier, below: &mut impl FnMut(usize) -> usize) -> Option<Self> {
        let ladder = draw(tier, below)?;
        let first = ladder.gun(Gun::FIRST);
        let mut main = candidates(Dictionary::shared(), tier).into_iter().find(|c| c.gun.gun == first.gun)?.gun;
        main.ammo = sold_ammo(first.gun).into_iter().find(|ammo| ammo.ammo == first.ammo)?;
        main.second = None;
        let pockets = pockets(below)?;
        let kit = tier.armour().dressed(main, pockets, below);
        let mut rng = Rng::new((pick(1 << 31, below) as u64) << 32 | pick(1 << 31, below) as u64);
        let mut dress = [Dress::default(); GUNS];
        for ((_, rung), dress) in ladder.guns().zip(&mut dress) {
            *dress = Dress::draw(rung.gun, below, &mut rng);
        }
        Some(Self { ladder, tier, kit, dress })
    }

    pub const fn ladder(&self) -> &Ladder {
        &self.ladder
    }

    pub const fn tier(&self) -> Tier {
        self.tier
    }

    /// What ladder gun `gun` comes with.
    pub const fn dress(&self, gun: Gun) -> &Dress {
        &self.dress[gun.index()]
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

/// The game data has a ladder and a kit of every tier to draw: srp refuses to start otherwise.
pub fn check(data: &GameData) -> Result<(), GameDataError> {
    Tier::ALL.into_iter().try_for_each(|tier| check_tier(data, tier))
}

fn check_tier(data: &GameData, tier: Tier) -> Result<(), GameDataError> {
    let pool = candidates(Dictionary::shared(), tier);
    let parts = tier.parts();
    // Every draw has its guns: a part has its own and those the earlier parts that share its
    // strengths may take first.
    for (at, part) in parts.iter().enumerate() {
        let strengths = &part.strengths;
        let shares = |earlier: &&Part| earlier.strengths.start() <= strengths.end() && strengths.start() <= earlier.strengths.end();
        let taken: usize = parts[..at].iter().filter(shares).map(|earlier| earlier.guns).sum();
        let needed = part.guns + taken;
        let has = pool.iter().filter(|candidate| strengths.contains(&candidate.strength)).count();
        if has < needed {
            return Err(GameDataError(format!(
                "{}: Arms Race ({tier:?}): part {} of the ladder (strengths {strengths:?}) has {has} guns, needs {needed}",
                data.origin, at + 1
            )));
        }
    }
    let mut rolls = 0usize;
    let mut below = |n: usize| {
        rolls += 1;
        rolls % n
    };
    Race::draw(tier, &mut below).map(|_| ()).ok_or_else(|| GameDataError(format!(
        "{}: Arms Race needs a medkit and {POCKET_KINDS} distinct pocket items, found {}", data.origin, pocket_items().len()
    )))
}

/// The weapon slots and the slot of a weapon 1's rounds.
const GUN_SLOT: usize = 7;
const GUN_AMMO_SLOT: usize = 8;

/// `profile` armed for `race`: nothing of its own but its kits' ids, names and skills. Its items
/// are the ladder's (gun `n` item `n`, wearing its [`Dress`]: its modifications, its records with
/// ids from [`RECORD_IDS`]; the ammunitions after them, [`Ladder`]), then the kit's
/// armour and pocket items, each once, whole. Its first kit is the race's kit (the owner,
/// 2026-12-04: "there should be single profile, don't see the reason to have 3"), with that kit's
/// own skills, held to the layout they give (its pockets, each full, its ammo bags): the first gun
/// in slot 7 and its ammunition in slot 8, as many clips as the kit's ammo bags take; its other
/// kits are not loaded and empty (`KIT_NOT_LOADED`, as Pistols' third: no player object, a pick of
/// one changes nothing, a late joiner is bound to the first). Each stack's store is what the kit
/// holds of it in all its slots [`STORE_LIVES`] times (an ammunition's for any gun of the ladder).
pub fn arm(profile: &mut MatchProfile, race: &Race) {
    let dictionary = Dictionary::shared();
    let ladder = &race.ladder;
    let head = ladder.guns().map(|(_, rung)| usize::from(rung.ammo_item) + 1).max().unwrap_or(GUNS);
    let mut items: Vec<MatchItem> = (0..head)
        .map(|at| MatchItem { instance_id: at as u32 + 1, ..MatchItem::default() })
        .collect();
    let mut next_record = RECORD_IDS;
    let mut record_id = || {
        next_record += 1;
        next_record
    };
    for (gun, rung) in ladder.guns() {
        let dress = race.dress(gun);
        let item = &mut items[usize::from(rung.gun_item)];
        item.dict_id = rung.gun;
        item.condition_or_stack = FULL_CONDITION;
        item.modifications = dress.modifications();
        item.upgrades = dress.records(&mut record_id);
        items[usize::from(rung.ammo_item)].dict_id = rung.ammo;
    }
    let first = ladder.gun(Gun::FIRST);
    let rounds_of = |kit: &MatchKit, items: &[MatchItem], rung: LadderGun| -> u32 {
        let bags = free_bags(kit, items);
        item_params::item_params(rung.ammo)
            .filter(|params| params.clip_size > 0 && params.required_bags > 0)
            .map_or(0, |params| bags / params.required_bags * params.clip_size)
    };
    for (n, kit) in profile.kits.iter_mut().enumerate() {
        let name = std::mem::take(&mut kit.name);
        let mut skills = loadouts::match_kit_skills(kit, &profile.items);
        if n > 0 {
            *kit = MatchKit::new(KIT_NOT_LOADED, kit.id, name, [None; PROFILE_SLOTS], skills);
            continue;
        }
        let technical = &mut skills[technical_skills::MODIFIER];
        if let Some(parsed) = technical_skills::Skills::parse(*technical) {
            *technical = parsed.without_toxic_smoke().pack();
        }
        let mut slots = [None; PROFILE_SLOTS];
        let mut units_of: Vec<(usize, u32)> = Vec::new();
        for (slot, held) in race.kit.slots(&skills).into_iter().enumerate() {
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
                        modifications: race.kit.bonuses_at(slot).modifications(),
                        ..MatchItem::default()
                    });
                    items.len() - 1
                });
            match units_of.iter_mut().find(|(item, _)| *item == at) {
                Some((_, sum)) => *sum += units,
                None => units_of.push((at, units)),
            }
            slots[slot] = Some((at as u16, u16::try_from(units).unwrap_or(u16::MAX)));
        }
        for (at, units) in units_of {
            if dictionary.is_stack(items[at].dict_id) {
                let store = &mut items[at].condition_or_stack;
                *store = (*store).max(units.saturating_mul(STORE_LIVES));
            }
        }
        slots[GUN_SLOT] = Some((u16::from(first.gun_item), 1));
        let worn = slots.iter().flatten().map(|&(at, _)| items[usize::from(at)].dict_id);
        let block = loadouts::kit_block(&skills, worn);
        *kit = MatchKit::new(KIT_USABLE, kit.id, name, slots, block);
        let rounds = rounds_of(kit, &items, first).max(1);
        kit.slots[GUN_AMMO_SLOT] = Some((u16::from(first.ammo_item), u16::try_from(rounds).unwrap_or(u16::MAX)));
    }
    for (_, rung) in ladder.guns() {
        let most = profile.kits.iter().filter(|kit| kit.state == KIT_USABLE).map(|kit| {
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
                body: Body::Weapon(Shape {
                    states: gun.states,
                    chamber: gun.chamber,
                    mechanism: gun.mechanism,
                    ammo: Ammo::Picked,
                }),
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

    /// Seeds far apart, as a match's are.
    fn seeded(seed: u64) -> impl FnMut(usize) -> usize {
        rolls(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    /// Whether `count` of `draws` is within five standard deviations of a share of `p`.
    fn near(count: u32, draws: u32, p: f64) -> bool {
        let expected = f64::from(draws) * p;
        (f64::from(count) - expected).abs() <= 5.0 * (expected * (1.0 - p)).sqrt().max(1.0)
    }

    /// The test data's ladders of each tier over 10,000 seeds: gun `k` of its part's strengths
    /// (a pistol two levels under its level), 15 different guns none over the tier's top;
    /// each gun of the first part as likely at each of its rungs (the later parts lose what
    /// the earlier drew); every gun's ammunition one the shop sells for it, each one drawn as
    /// often as the others.
    #[test]
    fn a_ladder_is_its_parts_of_random_guns() {
        use std::collections::HashMap;
        const SEEDS: u32 = 10_000;
        let dictionary = Dictionary::shared();
        for tier in Tier::ALL {
            let pool = candidates(dictionary, tier);
            let strength = |gun: u16| pool.iter().find(|c| c.gun.gun == gun).unwrap().strength;
            let part_of: Vec<&Part> = tier.parts().iter().flat_map(|part| std::iter::repeat_n(part, part.guns)).collect();
            let first: Vec<u16> = pool.iter().filter(|c| part_of[0].strengths.contains(&c.strength)).map(|c| c.gun.gun).collect();
            let mut at_rung: HashMap<(usize, u16), u32> = HashMap::new();
            let mut ammo: HashMap<(u16, u16), u32> = HashMap::new();
            for seed in 0..SEEDS {
                let ladder = draw(tier, &mut seeded(u64::from(seed))).expect("the test data has a ladder");
                let guns: Vec<LadderGun> = ladder.guns().map(|(_, rung)| rung).collect();
                for (k, rung) in guns.iter().enumerate() {
                    assert!(part_of[k].strengths.contains(&strength(rung.gun)), "{tier:?} gun {k} of {guns:?}");
                    assert_eq!(usize::from(rung.gun_item), k);
                    assert!(item_params::item_params(rung.gun).unwrap().match_making_level <= tier.top_gun());
                    assert!(usize::from(rung.ammo_item) >= GUNS);
                    assert!(sold_ammo(rung.gun).iter().any(|sold| sold.ammo == rung.ammo), "{rung:?}");
                    assert!(guns.iter().filter(|other| other.gun == rung.gun).count() == 1);
                    *at_rung.entry((k, rung.gun)).or_default() += 1;
                    *ammo.entry((rung.gun, rung.ammo)).or_default() += 1;
                }
            }
            for k in 0..tier.parts()[0].guns {
                for &gun in &first {
                    let count = at_rung.get(&(k, gun)).copied().unwrap_or(0);
                    assert!(near(count, SEEDS, 1.0 / first.len() as f64), "{tier:?}: gun {gun} at rung {k}: {count} of {SEEDS}");
                }
            }
            for candidate in &pool {
                let sold = sold_ammo(candidate.gun.gun);
                let drawn: u32 = sold.iter().map(|kind| ammo.get(&(candidate.gun.gun, kind.ammo)).copied().unwrap_or(0)).sum();
                for kind in &sold {
                    let count = ammo.get(&(candidate.gun.gun, kind.ammo)).copied().unwrap_or(0);
                    assert!(drawn == 0 || near(count, drawn, 1.0 / sold.len() as f64), "{tier:?}: {} of {drawn} with {}", count, kind.ammo);
                }
            }
        }
        let pistol = candidates(dictionary, Tier::Full).into_iter()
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

    /// Every ladder gun of a profile wears its dress, the same in every profile: its modifications
    /// (three of three types where it takes three), its modules as the records
    /// the client unpacks, a module of every kind it takes (a sniper rifle's scope its own), a fit
    /// the game allows.
    #[test]
    fn every_ladder_gun_wears_its_dress() {
        dressed(0..20);
    }

    /// [`every_ladder_gun_wears_its_dress`] over the races of `seeds`.
    fn dressed(seeds: std::ops::Range<u64>) {
        let modules = Modules::shared();
        for seed in seeds {
            let race = Race::draw(Tier::ALL[seed as usize % Tier::ALL.len()], &mut rolls(seed)).unwrap();
            let mut sent = profile("racer");
            // Half of them a first kit whose skills open four more pockets, each two larger.
            if seed % 4 >= 2 {
                use super::super::skills::slot_modifier::{POCKET_SLOTS, POCKET_SLOT_SIZE};
                sent.kits[0].modifiers[POCKET_SLOTS] = 4.0;
                sent.kits[0].modifiers[POCKET_SLOT_SIZE] = 2.0;
            }
            arm(&mut sent, &race);
            static_info::check_sent(0, &sent, Dictionary::shared()).unwrap();
            one_kit_full_pockets(&sent);
            let armed: Vec<MatchProfile> = (0..2).map(|n| {
                let mut profile = profile(&format!("racer {n}"));
                arm(&mut profile, &race);
                profile
            }).collect();
            assert_eq!(armed[0].items, armed[1].items, "every profile's ladder alike");
            for (gun, rung) in race.ladder().guns() {
                let dress = race.dress(gun);
                let item = &armed[0].items[usize::from(rung.gun_item)];
                assert_eq!(item.modifications, dress.modifications());
                let types: Vec<u8> = item.modifications.iter()
                    .map(|&(id, _)| Modifications::shared().modification(id).unwrap().kind).collect();
                assert!(types.iter().enumerate().all(|(at, t)| !types[..at].contains(t)), "{types:?}");
                assert!(types.len() == MAX_RANK || Modifications::shared().roll(rung.gun, &dress.bonuses.iter().flatten().copied().collect::<Vec<_>>(), &mut Rng::new(1)).is_none());
                let records: Vec<super::super::lobby::Upgrade> = item.upgrades.iter()
                    .map(|r| super::super::lobby::Upgrade { id: r.id, a: r.unknown_4, value: r.unknown_8, param: r.param })
                    .collect();
                let logical = weapon_kit::unpack(&records).unwrap();
                let held = |slot: u8| logical.iter().find(|u| u.param == slot).map(|u| u.a as u16);
                assert_eq!(held(super::super::modifications::WEAPON_CAMO_SLOT), None);
                for kind in Kind::ALL {
                    assert_eq!(held(weapon_modules::slot_of(kind)), dress.fitted().of(kind), "{kind:?}");
                }
                assert!(modules.check(rung.gun, dress.fitted()).is_ok());
                let sniper = Dictionary::shared().item(rung.gun).unwrap().category == category::SNIPER_RIFLES;
                for kind in Kind::ALL.into_iter().filter(|&kind| !(sniper && kind == Kind::Scope)) {
                    if dress.fitted().of(kind).is_none() {
                        let fits = |module: u16| [Side::Left, Side::Right].into_iter().any(|side| {
                            let with = dress.fitted().with(kind, Some(module));
                            let with = if kind == Kind::SecondSight { with.on_side(side) } else { with };
                            modules.check(rung.gun, with).is_ok()
                        });
                        let held = |module: u16| Kind::ALL.into_iter().any(|k| dress.fitted().of(k) == Some(module));
                        assert!(!modules.fits(rung.gun).iter().any(|&(module, of)| of == kind && !held(module) && fits(module)),
                                "{kind:?} left empty");
                    }
                }
            }
        }
    }

    /// `profile`'s one loaded kit (its first; the others not loaded and empty) fills every pocket
    /// its layout opens, each as full as the pocket holds (its skills' pocket bonuses counted), the
    /// items all distinct, each with a store of [`STORE_LIVES`] refills.
    fn one_kit_full_pockets(profile: &MatchProfile) {
        use super::super::loadouts::{KitLayout, POCKET_SLOTS};
        let (kit, rest) = profile.kits.split_first().unwrap();
        assert_eq!(kit.state, KIT_USABLE);
        for other in rest {
            assert_eq!(other.state, KIT_NOT_LOADED);
            assert!(other.slots.iter().all(Option::is_none));
        }
        let held = |slot: u8| kit.slots[usize::from(slot)].map(|(at, units)| (&profile.items[usize::from(at)], units));
        let worn = || (0..PROFILE_SLOTS as u8).filter_map(held).map(|(item, _)| (item.dict_id, item.modifications.clone()));
        let layout = KitLayout::of_match_kit(kit, &profile.items);
        let eligible = pocket_items();
        let mut seen = std::collections::BTreeSet::new();
        let pockets: Vec<(u16, u32)> = POCKET_SLOTS.into_iter().filter_map(held).map(|(item, units)| (item.dict_id, u32::from(units))).collect();
        assert!(layout.pockets() > 0);
        let skilled = kit.modifiers[super::super::skills::slot_modifier::POCKET_SLOTS] > 0.0;
        let unskilled = KitLayout::of_kit(worn(), &[0.0; super::super::skills::MODIFIERS]).pockets();
        assert!(!skilled || layout.pockets() > unskilled, "the skills open more: {unskilled} -> {}", layout.pockets());
        assert_eq!(pockets.len(), layout.pockets() as usize, "every pocket the kit opens: {pockets:?}");
        for (at, (&slot, &(dict_id, units))) in POCKET_SLOTS.iter().zip(&pockets).enumerate() {
            assert!(eligible.contains(&dict_id) && seen.insert(dict_id), "pocket {at}: {dict_id}");
            let mut most = [None; PROFILE_SLOTS];
            most[usize::from(slot)] = Some((dict_id, u32::from(u16::MAX)));
            assert_eq!(Some(units), layout.kept(&most)[usize::from(slot)].map(|(_, units)| units), "pocket {at} full");
        }
        for (dict_id, units) in pockets {
            let item = profile.items.iter().find(|item| item.dict_id == dict_id).unwrap();
            assert_eq!(item.condition_or_stack, units * STORE_LIVES);
        }
    }

    #[test]
    fn non_damaging_pocket_pool() {
        let dictionary = Dictionary::shared();
        let names: Vec<_> = pocket_items().into_iter()
            .map(|id| dictionary.item(id).unwrap().name.as_str()).collect();
        for required in ["medkit", "bandages", "painkiller", "antitoxin", "rdg-m", "respawn_booster",
                         "regeneration_booster", "weight_booster", "speed_booster", "aiming_booster", "artefact_booster"] {
            assert!(names.contains(&required), "missing {required} from {names:?}");
        }
        assert!(!names.contains(&"rgd-5"));
        assert!(!names.contains(&"trap_set"));
    }

    /// Two profiles of their own different kits (Roulette hands, grenades and all, as accounts')
    /// armed for one race wear exactly its kit, in their one loaded kit: the ladder's items first,
    /// the same armour of its tier's levels, every pocket full of distinct non-damaging items
    /// ([`one_kit_full_pockets`]), the first gun in slot 7 and its ammunition in slot 8, slot 10
    /// empty, under the game's item limit, sent as the static info sends a profile.
    #[test]
    fn every_profile_wears_the_races_one_kit() {
        let dictionary = Dictionary::shared();
        check(super::super::game_data::shared()).unwrap();
        for seed in 0..20 {
            for (tier, band) in Tier::ALL.into_iter().zip([Band::High, Band::Mid, Band::Low]) {
                let race = Race::draw(tier, &mut rolls(seed)).unwrap();
                assert_eq!(Race::draw(tier, &mut rolls(seed)), Some(race), "the same rolls, the same race");
                let worn: Vec<Vec<Option<u16>>> = (0..2).map(|n| {
                    let mut profile = profile(&format!("racer {n}"));
                    super::super::roulette::arm(&mut profile, &Hand::deal(band, &mut rolls(seed + 100 + n)));
                    arm(&mut profile, &race);
                    assert!(profile.items.len() <= usize::from(MAX_ITEMS));
                    static_info::check_sent(0, &profile, dictionary).unwrap();
                    one_kit_full_pockets(&profile);
                    for (_, rung) in race.ladder().guns() {
                        assert_eq!(profile.items[usize::from(rung.gun_item)].dict_id, rung.gun);
                        assert_eq!(profile.items[usize::from(rung.ammo_item)].dict_id, rung.ammo);
                    }
                    let first = race.ladder().gun(Gun::FIRST);
                    let kits: Vec<Vec<Option<u16>>> = profile.kits.iter().take(1).map(|kit| {
                        assert_eq!(kit.slots[GUN_SLOT].map(|(at, _)| at), Some(u16::from(first.gun_item)));
                        assert_eq!(kit.slots[GUN_AMMO_SLOT].map(|(at, _)| at), Some(u16::from(first.ammo_item)));
                        assert_eq!(kit.slots[10], None);
                        let dict = |slot: usize| kit.slots[slot].map(|(at, _)| profile.items[usize::from(at)].dict_id);
                        (0..PROFILE_SLOTS).map(|slot| if slot == GUN_AMMO_SLOT { None } else { dict(slot) }).collect()
                    }).collect();
                    kits[0].clone()
                }).collect();
                assert_eq!(worn[0], worn[1], "every player the same kit");
                for (slot, piece) in race.armour().into_iter().enumerate() {
                    let Some(piece) = piece else { continue };
                    let level = item_params::item_params(piece).unwrap().match_making_level;
                    assert!(tier.wears(slot, level), "{tier:?}: slot {slot}, {piece} at {level}");
                }
                assert!(race.kit.pockets.into_iter().flatten().all(|id| race.gives().contains(&id)) && race.gives().contains(&race.ladder().gun(Gun::FIRST).ammo));
            }
        }
    }

    /// A race's kit dealt in a whole set carries that set's bonus and not the lobby kit's (the test
    /// data's OZK-18KB's pocket unit, the Zubr UM-4's weight limit): every pocket full to the depth
    /// it gives ([`one_kit_full_pockets`]).
    #[test]
    fn a_race_kit_carries_its_own_sets_bonus_alone() {
        use super::super::roulette::{Bonuses, Piece};
        use super::super::skills::{MODIFIERS, modifier_index, slot_modifier::POCKET_SLOT_SIZE};
        let dictionary = Dictionary::shared();
        let dict = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let mut race = Race::draw(Tier::ALL[0], &mut rolls(3)).unwrap();
        race.kit.armour = [None; 7];
        for (slot, name) in [(0, "ren_helmet_5"), (2, "ren_torso_5"), (3, "ren_back_5"), (4, "ren_legs_5"), (5, "ren_gloves_5"), (6, "ren_boots_5")] {
            race.kit.armour[slot] = Some(Piece { piece: dict(name), bonuses: Bonuses::default() });
        }
        let zubr = [(0, "ren_helmet_6"), (2, "ren_torso_6"), (4, "ren_legs_6"), (5, "ren_gloves_6"), (6, "ren_boots_6")];
        let lobby = super::super::loadouts::Loadout::from_names(dictionary, zubr).unwrap();
        let mut profile = MatchProfile::from_loadouts("racer", 0, &[&lobby], [0.0; MODIFIERS], dictionary, 1);
        let carry = modifier_index("max_carried_weight").unwrap();
        assert!(profile.kits[0].modifiers[carry] > 0.0);
        arm(&mut profile, &race);
        assert_eq!(profile.kits[0].modifiers[carry], 0.0);
        assert_eq!(profile.kits[0].modifiers[POCKET_SLOT_SIZE], 1.0);
        one_kit_full_pockets(&profile);
    }

    /// Every race's kit over 2,000 seeds of each tier: its tier's armour ([`Tier::wears`]) in every
    /// slot (or covered by another piece), carried by a player of no skills, relief modifications
    /// only where it would not be carried without them; armed for a player whose kit opens one
    /// pocket (no pocket skill, the bare kit's own count) and for one with a pocket skill, the
    /// first pocket a medkit and the same items in the same pockets as far as each has pockets.
    #[test]
    fn every_race_kit_is_whole_with_a_medkit_first() {
        use super::super::loadouts::POCKET_SLOTS;
        use super::super::roulette::tests::{reliefs_worn, whole};
        use super::super::skills::slot_modifier;
        let dictionary = Dictionary::shared();
        for tier in Tier::ALL {
            let pool = tier.armour();
            for seed in 0..2_000u64 {
                let race = Race::draw(tier, &mut seeded(seed)).unwrap();
                assert!(whole(&race.kit, &pool), "{tier:?} {seed}: {:?}", race.kit.armour);
                assert!(race.kit.fits(), "{tier:?} {seed}");
                if !reliefs_worn(&race.kit).is_empty() {
                    let mut bare = race.kit;
                    bare.armour.iter_mut().flatten().for_each(|piece| piece.bonuses = Default::default());
                    assert!(!bare.fits(), "{tier:?} {seed}: relieved, and carried without");
                }
                let pockets: Vec<Vec<u16>> = [0.0, 1.0].into_iter().map(|skill| {
                    let mut armed = profile("racer");
                    armed.kits[0].modifiers[slot_modifier::POCKET_SLOTS] = skill;
                    arm(&mut armed, &race);
                    POCKET_SLOTS.into_iter()
                        .filter_map(|slot| armed.kits[0].slots[usize::from(slot)])
                        .map(|(at, _)| armed.items[usize::from(at)].dict_id)
                        .collect()
                }).collect();
                let (fewer, more) = (&pockets[0], &pockets[1]);
                assert!(!fewer.is_empty() && fewer.len() < more.len(), "{tier:?} {seed}: {pockets:?}");
                assert!(dictionary.item(fewer[0]).is_some_and(is_medkit), "{tier:?} {seed}: first pocket {}", fewer[0]);
                assert_eq!(fewer[..], more[..fewer.len()], "{tier:?} {seed}");
            }
        }
    }

    /// A ladder gun's scope over 4,000 dresses: each fitting scope by its weight, a scope of 4x
    /// or more a third as likely as another (the owner, 2026-12-05: "4x scopes should be 3 times
    /// as rare"), on six guns of the pool that take both; a sniper rifle's own stays.
    #[test]
    #[ignore = "needs SRP_GAME_DATA: the test data has no modules table"]
    fn strong_scopes_are_a_third_as_likely() {
        let _ = super::super::game_data::init();
        use super::super::roulette::tests::near;
        use super::super::scopes;
        let modules = Modules::shared();
        let mut tested = 0;
        for candidate in candidates(Dictionary::shared(), Tier::Full) {
            let gun = candidate.gun.gun;
            let sniper = Dictionary::shared().item(gun).unwrap().category == category::SNIPER_RIFLES;
            let scopes: Vec<u16> = modules.fits(gun).into_iter()
                .filter(|&(module, kind)| kind == Kind::Scope && Dictionary::shared().item(module).is_some())
                .map(|(module, _)| module)
                .collect();
            let weights: Vec<u32> = scopes.iter().map(|&scope| scopes::weight(scope)).collect();
            if sniper {
                assert_eq!(Dress::draw(gun, &mut seeded(1), &mut Rng::new(1)).fitted().scope, None);
                continue;
            }
            if !(weights.contains(&scopes::STRONG_WEIGHT) && weights.contains(&scopes::WEIGHT)) {
                continue;
            }
            // Six guns: each draw checks every fit, slow in a debug build.
            if tested == 6 {
                break;
            }
            tested += 1;
            let mut counts = vec![0u32; scopes.len()];
            for seed in 0..4_000u64 {
                let scope = Dress::draw(gun, &mut seeded(seed), &mut Rng::new(seed)).fitted().scope.unwrap();
                counts[scopes.iter().position(|&s| s == scope).unwrap()] += 1;
            }
            let total: u32 = weights.iter().sum();
            for ((scope, count), weight) in scopes.iter().zip(&counts).zip(&weights) {
                assert!(near(*count, 4_000, f64::from(*weight) / f64::from(total)), "gun {gun}: scope {scope} {count} of 4000");
            }
        }
        assert!(tested > 0, "no gun of the test data takes a 4x scope and another");
    }

    /// The same rolls, the same ladder; others, another.
    #[test]
    fn a_ladder_is_drawn_from_the_rolls_alone() {
        for tier in Tier::ALL {
            assert_eq!(draw(tier, &mut rolls(7)), draw(tier, &mut rolls(7)));
            assert!((0..20).any(|seed| draw(tier, &mut rolls(seed)) != draw(tier, &mut rolls(7))));
        }
    }

    /// The backpack alone goes past the kit's grades: over 2,000 seeds of each tier every backpack
    /// of grades 3 to 5 and of the equipment levels 2 and 3 the room lets in is drawn, no other of
    /// level 1 (grades 0 to 2 and 6); every other slot's pieces are of [`ARMOUR`].
    #[test]
    fn the_backpack_alone_is_of_every_level_the_room_lets_in() {
        use std::collections::BTreeSet;
        let grade = |piece: u16| item_params::item_params(piece).unwrap().match_making_level;
        for (tier, top) in [(Tier::Full, 15), (Tier::Ten, 10), (Tier::Six, 6)] {
            let due: BTreeSet<u16> = Dictionary::shared().items.iter()
                .filter(|item| !item.is_stack && Dictionary::shared().fits(item.dict_id, BACK_SLOT as u8))
                .map(|item| item.dict_id)
                .filter(|&piece| matches!(grade(piece), 3..=5 | 7..) && grade(piece) <= top)
                .collect();
            assert_eq!(due.iter().any(|&piece| grade(piece) >= 7), tier != Tier::Six, "{tier:?}: a backpack over level 1");
            let mut drawn = BTreeSet::new();
            for seed in 0..2_000u64 {
                let armour = Race::draw(tier, &mut seeded(seed)).unwrap().armour();
                for (slot, piece) in armour.into_iter().enumerate().filter_map(|(slot, piece)| Some((slot, piece?))) {
                    if slot == BACK_SLOT {
                        drawn.insert(piece);
                    } else {
                        assert!(ARMOUR.contains(&grade(piece)), "{tier:?} {seed}: slot {slot}, {piece}");
                    }
                }
            }
            assert_eq!(drawn, due, "{tier:?}");
        }
    }

    /// A room's cap picks the tier: any level or 15 the full one, 10 to 14 the level-10 one, 6 to
    /// 9 the level-6 one (all its kit and guns under the cap), under 6 none; each equipment
    /// level's own cap has one, which a level 1 room's holds to level 1's guns.
    #[test]
    fn a_rooms_cap_picks_the_tier() {
        assert_eq!(Tier::of_room(0), Some(Tier::Full));
        assert_eq!(Tier::of_room(15), Some(Tier::Full));
        for (caps, tier) in [(10..=14, Tier::Ten), (6..=9, Tier::Six)] {
            for cap in caps {
                assert_eq!(Tier::of_room(cap), Some(tier), "{cap}");
                assert!(*ARMOUR.end() <= cap && tier.top_gun() <= cap);
                assert!(tier.backpacks().iter().all(|grades| *grades.end() <= cap));
            }
        }
        for cap in 1..=5 {
            assert_eq!(Tier::of_room(cap), None, "{cap}");
        }
        for (level, tier) in EquipmentLevel::ALL.into_iter().zip([Tier::Six, Tier::Ten, Tier::Full]) {
            assert_eq!(Tier::of_room(level.cap()), Some(tier), "{level:?}");
            assert_eq!(tier.top_gun(), level.cap());
        }
    }

    /// Example races of the game data `SRP_GAME_DATA` names (a build's server-game-data.db), one a
    /// tier, as lines of tab-separated fields (`gun`, `armour`, `pockets`), English names:
    /// `SRP_GAME_DATA=... cargo test -p survarium -- --ignored example_races --nocapture`; then the
    /// dress's rules ([`every_ladder_gun_wears_its_dress`]) over 30 of the data's races.
    #[test]
    #[ignore = "needs SRP_GAME_DATA"]
    fn example_races() {
        use super::super::localization::{self, Language};
        use super::super::ui_properties::{Change, UiProperties};
        // Older data may fail a later table's check: the files are set all the same.
        if let Err(why) = super::super::game_data::init() {
            println!("(the data's checks: {why:?})");
        }
        let dictionary = Dictionary::shared();
        non_damaging_pocket_pool();
        let pocket_names: Vec<_> = pocket_items().into_iter()
            .map(|id| dictionary.item(id).unwrap().name.as_str()).collect();
        for name in ["military_medkit", "blackmarket_medkit", "science_medkit"] {
            assert!(pocket_names.contains(&name), "{name} missing from release data pockets: {pocket_names:?}");
        }
        println!("eligible pockets: {}", pocket_names.join(", "));
        let english = |key: &str| localization::text(Language::English, key).unwrap_or(key).trim().to_owned();
        let name = |id: u16| {
            let item = dictionary.item(id).unwrap();
            let shown = item_params::item_params(id).and_then(|params| params.name_key).map_or(item.name.clone(), english);
            format!("{}={shown}", item.name)
        };
        let bonus = |id: u32| {
            let shown = Modifications::shared().modification(id).unwrap().shown;
            let property = UiProperties::shared().get(shown.property).unwrap();
            let number = |v: f32| format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_owned();
            let sign = if shown.value > 0.0 { "+" } else { "" };
            let value = match (property.change, &property.postfix) {
                (Change::Multiplies, _) => format!("{sign}{}%", number(shown.value * 100.0)),
                (_, Some(unit)) => format!("{sign}{} {}", number(shown.value), english(unit)),
                (_, None) => format!("{sign}{}", number(shown.value)),
            };
            format!("{} {value}", english(property.name.as_deref().unwrap_or("?")))
        };
        for (tier, seed) in Tier::ALL.into_iter().zip([20261203, 20261204, 20261226]) {
            for part in tier.parts() {
                let mut guns: Vec<_> = candidates(dictionary, tier).into_iter().filter(|c| part.strengths.contains(&c.strength)).collect();
                guns.sort_by_key(|c| std::cmp::Reverse(c.strength));
                let guns: Vec<String> = guns.iter().map(|c| format!("{} ({})", name(c.gun.gun), c.strength)).collect();
                println!("part\t{tier:?}\t{} of {}\t{}", part.guns, guns.len(), guns.join("; "));
            }
            let race = Race::draw(tier, &mut rolls(seed)).unwrap();
            println!("race\t{tier:?}\t{seed}");
            for (gun, rung) in race.ladder().guns() {
                let dress = race.dress(gun);
                let fitted = dress.fitted();
                let module = |kind: Kind| fitted.of(kind).map_or(String::from("-"), name);
                let side = fitted.second_sight.map_or("", |(_, side)| if side == Side::Left { " (left)" } else { " (right)" });
                println!("gun\t{}\t{}\t{}\t{}\t-\t{}\t{}\t{}\t{}{side}\t{}", gun.get() + 1, name(rung.gun),
                         item_params::item_params(rung.gun).unwrap().match_making_level,
                         dress.bonuses.iter().flatten().map(|&id| bonus(id)).collect::<Vec<_>>().join("; "),
                         module(Kind::Scope), module(Kind::Muzzle), module(Kind::Grip), module(Kind::SecondSight),
                         name(rung.ammo));
            }
            let armour: Vec<String> = race.armour().into_iter().flatten().map(name).collect();
            println!("armour\t{}", armour.join("\t"));
            let mut armed = profile("racer");
            arm(&mut armed, &race);
            let pockets: Vec<String> = super::super::loadouts::POCKET_SLOTS.into_iter()
                .filter_map(|slot| armed.kits[0].slots[usize::from(slot)])
                .map(|(at, units)| format!("{} x{units}", name(armed.items[usize::from(at)].dict_id)))
                .collect();
            println!("pockets\t{}", pockets.join("\t"));
        }
        // And the dress's rules over this data's races.
        dressed(0..30);
    }
}
