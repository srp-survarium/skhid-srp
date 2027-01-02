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
//! WHAT CHANGES WHICH ROWS THERE ARE
//!
//! | what happens | operation | what holds after it |
//! |---|---|---|
//! | a player takes a battery in hand (`Battery::taken`); puts it in a container or lets it fall (`let_go`) | [`State::carry`], `carried.take` | one row a carrier, by place |
//! | a kit is filled and emptied (`fill_kit`, `empty_kit`) | [`ArtefactSlots::new`], the column set to `None` | one to six slots from a pocket on |
//! | a player takes an artefact (`take_artefact`, `game_core::supplies::ArtefactSlots::place`) | [`ArtefactSlots::put`] into the empty slot the rule names, [`ArtefactSlots::put_after_all`] when none is | the slots keep their number; the one that went is said |
//! | an artefact leaves a kit (dropped, handed over, used up) | [`ArtefactSlots::take`] | its slot is empty, the others stay where they are |
//! | a place is given its profile (`comes`) | [`State::store`] | an amount for each item of the profile, in its order |
//! | a place leaves | [`State::leave`] | nothing of it is left |
//!
//! A state's player effects and hit effects have no column ([`crate::effects`] says why).

use engine_math::{GameTime, Vec3};
use srp_validate::world as wire;
use srp_validate::world::PlayerState;
use srp_validate::writer::Writer;

use crate::bounds::PLACES;
use crate::column::{Each, Full, List, Row};
use crate::error::{DecodeFault, EncodeFault};
use crate::id::{Kit, Place, Slot};
use crate::players::portable::{self, Portable};
use crate::{fixed, group, index, row, sorted, state_row, table};

/// The most items a profile's table holds: a head has an amount for each.
pub const MAX_STORED: usize = 69;
/// The entries of the table of active objects a state can name: ids below 0xFF.
pub const ACTIVE_OBJECTS: usize = 255;
/// The artefacts a state can name: ids below 0xFF, the world's artefacts.
pub const ARTEFACTS: usize = crate::objects::MAX_ARTEFACTS;
/// The quick slots artefacts take: 13..18.
pub const ARTEFACT_SLOTS: usize = 6;

/// An artefact of the world: the one id the world's artefacts, their containers and the kits
/// name it by.
pub use crate::objects::ArtefactIx;

index! {
    /// An entry of the match's table of active objects: a gun of a kit, or a battery.
    pub struct ActiveIx(u8) < ACTIVE_OBJECTS;
    /// An item of a place's profile, by its rank in the profile's table.
    pub struct StoredIx(u8) < MAX_STORED;
    /// A battery somebody carries: its rank among the carried ones, by carrier.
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
        /// The battery.s entry of the table of active objects.
        pub battery: ActiveIx = ActiveIx::FIRST,
        /// The container it was taken from.
        pub container: Option<Container> = None,
        pub spare: [u8; 2] = [0; 2],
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
    /// `count` empty slots from `begin` on: a kit that is filled. `None` for no slot, or for
    /// more than a kit has pockets.
    pub fn new(begin: Slot, count: usize) -> Option<ArtefactSlots> {
        let mut more = List::EMPTY;
        for _ in 1..count.max(1) {
            more.push(None, "a place's artefact slots").ok()?;
        }
        (count != 0).then_some(ArtefactSlots {
            begin,
            first: None,
            more,
        })
    }

    /// How many slots there are: one to six.
    pub fn count(&self) -> usize {
        1 + self.more.len()
    }

    /// What each slot holds, from `begin` on.
    pub fn held(&self) -> impl Iterator<Item = Option<ArtefactIx>> + '_ {
        core::iter::once(self.first).chain(self.more.iter().copied())
    }

    fn slot_mut(&mut self, nth: usize) -> Option<&mut Option<ArtefactIx>> {
        match nth.checked_sub(1) {
            None => Some(&mut self.first),
            Some(more) => self.more.as_mut_slice().get_mut(more),
        }
    }

    /// Puts `artefact` into slot `nth` from `begin`, which the rule found empty
    /// (`game_core::supplies::Place::Empty`). Says whether it did: not into a slot that holds
    /// one, nor past the slots.
    pub fn put(&mut self, nth: usize, artefact: ArtefactIx) -> bool {
        match self.slot_mut(nth) {
            Some(slot @ None) => {
                *slot = Some(artefact);
                true
            }
            _ => false,
        }
    }

    /// Puts `artefact` on where every slot is taken (`game_core::supplies::Place::AfterAll`):
    /// the first slot's goes, the others move one slot down and the new one is the last.
    /// Gives back the one that went.
    pub fn put_after_all(&mut self, artefact: ArtefactIx) -> Option<ArtefactIx> {
        let went = self.first;
        let more = self.more.as_mut_slice();
        match more.first().copied() {
            None => self.first = Some(artefact),
            Some(second) => {
                self.first = second;
                more.copy_within(1.., 0);
                if let Some(last) = more.last_mut() {
                    *last = Some(artefact);
                }
            }
        }
        went
    }

    /// Takes `artefact` off: its slot is empty, the others stay where they are. Says whether
    /// it was there.
    pub fn take(&mut self, artefact: ArtefactIx) -> bool {
        for nth in 0..self.count() {
            if let Some(slot) = self.slot_mut(nth)
                && *slot == Some(artefact)
            {
                *slot = None;
                return true;
            }
        }
        false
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
    /// any other item's condition, as the game saves both (a u32). As many as the profile has
    /// items, from the place's coming on ([`State::store`]); the amounts change in place.
    pub struct Stored[StoredIx; MAX_STORED] of StoredItem with nothing {
        cold left: u32,
    }
}

sorted! {
    /// The batteries in somebody's hands, by carrier.
    pub struct Carried[CarriedIx; PLACES] of CarriedBattery by place: Place {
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
        self.carried.find(place)
    }

    /// A player takes a battery in hand (`Battery::taken`), until `carried.take` (it is put
    /// in a container or let fall, `let_go`).
    pub fn carry(&mut self, battery: CarriedBattery) -> Result<CarriedIx, Full> {
        self.carried.put(battery)
    }

    /// Gives `place` its profile's amounts, one for each item in the profile's order: what a
    /// place that comes brings.
    pub fn store(&mut self, place: Place, amounts: &[u32]) -> Result<(), Full> {
        if amounts.len() > Stored::CAPACITY {
            return Err(Full {
                table: "Stored",
                capacity: Stored::CAPACITY,
            });
        }
        let stored = &mut self.stored[place];
        stored.clear();
        for left in amounts {
            stored.put_in(usize::MAX, StoredItem { left: *left })?;
        }
        Ok(())
    }

    /// Takes everything of `place` away: a place that left.
    pub fn leave(&mut self, place: Place) {
        self.players.clear(place);
        self.stored[place].clear();
        self.carried.take(place);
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

/// The row of the battery `place` carries, of its record as a state has it.
fn carried_row(place: Place, battery: &wire::CarriedBattery) -> Result<CarriedBattery, DecodeFault> {
    // With another user the game reads a free battery's layout: the check holds a carried
    // one to its own place.
    if battery.user().get() != place.wire() {
        return Err(DecodeFault::Unchecked);
    }
    Ok(CarriedBattery {
        place,
        carrier: Carrier {
            spotted: battery.spotted_mask(),
            battery: ActiveIx::new(usize::from(battery.id())).ok_or(DecodeFault::Unchecked)?,
            container: match battery.container() {
                None => None,
                Some(0) => Some(Container::First),
                Some(1) => Some(Container::Second),
                Some(_) => return Err(DecodeFault::Unchecked),
            },
            spare: [0; 2],
        },
        action: action_of(&battery.state()),
        motion: motion_of(&battery.state().motion()),
        portable: portable::decode(&battery.portable())?,
    })
}

/// Reads the record of the battery `place` carries, alone: `record` as the battery's own
/// writer writes it behind its id (from its spotted mask to its portable object's end), `id`
/// its entry of the table of active objects. Says how many bytes the record takes. For who
/// gathers a head from a game's objects, where the battery writes its own record.
pub(crate) fn decode_carried(record: &[u8], id: u8, place: Place, into: &mut State) -> Result<usize, DecodeFault> {
    let (battery, len) = wire::CarriedBattery::of_record(record, id).map_err(|_| DecodeFault::Unchecked)?;
    let row = carried_row(place, &battery)?;
    into.carried.take(place);
    into.carried.put(row)?;
    Ok(len)
}

/// Reads the head of a state. Its items are not asked: the head is read without the match's
/// kits.
pub(crate) fn decode(place: Place, state: &PlayerState<'_>, into: &mut State) -> Result<(), DecodeFault> {
    let head = state.head();
    // No column holds a player effect or a hit effect: a state with one is not read.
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
            let mut more = <List<_, { ARTEFACT_SLOTS - 1 }> as Row>::EMPTY;
            for id in ids {
                more.push(artefact(id)?, "a place's artefact slots")?;
            }
            Some(ArtefactSlots { begin: slot(Some(slots.begin()))?.ok_or(DecodeFault::Unchecked)?, first, more })
        }
    };
    let stored = &mut into.stored[place];
    stored.clear();
    for left in head.stored() {
        stored.put_in(usize::MAX, StoredItem { left })?;
    }
    into.carried.take(place);
    if let Some(battery) = inventory.carried() {
        into.carried.put(carried_row(place, &battery)?)?;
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
    if !encode_carried(from, place, out)? {
        wire::write_no_carried_battery(out)?;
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

/// Writes the battery `place` carries as a state has it, its id and then its record (from
/// its spotted mask to its portable object's end, what the battery's own reader takes), and
/// says whether it carries one: nothing is written for a place that carries none.
pub(crate) fn encode_carried(from: &State, place: Place, out: &mut Writer<'_>) -> Result<bool, EncodeFault> {
    match from.battery_of(place) {
        None => Ok(false),
        Some(id) => {
            let CarriedBattery {
                carrier,
                action,
                motion,
                portable,
                ..
            } = from.carried.row(id);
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
            Ok(true)
        }
    }
}

// What each of these says of a world, for its number (`crate::told`).

crate::told::a_set!(Container, Strike, View);

impl crate::told::Tells for BatteryAction {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            BatteryAction::Take { waits } => {
                to.byte(0);
                crate::told::Tells::tell(waits, to);
            }
            BatteryAction::Carry { next } => {
                to.byte(1);
                crate::told::Tells::tell(next, to);
            }
            BatteryAction::Put { waits } => {
                to.byte(2);
                crate::told::Tells::tell(waits, to);
            }
            BatteryAction::Swing { strike, waits } => {
                to.byte(3);
                crate::told::Tells::tell(strike, to);
                crate::told::Tells::tell(waits, to);
            }
            BatteryAction::Recover { strike, waits } => {
                to.byte(4);
                crate::told::Tells::tell(strike, to);
                crate::told::Tells::tell(waits, to);
            }
        }
    }
}

impl crate::told::Tells for ArtefactSlots {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.begin, to);
        crate::told::Tells::tell(&self.first, to);
        crate::told::Tells::tell(&self.more, to);
    }
}
