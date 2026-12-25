//! A 0.26g account as the lobby serves it (`docs/notes/lobby.md`
//! §2.5..§2.14): one account with up to three kits that share its level,
//! experience and skills, one inventory they all equip from,
//! money, reputations and the faction whose quests it takes.
//!
//! Against 0.21d (`survarium::v021d::account`): a kit ("profile" to the
//! client) holds only its slots; level, experience and skills
//! moved to the account. A slot names an item of the inventory by its
//! instance id and how many of it the kit takes; the item itself (its
//! condition or count, modifications, upgrades) is kept once.

use quick_order::Order as QuickOrder;
use survarium::v021d;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::faces::Face;
use survarium::v026g::item_params;
use survarium::v026g::loadouts::{self, AMMO_SLOTS, KitLayout, Loadout, POCKET_SLOTS};
pub use survarium::v026g::loadouts::{
    ARTIFACT_CONTAINER, DEEP_POCKETS, KitPerks, KitPockets, PerkSlot, PocketRole, SlotPerk,
};
use survarium::v026g::lobby::{FULL_CONDITION, limits};
use survarium::v026g::modifications::RerollChoices;
use survarium::v026g::quests::FACTIONS;
use survarium::v026g::armour_sets::{ArmourSet, ArmourSets};
use survarium::v026g::set_skill_points::{self, Ranks};
use survarium::v026g::skills::{self, BuildId, SkillsTree};

use super::skill_builds::SkillBuilds;

/// The kits an account has: the client's array holds three.
pub const KITS: usize = limits::KITS;
/// Slots of a kit.
pub const KIT_SLOTS: usize = limits::KIT_SLOTS;
/// The original table ends at 100. Five further levels each cost three
/// times the previous step, starting with 3 × 25,250 XP.
const CLASSIC_LEVELS: u8 = 100;
pub const MAX_LEVEL: u8 = CLASSIC_LEVELS + 5;

/// One upgrade on an item (`survarium::upgrade`): a camouflage or a decal
/// (`super::items_rules`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Upgrade {
    /// The item id of the cosmetic; it stays in the inventory.
    pub id: u32,
    /// Its dict id.
    pub a: u32,
    /// What the decal editor set (`46 05`).
    pub value: u64,
    /// The slot: 0 and 1 decals, 3 the camouflage.
    pub param: u8,
}

/// What an item keeps of its modification changes ("reroll",
/// `super::items_rules`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reroll {
    /// The modification changed last (the window marks it); 0: none yet.
    /// Not a lock: any of the item's own may be changed (the owner's rule
    /// of 2026-10-22, `docs/notes/reroll-keep-old.md`). How many changes
    /// were made is not kept: the price does not grow with them (the
    /// owner's rule of 2026-10-25).
    pub modification: u32,
    /// A paid change that waits for its choice: the modification it
    /// replaces and the ones offered.
    pub offer: Option<(u32, RerollChoices)>,
}

/// One item instance of the inventory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The instance id: non-zero, never reused.
    pub item_id: u32,
    pub dict_id: u16,
    /// A stack's count in units (rounds of ammo), or an item's condition
    /// × 10 000 ([`FULL_CONDITION`] is 100).
    pub condition_or_stack: u32,
    /// `(id, state)`: a modification (false) or a defect (true), each of
    /// `survarium::v026g::modifications`; at most 8.
    pub modifications: Vec<(u32, bool)>,
    /// The logical slots of this item, including a gun's fitted parts.
    pub upgrades: Vec<Upgrade>,
    pub reroll: Reroll,
    pub roll_seed: u32,
}

/// What a slot of a kit holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitSlot {
    /// An item of the account's inventory.
    pub item_id: u32,
    /// For a stack the units the kit takes into a life (at most what is
    /// owned); 1 for anything else.
    pub count: u32,
}

/// Why a kit's perk slot was not changed ([`Account::set_perk_slot`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerkError {
    /// No kit at that place.
    NoSuchKit,
    /// The account lacks the perk: no slot to choose.
    NoSkill,
}

impl std::fmt::Display for PerkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for PerkError {}

/// One kit: the client's "profile".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kit {
    /// Non-zero and distinct among the account's kits.
    pub id: u32,
    /// Empty: the client shows its own name for the kit's place.
    pub name: String,
    /// Bumped on every change of what the kit holds or gives, so the client
    /// rebuilds the character it shows.
    pub revision: u32,
    pub slots: [Option<KitSlot>; KIT_SLOTS],
    /// What the kit makes of each perk's slot ([`Account::set_perk_slot`]).
    pub perks: KitPerks,
    /// Which quick place each quick key uses (`quick-slots.md`): the lobby sets it whole, srp
    /// keeps it, the match gets it (`MatchKit::ordered`). The kit's contents never rewrite it:
    /// [`QuickOrder::keys`] is what it means for whatever the kit holds.
    pub quick_order: QuickOrder,
}

impl Kit {
    pub fn empty(id: u32) -> Self {
        Self {
            id,
            name: String::new(),
            revision: 1,
            slots: [None; KIT_SLOTS],
            perks: KitPerks::default(),
            quick_order: QuickOrder::DEFAULT,
        }
    }

    /// The slot holding `item_id`, if any.
    pub fn slot_of(&self, item_id: u32) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.is_some_and(|slot| slot.item_id == item_id))
    }
}

/// A quest the account has. 0.26g has no proposals to swap to (the client's
/// `accept_change_quest` is gone): every quest held is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestInstance {
    pub instance_id: u32,
    pub quest_id: u32,
    /// Games counted towards it.
    pub games: u32,
    /// Unix seconds.
    pub expires_at: u64,
}

/// Everything the 0.26g lobby keeps of an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    /// The nickname other players see.
    pub name: String,
    /// The clan abbreviation; empty without a clan.
    pub clan_tag: String,
    /// Silver, the one currency (gold was removed 2026-11-08: the balances
    /// were paid back in silver once, `persist::PAID_BACK`).
    pub generic_money: u32,
    /// All the experience earned; the level follows from it ([`level_at`]).
    pub exp_total: u32,
    /// Its skill builds and the build each loadout carries (`skill-loadouts.md`); the skills in
    /// effect are the active loadout's ([`Self::skills`]).
    pub skill_builds: SkillBuilds,
    /// `(faction, points)` for the factions the lobby shows, 1..=4.
    pub reputations: Vec<(u8, u32)>,
    /// The faction whose quests it takes; 0 until it chooses one.
    pub quest_faction: u8,
    /// A rating of its wins and losses against what was expected: shown to
    /// nobody, kept for the log and its refit
    /// ([`super::balance`]); the sides no longer count it.
    pub balance: super::balance::Balance,
    /// Its kills and deaths by the equipment level of the matches: what
    /// the sides of a match are made with ([`super::level_stats`]).
    pub level_stats: super::level_stats::LevelStats,
    pub kits: Vec<Kit>,
    /// The id of the kit it plays.
    pub active_kit: u32,
    /// Everything it owns, the equipped items included. Never a round: those are every
    /// account's, not owned ([`super::rounds`]; [`Self::item`] finds them).
    pub inventory: Vec<Item>,
    /// The id the next new item instance gets.
    pub next_item_id: u32,
    pub quests: Vec<QuestInstance>,
    /// `(quest id, until)`: quests resting after being done, Unix seconds.
    pub quest_cooldowns: Vec<(u32, u64)>,
    pub next_quest_instance: u32,
    /// The auto-repair box, the tutorial's steps and the daily bonus
    /// ([`super::extras`]).
    pub extras: super::extras::Extras,
    /// `(map, matches)`: how many matches the account was put in on each
    /// map (`maps::MapMode::level`), by map; the matchmaker draws the maps
    /// its players played less more often ([`super::matchmaking`]).
    pub map_plays: Vec<(u8, u32)>,
    /// The settings of the last room it made by hand, its create window's
    /// start ([`super::room_settings`]); none before its first.
    pub room_settings: Option<super::room_settings::RoomSettings>,
    /// Its matches of each mode the hud introduces with a notice, up to
    /// three: its first three of a mode show it ([`super::mode_intro`]).
    pub mode_introductions: super::mode_intro::Introductions,
    /// The matches whose random item it has had, sorted, of those whose reports are kept: a drop card used on the
    /// results screen ([`super::rewards::Results::use_drop_card`]), one a match, or what a mission's stashes gave it at
    /// its end. Kept with the account, so the mark is written with the item given.
    pub drop_cards: Vec<u32>,
    /// Its five kit presets, preset 1 first; none: empty. The active
    /// one's place is always empty: the kits are it ([`super::presets`]).
    pub presets: [Option<super::presets::Preset>; super::presets::PRESETS],
    /// The preset the kits are, 1 to 5.
    pub active_preset: u8,
    /// The face it is drawn with, one an account (`face-choice.md`): 0 until
    /// it chooses one in the lobby.
    pub face: Face,
    /// The names it gave its weapons and armour ([`super::item_names`]).
    pub item_names: super::item_names::ItemNames,
    /// The names it gave its loadouts ([`super::item_names`]).
    pub loadout_names: super::item_names::LoadoutNames,
    /// The real server's: the end of the last offline match whose rewards it took
    /// ([`super::offline::take`]); none before the first.
    pub offline_cutoff: Option<super::offline::UnixTime>,
    /// The reticle it chose for each of its scope items (`reticle-choice.md`): none until it
    /// chooses one in the lobby.
    pub reticles: super::reticles::ScopeReticles,
}

/// The pockets of a kit's `slots` ([`POCKET_SLOTS`]) holding an item type
/// (a dict id; `dict_of` gives an item id's) that an earlier pocket of it
/// holds: the rule is one pocket an item type, its units within that
/// pocket's size (`docs/notes/one-pocket-a-type.md`). A booster in a pocket
/// adds its bonus at every spawn, so a type in two pockets gave it twice.
/// Ammo slots are no pockets: the ammo window spreads one ammo over the
/// ammo bags by design.
pub fn doubled_pockets(
    slots: &[Option<KitSlot>; KIT_SLOTS],
    dict_of: impl Fn(u32) -> Option<u16>,
) -> Vec<usize> {
    let mut seen: Vec<u16> = Vec::new();
    let mut doubled = Vec::new();
    for pocket in POCKET_SLOTS.map(usize::from) {
        let Some(dict_id) = slots[pocket].and_then(|held| dict_of(held.item_id)) else {
            continue;
        };
        if seen.contains(&dict_id) {
            doubled.push(pocket);
        } else {
            seen.push(dict_id);
        }
    }
    doubled
}

/// Whether `skills` (`(id, points)`) have one of `perk`'s skills.
fn perk_owned(skills: &[(u16, u8)], perk: SlotPerk) -> bool {
    skills
        .iter()
        .any(|&(id, points)| points > 0 && perk.skills().contains(&id))
}

/// The skill points the armour sets of `tree` give (the game data's table).
fn tree_points(tree: u16) -> Option<u8> {
    ArmourSets::shared().tree_points(tree)
}

/// The trees whose sets give skill points that the kits `kits` (each its worn items' dict ids) wear
/// whole ([`ArmourSets::whole`]), each once (`set-skill-points.md`: a tree's points do not stack; a
/// kit that can not play gives them as well).
fn set_trees<I: IntoIterator<Item = u16>>(kits: impl IntoIterator<Item = I>) -> Vec<u16> {
    let mut trees = Vec::new();
    for worn in kits {
        if let Some(points) = ArmourSets::shared().whole(worn).and_then(ArmourSet::skill_points)
            && !trees.contains(&points.tree)
        {
            trees.push(points.tree);
        }
    }
    trees
}

/// The ranks in effect of a loadout of a build of own ranks `own` and set ranks `set` whose kits
/// wear sets of the trees `trees` ([`set_trees`]): `own`, and on top of them the set ranks of those
/// trees, in every kit of the loadout.
fn ranks_in_effect(own: &[(u16, u8)], set: &[(u16, u8)], trees: &[u16]) -> Ranks {
    set_skill_points::merged(own, &set_skill_points::in_trees(set, trees))
}

/// The ids of the items `slots` hold.
fn worn_ids(slots: &[Option<KitSlot>; KIT_SLOTS]) -> Vec<u32> {
    slots.iter().flatten().map(|held| held.item_id).collect()
}

/// What a layout keeps ([`KitLayout::kept`], [`KitLayout::followed`]) put
/// into a kit's or a preset's `slots`: `held` is each slot's dict id and
/// units (`None` for an empty one, or one whose item is not known, which
/// stays as it is), `kept` what the layout keeps of them, `units` a slot's
/// units.
fn keep_into<S>(
    slots: &mut [Option<S>; KIT_SLOTS],
    held: &[Option<(u16, u32)>; KIT_SLOTS],
    kept: [Option<(u16, u32)>; KIT_SLOTS],
    units: fn(&mut S) -> &mut u32,
) {
    for ((slot, held), kept) in slots.iter_mut().zip(held).zip(kept) {
        if held.is_none() {
            continue;
        }
        match (slot.as_mut(), kept) {
            (Some(slot), Some((_, kept))) => *units(slot) = kept,
            _ => *slot = None,
        }
    }
}

/// The cost of reaching a level from the one below. The lobby progress
/// packet also needs an upper bound when already at the cap.
fn level_cost(level: u8) -> u32 {
    let classic = level.min(CLASSIC_LEVELS);
    v021d::results::experience_for_level(classic + 1) * 3_u32.pow(u32::from(level - classic))
}

/// Reached level, its XP threshold and the next threshold. A new
/// account starts at zero and earns one skill point per level.
pub fn level_at(total: u32) -> (u8, u32, u32) {
    let (mut level, mut start) = (0_u8, 0_u32);
    let mut next = level_cost(1);
    while total >= next && level < MAX_LEVEL {
        level += 1;
        start = next;
        next += level_cost(level + 1);
    }
    (level, start, next)
}

/// The experience where `level` starts ([`level_at`]'s table).
pub fn level_start(level: u8) -> u32 {
    (1..=level.min(MAX_LEVEL)).map(level_cost).sum()
}

/// A name cut to what the client's 64-byte buffers take.
pub fn cap_name(name: &str) -> String {
    survarium::v026g::lobby::cut(name, limits::NAME).to_owned()
}

impl Account {
    /// The stock account, the tests' (and [`super::GameAccounts::get_or_create`]'s):
    /// three kits, the first wearing the game's free pistol
    /// ([`loadouts::starter`]: the TT-33 and a clip of its round), the Mosin
    /// carbine and the PPSh-41 owned ([`loadouts::starter_stash`]), no money. A player's account is made
    /// from nothing and what the game data's table gives
    /// ([`super::GameAccounts::sign_up`], `tutorial::NewAccount`).
    pub fn new(name: &str) -> Self {
        let mut account = Self::with_loadout(name, loadouts::starter());
        for &dict_id in loadouts::starter_stash() {
            account.add_item(dict_id, FULL_CONDITION);
        }
        account
    }

    /// A new account whose first kit wears `loadout`.
    pub fn with_loadout(name: &str, loadout: &Loadout) -> Self {
        let dictionary = Dictionary::shared();
        let mut account = Self {
            name: cap_name(name),
            clan_tag: String::new(),
            generic_money: 0,
            exp_total: 0,
            skill_builds: SkillBuilds::default(),
            reputations: FACTIONS.iter().map(|&faction| (faction, 0)).collect(),
            quest_faction: 0,
            balance: Default::default(),
            level_stats: Default::default(),
            kits: (1..=KITS as u32).map(Kit::empty).collect(),
            active_kit: 1,
            inventory: Vec::new(),
            next_item_id: 1,
            quests: Vec::new(),
            quest_cooldowns: Vec::new(),
            next_quest_instance: 1,
            extras: Default::default(),
            map_plays: Vec::new(),
            room_settings: None,
            mode_introductions: Default::default(),
            drop_cards: Vec::new(),
            presets: [const { None }; super::presets::PRESETS],
            active_preset: super::presets::FIRST_PRESET,
            face: Face::DEFAULT,
            item_names: Default::default(),
            loadout_names: Default::default(),
            offline_cutoff: None,
            reticles: Default::default(),
        };
        for worn in &loadout.items {
            let Some(entry) = dictionary.item(worn.dict_id) else {
                continue;
            };
            let slot = usize::from(worn.slot);
            if slot >= KIT_SLOTS || !dictionary.fits(worn.dict_id, worn.slot) {
                continue;
            }
            let (value, count) = if entry.is_stack {
                (worn.count, worn.count)
            } else {
                (FULL_CONDITION, 1)
            };
            let item_id = account.add_item(worn.dict_id, value);
            account.kits[0].slots[slot] = Some(KitSlot { item_id, count });
        }
        let mut slots = account.kits[0].slots;
        account.keep_to_layout(0, &mut slots);
        account.kits[0].slots = slots;
        account
    }

    /// Puts units of a stack into the inventory: onto the stack owned, else
    /// as a new one. Returns its item id. A round is every account's already
    /// ([`super::rounds`]): its id, and nothing is added.
    pub fn add_to_stack(&mut self, dict_id: u16, units: u32) -> u32 {
        if let Some(round) = super::rounds::of_dict(dict_id) {
            return round.item_id;
        }
        match self
            .inventory
            .iter_mut()
            .find(|item| item.dict_id == dict_id)
        {
            Some(owned) => {
                let (item_id, before) = (owned.item_id, owned.condition_or_stack);
                owned.condition_or_stack = before.saturating_add(units);
                self.stack_grew(item_id, before);
                item_id
            }
            None => self.add_item(dict_id, units),
        }
    }

    /// A new instance into the inventory; returns its id. A round is every
    /// account's already ([`super::rounds`]): its id, and nothing is added.
    pub fn add_item(&mut self, dict_id: u16, condition_or_stack: u32) -> u32 {
        if let Some(round) = super::rounds::of_dict(dict_id) {
            return round.item_id;
        }
        let item_id = self.next_item_id;
        self.next_item_id += 1;
        self.inventory.push(Item {
            item_id,
            dict_id,
            condition_or_stack,
            modifications: Vec::new(),
            upgrades: Vec::new(),
            reroll: Reroll::default(),
            roll_seed: survarium::v026g::drops::Rng::from_time().below(u32::MAX),
        });
        item_id
    }

    /// An owned item, or a round ([`super::rounds`]): what a kit's slot names.
    pub fn item(&self, item_id: u32) -> Option<&Item> {
        self.inventory
            .iter()
            .find(|item| item.item_id == item_id)
            .or_else(|| super::rounds::by_id(item_id))
    }

    /// The dictionary ids of everything it owns, for a drop roll
    /// (`drops::roll`).
    pub fn owned_dict_ids(&self) -> Vec<u16> {
        self.inventory.iter().map(|item| item.dict_id).collect()
    }

    pub fn item_mut(&mut self, item_id: u32) -> Option<&mut Item> {
        self.inventory
            .iter_mut()
            .find(|item| item.item_id == item_id)
    }

    pub fn kit(&self, kit_id: u32) -> Option<&Kit> {
        self.kits.iter().find(|kit| kit.id == kit_id)
    }

    pub fn kit_index(&self, kit_id: u32) -> Option<usize> {
        self.kits.iter().position(|kit| kit.id == kit_id)
    }

    /// The kit it plays; the first if the active id is stale.
    pub fn active(&self) -> Option<&Kit> {
        self.kit(self.active_kit).or_else(|| self.kits.first())
    }

    /// Whether the kit at `index` may be used at `now`: every kit of the
    /// account. The original game kept a kit for a premium account (the
    /// client's state 2, `KIT_PREMIUM`, PROVEN; that it was the third,
    /// LIKELY); srp gives all three to everyone (the owner's choice,
    /// 2026-10-17) and has no premium account (2026-11-09), so every kit is
    /// sent as `KIT_READY`.
    pub fn kit_usable(&self, index: usize, _now: u64) -> bool {
        index < self.kits.len()
    }

    /// The active kit is none the account may use: back to the first kit.
    /// Call it before the account goes out (a sign-in, a Play). Returns
    /// whether the active kit changed.
    pub fn settle_active_kit(&mut self, now: u64) -> bool {
        let usable = self
            .kit_index(self.active_kit)
            .is_some_and(|index| self.kit_usable(index, now));
        match self.kits.first() {
            Some(first) if !usable => {
                self.active_kit = first.id;
                true
            }
            _ => false,
        }
    }

    /// `(level, where it starts, where the next starts)`.
    pub fn level_progress(&self) -> (u8, u32, u32) {
        level_at(self.exp_total)
    }

    pub fn level(&self) -> u8 {
        self.level_progress().0
    }

    /// Adds experience; returns the levels reached by it.
    pub fn add_experience(&mut self, amount: u32) -> Vec<u8> {
        let before = self.level();
        self.exp_total = self.exp_total.saturating_add(amount);
        (before + 1..=self.level()).collect()
    }

    /// The skill points the build in effect does not spend.
    pub fn free_skill_points(&self) -> u32 {
        u32::from(self.level()).saturating_sub(self.skill_builds.spent(self.active_build()))
    }

    /// The skill build the active loadout carries: the skills in effect.
    pub fn active_build(&self) -> BuildId {
        self.skill_builds.pick(self.active_preset)
    }

    /// The skills in effect, `(skill id, points)`: the active loadout's build. The lobby's skills
    /// window, the kits' modifier blocks (the match's only source of skills) and the kits' layouts
    /// read them.
    pub fn skills(&self) -> &[(u16, u8)] {
        self.skill_builds.build(self.active_build())
    }

    /// The skills in effect to replace as they are, the kits not held to them: for a new account's
    /// grant and for tests. The lobby's changes go through [`Self::change_skills`].
    pub fn skills_mut(&mut self) -> &mut Vec<(u16, u8)> {
        let build = self.active_build();
        self.skill_builds.build_mut(build)
    }

    pub fn reputation(&self, faction: u8) -> u32 {
        self.reputations
            .iter()
            .find(|&&(id, _)| id == faction)
            .map_or(0, |&(_, points)| points)
    }

    /// Its reputation level with `faction` (`factions_dict`).
    pub fn reputation_level(&self, faction: u8) -> u8 {
        Dictionary::shared().reputation_level(faction, self.reputation(faction))
    }

    /// Adds reputation with a faction the lobby shows; returns the levels
    /// reached by it. The points stop at what the wire's u16 holds.
    pub fn add_reputation(&mut self, faction: u8, amount: u32) -> Vec<u8> {
        let before = self.reputation_level(faction);
        let Some(entry) = self.reputations.iter_mut().find(|(id, _)| *id == faction) else {
            return Vec::new();
        };
        entry.1 = entry.1.saturating_add(amount).min(u32::from(u16::MAX));
        (before + 1..=self.reputation_level(faction)).collect()
    }

    /// The slots of `kit` whose item is worn in a slot another worn item
    /// covers ([`item_params::covered_slots`]), and which the rule of the
    /// lobby (`rules::move_items`) never lets be filled. An item covering
    /// more slots is kept before one covering fewer (then by slot): it
    /// takes off what it covers, and an item that would cover a kept one is
    /// itself taken off.
    pub fn covered_items(&self, kit: &Kit) -> Vec<usize> {
        let covers = |slot: usize| -> &'static [u8] {
            kit.slots[slot]
                .and_then(|held| self.item(held.item_id))
                .map_or(&[], |item| item_params::covered_slots(item.dict_id))
        };
        let mut worn: Vec<usize> = (0..KIT_SLOTS)
            .filter(|&slot| kit.slots[slot].is_some())
            .collect();
        worn.sort_by_key(|&slot| (std::cmp::Reverse(covers(slot).len()), slot));
        let mut kept: Vec<usize> = Vec::new();
        let mut covered = [false; KIT_SLOTS];
        let mut off = Vec::new();
        for slot in worn {
            let over_kept = covers(slot).iter().any(|&c| kept.contains(&usize::from(c)));
            if covered[slot] || over_kept {
                off.push(slot);
                continue;
            }
            for &c in covers(slot) {
                if let Some(c) = covered.get_mut(usize::from(c)) {
                    *c = true;
                }
            }
            kept.push(slot);
        }
        off.sort_unstable();
        off
    }

    /// The account drawn with `face` from now on (`face-choice.md`): every
    /// kit's revision bumped, so the lobby draws its characters again.
    /// Whether it was another face.
    pub fn choose_face(&mut self, face: Face) -> bool {
        if self.face == face {
            return false;
        }
        self.face = face;
        for kit in &mut self.kits {
            kit.revision = kit.revision.wrapping_add(1);
        }
        true
    }

    /// Takes off, to the inventory, every item [`Self::covered_items`]
    /// names, in every kit: a kit saved before the rule (a mask under a
    /// helmet that has one built in). How many it took off.
    pub fn uncover_kits(&mut self) -> usize {
        let mut taken = 0;
        for index in 0..self.kits.len() {
            let off = self.covered_items(&self.kits[index]);
            if off.is_empty() {
                continue;
            }
            let kit = &mut self.kits[index];
            for slot in &off {
                kit.slots[*slot] = None;
            }
            kit.revision = kit.revision.wrapping_add(1);
            taken += off.len();
        }
        taken
    }

    /// The pockets of `kit` that break the rule of one pocket an item type
    /// ([`doubled_pockets`]).
    pub fn doubled_pockets(&self, kit: &Kit) -> Vec<usize> {
        doubled_pockets(&kit.slots, |item_id| {
            self.item(item_id).map(|item| item.dict_id)
        })
    }

    /// Makes every kit keep the rule of one pocket an item type
    /// (`docs/notes/one-pocket-a-type.md`): of the pockets holding one type,
    /// the first keeps it, with the most units any of them held, and the
    /// others are emptied. A slot only names units of the inventory's stack,
    /// so nothing leaves the inventory: what the emptied pockets named is in
    /// the storage. (The most, not the sum: every pocket of a kit has one
    /// size, which the server does not know, and each of them held what fit
    /// it.) A kit that changed gets a new revision. How many pockets it
    /// emptied.
    pub fn merge_pockets(&mut self) -> usize {
        let mut emptied = 0;
        for index in 0..self.kits.len() {
            let mut slots = self.kits[index].slots;
            // `(dict id, the first pocket holding it)`.
            let mut first: Vec<(u16, usize)> = Vec::new();
            let mut changed = false;
            for pocket in POCKET_SLOTS.map(usize::from) {
                let Some(held) = slots[pocket] else {
                    continue;
                };
                let Some(dict_id) = self.item(held.item_id).map(|item| item.dict_id) else {
                    continue;
                };
                match first.iter().find(|&&(id, _)| id == dict_id) {
                    Some(&(_, kept)) => {
                        if let Some(kept) = slots[kept].as_mut() {
                            kept.count = kept.count.max(held.count);
                        }
                        slots[pocket] = None;
                        changed = true;
                        emptied += 1;
                    }
                    None => first.push((dict_id, pocket)),
                }
            }
            if changed {
                let kit = &mut self.kits[index];
                kit.slots = slots;
                kit.revision = kit.revision.wrapping_add(1);
            }
        }
        emptied
    }

    /// What a kit weighs, as the lobby counts it
    /// ([`item_params::carried_weight`]).
    pub fn kit_weight(&self, kit: &Kit) -> f32 {
        kit.slots
            .iter()
            .flatten()
            .filter_map(|slot| self.item(slot.item_id).map(|item| (item, slot)))
            .map(|(item, slot)| item_params::carried_weight(item.dict_id, slot.count))
            .sum()
    }

    /// Bring the kits up to the inventory after it changed: a slot whose
    /// item is gone is emptied, a stack's slot takes at most what is owned
    /// (a stack down to nothing empties its slot), and each kit is held to
    /// its layout ([`Self::keep_to_layout`]). A kit whose slots changed gets
    /// a new revision. Returns whether anything changed.
    pub fn sync_kits(&mut self) -> bool {
        let dictionary = Dictionary::shared();
        let stripped = super::items_rules::drop_gone_upgrades(&mut self.inventory);
        self.reticles.keep_owned(&self.inventory);
        let mut any = !stripped.is_empty();
        let mut bumped = vec![false; self.kits.len()];
        for index in 0..self.kits.len() {
            let mut slots = self.kits[index].slots;
            for slot in &mut slots {
                let Some(held) = slot.as_mut() else {
                    continue;
                };
                let Some(owned) = self.item(held.item_id) else {
                    *slot = None;
                    continue;
                };
                if dictionary.is_stack(owned.dict_id) {
                    held.count = held.count.min(owned.condition_or_stack);
                    if held.count == 0 {
                        *slot = None;
                    }
                }
            }
            self.keep_to_layout(index, &mut slots);
            let kit = &mut self.kits[index];
            let upgraded = kit
                .slots
                .iter()
                .flatten()
                .any(|slot| stripped.contains(&slot.item_id));
            if upgraded || slots != kit.slots {
                kit.slots = slots;
                kit.revision = kit.revision.wrapping_add(1);
                bumped[index] = true;
                any = true;
            }
        }
        // A worn piece gone may have ended a tree's set points for every kit of the loadout
        // (`set-skill-points.md`): each kit's block may be another, so each gets a new revision.
        if bumped.contains(&true) {
            for (kit, _) in self.kits.iter_mut().zip(bumped).filter(|(_, bumped)| !*bumped) {
                kit.revision = kit.revision.wrapping_add(1);
            }
        }
        // The kits as they end up (a request's moves made, another loadout put on) give the set
        // points the build in effect settles to.
        self.settle_to_gear(SkillsTree::shared()) || any
    }

    /// The saved skills after a change of `tree` ([`SkillsTree::settle`]), each build's:
    /// ranks past a skill's levels, a skill the tree dropped, the second of
    /// an exclusive pair and rows no longer reached are taken back, so their
    /// points are the account's to spend again; with its set ranks ([`Self::settle_build`]).
    /// `true` if anything changed.
    pub fn settle_skills(&mut self, tree: &SkillsTree) -> bool {
        let mut changed = false;
        for build in BuildId::ALL {
            changed |= self.settle_build(build, tree);
        }
        changed
    }

    /// Build `build` and its set ranks settled as one build ([`set_skill_points::settle`]) with
    /// the set points of the trees they count in: the active loadout's kits' for the build in
    /// effect ([`Self::pool_trees`]); for another, every tree it has set ranks in (it settles to
    /// its loadout's kits when it is in effect). Whether it changed.
    fn settle_build(&mut self, build: BuildId, tree: &SkillsTree) -> bool {
        let (own, set) = (self.skill_builds.build(build), self.skill_builds.set_ranks(build));
        let trees = match build == self.active_build() {
            true => self.pool_trees(),
            false => set_skill_points::trees_of(set),
        };
        let (own, set) = set_skill_points::settle(tree, self.level(), own, set, &trees, tree_points);
        if own == self.skill_builds.build(build) && set == self.skill_builds.set_ranks(build) {
            return false;
        }
        self.change_build(build, own, set, tree);
        true
    }

    /// The build in effect settled to the set points its loadout's kits give now, when it has set
    /// ranks (`set-skill-points.md`: a set taken off takes its tree's set ranks out of effect and
    /// gives back the own ranks only they reached, a set put on brings them back as far as they
    /// fit); a build without any has nothing that hangs on the kits. Whether it changed.
    fn settle_to_gear(&mut self, tree: &SkillsTree) -> bool {
        let build = self.active_build();
        !self.skill_builds.set_ranks(build).is_empty() && self.settle_build(build, tree)
    }

    /// The skills in effect (the active loadout's build) become `skills` (of `tree`):
    /// [`Self::change_build`].
    pub fn change_skills(&mut self, skills: Vec<(u16, u8)>, tree: &SkillsTree) {
        let build = self.active_build();
        let set = self.skill_builds.set_ranks(build).to_vec();
        self.change_build(build, skills, set, tree);
    }

    /// The skills in effect become `skills`, and the ranks the build bought with sets' skill
    /// points `set` (the whole of `48 00`, checked by `rules::set_skills`): [`Self::change_build`].
    pub fn change_skills_with_set(&mut self, skills: Ranks, set: Ranks, tree: &SkillsTree) {
        self.change_build(self.active_build(), skills, set, tree);
    }

    /// The set ranks of the build in effect (`set-skill-points.md`): those a kit of the active
    /// loadout that wears a set of their tree whole has on top of the build.
    pub fn set_ranks(&self) -> &[(u16, u8)] {
        self.skill_builds.set_ranks(self.active_build())
    }

    /// Skill build `build` becomes `ranks` (of `tree`) and the ranks it bought with sets' skill
    /// points `set` (checked or settled: `rules::set_skills`, [`Self::settle_build`]), for every
    /// loadout that carries it. Their kits carry the skills' modifiers, so each of the active
    /// loadout's gets a new revision, and every kit of those loadouts is held to its layout with the
    /// loadout's ranks in effect ([`Self::follow_skills`]).
    pub fn change_build(&mut self, build: BuildId, ranks: Ranks, set: Ranks, tree: &SkillsTree) {
        let before: Vec<(u8, Ranks)> =
            self.skill_builds.loadouts_of(build).map(|number| (number, self.loadout_ranks_of(number))).collect();
        *self.skill_builds.set_ranks_mut(build) = set;
        *self.skill_builds.build_mut(build) = ranks;
        self.follow_skills(&before, tree);
    }

    /// The active loadout carries skill build `build` from now on (the skills window's build
    /// tabs, `skill-loadouts.md`): its kits are held to the new build's layout from the old one's
    /// ([`Self::follow_skills`]), as after a change of skills, and the build settles to the set
    /// points the kits give ([`Self::settle_to_gear`]). Whether it changed.
    pub fn choose_build(&mut self, build: BuildId, tree: &SkillsTree) -> bool {
        if build == self.active_build() {
            return false;
        }
        let before = self.loadout_ranks();
        self.skill_builds.set_pick(self.active_preset, build);
        self.follow_skills(&[(self.active_preset, before)], tree);
        self.settle_to_gear(tree);
        true
    }

    /// The active loadout's kits after a change of one kit's gear, the loadout's ranks in effect
    /// having been `before` ([`Self::loadout_ranks`]): when the change gave or ended a tree's set
    /// points (`set-skill-points.md`: a piece of a set put on or taken off in any of its kits), every
    /// kit is held to its layout with the new ranks, as after a change of the build
    /// ([`Self::follow_skills`]: the pockets their ranks opened in the other kits go too). Another
    /// change of gear is the kit's own (`keep_to_layout_after`).
    pub fn follow_gear(&mut self, before: Ranks, tree: &SkillsTree) {
        if self.loadout_ranks() != before {
            self.follow_skills(&[(self.active_preset, before)], tree);
        }
    }

    /// The kits of the loadouts `before` names (1 to 5: the active one's are the kits, another's its
    /// snapshot), each with the ranks in effect it had ([`Self::loadout_ranks_of`]), now its own: each
    /// kit is held to its layout with them ([`KitLayout::followed`]): the pocket Deep Pockets opened,
    /// Additional Medicine's extra medicine, a second weapon beside Deep Pockets, a second
    /// double-handed one without Terminator, a perk's slot the skills lack taken again. A slot names
    /// units of the inventory's stack, so nothing leaves the inventory. A skill that makes a pocket
    /// larger fills it, as far as the units owned go. The kits get a new revision.
    fn follow_skills(&mut self, before: &[(u8, Ranks)], tree: &SkillsTree) {
        let kits_before: Vec<KitPerks> = self.kits.iter().map(|kit| kit.perks).collect();
        let presets_before = self.presets.each_ref().map(|preset| preset.as_ref().map(|preset| preset.perks));
        let loadouts: Vec<u8> = before.iter().map(|&(number, _)| number).collect();
        self.forget_perk_slots(&loadouts);
        let modifiers_of = |skills: &[(u16, u8)], perks: KitPerks| tree.modifiers(&perks.skills_taken(skills));
        let ranks_before = |number: u8| before.iter().find(|&&(of, _)| of == number).map(|(_, ranks)| ranks);
        if let Some(before) = ranks_before(self.active_preset) {
            let now = self.loadout_ranks();
            for (index, &perks_before) in kits_before.iter().enumerate() {
                let found = self.kits[index].slots;
                let modifiers_before = modifiers_of(before, perks_before);
                let modifiers = modifiers_of(&now, self.kits[index].perks);
                let worn = || found.iter().flatten().map(|held| held.item_id);
                let mut slots = found;
                self.pockets_of(worn(), before, perks_before, tree)
                    .moved(
                        &self.pockets_of(worn(), &now, self.kits[index].perks, tree),
                        &mut slots,
                    );
                self.follow_layout(&found, &modifiers_before, &mut slots, &modifiers);
                let kit = &mut self.kits[index];
                kit.slots = slots;
                kit.revision = kit.revision.wrapping_add(1);
            }
        }
        let mut presets = self.presets.clone();
        for (number, (preset, perks_before)) in (1..).zip(presets.iter_mut().zip(presets_before)) {
            let (Some(before), Some(preset), Some(perks_before)) = (ranks_before(number), preset, perks_before) else {
                continue;
            };
            if number == self.active_preset {
                continue;
            }
            let now = self.loadout_ranks_of(number);
            for ((kit, perks), perks_before) in preset.kits.iter_mut().zip(preset.perks).zip(perks_before) {
                let modifiers_before = modifiers_of(before, perks_before);
                let modifiers = modifiers_of(&now, perks);
                let found = *kit;
                let worn = || found.iter().flatten().map(|saved| saved.item_id);
                self.pockets_of(worn(), before, perks_before, tree)
                    .moved(&self.pockets_of(worn(), &now, perks, tree), kit);
                let held = kit.map(|slot| slot.map(|saved| (saved.dict_id, saved.count)));
                let layout = self.layout_of(worn(), &modifiers);
                // A preset is put on with at most the units owned (`fill_kit`).
                let kept = layout.followed(&self.layout_of(worn(), &modifiers_before), &held);
                keep_into(kit, &held, kept, |saved| &mut saved.count);
            }
        }
        self.presets = presets;
    }

    /// Whether the active loadout has `perk` (one of its ranks in effect, [`Self::loadout_ranks`]:
    /// a set's ranks may give it), whose slot each kit may decline.
    pub fn has_perk(&self, perk: SlotPerk) -> bool {
        perk_owned(&self.loadout_ranks(), perk)
    }

    /// The quick slots by role ([`KitPockets`]) of a kit wearing `item_ids` of these `perks`,
    /// with `skills`.
    fn pockets_of(
        &self,
        item_ids: impl IntoIterator<Item = u32>,
        skills: &[(u16, u8)],
        perks: KitPerks,
        tree: &SkillsTree,
    ) -> KitPockets {
        let without = SlotPerk::ALL
            .into_iter()
            .fold(perks, |perks, perk| perks.with(perk, PerkSlot::Declined));
        let base = self.layout_of(item_ids, &tree.modifiers(&without.skills_taken(skills)));
        let chosen = |perk: SlotPerk| perk_owned(skills, perk).then(|| perks.get(perk));
        KitPockets::new(
            base.pockets(),
            chosen(SlotPerk::WeaponPocket),
            chosen(SlotPerk::ArtifactContainer),
        )
    }

    /// The kit at `kit_index`'s quick slots by role, as the lobby and a match have them.
    pub fn kit_pockets(&self, kit_index: usize, tree: &SkillsTree) -> Option<KitPockets> {
        let kit = self.kits.get(kit_index)?;
        let worn = kit.slots.iter().flatten().map(|held| held.item_id);
        Some(self.pockets_of(worn, &self.loadout_ranks(), kit.perks, tree))
    }

    /// Every perk a loadout of `loadouts` (1 to 5) lacks in its ranks in effect
    /// ([`Self::loadout_ranks_of`]) is taken again in its kits (the active loadout's are the kits,
    /// another's its snapshot), so the skill learned again starts as at first. Whether anything
    /// changed.
    fn forget_perk_slots(&mut self, loadouts: &[u8]) -> bool {
        let lacking_in = |number: u8| -> Vec<SlotPerk> {
            let ranks = self.loadout_ranks_of(number);
            SlotPerk::ALL.into_iter().filter(|&perk| !perk_owned(&ranks, perk)).collect()
        };
        let active = self.active_preset;
        let lacking: Vec<(u8, Vec<SlotPerk>)> = loadouts.iter().map(|&number| (number, lacking_in(number))).collect();
        let lacks = |number: u8| lacking.iter().find(|&&(of, _)| of == number).map(|(_, lacks)| lacks.clone());
        let kits = lacks(active).map(|lacking| (lacking, self.kits.iter_mut().map(|kit| &mut kit.perks).collect::<Vec<_>>()));
        let presets = (1..).zip(self.presets.iter_mut()).filter_map(|(number, preset)| {
            let preset = preset.as_mut().filter(|_| number != active)?;
            Some((lacks(number)?, preset.perks.iter_mut().collect::<Vec<_>>()))
        });
        let mut changed = false;
        for (lacking, kits) in kits.into_iter().chain(presets) {
            for perks in kits {
                let taken = lacking.iter().fold(*perks, |perks, &perk| perks.with(perk, PerkSlot::Taken));
                changed |= taken != *perks;
                *perks = taken;
            }
        }
        changed
    }

    /// The skills' modifiers the kit at `kit_index` carries (the lobby's and the match's kit
    /// block): every skill's, but those of the perks it declines ([`KitPerks`]) and Tank
    /// Container's in a kit that wears no oxygen tank ([`loadouts::kit_skills`]). The block goes
    /// with the account after every change of a kit, so a tank put on or taken off in the lobby
    /// brings or takes its container at once. A kit that wears a whole armour set carries the
    /// set's bonus too ([`loadouts::kit_block`], `docs/notes/set-bonuses.md`): added as a skill's
    /// values are, gone with the first piece taken off.
    pub fn kit_modifiers(&self, kit_index: usize) -> [f32; skills::MODIFIERS] {
        let worn = self.kits.get(kit_index).into_iter().flat_map(|kit| worn_ids(&kit.slots));
        let worn = worn.filter_map(|item_id| self.item(item_id)).map(|item| item.dict_id);
        loadouts::kit_block(&self.kit_skill_modifiers(kit_index), worn)
    }

    /// What the skills the kit at `kit_index` carries give it ([`Self::kit_skills`]): its block
    /// without its set's bonus, which its layout adds of the items it is laid out with
    /// ([`KitLayout::of_kit`]).
    fn kit_skill_modifiers(&self, kit_index: usize) -> [f32; skills::MODIFIERS] {
        SkillsTree::shared().modifiers(&self.kit_skills(kit_index))
    }

    /// The skills of [`Self::kit_modifiers`]: the loadout's ranks in effect
    /// ([`Self::loadout_ranks`]) but the perks' the kit declines and Tank Container's without a tank.
    fn kit_skills(&self, kit_index: usize) -> Vec<(u16, u8)> {
        let ranks = self.loadout_ranks();
        let Some(kit) = self.kits.get(kit_index) else {
            return loadouts::kit_skills(&ranks, KitPerks::ALL_TAKEN, false);
        };
        let worn = kit.slots.iter().flatten().map(|held| held.item_id);
        loadouts::kit_skills(&ranks, kit.perks, self.wears_oxygen_tank(worn))
    }

    /// The dict ids of the owned items `slots` hold.
    fn worn_dicts<'a>(&'a self, slots: &'a [Option<KitSlot>; KIT_SLOTS]) -> impl Iterator<Item = u16> + 'a {
        slots.iter().flatten().filter_map(|held| self.item(held.item_id)).map(|item| item.dict_id)
    }

    /// The skill ranks in effect of the active loadout, in each of its kits (`set-skill-points.md`):
    /// the build's own, and on top of them its set ranks of each tree a set one of its kits wears
    /// whole gives points in ([`set_trees`]; a tree once, however many kits wear its sets). The one
    /// answer to what a kit's skills are: its block ([`Self::kit_modifiers`]: the lobby, a match's
    /// static info, a late join and a resync), its layout ([`Self::kit_layout`],
    /// [`Self::change_item`], [`Self::sync_kits`]), its pockets' roles and perks
    /// ([`Self::kit_pockets`], [`Self::has_perk`], [`Self::set_perk_slot`]) read it.
    pub fn loadout_ranks(&self) -> Ranks {
        ranks_in_effect(self.skills(), self.set_ranks(), &self.pool_trees())
    }

    /// The trees whose set points the active loadout has: a set of each one of its kits wears whole
    /// ([`set_trees`]).
    pub fn pool_trees(&self) -> Vec<u16> {
        set_trees(self.kits.iter().map(|kit| self.worn_dicts(&kit.slots)))
    }

    /// [`Self::loadout_ranks`] of loadout `number` (1 to 5): the active one's, or of another its build
    /// and the gear its saved kits name.
    fn loadout_ranks_of(&self, number: u8) -> Ranks {
        if number == self.active_preset {
            return self.loadout_ranks();
        }
        let build = self.skill_builds.pick(number);
        let saved = self.presets.get(usize::from(number).wrapping_sub(1)).and_then(Option::as_ref);
        let trees = saved.map_or_else(Vec::new, |preset| {
            set_trees(preset.kits.iter().map(|kit| kit.iter().flatten().map(|saved| saved.dict_id)))
        });
        ranks_in_effect(self.skill_builds.build(build), self.skill_builds.set_ranks(build), &trees)
    }

    /// [`Self::loadout_ranks`] with the kit at `kit_index` holding `slots` (a request's kit before
    /// and after it, [`Self::keep_to_layout_after`]), the other kits as they are.
    fn loadout_ranks_with(&self, kit_index: usize, slots: &[Option<KitSlot>; KIT_SLOTS]) -> Ranks {
        let kits = (0..self.kits.len()).map(|index| match index == kit_index {
            true => self.worn_dicts(slots),
            false => self.worn_dicts(&self.kits[index].slots),
        });
        ranks_in_effect(self.skills(), self.set_ranks(), &set_trees(kits))
    }

    /// The armour set the kit at `kit_index` wears whole ([`ArmourSets::whole`]), if it gives skill
    /// points: the kits that give the active loadout a tree's points (srp's presets list, the skills
    /// window's "from Profile 2").
    pub fn kit_points_set(&self, kit_index: usize) -> Option<&'static ArmourSet> {
        let kit = self.kits.get(kit_index)?;
        ArmourSets::shared().whole(self.worn_dicts(&kit.slots)).filter(|set| set.skill_points().is_some())
    }

    /// The kit at `kit_index` takes or declines `perk`'s slot (the lobby's click, `presets.md`):
    /// Artifact Container's container or the pocket it was; Deep Pockets'
    /// pocket or the second weapon slot. What the slot that goes held (the pocket's item, the
    /// second weapon) comes off the kit and stays owned ([`KitLayout::kept`]). Whether the kit
    /// changed (a new revision). `tree` is the skills tree (`SkillsTree::shared`).
    pub fn set_perk_slot(
        &mut self,
        kit_index: usize,
        perk: SlotPerk,
        slot: PerkSlot,
        tree: &SkillsTree,
    ) -> Result<bool, PerkError> {
        if kit_index >= self.kits.len() {
            return Err(PerkError::NoSuchKit);
        }
        let ranks = self.loadout_ranks();
        if !perk_owned(&ranks, perk) {
            return Err(PerkError::NoSkill);
        }
        let perks_before = self.kits[kit_index].perks;
        let perks = perks_before.with(perk, slot);
        if perks == perks_before {
            return Ok(false);
        }
        self.kits[kit_index].perks = perks;
        let modifiers = tree.modifiers(&perks.skills_taken(&ranks));
        let found = self.kits[kit_index].slots;
        let worn = || found.iter().flatten().map(|held| held.item_id);
        let mut slots = found;
        // Only the switched perk's slot comes or goes: the others keep their roles and items.
        self.pockets_of(worn(), &ranks, perks_before, tree)
            .moved(
                &self.pockets_of(worn(), &ranks, perks, tree),
                &mut slots,
            );
        self.follow_layout(&found, &modifiers, &mut slots, &modifiers);
        let kit = &mut self.kits[kit_index];
        kit.slots = slots;
        kit.revision = kit.revision.wrapping_add(1);
        Ok(true)
    }

    /// The kit at `kit_index` gets the quick keys `order` (the lobby's pick, `quick-slots.md`): the
    /// order whole, as the lobby made it for what the kit holds; nothing else of the kit changes
    /// and no revision is made (the kit the client draws is the same). Whether it changed; none for
    /// a kit the account lacks.
    pub fn set_quick_order(&mut self, kit_index: usize, order: QuickOrder) -> Option<bool> {
        let kit = self.kits.get_mut(kit_index)?;
        Some(std::mem::replace(&mut kit.quick_order, order) != order)
    }

    /// The slots of the kit at `kit_index`, `slots`, held to its layout: what its worn items and
    /// the skills it carries open ([`KitLayout::kept`], [`Self::kit_modifiers`]). Every change
    /// of a kit ends in it ([`Self::sync_kits`], `rules::relocate`), so a request can not put
    /// back what the layout took off, nor fill more than it opens.
    pub fn keep_to_layout(&self, kit_index: usize, slots: &mut [Option<KitSlot>; KIT_SLOTS]) {
        let found = *slots;
        self.keep_to_layout_after(kit_index, &found, slots);
    }

    /// [`Self::keep_to_layout`] at the end of a request that found the kit
    /// as `before`: a pocket the request left as it was and the gear it
    /// leaves makes larger (a vest with larger pockets put on) fills to it,
    /// as the ammunition fills bags added (a pocket as far as the units owned go). A
    /// pocket the request itself set keeps what it asked for. Each layout has
    /// the bonus of the armour set its own gear wears whole, and the loadout's
    /// ranks in effect with that gear ([`Self::loadout_ranks_with`]: a set's
    /// ranks while a kit wears it whole): a piece taken off takes the set's
    /// pocket depth and the pockets its ranks open with it as a backpack takes
    /// its own (a pocket comes down to the units the smaller one holds, a
    /// pocket gone is emptied, the rest stays owned), and the last piece put
    /// on fills the pocket to it. The other kits follow a change of the
    /// loadout's ranks in [`Self::follow_gear`].
    pub fn keep_to_layout_after(
        &self,
        kit_index: usize,
        before: &[Option<KitSlot>; KIT_SLOTS],
        slots: &mut [Option<KitSlot>; KIT_SLOTS],
    ) {
        let tree = SkillsTree::shared();
        let skills_of = |gear: &[Option<KitSlot>; KIT_SLOTS]| {
            let ranks = self.loadout_ranks_with(kit_index, gear);
            let perks = self.kits.get(kit_index).map_or(KitPerks::ALL_TAKEN, |kit| kit.perks);
            tree.modifiers(&loadouts::kit_skills(&ranks, perks, self.wears_oxygen_tank(worn_ids(gear))))
        };
        let modifiers_before = skills_of(before);
        let modifiers = skills_of(slots);
        self.follow_layout(before, &modifiers_before, slots, &modifiers);
    }

    /// `slots` held to the layout of their own gear with `modifiers`, the
    /// kit having been `before` with the skills' modifiers `modifiers_before`
    /// ([`KitLayout::followed`] for the slots that are as they were,
    /// [`KitLayout::kept`] for the others), a pocket's units never over those owned.
    fn follow_layout(
        &self,
        before: &[Option<KitSlot>; KIT_SLOTS],
        modifiers_before: &[f32; skills::MODIFIERS],
        slots: &mut [Option<KitSlot>; KIT_SLOTS],
        modifiers: &[f32; skills::MODIFIERS],
    ) {
        let layout_before = self.layout_of(worn_ids(before), modifiers_before);
        self.follow_layout_from(before, &layout_before, slots, modifiers);
    }

    /// [`Self::follow_layout`] from the layout the kit had, `layout_before`.
    fn follow_layout_from(
        &self,
        before: &[Option<KitSlot>; KIT_SLOTS],
        layout_before: &KitLayout,
        slots: &mut [Option<KitSlot>; KIT_SLOTS],
        modifiers: &[f32; skills::MODIFIERS],
    ) {
        let held = slots.map(|slot| {
            let held = slot?;
            Some((self.item(held.item_id)?.dict_id, held.count))
        });
        let layout = self.layout_of(worn_ids(slots), modifiers);
        let kept = layout.kept(&held);
        let followed = layout.followed(layout_before, &held);
        // The ammunition shares the kit's bags: it follows as one, when the
        // request set none of it.
        let ammo = |slot: usize| AMMO_SLOTS.contains(&(slot as u8));
        let same = |slot: usize| before[slot] == slots[slot];
        let ammo_same = AMMO_SLOTS.iter().all(|&slot| same(usize::from(slot)));
        let kept = std::array::from_fn(|slot| {
            if (ammo(slot) && ammo_same) || (!ammo(slot) && same(slot)) {
                followed[slot]
            } else {
                kept[slot]
            }
        });
        keep_into(slots, &held, kept, |held| &mut held.count);
        // A round is never short ([`super::rounds`]): only the pockets' stacks are owned.
        for stack in POCKET_SLOTS.map(usize::from) {
            let Some(held) = slots[stack].as_mut() else {
                continue;
            };
            if let Some(owned) = self.item(held.item_id) {
                held.count = held.count.min(owned.condition_or_stack);
            }
        }
    }

    /// `change` made to the owned item `item_id`, its result; none for an item the account lacks.
    /// A change of what the item holds (a modification chosen or upgraded in) changes the layout
    /// of every kit wearing it, as putting it on does: each such kit is held to its new layout
    /// from the one it had ([`Self::follow_layout`]: ammo bags added and pockets made larger fill, a
    /// pocket gone empties) and gets a new revision, so the lobby is sent it again.
    pub fn change_item<R>(&mut self, item_id: u32, change: impl FnOnce(&mut Item) -> R) -> Option<R> {
        self.item(item_id)?;
        let wearing: Vec<(usize, KitLayout)> = (0..self.kits.len())
            .filter(|&index| self.kits[index].slot_of(item_id).is_some())
            .map(|index| {
                let layout = self.layout_of(worn_ids(&self.kits[index].slots), &self.kit_skill_modifiers(index));
                (index, layout)
            })
            .collect();
        let changed = change(self.item_mut(item_id)?);
        for (index, layout_before) in wearing {
            let found = self.kits[index].slots;
            let mut slots = found;
            self.follow_layout_from(&found, &layout_before, &mut slots, &self.kit_skill_modifiers(index));
            let kit = &mut self.kits[index];
            kit.slots = slots;
            kit.revision = kit.revision.wrapping_add(1);
        }
        Some(changed)
    }

    /// The stack `item_id` grew from `before` units (bought, won): a pocket
    /// that carried all of them carries the new ones too, as far as its
    /// kit's layout lets it. A kit that changed gets a new revision.
    pub fn stack_grew(&mut self, item_id: u32, before: u32) {
        let Some(owned) = self.item(item_id).map(|item| item.condition_or_stack) else {
            return;
        };
        for index in 0..self.kits.len() {
            let mut slots = self.kits[index].slots;
            for pocket in POCKET_SLOTS.map(usize::from) {
                if let Some(held) = slots[pocket].as_mut()
                    && held.item_id == item_id
                    && held.count == before
                {
                    held.count = owned;
                }
            }
            self.keep_to_layout(index, &mut slots);
            let kit = &mut self.kits[index];
            if kit.slots != slots {
                kit.slots = slots;
                kit.revision = kit.revision.wrapping_add(1);
            }
        }
    }

    /// The pockets the kit `kit_id` opens (none for a kit the account lacks).
    pub fn open_pockets(&self, kit_id: u32) -> u32 {
        self.kit_layout(kit_id).map_or(0, |layout| layout.pockets())
    }

    /// The layout of the kit `kit_id` with the skills it carries and its set's bonus (none for a
    /// kit the account lacks): what [`Self::open_pockets`] counts, and its pockets' cells.
    pub fn kit_layout(&self, kit_id: u32) -> Option<KitLayout> {
        let index = self.kits.iter().position(|kit| kit.id == kit_id)?;
        Some(self.layout_of(worn_ids(&self.kits[index].slots), &self.kit_skill_modifiers(index)))
    }

    /// The layout of a kit wearing the owned items of `item_ids` (their defaults and their own
    /// modifications, defects too, and the bonus of the set they wear whole), with what the skills
    /// give, `skills` ([`KitLayout::of_kit`]).
    fn layout_of(
        &self,
        item_ids: impl IntoIterator<Item = u32>,
        skills: &[f32; skills::MODIFIERS],
    ) -> KitLayout {
        let worn = item_ids
            .into_iter()
            .filter_map(|item_id| self.item(item_id))
            .map(|item| (item.dict_id, item.modifications.iter().copied()));
        KitLayout::of_kit(worn, skills)
    }

    /// Whether one of the owned items of `item_ids` is an oxygen tank: what Tank Pocket, Tank
    /// Depth and Tank Container need worn.
    fn wears_oxygen_tank(&self, item_ids: impl IntoIterator<Item = u32>) -> bool {
        item_ids
            .into_iter()
            .filter_map(|item_id| self.item(item_id))
            .any(|item| loadouts::is_oxygen_tank(item.dict_id))
    }

    /// Make a loaded account consistent, so that what the lobby sends from
    /// it can not crash a client: the next ids past every id in use, at
    /// most three kits with distinct non-zero ids, an active kit that
    /// exists, no duplicate item id, item lists within the client's
    /// limits, no slot holding an item that is gone or does not fit, none
    /// worn in a slot another worn item covers ([`Self::uncover_kits`]),
    /// no item type in two pockets ([`Self::merge_pockets`]), and skills
    /// the tree still allows ([`Self::settle_skills`], before the kits, which
    /// the skills shape). `true` if anything changed.
    ///
    /// It never deletes an item for a definition the game's data lacks:
    /// that is data made without a patch, and the load refuses it before
    /// this runs ([`super::known::Lacking`]).
    pub fn repair(&mut self) -> bool {
        let dictionary = Dictionary::shared();
        let before = self.clone();
        self.settle_skills(SkillsTree::shared());
        self.forget_perk_slots(&[1, 2, 3, 4, 5]);

        let mut seen = Vec::new();
        self.inventory.retain(|item| {
            let keep = item.item_id != 0 && !seen.contains(&item.item_id);
            seen.push(item.item_id);
            keep
        });
        for item in &mut self.inventory {
            // What the client's tables lack would crash it.
            super::items_rules::make_safe(item);
            // A weapon's part slots are additional logical upgrades. Only its
            // cosmetic and sight records use the three wire upgrade slots.
            item.upgrades
                .truncate(super::items_rules::upgrade_capacity(item.dict_id));
        }
        let next_item = self.inventory.iter().map(|item| item.item_id + 1).max();
        self.next_item_id = self.next_item_id.max(next_item.unwrap_or(1)).max(1);
        let next_quest = self.quests.iter().map(|quest| quest.instance_id + 1).max();
        self.next_quest_instance = self.next_quest_instance.max(next_quest.unwrap_or(1)).max(1);

        self.kits.truncate(KITS);
        let mut ids: Vec<u32> = Vec::new();
        for kit in &mut self.kits {
            if kit.id == 0 || ids.contains(&kit.id) {
                kit.id = (1..).find(|id| !ids.contains(id)).unwrap_or(1);
            }
            ids.push(kit.id);
            kit.name = cap_name(&kit.name);
        }
        while self.kits.len() < KITS {
            let id = (1..).find(|id| !ids.contains(id)).unwrap_or(1);
            ids.push(id);
            self.kits.push(Kit::empty(id));
        }
        if self.kit(self.active_kit).is_none() {
            self.active_kit = self.kits[0].id;
        }
        for kit_index in 0..self.kits.len() {
            for index in 0..KIT_SLOTS {
                let fits = self.kits[kit_index].slots[index].is_none_or(|held| {
                    self.item(held.item_id)
                        .is_some_and(|item| dictionary.fits(item.dict_id, index as u8))
                });
                if !fits {
                    self.kits[kit_index].slots[index] = None;
                }
            }
        }
        self.uncover_kits();
        self.merge_pockets();
        self.sync_kits();
        super::presets::settle(self);
        self.name = cap_name(&self.name);
        self.clan_tag =
            survarium::v026g::lobby::cut(&self.clan_tag, limits::ACCOUNT_CLAN_TAG).to_owned();
        for faction in FACTIONS {
            if !self.reputations.iter().any(|&(id, _)| id == faction) {
                self.reputations.push((faction, 0));
            }
        }
        if !FACTIONS.contains(&self.quest_faction) {
            self.quest_faction = 0;
        }
        *self != before
    }
}

#[cfg(test)]
impl Account {
    /// Kit `kit` (an index) wearing a backpack and a vest whose
    /// modifications open all six pockets, of five units ([`KitLayout`]):
    /// the tests' room for whatever they put in the pockets.
    pub fn wear_roomy_gear(&mut self, kit: usize) {
        let dictionary = Dictionary::shared();
        // `ren_back_1` +2 pockets +2 units, `ren_torso_5` +1 and +1; 1031
        // +2 pockets, 1030 +1, 1171 +2 units.
        for (slot, name, modifications) in [
            (3, "ren_back_1", &[(1031, false), (1171, false)][..]),
            (2, "ren_torso_5", &[(1030, false)][..]),
        ] {
            let item_id = self.add_item(
                dictionary.item_named(name).unwrap().dict_id,
                FULL_CONDITION,
            );
            self.item_mut(item_id).unwrap().modifications = modifications.to_vec();
            self.kits[kit].slots[slot] = Some(KitSlot { item_id, count: 1 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_account_wears_the_starter_in_its_first_kit() {
        let dictionary = Dictionary::shared();
        let account = Account::new("Alice");
        assert_eq!(account.kits.len(), 3);
        assert_eq!(
            account.kits.iter().map(|kit| kit.id).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert_eq!(account.active_kit, 1);
        let pistol = dictionary.item_named("tt_33").unwrap().dict_id;
        let ammo = dictionary.item_named("ammo_7.62x25").unwrap().dict_id;
        let worn: Vec<(usize, u16, u32)> = account.kits[0]
            .slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                slot.map(|slot| {
                    (
                        index,
                        account.item(slot.item_id).unwrap().dict_id,
                        slot.count,
                    )
                })
            })
            .collect();
        let rifle = dictionary.item_named("mosin_nagant").unwrap().dict_id;
        let rounds = dictionary.item_named("ammo_7.62x54r_old").unwrap().dict_id;
        let ppsh = dictionary.item_named("ppsh").unwrap().dict_id;
        assert_eq!(worn, [(7, pistol, 1), (8, ammo, 50)]);
        // The pistol's slot names its round, which no account owns.
        assert_eq!(account.kits[0].slots[8].unwrap().item_id, super::super::rounds::item_id(ammo));
        // The three free weapons; only the pistol is worn.
        assert_eq!(
            account
                .inventory
                .iter()
                .map(|item| (item.item_id, item.dict_id, item.condition_or_stack))
                .collect::<Vec<_>>(),
            [
                (1, pistol, FULL_CONDITION),
                (2, rifle, FULL_CONDITION),
                (3, ppsh, FULL_CONDITION),
            ]
        );
        // Each ammo is its weapon's, and the PPSh-41 fires the pistol's.
        assert!(dictionary.compatible(pistol, ammo));
        assert!(dictionary.compatible(rifle, rounds));
        assert!(dictionary.compatible(ppsh, ammo));
        assert!(account.kits[1].slots.iter().all(Option::is_none));
        assert_eq!(account.next_item_id, 4);
        // No money: what a player starts with is the grant's (`tutorial`).
        assert_eq!(account.generic_money, 0);
        assert_eq!(account.reputations, [(1, 0), (2, 0), (3, 0), (4, 0)]);
        // No faction chosen: the client asks.
        assert_eq!(account.quest_faction, 0);
        assert_eq!(account.level(), 0);
        // Nothing to repair in a new account.
        assert!(!account.clone().repair());
        // 0.8 kg of pistol and one 0.5 kg clip.
        assert!((account.kit_weight(&account.kits[0]) - 1.3).abs() < 1e-5);
    }

    #[test]
    fn the_games_test_loadouts_can_be_worn() {
        let loadout = loadouts::Loadouts::shared().usable().next().unwrap();
        let account = Account::with_loadout("Alice", loadout);
        assert_eq!(
            account.kits[0].slots.iter().flatten().count(),
            loadout.items.len()
        );
        assert!(account.kit_weight(&account.kits[0]) <= item_params::player().max_carried_weight);
    }

    #[test]
    fn levels_follow_the_experience_table() {
        assert_eq!(level_at(0), (0, 0, 500));
        assert_eq!(level_at(499), (0, 0, 500));
        assert_eq!(level_at(500), (1, 500, 1250));
        assert_eq!(level_at(1250), (2, 1250, 2250));
        assert_eq!(level_at(u32::MAX).0, MAX_LEVEL);
        // The hundredth level: 500 for the first and 250 more for each
        // next, a hundred times.
        assert_eq!(level_at(1_287_499).0, 99);
        assert_eq!(level_at(1_287_500).0, 100);
        for (level, start) in [(101, 1_363_250), (102, 1_590_500), (103, 2_272_250),
                               (104, 4_317_500), (105, 10_453_250)] {
            assert_eq!(level_at(start - 1), (level - 1, level_start(level - 1), start));
            assert_eq!(level_start(level), start);
            assert_eq!(level_cost(level), 3 * level_cost(level - 1));
        }
        for level in 0..=MAX_LEVEL {
            assert_eq!(level_at(level_start(level)).1, level_start(level));
            assert_eq!(level_at(level_start(level)).0, level);
        }
        assert_eq!((level_start(15), level_start(16)), (33_750, 38_000));
        let mut account = Account::new("Alice");
        assert_eq!(account.add_experience(1300), [1, 2]);
        assert_eq!(account.level_progress(), (2, 1250, 2250));
        assert_eq!(account.free_skill_points(), 2);
        account.skills_mut().push((101, 2));
        assert_eq!(account.free_skill_points(), 0);
    }

    #[test]
    fn every_kit_is_usable() {
        let mut account = Account::new("Alice");
        assert!((0..3).all(|index| account.kit_usable(index, 100)));
        // Playing the third kit: it stays.
        account.active_kit = 3;
        assert!(!account.settle_active_kit(100));
        assert_eq!(account.active_kit, 3);
        // An active kit that is none of the account's: the first kit.
        account.active_kit = 9;
        assert!(account.settle_active_kit(100));
        assert_eq!(account.active_kit, 1);
    }

    #[test]
    fn reputation_levels_come_from_the_dictionary() {
        let mut account = Account::new("Alice");
        // Scavengers: 100 for level 1, 420 for level 2.
        assert_eq!(account.add_reputation(1, 99), Vec::<u8>::new());
        assert_eq!(account.add_reputation(1, 400), [1, 2]);
        assert_eq!(account.reputation_level(1), 2);
        // Not a lobby faction.
        assert_eq!(account.add_reputation(9, 400), Vec::<u8>::new());
        // What the wire's u16 holds.
        account.add_reputation(3, u32::MAX);
        assert_eq!(account.reputation(3), 65535);
    }

    #[test]
    fn a_face_chosen_redraws_every_kit() {
        let mut account = Account::new("Alice");
        let face = survarium::v026g::faces::Faces::shared().face(1).unwrap();
        let revisions: Vec<u32> = account.kits.iter().map(|kit| kit.revision).collect();
        assert!(account.choose_face(face));
        assert_eq!(account.face, face);
        let bumped: Vec<u32> = revisions.iter().map(|revision| revision + 1).collect();
        assert_eq!(account.kits.iter().map(|kit| kit.revision).collect::<Vec<_>>(), bumped);
        // The same face again: nothing to draw.
        assert!(!account.choose_face(face));
        assert_eq!(account.kits.iter().map(|kit| kit.revision).collect::<Vec<_>>(), bumped);
    }

    #[test]
    fn kits_follow_the_inventory() {
        let mut account = Account::new("Alice");
        account.wear_roomy_gear(0);
        let medkits = account.add_item(Dictionary::shared().item_named("medkit").unwrap().dict_id, 5);
        account.kits[0].slots[13] = Some(KitSlot { item_id: medkits, count: 5 });
        let revision = account.kits[0].revision;
        assert!(!account.sync_kits());
        // The stack shrinks under what the slot takes.
        account.item_mut(medkits).unwrap().condition_or_stack = 2;
        assert!(account.sync_kits());
        assert_eq!(account.kits[0].slots[13].unwrap().count, 2);
        assert_eq!(account.kits[0].revision, revision + 1);
        // The other kits get a new revision with it: their blocks have the same sets' skill points.
        assert_eq!(account.kits[1].revision, 2);
        // The stack gone: its slot empties; the round stays, no one's to lose.
        account.inventory.retain(|item| item.item_id != medkits);
        assert!(account.sync_kits());
        assert_eq!(account.kits[0].slots[13], None);
        assert!(account.kits[0].slots[7].is_some() && account.kits[0].slots[8].is_some());
    }

    #[test]
    fn a_loaded_account_is_made_safe_to_send() {
        let mut account = Account::new("Alice");
        // An item of no dictionary (kept: the load refuses data that lacks
        // it, `known`), a duplicate id, a stale slot, a 4th kit, two kits
        // with one id, a stale active kit and a low next id.
        account.inventory.push(Item {
            item_id: 9,
            dict_id: 9999,
            condition_or_stack: 1,
            modifications: Vec::new(),
            upgrades: Vec::new(),
            reroll: Reroll::default(),
            roll_seed: survarium::v026g::drops::Rng::from_time().below(u32::MAX),
        });
        let copy = account.inventory[0].clone();
        account.inventory.push(copy);
        account.kits[1].slots[0] = Some(KitSlot {
            item_id: 77,
            count: 1,
        });
        // The pistol in a helmet's slot.
        account.kits[1].slots[1] = Some(KitSlot {
            item_id: 1,
            count: 1,
        });
        account.kits.push(Kit::empty(1));
        account.kits[2].id = 1;
        account.active_kit = 42;
        account.next_item_id = 1;
        // Twelve defects (the client's array holds 8), and one twice.
        account.inventory[0].modifications = [3000, 3010, 3020, 3030, 3040, 3050, 3060]
            .into_iter()
            .chain([4000, 4020, 4030, 4040, 4050, 3000])
            .map(|id| (id, true))
            .collect();
        // An id the client's tables lack, and a modification kept as a
        // defect.
        account.inventory[1].modifications = vec![(7, false), (2000, true)];
        account.quest_faction = 9;
        assert!(account.repair());
        assert_eq!(account.inventory.len(), 4);
        assert!(account.item(9).is_some_and(|item| item.dict_id == 9999));
        assert_eq!(account.inventory[0].modifications.len(), 8);
        assert!(account.inventory[1].modifications.is_empty());
        assert_eq!(account.kits.len(), 3);
        let ids: Vec<u32> = account.kits.iter().map(|kit| kit.id).collect();
        assert_eq!(ids, [1, 2, 3]);
        assert_eq!(account.active_kit, 1);
        assert_eq!(account.next_item_id, 10);
        assert!(account.kits[1].slots.iter().all(Option::is_none));
        assert_eq!(account.quest_faction, 0);
        // And it is stable.
        assert!(!account.repair());
    }

    /// The units each owned stack has, by item id, and what the pockets of
    /// every kit name of each, at most what is owned.
    fn units(account: &Account) -> Vec<(u32, u16, u32)> {
        for kit in &account.kits {
            for pocket in POCKET_SLOTS.map(usize::from) {
                if let Some(held) = kit.slots[pocket] {
                    let owned = account.item(held.item_id).unwrap().condition_or_stack;
                    assert!(held.count <= owned, "pocket {pocket}: {held:?} of {owned}");
                }
            }
        }
        account
            .inventory
            .iter()
            .map(|item| (item.item_id, item.dict_id, item.condition_or_stack))
            .collect()
    }

    fn in_pocket(account: &mut Account, kit: usize, pocket: usize, item_id: u32, count: u32) {
        account.kits[kit].slots[pocket] = Some(KitSlot { item_id, count });
    }

    /// Kits saved before the rule of one pocket an item type: a speed
    /// booster in three pockets (each adding its +5 % at a spawn), and
    /// grenades in two, the second holding more. The first pocket of a
    /// type keeps it with the most units any of them held; the others are
    /// emptied; the inventory is what it was (a slot only names units of
    /// the stack), so nothing is lost or made.
    #[test]
    fn a_type_in_two_pockets_is_merged_into_the_first() {
        let dictionary = Dictionary::shared();
        let speed = dictionary.item_named("speed_booster").unwrap().dict_id;
        let grenade = dictionary.item_named("rdg-m").unwrap().dict_id;
        let medkit = dictionary.item_named("medkit").unwrap().dict_id;
        let mut account = Account::new("Alice");
        account.wear_roomy_gear(0);
        account.wear_roomy_gear(1);
        let booster = account.add_item(speed, 3);
        let grenades = account.add_item(grenade, 3);
        let medkits = account.add_item(medkit, 5);
        in_pocket(&mut account, 0, 13, booster, 1);
        in_pocket(&mut account, 0, 14, grenades, 1);
        in_pocket(&mut account, 0, 15, booster, 1);
        in_pocket(&mut account, 0, 16, grenades, 2);
        in_pocket(&mut account, 0, 17, booster, 1);
        in_pocket(&mut account, 0, 18, medkits, 2);
        // The second kit keeps the rule: untouched.
        in_pocket(&mut account, 1, 13, booster, 1);
        in_pocket(&mut account, 1, 14, grenades, 2);
        let before = account.clone();
        assert_eq!(account.doubled_pockets(&account.kits[0]), [15, 16, 17]);
        assert!(account.doubled_pockets(&account.kits[1]).is_empty());

        assert_eq!(account.merge_pockets(), 3);
        let pockets: Vec<Option<KitSlot>> = account.kits[0].slots[13..=18].to_vec();
        assert_eq!(
            pockets,
            [
                Some(KitSlot {
                    item_id: booster,
                    count: 1
                }),
                Some(KitSlot {
                    item_id: grenades,
                    count: 2
                }),
                None,
                None,
                None,
                Some(KitSlot {
                    item_id: medkits,
                    count: 2
                }),
            ]
        );
        assert_eq!(account.kits[0].revision, before.kits[0].revision + 1);
        assert_eq!(account.kits[1], before.kits[1]);
        // The other slots, the inventory and the money are as they were.
        assert_eq!(account.kits[0].slots[..13], before.kits[0].slots[..13]);
        assert_eq!(account.inventory, before.inventory);
        assert_eq!(units(&account), units(&before));
        assert_eq!(account.generic_money, before.generic_money);
        // All six pockets are supported after duplicate types are merged.
        assert_eq!(account.merge_pockets(), 0);
        assert!(!account.repair());
    }

    /// Two stacks of one type (two instances of a dict id) count as one
    /// type; the first pocket keeps its own stack, at most what it owns.
    #[test]
    fn two_stacks_of_one_type_are_one_type() {
        let grenade = Dictionary::shared().item_named("rdg-m").unwrap().dict_id;
        let mut account = Account::new("Alice");
        account.wear_roomy_gear(2);
        let few = account.add_item(grenade, 1);
        let many = account.add_item(grenade, 4);
        in_pocket(&mut account, 2, 16, few, 1);
        in_pocket(&mut account, 2, 13, many, 2);
        let inventory = account.inventory.clone();
        assert_eq!(account.doubled_pockets(&account.kits[2]), [16]);
        assert!(account.repair());
        assert_eq!(
            account.kits[2].slots[13],
            Some(KitSlot {
                item_id: many,
                count: 2
            })
        );
        assert_eq!(account.kits[2].slots[16], None);
        assert_eq!(account.inventory, inventory);

        // The other way round: the kept stack owns less than the most held.
        in_pocket(&mut account, 2, 13, few, 1);
        in_pocket(&mut account, 2, 16, many, 2);
        assert!(account.repair());
        assert_eq!(
            account.kits[2].slots[13],
            Some(KitSlot {
                item_id: few,
                count: 1
            })
        );
        assert_eq!(account.kits[2].slots[16], None);
        assert_eq!(account.inventory, inventory);
        units(&account);
    }

    /// An RGD-5 takes two units of a pocket, so a pocket holds two of them
    /// at most (a pocket of 4 or 5 units; one in a smaller one): a kit saved
    /// with more keeps two, the rest stays in the storage.
    #[test]
    fn a_pocket_holds_two_rgd_5s_at_most() {
        let dictionary = Dictionary::shared();
        let grenade = dictionary.item_named("rgd-5").unwrap().dict_id;
        let smoke = dictionary.item_named("rdg-m").unwrap().dict_id;
        let mut account = Account::new("Alice");
        // Pockets of 4 units.
        for (slot, name) in [(3, "ren_back_1"), (2, "ren_torso_5")] {
            let dict_id = dictionary.item_named(name).unwrap().dict_id;
            let item_id = account.add_item(dict_id, FULL_CONDITION);
            in_pocket(&mut account, 0, slot, item_id, 1);
        }
        let grenades = account.add_item(grenade, 30);
        let smokes = account.add_item(smoke, 30);
        in_pocket(&mut account, 0, 13, grenades, 5);
        in_pocket(&mut account, 0, 14, smokes, 5);
        let inventory = account.inventory.clone();
        assert!(account.repair());
        let count = |slot: usize| account.kits[0].slots[slot].unwrap().count;
        // The smoke grenades: the pocket's four units.
        assert_eq!((count(13), count(14)), (2, 4));
        assert_eq!(account.inventory, inventory);
        assert!(!account.repair());
    }

    /// Ammo is no pocket item: one ammo in several ammo slots is the ammo
    /// window's own way.
    #[test]
    fn ammo_in_several_ammo_slots_is_left_alone() {
        let mut account = Account::new("Alice");
        let ammo = account.kits[0].slots[8].unwrap();
        account.kits[0].slots[9] = Some(KitSlot { count: 20, ..ammo });
        account.kits[0].slots[11] = Some(KitSlot { count: 10, ..ammo });
        assert!(account.doubled_pockets(&account.kits[0]).is_empty());
        assert_eq!(account.merge_pockets(), 0);
        assert!(!account.repair());
    }

    /// The medical branch of the changed tree (medical-skills.md).
    fn medical_tree() -> SkillsTree {
        use survarium::v026g::skills::Skill;
        type Row = (u16, u8, u32, u8, u8, &'static [u16]);
        #[rustfmt::skip]
        let rows: [Row; 14] = [
            (301, 3, 3, 1, 2, &[]), (302, 2, 0, 3, 1, &[]), (303, 2, 7, 1, 3, &[]),
            (311, 3, 3, 2, 2, &[]), (312, 3, 3, 3, 2, &[]), (314, 3, 3, 4, 2, &[]),
            (321, 3, 7, 2, 3, &[]), (322, 1, 17, 3, 5, &[334]), (323, 4, 12, 1, 4, &[]),
            (324, 3, 7, 4, 3, &[]), (332, 5, 12, 2, 4, &[]), (333, 3, 12, 4, 4, &[]),
            (334, 1, 17, 2, 5, &[322]), (342, 1, 0, 2, 1, &[]),
        ];
        let skills = rows
            .iter()
            .map(
                |&(id, levels_amount, branch_points, column, row, antiskills)| Skill {
                    id,
                    levels_amount,
                    branch_points,
                    antiskills: antiskills.to_vec(),
                    column,
                    row,
                    levels: vec![Vec::new(); levels_amount.into()],
                    unknown_modifiers: Vec::new(),
                    name: String::new(),
                    description: String::new(),
                },
            )
            .collect();
        SkillsTree { skills }
    }

    /// Saved medical skills of the old trees (five-rank Fast Bandaging,
    /// Metabolism and Brothers in Arms, Medic, Take Cover, Supply Pocket
    /// beside Additional Medicine): the points taken back
    /// are the account's to spend again, and its kits are sent again.
    #[test]
    fn a_changed_tree_refunds_saved_skills() {
        let tree = medical_tree();
        let mut account = Account::new("Alice");
        account.add_experience(50_000_000);
        let level = u32::from(account.level());
        assert!(level >= 40, "{level}");
        let spent = |account: &Account| {
            account
                .skills()
                .iter()
                .map(|&(_, n)| u32::from(n))
                .sum::<u32>()
        };
        *account.skills_mut() = vec![
            (301, 5),
            (302, 5),
            (311, 5),
            (312, 5),
            (313, 2),
            (321, 5),
            (322, 1),
            (331, 1),
            (332, 5),
            (341, 1),
            (342, 5),
        ];
        let revisions: Vec<u32> = account.kits.iter().map(|kit| kit.revision).collect();
        assert_eq!(spent(&account), 40);
        assert!(account.settle_skills(&tree));
        assert_eq!(
            account.skills(),
            [
                (301, 3),
                (302, 2),
                (311, 3),
                (312, 3),
                (321, 3),
                (322, 1),
                (332, 5),
                (342, 1)
            ]
        );
        assert_eq!(spent(&account), 21);
        assert_eq!(tree.validate(account.level(), account.skills()), Ok(()));
        assert!(
            account
                .kits
                .iter()
                .zip(&revisions)
                .all(|(kit, &before)| kit.revision != before)
        );
        // Settled once, the set stays as it is.
        assert!(!account.settle_skills(&tree));
    }

    /// The skills tree with Artifact Container as the game data has it (the test archive is
    /// older): one rank, modifiers 14 +1 and 15 -1.
    fn tree_with_container() -> SkillsTree {
        let mut tree = SkillsTree::shared().clone();
        let mut container = tree.skill(113).unwrap().clone();
        container.id = ARTIFACT_CONTAINER;
        container.levels = vec![vec![(14, 1.0), (skills::slot_modifier::POCKET_SLOTS, -1.0)]];
        tree.skills.push(container);
        tree.skills.sort_by_key(|skill| skill.id);
        tree
    }

    const CONTAINER: SlotPerk = SlotPerk::ArtifactContainer;

    fn declined(perk: SlotPerk) -> KitPerks {
        KitPerks::default().with(perk, PerkSlot::Declined)
    }

    /// A kit's Artifact Container slot: the pocket again and back (the owner, 2026-11-22). A
    /// kit with the stock pocket has none with the container, one with the pocket; what the
    /// pocket held comes off when it is the container again, and stays owned.
    #[test]
    fn a_kit_makes_the_container_a_pocket_and_back() {
        let tree = tree_with_container();
        let medkit = Dictionary::shared().item_named("medkit").unwrap().dict_id;
        let mut account = Account::new("Alice");
        let held = account.add_item(medkit, 2);
        assert_eq!(
            account.set_perk_slot(1, CONTAINER, PerkSlot::Declined, &tree),
            Err(PerkError::NoSkill)
        );
        account.change_skills(vec![(ARTIFACT_CONTAINER, 1)], &tree);
        let layout = |account: &Account, kit: usize| {
            let perks = account.kits[kit].perks;
            account
                .layout_of([], &tree.modifiers(&perks.skills_taken(account.skills())))
                .pockets()
        };
        assert_eq!(account.kits[1].perks, KitPerks::default());
        assert_eq!(layout(&account, 1), 0);

        let revision = account.kits[1].revision;
        assert_eq!(account.set_perk_slot(1, CONTAINER, PerkSlot::Declined, &tree), Ok(true));
        assert_eq!(account.set_perk_slot(1, CONTAINER, PerkSlot::Declined, &tree), Ok(false));
        assert_eq!(account.kits[1].revision, revision.wrapping_add(1));
        assert_eq!(layout(&account, 1), 1);
        // The other kits keep the container.
        assert_eq!(layout(&account, 2), 0);

        in_pocket(&mut account, 1, 13, held, 2);
        let inventory = account.inventory.clone();
        assert_eq!(account.set_perk_slot(1, CONTAINER, PerkSlot::Taken, &tree), Ok(true));
        assert_eq!(account.kits[1].slots[13], None);
        assert_eq!(account.inventory, inventory);
        assert_eq!(
            account.set_perk_slot(3, CONTAINER, PerkSlot::Declined, &tree),
            Err(PerkError::NoSuchKit)
        );
    }

    /// Deep Pockets' slot (the owner, 2026-11-22): taken, a pocket more and no second weapon;
    /// declined, the second weapon slot again and the pocket gone. What the slot that goes held
    /// comes off the kit and stays owned.
    #[test]
    fn a_kit_makes_the_extra_pocket_a_weapon_slot_and_back() {
        use survarium::v026g::skills::slot_modifier::{DISABLE_SECOND_WEAPON, POCKET_SLOTS};
        let tree = SkillsTree::shared();
        let dictionary = Dictionary::shared();
        let mut account = Account::new("Alice");
        let medkit = account.add_item(dictionary.item_named("medkit").unwrap().dict_id, 2);
        let ppsh = account.add_item(dictionary.item_named("ppsh").unwrap().dict_id, FULL_CONDITION);
        account.change_skills(vec![(DEEP_POCKETS, 1)], tree);
        let modifiers = |account: &Account| tree.modifiers(&account.kits[0].perks.skills_taken(account.skills()));
        assert_eq!(modifiers(&account)[POCKET_SLOTS], 1.0);
        assert_eq!(modifiers(&account)[DISABLE_SECOND_WEAPON], 1.0);
        in_pocket(&mut account, 0, 14, medkit, 2);
        let inventory = account.inventory.clone();

        // Declined: the second weapon slot; the second pocket's medkit off.
        assert_eq!(account.set_perk_slot(0, SlotPerk::WeaponPocket, PerkSlot::Declined, tree), Ok(true));
        assert_eq!(modifiers(&account), tree.modifiers(&[]));
        assert_eq!(account.kits[0].slots[14], None);
        account.kits[0].slots[10] = Some(KitSlot { item_id: ppsh, count: 1 });
        let mut slots = account.kits[0].slots;
        account.keep_to_layout(0, &mut slots);
        assert!(slots[10].is_some(), "a kit that declines the perk carries a second weapon");

        // Taken again: the second weapon off.
        account.kits[0].slots = slots;
        assert_eq!(account.set_perk_slot(0, SlotPerk::WeaponPocket, PerkSlot::Taken, tree), Ok(true));
        assert_eq!(account.kits[0].slots[10], None);
        assert_eq!(account.inventory, inventory);
        // The other perk's slot is no one's choice without its skill.
        assert_eq!(
            account.set_perk_slot(0, CONTAINER, PerkSlot::Declined, tree),
            Err(PerkError::NoSkill)
        );
    }

    /// Both perks on a kit (the owner, 2026-11-22: "[free pockets - 1] [additional pocket] [free
    /// pocket for switching with artis]"): each perk switches its own slot only. The weapon perk's
    /// pocket is never the container; declined, it is blocked in its place in the lobby and the
    /// game has a pocket fewer, Artifact Container's slot last with its item. The match gets the
    /// same order: the kit's modifiers open as many pockets, the container after them.
    #[test]
    fn each_perk_switches_its_own_slot() {
        use PerkSlot::{Declined, Taken};
        use survarium::v026g::skills::slot_modifier::ARTEFACT_SLOTS;
        let tree = tree_with_container();
        let dictionary = Dictionary::shared();
        let mut account = Account::new("Alice");
        let medkit = account.add_item(dictionary.item_named("medkit").unwrap().dict_id, 2);
        let bandage = account.add_item(dictionary.item_named("bandages").unwrap().dict_id, 2);
        account.change_skills(vec![(ARTIFACT_CONTAINER, 1), (DEEP_POCKETS, 1)], &tree);
        let pockets = |account: &Account| account.kit_pockets(0, &tree).unwrap();
        let roles = |account: &Account| {
            pockets(account)
                .places()
                .map(|place| place.map(|(role, _)| role))
        };
        let pocket =
            |account: &Account, slot: usize| account.kits[0].slots[slot].map(|held| held.item_id);
        // The match's count: the kit's modifiers, as the match block sends them; the container
        // the game's slot after the pockets.
        let matched = |account: &Account| {
            let modifiers = tree.modifiers(&account.kits[0].perks.skills_taken(account.skills()));
            let pockets = pockets(account);
            assert_eq!(account.layout_of([], &modifiers).pockets(), pockets.pockets());
            let container = pockets
                .slots()
                .iter()
                .position(|role| *role == Some(PocketRole::Switched(Taken)));
            let containers = modifiers[ARTEFACT_SLOTS];
            assert_eq!(
                container.map(|at| at as u32),
                (containers > 0.0).then(|| pockets.pockets())
            );
        };
        use PocketRole::{Added, Switched};
        assert_eq!(roles(&account)[..2], [Some(Added(Taken)), Some(Switched(Taken))]);
        matched(&account);

        // The container a pocket: the last one, the added pocket before it.
        account.set_perk_slot(0, CONTAINER, Declined, &tree).unwrap();
        assert_eq!(roles(&account)[..2], [Some(Added(Taken)), Some(Switched(Declined))]);
        matched(&account);
        in_pocket(&mut account, 0, 13, medkit, 2);
        in_pocket(&mut account, 0, 14, bandage, 2);
        let inventory = account.inventory.clone();

        // The weapon perk declined: its pocket blocked where it is, its medkit off; the game has
        // the container's pocket alone, with its bandage, in its first slot.
        account.set_perk_slot(0, SlotPerk::WeaponPocket, Declined, &tree).unwrap();
        assert_eq!(roles(&account)[..2], [Some(Added(Declined)), Some(Switched(Declined))]);
        assert_eq!(pockets(&account).slots()[..2], [Some(Switched(Declined)), None]);
        assert_eq!((pocket(&account, 13), pocket(&account, 14)), (Some(bandage), None));
        matched(&account);

        // Taken again: the added pocket open, empty.
        account.set_perk_slot(0, SlotPerk::WeaponPocket, Taken, &tree).unwrap();
        assert_eq!((pocket(&account, 13), pocket(&account, 14)), (None, Some(bandage)));
        in_pocket(&mut account, 0, 13, medkit, 2);

        // The container again: its pocket's bandage off, the added pocket's medkit kept.
        account.set_perk_slot(0, CONTAINER, Taken, &tree).unwrap();
        assert_eq!((pocket(&account, 13), pocket(&account, 14)), (Some(medkit), None));
        matched(&account);
        // The weapon perk declined with the container: blocked before it; the game's container
        // its first quick slot, after no pocket.
        account.set_perk_slot(0, SlotPerk::WeaponPocket, Declined, &tree).unwrap();
        assert_eq!(roles(&account)[..2], [Some(Added(Declined)), Some(Switched(Taken))]);
        assert_eq!(pocket(&account, 13), None);
        matched(&account);
        assert_eq!(account.inventory, inventory);
    }

    /// Tank Container (445): the block of a kit that wears an oxygen tank carries it, the others
    /// not; Artifact Container's pocket choice is the kit's as before.
    #[test]
    fn tank_container_goes_with_the_tank() {
        use survarium::v026g::loadouts::{TANK_CONTAINER, is_oxygen_tank};
        let tank = Dictionary::shared()
            .items
            .iter()
            .find(|item| is_oxygen_tank(item.dict_id))
            .unwrap()
            .dict_id;
        let mut account = Account::new("Alice");
        *account.skills_mut() = vec![(ARTIFACT_CONTAINER, 1), (TANK_CONTAINER, 1)];
        let worn = account.add_item(tank, FULL_CONDITION);
        account.kits[0].slots[3] = Some(KitSlot { item_id: worn, count: 1 });
        assert_eq!(account.kit_skills(0), [(TANK_CONTAINER, 1), (ARTIFACT_CONTAINER, 1)]);
        assert_eq!(account.kit_skills(1), [(ARTIFACT_CONTAINER, 1)]);
        account.kits[0].perks = KitPerks::ALL_TAKEN.with(SlotPerk::ArtifactContainer, PerkSlot::Declined);
        assert_eq!(account.kit_skills(0), [(TANK_CONTAINER, 1)]);
        // Taken off: the container goes with it; nothing of the kit's slots moves.
        account.kits[0].slots[3] = None;
        assert_eq!(account.kit_skills(0), []);
    }

    /// A kit that wears a whole armour set carries the set's bonus in its block beside its
    /// skills' (the test data's Zubr UM-4, `game_data::TEST_SETS`); short of a piece, and a kit
    /// beside it, the skills alone. A mask the set does not list is no piece.
    #[test]
    fn a_kit_in_a_whole_set_carries_the_sets_bonus() {
        use survarium::v026g::armour_sets::ArmourSets;
        let dictionary = Dictionary::shared();
        let dict = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let mut account = Account::new("Alice");
        *account.skills_mut() = vec![(209, 2)];
        let skills = SkillsTree::shared().modifiers(account.skills());
        assert_eq!(account.kit_modifiers(0), skills);
        let pieces = [(0, "ren_helmet_6"), (2, "ren_torso_6"), (4, "ren_legs_6"), (5, "ren_gloves_6"), (6, "ren_boots_6")];
        for (slot, name) in pieces {
            // Short of its last piece the kit has no bonus.
            assert_eq!(account.kit_modifiers(0), skills, "before {name}");
            let item_id = account.add_item(dict(name), FULL_CONDITION);
            account.kits[0].slots[slot] = Some(KitSlot { item_id, count: 1 });
        }
        let set = ArmourSets::shared().sets().iter().find(|set| set.key() == "zubr_um4").unwrap();
        let mut with_set = skills;
        set.bonus().unwrap().add_to(&mut with_set);
        let carry = skills::modifier_index("max_carried_weight").unwrap();
        // Athlete's two ranks and the set's weight limit add up.
        assert!(with_set[carry] > skills[carry] && skills[carry] > 0.0);
        assert_eq!(account.kit_modifiers(0), with_set);
        // The kit beside it wears nothing of the set.
        assert_eq!(account.kit_modifiers(1), skills);
        // The block the lobby and a match get is the kit's.
        let body = crate::v026g::wire::account_body(&account);
        assert_eq!(body.kits[0].modifiers, with_set);
        assert_eq!(body.kits[1].modifiers, skills);
        // A mask the set does not list: on, the set is whole as before.
        let mask = account.add_item(dict("ren_mask_5"), FULL_CONDITION);
        account.kits[0].slots[1] = Some(KitSlot { item_id: mask, count: 1 });
        assert_eq!(account.kit_modifiers(0), with_set);
        // The boots off: the bonus goes with them.
        account.kits[0].slots[6] = None;
        assert_eq!(account.kit_modifiers(0), skills);
    }

    /// A set's skill points (`set-skill-points.md`; the test data's Survivor gives 5 in the first
    /// tree) are points as the own are, and the equipment's. Five spent in row I open the rows below
    /// for own points (the owner's test of 2026-12-19: "I spent green ones on lvl1 (5)"); one kit
    /// wearing the set whole gives them to all its kits, two kits once. The last piece taken off
    /// takes them out of effect: the own rank only they reached is a free point again and the
    /// pocket it opened goes in every kit, what it held staying owned. The set on again brings them
    /// back; the point stays free.
    #[test]
    fn set_points_are_points_of_the_equipment() {
        use crate::v026g::rules::set_skills;
        let dictionary = Dictionary::shared();
        let dict = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let mut account = Account::new("Alice");
        account.exp_total = level_start(25);
        let tree = SkillsTree::shared();
        let wear = |account: &mut Account, kit: usize| {
            for (slot, name) in [(2, "scav_torso_4"), (4, "scav_legs_4")] {
                let item_id = account.add_item(dict(name), FULL_CONDITION);
                account.kits[kit].slots[slot] = Some(KitSlot { item_id, count: 1 });
            }
        };
        wear(&mut account, 0);
        // The set's five in row I (101); on them the own points reach row V, Deep Pockets (113):
        // a pocket more.
        let set = [(101, 5)];
        let own = [(102, 5), (103, 3), (104, 2), (106, 5), (113, 1)];
        set_skills(&mut account, &own, &set).unwrap();
        assert_eq!(account.free_skill_points(), 25 - 16);
        // Without them row V is out of reach; more than the set gives is refused.
        assert!(set_skills(&mut account, &own, &[]).is_err());
        assert!(set_skills(&mut account, &own, &[(101, 6)]).is_err());
        // Saved so, the build is one of the tree: a load leaves it as it is.
        assert!(!account.settle_skills(tree));
        let with_set = set_skill_points::merged(&own, &set);
        assert_eq!(account.kit_modifiers(0), tree.modifiers(&with_set));
        assert_eq!(account.kit_modifiers(1), tree.modifiers(&with_set));
        wear(&mut account, 1);
        assert_eq!(account.kit_modifiers(1), tree.modifiers(&with_set));
        account.kits[1].slots = [None; KIT_SLOTS];
        // Grenades in the pocket Deep Pockets opened in kit 1; kit 0's trousers off.
        let kit_id = account.kits[1].id;
        let without = own[..4].to_vec();
        let pockets = account.layout_of(worn_ids(&account.kits[1].slots), &tree.modifiers(&without)).pockets();
        let open = account.open_pockets(kit_id);
        assert_eq!(open, pockets + 1);
        let grenades = account.add_item(dict("rgd-5"), 4);
        let pocket = 13 + open as usize - 1;
        in_pocket(&mut account, 1, pocket, grenades, 2);
        let inventory = account.inventory.clone();
        account.kits[0].slots[4] = None;
        account.sync_kits();
        assert_eq!(account.skills(), without);
        assert_eq!(account.set_ranks(), set);
        assert_eq!(account.free_skill_points(), 25 - 15);
        assert_eq!(account.kit_modifiers(1), tree.modifiers(&without));
        assert_eq!(account.open_pockets(kit_id), pockets);
        assert_eq!(account.kits[1].slots[pocket], None);
        assert_eq!(account.inventory, inventory);
        wear(&mut account, 0);
        account.sync_kits();
        assert_eq!(account.loadout_ranks(), set_skill_points::merged(&without, &set));
        assert_eq!(account.free_skill_points(), 25 - 15);
    }

    /// The skill refunded: every kit and preset kit has the container again, so the skill
    /// learned again starts as at first; the pocket's item stays where the stock pocket is.
    #[test]
    fn the_skill_taken_back_forgets_the_pockets() {
        use crate::v026g::presets::Preset;
        let tree = tree_with_container();
        let mut account = Account::new("Alice");
        account.change_skills(vec![(ARTIFACT_CONTAINER, 1), (DEEP_POCKETS, 1)], &tree);
        account.set_perk_slot(0, CONTAINER, PerkSlot::Declined, &tree).unwrap();
        account.set_perk_slot(0, SlotPerk::WeaponPocket, PerkSlot::Declined, &tree).unwrap();
        let mut preset = Preset::EMPTY;
        preset.perks[2] = declined(CONTAINER);
        account.presets[1] = Some(preset);

        // Artifact Container refunded: its choice forgotten, Deep Pockets' kept.
        account.change_skills(vec![(DEEP_POCKETS, 1)], &tree);
        assert_eq!(account.kits[0].perks, declined(SlotPerk::WeaponPocket));
        assert!(account.kits[1..].iter().all(|kit| kit.perks == KitPerks::default()));
        assert_eq!(account.presets[1].as_ref().map(Preset::is_empty), Some(true));

        // A saved account with a choice and no skill (an admin's refund) is repaired so too.
        account.kits[2].perks = declined(CONTAINER);
        assert!(account.repair());
        assert_eq!(account.kits[2].perks, KitPerks::default());
    }
}
