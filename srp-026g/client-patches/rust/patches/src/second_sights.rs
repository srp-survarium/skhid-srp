//! Patch 206: a weapon's second sight, and the switch to it and back, as
//! 0.69d0 simulates its aim-slot switch (the rules:
//! docs/notes/second-sights.md, "The simulation (0.26g)"; the machine:
//! `second_sight`).
//!
//! The switch key (scope_next, default Y) sets bit 30 of the input on its
//! press. Every game applies every player's input, so each runs the same
//! machine for the weapon the player holds: a press starts a switch of
//! 500 ms, the weapon's tick ends it, putting the weapon away undoes it.
//! While a switch lowers the aim the shot's dispersion is the hip's: its
//! dynamic part is zeroed only at an effective aim of 1, and the dispersion
//! calculator counts the weapon as not aimed.
//!
//! The states are a player's, one for each of its two weapon slots, for
//! the gun the slot holds (a picked-up gun of another kind starts on its
//! main sight), for the player's life (a respawn starts on the main
//! sights, then the local input builder can request the previous choice
//! once on the same kit). They travel in the world at the end of the player's state, so
//! a rollback, a resync, a late joiner and a replay have them as every game
//! does. A world without them (an older game's) leaves that player's sights
//! unkept: on the main sight, no press taken, nothing written, so this
//! game's worlds are that world's byte for byte until the player's next
//! life.
//!
//! Whether a weapon has a second sight is its config's (`data/
//! srp_second_sight`, read once when the weapon is made, patch 161's
//! field), kept by the weapon until it is destroyed.

#![forbid(unsafe_code)]

use second_sight::{Event, GameTime, PairReload, Record, Sight, Sights, State, View, WeaponSlot};
use srp_validate::world::DictId;

use crate::vostok::carry_runtime::Key;
use crate::vostok::second_sight::{self as game, AimRead, Holder, WeaponId};
use crate::vostok::{Action, ActionMask, ActionState, Context, Flow, GameCell, InputHandler, Lock, NoExit, Thread};

/// A weapon slot's state, for the gun it was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    gun: Option<DictId>,
    state: State,
    reload: PairReload,
}

/// A player's sights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    /// Kept: both weapon slots' states (by [`WeaponSlot`]: first, second).
    Kept([Slot; 2]),
    /// From a world without them, for the rest of this life: on the main
    /// sights, and none written.
    Unkept,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Life {
    player: Key,
    kept: Kept,
}

const fn index(slot: WeaponSlot) -> usize {
    match slot {
        WeaponSlot::First => 0,
        WeaponSlot::Second => 1,
    }
}

/// The weapons with a second sight that are alive (made, not yet
/// destroyed): a match's are at most its places' kits' two weapon slots
/// (120), the lobby's and the previews' a few more.
const WEAPONS: usize = 512;
/// A life per place and kit (carry's [`Key`] index: place x 3 + kit).
const LIVES: usize = 60;

/// Every game's sights: the weapons that have two, and each player's states.
pub struct Table {
    two: [Option<WeaponId>; WEAPONS],
    paired: [Option<WeaponId>; WEAPONS],
    lives: [Option<Life>; LIVES],
    /// A weapon with a second sight had no room (said once in the log).
    full: bool,
}

impl Table {
    pub const NEW: Table = Table { two: [None; WEAPONS], paired: [None; WEAPONS], lives: [None; LIVES], full: false };

    fn sights(&self, weapon: WeaponId) -> Sights {
        if self.two.contains(&Some(weapon)) { Sights::Two } else { Sights::One }
    }

    /// `weapon` is made with `sights` (a weapon made anew at an address is
    /// nothing of the one before it). False when it has two and no room.
    fn made(&mut self, weapon: WeaponId, sights: Sights, paired: bool) -> bool {
        self.gone(weapon);
        if paired {
            let Some(slot) = self.paired.iter_mut().find(|at| at.is_none()) else { return false };
            *slot = Some(weapon);
        }
        if sights == Sights::One {
            return true;
        }
        match self.two.iter_mut().find(|at| at.is_none()) {
            Some(at) => {
                *at = Some(weapon);
                true
            }
            None => false,
        }
    }

    fn gone(&mut self, weapon: WeaponId) {
        for at in self.two.iter_mut().chain(self.paired.iter_mut()).filter(|at| **at == Some(weapon)) {
            *at = None;
        }
    }

    /// `player`'s life: a new one (both slots on their main sights) when it
    /// is not the one kept.
    fn life(&mut self, player: Key) -> &mut Kept {
        let at = &mut self.lives[player.index];
        if at.is_none_or(|life| life.player != player) {
            *at = Some(Life { player, kept: Kept::Kept([Slot { gun: None, state: State::MAIN, reload: PairReload::Swap }; 2]) });
        }
        &mut at.as_mut().expect("just set").kept
    }

    /// The state of the weapon `holder` names: the main sight for a gun the
    /// slot's state was not made for, or an unkept life.
    fn state(&self, holder: &Holder) -> State {
        match self.lives[holder.player.index] {
            Some(Life { player, kept: Kept::Kept(slots) }) if player == holder.player => {
                let slot = slots[index(holder.slot)];
                if slot.gun == holder.gun { slot.state } else { State::MAIN }
            }
            _ => State::MAIN,
        }
    }

    fn next_reload(&self, who: Key, slot: WeaponSlot, gun: Option<DictId>) -> PairReload {
        if let Some(Life { player, kept: Kept::Kept(slots) }) = self.lives[who.index]
            && player == who && slots[index(slot)].gun == gun
        {
            return slots[index(slot)].reload;
        }
        PairReload::Swap
    }

    fn install(&mut self, who: Key, slot: WeaponSlot, gun: Option<DictId>, reload: PairReload) {
        if let Kept::Kept(slots) = self.life(who) {
            let at = &mut slots[index(slot)];
            if at.gun == gun {
                at.reload = reload;
            } else {
                *at = Slot { gun, state: State::MAIN, reload };
            }
        }
    }

    fn reload(&mut self, holder: &Holder, committed: Option<Seated>) -> PairReload {
        let Kept::Kept(slots) = self.life(holder.player) else { return PairReload::Swap };
        let slot = &mut slots[index(holder.slot)];
        if slot.gun != holder.gun {
            *slot = Slot { gun: holder.gun, state: State::MAIN, reload: PairReload::Swap };
        }
        if let Some(seated) = committed {
            slot.reload = seated.next(slot.reload);
        }
        slot.reload
    }

    /// `event` for the weapon `holder` names.
    fn step(&mut self, holder: &Holder, event: Event) {
        let sights = self.sights(holder.weapon);
        let state = self.state(holder);
        let reload = self.reload(holder, None);
        if let Kept::Kept(slots) = self.life(holder.player) {
            slots[index(holder.slot)] = Slot { gun: holder.gun, state: state.step(sights, event), reload };
        }
    }

    /// What `player`'s state ends with, its slots holding `guns`: none for
    /// an unkept life.
    fn record(&mut self, player: Key, guns: [Option<DictId>; 2]) -> Option<Record> {
        let Kept::Kept(slots) = *self.life(player) else { return None };
        let state = |slot: WeaponSlot| {
            let kept = slots[index(slot)];
            if kept.gun == guns[index(slot)] { kept.state } else { State::MAIN }
        };
        let reload = [0, 1].map(|i| if slots[i].gun == guns[i] { slots[i].reload } else { PairReload::Swap });
        Some(Record::new(state(WeaponSlot::First), state(WeaponSlot::Second)).with_reload(reload))
    }

    /// `player`'s state was loaded, its slots holding `guns`, with `record`
    /// at its end or none.
    fn load(&mut self, player: Key, guns: [Option<DictId>; 2], record: Option<Record>) {
        let kept = match record {
            Some(record) => Kept::Kept([WeaponSlot::First, WeaponSlot::Second]
                .map(|slot| Slot { gun: guns[index(slot)], state: record.get(slot), reload: record.reload(slot) })),
            None => Kept::Unkept,
        };
        self.lives[player.index] = Some(Life { player, kept });
    }

    fn view(&self, holder: &Holder, now: GameTime) -> Option<View> {
        (self.sights(holder.weapon) == Sights::Two).then(|| self.state(holder).view(now))
    }
}

static SIGHTS: Lock<Table> = Lock::new(Table::NEW);

pub(crate) fn paired(thread: &Thread, weapon: WeaponId) -> bool {
    SIGHTS.with(thread, |table| table.paired.contains(&Some(weapon)))
}

pub(crate) fn reload(thread: &Thread, holder: &Holder, committed: Option<Seated>) -> PairReload {
    SIGHTS.with(thread, |table| table.reload(holder, committed))
}

/// Read without creating or changing a life, including on the draw thread.
pub(crate) fn orientation(thread: &Thread, holder: &Holder) -> PairReload {
    SIGHTS.with(thread, |table| table.next_reload(holder.player, holder.slot, holder.gun))
}

pub(crate) fn dropped(thread: &Thread, player: &crate::vostok::world::Player<'_>, slot: WeaponSlot) -> PairReload {
    let Some(who) = player.carry_key() else { return PairReload::Swap };
    let gun = game::installed(player, slot);
    SIGHTS.with(thread, |table| table.next_reload(who, slot, gun))
}

pub(crate) fn picked(thread: &Thread, player: &crate::vostok::world::Player<'_>, slot: WeaponSlot, reload: PairReload) {
    let Some(who) = player.carry_key() else { return };
    let gun = game::installed(player, slot);
    SIGHTS.with(thread, |table| table.install(who, slot, gun, reload));
}

/// The animation stores the original side. The slot stores the live one.
/// When the last spare is partial it is the entire reserve stack. Exchange
/// it intact, even if both magazines together would fit into one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PairLoad {
    AlreadySeated,
    Exchange { seated: Seated, incoming: u8 },
    TopUp(Seated),
}

impl PairLoad {
    pub(crate) fn plan(current: PairReload, clip: PairReload, loaded: u8, capacity: u8, reserve: u16) -> Self {
        if current.second() != clip.second() {
            return Self::AlreadySeated;
        }
        let seated = match (current.second(), loaded) {
            (false, 0) => Seated::EmptySwap,
            (false, _) => Seated::TacticalSwap,
            (true, 0) if reserve <= u16::from(capacity) => Seated::LastReserve,
            (true, _) => Seated::NewPair,
        };
        if matches!(current, PairReload::Swap | PairReload::Replace)
            && reserve > 0 && reserve < u16::from(capacity)
        {
            Self::Exchange { seated, incoming: reserve as u8 }
        } else {
            Self::TopUp(seated)
        }
    }
}

/// Which magazine the committed take leaves in the gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seated {
    TacticalSwap,
    EmptySwap,
    NewPair,
    LastReserve,
}

impl Seated {
    /// The end of a clip can repeat its seat with different ammo counts.
    /// Once the same side is in place neither callback can change it.
    fn next(self, before: PairReload) -> PairReload {
        match (before.second(), self) {
            (false, Self::TacticalSwap) => PairReload::Replace,
            (false, Self::EmptySwap) => PairReload::ReplaceEmpty,
            (true, Self::NewPair) => PairReload::Swap,
            (true, Self::LastReserve) => PairReload::Returned,
            _ => before,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum PairPose {
    Dropped,
    Held { loaded: u8, reserve: u16 },
    Animated { loaded: u8, reserve: u16 },
}

/// Bones 8 and 0 have no other vertices in this rig. Copy the animated
/// magazine matrix into each detail's bind frame and move an empty
/// detail inside the opaque shell. Only the render command sees this.
pub(crate) fn pose_pair(bones: &mut [[f32; 16]], turn: PairReload, pose: PairPose) {
    let [second, _, _, mag, _, _, _, _, first, _] = bones else { return };
    let spare_loaded = matches!(turn, PairReload::Swap | PairReload::Replace);
    let (active, spare) = match pose {
        PairPose::Dropped => (true, spare_loaded),
        PairPose::Held { loaded, reserve } | PairPose::Animated { loaded, reserve } => {
            (loaded > 0, reserve > 0 && spare_loaded)
        }
    };
    let (left, right) = if turn.second() {
        // The item clip supplies its own movement, including the stagger.
        if !matches!(pose, PairPose::Animated { .. }) {
            for i in 0..4 {
                mag[12 + i] += 0.044 * mag[i] + 0.014 * mag[8 + i];
            }
        }
        (spare, active)
    } else {
        (active, spare)
    };
    // bind[detail] * inverse(bind[magazin]) is a translation. The
    // asset verifier checks these offsets against the donor skeleton.
    for (out, visible, y, z) in [(first, left, -0.0065478, 0.0405149), (second, right, 0., 0.1442202)] {
        *out = *mag;
        let down = if visible { y } else { y - 0.025 };
        for i in 0..4 {
            out[12 + i] += down * mag[4 + i] + z * mag[8 + i];
        }
    }
}

pub fn on_pair_pose(ctx: &mut Context<'_>) -> Flow<crate::vostok::SecondSightsOnPairPoseExit> {
    if game::submit_second_magazine(ctx) {
        Flow::Exit(crate::vostok::SecondSightsOnPairPoseExit::Submitted)
    } else {
        Flow::Continue
    }
}

/// What the view shows of the weapon `holder` names at `now`: `None` for a
/// weapon with no second sight (vostok's `second_sight::sight`).
pub fn view(thread: &Thread, holder: &Holder, now: GameTime) -> Option<View> {
    SIGHTS.with(thread, |table| table.view(holder, now))
}

fn step(ctx: &Context<'_>, holder: Option<(Holder, Event)>) -> Flow<NoExit> {
    if let Some((holder, event)) = holder {
        SIGHTS.with(ctx.thread(), |table| table.step(&holder, event));
    }
    Flow::Continue
}

/// Only the local input builder remembers a choice across lives. A recorded
/// switch is sufficient for prediction, other clients and playback.
#[derive(Clone, Copy)]
enum Preference {
    Main,
    Side(DictId),
    /// The new life has yet to hold this slot.
    Restore(DictId),
    /// Input sent. More inputs can be built before it is applied.
    Sent(DictId),
}

#[derive(Clone, Copy)]
struct Preferences {
    life: Key,
    slots: [Preference; 2],
}

impl Preferences {
    /// Observe the selected destination, including a manual switch back.
    /// Return true only for the first input that needs a fresh switch.
    fn observe(&mut self, life: Key, held: Option<(WeaponSlot, DictId, Sights, State)>) -> bool {
        if life.world != self.life.world || life.index != self.life.index {
            *self = Self::new(life);
        } else if life.spawn != self.life.spawn {
            if GameTime(life.spawn).since(GameTime(self.life.spawn)) < 0 {
                return false; // a prediction rewind
            }
            self.life = life;
            self.slots = self.slots.map(|slot| match slot {
                Preference::Main => Preference::Main,
                Preference::Side(gun) | Preference::Restore(gun) | Preference::Sent(gun) => Preference::Restore(gun),
            });
        }
        let Some((slot, gun, sights, state)) = held else { return false };
        let choice = &mut self.slots[index(slot)];
        *choice = match (sights, state, *choice) {
            (Sights::Two, State::MAIN, Preference::Restore(old)) if old == gun => {
                *choice = Preference::Sent(gun);
                return true;
            }
            (Sights::Two, State::MAIN, Preference::Sent(old)) if old == gun => Preference::Sent(gun),
            (Sights::Two, _, _) if state.to() == Sight::Second => Preference::Side(gun),
            _ => Preference::Main,
        };
        false
    }

    fn new(life: Key) -> Self {
        Self { life, slots: [Preference::Main; 2] }
    }
}

static LOCAL: GameCell<Option<Preferences>> = GameCell::new(None);

pub fn on_match_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    LOCAL.set(ctx.thread(), None);
    Flow::Continue
}

pub use on_match_close as on_return;

/// The input builder's end, first of its chain. A manual press and a
/// restore on the same frame are one ordinary switch (bit 30).
pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut handler) = InputHandler::at_builder_end(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let restore = game::local(&handler).is_some_and(|(life, holder)| {
        let held = holder.and_then(|h| {
            let gun = h.gun?;
            Some(SIGHTS.with(thread, |table| (h.slot, gun, table.sights(h.weapon), table.state(&h))))
        });
        let mut prefs = LOCAL.get(thread).unwrap_or_else(|| Preferences::new(life));
        let press = prefs.observe(life, held);
        LOCAL.set(thread, Some(prefs));
        press
    });
    if restore || handler.action_state(Action::SCOPE_NEXT) == Some(ActionState::Down) {
        handler.add_actions(ActionMask::SCOPE_NEXT);
    }
    Flow::Continue
}

/// apply_new_input: the press, in every game, for every player.
pub fn on_press(ctx: &mut Context<'_>) -> Flow<NoExit> {
    step(ctx, game::pressed(ctx).map(|(holder, now)| (holder, Event::Press(now))))
}

/// weapon_core::tick: a switch ends at its time.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    step(ctx, game::ticked(ctx).map(|(holder, now)| (holder, Event::Tick(now))))
}

/// weapon_core::deactivate: a switch going is undone.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    step(ctx, game::deactivated(ctx).map(|holder| (holder, Event::Deactivate)))
}

/// weapon_core::weapon_core: whether the weapon has a second sight.
pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((weapon, sights, paired)) = game::made(ctx) {
        let said = SIGHTS.with(ctx.thread(), |table| {
            let room = table.made(weapon, sights, paired);
            let first = !room && !table.full;
            table.full |= !room;
            first
        });
        if said {
            crate::vostok::log::line(&[crate::vostok::log::Piece::Text(
                "second_sights: no room for another configured weapon",
            )]);
        }
    }
    Flow::Continue
}

/// ~weapon_core.
pub fn on_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(weapon) = game::destroyed(ctx) {
        SIGHTS.with(ctx.thread(), |table| table.gone(weapon));
    }
    Flow::Continue
}

/// base_player::serialize's end, after patch 78's carry snapshot: the
/// player's sights, while kept.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(saving) = game::saving(ctx) {
        // the engine's writes run outside the lock
        let record = SIGHTS.with(ctx.thread(), |table| table.record(saving.player, saving.guns));
        if let Some(record) = record {
            game::write(ctx, &record.encode());
        }
    }
    Flow::Continue
}

/// base_player::deserialize's end, after patch 78's carry snapshot.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(loading) = game::loading(ctx) {
        SIGHTS.with(ctx.thread(), |table| table.load(loading.player, loading.guns, loading.record));
    }
    Flow::Continue
}

/// The state of the weapon whose aim `read` reads, while it switches.
fn switching(ctx: &Context<'_>, read: AimRead) -> Option<(State, GameTime)> {
    let (holder, now) = game::aiming(ctx, read)?;
    let state = SIGHTS.with(ctx.thread(), |table| table.state(&holder));
    matches!(state, State::Switching { .. }).then_some((state, now))
}

/// get_dispersed_bullet_direction: the shot compares the effective aim with
/// 1.0 while the weapon switches (the aim progress itself otherwise, as the
/// game).
pub fn on_bullet_aim(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((state, now)) = switching(ctx, AimRead::Bullet) {
        let aim = state.effective_aim(game::bullet_aim(ctx), now);
        game::set_bullet_aim(ctx, aim);
    }
    Flow::Continue
}

/// A read of m_aimed: not aimed while a switch lowers the aim.
fn aimed_read(ctx: &mut Context<'_>, read: AimRead) -> Flow<NoExit> {
    match switching(ctx, read) {
        Some((state, now)) if !state.aimed(now) => {
            game::take_as_unaimed(ctx, read);
            Flow::Skip
        }
        _ => Flow::Continue,
    }
}

/// dispersion_calculator::tick's choice of the aimed multiplier.
pub fn on_dispersion_aimed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    aimed_read(ctx, AimRead::Dispersion)
}

/// get_skill_influence's aimed influences.
pub fn on_skill_aimed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    aimed_read(ctx, AimRead::Skill)
}

/// get_target_koef's aimed values.
pub fn on_target_aimed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    aimed_read(ctx, AimRead::Target)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIGHTED: WeaponId = WeaponId::numbered(0x1000);
    const PLAIN: WeaponId = WeaponId::numbered(0x2000);

    fn key(spawn: u32) -> Key {
        Key { object: 0x3000, world: 0x4000, spawn, index: 7 }
    }

    fn holder(weapon: WeaponId, slot: WeaponSlot, gun: u16, spawn: u32) -> Holder {
        Holder { player: key(spawn), slot, gun: DictId::new(gun), weapon }
    }

    fn table() -> Table {
        let mut table = Table::NEW;
        assert!(table.made(SIGHTED, Sights::Two, false) && table.made(PLAIN, Sights::One, false));
        table
    }

    const AK: u16 = 62;
    const T: GameTime = GameTime(104_520);

    const SIDE: State = State::Settled(Sight::Second);

    fn held(slot: WeaponSlot, state: State) -> Option<(WeaponSlot, DictId, Sights, State)> {
        Some((slot, DictId::new(AK)?, Sights::Two, state))
    }

    #[test]
    fn restore_once_per_slot_even_when_drawn_later_and_input_is_pending() {
        use WeaponSlot::{First, Second};
        let mut prefs = Preferences::new(key(1));
        assert!(!prefs.observe(key(1), held(First, SIDE)));
        assert!(!prefs.observe(key(1), held(Second, SIDE)));
        assert!(!prefs.observe(key(2), None));
        assert!(prefs.observe(key(2), held(Second, State::MAIN)));
        assert!(!prefs.observe(key(2), held(Second, State::MAIN)));
        assert!(!prefs.observe(key(1), held(First, State::MAIN)));
        assert!(prefs.observe(key(2), held(First, State::MAIN)));
        assert!(!prefs.observe(key(2), held(First, SIDE)));
        assert!(!prefs.observe(key(2), held(First, State::MAIN)));
        assert!(!prefs.observe(key(3), held(First, State::MAIN)));
        assert!(prefs.observe(key(3), held(Second, State::MAIN)));
    }

    #[test]
    fn another_kit_even_empty_discards_both_choices_and_returning_does_not_restore_them() {
        use WeaponSlot::{First, Second};
        let mut prefs = Preferences::new(key(1));
        prefs.observe(key(1), held(First, SIDE));
        prefs.observe(key(1), held(Second, SIDE));
        let other = Key { index: 8, ..key(2) };
        assert!(!prefs.observe(other, None));
        assert!(!prefs.observe(other, held(First, State::MAIN)));
        assert!(!prefs.observe(key(3), held(Second, State::MAIN)));
        prefs.observe(key(3), held(First, SIDE));
        assert!(!prefs.observe(Key { world: 4, ..key(4) }, held(First, State::MAIN)));
    }

    #[test]
    fn another_gun_a_missing_side_or_an_existing_switch_cannot_trigger_a_restore() {
        use WeaponSlot::First;
        for (gun, sights, state) in [
            (AK + 1, Sights::Two, State::MAIN),
            (AK, Sights::One, State::MAIN),
            (AK, Sights::Two, SIDE),
            (AK, Sights::Two, State::Switching { to: Sight::Main, pressed: T }),
            (AK, Sights::Two, State::Switching { to: Sight::Second, pressed: T }),
        ] {
            let mut prefs = Preferences::new(key(1));
            prefs.observe(key(1), held(First, SIDE));
            assert!(!prefs.observe(key(2), Some((First, DictId::new(gun).unwrap(), sights, state))));
            assert!(!prefs.observe(key(2), held(First, State::MAIN)));
            assert!(!prefs.observe(key(3), held(First, State::MAIN)));
        }
    }

    #[test]
    fn a_press_switches_the_held_weapon_and_its_tick_ends_it() {
        let mut table = table();
        let ak = holder(SIGHTED, WeaponSlot::First, AK, 1);
        table.step(&ak, Event::Press(T));
        assert_eq!(table.state(&ak), State::Switching { to: Sight::Second, pressed: T });
        assert_eq!(table.view(&ak, GameTime(104_800)).map(|view| view.s), Some(0.5));
        table.step(&ak, Event::Tick(GameTime(105_050)));
        assert_eq!(table.state(&ak), State::Settled(Sight::Second));
        // the other slot is its own
        assert_eq!(table.state(&holder(SIGHTED, WeaponSlot::Second, AK, 1)), State::MAIN);
        // put away mid-switch: back where it was
        table.step(&ak, Event::Press(GameTime(200_000)));
        table.step(&ak, Event::Deactivate);
        assert_eq!(table.state(&ak), State::Settled(Sight::Second));
    }

    #[test]
    fn a_weapon_without_a_second_sight_switches_nothing_and_shows_none() {
        let mut table = table();
        let plain = holder(PLAIN, WeaponSlot::First, AK, 1);
        table.step(&plain, Event::Press(T));
        assert_eq!(table.state(&plain), State::MAIN);
        assert_eq!(table.view(&plain, T), None);
        // destroyed: an address made anew is nothing of the weapon before it
        table.gone(SIGHTED);
        assert_eq!(table.sights(SIGHTED), Sights::One);
        assert!(table.made(SIGHTED, Sights::Two, false));
        assert!(table.made(SIGHTED, Sights::One, false));
        assert_eq!(table.sights(SIGHTED), Sights::One);
    }

    #[test]
    fn a_new_life_and_another_gun_start_on_the_main_sight() {
        let mut table = table();
        let ak = holder(SIGHTED, WeaponSlot::First, AK, 1);
        table.step(&ak, Event::Press(T));
        table.step(&ak, Event::Tick(GameTime(105_050)));
        let picked = Holder { gun: DictId::new(AK + 1), ..ak };
        assert_eq!(table.state(&picked), State::MAIN);
        assert_eq!(table.record(key(1), [DictId::new(AK + 1), None]), Some(Record::MAIN));
        assert_eq!(table.record(key(1), [DictId::new(AK), None]),
                   Some(Record::new(State::Settled(Sight::Second), State::MAIN)));
        assert_eq!(table.state(&holder(SIGHTED, WeaponSlot::First, AK, 2)), State::MAIN, "respawned");
        assert_eq!(table.record(key(2), [DictId::new(AK), None]), Some(Record::MAIN));
    }

    #[test]
    fn a_load_gives_the_states_back_and_a_world_without_them_keeps_none() {
        let mut table = table();
        let ak = holder(SIGHTED, WeaponSlot::Second, AK, 1);
        let record = Record::new(State::MAIN, State::Switching { to: Sight::Main, pressed: T });
        table.load(key(1), [None, DictId::new(AK)], Some(record));
        assert_eq!(table.state(&ak), State::Switching { to: Sight::Main, pressed: T });
        assert_eq!(table.record(key(1), [None, DictId::new(AK)]), Some(record), "saved as loaded");
        table.load(key(1), [None, DictId::new(AK)], None);
        assert_eq!(table.state(&ak), State::MAIN);
        table.step(&ak, Event::Press(GameTime(300_000)));
        assert_eq!(table.state(&ak), State::MAIN, "an unkept life takes no press");
        assert_eq!(table.record(key(1), [None, DictId::new(AK)]), None, "and writes nothing");
        // the next life keeps them again
        assert_eq!(table.record(key(9), [None, DictId::new(AK)]), Some(Record::MAIN));
    }

    #[test]
    fn a_pick_inherits_the_drop_even_when_replacing_an_identical_gun() {
        let mut table = table();
        let held = holder(PLAIN, WeaponSlot::First, AK, 1);
        table.install(held.player, held.slot, held.gun, PairReload::Replace);
        assert_eq!(table.next_reload(held.player, held.slot, held.gun), PairReload::Replace);
        assert_eq!(table.record(held.player, [held.gun, None]).unwrap().reload(held.slot), PairReload::Replace);
        table.install(held.player, held.slot, held.gun, PairReload::Swap);
        assert_eq!(table.next_reload(held.player, held.slot, held.gun), PairReload::Swap);
    }

    #[test]
    fn two_magazines_advance_at_the_seat_and_survive_a_world() {
        let mut table = table();
        let held = holder(PLAIN, WeaponSlot::First, AK, 1);
        assert!(table.made(PLAIN, Sights::One, true));
        assert_eq!(table.reload(&held, None), PairReload::Swap);
        for _ in 0..2 {
            assert_eq!(table.reload(&held, Some(Seated::TacticalSwap)), PairReload::Replace);
        }
        let guns = [DictId::new(AK), None];
        let saved = table.record(key(1), guns).unwrap();
        let mut table = Table::NEW;
        table.load(key(1), guns, Record::decode(&saved.encode()));
        table.step(&held, Event::Deactivate);
        assert_eq!(table.reload(&held, None), PairReload::Replace);
        let other = holder(PLAIN, WeaponSlot::Second, AK, 1);
        assert_eq!(table.reload(&other, None), PairReload::Swap);
        assert_eq!(table.reload(&held, Some(Seated::NewPair)), PairReload::Swap);
        table.reload(&held, Some(Seated::TacticalSwap));
        assert_eq!(table.reload(&holder(PLAIN, WeaponSlot::First, AK, 2), None), PairReload::Swap);
    }

    #[test]
    fn the_weapons_room_is_bounded() {
        let mut table = Table::NEW;
        for n in 0..WEAPONS as u32 {
            assert!(table.made(WeaponId::numbered(n), Sights::Two, false));
        }
        assert!(!table.made(WeaponId::numbered(9999), Sights::Two, false));
        assert!(table.made(WeaponId::numbered(9999), Sights::One, false));
        table.gone(WeaponId::numbered(3));
        assert!(table.made(WeaponId::numbered(9999), Sights::Two, false));
    }
}
