//! Grenades in the game's memory, for patch 498 (grenades): a set of them is an item of its thrower's inventory, and has them
//! all from its making on. All of it goes on on the match's own thread. How one looks and sounds is its own class's, which
//! calls what is here.

use core::ffi::CStr;

use engine_math::{GameTime, Vec3, trig};
use game_core::grenade::{Power, Steps, Touch, goes_off, thrown, touched};
use game_core::gun::Stack;
use technical_skills::smoke::Cloud;

use super::artefact_hunt::RuleReader;
use super::closest_points;
use super::context::{Context, Reg};
use super::gun::stack;
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::saving::{self, Saving};
use super::technical_smoke;
use super::ticks::{self, TickList};
use super::types::Tick;
use super::world::{floats, read, write_floats};
use super::{inventory, parse::Reader};
use crate::frame::{GameMatrix, flip, then, to_game, turned_about_x, turned_about_y};
use crate::raw::{self, image, site};

/// The bone a grenade lies in, and how: turned with the palm, and so far from the bone along its own three axes, m.
const PALM: &CStr = c"RightMiddle1";
const TURNED: [f32; 2] = [-core::f32::consts::FRAC_PI_2, core::f32::consts::PI];
const FROM_BONE: [f32; 3] = [0.02, 0.03, 0.05];

/// What of the physics world a flying one is, and what it meets.
const FLYING: u32 = 0x818;
const MEETS: u32 = 8;

/// The slot an inventory has no grenade ready in.
const NO_SLOT: u32 = 23;

/// What a saved one says of itself, a bit each.
const FLIES: u8 = 1;
const ARMED: u8 = 2;
const SPENT: u8 = 4;

/// One of a set's grenades.
#[derive(Clone, Copy)]
struct Grenade<'t> {
    raw: raw::GrenadeCore,
    thread: &'t Thread,
}

/// The physics world one flies in, and its body there.
struct Flight {
    world: raw::BulletPhysicsWorld,
    body: raw::BtDynamicRigidBody,
}

impl Flight {
    fn object(&self) -> raw::BtRigidBody {
        // SAFETY: a grenade's body is made with it, and with its Bullet body.
        unsafe { self.body.bullet().expect("grenade: a body") }
    }

    fn place(&self) -> GameMatrix {
        // SAFETY: as `object`.
        to_game(&unsafe { closest_points::transform(self.object().object().transform()) })
    }

    fn put(&self, place: &GameMatrix) {
        // SAFETY: as `object`; it is in its world.
        unsafe {
            raw::engine_body_set_transform(Some(self.body), place.as_ptr());
            raw::engine_physics_update(Some(self.world), raw::engine_body_object(Some(self.body)));
        }
    }

    /// How fast it goes, and how fast it turns.
    fn speeds(&self) -> [[f32; 3]; 2] {
        // SAFETY: as `object`.
        unsafe { [floats(self.object().linear()), floats(self.object().angular())].map(flip) }
    }

    fn set_speeds(&self, [goes, turns]: [[f32; 3]; 2]) {
        let body = self.body.address() as usize as *mut _;
        // SAFETY: as `object`.
        unsafe {
            raw::engine_body_set_linear_velocity(goes.as_ptr(), body);
            raw::engine_body_set_angular_velocity(turns.as_ptr(), body);
        }
    }
}

impl<'t> Grenade<'t> {
    /// # Safety
    /// `raw` is one of the grenades of a set that is in a player's inventory, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::GrenadeCore>, thread: &'t Thread) -> Self {
        Grenade { raw: raw.expect("grenade: which"), thread }
    }

    fn set(self) -> Set<'t> {
        // SAFETY: `of`'s contract.
        unsafe { Set::of(self.raw.stack(), self.thread) }
    }

    fn world(self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.world().expect("grenade: a world") }
    }

    /// When it goes off, once its pin is out.
    fn ends(self) -> Option<GameTime> {
        // SAFETY: `of`'s contract.
        Some(GameTime(unsafe { read(self.raw.explode_time()) })).filter(|&time| time != GameTime::NEVER)
    }

    fn flight(self) -> Option<Flight> {
        // SAFETY: `of`'s contract; while it flies its physics world is its world's.
        unsafe {
            let world = self.raw.flies_in()?;
            Some(Flight { world, body: self.raw.body().expect("grenade: a body") })
        }
    }

    fn is_spent(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.raw.spent()) != 0 }
    }

    /// Its pin goes out, or a loaded world has it out.
    fn arm(self, ends: GameTime, id: u32, thrower: Option<raw::HitInstigator>) {
        // SAFETY: `of`'s contract; one whose pin is in is not in a list of its world's ticks.
        unsafe {
            self.raw.explode_time().write(ends.0);
            self.raw.inflictor().id().write(id);
            self.raw.inflictor().set_instigator(thrower);
            self.raw.spent().write(0);
            self.raw.may_go_off_early().write(1);
            ticks::join(self.world(), self.raw.fuse_node(), TickList::ItemsInUse);
        }
    }

    /// Its place and, a moment later, what its fuse says.
    fn tick(self, elapsed: u32, now: GameTime) {
        let place = match self.flight() {
            Some(flight) => flight.place(),
            None => self.set().hand(),
        };
        // SAFETY: `of`'s contract; what it does then is its own class's.
        unsafe {
            write_floats(self.raw.transform(), place);
            write_floats(self.raw.shown_at(), place);
            if read(self.raw.explode_time()) == now.0 {
                raw::engine_grenade_goes_off(Some(self.raw), elapsed);
            } else {
                raw::engine_grenade_goes_on(Some(self.raw), elapsed, now.0);
            }
        }
    }

    /// It touches something. One that a touch sets off goes off at the world's next step.
    fn touch(self) {
        // SAFETY: `of`'s contract; the node is in at most the one list it is put into here.
        unsafe {
            if read(self.raw.may_go_off_early()) == 0 || read(self.raw.touch_sets_off()) == 0 {
                return;
            }
            let left = GameTime(read(self.raw.explode_time())).elapsed(GameTime(read(self.set().thrower().time())));
            match touched(left, read(self.raw.touch_within())) {
                Touch::Duds => self.raw.may_go_off_early().write(0),
                Touch::SetsOff if read(self.raw.touch_node().list()) == u8::MAX => {
                    ticks::join(self.world(), self.raw.touch_node(), TickList::Touched);
                }
                Touch::SetsOff => {}
            }
        }
    }

    fn fly(self, from: *const f32, speed: *const f32) {
        // SAFETY: `of`'s contract; the caller's two are a place and a speed, and one that lies in a hand is in no physics
        // world. The world keeps where who listens is told, which is the grenade's own.
        unsafe {
            let world = self.world().physics().expect("grenade: a physics world");
            let body = self.raw.body().expect("grenade: a body");
            self.raw.set_flies_in(Some(world));
            raw::engine_body_set_transform(Some(body), from);
            body.owner().write(self.raw.what_is_hit().address());
            raw::engine_physics_add_body(Some(world), Some(body), FLYING, MEETS);
            let at = body.address() as usize as *mut _;
            raw::engine_body_set_linear_velocity(speed, at);
            raw::engine_body_set_angular_velocity([0.0; 3].as_ptr(), at);
            let told = self.raw.told_of_touches();
            told.vtable().write(image::CONTACT_FUNCTION_VTABLE | 1);
            told.function().write(image::GRENADE_TOUCHES);
            told.adjust().write(0);
            told.object().write(self.raw.address());
            raw::engine_physics_subscribe_contact(Some(world), Some(body), Some(told));
        }
    }

    fn land(self) {
        let Some(Flight { world, body }) = self.flight() else { return };
        // SAFETY: `of`'s contract; one that flies is in that world, and listens to its touches.
        unsafe {
            raw::engine_physics_unsubscribe_contact(Some(world), Some(body), Some(self.raw.told_of_touches()));
            raw::engine_physics_remove_body(Some(world), Some(body), 1);
            self.raw.set_flies_in(None);
        }
    }

    fn save(self, to: &Saving<'_>) {
        let (ends, flight) = (self.ends(), self.flight());
        let bit = |bit: u8, says: bool| if says { bit } else { 0 };
        let state = bit(FLIES, flight.is_some()) | bit(ARMED, ends.is_some()) | bit(SPENT, self.is_spent());
        to.u8(c"current_state", state | technical_smoke::state_bit(self.raw));
        if let Some(ends) = ends {
            to.time(c"m_explode_time_ms", ends);
            // SAFETY: `of`'s contract.
            to.u32(c"m_id", unsafe { read(self.raw.inflictor().id()) });
        }
        technical_smoke::save(self.raw, to);
        if let Some(flight) = flight {
            // SAFETY: `of`'s contract.
            to.floats::<16>(c"m_transform", unsafe { floats(self.raw.transform()) });
            let [goes, turns] = flight.speeds();
            to.floats(c"linear_velocity", goes);
            to.floats(c"angular_velocity", turns);
        }
    }

    /// It is as a world has it. Its own class hears of what that changes.
    fn load(self, saved: &Saved) {
        // SAFETY: `of`'s contract; its thrower is whose inventory it is in.
        unsafe {
            self.raw.spent().write(saved.spent.into());
            let thrower = Some(self.set().thrower().game_object());
            match (saved.armed, self.ends()) {
                (Some(armed), Some(_)) => {
                    self.raw.explode_time().write(armed.ends.0);
                    self.raw.inflictor().id().write(armed.id);
                    self.raw.inflictor().set_instigator(thrower);
                }
                (Some(armed), None) => raw::engine_grenade_arms(Some(self.raw), armed.ends.0, armed.id, thrower, 1),
                (None, Some(_)) => raw::engine_grenade_disarms(Some(self.raw)),
                (None, None) => {}
            }
            technical_smoke::load(self.raw, saved.cloud);
            let Some(flying) = &saved.flies else {
                if self.flight().is_some() {
                    raw::engine_grenade_remove(Some(self.raw));
                }
                return;
            };
            write_floats(self.raw.transform(), flying.place);
            match self.flight() {
                Some(flight) => flight.put(&flying.place),
                None => raw::engine_grenade_throw(Some(self.raw), self.raw.transform(), flying.speeds[0].as_ptr()),
            }
        }
        if let (Some(flying), Some(flight)) = (&saved.flies, self.flight()) {
            flight.set_speeds(flying.speeds);
        }
    }
}

/// A grenade in a saved world.
struct Saved {
    spent: bool,
    armed: Option<Armed>,
    cloud: Option<Cloud>,
    flies: Option<Flying>,
}

#[derive(Clone, Copy)]
struct Armed {
    ends: GameTime,
    id: u32,
}

struct Flying {
    place: GameMatrix,
    speeds: [[f32; 3]; 2],
}

impl Saved {
    fn read(from: &mut Reader<'_>) -> Option<Saved> {
        let state = from.u8()?;
        let has = |bit| state & bit != 0;
        let armed = if has(ARMED) { Some(Armed { ends: GameTime(from.u32()?), id: from.u32()? }) } else { None };
        let cloud = technical_smoke::read_saved(state, from)?;
        let flies = if has(FLIES) {
            Some(Flying { place: numbers(from)?, speeds: [numbers(from)?, numbers(from)?] })
        } else {
            None
        };
        Some(Saved { spent: has(SPENT), armed, cloud, flies })
    }
}

fn numbers<const N: usize>(from: &mut Reader<'_>) -> Option<[f32; N]> {
    let mut all = [0.0; N];
    for one in &mut all {
        *one = from.f32()?;
    }
    Some(all)
}

/// A set of grenades: an item.
#[derive(Clone, Copy)]
pub(super) struct Set<'t> {
    raw: raw::GrenadeSet,
    thread: &'t Thread,
}

impl<'t> Set<'t> {
    /// # Safety
    /// `raw` is a set in a player's inventory, on the thread that ticks its world.
    pub(super) unsafe fn of(raw: Option<raw::GrenadeSet>, thread: &'t Thread) -> Self {
        Set { raw: raw.expect("grenade: of what set"), thread }
    }

    fn inventory(self) -> raw::Inventory {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.item().inventory().expect("grenade: whose set") }
    }

    fn thrower(self) -> raw::Player {
        // SAFETY: `of`'s contract; an inventory lives in its holder.
        unsafe { self.inventory().holder().expect("grenade: whose set").player() }
    }

    fn kit(self) -> KitModifiers<'t> {
        // SAFETY: `of`'s contract.
        unsafe { KitModifiers::of_player(self.thrower(), self.thread) }
    }

    fn world(self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.item().world().expect("grenade: a world") }
    }

    fn stack(self) -> Stack {
        // SAFETY: `of`'s contract.
        unsafe { stack(self.raw.item()) }
    }

    /// All it was made with.
    fn grenades(self) -> impl Iterator<Item = Grenade<'t>> {
        (0..=u8::MAX).map_while(move |index| self.grenade(index))
    }

    fn grenade(self, index: u8) -> Option<Grenade<'t>> {
        // SAFETY: `of`'s contract.
        unsafe { grenade(self.raw, index) }.map(|raw| Grenade { raw, thread: self.thread })
    }

    /// Which one is thrown next: the last of a stack, and the second of what does not stack.
    pub(super) fn next(self) -> u8 {
        let stack = self.stack();
        if stack.stacks { stack.count.wrapping_sub(1) as u8 } else { 1 }
    }

    /// The pin goes out of the next one, if the set has it: it goes off after its fuse, whoever has it then.
    pub(super) fn pull_pin(self, now: GameTime) -> Option<(u8, raw::GrenadeCore)> {
        let next = self.next();
        let Grenade { raw, .. } = self.grenade(next)?;
        let stack = self.stack();
        // SAFETY: `of`'s contract. What arms it is its own class's. A blast has an id as a bullet does.
        unsafe {
            inventory::set_count(self.raw.item(), stack.left().wrapping_sub(1));
            let world = self.world();
            let steps = Steps { first: read(world.tick_ms()), each: Tick::MS };
            let next_id = world.bullets().expect("grenade: a world's bullets").next_id();
            let id = read(next_id);
            next_id.write(id.wrapping_add(1));
            let ends = goes_off(now, read(self.raw.ttl()), steps);
            raw::engine_grenade_arms(Some(raw), ends.0, id, Some(self.thrower().game_object()), 0);
        }
        Some((next, raw))
    }

    /// One leaves the hand of who looks along `aim`, unless it went off in it.
    pub(super) fn launch(self, index: u8, hand: &GameMatrix, aim: Vec3) {
        let Some(grenade) = self.grenade(index) else { return };
        if grenade.is_spent() || grenade.flight().is_some() {
            return;
        }
        // SAFETY: `of`'s contract. How it flies is its own class's.
        unsafe {
            let speed = thrown(&self.kit(), aim, read(self.raw.throw_power())).to_array();
            raw::engine_grenade_throw(Some(grenade.raw), hand.as_ptr(), speed.as_ptr());
        }
    }

    /// Where the hand has one.
    pub(super) fn hand(self) -> GameMatrix {
        // SAFETY: `of`'s contract.
        unsafe { palm(self.thrower()) }
    }

    /// What a blast of one does, `by` whom.
    pub(super) fn blast(self, by: Option<raw::HitInflictor>) -> raw::SplashParametersStorage {
        let mut room = raw::SplashParametersStorage::zeroed();
        // SAFETY: `of`'s contract; the room is ours.
        unsafe {
            let (base, blast) = (self.raw.splash(), room.handle());
            let power = Power {
                radius: read(base.radius()),
                least: read(base.min()),
                most: read(base.max()),
                tires: read(base.stamina()),
                stops: read(base.stopping()),
            }
            .of(&self.kit());
            blast.set_inflictor(by);
            blast.bodies().cast::<[u32; 8]>().write(read(base.bodies().cast()));
            blast.kind().write(read(base.kind()));
            blast.radius().write(power.radius);
            blast.min().write(power.least);
            blast.max().write(power.most);
            blast.pierce().write(read(base.pierce()));
            blast.stamina().write(power.tires);
            blast.stopping().write(power.stops);
        }
        room
    }

    /// The key it is on. Its thrower has it ready in the hands while they hold the key.
    fn press(self, pressed: bool) {
        let stack = self.stack();
        // SAFETY: `of`'s contract.
        unsafe {
            let ready = pressed && stack.left() != 0;
            let slot = if ready { read(self.raw.item().inventory_slot()) } else { NO_SLOT };
            self.inventory().grenade_slot().write(slot);
        }
    }

    /// Who had it died: it is ready in no hand. What does not stack is worn by that.
    fn lose_holder(self) {
        // SAFETY: `of`'s contract.
        unsafe {
            if !self.stack().stacks {
                let item = self.raw.item();
                let (left, wear) = (read(item.condition()), read(item.wear_of_death()));
                item.condition().write(left - if wear > left { left } else { wear });
            }
            self.inventory().grenade_slot().write(NO_SLOT);
        }
    }

    /// Every one of them is as it was made.
    fn clear(self) {
        for grenade in self.grenades() {
            // SAFETY: `of`'s contract. What takes one back is its own class's.
            unsafe {
                if grenade.flight().is_some() {
                    raw::engine_grenade_remove(Some(grenade.raw));
                }
                if grenade.ends().is_some() {
                    raw::engine_grenade_disarms(Some(grenade.raw));
                }
                grenade.raw.spent().write(0);
            }
        }
    }

    /// All of them are of a world from now on: their places in the order of its ticks, and among what is saved.
    fn come_to(self, world: raw::CoreWorld) {
        // SAFETY: `of`'s contract; a set comes into a world once.
        unsafe {
            self.raw.item().set_world(Some(world));
            for Grenade { raw, .. } in self.grenades() {
                raw.set_world(Some(world));
                ticks::come(world, raw.fuse_node());
                ticks::come(world, raw.touch_node());
                saving::keep(world, raw.serializable());
            }
        }
    }
}

/// One of a set's grenades, if it has it.
///
/// # Safety
/// `set` is live.
pub(super) unsafe fn grenade(set: raw::GrenadeSet, index: u8) -> Option<raw::GrenadeCore> {
    // SAFETY: the caller's: a set's grenades are made with it.
    unsafe {
        let (first, index) = (set.grenades()?, usize::from(index));
        let count = set.grenades_end()?.index_from(first)?;
        (index < count).then(|| first.at(index).grenade()).flatten()
    }
}

/// Where a player's hand has a grenade.
///
/// # Safety
/// `player` is live, with a skeleton, on the thread that ticks them.
pub(super) unsafe fn palm(player: raw::Player) -> GameMatrix {
    let mut bone = [0.0; 16];
    // SAFETY: the caller's; the room is ours.
    let stands: GameMatrix = unsafe {
        raw::engine_player_bone(Some(player), bone.as_mut_ptr(), PALM.as_ptr().cast());
        floats(player.transform())
    };
    let [up, over] = TURNED.map(|angle| [trig::sine(angle), trig::cosine(angle)].map(|part| part as f32));
    let mut lies = then(&turned_about_y(over), &then(&turned_about_x(up), &bone));
    let [x, y, z] = FROM_BONE;
    for axis in 0..3 {
        lies[12 + axis] += lies[axis] * x + lies[8 + axis] * z + lies[4 + axis] * y;
    }
    then(&lies, &stands)
}

/// A tick of one whose pin is out.
pub fn tick(ctx: &mut Context<'_>) {
    use site::grenades_ticks as at;
    // SAFETY: at tick's start ECX is a grenade and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("grenade: tick's arguments");
        Grenade::of(at::grenade(ctx), ctx.thread()).tick(read(told.elapsed()), GameTime(read(told.time())));
    }
}

/// One that touched something goes off.
pub fn touch_is_over(ctx: &mut Context<'_>) {
    use site::grenades_touch_over as at;
    // SAFETY: as `tick`; it is in the list that calls it.
    unsafe {
        let grenade = Grenade::of(at::grenade(ctx), ctx.thread());
        ticks::leave(grenade.world(), grenade.raw.touch_node());
        // the game tells it the time here, where a fuse's end tells it how long the tick was
        raw::engine_grenade_goes_off(Some(grenade.raw), read(at::arguments(ctx).expect("grenade: when").time()));
    }
}

pub fn touch(ctx: &mut Context<'_>) {
    // SAFETY: at on_contact's start ECX is a grenade that flies.
    unsafe { Grenade::of(site::grenades_touches::grenade(ctx), ctx.thread()).touch() }
}

pub fn arm(ctx: &mut Context<'_>) {
    use site::grenades_arms as at;
    // SAFETY: as `tick`.
    unsafe {
        let told = at::arguments(ctx).expect("grenade: start_fuse's arguments");
        let grenade = Grenade::of(at::grenade(ctx), ctx.thread());
        grenade.arm(GameTime(read(told.ends())), read(told.id()), told.thrower());
    }
}

pub fn fly(ctx: &mut Context<'_>) {
    use site::grenades_flies as at;
    // SAFETY: as `tick`; the two are a matrix and three numbers.
    unsafe {
        let told = at::arguments(ctx).expect("grenade: throw_grenade's arguments");
        Grenade::of(at::grenade(ctx), ctx.thread()).fly(told.place(), told.speed());
    }
}

pub fn land(ctx: &mut Context<'_>) {
    // SAFETY: at remove_from_physics' start ECX is a grenade.
    unsafe { Grenade::of(site::grenades_lands::grenade(ctx), ctx.thread()).land() }
}

pub fn save(ctx: &mut Context<'_>) {
    use site::grenades_save as at;
    // SAFETY: at serialize's start ECX is the part of a grenade that is saved, and the writer on the stack.
    unsafe {
        let grenade = at::saved(ctx).map(|part| part.grenade());
        let writer = at::arguments(ctx).and_then(|told| told.writer());
        Grenade::of(grenade, ctx.thread()).save(&Saving::of(writer, c"grenade", ctx.thread()));
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::grenades_load as at;
    // SAFETY: as `save`, with the reader.
    unsafe {
        let grenade = at::saved(ctx).map(|part| part.grenade());
        let reader = RuleReader::from_raw(ctx.thread(), at::arguments(ctx).and_then(|told| told.reader()));
        let saved = reader.parse(Saved::read).expect("grenade: a saved one");
        Grenade::of(grenade, ctx.thread()).load(&saved);
    }
}

pub fn press(ctx: &mut Context<'_>) {
    use site::grenades_press as at;
    // SAFETY: at action's start ECX is a set and the rest on the stack.
    unsafe {
        let pressed = read(at::arguments(ctx).expect("grenade: action's arguments").pressed()) != 0;
        Set::of(at::set(ctx), ctx.thread()).press(pressed);
    }
}

pub fn lose_holder(ctx: &mut Context<'_>) {
    // SAFETY: at on_holder_death's start ECX is a set.
    unsafe { Set::of(site::grenades_holder_died::set(ctx), ctx.thread()).lose_holder() }
}

pub fn clear(ctx: &mut Context<'_>) {
    // SAFETY: at inventory_item_clear's start ECX is a set.
    unsafe { Set::of(site::grenades_clear::set(ctx), ctx.thread()).clear() }
}

pub fn come(ctx: &mut Context<'_>) {
    use site::grenades_world as at;
    // SAFETY: at register_in_game_world's start ECX is a set and the world on the stack.
    unsafe {
        let world = at::arguments(ctx).and_then(|told| told.world()).expect("grenade: which world");
        Set::of(at::set(ctx), ctx.thread()).come_to(world);
    }
}

/// Where the hand has one, for who draws it there.
pub fn hold(ctx: &mut Context<'_>) {
    use site::grenades_held as at;
    // SAFETY: at hand_transform's start EAX is a set and the place to write to on the stack, which is the answer.
    let answer = unsafe {
        let out = at::arguments(ctx).expect("grenade: hand_transform's arguments").out();
        write_floats(out, Set::of(at::set(ctx), ctx.thread()).hand());
        out as usize as u32
    };
    ctx.set_reg(Reg::Eax, answer);
}

/// One goes off: whom it hurts.
pub fn explode(ctx: &mut Context<'_>) {
    use site::grenades_blast as at;
    // SAFETY: at splash_damage's start EAX is a set and the grenade and its place on the stack.
    unsafe {
        let set = Set::of(at::set(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("grenade: splash_damage's arguments");
        let mut blast = set.blast(told.inflictor());
        let (middle, now) = (told.place().add(12), read(set.thrower().time()));
        raw::engine_splash_hit(Some(blast.handle()), set.world().bullets(), middle, now);
    }
}
