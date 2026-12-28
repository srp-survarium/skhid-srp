//! The grenades in the match (`docs`: `grenades-record` §4): the server's own list of thrown fragmentation
//! grenades, the one thing the bots' view lacked. The match hands over no object states (the worlds' objects
//! section is 5 s apart and carries no body, `fact-grenade-arc.md`), but every throw begins with a key a place
//! presses, and the server sees every place's input, a human's as relayed and a bot's as made.
//!
//! - **The press.** The throw key ([`key::GRENADE`]: the first pocket that holds a grenade) or a quick-use
//!   key whose slot holds one ([`Pockets`], from the place's profile) goes down: the thrower, its team and
//!   the press time are known. The fuse (the grenade's `ttl_ms`) runs from the press, whichever key began the throw (PROVEN,
//!   `fact-grenade-arc.md`). A smoke grenade (`rdg-m`) is no danger and is left out, counted apart. A server
//!   bot's pockets are read from its profile like a human's, so a throw key of a bot with no grenade left throws
//!   nothing, as the client's: the list keeps the press as an assumed grenade ([`Whose::Assumed`]) that a team with
//!   `AvoidTuning::bot_pockets` on does not dodge; a bot whose pockets were not read is [`Whose::Unread`], dodged by
//!   every team. The pockets are those of the kit in use ([`KitPockets`], the worlds say which).
//! - **The launch.** At the client's launch, [`super::arc::launch_at`] of the press and the release (the key that began the
//!   throw going up, seen in the thrower's input: [`Phase::Pressed`]), the grenade leaves the hand along the thrower's
//!   view from his release point: the arc model of `arc.rs` over the map's bullet mesh gives the first contact and
//!   where it comes to rest ([`arc::Landing`]), once, from the body's reckoning at that time. A key held to the blast
//!   keeps it in the hand (it goes off there, not known to the bots). A thrower that dies before the launch keeps it in
//!   his hand, where it goes off on time ([`Phase::InDeadHand`], counted).
//! - **The blast.** The fuse after the press; the entry is kept [`SPENT_MS`] after it.
//!
//! The list only records and predicts: nothing reads it unless a bot's tuning asks for it
//! (`grenade_avoid`), so a match plays out as before.

use mapdata::Vec3;
use survarium::quick_order::{KEYS as QUICK_KEYS, Order};
use survarium::v026g::loadouts::BotRole;
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::weapons::is_grenade_item;

use super::arc::Grenade;
use super::pockets::{ProfilePockets, WorldStack, first_artefact_key, quick_key_pockets, quick_use_order};
use super::side::{Crew, Side};
use super::stock::PRESS_LAG_MS;
use super::view::Place;
use crate::v026g::drive::key;

/// An entry is kept this long past its blast, ms: a poll or two, so a reader at the blast tick still sees it.
const SPENT_MS: u32 = 300;
/// A second throw key of one place this soon after the first is the same throw: a quick-use key acts when it
/// goes down and when it comes up, and a held throw key is pressed again (the recordings' rule, 1.25 s).
pub(super) const SAME_THROW_MS: u32 = 1_250;

/// Every key that can begin a throw: the throw key and the six quick-use keys.
pub(super) const THROW_KEYS: u32 = key::GRENADE
    | key::QUICK[0]
    | key::QUICK[1]
    | key::QUICK[2]
    | key::QUICK[3]
    | key::QUICK[4]
    | key::QUICK[5];

/// The keys a game plays of a relayed input's actions. Bit 29 ([`weapon_pickup::CHORD`]) marks a command carried in
/// the six quick-use bits: client patch 78's carry (one bit, `artefact_carry::carry::QuickSlot::command`) and drop
/// (bits 4 and 5, `artefact_carry::carry::DROP_COMMAND`), patch 85's
/// pickup and patch 196's corpse shot (a pattern of two or more bits, `weapon_pickup::encode`,
/// `weapon_pickup::encode_corpse_shot`) and patch 180's throw-back (all six, `technical_skills::throw_back::encode`).
/// Patch 78's filter (`carry.filter`, base_player::set_input 0x2D876F, before process_quick_slots; every player of
/// every game, `artefact_carry::on_filter`) passes the actions without the marker and, when it is set, without the
/// quick bits (`artefact_carry::carry::Carry::step`), so such an input presses and holds no quick-use key. Every other
/// bit (fire, Use, the throw key) is played as sent.
pub(super) const fn played_keys(actions: u32) -> u32 {
    if actions & weapon_pickup::CHORD != 0 {
        actions & !(weapon_pickup::CHORD | weapon_pickup::QUICK)
    } else {
        actions
    }
}

/// A grenade thrown: who, for which team, when the key went down, and how far it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LiveGrenade {
    pub(super) by: Place,
    pub(super) side: Side,
    /// The match ms of the press.
    pub(super) press: u32,
    pub(super) phase: Phase,
    /// Its numbers (fuse, blast), from the game data: the bots' for a bot's, else its pocket's.
    pub(super) grenade: Grenade,
    /// Whose it is, and so how the list knows it is a grenade (the counts of the avoidance split by it).
    pub(super) whose: Whose,
}

/// Whose a listed grenade is, which is also how the list knows it is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    /// A human's, from his pockets: the kit in use held a grenade the key throws, as the client's would.
    Human,
    /// A server bot's, its pockets (read from its profile) holding it.
    Bot,
    /// A server bot's throw key whose pockets were read and held no grenade: the client throws nothing, the list keeps
    /// the entry as it did before the bots' pockets were read (`AvoidTuning::bot_pockets` off). A team with the switch on
    /// skips these in its avoidance (`grenade_threat`).
    Assumed,
    /// A server bot's throw key whose pockets are not known (a profile with no kit, or the bench until it calls
    /// `Bots::set_throws`): it may be a frag, so every team dodges it, and it is counted apart.
    Unread,
}

impl Whose {
    pub(super) const ALL: [Self; 4] = [Self::Human, Self::Bot, Self::Assumed, Self::Unread];

    pub(super) const fn index(self) -> usize {
        match self {
            Self::Human => 0,
            Self::Bot => 1,
            Self::Assumed => 2,
            Self::Unread => 3,
        }
    }
}

/// Where a grenade is in its life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Phase {
    /// The key is down, the pin out, the grenade still in the hand: the view may yet turn, so no landing. `keys`: the
    /// throw keys that began it; `release`: when one of them went up, once seen (the launch is
    /// [`super::arc::launch_at`] of the press and it).
    Pressed { keys: u32, release: Option<u32> },
    /// Let go: where it first touches the ground, when, and where it comes to rest (the expected blast).
    Flying {
        launched: u32,
        lands: u32,
        rest: Vec3,
    },
    /// The thrower died with it in his hand, the pin out: it goes off on time there, never thrown nor dropped (PROVEN,
    /// read 2026-11-15: `on_player_death` 0x2E3390 puts the weapon to idle with no launch and no stop of the fuse; the
    /// grenade set's 0x309E10 clears the wanted slot (0x17 at +17Ch of the object at its +250h, the inventory) and,
    /// unless the +22Ah flag of the object at its +25Ch is set, first lowers its own +260h by its +234h, to 0 at least
    /// (0x309E1F..0x309E3B), neither of which stops the fuse; the fuse's blast is at
    /// `hand_transform` 0x309F00, the dead holder's right hand, while no launch made it a body, 0x303AEA). `at`: where
    /// his body fell (`died`); the pose of a dead body's hand was not read, so the blast is taken there. Whether the
    /// grenade is drawn in a dead hand was not read either: an enemy knows it as a landed one seen on the ground
    /// (`grenade_threat::knows`), which takes it as drawn there.
    InDeadHand { died: u32, at: Vec3 },
}

impl LiveGrenade {
    /// When it goes off, match ms: the fuse from the press (PROVEN: 80 of 82 recorded blasts at press + 4000 ms
    /// for the RGD-5).
    pub(super) fn blast_at(&self) -> u32 {
        self.press + self.grenade.fuse_ms()
    }

    /// Whether the entry still counts at `clock`: until [`SPENT_MS`] past the blast.
    pub(super) fn live_at(&self, clock: u32) -> bool {
        clock <= self.blast_at() + SPENT_MS
    }
}

/// What a pocket of a profile holds, as far as the throw keys care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pocketed {
    /// A fragmentation grenade: its blast hurts (the game data's `rgd-5`).
    Frag,
    /// Another grenade item (the game data's `rdg-m` smoke): no blast to keep out of.
    Smoke,
    /// A passive booster occupies the pocket without taking a key.
    Booster,
    /// Another usable pocket item, such as a medkit or a trap.
    Other,
}

impl Pocketed {
    fn is_grenade(self) -> bool {
        matches!(self, Self::Frag | Self::Smoke)
    }
}

/// One pocket (profile slot 13..=18): what it holds, and how many units, at the spawn and now; the numbers of the
/// grenade it holds (the bots' for a pocket made without them).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pocket {
    item: Pocketed,
    /// The slot's stack at a spawn.
    full: u16,
    left: u16,
    store: Store,
    grenade: Grenade,
    /// [Gap 11] When a press last took a unit of this life (the key's time); `None`: none yet. A world made before
    /// [`PRESS_LAG_MS`] after it is no word on that unit ([`Pockets::read`]).
    counted: Option<u32>,
}

/// [Gap 11] What a world's stacks did to a place's pockets ([`Pockets::read`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct StacksRead {
    /// Pockets whose units the world gave.
    pub(super) read: u32,
    /// ... of them, units other than the count's.
    pub(super) changed: u32,
    /// Pockets a press newer than the world kept at the count.
    pub(super) held: u32,
}

/// The item's storage behind a pocket's slot: a spawn fills the slot from it, `min(full, storage)`, and a death puts
/// what is left back (`inventory::setup_from_profile` 0x2FCB70 and `unload_to_profile` 0x2FD2D0, PROVEN). A bot's kit
/// has [`BOT_POCKET_STORE`](survarium::v026g::loadouts::BOT_POCKET_STORE) of it, so a life starts with the stack; with
/// the old kit (storage at the count) the stack is for the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Store {
    /// The storage is not read (tests, and a list that does not apply the storage rule): every life starts with the
    /// whole stack, as the list did before the rule.
    Unread,
    /// Units in the storage behind the slot.
    Units(u32),
}

/// A player's pockets, in slot order: what the throw keys throw (`loadouts::POCKET_SLOTS`,
/// `QUICK_USE_ORDER`, PROVEN): the throw key the first pocket that holds a grenade with units left, quick use
/// `n` the `n`-th pocket present in the kit (the pockets come first in the client's order; a pocket whose units are
/// spent keeps its number, `pockets::quick_use_order`), and a grenade with units left only if that item is one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Pockets {
    slots: [Option<Pocket>; 6],
    /// Which pocket index (`0..6`) each quick-use key (`key::QUICK[0..6]`) activates under the kit's
    /// custom [`Order`] (`#2886`), accounting for artefact containers.
    quick_pockets: [Option<usize>; QUICK_KEYS],
    /// The number of the quick key that fires the artefact in the kit's first container.
    artefact_at: Option<usize>,
}

impl Pockets {
    /// From the profile's pocket slots 13..=18 in order: `(item, units)`, an empty or spent slot `None`; with storage
    /// for every life ([`Self::with_storage`] gives the profile's own).
    pub(super) fn new(slots: [Option<(Pocketed, u16)>; 6]) -> Self {
        let slots = slots.map(|slot| {
            slot.filter(|&(_, units)| units > 0).map(|(item, units)| Pocket {
                item,
                full: units,
                left: units,
                store: Store::Unread,
                grenade: *Grenade::bots(),
                counted: None,
            })
        });
        let quick_pockets = quick_key_pockets(Order::DEFAULT, slots.map(|s| s.map(|p| p.item)), 0);
        Self { slots, quick_pockets, artefact_at: None }
    }

    /// The same pockets with the kit's custom quick-key order (`#2886`) and artefact container count.
    fn with_quick_order(mut self, order: Order, artefact_containers: usize) -> Self {
        let items = self.slots.map(|s| s.map(|p| p.item));
        self.quick_pockets = quick_key_pockets(order, items, artefact_containers);
        self.artefact_at = first_artefact_key(order, items, artefact_containers);
        self
    }

    /// The quick-use key that fires the artefact in the kit's first container.
    fn artefact_key(&self) -> Option<u32> {
        key::QUICK.get(self.artefact_at?).copied()
    }

    /// The same pockets with the item's storage the profile gives (by slot, the whole stack before the first spawn):
    /// the slot starts filled from it, and a new life fills it from what is left ([`Self::refill`]).
    fn with_storage(mut self, stored: [Option<u32>; 6]) -> Self {
        for (slot, stored) in self.slots.iter_mut().zip(stored) {
            if let (Some(pocket), Some(stored)) = (slot.as_mut(), stored) {
                pocket.left = u32::from(pocket.full).min(stored) as u16;
                pocket.store = Store::Units(stored - u32::from(pocket.left));
            }
        }
        self
    }

    /// The same pockets holding the grenades `grenades` (by slot; a slot with none keeps the bots' numbers): a
    /// frag has its own fuse and blast in the game data.
    fn with_grenades(mut self, grenades: [Option<Grenade>; 6]) -> Self {
        for (slot, grenade) in self.slots.iter_mut().zip(grenades) {
            if let (Some(pocket), Some(grenade)) = (slot.as_mut(), grenade) {
                pocket.grenade = grenade;
            }
        }
        self
    }

    /// A new life: what is left in the slots goes back to the storage and the slots are filled from it, as the client
    /// does at a death and a spawn.
    fn refill(&mut self) {
        for pocket in self.slots.iter_mut().flatten() {
            pocket.counted = None;
            match pocket.store {
                Store::Unread => pocket.left = pocket.full,
                Store::Units(units) => {
                    let storage = units + u32::from(pocket.left);
                    pocket.left = u32::from(pocket.full).min(storage) as u16;
                    pocket.store = Store::Units(storage - u32::from(pocket.left));
                }
            }
        }
    }

    /// The fragmentation grenades the throw key throws from now: the units of the pockets that hold a grenade, in
    /// order, up to the first that holds a smoke (the key throws from the first pocket with a grenade, 0x2FE8B0, so a
    /// frag behind a smoke is out of its reach until the smoke is gone).
    fn frags(&self) -> u16 {
        self.slots
            .iter()
            .flatten()
            .filter(|pocket| pocket.left > 0 && pocket.item.is_grenade())
            .take_while(|pocket| pocket.item == Pocketed::Frag)
            .map(|pocket| pocket.left)
            .sum()
    }

    /// [smoke] The quick-use key that throws a smoke from this kit now: the first of [`key::QUICK`] whose pocket
    /// ([`Self::throws_from`], the one numbering: the pockets present) holds a smoke with units left. None with no smoke
    /// left, or a rank past the six keys.
    fn smoke_key(&self) -> Option<u32> {
        key::QUICK.iter().copied().find(|&bit| {
            self.throws_from(bit)
                .and_then(|i| self.slots[i])
                .is_some_and(|pocket| pocket.item == Pocketed::Smoke)
        })
    }

    /// The index of the pocket the keys `pressed` throw from, if they throw a grenade. The throw key takes the first pocket
    /// with a grenade that has units (`inventory::first_grenade_pocket` 0x2FE8B0); quick use `n` names the `n`-th pocket
    /// present (the numbering rule: [`quick_use_order`]), and that pocket throws only if it holds a grenade with units left
    /// (`grenade_set_core::want_throw` 0x309DC0: a spent stack wants nothing).
    fn throws_from(&self, pressed: u32) -> Option<usize> {
        let with_units = |slot: &Option<Pocket>| slot.is_some_and(|pocket| pocket.left > 0);
        if pressed & key::GRENADE != 0 {
            return self
                .slots
                .iter()
                .position(|slot| with_units(slot) && slot.is_some_and(|pocket| pocket.item.is_grenade()));
        }
        let n = key::QUICK.iter().position(|&bit| pressed & bit != 0)?;
        let i = self.quick_pockets[n]?;
        self.slots[i]
            .is_some_and(|pocket| pocket.left > 0 && pocket.item.is_grenade())
            .then_some(i)
    }

    /// Whether numbering the pockets by the units left now (what the list did before the numbering followed the client's
    /// present pockets) would pick another pocket than the present-pocket rule for `pressed`: the presses the fix changes, counted
    /// so the live match-end line says how many there were.
    fn quick_rules_differ(&self, pressed: u32) -> bool {
        let Some(n) = key::QUICK.iter().position(|&bit| pressed & bit != 0) else {
            return false;
        };
        let by_units = quick_use_order(|i| self.slots[i].is_some_and(|pocket| pocket.left > 0)).nth(n);
        let by_present = self.quick_pockets[n];
        by_units != by_present
    }

    /// The grenade the keys `pressed` (just gone down) throw, if any: one unit is taken.
    #[cfg(test)]
    fn throw(&mut self, pressed: u32) -> Option<Pocketed> {
        self.throw_grenade(pressed, 0).map(|(item, _)| item)
    }

    /// The grenade the keys `pressed` throw at `time`, with its numbers, if any: one unit is taken, counted at `time`
    /// (the client takes it as the throw begins: `grenade_set_core::start_throw` 0x30A120, called only from the pull-pin
    /// step's start 0x3103A0, the press's tick; nothing gives it back).
    fn throw_grenade(&mut self, pressed: u32, time: u32) -> Option<(Pocketed, Grenade)> {
        let i = self.throws_from(pressed)?;
        let pocket = self.slots[i].as_mut()?;
        pocket.left -= 1;
        pocket.counted = Some(time);
        Some((pocket.item, pocket.grenade))
    }

    /// [Gap 11] A world made at `time` shows `stacks` in these pockets (by slot, `None`: not shown): each pocket holds
    /// the world's units and storage, unless a press of this life took a unit less than [`PRESS_LAG_MS`] before the
    /// world (the world may not show it yet: the count stands). A press the client did not act on is so undone.
    fn read(&mut self, time: u32, stacks: [Option<WorldStack>; 6]) -> StacksRead {
        let mut out = StacksRead::default();
        for (slot, stack) in self.slots.iter_mut().zip(stacks) {
            let (Some(pocket), Some(stack)) = (slot.as_mut(), stack) else {
                continue;
            };
            if pocket.counted.is_some_and(|at| time < at.saturating_add(PRESS_LAG_MS)) {
                out.held += 1;
                continue;
            }
            out.read += 1;
            out.changed += u32::from(pocket.left != stack.in_hand);
            pocket.left = stack.in_hand;
            if let Store::Units(_) = pocket.store {
                pocket.store = Store::Units(stack.stored);
            }
        }
        out
    }
}

/// A kit of a profile, parsed from a world's raw index once ([`KitPockets::kit`]): one the profile has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KitIndex(usize);

impl KitIndex {
    pub(super) fn get(self) -> usize {
        self.0
    }
}

/// Both the kit in use and the refill of a new life come from the first trusted world of a life (about 1.75 s after the
/// spawn): a throw before it is judged on the last life's kit and units.
///
/// A place's pockets over all the kits of its profile, and the kit in use: the throw keys act on the pockets of
/// the kit the place spawned in, and the worlds name it (`players::Supplies::kit`, `current_index`: the kit index,
/// LIKELY), not always the profile's first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KitPockets {
    /// One set of pockets for each kit, in the profile's order; never empty.
    kits: Vec<Pockets>,
    /// Each kit's technical skills (client patch 180, modifier 47 `technical_skills::MODIFIER` of the profile's kit),
    /// in the same order; a kit past the list has none.
    skills: Vec<technical_skills::Skills>,
    /// Each kit's glove grenade throw-time modifier (`srp_grenade_throw_time_modifier`, `#2999`, mods `1422..1424`),
    /// in the same order; a kit past the list has `0.0`.
    throw_time: Vec<f32>,
    /// Each kit's grenade throw power, modifier 27's sum (`grenade_throw_power`: skill 203 and the worn items'
    /// `grenade_throw_power_modifier`), in the same order; a kit past the list has `0.0` ([`Grenade::thrown_with`]).
    throw_power: Vec<f32>,
    in_use: KitIndex,
}

impl KitPockets {
    /// The pockets of each kit of a profile, the first in use until a world says otherwise. `None` for a
    /// profile with no kit.
    fn new(kits: Vec<Pockets>) -> Option<Self> {
        (!kits.is_empty()).then_some(Self {
            kits,
            skills: Vec::new(),
            throw_time: Vec::new(),
            throw_power: Vec::new(),
            in_use: KitIndex(0),
        })
    }

    /// The same pockets, the kits' technical skills `skills` (in the kits' order).
    fn with_skills(self, skills: Vec<technical_skills::Skills>) -> Self {
        Self { skills, ..self }
    }

    /// The same pockets, the kits' glove grenade throw-time modifiers (`#2999`, in the kits' order).
    fn with_throw_time(self, throw_time: Vec<f32>) -> Self {
        Self { throw_time, ..self }
    }

    /// The glove grenade throw-time modifier (`srp_grenade_throw_time_modifier`, `#2999`) of the kit in use.
    fn throw_time_modifier(&self) -> f32 {
        self.throw_time.get(self.in_use.0).copied().unwrap_or(0.0)
    }

    /// The same pockets, the kits' grenade throw power (modifier 27's sum, in the kits' order).
    fn with_throw_power(self, throw_power: Vec<f32>) -> Self {
        Self { throw_power, ..self }
    }

    /// The grenade throw power (modifier 27's sum, [`Grenade::thrown_with`]) of the kit in use.
    fn throw_power(&self) -> f32 {
        self.throw_power.get(self.in_use.0).copied().unwrap_or(0.0)
    }

    /// The technical skills of the kit in use (none for a kit the list does not reach, a bot's: no skill build of the bots has one
    /// of a grenade, `survarium::v026g::bot_skills`).
    pub(super) fn technical(&self) -> technical_skills::Skills {
        self.skills.get(self.in_use.0).copied().unwrap_or_default()
    }

    /// A world's raw kit index parsed against this profile's kits; `None` for a kit it does not have.
    pub(crate) fn kit(&self, raw: usize) -> Option<KitIndex> {
        (raw < self.kits.len()).then_some(KitIndex(raw))
    }

    /// The kit in use is `kit` (a world's word, parsed by [`Self::kit`]).
    pub(crate) fn use_kit(&mut self, kit: KitIndex) {
        self.in_use = kit;
    }

    /// A new life: every pocket of every kit full again.
    pub(crate) fn refill(&mut self) {
        for pockets in &mut self.kits {
            pockets.refill();
        }
    }

    /// The index of the kit in use.
    pub(super) fn in_use(&self) -> KitIndex {
        self.in_use
    }

    /// [`Pockets::quick_rules_differ`] on the kit in use.
    pub(super) fn quick_rules_differ(&self, pressed: u32) -> bool {
        self.kits[self.in_use.0].quick_rules_differ(pressed)
    }

    /// [`Pockets::throw_grenade`] on the kit in use.
    pub(crate) fn throw_grenade(&mut self, pressed: u32, time: u32) -> Option<(Pocketed, Grenade)> {
        self.kits[self.in_use.0].throw_grenade(pressed, time)
    }

    /// [Gap 11] [`Pockets::read`] on the pockets of `kit` (the world's kit in use).
    pub(super) fn read(&mut self, kit: KitIndex, time: u32, stacks: [Option<WorldStack>; 6]) -> StacksRead {
        self.kits[kit.0].read(time, stacks)
    }

    /// [`Pockets::frags`] of the kit in use.
    pub(super) fn frags(&self) -> u16 {
        self.kits[self.in_use.0].frags()
    }

    /// [`Pockets::smoke_key`] of the kit in use.
    pub(super) fn smoke_key(&self) -> Option<u32> {
        self.kits[self.in_use.0].smoke_key()
    }

    /// [`Pockets::artefact_key`] of the kit in use.
    pub(super) fn artefact_key(&self) -> Option<u32> {
        self.kits[self.in_use.0].artefact_key()
    }
}

impl KitPockets {
    /// The pockets of a profile, the one reader of the live server and the bench's stand-in: for each kit (slots
    /// 13..=18) what each pocket holds, a frag (a grenade whose blast hurts, with its own fuse and radius: the game
    /// data's `rgd-5`), a smoke (another grenade item, `rdg-m`) or something else the quick-use keys count, the units
    /// of the slot, and the item's storage behind it (a stack's `condition_or_stack`: what a spawn fills the slot from,
    /// PROVEN, `inventory::setup_from_profile`). `all_kits` (`AvoidTuning::kit_in_use`) brings the storage rule
    /// with it: off, the profile's first kit only and every life starts with the whole stack, as the list did before the
    /// rule; on, every kit and the stack of a life from the storage. `None` for a profile with no kit.
    fn of_profile(profile: &MatchProfile, all_kits: bool) -> Option<Self> {
        let kits = ProfilePockets::of_profile(profile, all_kits)?
            .kits()
            .iter()
            .enumerate()
            .map(|(kit_idx, kit)| {
                let slots = kit.map(|pocket| {
                    let pocket = pocket?;
                    let held = match (Grenade::named(pocket.name), is_grenade_item(pocket.name)) {
                        (Some(_), _) => Pocketed::Frag,
                        (None, true) => Pocketed::Smoke,
                        (None, false) if pocket.passive => Pocketed::Booster,
                        (None, false) => Pocketed::Other,
                    };
                    Some((held, pocket.units))
                });
                let grenades = kit.map(|pocket| Grenade::named(pocket?.name).copied());
                let stored = kit.map(|pocket| pocket?.stored.filter(|_| all_kits));
                let match_kit = &profile.kits[kit_idx];
                let worn_containers: f32 = match_kit
                    .slots
                    .iter()
                    .flatten()
                    .filter_map(|&(index, _)| profile.items.get(usize::from(index)))
                    .map(|item| {
                        survarium::v026g::bot_skills::item_added(
                            item.dict_id,
                            &item.modifications,
                            "artefact_slots_modifier",
                        )
                    })
                    .sum();
                let containers = (match_kit.modifiers[survarium::v026g::skills::slot_modifier::ARTEFACT_SLOTS]
                    + worn_containers)
                    .max(0.0)
                    .round() as usize;
                Pockets::new(slots)
                    .with_grenades(grenades)
                    .with_storage(stored)
                    .with_quick_order(match_kit.quick_order, containers)
            })
            .collect::<Vec<_>>();
        // The kits' technical skills, as every game reads them (an unreadable value is none, as `Skills::parse` says).
        let skills = profile
            .kits
            .iter()
            .take(kits.len())
            .map(|kit| technical_skills::Skills::parse(kit.modifiers[technical_skills::MODIFIER]).unwrap_or_default())
            .collect();
        // Glove grenade throw-time modifier (`srp_grenade_throw_time_modifier`, `#2999`, mods `1422..1424`).
        let throw_time = profile
            .kits
            .iter()
            .take(kits.len())
            .map(|kit| {
                kit.slots
                    .iter()
                    .flatten()
                    .filter_map(|&(index, _)| profile.items.get(usize::from(index)))
                    .map(|item| {
                        survarium::v026g::bot_skills::item_added(
                            item.dict_id,
                            &item.modifications,
                            "srp_grenade_throw_time_modifier",
                        )
                    })
                    .sum()
            })
            .collect();
        // Grenade throw power (modifier 27: skill 203, the worn items' `grenade_throw_power_modifier`), as the game sums it.
        let power = survarium::v026g::skills::modifier_index("grenade_throw_power").expect("a modifier of the 68");
        let throw_power = profile
            .kits
            .iter()
            .take(kits.len())
            .map(|kit| survarium::v026g::bot_skills::kit_modifier(&profile.items, &kit.slots, &kit.modifiers, power))
            .collect();
        Self::new(kits).map(|pockets| pockets.with_skills(skills).with_throw_time(throw_time).with_throw_power(throw_power))
    }
}

impl From<Pockets> for KitPockets {
    /// A profile with the one kit.
    fn from(pockets: Pockets) -> Self {
        Self {
            kits: vec![pockets],
            skills: Vec::new(),
            throw_time: Vec::new(),
            throw_power: Vec::new(),
            in_use: KitIndex(0),
        }
    }
}

/// Who a place is: a human at a client, or one of the server's own bots (`MatchPlayer::driven`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Player {
    Human,
    Bot,
}

impl Player {
    pub(crate) fn of(driven: bool) -> Self {
        if driven { Self::Bot } else { Self::Human }
    }
}

/// What the tracker knows of a place's throw keys, decided once where the profile is read (`game/driven.rs`):
/// no flag changes what a missing value means.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Throws {
    /// A human's pockets of every kit: a key lists a grenade only if the kit in use holds one.
    Human(KitPockets),
    /// A server bot's pockets of every kit: its throw key lists a grenade if the kit holds one, else an assumed one
    /// ([`Whose::Assumed`]).
    Bot(KitPockets),
    /// A server bot whose profile has no kit, or whose pockets were not read (the bench's, until it calls
    /// `set_throws`): its throw key is taken for a frag ([`Whose::Unread`]), as before the pockets were read.
    GrenadeKeyIsFrag,
    /// A human whose profile did not read (or a late joiner): nothing is listed, and the throw keys are counted.
    #[default]
    Unknown,
}

impl Throws {
    /// The pockets, where they are known.
    fn pockets(&self) -> Option<&KitPockets> {
        match self {
            Self::Human(pockets) | Self::Bot(pockets) => Some(pockets),
            Self::GrenadeKeyIsFrag | Self::Unknown => None,
        }
    }

    pub(super) fn pockets_mut(&mut self) -> Option<&mut KitPockets> {
        match self {
            Self::Human(pockets) | Self::Bot(pockets) => Some(pockets),
            Self::GrenadeKeyIsFrag | Self::Unknown => None,
        }
    }

    /// The fragmentation grenades the place can throw now with its throw key in the kit in use, where its pockets are
    /// known ([`Pockets::frags`]); none where they are not (a bot the bench never gave pockets, a human unread): the
    /// grenade logic then goes by its own count, as before.
    pub(super) fn frags_left(&self) -> Option<u16> {
        self.pockets().map(KitPockets::frags)
    }

    /// [smoke] The quick-use key that throws a smoke from the kit in use now, where the pockets are known.
    pub(super) fn smoke_key(&self) -> Option<u32> {
        self.pockets().and_then(KitPockets::smoke_key)
    }

    /// The quick-use key that fires the artefact of the kit in use, where the pockets are known.
    pub(super) fn artefact_key(&self) -> Option<u32> {
        self.pockets().and_then(KitPockets::artefact_key)
    }

    /// The glove grenade throw-time modifier (`#2999`) of the kit in use, or `0.0` when unread.
    pub(super) fn throw_time_modifier(&self) -> f32 {
        self.pockets().map_or(0.0, KitPockets::throw_time_modifier)
    }

    /// The grenade throw power (modifier 27's sum) of the kit in use, or `0.0` when unread.
    pub(super) fn throw_power(&self) -> f32 {
        self.pockets().map_or(0.0, KitPockets::throw_power)
    }

    /// What a place's throw keys throw, decided from its profile with [`KitPockets::of_profile`]: the one reader of the live
    /// server (`game/driven.rs`) and of the bench (which gives the tracker its bots' pockets with `Bots::set_throws`). The
    /// kit in use is the one a world names (`Bots::kit_in_use`, from `players::Supplies::kit`) when `all_kits` is on
    /// (`AvoidTuning::kit_in_use`); with it off only the profile's first kit is read, as before. A server bot's pockets are
    /// read like a human's whatever the switch: `AvoidTuning::bot_pockets` decides only whether a team dodges the grenades
    /// listed from a bot's key with its pockets read and empty. A profile with no kit is [`Self::unread`].
    pub(crate) fn of_profile(profile: &MatchProfile, player: Player, all_kits: bool) -> Self {
        match (KitPockets::of_profile(profile, all_kits), player) {
            (Some(pockets), Player::Bot) => Self::Bot(pockets),
            (Some(pockets), Player::Human) => Self::Human(pockets),
            (None, player) => Self::unread(player),
        }
    }

    /// What a place's throw keys mean before its profile is read: a bot's throw key a frag, a human's unknown.
    pub(super) fn unread(player: Player) -> Self {
        match player {
            Player::Bot => Self::GrenadeKeyIsFrag,
            Player::Human => Self::Unknown,
        }
    }
}

/// What a bot's lives did with frags: the lives that began with its pockets read, those that carried a frag and the units, the
/// frags thrown (the frag habit's, a life's throws added when it ends).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FragLives {
    pub(super) lives: u32,
    pub(super) carrying: u32,
    pub(super) carried: u32,
    pub(super) thrown: u32,
}

impl FragLives {
    /// A life begins with `frags` in its kit in use (`None`: the pockets are not read, nothing is counted).
    pub(super) fn spawn(&mut self, frags: Option<u16>) {
        if let Some(frags) = frags {
            self.lives += 1;
            self.carrying += u32::from(frags > 0);
            self.carried += u32::from(frags);
        }
    }

    fn add(&mut self, other: &Self) {
        self.lives += other.lives;
        self.carrying += other.carrying;
        self.carried += other.carried;
        self.thrown += other.thrown;
    }
}

/// What the tracker made of the throw keys it saw (a counter, for the logs and the benches).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ThrowCounts {
    /// Fragmentation grenades listed from the thrower's pockets (a throw key that threw one, a bot's or a human's).
    pub(super) frag: u32,
    /// Grenades listed from a bot's key with its pockets read and empty ([`Whose::Assumed`]).
    pub(super) assumed: u32,
    /// Grenades listed from a bot's key with its pockets not read ([`Whose::Unread`]).
    pub(super) unread: u32,
    /// ... of them a human's.
    pub(super) human_frag: u32,
    /// ... of a human's, thrown with a quick-use key (not the throw key), and from a kit other than the profile's first.
    pub(super) human_quick: u32,
    pub(super) human_other_kit: u32,
    /// A bot's throw key press with its pockets known and no grenade to throw: the client throws nothing. It is
    /// listed as an assumed grenade ([`Whose::Assumed`]) that a team with `bot_pockets` on does not dodge.
    /// Counts presses, not throws: a press within [`SAME_THROW_MS`] of the last listed one is not counted.
    pub(super) bot_empty: u32,
    /// A human's throw key (or a quick-use key) that found no grenade in the kit in use, and one while the kit is
    /// not known to the profile.
    pub(super) human_empty: u32,
    /// A quick-use key pressed where numbering by the units left (the list's rule before) picks another pocket than the present
    /// pockets (the client's): the presses the numbering fix changes.
    pub(super) quick_rules_differ: u32,
    /// A world named a kit the profile does not have (`Supplies::kit` out of range): kept the kit it had.
    pub(super) unknown_kit: u32,
    /// [Gap 11] A server bot's own pockets laid against the worlds' stacks ([`Pockets::read`]), summed.
    pub(super) stacks: StacksRead,
    /// Smoke grenades: seen, left out.
    pub(super) smoke: u32,
    /// A throw key of a place with no pockets known (a late joiner, or a profile that did not read): not listed.
    pub(super) no_pockets: u32,
    /// Listed and let go, with a landing.
    pub(super) launched: u32,
    /// Let go with no first contact within the flight's time (no ground, or off the map): dropped.
    pub(super) unplaced: u32,
    /// The thrower was dead by the launch: kept in his hand ([`Phase::InDeadHand`]; dropped only when his body was never
    /// placed).
    pub(super) died_throwing: u32,
    /// A human's input with bit 29 and quick bits (a carry, pickup, corpse-shot or throw-back command): its quick bits
    /// read as no quick-use key ([`played_keys`]).
    pub(super) chord_commands: u32,
}

impl super::Bots {
    /// A world says `place` is in its kit `kit`: its throw keys act on that kit's pockets
    /// ([`KitPockets::use_kit`]).
    pub(crate) fn kit_in_use(&mut self, place: Place, kit: usize) {
        self.tracker.kit_in_use(place, kit);
    }

    /// The match-end log line of the live list: what the throw keys came to, and what the avoidance did with
    /// it (`grenade_threat::AvoidStats` over the bots, by how they knew: told, saw, heard, and by whose grenade it was:
    /// a human's, a bot's from its pockets, one assumed from a bot's key alone). A local test reads from it why the
    /// avoidance acted or did not: no frag listed (a throw not seen: `no pockets`, or a human's key that threw nothing),
    /// none launched (`unplaced`, `died_throwing`), none noticed, or noticed and no way out.
    pub(crate) fn grenade_report(&self) -> String {
        let counts = self.tracker.throw_counts();
        let trio = |n: [u32; 3]| format!("{}/{}/{}", n[0], n[1], n[2]);
        let quad = |n: [u32; 4]| format!("{}/{}/{}/{}", n[0], n[1], n[2], n[3]);
        let avoidance = self
            .sides
            .crew_names()
            .zip(&self.grenade_counts())
            .map(|(crew, by_whose)| {
                let line = Whose::ALL
                    .iter()
                    .map(|whose| {
                        let a = &by_whose[whose.index()];
                        format!(
                            "{whose:?}: noticed {} (a mate's {}; an enemy's known from the press and launch/the release/the swing only, by the landing/the landing unseen {}) stepped {} already out {} out when it came to act {} no way out {} escaped {} caught {} refused {}",
                            trio(a.noticed),
                            a.noticed_mate,
                            quad(a.seen_throw),
                            trio(a.stepped),
                            trio(a.held),
                            trio(a.out_at_act),
                            trio(a.no_way),
                            trio(a.escaped),
                            trio(a.caught),
                            a.refused,
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                format!("{crew} [{line}]")
            })
            .collect::<Vec<_>>()
            .join(" ");
        let refused = self
            .sides
            .crew_names()
            .zip(&self.frag_rolls_refused())
            .map(|(crew, by_role)| {
                let roles = BotRole::ALL
                    .iter()
                    .zip(by_role)
                    .filter(|&(_, &n)| n > 0)
                    .map(|(role, n)| format!("{} {n}", role.name()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{crew} [{}]", if roles.is_empty() { "none" } else { &roles })
            })
            .collect::<Vec<_>>()
            .join(" ");
        let carried = self
            .sides
            .crew_names()
            .zip(&self.frag_lives())
            .map(|(crew, by_role)| {
                let roles = BotRole::ALL
                    .iter()
                    .zip(by_role)
                    .filter(|&(_, l)| l.lives > 0)
                    .map(|(role, l)| format!("{} {}/{}/{}/{}", role.name(), l.lives, l.carrying, l.carried, l.thrown))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{crew} [{}]", if roles.is_empty() { "none" } else { &roles })
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "{} frags listed from pockets ({} a human's: {} by a quick-use key, {} from another kit than the first), {} assumed from a bot's key with its pockets read and no grenade left, {} listed from a bot's key with its pockets unread, {} smokes, {} throws with no pockets known, {} human throw keys that found no grenade, {} quick-use presses where the two numbering rules differ, {} kits named that the profile lacks, bots' own pockets from the worlds: {} read ({} changed), {} held by a newer press; {} launched, {} unplaced, {} thrower dead, {} inputs whose quick bits were a bit-29 command; avoidance by the bot's team and whose the grenade is (told/saw/heard): {avoidance}; frag rolls refused, none in the kit: {refused}; frags by role (lives read/carrying/units carried/thrown): {carried}",
            counts.frag,
            counts.human_frag,
            counts.human_quick,
            counts.human_other_kit,
            counts.assumed,
            counts.unread,
            counts.smoke,
            counts.no_pockets,
            counts.human_empty,
            counts.quick_rules_differ,
            counts.unknown_kit,
            counts.stacks.read,
            counts.stacks.changed,
            counts.stacks.held,
            counts.launched,
            counts.unplaced,
            counts.died_throwing,
            counts.chord_commands,
        )
    }

    /// [measure] [A241] Each crew's trigger ticks with the aim sway taken back (`aim_sway_counter`), and the degrees taken back in
    /// all.
    #[cfg(test)]
    pub(super) fn sway_taken(&self) -> [(u32, f32); Crew::MOST] {
        self.by_crew(|sum: &mut (u32, f32), bot| {
            sum.0 += bot.measured.sway_taken.0 + bot.reflex.sway_taken().0;
            sum.1 += bot.measured.sway_taken.1 + bot.reflex.sway_taken().1;
        })
    }

    /// Rolls for a grenade the bots refused because their kit held no frag (`CombatTuning::grenade_kit_cap`): `[crew][role]`,
    /// by [`BotRole::ALL`], the lives over.
    pub(super) fn frag_rolls_refused(&self) -> [[u32; BotRole::ALL.len()]; Crew::MOST] {
        self.by_crew(|by_role: &mut [u32; BotRole::ALL.len()], bot| {
            if let Some(role) = bot.role
                && let Some(at) = BotRole::ALL.iter().position(|&each| each == role)
            {
                by_role[at] += bot.measured.frag_rolls_refused + bot.reflex.refused_no_frag();
            }
        })
    }

    /// The frags the bots' lives carried and threw: `[crew][role]`, by [`BotRole::ALL`], the lives over and the present life's
    /// throws.
    pub(super) fn frag_lives(&self) -> [[FragLives; BotRole::ALL.len()]; Crew::MOST] {
        self.by_crew(|by_role: &mut [FragLives; BotRole::ALL.len()], bot| {
            if let Some(role) = bot.role
                && let Some(at) = BotRole::ALL.iter().position(|&each| each == role)
            {
                let mut lives = bot.measured.frag_lives;
                lives.thrown += u32::from(bot.reflex.grenades_thrown());
                by_role[at].add(&lives);
            }
        })
    }

    /// What the avoidance of the bots of each crew counted, by whose grenade it was ([`Whose::index`]).
    pub(super) fn grenade_counts(&self) -> [[super::grenade_threat::AvoidStats; Whose::ALL.len()]; Crew::MOST] {
        self.by_crew(|by_whose: &mut [super::grenade_threat::AvoidStats; Whose::ALL.len()], bot| {
            for (sum, each) in by_whose.iter_mut().zip(&bot.features.avoid.by_whose) {
                sum.add(each);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mapdata::World;

    use super::super::body::Fix;
    use super::super::kin::Kinematics;
    use super::super::view::{Clock, Tracker};
    use super::*;

    fn pockets() -> Pockets {
        // Pocket 13 a medkit, 14 two frags, 15 a smoke, 16.. empty.
        Pockets::new([
            Some((Pocketed::Other, 3)),
            Some((Pocketed::Frag, 2)),
            Some((Pocketed::Smoke, 1)),
            None,
            None,
            None,
        ])
    }

    #[test]
    fn the_throw_key_takes_the_first_pocket_with_a_grenade() {
        let mut p = pockets();
        assert_eq!(p.throw(key::GRENADE), Some(Pocketed::Frag));
        assert_eq!(p.throw(key::GRENADE), Some(Pocketed::Frag));
        // The frags are spent: the smoke is the first grenade left.
        assert_eq!(p.throw(key::GRENADE), Some(Pocketed::Smoke));
        assert_eq!(p.throw(key::GRENADE), None);
    }

    /// [smoke] The quick-use key of the smoke is its pocket's rank among the pockets the kit filled: quick 3 behind
    /// the medkit and the frags, still quick 3 once the frags are spent (the client counts the items present), none
    /// once the smoke is thrown.
    #[test]
    fn the_smoke_key_is_the_rank_of_its_pocket_among_those_filled() {
        let mut p = pockets();
        assert_eq!(p.smoke_key(), Some(key::QUICK[2]));
        p.throw(key::GRENADE);
        p.throw(key::GRENADE);
        assert_eq!(p.smoke_key(), Some(key::QUICK[2]));
        // (The list's own numbering, the units left, reads quick 2 for it now: `quick_rules_differ` counts that.)
        assert!(p.quick_rules_differ(key::QUICK[2]));
        let mut q = pockets();
        assert_eq!(q.throw(q.smoke_key().unwrap()), Some(Pocketed::Smoke));
        assert_eq!(q.smoke_key(), None);
        let none = Pockets::new([Some((Pocketed::Other, 3)), Some((Pocketed::Frag, 2)), None, None, None, None]);
        assert_eq!(none.smoke_key(), None);
    }

    #[test]
    fn a_quick_key_throws_only_if_its_slot_is_a_grenade() {
        let mut p = pockets();
        // Quick 1 is the medkit's pocket, quick 2 the frags', quick 3 the smoke's, 4 nothing.
        assert_eq!(p.throw(key::QUICK[0]), None);
        assert_eq!(p.throw(key::QUICK[1]), Some(Pocketed::Frag));
        assert_eq!(p.throw(key::QUICK[2]), Some(Pocketed::Smoke));
        assert_eq!(p.throw(key::QUICK[3]), None);
        // The smoke is spent: it no longer counts, quick 3 is nothing now, and the frag is still quick 2.
        assert_eq!(p.throw(key::QUICK[2]), None);
        assert_eq!(p.throw(key::QUICK[1]), Some(Pocketed::Frag));
        // Both frags thrown: the next pocket moves up, quick 2 is nothing.
        assert_eq!(p.throw(key::QUICK[1]), None);
    }

    #[test]
    fn spent_pockets_keep_their_quick_number_and_a_new_life_fills_them() {
        let mut p = Pockets::new([
            Some((Pocketed::Frag, 1)),
            Some((Pocketed::Smoke, 1)),
            None,
            None,
            None,
            None,
        ]);
        assert_eq!(p.throw(key::QUICK[0]), Some(Pocketed::Frag));
        // The frag is gone: its pocket is still quick 1 and throws nothing; the smoke is still quick 2.
        assert_eq!(p.throw(key::QUICK[0]), None);
        assert_eq!(p.throw(key::QUICK[1]), Some(Pocketed::Smoke));
        assert_eq!(p.throw(key::GRENADE), None);
        p.refill();
        assert_eq!(p.throw(key::GRENADE), Some(Pocketed::Frag));
    }

    /// A floor at 0, 200 m a side: the map's bullet mesh for the launch.
    fn floor_world() -> Arc<World> {
        floor_world_at(0.0)
    }

    /// A floor at `y`, 1000 m a side.
    fn floor_world_at(y: f32) -> Arc<World> {
        let (a, b) = (Vec3::new(-500.0, y, -500.0), Vec3::new(500.0, y, -500.0));
        let (c, d) = (Vec3::new(500.0, y, 500.0), Vec3::new(-500.0, y, 500.0));
        Arc::new(World {
            map: mapdata::MapData::default(),
            grid: Arc::new(mapdata::WalkGrid::build(
                &[],
                [0.0, 0.0, 1.0, 1.0],
                0.25,
                mapdata::Body::default(),
            )),
            sight: Arc::new(mapdata::RayTree::from_corners(vec![[a, b, c], [a, c, d]])),
        })
    }

    fn fix(time: u32, inserted: u32) -> Fix {
        Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            time,
            alive: true,
            inserted,
            feet: Some(Vec3::ZERO),
            yaw: 0.0,
            pitch: 0.0,
            keys: 0,
            speed: Some(0.0),
        }
    }

    /// `(0, bot)` and `(1, human)` standing at the origin facing +z, placed by a world at 500 ms.
    fn stand(pockets: Option<Pockets>) -> Tracker {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(crate::v026g::bots::objective::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
        for place in 0..2 {
            tracker.entered(place, true);
            tracker.fixed(place, fix(500, 10), Some(1.0), &kin, None);
        }
        tracker.set_throws(vec![Throws::GrenadeKeyIsFrag, pockets.map_or(Throws::Unknown, |p| Throws::Human(p.into()))]);
        tracker
    }

    fn press(tracker: &mut Tracker, place: Place, time: u32, keys: u32) {
        tracker.input(place, time, keys, (0.0, 0.0), 0.0, &Kinematics::default(), None);
    }

    #[test]
    fn a_bots_throw_key_is_listed_and_lands_where_the_arc_puts_it_at_the_launch() {
        let world = floor_world();
        let mut tracker = stand(None);
        press(&mut tracker, 0, 1_000, key::GRENADE);
        press(&mut tracker, 0, 1_050, 0);
        let listed = tracker.live_grenades().to_vec();
        assert_eq!(listed.len(), 1);
        assert_eq!((listed[0].by, listed[0].side, listed[0].press), (0, Side::FIRST, 1_000));
        assert_eq!(listed[0].phase, Phase::Pressed { keys: key::GRENADE, release: Some(1_050) });
        assert_eq!(listed[0].blast_at(), 5_000);
        // Let go at 1050, before the pull-pin's end: the launch is press + 400 + 500. Before it, still in the hand.
        tracker.launch_grenades(1_899, Some(&*world));
        assert!(matches!(tracker.live_grenades()[0].phase, Phase::Pressed { .. }));
        // At it: a level view from the release point, 1.73 m over the floor and 0.21 m right, comes down about 10 m
        // ahead and rolls on.
        tracker.launch_grenades(1_900, Some(&*world));
        let Phase::Flying { launched, lands, rest } = tracker.live_grenades()[0].phase else {
            panic!("launched: {:?}", tracker.live_grenades());
        };
        assert_eq!(launched, 1_900);
        assert!((2_100..2_700).contains(&lands), "{lands}");
        assert!((0.1..0.35).contains(&rest.x) && (9.0..13.0).contains(&rest.z), "{rest:?}");
        assert_eq!(tracker.throw_counts().launched, 1);
        // The view carries it until a moment past the blast.
        let clock = Clock::running(3_000, 600.0, 900.0);
        assert_eq!(tracker.view(&clock, &Kinematics::default(), Some(&*world)).grenades.len(), 1);
        tracker.launch_grenades(5_301, Some(&*world));
        assert!(tracker.live_grenades().is_empty());
        // And it has gone off where it came to rest, for whoever listens for that.
        let went_off = tracker.view(&clock, &Kinematics::default(), Some(&*world)).blasts;
        assert_eq!(went_off[..], [crate::v026g::bots::view::Blast { at: rest, time: 5_000, by: Some(0) }]);
    }

    /// [read 2026-11-15] A thrower dead with the pin out: his grenade stays listed and goes off on time where his body
    /// was last placed ([`Phase::InDeadHand`]); with no map a live thrower's stays in the hand.
    #[test]
    fn a_thrower_dead_with_the_pin_out_keeps_it_in_his_hand_and_no_map_leaves_it_in_the_hand() {
        let world = floor_world();
        let mut tracker = stand(None);
        press(&mut tracker, 0, 1_000, key::GRENADE);
        tracker.launch_grenades(2_200, None);
        assert_eq!(tracker.live_grenades().len(), 1, "no map: not placed, not dropped");
        let dead = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            alive: false,
            feet: None,
            speed: None,
            ..fix(1_500, 10)
        };
        tracker.fixed(0, dead, Some(0.0), &Kinematics::default(), None);
        tracker.launch_grenades(2_200, Some(&*world));
        let listed = tracker.live_grenades().to_vec();
        assert_eq!(listed.len(), 1, "kept: it goes off in his hand");
        let Phase::InDeadHand { died, at } = listed[0].phase else { panic!("{:?}", listed[0].phase) };
        assert_eq!(died, 2_200);
        assert!(at.distance_xz(Vec3::ZERO) < 50.0, "{at:?}");
        assert_eq!(listed[0].blast_at(), 1_000 + listed[0].grenade.fuse_ms());
        assert_eq!(tracker.throw_counts().died_throwing, 1);
        tracker.launch_grenades(1_000 + listed[0].grenade.fuse_ms() + SPENT_MS + 50, Some(&*world));
        assert!(tracker.live_grenades().is_empty(), "spent");
    }

    /// A thrower who died with the pin out and came back between two worlds: the frag and the smoke stay where the life that
    /// held them fell; neither is thrown from his new spawn.
    #[test]
    fn a_thrower_who_came_back_between_two_worlds_left_it_in_his_dead_hand() {
        use crate::v026g::bots::smoke::Placed;
        let world = floor_world();
        let mut tracker = stand(Some(Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None])));
        for place in 0..2 {
            press(&mut tracker, place, 1_000, key::GRENADE);
            let back = Fix { feet: Some(Vec3::new(30.0, 0.0, 30.0)), ..fix(2_000, 1_900) };
            tracker.fixed(place, back, Some(1.0), &Kinematics::default(), None);
            press(&mut tracker, place, 2_050, 0);
        }
        tracker.launch_grenades(2_100, Some(&*world));
        let Phase::InDeadHand { at, .. } = tracker.live_grenades()[0].phase else { panic!("{:?}", tracker.live_grenades()) };
        assert!(at.distance_xz(Vec3::ZERO) < 1.0, "{at:?}");
        let clouds = tracker.clouds();
        assert_eq!((clouds.len(), clouds[0].placed), (1, Placed::DeadHand));
        assert!(clouds[0].centre.distance_xz(Vec3::ZERO) < 1.0, "{:?}", clouds[0].centre);
    }

    #[test]
    fn a_humans_quick_keys_list_a_frag_once_a_throw_and_leave_smokes_and_medkits_out() {
        let pockets = Pockets::new([
            Some((Pocketed::Other, 1)),
            Some((Pocketed::Frag, 2)),
            Some((Pocketed::Smoke, 1)),
            None,
            None,
            None,
        ]);
        let mut tracker = stand(Some(pockets));
        // (time, keys): the medkit, a frag, the same key again at once (its release acts too), a frag later.
        for (time, keys) in [
            (1_000, key::QUICK[0]),
            (1_100, 0),
            (2_000, key::QUICK[1]),
            (2_100, 0),
            (2_500, key::QUICK[1]),
            (2_600, 0),
            (4_000, key::QUICK[1]),
            (4_100, 0),
        ] {
            press(&mut tracker, 1, time, keys);
        }
        let presses: Vec<u32> = tracker.live_grenades().iter().map(|g| g.press).collect();
        assert_eq!(presses, [2_000, 4_000]);
        assert!(tracker.live_grenades().iter().all(|g| g.by == 1 && g.side == Side::SECOND));
        // The frags are spent: their pocket is still quick 2 and throws nothing, the smoke stays quick 3.
        press(&mut tracker, 1, 6_000, key::QUICK[1]);
        assert_eq!(tracker.live_grenades().len(), 2);
        press(&mut tracker, 1, 6_100, 0);
        press(&mut tracker, 1, 8_000, key::QUICK[2]);
        let counts = tracker.throw_counts();
        assert_eq!((counts.frag, counts.smoke, counts.no_pockets), (2, 1, 0));
    }

    /// [read 2026-11-15] A smoke thrower dead with the pin out: the cloud pours in his hand, where his body fell, at the
    /// press and the fuse ([`Placed::DeadHand`]), not dropped.
    #[test]
    fn a_smoke_in_a_dead_hand_pours_there() {
        use crate::v026g::bots::smoke::{MatchMs, Placed, SmokeGrenade};
        let world = floor_world();
        let pockets = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
        let mut tracker = stand(Some(pockets));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        let dead = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            alive: false,
            feet: None,
            speed: None,
            ..fix(1_200, 10)
        };
        tracker.fixed(1, dead, Some(0.0), &Kinematics::default(), None);
        tracker.launch_grenades(1_250, Some(&*world));
        let clouds = tracker.clouds().to_vec();
        assert_eq!(clouds.len(), 1, "poured in the dead hand");
        assert_eq!((clouds[0].by, clouds[0].placed, clouds[0].thrown), (1, Placed::DeadHand, MatchMs(1_000)));
        assert_eq!(clouds[0].pours, MatchMs(1_000 + SmokeGrenade::of_game_data().cloud.fuse_ms));
        assert!(clouds[0].centre.distance_xz(Vec3::ZERO) < 1.0, "{:?}", clouds[0].centre);
        assert_eq!(tracker.smoke_columns().map(|c| c.dropped), [0, 0]);
    }

    #[test]
    fn a_humans_smoke_key_becomes_a_cloud_where_the_arc_rests_it_and_the_view_carries_it() {
        use crate::v026g::bots::smoke::{MatchMs, SmokeGrenade};
        let world = floor_world();
        let pockets = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
        let mut tracker = stand(Some(pockets));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        assert!(tracker.live_grenades().is_empty(), "no frag listed");
        assert!(tracker.clouds().is_empty(), "in the hand");
        tracker.launch_grenades(2_100, Some(&*world));
        let clouds = tracker.clouds().to_vec();
        assert_eq!(clouds.len(), 1);
        let cloud = clouds[0];
        assert_eq!((cloud.by, cloud.side, cloud.thrown), (1, Side::SECOND, MatchMs(1_000)));
        // The fuse from the press (the game data's, else the RDG-M's 4 s), the rest 9-13 m ahead as a frag's, on the
        // line of the release point (`arc::RELEASE_RIGHT_M` to the thrower's right).
        let smoke = SmokeGrenade::of_game_data();
        assert_eq!(cloud.pours, MatchMs(1_000 + smoke.cloud.fuse_ms));
        assert!(
            (cloud.centre.x - crate::v026g::bots::arc::RELEASE_RIGHT_M).abs() < 0.1 && (9.0..13.0).contains(&cloud.centre.z),
            "{cloud:?}"
        );
        let counts = tracker.smoke_columns();
        assert_eq!((counts.map(|c| c.thrown), counts.map(|c| c.clouds), counts.map(|c| c.dropped)), ([0, 1], [0, 1], [0, 0]));
        let clock = Clock::running(6_000, 600.0, 900.0);
        assert_eq!(tracker.view(&clock, &Kinematics::default(), Some(&*world)).smoke.all(), &clouds[..]);
        // Gone at its end.
        tracker.launch_grenades(cloud.ends().0, Some(&*world));
        assert!(tracker.clouds().is_empty());
    }

    #[test]
    fn a_world_that_shows_the_smoke_grenade_at_rest_puts_its_cloud_where_the_grenade_is() {
        use crate::v026g::bots::smoke::Placed;
        use survarium::v026g::match_msgs::grenades::{BlastMs, GrenadeBody, GrenadeId, Motion, Velocity, WorldPoint};
        let world = floor_world();
        let pockets = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
        let mut tracker = stand(Some(pockets));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        tracker.launch_grenades(2_100, Some(&*world));
        let predicted = tracker.clouds()[0];
        assert_eq!(predicted.placed, Placed::Arc);
        let body = |blast, id, at: [f32; 3], motion| GrenadeBody {
            blast: BlastMs(blast),
            id: GrenadeId(id),
            place: WorldPoint(at),
            motion,
        };
        // Another grenade's blast (2 s later, past [`LATE_BLAST_MS`]): not this cloud.
        tracker.grenade_bodies(&[body(predicted.pours.0 + 2_000, 8, [3.0, 0.4, 20.0], Motion::Resting)], Some(&*world), 4_000);
        assert_eq!(tracker.clouds()[0], predicted);
        // At rest, on the 50 ms grid 50 ms after the press's fuse, 0.4 m over the floor 6 m off the arc's rest.
        let seen = [predicted.centre.x + 6.0, 0.4, predicted.centre.z];
        tracker.grenade_bodies(&[body(predicted.pours.0 + 50, 7, seen, Motion::Resting)], Some(&*world), 4_000);
        let cloud = tracker.clouds()[0];
        assert_eq!(cloud.placed, Placed::Seen { world_ms: 4_000, id: GrenadeId(7) });
        assert_eq!(cloud.pours.0, predicted.pours.0 + 50, "the world's blast is the pour time");
        assert!((cloud.centre.x - seen[0]).abs() < 1e-4 && cloud.centre.y.abs() < 1e-3, "{cloud:?}");
        let counts = tracker.smoke_columns();
        assert_eq!((counts.map(|c| c.bodies_seen), counts.map(|c| c.moved_dm)), ([0, 1], [0, 60]));
        assert!(tracker.take_notes().iter().any(|n| n.contains("put on its grenade 7 at rest")));
        // A later sighting of the same body (it rolled on 1.5 m) follows it by its id; the arc's error is not counted again.
        let rolled = [seen[0] + 1.5, 0.4, seen[2]];
        tracker.grenade_bodies(&[body(predicted.pours.0 + 50, 7, rolled, Motion::Resting)], Some(&*world), 5_000);
        assert!((tracker.clouds()[0].centre.x - rolled[0]).abs() < 1e-4);
        assert_eq!(tracker.smoke_columns().map(|c| c.moved_dm), [0, 60]);
        // A moving sighting after one at rest does not move it (a body at rest is where it goes off).
        let kicked = Motion::Moving(Velocity([5.0, 0.0, 0.0]));
        tracker.grenade_bodies(&[body(predicted.pours.0 + 50, 7, [rolled[0] + 3.0, 0.4, seen[2]], kicked)], Some(&*world), 5_100);
        assert!((tracker.clouds()[0].centre.x - rolled[0]).abs() < 1e-4);
        assert_eq!(tracker.smoke_columns().map(|c| c.last_seen), [0, 0]);
    }

    /// `tracker` ([`stand`]'s, of two places) with the places up to `last` too, of `side`: a cloud's thrower is a place of the match,
    /// and its counts are kept there.
    fn with_places_to(tracker: &mut Tracker, last: Place, side: Side) {
        for _ in 2..=last {
            tracker.push_place(side);
        }
    }

    /// [smoke.bodies] A cloud the arc placed for `by` (team `team`) at `centre`, pouring at `pours` (thrown a 4 s fuse
    /// before), as the tracker held it live.
    fn arc_cloud(by: Place, team: u8, centre: [f32; 3], pours: u32) -> crate::v026g::bots::smoke::Cloud {
        use crate::v026g::bots::smoke::{Cloud, MatchMs, Placed, SmokeGrenade};
        Cloud {
            by,
            side: Side::of_byte(team),
            placed: Placed::Arc,
            centre: Vec3::from_array(centre),
            thrown: MatchMs(pours - 4_000),
            pours: MatchMs(pours),
            shape: SmokeGrenade::of_game_data().cloud,
        }
    }

    /// [smoke.bodies] A world's grenade body as `match_msgs::grenades::find` parses it: at rest under
    /// [`RESTING_MPS`](survarium::v026g::match_msgs::grenades::RESTING_MPS), else moving with `velocity`.
    fn grenade_body(
        blast: u32,
        id: u32,
        at: [f32; 3],
        velocity: [f32; 3],
    ) -> survarium::v026g::match_msgs::grenades::GrenadeBody {
        use survarium::v026g::match_msgs::grenades::{BlastMs, GrenadeBody, GrenadeId, Motion, RESTING_MPS, Velocity, WorldPoint};
        let velocity = Velocity(velocity);
        GrenadeBody {
            blast: BlastMs(blast),
            id: GrenadeId(id),
            place: WorldPoint(at),
            motion: if velocity.speed() < RESTING_MPS { Motion::Resting } else { Motion::Moving(velocity) },
        }
    }

    /// [smoke.bodies] Live 647e3b91: bot 5's grenade 10 was seen once, at 56,650 ms, rolling at 1.5 m/s with its blast
    /// at 58,000; the server kept the cloud on the arc's rest at (2.2, 20.7, 124.1), 16.7 m from the grenade, and bot 6
    /// killed bots 13, 5 and 15 through 5.3 / 3.0 / 9.4 m of the real cloud (62,650-81,700 ms). The sighting (2.0 m of
    /// reach in the 1,350 ms left) is flown on to the blast over the floor under it, and the cloud put there.
    #[test]
    fn a_smoke_grenade_seen_only_rolling_puts_its_cloud_where_it_goes_off() {
        use crate::v026g::bots::smoke::{MatchMs, Placed};
        use survarium::v026g::match_msgs::grenades::GrenadeId;
        let floor = 16.387 - super::super::arc::RADIUS_M;
        let world = floor_world_at(floor);
        let mut tracker = stand(None);
        with_places_to(&mut tracker, 5, Side::FIRST);
        let arc_rest = Vec3::new(2.2, 20.7, 124.1);
        tracker.add_cloud(arc_cloud(5, 0, arc_rest.to_array(), 58_000));
        let seen = [2.541, 16.387, 108.001];
        tracker.grenade_bodies(&[grenade_body(58_000, 10, seen, [-0.294, 0.404, -1.413])], Some(&*world), 56_650);
        let cloud = tracker.clouds()[0];
        assert_eq!(cloud.placed, Placed::LastSeen { world_ms: 56_650, id: GrenadeId(10) });
        assert!(cloud.centre.distance_xz(Vec3::from_array(seen)) <= 2.1, "within its reach: {cloud:?}");
        assert!((cloud.centre.y - floor).abs() < 1e-3, "on the floor: {cloud:?}");
        assert!((cloud.centre - arc_rest).length() > 14.0, "{cloud:?}");
        assert_eq!(cloud.pours, MatchMs(58_000));
        let counts = tracker.smoke_columns();
        assert_eq!((counts.map(|c| c.last_seen), counts.map(|c| c.bodies_seen), counts.map(|c| c.late_paired)), ([1, 0], [0, 0], [0, 0]));
        let notes = tracker.take_notes();
        assert!(
            notes.iter().any(|n| n.contains("put on its grenade 10 last seen moving at 1.5 m/s")
                && n.contains("1350 ms before its blast: flown on to")),
            "{notes:?}"
        );
        // The blast takes the body out of the next world: the cloud stays where it was put.
        tracker.launch_grenades(58_000, Some(&*world));
        assert_eq!(tracker.clouds()[0].centre, cloud.centre);
    }

    /// [smoke.bodies] Live 5f410e1f: bot 2's grenade 5138 (blast 436,350 ms) in three worlds: flying at 16.5 m/s
    /// (433,800), then rolling at 1.1 m/s (434,800, 435,800), never at rest; the server's cloud stayed on the arc's rest
    /// at (4.9, 4.1, -32.9), 11.9 m from the last sighting. The flight is flown on (down to the floor ahead, within a metre
    /// of where the next worlds saw it); a slow roller goes off where it was seen; the latest sighting wins.
    #[test]
    fn a_flying_sighting_is_flown_on_and_a_slow_roller_goes_off_where_it_was_seen() {
        use crate::v026g::bots::smoke::Placed;
        use survarium::v026g::match_msgs::grenades::GrenadeId;
        let world = floor_world_at(1.128 - super::super::arc::RADIUS_M);
        let mut tracker = stand(None);
        with_places_to(&mut tracker, 2, Side::SECOND);
        let arc_rest = Vec3::new(4.9, 4.1, -32.9);
        tracker.add_cloud(arc_cloud(2, 1, arc_rest.to_array(), 436_350));
        let blast = 436_350;
        tracker.grenade_bodies(&[grenade_body(blast, 5138, [5.160, 6.160, -29.917], [-1.922, -1.314, -16.364])], Some(&*world), 433_800);
        let flown = tracker.clouds()[0];
        assert!(flown.centre.distance_xz(Vec3::new(3.545, 0.0, -44.040)) < 1.0, "{flown:?}");
        assert!(tracker.take_notes().iter().any(|n| n.contains("flown on to")));
        // 1,550 ms left at 1.1 m/s: 1.7 m at most, so where it was seen.
        tracker.grenade_bodies(&[grenade_body(blast, 5138, [3.545, 1.328, -44.040], [0.285, -0.058, -1.078])], Some(&*world), 434_800);
        assert!(tracker.clouds()[0].centre.distance_xz(Vec3::new(3.545, 0.0, -44.040)) < 1e-3);
        tracker.grenade_bodies(&[grenade_body(blast, 5138, [4.151, 1.128, -44.770], [0.699, -0.223, -0.759])], Some(&*world), 435_800);
        let cloud = tracker.clouds()[0];
        assert_eq!(cloud.placed, Placed::LastSeen { world_ms: 435_800, id: GrenadeId(5138) });
        assert!(cloud.centre.distance_xz(Vec3::new(4.151, 0.0, -44.770)) < 1e-3, "{cloud:?}");
        assert!((cloud.centre - arc_rest).length() > 11.0, "{cloud:?}");
        let counts = tracker.smoke_columns();
        assert_eq!((counts.map(|c| c.last_seen), counts.map(|c| c.last_rested)), ([0, 1], [0, 0]), "one cloud, placed once from the arc");
    }

    /// [smoke.bodies] Live 58a6ff4d: the server took the human's smoke press at 247,300 ms (pour time 251,300); his
    /// grenade 1152 went off at 252,400, 1,100 ms later, outside the 100 ms window, so the cloud stayed on the arc's rest
    /// at (22.5, 17.1, 65.7), 12.4 m from the grenade, and bots 10 and 2 fired 61 ticks at him inside his own real cloud
    /// (257,550-262,900 ms, 3 hits). Its body pairs by its later blast: the cloud goes where the grenade lay, the body's
    /// blast its pour time, and holds the human where he stood.
    #[test]
    fn a_humans_smoke_grenade_with_a_blast_after_the_predicted_pour_pairs_by_its_body() {
        use crate::v026g::bots::smoke::{MatchMs, Placed};
        use survarium::v026g::match_msgs::grenades::GrenadeId;
        let world = floor_world_at(15.571 - super::super::arc::RADIUS_M);
        let mut tracker = stand(None);
        let arc_rest = Vec3::new(22.5, 17.1, 65.7);
        // The human (live place 0) is place 1 here.
        tracker.add_cloud(arc_cloud(1, 1, arc_rest.to_array(), 251_300));
        let blast = 252_400;
        // At rest in the world at 251,250 (0.45 m/s), 1,150 ms before its blast: paired by the later blast.
        tracker.grenade_bodies(&[grenade_body(blast, 1152, [22.820, 15.599, 53.780], [-0.112, -0.017, -0.438])], Some(&*world), 251_250);
        let cloud = tracker.clouds()[0];
        assert_eq!(cloud.placed, Placed::Seen { world_ms: 251_250, id: GrenadeId(1152) });
        assert_eq!(cloud.pours, MatchMs(blast));
        let notes = tracker.take_notes();
        assert!(
            notes.iter().any(|n| n.contains("put on its grenade 1152 at rest at (22.8, 15.6, 53.8)")
                && n.ends_with("; paired by the body (blast 1100 ms after the predicted pour at 251300 ms)")),
            "{notes:?}"
        );
        // At rest in the next world too: it follows by its id.
        tracker.grenade_bodies(&[grenade_body(blast, 1152, [22.665, 15.571, 53.281], [-0.203, -0.070, -0.567])], Some(&*world), 252_250);
        let cloud = tracker.clouds()[0];
        assert_eq!(cloud.placed, Placed::Seen { world_ms: 252_250, id: GrenadeId(1152) });
        assert!(cloud.centre.distance_xz(Vec3::new(22.665, 0.0, 53.281)) < 1e-3, "{cloud:?}");
        let counts = tracker.smoke_columns();
        assert_eq!((counts.map(|c| c.late_paired), counts.map(|c| c.bodies_seen), counts.map(|c| c.last_seen)), ([0, 1], [0, 1], [0, 0]));
        // The human at (16.2, 15.5, 52.6) when bot 10 fired: inside the cloud now, 14.5 m from the arc's centre.
        let chest = Vec3::new(16.2, 15.5 + 1.3, 52.6);
        assert!(cloud.holds(chest, MatchMs(257_550)));
        assert!(!arc_cloud(1, 1, arc_rest.to_array(), 251_300).holds(chest, MatchMs(257_550)));
    }

    /// [smoke.bodies] The late pairing leaves a frag's body to the frag: a frag going off 1,000 ms after a smoke's
    /// predicted pour (inside [`LATE_BLAST_MS`](crate::v026g::bots::smoke::LATE_BLAST_MS)), its body at rest by the frag's
    /// predicted rest, moves no cloud.
    #[test]
    fn a_frag_going_off_after_a_smokes_predicted_pour_keeps_its_body() {
        use crate::v026g::bots::smoke::{BLAST_MATCH_MS, LATE_BLAST_MS};
        let world = floor_world();
        let pockets = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
        let mut tracker = stand(Some(pockets));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        press(&mut tracker, 0, 2_000, key::GRENADE);
        press(&mut tracker, 0, 2_050, 0);
        tracker.launch_grenades(3_000, Some(&*world));
        let cloud = tracker.clouds()[0];
        let frag = tracker.live_grenades()[0];
        let Phase::Flying { rest, .. } = frag.phase else {
            panic!("{frag:?}");
        };
        let late = frag.blast_at() - cloud.pours.0;
        assert!(late > BLAST_MATCH_MS && late <= LATE_BLAST_MS, "{late}");
        tracker.grenade_bodies(&[grenade_body(frag.blast_at(), 9, [rest.x + 0.3, 0.05, rest.z], [0.0; 3])], Some(&*world), 5_500);
        assert_eq!(tracker.clouds()[0], cloud);
    }

    /// [smoke.bodies] Two clouds going off together: a body seen in flight is the one whose throw's path (from the release
    /// point to the predicted rest) it is on, though the other cloud's predicted rest is nearer it.
    #[test]
    fn a_body_in_flight_pairs_with_the_cloud_whose_throw_it_is_on() {
        use crate::v026g::bots::smoke::Placed;
        let world = floor_world();
        let mut tracker = stand(None);
        tracker.add_thrown_cloud(arc_cloud(0, 0, [6.0, 0.0, 16.0], 5_000), 1_900, Vec3::new(0.0, 1.7, 0.0));
        tracker.add_thrown_cloud(arc_cloud(1, 1, [0.0, 0.0, 14.0], 5_050), 1_900, Vec3::new(20.0, 1.7, 10.0));
        // A fifth of the way along the second throw: 11.3 m from the first's predicted rest, 16.3 m from its own.
        tracker.grenade_bodies(&[grenade_body(5_050, 3, [16.0, 3.0, 10.8], [-15.0, 2.0, 3.0])], Some(&*world), 2_300);
        assert_eq!(tracker.clouds()[0].placed, Placed::Arc);
        assert!(matches!(tracker.clouds()[1].placed, Placed::LastSeen { .. }), "{:?}", tracker.clouds());
    }

    /// [smoke.bodies] Bot 0 throws a smoke with its quick-use key at `press`, let go at once; the tracker launches it.
    fn bot_smoke(press_ms: u32, world: &World) -> Tracker {
        let smoke = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
        let mut tracker = stand_pockets(Some(smoke), None);
        let quick = tracker.smoke_key(0).expect("a smoke pocket");
        press(&mut tracker, 0, press_ms, quick);
        press(&mut tracker, 0, press_ms + 50, 0);
        tracker.launch_grenades(press_ms + super::super::arc::TAP_LAUNCH_MS, Some(world));
        assert_eq!(tracker.clouds().len(), 1, "launched");
        tracker
    }

    /// [smoke.bodies] Live 70351f98: bot 15 pressed its smoke key at 37,850 ms and was dead in the next world (38,600);
    /// no world showed its grenade, yet the cloud the server launched stayed on the arc at (32.1, 5.2, 9.8), 6.5 m from
    /// the dead body, for 26 s, behind 111 "lost to smoke" notes (six of them hiding the human from bots 2 and 12).
    /// The worlds of its flight show no body: the cloud is dropped at its pour time, not before.
    #[test]
    fn a_thrown_cloud_whose_grenade_no_world_shows_is_dropped_at_its_blast() {
        use super::super::view::WorldFacts;
        let world = floor_world();
        let mut tracker = bot_smoke(37_850, &world);
        let pours = tracker.clouds()[0].pours.0;
        let dead = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            alive: false,
            feet: None,
            speed: None,
            ..fix(38_600, 10)
        };
        tracker.fixed(0, dead, Some(0.0), &Kinematics::default(), None);
        for time in [38_600, 39_600, 40_600, 41_600] {
            tracker.facts(WorldFacts { time, ..WorldFacts::default() });
        }
        // Another grenade's body in one of them: the worlds carry the grenades.
        tracker.grenade_bodies(&[grenade_body(44_000, 77, [30.0, 0.05, 30.0], [0.0; 3])], Some(&*world), 40_600);
        tracker.launch_grenades(pours - 50, Some(&*world));
        assert_eq!(tracker.clouds().len(), 1, "until its blast, as predicted");
        tracker.take_notes();
        tracker.launch_grenades(pours, Some(&*world));
        assert!(tracker.clouds().is_empty(), "{:?}", tracker.clouds());
        assert_eq!(tracker.smoke_columns().map(|c| c.no_grenade), [1, 0]);
        let notes = tracker.take_notes();
        let expected = format!("dropped at its blast at {pours} ms: no grenade in any world (3 worlds since the launch at 38750 ms; thrower dead");
        assert!(notes.iter().any(|n| n.starts_with("smoke cloud by player 0 (team 0)") && n.contains(&expected)), "{notes:?}");
    }

    /// [smoke.bodies] A cloud stays when one world of its flight showed its grenade, and when no world of the match showed
    /// any grenade (the bench's worlds carry none), or when too few worlds of its flight were read.
    #[test]
    fn a_cloud_stays_when_its_grenade_was_seen_or_the_worlds_carry_no_grenades() {
        use super::super::view::WorldFacts;
        let world = floor_world();
        for (case, worlds) in [("seen", 3), ("no grenades in the worlds", 3), ("one world read", 1)] {
            let mut tracker = bot_smoke(37_850, &world);
            let cloud = tracker.clouds()[0];
            for time in [38_800, 39_800, 40_800].into_iter().take(worlds) {
                tracker.facts(WorldFacts { time, ..WorldFacts::default() });
            }
            match case {
                "seen" => tracker.grenade_bodies(
                    &[grenade_body(cloud.pours.0, 50, [cloud.centre.x, 0.05, cloud.centre.z + 3.0], [0.0, 0.0, 1.0])],
                    Some(&*world),
                    39_800,
                ),
                "one world read" => {
                    tracker.grenade_bodies(&[grenade_body(44_000, 77, [30.0, 0.05, 30.0], [0.0; 3])], Some(&*world), 38_800)
                }
                _ => {}
            }
            tracker.launch_grenades(cloud.pours.0 + 1_000, Some(&*world));
            assert_eq!(tracker.clouds().len(), 1, "{case}");
            assert_eq!(tracker.smoke_columns().map(|c| c.no_grenade), [0, 0], "{case}");
        }
    }


    /// [smoke.bodies] A human's smoke (place 1) and a bot's frag (place 0) going off 50 ms apart, thrown from one spot along
    /// one line, both grenades seen only in flight: a body in flight is not told from the frag, so neither moves the cloud,
    /// and the cloud is not dropped at its blast for want of a body (the worlds showed bodies in its window).
    #[test]
    fn a_smoke_and_a_frag_going_off_together_seen_only_in_flight_leave_the_cloud_as_predicted() {
        use super::super::view::WorldFacts;
        let world = floor_world();
        let pockets = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
        let mut tracker = stand(Some(pockets));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 0, 1_050, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        press(&mut tracker, 0, 1_100, 0);
        tracker.launch_grenades(2_000, Some(&*world));
        let cloud = tracker.clouds()[0];
        let frag_blast = tracker.live_grenades()[0].blast_at();
        assert_eq!(frag_blast, cloud.pours.0 + 50);
        for time in [2_400, 3_400, 4_400] {
            tracker.facts(WorldFacts { time, ..WorldFacts::default() });
            let z = (time - 1_900) as f32 * 0.004;
            let smoke = grenade_body(cloud.pours.0, 21, [0.2, 1.0, z], [0.0, 0.0, 6.0]);
            let frag = grenade_body(frag_blast, 22, [0.2, 1.0, z + 0.5], [0.0, 0.0, 6.0]);
            tracker.grenade_bodies(&[frag, smoke], Some(&*world), time);
        }
        assert_eq!(tracker.clouds()[0], cloud, "a body in flight is not told from the frag");
        tracker.launch_grenades(cloud.pours.0, Some(&*world));
        assert_eq!(tracker.clouds().len(), 1, "not dropped: the worlds showed bodies in its window");
        assert_eq!(tracker.smoke_columns().map(|c| c.no_grenade), [0, 0]);
    }

    /// [smoke.bodies] SM2 through the tracker's own launch record: a human's smoke whose grenade goes off 1,100 ms after the
    /// predicted pour pairs late by its body at rest and is not dropped; a human's smoke whose grenade no world showed from
    /// 1.5 s after the server's launch (his launch can come that much later) to the predicted pour is dropped.
    #[test]
    fn a_humans_late_smoke_pairs_through_its_launch_record_and_his_phantom_is_dropped() {
        use super::super::view::WorldFacts;
        use crate::v026g::bots::smoke::{MatchMs, Placed};
        use survarium::v026g::match_msgs::grenades::GrenadeId;
        let world = floor_world();
        for seen in [true, false] {
            let pockets = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
            let mut tracker = stand(Some(pockets));
            press(&mut tracker, 1, 1_000, key::GRENADE);
            press(&mut tracker, 1, 1_050, 0);
            tracker.launch_grenades(1_900, Some(&*world));
            let cloud = tracker.clouds()[0];
            let late_blast = cloud.pours.0 + 1_100;
            for time in [2_500, 3_500, 4_500] {
                tracker.facts(WorldFacts { time, ..WorldFacts::default() });
                // Another grenade, far from any window: the worlds carry the grenades.
                let mut bodies = vec![grenade_body(cloud.pours.0 + 3_000, 77, [40.0, 0.05, 40.0], [0.0; 3])];
                if seen && time == 4_500 {
                    bodies.push(grenade_body(late_blast, 31, [cloud.centre.x + 5.0, 0.05, cloud.centre.z], [0.0; 3]));
                }
                tracker.grenade_bodies(&bodies, Some(&*world), time);
            }
            tracker.launch_grenades(cloud.pours.0, Some(&*world));
            let counts = tracker.smoke_columns();
            if seen {
                let placed = tracker.clouds()[0];
                assert_eq!((placed.placed, placed.pours), (Placed::Seen { world_ms: 4_500, id: GrenadeId(31) }, MatchMs(late_blast)));
                assert_eq!((counts.map(|c| c.late_paired), counts.map(|c| c.no_grenade)), ([0, 1], [0, 0]));
            } else {
                assert!(tracker.clouds().is_empty(), "{:?}", tracker.clouds());
                assert_eq!((counts.map(|c| c.late_paired), counts.map(|c| c.no_grenade)), ([0, 0], [0, 1]));
            }
        }
    }

    /// [smoke.bodies] A bot's press is the server's own input: a bot's cloud takes no body by the late window.
    #[test]
    fn a_bots_cloud_takes_no_late_body() {
        use crate::v026g::bots::smoke::Placed;
        let world = floor_world();
        let mut tracker = bot_smoke(1_000, &world);
        let cloud = tracker.clouds()[0];
        let late = grenade_body(cloud.pours.0 + 1_000, 41, [cloud.centre.x + 1.0, 0.05, cloud.centre.z], [0.0; 3]);
        tracker.grenade_bodies(&[late], Some(&*world), cloud.pours.0 + 500);
        assert_eq!(tracker.clouds()[0].placed, Placed::Arc);
    }

    /// [smoke.bodies] A human's frag can go off as late as his smoke: after its listing is spent (300 ms past its predicted
    /// blast), a body going off in the frag's late window and nearer its predicted rest still moves no cloud of his.
    #[test]
    fn a_humans_late_frag_keeps_its_body_after_its_listing_is_spent() {
        use crate::v026g::bots::smoke::Placed;
        let world = floor_world();
        let pockets = Pockets::new([Some((Pocketed::Smoke, 1)), Some((Pocketed::Frag, 1)), None, None, None, None]);
        let mut tracker = stand(Some(pockets));
        // The frag first, the smoke 1,300 ms later (past the throw keys' merge).
        press(&mut tracker, 1, 1_000, key::QUICK[1]);
        press(&mut tracker, 1, 1_050, 0);
        press(&mut tracker, 1, 2_300, key::QUICK[0]);
        press(&mut tracker, 1, 2_350, 0);
        tracker.launch_grenades(3_300, Some(&*world));
        let frag = tracker.live_grenades()[0];
        let Phase::Flying { rest, .. } = frag.phase else {
            panic!("{frag:?}");
        };
        // The smoke's prediction 4 m off the frag's line: the frag's body is nearer the frag's rest.
        let mut cloud = tracker.clouds()[0];
        cloud.centre.x += 4.0;
        tracker.clouds_mut_for_test()[0] = cloud;
        tracker.launch_grenades(frag.blast_at() + SPENT_MS + 600, Some(&*world));
        assert!(tracker.live_grenades().is_empty(), "the listing is spent");
        // Late for both: 1,450 ms after the frag's predicted blast, 150 ms after the smoke's predicted pour.
        let blast = frag.blast_at() + 1_450;
        assert_eq!(blast, cloud.pours.0 + 150);
        tracker.grenade_bodies(&[grenade_body(blast, 9, [rest.x + 0.3, 0.05, rest.z], [0.0; 3])], Some(&*world), blast - 300);
        assert_eq!(tracker.clouds()[0].placed, Placed::Arc);
    }

    /// [smoke.bodies] A human's frag going off 600 ms after its predicted blast, inside a bot's smoke's own 100 ms window,
    /// listed first in the world: it moves no cloud (every frag is checked over both windows), and the smoke's own body
    /// takes the cloud.
    #[test]
    fn a_humans_late_frag_in_a_bots_smoke_window_leaves_the_cloud_to_the_smoke() {
        use crate::v026g::bots::smoke::Placed;
        use survarium::v026g::match_msgs::grenades::GrenadeId;
        let world = floor_world();
        let smoke = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
        let frag = Pockets::new([Some((Pocketed::Frag, 1)), None, None, None, None, None]);
        let mut tracker = stand_pockets(Some(smoke), Some(frag.into()));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        let quick = tracker.smoke_key(0).expect("a smoke pocket");
        press(&mut tracker, 0, 1_600, quick);
        press(&mut tracker, 0, 1_650, 0);
        tracker.launch_grenades(2_500, Some(&*world));
        let listed = tracker.live_grenades()[0];
        let Phase::Flying { rest, .. } = listed.phase else {
            panic!("{listed:?}");
        };
        // The smoke's prediction 6 m off the frag's: each body lies by its own throw's rest.
        let mut cloud = tracker.clouds()[0];
        cloud.centre.x += 6.0;
        tracker.clouds_mut_for_test()[0] = cloud;
        let blast = listed.blast_at() + 600;
        assert_eq!(blast, cloud.pours.0);
        let frag_body = grenade_body(blast, 61, [rest.x + 0.3, 0.05, rest.z], [0.0; 3]);
        let smoke_body = grenade_body(blast, 62, [cloud.centre.x + 1.0, 0.05, cloud.centre.z], [0.0; 3]);
        tracker.grenade_bodies(&[frag_body, smoke_body], Some(&*world), blast - 300);
        assert_eq!(tracker.clouds()[0].placed, Placed::Seen { world_ms: blast - 300, id: GrenadeId(62) });
    }

    /// [smoke.bodies] Two bodies in one cloud's own window: the one nearer its predicted rest takes it, whichever the world
    /// lists first.
    #[test]
    fn two_bodies_in_a_clouds_own_window_give_it_to_the_better_match() {
        use crate::v026g::bots::smoke::Placed;
        use survarium::v026g::match_msgs::grenades::GrenadeId;
        let world = floor_world();
        let mut tracker = stand(None);
        tracker.add_cloud(arc_cloud(0, 0, [0.0, 0.0, 10.0], 5_000));
        let far = grenade_body(5_050, 71, [6.0, 0.05, 10.0], [0.0; 3]);
        let near = grenade_body(4_950, 72, [1.0, 0.05, 10.0], [0.0; 3]);
        tracker.grenade_bodies(&[far, near], Some(&*world), 4_800);
        assert_eq!(tracker.clouds()[0].placed, Placed::Seen { world_ms: 4_800, id: GrenadeId(72) });
    }

    /// [smoke.bodies] Two bodies late for one human cloud: the one nearer its predicted rest takes it, whichever the world
    /// lists first.
    #[test]
    fn two_late_bodies_give_a_humans_cloud_to_the_better_match() {
        use crate::v026g::bots::smoke::Placed;
        use survarium::v026g::match_msgs::grenades::GrenadeId;
        let world = floor_world();
        let mut tracker = stand(None);
        tracker.add_cloud(arc_cloud(1, 1, [0.0, 0.0, 10.0], 5_000));
        let far = grenade_body(5_400, 51, [6.0, 0.05, 10.0], [0.0; 3]);
        let near = grenade_body(5_600, 52, [1.0, 0.05, 10.0], [0.0; 3]);
        tracker.grenade_bodies(&[far, near], Some(&*world), 5_000);
        assert_eq!(tracker.clouds()[0].placed, Placed::Seen { world_ms: 5_000, id: GrenadeId(52) });
    }

    #[test]
    fn a_frag_going_off_with_the_smoke_keeps_its_own_body_from_the_smokes_cloud() {
        use crate::v026g::bots::smoke::Placed;
        use survarium::v026g::match_msgs::grenades::{BlastMs, GrenadeBody, GrenadeId, Motion, WorldPoint};
        let world = floor_world();
        // The bot throws a frag and the human a smoke at once: both go off at press + 4 s, 50 ms apart.
        let pockets = Pockets::new([Some((Pocketed::Smoke, 1)), None, None, None, None, None]);
        let mut tracker = stand(Some(pockets));
        press(&mut tracker, 0, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, key::GRENADE);
        press(&mut tracker, 0, 1_100, 0);
        press(&mut tracker, 1, 1_150, 0);
        tracker.launch_grenades(2_200, Some(&*world));
        let cloud = tracker.clouds()[0];
        let Phase::Flying { rest: frag_rest, .. } = tracker.live_grenades()[0].phase else {
            panic!("{:?}", tracker.live_grenades());
        };
        // The frag's body, at rest beside the frag's predicted rest, its blast within 100 ms of the smoke's.
        let frag_body = GrenadeBody {
            blast: BlastMs(cloud.pours.0 - 50),
            id: GrenadeId(9),
            place: WorldPoint([frag_rest.x + 0.3, 0.2, frag_rest.z]),
            motion: Motion::Resting,
        };
        // Both stand at the origin facing +z: the two rests are near; move the smoke's prediction off by 4 m so the
        // frag's body is nearer the frag's rest.
        let mut moved = cloud;
        moved.centre.x += 4.0;
        tracker.clouds_mut_for_test()[0] = moved;
        tracker.grenade_bodies(&[frag_body], Some(&*world), 4_000);
        assert_eq!(tracker.clouds()[0].placed, Placed::Arc, "the frag's body moved the smoke");
    }

    #[test]
    fn a_new_life_fills_the_pockets_and_a_human_with_none_known_lists_nothing() {
        let kin = Kinematics::default();
        let one_frag = Pockets::new([Some((Pocketed::Frag, 1)), None, None, None, None, None]);
        let mut tracker = stand(Some(one_frag));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        press(&mut tracker, 1, 3_000, key::GRENADE);
        press(&mut tracker, 1, 3_050, 0);
        assert_eq!(tracker.live_grenades().len(), 1, "one frag, one throw");
        tracker.fixed(1, fix(4_000, 11), Some(1.0), &kin, None);
        press(&mut tracker, 1, 6_000, key::GRENADE);
        assert_eq!(tracker.live_grenades().len(), 2, "a new life, a full pocket");
        let mut tracker = Tracker::new(crate::v026g::bots::objective::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
        tracker.fixed(1, fix(500, 10), Some(1.0), &kin, None);
        press(&mut tracker, 1, 1_000, key::GRENADE);
        assert!(tracker.live_grenades().is_empty());
        assert_eq!(tracker.throw_counts().no_pockets, 1);
    }

    #[test]
    fn an_entry_is_live_to_a_moment_past_its_blast() {
        let g = LiveGrenade {
            by: 0,
            side: Side::FIRST,
            press: 1_000,
            phase: Phase::Pressed { keys: key::GRENADE, release: None },
            grenade: *Grenade::bots(),
            whose: Whose::Human,
        };
        assert_eq!(g.blast_at(), 5_000);
        // A grenade with another fuse goes off by its own (a patched RGD-5, or another frag).
        let short = LiveGrenade {
            grenade: Grenade {
                fuse_s: 3.0,
                ..*Grenade::bots()
            },
            ..g
        };
        assert_eq!(short.blast_at(), 4_000);
        assert!(short.live_at(4_300) && !short.live_at(4_301));
        assert!(g.live_at(5_300));
        assert!(!g.live_at(5_301));
    }

    /// `(0, bot)` and `(1, human)` with the pockets given, a bot's now read like a human's.
    /// [Gap 11] A world's stack replaces the pocket's count, unless a press of this life took a unit too recently for the
    /// world to show it: a press the client did not act on is undone at the next world past the lag, and the storage
    /// follows the world's.
    #[test]
    fn a_world_stack_replaces_the_count_unless_a_press_is_newer() {
        let stack = |in_hand, stored| Some(WorldStack { in_hand, stored });
        let mut p = Pockets::new([None, Some((Pocketed::Frag, 2)), Some((Pocketed::Smoke, 1)), None, None, None])
            .with_storage([None, Some(4), Some(1), None, None, None]);
        assert_eq!(p.throw_grenade(key::GRENADE, 10_000).map(|t| t.0), Some(Pocketed::Frag));
        assert_eq!(p.frags(), 1);
        // A world made 200 ms after the press: no word on it.
        let read = p.read(10_200, [None, stack(2, 2), stack(1, 0), None, None, None]);
        assert_eq!(read, StacksRead { read: 1, changed: 0, held: 1 });
        assert_eq!(p.frags(), 1, "the count stands");
        // Past the lag the world still shows two: the client threw nothing.
        let read = p.read(10_000 + PRESS_LAG_MS, [None, stack(2, 2), stack(1, 0), None, None, None]);
        assert_eq!(read, StacksRead { read: 2, changed: 1, held: 0 });
        assert_eq!(p.frags(), 2);
        // A world that shows a unit gone that no press counted: the world's.
        p.read(11_000, [None, stack(1, 2), stack(0, 0), None, None, None]);
        assert_eq!((p.frags(), p.smoke_key()), (1, None));
        // The next life fills from the world's storage: two.
        p.refill();
        assert_eq!(p.frags(), 2);
        // A slot the world does not show keeps the count.
        assert_eq!(p.read(20_000, [None; 6]), StacksRead::default());
        assert_eq!(p.frags(), 2);
    }

    /// [Gap 11] The tracker takes a world's stacks only into a server bot's own pockets, of the kit the world names: what
    /// a human carries is not shown to a player.
    #[test]
    fn only_a_bots_own_pockets_take_the_worlds_stacks() {
        let pockets = || Pockets::new([None, Some((Pocketed::Frag, 2)), None, None, None, None]);
        let mut tracker = stand_pockets(Some(pockets()), Some(pockets().into()));
        let none_left = [None, Some(WorldStack { in_hand: 0, stored: 0 }), None, None, None, None];
        tracker.own_stacks(0, 0, 5_000, none_left);
        tracker.own_stacks(1, 0, 5_000, none_left);
        assert_eq!((tracker.frags_left(0), tracker.frags_left(1)), (Some(0), Some(2)));
        tracker.own_stacks(0, 3, 6_000, [None, Some(WorldStack { in_hand: 2, stored: 0 }), None, None, None, None]);
        assert_eq!(tracker.frags_left(0), Some(0), "a kit the profile lacks: nothing read");
        assert_eq!(tracker.throw_counts().stacks, StacksRead { read: 1, changed: 1, held: 0 });
    }

    fn stand_pockets(bot: Option<Pockets>, human: Option<KitPockets>) -> Tracker {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(crate::v026g::bots::objective::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
        for place in 0..2 {
            tracker.entered(place, true);
            tracker.fixed(place, fix(500, 10), Some(1.0), &kin, None);
        }
        tracker.set_throws(vec![bot.map_or(Throws::GrenadeKeyIsFrag, |p| Throws::Bot(p.into())), human.map_or(Throws::Unknown, Throws::Human)]);
        tracker
    }

    #[test]
    fn a_bot_lists_a_frag_from_its_pockets_and_an_empty_press_only_as_an_assumed_one() {
        let one_frag = Pockets::new([None, None, Some((Pocketed::Frag, 1)), None, None, None]);
        let mut tracker = stand_pockets(Some(one_frag), None);
        press(&mut tracker, 0, 1_000, key::GRENADE);
        press(&mut tracker, 0, 1_050, 0);
        assert_eq!(tracker.live_grenades().len(), 1);
        assert_eq!(tracker.live_grenades()[0].whose, Whose::Bot);
        // The one grenade is gone: the key throws nothing, as the client's. The list keeps the press as an
        // assumed grenade (a team with `bot_pockets` on does not dodge it), apart from the real one.
        press(&mut tracker, 0, 3_000, key::GRENADE);
        press(&mut tracker, 0, 3_050, 0);
        assert_eq!(tracker.live_grenades().len(), 2);
        assert_eq!(tracker.live_grenades()[1].whose, Whose::Assumed);
        let counts = tracker.throw_counts();
        assert_eq!((counts.frag, counts.human_frag, counts.bot_empty, counts.assumed), (1, 0, 1, 1));
        // A kit with no grenade (the rushers', flankers' and campers'): the throw key is an assumed one, a quick-use key
        // nothing.
        let medkit = Pockets::new([Some((Pocketed::Other, 2)), None, None, None, None, None]);
        let mut tracker = stand_pockets(Some(medkit), None);
        press(&mut tracker, 0, 1_000, key::GRENADE);
        press(&mut tracker, 0, 1_050, 0);
        press(&mut tracker, 0, 2_500, key::QUICK[0]);
        assert_eq!(tracker.live_grenades().len(), 1);
        assert_eq!(tracker.live_grenades()[0].whose, Whose::Assumed);
        assert_eq!(tracker.throw_counts().bot_empty, 1, "a quick-use key is no throw key press");
        // A bot whose profile has no kit: its pockets are unknown, every throw key an unread (possible) frag.
        let mut tracker = stand_pockets(None, None);
        press(&mut tracker, 0, 1_000, key::GRENADE);
        assert_eq!(tracker.live_grenades()[0].whose, Whose::Unread);
    }

    /// A place whose profile was never read (the bench's bots, which never call `set_throws`, a human before the lobby's
    /// profile): a bot's throw key is the old assumed frag, as at the tip; a human's is unknown and counted.
    #[test]
    fn a_place_nothing_was_told_of_has_its_throw_key_by_its_kind() {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(crate::v026g::bots::objective::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
        for place in 0..2 {
            tracker.entered(place, true);
            tracker.fixed(place, fix(500, 10), Some(1.0), &kin, None);
        }
        assert_eq!(Throws::unread(Player::Bot), Throws::GrenadeKeyIsFrag);
        assert_eq!(Throws::unread(Player::Human), Throws::Unknown);
        press(&mut tracker, 0, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_000, key::GRENADE);
        assert_eq!(tracker.live_grenades().len(), 1, "the bot's key lists a grenade, the human's nothing");
        assert_eq!(tracker.live_grenades()[0].by, 0);
        assert_eq!(tracker.live_grenades()[0].whose, Whose::Unread);
        let counts = tracker.throw_counts();
        assert_eq!((counts.unread, counts.assumed, counts.no_pockets), (1, 0, 1));
    }

    /// The listing decisions are noted only while one of the list's switches is on, so a run with them off writes the notes
    /// (and the decisions digest) it always did.
    #[test]
    fn the_listing_is_noted_only_while_a_switch_of_the_list_is_on() {
        let one_frag = || Some(Pockets::new([None, None, Some((Pocketed::Frag, 2)), None, None, None]));
        let mut tracker = stand_pockets(one_frag(), None);
        press(&mut tracker, 0, 1_000, key::GRENADE);
        press(&mut tracker, 0, 1_050, 0);
        assert_eq!(tracker.live_grenades().len(), 1);
        assert!(tracker.take_notes().is_empty(), "off: nothing noted");
        tracker.note_listings(true);
        press(&mut tracker, 0, 3_000, key::GRENADE);
        let notes = tracker.take_notes();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].starts_with("grenade listed: place 0 team 0") && notes[0].contains(", Bot"), "{notes:?}");
        // A human's throw key that found no grenade is noted the same way.
        let mut tracker = stand_pockets(None, Some(Pockets::new([Some((Pocketed::Other, 2)), None, None, None, None, None]).into()));
        tracker.note_listings(true);
        press(&mut tracker, 1, 1_000, key::GRENADE);
        assert!(tracker.take_notes()[0].starts_with("throw key found no grenade: place 1"));
    }

    /// The grenade logic caps its rolls by the frags the kit holds now (`Throws::frags_left`): a frag is counted, a smoke and a
    /// medkit are not, a thrown one is gone, a new life brings the stack back, and a kit nobody read has none counted.
    #[test]
    fn the_frags_a_kit_holds_are_the_frags_left_in_the_kit_in_use() {
        let pockets = Pockets::new([Some((Pocketed::Other, 2)), Some((Pocketed::Frag, 2)), Some((Pocketed::Smoke, 1)), None, None, None]);
        let mut throws = Throws::Human(pockets.into());
        assert_eq!(throws.frags_left(), Some(2), "the smoke and the medkit are no frags");
        let kit = throws.pockets_mut().expect("read");
        kit.throw_grenade(key::GRENADE, 0);
        assert_eq!(throws.frags_left(), Some(1));
        let kit = throws.pockets_mut().expect("read");
        kit.throw_grenade(key::GRENADE, 0);
        assert_eq!(throws.frags_left(), Some(0));
        let medkits = Throws::Bot(Pockets::new([Some((Pocketed::Other, 2)), None, None, None, None, None]).into());
        assert_eq!(medkits.frags_left(), Some(0), "a trap role's kit holds none");
        assert_eq!((Throws::GrenadeKeyIsFrag.frags_left(), Throws::Unknown.frags_left()), (None, None));
    }

    /// The throw key throws from the first pocket that holds a grenade, so the frags it can throw are the ones before the first
    /// smoke: a smoke placed before a frag hides it from the cap until the smoke is thrown.
    #[test]
    fn the_frags_the_throw_key_reaches_are_those_before_the_first_smoke() {
        let smoke_first = Pockets::new([Some((Pocketed::Other, 1)), Some((Pocketed::Smoke, 1)), Some((Pocketed::Frag, 2)), None, None, None]);
        let mut throws = Throws::Bot(smoke_first.into());
        assert_eq!(throws.frags_left(), Some(0), "the key throws the smoke first");
        throws.pockets_mut().expect("read").throw_grenade(key::GRENADE, 0);
        assert_eq!(throws.frags_left(), Some(2), "the smoke is gone: the frags are next");
        let frag_first = Pockets::new([None, Some((Pocketed::Frag, 2)), Some((Pocketed::Smoke, 1)), Some((Pocketed::Frag, 1)), None, None]);
        assert_eq!(Throws::Bot(frag_first.into()).frags_left(), Some(2), "the frag behind the smoke is not counted");
    }

    /// The quick-use keys number the pockets present, not the units left (`inventory::quick_use_slot` 0x2FE7F0): a pocket
    /// before the smoke that is spent (the frag thrown) leaves the smoke's number where it was, so its key still throws the smoke
    /// and the spent pocket's key throws nothing. Kit: frag (quick 1), smoke (quick 2). A human's and a server bot's
    /// pockets alike.
    #[test]
    fn a_spent_earlier_pocket_leaves_the_smokes_quick_key_where_it_was() {
        for (place, bot) in [(1usize, false), (0, true)] {
            let kit = Pockets::new([Some((Pocketed::Frag, 1)), Some((Pocketed::Smoke, 1)), None, None, None, None]);
            let mut tracker = if bot { stand_pockets(Some(kit), None) } else { stand_pockets(None, Some(kit.into())) };
            // The frag, by its key.
            press(&mut tracker, place, 1_000, key::QUICK[0]);
            press(&mut tracker, place, 1_050, 0);
            assert_eq!(tracker.throw_counts().quick_rules_differ, 0, "nothing spent yet: both rules agree");
            // The frag pocket is spent. Its key now throws nothing; the smoke is still quick 2.
            press(&mut tracker, place, 3_000, key::QUICK[0]);
            press(&mut tracker, place, 3_050, 0);
            assert_eq!(tracker.live_grenades().len(), 1, "bot {bot}: a spent pocket's key lists nothing");
            press(&mut tracker, place, 5_000, key::QUICK[1]);
            assert_eq!(tracker.throw_counts().smoke, 1, "bot {bot}: the smoke is still quick 2 and is thrown");
            // The two presses where numbering by the units left would have picked another pocket are counted: the spent frag's
            // key (it would have been the smoke's) and the smoke's own (it would have been nothing).
            assert_eq!(tracker.throw_counts().quick_rules_differ, 2, "bot {bot}");
        }
    }

    /// The storage rule (a stack's slot filled from the item's storage) comes with `kit_in_use` (`all_kits`): off, a life
    /// starts with the whole stack as the list did before the rule, even with a profile whose storage is short.
    #[test]
    fn the_storage_rule_comes_with_the_kit_in_use_switch() {
        use survarium::v026g::loadouts::{Loadout, POCKET_SLOTS};
        let dictionary = survarium::v026g::dictionary::Dictionary::shared();
        let kit = Loadout::from_names(dictionary, [(POCKET_SLOTS[0], "rgd-5")]).expect("a kit");
        let profile = MatchProfile::from_loadouts("human", 0, &[&kit], [0.0; survarium::v026g::skills::MODIFIERS], dictionary, 1);
        let lives = |all_kits: bool| {
            let Throws::Human(mut pockets) = Throws::of_profile(&profile, Player::Human, all_kits) else { panic!("pockets") };
            let mut thrown = Vec::new();
            for _ in 0..3 {
                let mut n = 0;
                while pockets.throw_grenade(key::GRENADE, 0).is_some() && n < 20 {
                    n += 1;
                }
                thrown.push(n);
                pockets.refill();
            }
            thrown
        };
        // The profile's rgd-5 has one unit in its storage: with the rule the grenade is for the match (PROVEN, 0x2FCB70), without
        // it every life is refilled to the stack, as the list was before.
        assert_eq!(lives(false), [1, 1, 1], "off: the tip's refill to full");
        assert_eq!(lives(true), [1, 0, 0], "on: the storage has the one unit");
    }

    /// The client fills a stack slot from the item's storage at a spawn and takes what is left back at a death
    /// (PROVEN). A bot's kit with the storage at the count (the old kit) has its one grenade for the match; with the store
    /// of 100 every life has it.
    #[test]
    fn a_new_life_has_the_grenade_again_only_if_the_storage_has_it() {
        let kin = Kinematics::default();
        let frag = || Pockets::new([Some((Pocketed::Frag, 1)), None, None, None, None, None]);
        let lives = |stored: u32| {
            let pockets = frag().with_storage([Some(stored), None, None, None, None, None]);
            let mut tracker = stand_pockets(Some(pockets), None);
            let mut listed = Vec::new();
            for life in 0..3u32 {
                if life > 0 {
                    tracker.fixed(0, fix(4_000 * life, 10 + life), Some(1.0), &kin, None);
                }
                let before = tracker.throw_counts().frag;
                press(&mut tracker, 0, 1_000 + 10_000 * life, key::GRENADE);
                press(&mut tracker, 0, 1_050 + 10_000 * life, 0);
                listed.push(tracker.throw_counts().frag - before);
            }
            listed
        };
        assert_eq!(lives(1), [1, 0, 0], "the storage at the count: for the match");
        assert_eq!(lives(100), [1, 1, 1], "the store of 100: every life");
        assert_eq!(lives(2), [1, 1, 0], "two in all");
        // An unthrown grenade goes back to the storage at the death: it is not lost.
        let pockets = Pockets::new([Some((Pocketed::Frag, 2)), None, None, None, None, None])
            .with_storage([Some(3), None, None, None, None, None]);
        let mut p = pockets;
        assert_eq!(p.throw_grenade(key::GRENADE, 0).map(|t| t.0), Some(Pocketed::Frag));
        p.refill();
        assert_eq!(p.throw_grenade(key::GRENADE, 0).map(|t| t.0), Some(Pocketed::Frag));
        assert_eq!(p.throw_grenade(key::GRENADE, 0).map(|t| t.0), Some(Pocketed::Frag));
        assert_eq!(p.throw_grenade(key::GRENADE, 0), None, "3 units in all: 1 + 2");
    }

    #[test]
    fn a_humans_throw_acts_on_the_kit_the_world_says_he_is_in() {
        // Kit 0 holds a medkit, kit 1 two frags: a player who spawned in kit 1 throws; asked of kit 0 nothing is.
        let none = Pockets::new([Some((Pocketed::Other, 1)), None, None, None, None, None]);
        let frags = Pockets::new([Some((Pocketed::Frag, 2)), None, None, None, None, None]);
        let kits = KitPockets::new(vec![none, frags]).expect("two kits");
        let mut tracker = stand_pockets(None, Some(kits.clone()));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        assert!(tracker.live_grenades().is_empty(), "the first kit holds no grenade");
        let mut tracker = stand_pockets(None, Some(kits));
        tracker.kit_in_use(1, 1);
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        assert_eq!(tracker.live_grenades().len(), 1);
        assert_eq!(tracker.throw_counts().human_frag, 1);
        // A kit the profile does not have changes nothing.
        tracker.kit_in_use(1, 7);
        assert_eq!(tracker.throw_counts().unknown_kit, 1);
        press(&mut tracker, 1, 3_000, key::GRENADE);
        press(&mut tracker, 1, 3_050, 0);
        assert_eq!(tracker.live_grenades().len(), 2);
        assert!(KitPockets::new(Vec::new()).is_none());
    }

    /// The owner throws with G and with a quick-use number, from any kit (2026-10-29): every throw is detected from the
    /// key the server sees (the client's throw is the key, PROVEN `loadouts::GRENADE_BIT`, `QUICK_USE_ORDER`) against the pockets of the kit in
    /// use. Kit 0 holds a medkit; kit 1 a medkit in pocket 13 and two frags in pocket 14, so its frags are quick use 2.
    #[test]
    fn a_quick_use_throw_from_a_second_kit_is_listed_and_counted_by_key_and_kit() {
        let first = Pockets::new([Some((Pocketed::Other, 1)), None, None, None, None, None]);
        let second = Pockets::new([
            Some((Pocketed::Other, 1)),
            Some((Pocketed::Frag, 2)),
            None,
            None,
            None,
            None,
        ]);
        let kits = KitPockets::new(vec![first, second]).expect("two kits");
        let mut tracker = stand_pockets(None, Some(kits));
        // Spawned in kit 1 (a world says so): quick use 2 is the frag, quick use 1 the medkit (no throw).
        tracker.kit_in_use(1, 1);
        press(&mut tracker, 1, 1_000, key::QUICK[0]);
        press(&mut tracker, 1, 1_050, 0);
        assert!(tracker.live_grenades().is_empty(), "the medkit's key is no throw");
        press(&mut tracker, 1, 2_000, key::QUICK[1]);
        press(&mut tracker, 1, 2_050, 0);
        assert_eq!(tracker.live_grenades().len(), 1);
        // G throws the second one from the same kit.
        press(&mut tracker, 1, 4_000, key::GRENADE);
        press(&mut tracker, 1, 4_050, 0);
        assert_eq!(tracker.live_grenades().len(), 2);
        let counts = tracker.throw_counts();
        assert_eq!((counts.frag, counts.human_frag, counts.human_quick, counts.human_other_kit), (2, 2, 1, 2));
        // Back in kit 0 after a death (a new life, the world says kit 0): neither key lists anything.
        tracker.fixed(1, fix(6_000, 11), Some(1.0), &Kinematics::default(), None);
        tracker.kit_in_use(1, 0);
        press(&mut tracker, 1, 7_000, key::GRENADE);
        press(&mut tracker, 1, 7_050, 0);
        press(&mut tracker, 1, 8_000, key::QUICK[1]);
        press(&mut tracker, 1, 8_050, 0);
        assert_eq!(tracker.live_grenades().len(), 2);
        assert_eq!(tracker.throw_counts().human_frag, 2);
    }

    /// Bit 29 marks a command carried in the quick bits, and the game plays such an input without them (client patch
    /// 78's filter, [`played_keys`]): the bit patterns each patch's own encoder sends, read against a human whose six
    /// quick pockets all hold grenades, list no grenade and no smoke; a plain quick-use press after them still does.
    #[test]
    fn a_bit_29_command_in_the_quick_bits_is_no_throw() {
        use weapon_pickup::Place as Of;
        let chord = weapon_pickup::CHORD;
        // Patch 78's carry: the marker and one quick bit (`artefact_carry::carry::QuickSlot::command`).
        let carry = [chord | key::QUICK[0], chord | key::QUICK[1]];
        // Patch 85's pickup (Use and the quick bits out), patch 196's corpse shot (the fire kept), patch 180's
        // throw-back (all six bits, Use out): as encoded for the press of Use (with fire for the corpse shot).
        let pickup = [weapon_pickup::encode(key::USE, Of::new(0).unwrap()), weapon_pickup::encode(key::USE, Of::new(19).unwrap())];
        let corpse = [
            weapon_pickup::encode_corpse_shot(key::FIRE, Of::new(0).unwrap()),
            weapon_pickup::encode_corpse_shot(key::FIRE, Of::new(19).unwrap()),
        ];
        let throw_back = technical_skills::throw_back::encode(key::USE | key::FORWARD);
        // The exact patterns: place n's pickup the nth six-bit pattern of two or more bits (place 0's 0b11), its corpse
        // shot the (20 + n)th; the throw-back all six.
        assert_eq!(pickup[0], 0x2000_C000);
        assert_eq!(corpse[0] & !key::FIRE, chord | (u32::from(weapon_pickup_pattern(20)) << 14));
        assert_eq!(pickup[1], chord | (u32::from(weapon_pickup_pattern(19)) << 14));
        assert_eq!(corpse[1] & !key::FIRE, chord | (u32::from(weapon_pickup_pattern(39)) << 14));
        assert_eq!(throw_back, 0x200F_C000 | key::FORWARD);
        assert!(technical_skills::throw_back::command(throw_back));
        assert_eq!(weapon_pickup::command(pickup[1]).map(Of::get), Some(19));
        assert_eq!(weapon_pickup::corpse_shot(corpse[1]).map(Of::get), Some(19));
        // What the game plays of them: no marker, no quick bit, every other bit as sent.
        assert_eq!(key::QUICK_ALL, weapon_pickup::QUICK);
        assert_eq!(played_keys(carry[1]), 0);
        assert_eq!(played_keys(pickup[0]), 0, "Use is consumed by the pickup's encoder");
        assert_eq!(played_keys(corpse[0]), key::FIRE);
        assert_eq!(played_keys(throw_back), key::FORWARD);
        assert_eq!(played_keys(key::QUICK[2] | key::GRENADE), key::QUICK[2] | key::GRENADE, "no marker: as sent");
        assert_eq!(played_keys(chord | key::GRENADE), key::GRENADE, "the throw key is not a quick bit");

        let six = Pockets::new([
            Some((Pocketed::Frag, 2)),
            Some((Pocketed::Smoke, 2)),
            Some((Pocketed::Frag, 2)),
            Some((Pocketed::Frag, 2)),
            Some((Pocketed::Frag, 2)),
            Some((Pocketed::Frag, 2)),
        ]);
        let mut tracker = stand_pockets(None, Some(KitPockets::new(vec![six]).expect("one kit")));
        let commands = carry.iter().chain(&pickup).chain(&corpse).chain([&throw_back]).copied().collect::<Vec<_>>();
        for (n, &actions) in (0u32..).zip(&commands) {
            let time = 1_000 + 2_000 * n;
            press(&mut tracker, 1, time, actions);
            press(&mut tracker, 1, time + 50, 0);
        }
        assert!(tracker.live_grenades().is_empty(), "{:?}", tracker.live_grenades());
        assert_eq!(tracker.smoke_columns().map(|c| c.thrown), [0, 0]);
        let counts = tracker.throw_counts();
        assert_eq!((counts.chord_commands, counts.human_empty, counts.frag, counts.smoke), (7, 0, 0, 0));
        // A quick-use key held into a carry command goes up for the game there: its throw is let go then.
        press(&mut tracker, 1, 20_000, key::QUICK[0]);
        press(&mut tracker, 1, 20_050, chord | key::QUICK[0]);
        assert_eq!(tracker.live_grenades().len(), 1);
        assert_eq!(tracker.live_grenades()[0].phase, Phase::Pressed { keys: key::QUICK[0], release: Some(20_050) });
        assert_eq!(tracker.throw_counts().chord_commands, 8);
        assert_eq!(tracker.throw_counts().human_frag, 1);
    }

    /// The nth six-bit pattern with two or more bits set (`weapon_pickup`'s order).
    fn weapon_pickup_pattern(n: usize) -> u8 {
        (0u8..64).filter(|p| p.count_ones() >= 2).nth(n).expect("40 patterns")
    }

    /// Client patch 180 in the bots' view: a human's smoke from a kit with Dense Smoke 3 and Toxic Smoke 2 is held 8.7 s
    /// longer and toxic from 1.9 s after it pours to its end; dead with Dead Man's Switch, his profile input drops one at
    /// his body, going off at the fuse's end on the 50 ms grid, once while it is live, and a respawn before that takes
    /// it back. A kit without the skills gives the stock cloud.
    #[test]
    fn a_technical_throwers_smokes_are_held_toxic_and_dropped_by_the_switch() {
        use crate::v026g::bots::smoke::{Clouds, MatchMs, Placed, SmokeGrenade};
        use technical_skills::dead_mans_switch::{INPUT, Tick};
        use technical_skills::{Skills, weight};
        let world = floor_world();
        let stock = SmokeGrenade::of_game_data().cloud;
        assert_eq!(stock.thrown_by(Skills::default()), stock, "no skill: the stock cloud");
        let skills = Skills::parse((3 * weight(1) + weight(11) + 2 * weight(13)) as f32).expect("the three skills");
        assert!(skills.dead_mans_switch());
        let pockets = Pockets::new([Some((Pocketed::Smoke, 2)), None, None, None, None, None]);
        let kits = KitPockets::new(vec![pockets]).expect("one kit").with_skills(vec![skills]);
        let mut tracker = stand_pockets(None, Some(kits));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        tracker.launch_grenades(2_100, Some(&*world));
        let cloud = tracker.clouds()[0];
        assert_eq!((cloud.shape.full_ms, cloud.shape.gone_ms), (stock.full_ms + 8_700, stock.gone_ms + 8_700));
        assert_eq!(cloud.shape.toxic.map(|t| t.per_s), Some(0.06));
        let counts = tracker.smoke_columns();
        assert_eq!((counts.map(|c| c.held), counts.map(|c| c.toxic), counts.map(|c| c.switch)), ([0, 1], [0, 1], [0, 0]));
        let clouds = Clouds::new(tracker.clouds().to_vec());
        let pours = cloud.pours.0;
        assert!(clouds.toxic_at(cloud.centre, MatchMs(pours + 1_899)).is_none(), "not before 1.9 s");
        assert!(clouds.toxic_at(cloud.centre, MatchMs(pours + 1_900)).is_some());
        assert!(clouds.toxic_at(cloud.centre + Vec3::new(8.5, 0.0, 0.0), MatchMs(pours + 5_000)).is_none(), "out of its 8 m");
        assert!(clouds.toxic_at(cloud.centre + Vec3::new(0.0, -3.0, 0.0), MatchMs(pours + 5_000)).is_none(), "eyes under it");
        assert!(clouds.toxic_at(cloud.centre, MatchMs(pours + stock.gone_ms + 8_699)).is_some(), "held to its end");
        assert!(clouds.toxic_at(cloud.centre, MatchMs(pours + stock.gone_ms + 8_700)).is_none());

        // Dead (long after that cloud), his switch: a smoke at the body where he was last alive (the stand's feet).
        let dead = Fix { alive: false, feet: None, speed: None, ..fix(50_000, 10) };
        tracker.fixed(1, dead, Some(0.0), &Kinematics::default(), None);
        tracker.profile_input(1, 50_030, 1, Some(&*world));
        assert_eq!(tracker.smoke_columns().map(|c| c.switch), [0, 0], "a kit choice is no switch");
        tracker.profile_input(1, 50_030, INPUT, Some(&*world));
        let switch = *tracker.clouds().last().expect("the switch's cloud");
        assert_eq!(switch.placed, Placed::Switch);
        let fuse = u16::try_from(stock.fuse_ms).unwrap();
        assert_eq!(switch.pours.0, Tick { now: 50_050, length: 50 }.fuse_end(fuse));
        assert!(switch.centre.distance_xz(Vec3::ZERO) < 0.1 && switch.centre.y.abs() < 0.01, "{:?}", switch.centre);
        assert_eq!(switch.shape.toxic.map(|t| t.per_s), Some(0.06), "his skills hold for it too");
        assert_eq!(tracker.smoke_columns().map(|c| c.switch), [0, 1]);
        // Once while it is live.
        tracker.profile_input(1, 50_100, INPUT, Some(&*world));
        assert_eq!(tracker.smoke_columns().map(|c| c.switch), [0, 1]);
        // A respawn before it goes off takes it out unexploded.
        tracker.fixed(1, fix(53_000, 52_000), Some(1.0), &Kinematics::default(), None);
        assert!(tracker.clouds().iter().all(|c| c.placed != Placed::Switch), "{:?}", tracker.clouds());
        // Alive, no switch.
        tracker.profile_input(1, 60_000, INPUT, Some(&*world));
        assert_eq!(tracker.smoke_columns().map(|c| c.switch), [0, 1]);
    }

    #[test]
    fn custom_quick_keys_route_grenade_throws_to_bound_keys() {
        use survarium::quick_order::{Index, Order, Place};
        let p = |n: u8| Some(Place::Pocket(Index::parse(n).unwrap()));
        let c = |n: u8| Some(Place::Container(Index::parse(n).unwrap()));
        // Pocket 0 = medkit (Other), Pocket 1 = frag, Pocket 2 = smoke; nothing on key 0, container on key 1, frag on key 5.
        let order = Order::new([None, c(0), None, None, None, p(1)]).unwrap();
        let mut pockets = Pockets::new([
            Some((Pocketed::Other, 2)),
            Some((Pocketed::Frag, 1)),
            Some((Pocketed::Smoke, 1)),
            None,
            None,
            None,
        ])
        .with_quick_order(order, 1);
        // Key 0 is the medkit (pocket 0), key 1 container 0, key 2 smoke (pocket 2), key 5 frag (pocket 1).
        assert_eq!(pockets.throw(key::QUICK[0]), None);
        assert_eq!(pockets.throw(key::QUICK[1]), None);
        assert_eq!(pockets.smoke_key(), Some(key::QUICK[2]));
        assert_eq!(pockets.throw(key::QUICK[5]), Some(Pocketed::Frag));
        assert_eq!(pockets.throw(key::QUICK[2]), Some(Pocketed::Smoke));
    }

    #[test]
    fn glove_throw_time_modifier_launches_frag_earlier() {
        let world = floor_world();
        let pockets = Pockets::new([Some((Pocketed::Frag, 1)), None, None, None, None, None]);
        let kits = KitPockets::new(vec![pockets]).expect("one kit").with_throw_time(vec![-0.10]);
        let mut tracker = stand_pockets(None, Some(kits));
        press(&mut tracker, 1, 1_000, key::GRENADE);
        press(&mut tracker, 1, 1_050, 0);
        // With -10 % throw time, launch is at 1000 + 360 + 450 = 1810 ms (not 1900 ms).
        tracker.launch_grenades(1_809, Some(&*world));
        assert!(matches!(tracker.live_grenades()[0].phase, Phase::Pressed { .. }));
        tracker.launch_grenades(1_810, Some(&*world));
        assert!(matches!(tracker.live_grenades()[0].phase, Phase::Flying { launched: 1_810, .. }));
    }

    /// [smoke.bodies] The live matches replayed through the tracker's cloud placing: what the server made (its log's cloud
    /// lines, dead-hand lines and frag listings), the grenade bodies of every recorded world (`match_msgs::grenades::find`
    /// over each world file), each thrower's spot from the recording's world table, and the map's bullet mesh for the
    /// flights. Prints, per match, the clouds and where they ended (at rest, last seen moving, on the arc, dropped,
    /// dead-hand), the late pairings, and one line per cloud (`SRP_SMOKE_REPLAY_OUT`). Frags are listed at their press with
    /// the arc's rest from the thrower's world view. A thrown cloud's launch is taken at the world whose facts drained its
    /// line: no world the live server read after the launch came before that one, and that world itself may be older than
    /// the launch (a world arrives some 200-400 ms after it is made), so the replay counts every world the live count had
    /// and at most one more: it drops at least as many clouds as the live server would.
    ///
    /// With `SRP_SMOKE_REPLAY_TABLE=<clouds_v.txt>` (the verification pass's cloud table: each cloud's grenade read from
    /// the recordings, `scripts/V/smoke/clouds_v.py`) it asserts, cloud by cloud: every cloud is in the table; none with a
    /// grenade in the table is dropped or put on another smoke grenade; none is put on a grenade that is no smoke (one in
    /// the match's grenade table that the cloud table gives no cloud).
    ///
    /// `SRP_SMOKE_REPLAY=<out dir>` (`/home/pc/live-1204/out`), `SRP_SMOKE_REPLAY_MATCHES=<hex,hex,..>`,
    /// `SRP_MAPDATA_DIR=<the live map files>`, `SRP_SMOKE_REPLAY_OUT=<file>`, `SRP_SMOKE_REPLAY_TABLE=<file>`.
    #[test]
    #[ignore = "smoke.bodies: needs the live matches' tables, logs, world files and map data (SRP_SMOKE_REPLAY*)"]
    fn replay_of_the_live_matches_smoke_clouds() {
        use std::collections::BTreeMap;
        use std::fmt::Write as _;

        use super::super::arc::{Flight, Grenade, Mesh, TAP_LAUNCH_MS, Thrower};
        use super::super::view::WorldFacts;
        use crate::v026g::bots::smoke::{Cloud, MatchMs, Placed, SmokeGrenade};

        let (Ok(out), Ok(matches), Ok(maps)) = (
            std::env::var("SRP_SMOKE_REPLAY"),
            std::env::var("SRP_SMOKE_REPLAY_MATCHES"),
            std::env::var("SRP_MAPDATA_DIR"),
        ) else {
            eprintln!("skipping: SRP_SMOKE_REPLAY, SRP_SMOKE_REPLAY_MATCHES and SRP_MAPDATA_DIR are needed");
            return;
        };
        let out = std::path::Path::new(&out);
        /// A cloud of the verification table, (match, thrower, predicted pour), and what the table says of it: its status
        /// and its grenade's id.
        type TableKey = (String, usize, u32);
        type TableRow = (String, Option<u32>);
        let table: Option<BTreeMap<TableKey, TableRow>> =
            std::env::var("SRP_SMOKE_REPLAY_TABLE").ok().map(|path| {
                let text = std::fs::read_to_string(path).expect("the cloud table");
                text.lines()
                    .filter_map(|line| {
                        let f: Vec<&str> = line.split('\t').collect();
                        let by = f.get(2)?.strip_prefix("by ")?.parse().ok()?;
                        let pours = line.split("pours ").nth(1)?.split('\t').next()?.parse().ok()?;
                        let grenade = line.split("\tg ").nth(1).and_then(|g| g.split(' ').next()?.parse().ok());
                        Some(((f[0].to_string(), by, pours), (f.get(8)?.to_string(), grenade)))
                    })
                    .collect()
            });
        let mut outcomes: BTreeMap<(String, &'static str), u32> = BTreeMap::new();
        let mut wrong = Vec::new();
        /// The numbers in a text, in order.
        fn numbers(text: &str) -> Vec<f64> {
            text.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .filter_map(|word| word.trim_matches('.').parse().ok())
                .collect()
        }
        let mut per_cloud = String::new();
        let mut totals = [0u32; 8];
        for hex in matches.split(',').map(str::trim).filter(|h| !h.is_empty()) {
            let tables = out.join("t").join(hex);
            let head = std::fs::read_to_string(tables.join("rec_head.txt")).expect("rec_head.txt");
            let map = head.split("map \"").nth(1).and_then(|r| r.split('"').next()).expect("the map").to_string();
            let places = head.split("places ").nth(1).map_or(16, |r| numbers(r)[0] as usize);
            let (level, day) = map.rsplit_once('_').expect("level_NN_D");
            let project = format!("{level}/day_{day}");
            let bytes = std::fs::read(std::path::Path::new(&maps).join(mapdata::format::file_name(&project))).expect("map");
            let mapdata = mapdata::MapData::from_bytes(&bytes).expect("map data");
            let sight = Arc::new(mapdata.bullet_mesh().build_tree());
            let world = Arc::new(World {
                map: mapdata::MapData::default(),
                grid: Arc::new(mapdata::WalkGrid::build(&[], [0.0, 0.0, 1.0, 1.0], 0.25, mapdata::Body::default())),
                sight: sight.clone(),
            });
            // The roster: teams from the levels table, bots from the log (the places that take plays).
            let mut teams = vec![0u8; places];
            for row in std::fs::read_to_string(tables.join("rec_levels.csv")).expect("rec_levels.csv").lines().skip(1) {
                let f: Vec<&str> = row.split(',').collect();
                if let (Some(place), Some(team)) = (f.get(2).and_then(|p| p.parse::<usize>().ok()), f.get(3).and_then(|t| t.parse().ok()))
                    && place < places
                {
                    teams[place] = team;
                }
            }
            let log = std::fs::read_to_string(out.join("logs").join(format!("{hex}.log"))).expect("the match log");
            let mut bots = vec![false; places];
            for line in log.lines() {
                // A bot's play lines (`takes <Play>`): the world-gate lines carry the bot tag for every place.
                if let Some((place, after)) = line.split(": player ").nth(1).and_then(|rest| rest.split_once(' '))
                    && let Some(at) = after.strip_prefix("(the server's bot) at ")
                    && at.split_once(" ms ").is_some_and(|(_, note)| note.starts_with("takes "))
                    && let Ok(place) = place.parse::<usize>()
                    && place < places
                {
                    bots[place] = true;
                }
            }
            /// A place's body in a world: its time, feet and view.
            #[derive(Clone, Copy)]
            struct Spot {
                time: u32,
                feet: Vec3,
                yaw: f32,
                pitch: f32,
            }
            let mut spots: Vec<Vec<Spot>> = vec![Vec::new(); places];
            let mut world_times = Vec::new();
            for row in std::fs::read_to_string(tables.join("rec_worlds.csv")).expect("rec_worlds.csv").lines().skip(1) {
                let f: Vec<&str> = row.split(',').collect();
                if f.get(2) != Some(&"0") {
                    continue;
                }
                let (Some(time), Some(place)) = (f[1].parse::<u32>().ok(), f[5].parse::<usize>().ok()) else {
                    continue;
                };
                if world_times.last() != Some(&time) {
                    world_times.push(time);
                }
                let num = |i: usize| f.get(i).and_then(|v| v.parse::<f32>().ok());
                if let (Some(x), Some(y), Some(z), Some(yaw), Some(pitch)) = (num(10), num(11), num(12), num(13), num(14))
                    && place < places
                {
                    spots[place].push(Spot { time, feet: Vec3::new(x, y, z), yaw, pitch });
                }
            }
            world_times.sort_unstable();
            world_times.dedup();
            let spot_at = |place: usize, at: u32| spots.get(place).and_then(|s| s.iter().rev().find(|s| s.time <= at).copied());
            // What the server made, by the world time whose facts drained it.
            enum Made {
                Thrown(Cloud),
                Kept(Cloud),
                Frag { by: usize, team: u8, press: u32 },
            }
            let mut made: BTreeMap<u32, Vec<Made>> = BTreeMap::new();
            let shape = SmokeGrenade::of_game_data().cloud;
            for line in log.lines() {
                let Some(text) = line.split("the bots at ").nth(1) else {
                    continue;
                };
                let Some((w, note)) = text.split_once(" ms: ") else {
                    continue;
                };
                let Ok(w) = w.parse::<u32>() else {
                    continue;
                };
                if let Some(cloud) = note.strip_prefix("smoke cloud by player ").filter(|c| c.contains("pours at")) {
                    let n = numbers(cloud);
                    if n.len() < 6 {
                        continue;
                    }
                    let (by, team, centre, pours) = (n[0] as usize, n[1] as u8, Vec3::new(n[2] as f32, n[3] as f32, n[4] as f32), n[5] as u32);
                    let mut s = shape;
                    if let Some(&gone) = n.get(6) {
                        let life = (gone as u32).saturating_sub(pours);
                        s.full_ms = (s.full_ms + life).saturating_sub(s.gone_ms);
                        s.gone_ms = life;
                    }
                    let mut cloud = Cloud {
                        by,
                        side: Side::of_byte(team),
                        placed: Placed::Arc,
                        centre,
                        thrown: MatchMs(pours - shape.fuse_ms),
                        pours: MatchMs(pours),
                        shape: s,
                    };
                    let entry = made.entry(w).or_default();
                    if note.contains("in his dead hand") {
                        cloud.placed = Placed::DeadHand;
                        entry.push(Made::Kept(cloud));
                    } else if note.contains("cooked in hand") {
                        entry.push(Made::Kept(cloud));
                    } else {
                        entry.push(Made::Thrown(cloud));
                    }
                } else if let Some(listed) = note.strip_prefix("grenade listed: place ") {
                    let words: Vec<&str> = listed.split([' ', ',']).filter(|w| !w.is_empty()).collect();
                    // `7 team 0 pressed 0x800000 at 60900 kit 0 Bot`
                    if let (Some(by), Some(team), Some(press)) =
                        (words.first().and_then(|v| v.parse().ok()), words.get(2).and_then(|v| v.parse().ok()), words.get(6).and_then(|v| v.parse().ok()))
                    {
                        made.entry(w).or_default().push(Made::Frag { by, team, press });
                    }
                }
            }
            // The world files: each world's grenade bodies.
            let mut bodies: BTreeMap<u32, Vec<survarium::v026g::match_msgs::grenades::GrenadeBody>> = BTreeMap::new();
            for entry in std::fs::read_dir(out.join("w").join(hex)).expect("the world files").flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let Some(time) = name.split('_').nth(2).and_then(|t| t.parse::<u32>().ok()) else {
                    continue;
                };
                let bytes = std::fs::read(entry.path()).expect("a world file");
                bodies.entry(time).or_default().extend(survarium::v026g::match_msgs::grenades::find(&bytes, time));
            }
            // The match's smoke grenades (the table's) and all its grenades (the recording's grenade table).
            let smoke_ids: Vec<u32> = table
                .iter()
                .flatten()
                .filter(|((h, ..), _)| h == hex)
                .filter_map(|(_, (_, grenade))| *grenade)
                .collect();
            let grenade_ids: Vec<u32> = std::fs::read_to_string(out.join("worlds").join(hex).join("grenades.csv"))
                .unwrap_or_default()
                .lines()
                .skip(1)
                .filter_map(|row| row.split(',').nth(2)?.parse().ok())
                .collect();
            let blast_of: BTreeMap<u32, u32> = bodies.values().flatten().map(|b| (b.id.0, b.blast.0)).collect();
            let mut tracker = Tracker::new(crate::v026g::bots::objective::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries), &Side::of_bytes(&teams), &bots, vec![]);
            let mut last: BTreeMap<(usize, u32), (Placed, u32)> = BTreeMap::new();
            let mut dropped = Vec::new();
            let mut notes = Vec::new();
            let mut previous = 0;
            for &time in &world_times {
                // The polls between the worlds: a cloud's drop at its pour time.
                let mut polls: Vec<u32> = tracker.clouds().iter().map(|c| c.pours.0).filter(|&p| p > previous && p < time).collect();
                polls.push(time);
                polls.sort_unstable();
                for poll in polls {
                    tracker.launch_grenades(poll, Some(&*world));
                }
                for item in made.remove(&time).unwrap_or_default() {
                    match item {
                        Made::Thrown(cloud) => {
                            let from = spot_at(cloud.by, time).map_or(cloud.centre, |s| s.feet + Vec3::new(0.0, 1.73, 0.0));
                            tracker.add_thrown_cloud(cloud, time, from);
                        }
                        Made::Kept(cloud) => tracker.add_cloud(cloud),
                        Made::Frag { by, team, press } => {
                            let launched = press + TAP_LAUNCH_MS;
                            let Some(Spot { feet, yaw, pitch, .. }) = spot_at(by, launched).or_else(|| spot_at(by, time)) else {
                                continue;
                            };
                            let grenade = *Grenade::bots();
                            let flight = Flight::thrown_by(grenade, &Thrower { feet, crouched: false, launch_ms: TAP_LAUNCH_MS }, yaw, pitch);
                            let rest = flight.landing(&Mesh(&sight)).map_or_else(|| flight.position_at(flight.max_s), |l| l.rest);
                            tracker.add_listed_frag(LiveGrenade {
                                by,
                                side: Side::of_byte(team),
                                press,
                                phase: Phase::Flying { launched, lands: launched, rest },
                                grenade,
                                whose: if bots.get(by).copied().unwrap_or(false) { Whose::Bot } else { Whose::Human },
                            });
                        }
                    }
                }
                tracker.facts(WorldFacts { time, ..WorldFacts::default() });
                if let Some(found) = bodies.get(&time).filter(|b| !b.is_empty()) {
                    tracker.grenade_bodies(found, Some(&*world), time);
                }
                for cloud in tracker.clouds() {
                    let id = match cloud.placed {
                        Placed::Seen { id, .. } | Placed::LastSeen { id, .. } => id.0,
                        _ => 0,
                    };
                    last.insert((cloud.by, cloud.thrown.0), (cloud.placed, id));
                }
                for note in tracker.take_notes() {
                    if note.contains("dropped at its blast") {
                        dropped.push(note.clone());
                    }
                    notes.push(note);
                }
                previous = time;
            }
            let counts = tracker.smoke_columns();
            let sum = |c: [u32; 2]| c[0] + c[1];
            let (mut at_rest, mut moving, mut on_arc, mut dead_hand) = (0, 0, 0, 0);
            for (&(by, thrown), &(placed, id)) in &last {
                let kind = match placed {
                    Placed::Seen { .. } => {
                        at_rest += 1;
                        "rest"
                    }
                    Placed::LastSeen { .. } => {
                        moving += 1;
                        "moving"
                    }
                    Placed::Arc => {
                        on_arc += 1;
                        "arc"
                    }
                    Placed::DeadHand => {
                        dead_hand += 1;
                        "dead-hand"
                    }
                    Placed::Switch => "switch",
                    Placed::Mission => unreachable!("a throw's cloud is never a mission's smoke"),
                };
                let was_dropped = dropped.iter().any(|n| n.starts_with(&format!("smoke cloud by player {by} (")) && n.contains(&format!("at {} ms:", thrown + shape.fuse_ms)));
                if let Some(table) = &table {
                    let outcome = if was_dropped { "dropped" } else { kind };
                    match table.get(&(hex.to_string(), by, thrown + shape.fuse_ms)) {
                        None => wrong.push(format!("{hex} player {by} thrown {thrown}: not in the table")),
                        Some((status, grenade)) => {
                            *outcomes.entry((status.clone(), outcome)).or_default() += 1;
                            if grenade.is_some() && was_dropped {
                                wrong.push(format!("{hex} player {by} thrown {thrown}: a real cloud dropped ({status})"));
                            }
                            // The table's pairing is the live server's own where it put the cloud on a grenade: where
                            // that grenade's blast is not the cloud's predicted pour and this one's is to the 50 ms grid
                            // (a bot's blast is its press and the fuse), the table's is the doubtful one.
                            let pour = thrown + shape.fuse_ms;
                            let exact = |g: u32| blast_of.get(&g) == Some(&pour);
                            let table_doubtful = id != 0 && exact(id) && grenade.is_some_and(|g| !exact(g));
                            if table_doubtful {
                                eprintln!("  {hex} player {by} thrown {thrown}: on grenade {id} (blast {pour}, the pour), the table's {grenade:?} (blast {:?})", grenade.and_then(|g| blast_of.get(&g)));
                                *outcomes.entry((status.clone(), "on the exact blast")).or_default() += 1;
                            }
                            if id != 0 && grenade.is_some_and(|g| g != id) && !table_doubtful {
                                wrong.push(format!("{hex} player {by} thrown {thrown}: on grenade {id}, the table's {grenade:?}"));
                            }
                            if id != 0 && !smoke_ids.contains(&id) && grenade_ids.contains(&id) && !table_doubtful {
                                wrong.push(format!("{hex} player {by} thrown {thrown}: on grenade {id}, no smoke (a frag)"));
                            }
                        }
                    }
                }
                let _ = writeln!(per_cloud, "{hex}\t{by}\t{}\t{thrown}\t{kind}\t{id}\t{}", u8::from(!bots.get(by).copied().unwrap_or(true)), if was_dropped { "dropped" } else { "" });
            }
            let line = [last.len() as u32, at_rest, moving, on_arc, dropped.len() as u32, dead_hand, sum(counts.map(|c| c.late_paired)), sum(counts.map(|c| c.last_seen))];
            for (t, n) in totals.iter_mut().zip(line) {
                *t += n;
            }
            eprintln!(
                "{hex} {project}: clouds {}, at rest {at_rest}, last seen moving {moving}, on the arc {on_arc} (dropped {} of them), dead-hand {dead_hand}; late pairings {}, first placed moving {}",
                last.len(),
                dropped.len(),
                sum(counts.map(|c| c.late_paired)),
                sum(counts.map(|c| c.last_seen))
            );
            for note in dropped {
                eprintln!("  {note}");
            }
        }
        eprintln!(
            "all: clouds {}, at rest {}, last seen moving {}, on the arc {} (dropped {}), dead-hand {}; late pairings {}, first placed moving {}",
            totals[0], totals[1], totals[2], totals[3], totals[4], totals[5], totals[6], totals[7]
        );
        if let Ok(path) = std::env::var("SRP_SMOKE_REPLAY_OUT") {
            std::fs::write(path, per_cloud).expect("the per-cloud file");
        }
        if table.is_some() {
            eprintln!("outcome by the table's status:");
            for ((status, outcome), n) in &outcomes {
                eprintln!("  {status:16} -> {outcome:10} {n}");
            }
            assert!(wrong.is_empty(), "{} clouds against the table:\n{}", wrong.len(), wrong.join("\n"));
        }
    }
}
