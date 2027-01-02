//! A player's tick in the game's memory, for patch 489 (player_tick): their time and their inputs up to the end of a step of
//! the world, what goes on with them in a tick, and where their body stands after the step. On the match's own thread. The
//! rules are game-core's.

use core::ffi::c_void;

use engine_math::{GameTime as Time, Vec3};
use game_core::anomaly::Deed;
use game_core::hands::Gun;
use game_core::posture::Leap;
use game_core::walk;

use super::context::Context;
use super::controller::Kept;
use super::player_input::{place_of, slot_of};
use super::posture::Mover;
use super::stamina::Exertion;
use super::supplies::Supplies;
use super::types::GameTime;
use super::world::{Player, read, write_floats};
use super::{body, stamina, zones};
use crate::frame::{GameMatrix, flip, to_game, to_physics};
use crate::raw::{self, site};

/// The slots of the two guns, the first of which is taken when the hands have to be empty of something else.
const GUNS: [Gun; 2] = Gun::BOTH;

/// What the hands are told when they are changed: that it is for something else, not for good.
pub(super) const FOR_ANOTHER: u32 = 1;

/// Slower than this, in m/s, nobody hears.
const HEARD_FROM: f32 = 0.001;
/// A second, in ms.
const MS: f32 = 0.001;

/// A tick of a player's.
#[derive(Clone, Copy)]
pub struct Ticked<'t> {
    pub player: Player<'t>,
    /// How far they were,
    pub previous: GameTime,
    /// how far they are now,
    pub now: GameTime,
    /// and how long that is, in ms.
    pub elapsed: u32,
}

/// Whose tick begins, and to when.
pub fn asked<'t>(ctx: &'t Context<'_>) -> (Player<'t>, GameTime) {
    use site::player_tick_ticks as at;
    // SAFETY: at tick's start ECX is a live player and the time is on the stack.
    unsafe {
        let time = read(at::arguments(ctx).expect("tick: to when").time());
        (Player::of(ctx, at::player(ctx)).expect("tick: whose"), GameTime(time))
    }
}

/// Whose hands go on, and when.
pub fn asked_hands<'t>(ctx: &'t Context<'_>) -> (Player<'t>, GameTime) {
    use site::player_tick_holds as at;
    // SAFETY: at tick_active_object's start EAX is a live player and the time is on the stack.
    unsafe {
        let time = read(at::arguments(ctx).expect("tick: when").time());
        (Player::of(ctx, at::player(ctx)).expect("tick: whose hands"), GameTime(time))
    }
}

/// What a living player has in the hands.
///
/// # Safety
/// `player` is live, on the thread that ticks them.
pub(super) unsafe fn hands_of(player: &Player<'_>) -> raw::Item {
    // SAFETY: the caller's.
    unsafe { player.this.held_item() }.expect("tick: empty hands")
}

/// An input that awaits a player.
struct Awaits {
    time: u32,
    rotation: u32,
    actions: u32,
}

/// A place's inputs in a step of the world, which asks for the first one after a time again and again, each time a later
/// one. The list has up to 128 of them, the newest last, so a search goes on from where the last one ended, as long as
/// the list has the inputs it had: all before that were no later than the time asked then.
struct Inputs {
    list: raw::PlayerInputList,
    sought: Option<Sought>,
}

/// What a search found: in a list of so many from its oldest to its newest, the first input after a time.
#[derive(Clone, Copy, PartialEq)]
struct Sought {
    list: (u32, Option<raw::PlayerInputNode>, Option<raw::PlayerInputNode>),
    after: u32,
    first: Option<raw::PlayerInputNode>,
}

impl Inputs {
    /// # Safety
    /// `core` is the live match of a player at `place`, on its own thread.
    unsafe fn of(core: raw::CoreWorld, place: u8) -> Inputs {
        // SAFETY: the caller's: a match has a list for each place.
        let list = unsafe { core.player_inputs().expect("tick: the inputs of a match").at(place.into()) };
        Inputs { list, sought: None }
    }

    /// The first input after a time, as the game looks for it from the oldest on (0x2DC4B0).
    ///
    /// # Safety
    /// As `of`'s, still.
    unsafe fn after(&mut self, time: u32) -> Option<Awaits> {
        // SAFETY: the caller's: the list's own words, and nodes that are in it.
        unsafe {
            let list = (read(self.list.count()), self.list.oldest(), self.list.newest());
            let from = match self.sought {
                Some(sought) if sought.list == list && time >= sought.after => sought.first,
                _ => list.1,
            };
            let first = core::iter::successors(from, |node| node.newer()).find(|node| read(node.time()) > time);
            self.sought = Some(Sought { list, after: time, first });
            let node = first?;
            Some(Awaits { time: read(node.time()), rotation: read(node.rotation()), actions: read(node.actions()) })
        }
    }
}

/// A step of the world, before its bodies go: the player's ticks up to its end, and to each input on the way; then how far
/// their body is to go in it. Whoever comes into the world at its end only then begins.
pub fn step(ctx: &Context<'_>) {
    use site::player_tick_steps as at;
    // SAFETY: at the delegate's start ECX is a live player and the step is on the stack. A tick or an input is the player's
    // own class's.
    unsafe {
        let player = Player::of(ctx, at::player(ctx)).expect("tick: whose step");
        let told = at::arguments(ctx).expect("tick: a step");
        let (elapsed, end) = (read(told.elapsed()), read(told.time()));
        if player.spawned() == end {
            return;
        }
        if let Some(core) = player.this.world_core() {
            let mut time = read(player.this.time());
            let mut inputs = Inputs::of(core, player.place());
            while time != end {
                let input = inputs.after(time);
                time = input.as_ref().map_or(end, |input| input.time.min(end));
                raw::engine_player_ticks(Some(player.this), time);
                if let Some(input) = input.filter(|input| input.time == time) {
                    let mut room = raw::NativePlayerInputStorage::zeroed();
                    let told = room.handle();
                    told.rotation().write(input.rotation);
                    told.actions().write(input.actions);
                    raw::engine_player_applies(Some(player.this), time, Some(told));
                }
            }
        } else {
            raw::engine_player_ticks(Some(player.this), end);
        }
        walk_on(&player, elapsed);
    }
}

/// How far a player's body is to go in a step, `elapsed` ms: to where their clips have it, and in the air as they steer it.
///
/// # Safety
/// `player` is live, on the thread that ticks them.
unsafe fn walk_on(player: &Player<'_>, elapsed: u32) {
    // SAFETY: the caller's: they have a body in the physics world, whose own the walk and the air control are.
    unsafe {
        let mover = Mover::of(player.this, player.thread());
        let controller = mover.controller();
        let clip = place_of(player);
        let feet = player.feet();
        let mut place = clip;
        place[12..15].copy_from_slice(&feet);
        Kept::of(controller).put_at(&to_physics(&place));

        let most = elapsed as f32 * mover.of_steps() * MS;
        let way = Vec3::from_array(core::array::from_fn(|axis| clip[12 + axis] - feet[axis]));
        let jumps = read(controller.jumping()) != 0;
        let goes = if jumps { way } else { walk::on_the_ground(way, most) };
        write_floats(controller.walk(), with_nothing(flip(goes.to_array())));

        let leap = u8::try_from(read(player.this.jump())).ok().and_then(Leap::at).filter(|_| jumps);
        let steered = leap.map_or(Vec3::ZERO, |leap| {
            let facing = [0, 4, 8].map(|row| [clip[row], clip[row + 1], clip[row + 2]]);
            walk::in_the_air(player.keys().way(), leap, &facing, read(player.this.air_control_speed()))
        });
        write_floats(controller.air_control(), with_nothing(flip(steered.to_array())));
    }
}

/// A vector of the physics world's has a fourth float.
fn with_nothing([x, y, z]: [f32; 3]) -> [f32; 4] {
    [x, y, z, 0.0]
}

/// A step of the world, after its bodies went: the player stands where theirs does, or where the clip of their death has them.
pub fn stand(ctx: &Context<'_>) {
    use site::player_tick_stands as at;
    // SAFETY: at assign_physics_transform's start ECX is a live player and the step is on the stack. Who waits for them to
    // have moved is called once.
    unsafe {
        let player = Player::of(ctx, at::player(ctx)).expect("tick: whose body");
        let told = at::arguments(ctx).expect("tick: a step");
        if player.spawned() == read(told.time()) {
            return;
        }
        if !player.alive() {
            stand_at(&player, &place_of(&player));
            return;
        }
        let body = Kept::of(Mover::of(player.this, player.thread()).controller());
        let (before, place) = (player.feet(), to_game(&body.place()));
        stand_at(&player, &place);
        let hit_body = player.this.hit_model().and_then(|model| model.body());
        raw::engine_physics_move(player.this.physics_world(), hit_body, player.this.transform());
        body.put_at(&to_physics(&place));
        // A part of a tick says nothing of how fast they are.
        if read(told.ends_tick()) != 0 {
            let way = Vec3::from_array(core::array::from_fn(|axis| place[12 + axis] - before[axis]));
            player.this.speed().write(walk::speed(way, read(told.elapsed())));
        }
        let moved = player.this.when_moved();
        if read(moved.target()) != 0 {
            raw::engine_call_event(Some(moved));
            raw::engine_event_clear(Some(moved));
        }
    }
}

/// # Safety
/// `player` is live, on the thread that ticks them.
unsafe fn stand_at(player: &Player<'_>, place: &GameMatrix) {
    let player = player.this;
    // SAFETY: the caller's; the clips only read the place.
    unsafe {
        write_floats(player.transform(), *place);
        raw::engine_animation_place(player.animation().cast(), player.transform(), player.address() as usize as *const c_void);
        raw::engine_player_head(Some(player));
    }
}

/// The player's clips go on, to each event of theirs and then to `now`, and what their stamina and the hits they feel make of
/// them. Whatever changes how they go has the clips chosen again.
pub fn animate(player: &Player<'_>, previous: GameTime, now: GameTime) {
    let raw = player.this;
    // SAFETY: a live player with clips, on the thread that ticks them; what is held says whether one sprints with it.
    unsafe {
        let mover = Mover::of(raw, player.thread());
        let clips = raw.animation().cast::<c_void>();
        if read(raw.need_to_select_animations()) != 0 || may_stand_up(&mover) {
            raw::engine_select_animations(Some(raw), previous.0);
            raw.need_to_select_animations().write(0);
        }
        let mut at = previous;
        loop {
            let next = GameTime(raw::engine_animation_next_event(clips).min(now.0));
            raw.need_to_select_animations().write(raw::engine_animation_tick(clips, next.0));
            if player.alive() && at != now {
                let does = if raw::engine_held_sprints(Some(hands_of(player))) != 0 { Exertion::Sprints } else { Exertion::Rests };
                let again = player.has_been_at(read(raw.time()));
                let tires = stamina::go_on(raw.stamina(), player.thread(), Time(next.0), does, again);
                let staggers = mover.stagger_at(Time(now.0));
                if tires || staggers {
                    raw.need_to_select_animations().write(1);
                }
            }
            if read(raw.need_to_select_animations()) != 0 {
                raw::engine_select_animations(Some(raw), next.0);
                raw.need_to_select_animations().write(0);
            }
            at = next;
            if at == now {
                break;
            }
        }
        if let Some(held) = raw.held_item()
            && read(held.animated()) != 0
        {
            raw::engine_animation_place(clips, IN_PLACE.as_ptr(), held.address() as usize as *const c_void);
        }
    }
}

/// Nowhere else than where it is.
const IN_PLACE: GameMatrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// Whether who crouches, but holds the key no more, has room to stand up now, and a leg to stand on.
///
/// # Safety
/// `mover` is live.
unsafe fn may_stand_up(mover: &Mover<'_>) -> bool {
    use game_core::posture::{Body as _, Legs};
    let controller = mover.controller();
    // SAFETY: the caller's.
    unsafe {
        mover.legs() != Legs::Neither
            && read(controller.effective_crouch()) != 0
            && read(controller.input_crouch()) == 0
            && read(controller.can_stand()) != 0
    }
}

impl<'t> Ticked<'t> {
    /// The player's time is `now`.
    pub fn begin(player: Player<'t>, now: GameTime) -> Ticked<'t> {
        // SAFETY: a live player's own, on the thread that ticks them.
        let previous = unsafe {
            let time = player.this.time();
            let previous = GameTime(read(time));
            time.write(now.0);
            previous
        };
        Ticked { player, previous, now, elapsed: now.since(previous) }
    }

    /// Whoever was to die dies.
    pub fn die_if_due(&self) {
        // SAFETY: a live player, on the thread that ticks them; how they die is their own class's.
        unsafe {
            if read(self.player.this.pending_death()) != 0 {
                raw::engine_player_dies(Some(self.player.this), self.now.0);
            }
        }
    }

    /// What they carry weighs on them, when it changed.
    pub fn weigh(&self) {
        let player = self.player.this;
        // SAFETY: as above; they have an inventory.
        unsafe {
            if let Some(weight) = Supplies::of(player.inventory(), self.player.thread()).weigh() {
                stamina::weigh_down(player.stamina(), self.player.thread(), weight);
                player.need_to_select_animations().write(1);
            }
        }
    }

    /// What is in the hands goes on.
    pub fn hands(&self) {
        // SAFETY: as above.
        unsafe {
            if let Some(held) = self.player.this.held_item() {
                raw::engine_held_tick(Some(held), self.now.0);
            }
        }
    }

    /// Their wounds heal or go on.
    pub fn live(&self) {
        // SAFETY: as above.
        unsafe {
            let model = self.player.this.damage_model().expect("tick: their wounds");
            body::go_on(model, self.player.thread(), Time(self.now.0), self.elapsed);
        }
    }

    /// Who can hear a player hears them go.
    pub fn be_heard(&self) {
        let player = self.player.this;
        // SAFETY: as above; who hears a player leaves the list before they are gone.
        unsafe {
            let held = player.held_item();
            let seconds = self.elapsed as f32 * MS;
            let goes = if held.is_some_and(|held| raw::engine_held_sprints(Some(held)) != 0) {
                Deed::Sprint(seconds)
            } else if HEARD_FROM > read(player.speed()).abs() {
                return;
            } else if held.is_some_and(|held| raw::engine_held_crouches(Some(held)) != 0) {
                Deed::Walk(seconds)
            } else {
                Deed::Run(seconds)
            };
            zones::tell(player, self.player.thread(), goes);
        }
    }

    /// The effects on their screen go on, and others see them marked for less.
    pub fn wait(&self) {
        let player = self.player.this;
        // SAFETY: as above.
        unsafe {
            raw::engine_effects_tick(Some(player.effects()), self.now.0);
            raw::engine_effects_update(Some(player.effects()));
            let marked = player.spotted_time();
            marked.write(read(marked).saturating_sub(self.elapsed));
        }
    }
}

/// What a player is to have in the hands.
impl Player<'_> {
    /// Whether they are to have something else than they have.
    fn changes_hands(&self) -> bool {
        // SAFETY: a live player's own.
        unsafe { self.this.held_item() != self.this.pending_item() }
    }

    /// They keep what they have, unless they may take what they are to have. `may`: nobody asks it.
    pub fn keep_or_take(&self, may: impl FnOnce() -> bool) -> bool {
        // SAFETY: a live player's own; what they are to have is alive.
        unsafe {
            let Some(pending) = self.this.pending_item().filter(|_| self.changes_hands()) else { return true };
            let takes = may() || raw::engine_held_can_take(Some(pending), Some(self.this)) != 0;
            if !takes {
                self.this.set_pending_item(self.this.held_item());
            }
            takes
        }
    }

    /// What they have goes on, and says how it is held.
    pub fn hold_on(&self) {
        // SAFETY: a live player, on the thread that ticks them.
        unsafe { raw::engine_held_update(Some(hands_of(self))) };
    }

    /// Whether they are to have something else, and what they have can be put away.
    pub fn lets_go(&self) -> bool {
        // SAFETY: as above.
        self.changes_hands() && unsafe { raw::engine_held_can_go(Some(hands_of(self))) } != 0
    }

    /// What they are to have is in their hands, in place of what was.
    pub fn change_hands(&self) {
        let player = self.this;
        // SAFETY: as above; the clips forget what is put away.
        unsafe {
            let held = hands_of(self);
            raw::engine_held_deactivate(Some(held), FOR_ANOTHER);
            raw::engine_forget_active_object(player.animation().cast(), player.held_item());
            player.set_held_item(player.pending_item());
            if player.held_item().is_some() {
                raw::engine_held_set_user(player.held_item(), Some(player));
                raw::engine_held_initialize(player.held_item());
                raw::engine_held_activate(player.held_item(), FOR_ANOTHER);
                raw::engine_held_update(player.held_item());
            }
        }
    }

    /// Whoever may not have in the hands what they have takes a gun; without one, they put down what they carry.
    pub fn hold_what_they_may(&self, now: GameTime) {
        let player = self.this;
        // SAFETY: as above; what is in a slot of theirs is alive, and in a gun's it is one.
        unsafe {
            let may = |held| raw::engine_held_can_stay(Some(held), Some(player)) != 0;
            let Some(held) = player.held_item() else { return };
            if !self.alive() || may(held) {
                return;
            }
            let supplies = Supplies::of(player.inventory(), self.thread());
            match GUNS.map(slot_of).into_iter().find(|&slot| supplies.item(slot).is_some_and(|gun| may(gun.active_object()))) {
                Some(slot) => {
                    supplies.press(slot, true, now);
                }
                None if player.inventory().is_some_and(|inventory| inventory.carried().is_some()) => supplies.put_down(),
                None => {}
            }
        }
    }

    /// Whether the match has been at that time of theirs before: it plays it again.
    pub(super) fn has_been_at(&self, time: u32) -> bool {
        // SAFETY: a live player's match.
        unsafe { self.this.world_core().is_some_and(|core| time <= read(core.maximum_time())) }
    }
}
