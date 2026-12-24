//! Booby traps in the game's memory, for patch 499 (traps): a set of them is an item of its layer's inventory, and has them
//! all from its making on. All of it goes on on the match's own thread. How one looks and sounds is its own class's, which
//! calls what is here.

use core::ffi::c_void;

use engine_math::{GameTime, Vec3};
use game_core::hit::HitKind;
use game_core::trap::{self as rule, Disarming, Ground, Lives, Needs, State, Stay, disarming, laid_next, left};

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::gun::stack;
use super::hook::Thread;
use super::input::ActionMask;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::questions::RayHit;
use super::saving::{self, Saving};
use super::ticks::{self, TickList};
use super::world::{floats, read, write_floats};
use super::{inventory, technical};
use crate::frame::GameMatrix;
use crate::raw::{self, image, site};

/// What the ray of who lays one is of the physics world, and what it meets.
const LOOKS: [u32; 2] = [0x404, 0x202];
/// What of the physics world no trap stands on: a thing of this group.
const NO_GROUND: u16 = 0x200;
/// What a trap that is laid is there, and what may not be where it is.
const LAID: [u32; 2] = [0x414, 0x20A];
/// How far off the ground a place for it is looked for, m, towards who lays it.
const OFF_GROUND: f32 = 0.005;
/// A set's kind of hit that disarms its traps when none does.
const NO_HIT: u32 = 8;
/// A material's id that says nothing.
const NO_MATERIAL: u16 = u16::MAX;

/// One of a set's traps.
#[derive(Clone, Copy)]
struct Trap<'t> {
    raw: raw::BoobyTrapCore,
    thread: &'t Thread,
}

impl<'t> Trap<'t> {
    /// # Safety
    /// `raw` is one of the traps of a set that is in a player's inventory, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::BoobyTrapCore>, thread: &'t Thread) -> Self {
        Trap { raw: raw.expect("trap: which"), thread }
    }

    fn set(self) -> Set<'t> {
        // SAFETY: `of`'s contract.
        unsafe { Set::of(self.raw.set(), self.thread) }
    }

    fn world(self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.world().expect("trap: a world") }
    }

    fn physics(self) -> raw::BulletPhysicsWorld {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.physics().expect("trap: a physics world") }
    }

    fn state(self) -> State {
        // SAFETY: `of`'s contract.
        State::parse(unsafe { read(self.raw.state()) }).expect("trap: a state")
    }

    fn is_explosive(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.raw.explosive()) != 0 }
    }

    /// When it does something by itself, if it does.
    fn acts(self) -> Option<GameTime> {
        // SAFETY: `of`'s contract.
        Some(GameTime(unsafe { read(self.raw.action_time()) })).filter(|&time| time != GameTime::NEVER)
    }

    fn act_at(self, time: Option<GameTime>) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.action_time().write(time.unwrap_or(GameTime::NEVER).0) };
    }

    fn sensor(self) -> *mut c_void {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.sensor() }.address() as usize as *mut c_void
    }

    /// It is in the way: who steps into it, who disarms it and, unless no hit does that, what is shot meets it.
    fn enter(self) {
        let physics = self.physics();
        // SAFETY: `of`'s contract; one that is not armed is in no physics world.
        unsafe {
            raw::engine_sensor_insert(self.sensor(), physics.address() as usize as *mut c_void);
            raw::engine_usable_insert(Some(self.raw.usable()), Some(physics));
            if self.set().is_hittable() {
                let body = self.raw.body().expect("trap: a body");
                self.raw.set_lies_in(Some(physics));
                body.owner().write(self.raw.address());
                let (group, mask) = (read(self.raw.group()), read(self.raw.mask()));
                raw::engine_physics_add_body(Some(physics), Some(body), group.into(), mask.into());
            }
        }
    }

    /// It is not any more. What lies on it wakes, unless a world is loaded.
    fn leave(self, wakes: bool) {
        // SAFETY: `of`'s contract; an armed one is in its physics world.
        unsafe {
            raw::engine_usable_remove(Some(self.raw.usable()));
            raw::engine_sensor_remove(self.sensor());
            if self.set().is_hittable() {
                raw::engine_physics_remove_body(self.raw.lies_in(), self.raw.body(), wakes.into());
                self.raw.set_lies_in(None);
            }
        }
    }

    /// It is something else from now on: an armed one lets go who disarms it.
    fn turn(self, to: State) {
        // SAFETY: `of`'s contract; its users are live players', and each that ends its use is none of them any more.
        unsafe {
            let usable = self.raw.usable();
            if self.state() == State::Armed {
                while usable.first_user().is_some() {
                    raw::engine_use_ends(Some(usable), usable.last_user());
                }
                self.leave(true);
            }
            let (becomes, ms) = match self.set().lives().of(to) {
                Stay::Ever => (to, 0),
                Stay::For(ms) => (to, ms),
                Stay::Not => (State::Gone, 0),
            };
            if to != State::Gone {
                self.raw.state_timer().write(ms);
            }
            if becomes == State::Gone {
                ticks::leave(self.world(), self.raw.node());
                self.act_at(None);
            }
            self.raw.state().write(becomes as u32);
        }
    }

    /// A shot one of a skilled owner's is armed again.
    fn rearm(self) {
        self.turn(State::Armed);
        self.enter();
    }

    fn put(self, place: &GameMatrix) {
        // SAFETY: `of`'s contract; the first shapes of what it is in the way with are its own.
        unsafe {
            write_floats(self.raw.transform(), *place);
            if self.state() != State::Armed {
                return;
            }
            for shapes in [self.raw.sensor().geometries(), self.raw.usable().geometries()] {
                let shape = shapes.expect("trap: a shape").at(0).geometry();
                raw::engine_geometry_set_transform(shape, place.as_ptr());
            }
            if self.set().is_hittable() {
                let body = self.raw.body();
                raw::engine_body_put(body, place.as_ptr());
                raw::engine_physics_update(Some(self.physics()), raw::engine_body_object(body));
            }
        }
    }

    /// A player lays it.
    fn lay(self, by: raw::Player, place: &GameMatrix) {
        // SAFETY: `of`'s contract; one of a set that is laid nowhere is in no list of its world's ticks.
        unsafe {
            ticks::join(self.world(), self.raw.node(), TickList::ItemsInUse);
            self.turn(State::Armed);
            self.enter();
            self.put(place);
            self.raw.laid_at().write(read(by.time()));
            self.raw.inflictor().set_instigator(Some(by.game_object()));
        }
    }

    /// A whole tick: what it does by itself, and what is left of its time in its state.
    fn tick(self, elapsed: u32, now: GameTime) {
        // SAFETY: `of`'s contract. How it goes off is its own class's.
        unsafe {
            if now.0 >= read(self.raw.action_time()) {
                self.act_at(None);
                if self.is_explosive() {
                    raw::engine_trap_explodes(Some(self.raw), now.0);
                } else if self.state() == State::Disarmed {
                    self.rearm();
                }
            }
            if self.state() == State::Gone {
                return;
            }
            match left(read(self.raw.state_timer()), elapsed) {
                Some(ms) => self.raw.state_timer().write(ms),
                None => self.turn(self.state().outlived()),
            }
            if self.state() == State::Armed {
                raw::engine_sensor_ask(Some(self.raw.sensor()), elapsed, now.0);
            }
        }
    }

    /// Players step into it at once.
    fn entered(self, who: impl Iterator<Item = raw::Player> + Clone, now: GameTime) {
        // SAFETY: `of`'s contract; who steps into it is live.
        unsafe {
            let at = |player: raw::Player| Vec3::from_array(floats(player.feet()));
            let place = Vec3::from_array(floats(self.raw.transform().add(12)));
            let victim = who.clone().nth(rule::nearest(place, who.map(at))).expect("trap: who steps into it");
            let owner = self.set().owner();
            if rule::spares(&self.set().kit(), team(victim) == team(owner)) {
                return;
            }
            self.turn(State::Fired);
            if !self.is_explosive() {
                self.hurt(victim, now);
            } else if self.acts().is_none() {
                self.act_at(Some(now.after(read(self.raw.delay()))));
            }
        }
    }

    fn hurt(self, victim: raw::Player, now: GameTime) {
        let set = self.set();
        // SAFETY: `of`'s contract; the victim is live, and a hit reads its part only while it is dealt.
        unsafe {
            let owner = set.owner();
            for hurts in set.hurts() {
                let mut part = raw::HitPartStorage::zeroed();
                part.handle().set_name(hurts.name());
                let (kind, damage) = (read(hurts.kind()), rule::damage(&set.kit(), read(hurts.damage())));
                raw::engine_player_hit(
                    Some(victim.hit_receiver()), now.0, Some(owner.owner()), Some(part.handle()), kind, damage,
                    read(hurts.pierce()), core::ptr::null::<c_void>(), Some(set.raw.item()),
                );
            }
            let (by, kit, of) = (read(owner.place()), read(owner.kit()), read(victim.place()));
            raw::engine_statistics_trap_hit(self.world().statistics(), now.0, by.into(), kit.into(), of.into());
        }
    }

    /// A bullet or a gun's stock hits it: one that explodes does, another is disarmed, for a while when its owner can that.
    fn shot(self, now: GameTime) {
        // SAFETY: `of`'s contract. How it goes off is its own class's.
        unsafe {
            if self.is_explosive() {
                return raw::engine_trap_explodes(Some(self.raw), now.0);
            }
            self.turn(State::Disarmed);
            if let Some(ms) = technical::skills(self.set().owner()).rearm_ms().filter(|_| self.state() == State::Disarmed) {
                self.raw.state_timer().write(0);
                self.act_at(Some(now.after(ms)));
            }
        }
    }

    /// Whether a hit of this kind disarms it: its set's, and a gun's stock whatever its set says.
    fn is_disarmed_by(self, kind: u32) -> bool {
        kind == self.set().disarming_hit() || HitKind::at(kind) == Some(HitKind::Blunt)
    }

    /// It goes off.
    fn explode(self, now: GameTime) {
        self.turn(State::Gone);
        // SAFETY: `of`'s contract; the room is ours.
        unsafe {
            let (mut room, base, kit) = (raw::SplashParametersStorage::zeroed(), self.raw.splash(), self.set().kit());
            let blast = room.handle();
            blast.set_inflictor(Some(self.raw.inflictor()));
            blast.bodies().cast::<[u32; 8]>().write(read(base.bodies().cast()));
            blast.kind().write(read(base.kind()));
            blast.radius().write(rule::blast(&kit, read(base.radius())));
            blast.min().write(rule::blast(&kit, read(base.min())));
            blast.max().write(rule::blast(&kit, read(base.max())));
            blast.pierce().write(read(base.pierce()));
            blast.stamina().write(read(base.stamina()));
            blast.stopping().write(read(base.stopping()));
            raw::engine_splash_hit(Some(blast), self.world().bullets(), self.raw.transform().add(12), now.0);
        }
    }

    /// Whether `asks` can disarm it: with free hands, and while nobody else does.
    fn can_be_disarmed(self, asks: raw::UsableUser) -> bool {
        // SAFETY: `of`'s contract; who asks is live, and so are its users.
        unsafe {
            let first = self.raw.usable().first_user();
            let is_free = first.is_none() || core::iter::successors(first, |user| user.next()).any(|user| user == asks);
            let player = asks.player().expect("trap: who asks");
            is_free && player.inventory().expect("trap: a player's inventory").carried().is_none()
        }
    }

    /// A tick of a player's disarming of it: whether it goes on.
    fn disarm(self, user: raw::UsableUser, now: GameTime) -> bool {
        // SAFETY: `of`'s contract; who disarms it is a live player.
        unsafe {
            let player = user.player().expect("trap: who disarms");
            if read(player.actions()) & ActionMask::USE.bits() == 0 {
                return false;
            }
            let set = self.set();
            let takes = technical::skills(player).disarm_ms(read(set.raw.defuse_time()));
            match disarming(now.elapsed(GameTime(read(user.started()))), takes) {
                Disarming::GoesOn(done) => user.progress().write(done),
                Disarming::Over if rule::is_rigged(&set.kit()) => self.turn(State::Fired),
                Disarming::Over if technical::takes_trophy(self.thread, player, set.owner()) => self.turn(State::Gone),
                Disarming::Over => self.turn(State::Disarmed),
            }
            true
        }
    }

    fn save(self, to: &Saving<'_>, writer: Option<raw::BufferWriter>) {
        let state = self.state();
        to.u8(c"m_trap_state", state as u8);
        if state == State::Gone {
            return;
        }
        // SAFETY: `of`'s contract; the writer is the world's that is saved.
        unsafe {
            to.time(c"m_action_time_in_ms", self.acts().unwrap_or(GameTime::NEVER));
            to.floats::<16>(c"m_transform", floats(self.raw.transform()));
            to.u32(c"m_state_timer", read(self.raw.state_timer()));
            to.u32(c"m_deploy_time_in_ms", read(self.raw.laid_at()));
            if state == State::Armed {
                raw::engine_usable_save(Some(self.raw.usable()), writer);
            }
        }
    }

    /// It is as a world has it. Who disarms it is known once all the players of that world are.
    fn load(self, saved: Saved, reader: Option<raw::BufferReader>) {
        let was = self.state();
        // SAFETY: `of`'s contract; the reader is the world's that is loaded.
        unsafe {
            self.raw.state().write(saved.state() as u32);
            match (was, saved.state()) {
                (State::Armed, State::Armed) => {}
                (State::Armed, _) => {
                    let usable = self.raw.usable();
                    usable.set_first_user(None);
                    usable.set_last_user(None);
                    usable.user_count().write(0);
                    self.leave(false);
                }
                (_, State::Armed) => self.enter(),
                _ => {}
            }
            if let Saved::Laid { acts, place, left, laid_at, .. } = saved {
                self.raw.action_time().write(acts.0);
                self.put(&place);
                self.raw.state_timer().write(left);
                self.raw.laid_at().write(laid_at.0);
            }
            if saved.state() == State::Armed {
                raw::engine_usable_load(Some(self.raw.usable()), reader);
            }
            match (was, saved) {
                (State::Gone, Saved::Laid { .. }) => ticks::join(self.world(), self.raw.node(), TickList::ItemsInUse),
                (State::Gone, Saved::InSet) | (_, Saved::Laid { .. }) => {}
                (_, Saved::InSet) => ticks::leave(self.world(), self.raw.node()),
            }
        }
    }
}

/// A trap in a saved world. Who disarms an armed one comes after it.
#[derive(Clone, Copy)]
enum Saved {
    InSet,
    Laid { state: State, acts: GameTime, place: GameMatrix, left: u32, laid_at: GameTime },
}

impl Saved {
    fn read(from: &mut Reader<'_>) -> Option<Saved> {
        let state = State::parse(from.u8()?.into())?;
        if state == State::Gone {
            return Some(Saved::InSet);
        }
        let acts = GameTime(from.u32()?);
        let mut place = [0.0; 16];
        for number in &mut place {
            *number = from.f32()?;
        }
        Some(Saved::Laid { state, acts, place, left: from.u32()?, laid_at: GameTime(from.u32()?) })
    }

    fn state(self) -> State {
        match self {
            Saved::InSet => State::Gone,
            Saved::Laid { state, .. } => state,
        }
    }
}

/// Where a trap of who looks somewhere would stand.
enum Spot {
    Free(GameMatrix),
    /// It cannot stand there.
    Not(GameMatrix),
}

/// A set of traps: an item.
#[derive(Clone, Copy)]
struct Set<'t> {
    raw: raw::BoobyTrapSet,
    thread: &'t Thread,
}

impl<'t> Set<'t> {
    /// # Safety
    /// `raw` is a set in a player's inventory, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::BoobyTrapSet>, thread: &'t Thread) -> Self {
        Set { raw: raw.expect("trap: of what set"), thread }
    }

    /// Whose it is.
    fn owner(self) -> raw::Player {
        // SAFETY: `of`'s contract; an inventory lives in its holder.
        unsafe {
            let inventory = self.raw.item().inventory();
            inventory.and_then(|inventory| inventory.holder()).expect("trap: whose set").player()
        }
    }

    fn kit(self) -> KitModifiers<'t> {
        // SAFETY: `of`'s contract.
        unsafe { KitModifiers::of_player(self.owner(), self.thread) }
    }

    fn lives(self) -> Lives {
        // SAFETY: `of`'s contract.
        unsafe {
            let [armed, fired, disarmed] = [self.raw.armed_life(), self.raw.fired_life(), self.raw.disarmed_life()].map(|ms| read(ms));
            Lives { armed, fired, disarmed }
        }
    }

    fn disarming_hit(self) -> u32 {
        // SAFETY: `of`'s contract.
        unsafe { read(self.raw.defuse_by_hit()) }
    }

    fn is_hittable(self) -> bool {
        self.disarming_hit() != NO_HIT
    }

    /// All it was made with.
    fn traps(self) -> impl Iterator<Item = Trap<'t>> + Clone {
        // SAFETY: `of`'s contract: a set's traps are made with it.
        let traps = unsafe { self.raw.traps().zip(self.raw.traps_end()) };
        let count = traps.and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
        // SAFETY: as above.
        (0..count).filter_map(move |index| unsafe { traps?.0.at(index).trap() }).map(move |raw| Trap { raw, thread: self.thread })
    }

    /// What one does to who steps into it.
    fn hurts(self) -> impl Iterator<Item = raw::TrapDamage> {
        // SAFETY: `of`'s contract: they are read with it.
        let hurts = unsafe { self.raw.hurts().zip(self.raw.hurts_end()) };
        let count = hurts.and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
        // SAFETY: as above.
        (0..count).filter_map(move |index| Some(unsafe { hurts?.0.at(index) }))
    }

    /// Where a trap of it would stand: on what its owner looks at, if there is room for it on the way there too.
    fn spot(self) -> Spot {
        // SAFETY: `of`'s contract; its owner has eyes.
        let eye: GameMatrix = unsafe { floats(self.owner().eye()) };
        let from = row(&eye, 3);
        match self.stands(&eye, row(&eye, 2)) {
            Spot::Free(place) => self.stands(&eye, row(&place, 3) - from),
            taken => taken,
        }
    }

    /// Where it would stand along a ray from the eye.
    fn stands(self, eye: &GameMatrix, ray: Vec3) -> Spot {
        let from = row(eye, 3);
        // SAFETY: `of`'s contract; the match's physics world and materials live with the set, and the rooms are ours.
        unsafe {
            let reach = read(self.raw.reach());
            let physics = self.raw.physics().expect("trap: a physics world");
            let mut room = RayHit::stored(None);
            let [group, mask] = LOOKS;
            let (start, along) = (from.to_array(), ray.to_array());
            let met = raw::engine_ray_test_of(
                Some(physics), Some(room.handle()), start.as_ptr(), along.as_ptr(), reach, group, mask, core::ptr::null(), 1,
            );
            let Some(met) = met.and_then(|met| RayHit::read(met)) else {
                return Spot::Not(standing(from + ray * reach, row(eye, 1), eye));
            };
            let normal = Vec3::from_array(met.normal);
            let place = standing(Vec3::from_array(met.point), normal, eye);
            if raw::engine_collision_group(met.object) & NO_GROUND != 0 {
                return Spot::Not(place);
            }
            let id = raw::engine_triangle_material(met.object, met.part, met.is_child.into());
            let material = self.material(id);
            let ground = Ground { normal, puts: read(material.puts()) != 0, sticks: read(material.sticks()) != 0 };
            if !self.needs().suit(&ground) {
                return Spot::Not(place);
            }
            let shape = self.traps().next().and_then(|trap| trap.raw.sensor().geometries()?.at(0).geometry()?.ghost()?.shape());
            let (mut above, mut free) = (place, [0.0; 16]);
            for (number, off) in above[12..15].iter_mut().zip((ray * -OFF_GROUND).to_array()) {
                *number += off;
            }
            let [group, mask] = LAID;
            let has_room = raw::engine_recover(Some(physics), shape, above.as_ptr(), free.as_mut_ptr(), group, mask);
            if has_room != 0 { Spot::Free(free) } else { Spot::Not(place) }
        }
    }

    fn needs(self) -> Needs {
        // SAFETY: `of`'s contract.
        unsafe {
            Needs { up: read(self.raw.least_up()), puts: read(self.raw.needs_puts()) != 0, sticks: read(self.raw.needs_sticks()) != 0 }
        }
    }

    fn material(self, id: u16) -> raw::GameMaterial {
        // SAFETY: `of`'s contract; the materials are the match's, a place for every id but `NO_MATERIAL`.
        unsafe {
            let all = self.raw.materials().expect("trap: the match's materials");
            let own = if id == NO_MATERIAL { None } else { all.materials().at(usize::from(id)).material() };
            own.or_else(|| all.default_material()).expect("trap: a material")
        }
    }

    /// The key it is on: when its owner lets it go, one of it is laid where they look, or one that lies somewhere is.
    fn press(self, pressed: bool) {
        // SAFETY: `of`'s contract.
        unsafe {
            let stack = stack(self.raw.item());
            if pressed || stack.left() == 0 {
                return;
            }
            let lies = self.traps().map(|trap| (trap.state(), GameTime(read(trap.raw.laid_at()))));
            let Some(trap) = laid_next(lies).and_then(|next| self.traps().nth(next)) else { return };
            let Spot::Free(place) = self.spot() else { return };
            if trap.state() != State::Gone {
                trap.turn(State::Gone);
            }
            trap.lay(self.owner(), &place);
            inventory::set_count(self.raw.item(), stack.left().wrapping_sub(1));
        }
    }

    /// All of them are of a world from now on: their places in the order of its ticks, and among what is saved.
    fn come_to(self, world: raw::CoreWorld) {
        // SAFETY: `of`'s contract; a set comes into a world once.
        unsafe {
            self.raw.item().set_world(Some(world));
            for Trap { raw, .. } in self.traps() {
                raw.set_world(Some(world));
                ticks::come(world, raw.node());
                saving::keep(world, raw.serializable());
            }
        }
    }
}

fn row(matrix: &GameMatrix, row: usize) -> Vec3 {
    Vec3::new(matrix[4 * row], matrix[4 * row + 1], matrix[4 * row + 2])
}

/// Where a trap is that stands at a point of the ground, turned with the eye of who lays it.
fn standing(at: Vec3, normal: Vec3, eye: &GameMatrix) -> GameMatrix {
    let [right, up, front] = rule::stands(normal, row(eye, 0), row(eye, 2));
    let mut place = [0.0; 16];
    for (row, axis) in [right, up, front, at].into_iter().enumerate() {
        place[4 * row..4 * row + 3].copy_from_slice(&axis.to_array());
    }
    place[15] = 1.0;
    place
}

/// # Safety
/// `player` is live, with their profile.
unsafe fn team(player: raw::Player) -> u32 {
    // SAFETY: the caller's.
    unsafe { read(player.profile().expect("trap: a player's profile").team()) }
}

/// # Safety
/// A site's contacts: who is in it is live while the call runs.
unsafe fn players(contacts: raw::TrapContacts) -> impl Iterator<Item = raw::Player> + Clone {
    // SAFETY: the caller's.
    let who = unsafe { contacts.begin().zip(contacts.end()) };
    let count = who.and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
    // SAFETY: the caller's; only players are of what a trap's sensor meets.
    (0..count).filter_map(move |index| unsafe {
        raw::engine_collision_owner(Some(who?.0.at(index).holder()?.object()?.owner()?))
    })
}

/// A step of the world.
pub fn tick(ctx: &mut Context<'_>) {
    use site::traps_ticks as at;
    // SAFETY: at tick's start ECX is a trap that is laid and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("trap: tick's arguments");
        if read(told.whole()) != 0 {
            Trap::of(at::trap(ctx), ctx.thread()).tick(read(told.elapsed()), GameTime(read(told.time())));
        }
    }
}

/// Who steps into one.
pub fn enter(ctx: &mut Context<'_>) {
    use site::traps_entered as at;
    // SAFETY: at on_enter's start ECX is a trap's sensor and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("trap: on_enter's arguments");
        let who = players(told.contacts().expect("trap: who steps into it"));
        Trap::of(at::sensor(ctx).map(|sensor| sensor.trap()), ctx.thread()).entered(who, GameTime(read(told.time())));
    }
}

pub fn lay(ctx: &mut Context<'_>) {
    use site::traps_laid as at;
    // SAFETY: at insert's start EAX is a trap, EDI who lays it and the place on the stack.
    unsafe {
        let place = floats(at::arguments(ctx).expect("trap: insert's arguments").place());
        Trap::of(at::trap(ctx), ctx.thread()).lay(at::player(ctx).expect("trap: who lays it"), &place);
    }
}

/// A tick of a disarming.
pub fn disarm(ctx: &mut Context<'_>) {
    use site::traps_use as at;
    // SAFETY: at use_execute's start ECX is a trap as what is used and the rest on the stack.
    let goes_on = unsafe {
        let told = at::arguments(ctx).expect("trap: use_execute's arguments");
        let trap = Trap::of(at::usable(ctx).map(|usable| usable.trap()), ctx.thread());
        let looks_at_it = told.found() == Some(trap.raw.usable());
        looks_at_it && trap.disarm(told.user().expect("trap: who disarms"), GameTime(read(told.time())))
    };
    ctx.set_reg(Reg::Eax, goes_on.into());
}

/// Whether who asks can disarm one.
pub fn can_use(ctx: &mut Context<'_>) {
    use site::traps_can_use as at;
    // SAFETY: at can_use's start ECX is a trap as what is used and who asks on the stack.
    let can = unsafe {
        let asks = at::arguments(ctx).and_then(|told| told.user()).expect("trap: can_use's argument");
        Trap::of(at::usable(ctx).map(|usable| usable.trap()), ctx.thread()).can_be_disarmed(asks)
    };
    ctx.set_reg(Reg::Eax, can.into());
}

/// The name of what the game tells them then.
pub fn use_info(ctx: &mut Context<'_>) {
    use site::traps_use_info as at;
    // SAFETY: as `can_use`.
    let can = unsafe {
        let asks = at::arguments(ctx).and_then(|told| told.user()).expect("trap: use_info's argument");
        Trap::of(at::usable(ctx).map(|usable| usable.trap()), ctx.thread()).can_be_disarmed(asks)
    };
    ctx.set_reg(Reg::Eax, if can { image::DEFUSE_TRAP_KEY } else { image::EMPTY_TEXT });
}

pub fn save(ctx: &mut Context<'_>) {
    use site::traps_save as at;
    // SAFETY: at serialize's start ECX is the part of a trap that is saved, and the writer on the stack.
    unsafe {
        let trap = Trap::of(at::saved(ctx).map(|part| part.trap()), ctx.thread());
        let writer = at::arguments(ctx).and_then(|told| told.writer());
        trap.save(&Saving::of(writer, c"booby_trap", ctx.thread()), writer);
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::traps_load as at;
    // SAFETY: as `save`, with the reader.
    unsafe {
        let trap = Trap::of(at::saved(ctx).map(|part| part.trap()), ctx.thread());
        let reader = at::arguments(ctx).and_then(|told| told.reader());
        let saved = RuleReader::from_raw(ctx.thread(), reader).parse(Saved::read).expect("trap: a saved one");
        trap.load(saved, reader);
    }
}

/// A world is loaded: who disarms one is known now.
pub fn resolve(ctx: &mut Context<'_>) {
    use site::traps_resolve as at;
    // SAFETY: as `save`, with the world, whose players are all loaded.
    unsafe {
        let trap = Trap::of(at::saved(ctx).map(|part| part.trap()), ctx.thread());
        if trap.state() == State::Armed {
            let world = at::arguments(ctx).and_then(|told| told.world());
            raw::engine_usable_resolve(Some(trap.raw.usable()), world);
        }
    }
}

/// A bullet or a gun's stock hits one.
pub fn hit(ctx: &mut Context<'_>) {
    use site::traps_hit as at;
    // SAFETY: at hit's start ECX is a trap and the rest on the stack.
    unsafe {
        let (trap, told) = (Trap::of(at::trap(ctx), ctx.thread()), at::frame(ctx).expect("trap: hit's arguments"));
        if trap.is_disarmed_by(read(told.kind())) {
            trap.shot(GameTime(read(told.now())));
        }
    }
}

/// Something else does: a blast.
pub fn strike(ctx: &mut Context<'_>) {
    use site::traps_struck as at;
    // SAFETY: as `hit`.
    unsafe {
        let trap = Trap::of(at::trap(ctx), ctx.thread());
        if trap.is_explosive() {
            raw::engine_trap_explodes(Some(trap.raw), read(at::arguments(ctx).expect("trap: when").time()));
        } else {
            trap.turn(State::Disarmed);
        }
    }
}

pub fn explode(ctx: &mut Context<'_>) {
    use site::traps_explode as at;
    // SAFETY: at explode's start ECX is a trap and the time on the stack.
    unsafe {
        let now = GameTime(read(at::arguments(ctx).expect("trap: when").time()));
        Trap::of(at::trap(ctx), ctx.thread()).explode(now);
    }
}

/// One is as it was made,
pub fn clear(ctx: &mut Context<'_>) {
    // SAFETY: at inventory_item_clear's start ECX is a trap.
    let trap = unsafe { Trap::of(site::traps_clear::trap(ctx), ctx.thread()) };
    if trap.state() != State::Gone {
        trap.turn(State::Gone);
    }
}

/// or all of a set.
pub fn clear_set(ctx: &mut Context<'_>) {
    // SAFETY: at inventory_item_clear's start ECX is a set.
    let set = unsafe { Set::of(site::traps_clear_set::set(ctx), ctx.thread()) };
    set.traps().filter(|trap| trap.state() != State::Gone).for_each(|trap| trap.turn(State::Gone));
}

pub fn press(ctx: &mut Context<'_>) {
    use site::traps_press as at;
    // SAFETY: at action's start ECX is a set and the rest on the stack.
    unsafe {
        let pressed = read(at::arguments(ctx).expect("trap: action's arguments").pressed()) != 0;
        Set::of(at::set(ctx), ctx.thread()).press(pressed);
    }
}

pub fn come(ctx: &mut Context<'_>) {
    use site::traps_world as at;
    // SAFETY: at register_in_game_world's start ECX is a set and the world on the stack.
    unsafe {
        let world = at::arguments(ctx).and_then(|told| told.world()).expect("trap: which world");
        Set::of(at::set(ctx), ctx.thread()).come_to(world);
    }
}

/// Where one would stand, for who draws it there while the key is held.
pub fn show(ctx: &mut Context<'_>) {
    use site::traps_spot as at;
    // SAFETY: at get_visible_place_transform's start EDI is the place to write to and a set on the stack.
    let is_free = unsafe {
        let set = Set::of(at::arguments(ctx).and_then(|told| told.set()), ctx.thread());
        let (place, is_free) = match set.spot() {
            Spot::Free(place) => (place, true),
            Spot::Not(place) => (place, false),
        };
        write_floats(at::out(ctx).expect("trap: where to write a place").value(), place);
        is_free
    };
    ctx.set_reg(Reg::Eax, is_free.into());
}
