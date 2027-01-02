//! What the players carry: the items of each one's kit, and their guns.
//!
//! | kind | most | columns (row size, alignment) | read by |
//! |---|---|---|---|
//! | slot of an inventory | 460: 23 for each of 20 places | hot `left` 8/4; cold `class` 1/1 | supplies (a reload, a pick-up, a use) read `left`; `class` is the kit's, set at a spawn |
//! | gun | 40: the two weapon slots of each place | hot `gun` 20/4 | a gun's step, a reload |
//! | gun in the hands | 20: one a place | hot `switch` 8/4, `recoil` 60/4, `spread` 44/4, `aim` 56/4, `action` 11/1, `portable` 120/4; cold `kit` 1/1, `held` 1/1 | the held gun's step: `recoil` and `spread` at a shot and every tick after it, `aim` while aiming, `action` every tick, `portable` every tick (the selector) |
//! | medicine in use | 260 | hot `slot` 2/2, `course` 8/4, `applied` 68/4 | the medkits' step |
//! | oxygen tank | 260 | hot `slot` 2/2, `tank` 12/4 | the tanks' step |
//!
//! The bounds: an inventory has 23 slots (`inventory::deserialize`'s loop, 0x2FE7A9), two of
//! them a weapon's (7 and 10) and eight ammunition's, so 13 can hold a medkit or a tank; a
//! state reads its hands' part for one gun only, the one its player holds (0x2E35B1). The game
//! data puts medicines in the six pockets alone and a tank on the back (`slots_restrictions`:
//! 120 uses and 20 tanks for twenty places), but the game goes by an item's class, not by its
//! slot, so the bound stays the format's 13 slots a place.
//!
//! A medicine's applied influences are one for each entry of its item's `data.influences`.
//! The game has no bound for them but the count's byte (the medkit's +288h, read at 0x33CCB0:
//! 255), and no buffer of its own: it allocates count x 20 bytes of records and count x 4 of
//! applied amounts (0x33CCCC, 0x33CCF5). An influence works on one pool and a body has eight
//! kinds of them (`damage_model.md`); the game data's medicines have 7 at most, which is the
//! most seen too (in the 1,003 medicines in use of 5,144 recorded worlds). [`MAX_INFLUENCES`]
//! is 16: a row for the byte's 255 would be 1,024 bytes for each of 260 uses. One with more is
//! [`Full`], not read short. Those worlds have at most 5 medicines in use at once and 1 tank.
//!
//! The wire does not say which slots hold an item nor what each one is: a game reads a state
//! against its own kit objects. Here the rows say it: a slot holds an item when its `left` is
//! there, `class` says what the kit made in it, and a gun's row has a chamber's flag, a
//! mechanism's state, an ammunition switch and its hands' part exactly when the gun saves
//! them. So a state is written back with no kit at hand.
//!
//! WHAT CHANGES WHICH ROWS THERE ARE
//!
//! | what happens | operation | what holds after it |
//! |---|---|---|
//! | a slot is given an item: a kit is filled, a gun is picked up (patch 85), a stack comes back (`Supplies::set`) | [`State::put_item`] | the slot holds the item with what its class has: a tank its row, a gun its state; nothing of what it held before |
//! | an item goes: a kit is emptied, a gun is swapped out, an artefact's slot is freed (`Supplies::remove`) | [`State::take_item`] | no use, no tank, no gun and no hands' part of an item that is not there |
//! | a medicine begins to work; it stops or is over (`Medicine::start`, `stop`, `rest`) | [`State::start_course`], `courses.take` | one use a slot, by slot, of a slot that holds a medicine; one applied amount for each influence |
//! | a gun comes to the hands; the hands are empty | [`State::take_up`], [`State::put_away`] | the hands' rows are a held gun's, or empty |
//! | a place leaves | [`State::clear`] | nothing of it is left |
//!
//! Every item of a state names its owner: the state's own place, the kit it uses and the item's
//! own slot (anything else is refused, `ItemState::check`). So an item has no owner field; the
//! kit is kept once a place (`kit`).
//!
//! [`Full`]: crate::column::Full

use core::num::NonZeroU32;

use engine_math::{GameTime, Vec3};
use srp_validate::world as wire;
use srp_validate::world::{ItemsAndRest, PlayerState};
use srp_validate::writer::Writer;

use super::portable::{self, Portable, number};
use crate::bounds::{PLACES, SLOTS};
use crate::column::{Full, List, Row};
use crate::error::{DecodeFault, EncodeFault, Refused};
use crate::id::{Kit, Place, Slot, WeaponSlot};
use crate::units::Moment;
use crate::{fixed, group, index, row, sorted, state_row};

/// The slots of every place's inventory.
pub const ITEM_SLOTS: usize = PLACES * SLOTS;
/// The weapon slots of every place.
pub const GUNS: usize = PLACES * 2;
/// The slots of an inventory that are neither a weapon's nor ammunition's
/// (`srp_validate::world::{WEAPON_SLOTS, AMMO_SLOTS}`): where a kit has a medkit or a tank.
const OTHER_SLOTS: usize = SLOTS - wire::WEAPON_SLOTS.len() - wire::AMMO_SLOTS.len();
pub const MAX_COURSES: usize = PLACES * OTHER_SLOTS;
pub const MAX_TANKS: usize = PLACES * OTHER_SLOTS;
/// The influences one medicine applies at most (the module's doc).
pub const MAX_INFLUENCES: usize = 16;

index! {
    /// A slot of a place's inventory.
    pub struct SlotIx(u16) < ITEM_SLOTS;
    /// A weapon slot of a place.
    pub struct GunIx(u8) < GUNS;
    /// A medicine in use: its rank among them, by slot.
    pub struct CourseIx(u16) < MAX_COURSES;
    /// An oxygen tank: its rank among them, by slot.
    pub struct TankIx(u16) < MAX_TANKS;
}

impl SlotIx {
    pub const fn of(place: Place, slot: Slot) -> SlotIx {
        match SlotIx::new(place.index() * SLOTS + slot.index()) {
            Some(id) => id,
            None => panic!("a place's slot is below the slots of all places"),
        }
    }

    pub const fn place(self) -> Place {
        match Place::new(self.index() / SLOTS) {
            Some(place) => place,
            None => panic!("a slot of all places is of one of them"),
        }
    }

    pub const fn slot(self) -> Slot {
        match Slot::new(self.index() % SLOTS) {
            Some(slot) => slot,
            None => panic!("a remainder by the slots is a slot"),
        }
    }
}

impl GunIx {
    pub const fn of(place: Place, slot: WeaponSlot) -> GunIx {
        match GunIx::new(place.index() * 2 + slot as usize) {
            Some(id) => id,
            None => panic!("a place's weapon slot is below the weapon slots of all places"),
        }
    }
}

/// How much is left of an item: a stack's count, or any other item's condition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Left {
    Amount(u16),
    Condition(f32),
}

/// What a kit made in a slot, by what it saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Class {
    /// Armour, ammunition, a booster, a set of grenades or of traps: nothing but how much is
    /// left.
    Plain,
    /// A medkit, a bandage, a painkiller, an antitoxin: its use while in use ([`Courses`]).
    Medicine,
    /// Its air ([`Tanks`]).
    OxygenTank,
    /// Its state ([`Guns`]), and the hands' part while held ([`Hands`]).
    Gun,
}

/// The state of a gun's pneumatic, capacitor or clockwork mechanism (exe patch 420).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mechanism {
    pub pressure: u8,
    pub spin: u8,
    pub heat: u8,
}

row! {
    /// What every gun saves, in the hands or not.
    pub struct Gun[size 20, align 4] {
        /// Its minstd_rand's state, 1 to 2^31 - 2.
        pub random: u32 = 1,
        /// `None`: not ticked since its spawn.
        pub last_tick: Option<Moment> = None,
        pub in_magazine: u8 = 0,
        /// Which of its config's fire queues.
        pub fire_queue: u8 = 0,
        /// Which of its ammunition list's entries is loaded.
        pub ammunition: u8 = 0,
        pub load_on_next_activate: bool = false,
        /// `None`: a gun with no chamber state.
        pub chambered: Option<bool> = None,
        /// `None`: an ordinary firearm.
        pub mechanism: Option<Mechanism> = None,
        pub spare: [u8; 3] = [0; 3],
    }

    /// A value on its way to another (`transition_helper`).
    pub struct Transition[size 20, align 4] {
        pub current: f32 = 0.0,
        pub start: f32 = 0.0,
        pub target: f32 = 0.0,
        pub time: f32 = 0.0,
        /// `None`: settled.
        pub started: Option<Moment> = None,
    }

    /// The last shot's kick.
    pub struct Shot[size 56, align 4] {
        pub at: Moment = Moment::EMPTY,
        pub recoil: Vec3 = Vec3::ZERO,
        pub speed: Vec3 = Vec3::ZERO,
        /// Its pid controller's error and integral.
        pub error: Vec3 = Vec3::ZERO,
        pub integral: Vec3 = Vec3::ZERO,
        /// The shot's place in its run (exe patch 274); it stops at 255.
        pub streak: u8 = 0,
        pub spare: [u8; 3] = [0; 3],
    }

    /// The recoil calculator.
    pub struct Recoil[size 60, align 4] {
        pub seed: u32 = 0,
        /// `None`: no shot since the gun came to the hands.
        pub last_shot: Option<Shot> = None,
    }

    /// The dispersion calculator.
    pub struct Spread[size 44, align 4] {
        pub character: Transition = Transition::EMPTY,
        pub weapon: Transition = Transition::EMPTY,
        pub skill_influence: f32 = 0.0,
    }

    /// The sway of a gun at the eye (`breath_vibration_calculator`).
    pub struct Breath[size 36, align 4] {
        pub phase_time: f32 = 0.0,
        pub vibration: [f32; 2] = [0.0; 2],
        pub amplitude: f32 = 0.0,
        pub holding_reserve: f32 = 0.0,
        pub speed_factor: f32 = 0.0,
        pub penalty_factor: f32 = 0.0,
        pub not_holding_delay: f32 = 0.0,
        pub state: BreathState = BreathState::Normal,
        pub spare: [u8; 3] = [0; 3],
    }

    /// Aiming.
    pub struct Aim[size 56, align 4] {
        pub progress: Transition = Transition::EMPTY,
        /// `Some`: the gun is aimed.
        pub breath: Option<Breath> = None,
    }

    /// What a state that waits for an animation saves: whether one ended, and which of the
    /// state's own it waits for.
    pub struct Wait[size 3, align 1] {
        pub ended: bool = false,
        pub waits_for: Option<u8> = None,
    }

    /// What a gun in the hands does.
    pub struct Action[size 11, align 1] {
        pub sprint_wait: Option<SprintAnimation> = None,
        pub auto_reload: bool = false,
        /// The state's rank among the gun's states, as its config lists them.
        pub state: u8 = 0,
        pub logic: Logic = Logic::Idle { ended: false },
    }

    /// A medicine in use: what is left of its use time and of its work, ms.
    pub struct Course[size 8, align 4] {
        pub activity_ms: u32 = 0,
        pub delay_ms: u32 = 0,
    }

    /// An oxygen tank.
    pub struct Tank[size 12, align 4] {
        pub amount_ms: u32 = 0,
        /// Oxygen Rush's boost on it (exe patch 180): `None` off.
        pub rush: Option<RushEnd> = None,
        /// Its use without a break toward the next Oxygen Rush, below 20,000 ms of air.
        pub used_ms: u16 = 0,
        pub active: bool = false,
        pub spare: u8 = 0,
    }
}

/// The clock Oxygen Rush lasts until: any but 0 (`technical_skills::OxygenRush`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct RushEnd(NonZeroU32);

impl RushEnd {
    pub const fn time(self) -> GameTime {
        GameTime(self.0.get())
    }
}

/// The breath's state machine (`m_logic`; the order LIKELY).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BreathState {
    Normal,
    Holding,
    ShortBreathing,
}

/// The animation a sprint waits for: the handle the game stores, 0, 2 or 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SprintAnimation {
    Handle0 = 0,
    Handle2 = 2,
    Handle4 = 4,
}

/// Which of a double-barrel's or a pistol's two fire animations plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FireAnimation {
    First,
    Second,
}

/// A shotgun reload's steps (the order LIKELY).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ReloadStep {
    Start,
    OneRound,
    Finish,
}

/// A throw's steps (the names and the order LIKELY).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ThrowStep {
    PullPin,
    Idle,
    Throw,
}

/// The state of a held gun's state machine, each with what it saves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Logic {
    /// Idle, preview.
    Idle { ended: bool },
    /// Show, hide, reload, chamber.
    Animated(Wait),
    Fire { wait: Wait, in_queue: u8, can_reset_queue: bool },
    /// A double-barrel's or a pistol's fire.
    FireTwice { wait: Wait, in_queue: u8, can_reset_queue: bool, animation: FireAnimation },
    Melee { wait: Wait, melee_ended: bool },
    ShotgunReload { ended: bool, step: ReloadStep, step_wait: Wait },
    /// `grenade_slot`: the slot of the grenade set thrown from; `None` with no grenade held (a
    /// Sponge let go, exe patch 59). `grenade`: which of the set.
    ThrowGrenade { ended: bool, step: ThrowStep, step_wait: Wait, grenade_slot: Option<Slot>, grenade: Option<u8> },
}

/// A held gun's switch to another ammunition of its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmmoSwitch {
    /// A list of under two: nothing to switch to.
    Single,
    Idle,
    /// At `at` to entry `next` of the list.
    To { at: Moment, next: u8 },
}

state_row! {
    Option<Left>[size 8, align 4] = None;
    Class[size 1, align 1] = Class::Plain;
    Option<Gun>[size 20, align 4] = None;
    BreathState[size 1, align 1] = BreathState::Normal;
    Option<Breath>[size 36, align 4] = None;
    Option<Shot>[size 56, align 4] = None;
    Option<Mechanism>[size 4, align 1] = None;
    Option<SprintAnimation>[size 1, align 1] = None;
    Logic[size 8, align 1] = Logic::Idle { ended: false };
    AmmoSwitch[size 8, align 4] = AmmoSwitch::Single;
    Option<RushEnd>[size 4, align 4] = None;
}

fixed! {
    /// Every place's inventory, slot by slot.
    pub struct Slots[SlotIx; ITEM_SLOTS] {
        /// How much is left of the slot's item; `None`: the slot holds none.
        hot left: Option<Left>,
        /// What the item is. Means something only while the slot holds one.
        cold class: Class,
    }

    /// The gun of each weapon slot of each place; `None`: the slot holds none.
    pub struct Guns[GunIx; GUNS] {
        hot gun: Option<Gun>,
    }

    /// What each place has in its hands of its guns. The hot rows mean something only while
    /// `held` names a gun.
    pub struct Hands[Place; PLACES] {
        /// The kit the place's items are of.
        cold kit: Kit,
        /// The weapon slot of the gun in the hands: the one gun that has its hands' part.
        cold held: Option<WeaponSlot>,
        hot switch: AmmoSwitch,
        hot recoil: Recoil,
        hot spread: Spread,
        hot aim: Aim,
        hot action: Action,
        hot portable: Portable,
    }
}

sorted! {
    /// The medicines in use, by slot: one a slot at most.
    pub struct Courses[CourseIx; MAX_COURSES] of InUse by slot: SlotIx {
        hot course: Course,
        /// What each of its influences has done so far.
        hot applied: List<f32, MAX_INFLUENCES>,
    }

    /// The oxygen tanks, by slot: one for each slot that holds a tank.
    pub struct Tanks[TankIx; MAX_TANKS] of Carried by slot: SlotIx {
        hot tank: Tank,
    }
}

group! {
    /// The items of every place.
    pub struct State {
        pub slots: Slots = Slots::EMPTY,
        pub guns: Guns = Guns::EMPTY,
        pub hands: Hands = Hands::EMPTY,
        pub courses: Courses = Courses::EMPTY,
        pub tanks: Tanks = Tanks::EMPTY,
    }
}

/// What a slot is given: an item of each class with what only that class has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Put {
    Plain,
    /// Not in use.
    Medicine,
    OxygenTank(Tank),
    /// In one of the two weapon slots alone.
    Gun(Gun),
}

/// A gun's part in its holder's hands, whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InHands {
    pub switch: AmmoSwitch,
    pub recoil: Recoil,
    pub spread: Spread,
    pub aim: Aim,
    pub action: Action,
    pub portable: Portable,
}

const NO_ITEM: Refused = Refused::Missing { table: "Slots" };
const NO_GUN: Refused = Refused::Missing { table: "Guns" };

impl State {
    /// The medicine in use of `slot`, if one is.
    pub fn course_of(&self, slot: SlotIx) -> Option<CourseIx> {
        self.courses.find(slot)
    }

    /// The tank of `slot`, if the slot holds one.
    pub fn tank_of(&self, slot: SlotIx) -> Option<TankIx> {
        self.tanks.find(slot)
    }

    /// Gives `slot` an item, in place of what it held (`Supplies::set`: a kit that is filled,
    /// a gun picked up, a stack that came back): the slot holds it with `left` of it, and has
    /// what its class has and nothing of another's (a tank its air, a gun its state; no
    /// medicine in use, and no gun in the hands that is not there any more).
    pub fn put_item(&mut self, slot: SlotIx, left: Left, item: Put) -> Result<(), Refused> {
        let weapon = WeaponSlot::of_wire(slot.slot().wire());
        if matches!(item, Put::Gun(_)) && weapon.is_none() {
            return Err(NO_GUN);
        }
        if matches!(item, Put::OxygenTank(_)) && !self.tanks.has(slot) && self.tanks.room() == 0 {
            return Err(Refused::Full(Full {
                table: "Tanks",
                capacity: MAX_TANKS,
            }));
        }
        self.take_item(slot);
        self.slots.left[slot] = Some(left);
        self.slots.class[slot] = match item {
            Put::Plain => Class::Plain,
            Put::Medicine => Class::Medicine,
            Put::OxygenTank(tank) => {
                self.tanks.put(Carried { slot, tank })?;
                Class::OxygenTank
            }
            Put::Gun(gun) => {
                if let Some(weapon) = weapon {
                    self.guns.gun[GunIx::of(slot.place(), weapon)] = Some(gun);
                }
                Class::Gun
            }
        };
        Ok(())
    }

    /// Takes the item of `slot` away (`Supplies::remove`): the slot holds none, and nothing
    /// of the item is left (its use, its air, its gun's state, its part in the hands).
    pub fn take_item(&mut self, slot: SlotIx) {
        self.slots.clear(slot);
        self.courses.take(slot);
        self.tanks.take(slot);
        if let Some(weapon) = WeaponSlot::of_wire(slot.slot().wire()) {
            let place = slot.place();
            self.guns.gun[GunIx::of(place, weapon)] = None;
            if self.hands.held[place] == Some(weapon) {
                self.put_away(place);
            }
        }
    }

    /// A medicine begins to work (`Medicine::start`), with a nought for each influence of
    /// its item, until `courses.take` (`stop`, `rest`). The slot holds a medicine.
    pub fn start_course(
        &mut self,
        slot: SlotIx,
        course: Course,
        influences: usize,
    ) -> Result<CourseIx, Refused> {
        if self.slots.left[slot].is_none() || self.slots.class[slot] != Class::Medicine {
            return Err(NO_ITEM);
        }
        let mut applied = List::EMPTY;
        for _ in 0..influences {
            applied.push(0.0, "a medicine's influences")?;
        }
        Ok(self.courses.put(InUse {
            slot,
            course,
            applied,
        })?)
    }

    /// A gun comes to its holder's hands (`take_a_gun`, the switch): the one gun of the place
    /// that has a part there. The slot holds a gun.
    pub fn take_up(
        &mut self,
        place: Place,
        weapon: WeaponSlot,
        hands: InHands,
    ) -> Result<(), Refused> {
        if self.guns.gun[GunIx::of(place, weapon)].is_none() {
            return Err(NO_GUN);
        }
        self.hands.held[place] = Some(weapon);
        self.hands.switch[place] = hands.switch;
        self.hands.recoil[place] = hands.recoil;
        self.hands.spread[place] = hands.spread;
        self.hands.aim[place] = hands.aim;
        self.hands.action[place] = hands.action;
        self.hands.portable[place] = hands.portable;
        Ok(())
    }

    /// The hands of `place` hold no gun: nothing of the one they held is left there, so two
    /// worlds with empty hands are the same world.
    pub fn put_away(&mut self, place: Place) {
        let kit = self.hands.kit[place];
        self.hands.clear(place);
        self.hands.kit[place] = kit;
    }

    /// Takes everything of `place` away: a place that left, or whose state is read anew.
    pub fn clear(&mut self, place: Place) {
        for slot in Slot::all() {
            self.slots.clear(SlotIx::of(place, slot));
        }
        for slot in [WeaponSlot::First, WeaponSlot::Second] {
            self.guns.clear(GunIx::of(place, slot));
        }
        self.hands.clear(place);
        self.courses.take_where(|slot| slot.place() == place);
        self.tanks.take_where(|slot| slot.place() == place);
    }
}

fn vec3(floats: [srp_validate::Finite; 3]) -> Vec3 {
    Vec3::from_array(floats.map(srp_validate::Finite::get))
}

fn transition_of(view: wire::Transition) -> Transition {
    Transition {
        current: view.current_value().get(),
        start: view.start_value().get(),
        target: view.target_value().get(),
        time: view.transition_time().get(),
        started: view.start_transition_time_ms().and_then(Moment::of_wire),
    }
}

fn wait_of(view: wire::AnimationWait) -> Wait {
    Wait { ended: view.animation_has_been_ended(), waits_for: view.index_of_animation_to_wait() }
}

fn logic_of(view: wire::StateData) -> Result<Logic, DecodeFault> {
    Ok(match view {
        wire::StateData::Idle { animation_has_been_ended } => Logic::Idle { ended: animation_has_been_ended },
        wire::StateData::AnimationEnd(wait) => Logic::Animated(wait_of(wait)),
        wire::StateData::Fire(fire) => Logic::Fire {
            wait: wait_of(fire.wait()),
            in_queue: fire.bullets_in_queue(),
            can_reset_queue: fire.can_reset_fire_queue(),
        },
        wire::StateData::FireTwice { fire, weapon_animation } => Logic::FireTwice {
            wait: wait_of(fire.wait()),
            in_queue: fire.bullets_in_queue(),
            can_reset_queue: fire.can_reset_fire_queue(),
            animation: match weapon_animation {
                wire::FireAnimation::First => FireAnimation::First,
                wire::FireAnimation::Second => FireAnimation::Second,
            },
        },
        wire::StateData::Melee { wait, melee_animation_ended } => {
            Logic::Melee { wait: wait_of(wait), melee_ended: melee_animation_ended }
        }
        wire::StateData::ShotgunReload { animation_has_been_ended, step, step_wait } => Logic::ShotgunReload {
            ended: animation_has_been_ended,
            step: match step {
                wire::ReloadStep::Start => ReloadStep::Start,
                wire::ReloadStep::OneRound => ReloadStep::OneRound,
                wire::ReloadStep::Finish => ReloadStep::Finish,
            },
            step_wait: wait_of(step_wait),
        },
        wire::StateData::ThrowGrenade { animation_has_been_ended, step, step_wait, grenade_slot, grenade_index } => {
            Logic::ThrowGrenade {
                ended: animation_has_been_ended,
                step: match step {
                    wire::ThrowStep::PullPin => ThrowStep::PullPin,
                    wire::ThrowStep::Idle => ThrowStep::Idle,
                    wire::ThrowStep::Throw => ThrowStep::Throw,
                },
                step_wait: wait_of(step_wait),
                grenade_slot: match grenade_slot {
                    Some(slot) => Some(Slot::of_wire(slot.get()).ok_or(DecodeFault::Unchecked)?),
                    None => None,
                },
                grenade: grenade_index,
            }
        }
    })
}

/// A held gun's part read into `place`'s rows.
fn decode_hands(place: Place, slot: WeaponSlot, view: &wire::InHand, into: &mut Hands) -> Result<(), DecodeFault> {
    if into.held[place].is_some() {
        // The walk reads the hands' part of one gun, the one the state's player holds.
        return Err(DecodeFault::Unchecked);
    }
    into.held[place] = Some(slot);
    into.switch[place] = match view.ammo_switch() {
        wire::AmmoSwitch::NotSaved => AmmoSwitch::Single,
        wire::AmmoSwitch::Idle => AmmoSwitch::Idle,
        wire::AmmoSwitch::To { time_ms, next_ammo_id } => {
            AmmoSwitch::To { at: Moment::of_wire(time_ms).ok_or(DecodeFault::Unchecked)?, next: next_ammo_id }
        }
    };
    let recoil = view.recoil();
    into.recoil[place] = Recoil {
        seed: recoil.random_seed(),
        last_shot: match recoil.last_shot() {
            Some(shot) => Some(Shot {
                at: Moment::of_wire(shot.time_ms()).ok_or(DecodeFault::Unchecked)?,
                recoil: vec3(shot.recoil()),
                speed: vec3(shot.recoil_speed()),
                error: vec3(shot.error()),
                integral: vec3(shot.integral()),
                streak: shot.streak().byte(),
                spare: [0; 3],
            }),
            None => None,
        },
    };
    into.spread[place] = Spread {
        character: transition_of(view.character_dispersion()),
        weapon: transition_of(view.weapon_dispersion()),
        skill_influence: view.skill_influence().get(),
    };
    into.aim[place] = Aim {
        progress: transition_of(view.aim_progress()),
        breath: view.breath().map(|breath| Breath {
            phase_time: breath.phase_time().get(),
            vibration: breath.vibration().map(srp_validate::Finite::get),
            amplitude: breath.amplitude().get(),
            holding_reserve: breath.breath_holding_reserve().get(),
            speed_factor: breath.speed_factor().get(),
            penalty_factor: breath.penalty_factor().get(),
            not_holding_delay: breath.not_holding_breath_delay().get(),
            state: match breath.state() {
                wire::BreathState::Normal => BreathState::Normal,
                wire::BreathState::Holding => BreathState::Holding,
                wire::BreathState::ShortBreathing => BreathState::ShortBreathing,
            },
            spare: [0; 3],
        }),
    };
    into.action[place] = Action {
        sprint_wait: match view.sprint_animation_to_wait_for().map(wire::SprintAnimation::get) {
            None => None,
            Some(0) => Some(SprintAnimation::Handle0),
            Some(2) => Some(SprintAnimation::Handle2),
            Some(4) => Some(SprintAnimation::Handle4),
            Some(_) => return Err(DecodeFault::Unchecked),
        },
        auto_reload: view.need_to_auto_reload(),
        state: view.state_index(),
        logic: logic_of(view.state())?,
    };
    into.portable[place] = portable::decode(&view.portable())?;
    Ok(())
}

pub(crate) fn decode(
    place: Place,
    _state: &PlayerState<'_>,
    rest: &ItemsAndRest<'_, '_>,
    into: &mut State,
) -> Result<(), DecodeFault> {
    into.clear(place);
    for (slot, item) in rest.by_slot() {
        let slot = Slot::of_wire(slot).ok_or(DecodeFault::Unchecked)?;
        let at = SlotIx::of(place, slot);
        // An item of a state is its own player's, of the kit it uses, in its own slot.
        let owner = item.owner().ok_or(DecodeFault::Unchecked)?;
        if owner.place().get() != place.wire() || owner.slot().get() != slot.wire() {
            return Err(DecodeFault::Unchecked);
        }
        into.hands.kit[place] = Kit::of_wire(owner.kit().get()).ok_or(DecodeFault::Unchecked)?;
        into.slots.left[at] = Some(match item.left() {
            wire::Left::Amount(amount) => Left::Amount(amount),
            wire::Left::Condition(condition) => Left::Condition(condition.get()),
        });
        into.slots.class[at] = match item.body() {
            wire::ItemBody::None => Class::Plain,
            wire::ItemBody::Medkit(medkit) => {
                if let Some(active) = medkit.active() {
                    let mut applied = List::EMPTY;
                    for influence in active.applied_influences() {
                        applied.push(influence.get(), "a medicine's influences")?;
                    }
                    into.courses.put(InUse {
                        slot: at,
                        course: Course {
                            activity_ms: active.activity_time_ms(),
                            delay_ms: active.delay_ms(),
                        },
                        applied,
                    })?;
                }
                Class::Medicine
            }
            wire::ItemBody::OxygenTank(tank) => {
                into.tanks.put(Carried {
                    slot: at,
                    tank: Tank {
                        amount_ms: tank.amount_ms(),
                        rush: NonZeroU32::new(tank.oxygen_rush().raw()).map(RushEnd),
                        used_ms: tank.oxygen_rush_use().raw(),
                        active: tank.active(),
                        spare: 0,
                    },
                })?;
                Class::OxygenTank
            }
            wire::ItemBody::Weapon(weapon) => {
                // An inventory has guns in its two weapon slots alone.
                let hand = WeaponSlot::of_wire(slot.wire())
                    .ok_or(Full { table: "the guns of a slot that is no weapon's", capacity: 0 })?;
                into.guns.gun[GunIx::of(place, hand)] = Some(Gun {
                    random: weapon.random_generator(),
                    last_tick: weapon.last_tick_time_ms().and_then(Moment::of_wire),
                    in_magazine: weapon.ammo_in_magazine(),
                    fire_queue: weapon.fire_queue_type(),
                    ammunition: weapon.current_ammo_id(),
                    load_on_next_activate: weapon.load_ammo_on_next_activate(),
                    chambered: weapon.round_chambered(),
                    mechanism: weapon.mechanism().map(|wire::MechanismState { pressure, spin, heat }| Mechanism {
                        pressure,
                        spin,
                        heat,
                    }),
                    spare: [0; 3],
                });
                if let Some(in_hand) = weapon.in_hand() {
                    decode_hands(place, hand, &in_hand, &mut into.hands)?;
                }
                Class::Gun
            }
        };
    }
    Ok(())
}

fn wire_transition(transition: Transition) -> wire::TransitionFields {
    wire::TransitionFields {
        current_value: transition.current,
        start_value: transition.start,
        target_value: transition.target,
        transition_time: transition.time,
        start_transition_time_ms: transition.started.map(Moment::ms),
    }
}

fn wire_wait(wait: Wait) -> wire::AnimationWait {
    wire::AnimationWait::new(wait.ended, wait.waits_for)
}

fn wire_logic(logic: Logic) -> Result<wire::StateData, EncodeFault> {
    Ok(match logic {
        Logic::Idle { ended } => wire::StateData::Idle { animation_has_been_ended: ended },
        Logic::Animated(wait) => wire::StateData::AnimationEnd(wire_wait(wait)),
        Logic::Fire { wait, in_queue, can_reset_queue } => {
            wire::StateData::Fire(wire::Fire::new(wire_wait(wait), in_queue, can_reset_queue))
        }
        Logic::FireTwice { wait, in_queue, can_reset_queue, animation } => wire::StateData::FireTwice {
            fire: wire::Fire::new(wire_wait(wait), in_queue, can_reset_queue),
            weapon_animation: match animation {
                FireAnimation::First => wire::FireAnimation::First,
                FireAnimation::Second => wire::FireAnimation::Second,
            },
        },
        Logic::Melee { wait, melee_ended } => {
            wire::StateData::Melee { wait: wire_wait(wait), melee_animation_ended: melee_ended }
        }
        Logic::ShotgunReload { ended, step, step_wait } => wire::StateData::ShotgunReload {
            animation_has_been_ended: ended,
            step: match step {
                ReloadStep::Start => wire::ReloadStep::Start,
                ReloadStep::OneRound => wire::ReloadStep::OneRound,
                ReloadStep::Finish => wire::ReloadStep::Finish,
            },
            step_wait: wire_wait(step_wait),
        },
        Logic::ThrowGrenade { ended, step, step_wait, grenade_slot, grenade } => wire::StateData::ThrowGrenade {
            animation_has_been_ended: ended,
            step: match step {
                ThrowStep::PullPin => wire::ThrowStep::PullPin,
                ThrowStep::Idle => wire::ThrowStep::Idle,
                ThrowStep::Throw => wire::ThrowStep::Throw,
            },
            step_wait: wire_wait(step_wait),
            grenade_slot: match grenade_slot {
                Some(slot) => Some(wire::SlotId::new(slot.wire()).ok_or(EncodeFault::Unsayable("a slot past the wire's"))?),
                None => None,
            },
            grenade_index: grenade,
        },
    })
}

fn wire_hands(place: Place, from: &Hands) -> Result<wire::InHandFields, EncodeFault> {
    let recoil = from.recoil[place];
    let spread = from.spread[place];
    let aim = from.aim[place];
    let action = from.action[place];
    Ok(wire::InHandFields {
        ammo_switch: match from.switch[place] {
            AmmoSwitch::Single => wire::AmmoSwitch::NotSaved,
            AmmoSwitch::Idle => wire::AmmoSwitch::Idle,
            AmmoSwitch::To { at, next } => wire::AmmoSwitch::To { time_ms: at.ms(), next_ammo_id: next },
        },
        recoil_seed: recoil.seed,
        last_shot: recoil.last_shot.map(|shot| wire::ShotFields {
            time_ms: shot.at.ms(),
            recoil: shot.recoil.to_array(),
            recoil_speed: shot.speed.to_array(),
            error: shot.error.to_array(),
            integral: shot.integral.to_array(),
            streak: wire::ShotStreak::saved(shot.streak),
        }),
        character_dispersion: wire_transition(spread.character),
        weapon_dispersion: wire_transition(spread.weapon),
        skill_influence: spread.skill_influence,
        aim_progress: wire_transition(aim.progress),
        breath: aim.breath.map(|breath| wire::BreathFields {
            phase_time: breath.phase_time,
            vibration: breath.vibration,
            amplitude: breath.amplitude,
            breath_holding_reserve: breath.holding_reserve,
            speed_factor: breath.speed_factor,
            penalty_factor: breath.penalty_factor,
            not_holding_breath_delay: breath.not_holding_delay,
            state: match breath.state {
                BreathState::Normal => wire::BreathState::Normal,
                BreathState::Holding => wire::BreathState::Holding,
                BreathState::ShortBreathing => wire::BreathState::ShortBreathing,
            },
        }),
        sprint_animation_to_wait_for: match action.sprint_wait {
            Some(animation) => Some(
                wire::SprintAnimation::new(animation as u8).ok_or(EncodeFault::Unsayable("a sprint animation"))?,
            ),
            None => None,
        },
        need_to_auto_reload: action.auto_reload,
        state_index: action.state,
        state: wire_logic(action.logic)?,
        portable: portable::view(&from.portable[place])?,
    })
}

pub(crate) fn encode(from: &State, place: Place, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let kit = from.hands.kit[place];
    for slot in Slot::all() {
        let at = SlotIx::of(place, slot);
        let Some(left) = from.slots.left[at] else {
            continue;
        };
        let owner = wire::ItemOwner::new(place.wire(), kit.wire(), slot.wire())
            .ok_or(EncodeFault::Unsayable("an item's owner past the wire's"))?;
        let left = match left {
            Left::Amount(amount) => wire::Left::Amount(amount),
            Left::Condition(condition) => wire::Left::Condition(number(condition)?),
        };
        wire::write_item_header(out, left, owner)?;
        match from.slots.class[at] {
            Class::Plain => {}
            Class::Medicine => {
                let active = from.course_of(at).map(|id| (from.courses.course[id], &from.courses.applied[id]));
                wire::write_medkit(
                    out,
                    active.map(|(course, applied)| wire::MedkitUseFields {
                        activity_time_ms: course.activity_ms,
                        delay_ms: course.delay_ms,
                        applied_influences: applied.as_slice(),
                    }),
                )?;
            }
            Class::OxygenTank => {
                let tank = from.tank_of(at).map(|id| from.tanks.tank[id]).ok_or(EncodeFault::Unsayable("a tank's slot with no tank"))?;
                wire::write_oxygen_tank(
                    out,
                    tank.active,
                    tank.amount_ms,
                    wire::OxygenRush::parse(tank.rush.map_or(0, |end| end.0.get())),
                    wire::TankUse::parse(tank.used_ms).ok_or(EncodeFault::Unsayable("a tank's use past Oxygen Rush's count"))?,
                )?;
            }
            Class::Gun => {
                let hand = WeaponSlot::of_wire(slot.wire()).ok_or(EncodeFault::Unsayable("a gun in a slot that is no weapon's"))?;
                let gun = from.guns.gun[GunIx::of(place, hand)].ok_or(EncodeFault::Unsayable("a gun's slot with no gun"))?;
                let in_hand = match from.hands.held[place] {
                    Some(held) if held == hand => Some(wire_hands(place, &from.hands)?),
                    _ => None,
                };
                wire::WeaponFields {
                    random_generator: gun.random,
                    last_tick_time_ms: gun.last_tick.map(Moment::ms),
                    load_ammo_on_next_activate: gun.load_on_next_activate,
                    ammo_in_magazine: gun.in_magazine,
                    fire_queue_type: gun.fire_queue,
                    current_ammo_id: gun.ammunition,
                    mechanism: gun.mechanism.map(|Mechanism { pressure, spin, heat }| wire::MechanismState {
                        pressure,
                        spin,
                        heat,
                    }),
                    round_chambered: gun.chambered,
                    in_hand,
                }
                .write(out)?;
            }
        }
    }
    Ok(())
}

// What each of these says of a world, for its number (`crate::told`).

crate::told::a_set!(Class, BreathState, SprintAnimation, FireAnimation, ReloadStep, ThrowStep);

impl crate::told::Tells for Left {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Left::Amount(v0) => {
                to.byte(0);
                crate::told::Tells::tell(v0, to);
            }
            Left::Condition(v0) => {
                to.byte(1);
                crate::told::Tells::tell(v0, to);
            }
        }
    }
}

impl crate::told::Tells for Mechanism {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.pressure, to);
        crate::told::Tells::tell(&self.spin, to);
        crate::told::Tells::tell(&self.heat, to);
    }
}

impl crate::told::Tells for RushEnd {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.0, to);
    }
}

impl crate::told::Tells for Logic {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Logic::Idle { ended } => {
                to.byte(0);
                crate::told::Tells::tell(ended, to);
            }
            Logic::Animated(v0) => {
                to.byte(1);
                crate::told::Tells::tell(v0, to);
            }
            Logic::Fire { wait, in_queue, can_reset_queue } => {
                to.byte(2);
                crate::told::Tells::tell(wait, to);
                crate::told::Tells::tell(in_queue, to);
                crate::told::Tells::tell(can_reset_queue, to);
            }
            Logic::FireTwice { wait, in_queue, can_reset_queue, animation } => {
                to.byte(3);
                crate::told::Tells::tell(wait, to);
                crate::told::Tells::tell(in_queue, to);
                crate::told::Tells::tell(can_reset_queue, to);
                crate::told::Tells::tell(animation, to);
            }
            Logic::Melee { wait, melee_ended } => {
                to.byte(4);
                crate::told::Tells::tell(wait, to);
                crate::told::Tells::tell(melee_ended, to);
            }
            Logic::ShotgunReload { ended, step, step_wait } => {
                to.byte(5);
                crate::told::Tells::tell(ended, to);
                crate::told::Tells::tell(step, to);
                crate::told::Tells::tell(step_wait, to);
            }
            Logic::ThrowGrenade { ended, step, step_wait, grenade_slot, grenade } => {
                to.byte(6);
                crate::told::Tells::tell(ended, to);
                crate::told::Tells::tell(step, to);
                crate::told::Tells::tell(step_wait, to);
                crate::told::Tells::tell(grenade_slot, to);
                crate::told::Tells::tell(grenade, to);
            }
        }
    }
}

impl crate::told::Tells for AmmoSwitch {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            AmmoSwitch::Single => to.byte(0),
            AmmoSwitch::Idle => to.byte(1),
            AmmoSwitch::To { at, next } => {
                to.byte(2);
                crate::told::Tells::tell(at, to);
                crate::told::Tells::tell(next, to);
            }
        }
    }
}
