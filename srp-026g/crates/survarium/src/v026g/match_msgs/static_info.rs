//! The static info, 0xE4: what a 0.26g match is started with
//! (`docs/notes/static_info.md`, all of it; layout §6).
//!
//! The message is `u8 local_player_index` and then a raw LZMA2 stream of
//! the match options, which decode to:
//!
//! ```text
//! 20 × player_profile     always 20; the places past N are empty
//! u8  map_id              a maps_dict id (its low byte when over a byte)
//! u8  N                   the roster size
//! u32 match id            the match's seed; not the lobby's match id
//! u16 match level         logged only
//! 28 × f32                score weights
//! 20 × u8                 squad ids
//! ```
//!
//! The client reads the fields above and nothing after them; srp's block
//! after them ("SRPX", then tagged entries) is read by exe patches only:
//! tag 2 is the Blackout flag (patch 65, `docs/notes/blackout.md`; its
//! reader is at the two calls of `match_options::deserialize`, 0x27B928 and
//! 0x1F096C), tag 3 a free-for-all's kill target, tag 4 a map id over a
//! byte (patch 154), tag 5 the players' faces (`face-choice.md`), tag 6
//! Freeze Tag (patch 160), tag 7 each place's mode notice (patch 214,
//! `mode_introductions.md`), tag 8 a private room's match (patch 156,
//! the collision view: `collision-view.md`), tag 12 a match that plays from
//! its first entry (patch 310, [`Start`]), tag 13 a shooting range's (its weapon desk,
//! `shooting-range-desk.md`), tag 14 a mission's, with its tables (tags 15 and 16,
//! [`mission_rule::tables`]); tag 1 is kept for team damage (#370).
//!
//! The client checks nothing of this: a string, a kit or an item too many
//! writes over its memory, an item the dictionary lacks crashes it later.
//! So [`StaticInfo::new`] refuses what the client cannot hold, and
//! [`parse_options`] reads the bytes back the way the client does, for
//! tests.
//!
//! The profile body (team … items) is the lobby's account body too
//! (`lobby.md` §2.5; the same client function 0x1F1070).

use std::sync::Arc;

use mission_rule::{Layout, Tables};

use super::super::dictionary::{Dictionary, MapId, PROFILE_SLOTS};
use super::super::faces::{Face, Faces};
use super::super::loadouts::{self, Loadout, POCKET_SLOTS};
use super::super::skills::{MODIFIERS, write_modifier_block};
use super::super::item_params::{self, ItemClass};
use super::super::{lzma2, maps};
use srp_validate::world::{self, AMMO_SLOTS, Ammo, Body, Gun, Held, Item, Measure, WEAPON_SLOTS};
use super::snapshot::event;
use super::{MAX_PLAYERS, ServerMessage};
use quick_order::{Index, Order};

/// A profile holds 3 kits.
pub const MAX_KITS: usize = 3;
/// A profile's item table holds 69 items.
pub const MAX_ITEMS: usize = 69;
/// Name buffers are 64 bytes.
pub const MAX_NAME: usize = 63;
/// The clan abbreviation's buffer is 15 bytes.
pub const MAX_CLAN: usize = 14;
/// An item holds 8 modifications and 3 upgrades inline; more is a fatal
/// assert.
pub const MAX_MODIFICATIONS: usize = srp_validate::messages::MAX_MODIFICATIONS;
pub const MAX_UPGRADES: usize = 3;
/// Score events, each with a weight.
pub const SCORE_EVENTS: usize = 28;
/// The client decodes the options into a buffer of this size.
pub const OPTIONS_BUFFER: usize = 0x578A0;
/// What one transport message carries at most: 255 parts of at least 483
/// bytes (`transport.md` §5).
pub const MAX_MESSAGE: usize = 255 * 483;

/// The new-player protection value that protects nothing: the damage
/// factor is `max(0, 1 − 0.1 × value)`.
pub const NO_PROTECTION: u32 = 10;

/// A kit the player may use in the match: the client loads a player
/// resource only for these.
pub const KIT_USABLE: u8 = 0;
/// A kit that is not loaded in the match (the kit's constructor default,
/// and what the lobby calls a premium kit). The client makes a player
/// object only for a kit of state 0 (0x2CC684..0x2CC7C7), and a kit
/// choice (0xDE, relayed as 0xF3) for a kit without one changes nothing
/// on any client (0x3217CC: `cmp dword [slot + kit*4], 0`). PROVEN.
pub const KIT_NOT_LOADED: u8 = 2;
/// A whole item's condition [LIKELY: the lobby shows `value × 0.0001`].
pub const FULL_CONDITION: u32 = 1_000_000;

/// Weights of the 28 score events for the scoreboard. They count score
/// only, not the winner. The original server's values are not in the
/// client or its data (PROVEN: the options' weights are only read from
/// the wire, 0x1F0EE5, and used at 0x26DBD6 / 0x26DC77; no config lists
/// per-event numbers).
///
/// Three are sourced (the wiki's "Activity Rewards" of February 2015,
/// 0.26i; `progression_sources.md` §1): a kill 10, an assist 5, a stolen
/// battery 35. The two results screens of the time fit the first two (the
/// score less 10 a kill and 5 a help is small and positive in both). The
/// stolen battery is event 17 [LIKELY]: the credit for a battery that was
/// the enemy's, shared out among those who carried it when it is put into
/// the container (`snapshot_rules.md` §3.1); the client counts it in
/// hundredths and weighs it × 0.01, so a battery stolen alone scores 35.
///
/// The others are srp's own: the weights chosen for 0.21d divided by ten,
/// as they were ten times this scale (a kill was 100). 24..=27 (solo
/// battery delivery, grenade kill, stolen battery brought home, a new
/// player's match: `snapshot::event`) stay 0, so that a new event changes
/// nobody's score until the owner sets a weight; 26 would count a stolen
/// battery a second time.
///
/// The match pays by the score of the events that are no kill and no help
/// (`session::v026g::pay`), with these same weights.
///
/// An anomaly's artefact scores [`ARTEFACT_SCORE`] taken into an empty
/// artefact slot and [`ARTEFACT_SCORE_SLOTS_FULL`] with every slot full
/// (the owner, 2026-10-29; `docs/notes/artefact-score.md`): the game counts
/// event 5 for each, exe patch 80 counts event 16 too for the first.
///
/// A battery (the owner, 2026-11-01; `docs/notes/battery_credit.md`): found
/// 5, put in 5, a delivery's share 5 (event 6, in hundredths), and 2 a 10 m
/// it was brought nearer its container in its life (exe patch 92: event 6,
/// paid at the delivery).
pub const SCORE_WEIGHTS: [f32; SCORE_EVENTS] = [
    10.0, // kill (sourced)
    5.0,  // assist (sourced)
    0.0,  // death
    0.0,  // suicide
    0.0,  // team kill
    ARTEFACT_SCORE_SLOTS_FULL, // artefact (every one an anomaly gives)
    5.0,  // bring victory item (x0.01 by the client): a delivery's share 5; patch 92: 2 a 10 m of progress, paid at the delivery
    2.5,  // teammate cure
    2.5,  // teammate rescue
    2.5,  // revenge
    5.0,  // victory item carrier kill
    0.0,  // participating
    0.0,  // won
    2.5,  // melee kill
    2.5,  // silent kill
    2.5,  // headshot kill
    ARTEFACT_SCORE - ARTEFACT_SCORE_SLOTS_FULL, // an artefact into an empty slot (patch 80)
    35.0, // steal victory item (x0.01) (sourced)
    10.0, // recover victory item (x0.01)
    5.0,  // victory item found (the owner, 2026-11-01)
    5.0,  // put victory item in container
    2.5,  // entrap enemy
    0.0,  // bullet fired
    0.0,  // bullet hit
    0.0,  // solo battery delivery
    0.0,  // grenade kill
    0.0,  // stolen battery brought home
    0.0,  // a new player's match
];

/// An anomaly's artefact taken into an empty artefact slot: event 5 and
/// event 16 together (the owner, 2026-10-29).
pub const ARTEFACT_SCORE: f32 = 15.0;
/// An anomaly's artefact taken with every artefact slot full (it takes the
/// first slot's place): event 5 alone. Less, so that a player hands one to
/// a teammate first (the owner, 2026-10-29).
pub const ARTEFACT_SCORE_SLOTS_FULL: f32 = 5.0;

/// What Research (mode 5) weighs otherwise: its rule counts a unit's
/// capture in event 6 and a neutralisation in event 18 (hundredths, a
/// player's share of the 100 a capture gives), and a "kill invader" in
/// event 10 (`research_mode.md`, "Score events"). The weights are 0.27d's
/// awards (`gameplay/awards/events.options`: `capture_the_point` 30,
/// `kill_invader` 10): a whole capture or neutralisation scores 30.
pub const RESEARCH_WEIGHTS: [(usize, f32); 3] = [
    (event::RESEARCH_CAPTURE, 30.0),
    (event::RESEARCH_NEUTRALISE, 30.0),
    (event::KILL_INVADER, 10.0),
];

/// What Artifact Hunt (mode 13) weighs otherwise: its rule counts the
/// deliverer's `put_victory_artefact_in_container` in event 20 (by ones) and
/// each carrier's `bring_victory_artefact`, his share of the way, in event 6
/// (hundredths of the delivery's whole); the weights are 0.46c2's
/// (`artefact_hunt.md`, "Rules": score 10 and 50). A delivery scores its
/// team 60.
pub const ARTEFACT_HUNT_WEIGHTS: [(usize, f32); 2] = [
    (event::PUT_VICTORY_ITEM_IN_CONTAINER, 10.0),
    (event::BRING_VICTORY_ITEM, 50.0),
];

/// What Catch the Battery (mode 19) weighs otherwise (`catch-the-battery.md`, "Score"): its rule
/// counts event 20 (by ones) each time a place's held time crosses a mark of 10 s
/// (`catch_battery_rule::MARK_MS`), [`CATCH_BATTERY_MARK`] each, 60 for a whole win's 12; and the
/// game's carrier kill (event 10, counted when a battery's carrier is killed) weighs nothing: a
/// kill of the carrier is a kill, Free for all's 10.
pub const CATCH_BATTERY_WEIGHTS: [(usize, f32); 2] = [
    (event::PUT_VICTORY_ITEM_IN_CONTAINER, CATCH_BATTERY_MARK),
    (event::CARRIER_KILL, 0.0),
];

/// What a mark of 10 s held (event 20) scores in Catch the Battery.
pub const CATCH_BATTERY_MARK: f32 = 5.0;

/// What Freeze Tag (mode 12) weighs otherwise: a thaw (event 14, counted
/// for each fighting teammate within reach of the body thawed) scores as a
/// kill (the owner, 2026-11-21: "kill rn is fine").
pub const FREEZE_TAG_WEIGHTS: [(usize, f32); 1] = [(event::THAW, SCORE_WEIGHTS[event::KILL])];

/// A kill in Team Deathmatch scores this many times its weight: there a
/// kill is the only way to earn (the owner, 2026-11-04).
pub const TDM_KILL_FACTOR: f32 = 3.0;

/// The weights of a match of `game_mode`: `weights`, with Research's own
/// in mode 5, Freeze Tag's in mode 12, Artifact Hunt's in mode 13, Catch the Battery's in mode 19
/// and a Team Deathmatch kill
/// [`TDM_KILL_FACTOR`] times its weight in mode 4. The other modes play
/// with `weights` as they are.
pub fn weights_of(game_mode: maps::RuleMode, weights: [f32; SCORE_EVENTS]) -> [f32; SCORE_EVENTS] {
    let mut weights = weights;
    let own: &[(usize, f32)] = match game_mode {
        maps::RuleMode::Research => &RESEARCH_WEIGHTS,
        maps::RuleMode::ArtefactHunt => &ARTEFACT_HUNT_WEIGHTS,
        maps::RuleMode::FreezeTag => &FREEZE_TAG_WEIGHTS,
        maps::RuleMode::CatchTheBattery => &CATCH_BATTERY_WEIGHTS,
        _ => &[],
    };
    for &(event, weight) in own {
        weights[event] = weight;
    }
    if game_mode == maps::RuleMode::TeamDeathmatch {
        weights[event::KILL] *= TDM_KILL_FACTOR;
    }
    weights
}

/// srp's weights for a match of `game_mode` ([`SCORE_WEIGHTS`],
/// [`weights_of`]).
pub fn score_weights(game_mode: maps::RuleMode) -> [f32; SCORE_EVENTS] {
    weights_of(game_mode, SCORE_WEIGHTS)
}

/// An upgrade on an item: `u32 id, u32, u64, u8 param`. Only the id and
/// the param are understood.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Upgrade {
    pub id: u32,
    pub unknown_4: u32,
    pub unknown_8: u64,
    pub param: u8,
}

impl Upgrade {
    /// The same record as an account holds it, by which a weapon's kit is read (`weapon_kit::unpack`).
    pub fn record(&self) -> super::super::lobby::Upgrade {
        let Self { id, unknown_4: a, unknown_8: value, param } = *self;
        super::super::lobby::Upgrade { id, a, value, param }
    }
}

/// An item of a profile's table (`inventory_item_descr`, 0x1F1350).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchItem {
    /// The item's own id.
    pub instance_id: u32,
    /// 0 is an empty entry: nothing after it is written.
    pub dict_id: u16,
    /// A stack's count; anything else's condition ([`FULL_CONDITION`]).
    pub condition_or_stack: u32,
    /// Written for items that are no stack.
    pub repair_time: u32,
    pub reroll_time: u32,
    /// `(id, state)`: a modification (false) or a defect (true). The
    /// client looks the id up in its table of that kind and crashes if it
    /// is not there (`super::super::modifications`).
    pub modifications: Vec<(u32, bool)>,
    pub upgrades: Vec<Upgrade>,
}

/// One of a profile's kits.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchKit {
    /// [`KIT_USABLE`], or 2 (the client's default; GUESS locked).
    pub state: u8,
    pub id: u32,
    /// Empty: the client shows its own default name.
    pub name: String,
    /// By slot: `(index into the profile's items, count)`. A count of 0
    /// is skipped by the client. Its pockets are packed ([`MatchKit::new`]).
    pub slots: [Option<(u16, u16)>; PROFILE_SLOTS],
    /// The 68 modifiers the kit's skills give
    /// (`skills::SkillsTree::modifiers`); zeros are not written.
    pub modifiers: [f32; MODIFIERS],
    /// Which quick place each quick key uses, its pockets the match's (packed): srp's block entry
    /// [`SRPX_QUICK_KEYS`], by which exe patch 256 maps the player's own keys and hud
    /// (`quick-slots.md`); not a part of the kit on the wire.
    pub quick_order: Order,
}

impl MatchKit {
    /// A kit of `slots` as the match can hold it: its pockets
    /// ([`POCKET_SLOTS`]) packed, the held ones moved to the first pockets
    /// in their order, so that no empty pocket comes before a held one.
    ///
    /// The game puts a kit's artefact slots at its first empty quick slot
    /// (`inventory::setup_from_profile` 0x2FD1C3..0x2FD2A5: the first of
    /// 13..18 with no object, then `artefact_slots` of them), over any
    /// pocket after it. A player state saves those slots' ids from whatever
    /// object they hold (0x2FE460: an item's byte +27Eh) and then the items;
    /// reading it puts the artefact of each id, or none, into those slots
    /// (0x2FE624..0x2FE6C6) before the items are read, so the pocket's item
    /// is not read and every field after it is read out of place. A world
    /// with such a player, or the game's own history of one (a rollback),
    /// ends the game. PROVEN: match 0x55809714 (2026-11-07), place 8's kit
    /// 2 with pocket 13 empty and a smoke grenade in 14
    /// (`docs/notes/static_info.md`, "A kit's pockets must be packed").
    pub fn new(
        state: u8,
        id: u32,
        name: String,
        slots: [Option<(u16, u16)>; PROFILE_SLOTS],
        modifiers: [f32; MODIFIERS],
    ) -> Self {
        Self::ordered(state, id, name, slots, modifiers, Order::DEFAULT)
    }

    /// [`MatchKit::new`] with the kit's quick keys, `order` naming the kit's own pockets: a pocket
    /// that holds an item is named by the match's pocket it is packed to, an empty one by none.
    pub fn ordered(
        state: u8,
        id: u32,
        name: String,
        mut slots: [Option<(u16, u16)>; PROFILE_SLOTS],
        modifiers: [f32; MODIFIERS],
        order: Order,
    ) -> Self {
        let held_pockets: Vec<u8> = (0..POCKET_SLOTS.len() as u8)
            .filter(|&at| slots.get(usize::from(POCKET_SLOTS[usize::from(at)])).is_some_and(Option::is_some))
            .collect();
        let quick_order = order.pockets_moved(|pocket| {
            let rank = held_pockets.iter().position(|&at| at == pocket.get())?;
            Index::parse(rank as u8)
        });
        let mut held = POCKET_SLOTS
            .map(|pocket| slots.get_mut(usize::from(pocket)).and_then(Option::take))
            .into_iter()
            .flatten();
        for pocket in POCKET_SLOTS {
            if let Some(slot) = slots.get_mut(usize::from(pocket)) {
                *slot = held.next();
            }
        }
        Self {
            state,
            id,
            name,
            slots,
            modifiers,
            quick_order,
        }
    }

    /// The first empty pocket a held one comes after: a kit no match can
    /// hold ([`MatchKit::new`]).
    fn pocket_gap(&self) -> Option<u8> {
        let held = |pocket: u8| {
            self.slots
                .get(usize::from(pocket))
                .is_some_and(Option::is_some)
        };
        let empty = POCKET_SLOTS.into_iter().find(|&pocket| !held(pocket))?;
        POCKET_SLOTS
            .into_iter()
            .any(|pocket| pocket > empty && held(pocket))
            .then_some(empty)
    }

    /// A usable kit with nothing in it.
    pub fn empty(id: u32, name: &str) -> Self {
        Self {
            state: KIT_USABLE,
            id,
            name: name.to_owned(),
            slots: [None; PROFILE_SLOTS],
            modifiers: [0.0; MODIFIERS],
            quick_order: Order::DEFAULT,
        }
    }
}

/// One roster place.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchProfile {
    /// 0 or 1: the maps have spawn points for those two.
    pub team: u8,
    pub name: String,
    /// The clan abbreviation, shown as `[tag] name`; empty for none.
    pub clan_tag: String,
    /// [`NO_PROTECTION`] for none.
    pub protection: u32,
    pub kits: Vec<MatchKit>,
    /// The table the kits' slots index.
    pub items: Vec<MatchItem>,
    /// The squad table's byte for this place, not a part of the profile
    /// on the wire: players with the same non-zero id are a squad.
    pub squad: u8,
    /// The face it is drawn with (`face-choice.md`): srp's block's faces
    /// entry ([`SRPX_FACES`]), not a part of the profile on the wire.
    pub face: Face,
    /// Whether the place's own hud shows its match's mode notice
    /// (`mode_introductions.md`): srp's block's notices entry
    /// ([`SRPX_NOTICES`]), written in a mode that has a notice
    /// ([`maps::GameMode::notice`]) and only there; not a part of the
    /// profile on the wire.
    pub notice: Notice,
}

/// A place's mode notice ([`MatchProfile::notice`]): the lobby's word, by
/// the account's matches of the mode before (its first three show it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notice {
    /// Not shown: the account has had its three, or the match is no
    /// account's (a server's bot, a recording converted).
    #[default]
    Skipped,
    Shown,
}

impl Notice {
    /// Its byte in the notices entry.
    const fn byte(self) -> u8 {
        match self {
            Self::Skipped => 0,
            Self::Shown => 1,
        }
    }

    fn of_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Skipped),
            1 => Some(Self::Shown),
            _ => None,
        }
    }
}

impl MatchProfile {
    /// The kit of this number, if the match loads it: its games make no body for any other.
    pub fn loaded_kit(&self, number: usize) -> Option<&MatchKit> {
        self.kits.get(number).filter(|kit| kit.state == KIT_USABLE)
    }

    /// Its kits' quick keys, a kit it lacks the default ([`SRPX_QUICK_KEYS`]).
    pub fn quick_keys(&self) -> [Order; MAX_KITS] {
        core::array::from_fn(|at| self.kits.get(at).map_or(Order::DEFAULT, |kit| kit.quick_order))
    }

    /// A player with one usable kit holding `loadout`, each item whole and
    /// with no modifications; the items' ids count up from
    /// `first_instance_id`.
    pub fn from_loadout(
        name: &str,
        team: u8,
        loadout: &Loadout,
        modifiers: [f32; MODIFIERS],
        dictionary: &Dictionary,
        first_instance_id: u32,
    ) -> Self {
        Self::from_loadouts(
            name,
            team,
            &[loadout],
            modifiers,
            dictionary,
            first_instance_id,
        )
    }

    /// A player with a usable kit for each of `loadouts` (ids 1 on, at
    /// most [`MAX_KITS`]), each with items of its own (no item is in two
    /// kits, so each kit's ammo is its own), whole and with no
    /// modifications; the items' ids count up from `first_instance_id`. A
    /// stack's item holds its `stored` units (`amount_in_storage`: the
    /// client refills the slot from it at each spawn, 0x2FCB70), at least
    /// the slot's. Every kit carries the skills' `modifiers` and, a kit that wears a whole armour
    /// set, the set's bonus ([`loadouts::kit_block`]).
    pub fn from_loadouts(
        name: &str,
        team: u8,
        loadouts: &[&Loadout],
        modifiers: [f32; MODIFIERS],
        dictionary: &Dictionary,
        first_instance_id: u32,
    ) -> Self {
        let kits = loadouts.iter().map(|&loadout| (loadout, modifiers));
        Self::from_kits(name, team, kits, dictionary, first_instance_id)
    }

    /// As [`MatchProfile::from_loadouts`], but each kit carries skills of its own: whoever plays the place in one kit is
    /// not who plays it in another.
    pub fn from_kits<'a>(
        name: &str,
        team: u8,
        loadouts: impl IntoIterator<Item = (&'a Loadout, [f32; MODIFIERS])>,
        dictionary: &Dictionary,
        first_instance_id: u32,
    ) -> Self {
        let mut items = Vec::new();
        let mut kits = Vec::new();
        for (index, (loadout, modifiers)) in loadouts.into_iter().take(MAX_KITS).enumerate() {
            let mut slots = [None; PROFILE_SLOTS];
            for item in &loadout.items {
                let Some(slot) = slots.get_mut(usize::from(item.slot)) else {
                    continue;
                };
                let is_stack = dictionary.is_stack(item.dict_id);
                let count = if is_stack { item.count } else { 1 };
                *slot = Some((items.len() as u16, count.min(u32::from(u16::MAX)) as u16));
                items.push(MatchItem {
                    instance_id: first_instance_id.wrapping_add(items.len() as u32),
                    dict_id: item.dict_id,
                    condition_or_stack: if is_stack {
                        item.stored.max(item.count)
                    } else {
                        FULL_CONDITION
                    },
                    modifications: item.mods.iter().map(|&id| (id, false)).collect(),
                    ..MatchItem::default()
                });
            }
            kits.push(MatchKit::new(
                KIT_USABLE,
                index as u32 + 1,
                String::new(),
                slots,
                loadouts::kit_block(&modifiers, loadout.items.iter().map(|item| item.dict_id)),
            ));
        }
        Self {
            team,
            name: name.to_owned(),
            clan_tag: String::new(),
            protection: NO_PROTECTION,
            kits,
            items,
            squad: 0,
            face: Face::DEFAULT,
            notice: Notice::Skipped,
        }
    }

    /// Without the items no kit holds, the kits' indices following. An index past the table
    /// stays past it.
    pub fn drop_unheld(&mut self) {
        let held: Vec<bool> = (0..self.items.len())
            .map(|index| {
                self
                    .kits
                    .iter()
                    .flat_map(|kit| kit.slots.iter().flatten())
                    .any(|&(at, _)| usize::from(at) == index)
            })
            .collect();
        // An item's new index: the held ones before it.
        let moved: Vec<u16> = held
            .iter()
            .scan(0u16, |next, &held| {
                let index = *next;
                *next += u16::from(held);
                Some(index)
            })
            .collect();
        let mut keep = held.iter();
        self
            .items
            .retain(|_| keep.next().copied().unwrap_or(false));
        for kit in &mut self.kits {
            for (index, _) in kit.slots.iter_mut().flatten() {
                if let Some(&to) = moved.get(usize::from(*index)) {
                    *index = to;
                }
            }
        }
    }

    /// The place's grenades and traps in a world's game objects, in the
    /// order the game binds them (`srp_validate::world::objects`): its
    /// usable kits in order (each has a player object, 0x321820), each
    /// kit's slots in order (0x2FC7D0), one object for each of the slot's
    /// count of a grenade set or a trap set (0x309EC0, 0x3067A0). An item
    /// the data does not have is no grenade and no trap.
    pub fn held(&self) -> impl Iterator<Item = Held> + '_ {
        self.kits
            .iter()
            .take(MAX_KITS)
            .filter(|kit| kit.state == KIT_USABLE)
            .flat_map(|kit| kit.slots.iter().flatten())
            .flat_map(|&(index, count)| {
                let class = self
                    .items
                    .get(usize::from(index))
                    .and_then(|item| item_params::item_params(item.dict_id))
                    .map(|params| params.class);
                // Every class named: one a new data type adds is placed here
                // or there by whoever adds it, never left out by a default.
                let held = match class {
                    Some(ItemClass::GrenadeSet) => Some(Held::Grenade),
                    Some(ItemClass::TrapSet) => Some(Held::Trap),
                    None
                    | Some(
                        ItemClass::Untyped
                        | ItemClass::Medkit { .. }
                        | ItemClass::OxygenTank
                        | ItemClass::Artefact(_)
                        | ItemClass::Armor
                        | ItemClass::Scope
                        | ItemClass::Ammunition
                        | ItemClass::Booster,
                    ) => None,
                };
                held.into_iter()
                    .flat_map(move |held| std::iter::repeat_n(held, usize::from(count)))
            })
    }
}

impl MatchProfile {
    /// Kit `kit`'s inventory as the game makes its objects
    /// (`inventory_cook::on_subresources_loaded` 0x2C75B0), in slot order,
    /// as a player's state saves them (`srp_validate::world::Inventory`): a
    /// weapon slot's gun, an ammo slot's stack of a count over 0, any other
    /// slot's item by its class. A kit with no player object has none. An
    /// item the game makes no object of in its slot (an artefact, a scope,
    /// an item of no class out of a weapon slot) is an error: what the game
    /// would read there is not known.
    pub fn inventory(
        &self,
        kit: usize,
        dictionary: &Dictionary,
    ) -> Result<Vec<Item<'static>>, String> {
        let Some(kit) = self.loaded_kit(kit) else {
            return Ok(Vec::new());
        };
        let entry = |index: u16| self.items.get(usize::from(index)).filter(|item| item.dict_id != 0);
        let mut objects = Vec::new();
        for (slot, held) in kit.slots.iter().enumerate() {
            let Some((index, count)) = *held else {
                continue;
            };
            let Some(item) = entry(index) else {
                continue;
            };
            let slot = slot as u8;
            let params = item_params::item_params(item.dict_id);
            let body = if WEAPON_SLOTS.contains(&slot) {
                let Some(gun) = params.and_then(|params| params.gun) else {
                    return Err(format!("the gun {} of slot {slot} has no states", item.dict_id));
                };
                // Its ammo list: the kit's ammo slots, in their order, that
                // hold a stack the gun takes (0x2C7739..0x2C792C), at most 8.
                let ammo = AMMO_SLOTS
                    .iter()
                    .filter_map(|&ammo| kit.slots.get(usize::from(ammo)).copied().flatten())
                    .filter(|&(index, count)| {
                        count > 0
                            && entry(index).is_some_and(|ammo| dictionary.compatible(item.dict_id, ammo.dict_id))
                    })
                    .count()
                    .min(8) as u8;
                Body::Weapon(Gun {
                    states: gun.states,
                    chamber: gun.chamber,
                    mechanism: gun.mechanism,
                    ammo: Ammo::Kit(ammo),
                })
            } else if AMMO_SLOTS.contains(&slot) {
                if count == 0 {
                    continue;
                }
                // A grenade set there is one all the same (a throw may name it).
                match params.map(|params| params.class) {
                    Some(ItemClass::GrenadeSet) => Body::GrenadeSet,
                    _ => Body::None,
                }
            } else {
                match params.map(|params| params.class) {
                    Some(ItemClass::Medkit { influences }) => Body::Medkit { influences },
                    Some(ItemClass::OxygenTank) => Body::OxygenTank,
                    Some(ItemClass::GrenadeSet) => Body::GrenadeSet,
                    Some(
                        ItemClass::Armor
                        | ItemClass::Booster
                        | ItemClass::TrapSet
                        | ItemClass::Ammunition,
                    ) => Body::None,
                    // Every class named (as in `held`): no default.
                    other @ (None
                    | Some(ItemClass::Untyped | ItemClass::Artefact(_) | ItemClass::Scope)) => {
                        return Err(format!(
                            "item {} of slot {slot} is {other:?}: no object of a kit",
                            item.dict_id
                        ));
                    }
                }
            };
            objects.push(Item {
                slot,
                measure: if dictionary.is_stack(item.dict_id) {
                    Measure::Amount
                } else {
                    Measure::Condition
                },
                body,
            });
        }
        Ok(objects)
    }
}

/// The match options.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchOptions {
    /// The roster, by place: N is its length. The wire's other places are
    /// written empty.
    pub players: Vec<MatchProfile>,
    /// The map, and with it the mode: a Blackout map's options carry srp's
    /// Blackout entry (tag 2; exe patch 65, `docs/notes/blackout.md`: no
    /// interface for anyone, the players' markers on Tab).
    pub map: maps::MatchMap,
    /// What the client logs as `Match id`: the seed of the match's
    /// anomalies, victory items and player objects. It must not be the id
    /// the lobby's `82` gives (`lobby::client_rules::connects_to_match`).
    pub match_id: u32,
    pub match_level: u16,
    pub score_weights: [f32; SCORE_EVENTS],
    /// Whose room the match is: a room's with a PIN carries srp's private
    /// room entry (tag 8; exe patch 156: the collision view).
    pub privacy: Privacy,
    /// An Arms Race match's ladder (`arms-race.md`): Some exactly on a map of
    /// [`maps::GameMode::ArmsRace`], whose options carry it as srp's entry [`SRPX_ARMS_RACE`]; the
    /// match server draws it at the match's creation ([`super::super::arms_race::draw`]).
    pub ladder: Option<super::super::arms_race::Ladder>,
    /// A Faction Wars match's two factions, team 0's and team 1's (`faction-wars.md`): only on a map
    /// of [`maps::GameMode::FactionWars`], whose options carry them in its entry [`SRPX_BLACKOUT`]
    /// (exe patch 65 tells the hud, which heads each team's column of the Tab list with its
    /// faction). They come from the winning room card or the solo match's draw. None
    /// there: a recording made before they were sent.
    pub factions: Option<[u8; 2]>,
    /// When its play begins: a match made for one place carries srp's entry
    /// [`SRPX_START_AT_ONCE`] (exe patch 310).
    pub start: Start,
    /// What the match is beyond its mode, which its worlds are read and checked with too. A shooting
    /// range exactly on a range's map ([`maps::MapMode::beyond_mode`], the entry [`SRPX_RANGE`]); a
    /// mission exactly on a map of [`maps::GameMode::Mission`] (the entries of its tables).
    pub kind: OptionsBeyond,
}

/// What a match is beyond its mode, with what it needs to be that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionsBeyond {
    /// A match of its mode and nothing else.
    Plain,
    /// A shooting range.
    Range,
    /// A mission, whose rule names rows of these tables.
    Mission(Arc<Tables>),
}

impl OptionsBeyond {
    /// What its worlds are read and checked with.
    pub fn world(&self) -> world::WorldBeyond<'_> {
        match self {
            OptionsBeyond::Plain => world::WorldBeyond::Plain,
            OptionsBeyond::Range => world::WorldBeyond::Range,
            OptionsBeyond::Mission(tables) => world::WorldBeyond::Mission(tables),
        }
    }
}

/// When a match's play begins, as its games are told: decided once, when the
/// match is made, and the same in every static info of it (a late joiner's
/// too, and a replay's), whatever its roster has grown to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Start {
    /// After the mode's countdown (`countdown_time`, 20 s), which gives the
    /// others the time to load in. No entry.
    #[default]
    Countdown,
    /// With the first entry: a match made for one place has nobody to wait
    /// for (the owner, 2026-12-06: "awaiting match in 1vs0 should not happen
    /// at all"). The entry [`SRPX_START_AT_ONCE`]: the games' time rule and
    /// the server's copy count down 0 s ([`super::rules::TimelimitParams::of`]).
    AtOnce,
}

impl Start {
    /// Of a match made with `places` roster places: at once for one place,
    /// the only one whose player waits for nobody.
    pub fn of_roster(places: usize) -> Self {
        if places == 1 { Self::AtOnce } else { Self::Countdown }
    }
}

/// Whose room a match is, as its games are told (`collision-view.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Privacy {
    /// Any other: an open room's (Play's), a clan match, Player vs Bots, a
    /// recording converted. No entry.
    #[default]
    Public,
    /// A room's with a PIN, with bots or without (`rooms.md`): the entry
    /// [`SRPX_PRIVATE_ROOM`].
    PrivateRoom,
}

/// srp's block after the options: its magic, then tagged entries
/// `{u8 tag, u8 len, len bytes}`.
pub const SRPX_MAGIC: &[u8; 4] = b"SRPX";
/// Blackout's interface policy, `{2, 1, 1}` for regular Blackout and `{2, 3, 2, team 0's faction,
/// team 1's faction}` for Faction Wars ([`MatchOptions::factions`]; `{2, 1, 2}` in a recording made
/// before the factions were sent).
pub const SRPX_BLACKOUT: u8 = 2;
/// The factions a Faction Wars entry may name: the four with traders and a uniform (factions_dict
/// 1 to 4), whose emblems the hud has. srp-validate's clients' check holds the same.
pub const WAR_FACTIONS: core::ops::RangeInclusive<u8> = 1..=4;

/// Whether a Faction Wars entry may name `factions`: two of [`WAR_FACTIONS`], not the same.
fn war_factions([a, b]: [u8; 2]) -> bool {
    a != b && WAR_FACTIONS.contains(&a) && WAR_FACTIONS.contains(&b)
}
/// The entry of a free-for-all's options ([`maps::GameMode::FreeForAll`]):
/// the kills that win (`kills_to_win`), a u16, never 0. The client's
/// free-for-all patch shows it on the hud.
pub const SRPX_FREE_FOR_ALL: u8 = 3;
/// The entry of a map id over a byte ([`MapId::over_a_byte`]): the whole
/// id, a u16; the options' `map_id` is its low byte. Exe patch 154 makes the
/// client load the whole id.
pub const SRPX_MAP_ID: u8 = 4;
/// The faces entry (exe patch `faces`, `face-choice.md`): one byte a place,
/// each place's face: the roster's in the options, the one place's after a
/// late joiner's profile (`late_join::Prepare`). Sent only when a face is
/// not 0: no entry is every face 0.
pub const SRPX_FACES: u8 = 5;
/// The entry of a Freeze Tag map's options ([`maps::GameMode::FreezeTag`]): one
/// byte, 1 (exe patch 160, `freeze-tag.md`).
pub const SRPX_FREEZE_TAG: u8 = 6;
/// The notices entry (exe patch 214, `mode_introductions.md`): one byte a
/// place, 1 when the place's own hud shows the mode's notice, else 0. Sent
/// in every match of a mode that has a notice ([`maps::GameMode::notice`]),
/// in no other: a game that finds none (an older server) shows it.
pub const SRPX_NOTICES: u8 = 7;
/// The entry of a private room's match ([`Privacy::PrivateRoom`]), its one
/// byte 1: exe patch 156 draws the collision view only in such a match or
/// in a replay; none: any other match, or an older server's.
pub const SRPX_PRIVATE_ROOM: u8 = 8;
/// The quick keys entry (exe patch 256, `quick-slots.md`): [`QUICK_KEYS_PLACE`] bytes a place,
/// each of its three kits' [`Order`] ([`Order::nibbles`], a kit it lacks the default), the pockets
/// the match's. Sent only when an order is not the default; none: every kit the game's own order.
pub const SRPX_QUICK_KEYS: u8 = 9;
/// The entry of a Catch the Battery map's options ([`maps::GameMode::CatchTheBattery`]): one byte
/// of 1, which puts the free-for-all exe patch in its state of own sides without a kill target (its
/// spawns, spawn history and voice for all; `catch-the-battery.md`, "Free for all's part").
pub const SRPX_CATCH_BATTERY: u8 = 10;
/// The entry of an Arms Race map's options ([`maps::GameMode::ArmsRace`]): its ladder,
/// `{11, 91, arms_race_rule::Ladder::bytes}` (exe patch 279 and srp-validate read it).
pub const SRPX_ARMS_RACE: u8 = super::super::arms_race::Ladder::TAG;
/// The entry of a match that plays from its first entry ([`Start::AtOnce`]), its one byte 1: exe
/// patch 310 builds the time rule with a countdown of 0 s; none: the mode's countdown.
pub const SRPX_START_AT_ONCE: u8 = 12;
/// The entry of a shooting range's options (a range map's, [`maps::MapMode::is_range`]), its one
/// byte 1: its rules carry the weapon desk and its players' records may name a desk build (exe
/// patch 85's desk and srp-validate read it, `shooting-range-desk.md`).
pub const SRPX_RANGE: u8 = 13;
/// A place's bytes of [`SRPX_QUICK_KEYS`]: three a kit.
pub const QUICK_KEYS_PLACE: usize = 3 * MAX_KITS;

/// Why options cannot go to a client, or why bytes are no options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StaticInfoError {
    /// No players, or more than 20.
    Roster(usize),
    /// Not a map and mode the client can load.
    Map(MapId),
    /// A player's team is not its mode's: not 0 or 1, or in a free-for-all
    /// not the place's own side.
    Team { player: usize, team: u8 },
    /// A player's name, clan tag or kit name is too long for its buffer.
    Text {
        player: usize,
        len: usize,
        max: usize,
    },
    /// More than 3 kits.
    Kits { player: usize, kits: usize },
    /// No kit the player can use (state 0): the client would load no
    /// player for the place.
    NoUsableKit { player: usize },
    /// More than 69 items.
    Items { player: usize, items: usize },
    /// A slot names an item that is not in the table, or an empty one.
    SlotItem {
        player: usize,
        slot: usize,
        index: u16,
    },
    /// Writing: a kit's pocket `slot` is empty and a later one is held,
    /// which the game's artefact slots would take ([`MatchKit::new`]).
    PocketGap { player: usize, kit: usize, slot: u8 },
    /// An item the client's dictionary lacks.
    DictId { player: usize, dict_id: u16 },
    /// More than 8 modifications or 3 upgrades on an item.
    ItemParts { player: usize, dict_id: u16 },
    /// A missing row, a part of another gun or a repeated part slot.
    Modification { player: usize, id: u32, state: bool },
    /// A state outside the descriptor's modification/defect domain.
    ModificationState { player: usize, id: u32, byte: u8 },
    /// The options are too large for the client's buffer or one message.
    TooLarge(usize),
    /// Reading: the bytes end early.
    Truncated,
    /// Reading: bytes are left over.
    Trailing(usize),
    /// Reading: srp's block after the options is not one the patches read.
    SrpBlock,
    /// Reading: the block has a mission's tables that another build wrote, in a state layout that this one does not
    /// know. A match's options are read by the build that made them.
    MissionLayout { written: u8 },
    /// Reading: the stream is not stored LZMA2 chunks.
    Lzma2,
    /// Reading: the local index is not below N.
    LocalIndex { index: u8, roster: u8 },
}

impl std::fmt::Display for StaticInfoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Roster(players) => write!(f, "a roster of {players}"),
            Self::Map(id) => write!(f, "map id {id} cannot be played"),
            Self::Team { player, team } => write!(f, "player {player} is in team {team}"),
            Self::Text { player, len, max } => {
                write!(f, "player {player}: a text of {len} bytes, over {max}")
            }
            Self::Kits { player, kits } => write!(f, "player {player} has {kits} kits"),
            Self::NoUsableKit { player } => write!(f, "player {player} has no usable kit"),
            Self::Items { player, items } => write!(f, "player {player} has {items} items"),
            Self::SlotItem {
                player,
                slot,
                index,
            } => write!(f, "player {player}: slot {slot} names item {index}"),
            Self::PocketGap { player, kit, slot } => write!(
                f,
                "player {player}: kit {kit}'s pocket {slot} is empty before a held one"
            ),
            Self::DictId { player, dict_id } => {
                write!(f, "player {player}: no dictionary item {dict_id}")
            }
            Self::ItemParts { player, dict_id } => {
                write!(f, "player {player}: item {dict_id} has too many parts")
            }
            Self::Modification { player, id, state } => {
                let what = if *state { "defect" } else { "modification" };
                write!(f, "player {player}: invalid {what} {id}")
            }
            Self::ModificationState { player, id, byte } => {
                write!(f, "player {player}: modification {id} has state {byte:#04x}")
            }
            Self::TooLarge(len) => write!(f, "{len} bytes of options"),
            Self::Truncated => write!(f, "the options end early"),
            Self::Trailing(len) => write!(f, "{len} bytes after the options"),
            Self::SrpBlock => write!(f, "srp's block after the options is not one the patches read"),
            Self::MissionLayout { written } => write!(
                f,
                "mission tables of state layout {written}, and this build reads layout {} alone: use the build \
                 of the match's server",
                Layout::NOW.number()
            ),
            Self::Lzma2 => write!(f, "not a stored LZMA2 stream"),
            Self::LocalIndex { index, roster } => {
                write!(f, "local index {index} in a roster of {roster}")
            }
        }
    }
}

impl std::error::Error for StaticInfoError {}

/// A place nobody has: team 0, no name, no clan, protection 0, no kits,
/// no items. The client's loops stop at N, so it is never looked at.
const EMPTY_PROFILE: [u8; 9] = [0; 9];

fn check_text(player: usize, text: &str, max: usize) -> Result<(), StaticInfoError> {
    if text.len() > max {
        return Err(StaticInfoError::Text {
            player,
            len: text.len(),
            max,
        });
    }
    Ok(())
}

fn write_str(text: &str, out: &mut Vec<u8>) {
    out.push(text.len() as u8);
    out.extend_from_slice(text.as_bytes());
}

fn check_profile(
    player: usize,
    profile: &MatchProfile,
    dictionary: &Dictionary,
) -> Result<(), StaticInfoError> {
    check_text(player, &profile.name, MAX_NAME)?;
    check_text(player, &profile.clan_tag, MAX_CLAN)?;
    if profile.kits.len() > MAX_KITS {
        return Err(StaticInfoError::Kits {
            player,
            kits: profile.kits.len(),
        });
    }
    if !profile.kits.iter().any(|kit| kit.state == KIT_USABLE) {
        return Err(StaticInfoError::NoUsableKit { player });
    }
    if profile.items.len() > MAX_ITEMS {
        return Err(StaticInfoError::Items {
            player,
            items: profile.items.len(),
        });
    }
    for item in &profile.items {
        let dict_id = item.dict_id;
        if dict_id != 0 && dictionary.item(dict_id).is_none() {
            return Err(StaticInfoError::DictId { player, dict_id });
        }
        if item.modifications.len() > MAX_MODIFICATIONS || item.upgrades.len() > MAX_UPGRADES {
            return Err(StaticInfoError::ItemParts { player, dict_id });
        }
        let table = super::super::modifications::Modifications::shared();
        if let Err((id, state)) = table.check_on(dictionary, dict_id, item.modifications.iter().copied()) {
            return Err(StaticInfoError::Modification { player, id, state });
        }
    }
    for kit in &profile.kits {
        check_text(player, &kit.name, MAX_NAME)?;
        for (slot, held) in kit.slots.iter().enumerate() {
            let Some((index, _)) = *held else {
                continue;
            };
            // The slot's item is looked up in the dictionary unchecked.
            if profile
                .items
                .get(usize::from(index))
                .is_none_or(|item| item.dict_id == 0)
            {
                return Err(StaticInfoError::SlotItem {
                    player,
                    slot,
                    index,
                });
            }
        }
    }
    Ok(())
}

fn write_item(item: &MatchItem, dictionary: &Dictionary, out: &mut Vec<u8>) {
    out.extend(item.instance_id.to_le_bytes());
    out.extend(item.dict_id.to_le_bytes());
    if item.dict_id == 0 {
        return;
    }
    out.extend(item.condition_or_stack.to_le_bytes());
    // The client's own `is_stack` decides what it reads here (0x1F1393).
    if !dictionary.is_stack(item.dict_id) {
        out.extend(item.repair_time.to_le_bytes());
        out.extend(item.reroll_time.to_le_bytes());
    }
    out.push(item.modifications.len() as u8);
    for &(id, state) in &item.modifications {
        out.extend(id.to_le_bytes());
        out.push(state.into());
    }
    out.push(item.upgrades.len() as u8);
    for upgrade in &item.upgrades {
        out.extend(upgrade.id.to_le_bytes());
        out.extend(upgrade.unknown_4.to_le_bytes());
        out.extend(upgrade.unknown_8.to_le_bytes());
        out.push(upgrade.param);
    }
}

/// What a match is sent must also have its kits' pockets packed: a kit
/// built as a literal is refused here, not played. Profiles read back
/// (recordings) are not held to it.
pub(crate) fn check_sent(
    player: usize,
    profile: &MatchProfile,
    dictionary: &Dictionary,
) -> Result<(), StaticInfoError> {
    check_profile(player, profile, dictionary)?;
    match profile
        .kits
        .iter()
        .enumerate()
        .find_map(|(kit, held)| Some((kit, held.pocket_gap()?)))
    {
        Some((kit, slot)) => Err(StaticInfoError::PocketGap { player, kit, slot }),
        None => Ok(()),
    }
}

fn write_profile(profile: &MatchProfile, dictionary: &Dictionary, out: &mut Vec<u8>) {
    out.push(profile.team);
    write_str(&profile.name, out);
    write_str(&profile.clan_tag, out);
    out.extend(profile.protection.to_le_bytes());
    out.push(profile.kits.len() as u8);
    out.push(profile.items.len() as u8);
    for kit in &profile.kits {
        out.push(kit.state);
        out.extend(kit.id.to_le_bytes());
        write_str(&kit.name, out);
        let mask = kit
            .slots
            .iter()
            .enumerate()
            .filter(|(_, held)| held.is_some())
            .fold(0u32, |mask, (slot, _)| mask | 1 << slot);
        out.extend(mask.to_le_bytes());
        for (index, count) in kit.slots.iter().flatten() {
            out.extend(index.to_le_bytes());
            out.extend(count.to_le_bytes());
        }
        write_modifier_block(&kit.modifiers, out);
    }
    for item in &profile.items {
        write_item(item, dictionary, out);
    }
}

/// A late joiner's profile (the growing-roster protocol, `late_join`): the
/// native body, without its squad byte, then srp's block with the faces
/// entry of its one place when its face is not 0 ([`write_srp_block`], as
/// after the options).
pub(super) fn profile_bytes(
    player: usize,
    profile: &MatchProfile,
    dictionary: &Dictionary,
) -> Result<Vec<u8>, StaticInfoError> {
    check_sent(player, profile, dictionary)?;
    let mut bytes = Vec::new();
    write_profile(profile, dictionary, &mut bytes);
    write_srp_block(None, SrpBlock::Plain, &[profile.face], None, None, Privacy::Public, Start::Countdown, &mut bytes);
    Ok(bytes)
}

/// [`profile_bytes`]' reader: a block with another entry than the faces
/// one (a notices or private room entry too) is refused.
pub(super) fn parse_profile(
    bytes: &[u8],
    player: usize,
    dictionary: &Dictionary,
) -> Result<MatchProfile, StaticInfoError> {
    let mut reader = Reader { bytes };
    let mut profile = read_profile(&mut reader, player, dictionary)?;
    let SrpEntries { wide, mode, faces, notices, quick_keys, privacy, start } = read_srp_block(&mut reader, 1)?;
    if wide.is_some()
        || mode != SrpBlock::Plain
        || notices.is_some()
        || quick_keys.is_some()
        || privacy != Privacy::Public
        || start != Start::Countdown
    {
        return Err(StaticInfoError::SrpBlock);
    }
    if let Some([face]) = faces.as_deref() {
        profile.face = *face;
    }
    check_profile(player, &profile, dictionary)?;
    check_team(player, profile.team, None)?;
    Ok(profile)
}

/// The options' bytes, before LZMA2. `dictionary` must be the client's:
/// its `is_stack` shapes each item.
pub fn options_bytes(
    options: &MatchOptions,
    dictionary: &Dictionary,
) -> Result<Vec<u8>, StaticInfoError> {
    let roster = options.players.len();
    if roster == 0 || roster > MAX_PLAYERS {
        return Err(StaticInfoError::Roster(roster));
    }
    let mut out = Vec::new();
    for (player, profile) in options.players.iter().enumerate() {
        check_sent(player, profile, dictionary)?;
        check_team(player, profile.team, Some((options.map.mode(), &options.kind)))?;
        write_profile(profile, dictionary, &mut out);
    }
    for _ in roster..MAX_PLAYERS {
        out.extend(EMPTY_PROFILE);
    }
    let map_id = options.map.map().id;
    out.push(map_id.low_byte());
    out.push(roster as u8);
    out.extend(options.match_id.to_le_bytes());
    out.extend(options.match_level.to_le_bytes());
    for weight in options.score_weights {
        out.extend(weight.to_le_bytes());
    }
    let mut squads = [0u8; MAX_PLAYERS];
    for (squad, profile) in squads.iter_mut().zip(&options.players) {
        *squad = profile.squad;
    }
    out.extend(squads);
    let faces: Vec<Face> = options.players.iter().map(|profile| profile.face).collect();
    let notices: Option<Vec<Notice>> = options
        .map
        .mode()
        .notice()
        .map(|_| options.players.iter().map(|profile| profile.notice).collect());
    let quick_keys: Vec<[Order; MAX_KITS]> = options.players.iter().map(MatchProfile::quick_keys).collect();
    let block = SrpBlock::of(options.map, options.ladder, options.factions, &options.kind).ok_or(StaticInfoError::SrpBlock)?;
    write_srp_block(Some(map_id), block, &faces, notices.as_deref(), Some(&quick_keys), options.privacy, options.start, &mut out);
    if out.len() > OPTIONS_BUFFER {
        return Err(StaticInfoError::TooLarge(out.len()));
    }
    Ok(out)
}

/// A match's static info, built once: every client gets the same options
/// and its own local index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaticInfo {
    roster: u8,
    options: Vec<u8>,
    lzma2: Vec<u8>,
}

impl StaticInfo {
    pub fn new(options: &MatchOptions, dictionary: &Dictionary) -> Result<Self, StaticInfoError> {
        let bytes = options_bytes(options, dictionary)?;
        let lzma2 = lzma2::stored(&bytes);
        if 1 + lzma2.len() > MAX_MESSAGE {
            return Err(StaticInfoError::TooLarge(bytes.len()));
        }
        Ok(Self {
            roster: options.players.len() as u8,
            options: bytes,
            lzma2,
        })
    }

    /// N: the roster size. It also sizes the player mask of 0xED / 0xEE
    /// and is the N of the start rule ([`super::rules`]).
    pub fn roster(&self) -> u8 {
        self.roster
    }

    /// The options before LZMA2.
    pub fn options(&self) -> &[u8] {
        &self.options
    }

    /// 0xE4 for the client at roster place `local_index`. `None`: no such
    /// place (the client would have no local player).
    pub fn message(&self, local_index: u8) -> Option<ServerMessage> {
        (local_index < self.roster).then(|| ServerMessage::StaticInfo {
            local_index,
            lzma2: self.lzma2.clone(),
        })
    }

    /// 0xE4's payload for the client at `local_index`: the index, then the
    /// stream. The transport splits it into parts.
    pub fn payload(&self, local_index: u8) -> Option<Vec<u8>> {
        self.message(local_index).map(|message| message.payload())
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], StaticInfoError> {
        if self.bytes.len() < len {
            return Err(StaticInfoError::Truncated);
        }
        let (taken, rest) = self.bytes.split_at(len);
        self.bytes = rest;
        Ok(taken)
    }

    fn u8(&mut self) -> Result<u8, StaticInfoError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, StaticInfoError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32, StaticInfoError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn u64(&mut self) -> Result<u64, StaticInfoError> {
        Ok(u64::from(self.u32()?) | u64::from(self.u32()?) << 32)
    }

    fn f32(&mut self) -> Result<f32, StaticInfoError> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn str(&mut self, player: usize, max: usize) -> Result<String, StaticInfoError> {
        let len = usize::from(self.u8()?);
        let bytes = self.take(len)?;
        if len > max {
            return Err(StaticInfoError::Text { player, len, max });
        }
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }
}

fn read_item(
    reader: &mut Reader,
    player: usize,
    dictionary: &Dictionary,
) -> Result<MatchItem, StaticInfoError> {
    let mut item = MatchItem {
        instance_id: reader.u32()?,
        dict_id: reader.u16()?,
        ..MatchItem::default()
    };
    let dict_id = item.dict_id;
    if dict_id == 0 {
        return Ok(item);
    }
    if dictionary.item(dict_id).is_none() {
        return Err(StaticInfoError::DictId { player, dict_id });
    }
    item.condition_or_stack = reader.u32()?;
    if !dictionary.is_stack(dict_id) {
        item.repair_time = reader.u32()?;
        item.reroll_time = reader.u32()?;
    }
    let modifications = usize::from(reader.u8()?);
    if modifications > MAX_MODIFICATIONS {
        return Err(StaticInfoError::ItemParts { player, dict_id });
    }
    for _ in 0..modifications {
        let id = reader.u32()?;
        let byte = reader.u8()?;
        let state = srp_validate::messages::modification_state(byte)
            .ok_or(StaticInfoError::ModificationState { player, id, byte })?;
        item.modifications.push((id, state));
    }
    let upgrades = usize::from(reader.u8()?);
    if upgrades > MAX_UPGRADES {
        return Err(StaticInfoError::ItemParts { player, dict_id });
    }
    for _ in 0..upgrades {
        item.upgrades.push(Upgrade {
            id: reader.u32()?,
            unknown_4: reader.u32()?,
            unknown_8: reader.u64()?,
            param: reader.u8()?,
        });
    }
    Ok(item)
}

fn read_profile(
    reader: &mut Reader,
    player: usize,
    dictionary: &Dictionary,
) -> Result<MatchProfile, StaticInfoError> {
    let team = reader.u8()?;
    let name = reader.str(player, MAX_NAME)?;
    let clan_tag = reader.str(player, MAX_CLAN)?;
    let protection = reader.u32()?;
    let kit_count = usize::from(reader.u8()?);
    let item_count = usize::from(reader.u8()?);
    if kit_count > MAX_KITS {
        return Err(StaticInfoError::Kits {
            player,
            kits: kit_count,
        });
    }
    if item_count > MAX_ITEMS {
        return Err(StaticInfoError::Items {
            player,
            items: item_count,
        });
    }
    let mut kits = Vec::with_capacity(kit_count);
    for _ in 0..kit_count {
        let state = reader.u8()?;
        let id = reader.u32()?;
        let kit_name = reader.str(player, MAX_NAME)?;
        let mut kit = MatchKit {
            state,
            ..MatchKit::empty(id, &kit_name)
        };
        // The client's loop looks at bits 0..=22 only.
        let slot_mask = reader.u32()?;
        for (slot, held) in kit.slots.iter_mut().enumerate() {
            if slot_mask & (1 << slot) != 0 {
                *held = Some((reader.u16()?, reader.u16()?));
            }
        }
        // The mask's high qword comes first.
        let mask = u128::from(reader.u64()?) << 64 | u128::from(reader.u64()?);
        for (index, modifier) in kit.modifiers.iter_mut().enumerate() {
            if mask & (1 << index) != 0 {
                *modifier = reader.f32()?;
            }
        }
        kits.push(kit);
    }
    let items = (0..item_count)
        .map(|_| read_item(reader, player, dictionary))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(MatchProfile {
        team,
        name,
        clan_tag,
        protection,
        kits,
        items,
        squad: 0,
        face: Face::DEFAULT,
        notice: Notice::Skipped,
    })
}

/// Reads options the way the client does (`match_options::deserialize`
/// 0x1F0E70), and refuses what would harm it: every limit of
/// [`options_bytes`], checked on the bytes. For tests of what a server
/// sends.
pub fn parse_options(
    bytes: &[u8],
    dictionary: &Dictionary,
) -> Result<MatchOptions, StaticInfoError> {
    if bytes.len() > OPTIONS_BUFFER {
        return Err(StaticInfoError::TooLarge(bytes.len()));
    }
    let mut reader = Reader { bytes };
    let mut players = (0..MAX_PLAYERS)
        .map(|player| read_profile(&mut reader, player, dictionary))
        .collect::<Result<Vec<_>, _>>()?;
    let map_byte = reader.u8()?;
    let roster = usize::from(reader.u8()?);
    let match_id = reader.u32()?;
    let match_level = reader.u16()?;
    let mut score_weights = [0.0; SCORE_EVENTS];
    for weight in &mut score_weights {
        *weight = reader.f32()?;
    }
    let squads = reader.take(MAX_PLAYERS)?;
    let SrpEntries { wide, mode: block, faces, notices, quick_keys, privacy, start } = read_srp_block(&mut reader, roster)?;
    let (ladder, factions) = match block {
        SrpBlock::ArmsRace(ladder) => (Some(ladder), None),
        SrpBlock::FactionWars { factions } => (None, factions),
        _ => (None, None),
    };
    let kind = block.kind();
    if !reader.bytes.is_empty() {
        return Err(StaticInfoError::Trailing(reader.bytes.len()));
    }
    if roster == 0 || roster > MAX_PLAYERS {
        return Err(StaticInfoError::Roster(roster));
    }
    // A whole id the byte is not the low byte of: no map the client loads.
    let map_id = match wide {
        Some(id) if id.low_byte() != map_byte => return Err(StaticInfoError::SrpBlock),
        Some(id) => id,
        None => MapId::from(map_byte),
    };
    // A block that is not the map's mode's (the Blackout entry on a map of
    // another mode, none on a Blackout map, another kill target than a
    // free-for-all's): no map and mode the client plays.
    // Read back only by srp, from recordings: a map since retired too.
    let map = maps::MatchMap::recorded(map_id)
        .filter(|&map| SrpBlock::of(map, ladder, factions, &kind) == Some(block))
        .ok_or(StaticInfoError::Map(map_id))?;
    // The notices: in every match of a mode with a notice, in no other.
    if notices.is_some() != map.mode().notice().is_some() {
        return Err(StaticInfoError::SrpBlock);
    }
    players.truncate(roster);
    for (player, (profile, &squad)) in players.iter_mut().zip(squads).enumerate() {
        profile.squad = squad;
        if let Some(faces) = &faces {
            profile.face = faces[player];
        }
        if let Some(notices) = &notices {
            profile.notice = notices[player];
        }
        if let Some(quick_keys) = &quick_keys {
            // A kit the profile does not have keeps no order: none but the default.
            for (at, &order) in quick_keys[player].iter().enumerate() {
                match profile.kits.get_mut(at) {
                    Some(kit) => kit.quick_order = order,
                    None if order != Order::DEFAULT => return Err(StaticInfoError::SrpBlock),
                    None => {}
                }
            }
        }
        check_profile(player, profile, dictionary)?;
        check_team(player, profile.team, Some((map.mode(), &kind)))?;
    }
    Ok(MatchOptions {
        players,
        map,
        match_id,
        match_level,
        score_weights,
        privacy,
        ladder,
        factions,
        start,
        kind,
    })
}

/// What srp's block after the options says.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SrpEntries {
    /// The whole map id, when it is over a byte.
    wide: Option<MapId>,
    /// The mode's entry.
    mode: SrpBlock,
    /// Each place's face, when the entry is there; none: every face 0.
    faces: Option<Vec<Face>>,
    /// Each place's mode notice, when the entry is there ([`SRPX_NOTICES`]).
    notices: Option<Vec<Notice>>,
    /// Each place's kits' quick keys, when the entry is there ([`SRPX_QUICK_KEYS`]).
    quick_keys: Option<Vec<[Order; MAX_KITS]>>,
    /// A private room's match when the entry is there ([`SRPX_PRIVATE_ROOM`]).
    privacy: Privacy,
    /// At once when the entry is there ([`SRPX_START_AT_ONCE`]).
    start: Start,
}

/// srp's block after the options or a late joiner's profile, if any: as
/// patches 65, 142, 154, 214 and the faces patch read it, but strict (an
/// unknown tag, a tag twice or a short entry is refused, so a test sees it;
/// so is a faces or notices entry of another length than the `roster` (1
/// for a late joiner), a faces entry of none but face 0, a notice byte
/// other than 0 or 1). A face this data does not list is face 0
/// ([`Faces::recorded`]): a recording may be older or newer than the data it
/// is read with.
fn read_srp_block(reader: &mut Reader, roster: usize) -> Result<SrpEntries, StaticInfoError> {
    if reader.bytes.is_empty() {
        return Ok(SrpEntries { wide: None, mode: SrpBlock::Plain, faces: None, notices: None, quick_keys: None, privacy: Privacy::Public, start: Start::Countdown });
    }
    if reader.take(4).map_err(|_| StaticInfoError::SrpBlock)? != SRPX_MAGIC {
        return Err(StaticInfoError::SrpBlock);
    }
    let (mut wide, mut block, mut faces, mut notices, mut privacy) = (None, None, None, None, None);
    let (mut quick_keys, mut start) = (None, None);
    while !reader.bytes.is_empty() {
        if let Some((tables, after)) = Tables::read(reader.bytes) {
            if block.replace(SrpBlock::Mission(Arc::new(tables))).is_some() {
                return Err(StaticInfoError::SrpBlock);
            }
            reader.bytes = after;
            continue;
        }
        if let Some(written) = Tables::unread_layout(reader.bytes) {
            return Err(StaticInfoError::MissionLayout { written });
        }
        let tag = reader.u8().map_err(|_| StaticInfoError::SrpBlock)?;
        let len = reader.u8().map_err(|_| StaticInfoError::SrpBlock)?;
        let entry = reader
            .take(usize::from(len))
            .map_err(|_| StaticInfoError::SrpBlock)?;
        let fresh = match (tag, entry) {
            (SRPX_MAP_ID, &[low, high]) => {
                let id = MapId::new(u16::from_le_bytes([low, high]));
                id.over_a_byte() && wide.replace(id).is_none()
            }
            (SRPX_BLACKOUT, [1]) => block.replace(SrpBlock::Blackout).is_none(),
            (SRPX_BLACKOUT, [2]) => block.replace(SrpBlock::FactionWars { factions: None }).is_none(),
            (SRPX_BLACKOUT, &[2, a, b]) if war_factions([a, b]) => {
                block.replace(SrpBlock::FactionWars { factions: Some([a, b]) }).is_none()
            }
            (SRPX_FREEZE_TAG, [1]) => block.replace(SrpBlock::FreezeTag).is_none(),
            (SRPX_CATCH_BATTERY, [1]) => block.replace(SrpBlock::CatchTheBattery).is_none(),
            (SRPX_RANGE, [1]) => block.replace(SrpBlock::Range).is_none(),
            (SRPX_ARMS_RACE, entry) => super::super::arms_race::Ladder::parse(entry)
                .is_ok_and(|ladder| block.replace(SrpBlock::ArmsRace(ladder)).is_none()),
            (SRPX_FREE_FOR_ALL, &[low, high]) if (low, high) != (0, 0) => block
                .replace(SrpBlock::FreeForAll {
                    kills_to_win: u16::from_le_bytes([low, high]),
                })
                .is_none(),
            (SRPX_FACES, entry) if entry.len() == roster && entry.iter().any(|&index| index != 0) => {
                let listed = Faces::shared();
                let read: Vec<Face> = entry.iter().map(|&index| listed.recorded(index)).collect();
                faces.replace(read).is_none()
            }
            (SRPX_NOTICES, entry) if entry.len() == roster => {
                let read: Option<Vec<Notice>> = entry.iter().map(|&byte| Notice::of_byte(byte)).collect();
                read.is_some_and(|read| notices.replace(read).is_none())
            }
            (SRPX_PRIVATE_ROOM, [1]) => privacy.replace(Privacy::PrivateRoom).is_none(),
            (SRPX_START_AT_ONCE, [1]) => start.replace(Start::AtOnce).is_none(),
            (SRPX_QUICK_KEYS, entry) if entry.len() == roster * QUICK_KEYS_PLACE => {
                let read: Option<Vec<[Order; MAX_KITS]>> = entry
                    .chunks_exact(QUICK_KEYS_PLACE)
                    .map(|place| {
                        let mut kits = [Order::DEFAULT; MAX_KITS];
                        for (kit, bytes) in kits.iter_mut().zip(place.chunks_exact(3)) {
                            *kit = Order::of_nibbles([bytes[0], bytes[1], bytes[2]])?;
                        }
                        Some(kits)
                    })
                    .collect();
                // Sent only when an order is not the default.
                read.filter(|read| read.iter().flatten().any(|&order| order != Order::DEFAULT))
                    .is_some_and(|read| quick_keys.replace(read).is_none())
            }
            _ => false,
        };
        if !fresh {
            return Err(StaticInfoError::SrpBlock);
        }
    }
    // A block of no entries: never sent.
    if (wide, privacy, start) == (None, None, None) && block.is_none() && faces.is_none() && notices.is_none() && quick_keys.is_none() {
        return Err(StaticInfoError::SrpBlock);
    }
    let (privacy, start) = (privacy.unwrap_or(Privacy::Public), start.unwrap_or(Start::Countdown));
    Ok(SrpEntries { wide, mode: block.unwrap_or(SrpBlock::Plain), faces, notices, quick_keys, privacy, start })
}

/// srp's block after the options, or after a late joiner's profile (no
/// map, no mode, the faces of its one place, no notices): the whole map id
/// when it is over a byte, then the mode's entry, then the places' `faces`
/// when one is not 0, then the places' `notices` when the mode has a notice
/// (every place's, 0 or 1), then a private room's entry, then the entry of a
/// match that plays at once; nothing when it has none of them.
#[allow(clippy::too_many_arguments)]
fn write_srp_block(
    map_id: Option<MapId>,
    block: SrpBlock,
    faces: &[Face],
    notices: Option<&[Notice]>,
    quick_keys: Option<&[[Order; MAX_KITS]]>,
    privacy: Privacy,
    start: Start,
    out: &mut Vec<u8>,
) {
    let mut entries = Vec::new();
    if let Some(map_id) = map_id.filter(|id| id.over_a_byte()) {
        entries.extend([SRPX_MAP_ID, 2]);
        entries.extend(map_id.get().to_le_bytes());
    }
    match block {
        SrpBlock::Plain => {}
        SrpBlock::Blackout => entries.extend([SRPX_BLACKOUT, 1, 1]),
        SrpBlock::FactionWars { factions: None } => entries.extend([SRPX_BLACKOUT, 1, 2]),
        SrpBlock::FactionWars { factions: Some([a, b]) } => entries.extend([SRPX_BLACKOUT, 3, 2, a, b]),
        SrpBlock::FreezeTag => entries.extend([SRPX_FREEZE_TAG, 1, 1]),
        SrpBlock::CatchTheBattery => entries.extend([SRPX_CATCH_BATTERY, 1, 1]),
        SrpBlock::Range => entries.extend([SRPX_RANGE, 1, 1]),
        SrpBlock::Mission(tables) => tables.write(|bytes| entries.extend(bytes)),
        SrpBlock::ArmsRace(ladder) => {
            entries.extend([SRPX_ARMS_RACE, super::super::arms_race::Ladder::LEN as u8]);
            entries.extend(ladder.bytes());
        }
        SrpBlock::FreeForAll { kills_to_win } => {
            entries.extend([SRPX_FREE_FOR_ALL, 2]);
            entries.extend(kills_to_win.to_le_bytes());
        }
    }
    if faces.iter().any(|&face| face != Face::DEFAULT) {
        entries.extend([SRPX_FACES, faces.len() as u8]);
        entries.extend(faces.iter().map(|face| face.index()));
    }
    if let Some(notices) = notices {
        entries.extend([SRPX_NOTICES, notices.len() as u8]);
        entries.extend(notices.iter().map(|notice| notice.byte()));
    }
    if let Some(quick_keys) = quick_keys.filter(|keys| keys.iter().flatten().any(|&order| order != Order::DEFAULT)) {
        entries.extend([SRPX_QUICK_KEYS, (quick_keys.len() * QUICK_KEYS_PLACE) as u8]);
        entries.extend(quick_keys.iter().flatten().flat_map(Order::nibbles));
    }
    match privacy {
        Privacy::Public => {}
        Privacy::PrivateRoom => entries.extend([SRPX_PRIVATE_ROOM, 1, 1]),
    }
    match start {
        Start::Countdown => {}
        Start::AtOnce => entries.extend([SRPX_START_AT_ONCE, 1, 1]),
    }
    if !entries.is_empty() {
        out.extend(SRPX_MAGIC);
        out.extend(entries);
    }
}

/// What srp's block after the options says of the match: nothing, the
/// entry of the map's mode, or a mission's.
#[derive(Clone, Debug, PartialEq, Eq)]
enum SrpBlock {
    /// No block.
    Plain,
    /// [`SRPX_FREEZE_TAG`].
    FreezeTag,
    /// [`SRPX_BLACKOUT`].
    Blackout,
    /// [`SRPX_BLACKOUT`] with the match's factions ([`MatchOptions::factions`]).
    FactionWars { factions: Option<[u8; 2]> },
    /// [`SRPX_FREE_FOR_ALL`].
    FreeForAll { kills_to_win: u16 },
    /// [`SRPX_CATCH_BATTERY`].
    CatchTheBattery,
    /// [`SRPX_ARMS_RACE`] with the ladder.
    ArmsRace(super::super::arms_race::Ladder),
    /// [`SRPX_RANGE`].
    Range,
    /// The run of entries of a mission's tables ([`Tables::write`]).
    Mission(Arc<Tables>),
}

impl SrpBlock {
    /// The block of a match of `kind` on `map` with `ladder` and `factions`; none when they are not the
    /// map's (a ladder exactly on an Arms Race map; factions only on a Faction Wars map,
    /// [`war_factions`]; the kinds as [`MatchOptions::kind`] has them).
    fn of(
        map: maps::MatchMap, ladder: Option<super::super::arms_race::Ladder>, factions: Option<[u8; 2]>, kind: &OptionsBeyond,
    ) -> Option<Self> {
        if ladder.is_some() != (map.mode() == maps::GameMode::ArmsRace) {
            return None;
        }
        if factions.is_some_and(|factions| map.mode() != maps::GameMode::FactionWars || !war_factions(factions)) {
            return None;
        }
        if let OptionsBeyond::Mission(tables) = kind {
            return (map.mode() == maps::GameMode::Mission).then(|| Self::Mission(tables.clone()));
        }
        if *kind != map.map().beyond_mode() {
            return None;
        }
        Some(match map.mode() {
            maps::GameMode::Blackout => Self::Blackout,
            maps::GameMode::FactionWars => Self::FactionWars { factions },
            maps::GameMode::FreezeTag => Self::FreezeTag,
            maps::GameMode::FreeForAll => Self::FreeForAll {
                kills_to_win: u16::try_from(map.map().kills_to_win).unwrap_or(u16::MAX),
            },
            maps::GameMode::CatchTheBattery => Self::CatchTheBattery,
            maps::GameMode::ArmsRace => Self::ArmsRace(ladder?),
            // Played by a mission alone.
            maps::GameMode::Mission => return None,
            maps::GameMode::TeamDeathmatch if *kind == OptionsBeyond::Range => Self::Range,
            maps::GameMode::Batteries
            | maps::GameMode::TimedBatteries
            | maps::GameMode::TeamDeathmatch
            | maps::GameMode::Research
            | maps::GameMode::ArtefactHunt => Self::Plain,
        })
    }

    /// What its match is beyond its mode ([`MatchOptions::kind`]).
    fn kind(&self) -> OptionsBeyond {
        match self {
            Self::Range => OptionsBeyond::Range,
            Self::Mission(tables) => OptionsBeyond::Mission(tables.clone()),
            Self::Plain
            | Self::FreezeTag
            | Self::Blackout
            | Self::FactionWars { .. }
            | Self::FreeForAll { .. }
            | Self::CatchTheBattery
            | Self::ArmsRace(_) => OptionsBeyond::Plain,
        }
    }
}

/// A place's team as its match's mode has it: one of the two teams, or in a
/// mode of each for himself ([`maps::Sides::Own`]) the place's own side
/// ([`maps::free_for_all_team`]), or in a mission that of one of its sides
/// ([`mission_rule::Side::team`]). With no match known (a profile read alone), any of them.
fn check_team(
    player: usize,
    team: u8,
    of_match: Option<(maps::GameMode, &OptionsBeyond)>,
) -> Result<(), StaticInfoError> {
    let own = team == maps::free_for_all_team(player);
    let of_a_side = mission_rule::Side::of_team(team).is_some();
    let fits = match of_match.map(|(mode, kind)| (mode.sides(), kind)) {
        Some((maps::Sides::Own, _)) => own,
        Some((maps::Sides::Teams, OptionsBeyond::Mission(_))) => of_a_side,
        Some((maps::Sides::Teams, _)) => team <= 1,
        None => of_a_side || own,
    };
    if fits {
        Ok(())
    } else {
        Err(StaticInfoError::Team { player, team })
    }
}

/// Reads a 0xE4 payload as the client at its local index would: the
/// index, the stored LZMA2 stream, the options. For tests.
pub fn parse_payload(
    payload: &[u8],
    dictionary: &Dictionary,
) -> Result<(u8, MatchOptions), StaticInfoError> {
    let (&index, stream) = payload.split_first().ok_or(StaticInfoError::Truncated)?;
    let bytes = lzma2::unstore(stream).ok_or(StaticInfoError::Lzma2)?;
    let options = parse_options(&bytes, dictionary)?;
    let roster = options.players.len() as u8;
    if index >= roster {
        return Err(StaticInfoError::LocalIndex { index, roster });
    }
    Ok((index, options))
}

#[cfg(test)]
mod tests {
    use super::super::super::loadouts;
    use super::super::super::skills::modifier_index;
    use super::*;
    use srp_validate::world::Chamber;

    fn dictionary() -> &'static Dictionary {
        Dictionary::shared()
    }

    /// The TT-33 (no stack) and its ammo (a stack).
    fn pistol() -> u16 {
        dictionary().item_named("tt_33").unwrap().dict_id
    }

    fn ammo() -> u16 {
        dictionary().item_named("ammo_7.62x25").unwrap().dict_id
    }

    /// static_info.md §6's example: "alice", team 0, one kit "kit" with one
    /// weapon in slot 7 and no modifiers.
    fn alice() -> MatchProfile {
        let mut kit = MatchKit::empty(1, "kit");
        kit.slots[7] = Some((0, 1));
        MatchProfile {
            team: 0,
            name: "alice".into(),
            clan_tag: String::new(),
            protection: NO_PROTECTION,
            kits: vec![kit],
            items: vec![MatchItem {
                instance_id: 0x4433_2211,
                dict_id: pistol(),
                condition_or_stack: 100,
                ..MatchItem::default()
            }],
            squad: 0,
            face: Face::DEFAULT,
            notice: Notice::Skipped,
        }
    }

    fn alice_bytes() -> Vec<u8> {
        let mut bytes = vec![0x00, 0x05];
        bytes.extend(b"alice");
        bytes.extend([0x00, 0x0A, 0, 0, 0, 0x01, 0x01]); // no clan, protection 10, K, M
        bytes.extend([0x00, 0x01, 0, 0, 0, 0x03]); // state 0, kit id 1
        bytes.extend(b"kit");
        bytes.extend([0x80, 0, 0, 0]); // slot 7
        bytes.extend([0x00, 0x00, 0x01, 0x00]); // item 0, count 1
        bytes.extend([0; 16]); // no modifiers
        bytes.extend([0x11, 0x22, 0x33, 0x44]);
        bytes.extend(pistol().to_le_bytes());
        bytes.extend([0x64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x00, 0x00]);
        bytes
    }

    fn options(players: Vec<MatchProfile>) -> MatchOptions {
        MatchOptions {
            players,
            map: maps::MatchMap::of(crate::v026g::maps::MapId::new(61)).unwrap(),
            match_id: 0x1234_5678,
            match_level: 3,
            score_weights: SCORE_WEIGHTS,
            privacy: Privacy::Public,
            ladder: None,
            factions: None,
            start: Start::Countdown,
            kind: OptionsBeyond::Plain,
        }
    }

    /// A mission's match: its tables' run is the mode's entry, on a mission's map; read back with what
    /// follows it. Cut, twice, beside another mode's entry, without it or on another mode's map: refused.
    #[test]
    fn a_missions_options_carry_its_tables_and_read_back() {
        let map = maps::missions().next().and_then(|map| maps::MatchMap::of(map.id)).expect("a mission's map");
        let tables = Tables::of(Default::default(), &[Default::default(); 40], &[Default::default()], &[Default::default(); 2]).unwrap();
        let mut run = Vec::new();
        tables.write(|bytes| run.extend(bytes));
        let mission = MatchOptions { map, kind: OptionsBeyond::Mission(Arc::new(tables)), ..options(vec![alice()]) };
        let private = MatchOptions { privacy: Privacy::PrivateRoom, ..mission.clone() };
        let bytes = [&private, &mission].map(|options| {
            let bytes = options_bytes(options, dictionary()).unwrap();
            assert_eq!(parse_options(&bytes, dictionary()).as_ref(), Ok(options));
            bytes
        });
        let before = bytes[1].strip_suffix(&run[..]).expect("the run comes last");
        for bad in [&run[..3], &run[..run.len() - 1], &[&run[..], &run].concat(), &[&run[..], &[SRPX_RANGE, 1, 1]].concat(), &run[3..], &[]] {
            assert!(parse_options(&[before, bad].concat(), dictionary()).is_err(), "{bad:?}");
        }
        for elsewhere in [blackout_map(), map_of(maps::GameMode::TeamDeathmatch)] {
            let elsewhere = MatchOptions { map: elsewhere, ..mission.clone() };
            assert_eq!(options_bytes(&elsewhere, dictionary()), Err(StaticInfoError::SrpBlock));
        }
        // A shooting range is its map's, and this one has none.
        for kind in [OptionsBeyond::Plain, OptionsBeyond::Range] {
            let other = MatchOptions { kind: kind.clone(), ..mission.clone() };
            assert_eq!(options_bytes(&other, dictionary()), Err(StaticInfoError::SrpBlock), "{kind:?}");
        }
    }

    /// A private room's match (tag 8, exe patch 156: the collision view): its entry last,
    /// alone in a plain mode or after the others; read back. Twice, of another
    /// value or length, or in a late joiner's profile: refused.
    #[test]
    fn a_private_rooms_options_end_with_its_entry_and_read_back() {
        let plain = options(vec![alice()]);
        let without = options_bytes(&plain, dictionary()).unwrap();
        let private = MatchOptions { privacy: Privacy::PrivateRoom, ..plain.clone() };
        let bytes = options_bytes(&private, dictionary()).unwrap();
        assert_eq!(bytes[without.len()..], b"SRPX\x08\x01\x01"[..]);
        assert_eq!(parse_options(&bytes, dictionary()), Ok(private.clone()));
        assert_eq!(parse_options(&without, dictionary()), Ok(plain.clone()), "no entry: public");
        let blackout = MatchOptions { map: blackout_map(), ..private };
        let bytes = options_bytes(&blackout, dictionary()).unwrap();
        assert!(bytes.ends_with(b"SRPX\x02\x01\x01\x07\x01\x00\x08\x01\x01"), "after the mode's and the notices");
        assert_eq!(parse_options(&bytes, dictionary()), Ok(blackout));
        for bad in [&b"SRPX\x08\x01\x00"[..], b"SRPX\x08\x01\x02", b"SRPX\x08\x02\x01\x01", b"SRPX\x08\x01\x01\x08\x01\x01", b"SRPX\x08\x01"] {
            assert_eq!(parse_options(&[&without[..], bad].concat(), dictionary()), Err(StaticInfoError::SrpBlock), "{bad:?}");
        }
        let mut profile = Vec::new();
        write_profile(&alice(), dictionary(), &mut profile);
        profile.extend(b"SRPX\x08\x01\x01");
        assert_eq!(parse_profile(&profile, 1, dictionary()), Err(StaticInfoError::SrpBlock));
    }

    /// A map of `mode` of the test data.
    fn map_of(mode: maps::GameMode) -> maps::MatchMap {
        maps::playable()
            .find(|map| map.mode == mode)
            .and_then(|map| maps::MatchMap::of(map.id))
            .unwrap_or_else(|| panic!("a map of {mode:?}"))
    }

    fn blackout_map() -> maps::MatchMap {
        map_of(maps::GameMode::Blackout)
    }

    #[test]
    fn freeze_tag_options_have_a_versioned_mode_entry() {
        let read = |bytes: &[u8]| read_srp_block(&mut Reader { bytes }, 1);
        let mut block = Vec::new();
        write_srp_block(None, SrpBlock::FreezeTag, &[], None, None, Privacy::Public, Start::Countdown, &mut block);
        assert_eq!(block, b"SRPX\x06\x01\x01");
        assert_eq!(read(&block), Ok(SrpEntries { wide: None, mode: SrpBlock::FreezeTag, faces: None, notices: None, quick_keys: None, privacy: Privacy::Public, start: Start::Countdown }));
        for bytes in [b"SRPX\x06\x01\x00".as_slice(), b"SRPX\x06\x01", b"SRPX\x06\x02\x01\x01", b"SRPX\x06\x01\x01\x02\x01\x01"] {
            assert_eq!(read(bytes), Err(StaticInfoError::SrpBlock), "{bytes:?}");
        }
    }

    #[test]
    fn a_blackout_maps_options_end_with_its_entry_and_read_back() {
        let plain = options(vec![alice()]);
        let without = options_bytes(&plain, dictionary()).unwrap();
        let with = MatchOptions {
            map: blackout_map(),
            ..plain
        };
        let bytes = options_bytes(&with, dictionary()).unwrap();
        // Its entry, then the notices (alice's not shown).
        assert_eq!(bytes.len(), without.len() + 10);
        assert_eq!(bytes[without.len()..], b"SRPX\x02\x01\x01\x07\x01\x00"[..]);
        assert_eq!(parse_options(&bytes, dictionary()), Ok(with.clone()));
        // The entry on another mode's map, or a Blackout map without it:
        // no map and mode the client plays.
        let entry_on_plain = [&without[..], b"SRPX\x02\x01\x01"].concat();
        assert_eq!(
            parse_options(&entry_on_plain, dictionary()),
            Err(StaticInfoError::Map(MapId::new(61)))
        );
        assert_eq!(
            parse_options(&bytes[..without.len()], dictionary()),
            Err(StaticInfoError::Map(with.map.map().id))
        );
        // Another value or length, an unknown tag, another magic: refused.
        for bad in [
            &b"SRPX\x02\x01\x00"[..],
            &b"SRPX\x02\x02\x01\x01"[..],
            &b"SRPX\x09\x00"[..],
            &b"SRPY\x02\x01\x01"[..],
        ] {
            assert_eq!(
                parse_options(&[&without[..], bad].concat(), dictionary()),
                Err(StaticInfoError::SrpBlock)
            );
        }
    }

    /// Each place's mode notice (tag 7, exe patch 214): in every match of a
    /// mode with a notice, a byte a place; in no other, whatever the
    /// profiles say. A late joiner's profile never has the entry.
    #[test]
    fn a_notice_modes_options_carry_each_places_notice_and_read_back() {
        let bob = MatchProfile {
            name: "Bob".into(),
            notice: Notice::Shown,
            ..alice()
        };
        let plain = options(vec![alice(), bob.clone()]);
        let without = options_bytes(&plain, dictionary()).unwrap();
        assert!(!without.windows(4).any(|window| window == SRPX_MAGIC), "no notices in a plain mode");
        let blackout = MatchOptions {
            map: blackout_map(),
            ..plain.clone()
        };
        let bytes = options_bytes(&blackout, dictionary()).unwrap();
        assert_eq!(bytes[without.len()..], b"SRPX\x02\x01\x01\x07\x02\x00\x01"[..]);
        assert_eq!(parse_options(&bytes, dictionary()), Ok(blackout.clone()));
        if let Some(freeze) = maps::playable()
            .find(|map| map.mode == maps::GameMode::FreezeTag)
            .and_then(|map| maps::MatchMap::of(map.id))
        {
            let freeze = MatchOptions { map: freeze, ..plain.clone() };
            let bytes = options_bytes(&freeze, dictionary()).unwrap();
            assert!(bytes.ends_with(b"\x06\x01\x01\x07\x02\x00\x01"), "{:?}", &bytes[without.len()..]);
            assert_eq!(parse_options(&bytes, dictionary()), Ok(freeze));
        }
        // On a mode without a notice, missing on Blackout, another length
        // than the roster's, a byte other than 0 and 1, twice: refused.
        let blackout_plain = &bytes[..bytes.len() - 5];
        for bad in [
            [&without[..], b"SRPX\x07\x02\x00\x01"].concat(),
            blackout_plain.to_vec(),
            [blackout_plain, b"\x07\x01\x01"].concat(),
            [blackout_plain, b"\x07\x02\x00\x02"].concat(),
            [blackout_plain, b"\x07\x02\x00\x01\x07\x02\x00\x01"].concat(),
        ] {
            assert!(parse_options(&bad, dictionary()).is_err(), "{:?}", &bad[without.len()..]);
        }
        let mut profile = Vec::new();
        write_profile(&bob, dictionary(), &mut profile);
        let with_notice = [&profile[..], b"SRPX\x07\x01\x01"].concat();
        assert_eq!(parse_profile(&with_notice, 1, dictionary()), Err(StaticInfoError::SrpBlock));
        let joined = parse_profile(&profile_bytes(1, &bob, dictionary()).unwrap(), 1, dictionary()).unwrap();
        assert_eq!(joined.notice, Notice::Skipped, "not sent with a late joiner's profile");
    }

    #[test]
    fn faces_other_than_0_end_the_options_with_their_entry_and_read_back() {
        let bob = MatchProfile {
            name: "Bob".into(),
            ..alice()
        };
        let plain = options(vec![alice(), bob]);
        let without = options_bytes(&plain, dictionary()).unwrap();
        // Every face 0: no entry, the bytes as before faces.
        assert!(!without.windows(4).any(|window| window == SRPX_MAGIC));
        let mut with = plain.clone();
        with.players[1].face = Faces::shared().face(2).unwrap();
        let bytes = options_bytes(&with, dictionary()).unwrap();
        assert_eq!(bytes[without.len()..], b"SRPX\x05\x02\x00\x02"[..]);
        assert_eq!(parse_options(&bytes, dictionary()), Ok(with.clone()));
        // With Blackout's entry: both, Blackout's first.
        let with_blackout = MatchOptions {
            map: blackout_map(),
            ..with
        };
        let bytes = options_bytes(&with_blackout, dictionary()).unwrap();
        assert_eq!(
            bytes[without.len()..],
            b"SRPX\x02\x01\x01\x05\x02\x00\x02\x07\x02\x00\x00"[..]
        );
        assert_eq!(parse_options(&bytes, dictionary()), Ok(with_blackout));
        // A face the data does not list (the test data has three; a
        // recording of a longer list): face 0.
        let unlisted = [&without[..], b"SRPX\x05\x02\x01\x03"].concat();
        let read = parse_options(&unlisted, dictionary()).unwrap();
        assert_eq!(read.players[0].face, Faces::shared().face(1).unwrap());
        assert_eq!(read.players[1].face, Face::DEFAULT);
        // A block with no entry, another length than the roster's, twice,
        // none but face 0: refused.
        for bad in [
            &b"SRPX"[..],
            &b"SRPX\x05\x01\x02"[..],
            &b"SRPX\x05\x03\x00\x02\x01"[..],
            &b"SRPX\x05\x02\x00\x01\x05\x02\x00\x01"[..],
            &b"SRPX\x05\x02\x00\x00"[..],
        ] {
            assert_eq!(
                parse_options(&[&without[..], bad].concat(), dictionary()),
                Err(StaticInfoError::SrpBlock),
                "{bad:?}"
            );
        }
    }

    /// A map id over a byte: its low byte in the options, the whole id in
    /// srp's block (tag 4, exe patch 154), before the mode's entry; an id
    /// of a byte has none.
    #[test]
    fn a_map_id_over_a_byte_goes_whole_in_srps_block() {
        let wide = MapId::new(300);
        let read = |bytes: &[u8]| read_srp_block(&mut Reader { bytes }, 1);
        let mut block = Vec::new();
        write_srp_block(Some(wide), SrpBlock::Plain, &[], None, None, Privacy::Public, Start::Countdown, &mut block);
        assert_eq!(block, b"SRPX\x04\x02\x2c\x01");
        let entries = |mode| Ok(SrpEntries { wide: Some(wide), mode, faces: None, notices: None, quick_keys: None, privacy: Privacy::Public, start: Start::Countdown });
        assert_eq!(read(&block), entries(SrpBlock::Plain));
        let mut block = Vec::new();
        write_srp_block(Some(wide), SrpBlock::FreeForAll { kills_to_win: 30 }, &[], None, None, Privacy::Public, Start::Countdown, &mut block);
        assert_eq!(block, b"SRPX\x04\x02\x2c\x01\x03\x02\x1e\x00");
        assert_eq!(read(&block), entries(SrpBlock::FreeForAll { kills_to_win: 30 }));
        let mut block = Vec::new();
        write_srp_block(Some(MapId::new(255)), SrpBlock::Plain, &[], None, None, Privacy::Public, Start::Countdown, &mut block);
        assert!(block.is_empty());
        // The entry of an id of a byte, twice, short, or a block of none:
        // refused.
        for bad in [
            &b"SRPX\x04\x02\xff\x00"[..],
            b"SRPX\x04\x02\x2c\x01\x04\x02\x2c\x01",
            b"SRPX\x04\x01\x2c",
            b"SRPX",
        ] {
            assert_eq!(read(bad), Err(StaticInfoError::SrpBlock), "{bad:?}");
        }
        // The client loads the whole id: a map the test data lacks is no
        // map, named whole; a byte that is not its low byte is no block.
        let plain = options_bytes(&options(vec![alice()]), dictionary()).unwrap();
        // The map's byte: the first of the 140 after the profiles.
        let at = plain.len() - 140;
        let mut bytes = plain.clone();
        bytes[at] = wide.low_byte();
        bytes.extend(b"SRPX\x04\x02\x2c\x01");
        assert_eq!(parse_options(&bytes, dictionary()), Err(StaticInfoError::Map(wide)));
        let bytes = [&plain[..], b"SRPX\x04\x02\x2c\x01"].concat();
        assert_eq!(parse_options(&bytes, dictionary()), Err(StaticInfoError::SrpBlock));
    }

    /// The options' end for map 61 and N players: 140 bytes.
    fn tail_bytes(roster: u8, squads: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0x3D, roster, 0x78, 0x56, 0x34, 0x12, 0x03, 0x00];
        // The first weights: 10.0, 5.0, 0.0.
        bytes.extend([0x00, 0x00, 0x20, 0x41, 0x00, 0x00, 0xA0, 0x40, 0, 0, 0, 0]);
        for weight in &SCORE_WEIGHTS[3..] {
            bytes.extend(weight.to_le_bytes());
        }
        let mut squad_bytes = [0u8; 20];
        squad_bytes[..squads.len()].copy_from_slice(squads);
        bytes.extend(squad_bytes);
        assert_eq!(bytes.len(), 140);
        bytes
    }

    #[test]
    fn the_options_are_twenty_profiles_then_the_map_and_the_rest() {
        let mut bob = alice();
        bob.team = 1;
        bob.name = "bob".into();
        bob.squad = 4;
        let bytes = options_bytes(&options(vec![alice(), bob]), dictionary()).unwrap();

        let mut expected = alice_bytes();
        let bob_bytes = {
            let mut bytes = vec![0x01, 0x03];
            bytes.extend(b"bob");
            bytes.extend(&alice_bytes()[7..]);
            bytes
        };
        expected.extend(&bob_bytes);
        // 18 empty places of 9 bytes.
        expected.extend([0; 18 * 9]);
        expected.extend(tail_bytes(2, &[0, 4]));
        assert_eq!(bytes, expected);
        // static_info.md §2: the profiles and 140 bytes.
        assert_eq!(
            bytes.len(),
            alice_bytes().len() + bob_bytes.len() + 162 + 140
        );
    }

    #[test]
    fn the_message_is_the_local_index_and_a_stored_lzma2_stream() {
        let info = StaticInfo::new(&options(vec![alice()]), dictionary()).unwrap();
        assert_eq!(info.roster(), 1);
        let payload = info.payload(0).unwrap();
        let size = info.options().len();
        // E4: `u8 local index`, `01 <u16 BE size − 1> <options> 00`.
        assert_eq!(payload[0], 0);
        assert_eq!(payload[1], 0x01);
        assert_eq!(payload[2..4], ((size - 1) as u16).to_be_bytes());
        assert_eq!(payload[4..4 + size], *info.options());
        assert_eq!(payload[4 + size..], [0x00]);
        assert_eq!(info.message(0).unwrap().id(), 0xE4);
        // No place 1 in a roster of 1.
        assert_eq!(info.message(1), None);
    }

    #[test]
    fn each_client_gets_the_same_options_and_its_own_index() {
        let mut bob = alice();
        bob.team = 1;
        let info = StaticInfo::new(&options(vec![alice(), bob]), dictionary()).unwrap();
        let first = info.payload(0).unwrap();
        let second = info.payload(1).unwrap();
        assert_eq!((first[0], second[0]), (0, 1));
        assert_eq!(first[1..], second[1..]);
        assert_eq!(info.payload(2), None);
    }

    #[test]
    fn a_stack_has_a_count_and_no_times() {
        // An item that is no stack: id, dict, condition, two times, no
        // modifications, no upgrades. A stack: id, dict, count, the counts.
        let mut out = Vec::new();
        let item = MatchItem {
            instance_id: 7,
            dict_id: ammo(),
            condition_or_stack: 16,
            repair_time: 99,
            reroll_time: 99,
            ..MatchItem::default()
        };
        write_item(&item, dictionary(), &mut out);
        let mut expected = vec![7, 0, 0, 0];
        expected.extend(ammo().to_le_bytes());
        expected.extend([16, 0, 0, 0, 0, 0]);
        assert_eq!(out, expected);

        // An empty entry ends after the dict id.
        let mut out = Vec::new();
        write_item(
            &MatchItem {
                instance_id: 0x0102_0304,
                ..MatchItem::default()
            },
            dictionary(),
            &mut out,
        );
        assert_eq!(out, [4, 3, 2, 1, 0, 0]);
    }

    #[test]
    fn modifications_and_upgrades_follow_an_item() {
        let item = MatchItem {
            instance_id: 1,
            dict_id: pistol(),
            condition_or_stack: FULL_CONDITION,
            repair_time: 2,
            reroll_time: 3,
            // A defect and a modification.
            modifications: vec![(3000, true), (2000, false)],
            upgrades: vec![Upgrade {
                id: 9,
                unknown_4: 0x1111_1111,
                unknown_8: 0x2222_2222_3333_3333,
                param: 4,
            }],
        };
        let mut out = Vec::new();
        write_item(&item, dictionary(), &mut out);
        let mut expected = vec![1, 0, 0, 0];
        expected.extend(pistol().to_le_bytes());
        expected.extend([0x40, 0x42, 0x0F, 0x00]); // 1 000 000
        expected.extend([2, 0, 0, 0, 3, 0, 0, 0]);
        // n1, then `u32 id, u8 state` each.
        expected.extend([2, 0xB8, 0x0B, 0, 0, 1, 0xD0, 0x07, 0, 0, 0]);
        // n2, then `u32 id, u32, u64, u8` each.
        expected.extend([1, 9, 0, 0, 0, 0x11, 0x11, 0x11, 0x11]);
        expected.extend([0x33, 0x33, 0x33, 0x33, 0x22, 0x22, 0x22, 0x22, 4]);
        assert_eq!(out, expected);
        let read = read_item(&mut Reader { bytes: &out }, 0, dictionary()).unwrap();
        assert_eq!(read, item);
    }

    #[test]
    fn a_kit_carries_its_modifiers_behind_a_mask_with_the_high_half_first() {
        let mut profile = alice();
        // Modifiers 4 (movement_speed) and 67, the last.
        profile.kits[0].modifiers[4] = 0.05;
        profile.kits[0].modifiers[67] = -1.5;
        assert_eq!(modifier_index("movement_speed_modifier"), Some(4));
        let mut out = Vec::new();
        write_profile(&profile, dictionary(), &mut out);
        // The kit: after team, name, clan, protection, K, M (14 bytes) and
        // state, id, name, slot mask, one slot (17 bytes).
        let block = &out[31..31 + 24];
        let mut expected = vec![0x08, 0, 0, 0, 0, 0, 0, 0]; // bits 64..=127: bit 67
        expected.extend([0x10, 0, 0, 0, 0, 0, 0, 0]); // bits 0..=63: bit 4
        expected.extend(0.05f32.to_le_bytes());
        expected.extend([0x00, 0x00, 0xC0, 0xBF]); // -1.5
        assert_eq!(block, expected);
    }

    #[test]
    fn what_is_written_reads_back_as_the_client_reads_it() {
        let mut alice = alice();
        alice.clan_tag = "SRP".into();
        alice.squad = 2;
        alice.kits[0].modifiers[0] = -0.1;
        alice.kits[0].modifiers[66] = 2.0;
        // A second kit, not usable, and a stack in the first.
        alice.kits.push(MatchKit {
            state: 2,
            ..MatchKit::empty(2, "")
        });
        alice.items.push(MatchItem {
            instance_id: 5,
            dict_id: ammo(),
            condition_or_stack: 24,
            ..MatchItem::default()
        });
        alice.kits[0].slots[8] = Some((1, 24));
        let starter = MatchProfile::from_loadout(
            "bob",
            1,
            loadouts::starter(),
            [0.0; MODIFIERS],
            dictionary(),
            100,
        );
        let sent = options(vec![alice, starter]);
        let info = StaticInfo::new(&sent, dictionary()).unwrap();
        let (index, read) = parse_payload(&info.payload(1).unwrap(), dictionary()).unwrap();
        assert_eq!(index, 1);
        assert_eq!(read, sent);
    }

    #[test]
    fn a_starter_loadout_becomes_a_profile() {
        let profile = MatchProfile::from_loadout(
            "bob",
            1,
            loadouts::starter(),
            [0.0; MODIFIERS],
            dictionary(),
            100,
        );
        assert_eq!(profile.kits.len(), 1);
        assert_eq!(profile.kits[0].state, KIT_USABLE);
        // The pistol in slot 7, whole; its ammo in slot 8, a stack.
        assert_eq!(profile.kits[0].slots[7], Some((0, 1)));
        assert_eq!(profile.items[0].dict_id, pistol());
        assert_eq!(profile.items[0].condition_or_stack, FULL_CONDITION);
        assert_eq!(profile.items[0].instance_id, 100);
        let (index, count) = profile.kits[0].slots[8].unwrap();
        assert_eq!(index, 1);
        assert_eq!(profile.items[1].dict_id, ammo());
        assert_eq!(u32::from(count), profile.items[1].condition_or_stack);
        assert_eq!(profile.items[1].instance_id, 101);
    }

    #[test]
    fn what_the_client_cannot_hold_is_refused() {
        let refused = |change: &dyn Fn(&mut MatchOptions)| {
            let mut options = options(vec![alice()]);
            change(&mut options);
            StaticInfo::new(&options, dictionary()).unwrap_err()
        };
        use StaticInfoError as E;
        assert_eq!(refused(&|o| o.players.clear()), E::Roster(0));
        assert_eq!(refused(&|o| o.players = vec![alice(); 21]), E::Roster(21));
        // 107 is level_08 at night, which has no project; 0 is no map: no
        // options can name them.
        assert_eq!(maps::MatchMap::of(crate::v026g::maps::MapId::new(107)), None);
        assert_eq!(maps::MatchMap::of(crate::v026g::maps::MapId::new(0)), None);
        assert_eq!(
            refused(&|o| o.players[0].team = 2),
            E::Team { player: 0, team: 2 }
        );
        assert_eq!(
            refused(&|o| o.players[0].name = "n".repeat(64)),
            E::Text {
                player: 0,
                len: 64,
                max: 63
            }
        );
        assert_eq!(
            refused(&|o| o.players[0].clan_tag = "c".repeat(15)),
            E::Text {
                player: 0,
                len: 15,
                max: 14
            }
        );
        assert_eq!(
            refused(&|o| o.players[0].kits[0].name = "k".repeat(64)),
            E::Text {
                player: 0,
                len: 64,
                max: 63
            }
        );
        assert_eq!(
            refused(&|o| {
                let kit = o.players[0].kits[0].clone();
                o.players[0].kits = vec![kit; 4];
            }),
            E::Kits { player: 0, kits: 4 }
        );
        assert_eq!(
            refused(&|o| o.players[0].kits[0].state = 2),
            E::NoUsableKit { player: 0 }
        );
        assert_eq!(
            refused(&|o| o.players[0].kits.clear()),
            E::NoUsableKit { player: 0 }
        );
        assert_eq!(
            refused(&|o| {
                let item = o.players[0].items[0].clone();
                o.players[0].items = vec![item; 70];
            }),
            E::Items {
                player: 0,
                items: 70
            }
        );
        assert_eq!(
            refused(&|o| o.players[0].kits[0].slots[3] = Some((1, 1))),
            E::SlotItem {
                player: 0,
                slot: 3,
                index: 1
            }
        );
        assert_eq!(
            refused(&|o| o.players[0].items[0].dict_id = 0),
            E::SlotItem {
                player: 0,
                slot: 7,
                index: 0
            }
        );
        assert_eq!(
            refused(&|o| o.players[0].items[0].dict_id = 0xFFFE),
            E::DictId {
                player: 0,
                dict_id: 0xFFFE
            }
        );
        assert_eq!(
            refused(&|o| o.players[0].items[0].modifications = vec![(1, false); 9]),
            E::ItemParts {
                player: 0,
                dict_id: pistol()
            }
        );
        // An id the client's table lacks, and a modification's id sent as
        // a defect: the client would read a row it did not find.
        assert_eq!(
            refused(&|o| o.players[0].items[0].modifications = vec![(1, false)]),
            E::Modification {
                player: 0,
                id: 1,
                state: false
            }
        );
        assert_eq!(
            refused(&|o| o.players[0].items[0].modifications = vec![(2000, true)]),
            E::Modification {
                player: 0,
                id: 2000,
                state: true
            }
        );
        assert_eq!(
            refused(&|o| o.players[0].items[0].upgrades = vec![Upgrade::default(); 4]),
            E::ItemParts {
                player: 0,
                dict_id: pistol()
            }
        );
        // A kit built as a literal with pocket 13 empty and 14 held: the
        // game's artefact slots would take 14 (match 0x55809714).
        assert_eq!(
            refused(&|o| o.players[0].kits[0].slots[14] = Some((0, 1))),
            E::PocketGap {
                player: 0,
                kit: 0,
                slot: 13
            }
        );
        // The limits themselves are fine.
        let mut most = options(vec![alice(); 20]);
        most.players[0].name = "n".repeat(63);
        most.players[0].clan_tag = "c".repeat(14);
        let item = most.players[0].items[0].clone();
        most.players[0].items = vec![item; 69];
        assert!(StaticInfo::new(&most, dictionary()).is_ok());
    }

    #[test]
    fn the_reader_refuses_what_the_writer_would() {
        let good = options_bytes(&options(vec![alice()]), dictionary()).unwrap();
        assert!(parse_options(&good, dictionary()).is_ok());
        // Cut, and with a byte too many.
        assert_eq!(
            parse_options(&good[..good.len() - 1], dictionary()),
            Err(StaticInfoError::Truncated)
        );
        let mut long = good.clone();
        long.push(0);
        assert_eq!(
            parse_options(&long, dictionary()),
            Err(StaticInfoError::SrpBlock)
        );
        // Four kits announced: the fourth would overwrite the item table.
        let mut bytes = good.clone();
        bytes[12] = 4;
        assert_eq!(
            parse_options(&bytes, dictionary()),
            Err(StaticInfoError::Kits { player: 0, kits: 4 })
        );
        // N = 0 and N = 21.
        let roster_at = good.len() - 139;
        for roster in [0, 21] {
            let mut bytes = good.clone();
            bytes[roster_at] = roster;
            assert_eq!(
                parse_options(&bytes, dictionary()),
                Err(StaticInfoError::Roster(roster.into()))
            );
        }
        // N = 2 with place 1 empty: a player with no kit.
        let mut bytes = good.clone();
        bytes[roster_at] = 2;
        assert_eq!(
            parse_options(&bytes, dictionary()),
            Err(StaticInfoError::NoUsableKit { player: 1 })
        );
        // A local index outside the roster, and a stream that is none.
        let info = StaticInfo::new(&options(vec![alice()]), dictionary()).unwrap();
        let mut payload = info.payload(0).unwrap();
        payload[0] = 1;
        assert_eq!(
            parse_payload(&payload, dictionary()),
            Err(StaticInfoError::LocalIndex {
                index: 1,
                roster: 1
            })
        );
        payload[1] = 0xE0;
        assert_eq!(
            parse_payload(&payload, dictionary()),
            Err(StaticInfoError::Lzma2)
        );
        assert_eq!(
            parse_payload(&[], dictionary()),
            Err(StaticInfoError::Truncated)
        );
    }

    #[test]
    fn twenty_full_rosters_fit_one_message() {
        // 20 players with 3 kits and 30 items each stay far below both
        // limits.
        let mut player = alice();
        let item = player.items[0].clone();
        player.items = vec![item; 30];
        let kit = player.kits[0].clone();
        player.kits = vec![kit; 3];
        let info = StaticInfo::new(&options(vec![player; 20]), dictionary()).unwrap();
        assert!(info.options().len() < OPTIONS_BUFFER);
        assert!(info.payload(19).unwrap().len() < MAX_MESSAGE);
    }

    #[test]
    fn a_kit_goes_to_the_match_with_its_pockets_packed_in_their_order() {
        // Match 0x55809714's kit: pocket 13 empty, a smoke grenade in 14;
        // here also a medkit in 16 and a gun and its ammo.
        let mut slots = [None; PROFILE_SLOTS];
        slots[7] = Some((0, 1));
        slots[8] = Some((1, 100));
        slots[14] = Some((2, 1));
        slots[16] = Some((3, 2));
        let kit = MatchKit::new(KIT_USABLE, 3, String::new(), slots, [0.0; MODIFIERS]);
        let mut packed = [None; PROFILE_SLOTS];
        packed[7] = Some((0, 1));
        packed[8] = Some((1, 100));
        packed[13] = Some((2, 1));
        packed[14] = Some((3, 2));
        assert_eq!(kit.slots, packed);
        assert_eq!(kit.pocket_gap(), None);
        // A packed kit, every pocket held or none, stays as it is.
        let mut full = [None; PROFILE_SLOTS];
        for (index, pocket) in POCKET_SLOTS.into_iter().enumerate() {
            full[usize::from(pocket)] = Some((index as u16, 1));
        }
        for slots in [packed, full, [None; PROFILE_SLOTS]] {
            let kit = MatchKit::new(KIT_USABLE, 1, String::new(), slots, [0.0; MODIFIERS]);
            assert_eq!(kit.slots, slots);
        }
        // The literal is what the writer refuses.
        let literal = MatchKit {
            slots,
            ..MatchKit::empty(3, "")
        };
        assert_eq!(literal.pocket_gap(), Some(13));
    }

    #[test]
    fn a_places_held_objects_are_its_usable_kits_grenades_and_traps_in_slot_order() {
        let dictionary = dictionary();
        let id = |name: &str| dictionary.item_named(name).expect(name).dict_id;
        let item = |dict_id, count| MatchItem {
            dict_id,
            condition_or_stack: count,
            ..MatchItem::default()
        };
        let mut kits = vec![
            MatchKit::empty(1, ""),
            MatchKit::empty(2, ""),
            MatchKit::empty(3, ""),
        ];
        // Kit 0: a trap in pocket 14, two grenades in pocket 13, a pistol;
        // kit 1 is locked; kit 2: one grenade.
        kits[0].slots[7] = Some((0, 1));
        kits[0].slots[13] = Some((1, 2));
        kits[0].slots[14] = Some((2, 1));
        kits[1].state = 2;
        kits[1].slots[13] = Some((1, 2));
        kits[2].slots[15] = Some((1, 1));
        let profile = MatchProfile {
            team: 0,
            name: "held".into(),
            clan_tag: String::new(),
            protection: NO_PROTECTION,
            kits,
            items: vec![item(id("tt_33"), FULL_CONDITION), item(id("rgd-5"), 3), item(id("base_trap"), 1)],
            squad: 0,
            face: Face::DEFAULT,
            notice: Notice::Skipped,
        };
        let held: Vec<Held> = profile.held().collect();
        assert_eq!(held, [Held::Grenade, Held::Grenade, Held::Trap, Held::Grenade]);
    }

    #[test]
    fn a_kits_inventory_is_its_objects_in_slot_order() {
        let dictionary = dictionary();
        let id = |name: &str| dictionary.item_named(name).expect(name).dict_id;
        let item = |dict_id, count| MatchItem {
            dict_id,
            condition_or_stack: count,
            ..MatchItem::default()
        };
        let mut kit = MatchKit::empty(1, "");
        // An AK with two stacks it takes and one it does not, an empty
        // ammo slot, a medkit, a grenade, a helmet.
        kit.slots[7] = Some((0, 1));
        kit.slots[8] = Some((1, 60));
        kit.slots[9] = Some((2, 0));
        kit.slots[11] = Some((3, 30));
        kit.slots[12] = Some((4, 30));
        kit.slots[13] = Some((5, 2));
        kit.slots[14] = Some((6, 1));
        kit.slots[0] = Some((7, 1));
        let ak = id("ak_74m");
        let rounds = dictionary
            .items
            .iter()
            .find(|item| item.name.starts_with("ammo_") && dictionary.compatible(ak, item.dict_id))
            .expect("ammunition the AK takes")
            .dict_id;
        let other = dictionary
            .items
            .iter()
            .find(|item| item.name.starts_with("ammo_") && !dictionary.compatible(ak, item.dict_id))
            .expect("ammunition the AK does not take")
            .dict_id;
        let profile = MatchProfile {
            team: 0,
            name: "kit".into(),
            clan_tag: String::new(),
            protection: NO_PROTECTION,
            kits: vec![kit],
            items: vec![
                item(ak, FULL_CONDITION),
                item(rounds, 60),
                item(rounds, 0),
                item(rounds, 30),
                item(other, 30),
                item(id("medkit"), 2),
                item(id("rgd-5"), 1),
                item(id("bm_helmet_1"), FULL_CONDITION),
            ],
            squad: 0,
            face: Face::DEFAULT,
            notice: Notice::Skipped,
        };
        let items = profile.inventory(0, dictionary).unwrap();
        let slots: Vec<u8> = items.iter().map(|item| item.slot).collect();
        assert_eq!(slots, [0, 7, 8, 11, 12, 13, 14]);
        let Body::Weapon(gun) = items[1].body else {
            panic!("{:?}", items[1]);
        };
        assert_eq!(gun.ammo, Ammo::Kit(2));
        let chamber = usize::from(gun.chamber == Chamber::Saved);
        assert_eq!(gun.states.len(), 7 + chamber);
        assert!(matches!(items[5].body, Body::Medkit { influences: 7 }));
        let measures: Vec<Measure> = items[..3].iter().map(|item| item.measure).collect();
        assert_eq!(measures, [Measure::Condition, Measure::Condition, Measure::Amount]);
        // No kit 1: nothing.
        assert_eq!(profile.inventory(1, dictionary).unwrap(), []);
    }
}
