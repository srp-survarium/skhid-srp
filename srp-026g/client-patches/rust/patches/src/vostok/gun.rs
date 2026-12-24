//! A gun in the game's memory, for patch 483 (gun): in the hands of a player or a bot, on the match's own thread. What it
//! does are objects of the game's, with their clips, sounds and events; which of them is the one now, and what is in the
//! gun, are set here. The rule is game-core's.

use core::iter::successors;

use engine_math::GameTime;
use game_core::gun::{Body, Choice, Doing, Gun, Keys, Make, Rounds, Stack, Swap, User};
use game_core::modifiers::{Modifier, Modifiers};

use super::context::{Context, Reg};
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::posture::{Mover, Moves};
use super::world::read;
use super::{ActionMask, breath, deserialize, mechanism, medical, recoil, second_sight, spread};
use crate::raw::{self, site};
use crate::second_sights;

/// A gun and who has it.
#[derive(Clone, Copy)]
pub(super) struct InHand<'t> {
    pub(super) weapon: raw::Weapon,
    pub(super) user: raw::Player,
    pub(super) thread: &'t Thread,
}

impl Body for InHand<'_> {
    fn tries_to_jump(&self) -> bool {
        game_core::posture::tries_to_jump(&self.mover())
    }

    fn tries_to_sprint(&self) -> bool {
        game_core::posture::tries_to_sprint(&self.mover())
    }

    fn has_grenade(&self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { deserialize::can_throw(self.thread, self.inventory()) }
    }
}

impl<'t> InHand<'t> {
    /// # Safety
    /// `weapon` is a live gun in the hands of a live player, on the thread that ticks them.
    pub(super) unsafe fn of(weapon: Option<raw::Weapon>, thread: &'t Thread) -> Self {
        let weapon = weapon.expect("gun: which");
        // SAFETY: the caller's.
        InHand { weapon, user: unsafe { weapon.user() }.expect("gun: whose"), thread }
    }

    pub(super) fn inventory(&self) -> raw::Inventory {
        // SAFETY: `of`'s contract.
        unsafe { self.user.inventory() }.expect("gun: what its user has")
    }

    /// Whether this is it, or its user.
    pub(super) fn is_of(&self, object: u32) -> bool {
        [self.weapon.address(), self.user.address()].contains(&object)
    }

    fn mover(&self) -> Mover<'t> {
        // SAFETY: `of`'s contract.
        unsafe { Mover::of(self.user, self.thread) }
    }

    /// Its user goes on standing and moving.
    fn move_on(&self) {
        // SAFETY: `of`'s contract: a gun has the clips of who holds it.
        unsafe { Moves::of(self.weapon.user_animations().expect("gun: its user's clips").selector(), self.thread) }.go_on();
    }

    pub(super) fn state(&self) -> raw::WeaponState {
        // SAFETY: `of`'s contract: a gun does something from its first moment.
        unsafe { self.weapon.state() }.expect("gun: what it does")
    }

    pub(super) fn doing(&self) -> Doing {
        // SAFETY: a gun's states live as long as it.
        unsafe { doing(self.state()) }.expect("gun: one of what it does in a match")
    }

    pub(super) fn actions(&self) -> ActionMask {
        // SAFETY: `of`'s contract.
        ActionMask::from_bits(unsafe { read(self.user.actions()) })
    }

    pub(super) fn user(&self) -> User {
        // SAFETY: `of`'s contract.
        unsafe {
            let posture = self.weapon.user_animations().and_then(|clips| clips.posture()).expect("gun: how its user stands");
            let holds = |key: ActionMask| self.actions().intersection(key) != ActionMask::NONE;
            User {
                alive: read(self.user.alive()) != 0,
                keys: Keys {
                    fire: holds(ActionMask::FIRE),
                    reload: holds(ActionMask::RELOAD),
                    aim: holds(ActionMask::AIM),
                    strike: holds(ActionMask::MELEE),
                },
                stance: spread::stance(read(posture.kind())),
                movement: spread::movement(read(posture.motion())),
                sprints: read(posture.sprints()) != 0,
                broken_arms: broken_arms(self.user),
                puts_away: self.user.held_item() != self.user.pending_item() && read(posture.puts_away()) != 0,
            }
        }
    }

    pub(super) fn gun(&self) -> Gun {
        let weapon = self.weapon;
        // SAFETY: `of`'s contract.
        unsafe {
            Gun {
                make: make(weapon),
                doing: self.doing(),
                done: self.action().done(),
                rounds: rounds(weapon),
                ammunition: weapon.retained_ammo().map(|item| stack(item)),
                choice: self.choice(),
                loads_itself: read(weapon.auto_reload()) != 0,
                aimed: read(weapon.aimed()) != 0,
                raised: read(weapon.aim_progress()) != 0.0,
                at_hand: read(weapon.state_5ec()) == NO_SPRINT,
                user: self.user(),
                mechanism: mechanism::says(self.thread, weapon),
            }
        }
    }

    fn choice(&self) -> Choice {
        let weapon = self.weapon;
        // SAFETY: `of`'s contract.
        unsafe {
            Choice {
                kinds: read(weapon.ammo_count()),
                now: read(weapon.ammo_selected()),
                next: read(weapon.next_ammo()),
                at: GameTime(read(weapon.ammo_switch_time())),
            }
        }
    }

    fn choose(&self, choice: Choice) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.weapon.ammo_selected().write(choice.now);
            self.weapon.next_ammo().write(choice.next);
            self.weapon.ammo_switch_time().write(choice.at.0);
        }
    }

    /// What its user has of a kind of the ammunition it takes.
    fn ammunition(&self, kind: u8) -> Option<Stack> {
        // SAFETY: `of`'s contract; a slot has a live item or none.
        unsafe { place_of(self.weapon, kind)?.item().map(|item| stack(item)) }
    }

    /// The keys that change how it fires and what.
    fn switch(&self) {
        let (weapon, actions) = (self.weapon, self.actions());
        let pressed = |key: ActionMask| actions.intersection(key) != ActionMask::NONE;
        if self.doing() != Doing::Idle || pressed(ActionMask::FIRE) {
            return;
        }
        // SAFETY: `of`'s contract.
        unsafe {
            if pressed(ActionMask::FIRE_MODE) {
                let ways = u32::from(read(weapon.fire_queue_count()));
                weapon.fire_queue().write(((u32::from(read(weapon.fire_queue())) + 1) % ways) as u8);
            } else if pressed(ActionMask::NEXT_AMMUNITION) && read(weapon.auto_reload()) == 0 {
                let mut choice = self.choice();
                choice.ask(GameTime(read(weapon.last_tick())), |kind| self.ammunition(kind).is_some());
                self.choose(choice);
            }
        }
    }

    /// It is loaded with the kind its user chose, once they are done choosing.
    fn swap(&self, now: GameTime) {
        let mut choice = self.choice();
        if choice.due(now) {
            let next = self.ammunition(choice.next).expect("gun: the ammunition chosen");
            // SAFETY: `of`'s contract.
            unsafe {
                let left = u32::from(rounds(self.weapon).all())
                    + self.weapon.retained_ammo().map_or(0, |item| u32::from(stack(item).left()));
                if choice.swap(next, left) == Swap::ToNext {
                    empty_gun(self.weapon);
                    take(self.weapon, choice.next);
                    if next.left() != 0 {
                        self.weapon.auto_reload().write(1);
                        self.user.refresh_selection().write(1);
                    }
                }
            }
        }
        self.choose(choice);
    }

    /// Its last kind of ammunition is out: another there is.
    fn look_for_ammunition(&self) {
        let mut choice = self.choice();
        if self.gun().wants_ammunition() && choice.first_of(|kind| self.ammunition(kind)) {
            self.choose(choice);
            // SAFETY: `of`'s contract.
            unsafe { take(self.weapon, choice.now) };
        }
    }

    /// It does what it does, or goes on to the next thing.
    fn go_on(&self) {
        if self.action().lets_go()
            && let Some(next) = self.gun().next(self)
        {
            // SAFETY: `of`'s contract.
            let next = unsafe {
                self.weapon.state_changed().write(1);
                states(self.weapon).find(|&state| doing(state) == Some(next))
            };
            self.turn_to(Some(next.expect("gun: one of its states")));
        }
        self.action().go_on();
    }

    /// How long it takes to bring it to the eye or down.
    fn time_to_aim(&self) -> f32 {
        // SAFETY: `of`'s contract.
        unsafe {
            let own = read(self.weapon.time_to_aim());
            let kit = KitModifiers::of_player(self.user, self.thread);
            medical::time_to_aim(self.user, self.thread, kit.applied(Modifier::AimTime, own), kit.applied(Modifier::AimTime, 1.0))
        }
    }

    /// It goes on its way to the eye, or down.
    fn go_to(&self, there: f32) {
        // SAFETY: `of`'s contract.
        unsafe {
            let lasts = self.time_to_aim();
            let mut zoom = spread::read_eased(self.weapon.zoom());
            zoom.go_to(there, lasts, GameTime(read(self.weapon.last_tick())));
            spread::write_eased(self.weapon.zoom(), &zoom);
        }
    }
}

/// The place in an inventory of what has none.
pub(super) const NO_SLOT: u32 = 23;

/// What a gun waits for of its user's arms, of the clips of a sprint: none.
pub(super) const NO_SPRINT: u32 = 6;

/// What it is that this does: nothing, for the lobby's guns.
///
/// # Safety
/// `state` is live.
unsafe fn doing(state: raw::WeaponState) -> Option<Doing> {
    // SAFETY: the caller's.
    let id = unsafe { read(state.id()) };
    Doing::ALL.into_iter().find(|&doing| doing as u32 == id)
}

/// How many of a player's arms are broken.
///
/// # Safety
/// `player` is live.
pub(super) unsafe fn broken_arms(player: raw::Player) -> u8 {
    // SAFETY: the caller's.
    unsafe { read(player.damage_model().expect("gun: its user's wounds").broken_arms()) }
}

/// # Safety
/// `weapon` is live.
pub(super) unsafe fn states(weapon: raw::Weapon) -> impl Iterator<Item = raw::WeaponState> {
    // SAFETY: the caller's: a gun's states are linked when it is put together, and live as long as it.
    unsafe { successors(weapon.first_state(), |state| state.next()) }
}

/// # Safety
/// `weapon` is live.
pub(super) unsafe fn make(weapon: raw::Weapon) -> Make {
    // SAFETY: the caller's.
    unsafe {
        let does = |what| states(weapon).any(|state| doing(state) == Some(what));
        Make {
            capacity: read(weapon.capacity()),
            has_chamber: read(weapon.has_chamber()) != 0,
            chambers_itself: read(weapon.chamber_on_reload()) != 0,
            aims_while_chambering: read(weapon.aims_while_chambering()) != 0,
            sprints: read(weapon.sprints()) != 0,
            double_handed: read(weapon.double_handed()) != 0,
            throws: does(Doing::Throw),
            strikes: does(Doing::Strike),
        }
    }
}

/// # Safety
/// `weapon` is live.
pub(super) unsafe fn rounds(weapon: raw::Weapon) -> Rounds {
    // SAFETY: the caller's.
    unsafe { Rounds { loaded: read(weapon.loaded()), chambered: read(weapon.chamber()) != 0 } }
}

/// # Safety
/// As [`rounds`].
pub(super) unsafe fn set_rounds(weapon: raw::Weapon, inside: Rounds) {
    // SAFETY: the caller's.
    unsafe {
        weapon.loaded().write(inside.loaded);
        weapon.chamber().write(inside.chambered.into());
    }
}

/// The slot of the kind that it takes now, [`NO_SLOT`] if its user has none of that: none, for a gun that takes none.
///
/// # Safety
/// `weapon` is live.
pub(super) unsafe fn loaded_from(weapon: raw::Weapon) -> Option<u32> {
    // SAFETY: the caller's; what it takes now is one of its kinds.
    unsafe { Some(read(weapon.ammo_slots()?.at(read(weapon.ammo_selected()).into()).slot())) }
}

/// Where its user has a kind of the ammunition it takes: nowhere, for a gun that takes none.
///
/// # Safety
/// `weapon` is live and in somebody's inventory, `kind` one of its own.
unsafe fn place_of(weapon: raw::Weapon, kind: u8) -> Option<raw::InventorySlot> {
    // SAFETY: the caller's.
    unsafe {
        let slot = read(weapon.ammo_slots()?.at(kind.into()).slot());
        (slot != NO_SLOT).then(|| weapon.item().inventory().expect("gun: the inventory it is from").slots().at(slot as usize))
    }
}

/// It is loaded from this stack now, which it keeps as the slot does.
///
/// # Safety
/// As [`place_of`].
pub(super) unsafe fn take(weapon: raw::Weapon, kind: u8) {
    let mut none = raw::InventorySlotStorage::zeroed();
    // SAFETY: the caller's; a slot without an item is only read.
    unsafe { raw::engine_item_assign(Some(weapon.ammunition()), Some(place_of(weapon, kind).unwrap_or(none.handle()))) };
}

/// # Safety
/// `item` is live.
pub(super) unsafe fn stack(item: raw::Item) -> Stack {
    // SAFETY: the caller's: an item has its entry of the dictionary.
    unsafe { Stack { stacks: read(item.entry().expect("gun: an item").stack()) != 0, count: read(item.count()) } }
}

/// Rounds go from a gun to the item it is loaded from, or back: nothing, for a gun without one.
///
/// # Safety
/// `weapon` is live, on the thread that ticks it.
pub(super) unsafe fn load(weapon: raw::Weapon, by: impl FnOnce(&mut Rounds, &Make, &mut Stack)) {
    // SAFETY: the caller's; a gun keeps the item it is loaded from.
    unsafe {
        let Some(item) = weapon.retained_ammo() else { return };
        let (mut rounds, mut left) = (rounds(weapon), stack(item));
        by(&mut rounds, &make(weapon), &mut left);
        set_rounds(weapon, rounds);
        if read(item.count()) != left.count {
            item.count().write(left.count);
            if let Some(inventory) = item.inventory() {
                inventory.weight_dirty().write(1);
            }
        }
    }
}

/// What is in a gun goes back to where it was loaded from.
///
/// # Safety
/// As [`load`].
pub(super) unsafe fn empty_gun(weapon: raw::Weapon) {
    // SAFETY: the caller's.
    unsafe { load(weapon, |rounds, _, into| rounds.empty(into)) };
}

/// A tick of a gun.
pub fn tick(ctx: &mut Context<'_>) {
    use site::gun_tick as at;
    // SAFETY: at tick's start ECX is a gun in the hands of a player, and the time is on the stack.
    unsafe {
        let hands = InHand::of(at::weapon(ctx), ctx.thread());
        let (weapon, thread) = (hands.weapon, ctx.thread());
        let now = GameTime(read(at::arguments(ctx).expect("gun: a tick's argument").time()));
        mechanism::tick(thread, weapon, now);
        let before = GameTime(read(weapon.last_tick()));
        weapon.last_tick().write(now.0);
        if read(hands.user.alive()) != 0 {
            let added = spread::tick(weapon, broken_arms(hands.user), thread, now);
            crate::recoil::tick(thread, recoil::Ticking::of(weapon, before, now));
            if read(weapon.aimed()) != 0 {
                breath::tick(weapon, thread, added, now.elapsed(before));
            }
        }
        if let Some((holder, now)) = second_sight::holder(thread, weapon) {
            second_sights::tick(thread, &holder, now);
        }
        let mut zoom = spread::read_eased(weapon.zoom());
        if zoom.tick(now) {
            hands.user.refresh_selection().write(1);
        }
        spread::write_eased(weapon.zoom(), &zoom);
        hands.swap(now);
    }
}

/// What it does goes on, with how its user moves.
pub fn update(ctx: &mut Context<'_>) {
    // SAFETY: at update_logic's start ECX is a gun in the hands of a player.
    unsafe {
        let hands = InHand::of(site::gun_update::weapon(ctx), ctx.thread());
        hands.move_on();
        hands.switch();
        hands.look_for_ammunition();
        let before = hands.doing();
        hands.weapon.previous_state().write(before as u32);
        hands.weapon.state_changed().write(0);
        hands.go_on();
        if hands.gun().lets_go(before, &hands) {
            hands.move_on();
        }
    }
}

/// What its user may do with it now.
pub fn can_sprint(ctx: &mut Context<'_>) {
    // SAFETY: at can_sprint's start ECX is a gun in the hands of a player.
    let hands = unsafe { InHand::of(site::gun_can_sprint::weapon(ctx), ctx.thread()) };
    let answer = hands.gun().can_sprint();
    ctx.set_reg(Reg::Eax, u32::from(answer));
}

pub fn can_jump(ctx: &mut Context<'_>) {
    // SAFETY: as for can_sprint.
    let hands = unsafe { InHand::of(site::gun_can_jump::weapon(ctx), ctx.thread()) };
    let answer = hands.gun().can_jump();
    ctx.set_reg(Reg::Eax, u32::from(answer));
}

pub fn can_aim(ctx: &mut Context<'_>) {
    // SAFETY: as for can_sprint.
    let hands = unsafe { InHand::of(site::gun_can_aim::weapon(ctx), ctx.thread()) };
    let answer = hands.gun().can_aim();
    ctx.set_reg(Reg::Eax, u32::from(answer));
}

/// It is brought to the eye,
pub fn aim(ctx: &mut Context<'_>) {
    // SAFETY: at instant_aim_start's start ECX is a gun in the hands of a player.
    unsafe {
        let hands = InHand::of(site::gun_aim::weapon(ctx), ctx.thread());
        hands.weapon.aimed().write(1);
        breath::start(hands.weapon, ctx.thread());
        hands.go_to(1.0);
    }
}

/// and down.
pub fn lower(ctx: &mut Context<'_>) {
    // SAFETY: at instant_aim_end's start ECX is a gun in the hands of a player.
    unsafe {
        let hands = InHand::of(site::gun_lower::weapon(ctx), ctx.thread());
        hands.weapon.aimed().write(0);
        breath::end(hands.weapon, ctx.thread());
        hands.go_to(0.0);
    }
}

/// What is in it goes back.
pub fn empty(ctx: &mut Context<'_>) {
    // SAFETY: at unload_ammo's start EAX is a live gun.
    unsafe { empty_gun(site::gun_empty::weapon(ctx).expect("gun: which")) };
}

/// A gun is put together of what it does: it keeps each, and each is one of its machine's states.
pub fn build(ctx: &mut Context<'_>) {
    // SAFETY: at add_weapon_state_transitions' start a gun that does nothing yet and the handles of its states, just
    // loaded, are on the stack. The handles are the caller's; the gun counts its own.
    unsafe {
        let told = site::gun_build::arguments(ctx).expect("gun: what it is made of");
        let weapon = told.weapon().expect("gun: which");
        let handle = |handle: Option<raw::WeaponStateHandle>| handle.expect("gun: room for a state");
        let (show, hide, idle) = (handle(told.show()), handle(told.hide()), handle(told.idle()));
        let (reload, fire, chamber) = (handle(told.reload()), handle(told.fire()), handle(told.chamber()));
        let (throw, strike) = (handle(told.throw()), handle(told.strike()));

        weapon.has_chamber().write(u8::from(chamber.state().is_some()));
        raw::engine_weapon_state_assign(Some(weapon.idle_state()), Some(idle));
        for one in [show, hide, idle, reload, fire, throw, chamber, strike] {
            if one.state().is_some() {
                raw::engine_weapon_state_push(Some(one), Some(weapon.kept_states()));
            }
        }
        // a throw and a strike are drawn over what an idle gun does
        if let Some(throw) = throw.state() {
            throw.set_idle_of_throw(idle.state());
        }
        if let Some(strike) = strike.state() {
            strike.set_idle_of_strike(idle.state());
        }
        let mut last: Option<raw::WeaponState> = None;
        for state in [show, hide, idle, reload, fire, chamber, throw, strike].into_iter().filter_map(|one| one.state()) {
            state.set_next(None);
            match last {
                Some(last) => last.set_next(Some(state)),
                None => weapon.set_first_state(Some(state)),
            }
            weapon.set_last_state(Some(state));
            weapon.state_count().write(read(weapon.state_count()) + 1);
            last = Some(state);
        }
    }
}
