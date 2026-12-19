//! Starting loadouts: the game's own test loadouts,
//! `gameplay/test_player_profiles.options` of 0.26g's `resources.db`
//! (`docs/notes/data.md` §4).
//!
//! The file has ten profiles of thirteen item names, the name at index `i`
//! for profile slot `i` (as in 0.21d): helmet, mask, torso, back, legs,
//! gloves, boots, the first weapon and two ammo for it, the second weapon
//! and two ammo for it. Every name is a 0.26g item and fits its slot.
//!
//! **The carry limit.** 0.26g's player carries 30 kg
//! (`item_params::player().max_carried_weight`), and the lobby does not let a kit go
//! over it. With one clip of each ammo the ten profiles weigh 32.35, 32.3,
//! 38.4, 26.9, 19.3, 26.3, 22.3, 26.3, 26.3 and 26.3 kg: **the first three
//! are over**. (The gear alone is 30.5, 30.0 and 36.1 kg: profiles 0 and 2
//! are over even with no ammo.) They are the three with the heavy
//! Renaissance and Edge torsos. srp **drops those three** rather than trim
//! them [choice: which piece to take off a test profile is nobody's rule]:
//! [`Loadouts::usable`] gives the seven that fit. All ten stay readable in
//! [`Loadouts::profiles`].
//!
//! **What a 0.26 account had.** "One of the starting weapons available to
//! all players when they first enter the world, along with the TT-33 and
//! Mosin carbine" (the wiki's `PPSH-41` page of 2015-02-14, revision 9600,
//! and `Mosin carbine` of 2015-02-24, revision 10011; 0.26i). PROVEN (wiki
//! of the time). 0.26g's data agrees: the three weapons and their two
//! kinds of ammo (7.62x25 for the TT-33 and the PPSh-41, 7.62x54R for the
//! Mosin) are the only weapons and ammo with `base_cost` 0 and item
//! level 0. [`STARTER`] is what of it the stock account's first kit wears
//! and [`STARTER_STASH`] what lies in its inventory (`session`'s
//! `Account::new`, the tests'; a player's new account is given what the
//! game data's `gameplay/srp/new_account.options` says, those three too).
//!
//! [choice] Which of the three a new player wore is not known. srp's first
//! kit wears what it always did, the TT-33 and a clip in weapon slot 1, and
//! the Mosin and the PPSh-41 lie in the inventory for the player to put on.
//! Every round is every account's (`session::v026g::rounds`): nothing of
//! the ammo is owned.

use binary_config_parser::tree::{ConfigError, ConfigValue};

use super::bot_skills::BotSkillTier;
use super::dictionary::{Dictionary, PROFILE_SLOTS};
use super::item_params;
use super::armour_sets::ArmourSets;
use super::match_msgs::static_info::{MatchItem, MatchKit, MatchProfile};
use super::skills::{self, modifier_index};
use weapon_pickup::CarryRule;

/// Its path in the archive.
pub const PATH: &str = "gameplay/test_player_profiles.options";

/// The weapon categories of the dictionary (`categories_dict`, the shop's weapon tabs), as main's twists read them
/// (`racket`, `roulette`; main kept them in its `loadouts::bot_gear`, which the bots branch has not). Read in the data:
/// the AK-74U and the AS Val are of the assault rifles, the PPSh-41 of the SMGs, the SVD and the Mosin of the sniper
/// rifles, the RPD and the RPK of the machine guns, the TT-33 of the pistols.
pub mod category {
    pub const ASSAULT_RIFLES: u8 = 8;
    pub const SNIPER_RIFLES: u8 = 13;
    pub const SHOTGUNS: u8 = 14;
    pub const SMGS: u8 = 15;
    pub const MACHINE_GUNS: u8 = 16;
    pub const PISTOLS: u8 = 17;
}

/// What the stock account's first kit wears, `(slot, item)`: the TT-33 in
/// weapon slot 1 and a clip of its free ammo in that weapon's first ammo
/// slot. See the module.
pub const STARTER: [(u8, &str); 2] = [(7, "tt_33"), (8, "ammo_7.62x25")];

/// What the stock account owns besides what it wears ([`STARTER`]): the Mosin
/// carbine and the PPSh-41, which fires the TT-33's ammo.
pub const STARTER_STASH: [&str; 2] = ["mosin_nagant", "ppsh"];

/// What a slot of a loadout holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotItem {
    pub slot: u8,
    pub dict_id: u16,
    /// Units for a stack (one clip of ammo, one of anything else); 1 for an
    /// item that is no stack.
    pub count: u32,
    /// What the profile's item of a stack holds in all
    /// (`amount_in_storage`, the client's refill of the slot at each spawn:
    /// [`BOT_AMMO_LIVES`]); `count` unless set.
    pub stored: u32,
    /// The modifications (upgrades) the item carries, by
    /// [`modifications`](super::modifications) id: none for a player's
    /// item here, the few of [`BOT_UPGRADES`] for a bot's.
    pub mods: &'static [u32],
}

/// One loadout: its items by slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loadout {
    pub items: Vec<SlotItem>,
}

impl Loadout {
    /// From `(slot, item name)`; an item that is unknown or does not fit its
    /// slot is an error.
    pub fn from_names<'a>(
        dictionary: &Dictionary,
        names: impl IntoIterator<Item = (u8, &'a str)>,
    ) -> Result<Self, ConfigError> {
        let items = names
            .into_iter()
            .map(|(slot, name)| {
                let item = dictionary
                    .item_named(name)
                    .ok_or_else(|| ConfigError(format!("no item `{name}`")))?;
                if usize::from(slot) >= PROFILE_SLOTS || !dictionary.fits(item.dict_id, slot) {
                    return Err(ConfigError(format!("`{name}` does not fit slot {slot}")));
                }
                let count = if item.is_stack {
                    item_params::shop_unit(item.dict_id)
                } else {
                    1
                };
                Ok(SlotItem {
                    slot,
                    dict_id: item.dict_id,
                    count,
                    stored: count,
                    mods: &[],
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { items })
    }

    /// What the loadout weighs, as the lobby counts it.
    pub fn weight(&self) -> f32 {
        self.items
            .iter()
            .map(|item| item_params::carried_weight(item.dict_id, item.count))
            .sum()
    }

    /// Whether a player can carry it.
    pub fn fits_carry_limit(&self) -> bool {
        self.weight() <= item_params::player().max_carried_weight
    }

    pub fn slot(&self, slot: u8) -> Option<&SlotItem> {
        self.items.iter().find(|item| item.slot == slot)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loadouts {
    /// The file's profiles, in its order.
    pub profiles: Vec<Loadout>,
}

impl Loadouts {
    /// The players' test profiles ([`super::game_data`]), parsed once.
    pub fn shared() -> &'static Self {
        static SHARED: std::sync::OnceLock<Loadouts> = std::sync::OnceLock::new();
        SHARED.get_or_init(|| {
            Self::parse(super::game_data::file(PATH), Dictionary::shared())
                .expect("the test profiles parse")
        })
    }

    pub fn parse(bytes: &[u8], dictionary: &Dictionary) -> Result<Self, ConfigError> {
        let profiles = ConfigValue::parse(bytes)?
            .req("profiles")?
            .children()
            .into_iter()
            .map(|profile| {
                let names = profile
                    .children()
                    .into_iter()
                    .map(|name| {
                        name.as_str()
                            .ok_or_else(|| ConfigError("a test profile item is not a name".into()))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Loadout::from_names(
                    dictionary,
                    names
                        .into_iter()
                        .enumerate()
                        .map(|(slot, name)| (slot as u8, name)),
                )
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { profiles })
    }

    /// The profiles a player can carry: all but the overweight ones.
    pub fn usable(&self) -> impl Iterator<Item = &Loadout> {
        self.profiles
            .iter()
            .filter(|loadout| loadout.fits_carry_limit())
    }
}

/// What a new account wears ([`STARTER`]).
pub fn starter() -> &'static Loadout {
    static SHARED: std::sync::OnceLock<Loadout> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        Loadout::from_names(Dictionary::shared(), STARTER).expect("the starter items exist")
    })
}

/// What a new account owns unworn ([`STARTER_STASH`]), by dict id.
pub fn starter_stash() -> &'static [u16] {
    static SHARED: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        let dictionary = Dictionary::shared();
        STARTER_STASH
            .iter()
            .map(|name| dictionary.item_named(name).expect("the starter items exist").dict_id)
            .collect()
    })
}

/// The pockets: profile slots 13..=18, the only slots that take drugs,
/// boosters, traps and grenades (`slots_restrictions` of the dictionary:
/// categories 10, 11 and 24), and the six the client searches for a
/// grenade (its table at 0x925FC0). PROVEN.
pub const POCKET_SLOTS: [u8; 6] = [13, 14, 15, 16, 17, 18];

/// The ammunition slots (the client's table 0x9C2578): two of each weapon
/// and the four after the pockets.
pub const AMMO_SLOTS: [u8; 8] = [8, 9, 11, 12, 19, 20, 21, 22];

/// Supply pockets and artefacts share six quick positions.
pub const MAX_POCKETS: usize = POCKET_SLOTS.len();

/// Final units in one supply pocket, including medicine bonuses.
pub const MAX_POCKET_UNITS: u32 = 5;

/// Artifact Container, artefact skill 522 (`docs/notes/artefact-skills.md`): one pocket becomes
/// an artefact container.
pub const ARTIFACT_CONTAINER: u16 = 522;
/// Deep Pockets, stock skill 113: a pocket more, no second weapon. (Supply Pocket, medical
/// 331, did the same until 2026-12-02: `docs/notes/medical-skills.md`.)
pub const DEEP_POCKETS: u16 = 113;

/// Tank Container, technical skill 445: one more artefact container with an oxygen tank worn.
pub use technical_skills::TANK_CONTAINER;
use technical_skills::TankTier;

/// A perk that turns one slot of a kit into another, which each kit may take or decline by a
/// click in the lobby (the owner, 2026-11-22): the kit that declines it carries its skill's
/// modifiers no more ([`KitPerks::skills_taken`]), as a kit without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotPerk {
    /// Artifact Container: a pocket becomes an artefact container.
    ArtifactContainer,
    /// Deep Pockets: the second weapon slot becomes a pocket.
    WeaponPocket,
}

impl SlotPerk {
    pub const ALL: [SlotPerk; 2] = [SlotPerk::ArtifactContainer, SlotPerk::WeaponPocket];

    /// The skills that give it.
    pub fn skills(self) -> &'static [u16] {
        match self {
            SlotPerk::ArtifactContainer => &[ARTIFACT_CONTAINER],
            SlotPerk::WeaponPocket => &[DEEP_POCKETS],
        }
    }

    /// Its place on the wire and in the account's rows ([`Self::ALL`]'s order).
    pub fn index(self) -> usize {
        match self {
            SlotPerk::ArtifactContainer => 0,
            SlotPerk::WeaponPocket => 1,
        }
    }
}

/// What a kit makes of a perk's slot: the perk's (the default), or the slot it replaced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PerkSlot {
    #[default]
    Taken,
    Declined,
}

impl PerkSlot {
    /// Its number on the wire: 1 taken, 2 declined (0 is a kit with no such perk,
    /// `lobby::presets`).
    pub fn code(self) -> u8 {
        match self {
            PerkSlot::Taken => 1,
            PerkSlot::Declined => 2,
        }
    }

    /// The choice a number is, if it is one.
    pub fn from_code(code: u32) -> Option<PerkSlot> {
        [PerkSlot::Taken, PerkSlot::Declined]
            .into_iter()
            .find(|slot| u32::from(slot.code()) == code)
    }
}

/// A kit's choice of each [`SlotPerk`]: all taken by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KitPerks([PerkSlot; SlotPerk::ALL.len()]);

impl KitPerks {
    /// Every perk taken, the default.
    pub const ALL_TAKEN: KitPerks = KitPerks([PerkSlot::Taken; SlotPerk::ALL.len()]);

    pub fn get(self, perk: SlotPerk) -> PerkSlot {
        self.0[perk.index()]
    }

    pub fn with(mut self, perk: SlotPerk, slot: PerkSlot) -> KitPerks {
        self.0[perk.index()] = slot;
        self
    }

    /// The perks declined as bits (bit [`SlotPerk::index`]), the account's rows' number.
    pub fn declined_bits(self) -> i64 {
        SlotPerk::ALL
            .into_iter()
            .filter(|&perk| self.get(perk) == PerkSlot::Declined)
            .map(|perk| 1 << perk.index())
            .sum()
    }

    /// The choices of a row's bits; none for a bit no perk has.
    pub fn from_declined_bits(bits: i64) -> Option<KitPerks> {
        let known = (1 << SlotPerk::ALL.len()) - 1;
        (bits & !known == 0).then(|| {
            SlotPerk::ALL.into_iter().fold(KitPerks::default(), |kit, perk| match bits >> perk.index() & 1 {
                1 => kit.with(perk, PerkSlot::Declined),
                _ => kit,
            })
        })
    }

    /// The skills of `skills` (`(id, points)`) a kit of these choices takes: a perk declined
    /// leaves its skills out.
    pub fn skills_taken(self, skills: &[(u16, u8)]) -> Vec<(u16, u8)> {
        skills
            .iter()
            .copied()
            .filter(|&(id, _)| {
                !SlotPerk::ALL
                    .into_iter()
                    .any(|perk| self.get(perk) == PerkSlot::Declined && perk.skills().contains(&id))
            })
            .collect()
    }
}

/// One quick place's role in a kit's order ([`KitPockets`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PocketRole {
    /// The `n`-th pocket the gear and the other skills open (0 the first), Artifact Container's
    /// aside.
    Base(u8),
    /// The weapon perk's added pocket (Deep Pockets), never a container: taken an
    /// open pocket; declined blocked (the lobby's red lock; the second weapon slot open instead,
    /// and the game has a pocket fewer).
    Added(PerkSlot),
    /// Artifact Container's slot, the last base pocket: taken the container, declined the pocket.
    Switched(PerkSlot),
}

/// A kit's quick places by role (the owner, 2026-11-22: "[free pockets - 1] [additional pocket]
/// [free pocket for switching with artis]", the added pocket blocked in its place while declined):
/// the base pockets but the last, the weapon perk's added pocket while the account has the skill,
/// then the last base pocket, Artifact Container's while the account has that skill: a pocket, or
/// the container. Each role keeps its place and its item ([`Self::moved`]).
///
/// The game holds the same order without the blocked pocket ([`Self::slots`]): it opens its first
/// `pockets` quick slots as pockets and the containers after them (`artefact-skills.md`), so a
/// declined added pocket is no slot of the kit in the game, and the lobby shows it, red, before
/// Artifact Container's slot ([`Self::places`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitPockets {
    base: u8,
    weapon: Option<PerkSlot>,
    container: Option<PerkSlot>,
}

impl KitPockets {
    /// `base` the pockets the kit opens without either perk's skill (its gear and the other
    /// skills, [`KitLayout::pockets`]); each perk the kit's choice, none where the
    /// account lacks its skill. Pockets and containers have priority over a worn tank.
    pub fn new(
        base: u32,
        weapon: Option<PerkSlot>,
        container: Option<PerkSlot>,
    ) -> KitPockets {
        KitPockets {
            base: base.min(MAX_POCKETS as u32) as u8,
            weapon,
            container,
        }
    }

    /// The game's quick slots ([`POCKET_SLOTS`] in order) by role: a blocked added pocket takes
    /// none; none past the kit's places. Perk pockets keep their places.
    pub fn slots(&self) -> [Option<PocketRole>; MAX_POCKETS] {
        let plain = match self.container {
            Some(_) => self.base.saturating_sub(1),
            None => self.base,
        };
        let perk_pockets = u8::from(self.weapon == Some(PerkSlot::Taken))
            + u8::from(self.container == Some(PerkSlot::Declined));
        let plain = plain.min((MAX_POCKETS as u8).saturating_sub(perk_pockets));
        let mut order = (0..plain)
            .map(PocketRole::Base)
            .chain(
                (self.weapon == Some(PerkSlot::Taken)).then_some(PocketRole::Added(PerkSlot::Taken)),
            )
            .chain(self.container.map(PocketRole::Switched));
        std::array::from_fn(|_| order.next())
    }

    /// The lobby's quick places by role: the game's slots, and a blocked added pocket before
    /// Artifact Container's slot (else after the others) while one of the six places is free.
    /// Each entry the game's slot shown there ([`Self::slots`]'s index), none for the blocked one.
    pub fn places(&self) -> [Option<(PocketRole, Option<usize>)>; MAX_POCKETS] {
        let slots = self.slots();
        let used = slots.iter().flatten().count();
        let mut order: Vec<(PocketRole, Option<usize>)> =
            slots.iter().enumerate().filter_map(|(at, role)| Some(((*role)?, Some(at)))).collect();
        if self.weapon == Some(PerkSlot::Declined) && used < MAX_POCKETS {
            let at = order
                .iter()
                .position(|(role, _)| matches!(role, PocketRole::Switched(_)))
                .unwrap_or(order.len());
            order.insert(at, (PocketRole::Added(PerkSlot::Declined), None));
        }
        let mut order = order.into_iter();
        std::array::from_fn(|_| order.next())
    }

    /// The pockets open, the game's count (the kit's modifiers give it the same).
    pub fn pockets(&self) -> u32 {
        self.slots()
            .iter()
            .flatten()
            .filter(|&&role| role != PocketRole::Switched(PerkSlot::Taken))
            .count() as u32
    }

    /// `slots` (a kit's, [`POCKET_SLOTS`] among them) as a kit of `after` holds them: each
    /// pocket's item in its role's slot in `after` (the last base pocket is Artifact Container's
    /// slot and back as the skill comes and goes); gone where its role has no slot, is blocked,
    /// or is the container.
    pub fn moved<T: Copy, const SLOTS: usize>(
        &self,
        after: &KitPockets,
        slots: &mut [Option<T>; SLOTS],
    ) {
        // A role by the pocket it is: a base pocket's number (Artifact Container's the last),
        // none for the added one.
        let key = |pockets: &KitPockets, role: PocketRole| match role {
            PocketRole::Base(n) => Some(n),
            PocketRole::Switched(_) => Some(pockets.base.saturating_sub(1)),
            PocketRole::Added(_) => None,
        };
        let (before, now) = (self.slots(), after.slots());
        let held: [Option<T>; MAX_POCKETS] =
            std::array::from_fn(|at| slots[usize::from(POCKET_SLOTS[at])]);
        for (at, role) in now.iter().enumerate() {
            let from = role
                .filter(|&role| role != PocketRole::Switched(PerkSlot::Taken))
                .and_then(|role| {
                    before
                        .iter()
                        .position(|was| was.is_some_and(|was| key(self, was) == key(after, role)))
                });
            slots[usize::from(POCKET_SLOTS[at])] = from.and_then(|from| held[from]);
        }
    }
}

/// The skills of the account's `skills` (`(id, points)`) a kit's modifier block carries: those of
/// the perks the kit takes ([`KitPerks::skills_taken`]), and Tank Container's ([`TANK_CONTAINER`])
/// only while the kit wears an `oxygen_tank` ([`is_oxygen_tank`]). Tank Container changes no
/// [`KitLayout`]: a container takes a quick position the occupied pockets leave (the lobby's
/// `ProfileSlot.artifactCount`, the match's `inventory::setup_from_profile`), never a pocket.
pub fn kit_skills(skills: &[(u16, u8)], perks: KitPerks, oxygen_tank: bool) -> Vec<(u16, u8)> {
    let mut taken = perks.skills_taken(skills);
    taken.retain(|&(id, _)| oxygen_tank || id != TANK_CONTAINER);
    taken
}

/// What one unit of the item takes of a pocket (its config's,
/// [`item_params::PocketShare`]); one unit for an item with no config.
pub fn pocket_share(dict_id: u16) -> item_params::PocketShare {
    item_params::item_params(dict_id).map_or(item_params::PocketShare::Unit, |p| p.pocket_share)
}

/// The order in which the client counts the slots for the quick-use keys
/// (its table at 0x925FD8, read by 0x2FE7F0): the pockets, the back, then
/// the other armour. PROVEN. Quick use `n` (1 on) is the `n`-th of these
/// that holds an item the client lets be used: every item class it was
/// read for (the base item, the grenade, the medkit, the oxygen tank)
/// passes the class test (`vtable+0x58` is `xor eax, eax`; the item that
/// fails it is LIKELY an artefact: the inventory fill 0x2FD1C8 starts the
/// artefacts at the first pocket that does), the other test (`item+0x24C`,
/// a constructor argument) was not read, so which items count is LIKELY
/// all but artefacts. Exe patch 254 never counts the back (3): a worn oxygen
/// tank has no quick key (its own, patch 252).
pub const QUICK_USE_ORDER: [u8; 13] = [13, 14, 15, 16, 17, 18, 3, 0, 1, 2, 4, 5, 6];

/// The input bit (`actions_mask`) of quick use 1; quick use `n` is this
/// bit + `n` - 1, up to quick use 6 at bit 19 (`docs/notes/player_bots.md`
/// §2; consumer 0x2D8D80..0x2D8DFF). PROVEN.
pub const QUICK_USE_FIRST_BIT: u8 = 14;

/// The input bit that throws a grenade, held until the throw starts: the
/// client throws from the first pocket ([`POCKET_SLOTS`] in order) with a
/// count above 0 whose item is a grenade set (0x2FE8B0: `vtable+0x64` is
/// `mov eax, ecx` only in `grenade_set_core`'s table 0xA14824). PROVEN.
pub const GRENADE_BIT: u8 = 23;

/// The input bit that takes weapon 1 (slot 7) in hand. PROVEN
/// (`player_bots.md` §2).
pub const WEAPON_1_BIT: u8 = 12;

/// The input bit that takes weapon 2 (slot 10) in hand. PROVEN
/// (`player_bots.md` §2).
pub const WEAPON_2_BIT: u8 = 13;

/// One thing the server's bots wear ([`bot_kit_items`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BotKitItem {
    /// The dictionary name (`items_dict`).
    pub name: &'static str,
    /// The profile slot.
    pub slot: u8,
    /// Units of a stack in the slot (what a life starts with); 1 for an
    /// item that is no stack.
    pub count: u32,
    /// The bit of the input's `actions_mask` that uses it, if a key does.
    pub input_bit: Option<u8>,
    /// The modifications it carries ([`SlotItem::mods`]).
    pub mods: &'static [u32],
}

const fn kit_item(name: &'static str, slot: u8, count: u32, input_bit: Option<u8>) -> BotKitItem {
    BotKitItem {
        name,
        slot,
        count,
        input_bit,
        mods: &[],
    }
}

/// The ammo slot a bot's kit fills with its weapon 1's ammo: all of it in
/// the first ammo slot. The lobby movie's ammo window gives one ammo type
/// as many rounds as the kit's ammo bags hold, in one slot or spread over
/// several (`AmmoShareElement.as`: a slot's most is `int(bags ×
/// clipsInBag) × clipSize`, the bags the other slots use taken off;
/// PROVEN), so one slot holds the kit's most ([`ammo_max`]). One slot is
/// one item of the profile with one storage, which the client refills the
/// slot from at every spawn ([`BOT_AMMO_LIVES`]). The eight ammo slots
/// are one pool for both weapons (the client's table at 0x9266A8,
/// `session::v026g::rules::check_play`); the bots carry no weapon 2 (the
/// owner's word, 2026-10-16: only primary weapons, and the most ammo).
pub const BOT_AMMO_SLOTS: [u8; 1] = [8];

/// How many lives of ammo each kit of a bot has for the match: the
/// profile's item holds this many times the slot's rounds in storage
/// (`amount_in_storage`). [choice, 2026-10-23: a finite store, so a bot
/// that fought through a kit's ammo switches kits; six full lives a kit,
/// eighteen over the three kits.]
///
/// What the client does with it (PROVEN, `inventory::setup_from_profile`
/// 0x2FCB70 at every spawn: a stack slot gets `min(slot count, the item's
/// storage)` and the storage loses that, 0x2FCC5F..0x2FCCBD; the removal
/// before a spawn, `unload_to_profile` 0x2FD2D0, puts the magazine and
/// what is left back into the storage, `client_patch.md` §3.20): every
/// life starts with the slot's rounds while the storage has them; only the
/// rounds fired are gone. Each kit's items are its own
/// (`MatchProfile::from_loadouts`: no item in two kits), so a kit chosen
/// for the next life (0xDE → 0xF3) brings its own storage.
pub const BOT_AMMO_LIVES: u32 = 6;

/// What a bot's pocket stacks (medkits, bandages, traps, grenades, the radio) have in storage: a bot's kit is
/// built `PerLife` (the owner, 2026-10-28: "he should have enough grenades in storage so that on next life there
/// will be a grenade to give", "we dont need to mimic humans in that. storage put 100+ should be enough") or
/// `PerMatch`, as before: the stack's count once per kit for the match.
///
/// Why it matters (PROVEN, `inventory::setup_from_profile` 0x2FCB70, see [`BOT_AMMO_LIVES`]): a spawn fills a stack
/// slot with `min(slot count, the item's storage)` and the storage loses that, so with the storage at the count a
/// support's one RGD-5 and a bot's two medkits are for the match, not for a life.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PocketStore {
    /// The stack's count is the storage: the stack is spent for the match.
    PerMatch,
    /// [`BOT_POCKET_STORE`] units in storage: every life starts with the stack again.
    #[default]
    PerLife,
}

/// The units a bot's pocket stack has in storage under [`PocketStore::PerLife`]: the owner's "100+". A flat
/// number, not the count times lives: the kits' counts are 1 (a grenade) to 2, and 100 lets a bot spend a unit a
/// second for a minute and a half and still start every life with the stack.
///
/// What is checked that a store of 100 is accepted: the server's profile rules (`session::v026g::rules::check_play`)
/// are for accounts' kits and are not run on a bot's, which `bot_profile` builds (PROVEN, by the callers); the
/// profile's item field is a `u32` on the wire and in `MatchItem` (PROVEN, the writer and the reader of
/// `static_info.rs`; the lobby's own items carry a stack of 1,000,000 in `client_model`); the client takes
/// `min(slot, storage)` and nothing else of it at the spawn (PROVEN, as for the ammo's six lives); a client cap on a
/// stack's storage was not found and is a GUESS to settle on the client test (a support's second and third life
/// each hold a grenade).
pub const BOT_POCKET_STORE: u32 = 100;

impl PocketStore {
    /// Both stores, in the order of [`Self::index`].
    pub const ALL: [Self; 2] = [Self::PerMatch, Self::PerLife];

    /// The store a bot tuning's switch (`kit.pocket_store`) says: on is [`Self::PerLife`], the default.
    pub fn of(on: bool) -> Self {
        if on { Self::PerLife } else { Self::PerMatch }
    }

    /// The place of the store in [`Self::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::PerMatch => 0,
            Self::PerLife => 1,
        }
    }

    /// What a stack of `count` units has in storage.
    pub fn stored(self, count: u32) -> u32 {
        match self {
            Self::PerMatch => count,
            Self::PerLife => count.max(BOT_POCKET_STORE),
        }
    }
}

/// Whether and where a bot's kit carries a smoke grenade ([`BOT_SMOKE`]): the owner (2026-10-29) "smokes important
/// also for anti-campers and anti-snipers", "smoke can replace radio if no pocket available", and "bench decides"
/// between the two placements (the radio is the respawn booster: a kit without it respawns 20 % later).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitSmoke {
    /// No smoke: the kit as before.
    #[default]
    Off,
    /// One smoke in the first free pocket after every grenade pocket; none in a kit without one. The radio stays.
    FreePocket,
    /// One smoke, last in the pockets: in the first free pocket after every grenade pocket, else in the radio's place
    /// (the radio leaves, the pockets after it move up one, the smoke takes the last); never in place of a medkit,
    /// the bandages, a frag or a trap, and in no kit with neither a free pocket nor a radio ([`KitSmoke::place`]).
    RadioPlace,
}

/// How many frags a bot's kit carries, by role (the owner's kit, [`new_kit`]; the old kit gives every role two and ignores this):
/// the owner, 2026-10-29, "Measure, then match" the live players' frag share. Live players carry a frag in 37.5 % of their
/// lives, 1.72 units when they do, whatever the primary weapon (assault rifle 40 %, submachine gun 35 %, bolt rifle 33 %,
/// `traces-20261028/frag-share-humans.md`, 39,547 lives); the owner's kit carries one unit, in the support only (25 % of the
/// bots in tiers with a fourth support pocket, which excludes level 6).
///
/// The roles' shares of a team ([`BotRole::share`]) are flanker 30 %, rusher 30 %, support 25 %, camper 15 %.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitFrags {
    /// The owner's kit as it is: the support carries one frag.
    #[default]
    Off,
    /// The support carries two frags, a full pocket (the pocket size is two): 25 % of the lives carry, 2 units each, 0.50 units a
    /// life against the live players' 0.645.
    SupportTwo,
    /// [`Self::SupportTwo`], and the camper carries one frag in the bandages' pocket (the pocket keeps its place, so the trap's
    /// quick-use rank stays the third): 40 % of the lives carry, 1.63 units each, 0.65 units a life: the live players' 37.5 %,
    /// 1.72 and 0.645.
    SupportAndCamper,
}

impl KitFrags {
    /// Every choice, in the order of [`Self::index`].
    pub const ALL: [Self; 3] = [Self::Off, Self::SupportTwo, Self::SupportAndCamper];

    /// The place of the choice in [`Self::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::Off => 0,
            Self::SupportTwo => 1,
            Self::SupportAndCamper => 2,
        }
    }

    /// The frags a bot of `role` carries with this choice, by the owner's kit, never more than its pocket holds
    /// ([`frag_units_in_a_pocket`]: an RGD-5 takes two units of a pocket since 2026-11-05, the owner's rule, so the
    /// support's "two" is one).
    pub fn units(self, role: BotRole) -> u32 {
        let asked = match (self, role) {
            (Self::Off, BotRole::Support) | (Self::SupportAndCamper, BotRole::Camper) => 1,
            (Self::SupportTwo | Self::SupportAndCamper, BotRole::Support) => 2,
            _ => 0,
        };
        asked.min(frag_units_in_a_pocket())
    }

    /// `items` (a bot's pieces of the owner's kit, its pockets among them) of `role` with this choice's frags: the support's
    /// frag pocket holds [`Self::units`], and the camper's bandages give their pocket to its frag. Only legal items: a frag is
    /// a grenade of at most a pocket's size (two), in a pocket the armour opened, one item to a pocket.
    pub fn apply(self, role: BotRole, mut items: Vec<BotKitItem>) -> Vec<BotKitItem> {
        let units = self.units(role);
        if units == 0 || self == Self::Off {
            return items;
        }
        let in_pocket = |item: &BotKitItem| POCKET_SLOTS.contains(&item.slot);
        let frag = items.iter().position(|item| in_pocket(item) && item.name == BOT_GRENADE.name);
        match (role, frag) {
            (_, Some(at)) => items[at].count = units,
            (BotRole::Camper, None) => {
                if let Some(at) = items.iter().position(|item| in_pocket(item) && item.name == BOT_BANDAGES.name) {
                    items[at] = BotKitItem {
                        slot: items[at].slot,
                        count: units,
                        ..BOT_GRENADE
                    };
                }
            }
            _ => {}
        }
        items
    }
}

/// The frags ([`BOT_GRENADE`]) one of the bots' pockets holds: the player's pocket size
/// (`pocket_slot_size`, the bots' kits open no larger) by the frag's share of a pocket ([`pocket_share`]).
pub fn frag_units_in_a_pocket() -> u32 {
    let size = item_params::player().pocket_slot_size.min(MAX_POCKET_UNITS);
    Dictionary::shared()
        .item_named(BOT_GRENADE.name)
        .map_or(BOT_GRENADE.count, |row| pocket_share(row.dict_id).units_in(size))
}

/// Where a kit's smoke went ([`KitSmoke::place`]), for the kit census.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SmokePlace {
    /// A pocket no other item had, after every grenade pocket.
    Free { slot: u8 },
    /// The radio's place: the radio left and the pockets after it moved up one.
    Radio { slot: u8 },
    /// No smoke: the kit has no free pocket after its grenades and (with [`KitSmoke::RadioPlace`]) no radio; nothing
    /// else gives its pocket.
    Refused,
}

impl KitSmoke {
    /// Every choice, in the order of [`Self::index`].
    pub const ALL: [Self; 3] = [Self::Off, Self::FreePocket, Self::RadioPlace];

    /// The place of the choice in [`Self::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::Off => 0,
            Self::FreePocket => 1,
            Self::RadioPlace => 2,
        }
    }

    /// `items` (a kit's pieces, its pockets among them) with the smoke placed, when its armour opens `open` pockets,
    /// and where it went (`None` for [`KitSmoke::Off`]).
    ///
    /// Last, after every grenade pocket, because the throw key ([`GRENADE_BIT`]) throws from the first pocket with any
    /// grenade, frag or smoke (0x2FE8B0, PROVEN): a smoke before a frag would be thrown in its place. The smoke is
    /// thrown by its own quick-use key. In a free pocket it moves no other pocket's quick-use key; in the radio's
    /// place only the pockets after the radio move up one (the old kit's frag, which goes by the throw key).
    pub fn place(self, mut items: Vec<BotKitItem>, open: u32) -> (Vec<BotKitItem>, Option<SmokePlace>) {
        if self == Self::Off {
            return (items, None);
        }
        let in_pocket = |item: &BotKitItem| POCKET_SLOTS.contains(&item.slot);
        let last_grenade = items
            .iter()
            .filter(|item| in_pocket(item) && is_grenade(item.name))
            .map(|item| item.slot)
            .max();
        let open = &POCKET_SLOTS[..(open as usize).min(POCKET_SLOTS.len())];
        let free = open.iter().copied().find(|&slot| {
            last_grenade.is_none_or(|grenade| slot > grenade) && !items.iter().any(|item| item.slot == slot)
        });
        if let Some(slot) = free {
            items.push(BotKitItem { slot, ..BOT_SMOKE });
            return (items, Some(SmokePlace::Free { slot }));
        }
        if self == Self::FreePocket {
            return (items, Some(SmokePlace::Refused));
        }
        let Some(radio) = items.iter().position(|item| item.name == BOT_RADIO.name && in_pocket(item)) else {
            return (items, Some(SmokePlace::Refused));
        };
        items.remove(radio);
        // The pockets in their order, again from the first, then the smoke.
        let mut pockets: Vec<usize> = (0..items.len()).filter(|&i| in_pocket(&items[i])).collect();
        pockets.sort_by_key(|&i| items[i].slot);
        for (n, &i) in pockets.iter().enumerate() {
            items[i].slot = POCKET_SLOTS[n];
        }
        let slot = POCKET_SLOTS[pockets.len()];
        items.push(BotKitItem { slot, ..BOT_SMOKE });
        (items, Some(SmokePlace::Radio { slot }))
    }
}

/// Whether the dictionary item `name` is a grenade (`item_params` kind `grenade`: the frag `rgd-5`, the smoke `rdg-m`).
fn is_grenade(name: &str) -> bool {
    Dictionary::shared()
        .item_named(name)
        .and_then(|item| item_params::item_params(item.dict_id))
        .is_some_and(|params| params.kind == "grenade")
}

/// What a bot's pockets are built with: the stacks' storage and the smoke. A team's bot tuning (`kit`) says it; the
/// match registry and the bench build every bot's kits with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BotPocketKit {
    pub store: PocketStore,
    pub smoke: KitSmoke,
    pub frags: KitFrags,
    pub medkit: KitMedkit,
}

impl BotPocketKit {
    /// The kits that differ, for a cache's slot ([`Self::index`]).
    pub const COUNT: usize = PocketStore::ALL.len() * KitSmoke::ALL.len() * KitFrags::ALL.len() * KitMedkit::ALL.len();

    /// The `store` with no smoke: the kit before the smoke.
    pub const fn stored(store: PocketStore) -> Self {
        Self {
            store,
            smoke: KitSmoke::Off,
            frags: KitFrags::Off,
            medkit: KitMedkit::Medikit,
        }
    }

    /// The place of the kit among [`Self::COUNT`].
    pub const fn index(self) -> usize {
        ((self.store.index() * KitSmoke::ALL.len() + self.smoke.index()) * KitFrags::ALL.len() + self.frags.index())
            * KitMedkit::ALL.len()
            + self.medkit.index()
    }
}

/// The medkit in a bot's first pocket (the owner's kit, [`new_kit`]; the old kit keeps the Medikit). Every medkit of the
/// game data waits the same 2 s before it heals and differs in how long it then heals (`scripts/content-edit/medicines.tsv`,
/// `use_s` and `active_s`): the Medikit 3 s (body 1.0, done 5 s after the press), the military medkit 1 s (body 0.6, done
/// at 3 s). A ranged hit that takes health stops every healing drug in use (patch 84), and the bots press on the move
/// about 1-2 s after a hit, so the shorter course is the one more often finished (A311).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitMedkit {
    /// The Medikit in every tier, as the owner's kit of 2026-10-26 had it.
    #[default]
    Medikit,
    /// The military medkit in every tier. Its item level is 6 and the lowest tier's kits are of levels 4-5: the owner,
    /// 2026-11-07, "yes low tier can carry it".
    Military,
}

impl KitMedkit {
    /// Every choice, in the order of [`Self::index`].
    pub const ALL: [Self; 2] = [Self::Medikit, Self::Military];

    /// The place of the choice in [`Self::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::Medikit => 0,
            Self::Military => 1,
        }
    }

    /// The medkit item a bot carries with this choice: the Medikit where the game data in use has no military medkit
    /// (0.26g's own archive, the tests' data, has none: the item came with a content patch, as the live data has it).
    pub fn item(self) -> BotKitItem {
        let has_military = || Dictionary::shared().item_named(BOT_MILITARY_MEDKIT_NAME).is_some();
        match self {
            Self::Military if has_military() => BotKitItem {
                name: BOT_MILITARY_MEDKIT_NAME,
                ..BOT_MEDKIT
            },
            _ => BOT_MEDKIT,
        }
    }

    /// `items` (a kit's pieces, its pockets among them) with this choice's medkit in the Medikit's pocket: same pocket,
    /// count and quick-use key, so no other item moves.
    pub fn apply(self, mut items: Vec<BotKitItem>) -> Vec<BotKitItem> {
        let wanted = self.item();
        if wanted.name == BOT_MEDKIT.name {
            return items;
        }
        for item in items
            .iter_mut()
            .filter(|item| POCKET_SLOTS.contains(&item.slot) && item.name == BOT_MEDKIT.name)
        {
            item.name = wanted.name;
        }
        items
    }
}

/// The military medkit (`military_medkit`, dictionary 390, item level 6, 40 silver; waits 2 s, heals body 0.6, head
/// 0.24, the limbs in full and pain 0.5 over 1 s, mends limb injuries, 0.3 kg: `scripts/content-edit/medicines.tsv`,
/// `items.tsv`).
pub const BOT_MILITARY_MEDKIT_NAME: &str = "military_medkit";

/// One smoke grenade (`rdg-m`, `grenade`, item level 6; no damage, a cloud: `match-server` `bots/smoke.rs`), placed by
/// [`KitSmoke::place`] (the slot here is a stand-in), thrown with its quick-use key (the kit's filled pockets counted,
/// `bots/pockets.rs` `quick_use_of`). One: a smoke a life, the store refills it ([`PocketStore::PerLife`]).
pub const BOT_SMOKE: BotKitItem = kit_item("rdg-m", 18, 1, None);

/// Two medkits ("Medikit", `st_base_medkit_name`; `drugs`, heals 1, item
/// level 3, 20 silver) in the first pocket: quick use 1, as the first
/// filled slot of [`QUICK_USE_ORDER`]. One in the small pockets
/// of level 6 and two elsewhere (one pocket an item type, `one-pocket-a-type.md`).
pub const BOT_MEDKIT: BotKitItem = kit_item("medkit", 13, 2, Some(QUICK_USE_FIRST_BIT));

/// The radio (`respawn_booster`, "Radio", `st_respawn_booster_name`; a
/// `booster` of item level 0, 1,500 silver, `fills_whole_pocket`): its
/// default modification 1220 is `respawn_time_modifier` -0.2 (type 1).
/// In the second pocket. **It works by being carried; no key.** PROVEN in
/// the client: a `survarium::booster` (vtable 0xA1CA34, constructor
/// 0x33F690) makes a modifier entry for each non-zero one of its 68
/// parameters; at every spawn the player's modifier lists are cleared
/// (`base_player::respawn` 0x2DACE4) and the inventory fill (0x2FCB70,
/// called at 0x2DADBB) calls slot 14 of each item in the 23 slots
/// (0x2FD1A5), which for a booster (0x33F960 → 0x33F990) adds those
/// entries to the kit's lists. At a death the respawn rule (0x316AA0)
/// sets the delay to `respawn_time × max(0, 1 + modifier 60)` through the
/// getter 0x2D5AE0, which sums the lists: 8 s × 0.8 = 6.4 s in Team
/// Deathmatch, 10 s × 0.8 = 8 s in the battery modes
/// (`docs/notes/battery_respawn.md`), then up to the 50 ms grid. That
/// the -0.2 of the default modification reaches the booster's
/// parameters is PROVEN: every kit item's default modifications on
/// modifier 60 sum (`item_config_cook` 0x2F1750, the data's
/// `modifications.options`; 102,149 of 102,159 deaths' respawns fit).
pub const BOT_RADIO: BotKitItem = kit_item("respawn_booster", 14, 1, None);

/// One RGD-5 frag grenade (`rgd-5`, `grenade`, item level 3, 30 silver;
/// the other grenade, `rdg-m`, is smoke at level 6) in the third pocket,
/// thrown with [`GRENADE_BIT`]: it takes two units of a pocket, and the
/// bots' pockets hold two. After the medkit, so the medkit's
/// quick-use key does not depend on whether a grenade or the radio counts
/// for quick use.
pub const BOT_GRENADE: BotKitItem = kit_item("rgd-5", 15, 1, Some(GRENADE_BIT));

/// Two bandages (`bandages`, `drugs`, item level 1, 0.1 kg; with the
/// rev 32 patch of `resources.db` one gives pain +0.35, body +0.35, head
/// +0.14 and full limbs, which the medkit does not: it gives no pain) in
/// the second pocket of [`bot_pockets`]: quick use 2, the second filled
/// pocket that is no booster ([`QUICK_USE_ORDER`]). The bandages do
/// nothing until the bot's fighting uses their key.
pub const BOT_BANDAGES: BotKitItem = kit_item("bandages", 14, 2, Some(QUICK_USE_FIRST_BIT + 1));

/// Two bear traps (`base_trap`, `trap`, item level 1, 20 silver, 0.8 kg;
/// `docs/notes/bear_traps.md`) in the third pocket of [`bot_pockets`], for
/// the roles that place them ([`BotRole::carries_traps`]). A trap is placed
/// on the **release** of its quick-use bit (a one-tick pulse is one), and
/// the bit is `QUICK_USE_FIRST_BIT` + (its rank among the kit's filled
/// pockets, boosters not counted) - 1: the medkit is 1, the bandages 2, so
/// the trap is **3** (PROVEN on 519 placements of the live recordings, no
/// exception; the test below derives it with the rule).
pub const BOT_TRAP: BotKitItem = kit_item("base_trap", 15, 2, Some(QUICK_USE_FIRST_BIT + 2));

/// An environment switch of the owner's choices that is **on unless the environment says off** (owner, 2026-10-26: "make them
/// ON as code defaults so missing env var will not cause regression"): `0`, `off` or `false` is off; unset, empty, `1`, `on`,
/// `true` is on; any other word is on, said in the log (a typo must not switch the owner's kit off).
pub fn on_unless_off(name: &str, value: Option<&str>) -> bool {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("" | "1" | "on" | "true") => true,
        Some("0" | "off" | "false") => false,
        Some(other) => {
            log::error!("{name} is `{other}`; it is 0/off/false or 1/on/true. Using ON");
            true
        }
    }
}

/// The two environment switches of the owner's choices as this process has them. With the `test-support` feature (the tests of
/// this crate and the dev-dependency of the match server) a thread may see others ([`KitSwitches::scope`]): the tests of the old
/// kit's rules, and of the kit's own, run in one process whatever its environment says. Without it the environment is the only
/// owner of the two values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitSwitches {
    pub kit: bool,
    pub upgrades: bool,
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static SCOPED: std::cell::Cell<Option<KitSwitches>> = const { std::cell::Cell::new(None) };
}

/// The switches a test set on this thread ([`KitSwitches::scope`]); none in a build without the `test-support` feature.
fn scoped() -> Option<KitSwitches> {
    #[cfg(any(test, feature = "test-support"))]
    return SCOPED.get();
    #[cfg(not(any(test, feature = "test-support")))]
    None
}

/// What [`KitSwitches::scope`] restores when it is dropped.
#[cfg(any(test, feature = "test-support"))]
#[must_use = "the switches are the scope's only while it is held"]
pub struct KitScope(Option<KitSwitches>);

#[cfg(any(test, feature = "test-support"))]
impl Drop for KitScope {
    fn drop(&mut self) {
        SCOPED.set(self.0);
    }
}

impl KitSwitches {
    /// Both off: the kit, the gear and the skills the bots had before the owner's choices.
    pub const OFF: Self = Self { kit: false, upgrades: false };
    /// Both on: the defaults.
    pub const ON: Self = Self { kit: true, upgrades: true };

    /// The switches this thread sees now: a scope's, else the process's (the environment's).
    pub fn current() -> Self {
        scoped().unwrap_or_else(|| Self { kit: process_kit(), upgrades: process_upgrades() })
    }

    /// The slot of a cache of what the switches decide.
    pub fn slot(self) -> usize {
        usize::from(self.kit) * 2 + usize::from(self.upgrades)
    }

    /// The count of [`Self::slot`]s.
    pub const SLOTS: usize = 4;

    /// These switches on this thread until the scope is dropped.
    #[cfg(any(test, feature = "test-support"))]
    pub fn scope(self) -> KitScope {
        KitScope(SCOPED.replace(Some(self)))
    }
}

/// Whether the bots carry the owner's kit of 2026-10-26 (bandages and
/// traps in the pockets, the gear that opens a fourth, the extra ammo bag
/// of skill 109, the frags and the trap placement): **on unless
/// `SRP_BOT_KIT` is `0`, `off` or `false`** ([`on_unless_off`]); off:
/// [`BOT_POCKETS`], the old gear and skills. Read once.
pub fn new_kit() -> bool {
    scoped().map_or_else(process_kit, |switches| switches.kit)
}

fn process_kit() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = on_unless_off("SRP_BOT_KIT", std::env::var("SRP_BOT_KIT").ok().as_deref());
        // Said once, when it is read: the logs show what the environment gave (this is read once per process).
        log::info!("SRP_BOT_KIT is {}", if on { "ON" } else { "OFF" });
        on
    })
}

/// Pocket order before the owner's kit. Both orders are limited by
/// the outfit's pocket count and size in [`bot_pockets`].
pub const BOT_POCKETS: [BotKitItem; 3] = [BOT_MEDKIT, BOT_RADIO, BOT_GRENADE];

/// Whether the bots' armour carries [`BOT_UPGRADES`]: **on unless
/// `SRP_BOT_UPGRADES` is `0`, `off` or `false`** ([`on_unless_off`]); off:
/// the plain armour. Read once.
pub fn upgrades_on() -> bool {
    scoped().map_or_else(process_upgrades, |switches| switches.upgrades)
}

fn process_upgrades() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = on_unless_off("SRP_BOT_UPGRADES", std::env::var("SRP_BOT_UPGRADES").ok().as_deref());
        // Said once, when it is read: the logs show what the environment gave (this is read once per process).
        log::info!("SRP_BOT_UPGRADES is {}", if on { "ON" } else { "OFF" });
        on
    })
}

/// The upgrades on the pieces the bots wear: `(tier, role, profile slot,
/// modification ids)`, the owner's SAFE SET of 2026-10-26: weight (type 18,
/// `1060 + strength`), carry capacity (type 24, `1120 + s`: the kilograms the data gives, fewer since revision 75),
/// movement speed (type 23, `1110 + s`: +1 to +5 %) and stamina spent
/// (type 28, `1160 + s`: -2 to -10 %), never an aim time, a range or a
/// bolt's chamber time (a mod's strength `s` is 0 to 4; since 2026-12-04 a
/// kind rolls three, `retired_rolls::REMOVED`: the -8 % weight 1061 became
/// 1062, -10 %, and 1112 and 1122 the rows of their value, 1113 and 1123). The bots of the
/// match server read the speed and the carry from the profile
/// ([`super::bot_skills::item_added`]); the clients apply every one.
///
/// **What a bot has follows what the players of its tier have** (402 live
/// matches, mean strength of the upgrade where a piece has it): movement
/// speed on 4 / 6 / 12 % of the pieces (strength 1.8 / 2.7 / 2.7), gear
/// weight on 6 / 10 / 15 % (0.8 / 1.6 / 1.8), carry on 4 / 3 / 6 % (1.9 /
/// 1.5 / 2.2), stamina spent on 2 / 4 / 6 %. At level 6 both outfits take
/// one weight reduction on the torso. In the other tiers, one upgrade
/// at 4-5 and two at 9-10 and 13-15. The lighter roles (flanker, rusher) take speed (the
/// torso) and stamina (the boots), the heavier (support, camper) carry (the
/// legs) and weight (the torso), which gives back some of what their kit
/// weighs. The slots, not the pieces, so that a swap of a piece for
/// another that takes them keeps the row (the test checks every one fits).
pub const BOT_UPGRADES: [(BotTier, BotRole, u8, &[u32]); 24] = [
    (BotTier::Low, BotRole::Flanker, 2, &[1113]),
    (BotTier::Low, BotRole::Rusher, 2, &[1113]),
    (BotTier::Low, BotRole::Support, 2, &[1062]),
    (BotTier::Low, BotRole::Camper, 2, &[1062]),
    (BotTier::Six, BotRole::Flanker, 2, &[1062]),
    (BotTier::Six, BotRole::Rusher, 2, &[1062]),
    (BotTier::Six, BotRole::Support, 2, &[1062]),
    (BotTier::Six, BotRole::Camper, 2, &[1062]),
    (BotTier::Mid, BotRole::Flanker, 2, &[1113]),
    (BotTier::Mid, BotRole::Flanker, 6, &[1162]),
    (BotTier::Mid, BotRole::Rusher, 2, &[1113]),
    (BotTier::Mid, BotRole::Rusher, 6, &[1162]),
    (BotTier::Mid, BotRole::Support, 2, &[1062]),
    (BotTier::Mid, BotRole::Support, 4, &[1121]),
    (BotTier::Mid, BotRole::Camper, 2, &[1062]),
    (BotTier::Mid, BotRole::Camper, 4, &[1121]),
    (BotTier::High, BotRole::Flanker, 2, &[1113]),
    (BotTier::High, BotRole::Flanker, 6, &[1162]),
    (BotTier::High, BotRole::Rusher, 2, &[1113]),
    (BotTier::High, BotRole::Rusher, 6, &[1162]),
    (BotTier::High, BotRole::Support, 2, &[1062]),
    (BotTier::High, BotRole::Support, 4, &[1123]),
    (BotTier::High, BotRole::Camper, 2, &[1062]),
    (BotTier::High, BotRole::Camper, 4, &[1123]),
];

/// What the bots wear besides [`BOT_UPGRADES`] that the bots' own numbers follow
/// (`match-server` `bots::guns`): the weapon's and the gloves', `(tier, role,
/// profile slot, modification ids)`, the owner's decisions of 2026-10-27.
/// Nothing at 4-5. At 9-10 the rusher and the flanker, who lose the most time
/// to reloads, reload 10 % faster (type 5, `2042`) and the support and the
/// camper carry a weapon 10 % lighter (type 7, `2062`; 8 %, `2061`, until the
/// three grades of 2026-12-04). At 13-15 the rusher and
/// the flanker reload 12 % faster (`2043`) and wear gloves that add 10 % to
/// the reload speed (type 26, `1142`), the support and the camper a weapon 10 %
/// lighter (`2062`). Each is a strength that humans of the tier carry
/// (`fact-weapon-mods.md` §3: reload level 3-4 on 63 % / 50 % of those who
/// have the type, 17.7 % of lives at 13-15 with gloves). Slot 7 is weapon 1,
/// slot 5 the gloves; the same switch as the armour's ([`upgrades_on`]).
pub const BOT_WEAPON_UPGRADES: [(BotTier, BotRole, u8, &[u32]); 10] = [
    (BotTier::Mid, BotRole::Flanker, 7, &[2042]),
    (BotTier::Mid, BotRole::Rusher, 7, &[2042]),
    (BotTier::Mid, BotRole::Support, 7, &[2062]),
    (BotTier::Mid, BotRole::Camper, 7, &[2062]),
    (BotTier::High, BotRole::Flanker, 7, &[2043]),
    (BotTier::High, BotRole::Flanker, 5, &[1142]),
    (BotTier::High, BotRole::Rusher, 7, &[2043]),
    (BotTier::High, BotRole::Rusher, 5, &[1142]),
    (BotTier::High, BotRole::Support, 7, &[2062]),
    (BotTier::High, BotRole::Camper, 7, &[2062]),
];

/// The modifications a bot of `role` in `tier` wears on the piece in
/// `slot` ([`BOT_UPGRADES`], [`BOT_WEAPON_UPGRADES`]) when they are `on`, else
/// none.
pub fn bot_upgrades_with(tier: BotTier, role: BotRole, slot: u8, on: bool) -> &'static [u32] {
    if !on {
        return &[];
    }
    BOT_UPGRADES
        .iter()
        .chain(BOT_WEAPON_UPGRADES.iter())
        .find(|&&(of_tier, of_role, of_slot, _)| (of_tier, of_role, of_slot) == (tier, role, slot))
        .map_or(&[], |&(.., mods)| mods)
}

/// What a role wears in a tier besides [`BOT_POCKETS`]: weapon 1, the
/// ammo it fires (as many rounds as the kit's ammo bags hold:
/// [`ammo_max`]) and the armour, by profile slot (0 helmet, 1 mask,
/// 2 torso, 3 back, 4 legs, 5 gloves, 6 boots). **The tier tables
/// ([`TIER_4_5`], [`TIER_6`], [`TIER_9_10`], [`TIER_13_15`]) are the one place to
/// change a bot's weapon or armour**; the tests check every kit made of
/// them (the slots, the tier's levels, the ammo fits the weapon, the
/// pockets, the carry limit, distinct ammo across each bot's kits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleGear {
    pub weapon: &'static str,
    pub ammo: &'static str,
    pub armour: &'static [(u8, &'static str)],
}

impl RoleGear {
    /// Whether the game data in use has every item of it: a kit of an item
    /// the data lacks cannot be made ([`RusherKit::worn_in`]).
    pub fn in_data(&self) -> bool {
        let dictionary = Dictionary::shared();
        [self.weapon, self.ammo]
            .into_iter()
            .chain(self.armour.iter().map(|&(_, name)| name))
            .all(|name| {
                dictionary
                    .item_named(name)
                    .is_some_and(|item| item_params::item_params(item.dict_id).is_some())
            })
    }
}

/// A tier's [`RoleGear`] of each role.
///
/// The rusher is a choice ([`RusherKit`]): `rusher` is the table as it was
/// ([`RusherKit::Control`], what a bot wears unless the operator says
/// otherwise), `rusher_options` the other kits of a tier that has them (the
/// lowest has none: its one table is [`RusherKit::Control`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TierGear {
    pub flanker: RoleGear,
    pub support: RoleGear,
    pub rusher: RoleGear,
    pub rusher_options: &'static [(RusherKit, RoleGear)],
    pub camper: RoleGear,
}

impl TierGear {
    /// The role's gear, the rusher's being the old table ([`RusherKit::Control`]).
    pub fn of(&self, role: BotRole) -> &RoleGear {
        match role {
            BotRole::Flanker => &self.flanker,
            BotRole::Support => &self.support,
            BotRole::Rusher => &self.rusher,
            BotRole::Camper => &self.camper,
        }
    }

    /// The gear of the tier's rusher when it wears `kit`; the old table's
    /// ([`RusherKit::Control`]) for one the tier has no table of.
    pub fn rusher_gear(&self, kit: RusherKit) -> &RoleGear {
        self.rusher_options
            .iter()
            .find(|(each, _)| *each == kit)
            .map_or(&self.rusher, |(_, gear)| gear)
    }

    /// The role's gear when the tier's rusher wears `kit`.
    pub fn of_kit(&self, role: BotRole, kit: RusherKit) -> &RoleGear {
        match role {
            BotRole::Rusher => self.rusher_gear(kit),
            _ => self.of(role),
        }
    }
}

/// What the rusher of the higher tiers wears. The bots' shotgun lost fights
/// (a K/D of 0.52 at 13-15 and 0.55 at 9-10, against 1.08 to 1.48 for the
/// other roles) and no player of kit level 9-10 carries one, so the rusher
/// can wear an SMG of its tier ([`TIER_9_10`], [`TIER_13_15`]); the kits are
/// the arms to bench it with. The default is the old table
/// ([`RusherKit::Control`]) until a bench train turns another on.
/// Chosen where the profiles are made ([`RusherKits`]), so what a bot
/// carries is what the match server's bot fires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RusherKit {
    /// The tier's SMG with its helmet: `fn_p90` at 13-15, `sr2m` at 9-10.
    Smg,
    /// The other SMG: `kriss_vector` at 13-15, `ump45` at 9-10.
    Alt,
    /// The SPAS-12 with the SMG kit's helmet, firing slugs.
    Slug,
    /// The SPAS-12 with buckshot, with the SMG kit's helmet.
    Helmet,
    /// The table as it was: the SPAS-12 with buckshot and the old helmet
    /// (`edge_helmet_3` at 9-10, none at 13-15). The default: the other kits
    /// are switched on by the setting once a bench train has chosen them.
    #[default]
    Control,
    /// [A267] Bench only ([`Self::bench_only`]): the tier's machine gun, `rpd` at 9-10 and `rpk` at 13-15, with the SMG
    /// kit's helmet, so the aim's calibration has a machine gun's shots (no tier's kit carries one). The lobby refuses it.
    Mg,
    /// [A267] Bench only: a pistol, `fort_17` at 9-10 and `aps` at 13-15, with the SMG kit's helmet, for the pistols'
    /// calibration (no tier's kit gives a bot a pistol to fire). The lobby refuses it.
    Pistol,
}

impl RusherKit {
    pub const ALL: [RusherKit; 7] = [
        RusherKit::Smg,
        RusherKit::Alt,
        RusherKit::Slug,
        RusherKit::Helmet,
        RusherKit::Control,
        RusherKit::Mg,
        RusherKit::Pistol,
    ];

    /// The word of the settings (`SRP_PVB_RUSHER_KIT`, `SRP_BENCH_RUSHER`).
    pub fn name(self) -> &'static str {
        match self {
            RusherKit::Smg => "smg",
            RusherKit::Alt => "alt",
            RusherKit::Slug => "slug",
            RusherKit::Helmet => "helmet",
            RusherKit::Control => "control",
            RusherKit::Mg => "mg",
            RusherKit::Pistol => "pistol",
        }
    }

    /// [A267] A kit only the bench wears (`SRP_BENCH_RUSHER`): the lobby refuses it (`SRP_PVB_RUSHER_KIT`).
    pub fn bench_only(self) -> bool {
        matches!(self, RusherKit::Mg | RusherKit::Pistol)
    }

    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kit| kit.name() == word)
    }

    /// The kit a rusher of `tier` wears when this is chosen: this one if the
    /// game data in use has every item of it, else [`RusherKit::Control`],
    /// the table every data has (the repo's test data lacks `fn_p90` and
    /// `kriss_vector`: the 0.29a3 weapons come with the live patches, and the
    /// first use says so in the log). The lowest tier has only that table.
    pub fn worn_in(self, tier: BotTier) -> RusherKit {
        let gear = tier.gear();
        if self == RusherKit::Control || gear.rusher_options.is_empty() {
            return RusherKit::Control;
        }
        if gear.rusher_gear(self).in_data() {
            return self;
        }
        static WARNED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let bit = 1_u32 << (tier as u32 * RusherKit::ALL.len() as u32 + self as u32);
        if WARNED.fetch_or(bit, std::sync::atomic::Ordering::Relaxed) & bit == 0 {
            log::warn!(
                "The {tier} rusher's `{}` kit has an item the game data lacks; the rusher wears \
                 the old table",
                self.name()
            );
        }
        RusherKit::Control
    }
}

/// The rusher kit of each tier that has a choice: the setting of the lobby
/// (`SRP_PVB_RUSHER_KIT`) and of the real-map bench (`SRP_BENCH_RUSHER`),
/// `control` (the old table) for both tiers unless given: the switch is off
/// by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RusherKits {
    pub mid: RusherKit,
    pub high: RusherKit,
    /// Whether the bots wear the top players' respirator ([`Masks`]; `SRP_PVB_MASKS`, `SRP_BENCH_MASKS`).
    pub masks: Masks,
}

/// A respirator or mask a bot wears in the mask slot of its kit (profile slot 1): an item of the game data by
/// name. Made only from the tier's ([`BotTier::top_mask`]) by [`Masks::mask_of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mask(pub &'static str);

/// Whether the bots wear the respirator the top players of their tier wear ([`BotTier::top_mask`]). Off by
/// default: the kits are the tables' as they were.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Masks {
    #[default]
    Off,
    TopPlayers,
}

impl Masks {
    /// The word of the settings: `off`, or `top` (the top players').
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "off" | "0" => Ok(Masks::Off),
            "top" | "on" | "1" => Ok(Masks::TopPlayers),
            other => Err(format!("`{other}` is no mask setting: off, top")),
        }
    }

    /// What a bot of `tier` wears in the mask slot with this setting in the game data in use.
    pub fn bot_mask(self, tier: BotTier) -> BotMask {
        match self.mask_of(tier) {
            Some(_) => BotMask::TiersTop,
            None => BotMask::Table,
        }
    }

    /// The mask a bot of `tier` wears with this setting in the game data in use: the tier's, if it has one
    /// and the data has the item.
    pub fn mask_of(self, tier: BotTier) -> Option<Mask> {
        let mask = match self {
            Masks::Off => return None,
            Masks::TopPlayers => tier.top_mask()?,
        };
        if Dictionary::shared().item_named(mask.0).is_some() {
            return Some(mask);
        }
        static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            log::warn!("The {tier} bots' mask `{}` is not in the game data; they wear none", mask.0);
        }
        None
    }
}

/// Which piece a bot wears in the mask slot of its kit (profile slot 1): the tier table's own, or the respirator the
/// top players of its tier wear ([`BotTier::top_mask`], by name where the armour is built, [`BotEquipment::worn_mask`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BotMask {
    #[default]
    Table,
    TiersTop,
}

impl BotMask {
    /// In the order of the discriminants.
    pub const ALL: [BotMask; 2] = [BotMask::Table, BotMask::TiersTop];
}

impl RusherKits {
    /// What the lobby gives the bots unless its environment says otherwise (the bench's ON arm, `SWITCH-LEDGER` §1, the
    /// owner's choice): the `alt` SMG at 9-10, the `smg` at 13-15, the top players' respirator.
    pub const fn owners() -> Self {
        Self {
            mid: RusherKit::Alt,
            high: RusherKit::Smg,
            masks: Masks::TopPlayers,
        }
    }

    /// The same kit in both tiers.
    pub fn both(kit: RusherKit) -> Self {
        Self {
            mid: kit,
            high: kit,
            masks: Masks::default(),
        }
    }

    /// `kit` (both tiers) or `9-10=kit,13-15=kit` (a tier left out keeps
    /// the default).
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let kit = |word: &str| {
            RusherKit::parse(word.trim()).ok_or_else(|| {
                format!(
                    "`{word}` is no rusher kit: {}",
                    RusherKit::ALL.map(RusherKit::name).join(", ")
                )
            })
        };
        if !text.contains('=') {
            return kit(text).map(Self::both);
        }
        let mut kits = Self::default();
        for pair in text.split(',') {
            let (tier, word) = pair
                .split_once('=')
                .ok_or_else(|| format!("`{pair}`: tier=kit"))?;
            match tier.trim() {
                "9-10" => kits.mid = kit(word)?,
                "13-15" => kits.high = kit(word)?,
                other => return Err(format!("`{other}` is no tier with a choice: 9-10, 13-15")),
            }
        }
        Ok(kits)
    }

    /// The choice for `tier`: the lowest has none (its one table is
    /// [`RusherKit::Control`]).
    pub fn of(self, tier: BotTier) -> RusherKit {
        match tier {
            BotTier::Low | BotTier::Six => RusherKit::Control,
            BotTier::Mid => self.mid,
            BotTier::High => self.high,
        }
    }

    /// The kit the rusher of `tier` wears with this choice and the game
    /// data in use ([`RusherKit::worn_in`]).
    pub fn worn(self, tier: BotTier) -> RusherKit {
        self.of(tier).worn_in(tier)
    }
}

/// What a bot wears besides its role: its tier and the kit that tier's
/// rusher wears ([`bot_equipment_of`] reads both from its profile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BotEquipment {
    pub tier: BotTier,
    pub rusher: RusherKit,
    /// What every role of the tier wears in the mask slot; the tables' own as they were.
    pub mask: BotMask,
}

impl BotEquipment {
    /// `tier` with the kit `kits` makes its rusher wear in the game data in
    /// use.
    pub fn of(tier: BotTier, kits: RusherKits) -> Self {
        Self {
            tier,
            rusher: kits.worn(tier),
            mask: kits.masks.bot_mask(tier),
        }
    }

    /// The respirator this equipment puts in the mask slot in place of the table's piece, if any: the tier's
    /// (a tier without one, the lowest, keeps the table's).
    pub fn worn_mask(self) -> Option<Mask> {
        match self.mask {
            BotMask::Table => None,
            BotMask::TiersTop => self.tier.top_mask(),
        }
    }
}

/// Bots against players of equipment level 0 to 5: items of level 0 to 5,
/// none premium (the bots of 2026-10-16). The backpack `bm_back_1` (level
/// 3, its default modifications 1030 `pocket_slots_modifier` +1 and 1170
/// `pocket_slot_size_modifier` +1) and the trousers `bm_legs_5` (level 4,
/// 1030) are the cheapest pair that opens the two more pockets.
/// The weapons are the top players' picks at these levels (`pvb-tiers.md`).
/// - Flanker: the Vityaz (`vityaz`, SMG, level 4) with its cheapest 9x19
///   (`ammo_9x19p_para`, level 2), light Black Market armour
///   of level 1: `bm_torso_1` (3 kg, an ammo bag more) and `bm_boots_1`.
/// - Support: the AK-74U (`ak_74u`, the lowest of the assault rifle
///   category 8: level 5) with `ammo_5.45x39_7n6m` (level 5); `bm_torso_4`
///   (level 3, 6 kg, a pocket more) and the helmet `bm_helmet_1`.
/// - Rusher: the MP-153 (`mp_153`, semi-automatic shotgun, level 4) with
///   buckshot (`ammo_12mm_buck`, level 1); Scavengers' `scav_torso_1`
///   (level 1, 3 kg, an ammo bag more) and `scav_boots_1`.
/// - Camper: the Remington 700 (`rem_700`, bolt action, the sniper
///   category 13, grade 5) with the standard round (the AP upgrade raises the kit to level 2);
///   `scav_torso_2` (level 3, 6 kg) and `bm_helmet_1`.
pub const TIER_4_5: TierGear = TierGear {
    flanker: RoleGear {
        weapon: "vityaz",
        ammo: "ammo_9x19p_para",
        armour: &[
            (2, "bm_torso_1"),
            (3, "bm_back_1"),
            (4, "bm_legs_5"),
            (6, "bm_boots_1"),
        ],
    },
    support: RoleGear {
        weapon: "ak_74u",
        ammo: "ammo_5.45x39_7n6m",
        armour: &[
            (0, "bm_helmet_1"),
            (2, "bm_torso_4"),
            (3, "bm_back_1"),
            (4, "bm_legs_5"),
        ],
    },
    rusher: RoleGear {
        weapon: "mp_153",
        ammo: "ammo_12mm_buck",
        armour: &[
            (2, "scav_torso_1"),
            (3, "bm_back_1"),
            (4, "bm_legs_5"),
            (6, "scav_boots_1"),
        ],
    },
    rusher_options: &[],
    camper: RoleGear {
        weapon: "rem_700",
        ammo: "ammo_7.62x51",
        armour: &[
            (0, "bm_helmet_1"),
            (2, "scav_torso_2"),
            (3, "bm_back_1"),
            (4, "bm_legs_5"),
        ],
    },
};

/// The level 6 room's 0.21d outfits. The Hunter set with Spiked gloves,
/// and the Renaissance Army outfit with the Scavenger accessories of
/// 0.21d's profile 0 (srp-021d/docs/notes/sprint.md). All seven slots
/// in each use pieces present in 0.21d's item dictionary.
pub const TIER_6: TierGear = {
    const HUNTER: &[(u8, &str)] = &[
        (0, "edge_hunter_helmet_1"),
        (1, "edge_resp_1"),
        (2, "edge_hunter_torso_1"),
        (3, "edge_hunter_back_1"),
        (4, "edge_hunter_legs_1"),
        (5, "bm_gloves_2"),
        (6, "edge_hunter_boots_1"),
    ];
    const ARMY: &[(u8, &str)] = &[
        (0, "ren_helmet_1"),
        (1, "scav_resp_1"),
        (2, "ren_torso_1"),
        (3, "scav_back_1"),
        (4, "ren_legs_1"),
        (5, "scav_gloves_1"),
        (6, "ren_boots_1"),
    ];
    // Rusher and camper never appear together in BotRole::kit_roles.
    // They can share an ammo item without sharing a bot's reserves.
    TierGear {
        flanker: RoleGear { weapon: "kiparis", ammo: "ammo_9x18_makarov", armour: HUNTER },
        support: RoleGear { weapon: "ak_74u", ammo: "ammo_5.45x39_7n6m", armour: ARMY },
        rusher: RoleGear { weapon: "akmn", ammo: "ammo_7.62x39", armour: ARMY },
        rusher_options: &[],
        camper: RoleGear { weapon: "sks", ammo: "ammo_7.62x39", armour: HUNTER },
    }
};

/// The armour of the 9-10 rusher's kits but the old table's: that of
/// [`RusherKit::Control`] with the helmet `ren_helmet_2` (level 9) in place
/// of `edge_helmet_3` (level 8) (the torso of the owner's kit, as the
/// table's: `worn` gives the legacy piece without it).
const RUSHER_ARMOUR_9_10: &[(u8, &str)] = &[
    (0, "ren_helmet_2"),
    (2, "edge_hunter_torso_1"),
    (3, "bm_back_1"),
    (4, "bm_legs_5"),
    (5, "edge_gloves_2"),
    (6, "edge_boots_2"),
];

/// The armour of the 13-15 rusher's kits but the old table's: that of
/// [`RusherKit::Control`] with the helmet `edge_helmet_5` (the backpack of
/// the owner's kit, as the table's).
const RUSHER_ARMOUR_13_15: &[(u8, &str)] = &[
    (0, "edge_helmet_5"),
    (2, "edge_torso_5"),
    (3, "bm_back_1"),
    (4, "ren_legs_5"),
    (5, "edge_gloves_5"),
    (6, "edge_boots_6"),
];

/// The armour of the 13-15 rusher's shotgun kits with the helmet
/// ([`RusherKit::Slug`], [`RusherKit::Helmet`]): [`RUSHER_ARMOUR_13_15`]
/// with the boots `edge_boots_2` (level 9, 1.2 kg, movement speed +2 % in rev 77, was +4 %) in
/// place of `edge_boots_6` (level 15, 1.9 kg). With the owner's kit these
/// two were the only kits under the speed band (0.923 and 0.929 of revision
/// 75's 35 kg); with these boots 0.971 and 0.977. The feet's armour goes
/// from 0.85 to 0.6, their anomalous armour from 0.9 to 0.2
/// (`scripts/content-edit/armor.tsv`); the kit's level from 15 to 14
/// (`edge_torso_5` and the rest).
const RUSHER_SHOTGUN_ARMOUR_13_15: &[(u8, &str)] = &[
    (0, "edge_helmet_5"),
    (2, "edge_torso_5"),
    (3, "bm_back_1"),
    (4, "ren_legs_5"),
    (5, "edge_gloves_5"),
    (6, "edge_boots_2"),
];

/// Bots against players of equipment level 7 to 10: items of level 10 at
/// most, each kit of level 9 or 10 (`matchmaking::kit_level`: its highest
/// item), none premium. The pockets as in [`TIER_4_5`]: `bm_back_1` and a
/// piece with `pocket_slots_modifier` +1 (`ren_torso_3`, `ren_torso_2`
/// or `bm_legs_5`). Of the owner's kit ([`new_kit`]) the rusher's torso
/// (`edge_hunter_torso_1`, level 6, 6 kg) and the support's (`ren_torso_3`,
/// level 8, 6.5 kg) open a fourth pocket each; the other two roles keep
/// three.
/// - Flanker: the PP-2000 with 7N21 to stay at equipment level 2.
///   Older dictionaries only offer 7N31 at that level.
///   Renaissance's `ren_torso_3` (level 8, 6.5 kg, a
///   pocket more) and light Edge pieces of level 8-9.
/// - Support: the AKMN (`akmn`, assault rifle, level 6; the top players'
///   pick at these levels) with `ammo_7.62x39_7n23` (level 9); Renaissance's
///   `ren_torso_3` (level 8, 6.5 kg, a pocket more; Edge's `edge_torso_2`,
///   an ammo bag more, before the owner's kit) and Renaissance's helmet and
///   gloves of level 9.
/// - Rusher ([`RusherKit`]): the table as it was, the SPAS-12 (`spas_12`,
///   level 7) with buckshot (`ammo_12mm_buck`) and `edge_helmet_3`
///   ([`RusherKit::Control`], the default; `edge_hunter_torso_1`, a pocket
///   more, with the owner's kit, `edge_torso_3` before it). The kits a bench
///   train can turn on: the SR-2M (`sr2m`, SMG, level 8, the SMG real players
///   of kit level 6-10 carry most; 20 rounds) with `ammo_9x21` (level 8, 150
///   rounds: three bags of 50), Renaissance's helmet `ren_helmet_2` (level 9,
///   armour 0.4, the strongest that keeps the kit at level 9-10; the armour
///   makes the kit level 9: `edge_boots_2`); `ump45` with `ammo_45acp` (the
///   sweep's pick at this tier); the SPAS-12 with slugs (`ammo_12mm_slug`) or
///   buckshot and the same helmet.
/// - Camper: the SV-98 (`sv_98`, bolt-action sniper rifle, level 9: the
///   only sniper weapon of level 9-10; 10 rounds) with `ammo_7.62x54_7n1`
///   (level 9); Renaissance's pieces of level 8-9.
pub const TIER_9_10: TierGear = TierGear {
    flanker: RoleGear {
        weapon: "pp2000",
        ammo: "ammo_9x19_7n21",
        armour: &[
            (0, "edge_helmet_3"),
            (2, "ren_torso_3"),
            (3, "bm_back_1"),
            (4, "edge_legs_2"),
            (5, "edge_gloves_2"),
            (6, "edge_boots_2"),
        ],
    },
    support: RoleGear {
        weapon: "akmn",
        ammo: "ammo_7.62x39_7n23",
        armour: &[
            (0, "ren_helmet_2"),
            (2, "ren_torso_3"),
            (3, "bm_back_1"),
            (4, "bm_legs_5"),
            (5, "ren_gloves_1"),
            (6, "edge_boots_2"),
        ],
    },
    rusher: RoleGear {
        weapon: "spas_12",
        ammo: "ammo_12mm_buck",
        armour: &[
            (0, "edge_helmet_3"),
            (2, "edge_hunter_torso_1"),
            (3, "bm_back_1"),
            (4, "bm_legs_5"),
            (5, "edge_gloves_2"),
            (6, "edge_boots_2"),
        ],
    },
    rusher_options: &[
        (
            RusherKit::Smg,
            RoleGear {
                weapon: "sr2m",
                ammo: "ammo_9x21",
                armour: RUSHER_ARMOUR_9_10,
            },
        ),
        (
            RusherKit::Alt,
            RoleGear {
                weapon: "ump45",
                ammo: "ammo_45acp",
                armour: RUSHER_ARMOUR_9_10,
            },
        ),
        (
            RusherKit::Slug,
            RoleGear {
                weapon: "spas_12",
                ammo: "ammo_12mm_slug",
                armour: RUSHER_ARMOUR_9_10,
            },
        ),
        (
            RusherKit::Helmet,
            RoleGear {
                weapon: "spas_12",
                ammo: "ammo_12mm_buck",
                armour: RUSHER_ARMOUR_9_10,
            },
        ),
        (
            RusherKit::Mg,
            RoleGear {
                weapon: "rpd",
                ammo: "ammo_7.62x39_m",
                armour: RUSHER_ARMOUR_9_10,
            },
        ),
        (
            RusherKit::Pistol,
            RoleGear {
                weapon: "fort_17",
                ammo: "ammo_9x18_pbm",
                armour: RUSHER_ARMOUR_9_10,
            },
        ),
    ],
    camper: RoleGear {
        weapon: "sv_98",
        ammo: "ammo_7.62x54_7n1",
        armour: &[
            (0, "ren_helmet_2"),
            (1, "ren_mask_2"),
            (2, "ren_torso_3"),
            (3, "bm_back_1"),
            (4, "ren_legs_2"),
            (5, "ren_gloves_1"),
            (6, "edge_boots_2"),
        ],
    },
};

/// Bots against players of equipment level 11 to 15: each kit of level 13
/// to 15, none premium. The pockets: the Black Market backpack `bm_back_1`
/// (level 3, 5 kg, a pocket and `pocket_slot_size_modifier` +1), Edge's
/// torso `edge_torso_5` (level 14, 10 kg, a pocket and an ammo bag more) and
/// Renaissance's trousers `ren_legs_5` (level 14, 1.8 kg, a pocket more):
/// four pockets of two. (Edge's backpack `edge_back_5`, level 14, 4 kg, gave
/// the pocket size only and an artefact slot: three pockets, before the
/// owner's kit.)
/// - Flanker: the SR-3M (`sr3m`, compact assault rifle, level 14; 20
///   rounds, 900 a minute; no SMG is above level 9) with `ammo_sp6`
///   (level 14, the only ammo it fires).
/// - Support: the AK-12 (`ak_12`, assault rifle, level 15) with
///   `ammo_6.5x39` (level 15, the only ammo it fires).
/// - Rusher ([`RusherKit`]): the table as it was, the SPAS-12 (level 7)
///   with buckshot and no helmet ([`RusherKit::Control`], the default). The
///   kits a bench train can turn on: the P90 (`fn_p90`, SMG, level 14; 50
///   rounds) with `ammo_5.7x28` (level 9, the only 5.7x28; 200 rounds: four
///   bags of 50) and the helmet `edge_helmet_5` (level 14, armour 0.5), the
///   lightest armour of the tier otherwise (the sweep's pick at this tier);
///   `kriss_vector` with `ammo_45acp`; the SPAS-12 with slugs or buckshot
///   and the same helmet.
/// - Camper: the VSK-94 (`vsk_94`, the sniper category's marksman rifle,
///   level 14; 20 rounds) with `ammo_sp5` (level 12, the only ammo it
///   fires).
pub const TIER_13_15: TierGear = TierGear {
    flanker: RoleGear {
        weapon: "sr3m",
        ammo: "ammo_sp6",
        armour: &[
            (0, "edge_helmet_4"),
            (2, "edge_torso_5"),
            (3, "bm_back_1"),
            (4, "ren_legs_5"),
            (5, "edge_gloves_5"),
            (6, "edge_boots_6"),
        ],
    },
    support: RoleGear {
        weapon: "ak_12",
        ammo: "ammo_6.5x39",
        armour: &[
            (0, "edge_helmet_5"),
            (1, "ren_mask_5"),
            (2, "edge_torso_5"),
            (3, "bm_back_1"),
            (4, "ren_legs_5"),
            (5, "edge_gloves_5"),
            (6, "edge_boots_5"),
        ],
    },
    rusher: RoleGear {
        weapon: "spas_12",
        ammo: "ammo_12mm_buck",
        armour: &[
            (2, "edge_torso_5"),
            (3, "bm_back_1"),
            (4, "ren_legs_5"),
            (5, "edge_gloves_5"),
            (6, "edge_boots_6"),
        ],
    },
    rusher_options: &[
        (
            RusherKit::Smg,
            RoleGear {
                weapon: "fn_p90",
                ammo: "ammo_5.7x28",
                armour: RUSHER_ARMOUR_13_15,
            },
        ),
        (
            RusherKit::Alt,
            RoleGear {
                weapon: "kriss_vector",
                ammo: "ammo_45acp",
                armour: RUSHER_ARMOUR_13_15,
            },
        ),
        (
            RusherKit::Slug,
            RoleGear {
                weapon: "spas_12",
                ammo: "ammo_12mm_slug",
                armour: RUSHER_SHOTGUN_ARMOUR_13_15,
            },
        ),
        (
            RusherKit::Helmet,
            RoleGear {
                weapon: "spas_12",
                ammo: "ammo_12mm_buck",
                armour: RUSHER_SHOTGUN_ARMOUR_13_15,
            },
        ),
        (
            RusherKit::Mg,
            RoleGear {
                weapon: "rpk",
                ammo: "ammo_5.45x39_7n10",
                armour: RUSHER_ARMOUR_13_15,
            },
        ),
        (
            RusherKit::Pistol,
            RoleGear {
                weapon: "aps",
                ammo: "ammo_9x18_pbm",
                armour: RUSHER_ARMOUR_13_15,
            },
        ),
    ],
    camper: RoleGear {
        weapon: "vsk_94",
        ammo: "ammo_sp5",
        armour: &[
            (0, "edge_helmet_5"),
            (1, "ren_mask_5"),
            (2, "edge_torso_5"),
            (3, "bm_back_1"),
            (4, "ren_legs_5"),
            (5, "edge_gloves_5"),
            (6, "edge_boots_5"),
        ],
    },
};

/// The equipment of the server's bots, picked by the equipment level of
/// the players they play against (`matchmaking::gear_level`, the highest
/// of a match's players: the owner's of 2026-10-23). In the bots'
/// bench settings by its band: `"4-5"`, `"6"`, `"9-10"`, `"13-15"`.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum BotTier {
    /// Players of level 0 to 5: bots of level 4-5 ([`TIER_4_5`]).
    #[default]
    #[serde(rename = "4-5")]
    Low,
    /// The level 6 room and players of level 6 ([`TIER_6`]).
    #[serde(rename = "6")]
    Six,
    /// Players of level 7 to 10: bots of level 9-10 ([`TIER_9_10`]).
    #[serde(rename = "9-10")]
    Mid,
    /// Players of level 11 to 15: bots of level 13-15 ([`TIER_13_15`]).
    #[serde(rename = "13-15")]
    High,
}

impl BotTier {
    // Keep the original three first. A lookup by weapon alone (the
    // reflex's weapon_pierce_of) must still find the 9-10 AKM first.
    pub const ALL: [BotTier; 4] = [Self::Low, Self::Mid, Self::High, Self::Six];

    /// The tier for players whose highest equipment level is `gear`.
    pub fn of_gear(gear: u8) -> Self {
        match gear {
            0..=5 => BotTier::Low,
            6 => BotTier::Six,
            7..=10 => BotTier::Mid,
            _ => BotTier::High,
        }
    }

    /// The equipment levels of its kits (`matchmaking::kit_level`).
    pub fn levels(self) -> std::ops::RangeInclusive<u8> {
        match self {
            BotTier::Low => 4..=5,
            BotTier::Six => 6..=6,
            BotTier::Mid => 9..=10,
            BotTier::High => 13..=15,
        }
    }

    /// Before ammo-levels-1, the PP-2000 had just one choice. Keep the
    /// previous loadout when serving a dictionary from that period.
    fn mid_gear(dictionary: &Dictionary) -> TierGear {
        let mut gear = TIER_9_10;
        let flanker = &mut gear.flanker;
        let pair = dictionary.item_named(flanker.weapon).zip(dictionary.item_named(flanker.ammo));
        if !pair.is_some_and(|(gun, ammo)| dictionary.compatible(gun.dict_id, ammo.dict_id)) {
            flanker.ammo = "ammo_9x19p_7n31";
        }
        gear
    }

    /// Its table.
    pub fn gear(self) -> &'static TierGear {
        static MID: std::sync::OnceLock<TierGear> = std::sync::OnceLock::new();
        match self {
            BotTier::Low => &TIER_4_5,
            BotTier::Six => &TIER_6,
            BotTier::Mid => MID.get_or_init(|| Self::mid_gear(Dictionary::shared())),
            BotTier::High => &TIER_13_15,
        }
    }

    /// The respirator the top players of the tier wear, the one most of them wear (the live recordings of
    /// 2026-10-27, bot-free matches, kits of exactly the tier's levels, `human_masks_by_tier.py`): at 4-5
    /// two in three wear none (the rest `scav_resp_1`), so the lowest tier has none; at 9-10 `ren_mask_3` (22 %
    /// of the kits, 78 % wear some mask); at 13-15 `edge_resp_3` (21 %, 70 %). Face armour against toxic:
    /// 0.50 and 0.65.
    pub fn top_mask(self) -> Option<Mask> {
        match self {
            BotTier::Low | BotTier::Six => None,
            BotTier::Mid => Some(Mask("ren_mask_3")),
            BotTier::High => Some(Mask("edge_resp_3")),
        }
    }

    /// The two lower tiers keep their table's rusher with every setting.
    pub fn rusher_kits(self) -> &'static [RusherKit] {
        match self {
            BotTier::Low | BotTier::Six => &[RusherKit::Control],
            BotTier::Mid | BotTier::High => &RusherKit::ALL,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            BotTier::Low => "4-5",
            BotTier::Six => "6",
            BotTier::Mid => "9-10",
            BotTier::High => "13-15",
        }
    }
}

impl std::fmt::Display for BotTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// A server bot's role: the match server's play personality of the same
/// name (`match-server` `bots::tuning::Personality::defaults`), and the
/// weapon and armour it wears for it in each tier ([`TierGear::of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BotRole {
    Flanker,
    Support,
    Rusher,
    Camper,
}

impl BotRole {
    /// Every role, in the match server's order of its personalities.
    pub const ALL: [BotRole; 4] = [
        BotRole::Flanker,
        BotRole::Support,
        BotRole::Rusher,
        BotRole::Camper,
    ];

    /// Whether this role's kits carry bear traps (flankers, rushers and
    /// campers; the support keeps a grenade, the owner's of 2026-10-26),
    /// when the owner's kit is on ([`new_kit`], off unless set).
    pub fn carries_traps(self) -> bool {
        self != BotRole::Support
    }

    /// The name of the match server's personality.
    pub fn name(self) -> &'static str {
        match self {
            BotRole::Flanker => "flanker",
            BotRole::Support => "support",
            BotRole::Rusher => "rusher",
            BotRole::Camper => "camper",
        }
    }

    /// Its share of the bots (the personality's `share`).
    pub fn share(self) -> f32 {
        match self {
            BotRole::Flanker => 0.30,
            BotRole::Support => 0.25,
            BotRole::Rusher => 0.30,
            BotRole::Camper => 0.15,
        }
    }

    /// The roles whose weapon 1 and ammo its kits carry, its own first
    /// ([`bot_kits`]): each kit another weapon and another ammo, so a kit
    /// whose ammo is spent has others full (the owner's words, 2026-10-16
    /// and 2026-10-23: at least two kits, three allowed, each with its own
    /// ammo). The SMG and the assault rifle back each other up; the
    /// sniper weapon, slow to fire, gets the two nearer its range. The
    /// rusher's weapon is whatever its kit is ([`RusherKit`]), also in the
    /// flanker's third kit, which wears the flanker's armour.
    pub fn kit_roles(self) -> [BotRole; 3] {
        match self {
            BotRole::Flanker => [BotRole::Flanker, BotRole::Support, BotRole::Rusher],
            BotRole::Support => [BotRole::Support, BotRole::Flanker, BotRole::Camper],
            BotRole::Rusher => [BotRole::Rusher, BotRole::Flanker, BotRole::Support],
            BotRole::Camper => [BotRole::Camper, BotRole::Support, BotRole::Flanker],
        }
    }

    /// Whether a kit of its bot is the rusher's ([`BotRole::kit_roles`]), so
    /// the rusher's kit ([`RusherKit`]) changes what the bot carries.
    pub fn wears_rusher_kit(self) -> bool {
        self.kit_roles().contains(&BotRole::Rusher)
    }

    /// The role of a team's `k`-th bot (0 on): smooth weighted round
    /// robin over the shares, so any run of bots is as near the shares as
    /// it can be. The first four are a flanker, a rusher, a support and a
    /// camper; twenty are 6, 5, 6 and 3.
    pub fn nth(k: usize) -> BotRole {
        let mut credit = [0.0_f32; 4];
        let mut pick = BotRole::Flanker;
        for _ in 0..=k {
            for (credit, role) in credit.iter_mut().zip(BotRole::ALL) {
                *credit += role.share();
            }
            let best = (0..4).fold(0, |best, i| if credit[i] > credit[best] { i } else { best });
            credit[best] -= 1.0;
            pick = BotRole::ALL[best];
        }
        pick
    }
}

impl std::fmt::Display for BotRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// The ammo bags a kit of `armour` has with no skills: the player's
/// `ammo_bags_count` (3, `default.player`) and what the armour's default
/// modifications add (`ammo_bags_modifier`). LIKELY the client's count:
/// the lobby takes the bags of a kit from the exe (`set_ammo_bags_count`,
/// 0x222330), and ammo bags (16) are among the modifiers the match's
/// getter adds (0x2D5AE0, table 0x927E08); how the exe sums them was not
/// read, as for [`pockets`].
pub fn ammo_bags<'a>(armour: impl IntoIterator<Item = &'a str>) -> u32 {
    let dictionary = Dictionary::shared();
    let added: f32 = armour
        .into_iter()
        .filter_map(|name| dictionary.item_named(name))
        .map(|item| default_modifier(item.dict_id, "ammo_bags_modifier"))
        .sum();
    item_params::player().ammo_bags_count + added.max(0.0) as u32
}

/// The most rounds of `ammo` a kit with `bags` ammo bags takes: the lobby
/// movie's `int(int(bags × clipsInBag) × clipSize)`, `clipsInBag` being
/// `1 / required_bags` and `clipSize` the ammo's `clip_size`
/// (`AmmoShareElement.as`, `ItemFactory.as`; PROVEN in the movie).
pub fn ammo_max(ammo: &str, bags: u32) -> u32 {
    let Some(params) = Dictionary::shared()
        .item_named(ammo)
        .and_then(|item| item_params::item_params(item.dict_id))
    else {
        return 0;
    };
    (bags / params.required_bags.max(1)) * params.clip_size
}

/// The ammo bags a bot of `tier` wearing `armour` has: [`ammo_bags`] and,
/// with the owner's kit `new`, the one more of skill 109 that its tier's
/// skills ([`BotSkillTier::modifiers_with`]) include.
pub fn bot_ammo_bags<'a>(
    tier: BotTier,
    armour: impl IntoIterator<Item = &'a str>,
    new: bool,
) -> u32 {
    let skills = BotSkillTier::for_gear_level(*tier.levels().end()).modifiers_with(new);
    let bag = modifier_index("ammo_bags").expect("the ammo bags modifier");
    ammo_bags(armour) + skills[bag].max(0.0) as u32
}

/// The armour slot of the mask.
const MASK_SLOT: u8 = 1;

/// The pieces `role` wears with `equipment`, by profile slot: its table's
/// ([`TierGear`], the rusher's by the kit its tier's rusher wears) with the
/// owner's kit `new`, or the three pieces it replaced (`LEGACY_GEAR`)
/// without.
fn worn(equipment: BotEquipment, role: BotRole, new: bool) -> Vec<(u8, &'static str)> {
    /// `(tier, role or every role, slot, piece of the owner's kit, piece
    /// before it)`.
    const LEGACY_GEAR: [(BotTier, Option<BotRole>, u8, &str, &str); 3] = [
        (BotTier::High, None, 3, "bm_back_1", "edge_back_5"),
        (
            BotTier::Mid,
            Some(BotRole::Rusher),
            2,
            "edge_hunter_torso_1",
            "edge_torso_3",
        ),
        (
            BotTier::Mid,
            Some(BotRole::Support),
            2,
            "ren_torso_3",
            "edge_torso_2",
        ),
    ];
    let tier = equipment.tier;
    let rusher = equipment.rusher.worn_in(tier);
    let mut armour = tier.gear().of_kit(role, rusher).armour.to_vec();
    if let Some(Mask(name)) = equipment.worn_mask() {
        armour.retain(|&(slot, _)| slot != MASK_SLOT);
        armour.push((MASK_SLOT, name));
        armour.sort_by_key(|&(slot, _)| slot);
    }
    if !new {
        for &(of_tier, of_role, slot, now, before) in &LEGACY_GEAR {
            if of_tier == tier && of_role.is_none_or(|each| each == role) {
                for piece in armour.iter_mut().filter(|piece| *piece == &(slot, now)) {
                    piece.1 = before;
                }
            }
        }
    }
    armour
}

/// The room a bot's pockets have ([`bot_pockets`]): what the game's layout of its kit ([`bot_layout`]: its outfit, with
/// any complete set bonus, and its tier's skills, [`BotSkillTier::modifiers_with`]) opens and lets a pocket hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BotPocketRoom {
    /// The open pockets: the outfit's (the 0.21d Army kit opens one, the Hunter two) and Deep Pockets' (113, modifier 15
    /// `pocket_slots`: one more), at most [`MAX_POCKETS`].
    pub open: u32,
    /// The units of a medicine (the medkit, the bandages) a pocket holds: its size, and one more with Additional Medicine
    /// (322, bit 15 of modifier 43, [`KitLayout::pocket_cells`]), at most [`MAX_POCKET_UNITS`].
    pub medicine: u32,
    /// The units of anything else a pocket holds: the outfit's pocket depth ([`KitLayout::pocket_size`]).
    pub size: u32,
}

impl BotPocketRoom {
    /// The room of a bot of `tier` wearing `armour` (the names of its pieces), with the owner's kit `new` or without.
    pub fn of<'a>(tier: BotTier, armour: impl IntoIterator<Item = &'a str>, new: bool) -> Self {
        let layout = bot_layout(tier, armour, new);
        let medkit = Dictionary::shared().item_named(BOT_MEDKIT.name).map_or(0, |item| item.dict_id);
        Self { open: layout.pockets(), medicine: layout.pocket_cells(medkit).capacity, size: layout.pocket_size() }
    }

    /// The room of the pockets of a bot of `role` with `equipment` and the owner's kit `new`: its armour's ([`worn`]).
    pub fn of_bot(equipment: BotEquipment, role: BotRole, new: bool) -> Self {
        Self::of(equipment.tier, worn(equipment, role, new).into_iter().map(|(_, name)| name), new)
    }
}

/// The game's layout of the kit of a bot of `role` with `equipment` and the owner's kit `new` ([`bot_layout`]): what its
/// pockets open and hold, its skills included.
pub fn bot_kit_layout(equipment: BotEquipment, role: BotRole, new: bool) -> KitLayout {
    bot_layout(equipment.tier, worn(equipment, role, new).into_iter().map(|(_, name)| name), new)
}

/// The pockets a bot of `role` fills in `room` ([`BotPocketRoom`]), in quick-key order, only the pockets the outfit and
/// the skills open. The owner's kit of 2026-10-26 (`new`): a pocket of medkits, one of bandages, then two bear traps for
/// the roles that place them ([`BotRole::carries_traps`]), then the radio, then one RGD-5. The radio, which works by being
/// carried, takes the last pocket filled. So one pocket (the 0.21d Army kit) holds the medkits, two (the Hunter) the
/// bandages too; three give a trap role its traps and the support the radio; a fourth gives a trap role the radio and the
/// support its grenade; a fifth (Deep Pockets) gives a trap role a grenade too. The quick-use keys are the medkit's (rank
/// 1), the bandages' (2) and the trap's (3), and the grenade is thrown with [`GRENADE_BIT`]. Without the owner's kit:
/// [`BOT_POCKETS`] in the open pockets. A medicine stack fills its pocket ([`BotPocketRoom::medicine`]); any other stack is
/// at most the pocket's depth.
pub fn bot_pockets(role: BotRole, room: BotPocketRoom, new: bool) -> Vec<BotKitItem> {
    let one_grenade = BotKitItem {
        count: 1,
        ..BOT_GRENADE
    };
    let is_medicine = |item: &BotKitItem| item.name == BOT_MEDKIT.name || item.name == BOT_BANDAGES.name;
    let wanted = if new {
        let medicine = |item: BotKitItem| BotKitItem { count: room.medicine, ..item };
        let mut wanted = vec![medicine(BOT_MEDKIT), medicine(BOT_BANDAGES)];
        if role.carries_traps() {
            wanted.push(BOT_TRAP);
        }
        wanted.extend([BOT_RADIO, one_grenade]);
        wanted.truncate(room.open as usize);
        if let Some(at) = wanted.iter().position(|item| item.name == BOT_RADIO.name) {
            let radio = wanted.remove(at);
            wanted.push(radio);
        }
        wanted
    } else {
        BOT_POCKETS.to_vec()
    };
    wanted
        .into_iter()
        .zip(POCKET_SLOTS)
        .take(room.open as usize)
        .map(|(item, slot)| BotKitItem {
            slot,
            count: item.count.min(if is_medicine(&item) { room.medicine } else { room.size }),
            ..item
        })
        .collect()
}

/// The bear traps a kit carries, `(count, input bit)`: the stack in a pocket and the quick-use bit that places one
/// ([`BOT_TRAP`]; none for a kit without the traps, as every kit of the old pockets).
pub fn bot_trap(kit: &Loadout) -> Option<(u32, u8)> {
    let dictionary = Dictionary::shared();
    let item = kit.items.iter().find(|item| {
        item.count > 0
            && POCKET_SLOTS.contains(&item.slot)
            && dictionary.item(item.dict_id).is_some_and(|each| each.name == BOT_TRAP.name)
    })?;
    BOT_TRAP.input_bit.map(|bit| (item.count, bit))
}

/// The outfit's pocket count and depth, with any complete set bonus, and what the skills of `tier`'s bots add (113 Deep
/// Pockets' pocket, 322 Additional Medicine's unit: [`BotSkillTier::modifiers_with`], the owner's kit `new` or not).
/// Optional upgrades add none.
fn bot_layout<'a>(tier: BotTier, armour: impl IntoIterator<Item = &'a str>, new: bool) -> KitLayout {
    let dictionary = Dictionary::shared();
    let skills = BotSkillTier::for_gear_level(*tier.levels().end()).modifiers_with(new);
    let worn = armour
        .into_iter()
        .filter_map(|name| dictionary.item_named(name).map(|item| (item.dict_id, None)));
    KitLayout::of_kit(worn, &skills)
}

/// Every piece of the `k`-th kit (0 on) of a bot of `role` with `equipment`
/// (its tier, and the kit its tier's rusher wears: [`RusherKit::worn_in`]);
/// [`bot_kit_items_with`], the owner's kit only if [`new_kit`] is on.
pub fn bot_kit_items(equipment: BotEquipment, role: BotRole, k: usize) -> Vec<BotKitItem> {
    bot_kit_items_in(equipment, role, k, new_kit(), upgrades_on())
}

/// [`bot_kit_items_in`] without upgrades.
pub fn bot_kit_items_with(
    equipment: BotEquipment,
    role: BotRole,
    k: usize,
    new: bool,
) -> Vec<BotKitItem> {
    bot_kit_items_in(equipment, role, k, new, false)
}

/// Every piece of the `k`-th kit (0 on) of a bot of `role` with `equipment`:
/// weapon 1 of [`BotRole::kit_roles`]`[k]` and its ammo, the most the
/// kit's bags take, in [`BOT_AMMO_SLOTS`]; the role's own armour; then its
/// pockets: [`bot_pockets`] with the owner's kit `new`, else
/// [`BOT_POCKETS`] (and the armour and the bags it had); the armour wears
/// [`BOT_UPGRADES`] if `upgrades`.
pub fn bot_kit_items_in(
    equipment: BotEquipment,
    role: BotRole,
    k: usize,
    new: bool,
    upgrades: bool,
) -> Vec<BotKitItem> {
    kit_items(equipment, role, k, new, upgrades, BotPocketKit::default())
}

fn kit_items(
    equipment: BotEquipment,
    role: BotRole,
    k: usize,
    new: bool,
    upgrades: bool,
    kit: BotPocketKit,
) -> Vec<BotKitItem> {
    let tier = equipment.tier;
    let rusher = equipment.rusher.worn_in(tier);
    let arms = tier.gear().of_kit(role.kit_roles()[k], rusher);
    let armour = worn(equipment, role, new);
    let names = || armour.iter().map(|&(_, name)| name);
    let rounds = ammo_max(arms.ammo, bot_ammo_bags(tier, names(), new));
    let mut items = vec![BotKitItem {
        mods: bot_upgrades_with(tier, role, 7, upgrades),
        ..kit_item(arms.weapon, 7, 1, Some(WEAPON_1_BIT))
    }];
    items.extend(
        BOT_AMMO_SLOTS
            .iter()
            .map(|&slot| kit_item(arms.ammo, slot, rounds, None)),
    );
    items.extend(armour.iter().map(|&(slot, name)| BotKitItem {
        mods: bot_upgrades_with(tier, role, slot, upgrades),
        ..kit_item(name, slot, 1, None)
    }));
    let room = BotPocketRoom::of(tier, names(), new);
    items.extend(bot_pockets(role, room, new));
    // The smoke must follow any grenades in the finished kit.
    if new {
        items = kit.medkit.apply(kit.frags.apply(role, items));
    }
    kit.smoke.place(items, room.open).0
}

/// The grenades a kit starts a life with: the units of its grenade
/// pockets.
pub fn grenades_in(kit: &Loadout) -> u32 {
    kit.items
        .iter()
        .filter(|item| POCKET_SLOTS.contains(&item.slot))
        .filter(|item| item_params::item_params(item.dict_id).is_some_and(|p| p.kind == "grenade"))
        .map(|item| item.count)
        .sum()
}

fn bot_loadout(items: &[BotKitItem], store: PocketStore) -> Loadout {
    let mut loadout = Loadout::from_names(
        Dictionary::shared(),
        items.iter().map(|item| (item.slot, item.name)),
    )
    .expect("the bot kit's items exist and fit their slots");
    for (slot, item) in loadout.items.iter_mut().zip(items) {
        slot.count = item.count;
        slot.mods = item.mods;
        // The ammo's storage: [`BOT_AMMO_LIVES`] lives of it; a pocket stack's, [`PocketStore`].
        slot.stored = if BOT_AMMO_SLOTS.contains(&item.slot) {
            item.count * BOT_AMMO_LIVES
        } else if POCKET_SLOTS.contains(&item.slot) {
            store.stored(item.count)
        } else {
            item.count
        };
    }
    loadout
}

/// A bot of `role` with `equipment`'s kits as loadouts with the owner's kit
/// `new` or without ([`bot_kit_items_with`]), built each time.
pub fn bot_kits_with(equipment: BotEquipment, role: BotRole, new: bool) -> [Loadout; 3] {
    bot_kits_in(equipment, role, new, false)
}

/// [`bot_kits_with`], the armour wearing [`BOT_UPGRADES`] if `upgrades`.
pub fn bot_kits_in(
    equipment: BotEquipment,
    role: BotRole,
    new: bool,
    upgrades: bool,
) -> [Loadout; 3] {
    bot_kits_in_stored(equipment, role, new, upgrades, PocketStore::default())
}

/// [`bot_kits_in`] with the pocket stacks' storage given ([`PocketStore`]).
pub fn bot_kits_in_stored(
    equipment: BotEquipment,
    role: BotRole,
    new: bool,
    upgrades: bool,
    store: PocketStore,
) -> [Loadout; 3] {
    bot_kits_in_kit(equipment, role, new, upgrades, BotPocketKit::stored(store))
}

/// [`bot_kits_in`] with the whole pocket kit given ([`BotPocketKit`]): the stacks' storage and the smoke
/// ([`KitSmoke::place`], in the pockets the kit's armour opens).
pub fn bot_kits_in_kit(
    equipment: BotEquipment,
    role: BotRole,
    new: bool,
    upgrades: bool,
    kit: BotPocketKit,
) -> [Loadout; 3] {
    std::array::from_fn(|k| {
        let items = kit_items(equipment, role, k, new, upgrades, kit);
        bot_loadout(&items, kit.store)
    })
}

/// A bot of `role` with `equipment`'s kits as loadouts, one for each of its
/// [`BotRole::kit_roles`] ([`bot_kit_items`]).
pub fn bot_kits(equipment: BotEquipment, role: BotRole) -> [&'static Loadout; 3] {
    bot_kits_stored(equipment, role, PocketStore::default())
}

/// [`bot_kits`] with the pocket stacks' storage given ([`PocketStore`]).
pub fn bot_kits_stored(equipment: BotEquipment, role: BotRole, store: PocketStore) -> [&'static Loadout; 3] {
    bot_kits_kit(equipment, role, BotPocketKit::stored(store))
}

/// [`bot_kits`] with the whole pocket kit given ([`BotPocketKit`]).
pub fn bot_kits_kit(equipment: BotEquipment, role: BotRole, kit: BotPocketKit) -> [&'static Loadout; 3] {
    const KITS: usize = BotTier::ALL.len() * BotRole::ALL.len() * RusherKit::ALL.len() * BotMask::ALL.len() * BotPocketKit::COUNT
        * KitSwitches::SLOTS;
    static SHARED: [std::sync::OnceLock<[Loadout; 3]>; KITS] =
        [const { std::sync::OnceLock::new() }; KITS];
    let equipment = BotEquipment {
        tier: equipment.tier,
        rusher: equipment.rusher.worn_in(equipment.tier),
        // A tier without a top mask wears the table's whatever is asked.
        mask: if equipment.tier.top_mask().is_some() {
            equipment.mask
        } else {
            BotMask::Table
        },
    };
    // Each enum has contiguous discriminants starting at zero. They index
    // a process-wide cache and never leave the process.
    let index = ((equipment.tier as usize * BotRole::ALL.len() + role as usize)
        * RusherKit::ALL.len()
        + equipment.rusher as usize)
        * BotMask::ALL.len()
        + equipment.mask as usize;
    let index = (index * BotPocketKit::COUNT + kit.index()) * KitSwitches::SLOTS + KitSwitches::current().slot();
    let [first, second, third] = SHARED[index].get_or_init(|| {
        bot_kits_in_kit(equipment, role, new_kit(), upgrades_on(), kit)
    });
    [first, second, third]
}

/// A bot of `role` with `equipment`'s first kit as a loadout.
pub fn bot_kit(equipment: BotEquipment, role: BotRole) -> &'static Loadout {
    bot_kits(equipment, role)[0]
}

/// The equipment and role a profile says, what the match server reads from
/// the profile it has of each place (`Formed::profiles`): the bot whose kits
/// hold exactly the items of the profile's (as many as it has), slot by slot;
/// else (a profile of an older kit) the role whose weapon 1 of the lowest
/// tier is the profile's first kit's, in the lowest tier. `None` for a
/// player, or any profile whose weapon 1 is no role's.
///
/// A role that wears the rusher's kit tells two kits apart only if their
/// weapons or ammo differ (the flanker's third kit): the default kit, if it
/// makes the same bot, else the first of [`RusherKit::ALL`] that does, is
/// the one said. The other roles are said to wear the default kit.
pub fn bot_equipment_of(profile: &MatchProfile) -> Option<(BotEquipment, BotRole)> {
    let held: Vec<Vec<(u8, u16)>> = profile
        .kits
        .iter()
        .map(|kit| {
            (0..kit.slots.len())
                .filter_map(|slot| {
                    let (index, _) = kit.slots[slot]?;
                    Some((slot as u8, profile.items.get(usize::from(index))?.dict_id))
                })
                .collect()
        })
        .collect();
    let weapon = held.first()?.iter().find(|&&(slot, _)| slot == 7)?.1;
    let dictionary = Dictionary::shared();
    let exact = BotTier::ALL
        .into_iter()
        .flat_map(|tier| BotRole::ALL.into_iter().map(move |role| (tier, role)))
        .find_map(|(tier, role)| {
            candidate_equipments(tier, role)
                .into_iter()
                .find(|&equipment| {
                    // A shared primary can belong to several tiers. Only build
                    // the pocket variations for candidates with this primary.
                    let primary = tier.gear().of_kit(role, equipment.rusher).weapon;
                    if dictionary.item_named(primary).is_none_or(|item| item.dict_id != weapon) {
                        return false;
                    }
                    // With or without a smoke ([`KitSmoke`]) and with the frags of any choice ([`KitFrags`]): the storage
                    // changes no item, the smoke and a camper's frag do.
                    KitSmoke::ALL.into_iter().any(|smoke| {
                        KitFrags::ALL.into_iter().any(|frags| {
                            KitMedkit::ALL.into_iter().any(|medkit| {
                                let kit = BotPocketKit {
                                    smoke,
                                    frags,
                                    medkit,
                                    ..BotPocketKit::default()
                                };
                                holds_kits(&bot_kits_kit(equipment, role, kit), &held)
                            })
                        })
                    })
                })
                .map(|equipment| (equipment, role))
        });
    if exact.is_some() {
        return exact;
    }
    BotRole::ALL
        .into_iter()
        .find(|role| {
            dictionary
                .item_named(BotTier::Low.gear().of(*role).weapon)
                .is_some_and(|item| item.dict_id == weapon)
        })
        .map(|role| (BotEquipment::of(BotTier::Low, RusherKits::default()), role))
}

/// The equipments a bot of `role` in `tier` can have, the default kit
/// first: every rusher kit the data can make for a role that wears the
/// rusher's, else the default one.
fn candidate_equipments(tier: BotTier, role: BotRole) -> Vec<BotEquipment> {
    let default = RusherKit::default().worn_in(tier);
    let rushers: Vec<RusherKit> = if role.wears_rusher_kit() {
        let others = tier.rusher_kits().iter().copied();
        let made = others.filter(|&rusher| rusher != default && rusher.worn_in(tier) == rusher);
        std::iter::once(default).chain(made).collect()
    } else {
        vec![default]
    };
    let masks: Vec<BotMask> = std::iter::once(BotMask::Table)
        .chain(tier.top_mask().map(|_| BotMask::TiersTop))
        .collect();
    rushers
        .into_iter()
        .flat_map(|rusher| masks.iter().map(move |&mask| BotEquipment { tier, rusher, mask }))
        .collect()
}

/// Whether `kits` are, slot by slot, the items `held` says of a profile's
/// kits (as many as it has).
fn holds_kits(kits: &[&Loadout; 3], held: &[Vec<(u8, u16)>]) -> bool {
    held.len() <= kits.len()
        && held.iter().zip(kits).all(|(held, kit)| {
            let mut wanted: Vec<(u8, u16)> = kit
                .items
                .iter()
                .map(|item| (item.slot, item.dict_id))
                .collect();
            wanted.sort_unstable();
            wanted == *held
        })
}

/// The tier and role a profile says ([`bot_equipment_of`]).
pub fn bot_of(profile: &MatchProfile) -> Option<(BotTier, BotRole)> {
    bot_equipment_of(profile).map(|(equipment, role)| (equipment.tier, role))
}

/// The role [`bot_of`] says.
pub fn bot_role_of(profile: &MatchProfile) -> Option<BotRole> {
    bot_of(profile).map(|(_, role)| role)
}

/// The roles of the server's bots on `teams`, in order: each team's `k`-th
/// bot gets `BotRole::nth(k)` (the shares by smooth weighted round robin: a
/// flanker, a rusher, a support, a camper, ...), so it depends only on the
/// bots' places and the same roster gets the same roles.
///
/// One home for the lobby (`lobby-server` `play.rs`, which gives the bots
/// of a match their roles) and for the real-map bench
/// (`match-server` `bots/tests/bench.rs`, whose bots must carry what the
/// lobby gives).
pub fn bot_roles(teams: &[u8]) -> Vec<BotRole> {
    let mut on_team = [0_usize; 2];
    teams
        .iter()
        .map(|&team| {
            let k = &mut on_team[usize::from(team.min(1))];
            let role = BotRole::nth(*k);
            *k += 1;
            role
        })
        .collect()
}

/// The name the server's `n`-th bot of a match plays under (1 on).
pub fn bot_name(n: usize) -> String {
    format!("Bot-{n}")
}

/// The profile of the server's bot number `n` of its match (1 on) of `role`
/// on `team` with `equipment`: the role's three kits of the tier
/// ([`bot_kits`]), each another weapon in slot 7 with its own ammo, the
/// role's armour and the pockets; its kits carry the skills of their gear
/// level (`bot_skills::bot_modifiers`), as a player's carry the player's.
/// The match server reads the equipment and the role back from it
/// ([`bot_equipment_of`]).
///
/// One home for the lobby (`play::server_bot`) and for the real-map bench.
pub fn bot_profile(n: usize, team: u8, role: BotRole, equipment: BotEquipment) -> MatchProfile {
    bot_profile_stored(n, team, role, equipment, PocketStore::default())
}

/// [`bot_profile`] with the pocket stacks' storage given ([`PocketStore`]): a bench's team that plays the other store.
pub fn bot_profile_stored(
    n: usize,
    team: u8,
    role: BotRole,
    equipment: BotEquipment,
    store: PocketStore,
) -> MatchProfile {
    bot_profile_kit(n, team, role, equipment, BotPocketKit::stored(store))
}

/// [`bot_profile`] with the whole pocket kit given ([`BotPocketKit`]): a bench's team that plays its own kit.
pub fn bot_profile_kit(
    n: usize,
    team: u8,
    role: BotRole,
    equipment: BotEquipment,
    kit: BotPocketKit,
) -> MatchProfile {
    let kits = bot_kits_kit(equipment, role, kit);
    let mut profile = MatchProfile::from_loadouts(
        &bot_name(n),
        team,
        &kits,
        super::bot_skills::bot_modifiers(&kits),
        Dictionary::shared(),
        1,
    );
    profile.clan_tag = "BOT".to_owned();
    profile
}

/// The profile of a server bot with its pockets the `kit`'s (the stacks' storage and the smoke), whatever the lobby built
/// it with: its kits and items again from the equipment and role the profile says ([`bot_equipment_of`]), name, team
/// and clan kept. The match registry gives every bot the pockets of the bot tuning's `kit` this way, so the lobby (which
/// has no tuning) always builds [`BotPocketKit::default`]. `false`, the profile untouched, for a profile that is no
/// bot's.
pub fn with_bot_pockets(profile: &mut MatchProfile, kit: BotPocketKit) -> bool {
    let Some((equipment, role)) = bot_equipment_of(profile) else {
        return false;
    };
    let fresh = bot_profile_kit(1, profile.team, role, equipment, kit);
    profile.kits = fresh.kits;
    profile.items = fresh.items;
    true
}

/// What the type 1 (added) modifiers of the default modifications of
/// `dict_id` add to `parameter` (e.g. `pocket_slots_modifier`).
pub fn default_modifier(dict_id: u16, parameter: &str) -> f32 {
    added_by(&default_modifications(dict_id), parameter)
}

/// The pockets a loadout opens and how many units each holds, with no skills
/// ([`KitLayout::of_kit`]: its items' defaults, and the bonus of the armour set it wears whole).
pub fn pockets(loadout: &Loadout) -> (u32, u32) {
    let worn = loadout.items.iter().map(|item| (item.dict_id, None));
    let layout = KitLayout::of_kit(worn, &[0.0; skills::MODIFIERS]);
    (layout.pockets, layout.pocket_size)
}

/// A kit's modifier block, the 68 player modifiers the lobby and a match read of it
/// (`static_info.md` §3.1): what its skills give, `skills` (`skills::SkillsTree::modifiers` of
/// those it carries), and the bonus of the armour set the items `worn` (their dict ids) wear whole
/// ([`ArmourSets::whole`], `docs/notes/set-bonuses.md`). The one sum of the two: the account's
/// kits, the bots', the kits a mode deals and every [`KitLayout`] are made with it, so a kit's
/// layout and the block it is sent with count one bonus, of what it wears.
pub fn kit_block(
    skills: &[f32; skills::MODIFIERS],
    worn: impl IntoIterator<Item = u16>,
) -> [f32; skills::MODIFIERS] {
    let mut block = *skills;
    ArmourSets::shared().add_bonus(worn, &mut block);
    block
}

/// What the match kit `kit`'s skills give it (its slots indices into the profile's `items`): its
/// block ([`kit_block`]) with the bonus of the set it wears whole taken out. For a mode that deals
/// the kit other items (Roulette, Pistols, Arms Race), whose block is then [`kit_block`] of these
/// skills and the items dealt: the set the lobby's kit wore gives the dealt kit nothing.
pub fn match_kit_skills(kit: &MatchKit, items: &[MatchItem]) -> [f32; skills::MODIFIERS] {
    let worn = kit
        .slots
        .iter()
        .flatten()
        .filter_map(|&(index, _)| items.get(usize::from(index)))
        .map(|item| item.dict_id);
    let mut skills = kit.modifiers;
    if let Some(bonus) = ArmourSets::shared().whole(worn).and_then(|set| set.bonus()) {
        bonus.take_from(&mut skills);
    }
    skills
}

/// The modifications an item always has (its config's), as an item's
/// `(id, defect)`: none a defect.
pub fn default_modifications(dict_id: u16) -> Vec<(u32, bool)> {
    item_params::item_params(dict_id)
        .map_or(&[][..], |params| params.default_modifications)
        .iter()
        .map(|&id| (id, false))
        .collect()
}

/// What the type 1 (added) modifiers of `modifications` (an item's
/// `(id, defect)`: a modification, or a defect of the defects' table) add
/// to `parameter` (e.g. `pocket_slots_modifier`).
fn added_by(modifications: &[(u32, bool)], parameter: &str) -> f32 {
    let path = format!("parameters/{parameter}");
    let table = super::modifications::Modifications::shared();
    modifications
        .iter()
        .filter_map(|&(id, defect)| match defect {
            false => table.modification(id).map(|row| &row.modifiers),
            true => table.defect(id).map(|row| &row.modifiers),
        })
        .flatten()
        .filter(|modifier| modifier.kind == 1 && modifier.path == path)
        .map(|modifier| modifier.value)
        .sum()
}

/// The dictionary category of medicine: Additional Medicine's pockets.
const MEDICINE_CATEGORY: u8 = 10;

/// The profile slots of the two weapons (the client's table at 0x9266A0).
const FIRST_WEAPON_SLOT: usize = 7;
const SECOND_WEAPON_SLOT: u8 = 10;

/// An open pocket of a kit with an item in it ([`KitLayout::pocket_cells`]): the lobby draws
/// its `units` cells (at least five), those past `capacity` red (what the item's share leaves
/// unused), the last green with Additional Medicine's unit (`bonus`); none for an item that fills
/// the whole pocket (`whole`, a booster).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PocketCells {
    pub units: u32,
    pub capacity: u32,
    pub bonus: bool,
    pub whole: bool,
}

/// What a kit's worn items and its skills open of its slots, the lobby's
/// rules for them, which the server holds every kit to ([`KitLayout::kept`]:
/// a skill or gear taken off takes back what it opened, and no later request
/// puts it back).
///
/// - Pockets: the player's `pocket_slots_count` and `pocket_slot_size` (1
///   and 1, `default.player`) plus what the worn items' modifications (their
///   defaults and their own, defects too), the skills and the set's bonus ([`kit_block`]) add, at most
///   [`MAX_POCKETS`] and [`MAX_POCKET_UNITS`]. LIKELY the client's rule: the
///   lobby opens the first `item_slots` of slots 13..=18 and empties and
///   locks the others (`PaperDollBase.handleQuickSlots`), a pocket takes
///   `pocketSize` units of an item, or one of an item that
///   `fills_whole_pocket` (`ItemRendererQSlot`, `MessageAsk`), and both
///   numbers come from the exe; pockets (15) and pocket size (17) are among
///   the modifiers the match's getter adds rather than multiplies
///   (0x2D5AE0, table 0x927E08). How the exe sums them was not read.
/// - Additional Medicine (322): a pocket holds one more medicine, at most
///   [`MAX_POCKET_UNITS`] (`PlayerInfo.pocketUnits`).
/// - The second weapon, by the skills' [`CarryRule`]: none with Deep
///   Pockets (`disable_second_weapon`), not a
///   double-handed one beside another without Terminator
///   (`use_two_double_handed_weapons`; `LocalPaperDoll`).
/// - Ammo bags: the player's `ammo_bags_count` (3) plus what the worn
///   items' modifications (`ammo_bags_modifier`) and the skills (modifier
///   16) add, the lobby's `PlayerInfo.ammoBags`
///   (process_default_relocate_item 0x288E4B..0x288E65). LIKELY, as the
///   pockets: the same sum. The ammunition slots share them, a clip taking
///   its item's `required_bags`; the layout fills bags added with the
///   ammunition and brings it down to bags taken away ([`KitLayout::followed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitLayout {
    /// The pockets opened by gear and skills.
    pockets: u32,
    pocket_size: u32,
    ammo_bags: u32,
    extra_medicine: bool,
    carry: CarryRule,
    /// What a unit of a grenade stack and of a trap stack takes of a pocket ([`BlockLayout`]).
    stacks: [technical_skills::StackUnits; 2],
}

/// The stacks of [`KitLayout`]'s `stacks`, in order.
const STACKS: [technical_skills::Stack; 2] = [technical_skills::Stack::Grenades, technical_skills::Stack::Traps];

/// What a kit's layout reads of its block ([`KitLayout::of_block`]), as the block holds it: what
/// the skills add to the pockets, their size and the ammo bags, Additional Medicine's bit, the
/// carry rule, Tank Pocket's or Tank Depth's ranks and the pocket units of a grenade and a trap.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BlockLayout {
    pockets: f32,
    pocket_size: f32,
    ammo_bags: f32,
    extra_medicine: bool,
    carry: CarryRule,
    harness: technical_skills::TankHarness,
    stacks: [technical_skills::StackUnits; 2],
}

impl BlockLayout {
    fn of(modifiers: &[f32; skills::MODIFIERS]) -> Self {
        use skills::slot_modifier::*;
        let technical =
            technical_skills::Skills::parse(modifiers[technical_skills::MODIFIER]).unwrap_or_default();
        let ranks = modifiers[MEDICAL_RANKS];
        let ranks = (ranks >= 0.0 && ranks < (1 << 24) as f32 && ranks.fract() == 0.0).then_some(ranks as u32);
        BlockLayout {
            pockets: modifiers[POCKET_SLOTS],
            pocket_size: modifiers[POCKET_SLOT_SIZE],
            ammo_bags: modifiers[AMMO_BAGS],
            extra_medicine: ranks.is_some_and(|ranks| ranks >> ADDITIONAL_MEDICINE_BIT & 1 == 1),
            carry: CarryRule::from_modifiers(modifiers[DISABLE_SECOND_WEAPON], modifiers[USE_TWO_DOUBLE_HANDED_WEAPONS]),
            harness: technical.tank_harness(),
            stacks: STACKS.map(|stack| technical.stack_units(stack)),
        }
    }
}

/// Whether a kit lays out alike with the blocks `a` and `b`, whatever it wears and whichever perk
/// slots it takes: what [`KitLayout::of_block`] reads of them is the same (a perk's skill opens or
/// closes a pocket, so it is read too). A set's skill points buy no rank that changes it
/// (`docs/notes/set-skill-points.md`), so a kit's layout is its build's alone.
pub fn same_layout(a: &[f32; skills::MODIFIERS], b: &[f32; skills::MODIFIERS]) -> bool {
    BlockLayout::of(a) == BlockLayout::of(b)
}

/// What a kit holds, `held` of a capacity (a pocket's units of its item, the ammo bags) that was
/// `before` and is `now`: all of it when it grew (gear, a roll or a skill made it larger, a part the
/// player left free too), at most it otherwise, so with the capacity as it was a count the player
/// lowered stays. The one rule for pockets and ammunition (the owner, 2026-12-06: "it shouldn't
/// just trim, it should also grow", the pockets "yes same"); the units owned are the caller's to
/// hold it to (nothing is bought).
fn followed_capacity<T: Ord>(held: T, before: T, now: T) -> T {
    if now > before { now } else { held.min(now) }
}

/// Whether `dict_id` is an oxygen tank: what Tank Pocket and Tank Depth need worn.
pub fn is_oxygen_tank(dict_id: u16) -> bool {
    oxygen_tank(dict_id).is_some()
}

fn oxygen_tank(dict_id: u16) -> Option<TankTier> {
    let params = item_params::item_params(dict_id)?;
    (params.class == item_params::ItemClass::OxygenTank)
        .then(|| TankTier::for_level(u32::from(params.item_level)))
}

impl KitLayout {
    pub fn pockets(&self) -> u32 {
        self.pockets
    }

    /// The layout of a kit wearing `worn`, each item's dict id and its own modifications
    /// `(id, defect)` beside its defaults, which this adds (an owned item's rolls and defects, a
    /// dealt one's bonuses), with what its skills give, `skills` ([`kit_block`] adds the bonus of
    /// the armour set `worn` wears whole). The one way to a kit's layout: the account's kits (a
    /// change of one, of its skills or of an item it wears), the lobby's view of them, the site,
    /// the kits Roulette, Pistols and Arms Race deal, the bots' and the new account's presets come
    /// here, a match kit by [`Self::of_match_kit`]. So a piece taken off a set takes its bonus's
    /// pocket depth with it as any gear takes its own ([`Self::followed`]).
    pub fn of_kit<M: IntoIterator<Item = (u32, bool)>>(
        worn: impl IntoIterator<Item = (u16, M)>,
        skills: &[f32; skills::MODIFIERS],
    ) -> KitLayout {
        let mut dict_ids = Vec::new();
        let mut modifications = Vec::new();
        for (dict_id, own) in worn {
            dict_ids.push(dict_id);
            modifications.extend(default_modifications(dict_id));
            modifications.extend(own);
        }
        let oxygen_tank = dict_ids.iter().copied().find_map(oxygen_tank);
        KitLayout::of_block(&modifications, &kit_block(skills, dict_ids), oxygen_tank)
    }

    /// The layout of the match kit `kit`, its slots indices into the profile's `items`: its worn
    /// items with their modifications, and its block, which has the bonus of the set they wear
    /// whole (every match kit is made with its [`kit_block`]: the account's, a bot's, a dealt one).
    pub fn of_match_kit(kit: &MatchKit, items: &[MatchItem]) -> KitLayout {
        let worn: Vec<&MatchItem> = kit
            .slots
            .iter()
            .flatten()
            .filter_map(|&(index, _)| items.get(usize::from(index)))
            .collect();
        let modifications: Vec<(u32, bool)> = worn
            .iter()
            .flat_map(|item| {
                default_modifications(item.dict_id)
                    .into_iter()
                    .chain(item.modifications.iter().copied())
            })
            .collect();
        let oxygen_tank = worn.iter().find_map(|item| oxygen_tank(item.dict_id));
        KitLayout::of_block(&modifications, &kit.modifiers, oxygen_tank)
    }

    /// The units each open pocket holds of an item of one unit.
    pub fn pocket_size(&self) -> u32 {
        self.pocket_size
    }

    /// The layout of a kit whose worn items have `modifications` (defaults and own), of the block
    /// `modifiers` ([`kit_block`]: its skills' and its set's bonus); `oxygen_tank` when one of its
    /// worn items is one ([`is_oxygen_tank`]: Tank Pocket's pocket or Tank Depth's unit, exe patch
    /// 180 in the lobby, before the clamp). The lobby's exe sums the same (`apply_kit_parameter`
    /// 0x2F7660: the block's float, then each worn item's), so it shows what this allows.
    fn of_block(
        modifications: &[(u32, bool)],
        modifiers: &[f32; skills::MODIFIERS],
        oxygen_tank: Option<TankTier>,
    ) -> KitLayout {
        let block = BlockLayout::of(modifiers);
        let (harness_pockets, harness_size) = block.harness.pockets(oxygen_tank);
        let total = |base: u32, parameter, skill: f32, harness: u8| {
            (base as f32 + added_by(modifications, parameter) + skill + f32::from(harness)).max(0.0) as u32
        };
        let player = item_params::player();
        KitLayout {
            pockets: total(player.pocket_slots_count, "pocket_slots_modifier", block.pockets, harness_pockets)
                .min(MAX_POCKETS as u32),
            pocket_size: total(player.pocket_slot_size, "pocket_slot_size_modifier", block.pocket_size, harness_size)
                .min(MAX_POCKET_UNITS),
            ammo_bags: total(player.ammo_bags_count, "ammo_bags_modifier", block.ammo_bags, 0),
            extra_medicine: block.extra_medicine,
            carry: block.carry,
            stacks: block.stacks,
        }
    }

    /// The kit's ammo bags, which its ammunition slots share.
    pub fn ammo_bags(&self) -> u32 {
        self.ammo_bags
    }

    /// `slots` (each slot's dict id and units) as a kit of this layout holds
    /// them: a pocket at most what it holds of its item, nothing in a pocket
    /// it does not open, no second weapon its carry rule forbids, no more
    /// ammunition than its ammo bags take. A slot comes back with the units it
    /// keeps, or empty.
    pub fn kept<const SLOTS: usize>(
        &self,
        slots: &[Option<(u16, u32)>; SLOTS],
    ) -> [Option<(u16, u32)>; SLOTS] {
        self.followed(self, slots)
    }

    /// [`Self::kept`] for a kit whose layout was `before`: a pocket and the
    /// ammo bags follow their capacity ([`followed_capacity`]). A pocket this
    /// layout makes larger for its item fills to it (gear, a roll or a skill),
    /// as the ammunition fills the bags it adds ([`Self::spread_ammo`]); both
    /// come down to a smaller one; with the capacity as it was, what the
    /// player set stays. The units owned are the caller's to hold it to.
    pub fn followed<const SLOTS: usize>(
        &self,
        before: &KitLayout,
        slots: &[Option<(u16, u32)>; SLOTS],
    ) -> [Option<(u16, u32)>; SLOTS] {
        let first_weapon = slots
            .get(FIRST_WEAPON_SLOT)
            .copied()
            .flatten()
            .map(|(dict_id, _)| dict_id);
        let mut kept = std::array::from_fn(|slot| {
            let (dict_id, units) = slots[slot]?;
            let kept = match self.limit(slot as u8, dict_id, first_weapon) {
                None => units,
                Some(limit) => {
                    let limit_before = before.pocket_units(slot as u8, dict_id).unwrap_or(limit);
                    followed_capacity(units, limit_before, limit)
                }
            };
            (kept > 0).then_some((dict_id, kept))
        });
        self.spread_ammo(before, &mut kept);
        kept
    }

    /// The kit's ammunition held to this layout's ammo bags as a pocket is to its size
    /// ([`followed_capacity`], the bags its slots take together): more bags than `before` are all
    /// filled, fewer are not exceeded. The bags each ammunition slot takes grow or shrink in
    /// proportion (the player's split between them is kept), in whole clips; the bags the rounding
    /// leaves go to the slots that lost most by it, and a slot left with none is emptied.
    fn spread_ammo<const SLOTS: usize>(
        &self,
        before: &KitLayout,
        slots: &mut [Option<(u16, u32)>; SLOTS],
    ) {
        struct Held {
            slot: usize,
            clip: u64,
            required: u64,
            bags: u64,
        }
        let mut held: Vec<Held> = AMMO_SLOTS
            .iter()
            .filter_map(|&slot| {
                let slot = usize::from(slot);
                let (dict_id, rounds) = (*slots.get(slot)?)?;
                let params = item_params::item_params(dict_id)?;
                let (clip, required) =
                    (u64::from(params.clip_size), u64::from(params.required_bags));
                (clip > 0 && required > 0).then(|| Held {
                    slot,
                    clip,
                    required,
                    bags: u64::from(rounds).div_ceil(clip) * required,
                })
            })
            .collect();
        let used: u64 = held.iter().map(|held| held.bags).sum();
        let bags = followed_capacity(used, u64::from(before.ammo_bags), u64::from(self.ammo_bags));
        if used == 0 || bags == used {
            return;
        }
        let over = used > bags;
        let share = |held: &Held| held.bags * bags / used / held.required * held.required;
        let mut free = bags.saturating_sub(held.iter().map(share).sum());
        // Most lost by the rounding first.
        held.sort_by_key(|held| std::cmp::Reverse(held.bags * bags - share(held) * used));
        let mut shares: Vec<u64> = held.iter().map(share).collect();
        while let Some(index) = held.iter().position(|held| held.required <= free) {
            for (held, share) in held.iter().zip(&mut shares).skip(index) {
                if held.required <= free {
                    *share += held.required;
                    free -= held.required;
                }
            }
        }
        for (held, share) in held.iter().zip(shares) {
            let spread = u32::try_from(share / held.required * held.clip).unwrap_or(u32::MAX);
            let slot = &mut slots[held.slot];
            if let Some((_, rounds)) = slot.as_mut() {
                *rounds = if over { (*rounds).min(spread) } else { (*rounds).max(spread) };
                if *rounds == 0 {
                    *slot = None;
                }
            }
        }
    }

    /// The most units of `dict_id` the pocket `slot` holds (none for a
    /// pocket the layout does not open); `None` for a slot that is no pocket.
    fn pocket_units(&self, slot: u8, dict_id: u16) -> Option<u32> {
        let pocket = POCKET_SLOTS.iter().position(|&each| each == slot)?;
        if pocket as u32 >= self.pockets() {
            return Some(0);
        }
        Some(self.pocket_cells(dict_id).capacity)
    }

    /// What an open pocket of this kit holding `dict_id` is made of (the lobby's quick slot
    /// cells, `ItemRendererQSlot`).
    pub fn pocket_cells(&self, dict_id: u16) -> PocketCells {
        let medicine = Dictionary::shared()
            .item(dict_id)
            .is_some_and(|item| item.category == MEDICINE_CATEGORY);
        let bonus = self.extra_medicine && medicine;
        let units = (self.pocket_size + u32::from(bonus)).min(MAX_POCKET_UNITS);
        let share = self.share(dict_id);
        PocketCells { units, capacity: share.units_in(units), bonus, whole: share == item_params::PocketShare::Whole }
    }

    /// What one unit of `dict_id` takes of a pocket of this kit: the item's own share, or one and
    /// a half units for a grenade of one unit with Toxic Smoke and a trap with Bear Trap (the lobby's
    /// `PlayerInfo.pocketUnits`).
    fn share(&self, dict_id: u16) -> item_params::PocketShare {
        use item_params::{ItemClass, PocketShare};
        let stack = match item_params::item_params(dict_id).map(|params| params.class) {
            Some(ItemClass::GrenadeSet) => Some(technical_skills::Stack::Grenades),
            Some(ItemClass::TrapSet) => Some(technical_skills::Stack::Traps),
            _ => None,
        };
        use technical_skills::StackUnits;
        let units = stack.and_then(|stack| STACKS.iter().position(|&of| of == stack)).map(|at| self.stacks[at]);
        match (pocket_share(dict_id), units) {
            (PocketShare::Unit, Some(StackUnits::OneAndHalf)) => PocketShare::ThreeHalves,
            (share, _) => share,
        }
    }

    /// The most units of `dict_id` slot `slot` may hold, beside
    /// `first_weapon`; `None` for a slot the layout does not limit.
    fn limit(&self, slot: u8, dict_id: u16, first_weapon: Option<u16>) -> Option<u32> {
        if let Some(units) = self.pocket_units(slot, dict_id) {
            return Some(units);
        }
        if slot != SECOND_WEAPON_SLOT {
            return None;
        }
        let double_handed =
            |dict_id| item_params::item_params(dict_id).is_some_and(|params| params.double_handed);
        match self.carry {
            CarryRule::OneWeapon => Some(0),
            CarryRule::OneDoubleHanded
                if double_handed(dict_id) && first_weapon.is_some_and(double_handed) =>
            {
                Some(0)
            }
            CarryRule::OneDoubleHanded | CarryRule::TwoDoubleHanded => None,
        }
    }
}

/// Trophy Trap (423, exe patch 180; docs/notes/technical-skills.md): the pocket of a kit sent to a
/// match that gets an empty one-trap slot, so a player with the skill and no traps can keep a
/// trap it disarms (the owner, 2026-11-22: "it only gives slot, not pocket depth", "only if you
/// don't have traps equipped", "without having some at the beginning"). None with a trap stack
/// in the kit (a disarm fills its placed units), without the skill, or with no pocket free of the
/// `open` ones the kit's layout opens. The slot goes with a stock of 0 of the trap
/// ([`trap_set_dict`]): the game fills a pocket at the kit's load and at a refill only from the
/// match's stock, so it starts and stays empty until a disarm. `dict_of` gives a slot's item's
/// dictionary id.
pub fn trophy_pocket<const SLOTS: usize>(
    slots: &[Option<(u16, u16)>; SLOTS],
    modifiers: &[f32; skills::MODIFIERS],
    open: u32,
    dict_of: impl Fn(u16) -> Option<u16>,
) -> Option<usize> {
    let trophy = technical_skills::Skills::parse(modifiers[technical_skills::MODIFIER])
        .unwrap_or_default()
        .trophy_trap();
    let held = |pocket: &u8| slots.get(usize::from(*pocket)).copied().flatten();
    let traps = POCKET_SLOTS.iter().filter_map(held).any(|(item, count)| {
        count > 0
            && dict_of(item)
                .and_then(item_params::item_params)
                .is_some_and(|params| params.class == item_params::ItemClass::TrapSet)
    });
    let used = POCKET_SLOTS.iter().filter(|pocket| held(pocket).is_some()).count() as u32;
    if !trophy || traps || used >= open {
        return None;
    }
    POCKET_SLOTS.iter().find(|pocket| held(pocket).is_none()).map(|&pocket| usize::from(pocket))
}

/// The trap stack the game's dictionary has (the trophy slot's item).
pub fn trap_set_dict() -> Option<u16> {
    Dictionary::shared()
        .items
        .iter()
        .find(|item| item_params::item_params(item.dict_id).is_some_and(|p| p.class == item_params::ItemClass::TrapSet))
        .map(|item| item.dict_id)
}

#[cfg(test)]
mod tests {
    /// The owner's switches are on unless the environment says off (2026-10-26: a missing variable must not be a regression).
    #[test]
    fn the_owners_environment_switches_are_on_unless_they_say_off() {
        use super::on_unless_off;
        for on in [None, Some(""), Some("  "), Some("1"), Some("on"), Some("ON"), Some("true"), Some(" True ")] {
            assert!(on_unless_off("X", on), "{on:?}");
        }
        for off in [Some("0"), Some("off"), Some("OFF"), Some("false"), Some(" False ")] {
            assert!(!on_unless_off("X", off), "{off:?}");
        }
        // A word that is neither is on (a typo does not take the owner's kit away).
        assert!(on_unless_off("X", Some("flase")));
        // The lobby's choice when its environment is silent.
        let owners = super::RusherKits::owners();
        assert_eq!(
            (owners.of(super::BotTier::Low), owners.of(super::BotTier::Mid), owners.of(super::BotTier::High), owners.masks),
            (super::RusherKit::Control, super::RusherKit::Alt, super::RusherKit::Smg, super::Masks::TopPlayers),
        );
    }

    use super::*;

    /// The owner's order (2026-11-22): the base pockets but the last, the added pocket, then
    /// Artifact Container's. The added pocket declined is blocked in its place in the lobby and no
    /// slot in the game, so the game's slots close up; each keeps its item.
    #[test]
    fn a_kits_pockets_keep_their_roles() {
        use PocketRole::*;
        use PerkSlot::{Declined, Taken};
        let both = KitPockets::new(3, Some(Taken), Some(Declined));
        assert_eq!(
            both.slots()[..5],
            [Some(Base(0)), Some(Base(1)), Some(Added(Taken)), Some(Switched(Declined)), None]
        );
        assert_eq!(both.places()[2], Some((Added(Taken), Some(2))));
        assert_eq!(both.pockets(), 4);
        let container = KitPockets::new(3, Some(Taken), Some(Taken));
        assert_eq!(container.pockets(), 3);
        assert_eq!(container.slots()[3], Some(Switched(Taken)));
        // Declined: blocked in its place in the lobby, before the container's pocket, which is
        // the game's third slot.
        let declined = KitPockets::new(3, Some(Declined), Some(Declined));
        assert_eq!(declined.pockets(), 3);
        assert_eq!(declined.slots()[2], Some(Switched(Declined)));
        assert_eq!(
            declined.places()[..4],
            [
                Some((Base(0), Some(0))),
                Some((Base(1), Some(1))),
                Some((Added(Declined), None)),
                Some((Switched(Declined), Some(2)))
            ]
        );
        let mut slots: [Option<char>; 23] = [None; 23];
        slots[13..17].copy_from_slice(&[Some('a'), Some('b'), Some('w'), Some('c')]);
        // Declined: the added pocket's item gone; the container's pocket keeps its item.
        let mut moved = slots;
        both.moved(&declined, &mut moved);
        assert_eq!(moved[13..17], [Some('a'), Some('b'), Some('c'), None]);
        // And back: the added pocket open and empty.
        let mut back = moved;
        declined.moved(&both, &mut back);
        assert_eq!(back[13..17], [Some('a'), Some('b'), None, Some('c')]);
        // The container taken: only its pocket's item goes.
        let mut taken = slots;
        both.moved(&container, &mut taken);
        assert_eq!(taken[13..17], [Some('a'), Some('b'), Some('w'), None]);
        // Full: the six places hold the base pockets and the added one, the container cut; the
        // blocked pocket shown while a place is free.
        assert_eq!(KitPockets::new(6, Some(Taken), Some(Taken)).pockets(), 6);
        let full = KitPockets::new(6, Some(Declined), None).places();
        assert!(full.iter().flatten().all(|(_, at)| at.is_some()));
    }

    #[test]
    fn reads_the_026g_test_profiles() {
        let dictionary = Dictionary::shared();
        let loadouts = Loadouts::shared();
        assert_eq!(loadouts.profiles.len(), 10);
        for loadout in &loadouts.profiles {
            assert_eq!(loadout.items.len(), 13);
            for (slot, item) in loadout.items.iter().enumerate() {
                assert_eq!(usize::from(item.slot), slot);
                assert!(dictionary.fits(item.dict_id, item.slot));
            }
        }
        let name = |profile: usize, slot: u8| {
            let item = loadouts.profiles[profile].slot(slot).unwrap();
            dictionary.item(item.dict_id).unwrap().name.as_str()
        };
        assert_eq!(name(0, 0), "ren_helmet_1");
        assert_eq!(name(0, 2), "edge_torso_5");
        assert_eq!(name(0, 7), "ak_74u");
        assert_eq!(name(0, 8), "ammo_5.45x39_7n10");
        assert_eq!(name(0, 10), "spas_12");
        assert_eq!(name(2, 2), "ren_torso_6");
        assert_eq!(name(4, 2), "scav_torso_1");
        // A clip of each ammo, one of each piece of gear.
        assert_eq!(loadouts.profiles[0].slot(8).unwrap().count, 30);
        assert_eq!(loadouts.profiles[0].slot(11).unwrap().count, 15);
        assert_eq!(loadouts.profiles[0].slot(7).unwrap().count, 1);
        // Each ammo fits the weapon before it.
        for loadout in &loadouts.profiles {
            for (weapon, ammo) in [(7, 8), (7, 9), (10, 11), (10, 12)] {
                let (weapon, ammo) = (loadout.slot(weapon).unwrap(), loadout.slot(ammo).unwrap());
                assert!(dictionary.compatible(weapon.dict_id, ammo.dict_id));
            }
        }
    }

    #[test]
    fn tank_container_only_with_a_tank_and_artifact_container_only_as_the_container() {
        let skills = [(ARTIFACT_CONTAINER, 1), (TANK_CONTAINER, 1), (101, 2)];
        let pocket = KitPerks::ALL_TAKEN.with(SlotPerk::ArtifactContainer, PerkSlot::Declined);
        assert_eq!(kit_skills(&skills, KitPerks::ALL_TAKEN, true), skills);
        assert_eq!(kit_skills(&skills, KitPerks::ALL_TAKEN, false), [(ARTIFACT_CONTAINER, 1), (101, 2)]);
        assert_eq!(kit_skills(&skills, pocket, true), [(TANK_CONTAINER, 1), (101, 2)]);
        assert_eq!(kit_skills(&skills, pocket, false), [(101, 2)]);
    }

    #[test]
    fn tank_pocket_opens_a_pocket_only_beside_an_oxygen_tank() {
        let medicine = Dictionary::shared()
            .items
            .iter()
            .find(|item| item.category == MEDICINE_CATEGORY && item_params::item_params(item.dict_id).is_some())
            .unwrap()
            .dict_id;
        // The first pocket past the player's own: only Tank Pocket opens it.
        let pocket = usize::from(POCKET_SLOTS[item_params::player().pocket_slots_count as usize]);
        let mut harness = [0.0; skills::MODIFIERS];
        harness[technical_skills::MODIFIER] = technical_skills::weight(6) as f32; // Tank Pocket
        let none = [0.0; skills::MODIFIERS];
        let mut slots: [Option<(u16, u32)>; 23] = [None; 23];
        slots[pocket] = Some((medicine, 1));
        let kept = |modifiers, tank| KitLayout::of_block(&[], modifiers, tank).kept(&slots)[pocket];
        assert_eq!(kept(&harness, Some(TankTier::Basic)), Some((medicine, 1)));
        // The skill taken back, or no tank worn: the pocket goes.
        assert_eq!(kept(&none, Some(TankTier::Basic)), None);
        assert_eq!(kept(&harness, None), None);
    }

    #[test]
    fn the_tank_limits_both_harness_skills_in_the_lobby_and_match() {
        let dictionary = Dictionary::shared();
        for (name, bonus) in [("scav_oxygen_1", 1), ("edge_back_3", 2), ("ren_back_5", 2)] {
            let dict = dictionary.item_named(name).unwrap().dict_id;
            let loadout = Loadout::from_names(dictionary, [(3, name)]).unwrap();
            let mut skills = [0.0; skills::MODIFIERS];
            let base = KitLayout::of_kit([(dict, None)], &skills);
            for (digit, pockets, size) in [(6, bonus, 0), (7, 0, bonus)] {
                skills[technical_skills::MODIFIER] = 2.0 * technical_skills::weight(digit) as f32;
                let layout = KitLayout::of_kit([(dict, None)], &skills);
                assert_eq!(layout.pockets(), base.pockets() + pockets, "{name}");
                assert_eq!(layout.pocket_size(), base.pocket_size() + size, "{name}");
                let profile = MatchProfile::from_loadouts("p", 0, &[&loadout], skills, dictionary, 1);
                assert_eq!(KitLayout::of_match_kit(&profile.kits[0], &profile.items), layout);
                assert_eq!(match_kit_skills(&profile.kits[0], &profile.items), skills);
            }
        }
    }

    /// The test data's OZK-18KB, whose bonus is a pocket's unit (1170, as the Heavy armour's):
    /// its six pieces, by slot.
    const OZK: [(u8, &str); 6] = [
        (0, "ren_helmet_5"),
        (2, "ren_torso_5"),
        (3, "ren_back_5"),
        (4, "ren_legs_5"),
        (5, "ren_gloves_5"),
        (6, "ren_boots_5"),
    ];

    /// A kit in a whole set whose bonus is pocket depth has its pockets a unit deeper than its gear
    /// and skills make them; short of any piece, not: the pocket comes down to the smaller size and
    /// a pocket of the larger one fills to it again ([`KitLayout::followed`], as for any gear). A
    /// match kit's layout ([`KitLayout::of_match_kit`], its block the set's) is the same.
    #[test]
    fn a_whole_set_deepens_the_pockets_and_a_broken_one_does_not() {
        use skills::slot_modifier::{POCKET_SLOT_SIZE, POCKET_SLOTS as POCKETS};
        let dictionary = Dictionary::shared();
        let dict = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let medkit = dictionary
            .items
            .iter()
            .find(|item| item.category == MEDICINE_CATEGORY && pocket_share(item.dict_id) == item_params::PocketShare::Unit)
            .unwrap()
            .dict_id;
        let mut skills = [0.0; skills::MODIFIERS];
        skills[POCKETS] = 1.0;
        let layout = |pieces: &[(u8, &str)]| KitLayout::of_kit(pieces.iter().map(|&(_, name)| (dict(name), None)), &skills);
        let gear_only = |pieces: &[(u8, &str)]| {
            let modifications: Vec<(u32, bool)> = pieces.iter().flat_map(|&(_, name)| default_modifications(dict(name))).collect();
            KitLayout::of_block(&modifications, &skills, None)
        };
        let whole = layout(&OZK);
        assert_eq!(whole.pocket_size(), gear_only(&OZK).pocket_size() + 1);
        assert!(whole.pocket_size() < MAX_POCKET_UNITS);
        assert_eq!(whole.pockets(), gear_only(&OZK).pockets());
        let mut slots: [Option<(u16, u32)>; PROFILE_SLOTS] = [None; PROFILE_SLOTS];
        slots[usize::from(POCKET_SLOTS[0])] = Some((medkit, whole.pocket_size()));
        for off in 0..OZK.len() {
            let mut broken = OZK.to_vec();
            broken.remove(off);
            let broken = layout(&broken);
            assert_eq!(broken, gear_only(&OZK.iter().copied().filter(|&piece| piece != OZK[off]).collect::<Vec<_>>()), "without {}", OZK[off].1);
            // Off: the pocket holds what the smaller one does, the rest stays owned (the caller's).
            let off_kept = broken.followed(&whole, &slots);
            assert_eq!(off_kept[usize::from(POCKET_SLOTS[0])], Some((medkit, broken.pocket_size())));
            // Back on: a pocket left as it was fills to the larger size.
            assert_eq!(whole.followed(&broken, &off_kept), slots);
        }
        // A match kit of it: its block has the bonus, its layout is the kit's.
        let loadout = Loadout::from_names(dictionary, OZK).unwrap();
        let profile = MatchProfile::from_loadouts("p", 0, &[&loadout], skills, dictionary, 1);
        assert_eq!(profile.kits[0].modifiers[POCKET_SLOT_SIZE], skills[POCKET_SLOT_SIZE] + 1.0);
        assert_eq!(KitLayout::of_match_kit(&profile.kits[0], &profile.items), whole);
        assert_eq!(match_kit_skills(&profile.kits[0], &profile.items), skills);
        assert_eq!(pockets(&loadout).1, whole.pocket_size());
    }

    #[test]
    fn a_worn_tank_leaves_the_sixth_pocket_available() {
        let mut six = [0.0; skills::MODIFIERS];
        six[skills::slot_modifier::POCKET_SLOTS] =
            (MAX_POCKETS as u32 - item_params::player().pocket_slots_count) as f32;
        let medicine = Dictionary::shared()
            .items
            .iter()
            .find(|item| item.category == MEDICINE_CATEGORY && item_params::item_params(item.dict_id).is_some())
            .unwrap()
            .dict_id;
        let mut slots: [Option<(u16, u32)>; 23] = [None; 23];
        slots[18] = Some((medicine, 1));
        let worn = KitLayout::of_block(&[], &six, Some(TankTier::Standard));
        assert_eq!(worn.pockets(), 6);
        assert_eq!(worn.kept(&slots)[18], slots[18]);
    }

    #[test]
    fn toxic_smoke_and_bear_trap_take_one_and_a_half() {
        let find = |class: item_params::ItemClass| {
            Dictionary::shared()
                .items
                .iter()
                .find(|item| {
                    item_params::item_params(item.dict_id).is_some_and(|p| {
                        p.class == class && p.pocket_share == item_params::PocketShare::Unit
                    })
                })
                .unwrap()
                .dict_id
        };
        let (trap, smoke) = (find(item_params::ItemClass::TrapSet), find(item_params::ItemClass::GrenadeSet));
        let (smokes, traps) = (usize::from(POCKET_SLOTS[0]), usize::from(POCKET_SLOTS[1]));
        let mut slots: [Option<(u16, u32)>; 23] = [None; 23];
        slots[smokes] = Some((smoke, 5));
        slots[traps] = Some((trap, 5));
        // Two pockets of `size` units (the player's one and the skills' rest).
        let kit = |technical: f32, size: u32| {
            let mut modifiers = [0.0; skills::MODIFIERS];
            modifiers[skills::slot_modifier::POCKET_SLOTS] = 1.0;
            modifiers[skills::slot_modifier::POCKET_SLOT_SIZE] = size as f32 - 1.0;
            modifiers[technical_skills::MODIFIER] = technical;
            let kept = KitLayout::of_block(&[], &modifiers, None).kept(&slots);
            (kept[smokes].map(|(_, units)| units), kept[traps].map(|(_, units)| units))
        };
        let (toxic, bear) = (technical_skills::weight(13) as f32, -(technical_skills::LOW as f32));
        assert_eq!(kit(0.0, 4), (Some(4), Some(4)));
        assert_eq!(kit(toxic, 4), (Some(2), Some(4)));
        assert_eq!(kit(bear, 4), (Some(4), Some(2)));
        // The owner, 2026-11-23: "do the same with toxic smokes": five units hold three grenades.
        assert_eq!(kit(toxic, 5), (Some(3), Some(5)));
        // Both skills: each pocket by its own share.
        assert_eq!(kit(toxic + bear, 5), (Some(3), Some(3)));
        assert_eq!(kit(toxic + bear, 3), (Some(2), Some(2)));
        // The owner, 2026-11-22: "so you could take 3 traps": the largest pocket, five units.
        assert_eq!(kit(bear, 5), (Some(5), Some(3)));
    }

    /// The units of an item a pocket of 1..=5 holds: unchanged for every share of before, two in
    /// three for Bear Trap's trap (at least one, as a pair).
    #[test]
    fn a_pocket_holds_two_traps_in_three_units() {
        use item_params::PocketShare::*;
        let held = |share: item_params::PocketShare| (1..=MAX_POCKET_UNITS).map(|size| share.units_in(size)).collect::<Vec<_>>();
        assert_eq!(held(Unit), [1, 2, 3, 4, 5]);
        assert_eq!(held(Pair), [1, 1, 1, 2, 2]);
        assert_eq!(held(Whole), [1, 1, 1, 1, 1]);
        assert_eq!(held(ThreeHalves), [1, 1, 2, 2, 3]);
    }

    #[test]
    fn trophy_trap_gives_a_kit_without_traps_an_empty_slot() {
        let find = |class: item_params::ItemClass| {
            Dictionary::shared()
                .items
                .iter()
                .find(|item| item_params::item_params(item.dict_id).is_some_and(|p| p.class == class))
                .unwrap()
                .dict_id
        };
        let (trap, grenade) = (find(item_params::ItemClass::TrapSet), find(item_params::ItemClass::GrenadeSet));
        assert_eq!(trap_set_dict(), Some(trap));
        // Items by index: 0 the trap stack, 1 the grenades.
        let dict_of = |index: u16| [trap, grenade].get(usize::from(index)).copied();
        let mut skill = [0.0; skills::MODIFIERS];
        skill[technical_skills::MODIFIER] = technical_skills::weight(9) as f32;
        let mut grenades: [Option<(u16, u16)>; 23] = [None; 23];
        grenades[13] = Some((1, 2));
        assert_eq!(trophy_pocket(&grenades, &skill, 3, dict_of), Some(14));
        // No free pocket of those the kit opens, no skill, or traps in the kit: none.
        assert_eq!(trophy_pocket(&grenades, &skill, 1, dict_of), None);
        assert_eq!(trophy_pocket(&grenades, &[0.0; skills::MODIFIERS], 3, dict_of), None);
        let mut traps = grenades;
        traps[14] = Some((0, 2));
        assert_eq!(trophy_pocket(&traps, &skill, 3, dict_of), None);
    }

    #[test]
    fn three_profiles_are_over_the_carry_limit_and_dropped() {
        let loadouts = Loadouts::shared();
        let weights: Vec<f32> = loadouts.profiles.iter().map(Loadout::weight).collect();
        let expected = [32.35, 32.3, 38.4, 26.9, 19.3, 26.3, 22.3, 26.3, 26.3, 26.3];
        for (weight, expected) in weights.iter().zip(expected) {
            assert!((weight - expected).abs() < 0.01, "{weights:?}");
        }
        let fits: Vec<bool> = loadouts
            .profiles
            .iter()
            .map(Loadout::fits_carry_limit)
            .collect();
        assert_eq!(
            fits,
            [
                false, false, false, true, true, true, true, true, true, true
            ]
        );
        assert_eq!(loadouts.usable().count(), 7);
        assert!(loadouts.usable().all(|loadout| loadout.weight() <= 30.0));
    }

    #[test]
    fn the_starter_is_the_three_free_weapons_and_their_ammo() {
        let dictionary = Dictionary::shared();
        let name = |dict_id: u16| dictionary.item(dict_id).unwrap().name.as_str();
        let starter = starter();
        // Worn: the pistol and a clip, where they always were.
        assert_eq!(starter.items.len(), 2);
        let pistol = starter.slot(7).unwrap();
        let ammo = starter.slot(8).unwrap();
        assert_eq!(name(pistol.dict_id), "tt_33");
        assert_eq!((pistol.count, ammo.count), (1, 50));
        assert!(dictionary.compatible(pistol.dict_id, ammo.dict_id));
        // In the inventory: the Mosin and the PPSh-41, which fires the
        // pistol's ammo. Each weapon fits both weapon slots.
        let stash = starter_stash();
        let stashed: Vec<&str> = stash.iter().map(|&dict_id| name(dict_id)).collect();
        assert_eq!(stashed, ["mosin_nagant", "ppsh"]);
        let mosin_ammo = dictionary.item_named("ammo_7.62x54r_old").unwrap().dict_id;
        assert!(dictionary.compatible(stash[0], mosin_ammo));
        assert!(dictionary.compatible(stash[1], ammo.dict_id));
        for &weapon in stash {
            assert!(dictionary.fits(weapon, 7) && dictionary.fits(weapon, 10));
        }
        // The heaviest kit of them (the PPSh-41, the Mosin and a clip for
        // each) is far under the carry limit.
        let heaviest = Loadout::from_names(
            dictionary,
            [
                (7, "ppsh"),
                (8, "ammo_7.62x25"),
                (10, "mosin_nagant"),
                (11, "ammo_7.62x54r_old"),
            ],
        )
        .unwrap();
        assert!(heaviest.fits_carry_limit());
        // All are of level 0; the ammo is free (the weapons have the owner's
        // prices), and it is all the ammo of level 0 that is.
        let mut owned: Vec<u16> = starter.items.iter().map(|item| item.dict_id).collect();
        owned.extend(stash);
        owned.push(mosin_ammo);
        owned.sort_unstable();
        for &dict_id in &owned {
            assert_eq!(item_params::item_params(dict_id).unwrap().item_level, 0);
        }
        owned.retain(|&dict_id| dictionary.is_stack(dict_id));
        let free: Vec<u16> = dictionary
            .items
            .iter()
            .filter(|item| matches!(item.category, 8 | 13..=21) && !item.is_premium)
            .filter(|item| item.base_cost == 0)
            .filter(|item| {
                item_params::item_params(item.dict_id)
                    .is_some_and(|params| params.item_level == 0 && !params.kind.is_empty())
            })
            .map(|item| item.dict_id)
            .collect();
        assert_eq!(
            free,
            owned,
            "{:?}",
            free.iter().map(|&id| name(id)).collect::<Vec<_>>()
        );
        assert!(starter.fits_carry_limit());
        // Something that does not fit its slot is refused.
        assert!(Loadout::from_names(dictionary, [(0, "tt_33")]).is_err());
        assert!(Loadout::from_names(dictionary, [(7, "no_such_item")]).is_err());
    }

    /// The rusher kits of `tier` the game data in use can make.
    fn made_kits(tier: BotTier) -> impl Iterator<Item = RusherKit> {
        tier.rusher_kits()
            .iter()
            .copied()
            .filter(move |&kit| kit.worn_in(tier) == kit)
    }

    /// The equipment of `tier` with the default (old) rusher kit, what the
    /// tip's tests mean by a tier.
    fn eq(tier: BotTier) -> BotEquipment {
        BotEquipment::of(tier, RusherKits::default())
    }

    /// Every bot of every tier, role and kit, with each rusher kit the data
    /// can make, with the owner's kit `new` or without.
    fn every_kit_with(new: bool) -> Vec<(BotEquipment, BotRole, usize, Loadout)> {
        every_kit_in(new, false)
    }

    /// [`every_kit_with`], the armour wearing the upgrades if `upgrades`.
    fn every_kit_in(new: bool, upgrades: bool) -> Vec<(BotEquipment, BotRole, usize, Loadout)> {
        let mut all = Vec::new();
        for tier in BotTier::ALL {
            for rusher in made_kits(tier) {
                // With the tier's respirator too: every rule on a kit holds for the masked bots.
                for mask in BotMask::ALL.into_iter().filter(|mask| *mask == BotMask::Table || tier.top_mask().is_some()) {
                    let equipment = BotEquipment { tier, rusher, mask };
                    for role in BotRole::ALL {
                        for (k, kit) in bot_kits_in(equipment, role, new, upgrades)
                            .into_iter()
                            .enumerate()
                        {
                            all.push((equipment, role, k, kit));
                        }
                    }
                }
            }
        }
        all
    }

    /// Every bot of every tier, role and kit, of both kits.
    fn every_kit() -> Vec<(BotEquipment, BotRole, usize, Loadout)> {
        let mut all = every_kit_with(false);
        all.extend(every_kit_with(true));
        all
    }

    /// A kit puts at most one armour item on a hit box, and no item stands in a slot another worn item covers (the lobby's lock:
    /// `session` `relocate_covering`). The client **adds** the armour of every worn item on a box (`armor::on_holder_assigned` 0x33F0C0,
    /// `addss` at 0x33F2DD..0x33F2EA; `fx-zones-armour-re.md`), our damage rule takes the largest: the two agree only while a box
    /// has one item. A closed helmet over a respirator (`Masks::TopPlayers`) or an exo suit over a back or legs piece would part them.
    #[test]
    fn no_bot_kit_puts_two_armour_items_on_one_box() {
        let mut checked = 0;
        for (equipment, role, k, kit) in every_kit() {
            let armour: Vec<(u8, u16)> = kit
                .items
                .iter()
                .filter(|item| crate::v026g::damage::armour().iter().any(|a| a.dict_id == item.dict_id))
                .map(|item| (item.slot, item.dict_id))
                .collect();
            let who = named(equipment, role, k);
            for &(slot, dict_id) in &armour {
                for &(other_slot, other) in &armour {
                    if other != dict_id {
                        assert!(
                            !item_params::covered_slots(other).contains(&slot),
                            "{who}: the item in slot {other_slot} covers slot {slot}, which holds another item"
                        );
                    }
                }
            }
            let mut boxes: Vec<(&str, u16)> = Vec::new();
            for &(_, dict_id) in &armour {
                let Some(params) = crate::v026g::damage::armour().iter().find(|a| a.dict_id == dict_id) else {
                    continue;
                };
                for (hit_box, _, value) in &params.typed {
                    if *value > 0.0 && !boxes.contains(&(hit_box.as_str(), dict_id)) {
                        assert!(
                            boxes.iter().all(|&(b, d)| b != hit_box.as_str() || d == dict_id),
                            "{who}: two armour items give armour on {hit_box}"
                        );
                        boxes.push((hit_box.as_str(), dict_id));
                    }
                }
            }
            checked += 1;
        }
        assert!(checked > 100, "{checked} kits checked");
    }

    /// What names a bot in a message.
    fn named(equipment: BotEquipment, role: BotRole, k: usize) -> String {
        format!(
            "{} {} {role} kit {k}",
            equipment.tier,
            equipment.rusher.name()
        )
    }

    /// `matchmaking::kit_level` of a loadout: the highest
    /// `match_making_level` of what it holds, rounded.
    fn kit_level(kit: &Loadout) -> u8 {
        kit.items
            .iter()
            .map(|item| {
                item_params::item_params(item.dict_id)
                    .unwrap()
                    .match_making_level
            })
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn the_tier_follows_the_players_equipment_level() {
        // The owner's examples: 12 → 13-15, 8 → 9-10, 3 → 4-5.
        assert_eq!(BotTier::of_gear(12), BotTier::High);
        assert_eq!(BotTier::of_gear(8), BotTier::Mid);
        assert_eq!(BotTier::of_gear(3), BotTier::Low);
        for (gear, tier) in [
            (0, BotTier::Low),
            (5, BotTier::Low),
            (6, BotTier::Six),
            (7, BotTier::Mid),
            (10, BotTier::Mid),
            (11, BotTier::High),
            (15, BotTier::High),
        ] {
            assert_eq!(BotTier::of_gear(gear), tier, "{gear}");
        }
        assert_eq!(BotTier::Low.levels(), 4..=5);
        assert_eq!(BotTier::Six.levels(), 6..=6);
        // Bots::with_tiers uses the greatest tier for team difficulty.
        assert!(BotTier::Low < BotTier::Six && BotTier::Six < BotTier::Mid);
        assert_eq!(BotTier::Mid.levels(), 9..=10);
        assert_eq!(BotTier::High.levels(), 13..=15);
    }

    /// Each kit is of its tier's equipment level (the highest item; no
    /// item above the tier), fits its slots, holds nothing premium, and a
    /// player could carry it with no skills.
    #[test]
    fn every_bot_kit_is_of_its_tiers_level_and_within_the_carry_limit() {
        let dictionary = Dictionary::shared();
        let limit = item_params::player().max_carried_weight;
        for (equipment, role, k, kit) in &every_kit() {
            let (equipment, role, k) = (*equipment, *role, *k);
            let tier = equipment.tier;
            let at = named(equipment, role, k);
            assert!(
                tier.levels().contains(&kit_level(kit)),
                "{at}: {}",
                kit_level(kit)
            );
            for item in &kit.items {
                let entry = dictionary.item(item.dict_id).unwrap();
                assert!(
                    dictionary.fits(item.dict_id, item.slot),
                    "{at}: {}",
                    entry.name
                );
                assert!(!entry.is_premium, "{at}: {}", entry.name);
                let level = item_params::item_params(item.dict_id)
                    .unwrap()
                    .match_making_level;
                assert!(
                    level <= *tier.levels().end(),
                    "{at}: {} {level}",
                    entry.name
                );
                if !entry.is_stack {
                    assert_eq!(item.count, 1, "{at}: {}", entry.name);
                }
            }
            let mut slots: Vec<u8> = kit.items.iter().map(|item| item.slot).collect();
            slots.sort_unstable();
            slots.dedup();
            assert_eq!(slots.len(), kit.items.len(), "{at}: a slot twice");
            // A player with the carry path of the bots' skills (209 at five,
            // +10 kg) carries it; the skills' own test keeps it under the
            // capacity.
            let capacity =
                limit + BotSkillTier::for_gear_level(*tier.levels().end()).modifiers()[5];
            assert!(kit.weight() <= capacity, "{at}: {} kg", kit.weight());
        }
    }

    #[test]
    fn level_two_flanker_follows_the_dictionarys_ammo_choices() {
        let mut dictionary = Dictionary::shared().clone();
        let gun = dictionary.item_named("pp2000").unwrap().dict_id;
        let ammo = dictionary.item_named("ammo_9x19_7n21").unwrap().dict_id;
        dictionary.compatibility.retain(|&pair| pair != (gun, ammo) && pair != (ammo, gun));
        assert_eq!(BotTier::mid_gear(&dictionary).flanker.ammo, "ammo_9x19p_7n31");
        dictionary.compatibility.push((gun, ammo));
        dictionary.compatibility.sort_unstable();
        assert_eq!(BotTier::mid_gear(&dictionary).flanker.ammo, "ammo_9x19_7n21");
    }

    /// The owner's of 2026-10-23: each kit its own ammo, maxed. The slot
    /// holds the most the kit's ammo bags take (the lobby's rule,
    /// [`ammo_max`]: one bag more would hold more), and the item's storage
    /// [`BOT_AMMO_LIVES`] times that.
    #[test]
    fn every_kits_ammo_is_the_most_its_bags_take() {
        let dictionary = Dictionary::shared();
        let name = |dict_id: u16| dictionary.item(dict_id).unwrap().name.as_str();
        let kits = [(false, every_kit_with(false)), (true, every_kit_with(true))];
        for (new, (equipment, role, k, kit)) in kits
            .iter()
            .flat_map(|(new, kits)| kits.iter().map(move |each| (*new, each)))
        {
            let (equipment, role, k) = (*equipment, *role, *k);
            let tier = equipment.tier;
            let at = format!("{} (owner's kit {new})", named(equipment, role, k));
            let weapon = kit.slot(7).unwrap();
            assert!(kit.slot(10).is_none(), "{at}: no weapon 2");
            let armour: Vec<&str> = kit
                .items
                .iter()
                .filter(|item| item.slot <= 6)
                .map(|item| name(item.dict_id))
                .collect();
            let bags = bot_ammo_bags(tier, armour.iter().copied(), new);
            assert!(bags >= item_params::player().ammo_bags_count, "{at}");
            // The owner's kit: skill 109's bag on top of the armour's.
            assert_eq!(
                bags,
                ammo_bags(armour.iter().copied()) + u32::from(new),
                "{at}"
            );
            for slot in BOT_AMMO_SLOTS {
                let ammo = kit.slot(slot).unwrap();
                assert!(dictionary.compatible(weapon.dict_id, ammo.dict_id), "{at}");
                let most = ammo_max(name(ammo.dict_id), bags);
                assert_eq!(ammo.count, most, "{at}");
                assert!(ammo_max(name(ammo.dict_id), bags + 2) > most, "{at}");
                assert!(ammo.count >= item_params::shop_unit(ammo.dict_id), "{at}");
                assert_eq!(ammo.stored, ammo.count * BOT_AMMO_LIVES, "{at}");
            }
            // No other ammo slot is used.
            for slot in [8, 9, 11, 12, 19, 20, 21, 22] {
                if !BOT_AMMO_SLOTS.contains(&slot) {
                    assert!(kit.slot(slot).is_none(), "{at}: slot {slot}");
                }
            }
        }
        // The lobby's numbers: five bags of 9x19 (clips of 50) with the
        // light torso, four of 5.45x39 (30) with the support's; skill 109's
        // bag is the last of each.
        let rounds_with = |tier, role, new| {
            let items = bot_kit_items_with(eq(tier), role, 0, new);
            items.iter().find(|item| item.slot == 8).unwrap().count
        };
        let rounds = |tier, role| rounds_with(tier, role, true);
        let old_rounds = |tier, role| rounds_with(tier, role, false);
        assert_eq!(rounds(BotTier::Low, BotRole::Flanker), 250);
        assert_eq!(rounds(BotTier::Low, BotRole::Support), 120);
        assert_eq!(rounds(BotTier::Low, BotRole::Rusher), 75);
        assert_eq!(rounds(BotTier::Low, BotRole::Camper), 40);
        // Today's kit: a bag less.
        assert_eq!(old_rounds(BotTier::Low, BotRole::Flanker), 200);
        assert_eq!(old_rounds(BotTier::Low, BotRole::Support), 90);
        assert_eq!(old_rounds(BotTier::Low, BotRole::Rusher), 60);
        assert_eq!(old_rounds(BotTier::Low, BotRole::Camper), 30);
    }

    /// Three kits a bot (at least two: the owner's of 2026-10-23), each
    /// with another weapon and another ammo, so a kit chosen when one is
    /// spent is full; the rest (armour, pockets, keys) the same.
    #[test]
    fn every_bot_has_three_kits_of_different_weapons_and_ammo() {
        for tier in BotTier::ALL {
            for rusher in made_kits(tier) {
                // Only level 6 shares an ammo type across two roles. The
                // pairwise assertions below cover all three kits per bot.
                let mut ammo: Vec<&str> = BotRole::ALL
                    .iter()
                    .map(|&role| tier.gear().of_kit(role, rusher).ammo)
                    .collect();
                ammo.sort_unstable();
                ammo.dedup();
                assert_eq!(ammo.len(), if tier == BotTier::Six { 3 } else { 4 }, "{tier} {}", rusher.name());
                let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
                for (role, new) in BotRole::ALL
                    .into_iter()
                    .flat_map(|role| [(role, false), (role, true)])
                {
                    let owned = bot_kits_with(equipment, role, new);
                    let kits: Vec<&Loadout> = owned.iter().collect();
                    assert!(kits.len() >= 2);
                    assert!(kits.len() <= super::super::match_msgs::static_info::MAX_KITS);
                    assert_eq!(role.kit_roles()[0], role);
                    for (a, first) in kits.iter().enumerate() {
                        for second in &kits[a + 1..] {
                            let at = named(equipment, role, a);
                            assert_ne!(first.slot(7), second.slot(7), "{at}: one weapon");
                            assert_ne!(
                                first.slot(8).unwrap().dict_id,
                                second.slot(8).unwrap().dict_id,
                                "{at}: one ammo"
                            );
                            let rest = |kit: &Loadout| -> Vec<SlotItem> {
                                kit.items
                                    .iter()
                                    .filter(|item| {
                                        item.slot != 7 && !BOT_AMMO_SLOTS.contains(&item.slot)
                                    })
                                    .copied()
                                    .collect()
                            };
                            assert_eq!(rest(first), rest(second), "{at}");
                        }
                    }
                    // Each kit's weapon is its kit role's.
                    let dictionary = Dictionary::shared();
                    for (kit, kit_role) in kits.iter().zip(role.kit_roles()) {
                        let weapon = dictionary.item(kit.slot(7).unwrap().dict_id).unwrap();
                        assert_eq!(weapon.name, tier.gear().of_kit(kit_role, rusher).weapon);
                    }
                }
            }
        }
    }

    /// The respirator the top players of a tier wear is worn by every role of the tier in the mask slot,
    /// replacing the table's mask (9-10's support-side `ren_mask_2`, 13-15's `ren_mask_5`), and only when asked
    /// (`Masks`): off, the kits are the tables' as they were. The tier's own is the top players' modal one
    /// (`BotTier::top_mask`); the lowest tier's top players mostly wear none, so it has none. A profile made
    /// with the mask says its equipment back (`bot_equipment_of`).
    #[test]
    fn the_top_players_respirator_is_worn_by_every_role_when_asked_and_by_none_otherwise() {
        let on = RusherKits {
            masks: Masks::TopPlayers,
            ..RusherKits::default()
        };
        assert_eq!(Masks::parse("top"), Ok(Masks::TopPlayers));
        assert_eq!(Masks::parse(""), Ok(Masks::Off));
        assert!(Masks::parse("all").is_err());
        assert_eq!(BotEquipment::of(BotTier::Low, on).mask, BotMask::Table, "the lowest tier has none");
        assert_eq!(BotEquipment::of(BotTier::Low, on).worn_mask(), None);
        for (tier, mask) in [(BotTier::Mid, "ren_mask_3"), (BotTier::High, "edge_resp_3")] {
            let masked = BotEquipment::of(tier, on);
            let plain = BotEquipment::of(tier, RusherKits::default());
            assert_eq!(masked.mask, BotMask::TiersTop);
            assert_eq!(masked.worn_mask(), Some(Mask(mask)));
            assert_eq!(plain.mask, BotMask::Table);
            for role in BotRole::ALL {
                let with = tier_armour(masked, role);
                assert!(with.contains(&mask), "{tier} {role}: {with:?}");
                assert_eq!(with.iter().filter(|name| name.contains("mask") || name.contains("resp")).count(), 1);
                let without = tier_armour(plain, role);
                assert!(!without.contains(&mask), "{tier} {role}: {without:?}");
                // Only the mask slot differs.
                let strip = |names: &[&str]| names.iter().filter(|n| !n.contains("mask") && !n.contains("resp")).count();
                assert_eq!(strip(&with), strip(&without), "{tier} {role}");
                // The profile says the equipment back.
                let profile = bot_profile(3, 0, role, masked);
                assert_eq!(bot_equipment_of(&profile).map(|(e, r)| (e.mask, r)), Some((BotMask::TiersTop, role)));
                let profile = bot_profile(3, 0, role, plain);
                assert_eq!(bot_equipment_of(&profile).map(|(e, r)| (e.mask, r)), Some((BotMask::Table, role)));
            }
        }
    }

    /// The names of the armour `role` wears in `tier`.
    fn tier_armour(equipment: BotEquipment, role: BotRole) -> Vec<&'static str> {
        worn(equipment, role, true)
            .into_iter()
            .map(|(_, name)| name)
            .collect()
    }

    /// [`bot_pockets`] fills its room in order: the medicine to the room's units, a trap role's traps, the radio (always
    /// last), then a grenade; only the pockets the room opens (the 0.21d kits open one or two).
    #[test]
    fn a_bots_pockets_fill_their_room_in_order() {
        let names = |role, open, medicine| -> Vec<(u8, &str, u32)> {
            bot_pockets(role, BotPocketRoom { open, medicine, size: 2 }, true)
                .iter()
                .map(|item| (item.slot, item.name, item.count))
                .collect()
        };
        let (m, b, t, r, g) = (BOT_MEDKIT.name, BOT_BANDAGES.name, BOT_TRAP.name, BOT_RADIO.name, BOT_GRENADE.name);
        assert_eq!(names(BotRole::Flanker, 1, 2), [(13, m, 2)]);
        assert_eq!(names(BotRole::Support, 2, 2), [(13, m, 2), (14, b, 2)]);
        assert_eq!(names(BotRole::Flanker, 3, 2), [(13, m, 2), (14, b, 2), (15, t, 2)]);
        assert_eq!(names(BotRole::Support, 3, 2), [(13, m, 2), (14, b, 2), (15, r, 1)]);
        assert_eq!(names(BotRole::Flanker, 4, 2), [(13, m, 2), (14, b, 2), (15, t, 2), (16, r, 1)]);
        assert_eq!(names(BotRole::Support, 4, 2), [(13, m, 2), (14, b, 2), (15, g, 1), (16, r, 1)]);
        // A fifth pocket (Deep Pockets): a trap role's grenade, before the radio; the support has nothing more to fill.
        for open in [5, 6] {
            assert_eq!(names(BotRole::Camper, open, 3), [(13, m, 3), (14, b, 3), (15, t, 2), (16, g, 1), (17, r, 1)]);
            assert_eq!(names(BotRole::Support, open, 3), [(13, m, 3), (14, b, 3), (15, g, 1), (16, r, 1)]);
        }
    }

    #[test]
    fn the_bots_kit_has_a_pocket_for_each_thing_it_uses() {
        let dictionary = Dictionary::shared();
        let params = |dict_id: u16| item_params::item_params(dict_id).unwrap();
        for (equipment, role, k, kit) in &every_kit_with(true) {
            let (equipment, role, k) = (*equipment, *role, *k);
            let tier = equipment.tier;
            let at = named(equipment, role, k);
            let (count, size) = pockets(kit);
            let armour = tier_armour(equipment, role);
            let layout = bot_layout(tier, armour.iter().copied(), true);
            assert_eq!((count, size), (layout.pockets(), layout.pocket_size()), "{at}");
            let fourth = matches!(
                (tier, role),
                (BotTier::High, _)
                    | (BotTier::Mid, BotRole::Rusher | BotRole::Support)
                    | (BotTier::Low, BotRole::Support)
            );
            let expected = match (tier, role) {
                (BotTier::Six, BotRole::Rusher | BotRole::Support) => (1, 1),
                (BotTier::Six, BotRole::Flanker | BotRole::Camper) => (2, 1),
                _ if fourth => (4, 2),
                _ => (3, 2),
            };
            assert_eq!((count, size), expected, "{at}");
            let open = &POCKET_SLOTS[..count as usize];
            for item in kit
                .items
                .iter()
                .filter(|item| POCKET_SLOTS.contains(&item.slot))
            {
                assert!(open.contains(&item.slot), "{at}: slot {}", item.slot);
                // A grenade is one unit by the owner's rule; any other stack fills what its share lets in
                // (main's `PocketShare`: a whole-pocket item 1, an RGD-5 half the pocket).
                let most = if params(item.dict_id).kind == "grenade" {
                    1
                } else {
                    params(item.dict_id).pocket_share.units_in(size)
                };
                assert_eq!(item.count, most, "{at}: slot {}", item.slot);
            }
            let mut types: Vec<u16> = kit
                .items
                .iter()
                .filter(|item| POCKET_SLOTS.contains(&item.slot))
                .map(|item| item.dict_id)
                .collect();
            let pocketed = types.len();
            types.sort_unstable();
            types.dedup();
            assert_eq!(types.len(), pocketed, "{at}: a type in two pockets");

            // The keys: weapon 1 its bit; the medkit is quick use 1, the
            // first filled slot of the client's order; the grenade is the
            // first one in the pockets.
            let filled: Vec<u8> = QUICK_USE_ORDER
                .iter()
                .copied()
                .filter(|&slot| kit.slot(slot).is_some())
                .collect();
            let bit = BOT_MEDKIT.input_bit.unwrap();
            assert_eq!(
                filled[usize::from(bit - QUICK_USE_FIRST_BIT)],
                BOT_MEDKIT.slot,
                "{at}"
            );
            let first_grenade = POCKET_SLOTS.iter().copied().find(|&slot| {
                kit.slot(slot)
                    .is_some_and(|item| params(item.dict_id).kind == "grenade")
            });
            // The support has one grenade where a fourth pocket is open, the
            // others none; the radio takes the last pocket there is.
            let grenade = (role == BotRole::Support && fourth).then_some(BOT_GRENADE.slot);
            assert_eq!(first_grenade, grenade, "{at}");
            assert_eq!(grenades_in(kit), u32::from(grenade.is_some()), "{at}");
            let has = |kind: &str| {
                kit.items
                    .iter()
                    .any(|item| params(item.dict_id).kind == kind)
            };
            assert_eq!(has("booster"), count >= 3 && (!role.carries_traps() || fourth), "{at}");
            assert_eq!(has("trap"), count >= 3 && role.carries_traps(), "{at}");
            // The keys are the ranks among the filled pockets that are no
            // booster: the medkit 1, the bandages 2, the trap 3.
            let mut rank = 0_u8;
            for &slot in &POCKET_SLOTS {
                let Some(item) = kit.slot(slot) else { continue };
                if params(item.dict_id).kind == "booster" {
                    continue;
                }
                rank += 1;
                let name = dictionary.item(item.dict_id).unwrap().name.as_str();
                for each in [BOT_MEDKIT, BOT_BANDAGES, BOT_TRAP] {
                    if each.name == name {
                        assert_eq!(each.input_bit, Some(QUICK_USE_FIRST_BIT + rank - 1), "{at}");
                    }
                }
            }
            let items = bot_kit_items(equipment, role, k);
            assert_eq!(items[0].slot, 7);
            assert_eq!(items[0].input_bit, Some(WEAPON_1_BIT));
        }
        assert_eq!(pockets(starter()), (1, 1));
        assert_eq!(BOT_RADIO.input_bit, None);
        assert_eq!(BOT_GRENADE.input_bit, Some(GRENADE_BIT));

        // What each is.
        let owned = bot_kits_with(eq(BotTier::Mid), BotRole::Support, true);
        let kit = &owned[0];
        let find = |item: BotKitItem| {
            kit.items
                .iter()
                .find(|each| dictionary.item(each.dict_id).unwrap().name == item.name)
                .unwrap()
        };
        let kind = |item: BotKitItem| params(find(item).dict_id).kind;
        assert_eq!(kind(BOT_MEDKIT), "drugs");
        assert_eq!(kind(BOT_BANDAGES), "drugs");
        assert_eq!(kind(BOT_RADIO), "booster");
        assert_eq!(kind(BOT_GRENADE), "grenade");
        let flanker = bot_kits_with(eq(BotTier::Low), BotRole::Flanker, true);
        let trap = flanker[0]
            .items
            .iter()
            .find(|each| dictionary.item(each.dict_id).unwrap().name == BOT_TRAP.name)
            .unwrap();
        assert_eq!(params(trap.dict_id).kind, "trap");
        let radio = find(BOT_RADIO).dict_id;
        assert_eq!(params(radio).default_modifications, [1220]);
        assert!((default_modifier(radio, "respawn_time_modifier") + 0.2).abs() < 1e-6);
        // The frag grenade is the lowest one; the other is smoke.
        let grenades: Vec<(&str, u8)> = dictionary
            .items
            .iter()
            .filter(|item| params(item.dict_id).kind == "grenade")
            .map(|item| (item.name.as_str(), params(item.dict_id).item_level))
            .collect();
        assert_eq!(grenades, [("rgd-5", 3), ("rdg-m", 6)]);

        // The lowest tier's pocket gear is the cheapest that opens the two
        // more pockets needed: of every pair of pieces for two slots (or
        // one piece) that sell for silver.
        let pocket_gear: Vec<(u8, u16, u32, f32)> = dictionary
            .items
            .iter()
            .filter(|item| !item.is_premium)
            .filter_map(|item| {
                let slot = (0..7).find(|&slot| dictionary.fits(item.dict_id, slot))?;
                let pockets = default_modifier(item.dict_id, "pocket_slots_modifier");
                (pockets > 0.0).then_some((slot, item.dict_id, item.base_cost, pockets))
            })
            .collect();
        let mut cheapest = u32::MAX;
        for (i, a) in pocket_gear.iter().enumerate() {
            if a.3 >= 2.0 {
                cheapest = cheapest.min(a.2);
            }
            for b in &pocket_gear[i + 1..] {
                if a.0 != b.0 && a.3 + b.3 >= 2.0 {
                    cheapest = cheapest.min(a.2 + b.2);
                }
            }
        }
        let cost = |slot: u8| {
            dictionary
                .item(kit.slot(slot).unwrap().dict_id)
                .unwrap()
                .base_cost
        };
        assert_eq!(cost(3) + cost(4), cheapest);
        assert_eq!((cost(3), cost(4)), (6650, 6830));
    }

    /// The rusher of each tier as its table says. The lowest tier's is a
    /// shotgun; in the higher tiers an SMG (category 15, what 12 and more
    /// players of the tier carry most: `fact-rusher-kits`), and the other
    /// kits are the SPAS-12 and the other SMG. A weapon the data lacks says
    /// nothing: the repo's test data has no `fn_p90` or `kriss_vector`
    /// (`on_the_live_data_...` has them).
    fn the_rushers_weapons_are_the_tables() {
        let dictionary = Dictionary::shared();
        let category = |name: &str| dictionary.item_named(name).map(|item| item.category);
        let is = |name: &str, wanted: &[u8]| category(name).is_none_or(|it| wanted.contains(&it));
        let rusher = |tier: BotTier, kit| tier.gear().rusher_gear(kit).weapon;
        assert_eq!(rusher(BotTier::Low, RusherKit::Control), "mp_153");
        assert_eq!(BotTier::Low.rusher_kits(), [RusherKit::Control]);
        assert_eq!(rusher(BotTier::Six, RusherKit::Control), "akmn");
        assert_eq!(BotTier::Six.rusher_kits(), [RusherKit::Control]);
        for (tier, smg, alt) in [
            (BotTier::Mid, "sr2m", "ump45"),
            (BotTier::High, "fn_p90", "kriss_vector"),
        ] {
            assert_eq!(rusher(tier, RusherKit::Smg), smg, "{tier}");
            assert_eq!(tier.gear().rusher.weapon, "spas_12", "{tier}");
            assert_eq!(rusher(tier, RusherKit::Alt), alt, "{tier}");
            assert!(is(smg, &[15]) && is(alt, &[15]), "{tier}");
            for shotgun in [RusherKit::Slug, RusherKit::Helmet, RusherKit::Control] {
                assert_eq!(rusher(tier, shotgun), "spas_12", "{tier}");
            }
        }
        assert!(is("spas_12", &[14]));
    }

    /// `SRP_BOT_KIT` off: the kit the bots had before the owner's of
    /// 2026-10-26, piece for piece.
    #[test]
    fn the_switch_off_gives_todays_kit_back() {
        let dictionary = Dictionary::shared();
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                for k in 0..3 {
                    let at = format!("{tier} {role} kit {k}");
                    let old = bot_kit_items_with(eq(tier), role, k, false);
                    let new = bot_kit_items_with(eq(tier), role, k, true);
                    // The pockets: medkits, radio, grenades, as before.
                    if tier != BotTier::Six {
                        assert_eq!(&old[old.len() - 3..], BOT_POCKETS, "{at}");
                    }
                    // The ammo: skill 109's bag less.
                    let rounds = |items: &[BotKitItem]| {
                        items.iter().find(|item| item.slot == 8).unwrap().count
                    };
                    assert!(rounds(&old) <= rounds(&new), "{at}");
                    // The armour: the three pieces swapped back, nothing else.
                    let armour = |items: &[BotKitItem]| -> Vec<(u8, &str)> {
                        items
                            .iter()
                            .filter(|item| item.slot <= 6)
                            .map(|item| (item.slot, item.name))
                            .collect()
                    };
                    let (a_old, a_new) = (armour(&old), armour(&new));
                    assert_eq!(a_old.len(), a_new.len(), "{at}");
                    for (before, now) in a_old.iter().zip(&a_new) {
                        if before != now {
                            let legacy = [
                                ("edge_back_5", "bm_back_1"),
                                ("edge_torso_3", "edge_hunter_torso_1"),
                                ("edge_torso_2", "ren_torso_3"),
                            ];
                            assert!(legacy.contains(&(before.1, now.1)), "{at}: {before:?}");
                        }
                    }
                    let layout = bot_layout(tier, a_old.iter().map(|&(_, name)| name), false);
                    let held = old.iter().filter(|item| POCKET_SLOTS.contains(&item.slot));
                    assert_eq!(held.clone().count(), BOT_POCKETS.len().min(layout.pockets() as usize), "{at}");
                    for (item, expected) in held.zip(BOT_POCKETS) {
                        assert_eq!(item.name, expected.name, "{at}");
                        assert_eq!(item.count, expected.count.min(layout.pocket_size()), "{at}");
                    }
                    for item in &old {
                        assert!(dictionary.item_named(item.name).is_some(), "{at}");
                    }
                }
            }
        }
        // The legacy pieces are the ones the tables name, so the three
        // swaps changed exactly the pieces the tests above name.
        assert_eq!(
            worn(eq(BotTier::High), BotRole::Camper, false)[3].1,
            "edge_back_5"
        );
        assert_eq!(worn(eq(BotTier::High), BotRole::Camper, true)[3].1, "bm_back_1");
        assert_eq!(
            worn(eq(BotTier::Mid), BotRole::Rusher, false)[1].1,
            "edge_torso_3"
        );
        assert_eq!(
            worn(eq(BotTier::Mid), BotRole::Support, false)[1].1,
            "edge_torso_2"
        );
        assert_eq!(
            worn(eq(BotTier::Mid), BotRole::Flanker, false),
            worn(eq(BotTier::Mid), BotRole::Flanker, true)
        );
    }

    /// The owner's SAFE SET (2026-10-26): weight, carry, movement speed and
    /// stamina upgrades only, each one a bot's piece takes, one at 4-5 and
    /// two at 9-10 and 13-15, in every kit and on the wire.
    #[test]
    fn the_bots_wear_only_the_safe_upgrades_their_pieces_take() {
        use super::super::match_msgs::static_info::MatchProfile;
        use super::super::modifications::{MAX_RANK, Modifications};
        use super::super::skills::MODIFIERS;

        let table = Modifications::shared();
        // Modification types: 7 weapon weight, 18 gear weight, 22 stamina
        // regeneration, 23 movement speed, 24 carry, 28 stamina spent.
        let safe = [7, 18, 22, 23, 24, 28];
        for (tier, role, slot, mods) in BOT_UPGRADES {
            let at = format!("{tier} {role} slot {slot}");
            assert!(!mods.is_empty() && mods.len() <= MAX_RANK, "{at}");
            for &id in mods {
                let row = table.modification(id).expect("a modification");
                assert!(safe.contains(&row.kind), "{at}: {id} is type {}", row.kind);
            }
        }
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                let upgrades: usize = BOT_UPGRADES
                    .iter()
                    .filter(|row| (row.0, row.1) == (tier, role))
                    .map(|row| row.3.len())
                    .sum();
                assert_eq!(
                    upgrades,
                    if matches!(tier, BotTier::Low | BotTier::Six) { 1 } else { 2 },
                    "{tier} {role}"
                );
            }
        }
        let dictionary = Dictionary::shared();
        // Without the switch the armour is plain, whichever kit.
        for (equipment, role, k, kit) in &every_kit() {
            for item in &kit.items {
                assert!(
                    item.mods.is_empty(),
                    "{} {role} kit {k}",
                    equipment.tier
                );
            }
        }
        let mut with = every_kit_in(false, true);
        with.extend(every_kit_in(true, true));
        for (equipment, role, k, kit) in &with {
            let (equipment, role, k) = (*equipment, *role, *k);
            let tier = equipment.tier;
            let at = named(equipment, role, k);
            for item in &kit.items {
                let wanted = if item.slot <= 7 {
                    bot_upgrades_with(tier, role, item.slot, true)
                } else {
                    &[]
                };
                assert_eq!(item.mods, wanted, "{at}: slot {}", item.slot);
                // Each fits its piece beside what the piece holds.
                let mut held = Vec::new();
                for &id in item.mods {
                    assert!(
                        table.fits(item.dict_id, &held, id),
                        "{at}: {id} on {}",
                        dictionary.item(item.dict_id).unwrap().name
                    );
                    held.push(id);
                }
            }
            // On the wire: the profile's item carries them.
            let profile =
                MatchProfile::from_loadouts("Bot-1", 0, &[kit], [0.0; MODIFIERS], dictionary, 1);
            for item in &kit.items {
                let (index, _) = profile.kits[0].slots[usize::from(item.slot)].unwrap();
                let wire: Vec<(u32, bool)> = item.mods.iter().map(|&id| (id, false)).collect();
                assert_eq!(
                    profile.items[usize::from(index)].modifications,
                    wire,
                    "{at}"
                );
            }
        }
        // Off: the plain armour.
        for (tier, role, slot, _) in BOT_UPGRADES {
            assert!(bot_upgrades_with(tier, role, slot, false).is_empty());
        }
        // The reading back is the same with or without them.
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                let profile = MatchProfile::from_loadouts(
                    "Bot-1",
                    0,
                    &bot_kits(eq(tier), role),
                    [0.0; MODIFIERS],
                    dictionary,
                    1,
                );
                assert_eq!(bot_of(&profile), Some((tier, role)));
            }
        }
    }

    /// The owner's decisions of 2026-10-27: nothing at 4-5; reload speed on
    /// the weapon of the rusher and the flanker (type 5, `2042` at 9-10,
    /// `2043` at 13-15) and, at 13-15, gloves with reload speed (type 26,
    /// `1142`); weight on the weapon of the support and the camper (type 7,
    /// `2061`, `2062`). Each fits the piece it is on, in every kit.
    #[test]
    fn the_weapon_and_glove_upgrades_are_the_owners_set_and_fit() {
        use super::super::modifications::Modifications;
        let table = Modifications::shared();
        let want = |tier: BotTier, role: BotRole, slot: u8| -> Option<(u32, u8)> {
            let light = matches!(role, BotRole::Rusher | BotRole::Flanker);
            match (tier, slot, light) {
                (BotTier::Mid, 7, true) => Some((2042, 5)),
                (BotTier::High, 7, true) => Some((2043, 5)),
                (BotTier::High, 5, true) => Some((1142, 26)),
                (BotTier::Mid, 7, false) => Some((2062, 7)),
                (BotTier::High, 7, false) => Some((2062, 7)),
                _ => None,
            }
        };
        let mut rows = 0;
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                for slot in [5, 7] {
                    let given = bot_upgrades_with(tier, role, slot, true);
                    match want(tier, role, slot) {
                        None => assert!(given.is_empty(), "{tier} {role} slot {slot}: {given:?}"),
                        Some((id, kind)) => {
                            assert_eq!(given, &[id], "{tier} {role} slot {slot}");
                            assert_eq!(table.modification(id).unwrap().kind, kind, "{id}");
                            rows += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(rows, BOT_WEAPON_UPGRADES.len());
        let mut with = every_kit_in(false, true);
        with.extend(every_kit_in(true, true));
        for (equipment, role, k, kit) in &with {
            for slot in [5, 7] {
                let Some((id, _)) = want(equipment.tier, *role, slot) else {
                    continue;
                };
                let at = named(*equipment, *role, *k);
                let item = kit
                    .items
                    .iter()
                    .find(|item| item.slot == slot)
                    .unwrap_or_else(|| panic!("{at}: nothing in slot {slot}"));
                assert_eq!(item.mods, &[id], "{at}: slot {slot}");
                assert!(table.fits(item.dict_id, &[], id), "{at}: {id} on slot {slot}");
            }
        }
        // Off: the weapon is plain, whichever kit.
        for (equipment, role, k, kit) in &every_kit() {
            let weapon = kit.items.iter().find(|item| item.slot == 7).unwrap();
            assert!(weapon.mods.is_empty(), "{}", named(*equipment, *role, *k));
        }
    }

    /// The traps a kit carries: the flankers' and rushers' stack in the third pocket with the quick-use bit of rank 3
    /// (bit 16); none in the supports', the campers' or the old pockets.
    #[test]
    fn a_kit_says_which_traps_it_carries() {
        for (equipment, role, k, kit) in &every_kit_in(true, false) {
            let at = named(*equipment, *role, *k);
            let wanted = (role.carries_traps() && equipment.tier != BotTier::Six).then_some((2, QUICK_USE_FIRST_BIT + 2));
            assert_eq!(bot_trap(kit), wanted, "{at}");
        }
        for (equipment, role, k, kit) in &every_kit_in(false, false) {
            assert_eq!(bot_trap(kit), None, "{}", named(*equipment, *role, *k));
        }
    }

    #[test]
    fn each_role_has_its_weapon_and_armour() {
        let dictionary = Dictionary::shared();
        let params = |name: &str| {
            item_params::item_params(dictionary.item_named(name).unwrap().dict_id).unwrap()
        };
        let low = |role: BotRole| BotTier::Low.gear().of(role).weapon;
        // The top players' picks at levels 4-5 (pvb-tiers.md), but the
        // assault rifle, which is the lowest that sells for silver.
        assert_eq!(low(BotRole::Flanker), "vityaz");
        assert_eq!(low(BotRole::Support), "ak_74u");
        assert_eq!(low(BotRole::Rusher), "mp_153");
        assert_eq!(low(BotRole::Camper), "rem_700");
        assert_eq!(TIER_9_10.support.weapon, "akmn");
        // The kinds in every tier: an SMG or a compact rifle, an assault
        // rifle, the rusher's (below), the sniper category. A weapon the
        // data lacks says nothing: the repo's test data has no `fn_p90` or
        // `kriss_vector` (`on_the_live_data_...` has them).
        let category = |name: &str| dictionary.item_named(name).map(|item| item.category);
        let is = |name: &str, wanted: &[u8]| category(name).is_none_or(|it| wanted.contains(&it));
        for tier in BotTier::ALL {
            let gear = tier.gear();
            assert!(is(gear.flanker.weapon, &[8, 15]), "{tier}");
            assert!(is(gear.support.weapon, &[8]), "{tier}");
            if tier == BotTier::Six {
                assert_eq!(gear.camper.weapon, "sks");
                assert!(is(gear.camper.weapon, &[8]));
            } else {
                assert!(is(gear.camper.weapon, &[13]), "{tier}");
            }
        }
        the_rushers_weapons_are_the_tables();
        assert_eq!(params("vityaz").kind, "wpn_smg");
        let lowest = |category: u8| {
            dictionary
                .items
                .iter()
                .filter(|item| item.category == category && !item.is_premium)
                .map(|item| item_params::item_params(item.dict_id).unwrap().item_level)
                .min()
                .unwrap()
        };
        assert_eq!(params("ak_74u").item_level, lowest(8));
        // The shotgun of the higher tiers' other kits is the highest there is in
        // the test data (the live data has the 0.29a3 shotguns of level 12).
        let highest = dictionary
            .items
            .iter()
            .filter(|item| item.category == 14 && !item.is_premium)
            .map(|item| item_params::item_params(item.dict_id).unwrap().item_level)
            .max()
            .unwrap();
        assert_eq!(
            item_params::item_params(dictionary.item_named("spas_12").unwrap().dict_id)
                .unwrap()
                .item_level,
            highest
        );
        // Light armour for the rusher and the flanker, heavier for the
        // support and the camper, in the lowest tier.
        let armour = |role: BotRole| -> f32 {
            BotTier::Low
                .gear()
                .of(role)
                .armour
                .iter()
                .map(|&(_, name)| params(name).weight)
                .sum()
        };
        for light in [BotRole::Rusher, BotRole::Flanker] {
            for heavy in [BotRole::Support, BotRole::Camper] {
                assert!(armour(light) < armour(heavy), "{light} {heavy}");
            }
        }
    }

    /// What `kit` of `tier`'s rusher is made of: weapon 1 and its ammo, the
    /// rounds of a life (what the ammo bags take), the helmet (`None`: no
    /// helmet), and what the kit weighs carried, with the pockets, kg (the
    /// game data's weights; `fact-rusher-kits.md` §5).
    type RusherKitRow = (
        BotTier,
        RusherKit,
        &'static str,
        &'static str,
        u32,
        Option<&'static str>,
        f32,
    );

    const RUSHER_KITS: [RusherKitRow; 10] = [
        (
            BotTier::Mid,
            RusherKit::Smg,
            "sr2m",
            "ammo_9x21",
            150,
            Some("ren_helmet_2"),
            19.25,
        ),
        (
            BotTier::Mid,
            RusherKit::Alt,
            "ump45",
            "ammo_45acp",
            150,
            Some("ren_helmet_2"),
            21.15,
        ),
        (
            BotTier::Mid,
            RusherKit::Slug,
            "spas_12",
            "ammo_12mm_slug",
            45,
            Some("ren_helmet_2"),
            23.05,
        ),
        (
            BotTier::Mid,
            RusherKit::Helmet,
            "spas_12",
            "ammo_12mm_buck",
            45,
            Some("ren_helmet_2"),
            22.75,
        ),
        (
            BotTier::Mid,
            RusherKit::Control,
            "spas_12",
            "ammo_12mm_buck",
            45,
            Some("edge_helmet_3"),
            21.45,
        ),
        (
            BotTier::High,
            RusherKit::Smg,
            "fn_p90",
            "ammo_5.7x28",
            200,
            Some("edge_helmet_5"),
            25.35,
        ),
        (
            BotTier::High,
            RusherKit::Alt,
            "kriss_vector",
            "ammo_45acp",
            200,
            Some("edge_helmet_5"),
            26.25,
        ),
        (
            BotTier::High,
            RusherKit::Slug,
            "spas_12",
            "ammo_12mm_slug",
            60,
            Some("edge_helmet_5"),
            27.25,
        ),
        (
            BotTier::High,
            RusherKit::Helmet,
            "spas_12",
            "ammo_12mm_buck",
            60,
            Some("edge_helmet_5"),
            26.85,
        ),
        (
            BotTier::High,
            RusherKit::Control,
            "spas_12",
            "ammo_12mm_buck",
            60,
            None,
            25.55,
        ),
    ];

    /// Each tier's rusher kit as the table says: the weapon, the ammo and the
    /// rounds of a life (200 and 150 of the SMGs), the helmet, the weight,
    /// the level; and the flanker's third kit follows the rusher's weapon. A
    /// kit whose items the data lacks is left to
    /// `on_the_live_data_every_rusher_kit_is_made`.
    #[test]
    fn each_rusher_kit_is_its_table_made_into_a_kit() {
        // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
        let _kit = KitSwitches::OFF.scope();
        let dictionary = Dictionary::shared();
        let name = |kit: &Loadout, slot: u8| {
            kit.slot(slot)
                .map(|item| dictionary.item(item.dict_id).unwrap().name.as_str())
        };
        for (tier, rusher, weapon, ammo, rounds, helmet, mass) in RUSHER_KITS {
            if rusher.worn_in(tier) != rusher {
                continue;
            }
            let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
            let at = named(equipment, BotRole::Rusher, 0);
            let kit = bot_kit(equipment, BotRole::Rusher);
            assert_eq!(name(kit, 7), Some(weapon), "{at}");
            assert_eq!(name(kit, 8), Some(ammo), "{at}");
            assert_eq!(kit.slot(8).unwrap().count, rounds, "{at}");
            assert_eq!(name(kit, 0), helmet, "{at}");
            assert!(
                (kit.weight() - mass).abs() < 0.06,
                "{at}: {} kg",
                kit.weight()
            );
            assert!(tier.levels().contains(&kit_level(kit)), "{at}");
            // The rusher's own kit first, then the flanker's and the
            // support's.
            let kits = bot_kits(equipment, BotRole::Rusher);
            assert_eq!(name(kits[1], 7), Some(tier.gear().flanker.weapon), "{at}");
            assert_eq!(name(kits[2], 7), Some(tier.gear().support.weapon), "{at}");
            // The flanker's third kit: the rusher's weapon and ammo, the
            // flanker's armour and the rounds its bags take.
            let flanker = bot_kits(equipment, BotRole::Flanker)[2];
            assert_eq!(name(flanker, 7), Some(weapon), "{at}");
            assert_eq!(name(flanker, 8), Some(ammo), "{at}");
            assert_eq!(
                name(flanker, 0),
                name(bot_kit(equipment, BotRole::Flanker), 0),
                "{at}"
            );
            let bags = ammo_bags(tier.gear().flanker.armour.iter().map(|&(_, name)| name));
            assert_eq!(flanker.slot(8).unwrap().count, ammo_max(ammo, bags), "{at}");
        }
    }

    /// A tier, the old rusher's armour by slot as the table has it (the pieces
    /// of the owner's kit), as it was worn before that kit (`LEGACY_GEAR`), and
    /// the shells it carried a life.
    type OldRusherRow = (
        BotTier,
        &'static [(u8, &'static str)],
        &'static [(u8, &'static str)],
        u32,
    );

    /// The old table stays reachable: `Control` is the SPAS-12 with buckshot,
    /// the helmet of 9-10 `edge_helmet_3` and none at 13-15, and with the
    /// owner's kit off (`SRP_BOT_KIT=0`) makes the kits it always
    /// made (45 and 60 shells a life, the pieces before the owner's kit),
    /// also as the flanker's third kit.
    #[test]
    fn the_control_kit_is_the_table_as_it_was() {
        let old: [OldRusherRow; 2] = [
            (
                BotTier::Mid,
                &[
                    (0, "edge_helmet_3"),
                    (2, "edge_hunter_torso_1"),
                    (3, "bm_back_1"),
                    (4, "bm_legs_5"),
                    (5, "edge_gloves_2"),
                    (6, "edge_boots_2"),
                ],
                &[
                    (0, "edge_helmet_3"),
                    (2, "edge_torso_3"),
                    (3, "bm_back_1"),
                    (4, "bm_legs_5"),
                    (5, "edge_gloves_2"),
                    (6, "edge_boots_2"),
                ],
                45,
            ),
            (
                BotTier::High,
                &[
                    (2, "edge_torso_5"),
                    (3, "bm_back_1"),
                    (4, "ren_legs_5"),
                    (5, "edge_gloves_5"),
                    (6, "edge_boots_6"),
                ],
                &[
                    (2, "edge_torso_5"),
                    (3, "edge_back_5"),
                    (4, "ren_legs_5"),
                    (5, "edge_gloves_5"),
                    (6, "edge_boots_6"),
                ],
                60,
            ),
        ];
        for (tier, table, armour, shells) in old {
            let control = tier.gear().rusher_gear(RusherKit::Control);
            assert_eq!(
                *control,
                RoleGear {
                    weapon: "spas_12",
                    ammo: "ammo_12mm_buck",
                    armour: table,
                },
                "{tier}"
            );
            let equipment = BotEquipment {
                tier,
                rusher: RusherKit::Control,
                mask: BotMask::Table,
            };
            let mut expected = vec![
                kit_item("spas_12", 7, 1, Some(WEAPON_1_BIT)),
                kit_item("ammo_12mm_buck", 8, shells, None),
            ];
            expected.extend(
                armour
                    .iter()
                    .map(|&(slot, name)| kit_item(name, slot, 1, None)),
            );
            expected.extend(BOT_POCKETS);
            assert_eq!(
                bot_kit_items_with(equipment, BotRole::Rusher, 0, false),
                expected,
                "{tier}"
            );
            // The flanker's third kit: the same weapon and shells, its own
            // armour.
            let third = bot_kit_items_with(equipment, BotRole::Flanker, 2, false);
            assert_eq!(third[..2], expected[..2], "{tier}");
            let worn_by_flanker: Vec<(u8, &str)> = third[2..third.len() - BOT_POCKETS.len()]
                .iter()
                .map(|item| (item.slot, item.name))
                .collect();
            assert_eq!(worn_by_flanker, worn(equipment, BotRole::Flanker, false), "{tier}");
        }
        // The lowest tier has only that table, whatever is asked.
        for asked in RusherKit::ALL {
            assert_eq!(asked.worn_in(BotTier::Low), RusherKit::Control);
            let low = BotEquipment::of(BotTier::Low, RusherKits::both(asked));
            assert_eq!(bot_kit_items(low, BotRole::Rusher, 0)[0].name, "mp_153");
        }
        // The default kit is the old table, and the table's `rusher` is it
        // (so `TierGear::of` and a kit the tier has no table of are the old
        // table too).
        assert_eq!(RusherKit::default(), RusherKit::Control);
        for tier in BotTier::ALL {
            assert_eq!(
                tier.gear().rusher_gear(RusherKit::Control),
                &tier.gear().rusher
            );
            assert_eq!(tier.gear().of(BotRole::Rusher), &tier.gear().rusher);
        }
        for tier in [BotTier::Mid, BotTier::High] {
            assert_eq!(tier.gear().rusher.weapon, "spas_12");
        }
    }

    /// A kit with an item the data lacks is the old table, so a server on
    /// data without `fn_p90` still makes its bots (and says so once): a kit
    /// is worn if the dictionary has its weapon, and the old table is
    /// otherwise.
    #[test]
    fn a_kit_the_data_lacks_is_the_old_table() {
        let dictionary = Dictionary::shared();
        for tier in BotTier::ALL {
            for kit in RusherKit::ALL {
                let wanted = tier.gear().rusher_gear(kit);
                let has = tier.rusher_kits().contains(&kit)
                    && dictionary.item_named(wanted.weapon).is_some();
                let worn = kit.worn_in(tier);
                let expected = if has { kit } else { RusherKit::Control };
                assert_eq!(worn, expected, "{tier} {}", kit.name());
                // Whatever is asked, the kits are made.
                let equipment = BotEquipment { tier, rusher: kit, mask: BotMask::Table };
                for role in BotRole::ALL {
                    assert_eq!(bot_kits(equipment, role).len(), 3);
                }
            }
        }
    }

    /// The settings' words: one kit for both tiers, or a kit a tier; the
    /// default is the old table in both; a wrong word is an error that names it.
    /// [A267] The bench-only kits (an MG, a pistol) are the rusher's weapon 1 with ammo that fits it, in each tier whose data
    /// has them; only they are bench-only.
    #[test]
    fn the_bench_only_kits_carry_a_gun_and_its_ammo() {
        let dictionary = Dictionary::shared();
        for tier in [BotTier::Mid, BotTier::High] {
            for kit in [RusherKit::Mg, RusherKit::Pistol] {
                assert!(kit.bench_only());
                let gear = tier.gear().rusher_gear(kit);
                assert_ne!(gear.weapon, tier.gear().rusher.weapon, "{tier} {kit:?} has its own table");
                if kit.worn_in(tier) != kit {
                    continue;
                }
                let weapon = dictionary.item_named(gear.weapon).unwrap();
                let ammo = dictionary.item_named(gear.ammo).unwrap();
                assert!(dictionary.compatible(weapon.dict_id, ammo.dict_id), "{tier} {kit:?}");
                let equipment = BotEquipment { tier, rusher: kit, mask: BotMask::Table };
                let made = bot_kit(equipment, BotRole::Rusher);
                assert_eq!(made.slot(7).map(|item| item.dict_id), Some(weapon.dict_id), "{tier} {kit:?}");
                assert_eq!(made.slot(8).map(|item| item.dict_id), Some(ammo.dict_id), "{tier} {kit:?}");
            }
        }
        assert!(RusherKit::ALL.into_iter().filter(|kit| kit.bench_only()).eq([RusherKit::Mg, RusherKit::Pistol]));
    }

    #[test]
    fn the_choice_is_read_from_a_setting() {
        let both = RusherKits::both(RusherKit::Control);
        assert_eq!(RusherKits::parse("control"), Ok(both));
        assert_eq!(
            RusherKits::parse(" slug "),
            Ok(RusherKits::both(RusherKit::Slug))
        );
        assert_eq!(
            RusherKits::parse("9-10=control,13-15=alt"),
            Ok(RusherKits {
                mid: RusherKit::Control,
                high: RusherKit::Alt,
                masks: Masks::Off,
            })
        );
        assert_eq!(
            RusherKits::parse("13-15=helmet"),
            Ok(RusherKits {
                mid: RusherKit::Control,
                high: RusherKit::Helmet,
                masks: Masks::Off,
            })
        );
        // The winning setting of the RK sweep, in the per-tier form.
        assert_eq!(
            RusherKits::parse("9-10=alt,13-15=smg"),
            Ok(RusherKits {
                mid: RusherKit::Alt,
                high: RusherKit::Smg,
                masks: Masks::Off,
            })
        );
        // Off by default: the old table in both tiers.
        assert_eq!(RusherKits::default(), RusherKits::both(RusherKit::Control));
        assert!(
            RusherKits::parse("shotgun")
                .unwrap_err()
                .contains("`shotgun`")
        );
        assert!(
            RusherKits::parse("4-5=control")
                .unwrap_err()
                .contains("`4-5`")
        );
        assert!(RusherKits::parse("9-10=nope").is_err());
        for kit in RusherKit::ALL {
            assert_eq!(RusherKit::parse(kit.name()), Some(kit));
        }
        // The lowest tier has no choice.
        assert_eq!(both.of(BotTier::Low), RusherKit::Control);
        assert_eq!(RusherKits::default().of(BotTier::Low), RusherKit::Control);
    }

    /// The same equipment makes the same bot every time: the kits, the
    /// profile and what is read back from it.
    #[test]
    fn a_bot_of_one_equipment_is_made_the_same_every_time() {
        for tier in BotTier::ALL {
            for rusher in made_kits(tier) {
                let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
                for role in BotRole::ALL {
                    let a = bot_profile(3, 0, role, equipment);
                    let b = bot_profile(3, 0, role, equipment);
                    assert_eq!(a, b, "{}", named(equipment, role, 0));
                    for k in 0..3 {
                        assert_eq!(
                            bot_kit_items(equipment, role, k),
                            bot_kit_items(equipment, role, k)
                        );
                    }
                    assert_eq!(bot_equipment_of(&a), bot_equipment_of(&b));
                }
            }
        }
    }

    /// On the live game data (`SRP_GAME_DATA`, the server's file: the repo's
    /// test data lacks the 0.29a3 weapons) every rusher kit of both tiers is
    /// made and the checks of the kits above hold for all of them. Run
    /// alone, as the tables are built from the first data used:
    /// `SRP_GAME_DATA=<server-game-data.db> cargo test -p survarium --lib
    /// -- --ignored on_the_live_data`
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn on_the_live_data_every_rusher_kit_is_made() {
        super::super::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
        for tier in [BotTier::Mid, BotTier::High] {
            for kit in RusherKit::ALL {
                assert_eq!(kit.worn_in(tier), kit, "{tier} {}", kit.name());
            }
        }
        every_bot_kit_is_of_its_tiers_level_and_within_the_carry_limit();
        every_kits_ammo_is_the_most_its_bags_take();
        every_bot_has_three_kits_of_different_weapons_and_ammo();
        the_bots_kit_has_a_pocket_for_each_thing_it_uses();
        the_rushers_weapons_are_the_tables();
        each_rusher_kit_is_its_table_made_into_a_kit();
        the_control_kit_is_the_table_as_it_was();
        a_kit_the_data_lacks_is_the_old_table();
        a_bots_tier_and_role_read_back_from_its_profile();
        a_bot_of_one_equipment_is_made_the_same_every_time();
        a_bots_profile_is_its_roles_kits_of_the_tier();
        // The weapons the test data lacks are SMGs, category 15.
        let dictionary = Dictionary::shared();
        for weapon in ["fn_p90", "kriss_vector", "sr2m", "ump45"] {
            assert_eq!(
                dictionary.item_named(weapon).unwrap().category,
                15,
                "{weapon}"
            );
        }
    }

    #[test]
    fn a_bots_tier_and_role_read_back_from_its_profile() {
        use super::super::match_msgs::static_info::MatchProfile;
        use super::super::skills::MODIFIERS;

        let dictionary = Dictionary::shared();
        for tier in BotTier::ALL {
            for rusher in made_kits(tier) {
                let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
                for role in BotRole::ALL {
                    let profile = MatchProfile::from_loadouts(
                        "Bot-1",
                        0,
                        &bot_kits(equipment, role),
                        [0.0; MODIFIERS],
                        dictionary,
                        1,
                    );
                    assert_eq!(bot_of(&profile), Some((tier, role)));
                    assert_eq!(bot_role_of(&profile), Some(role));
                    // The kit its tier's rusher wears: told by the rusher's
                    // own kits, and for the flanker by its third where
                    // that differs; a role that wears none is said to wear
                    // the default one.
                    let (read, _) = bot_equipment_of(&profile).unwrap();
                    assert_eq!(read.tier, tier);
                    match role {
                        BotRole::Rusher => assert_eq!(read.rusher, rusher, "{tier} {role}"),
                        BotRole::Flanker => assert_eq!(
                            bot_kits(read, role)[2].items,
                            bot_kits(equipment, role)[2].items,
                            "{tier} {role} {}",
                            rusher.name()
                        ),
                        _ => assert_eq!(read.rusher, RusherKit::default().worn_in(tier)),
                    }
                    // The ammo's storage is the lives' worth.
                    let (index, count) = profile.kits[0].slots[8].unwrap();
                    assert_eq!(
                        profile.items[usize::from(index)].condition_or_stack,
                        u32::from(count) * BOT_AMMO_LIVES
                    );
                }
            }
        }
        // A bot of an older kit: the role by its weapon, the lowest tier.
        let older = Loadout::from_names(
            dictionary,
            [(7, "ak_74u"), (8, "ammo_5.45x39_7n6m"), (16, "medkit")],
        )
        .unwrap();
        let profile =
            MatchProfile::from_loadout("Bot-2", 0, &older, [0.0; MODIFIERS], dictionary, 1);
        assert_eq!(bot_of(&profile), Some((BotTier::Low, BotRole::Support)));
        // A player in the starter kit, or one with no kit, has no role.
        let player =
            MatchProfile::from_loadout("Alice", 0, starter(), [0.0; MODIFIERS], dictionary, 1);
        assert_eq!(bot_role_of(&player), None);
        let empty = MatchProfile {
            kits: Vec::new(),
            ..player
        };
        assert_eq!(bot_role_of(&empty), None);
        // The first kits differ, so the reading is one to one: for every
        // role and every rusher kit the data can make.
        let mut firsts: Vec<Vec<(u8, u16)>> = BotTier::ALL
            .into_iter()
            .flat_map(|tier| {
                BotRole::ALL.into_iter().flat_map(move |role| {
                    // Only the rusher's first kit changes with its kit.
                    let rushers: Vec<RusherKit> = if role == BotRole::Rusher {
                        made_kits(tier).collect()
                    } else {
                        vec![RusherKit::default().worn_in(tier)]
                    };
                    rushers.into_iter().map(move |rusher| {
                        bot_kit(BotEquipment { tier, rusher, mask: BotMask::Table }, role)
                            .items
                            .iter()
                            .map(|item| (item.slot, item.dict_id))
                            .collect()
                    })
                })
            })
            .collect();
        let count = firsts.len();
        firsts.sort_unstable();
        firsts.dedup();
        assert_eq!(firsts.len(), count);
    }

    #[test]
    fn the_roles_follow_the_shares() {
        let shares: f32 = BotRole::ALL.iter().map(|role| role.share()).sum();
        assert!((shares - 1.0).abs() < 1e-6);
        let first: Vec<BotRole> = (0..4).map(BotRole::nth).collect();
        assert_eq!(
            first,
            [
                BotRole::Flanker,
                BotRole::Rusher,
                BotRole::Support,
                BotRole::Camper
            ]
        );
        // Any run from the start is within one bot of the shares.
        for n in 1..=40 {
            for role in BotRole::ALL {
                let have = (0..n).filter(|&k| BotRole::nth(k) == role).count() as f32;
                assert!(
                    (have - role.share() * n as f32).abs() <= 1.0,
                    "{role} of {n}"
                );
            }
        }
        let twenty: Vec<usize> = BotRole::ALL
            .iter()
            .map(|&role| (0..20).filter(|&k| BotRole::nth(k) == role).count())
            .collect();
        assert_eq!(twenty, [6, 5, 6, 3]);
    }

    /// The lobby's roles for the bots of a match (moved here from the lobby
    /// with the function): each team's k-th bot takes `BotRole::nth(k)`,
    /// whatever the other team's.
    #[test]
    fn each_teams_bots_take_the_roles_by_the_shares() {
        use BotRole::*;
        assert_eq!(
            bot_roles(&[0, 1, 0, 1, 0, 1, 0, 1]),
            [Flanker, Flanker, Rusher, Rusher, Support, Support, Camper, Camper]
        );
        assert_eq!(bot_roles(&[1, 1, 1]), [Flanker, Rusher, Support]);
        // Teams one after the other, as the bench's, take the same by team.
        assert_eq!(
            bot_roles(&[0, 0, 0, 0, 1, 1, 1, 1]),
            [Flanker, Rusher, Support, Camper, Flanker, Rusher, Support, Camper]
        );
        assert!(bot_roles(&[]).is_empty());
    }

    /// A bot's profile is its role's kits of the tier, under its number's
    /// name and the BOT tag, on its team; and reads back as that tier and
    /// role.
    #[test]
    fn a_bots_profile_is_its_roles_kits_of_the_tier() {
        for tier in BotTier::ALL {
            for rusher in made_kits(tier) {
                for role in BotRole::ALL {
                    let profile = bot_profile(7, 1, role, BotEquipment { tier, rusher, mask: BotMask::Table });
                    assert_eq!(profile.name, bot_name(7));
                    assert_eq!(profile.name, "Bot-7");
                    assert_eq!(profile.clan_tag, "BOT");
                    assert_eq!(profile.team, 1);
                    assert_eq!(profile.kits.len(), 3, "{tier} {role}");
                    assert_eq!(bot_of(&profile), Some((tier, role)));
                }
            }
        }
    }

    /// Every bot pocket stack has a store for every life ([`BOT_POCKET_STORE`]); with [`PocketStore::PerMatch`] the kit is
    /// c3dc7241's exactly (the stack's count in storage); the ammo's six lives are the same in both; and a client that
    /// fills a slot from the storage at each spawn (`min(slot, storage)`, the storage losing that, PROVEN) gives a second
    /// and third life the stack again only with the store.
    #[test]
    fn every_pocket_stack_has_a_store_for_every_life_and_the_off_value_is_the_old_kit() {
        let dictionary = Dictionary::shared();
        let (mut stacks, mut grenades) = (0, 0);
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                for new in [false, true] {
                    let per_match = bot_kits_in_stored(eq(tier), role, new, false, PocketStore::PerMatch);
                    let per_life = bot_kits_in_stored(eq(tier), role, new, false, PocketStore::PerLife);
                    for (old, kit) in per_match.iter().zip(&per_life) {
                        assert_eq!(old.items.len(), kit.items.len());
                        for (old, item) in old.items.iter().zip(&kit.items) {
                            let at = format!("{tier:?} {role:?} new {new} slot {}", item.slot);
                            assert_eq!((old.slot, old.dict_id, old.count), (item.slot, item.dict_id, item.count), "{at}");
                            if BOT_AMMO_SLOTS.contains(&item.slot) {
                                assert_eq!((old.stored, item.stored), (item.count * BOT_AMMO_LIVES, item.count * BOT_AMMO_LIVES), "{at}");
                            } else if POCKET_SLOTS.contains(&item.slot) {
                                // The old kit: the count. The new: 100 units for a stack to start every life with.
                                assert_eq!(old.stored, old.count, "{at}");
                                assert_eq!(item.stored, BOT_POCKET_STORE.max(item.count), "{at}");
                                stacks += 1;
                                grenades += u32::from(
                                    dictionary.item(item.dict_id).is_some_and(|row| row.name == BOT_GRENADE.name),
                                );
                                // The client's spawn: slot from storage, storage loses it.
                                let (mut lives_old, mut lives_new) = (old.stored, item.stored);
                                for life in 1..=3 {
                                    let (took_old, took_new) = (item.count.min(lives_old), item.count.min(lives_new));
                                    lives_old -= took_old;
                                    lives_new -= took_new;
                                    assert_eq!(took_new, item.count, "{at}: life {life} with the store");
                                    assert_eq!(took_old > 0, life == 1, "{at}: life {life} without it");
                                }
                            } else {
                                assert_eq!(old.stored, item.stored, "{at}");
                            }
                        }
                    }
                }
            }
        }
        assert!(stacks > 0 && grenades > 0, "{stacks} stacks, {grenades} grenades");
        // The profile the match gets: a stack's condition_or_stack is its storage.
        let profile = bot_profile_stored(1, 0, BotRole::Support, eq(BotTier::Mid), PocketStore::PerLife);
        let old = bot_profile_stored(1, 0, BotRole::Support, eq(BotTier::Mid), PocketStore::PerMatch);
        let stored = |profile: &MatchProfile| -> Vec<u32> {
            let kit = &profile.kits[0];
            POCKET_SLOTS
                .iter()
                .filter_map(|&slot| kit.slots[usize::from(slot)])
                .filter(|&(item, _)| dictionary.is_stack(profile.items[usize::from(item)].dict_id))
                .map(|(item, _)| profile.items[usize::from(item)].condition_or_stack)
                .collect()
        };
        assert!(!stored(&old).is_empty());
        assert!(stored(&old).iter().all(|&units| units <= 2));
        assert!(stored(&profile).iter().all(|&units| units == BOT_POCKET_STORE));
        assert_eq!(PocketStore::default(), PocketStore::PerLife);
    }

    /// The kit smoke ([`KitSmoke::FreePocket`], [`KitSmoke::RadioPlace`]), over every tier, role and both kits (the owner's of 2026-10-26 and the
    /// old): every item but the radio is kept with its count; the medkit and the bandages keep their pockets (their
    /// quick-use keys); the pockets keep their order; the smoke is the last pocket, after every grenade (the throw key
    /// throws the first grenade), stored as the other stacks; the radio leaves only when no free pocket follows the
    /// grenades; the bot is still told by its kits. The census (`--nocapture`) is the PR's kit table.
    #[test]
    fn a_kit_smoke_takes_a_free_pocket_or_the_radios_place_and_displaces_nothing_else() {
        use std::collections::BTreeMap;
        let dictionary = Dictionary::shared();
        let name = |item: &SlotItem| dictionary.item(item.dict_id).map_or("", |row| row.name.as_str()).to_owned();
        let mut census: BTreeMap<(KitSmoke, bool, String, &str), u32> = BTreeMap::new();
        for placed in [KitSmoke::FreePocket, KitSmoke::RadioPlace] {
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                for new in [false, true] {
                    let kit = |smoke| BotPocketKit {
                        store: PocketStore::PerLife,
                        smoke,
                        frags: KitFrags::Off,
                        medkit: KitMedkit::Medikit,
                    };
                    let without = bot_kits_in_kit(eq(tier), role, new, false, kit(KitSmoke::Off));
                    let with = bot_kits_in_kit(eq(tier), role, new, false, kit(placed));
                    for (k, (old, kit)) in without.iter().zip(&with).enumerate() {
                        let at = format!("{placed:?} {tier:?} {role:?} new {new} kit {k}");
                        let pockets = |kit: &Loadout| -> Vec<(u8, String, u32)> {
                            let mut held: Vec<_> = kit
                                .items
                                .iter()
                                .filter(|item| POCKET_SLOTS.contains(&item.slot))
                                .map(|item| (item.slot, name(item), item.count))
                                .collect();
                            held.sort();
                            held
                        };
                        let rest = |kit: &Loadout| -> Vec<(u8, u16, u32)> {
                            let mut rest: Vec<_> = kit
                                .items
                                .iter()
                                .filter(|item| !POCKET_SLOTS.contains(&item.slot))
                                .map(|item| (item.slot, item.dict_id, item.count))
                                .collect();
                            rest.sort();
                            rest
                        };
                        assert_eq!(rest(old), rest(kit), "{at}: only the pockets change");
                        let (before, after) = (pockets(old), pockets(kit));
                        let named = |held: &[(u8, String, u32)], skip: &str| -> Vec<(String, u32)> {
                            held.iter().filter(|(_, n, _)| n != skip).map(|(_, n, c)| (n.clone(), *c)).collect()
                        };
                        let place = match after.last() {
                            Some((slot, last, count)) if last == BOT_SMOKE.name => {
                                assert_eq!(*count, 1, "{at}");
                                assert!(
                                    after.iter().filter(|(_, n, _)| is_grenade(n) && n != BOT_SMOKE.name).all(|(s, _, _)| s < slot),
                                    "{at}: the smoke after every frag: {after:?}"
                                );
                                let item = kit.items.iter().find(|item| item.slot == *slot).unwrap();
                                assert_eq!(item.stored, BOT_POCKET_STORE, "{at}: stored as the other stacks");
                                assert_eq!(after.iter().filter(|(_, n, _)| n == BOT_SMOKE.name).count(), 1, "{at}");
                                // The others in their order, the radio out only when it gave its place.
                                let gave = !after.iter().any(|(_, n, _)| n == BOT_RADIO.name)
                                    && before.iter().any(|(_, n, _)| n == BOT_RADIO.name);
                                let kept = named(&after[..after.len() - 1], "");
                                assert_eq!(kept, named(&before, if gave { BOT_RADIO.name } else { "" }), "{at}");
                                assert!(!gave || placed == KitSmoke::RadioPlace, "{at}: the radio stays");
                                if gave { "radio" } else { "free" }
                            }
                            _ => {
                                assert_eq!(before, after, "{at}: no smoke, the kit unchanged");
                                "refused"
                            }
                        };
                        // The medkit's and the bandages' pockets (their quick-use keys) do not move.
                        for kept in [BOT_MEDKIT.name, BOT_BANDAGES.name] {
                            let slot = |held: &[(u8, String, u32)]| held.iter().find(|(_, n, _)| n == kept).map(|(s, _, _)| *s);
                            assert_eq!(slot(&before), slot(&after), "{at}: {kept}");
                        }
                        *census.entry((placed, new, format!("{role:?}"), place)).or_default() += 1;
                    }
                    // The bot is told by its kits, with the smoke or without.
                    let profile = bot_profile_kit(1, 0, role, eq(tier), kit(placed));
                    assert_eq!(bot_equipment_of(&profile).map(|(e, r)| (e.tier, r)), Some((tier, role)), "{tier:?} {role:?}");
                }
            }
        }
        }
        for ((placed, new, role, place), kits) in &census {
            eprintln!("kit smoke census: {placed:?}, {} kit, {role}: {place} x{kits}", if *new { "owner's" } else { "old" });
        }
        let placed = |place: &str| census.iter().filter(|((_, _, _, p), _)| *p == place).map(|(_, n)| n).sum::<u32>();
        assert!(placed("free") > 0 && placed("radio") > 0, "{census:?}");
        // The registry's rebuild gives a lobby-built bot the smoke.
        let mut profile = bot_profile(1, 1, BotRole::Support, eq(BotTier::Mid));
        let carried = BotPocketKit {
            smoke: KitSmoke::RadioPlace,
            ..BotPocketKit::default()
        };
        assert!(with_bot_pockets(&mut profile, carried));
        let fresh = bot_profile_kit(1, 1, BotRole::Support, eq(BotTier::Mid), carried);
        assert_eq!((&profile.kits, &profile.items), (&fresh.kits, &fresh.items));
        assert_eq!(BotPocketKit::default().smoke, KitSmoke::Off);
    }
    /// [A311] On the players' data (`SRP_GAME_DATA`): `Military` puts the military medkit in the Medikit's pocket of every
    /// role's kits in every tier (same slot, count and quick-use key), and the bot still reads back from its kits.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the players' game data with the military medkit"]
    fn the_military_medkit_takes_the_medikits_pocket_in_every_tier() {
        crate::v026g::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
        let dictionary = Dictionary::shared();
        let name = |item: &SlotItem| dictionary.item(item.dict_id).map_or("", |row| row.name.as_str()).to_owned();
        let kit = |medkit| BotPocketKit { medkit, ..BotPocketKit::stored(PocketStore::PerLife) };
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                let old = bot_kits_in_kit(eq(tier), role, true, false, kit(KitMedkit::Medikit));
                let new = bot_kits_in_kit(eq(tier), role, true, false, kit(KitMedkit::Military));
                for (k, (old, new)) in old.iter().zip(&new).enumerate() {
                    let at = format!("{tier:?} {role:?} kit {k}");
                    assert_eq!(old.items.len(), new.items.len(), "{at}");
                    for (a, b) in old.items.iter().zip(&new.items) {
                        assert_eq!((a.slot, a.count, a.stored), (b.slot, b.count, b.stored), "{at}");
                        let swapped = name(a) == BOT_MEDKIT.name;
                        let wanted = if swapped { BOT_MILITARY_MEDKIT_NAME.to_owned() } else { name(a) };
                        assert_eq!(name(b), wanted, "{at}");
                    }
                    assert!(new.items.iter().any(|item| name(item) == BOT_MILITARY_MEDKIT_NAME), "{at}");
                }
                let mut profile = bot_profile(1, 1, role, eq(tier));
                assert!(with_bot_pockets(&mut profile, kit(KitMedkit::Military)));
                assert_eq!(bot_equipment_of(&profile).map(|(_, r)| r), Some(role), "{tier:?} {role:?} reads back");
            }
        }
    }
    /// The frags a kit carries by role (`KitFrags`): `Off` is the owner's kit untouched; `SupportTwo` fills the support's frag
    /// pocket (two, the pocket's size); `SupportAndCamper` adds one frag to the camper in the bandages' pocket, so the pockets
    /// keep their places and the trap stays the third quick-use key. Only legal items: the pockets the armour opens, one item a
    /// pocket, a frag stack within the pocket's size, the bot still told by its kits, the old kit untouched.
    #[test]
    fn the_frag_choices_change_only_the_supports_and_the_campers_frags() {
        let dictionary = Dictionary::shared();
        let name = |item: &SlotItem| dictionary.item(item.dict_id).map_or("", |row| row.name.as_str()).to_owned();
        let kit = |frags| BotPocketKit {
            store: PocketStore::PerLife,
            smoke: KitSmoke::Off,
            frags,
            medkit: KitMedkit::Medikit,
        };
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                let off = bot_kits_in_kit(eq(tier), role, true, false, kit(KitFrags::Off));
                for frags in [KitFrags::SupportTwo, KitFrags::SupportAndCamper] {
                    let on = bot_kits_in_kit(eq(tier), role, true, false, kit(frags));
                    for (k, (before, after)) in off.iter().zip(&on).enumerate() {
                        let at = format!("{frags:?} {tier:?} {role:?} kit {k}");
                        let pockets = |kit: &Loadout| -> Vec<(u8, String, u32)> {
                            let mut held: Vec<_> = kit
                                .items
                                .iter()
                                .filter(|item| POCKET_SLOTS.contains(&item.slot))
                                .map(|item| (item.slot, name(item), item.count))
                                .collect();
                            held.sort();
                            held
                        };
                        let (before_pockets, after_pockets) = (pockets(before), pockets(after));
                        // Everything outside the pockets is the same kit.
                        let outside = |kit: &Loadout| -> Vec<_> {
                            kit.items.iter().filter(|item| !POCKET_SLOTS.contains(&item.slot)).map(|item| (item.slot, item.dict_id, item.count)).collect()
                        };
                        assert_eq!(outside(before), outside(after), "{at}");
                        let frag_units = |held: &[(u8, String, u32)]| held.iter().filter(|(_, n, _)| n == BOT_GRENADE.name).map(|(_, _, c)| *c).sum::<u32>();
                        let units = |choice: KitFrags| match (tier, role) {
                            (BotTier::Six, BotRole::Support) => 0,
                            _ => choice.units(role),
                        };
                        assert_eq!(frag_units(&after_pockets), units(frags), "{at}: units");
                        // Legal: one item a pocket, within the pocket's size, in the pockets the armour opens.
                        let (open, size) = pockets_of(after);
                        let slots: Vec<u8> = after_pockets.iter().map(|(s, _, _)| *s).collect();
                        let mut unique = slots.clone();
                        unique.dedup();
                        assert_eq!(slots, unique, "{at}: two items in a pocket");
                        assert!(after_pockets.iter().all(|(s, _, c)| POCKET_SLOTS[..open as usize].contains(s) && *c <= size), "{at}: {after_pockets:?}");
                        let changed = before_pockets != after_pockets;
                        assert_eq!(changed, matches!(role, BotRole::Support | BotRole::Camper) && units(frags) != units(KitFrags::Off) || role == BotRole::Camper && frags == KitFrags::SupportAndCamper, "{at}");
                        if role == BotRole::Camper && frags == KitFrags::SupportAndCamper {
                            // The bandages' pocket holds the frag, the trap stays the third key.
                            let slot_of = |held: &[(u8, String, u32)], n: &str| held.iter().find(|(_, x, _)| x == n).map(|(s, _, _)| *s);
                            assert_eq!(slot_of(&before_pockets, BOT_BANDAGES.name), slot_of(&after_pockets, BOT_GRENADE.name), "{at}");
                            assert_eq!(slot_of(&before_pockets, BOT_TRAP.name), slot_of(&after_pockets, BOT_TRAP.name), "{at}");
                            assert!(slot_of(&after_pockets, BOT_BANDAGES.name).is_none(), "{at}");
                        }
                    }
                    // Still told by its kits, whatever the choice.
                    let profile = bot_profile_kit(1, 0, role, eq(tier), kit(frags));
                    assert_eq!(bot_role_of(&profile), Some(role), "{frags:?} {tier:?} {role:?}");
                    // The old kit ignores the choice.
                    assert_eq!(
                        bot_kits_in_kit(eq(tier), role, false, false, kit(KitFrags::Off)).map(|k| k.items.len()),
                        bot_kits_in_kit(eq(tier), role, false, false, kit(frags)).map(|k| k.items.len())
                    );
                }
            }
        }
        // The shares: the roles' frags per 20 bots of a team (6 flankers, 6 rushers, 5 supports, 3 campers), against the live players'
        // 0.645 units a life (37.5 % of lives, 1.72 units; measured before an RGD-5 took two units of a pocket). Since that rule a
        // pocket of two holds one frag, so the support's "two" is one: SupportTwo is the owner's kit, SupportAndCamper 0.40.
        let units = |frags: KitFrags| (0..20).map(|k| frags.units(BotRole::nth(k))).sum::<u32>() as f32 / 20.0;
        assert_eq!((units(KitFrags::Off), units(KitFrags::SupportTwo)), (0.25, 0.25));
        assert!((units(KitFrags::SupportAndCamper) - 0.40).abs() < 1e-6);
        let carrying = |frags: KitFrags| (0..20).filter(|&k| frags.units(BotRole::nth(k)) > 0).count();
        assert_eq!((carrying(KitFrags::Off), carrying(KitFrags::SupportTwo), carrying(KitFrags::SupportAndCamper)), (5, 5, 8));
    }

    /// (pockets open, pocket size) of a loadout.
    fn pockets_of(kit: &Loadout) -> (u32, u32) {
        pockets(kit)
    }

}
