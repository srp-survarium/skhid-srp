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
    paired: [Option<(WeaponId, PairRig)>; WEAPONS],
    lives: [Option<Life>; LIVES],
    /// A weapon with a second sight had no room (said once in the log).
    full: bool,
    /// A paired form's rig did not parse (said once in the log).
    malformed: bool,
}

impl Table {
    pub const NEW: Table =
        Table { two: [None; WEAPONS], paired: [None; WEAPONS], lives: [None; LIVES], full: false, malformed: false };

    fn sights(&self, weapon: WeaponId) -> Sights {
        if self.two.contains(&Some(weapon)) { Sights::Two } else { Sights::One }
    }

    /// `weapon` is made with `sights` and, a paired form's, its pair's rig (a
    /// weapon made anew at an address is nothing of the one before it). False
    /// when it has two sights or a pair and no room.
    fn made(&mut self, weapon: WeaponId, sights: Sights, pair: Option<PairRig>) -> bool {
        self.gone(weapon);
        if let Some(rig) = pair {
            let Some(slot) = self.paired.iter_mut().find(|at| at.is_none()) else { return false };
            *slot = Some((weapon, rig));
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
        for at in self.two.iter_mut().filter(|at| **at == Some(weapon)) {
            *at = None;
        }
        for at in self.paired.iter_mut().filter(|at| at.is_some_and(|(of, _)| of == weapon)) {
            *at = None;
        }
    }

    fn rig(&self, weapon: WeaponId) -> Option<PairRig> {
        self.paired.iter().flatten().find(|(of, _)| *of == weapon).map(|(_, rig)| *rig)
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

/// The rig of `weapon`'s pair: None for a weapon that is no paired form.
pub(crate) fn rig(thread: &Thread, weapon: WeaponId) -> Option<PairRig> {
    SIGHTS.with(thread, |table| table.rig(weapon))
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

/// A paired form's rig (its config's `data/srp_pair`, read once when the weapon
/// is made): where its pair, its rounds and a fresh pair are in its model.
/// Every bone is one of the model's `bones`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairRig {
    bones: usize,
    magazine: usize,
    shift: [f32; 3],
    rounds: [Rounds; 2],
    incoming: Option<usize>,
}

/// A magazine's rounds: their bone (no other vertex is on it) and its bind's
/// place from the magazine's, in the magazine's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rounds {
    pub bone: usize,
    pub offset: [f32; 3],
}

impl PairRig {
    /// `bones`: the model's bone count. `magazine`: the bone the pair in the
    /// gun is on. `shift`: in that bone's frame, from where the first magazine
    /// sits to where the second does (the AK-74's 44 mm aside and 14 mm
    /// along). `rounds`: the first's and the second's. `incoming`: a bone with
    /// the fresh pair a replacing take brings (the A-545's), drawn only then.
    /// None when a bone is not the model's.
    pub fn new(bones: usize, magazine: usize, shift: [f32; 3], rounds: [Rounds; 2], incoming: Option<usize>) -> Option<Self> {
        let ours = |bone: usize| bone < bones;
        let finite = |v: [f32; 3]| v.iter().all(|x| x.is_finite());
        (ours(magazine) && rounds.iter().all(|r| ours(r.bone) && finite(r.offset)) && incoming.is_none_or(ours)
            && finite(shift))
            .then_some(PairRig { bones, magazine, shift, rounds, incoming })
    }

    /// The bones the rig's pose has.
    pub fn bones(&self) -> usize {
        self.bones
    }
}

/// Which take of a paired reload a clip plays: its bank (the clip set it picked).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PairTake {
    /// The quick take: the pair turned to its other magazine.
    Swap,
    /// The slow take: a fresh pair in place of this one.
    Replace,
}

#[derive(Clone, Copy)]
pub(crate) enum PairPose {
    Dropped,
    Held { loaded: u8, reserve: u16 },
    Animated { loaded: u8, reserve: u16, take: PairTake },
}

/// A sunk round sits this far down its magazine (m), inside the shell.
const SUNK: f32 = 0.025;
/// A hidden pair is drawn this small about its bone, inside the gun.
const HIDDEN: f32 = 1e-4;

/// `rig`'s pose for a draw: the second magazine turned in when it is in use
/// (the clip moves it itself), each rounds' bone copied from the magazine's
/// matrix into its bind frame, an empty magazine's rounds sunk into its
/// shell, and the fresh pair hidden but while a replacing take brings it.
/// Only the render command sees this.
pub(crate) fn pose_pair(bones: &mut [[f32; 16]], rig: &PairRig, turn: PairReload, pose: PairPose) {
    if bones.len() != rig.bones {
        return;
    }
    let spare_loaded = matches!(turn, PairReload::Swap | PairReload::Replace);
    let (active, spare) = match pose {
        PairPose::Dropped => (true, spare_loaded),
        PairPose::Held { loaded, reserve } | PairPose::Animated { loaded, reserve, .. } => {
            (loaded > 0, reserve > 0 && spare_loaded)
        }
    };
    let mut mag = bones[rig.magazine];
    let (first, second) = if turn.second() {
        // The item clip supplies its own movement, including the stagger.
        if !matches!(pose, PairPose::Animated { .. }) {
            for i in 0..4 {
                mag[12 + i] += rig.shift[0] * mag[i] + rig.shift[1] * mag[4 + i] + rig.shift[2] * mag[8 + i];
            }
        }
        (spare, active)
    } else {
        (active, spare)
    };
    bones[rig.magazine] = mag;
    // bind[rounds] * inverse(bind[magazine]) is a translation, the offset.
    for (rounds, visible) in rig.rounds.iter().zip([first, second]) {
        let [x, y, z] = rounds.offset;
        let down = if visible { y } else { y - SUNK };
        let mut out = mag;
        for i in 0..4 {
            out[12 + i] += x * mag[i] + down * mag[4 + i] + z * mag[8 + i];
        }
        bones[rounds.bone] = out;
    }
    if let Some(incoming) = rig.incoming
        && !matches!(pose, PairPose::Animated { take: PairTake::Replace, .. })
    {
        for value in &mut bones[incoming][..12] {
            *value *= HIDDEN;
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

/// weapon_core::weapon_core: whether the weapon has a second sight, and its
/// pair's rig.
pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((weapon, sights, pair)) = game::made(ctx) {
        let malformed = matches!(pair, game::Pair::Malformed);
        let rig = match pair {
            game::Pair::Rig(rig) => Some(rig),
            game::Pair::None | game::Pair::Malformed => None,
        };
        let (full, bad) = SIGHTS.with(ctx.thread(), |table| {
            let room = table.made(weapon, sights, rig);
            let said = (!room && !table.full, malformed && !table.malformed);
            table.full |= !room;
            table.malformed |= malformed;
            said
        });
        for (said, text) in [(full, "second_sights: no room for another configured weapon"),
                             (bad, "second_sights: a weapon's data/srp_pair is no rig (it has no pair)")] {
            if said {
                crate::vostok::log::line(&[crate::vostok::log::Piece::Text(text)]);
            }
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
        assert!(table.made(SIGHTED, Sights::Two, None) && table.made(PLAIN, Sights::One, None));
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
        assert!(table.made(SIGHTED, Sights::Two, None));
        assert!(table.made(SIGHTED, Sights::One, None));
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
        assert!(table.made(PLAIN, Sights::One, Some(ak74())));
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
            assert!(table.made(WeaponId::numbered(n), Sights::Two, None));
        }
        assert!(!table.made(WeaponId::numbered(9999), Sights::Two, None));
        assert!(table.made(WeaponId::numbered(9999), Sights::One, None));
        table.gone(WeaponId::numbered(3));
        assert!(table.made(WeaponId::numbered(9999), Sights::Two, None));
    }

    /// The AK-74's rig as its forms' data/srp_pair gives it.
    fn ak74() -> PairRig {
        let rounds = [Rounds { bone: 8, offset: [0., -0.0065478, 0.0405149] }, Rounds { bone: 0, offset: [0., 0., 0.1442202] }];
        PairRig::new(10, 3, [0.044, 0., 0.014], rounds, None).unwrap()
    }

    fn a545() -> PairRig {
        let rounds = [Rounds { bone: 7, offset: [0.; 3] }, Rounds { bone: 9, offset: [0.; 3] }];
        PairRig::new(12, 4, [0.044, 0., 0.], rounds, Some(5)).unwrap()
    }

    /// The AK-74's pose as patch 206 wrote it before the rig was data.
    fn ak74_written(bones: &mut [[f32; 16]], turn: PairReload, pose: PairPose) {
        let [second, _, _, mag, _, _, _, _, first, _] = bones else { return };
        let spare_loaded = matches!(turn, PairReload::Swap | PairReload::Replace);
        let (active, spare) = match pose {
            PairPose::Dropped => (true, spare_loaded),
            PairPose::Held { loaded, reserve } | PairPose::Animated { loaded, reserve, .. } => {
                (loaded > 0, reserve > 0 && spare_loaded)
            }
        };
        let (left, right) = if turn.second() {
            if !matches!(pose, PairPose::Animated { .. }) {
                for i in 0..4 {
                    mag[12 + i] += 0.044 * mag[i] + 0.014 * mag[8 + i];
                }
            }
            (spare, active)
        } else {
            (active, spare)
        };
        for (out, visible, y, z) in [(first, left, -0.0065478, 0.0405149), (second, right, 0., 0.1442202)] {
            *out = *mag;
            let down = if visible { y } else { y - 0.025 };
            for i in 0..4 {
                out[12 + i] += down * mag[4 + i] + z * mag[8 + i];
            }
        }
    }

    fn poses() -> Vec<PairPose> {
        let mut out = vec![PairPose::Dropped];
        for (loaded, reserve) in [(0, 0), (0, 30), (12, 0), (30, 12)] {
            out.push(PairPose::Held { loaded, reserve });
            for take in [PairTake::Swap, PairTake::Replace] {
                out.push(PairPose::Animated { loaded, reserve, take });
            }
        }
        out
    }

    fn some_bones<const N: usize>() -> [[f32; 16]; N] {
        // turned, scaled and moved bones, each its own
        core::array::from_fn(|n| {
            let (s, c) = (0.3 * n as f32 + 0.1).sin_cos();
            [c, 0., -s, 0., 0.1 * s, 1.0, 0.2, 0., s, -0.05, c, 0., 0.01 * n as f32, -0.2, 0.15 + 0.03 * n as f32, 1.]
        })
    }

    #[test]
    fn the_ak74_rig_poses_as_the_code_it_replaces() {
        for turn in [PairReload::Swap, PairReload::Replace, PairReload::ReplaceEmpty, PairReload::Returned] {
            for pose in poses() {
                let (mut ours, mut written) = (some_bones::<10>(), some_bones::<10>());
                pose_pair(&mut ours, &ak74(), turn, pose);
                ak74_written(&mut written, turn, pose);
                assert_eq!(ours, written, "{turn:?}");
            }
        }
    }

    #[test]
    fn the_fresh_pair_shows_only_while_a_replacing_take_brings_it() {
        let rig = a545();
        let hidden = |bones: &[[f32; 16]; 12]| bones[5][..12].iter().all(|v| v.abs() < 1e-3);
        for turn in [PairReload::Swap, PairReload::Replace, PairReload::ReplaceEmpty, PairReload::Returned] {
            for pose in poses() {
                let mut bones = some_bones::<12>();
                pose_pair(&mut bones, &rig, turn, pose);
                let brought = matches!(pose, PairPose::Animated { take: PairTake::Replace, .. });
                assert_eq!(hidden(&bones), !brought);
                // The fresh pair stays where its clip puts it.
                assert_eq!(bones[5][12..], some_bones::<12>()[5][12..]);
                // Each rounds' bone is the magazine's, sunk or not.
                for bone in [7, 9] {
                    assert_eq!(bones[bone][..12], bones[4][..12]);
                }
            }
        }
        // An empty first magazine in the gun: its rounds sink, the full spare's stay.
        let mut bones = some_bones::<12>();
        pose_pair(&mut bones, &rig, PairReload::Swap, PairPose::Held { loaded: 0, reserve: 30 });
        let sunk = |bone: usize| (0..3).map(|i| bones[bone][12 + i] - bones[4][12 + i]).collect::<Vec<_>>();
        assert!(sunk(9).iter().all(|d| d.abs() < 1e-7));
        let down: Vec<f32> = (0..3).map(|i| -SUNK * bones[4][4 + i]).collect();
        assert!(sunk(7).iter().zip(&down).all(|(a, b)| (a - b).abs() < 1e-7));
        // Turned to the second: the pair moved by the shift, along the magazine's own axes.
        let (mut turned, start) = (some_bones::<12>(), some_bones::<12>());
        pose_pair(&mut turned, &rig, PairReload::Replace, PairPose::Held { loaded: 30, reserve: 12 });
        for i in 0..3 {
            assert!((turned[4][12 + i] - start[4][12 + i] - 0.044 * start[4][i]).abs() < 1e-7);
        }
    }

    #[test]
    fn a_rig_names_the_models_bones_alone() {
        let rounds = [Rounds { bone: 7, offset: [0.; 3] }, Rounds { bone: 9, offset: [0.; 3] }];
        assert!(PairRig::new(12, 4, [0.044, 0., 0.], rounds, Some(12)).is_none());
        assert!(PairRig::new(9, 4, [0.044, 0., 0.], rounds, None).is_none());
        assert!(PairRig::new(12, 4, [f32::NAN, 0., 0.], rounds, None).is_none());
        // a pose of another bone count is left as it is
        let mut bones = some_bones::<10>();
        pose_pair(&mut bones, &a545(), PairReload::Replace, PairPose::Dropped);
        assert_eq!(bones, some_bones::<10>());
    }
}
