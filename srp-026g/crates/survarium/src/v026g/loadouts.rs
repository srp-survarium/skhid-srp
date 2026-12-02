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
//! the Mosin, a clip for it and the PPSh-41 lie in the inventory for the
//! player to put on. A kit with one kind of ammo is also the one whose
//! ammo use the match counters prove (`session::v026g::autobuy`). The free
//! ammo is one clip each; more of it costs nothing
//! (`session::v026g::rules`).

use binary_config_parser::tree::{ConfigError, ConfigValue};

use super::dictionary::{Dictionary, PROFILE_SLOTS};
use super::item_params;
use super::match_msgs::static_info::MatchProfile;
use super::skills;
use weapon_pickup::CarryRule;

pub mod bot_gear;

use bot_gear::category;

/// Its path in the archive.
pub const PATH: &str = "gameplay/test_player_profiles.options";

/// What the stock account's first kit wears, `(slot, item)`: the TT-33 in
/// weapon slot 1 and a clip of its free ammo in that weapon's first ammo
/// slot. See the module.
pub const STARTER: [(u8, &str); 2] = [(7, "tt_33"), (8, "ammo_7.62x25")];

/// What the stock account owns besides what it wears ([`STARTER`]): the Mosin
/// carbine with a clip of its free ammo, and the PPSh-41, which fires the
/// TT-33's ammo.
pub const STARTER_STASH: [&str; 3] = ["mosin_nagant", "ammo_7.62x54r_old", "ppsh"];

/// What a slot of a loadout holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotItem {
    pub slot: u8,
    pub dict_id: u16,
    /// Units for a stack (one clip of ammo, one of anything else); 1 for an
    /// item that is no stack.
    pub count: u32,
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

    /// Its equipment level ([`gear_level`]).
    pub fn gear_level(&self) -> u8 {
        gear_level(
            self.items
                .iter()
                .map(|item| (item.slot, item.dict_id, item.count)),
        )
    }
}

/// The equipment level a kit shows: the highest `match_making_level` of
/// what its slots hold, each times its slot's `slots_weight`, rounded; a
/// stack counts only while it has units (the client's rule, 0x2F79A0;
/// `session::v026g::matchmaking` step 1, which reads an account's kit with
/// it). `items` are `(slot, dict id, units)`.
pub fn gear_level(items: impl IntoIterator<Item = (u8, u16, u32)>) -> u8 {
    let dictionary = Dictionary::shared();
    let weights = &dictionary.match_maker.slots_weight;
    let highest = items
        .into_iter()
        .filter(|&(_, dict_id, units)| !dictionary.is_stack(dict_id) || units > 0)
        .filter_map(|(slot, dict_id, _)| {
            let level = item_params::item_params(dict_id)?.match_making_level;
            Some(f32::from(level) * weights.get(usize::from(slot)).copied().unwrap_or(1.0))
        })
        .fold(0.0_f32, f32::max);
    // The client adds 0.5 and floors (0x2F7A9E).
    (highest + 0.5).floor().clamp(0.0, 255.0) as u8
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

/// What a new account owns unworn ([`STARTER_STASH`]): `(dict id, units)`,
/// a clip of a stack, 1 of an item that is no stack.
pub fn starter_stash() -> &'static [(u16, u32)] {
    static SHARED: std::sync::OnceLock<Vec<(u16, u32)>> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        let dictionary = Dictionary::shared();
        STARTER_STASH
            .iter()
            .map(|name| {
                let item = dictionary
                    .item_named(name)
                    .expect("the starter items exist");
                let units = if item.is_stack {
                    item_params::shop_unit(item.dict_id)
                } else {
                    1
                };
                (item.dict_id, units)
            })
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

/// The match's quick keys: the pockets that hold an item, the worn oxygen tank and the artefact
/// containers share them (`inventory::quick_slot_to_inventory_slot` 0x2FE7F0;
/// `docs/notes/quick-slots.md`), so a kit has six quick places in all.
pub const QUICK_PLACES: u32 = 6;

/// Final units in one supply pocket, including medicine bonuses.
pub const MAX_POCKET_UNITS: u32 = 5;

/// Artifact Container, artefact skill 522 (`docs/notes/artefact-skills.md`): one pocket becomes
/// an artefact container.
pub const ARTIFACT_CONTAINER: u16 = 522;
/// Deep Pockets, stock skill 113: a pocket more, no second weapon.
pub const DEEP_POCKETS: u16 = 113;
/// Supply Pocket, medical skill 331 (`docs/notes/medical-skills.md`): a pocket more, no second
/// weapon; it excludes Deep Pockets, so a kit has one of the two at most.
pub const SUPPLY_POCKET: u16 = 331;

/// Tank Container, technical skill 445: one more artefact container with an oxygen tank worn.
pub use technical_skills::TANK_CONTAINER;

/// A perk that turns one slot of a kit into another, which each kit may take or decline by a
/// click in the lobby (the owner, 2026-11-22): the kit that declines it carries its skill's
/// modifiers no more ([`KitPerks::skills_taken`]), as a kit without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotPerk {
    /// Artifact Container: a pocket becomes an artefact container.
    ArtifactContainer,
    /// Deep Pockets or Supply Pocket: the second weapon slot becomes a pocket.
    WeaponPocket,
}

impl SlotPerk {
    pub const ALL: [SlotPerk; 2] = [SlotPerk::ArtifactContainer, SlotPerk::WeaponPocket];

    /// The skills that give it.
    pub fn skills(self) -> &'static [u16] {
        match self {
            SlotPerk::ArtifactContainer => &[ARTIFACT_CONTAINER],
            SlotPerk::WeaponPocket => &[DEEP_POCKETS, SUPPLY_POCKET],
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
    /// The weapon perk's added pocket (Deep Pockets, Supply Pocket), never a container: taken an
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
    /// The places the pockets and the containers have: six, five with an oxygen tank worn.
    places: u8,
}

impl KitPockets {
    /// `base` the pockets the kit opens without either perk's skill (its gear and the other
    /// skills, [`KitLayout::pockets_before_tank`]); each perk the kit's choice, none where the
    /// account lacks its skill; `oxygen_tank` when the kit wears one, which takes one of the six
    /// quick places ([`QUICK_PLACES`]).
    pub fn new(
        base: u32,
        weapon: Option<PerkSlot>,
        container: Option<PerkSlot>,
        oxygen_tank: bool,
    ) -> KitPockets {
        KitPockets {
            base: base.min(MAX_POCKETS as u32) as u8,
            weapon,
            container,
            places: (QUICK_PLACES - u32::from(oxygen_tank)) as u8,
        }
    }

    /// The game's quick slots ([`POCKET_SLOTS`] in order) by role: a blocked added pocket takes
    /// none; none past the kit's places. The tank's place closes the last plain pocket, so the
    /// perks' slots keep theirs (as a smaller vest would).
    pub fn slots(&self) -> [Option<PocketRole>; MAX_POCKETS] {
        let plain = match self.container {
            Some(_) => self.base.saturating_sub(1),
            None => self.base,
        };
        let perk_pockets = u8::from(self.weapon == Some(PerkSlot::Taken))
            + u8::from(self.container == Some(PerkSlot::Declined));
        let plain = plain.min(self.places.saturating_sub(perk_pockets));
        let mut order = (0..plain)
            .map(PocketRole::Base)
            .chain(
                (self.weapon == Some(PerkSlot::Taken)).then_some(PocketRole::Added(PerkSlot::Taken)),
            )
            .chain(self.container.map(PocketRole::Switched));
        std::array::from_fn(|at| if at < usize::from(self.places) { order.next() } else { None })
    }

    /// The lobby's quick places by role: the game's slots, and a blocked added pocket before
    /// Artifact Container's slot (else after the others) while one of the six places is free.
    /// Each entry the game's slot shown there ([`Self::slots`]'s index), none for the blocked one.
    pub fn places(&self) -> [Option<(PocketRole, Option<usize>)>; MAX_POCKETS] {
        let slots = self.slots();
        let used = slots.iter().flatten().count();
        let mut order: Vec<(PocketRole, Option<usize>)> =
            slots.iter().enumerate().filter_map(|(at, role)| Some(((*role)?, Some(at)))).collect();
        if self.weapon == Some(PerkSlot::Declined) && used < usize::from(self.places) {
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
/// [`KitLayout`]: a container takes a quick position the pockets and the tank leave (the lobby's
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
/// all but artefacts.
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

/// One thing the server's bots wear ([`BOT_KIT`], [`BotRole::gear`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BotKitItem {
    /// The dictionary name (`items_dict`).
    pub name: &'static str,
    /// The profile slot.
    pub slot: u8,
    /// Units of a stack; 1 for an item that is no stack.
    pub count: u32,
    /// The bit of the input's `actions_mask` that uses it, if a key does.
    pub input_bit: Option<u8>,
}

const fn kit_item(name: &'static str, slot: u8, count: u32, input_bit: Option<u8>) -> BotKitItem {
    BotKitItem {
        name,
        slot,
        count,
        input_bit,
    }
}

/// The ammo slots a bot's weapon 1 fills with its ammo: one for each of a
/// player's three ammo bags (`item_params::player().ammo_bags_count`). The eight
/// ammo slots are one pool for both weapons (the client's table at
/// 0x9266A8, `session::v026g::rules::check_play`), so slot 11, weapon 2's
/// first, holds weapon 1's ammo as well: the bots carry no weapon 2 (the
/// owner's word, 2026-10-16: only primary weapons, and the most ammo).
pub const BOT_AMMO_SLOTS: [u8; 3] = [8, 9, 11];

/// The back: Black Market's backpack `bm_back_1` (item level 3, 6,650
/// silver), the cheapest piece that adds a pocket: its default
/// modifications 1030 (`pocket_slots_modifier` +1) and 1170
/// (`pocket_slot_size_modifier` +1). See [`pockets`].
pub const BOT_BACK: BotKitItem = kit_item("bm_back_1", 3, 1, None);

/// The legs: Black Market's trousers `bm_legs_5` (item level 4, 6,830
/// silver), the cheapest piece for another slot that adds a pocket
/// (default modification 1030, `pocket_slots_modifier` +1).
pub const BOT_LEGS: BotKitItem = kit_item("bm_legs_5", 4, 1, None);

/// Two medkits ("Medikit", `st_base_medkit_name`; `drugs`, heals 1, item
/// level 3, 20 silver) in the first pocket: quick use 1, as the first
/// filled slot of [`QUICK_USE_ORDER`].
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
/// parameters is LIKELY (the client applies modifications to an item's
/// config, `item_config_cook`; the defaults' path there was not
/// traced).
pub const BOT_RADIO: BotKitItem = kit_item("respawn_booster", 14, 1, None);

/// One RGD-5 frag grenade (`rgd-5`, `grenade`, item level 3, 30 silver;
/// the other grenade, `rdg-m`, is smoke at level 6) in the third pocket,
/// thrown with [`GRENADE_BIT`]: it takes two units of a pocket, and the
/// bots' pockets hold two. After the medkit, so the medkit's
/// quick-use key does not depend on whether a grenade or the radio counts
/// for quick use.
pub const BOT_GRENADE: BotKitItem = kit_item("rgd-5", 15, 1, Some(GRENADE_BIT));

/// Two bandages (`bandages`, `drugs`) in the first pocket, quick use 1: the
/// medkit's place in a kit of a level under the medkit's
/// (`bot_gear::bot_kit_of`), so the pockets never raise a kit's level.
pub const BOT_BANDAGES: BotKitItem = kit_item("bandages", 13, 2, Some(QUICK_USE_FIRST_BIT));

/// What every one of the match server's own bots wears in its role's fixed
/// kit (`lobby-server` `play::server_bot`, when no player has a kit of its
/// role: `session::v026g::bot_kits`), whatever its role: gear with three
/// pockets of two for a medkit, the radio and a grenade, and no weapon 2.
/// Its role adds weapon 1, its ammo and armour ([`BotRole::gear`]);
/// [`bot_kit`] is the whole kit.
pub const BOT_KIT: [BotKitItem; 5] = [BOT_BACK, BOT_LEGS, BOT_MEDKIT, BOT_RADIO, BOT_GRENADE];

/// How much ammo a role's weapon 1 carries: the most players do. An ammo
/// slot holds rounds, not clips (`count` is rounds; the weight is
/// `count / clip_size × clip_weight`), and the players' kits on the 0.26g
/// server (2026-10-14, kits the client's own lobby checked before sending)
/// hold 90-200 rounds of rifle and SMG ammo a slot, 15-60 of buckshot and
/// 20-40 of the Mosin's: the bots fill each of [`BOT_AMMO_SLOTS`] with the
/// most of these, 200 (Uzi, AK-74U), 60 (TOZ-34) and 40 (Mosin), within the
/// carry limit.
pub const BOT_AMMO_NOTE: () = ();

/// A server bot's role: the match server's play personality of the same
/// name (`match-server` `bots::tuning::Personality::defaults`), the class
/// of weapon it carries ([`BotRole::class`]) and its fixed kit, the weapon
/// and armour it wears when no player has a kit of its role
/// ([`BotRole::gear`]). Every fixed kit's pieces are of item level 1 to 5
/// or the starter's free ones, and none is premium.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BotRole {
    Flanker,
    Support,
    Rusher,
    Camper,
}

/// Flanker: the Uzi (`uzi`, an SMG of item level 2, 3,800 silver, 32
/// rounds of 9x19) with 150 rounds of its cheapest ammo
/// (`ammo_9x19p_para`, level 2; see [`BOT_AMMO_NOTE`]), and light Black Market armour of level 1: `bm_torso_1` (3 kg,
/// an ammo bag more) and `bm_boots_1`.
const FLANKER: [BotKitItem; 6] = [
    kit_item("uzi", 7, 1, Some(WEAPON_1_BIT)),
    kit_item("ammo_9x19p_para", 8, 200, None),
    kit_item("ammo_9x19p_para", 9, 200, None),
    kit_item("ammo_9x19p_para", 11, 200, None),
    kit_item("bm_torso_1", 2, 1, None),
    kit_item("bm_boots_1", 6, 1, None),
];

/// Support: the AK-74U (`ak_74u`, the lowest piece of the assault rifle
/// category 8: item level 5, 12,920 silver, 30 rounds of 5.45x39) with
/// 120 rounds of `ammo_5.45x39_7n6m` (level 5), heavier armour of level 3:
/// `bm_torso_4` (6 kg, the cheapest torso with a pocket, modification
/// 1030) and the helmet `bm_helmet_1`, and in the fourth pocket the torso
/// opens one more medkit (no key of its own: quick use counts filled slots,
/// and whether an emptied stack still fills its slot was not read).
const SUPPORT: [BotKitItem; 7] = [
    kit_item("ak_74u", 7, 1, Some(WEAPON_1_BIT)),
    kit_item("ammo_5.45x39_7n6m", 8, 200, None),
    kit_item("ammo_5.45x39_7n6m", 9, 200, None),
    kit_item("ammo_5.45x39_7n6m", 11, 200, None),
    kit_item("bm_torso_4", 2, 1, None),
    kit_item("bm_helmet_1", 0, 1, None),
    kit_item("medkit", 16, 1, None),
];

/// Rusher: the TOZ-34 (`toz_34`, a double-barrelled shotgun of item level
/// 1, 2,100 silver: the lowest shotgun with `toz_66`, which is a sawn-off)
/// with 30 rounds of buckshot (`ammo_12mm_buck`, level 1), and the
/// lightest armour: Scavengers' `scav_torso_1` (level 1, 3 kg) and
/// `scav_boots_1` (level 1).
const RUSHER: [BotKitItem; 6] = [
    kit_item("toz_34", 7, 1, Some(WEAPON_1_BIT)),
    kit_item("ammo_12mm_buck", 8, 60, None),
    kit_item("ammo_12mm_buck", 9, 60, None),
    kit_item("ammo_12mm_buck", 11, 60, None),
    kit_item("scav_torso_1", 2, 1, None),
    kit_item("scav_boots_1", 6, 1, None),
];

/// Camper: the Mosin carbine (`mosin_nagant`, a bolt-action rifle of the
/// sniper category 13, level 0 and free: a new account owns it,
/// [`STARTER_STASH`]) with 30 rounds of its free ammo
/// (`ammo_7.62x54r_old`), and heavier armour of level 3: Scavengers' `scav_torso_2` (6 kg)
/// and the helmet `bm_helmet_1`.
const CAMPER: [BotKitItem; 6] = [
    kit_item("mosin_nagant", 7, 1, Some(WEAPON_1_BIT)),
    kit_item("ammo_7.62x54r_old", 8, 40, None),
    kit_item("ammo_7.62x54r_old", 9, 40, None),
    kit_item("ammo_7.62x54r_old", 11, 40, None),
    kit_item("scav_torso_2", 2, 1, None),
    kit_item("bm_helmet_1", 0, 1, None),
];

impl BotRole {
    /// Every role, in the match server's order of its personalities.
    pub const ALL: [BotRole; 4] = [
        BotRole::Flanker,
        BotRole::Support,
        BotRole::Rusher,
        BotRole::Camper,
    ];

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

    /// The dictionary categories of its weapons (`bot_gear::category`):
    /// the SMGs; the assault rifles and the machine guns [choice: the
    /// support is the middle of the four, and a machine gun its kind of
    /// fire]; the shotguns; the sniper rifles. The match server's aim takes
    /// them as its personality's kind (`bots::reflex::WeaponKind::of_role`).
    pub fn categories(self) -> &'static [u8] {
        match self {
            BotRole::Flanker => &[category::SMGS],
            BotRole::Support => &[category::ASSAULT_RIFLES, category::MACHINE_GUNS],
            BotRole::Rusher => &[category::SHOTGUNS],
            BotRole::Camper => &[category::SNIPER_RIFLES],
        }
    }

    /// The most rounds of weapon 1 in each of [`BOT_AMMO_SLOTS`]: its fixed
    /// kit's ([`BOT_AMMO_NOTE`]), fewer where the carry limit wants
    /// (`bot_gear::bot_kit_of`).
    pub fn rounds_a_slot(self) -> u32 {
        match self {
            BotRole::Flanker | BotRole::Support => 200,
            BotRole::Rusher => 60,
            BotRole::Camper => 40,
        }
    }

    /// What the role's fixed kit wears besides [`BOT_KIT`]: weapon 1 (slot
    /// 7) and its ammo first, then armour.
    pub fn gear(self) -> &'static [BotKitItem] {
        match self {
            BotRole::Flanker => &FLANKER,
            BotRole::Support => &SUPPORT,
            BotRole::Rusher => &RUSHER,
            BotRole::Camper => &CAMPER,
        }
    }

    /// The role whose weapon 1 and ammo a bot of this role carries in its
    /// second kit ([`bot_kits`]): another kind of ammo, so the second kit
    /// is full when the first is spent (the owner's word, 2026-10-16: a
    /// place's ammo lasts the match, a spawn does not refill it). The Uzi
    /// and the AK-74U back each other up; the shotgun and the Mosin, slow
    /// to fire, get the one nearer their range.
    pub fn backup(self) -> BotRole {
        match self {
            BotRole::Flanker => BotRole::Support,
            BotRole::Support => BotRole::Flanker,
            BotRole::Rusher => BotRole::Flanker,
            BotRole::Camper => BotRole::Support,
        }
    }

    /// The role whose category ([`BotRole::categories`]) the weapon
    /// `dict_id` is of; none for a pistol, any other item or one the
    /// dictionary lacks.
    pub fn of_weapon(dict_id: u16) -> Option<BotRole> {
        let category = Dictionary::shared().item(dict_id)?.category;
        BotRole::ALL
            .into_iter()
            .find(|role| role.categories().contains(&category))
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

/// Every piece a bot of `role` wears: its [`BotRole::gear`], then
/// [`BOT_KIT`].
pub fn bot_kit_items(role: BotRole) -> impl Iterator<Item = BotKitItem> + Clone {
    role.gear().iter().copied().chain(BOT_KIT)
}

/// Every piece of a bot of `role`'s second kit: its [`BotRole::backup`]'s
/// weapon 1 and ammo (the first four of that gear), then the rest of the
/// first kit (armour and [`BOT_KIT`]).
pub fn bot_second_kit_items(role: BotRole) -> impl Iterator<Item = BotKitItem> + Clone {
    role.backup().gear()[..1 + BOT_AMMO_SLOTS.len()]
        .iter()
        .copied()
        .chain(role.gear()[1 + BOT_AMMO_SLOTS.len()..].iter().copied())
        .chain(BOT_KIT)
}

fn bot_loadout(items: impl Iterator<Item = BotKitItem> + Clone) -> Loadout {
    let mut loadout = Loadout::from_names(
        Dictionary::shared(),
        items.clone().map(|item| (item.slot, item.name)),
    )
    .expect("the bot kit's items exist and fit their slots");
    for (slot, item) in loadout.items.iter_mut().zip(items) {
        slot.count = item.count;
    }
    loadout
}

/// A bot of `role`'s two kits as loadouts: its own ([`bot_kit_items`])
/// and the second ([`bot_second_kit_items`]).
pub fn bot_kits(role: BotRole) -> [&'static Loadout; 2] {
    static SHARED: std::sync::OnceLock<Vec<[Loadout; 2]>> = std::sync::OnceLock::new();
    let kits = SHARED.get_or_init(|| {
        BotRole::ALL
            .into_iter()
            .map(|role| {
                [
                    bot_loadout(bot_kit_items(role)),
                    bot_loadout(bot_second_kit_items(role)),
                ]
            })
            .collect()
    });
    let index = BotRole::ALL
        .iter()
        .position(|&each| each == role)
        .expect("a role");
    let [first, second] = &kits[index];
    [first, second]
}

/// A bot of `role`'s first kit as a loadout ([`bot_kit_items`]).
pub fn bot_kit(role: BotRole) -> &'static Loadout {
    bot_kits(role)[0]
}

/// The role a profile's weapon 1 (slot 7 of its first kit) says, by its
/// category ([`BotRole::of_weapon`]): what the match server reads from the
/// profile it has of each of its bots (`Formed::profiles`). `None` for a
/// profile with no kit, or whose weapon 1 is of no role's category (a
/// player's weapon may be of one: the match server asks only of its
/// bots).
pub fn bot_role_of(profile: &MatchProfile) -> Option<BotRole> {
    let kit = profile.kits.first()?;
    let (index, _) = kit.slots[7]?;
    let item = profile.items.get(usize::from(index))?;
    BotRole::of_weapon(item.dict_id)
}

/// What the type 1 (added) modifiers of the default modifications of
/// `dict_id` add to `parameter` (e.g. `pocket_slots_modifier`).
#[cfg(test)]
fn default_modifier(dict_id: u16, parameter: &str) -> f32 {
    added_by(&default_modifications(dict_id), parameter)
}

/// The pockets a loadout opens and how many units each holds, with no
/// skills ([`KitLayout`]).
pub fn pockets(loadout: &Loadout) -> (u32, u32) {
    pockets_with(loadout, &[])
}

/// [`pockets`], its items having `own` modifications besides their
/// defaults, `(id, defect)`.
pub fn pockets_with(loadout: &Loadout, own: &[(u32, bool)]) -> (u32, u32) {
    let layout = KitLayout::of_loadout(loadout, own);
    (layout.pockets, layout.pocket_size)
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

/// What a kit's worn items and its skills open of its slots, the lobby's
/// rules for them, which the server holds every kit to ([`KitLayout::kept`]:
/// a skill or gear taken off takes back what it opened, and no later request
/// puts it back).
///
/// - Pockets: the player's `pocket_slots_count` and `pocket_slot_size` (1
///   and 1, `default.player`) plus what the worn items' modifications (their
///   defaults and their own, defects too) and the skills add, at most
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
///   Pockets or Supply Pocket (`disable_second_weapon`), not a
///   double-handed one beside another without Terminator
///   (`use_two_double_handed_weapons`; `LocalPaperDoll`).
/// - Ammo bags: the player's `ammo_bags_count` (3) plus what the worn
///   items' modifications (`ammo_bags_modifier`) and the skills (modifier
///   16) add, the lobby's `PlayerInfo.ammoBags`
///   (process_default_relocate_item 0x288E4B..0x288E65). LIKELY, as the
///   pockets: the same sum. The ammunition slots share them, a clip taking
///   its item's `required_bags`; the layout only spreads ammunition over
///   bags added ([`KitLayout::followed`]), it takes none off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitLayout {
    /// The pockets the gear and the skills open, before the tank's place ([`Self::pockets`]).
    pockets: u32,
    /// An oxygen tank worn: it takes one of the six quick places ([`QUICK_PLACES`]).
    oxygen_tank: bool,
    pocket_size: u32,
    ammo_bags: u32,
    extra_medicine: bool,
    carry: CarryRule,
    technical: technical_skills::Skills,
}

/// Whether `dict_id` is an oxygen tank: what Tank Pocket and Tank Depth need worn.
pub fn is_oxygen_tank(dict_id: u16) -> bool {
    item_params::item_params(dict_id)
        .is_some_and(|params| params.class == item_params::ItemClass::OxygenTank)
}

impl KitLayout {
    /// The pockets the kit opens: those its gear and skills open, but one place of the six for a
    /// worn oxygen tank (the owner, 2026-11-29: "the idea is to have total 6 slots including
    /// oxygen tanks"; `docs/notes/quick-slots.md`). The match opens the gear's (the exe counts
    /// them), but srp never fills the one the tank closes, so the tank keeps its quick key.
    pub fn pockets(&self) -> u32 {
        self.pockets.min(QUICK_PLACES - u32::from(self.oxygen_tank))
    }

    /// Whether the kit wears an oxygen tank, which takes one of its quick places.
    pub fn oxygen_tank(&self) -> bool {
        self.oxygen_tank
    }

    /// The pockets the gear and the skills open, the tank's place aside: what [`KitPockets`]
    /// orders by role before it closes the one for the tank.
    pub fn pockets_before_tank(&self) -> u32 {
        self.pockets
    }

    /// The layout of a kit whose worn items have `modifications`, with the
    /// skills' `modifiers` ([`skills::SkillsTree::modifiers`]); `oxygen_tank`
    /// when one of its worn items is one ([`is_oxygen_tank`]: Tank Pocket's
    /// pocket or Tank Depth's unit, exe patch 180 in the lobby, before the clamp).
    pub fn new(
        modifications: &[(u32, bool)],
        modifiers: &[f32; skills::MODIFIERS],
        oxygen_tank: bool,
    ) -> KitLayout {
        use skills::slot_modifier::*;
        let technical =
            technical_skills::Skills::parse(modifiers[technical_skills::MODIFIER]).unwrap_or_default();
        let (harness_pockets, harness_size) = match oxygen_tank {
            true => technical.tank_harness().pockets(),
            false => (0, 0),
        };
        let total = |base: u32, parameter, skill: usize, harness: u8| {
            (base as f32 + added_by(modifications, parameter) + modifiers[skill] + f32::from(harness))
                .max(0.0) as u32
        };
        let ranks = modifiers[MEDICAL_RANKS];
        let ranks = (ranks >= 0.0 && ranks < (1 << 24) as f32 && ranks.fract() == 0.0)
            .then_some(ranks as u32);
        let player = item_params::player();
        KitLayout {
            pockets: total(
                player.pocket_slots_count,
                "pocket_slots_modifier",
                POCKET_SLOTS,
                harness_pockets,
            )
            .min(MAX_POCKETS as u32),
            oxygen_tank,
            pocket_size: total(
                player.pocket_slot_size,
                "pocket_slot_size_modifier",
                POCKET_SLOT_SIZE,
                harness_size,
            )
            .min(MAX_POCKET_UNITS),
            ammo_bags: total(player.ammo_bags_count, "ammo_bags_modifier", AMMO_BAGS, 0),
            extra_medicine: ranks.is_some_and(|ranks| ranks >> ADDITIONAL_MEDICINE_BIT & 1 == 1),
            carry: CarryRule::from_modifiers(
                modifiers[DISABLE_SECOND_WEAPON],
                modifiers[USE_TWO_DOUBLE_HANDED_WEAPONS],
            ),
            technical,
        }
    }

    /// The layout of a kit wearing `loadout`, its items having `own`
    /// modifications besides their defaults, `(id, defect)`, with no skills.
    pub fn of_loadout(loadout: &Loadout, own: &[(u32, bool)]) -> KitLayout {
        let mut modifications: Vec<(u32, bool)> = loadout
            .items
            .iter()
            .flat_map(|item| default_modifications(item.dict_id))
            .collect();
        modifications.extend_from_slice(own);
        let oxygen_tank = loadout.items.iter().any(|item| is_oxygen_tank(item.dict_id));
        KitLayout::new(&modifications, &[0.0; skills::MODIFIERS], oxygen_tank)
    }

    /// The kit's ammo bags, which its ammunition slots share.
    pub fn ammo_bags(&self) -> u32 {
        self.ammo_bags
    }

    /// `slots` (each slot's dict id and units) as a kit of this layout holds
    /// them: a pocket at most what it holds of its item, nothing in a pocket
    /// it does not open, no second weapon its carry rule forbids. A slot comes
    /// back with the units it keeps, or empty.
    pub fn kept<const SLOTS: usize>(
        &self,
        slots: &[Option<(u16, u32)>; SLOTS],
    ) -> [Option<(u16, u32)>; SLOTS] {
        self.followed(self, slots)
    }

    /// [`Self::kept`] for a kit whose layout was `before`: a full pocket
    /// stays full. A pocket holding all `before` let it hold of its item
    /// holds all this layout does (gear or a skill made the pocket larger);
    /// one the player keeps below that keeps its units. Ammunition that took
    /// every ammo bag of `before` is spread over the bags of this layout
    /// ([`Self::spread_ammo`]). The units owned are the caller's to hold it to.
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
            let was_full = before
                .pocket_units(slot as u8, dict_id)
                .is_some_and(|limit| limit > 0 && units >= limit);
            let kept = match self.limit(slot as u8, dict_id, first_weapon) {
                None => units,
                Some(limit) if was_full => limit,
                Some(limit) => units.min(limit),
            };
            (kept > 0).then_some((dict_id, kept))
        });
        self.spread_ammo(before, &mut kept);
        kept
    }

    /// Full ammo bags stay full: when this layout has more ammo bags than
    /// `before` and the ammunition of `slots` took all of those, each
    /// ammunition slot's bags grow in proportion (the player's split between
    /// them is kept), in whole clips; the bags the rounding leaves go to the
    /// slots that lost most by it. Ammunition that left bags free is the
    /// player's choice and stays; no slot's rounds are lowered.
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
        if self.ammo_bags <= before.ammo_bags {
            return;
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
        if used < u64::from(before.ammo_bags).max(1) {
            return;
        }
        let bags = u64::from(self.ammo_bags);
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
            if let Some((_, rounds)) = slots[held.slot].as_mut() {
                *rounds = (*rounds).max(spread);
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
        let medicine = Dictionary::shared()
            .item(dict_id)
            .is_some_and(|item| item.category == MEDICINE_CATEGORY);
        let size = self.pocket_size + u32::from(self.extra_medicine && medicine);
        Some(self.share(dict_id).units_in(size.min(MAX_POCKET_UNITS)))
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
        match (pocket_share(dict_id), stack.map(|stack| self.technical.stack_units(stack))) {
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
    use super::*;

    /// The owner's order (2026-11-22): the base pockets but the last, the added pocket, then
    /// Artifact Container's. The added pocket declined is blocked in its place in the lobby and no
    /// slot in the game, so the game's slots close up; each keeps its item.
    #[test]
    fn a_kits_pockets_keep_their_roles() {
        use PocketRole::*;
        use PerkSlot::{Declined, Taken};
        let both = KitPockets::new(3, Some(Taken), Some(Declined), false);
        assert_eq!(
            both.slots()[..5],
            [Some(Base(0)), Some(Base(1)), Some(Added(Taken)), Some(Switched(Declined)), None]
        );
        assert_eq!(both.places()[2], Some((Added(Taken), Some(2))));
        assert_eq!(both.pockets(), 4);
        let container = KitPockets::new(3, Some(Taken), Some(Taken), false);
        assert_eq!(container.pockets(), 3);
        assert_eq!(container.slots()[3], Some(Switched(Taken)));
        // Declined: blocked in its place in the lobby, before the container's pocket, which is
        // the game's third slot.
        let declined = KitPockets::new(3, Some(Declined), Some(Declined), false);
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
        assert_eq!(KitPockets::new(6, Some(Taken), Some(Taken), false).pockets(), 6);
        let full = KitPockets::new(6, Some(Declined), None, false).places();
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
        harness[technical_skills::MODIFIER] = technical_skills::weight(technical_skills::digit(413)) as f32; // Tank Pocket
        let none = [0.0; skills::MODIFIERS];
        let mut slots: [Option<(u16, u32)>; 23] = [None; 23];
        slots[pocket] = Some((medicine, 1));
        let kept = |modifiers, tank| KitLayout::new(&[], modifiers, tank).kept(&slots)[pocket];
        assert_eq!(kept(&harness, true), Some((medicine, 1)));
        // The skill taken back, or no tank worn: the pocket goes.
        assert_eq!(kept(&none, true), None);
        assert_eq!(kept(&harness, false), None);
    }

    /// Six quick places with the tank among them (the owner, 2026-11-29): a kit wearing an oxygen
    /// tank opens five pockets at most; its sixth pocket's item goes back to the storage, and the
    /// perks' slots keep their places (the last plain pocket closes).
    #[test]
    fn an_oxygen_tank_closes_the_sixth_pocket() {
        use PerkSlot::{Declined, Taken};
        use PocketRole::{Added, Base, Switched};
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
        let worn = KitLayout::new(&[], &six, true);
        assert_eq!((worn.pockets(), worn.pockets_before_tank()), (5, 6));
        assert_eq!(worn.kept(&slots)[18], None);
        let bare = KitLayout::new(&[], &six, false);
        assert_eq!(bare.pockets(), 6);
        assert_eq!(bare.kept(&slots)[18], Some((medicine, 1)));
        // By role: five places for the pockets and the containers, the perks' slots kept.
        assert_eq!(
            KitPockets::new(6, Some(Taken), Some(Declined), true).slots(),
            [Some(Base(0)), Some(Base(1)), Some(Base(2)), Some(Added(Taken)), Some(Switched(Declined)), None]
        );
        assert_eq!(KitPockets::new(6, None, None, true).pockets(), 5);
        // Artifact Container's container past the five places: none (the match opens none either).
        assert!(!KitPockets::new(6, None, Some(Taken), true).slots().contains(&Some(Switched(Taken))));
        assert_eq!(KitPockets::new(6, Some(Taken), Some(Taken), true).slots()[5], None);
        assert_eq!(KitPockets::new(6, Some(Taken), Some(Taken), true).pockets(), 5);
        // Below five, the tank closes nothing.
        assert_eq!(KitPockets::new(4, None, None, true).pockets(), 4);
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
            let kept = KitLayout::new(&[], &modifiers, false).kept(&slots);
            (kept[smokes].map(|(_, units)| units), kept[traps].map(|(_, units)| units))
        };
        let (toxic, bear) = (technical_skills::weight(technical_skills::digit(441)) as f32, -(technical_skills::LOW as f32));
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
        skill[technical_skills::MODIFIER] = technical_skills::weight(technical_skills::digit(423)) as f32;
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
        // In the inventory: the Mosin and a clip, and the PPSh-41, which
        // fires the pistol's ammo. Each weapon fits both weapon slots.
        let stash = starter_stash();
        let stashed: Vec<(&str, u32)> = stash
            .iter()
            .map(|&(dict_id, units)| (name(dict_id), units))
            .collect();
        assert_eq!(
            stashed,
            [("mosin_nagant", 1), ("ammo_7.62x54r_old", 10), ("ppsh", 1)]
        );
        assert!(dictionary.compatible(stash[0].0, stash[1].0));
        assert!(dictionary.compatible(stash[2].0, ammo.dict_id));
        for weapon in [stash[0].0, stash[2].0] {
            assert!(dictionary.fits(weapon, 7) && dictionary.fits(weapon, 10));
        }
        assert!(dictionary.fits(stash[1].0, 8) && dictionary.fits(stash[1].0, 11));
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
        owned.extend(stash.iter().map(|&(dict_id, _)| dict_id));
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
        // No bot carries a weapon 2 (only its role's weapon 1).
        for role in BotRole::ALL {
            assert!(bot_kit(role).slot(10).is_none());
        }
        // Something that does not fit its slot is refused.
        assert!(Loadout::from_names(dictionary, [(0, "tt_33")]).is_err());
        assert!(Loadout::from_names(dictionary, [(7, "no_such_item")]).is_err());
    }

    #[test]
    fn a_bots_second_kit_has_another_weapon_and_another_ammo_at_the_most() {
        let dictionary = Dictionary::shared();
        for role in BotRole::ALL {
            let [first, second] = bot_kits(role);
            assert!(std::ptr::eq(first, bot_kit(role)));
            let weapon = |kit: &Loadout| kit.slot(7).unwrap().dict_id;
            let ammo = |kit: &Loadout| kit.slot(BOT_AMMO_SLOTS[0]).unwrap().dict_id;
            assert_ne!(weapon(first), weapon(second), "{role}");
            assert_ne!(ammo(first), ammo(second), "{role}: the same ammo");
            assert_eq!(
                BotRole::of_weapon(weapon(second)),
                Some(role.backup()),
                "{role}"
            );
            assert!(second.slot(10).is_none(), "{role}: no weapon 2");
            for slot in BOT_AMMO_SLOTS {
                let item = second.slot(slot).unwrap();
                assert!(
                    dictionary.compatible(weapon(second), item.dict_id),
                    "{role}"
                );
                assert_eq!(item.dict_id, ammo(second));
                // The backup role's own count: the most players carry.
                let own = bot_kit(role.backup()).slot(slot).unwrap();
                assert_eq!(item.count, own.count, "{role}");
            }
            // The rest is the first kit's: its armour, pockets and keys.
            let rest = |kit: &Loadout| -> Vec<(u8, u16, u32)> {
                kit.items
                    .iter()
                    .filter(|item| item.slot != 7 && !BOT_AMMO_SLOTS.contains(&item.slot))
                    .map(|item| (item.slot, item.dict_id, item.count))
                    .collect()
            };
            assert_eq!(rest(first), rest(second), "{role}");
            assert_eq!(pockets(first), pockets(second), "{role}");
            assert!(second.fits_carry_limit(), "{role}: {}", second.weight());
        }
    }

    #[test]
    fn the_bots_kit_has_a_pocket_for_each_thing_it_uses() {
        let dictionary = Dictionary::shared();
        let params = |dict_id: u16| item_params::item_params(dict_id).unwrap();
        for role in BotRole::ALL {
            let kit = bot_kit(role);
            let wanted: Vec<BotKitItem> = bot_kit_items(role).collect();
            assert_eq!(kit.items.len(), wanted.len(), "{role}");
            for (item, wanted) in kit.items.iter().zip(&wanted) {
                let entry = dictionary.item(item.dict_id).unwrap();
                assert_eq!((entry.name.as_str(), item.slot), (wanted.name, wanted.slot));
                assert!(dictionary.fits(item.dict_id, item.slot), "{}", wanted.name);
                assert!(!entry.is_premium, "{}", wanted.name);
                assert!(params(item.dict_id).item_level <= 5, "{}", wanted.name);
                assert_eq!(item.count, wanted.count);
                if !entry.is_stack {
                    assert_eq!(item.count, 1, "{}", wanted.name);
                }
            }
            // One slot each.
            let mut slots: Vec<u8> = wanted.iter().map(|item| item.slot).collect();
            slots.sort_unstable();
            slots.dedup();
            assert_eq!(slots.len(), wanted.len(), "{role}");
            // Each weapon has an ammo it fires, at least a clip of it (the
            // pistol a clip, weapon 1 a life's worth: `BOT_AMMO_NOTE`).
            // Weapon 1 only, its ammo in an ammo slot for each bag.
            assert!(kit.slot(10).is_none(), "{role}: no weapon 2");
            let weapon = kit.slot(7).unwrap();
            for slot in BOT_AMMO_SLOTS {
                let ammo = kit.slot(slot).unwrap();
                assert!(
                    dictionary.compatible(weapon.dict_id, ammo.dict_id),
                    "{role}"
                );
                assert!(ammo.count >= item_params::shop_unit(ammo.dict_id), "{role}");
                assert!(ammo.count <= 200, "{role}: more than players carry");
            }
            assert!(BOT_AMMO_SLOTS.len() as u32 <= item_params::player().ammo_bags_count);
            assert!(kit.fits_carry_limit(), "{role}: {}", kit.weight());

            // The pockets: every pocket item in an open pocket, at most a
            // pocket's worth of it (one of an item that fills a whole
            // pocket).
            let (count, size) = pockets(kit);
            let expected = if role == BotRole::Support { 4 } else { 3 };
            assert_eq!((count, size), (expected, 2), "{role}");
            let open = &POCKET_SLOTS[..count as usize];
            for item in kit
                .items
                .iter()
                .filter(|item| POCKET_SLOTS.contains(&item.slot))
            {
                assert!(open.contains(&item.slot), "{role}: slot {}", item.slot);
                let limit = params(item.dict_id).pocket_share.units_in(size);
                assert!(item.count >= 1 && item.count <= limit, "slot {}", item.slot);
            }

            // The keys: weapon 1 is the role's, weapon 2 the pistol; the
            // medkit is quick use 1, the first filled slot of the client's
            // order; the grenade is the first one in the pockets.
            let filled: Vec<u8> = QUICK_USE_ORDER
                .iter()
                .copied()
                .filter(|&slot| kit.slot(slot).is_some())
                .collect();
            let bit = BOT_MEDKIT.input_bit.unwrap();
            assert_eq!(
                filled[usize::from(bit - QUICK_USE_FIRST_BIT)],
                BOT_MEDKIT.slot
            );
            let first_grenade = POCKET_SLOTS.iter().copied().find(|&slot| {
                kit.slot(slot)
                    .is_some_and(|item| params(item.dict_id).kind == "grenade")
            });
            assert_eq!(first_grenade, Some(BOT_GRENADE.slot));
            assert_eq!(role.gear()[0].slot, 7);
            assert_eq!(role.gear()[0].input_bit, Some(WEAPON_1_BIT));
        }
        assert_eq!(pockets(starter()), (1, 1));
        assert_eq!(BOT_RADIO.input_bit, None);
        assert_eq!(BOT_GRENADE.input_bit, Some(GRENADE_BIT));

        // What each is.
        let kit = bot_kit(BotRole::Flanker);
        let kind = |item: BotKitItem| params(kit.slot(item.slot).unwrap().dict_id).kind;
        assert_eq!(kind(BOT_MEDKIT), "drugs");
        assert_eq!(kind(BOT_RADIO), "booster");
        assert_eq!(kind(BOT_GRENADE), "grenade");
        let radio = kit.slot(BOT_RADIO.slot).unwrap().dict_id;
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

        // The pocket gear is the cheapest that opens the two more pockets
        // needed: of every pair of pieces for two slots (or one piece) that
        // sell for silver.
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
        let cost = |item: BotKitItem| {
            dictionary
                .item(kit.slot(item.slot).unwrap().dict_id)
                .unwrap()
                .base_cost
        };
        assert_eq!(cost(BOT_BACK) + cost(BOT_LEGS), cheapest);
        assert_eq!((cost(BOT_BACK), cost(BOT_LEGS)), (6650, 6830));
    }

    #[test]
    fn each_role_has_its_weapon_and_armour() {
        let dictionary = Dictionary::shared();
        let params = |name: &str| {
            item_params::item_params(dictionary.item_named(name).unwrap().dict_id).unwrap()
        };
        let weapon = |role: BotRole| role.gear()[0].name;
        assert_eq!(weapon(BotRole::Flanker), "uzi");
        assert_eq!(weapon(BotRole::Support), "ak_74u");
        assert_eq!(weapon(BotRole::Rusher), "toz_34");
        assert_eq!(weapon(BotRole::Camper), "mosin_nagant");
        // The kinds: an SMG, the assault-rifle category, a shotgun, the
        // sniper category.
        let category = |name: &str| dictionary.item_named(name).unwrap().category;
        assert_eq!(params("uzi").kind, "wpn_smg");
        assert_eq!(category("ak_74u"), 8);
        assert_eq!(params("toz_34").kind, "wpn_dbrl");
        assert_eq!(category("toz_34"), 14);
        assert_eq!(category("mosin_nagant"), 13);
        // Each is the lowest of its kind that sells for silver (the
        // Mosin is free).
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
        assert_eq!(params("toz_34").item_level, lowest(14));
        assert_eq!(params("mosin_nagant").item_level, lowest(13));
        assert_eq!(params("uzi").item_level, 2);
        // Light armour for the rusher and the flanker, heavier for the
        // support and the camper.
        let armour = |role: BotRole| -> f32 {
            role.gear()
                .iter()
                .filter(|item| item.slot <= 6)
                .map(|item| params(item.name).weight)
                .sum()
        };
        for light in [BotRole::Rusher, BotRole::Flanker] {
            for heavy in [BotRole::Support, BotRole::Camper] {
                assert!(armour(light) < armour(heavy), "{light} {heavy}");
            }
        }
        // The support has a third medkit.
        let medkits = |role: BotRole| -> u32 {
            bot_kit_items(role)
                .filter(|item| item.name == "medkit")
                .map(|item| item.count)
                .sum()
        };
        assert_eq!(medkits(BotRole::Support), 3);
        assert_eq!(medkits(BotRole::Rusher), 2);
    }

    #[test]
    fn a_bots_role_reads_back_from_its_profile() {
        use super::super::match_msgs::static_info::MatchProfile;
        use super::super::skills::MODIFIERS;

        let dictionary = Dictionary::shared();
        for role in BotRole::ALL {
            let profile = MatchProfile::from_loadout(
                "Bot-1",
                0,
                bot_kit(role),
                [0.0; MODIFIERS],
                dictionary,
                1,
            );
            assert_eq!(bot_role_of(&profile), Some(role));
            let weapon = dictionary.item_named(role.gear()[0].name).unwrap();
            assert_eq!(BotRole::of_weapon(weapon.dict_id), Some(role));
        }
        // A player in the starter kit, or one with no kit, has no role.
        let player =
            MatchProfile::from_loadout("Alice", 0, starter(), [0.0; MODIFIERS], dictionary, 1);
        assert_eq!(bot_role_of(&player), None);
        let empty = MatchProfile {
            kits: Vec::new(),
            ..player
        };
        assert_eq!(bot_role_of(&empty), None);
        // The weapons differ, so the reading is one to one.
        let mut weapons: Vec<&str> = BotRole::ALL
            .iter()
            .map(|role| role.gear()[0].name)
            .collect();
        weapons.sort_unstable();
        weapons.dedup();
        assert_eq!(weapons.len(), 4);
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
}
