//! The native side of patch 608: where the left hand of a man's weapon is told to go.
//!
//! A weapon has four places for a hand and four sets of its fingers: idle, reload, reload pivot and
//! the lobby's. The hand solver (`hand_to_weapon_ik_solver`, weapon +1A20h) and the finger corrector
//! (`fingers_to_weapon_corrector`, weapon +20F0h) hold which one each hand has now, with the change to
//! it over 0.3 s; a game saves both with its own states, and a world that is sent has neither
//! (0x2988A0). The clips say which: a clip's word is an event, and both make a target of it (0x392D90,
//! 0x390AC0). No clip of a match asks for the lobby's place.

use weapon_modules::{Affine, DictId, FINGERS, Placement};

use super::attachments::{HandSet, Records, WeaponId};
use super::context::{Context, Reg};
use super::types::GameTime;
use super::world::read;
use crate::raw;

/// The left one of a weapon's two hands.
const LEFT: u32 = 0;

/// Which of its places a left hand goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    /// The place that the weapon's clips ask for while its man only holds it.
    Aiming,
    /// The lobby's, which a calm man of a mission has for his own.
    Calm,
}

impl Goes {
    /// Its target in the hand solver and in the finger corrector.
    fn target(self) -> u32 {
        match self {
            Goes::Aiming => HandSet::Idle.index() as u32,
            Goes::Calm => HandSet::Lobby.index() as u32,
        }
    }
}

/// The left hand on the weapon that a man holds, at his tick.
pub struct LeftHand<'t> {
    weapon: raw::Weapon,
    records: Records<'t>,
    time: GameTime,
}

impl<'t> LeftHand<'t> {
    /// At `battery.carrier_tick`; none if he holds nothing that hands are put on.
    pub fn at(ctx: &'t Context<'_>) -> Option<LeftHand<'t>> {
        // SAFETY: base_player::tick's live player and the item he holds. A client's weapon has an
        // object with a hand solver and a finger corrector, which its vtable tells.
        unsafe {
            let player = raw::site::battery_carrier_tick::player(ctx)?;
            let held = player.held_item()?;
            if read(held.vtable()) != raw::image::WEAPON_VTABLE {
                return None;
            }
            let weapon = held.weapon();
            if read(weapon.hands_object_vtable()) != raw::image::FINGER_CORRECTION_VTABLE {
                return None;
            }
            Some(LeftHand { weapon, records: Records::of(ctx.thread(), weapon), time: GameTime(read(player.time())) })
        }
    }

    /// Whether this is a whole tick of the world, not a frame drawn between two of them.
    pub fn at_a_whole_tick(&self) -> bool {
        self.time.tick().start() == self.time
    }

    pub fn weapon(&self) -> WeaponId {
        self.records.id()
    }

    pub fn gun(&self) -> Option<DictId> {
        self.records.gun()
    }

    /// Whether it is at the calm place, on its way there or on its way back.
    pub fn is_calm(&self) -> bool {
        let calm = Goes::Calm.target();
        let goes_there = |target, previous, blend_end| target == calm || previous == calm && self.time.0 < blend_end;
        // SAFETY: the live weapon's own records of its left hand.
        unsafe {
            let (hand, fingers) = (self.weapon.hand_ik(), self.weapon.hand_fingers());
            goes_there(read(hand.target()), read(hand.previous()), read(hand.blend_end()))
                || goes_there(read(fingers.target()), read(fingers.previous()), read(fingers.blend_end()))
        }
    }

    /// It sets off for the calm place, or back from there. One that a clip has at a third place, as in
    /// a reload, is not called back.
    pub fn go(&self, to: Goes) {
        let (target, long, now) = (to.target(), 0, self.time.0);
        let sets_off = |from: u32| from != target && (to == Goes::Calm || from == Goes::Calm.target());
        // SAFETY: the live weapon's solver and corrector, by the game's own change of a target (as
        // 0x298680 makes one), on the simulation's thread.
        unsafe {
            let (hand, fingers) = (self.weapon.hand_ik(), self.weapon.hand_fingers());
            if sets_off(read(hand.target())) {
                raw::engine_hand_set_target(LEFT, Some(hand), now, long, target);
            }
            if sets_off(read(fingers.target())) {
                raw::engine_fingers_set_target(LEFT, now, Some(fingers), long, target);
            }
        }
    }

    /// The weapon's calm place, in the lobby's stead: `hand` on the bone that its aiming one hangs on.
    pub fn put(&mut self, hand: &Affine, fingers: &[Affine; FINGERS]) {
        let bone = self.records.left_hand(HandSet::Idle).bone;
        self.records.set_left_hand(HandSet::Lobby, &Placement { bone, offset: *hand });
        self.records.set_left_fingers(HandSet::Lobby, fingers);
    }
}

/// A clip's word about the place of a hand or of its fingers, before the game takes it.
pub struct Word<'t> {
    records: Records<'t>,
    at: u32,
}

impl<'t> Word<'t> {
    /// At `calm_hold.hand_word`; none for the right hand.
    pub fn of_the_hand(ctx: &'t Context<'_>) -> Option<Word<'t>> {
        use raw::site::calm_hold_hand_word as site;
        // SAFETY: the event's own frame: its solver is one inside a live weapon.
        unsafe {
            let frame = site::frame(ctx)?;
            let hand = frame.hand_ik().filter(|_| read(frame.hand()) == LEFT)?;
            Some(Word::on(ctx, hand.weapon(), read(hand.target())))
        }
    }

    /// At `calm_hold.fingers_word`, the same.
    pub fn of_the_fingers(ctx: &'t Context<'_>) -> Option<Word<'t>> {
        use raw::site::calm_hold_fingers_word as site;
        // SAFETY: as `of_the_hand`, its corrector.
        unsafe {
            let frame = site::frame(ctx)?;
            let fingers = frame.fingers().filter(|_| read(frame.hand()) == LEFT)?;
            Some(Word::on(ctx, fingers.weapon(), read(fingers.target())))
        }
    }

    /// # Safety
    /// `weapon` is alive.
    unsafe fn on(ctx: &'t Context<'_>, weapon: raw::Weapon, at: u32) -> Word<'t> {
        // SAFETY: the caller's.
        Word { records: unsafe { Records::of(ctx.thread(), weapon) }, at }
    }

    pub fn gun(&self) -> Option<DictId> {
        self.records.gun()
    }

    /// Whether it is said to a hand that is at the calm place `hand`. (In the lobby a hand is at the
    /// lobby's.)
    pub fn is_to_a_calm(&self, hand: &Affine) -> bool {
        self.at == Goes::Calm.target() && self.records.left_hand(HandSet::Lobby).offset == *hand
    }
}

/// A word for the aiming place that is not heard: the target stays the calm place.
pub fn unheard(ctx: &mut Context<'_>) {
    if ctx.reg(Reg::Eax) == Goes::Aiming.target() {
        ctx.set_reg(Reg::Eax, Goes::Calm.target());
    }
}
