//! A player's life in the game's memory, for patch 519 (player_life): they come into the world with what their kit has, go
//! out of it, are put somewhere and die. On the match's own thread. The rules are game-core's.

use engine_math::{GameTime as Time, trig};
use game_core::body::{Affect, Change};
use game_core::hands::Gun;

use super::context::{Context, Reg};
use super::input::Rotation;
use super::match_statistics;
use super::modifiers::KitModifiers;
use super::player_input::slot_of;
use super::player_tick::FOR_ANOTHER;
use super::supplies::{self, Supplies};
use super::ticks::{self, TickList};
use super::types::GameTime;
use super::world::{Player, floats, read, write_floats};
use super::{body, sound, stamina, walker, zones};
use crate::frame::{moved, then, to_physics, turned_about_y};
use crate::raw::{self, site};

/// What a player's body is to the physics world, and what it meets there (0x2D9958).
const GROUP: u32 = 0x40;
const MEETS: u32 = 0x11;

/// How many sounds of their pain a player hears at once.
const PAIN_SOUNDS: usize = 3;

/// How long others see whom somebody spotted, in ms.
const SPOTTED_FOR: u32 = 10_000;

/// A player who comes into the world.
pub struct Born<'t> {
    pub player: Player<'t>,
    now: GameTime,
    feet: [f32; 3],
    yaw: f32,
    pitch: f32,
}

impl<'t> Born<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Born<'t> {
        use site::player_life_birth as at;
        // SAFETY: at initialize's start ECX is a live player who is not in the world, and when, where and how they come is on
        // the stack.
        unsafe {
            let told = at::arguments(ctx).expect("life: initialize's arguments");
            Born {
                player: Player::of(ctx, at::player(ctx)).expect("life: whose"),
                now: GameTime(read(told.time())),
                feet: floats(told.feet()),
                yaw: read(told.yaw()),
                pitch: read(told.pitch()),
            }
        }
    }

    /// They live, and stand there still.
    pub fn stand(&self) {
        let player = self.player.this;
        // SAFETY: a live player's own.
        unsafe {
            player.alive().write(1);
            player.pending_death().write(0);
            player.need_to_select_animations().write(0);
            player.time().write(self.now.0);
            player.spawned().write(self.now.0);
            player.damage_pose_time().write(self.now.0.wrapping_sub(1));
            stand(player, self.feet, self.yaw, self.pitch);
            let_go_of_the_keys(player);
            walker::start_at(controller(player), &to_physics(&floats(player.transform())));
            raw::engine_hit_body_place(Some(hit_body(player)), player.transform());
        }
    }

    /// Nothing of the life before is left, and what their kit has is with them.
    pub fn equip(&self) {
        let (player, thread, now) = (self.player.this, self.player.thread(), Time(self.now.0));
        // SAFETY: as above; whoever had a node in a list of theirs let go of it as they left the world.
        unsafe {
            KitModifiers::of_player(player, thread).forget_nodes();
            raw::engine_animation_forget(Some(player.event_channels()));
            raw::engine_effects_stop(Some(player.effects().effects()));
            player.effects().time().write(now.0);
            body::live_anew(player.damage_model(), thread, now);
            stamina::live_anew(Some(player.stamina()), thread, now);
            forget_the_move(player);
            zones::forget(player);
            supplies::come(player, thread);
        }
    }

    /// The first gun of theirs is in their hands.
    pub fn take_a_gun(&self) {
        let (player, thread) = (self.player.this, self.player.thread());
        // SAFETY: as above; what comes into their hands is alive.
        unsafe {
            let supplies = Supplies::of(player.inventory(), thread);
            match Gun::BOTH.map(slot_of).into_iter().find(|&slot| supplies.item(slot).is_some()) {
                Some(slot) => {
                    supplies.press(slot, true, self.now);
                }
                None => player.set_pending_item(None),
            }
            if player.pending_item().is_some() {
                player.set_held_item(player.pending_item());
                raw::engine_held_set_user(player.held_item(), Some(player));
                raw::engine_held_initialize(player.held_item());
                raw::engine_held_activate(player.held_item(), FOR_ANOTHER);
                raw::engine_select_animations(Some(player), self.now.0);
            }
            player.speed().write(0.0);
            player.spotted_time().write(0);
            player.spots_for().write(0);
            raw::engine_player_respawn_disabled(Some(player), 0);
            self.player.stagger_anew(0.0);
            player.recent_hits().set_end(player.recent_hits().first());
        }
    }
}

/// Who came with no gun holds what the game's own class has for that, where that class goes on with its own after a birth. A
/// match has none: its players come with a gun, or the game ends there as the original does.
pub fn hold_own(ctx: &mut Context<'_>) {
    // SAFETY: in player::initialize, after the birth, ESI is the player who came.
    unsafe {
        let player = site::player_life_own_hands::player(ctx).expect("life: who came");
        if player.pending_item().is_some() {
            return;
        }
        let own = Some(player.own_hands().expect("life: who came with no gun has hands of their class"));
        player.set_pending_item(own);
        player.set_held_item(own);
        raw::engine_held_set_user(own, Some(player));
        raw::engine_held_initialize(player.held_item());
        raw::engine_held_activate(player.held_item(), FOR_ANOTHER);
        raw::engine_select_animations(Some(player), read(player.time()));
    }
}

/// They stand with their feet there and look that way.
///
/// # Safety
/// `player` is live, on the thread that ticks them.
unsafe fn stand(player: raw::Player, feet: [f32; 3], yaw: f32, pitch: f32) {
    let turned = turned_about_y([trig::sine(yaw), trig::cosine(yaw)].map(|part| part as f32));
    // SAFETY: the caller's.
    unsafe {
        write_floats(player.transform(), then(&turned, &moved(feet)));
        raw::engine_player_head(Some(player));
        player.yaw().write(yaw);
        player.look_pitch().write(pitch);
    }
}

/// # Safety
/// `player` is live, on the thread that ticks them.
unsafe fn let_go_of_the_keys(player: raw::Player) {
    // SAFETY: the caller's.
    unsafe {
        player.input_rotation().write(Rotation::NONE.bits());
        player.actions().write(0);
    }
}

/// Nobody waits any more for their body to have gone its step.
///
/// # Safety
/// `player` is live, on the thread that ticks them.
pub(super) unsafe fn forget_the_move(player: raw::Player) {
    // SAFETY: the caller's.
    unsafe {
        let moved = player.when_moved();
        if read(moved.target()) != 0 {
            raw::engine_event_clear(Some(moved));
        }
    }
}

/// What makes their body go.
///
/// # Safety
/// `player` is live.
pub(super) unsafe fn controller(player: raw::Player) -> raw::BulletCharacterController {
    // SAFETY: the caller's; each has one from their making on.
    unsafe { player.controller().and_then(|holder| holder.controller()) }.expect("life: a player's controller")
}

/// Their body as it is hit.
///
/// # Safety
/// `player` is live.
unsafe fn hit_body(player: raw::Player) -> raw::BtAnimatedRigidBody {
    // SAFETY: as `controller`.
    unsafe { player.hit_model().and_then(|model| model.body()) }.expect("life: a player's body")
}

/// Their bodies come into the physics world, if they are in none.
///
/// # Safety
/// `player` is live, on the thread that changes the physics world.
pub(super) unsafe fn enter(player: raw::Player) {
    // SAFETY: the caller's.
    unsafe {
        let controller = controller(player);
        if controller.world().is_some() {
            return;
        }
        raw::engine_physics_add_body(player.physics_world(), Some(hit_body(player).added()), GROUP, MEETS);
        let world = player.controller().and_then(|holder| holder.physics()).and_then(|physics| physics.collision_world());
        walker::enter(controller, world.expect("life: a physics world"));
    }
}

/// They leave it, if they are in one.
///
/// # Safety
/// As [`enter`].
pub(super) unsafe fn leave(player: raw::Player) {
    // SAFETY: the caller's.
    unsafe {
        let controller = controller(player);
        if controller.world().is_none() {
            return;
        }
        raw::engine_physics_remove_body(player.physics_world(), Some(hit_body(player).added()), 1);
        walker::go(controller);
    }
}

/// They are not alive any more: they hear nothing of their body, and no key is down.
///
/// # Safety
/// `player` is live, on the thread that ticks them.
unsafe fn end_life(player: raw::Player) {
    // SAFETY: the caller's.
    unsafe {
        body::hear_no_more(player.damage_model(), player.affect_nodes());
        player.alive().write(0);
        let_go_of_the_keys(player);
    }
}

/// Whether a player who goes out of the world comes back into it at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaves {
    ForGood,
    /// Another state of the same world is loaded, which has them.
    ForALoad,
}

impl Leaves {
    /// As the game says it: not 0 for good.
    fn told(flag: u8) -> Leaves {
        if flag != 0 { Leaves::ForGood } else { Leaves::ForALoad }
    }
}

/// They come into the world: their bodies into the physics world, and the world's steps move them, unless they did all along.
pub fn come(ctx: &mut Context<'_>) {
    use site::player_life_insert as at;
    // SAFETY: at insert's start ECX is a live player who is not in the world, and whether they left it for good on the stack.
    unsafe {
        let player = at::player(ctx).expect("life: who comes");
        player.inserted().write(1);
        if read(player.alive()) != 0 {
            enter(player);
            body::hear(player.damage_model(), player.affect_nodes());
        }
        let left = Leaves::told(read(at::arguments(ctx).expect("life: insert's argument").flag()));
        if let Some(world) = player.world_core().filter(|_| left == Leaves::ForGood) {
            ticks::join(world, player.steps(), TickList::BeforeBodies);
            ticks::join(world, player.stands(), TickList::AfterBodies);
        }
    }
}

/// A player who goes out of the world.
pub struct Leaving<'t> {
    pub player: Player<'t>,
    pub leaves: Leaves,
}

impl<'t> Leaving<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Leaving<'t> {
        use site::player_life_remove as at;
        // SAFETY: at remove's start ECX is a live player, and whether it is for good is on the stack.
        unsafe {
            Leaving {
                player: Player::of(ctx, at::player(ctx)).expect("life: who leaves"),
                leaves: Leaves::told(read(at::arguments(ctx).expect("life: remove's argument").flag())),
            }
        }
    }

    pub fn go(&self) {
        let player = self.player.this;
        let for_good = self.leaves == Leaves::ForGood;
        // SAFETY: a live player, on the thread that ticks them; what is in their hands is alive, and what shows their effects.
        unsafe {
            player.inserted().write(0);
            if let Some(world) = player.world_core().filter(|_| for_good) {
                ticks::leave(world, player.stands());
                ticks::leave(world, player.steps());
            }
            // A living player who only leaves for a load keeps their bodies in the physics world.
            if for_good || !self.player.alive() {
                leave(player);
            }
            if self.player.alive() {
                end_life(player);
            }
            if for_good {
                if let Some(held) = player.held_item() {
                    raw::engine_held_deactivate(Some(held), FOR_ANOTHER);
                    player.set_held_item(None);
                }
                show_no_effects(player);
            }
            player.set_pending_item(None);
            if for_good {
                supplies::go(player, self.player.thread());
            }
        }
    }
}

/// What shows their effects shows none.
///
/// # Safety
/// `player` is live, on the thread that ticks them.
pub(super) unsafe fn show_no_effects(player: raw::Player) {
    // SAFETY: the caller's.
    unsafe {
        if let Some(shown) = player.shown_by() {
            raw::engine_presenter_clear(shown.shows());
        }
    }
}

/// Who dies, and when.
pub fn dying<'t>(ctx: &'t Context<'_>) -> (Player<'t>, GameTime) {
    use site::player_life_death as at;
    // SAFETY: at on_player_death's start ECX is a live player, and the time is on the stack.
    unsafe {
        let time = read(at::arguments(ctx).expect("life: when").time());
        (Player::of(ctx, at::player(ctx)).expect("life: who dies"), GameTime(time))
    }
}

/// Whose round begins again.
pub fn begins_again<'t>(ctx: &'t Context<'_>) -> Player<'t> {
    // SAFETY: at reset_kit's start ECX is a live player.
    Player::of(ctx, unsafe { site::player_life_reset::player(ctx) }).expect("life: whose round")
}

/// The game goes on with each thing they have (patch 517's `supplies.reset`).
pub fn items_next(ctx: &mut Context<'_>) {
    // SAFETY: as in `begins_again`; each player has an inventory.
    let inventory = unsafe { site::player_life_reset::player(ctx).and_then(|player| player.inventory()) };
    ctx.set_reg(Reg::Eax, inventory.expect("life: a player's inventory").address());
}

impl Player<'_> {
    /// They die: their bodies leave the physics world, what they carry is let go of, and what they heard of their wounds ends.
    pub fn die(&self, now: GameTime) {
        let player = self.this;
        // SAFETY: a live player, on the thread that ticks them.
        unsafe {
            leave(player);
            end_life(player);
            Supplies::of(player.inventory(), self.thread()).holder_dies();
            self.stop_using();
            player.need_to_select_animations().write(1);
            player.pending_death().write(0);

            let pain = player.damage_sounds();
            // A match that is played again does not end them again.
            if !self.has_been_at(now.0) {
                (0..PAIN_SOUNDS).for_each(|at| sound::end(pain.sounds().at(at)));
                pain.heard().write(0);
            }
            sound::end(player.looped_sound());
            if let Some(eyes) = player.camera_handler() {
                eyes.set_keys_down_end(eyes.keys_down());
            }
        }
    }

    /// Nothing changes what their kit gives them any more: what they have says anew what it does.
    pub fn begin_again(&self) {
        // SAFETY: a live player, on the thread that ticks them, whose things let go of their nodes.
        unsafe { KitModifiers::of_player(self.this, self.thread()).forget_nodes() }
    }

    /// The hits they feel slow them by so much, in the lists of a kit that nothing changes yet.
    pub(super) fn stagger_anew(&self, by: f32) {
        // SAFETY: a live player's own, whose node is in no list.
        unsafe {
            let kit = KitModifiers::of_player(self.this, self.thread());
            kit.link(self.this.stagger());
            kit.set(self.this.stagger(), by);
        }
    }
}

/// They are put somewhere: only what the game shows of them, and where they look from.
pub fn place(ctx: &mut Context<'_>) {
    use site::player_life_place as at;
    // SAFETY: at set_transform's start ECX is where the feet are, and a live player and how they look on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("life: set_transform's arguments");
        let feet = floats(at::feet(ctx).expect("life: where").numbers());
        stand(told.player().expect("life: who"), feet, read(told.yaw()), read(told.pitch()));
    }
}

/// An affect of theirs begins or ends. It kills them at the start of their next tick, if it does.
pub fn affect(ctx: &mut Context<'_>) {
    use site::player_life_affect as at;
    // SAFETY: at on_affect's start ECX is a live player, and which affect and what becomes of it on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("life: on_affect's arguments");
        let affect = Affect::at(read(told.affect())).expect("life: an affect's number");
        if affect.is_fatal(Change::at(read(told.change())).expect("life: what becomes of an affect")) {
            at::player(ctx).expect("life: whose").pending_death().write(1);
        }
    }
}

/// A limb of theirs breaks or heals: they go otherwise.
pub fn limb(ctx: &mut Context<'_>) {
    // SAFETY: at on_broken_limb_affect's start ECX is a live player.
    unsafe { site::player_life_limb::player(ctx).expect("life: whose").need_to_select_animations().write(1) }
}

/// Their pain is over: whoever did them damage has no share in their death any more.
pub fn relief(ctx: &mut Context<'_>) {
    // SAFETY: at on_pain_regenerated's start ECX is a live player in a match.
    unsafe {
        let player = site::player_life_relief::player(ctx).expect("life: whose");
        match_statistics::forget_damage_to(player.world_core().expect("life: a match"), read(player.place()));
    }
}

/// Somebody has spotted them.
pub fn spotted(ctx: &mut Context<'_>) {
    // SAFETY: at set_spotted's start ECX is what a live player can be spotted as.
    unsafe { site::player_life_spotted::spotted(ctx).expect("life: whom").player().spotted_time().write(SPOTTED_FOR) }
}

/// Whether somebody can spot them: nobody spots a friend.
pub fn spottable(ctx: &mut Context<'_>) {
    use site::player_life_spottable as at;
    // SAFETY: at can_be_spotted_by's start ECX is what a live player can be spotted as, and who asks is on the stack.
    let other = unsafe {
        let team = |player: raw::Player| read(player.profile().expect("life: a player's profile").team());
        let by = at::arguments(ctx).and_then(|told| told.player()).expect("life: who asks");
        team(by) != team(at::spotted(ctx).expect("life: whom").player())
    };
    ctx.set_reg(Reg::Eax, other.into());
}
