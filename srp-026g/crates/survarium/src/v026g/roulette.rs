//! Roulette, a free-for-all's twist (`docs/notes/ffa-roulette.md`; the owner, 2026-11-22: "where
//! everyone gets the same random equipment of the same level (3 kits are different)"): a card draws
//! a level [`Band`] its room allows and one [`Hand`] of three kits from it, and every player of
//! the match plays that hand ([`arm`]), nothing of his own. The match server arms the profiles the
//! static info sends, so every game, a late joiner and a replay play the same kits.

use std::fmt;

use super::dictionary::{Dictionary, Item, PROFILE_SLOTS};
use super::drops::{self, Drops, Rng};
use super::equipment_level::EquipmentLevel;
use super::game_data::{GameData, GameDataError};
use super::item_params::{self, ItemClass, ItemParams};
use super::loadouts::{self, KitLayout, POCKET_SLOTS, category};
use super::match_msgs::static_info::{
    FULL_CONDITION, KIT_NOT_LOADED, KIT_USABLE, MatchItem, MatchKit, MatchProfile, Upgrade,
};
use super::modifications::{MAX_RANK, Modifications};
use super::prices;
use super::skills::MODIFIERS;
use super::twist::STORE_LIVES;
use super::weapon_modules::{self, Fitted, Kind, Modules};

/// The kits of a hand: a profile's three.
pub const KITS: usize = 3;

/// The main guns' classes, by dictionary category: a hand's three kits are of three of them.
const MAIN_CLASSES: [u8; 5] = [
    category::ASSAULT_RIFLES,
    category::MACHINE_GUNS,
    category::SHOTGUNS,
    category::SNIPER_RIFLES,
    category::SMGS,
];

/// The main gun's slot, weapon 1's, and the two ammo slots of its rounds. A kit has no other gun
/// (the owner, 2026-11-22: "it shouldn't try to slot in two weapons or pistols in second slot"):
/// weapon 2's slot stays empty, as Saloon's Colt alone leaves it.
const MAIN: (u8, [u8; 2]) = (7, [8, 9]);

/// The share, in percent, of the hands that are a pistol hand: each kit's one gun a pistol, at
/// random of the band's (the owner, 2026-11-22: "we can have random versions where everyone starts
/// with pistols", "it should still be random one", about 5 %).
pub const PISTOL_HANDS_PERCENT: usize = 5;

/// The armour slots in the order a kit draws them (helmet 0, mask 1, torso 2, back 3, legs 4,
/// gloves 5, boots 6): the torso first, which may cover the legs, the helmet before the mask.
const ARMOUR_ORDER: [u8; 7] = [2, 0, 1, 4, 5, 6, 3];

/// The kinds of pocket item a kit is dealt: a medkit, a grenade, then four others.
pub(super) const POCKET_KINDS: usize = POCKET_SLOTS.len();

/// The times a kit's armour is drawn again while the kit is over a player's carry limit.
const WEIGHT_DRAWS: usize = 16;

/// What a pocket is dealt: more than any pocket holds, so it is full ([`KitLayout::kept`]).
const POCKET_FILL: u32 = 100;

/// Where the item ids of a profile's attachment records start ([`arm`]): over every item id of a
/// profile (its items' are 1 up), as an owned module's is no item of the profile.
pub(super) const RECORD_IDS: u32 = 1_000_000;

/// The three Roulette deals share the room and item grade boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Band {
    Low,
    Mid,
    High,
}

impl Band {
    pub const ALL: [Self; 3] = [Self::Low, Self::Mid, Self::High];

    pub const fn equipment_level(self) -> EquipmentLevel {
        match self {
            Self::Low => EquipmentLevel::One,
            Self::Mid => EquipmentLevel::Two,
            Self::High => EquipmentLevel::Three,
        }
    }

    pub const fn levels(self) -> (u8, u8) {
        self.equipment_level().grades()
    }

    pub const fn top(self) -> u8 {
        self.levels().1
    }

    fn holds(self, level: u8) -> bool {
        let (low, top) = self.levels();
        (low..=top).contains(&level)
    }

    /// The bands a room that lets in equipment up to `max_level` (0: any) allows: each whose top
    /// is at most that (the owner, 2026-11-22: "high lvl rooms can get low lvl bands").
    pub fn allowed(max_level: u8) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |band| max_level == 0 || band.top() <= max_level)
    }

    /// One of the bands `max_level` allows, each as likely; none for a room under the low band's
    /// top.
    pub fn draw(max_level: u8, below: &mut impl FnMut(usize) -> usize) -> Option<Self> {
        let allowed: Vec<Self> = Self::allowed(max_level).collect();
        (!allowed.is_empty()).then(|| allowed[below(allowed.len()) % allowed.len()])
    }
}

/// An ammunition a gun is dealt with, and its clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ammo {
    pub ammo: u16,
    /// A clip's rounds and the ammo bags it takes.
    clip: u32,
    clip_bags: u32,
}

impl Ammo {
    /// Its rounds for `bags` ammo bags: a clip for each clip's bags.
    pub(super) fn rounds(self, bags: u32) -> u32 {
        bags / self.clip_bags * self.clip
    }
}

/// The modifications ("bonuses") an item of a hand comes with, rolled once with the hand
/// ([`Self::roll`]); in the order rolled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Bonuses([Option<u32>; MAX_RANK]);

impl Bonuses {
    /// A new item's of `dict_id`, as a drop's: a rarity of the after-match drop table (the item's
    /// own rarity levels), that many modifications of the types the item takes
    /// (`Modifications::roll_for_rarity`, drops' and upgrades' one pool).
    /// The places `forced` holds ([`relieved`]'s) are kept and count toward the rarity:
    /// the roll fills the places they leave, with other types.
    fn roll(dict_id: u16, forced: Self, rng: &mut Rng) -> Self {
        let Some(params) = item_params::item_params(dict_id) else {
            return forced;
        };
        let rarity = Drops::shared().generic.gear_rarity(params, rng);
        let mut held: Vec<u32> = forced.ids().collect();
        while held.len() < usize::from(rarity).min(MAX_RANK) {
            match Modifications::shared().roll(dict_id, &held, rng) {
                Some(id) => held.push(id),
                None => break,
            }
        }
        Self(std::array::from_fn(|at| held.get(at).copied()))
    }

    fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.iter().flatten().copied()
    }

    /// With `id` in its first free place, when it has one and `dict_id` takes `id` beside the
    /// ones it holds ([`Modifications::fits`]); else `None`.
    pub(super) fn with(self, dict_id: u16, id: u32) -> Option<Self> {
        let held: Vec<u32> = self.ids().collect();
        let free = self.0.iter().position(Option::is_none)?;
        Modifications::shared().fits(dict_id, &held, id).then(|| {
            let mut places = self.0;
            places[free] = Some(id);
            Self(places)
        })
    }

    /// As an item's own modifications, `(id, defect)`.
    pub fn modifications(&self) -> Vec<(u32, bool)> {
        self.ids().map(|id| (id, false)).collect()
    }
}

/// A gun of a hand, its bonuses and the ammunition it is dealt with: one, the highest it fires (the
/// owner, 2026-11-22: "the ammo type should be highest available"); a shotgun's of each kind, its
/// buckshot and its slugs ("for shotguns it should be a mix").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Gun {
    pub gun: u16,
    pub bonuses: Bonuses,
    pub attachments: Attachments,
    pub ammo: Ammo,
    pub second: Option<Ammo>,
}

impl Gun {
    fn ammo(&self) -> impl Iterator<Item = Ammo> {
        std::iter::once(self.ammo).chain(self.second)
    }
}

/// The kinds a roulette hand is fitted with, in this order: not the second sight (its side would
/// be one more draw; roulette hands had none before second sights were made).
const ROLLED: [Kind; 3] = [Kind::Scope, Kind::Muzzle, Kind::Grip];

/// The modules fitted to a gun of a hand, by kind in [`ROLLED`]'s order (the scope, the muzzle
/// device, the grip): the owner, 2026-11-22: "there should be random applicable attachments on
/// weapons" ([`Self::roll`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Attachments([Option<u16>; ROLLED.len()]);

impl Attachments {
    /// What `gun` is fitted with: for each kind it takes ([`Modules::fits`]), none half the time,
    /// else one of the modules of that kind that fit beside those drawn before it
    /// ([`Modules::check`]), by [`module_weight`] (a scope of 4x or more a third as likely as
    /// another). A sniper rifle takes no scope: its own stays (the one its config names).
    fn roll(gun: u16, gear: &[u16], below: &mut impl FnMut(usize) -> usize) -> Self {
        let sniper = Dictionary::shared()
            .item(gun)
            .is_some_and(|item| item.category == category::SNIPER_RIFLES);
        Self::fit(gun, |module| gear.contains(&module), |kind, weights| {
            if (sniper && kind == Kind::Scope) || pick(2, below) == 0 {
                None
            } else {
                Some(pick_weighted(weights, below))
            }
        })
    }

    /// Faction Wars fills each available place and retains an optic built into the weapon.
    pub(super) fn issued(gun: u16, rng: &mut Rng) -> Self {
        let stock_scope = super::weapons::weapon(gun)
            .is_some_and(|weapon| matches!(weapon.optic, super::weapons::Optic::Scope { .. }));
        Self::fit(gun, |module| Dictionary::shared().item(module).is_some(), |kind, weights| {
            if stock_scope && kind == Kind::Scope { None } else { rng.pick(weights) }
        })
    }

    /// Choose from modules compatible with the complete set already fitted to this weapon.
    fn fit(
        gun: u16,
        offered: impl Fn(u16) -> bool,
        mut choose: impl FnMut(Kind, &[u32]) -> Option<usize>,
    ) -> Self {
        let modules = Modules::shared();
        let fits = modules.fits(gun);
        let mut fitted = Fitted::default();
        let mut attachments = [None; ROLLED.len()];
        for (at, kind) in ROLLED.into_iter().enumerate() {
            let candidates: Vec<u16> = fits
                .iter()
                .filter(|&&(module, of)| of == kind && offered(module))
                .map(|&(module, _)| module)
                .filter(|&module| modules.check(gun, fitted.with(kind, Some(module))).is_ok())
                .collect();
            if candidates.is_empty() {
                continue;
            }
            let weights: Vec<u32> = candidates.iter().map(|&module| module_weight(kind, module)).collect();
            if let Some(index) = choose(kind, &weights) {
                let module = candidates[index];
                fitted = fitted.with(kind, Some(module));
                attachments[at] = Some(module);
            }
        }
        Self(attachments)
    }

    /// The gun's records of them, as an owned module's reach a match (`weapon_kit::pack`, as
    /// Racket's sight): each its module's dict id in its kind's slot, the record's item id from
    /// `ids` (no item of the profile: an owned module is in no kit either).
    fn records(&self, ids: &mut impl FnMut() -> u32) -> Vec<Upgrade> {
        let held: Vec<super::lobby::Upgrade> = ROLLED
            .into_iter()
            .zip(self.0)
            .filter_map(|(kind, module)| {
                Some(super::lobby::Upgrade {
                    id: ids(),
                    a: u32::from(module?),
                    value: 0,
                    param: weapon_modules::slot_of(kind),
                })
            })
            .collect();
        super::weapon_kit::pack(&held)
            .into_iter()
            .map(|record| Upgrade {
                id: record.id,
                unknown_4: record.a,
                unknown_8: record.value,
                param: record.param,
            })
            .collect()
    }
}

/// An armour piece of a hand and its bonuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Piece {
    pub piece: u16,
    pub bonuses: Bonuses,
}

/// One kit of a hand: what every player's kit of its place holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Dealt {
    /// Its one gun, in weapon 1's slot.
    pub main: Gun,
    /// Armour slots 0 to 6; a slot another piece covers is empty.
    pub armour: [Option<Piece>; 7],
    /// The pocket items in the order the pockets take them, each a type of its own.
    pub pockets: [Option<u16>; POCKET_KINDS],
}

impl Dealt {
    /// The attachments of the gun in `slot` (none for any other slot).
    fn attachments_at(&self, slot: usize) -> Attachments {
        match slot == usize::from(MAIN.0) {
            true => self.main.attachments,
            false => Attachments::default(),
        }
    }

    /// The bonuses of what the kit wears in `slot`.
    pub(super) fn bonuses_at(&self, slot: usize) -> Bonuses {
        match slot {
            slot if slot == usize::from(MAIN.0) => self.main.bonuses,
            _ => self
                .armour
                .get(slot)
                .copied()
                .flatten()
                .map_or_else(Bonuses::default, |piece| piece.bonuses),
        }
    }

    /// Its slots for a player whose kit has the skills' `skills` (no set's bonus: the layout adds
    /// that of the set it deals whole), as `(dict id, units)`: the armour, the main gun in weapon
    /// 1's slot (weapon 2's empty, whatever the kit's carry rule: one weapon every rule allows), a
    /// clip of its ammo for every ammo bag of the kit (a shotgun's buckshot the first and every
    /// other one, its slugs the rest), the pocket items as many as the kit's pockets open, each
    /// pocket full.
    pub(super) fn slots(&self, skills: &[f32; MODIFIERS]) -> [Option<(u16, u32)>; PROFILE_SLOTS] {
        let mut slots = [None; PROFILE_SLOTS];
        for (slot, piece) in self.armour.iter().enumerate() {
            slots[slot] = piece.map(|piece| (piece.piece, 1));
        }
        let (gun_slot, ammo_slots) = MAIN;
        slots[usize::from(gun_slot)] = Some((self.main.gun, 1));
        let worn = slots
            .iter()
            .enumerate()
            .filter_map(|(slot, held)| Some((slot, (*held)?.0)))
            .map(|(slot, dict_id)| (dict_id, self.bonuses_at(slot).modifications()));
        let layout = KitLayout::of_kit(worn, skills);
        let bags = layout.ammo_bags();
        let ammo: Vec<Ammo> = self.main.ammo().collect();
        let shares = match ammo.len() {
            1 => vec![bags],
            _ => vec![bags.div_ceil(2), bags / 2],
        };
        for ((slot, ammo), bags) in ammo_slots.into_iter().zip(ammo).zip(shares) {
            let rounds = ammo.rounds(bags);
            if rounds > 0 {
                slots[usize::from(slot)] = Some((ammo.ammo, rounds));
            }
        }
        for (pocket, kind) in POCKET_SLOTS.into_iter().zip(self.pockets) {
            slots[usize::from(pocket)] = kind.map(|kind| (kind, POCKET_FILL));
        }
        layout.kept(&slots)
    }

    /// Whether a player of no skills carries it without being overloaded: what its slots weigh,
    /// their weight modifications counted, against `max_carried_weight` (30 kg) and what its
    /// set and its pieces add to it (including rolled carry bonuses). The
    /// players' own carry skills are not counted: the kit is everyone's.
    pub(super) fn fits(&self) -> bool {
        let slots = self.slots(&[0.0; MODIFIERS]);
        let held = || slots.iter().enumerate().filter_map(|(slot, held)| Some((slot, (*held)?)));
        let weight: f32 = held()
            .map(|(slot, (dict_id, units))| {
                super::bot_skills::item_weight(dict_id, units, &self.bonuses_at(slot).modifications())
            })
            .sum();
        // Worn items alone: a booster in a pocket adds nothing until it is used.
        let added: f32 = held()
            .filter(|&(slot, _)| slot <= usize::from(MAIN.0))
            .map(|(slot, (dict_id, _))| {
                super::bot_skills::item_added(dict_id, &self.bonuses_at(slot).modifications(), "max_carried_weight_modifier")
            })
            .sum();
        let block = loadouts::kit_block(&[0.0; MODIFIERS], self.armour.iter().flatten().map(|p| p.piece));
        let capacity = item_params::player().max_carried_weight + block[super::bot_skills::MAX_CARRIED_WEIGHT] + added;
        weight <= capacity
    }
}

/// A Roulette match's equipment: three kits of one band, every player's.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hand {
    band: Band,
    kits: [Dealt; KITS],
}

impl Hand {
    /// A hand of `band`, each choice one of `below`'s rolls (`below(n)` is under `n`):
    ///
    /// - a pistol hand [`PISTOL_HANDS_PERCENT`] times in 100 (a band with pistols): each kit a pistol
    ///   of the band's, three different ones while it has them; else three main-gun classes of
    ///   those the band has, each as likely, and a gun of each, each as likely: one a kit;
    /// - each kit its armour slot by slot (a piece is drawn only if no slot it covers is
    ///   filled), a medkit, a grenade and four other pocket items in a drawn order; a kit over a
    ///   player's carry limit draws its armour again, [`WEIGHT_DRAWS`] times at most, then leaves
    ///   its heaviest pieces out until it fits;
    /// - every gun its attachments ([`Attachments::roll`]);
    /// - every gun and armour piece its bonuses ([`Bonuses::roll`]; the owner, 2026-11-22:
    ///   "roulette should also give random bonuses on equipment/weapons"), from a generator
    ///   seeded by a roll.
    pub fn deal(band: Band, below: &mut impl FnMut(usize) -> usize) -> Self {
        let pool = Pool::shared().band(band);
        let pistols = !pool.pistols.is_empty() && pick(100, below) < PISTOL_HANDS_PERCENT;
        let mut classes: Vec<&Vec<Gun>> = pool.classes.iter().collect();
        let mut pistol = pool.pistol_draw();
        let mut kits = std::array::from_fn(|_| {
            let main = if pistols {
                pistol.next(below)
            } else {
                let class = classes.remove(pick(classes.len(), below));
                class[pick(class.len(), below)]
            };
            pool.kit(main, below)
        });
        pool.dress(&mut kits, below);
        Self { band, kits }
    }

    pub const fn band(&self) -> Band {
        self.band
    }

    pub fn kits(&self) -> &[Dealt; KITS] {
        &self.kits
    }
}

/// Its band and its main guns, by name: what a log line says of it.
impl fmt::Debug for Hand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (low, top) = self.band.levels();
        write!(f, "Roulette {low}-{top}:")?;
        let dictionary = Dictionary::shared();
        for kit in &self.kits {
            match dictionary.item(kit.main.gun) {
                Some(item) => write!(f, " {}", item.name)?,
                None => write!(f, " {}", kit.main.gun)?,
            }
        }
        Ok(())
    }
}

/// A roll under `n` (`n` > 0).
pub(super) fn pick(n: usize, below: &mut impl FnMut(usize) -> usize) -> usize {
    below(n) % n
}

/// One of `weights`' indices, each as likely as its weight (`weights` not all 0).
pub(super) fn pick_weighted(weights: &[u32], below: &mut impl FnMut(usize) -> usize) -> usize {
    let total: u32 = weights.iter().sum();
    let mut roll = pick(total as usize, below) as u32;
    for (at, &weight) in weights.iter().enumerate() {
        if roll < weight {
            return at;
        }
        roll -= weight;
    }
    unreachable!("a roll under the weights' sum falls on one")
}

/// How often a draw of a gun's module of `kind` deals `module` against the others that fit:
/// a scope by its magnification ([`super::scopes::weight`]), any other module alike.
pub(super) fn module_weight(kind: Kind, module: u16) -> u32 {
    match kind {
        Kind::Scope => super::scopes::weight(module),
        _ => 1,
    }
}

/// An item's `match_making_level`.
fn level(dict_id: u16) -> Option<u8> {
    item_params::item_params(dict_id).map(|params| params.match_making_level)
}

/// Whether a gun is held in one hand (no `double_handed`).
fn one_handed(dict_id: u16) -> bool {
    item_params::item_params(dict_id).is_some_and(|params| !params.double_handed)
}

/// What the game makes of an item in a kit.
fn class(dict_id: u16) -> Option<ItemClass> {
    item_params::item_params(dict_id).map(|params| params.class)
}

/// What a band deals from, read from the game data ([`Pool::of`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BandPool {
    /// Each main-gun class the band has, its guns (no bonuses yet).
    classes: Vec<Vec<Gun>>,
    /// The band's pistols, or the closest lower pool for a legacy archive
    /// with none in this band. A pistol is in category 17 and
    /// held in one hand (not
    /// `double_handed`): the AEK-919K "Kashtan", whose config's `type` is a pistol's (`wpn_pstl`),
    /// is a submachine gun of both (category 15, two hands), and no pistol (the owner,
    /// 2026-11-27: "kashtan is not a pistol").
    pistols: Vec<Gun>,
    /// By armour slot.
    armour: [Vec<u16>; 7],
    medkits: Vec<u16>,
    grenades: Vec<u16>,
    /// The other pocket items.
    others: Vec<u16>,
    /// The modules a gun may be fitted with (they have no levels: every band's the same).
    modules: Vec<u16>,
}

impl BandPool {
    /// Every gun it deals, the main classes' and the pistols, as dealt (bare, their ammunition the
    /// highest they fire): Arms Race's ladder draws from every band's (`super::arms_race`).
    pub(super) fn guns(&self) -> impl Iterator<Item = &Gun> + '_ {
        self.classes.iter().flatten().chain(&self.pistols)
    }

    /// The band's pistols ([`Self::pistols`]), by dict id.
    pub(super) fn pistols(&self) -> impl Iterator<Item = u16> + '_ {
        self.pistols.iter().map(|gun| gun.gun)
    }

    /// Draws of the band's pistols, each a different one while it has them, then again from all.
    pub(super) fn pistol_draw(&self) -> PistolDraw<'_> {
        PistolDraw {
            pool: &self.pistols,
            left: Vec::new(),
        }
    }

    /// `kits`' finish, once their guns and armour are drawn: every gun its attachments
    /// ([`Attachments::roll`]), then every gun and armour piece its bonuses ([`Bonuses::roll`])
    /// from a generator seeded by two rolls.
    pub(super) fn dress(&self, kits: &mut [Dealt], below: &mut impl FnMut(usize) -> usize) {
        for kit in kits.iter_mut() {
            kit.main.attachments = Attachments::roll(kit.main.gun, &self.modules, below);
        }
        let seed = (pick(1 << 31, below) as u64) << 32 | pick(1 << 31, below) as u64;
        let mut rng = Rng::new(seed);
        for kit in kits.iter_mut() {
            kit.main.bonuses = Bonuses::roll(kit.main.gun, kit.main.bonuses, &mut rng);
            for piece in kit.armour.iter_mut().flatten() {
                piece.bonuses = Bonuses::roll(piece.piece, piece.bonuses, &mut rng);
            }
        }
    }

    /// A kit of `main` (its bonuses are the hand's to roll).
    pub(super) fn kit(&self, main: Gun, below: &mut impl FnMut(usize) -> usize) -> Dealt {
        let mut pockets = [None; POCKET_KINDS];
        let mut others = self.others.clone();
        let medkit = self.medkits[pick(self.medkits.len(), below)];
        let grenade = self.grenades[pick(self.grenades.len(), below)];
        others.retain(|&kind| kind != medkit && kind != grenade);
        pockets[0] = Some(medkit);
        pockets[1] = Some(grenade);
        for pocket in pockets.iter_mut().skip(2) {
            if others.is_empty() {
                break;
            }
            *pocket = Some(others.remove(pick(others.len(), below)));
        }
        self.dressed(main, pockets, below)
    }

    /// A kit of `main` and `pockets` with the band's armour drawn for it, every slot that has a
    /// piece filled: drawn again while a player could not carry it, [`WEIGHT_DRAWS`] times at
    /// most, as ever; then, where the pieces were left out until it fit (the torso first, the
    /// heaviest, and the player wore his bare sweater), relieved instead ([`relieved`]), and
    /// drawn again relieved while even that does not fit. Its other bonuses are a hand's to roll
    /// ([`Self::dress`]).
    pub(super) fn dressed(&self, main: Gun, pockets: [Option<u16>; POCKET_KINDS],
                          below: &mut impl FnMut(usize) -> usize) -> Dealt {
        let mut kit = Dealt {
            main,
            armour: [None; 7],
            pockets,
        };
        for _ in 0..WEIGHT_DRAWS {
            kit.armour = self.armour(below);
            if kit.fits() {
                return kit;
            }
        }
        for again in 0..WEIGHT_DRAWS {
            if again > 0 {
                kit.armour = self.armour(below);
            }
            kit = relieved(kit);
            if kit.fits() {
                break;
            }
        }
        kit
    }

    /// A kit's armour, slot by slot in [`ARMOUR_ORDER`].
    fn armour(&self, below: &mut impl FnMut(usize) -> usize) -> [Option<Piece>; 7] {
        let mut armour: [Option<Piece>; 7] = [None; 7];
        let mut covered = [false; 7];
        for slot in ARMOUR_ORDER.map(usize::from) {
            if covered[slot] {
                continue;
            }
            let fits = |piece: &&u16| {
                item_params::covered_slots(**piece)
                    .iter()
                    .all(|&other| armour.get(usize::from(other)).is_none_or(Option::is_none))
            };
            let candidates: Vec<u16> = self.armour[slot].iter().filter(fits).copied().collect();
            if candidates.is_empty() {
                continue;
            }
            let piece = candidates[pick(candidates.len(), below)];
            armour[slot] = Some(Piece {
                piece,
                bonuses: Bonuses::default(),
            });
            for &other in item_params::covered_slots(piece) {
                if let Some(flag) = covered.get_mut(usize::from(other)) {
                    *flag = true;
                }
            }
        }
        armour
    }
}

/// Draws of a band's pistols ([`BandPool::pistol_draw`]).
pub(super) struct PistolDraw<'a> {
    pool: &'a [Gun],
    /// Those not drawn yet since the pool was last full.
    left: Vec<Gun>,
}

impl PistolDraw<'_> {
    /// A pistol not drawn before while any is left, then again from all. The pool has one
    /// ([`check`], [`super::pistols::check`]).
    pub(super) fn next(&mut self, below: &mut impl FnMut(usize) -> usize) -> Gun {
        if self.left.is_empty() {
            self.left = self.pool.to_vec();
        }
        self.left.remove(pick(self.left.len(), below))
    }
}

/// What an overloaded kit's pieces are given until it fits (the owner, 2026-12-05: "if this
/// happens instead of dropping items, we can set -15% weight on all items and +3 weight on what
/// supports them, until we fit, everything else is filled as always by random"): the
/// modification that changes `parameters/weight` by this share, and the one that adds this many
/// kilograms to `parameters/max_carried_weight_modifier` (1064 and 1124 in today's data).
const RELIEF_WEIGHT: f32 = -0.15;
const RELIEF_CARRY: f32 = 3.0;

/// The game data's modification that changes `path` by `value` and nothing else, the lowest id
/// of such ([`check`] refuses data without the two of [`relieved`]).
pub(super) fn modification_of(path: &str, value: f32) -> Option<u32> {
    let table = Modifications::shared();
    (0..=u32::from(u16::MAX))
        .filter_map(|id| table.modification(id))
        .find(|row| matches!(&row.modifiers[..], [one] if one.path == path && (one.value - value).abs() < 1e-4))
        .map(|row| row.id)
}

/// The relief modifications: `(weight, carry)`. The shooting range relieves an overloaded kit's armour with them
/// too (`lobby_server::v026g::range`), never its tested gun.
pub fn reliefs() -> Option<(u32, u32)> {
    static SHARED: std::sync::OnceLock<Option<(u32, u32)>> = std::sync::OnceLock::new();
    *SHARED.get_or_init(|| {
        Some((modification_of("parameters/weight", RELIEF_WEIGHT)?,
              modification_of("parameters/max_carried_weight_modifier", RELIEF_CARRY)?))
    })
}

/// `kit` as it is when a player carries it ([`Dealt::fits`]); else its pieces, the heaviest
/// first, each given [`RELIEF_WEIGHT`] where its type takes it, then each [`RELIEF_CARRY`] in the
/// same order, one piece at a time until it fits: as few as it needs, in the places they take of
/// the piece's three (its other places rolled as ever: [`Bonuses::roll`]). The gun takes neither
/// in today's data; it is not given them (Arms Race's changes every two kills).
pub(super) fn relieved(mut kit: Dealt) -> Dealt {
    let Some((weight, carry)) = reliefs() else { return kit };
    let mut order: Vec<usize> = (0..kit.armour.len()).filter(|&slot| kit.armour[slot].is_some()).collect();
    let heft = |slot: usize, kit: &Dealt| kit.armour[slot].map_or(0.0, |piece| item_params::carried_weight(piece.piece, 1));
    order.sort_by(|&a, &b| heft(b, &kit).total_cmp(&heft(a, &kit)));
    for (slot, relief) in order.iter().map(|&slot| (slot, weight)).chain(order.iter().map(|&slot| (slot, carry))) {
        if kit.fits() {
            break;
        }
        if let Some(piece) = kit.armour[slot].as_mut()
            && let Some(bonuses) = piece.bonuses.with(piece.piece, relief)
        {
            piece.bonuses = bonuses;
        }
    }
    kit
}

/// Whether `item` is a medkit (the medical class, named one): what a kit's first pocket holds.
pub(super) fn is_medkit(item: &Item) -> bool {
    matches!(class(item.dict_id), Some(ItemClass::Medkit { .. })) && item.name.ends_with("medkit")
}

/// Whether the shop offers `item`: sold, or a premium item, sold for silver as any.
fn offered(item: &Item) -> bool {
    item.is_premium || prices::price(item.dict_id).is_some()
}

/// Whether players can come by the gun `item`, whose config is `params`: the shop offers it, or a
/// match drops it (as the SOCOM 16, which no shop sells). A gun that neither does is kept from
/// them on purpose, because it is not finished: a kit must not hand it out, nor the site show it.
pub fn obtainable(item: &Item, params: &ItemParams) -> bool {
    offered(item) || drops::can_drop(params)
}

/// The rounds ([`super::rounds::is_round`]) that `gun` fires and its ammo `slot` takes, with
/// their levels, pellets and clips.
fn offered_ammo(dictionary: &Dictionary, gun: u16, slot: u8) -> Vec<(u8, u32, Ammo)> {
    dictionary
        .items
        .iter()
        .filter(|ammo| {
            super::rounds::is_round(ammo)
                && class(ammo.dict_id) == Some(ItemClass::Ammunition)
                && dictionary.compatible(gun, ammo.dict_id)
                && dictionary.fits(ammo.dict_id, slot)
        })
        .filter_map(|ammo| {
            let params = item_params::item_params(ammo.dict_id)?;
            (params.clip_size > 0 && params.required_bags > 0).then_some((
                params.match_making_level,
                params.pellets,
                Ammo {
                    ammo: ammo.dict_id,
                    clip: params.clip_size,
                    clip_bags: params.required_bags,
                },
            ))
        })
        .collect()
}

/// Every round for `gun` in weapon 1's ammo slot, in dict id order: Arms Race draws one of them
/// for each ladder gun.
pub(super) fn sold_ammo(gun: u16) -> Vec<Ammo> {
    offered_ammo(Dictionary::shared(), gun, MAIN.1[0]).into_iter().map(|(_, _, ammo)| ammo).collect()
}

/// Every band's [`BandPool`].
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pool {
    bands: [BandPool; 3],
}

impl Pool {
    /// The pools of `dictionary`'s items that are dealt, or what a band lacks for a hand: three
    /// main-gun classes, a medkit, a grenade. The guns are every one players can come by
    /// ([`obtainable`], by its config, `gun_params`; the owner, 2026-11-22: the guns no shop sells
    /// too, the VSS, the SR-3M, the SOCOM 16); the armour and the modules every such item of the
    /// dictionary; the ammunition the rounds; the pocket items those the shop [`offered`].
    fn of<'a>(dictionary: &Dictionary, gun_params: impl Fn(u16) -> Option<&'a ItemParams>) -> Result<Self, String> {
        let gear: Vec<&Item> = dictionary.items.iter().collect();
        let modules: Vec<u16> = gear
            .iter()
            .filter(|item| Modules::shared().is_module(item.dict_id))
            .map(|item| item.dict_id)
            .collect();
        let ammo_of = |gun: u16, slot: u8| offered_ammo(dictionary, gun, slot);
        // The highest of `ammo` that `keep` keeps by its pellets (the lower dict id of two alike).
        let highest = |ammo: &[(u8, u32, Ammo)], keep: &dyn Fn(u32) -> bool| {
            ammo.iter()
                .filter(|&&(_, pellets, _)| keep(pellets))
                .max_by_key(|&&(level, _, ammo)| (level, std::cmp::Reverse(ammo.ammo)))
                .map(|&(_, _, ammo)| ammo)
        };
        // The guns of `category` fitting `slots` in `band`'s levels, each with its ammunition; a gun's
        // other form (the RPD with its bipod) is that gun.
        let guns = |category: u8, (gun_slot, ammo_slots): (u8, [u8; 2]), levels: Band| {
            gear
                .iter()
                .filter(|item| {
                    !item.is_stack
                        && item.form_of.is_none()
                        && item.category == category
                        && dictionary.fits(item.dict_id, gun_slot)
                        && gun_params(item.dict_id).is_some_and(|params| {
                            params.gun.is_some() && levels.holds(params.match_making_level) && obtainable(item, params)
                        })
                })
                .filter_map(|item| {
                    let mut ammo = ammo_of(item.dict_id, ammo_slots[0]);
                    ammo.retain(|(grade, _, _)| *grade <= levels.top());
                    // A shotgun its highest buckshot and its highest slug, any other gun its
                    // highest round.
                    let (first, second) = if category == category::SHOTGUNS {
                        let buckshot = highest(&ammo, &|pellets| pellets > 1);
                        match (buckshot, highest(&ammo, &|pellets| pellets <= 1)) {
                            (Some(buckshot), slug) => (buckshot, slug),
                            (None, slug) => (slug?, None),
                        }
                    } else {
                        (highest(&ammo, &|_| true)?, None)
                    };
                    Some(Gun {
                        gun: item.dict_id,
                        bonuses: Bonuses::default(),
                        attachments: Attachments::default(),
                        ammo: first,
                        second,
                    })
                })
                .collect::<Vec<Gun>>()
        };
        let pocket = POCKET_SLOTS[0];
        let band = |band: Band| -> Result<BandPool, String> {
            let top = band.top();
            let (low, _) = band.levels();
            let pistols = Band::ALL
                .into_iter()
                .rev()
                .filter(|lower| lower.top() <= top)
                .map(|lower| {
                    let mut pistols = guns(category::PISTOLS, MAIN, lower);
                    pistols.retain(|gun| one_handed(gun.gun));
                    pistols
                })
                .find(|pistols| !pistols.is_empty())
                .unwrap_or_default();
            let classes: Vec<Vec<Gun>> = MAIN_CLASSES
                .into_iter()
                .map(|category| guns(category, MAIN, band))
                .filter(|guns| !guns.is_empty())
                .collect();
            let armour = std::array::from_fn(|slot| {
                gear
                    .iter()
                    .filter(|item| {
                        !item.is_stack
                            && dictionary.fits(item.dict_id, slot as u8)
                            && level(item.dict_id).is_some_and(|level| band.holds(level))
                    })
                    .map(|item| item.dict_id)
                    .collect()
            });
            let pockets: Vec<&Item> = gear
                .iter()
                .copied()
                .filter(|item| {
                    offered(item)
                        && item.is_stack
                        && dictionary.fits(item.dict_id, pocket)
                        && level(item.dict_id).is_some_and(|level| level <= top)
                })
                .collect();
            let medkit = is_medkit;
            let grenade = |item: &Item| class(item.dict_id) == Some(ItemClass::GrenadeSet);
            let ids = |keep: &dyn Fn(&Item) -> bool| -> Vec<u16> {
                pockets
                    .iter()
                    .filter(|&&item| keep(item))
                    .map(|item| item.dict_id)
                    .collect()
            };
            let pool = BandPool {
                classes,
                pistols,
                armour,
                medkits: ids(&medkit),
                grenades: ids(&grenade),
                others: ids(&|item: &Item| !medkit(item) && !grenade(item)),
                modules: modules.clone(),
            };
            let lacks = [
                (pool.classes.len() < KITS, "three main-gun classes"),
                (pool.medkits.is_empty(), "a medkit"),
                (pool.grenades.is_empty(), "a grenade"),
            ];
            match lacks.into_iter().find(|&(lacks, _)| lacks) {
                Some((_, what)) => Err(format!("levels {low}-{top} have no {what} to deal")),
                None => Ok(pool),
            }
        };
        Ok(Self {
            bands: [band(Band::Low)?, band(Band::Mid)?, band(Band::High)?],
        })
    }

    /// `band`'s pool.
    pub(super) fn band(&self, band: Band) -> &BandPool {
        &self.bands[band as usize]
    }

    /// `band`'s pool with every band's armour of `levels` in its place (Pistols' pair,
    /// `pistols::ARMOUR`, across the bands' bounds).
    pub(super) fn with_armour(&self, band: Band, levels: std::ops::RangeInclusive<u8>) -> BandPool {
        self.with_armour_where(band, |_, level| levels.contains(&level))
    }

    /// `band`'s pool with every band's armour that `takes` takes in its place, by its slot and its
    /// level (Arms Race's kit, `arms_race::Tier::wears`: its backpack has levels of its own).
    pub(super) fn with_armour_where(&self, band: Band, takes: impl Fn(usize, u8) -> bool) -> BandPool {
        let mut pool = self.band(band).clone();
        pool.armour = std::array::from_fn(|slot| {
            self.bands.iter()
                .flat_map(|band| band.armour[slot].iter().copied())
                .filter(|&piece| level(piece).is_some_and(|level| takes(slot, level)))
                .collect()
        });
        pool
    }

    /// The pools of the server's game data ([`check`] refused data without them at start).
    pub(super) fn shared() -> &'static Self {
        static SHARED: std::sync::OnceLock<Pool> = std::sync::OnceLock::new();
        SHARED.get_or_init(|| {
            Pool::of(Dictionary::shared(), item_params::item_params).expect("every band has a hand to deal (roulette::check)")
        })
    }
}

/// Every band of the game data has a hand to deal ([`Pool::of`]); srp refuses to start otherwise.
pub fn check(data: &GameData) -> Result<(), GameDataError> {
    Pool::of(Dictionary::shared(), item_params::item_params)
        .map(drop)
        .map_err(|why| GameDataError(format!("{}: Roulette: {why}", data.origin)))?;
    reliefs().map(drop).ok_or_else(|| GameDataError(format!(
        "{}: Roulette: no modification of {RELIEF_WEIGHT} weight or of {RELIEF_CARRY} kg carried for an overloaded kit",
        data.origin
    )))
}

/// `profile` with `hand`'s kits as its own: kit `n` the hand's `n`-th, held to the layout its skills
/// give ([`Dealt::slots`]), loaded, its id, name and skills kept, its pockets packed. The profile's
/// items are the hand's alone: each once (an item, its bonuses and its attachments), held by every
/// kit that has it, whole, its bonuses its own modifications, a gun's attachments its records
/// ([`Attachments::records`], their ids from [`RECORD_IDS`]), ids from 1; a stack's store the
/// largest kit's units of it [`STORE_LIVES`] times.
pub fn arm(profile: &mut MatchProfile, hand: &Hand) {
    arm_kits(profile, |n| Some(&hand.kits[n % KITS]));
}

/// `profile` with the kits `dealt` gives as its own ([`arm`]): kit `n` `dealt(n)`'s, or, where it
/// gives none, not loaded and empty (`KIT_NOT_LOADED`: no player object, a pick of it changes
/// nothing; `match.md` §23), its id, name and skills kept: its block is its skills' and the bonus
/// of the set it is dealt whole ([`loadouts::kit_block`]), never that of the set the lobby's kit
/// wore ([`loadouts::match_kit_skills`]).
pub(super) fn arm_kits<'a>(profile: &mut MatchProfile, dealt: impl Fn(usize) -> Option<&'a Dealt>) {
    let mut items: Vec<(MatchItem, Attachments)> = Vec::new();
    let mut next_record = RECORD_IDS;
    let mut record_id = || {
        next_record += 1;
        next_record
    };
    let dictionary = Dictionary::shared();
    for (n, kit) in profile.kits.iter_mut().enumerate() {
        let name = std::mem::take(&mut kit.name);
        let skills = loadouts::match_kit_skills(kit, &profile.items);
        let Some(dealt) = dealt(n) else {
            *kit = MatchKit::new(KIT_NOT_LOADED, kit.id, name, [None; PROFILE_SLOTS], skills);
            continue;
        };
        let held = dealt.slots(&skills);
        let block = loadouts::kit_block(&skills, held.iter().flatten().map(|&(dict_id, _)| dict_id));
        let mut slots = [None; PROFILE_SLOTS];
        for (slot, held) in held.into_iter().enumerate() {
            let Some((dict_id, units)) = held else {
                continue;
            };
            let units = u16::try_from(units).unwrap_or(u16::MAX);
            let modifications = dealt.bonuses_at(slot).modifications();
            let attachments = dealt.attachments_at(slot);
            let same = |(item, fitted): &(MatchItem, Attachments)| {
                (item.dict_id, &item.modifications, *fitted) == (dict_id, &modifications, attachments)
            };
            let at = match items.iter().position(same) {
                Some(at) => at,
                None => {
                    let stack = dictionary.is_stack(dict_id);
                    let item = MatchItem {
                        instance_id: items.len() as u32 + 1,
                        dict_id,
                        condition_or_stack: if stack { 0 } else { FULL_CONDITION },
                        modifications,
                        upgrades: attachments.records(&mut record_id),
                        ..MatchItem::default()
                    };
                    items.push((item, attachments));
                    items.len() - 1
                }
            };
            if dictionary.is_stack(dict_id) {
                let store = &mut items[at].0.condition_or_stack;
                *store = (*store).max(u32::from(units).saturating_mul(STORE_LIVES));
            }
            slots[slot] = Some((at as u16, units));
        }
        *kit = MatchKit::new(KIT_USABLE, kit.id, name, slots, block);
    }
    profile.items = items.into_iter().map(|(item, _)| item).collect();
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeSet;

    use super::super::match_msgs::static_info;
    use super::*;

    /// Rolls from a seed: the same seed, the same rolls.
    fn rolls(seed: u64) -> impl FnMut(usize) -> usize {
        let mut state = seed;
        move |n| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as usize) % n.max(1)
        }
    }

    #[test]
    fn a_room_allows_the_bands_under_its_max_level() {
        let allowed = |max| Band::allowed(max).collect::<Vec<_>>();
        assert_eq!(allowed(15), Band::ALL);
        assert_eq!(allowed(0), Band::ALL);
        assert_eq!(allowed(10), [Band::Low, Band::Mid]);
        assert_eq!(allowed(6), [Band::Low]);
        assert!(!Band::Mid.holds(6) && Band::Low.holds(6));
        assert!(allowed(4).is_empty());
        assert_eq!(Band::draw(4, &mut rolls(1)), None);
    }

    /// Every band of the test data deals: the same rolls the same hand, three main-gun classes,
    /// every gun and armour piece in the band, a profile a match is sent.
    #[test]
    fn every_band_deals_a_hand_of_three_classes_in_its_levels() {
        check(super::super::game_data::shared()).unwrap();
        let dictionary = Dictionary::shared();
        for band in Band::ALL {
            for seed in 0..20 {
                let hand = Hand::deal(band, &mut rolls(seed));
                assert_eq!(hand, Hand::deal(band, &mut rolls(seed)));
                let mut classes: Vec<u8> = hand
                    .kits()
                    .iter()
                    .map(|kit| dictionary.item(kit.main.gun).unwrap().category)
                    .collect();
                classes.sort_unstable();
                classes.dedup();
                // A pistol hand's are pistols alone; any other's of three classes.
                match classes[..] {
                    [category::PISTOLS] => {}
                    _ => assert_eq!(classes.len(), KITS, "{hand:?}"),
                }
                let mut profile = MatchProfile {
                    team: 0,
                    name: "roulette".to_owned(),
                    clan_tag: String::new(),
                    protection: static_info::NO_PROTECTION,
                    kits: (1..=3).map(|id| MatchKit::empty(id, "")).collect(),
                    items: Vec::new(),
                    squad: 0,
                    face: crate::v026g::faces::Face::DEFAULT,
                    notice: crate::v026g::match_msgs::static_info::Notice::Skipped,
                };
                arm(&mut profile, &hand);
                static_info::check_sent(0, &profile, dictionary).unwrap();
                for kit in &profile.kits {
                    // Include both ammo slots. A higher-level round can lift a kit.
                    let worn = (0..=9).filter_map(|slot| kit.slots[slot]);
                    for (at, _) in worn {
                        let level = level(profile.items[usize::from(at)].dict_id).unwrap();
                        assert!(level <= band.top(), "{hand:?}: level {level}");
                    }
                    assert!(kit.slots[7].is_some(), "{hand:?}");
                    assert_eq!(kit.state, KIT_USABLE);
                }
            }
        }
    }

    /// The guns of `pool`, every band's, by dict id.
    fn guns_of(pool: &Pool) -> BTreeSet<u16> {
        Band::ALL.into_iter().flat_map(|band| pool.band(band).guns()).map(|gun| gun.gun).collect()
    }

    /// A gun that no shop sells is dealt while matches drop it, and by no band once they do not; a
    /// gun the shop sells is dealt either way.
    #[test]
    fn a_gun_players_cannot_come_by_is_not_dealt() {
        let dictionary = Dictionary::shared();
        let dict = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let (unsold, sold) = (dict("socom16"), dict("ak_12"));
        assert!(prices::is_not_sold(dictionary.item(unsold).unwrap()) && prices::price(sold).is_some());
        let undropped = [unsold, sold].map(|gun| ItemParams { drop_weight: 0, ..*item_params::item_params(gun).unwrap() });
        let params = |gun: u16| undropped.iter().find(|params| params.dict_id == gun).or_else(|| item_params::item_params(gun));
        let (dealt, left) = (guns_of(Pool::shared()), guns_of(&Pool::of(dictionary, params).unwrap()));
        assert!(dealt.contains(&unsold) && left.contains(&sold));
        assert_eq!(dealt.difference(&left).copied().collect::<Vec<_>>(), [unsold]);
        assert!(left.is_subset(&dealt));
    }

    /// The guns a release's data keeps from players, and what is dealt with and without them:
    /// 2,000 seeds of Arms Race's ladders and of Roulette's and Pistols' hands, and of Faction
    /// Wars' teams at every level, hold none.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's data of a release; run alone"]
    fn a_releases_hidden_guns_are_dealt_by_no_mode() {
        use super::super::{arms_race, faction_wars, game_data, pistols};
        const SEEDS: u64 = 2_000;
        game_data::init().unwrap();
        let dictionary = Dictionary::shared();
        let name = |gun: u16| dictionary.item(gun).unwrap().name.as_str();
        // Every gun with a config, as if matches dropped each: the pool without the rule.
        let dropped: Vec<ItemParams> = item_params::all().iter().map(|params| ItemParams { drop_weight: 1, ..*params }).collect();
        let any = |gun: u16| dropped.iter().find(|params| params.dict_id == gun);
        let (all, dealt) = (guns_of(&Pool::of(dictionary, any).unwrap()), guns_of(Pool::shared()));
        let hidden: BTreeSet<u16> = all.difference(&dealt).copied().collect();
        println!("{} guns, {} dealt; hidden: {:?}", all.len(), dealt.len(), hidden.iter().map(|&gun| (gun, name(gun))).collect::<Vec<_>>());
        for &gun in &hidden {
            assert!(prices::is_not_sold(dictionary.item(gun).unwrap()), "{}", name(gun));
            assert_eq!(item_params::item_params(gun).unwrap().drop_weight, 0, "{}", name(gun));
        }
        let mut drawn = BTreeSet::new();
        for seed in 0..SEEDS {
            let mut below = rolls(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            for tier in arms_race::Tier::ALL {
                drawn.extend(arms_race::draw(tier, &mut below).expect("a ladder").guns().map(|(_, rung)| rung.gun));
            }
            for band in Band::ALL {
                drawn.extend(Hand::deal(band, &mut below).kits().iter().map(|kit| kit.main.gun));
                drawn.extend(pistols::Pair::deal(band, &mut below).kits().iter().map(|kit| kit.main.gun));
                let teams = faction_wars::Teams::draw(band.top().into(), seed as u32).expect("two factions");
                for team in 0..2 {
                    let mut player = MatchProfile::from_loadout("p", team, loadouts::starter(), [0.0; MODIFIERS], dictionary, 1);
                    teams.arm(&mut player);
                    let guns = player.kits.iter().filter_map(|kit| kit.slots[usize::from(MAIN.0)]);
                    drawn.extend(guns.map(|(at, _)| player.items[usize::from(at)].dict_id));
                }
            }
        }
        println!("{} of them drawn over {SEEDS} seeds", drawn.intersection(&dealt).count());
        assert!(drawn.is_disjoint(&hidden));
    }

    /// One gun a kit, in weapon 1's slot, whatever the skills: weapon 2's slot and its ammo slots
    /// empty.
    #[test]
    fn a_kit_holds_its_main_gun_alone() {
        use super::super::skills::slot_modifier::USE_TWO_DOUBLE_HANDED_WEAPONS;
        let hand = Hand::deal(Band::Mid, &mut rolls(7));
        let mut two = [0.0; MODIFIERS];
        two[USE_TWO_DOUBLE_HANDED_WEAPONS] = 1.0;
        for modifiers in [[0.0; MODIFIERS], two] {
            let slots = hand.kits()[0].slots(&modifiers);
            assert_eq!((slots[10], slots[11], slots[12]), (None, None, None));
            assert!(slots[7].is_some());
        }
    }

    /// A dealt kit carries the bonus of the set it is dealt whole and never that of the set the
    /// lobby's kit wore (the test data's Zubr UM-4 off, its OZK-18KB's pocket unit on): its block
    /// is its skills' and its own set's, and its pockets are full to the depth that gives; dealt
    /// short of a piece, neither. Pistols deal the same way ([`arm_kits`]).
    #[test]
    fn a_dealt_kit_carries_its_own_sets_bonus_alone() {
        use super::super::skills::slot_modifier::POCKET_SLOT_SIZE;
        const OZK: [(usize, &str); 6] =
            [(0, "ren_helmet_5"), (2, "ren_torso_5"), (3, "ren_back_5"), (4, "ren_legs_5"), (5, "ren_gloves_5"), (6, "ren_boots_5")];
        let dictionary = Dictionary::shared();
        let dict = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let zubr = [(0, "ren_helmet_6"), (2, "ren_torso_6"), (4, "ren_legs_6"), (5, "ren_gloves_6"), (6, "ren_boots_6")];
        let lobby = loadouts::Loadout::from_names(dictionary, zubr).unwrap();
        let mut skills = [0.0; MODIFIERS];
        skills[POCKET_SLOT_SIZE] = 1.0;
        let carry = super::super::skills::modifier_index("max_carried_weight").unwrap();
        let dealt_in = |pieces: &[(usize, &str)]| {
            let mut dealt = Hand::deal(Band::Mid, &mut rolls(7)).kits()[0];
            dealt.armour = [None; 7];
            for &(slot, name) in pieces {
                dealt.armour[slot] = Some(Piece { piece: dict(name), bonuses: Bonuses::default() });
            }
            let mut profile = MatchProfile::from_loadouts("p", 0, &[&lobby], skills, dictionary, 1);
            assert!(profile.kits[0].modifiers[carry] > 0.0, "the lobby's kit is in the Zubr");
            arm_kits(&mut profile, |_| Some(&dealt));
            profile
        };
        let pocket_units = |profile: &MatchProfile| {
            let kit = &profile.kits[0];
            let layout = KitLayout::of_match_kit(kit, &profile.items);
            let held: Vec<(u16, u16)> = POCKET_SLOTS.iter().filter_map(|&pocket| kit.slots[usize::from(pocket)]).collect();
            assert!(!held.is_empty());
            for (at, units) in held {
                let item = profile.items[usize::from(at)].dict_id;
                assert_eq!(u32::from(units), layout.pocket_cells(item).capacity, "a pocket of {item} full");
            }
            layout.pocket_size()
        };
        let whole = dealt_in(&OZK);
        let mut expected = skills;
        expected[POCKET_SLOT_SIZE] += 1.0;
        assert_eq!(whole.kits[0].modifiers, expected);
        let deep = pocket_units(&whole);
        for off in 0..OZK.len() {
            let mut broken = OZK.to_vec();
            broken.remove(off);
            let broken = dealt_in(&broken);
            assert_eq!(broken.kits[0].modifiers, skills, "without {}", OZK[off].1);
            if loadouts::default_modifier(dict(OZK[off].1), "pocket_slot_size_modifier") == 0.0 {
                assert_eq!(pocket_units(&broken), deep - 1, "without {}", OZK[off].1);
            }
        }
    }

    /// Whether `count` of `draws` is within five standard deviations of a share of `p`.
    pub(in super::super) fn near(count: u32, draws: u32, p: f64) -> bool {
        let expected = f64::from(draws) * p;
        (f64::from(count) - expected).abs() <= 5.0 * (expected * (1.0 - p)).sqrt().max(1.0)
    }

    /// Whether every armour slot of `kit` holds a piece, or another of its pieces covers it, or
    /// `pool` has none for it.
    pub(in super::super) fn whole(kit: &Dealt, pool: &BandPool) -> bool {
        (0..kit.armour.len()).all(|slot| {
            kit.armour[slot].is_some()
                || pool.armour[slot].is_empty()
                || kit.armour.iter().flatten().any(|piece| item_params::covered_slots(piece.piece).contains(&(slot as u8)))
        })
    }

    /// The relief modifications `kit` wears: `(slot, id)`.
    pub(in super::super) fn reliefs_worn(kit: &Dealt) -> Vec<(usize, u32)> {
        let (weight, carry) = reliefs().unwrap();
        (0..kit.armour.len())
            .flat_map(|slot| kit.armour[slot].into_iter().flat_map(move |piece| piece.bonuses.ids().filter(|&id| id == weight || id == carry).map(move |id| (slot, id)).collect::<Vec<_>>()))
            .collect()
    }

    /// Every band's kits over 2,000 seeds, before their bonuses: every armour slot filled (or
    /// covered by another piece), carried by a player of no skills; the relief modifications
    /// only on a kit that would not be carried without them.
    #[test]
    fn every_kit_is_whole_and_carried() {
        check(super::super::game_data::shared()).unwrap();
        for band in Band::ALL {
            let pool = Pool::shared().band(band);
            for seed in 0..2_000u64 {
                let mut below = rolls(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                let class = &pool.classes[pick(pool.classes.len(), &mut below)];
                let main = class[pick(class.len(), &mut below)];
                let kit = pool.kit(main, &mut below);
                assert!(whole(&kit, pool), "{band:?} {seed}: {:?}", kit.armour);
                assert!(kit.fits(), "{band:?} {seed}: {:?}", kit.armour);
                if !reliefs_worn(&kit).is_empty() {
                    let mut bare = kit;
                    for piece in bare.armour.iter_mut().flatten() {
                        piece.bonuses = Bonuses::default();
                    }
                    assert!(!bare.fits(), "{band:?} {seed}: relieved, and carried without");
                }
            }
        }
    }

    /// A kit of the high band's heaviest torso, its lightest other pieces (each covering
    /// no other) and its heaviest gun: over the limit as drawn, so every draw of it is, and dealt
    /// whole, relieved, carried. Until 2026-12-05 its heaviest pieces were left out, the torso first.
    #[test]
    fn an_overloaded_kit_keeps_every_piece() {
        let weight = |id: u16| item_params::carried_weight(id, 1);
        let mut pool = Pool::shared().band(Band::High).clone();
        for (slot, pieces) in pool.armour.iter_mut().enumerate() {
            let plain = pieces.iter().copied().filter(|&piece| item_params::covered_slots(piece).is_empty());
            let by_weight = |a: &u16, b: &u16| weight(*a).total_cmp(&weight(*b));
            let piece = match slot {
                2 => plain.max_by(by_weight),
                _ => plain.min_by(by_weight),
            };
            *pieces = vec![piece.unwrap()];
        }
        let main = pool.guns().copied()
            .max_by(|a, b| weight(a.gun).total_cmp(&weight(b.gun)))
            .unwrap();
        let kit = pool.kit(main, &mut rolls(1));
        assert!(kit.armour.iter().all(Option::is_some), "{:?}", kit.armour);
        assert!(kit.fits());
        assert!(!reliefs_worn(&kit).is_empty());
        let mut bare = kit;
        bare.armour.iter_mut().flatten().for_each(|piece| piece.bonuses = Bonuses::default());
        assert!(!bare.fits());
    }

    /// A gun's scope over 4,000 hands: each fitting scope by its weight, a scope of 4x or more a
    /// third as likely as another (the owner, 2026-12-05: "also for roulette should be the same
    /// rules to reduce x4 scopes"), on six guns of the high band that take both.
    #[test]
    #[ignore = "needs SRP_GAME_DATA: the test data has no modules table"]
    fn strong_scopes_are_a_third_as_likely() {
        let _ = super::super::game_data::init();
        use super::super::scopes;
        let pool = Pool::shared().band(Band::High);
        let modules = Modules::shared();
        let mut tested = 0;
        for gun in pool.guns().map(|gun| gun.gun) {
            if Dictionary::shared().item(gun).unwrap().category == category::SNIPER_RIFLES {
                continue;
            }
            let scopes: Vec<u16> = modules.fits(gun).into_iter()
                .filter(|&(module, kind)| kind == Kind::Scope && pool.modules.contains(&module))
                .map(|(module, _)| module)
                .collect();
            let weights: Vec<u32> = scopes.iter().map(|&scope| scopes::weight(scope)).collect();
            if !(weights.contains(&scopes::STRONG_WEIGHT) && weights.contains(&scopes::WEIGHT)) {
                continue;
            }
            // Six guns: each draw checks every fit, slow in a debug build.
            if tested == 6 {
                break;
            }
            tested += 1;
            let mut counts = vec![0u32; scopes.len()];
            let mut drawn = 0;
            for seed in 0..4_000u64 {
                let fitted = Attachments::roll(gun, &pool.modules, &mut rolls(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)));
                if let Some(scope) = fitted.0[0] {
                    counts[scopes.iter().position(|&s| s == scope).unwrap()] += 1;
                    drawn += 1;
                }
            }
            let total: u32 = weights.iter().sum();
            for ((scope, count), weight) in scopes.iter().zip(&counts).zip(&weights) {
                assert!(near(*count, drawn, f64::from(*weight) / f64::from(total)), "gun {gun}: scope {scope} {count} of {drawn}");
            }
        }
        assert!(tested > 0, "no gun of the test data takes a 4x scope and another");
    }

    /// A weighted pick over 10,000 rolls takes each index by its weight; a scope's weight is its
    /// magnification's (the test data's three, 0.26g's own 4x scopes, are strong; a gun is no scope).
    #[test]
    fn a_scope_of_4x_weighs_a_third() {
        use super::super::scopes;
        let weights = [scopes::STRONG_WEIGHT, scopes::WEIGHT, scopes::WEIGHT, scopes::STRONG_WEIGHT];
        let mut counts = [0u32; 4];
        let mut below = rolls(5);
        for _ in 0..10_000 {
            counts[pick_weighted(&weights, &mut below)] += 1;
        }
        for (count, weight) in counts.iter().zip(weights) {
            assert!(near(*count, 10_000, f64::from(weight) / 8.0), "{counts:?}");
        }
        let dictionary = Dictionary::shared();
        let id = |name: &str| dictionary.items.iter().find(|item| item.name == name).unwrap().dict_id;
        for scope in ["scope_leupold", "scope_pso1", "scope_giperon"] {
            assert_eq!(scopes::magnification(id(scope)), Some(4.0), "{scope}");
            assert_eq!(module_weight(Kind::Scope, id(scope)), scopes::STRONG_WEIGHT, "{scope}");
        }
        assert_eq!(module_weight(Kind::Scope, id("ak_12")), scopes::WEIGHT);
        assert_eq!(module_weight(Kind::Muzzle, id("scope_pso1")), 1);
    }
}
