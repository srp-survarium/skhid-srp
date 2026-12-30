//! A player's state from its start to the end of its inventory's header
//! (`srp_validate::world::PlayerState`): the kit in use, how the player looks and what the last
//! input asked, the stamina, what is in the hands, and what the inventory says before its items.
//!
//! | kind | most | rows | read by |
//! |---|---|---|---|
//! | player | 20 | `aim` 16, `life` 3, `stamina` 32, `hands` 7, `weight` 4, `effects_time` 4 (hot); `artefacts` 8, `pickup` 48 (cold) | the player's step reads `life`, `aim` and `stamina` every tick, the hands' and the pace's steps `hands` and `weight`; `artefacts` and `pickup` when something is taken, dropped or used |
//! | stored amount | 69 a player | 4 | a respawn and what uses up a stack: cold |
//! | carried battery | 20 (one a player) | `carrier` 8, `action` 3, `motion` 160, `portable` | the battery's step, while one is carried |
//!
//! Where the bounds come from: 69 is the most items a profile's table holds (`MAX_ITEMS` of the
//! match's static info, `static_info.md`), and a state's head counts one amount for each; 255
//! is the table of active objects (`[core+0x18B4C]`, ids below 0xFF) and the artefacts a state
//! can name (ids below 0xFF); six artefact slots are the quick slots 13..18
//! (`inventory::setup_from_profile` 0x2FD1C3..0x2FD2A5). A battery is carried by one player or
//! by none (`srp_validate::world::relations`), so there are as many carried as places at most.
//!
//! A carried battery is a row of a table, not a column of the places: no battery mode has more
//! than a few carried at once, and most matches have none, so a keep copies what is carried
//! and nothing for those who carry nothing.
//!
//! A state's player effects and hit effects have no column ([`crate::effects`] says why).

use engine_math::{GameTime, Vec3};
use srp_validate::world as wire;
use srp_validate::world::{ItemsAndRest, PlayerState};
use srp_validate::writer::Writer;

use crate::bounds::PLACES;
use crate::column::{Each, List};
use crate::error::{DecodeFault, EncodeFault};
use crate::id::{Kit, Place, Slot};
use crate::players::portable::{self, Portable};
use crate::{fixed, group, index, row, state_row, table};

/// The most items a profile's table holds: a head has an amount for each.
pub const MAX_STORED: usize = 69;
/// The entries of the table of active objects a state can name: ids below 0xFF.
pub const ACTIVE_OBJECTS: usize = 255;
/// The artefacts a state can name: ids below 0xFF.
pub const ARTEFACTS: usize = 255;
/// The quick slots artefacts take: 13..18.
pub const ARTEFACT_SLOTS: usize = 6;

index! {
    /// An entry of the match's table of active objects: a gun of a kit, or a battery.
    pub struct ActiveIx(u8) < ACTIVE_OBJECTS;
    /// An artefact of the world, by its rank among the map's anomalies' own.
    pub struct ArtefactIx(u8) < ARTEFACTS;
    /// An item of a place's profile, by its rank in the profile's table.
    pub struct StoredIx(u8) < MAX_STORED;
    /// A battery somebody carries: its rank among the carried ones (no order of the wire's).
    pub struct CarriedIx(u8) < PLACES;
}

row! {
    /// How the player looks and what the last input asked.
    pub struct Aim[size 16, align 4] {
        /// `m_look_pitch`.
        pub look_pitch: f32 = 0.0,
        /// `m_rotation_y`.
        pub rotation_y: f32 = 0.0,
        /// The last input's `actions_mask`.
        pub actions: u32 = 0,
        /// The last input's turn, yaw and pitch, as the two IEEE halves the input carried.
        pub input_rotation: [u16; 2] = [0; 2],
    }

    pub struct Life[size 3, align 1] {
        /// `m_is_alive`.
        pub alive: bool = false,
        /// `m_has_to_die`.
        pub has_to_die: bool = false,
        /// `m_need_to_select_animations`.
        pub need_to_select_animations: bool = false,
    }

    /// The bar that sprinting and jumping empty (`player_stamina`). The times are the game's
    /// own clock values: it counts with 0xFFFFFFFF, "never", as with any other.
    pub struct Stamina[size 32, align 4] {
        pub value: f32 = 0.0,
        /// The time of its last tick.
        pub ticked: GameTime = GameTime(0),
        /// The time of the last spending.
        pub spent: GameTime = GameTime(0),
        /// When a boost began, and the one before it.
        pub boosted: GameTime = GameTime(0),
        pub boosted_before: GameTime = GameTime(0),
        /// What the carried weight makes of sprinting's price and of the speed.
        pub spending_speed: f32 = 0.0,
        pub movement_speed: f32 = 0.0,
        /// `m_is_low_stamina`.
        pub tired: bool = false,
        pub spare: [u8; 3] = [0; 3],
    }

    /// Which kit the player has, what is in the hands and which slots are chosen.
    pub struct Hands[size 7, align 1] {
        /// The kit in use: its inventory is the one the state holds.
        pub kit: Kit = Kit::FIRST,
        /// The kit of the next spawn.
        pub next_kit: Kit = Kit::FIRST,
        /// `m_current_active_object`: what is in the hands.
        pub held: Option<ActiveIx> = None,
        /// `m_target_active_object`: what is to be there next.
        pub wanted: Option<ActiveIx> = None,
        /// `m_active_slot`.
        pub active_slot: Option<Slot> = None,
        /// `m_grenade_slot`.
        pub grenade_slot: Option<Slot> = None,
        /// `m_need_to_recalculate_weight`.
        pub recalculate_weight: bool = false,
    }

    /// Who carries a battery, and which.
    pub struct Carrier[size 8, align 4] {
        /// `m_spotted_mask`.
        pub spotted: u32 = 0,
        pub place: Place = Place::FIRST,
        /// The battery's entry of the table of active objects.
        pub battery: ActiveIx = ActiveIx::FIRST,
        /// The container it was taken from.
        pub container: Option<Container> = None,
        pub spare: u8 = 0,
    }

    /// Where a carried battery was at the start of what its carrier does with it
    /// (`victory_item_core_base_state`).
    pub struct BatteryMotion[size 160, align 4] {
        pub angular_speed: Vec3 = Vec3::ZERO,
        pub linear_speed: Vec3 = Vec3::ZERO,
        /// Its transform, and its rotation's.
        pub position: [f32; 16] = [0.0; 16],
        pub rotation: [f32; 16] = [0.0; 16],
        pub time: GameTime = GameTime(0),
        /// `m_animation_has_been_ended`.
        pub clip_over: bool = false,
        pub spare: [u8; 3] = [0; 3],
    }
}

/// One of a battery mode's two containers, by its rank in the gather rule's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Container {
    First,
    Second,
}

/// A kind of strike with a battery (exe patch 143).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Strike {
    Ram,
    Shove,
}

/// Whose clip a battery's carrier waits for the end of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum View {
    FirstPerson,
    ThirdPerson,
}

/// What a battery's carrier does with it (`victory_item_core`'s states and patch 143's). All
/// but a carry last as long as a clip, and say whose they wait for, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatteryAction {
    Take { waits: Option<View> },
    /// Until they strike so, or take something else.
    Carry { next: Strike },
    Put { waits: Option<View> },
    /// The clip up to the strike,
    Swing { strike: Strike, waits: Option<View> },
    /// and back from it.
    Recover { strike: Strike, waits: Option<View> },
}

/// The slots of an inventory that hold artefacts, from `begin` on, and what is in each: at
/// least one (`first`), at most [`ARTEFACT_SLOTS`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtefactSlots {
    /// A quick slot, 13..18.
    pub begin: Slot,
    pub first: Option<ArtefactIx>,
    pub more: List<Option<ArtefactIx>, { ARTEFACT_SLOTS - 1 }>,
}

impl ArtefactSlots {
    /// What each slot holds, from `begin` on.
    pub fn held(&self) -> impl Iterator<Item = Option<ArtefactIx>> + '_ {
        core::iter::once(self.first).chain(self.more.iter().copied())
    }
}

state_row! {
    Container[size 1, align 1] = Container::First;
    Option<Container>[size 1, align 1] = None;
    BatteryAction[size 3, align 1] = BatteryAction::Carry { next: Strike::Ram };
    Option<ArtefactSlots>[size 8, align 1] = None;
    weapon_pickup::Record[size 48, align 4] = weapon_pickup::Record::EMPTY;
}

fixed! {
    /// What every place has of a player's head.
    pub struct Players[Place; PLACES] {
        hot aim: Aim,
        hot life: Life,
        hot stamina: Stamina,
        hot hands: Hands,
        /// `m_carried_weight`.
        hot weight: f32,
        /// The player's own effect player's `m_current_time_in_ms`.
        hot effects_time: GameTime,
        cold artefacts: Option<ArtefactSlots>,
        /// Client patch 85's weapon-pickup record.
        cold pickup: weapon_pickup::Record,
    }
}

table! {
    /// For each item of a place's profile, what is left of it in storage: a stack's amount, or
    /// any other item's condition, as the game saves both (a u32).
    pub struct Stored[StoredIx; MAX_STORED] of StoredItem {
        cold left: u32,
    }

    /// The batteries in somebody's hands.
    pub struct Carried[CarriedIx; PLACES] of CarriedBattery {
        hot carrier: Carrier,
        hot action: BatteryAction,
        hot motion: BatteryMotion,
        /// The portable object a carried battery ends with.
        hot portable: Portable,
    }
}

group! {
    pub struct State {
        pub players: Players = Players::EMPTY,
        pub stored: Each<Place, Stored, PLACES> = Each::of([Stored::EMPTY; PLACES]),
        pub carried: Carried = Carried::EMPTY,
    }
}

impl State {
    /// The battery `place` carries.
    pub fn battery_of(&self, place: Place) -> Option<CarriedIx> {
        self.carried.ids().find(|id| self.carried.carrier[*id].place == place)
    }
}

fn motion_of(motion: &wire::BatteryMotion) -> BatteryMotion {
    BatteryMotion {
        angular_speed: Vec3::from_array(motion.last_angular_speed().map(srp_validate::Finite::get)),
        linear_speed: Vec3::from_array(motion.last_linear_speed().map(srp_validate::Finite::get)),
        position: motion.last_position().map(srp_validate::Finite::get),
        rotation: motion.last_rotation().map(srp_validate::Finite::get),
        time: GameTime(motion.last_time_ms()),
        clip_over: motion.animation_has_been_ended(),
        spare: [0; 3],
    }
}

fn view_of(animation: Option<wire::BatteryAnimation>) -> Option<View> {
    animation.map(|animation| match animation {
        wire::BatteryAnimation::FirstPerson => View::FirstPerson,
        wire::BatteryAnimation::ThirdPerson => View::ThirdPerson,
    })
}

fn strike_of(strike: wire::BatteryStrike) -> Strike {
    match strike {
        wire::BatteryStrike::Ram => Strike::Ram,
        wire::BatteryStrike::Shove => Strike::Shove,
    }
}

fn action_of(state: &wire::BatteryState) -> BatteryAction {
    match *state {
        wire::BatteryState::Take { animation, .. } => BatteryAction::Take { waits: view_of(animation) },
        wire::BatteryState::Carry { next, .. } => BatteryAction::Carry { next: strike_of(next) },
        wire::BatteryState::Drop { animation, .. } => BatteryAction::Put { waits: view_of(animation) },
        wire::BatteryState::Swing { strike, animation, .. } => {
            BatteryAction::Swing { strike: strike_of(strike), waits: view_of(animation) }
        }
        wire::BatteryState::Recover { strike, animation, .. } => {
            BatteryAction::Recover { strike: strike_of(strike), waits: view_of(animation) }
        }
    }
}

pub(crate) fn decode(
    place: Place,
    state: &PlayerState<'_>,
    _: &ItemsAndRest<'_, '_>,
    into: &mut State,
) -> Result<(), DecodeFault> {
    let head = state.head();
    // The check that read the items refuses a state with a player effect or a hit effect.
    if head.effect_count() != 0 || state.hit_effects().next().is_some() {
        return Err(DecodeFault::Unchecked);
    }
    let active = |id: Option<u8>| match id {
        Some(id) => ActiveIx::new(usize::from(id)).map(Some).ok_or(DecodeFault::Unchecked),
        None => Ok(None),
    };
    let slot = |slot: Option<wire::SlotId>| match slot {
        Some(slot) => Slot::of_wire(slot.get()).map(Some).ok_or(DecodeFault::Unchecked),
        None => Ok(None),
    };
    let inventory = state.inventory();
    let players = &mut into.players;
    players.aim[place] = Aim {
        look_pitch: head.look_pitch().get(),
        rotation_y: head.rotation_y().get(),
        actions: head.actions_mask(),
        input_rotation: head.input_rotation(),
    };
    players.life[place] = Life {
        alive: head.alive(),
        has_to_die: head.has_to_die(),
        need_to_select_animations: head.need_to_select_animations(),
    };
    let stamina = state.stamina();
    players.stamina[place] = Stamina {
        value: stamina.value().get(),
        ticked: GameTime(stamina.current_time_ms()),
        spent: GameTime(stamina.last_spending_time_ms()),
        boosted: GameTime(stamina.last_boost_time_ms()),
        boosted_before: GameTime(stamina.previous_boost_time_ms()),
        spending_speed: stamina.spending_speed_modifier().get(),
        movement_speed: stamina.movement_speed_modifier().get(),
        tired: stamina.is_low_stamina(),
        spare: [0; 3],
    };
    players.hands[place] = Hands {
        kit: Kit::of_wire(head.current_kit().get()).ok_or(DecodeFault::Unchecked)?,
        next_kit: Kit::of_wire(head.target_kit().get()).ok_or(DecodeFault::Unchecked)?,
        held: active(state.current_active_object())?,
        wanted: active(state.target_active_object())?,
        active_slot: slot(inventory.active_slot())?,
        grenade_slot: slot(inventory.grenade_slot())?,
        recalculate_weight: inventory.need_to_recalculate_weight(),
    };
    players.weight[place] = inventory.carried_weight().get();
    players.effects_time[place] = GameTime(head.effects_time_ms());
    players.pickup[place] = head.pickup();
    players.artefacts[place] = match inventory.artefact_slots() {
        None => None,
        Some(slots) => {
            let artefact = |id: Option<u8>| match id {
                Some(id) => ArtefactIx::new(usize::from(id)).map(Some).ok_or(DecodeFault::Unchecked),
                None => Ok(None),
            };
            let mut ids = slots.ids();
            let first = artefact(ids.next().ok_or(DecodeFault::Unchecked)?)?;
            let mut more = <List<_, { ARTEFACT_SLOTS - 1 }> as crate::column::Row>::EMPTY;
            for id in ids {
                more.push(artefact(id)?, "a place's artefact slots")?;
            }
            Some(ArtefactSlots { begin: slot(Some(slots.begin()))?.ok_or(DecodeFault::Unchecked)?, first, more })
        }
    };
    let stored = &mut into.stored[place];
    stored.clear();
    for left in head.stored() {
        stored.push(StoredItem { left })?;
    }
    if let Some(id) = into.battery_of(place) {
        into.carried.remove(id);
    }
    if let Some(battery) = inventory.carried() {
        // With another user the game reads a free battery's layout: the check holds a carried
        // one to its own place.
        if battery.user().get() != place.wire() {
            return Err(DecodeFault::Unchecked);
        }
        into.carried.push(CarriedBattery {
            carrier: Carrier {
                spotted: battery.spotted_mask(),
                place,
                battery: ActiveIx::new(usize::from(battery.id())).ok_or(DecodeFault::Unchecked)?,
                container: match battery.container() {
                    None => None,
                    Some(0) => Some(Container::First),
                    Some(1) => Some(Container::Second),
                    Some(_) => return Err(DecodeFault::Unchecked),
                },
                spare: 0,
            },
            action: action_of(&battery.state()),
            motion: motion_of(&battery.state().motion()),
            portable: portable::decode(&battery.portable())?,
        })?;
    }
    Ok(())
}

fn wire_view(view: Option<View>) -> Option<wire::BatteryAnimation> {
    view.map(|view| match view {
        View::FirstPerson => wire::BatteryAnimation::FirstPerson,
        View::ThirdPerson => wire::BatteryAnimation::ThirdPerson,
    })
}

fn wire_strike(strike: Strike) -> wire::BatteryStrike {
    match strike {
        Strike::Ram => wire::BatteryStrike::Ram,
        Strike::Shove => wire::BatteryStrike::Shove,
    }
}

fn wire_slot(slot: Slot) -> Result<wire::SlotId, EncodeFault> {
    wire::SlotId::new(slot.wire()).ok_or(EncodeFault::Unsayable("a slot past the inventory's"))
}

fn wire_kit(kit: Kit) -> Result<weapon_pickup::Kit, EncodeFault> {
    weapon_pickup::Kit::new(kit.wire()).ok_or(EncodeFault::Unsayable("a kit past a profile's"))
}

pub(crate) fn encode(from: &State, place: Place, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let players = &from.players;
    let (aim, life, hands) = (players.aim[place], players.life[place], players.hands[place]);
    let stored = &from.stored[place];
    wire::HeadFields {
        current_kit: wire_kit(hands.kit)?,
        target_kit: wire_kit(hands.next_kit)?,
        pickup: players.pickup[place],
        stored: stored.left.first(stored.len()),
        alive: life.alive,
        has_to_die: life.has_to_die,
        need_to_select_animations: life.need_to_select_animations,
        look_pitch: aim.look_pitch,
        rotation_y: aim.rotation_y,
        input_rotation: aim.input_rotation,
        actions_mask: aim.actions,
        effects_time_ms: players.effects_time[place].0,
    }
    .write(out)?;
    let active = |id: Option<ActiveIx>| id.map(|id| id.index() as u8);
    wire::write_active_objects(out, active(hands.held), active(hands.wanted))?;
    let stamina = players.stamina[place];
    wire::StaminaFields {
        value: stamina.value,
        current_time_ms: stamina.ticked.0,
        last_spending_time_ms: stamina.spent.0,
        last_boost_time_ms: stamina.boosted.0,
        previous_boost_time_ms: stamina.boosted_before.0,
        is_low_stamina: stamina.tired,
        spending_speed_modifier: stamina.spending_speed,
        movement_speed_modifier: stamina.movement_speed,
    }
    .write(out)?;
    wire::write_inventory_weight(out, players.weight[place], hands.recalculate_weight)?;
    match from.battery_of(place) {
        None => wire::write_no_carried_battery(out)?,
        Some(id) => {
            let CarriedBattery { carrier, action, motion, portable } = from.carried.row(id);
            let motion = wire::BatteryMotionFields {
                animation_has_been_ended: motion.clip_over,
                last_angular_speed: motion.angular_speed.to_array(),
                last_linear_speed: motion.linear_speed.to_array(),
                last_position: motion.position,
                last_rotation: motion.rotation,
                last_time_ms: motion.time.0,
            };
            wire::CarriedBatteryFields {
                id: carrier.battery.index() as u8,
                spotted_mask: carrier.spotted,
                user: weapon_pickup::Place::new(place.wire())
                    .ok_or(EncodeFault::Unsayable("a place past the wire's"))?,
                container: carrier.container.map(|container| container as u8),
                state: match action {
                    BatteryAction::Take { waits } => {
                        wire::BatteryStateFields::Take { motion, animation: wire_view(waits) }
                    }
                    BatteryAction::Carry { next } => {
                        wire::BatteryStateFields::Carry { motion, next: wire_strike(next) }
                    }
                    BatteryAction::Put { waits } => {
                        wire::BatteryStateFields::Drop { motion, animation: wire_view(waits) }
                    }
                    BatteryAction::Swing { strike, waits } => wire::BatteryStateFields::Swing {
                        strike: wire_strike(strike),
                        motion,
                        animation: wire_view(waits),
                    },
                    BatteryAction::Recover { strike, waits } => wire::BatteryStateFields::Recover {
                        strike: wire_strike(strike),
                        motion,
                        animation: wire_view(waits),
                    },
                },
            }
            .write(out)?;
            portable::encode(&portable, out)?;
        }
    }
    let mut ids = [None; ARTEFACT_SLOTS];
    let artefacts = match &players.artefacts[place] {
        None => None,
        Some(slots) => {
            let mut count = 0;
            for (id, held) in ids.iter_mut().zip(slots.held()) {
                *id = held.map(|artefact| artefact.index() as u8);
                count += 1;
            }
            Some((wire_slot(slots.begin)?, &ids[..count]))
        }
    };
    let slot = |slot: Option<Slot>| slot.map(wire_slot).transpose();
    wire::write_inventory_slots(out, artefacts, slot(hands.active_slot)?, slot(hands.grenade_slot)?)?;
    Ok(())
}
