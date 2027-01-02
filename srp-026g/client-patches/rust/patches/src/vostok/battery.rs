//! A battery in the game's memory, for patch 515 (battery): it lies in the physics world or in a container, somebody takes
//! it, carries it, strikes with it and puts it away or lets it fall. All of it goes on on the match's own thread. How one
//! looks and sounds is its own class's, which calls what is here; the rule is game-core's.

use core::ffi::CStr;
use core::iter::successors;

use engine_math::{GameTime, Vec3, trig};
use game_core::battery::{Action, BOTTOM, Carrier, Hands, Kind, Lying, THROWN, is_near, lying};
use physics::motion::Motion;

use super::arms_race::RuleAddress;
use super::artefact_hunt::RuleReader;
use super::batteries::Batteries;
use super::battery_container::Container;
use super::battery_hit::Striker;
use super::context::{Context, Reg};
use super::gun::broken_arms;
use super::hearing::{self, CLIP_OVER, Hearer};
use super::hook::Thread;
use super::loose::Loose;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::posture::Moves;
use super::reload::AnimationEvent;
use super::saving::Saving;
use super::ticks::{self, TickList};
use super::usables::Usable;
use super::world::{floats, read, write_floats};
use super::world_event;
use crate::frame::{GameMatrix, flip, moved, then_whole, to_physics, turned_about_y};
use crate::raw::{self, image, site};

/// The bone of a carrier that a battery hangs on, and where the hands' clips have it from there.
const HANDS: &CStr = c"Weapon";
const FROM_HANDS: &CStr = c"offset";

/// What of the physics world a lying one is, and what it meets.
const LIES: u32 = 0xA18;
const MEETS: u32 = 0x418;
/// How a body rests in Bullet: it is asleep.
const ASLEEP: u32 = 2;

const IDENTITY: GameMatrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// It waits for no clip.
const NO_CLIP: u8 = 0xFF;
/// Nobody has it, it is in no container.
const NOWHERE: u8 = 0xFF;

/// The rule's event of a container's batteries, as the game counts a rule's events.
const CONTAINER_CHANGED: u32 = 2;
/// The world's event of a battery.

/// What somebody did with a battery, as the world's events and the statistics have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deed {
    PutIn = 0,
    TakenOut = 1,
    PickedUp = 2,
    LetFall = 3,
    /// Only the statistics count it.
    Seen = 4,
}

#[derive(Clone, Copy)]
pub struct Battery<'t> {
    raw: raw::VictoryItemCore,
    thread: &'t Thread,
}

impl<'t> Battery<'t> {
    /// # Safety
    /// `raw` is a battery of a match, on the thread that ticks its world. Who carries it lives as long as they do.
    pub(super) unsafe fn of(raw: Option<raw::VictoryItemCore>, thread: &'t Thread) -> Self {
        Battery { raw: raw.expect("battery: which"), thread }
    }

    pub(crate) fn thread(&self) -> &'t Thread {
        self.thread
    }

    pub(crate) fn is_of(&self, rule: RuleAddress) -> bool {
        self.rule().address() == rule.0
    }

    /// With what is seen of it.
    pub(crate) fn leaves_the_world(&self) {
        // SAFETY: `of`'s contract.
        unsafe { raw::engine_battery_remove(Some(self.raw)) };
    }

    fn rule(&self) -> raw::GatherVictoryItemsRuleCore {
        // SAFETY: `of`'s contract; a battery is made for a rule.
        unsafe { self.raw.rule() }.expect("battery: whose")
    }

    fn core(&self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.core() }.expect("battery: its world")
    }

    fn user(&self) -> Option<raw::Player> {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.user() }
    }

    fn carrier(&self) -> raw::Player {
        self.user().expect("battery: who has it")
    }

    fn container(&self) -> Option<Container> {
        // SAFETY: `of`'s contract: a container is of the same match.
        unsafe { self.raw.container().map(|its| Container::of(its)) }
    }

    fn usable(&self) -> Usable {
        // SAFETY: `of`'s contract.
        unsafe { Usable::of(self.raw.usable()) }
    }

    fn loose(&self) -> Loose {
        // SAFETY: `of`'s contract; its physics world is the match's.
        unsafe { Loose::of(self.raw.body(), self.raw.physics().expect("battery: a physics world")) }
    }

    fn lies(&self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.raw.inserted()) != 0 }
    }

    /// From its own origin to its body's middle.
    fn middle(&self) -> [f32; 3] {
        // SAFETY: `of`'s contract.
        unsafe { floats(self.raw.middle()) }
    }

    fn body_at(&self) -> GameMatrix {
        // SAFETY: `of`'s contract.
        unsafe { floats(self.raw.transform()) }
    }

    /// Where it is: where its carrier or its container is, else where its body lies.
    fn place(&self) -> GameMatrix {
        if let Some(user) = self.user() {
            // SAFETY: `of`'s contract.
            return unsafe { floats(user.transform()) };
        }
        match self.container() {
            Some(container) => container.usable().place(),
            None => then_whole(&moved(self.middle().map(|part| -part)), &self.body_at()),
        }
    }

    fn stand(&self, place: &GameMatrix) {
        // SAFETY: `of`'s contract.
        unsafe {
            write_floats(self.raw.transform(), *place);
            write_floats(self.raw.drawn_at(), *place);
        }
        if self.lies() {
            self.shape_follows();
            self.loose().stand(place);
        }
    }

    /// What somebody looks at when they take it is where its body is.
    fn shape_follows(&self) {
        // SAFETY: `of`'s contract.
        unsafe {
            let shape = self.raw.usable().geometries().expect("battery: a shape").at(0).geometry();
            raw::engine_geometry_set_transform(shape, self.raw.transform());
        }
    }

    /// It comes into the physics world, its body at `place`.
    fn enter(&self, place: &GameMatrix) {
        self.stand(place);
        // SAFETY: `of`'s contract.
        self.usable().enter(unsafe { self.raw.physics() }.expect("battery: a physics world"));
        self.shape_follows();
        self.body_enters();
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.inserted().write(1);
            let safe = self.user().map_or(*place, |user| floats(user.transform()));
            write_floats(self.raw.safe_place(), then_whole(&moved(self.middle()), &safe));
        }
    }

    fn leave(&self) {
        if !self.lies() {
            return;
        }
        self.usable().leave();
        self.body_leaves();
        // SAFETY: `of`'s contract.
        unsafe {
            if let Some(user) = self.user() {
                raw::engine_event_clear(Some(user.when_moved()));
            }
            self.raw.inserted().write(0);
        }
    }

    /// Its body lies there, at rest, and every tick asks it where it is.
    fn body_enters(&self) {
        let loose = self.loose();
        // SAFETY: `of`'s contract; it is in no world: it comes in once, and out before it comes in again.
        unsafe {
            loose.enter(self.raw.what_is_hit(), &self.body_at(), LIES, MEETS);
            loose.set_speeds([[0.0; 3]; 2]);
            loose.object().object().slow_for().write(0.0);
            ticks::join(self.core(), self.raw.ticked(), TickList::ItemsInUse);
        }
    }

    fn body_leaves(&self) {
        // SAFETY: `of`'s contract; it is in its world and in the list it joined.
        unsafe {
            self.loose().leave();
            ticks::leave(self.core(), self.raw.ticked());
        }
    }

    /// A step of the world while it lies in it. One that fell out of the map is back where it was put, asleep.
    fn follow_body(&self) {
        if !self.lies() {
            return;
        }
        let loose = self.loose();
        let place = loose.place();
        // SAFETY: `of`'s contract.
        unsafe {
            write_floats(self.raw.transform(), place);
            write_floats(self.raw.drawn_at(), place);
        }
        loose.update();
        self.shape_follows();
        if BOTTOM > place[13] {
            // SAFETY: `of`'s contract.
            self.stand(&unsafe { floats(self.raw.safe_place()) });
            self.body_leaves();
            self.body_enters();
            // SAFETY: as above.
            unsafe { loose.object().object().activation().write(ASLEEP) };
        }
    }

    /// It lies where its carrier let it go, and falls: at once if they are dead, else when they have moved, out of their way.
    fn drop(&self) {
        let place = then_whole(&moved(self.middle()), &self.body_at());
        // SAFETY: `of`'s contract. The game copies nothing of the event: its words are plain, and it is cleared before the
        // battery leaves the world.
        unsafe {
            raw::engine_battery_insert(Some(self.raw), place.as_ptr());
            match self.user().filter(|user| read(user.alive()) != 0) {
                Some(user) => {
                    let event = user.when_moved();
                    raw::engine_event_clear(Some(event));
                    event.function().write(image::BATTERY_FALLS);
                    event.adjust().write(0);
                    event.object().write(self.raw.address());
                    event.target().write(image::BATTERY_FUNCTOR | 1);
                }
                None => self.fall(),
            }
        }
    }

    /// As fast as it left the hands, ten times.
    fn fall(&self) {
        self.body_leaves();
        self.body_enters();
        // SAFETY: `of`'s contract.
        let [goes, turns] = unsafe { [floats::<3>(self.raw.goes()), floats(self.raw.turns())] };
        self.loose().push([goes.map(|part| part * THROWN), turns]);
    }

    /// A player sees it: their team's hud shows it.
    fn found_by(&self, player: raw::Player) {
        // SAFETY: `of`'s contract; a live player of the match has a profile.
        unsafe {
            let first_team = read(player.profile().expect("battery: a player's profile").team()) == 0;
            let shown = self.raw.shown_to();
            shown.write(read(shown) | if first_team { 1 } else { 2 });
        }
        self.count(player, Deed::Seen);
    }

    fn count(&self, player: raw::Player, deed: Deed) {
        // SAFETY: `of`'s contract; the rule's world is there as long as it.
        unsafe {
            let core = self.rule().core().expect("battery: its rule's world");
            if let Some(statistics) = core.statistics() {
                let (place, kit) = (read(player.place()), read(player.kit()));
                raw::engine_statistics_battery(Some(statistics), place.into(), kit.into(), deed as u32,
                                               Some(self.raw.item()));
            }
        }
    }

    fn carried_by(&self, player: raw::Player, carried: bool) {
        // SAFETY: `of`'s contract; a player who has a battery has an inventory.
        unsafe { player.inventory().expect("battery: its carrier's inventory").set_carried(carried.then_some(self.raw)) };
    }

    /// Whether it has something to do with what slows its carrier.
    fn kit_of(&self, player: raw::Player) -> KitModifiers<'t> {
        // SAFETY: `of`'s contract.
        unsafe { KitModifiers::of_player(player, self.thread) }
    }

    /// The world tells of what `user` does with it: when it is done, `what` it was.
    fn told(&self, user: raw::Player, what: impl FnOnce() -> Deed) {
        let deed = what();
        // SAFETY: `of`'s contract.
        unsafe {
            let core = self.rule().core().expect("battery: its rule's world");
            world_event::file(core, GameTime(read(user.time())), world_event::Kind::VictoryItemUser, |event| {
                event.carrier().write(read(user.place()));
                event.deed().write(deed as u8);
            });
            self.count(user, deed);
        }
    }

    /// Its rule hears that a container has one more, or one less.
    fn container_changed(&self, container: &Container, taken_out: bool, now: u32) {
        let mut room = raw::BatteryMovedEventStorage::zeroed();
        // SAFETY: `of`'s contract; the rule reads the event before it returns.
        unsafe {
            let event = room.handle();
            event.team().write(container.team());
            event.taken_out().write(taken_out.into());
            raw::engine_rule_told(Some(self.rule()), CONTAINER_CHANGED, Some(event), now);
        }
    }

    /// Its carrier takes it, out of a container or from where it lies.
    fn taken(&self) {
        let user = self.carrier();
        self.told(user, || {
            // SAFETY: `of`'s contract.
            let now = unsafe { read(user.time()) };
            let deed = match self.container() {
                Some(container) => {
                    container.lose(self.raw);
                    self.carried_by(user, true);
                    // SAFETY: as above.
                    unsafe { raw::engine_battery_taken_out(Some(self.raw)) };
                    self.container_changed(&container, true, now);
                    Deed::TakenOut
                }
                None => {
                    // SAFETY: as above.
                    unsafe { raw::engine_battery_picked_up(Some(self.raw)) };
                    Deed::PickedUp
                }
            };
            // SAFETY: as above; its machine and its clips are made with it.
            unsafe {
                self.raw.shown_to().write(0);
                self.found_by(user);
                self.turn_to(Action::Take);
                raw::engine_clips_start(self.raw.user_animations(), now);
                self.kit_of(user).link(self.raw.burden());
            }
            deed
        });
    }

    fn picked_up(&self) {
        self.usable().end_all();
        self.leaves_the_world();
        self.carried_by(self.carrier(), true);
    }

    /// It is out of the hands; `for_good` if it is not only what they hold that is put together again.
    fn let_go(&self, flag: u32) {
        // SAFETY: `of`'s contract.
        unsafe {
            write_floats(self.raw.goes(), [0.0; 3]);
            write_floats(self.raw.turns(), [0.0; 3]);
        }
        if let Some(now) = self.now() {
            now.end();
            // SAFETY: as above.
            unsafe { self.raw.set_machine_current(None) };
        }
        // SAFETY: as above; its clips are made with it.
        unsafe { raw::engine_clips_stop(self.raw.user_animations(), flag) };
        if flag as u8 == 0 {
            return;
        }
        let user = self.carrier();
        self.carried_by(user, false);
        self.told(user, || {
            // SAFETY: as above.
            let (at, now) = unsafe { (read(user.use_user().object()), read(user.time())) };
            let deed = match self.container().filter(|container| container.address() == at) {
                Some(container) => {
                    container.gain(self.raw);
                    // SAFETY: as above.
                    unsafe { self.raw.shown_to().write(0) };
                    self.container_changed(&container, false, now);
                    Deed::PutIn
                }
                None => {
                    // SAFETY: as above.
                    unsafe {
                        self.raw.set_container(None);
                        raw::engine_battery_drop(Some(self.raw));
                    }
                    crate::arms_race::battery_dropped(self);
                    // SAFETY: as above.
                    unsafe { self.raw.shown_to().write(0) };
                    self.found_by(user);
                    Deed::LetFall
                }
            };
            // SAFETY: as above: it was linked when they took it.
            self.kit_of(user).unlink(unsafe { self.raw.burden() });
            deed
        });
        // SAFETY: as above.
        unsafe { self.raw.set_user(None) };
    }

    fn states(&self) -> impl Iterator<Item = raw::BatteryState> + use<> {
        // SAFETY: `of`'s contract: they are linked when it is put together, and live as long as it.
        unsafe { successors(self.raw.machine_head(), |state| state.next()) }
    }

    /// What its carrier does with it now.
    fn now(&self) -> Option<Doing<'t>> {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.machine_current() }.map(|state| Doing::of(*self, state))
    }

    fn doing(&self) -> Doing<'t> {
        self.now().expect("battery: what is done with it")
    }

    /// What of the game's three things its carrier does now, and whether its clip is over: by what the state was made
    /// as (+20h; the states of a strike are made as carries, patch 143), without asking which of them all it is.
    fn kind(&self) -> (Kind, bool) {
        // SAFETY: `of`'s contract.
        unsafe {
            let state = self.raw.machine_current().expect("battery: what is done with it");
            let kind = match read(state.kind()) {
                1 => Kind::Take,
                2 => Kind::Put,
                3 => Kind::Carry,
                _ => panic!("battery: a state that is none of the three"),
            };
            (kind, read(state.ready()) != 0)
        }
    }

    fn state_of(&self, action: Action) -> raw::BatteryState {
        let index = Action::ALL.into_iter().position(|one| one == action);
        self.states().nth(index.expect("battery: one of all")).expect("battery: a state for each")
    }

    /// Its carrier does this from now on.
    fn turn_to(&self, action: Action) -> Doing<'t> {
        let state = self.state_of(action);
        // SAFETY: `of`'s contract: it is one of its own.
        unsafe { self.raw.set_machine_current(Some(state)) };
        let doing = Doing { battery: *self, state, action };
        doing.begin();
        doing
    }

    fn is_dead(&self) -> bool {
        // SAFETY: `of`'s contract.
        self.user().is_some_and(|user| unsafe { read(user.alive()) } == 0)
    }

    fn how_carrier_is(&self) -> Carrier {
        // SAFETY: `of`'s contract.
        unsafe {
            let user = self.carrier();
            Carrier {
                alive: !self.is_dead(),
                switches: user.held_item() != user.pending_item(),
                strikes: Striker::of(self.raw, self.thread).is_some_and(|striker| striker.strikes()),
            }
        }
    }

    /// A tick in somebody's hands.
    fn go_on(&self) {
        let mut now = self.doing();
        let over = now.is_over();
        // What its carrier is about is asked only of one that may go on to something else.
        if !now.action.waits(over)
            && let Some(next) = now.action.next(over, self.how_carrier_is())
        {
            // SAFETY: `of`'s contract.
            if let (Action::Swing(strike), Some(striker)) = (now.action, unsafe { Striker::of(self.raw, self.thread) }) {
                striker.strike(strike).expect("a carrier's strike (patch 143)");
            }
            now.end();
            now = self.turn_to(next);
        }
        now.follow_hands();
        // SAFETY: `of`'s contract; who carries it is a live player.
        unsafe { Moves::of(self.raw.user_animations().expect("battery: its clips").selector(), self.thread) }.go_on();
    }

    /// Whether something else can be in the hands now.
    fn can_go(&self) -> bool {
        let (kind, over) = self.kind();
        if !kind.lets_go(over, !self.is_dead()) {
            return false;
        }
        // SAFETY: `of`'s contract.
        unsafe {
            let posture = self.raw.user_animations().and_then(|clips| clips.posture());
            read(posture.expect("battery: how its carrier stands").puts_away()) != 0
        }
    }

    /// Whether a player can have it in their hands: nobody has it, and they are at it or at its container.
    fn can_be_taken_by(&self, player: raw::Player) -> bool {
        if self.user().is_some() {
            return false;
        }
        // SAFETY: `of`'s contract.
        unsafe {
            let at = self.raw.container().map_or(self.raw.usable(), |container| container.usable());
            player.use_user().used() == Some(at)
        }
    }

    fn save(&self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) {
        // SAFETY: the writer is the world's that is saved.
        let to = unsafe { Saving::of(writer, c"survarium::victory_item_core::serialize", self.thread) };
        // SAFETY: `of`'s contract.
        unsafe {
            to.u32(c"m_spotted_mask", read(self.raw.shown_to()));
            let user = self.user().map_or(NOWHERE, |user| read(user.place()));
            to.u8(c"u8( m_user ? m_user->id : -1 )", user);
            let container = self.raw.container().map_or(NOWHERE, |its| {
                let index = Batteries::of(self.raw.rule()).containers().position(|one| one == its);
                index.expect("battery: one of its rule's containers") as u8
            });
            to.u8(c"u8( m_container ? m_game_rule->get_container_id( m_container ) : -1 )", container);
        }
        if self.user().is_some() {
            self.doing().save(writer, self.states());
            // SAFETY: as above; its clips are made with it.
            unsafe { raw::engine_clips_save(self.raw.user_animations(), writer, effects) };
            return;
        }
        if self.container().is_some() {
            return;
        }
        let loose = self.loose();
        let [goes, turns] = loose.speeds();
        // SAFETY: as above.
        unsafe {
            // By the writers the original has here (0x30157C to 0x3015F2): a place and three floats in a call each.
            to.matrix(c"m_last_safe_transform", floats(self.raw.safe_place()));
            to.matrix(c"m_transform", self.body_at());
            to.float3(c"linear_velocity", goes);
            to.float3(c"angular_velocity", turns);
            to.f32(c"deactivation_time", read(loose.object().object().slow_for()));
            to.u32(c"activation_state", read(loose.object().object().activation()));
        }
        self.usable().save(writer, self.thread);
    }

    fn load(&self, reader: Option<raw::BufferReader>, effects: Option<raw::BufferReader>, context: u32) {
        const ENDS: &str = "battery: a world that ends in one";
        // SAFETY: the reader is the world's that is loaded.
        let from = unsafe { RuleReader::from_raw(self.thread, reader) };
        let (shown_to, user, container) = from.parse(|from| Some((from.u32()?, from.u8()?, from.u8()?))).expect(ENDS);
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.shown_to().write(shown_to);
            // Who has it is set by who loads them.
            if user == NOWHERE {
                self.raw.set_user(None);
            }
            self.raw.set_container((container != NOWHERE).then(|| {
                Batteries::of(self.raw.rule()).containers().nth(container.into()).expect("battery: one of its rule's containers")
            }));
        }
        self.usable().forget_users();
        let is_had = self.user().is_some() || self.container().is_some();
        // SAFETY: as above.
        unsafe {
            match (self.lies(), is_had) {
                (true, true) => raw::engine_battery_remove(Some(self.raw)),
                (false, false) => raw::engine_battery_insert(Some(self.raw), IDENTITY.as_ptr()),
                (true, false) | (false, true) => {}
            }
        }
        if let Some(user) = self.user() {
            let index = from.parse(|from| from.u8()).expect(ENDS);
            let action = *Action::ALL.get(usize::from(index)).expect("battery: something that is done with one");
            let state = self.state_of(action);
            // SAFETY: as above.
            unsafe { self.raw.set_machine_current(Some(state)) };
            Doing { battery: *self, state, action }.load(&from);
            // SAFETY: as above; its clips are made with it.
            unsafe {
                raw::engine_clips_load(self.raw.user_animations(), reader, effects, context);
                self.kit_of(user).link(self.raw.burden());
            }
            return;
        }
        if is_had {
            return;
        }
        let lying = from.parse(Resting::parse).expect(ENDS);
        // SAFETY: as above.
        unsafe { write_floats(self.raw.safe_place(), lying.safe) };
        self.stand(&lying.place);
        let loose = self.loose();
        loose.set_speeds(lying.speeds);
        // SAFETY: as above.
        unsafe {
            loose.object().object().slow_for().write(lying.slow_for);
            loose.object().object().activation().write(lying.activation);
        }
        self.usable().load(reader, self.thread);
        self.usable().resolve(self.core(), self.thread);
        loose.update();
    }
}

/// How one lies in a saved world.
struct Resting {
    safe: GameMatrix,
    place: GameMatrix,
    speeds: [[f32; 3]; 2],
    slow_for: f32,
    activation: u32,
}

impl Resting {
    fn parse(from: &mut Reader<'_>) -> Option<Resting> {
        Some(Resting {
            safe: from.floats()?,
            place: from.floats()?,
            speeds: [from.floats()?, from.floats()?],
            slow_for: from.f32()?,
            activation: from.u32()?,
        })
    }
}

/// What a carrier does with it: an object of the game's, which has the clips and is drawn by them.
struct Doing<'t> {
    battery: Battery<'t>,
    state: raw::BatteryState,
    action: Action,
}

/// How it lies in the hands, and where that is.
struct Held {
    in_hands: GameMatrix,
    item: GameMatrix,
}

impl<'t> Doing<'t> {
    fn of(battery: Battery<'t>, state: raw::BatteryState) -> Self {
        let index = battery.states().position(|one| one == state).expect("battery: one of its own");
        Doing { battery, state, action: Action::ALL[index] }
    }

    fn is_over(&self) -> bool {
        // SAFETY: `Battery::of`'s contract.
        unsafe { read(self.state.ready()) != 0 }
    }

    fn keep(&self, held: &Held, [goes, turns]: [[f32; 3]; 2]) {
        // SAFETY: `Battery::of`'s contract.
        unsafe {
            write_floats(self.state.goes(), goes);
            write_floats(self.state.turns(), turns);
            write_floats(self.state.item_at(), held.item);
            write_floats(self.state.hands_at(), held.in_hands);
            self.state.since().write(read(self.battery.carrier().time()));
        }
    }

    fn begin(&self) {
        // SAFETY: `Battery::of`'s contract.
        unsafe { self.state.ready().write(0) };
        self.keep(&Held { in_hands: IDENTITY, item: self.battery.place() }, [[0.0; 3]; 2]);
        if self.action.has_clip() {
            self.hear();
        }
    }

    /// Its carrier's clips tell when they are over.
    fn hear(&self) {
        let (user, hearer) = (self.battery.carrier(),
                              Hearer::method(super::battery_on_clip_over_entry(), self.state.address()));
        // SAFETY: `Battery::of`'s contract; it stops listening when it ends.
        unsafe { hearing::listen(user, CLIP_OVER, &hearer, user.address()) };
    }

    fn falls(&self) -> bool {
        self.action.may_fall(!self.battery.is_dead())
    }

    /// One that leaves the hands now goes on as they moved it.
    fn end(&self) {
        // SAFETY: `Battery::of`'s contract.
        unsafe {
            if self.falls() {
                self.battery.stand(&floats(self.state.item_at()));
                write_floats::<3>(self.battery.raw.goes(), floats(self.state.goes()));
                write_floats::<3>(self.battery.raw.turns(), floats(self.state.turns()));
            }
            if self.action.has_clip() {
                hearing::stop_listening(self.battery.carrier(), CLIP_OVER, self.state.address());
                self.state.awaited().write(NO_CLIP);
            }
        }
    }

    /// Where the hands have it now.
    fn held(&self) -> Held {
        let user = self.battery.carrier();
        let [mut bone, mut offset] = [[0.0; 16]; 2];
        // SAFETY: `Battery::of`'s contract; the rooms are ours.
        let stands = unsafe {
            raw::engine_player_bone(Some(user), bone.as_mut_ptr(), HANDS.as_ptr().cast());
            raw::engine_battery_bone(Some(self.battery.raw), offset.as_mut_ptr(), FROM_HANDS.as_ptr().cast());
            floats(user.transform())
        };
        let half = core::f32::consts::PI;
        let turned = turned_about_y([trig::sine(half), trig::cosine(half)].map(|part| part as f32));
        // Every float of them the game's product's (0xEE700), the fourth of each row too: a world saves them.
        let in_hands = then_whole(&turned, &then_whole(&offset, &then_whole(&turned, &bone)));
        Held { item: then_whole(&in_hands, &stands), in_hands }
    }

    /// While it may fall, how fast the hands move it is known.
    fn follow_hands(&self) {
        // SAFETY: `Battery::of`'s contract.
        let (now, since) = unsafe { (GameTime(read(self.battery.carrier().time())), GameTime(read(self.state.since()))) };
        let seconds = now.elapsed(since) as f32 * 0.001;
        if !(seconds > 0.0 && self.falls()) {
            return;
        }
        let held = self.held();
        // SAFETY: as above.
        let [item, in_hands] = unsafe { [floats(self.state.item_at()), floats(self.state.hands_at())] };
        let moves = |from: &GameMatrix, to: &GameMatrix| Motion::between(&to_physics(from), &to_physics(to), seconds);
        let speeds = [moves(&item, &held.item).linear, moves(&in_hands, &held.in_hands).angular].map(flip);
        self.keep(&held, speeds);
    }

    fn save(&self, writer: Option<raw::BufferWriter>, mut states: impl Iterator<Item = raw::BatteryState>) {
        // SAFETY: `Battery::of`'s contract; the writer is the world's that is saved.
        unsafe {
            let index = states.position(|state| state == self.state).expect("battery: one of its own");
            Saving::of(writer, c"vostok::ai::fsm::serialize", self.battery.thread).u8(c"state_id", index as u8);
            let to = Saving::of(writer, c"survarium::victory_item_core_base_state::serialize", self.battery.thread);
            to.bool(c"m_animation_has_been_ended", self.is_over());
            to.float3(c"m_last_angular_speed", floats(self.state.turns()));
            to.float3(c"m_last_linear_speed", floats(self.state.goes()));
            to.matrix(c"m_last_position", floats(self.state.item_at()));
            to.matrix(c"m_last_rotation", floats(self.state.hands_at()));
            to.u32(c"m_last_time", read(self.state.since()));
            if self.action.has_clip() {
                const PART: &CStr = c"survarium::victory_item_core_animation_end_aware_state::serialize";
                Saving::of(writer, PART, self.battery.thread).u8(c"m_index_of_animation_to_wait", read(self.state.awaited()));
            }
        }
    }

    fn load(&self, from: &RuleReader<'_>) {
        const ENDS: &str = "battery: a world that ends in what is done with one";
        let has_clip = self.action.has_clip();
        let saved = from.parse(|from| Moving::parse(from, has_clip)).expect(ENDS);
        // SAFETY: `Battery::of`'s contract.
        unsafe {
            self.state.ready().write(saved.is_over.into());
            write_floats(self.state.turns(), saved.turns);
            write_floats(self.state.goes(), saved.goes);
            write_floats(self.state.item_at(), saved.held.item);
            write_floats(self.state.hands_at(), saved.held.in_hands);
            self.state.since().write(saved.since);
            if let Some(awaited) = saved.awaited {
                self.hear();
                self.state.awaited().write(awaited);
            }
        }
    }

    /// A clip of its carrier's is over: the one it waits for ends it.
    fn hears(&self, event: raw::AnimationCallbackParams) {
        // SAFETY: `Battery::of`'s contract; an event lives while it is heard, and which clip it waits for is one of its own.
        unsafe {
            event.stop().write(0);
            if read(event.clip()) == read(self.state.clips().add(read(self.state.awaited()).into())) {
                self.state.ready().write(1);
                event.stop().write(1);
            }
        }
    }
}

/// What is done with one in a saved world.
struct Moving {
    is_over: bool,
    turns: [f32; 3],
    goes: [f32; 3],
    held: Held,
    since: u32,
    awaited: Option<u8>,
}

impl Moving {
    fn parse(from: &mut Reader<'_>, has_clip: bool) -> Option<Moving> {
        Some(Moving {
            is_over: from.u8()? != 0,
            turns: from.floats()?,
            goes: from.floats()?,
            held: Held { item: from.floats()?, in_hands: from.floats()? },
            since: from.u32()?,
            awaited: if has_clip { Some(from.u8()?) } else { None },
        })
    }
}

/// How somebody who looks at a battery or a container has their hands.
///
/// # Safety
/// `player` is live.
pub(super) unsafe fn hands_of(player: raw::Player) -> Hands {
    // SAFETY: the caller's; a live player has an inventory.
    unsafe {
        Hands {
            carry: player.inventory().expect("battery: a player's inventory").carried().is_some(),
            broken: broken_arms(player) != 0,
            sprint: player.held_item().is_some_and(|held| raw::engine_held_sprints(Some(held)) != 0),
        }
    }
}

/// Whether what somebody uses is where they looked when they began, or not far.
///
/// # Safety
/// `player` is live.
pub(super) unsafe fn is_at_hand(player: raw::Player) -> bool {
    // SAFETY: the caller's.
    unsafe {
        let its = player.use_user();
        let [feet, eyes, point] = [player.transform().add(12), its.offset(),
                                   its.point()].map(|at| Vec3::from_array(floats(at)));
        // The game's setting as it is now (usable_objects_detection_distance: 2 in the exe, what startup.cfg says in
        // a game), read where the original reads it (0x3008E0, 0x31CD8C).
        is_near(feet, eyes, point, read(raw::image::usable_distance().value()))
    }
}

/// Whether a player can have it in their hands now.
pub fn can_take(ctx: &mut Context<'_>) {
    use site::battery_can_take as at;
    // SAFETY: at can_be_activated's start ECX is a battery and a live player is on the stack.
    let answer = unsafe {
        let player = at::arguments(ctx).and_then(|told| told.user()).expect("battery: who takes it");
        Battery::of(at::battery(ctx), ctx.thread()).can_be_taken_by(player)
    };
    ctx.set_reg(Reg::Eax, answer.into());
}

/// Whether they still can.
pub fn can_hold(ctx: &mut Context<'_>) {
    use site::battery_can_hold as at;
    // SAFETY: at can_be_held's start a live player is on the stack.
    let broken = unsafe { broken_arms(at::arguments(ctx).and_then(|told| told.user()).expect("battery: who holds it")) };
    ctx.set_reg(Reg::Eax, u32::from(broken == 0));
}

/// Somebody has it.
pub fn give(ctx: &mut Context<'_>) {
    use site::battery_give as at;
    // SAFETY: at set_user's start ECX is a battery and who has it is on the stack. Its clips are told next, by the game, whose
    // jump there is what the site ends at: ECX is they, EAX the first of their methods.
    unsafe {
        let battery = at::battery(ctx).expect("battery: which");
        battery.set_user(at::arguments(ctx).expect("battery: whose").user());
        let clips = battery.user_animations().expect("battery: its clips");
        ctx.set_reg(Reg::Eax, read(read(clips.vtable()) as usize as *mut u32));
        ctx.set_reg(Reg::Ecx, clips.address());
    }
}

/// Its carrier takes it,
pub fn taken(ctx: &mut Context<'_>) {
    // SAFETY: at initialize's start ECX is a battery that somebody has.
    unsafe { Battery::of(site::battery_taken::battery(ctx), ctx.thread()).taken() }
}

/// and has it no more, or shows it again.
pub fn let_go(ctx: &mut Context<'_>) {
    use site::battery_let_go as at;
    // SAFETY: at deactivate's start ECX is a battery that somebody has and the flag is on the stack.
    unsafe {
        let flag = read(at::arguments(ctx).expect("battery: how it goes").flag());
        Battery::of(at::battery(ctx), ctx.thread()).let_go(flag);
    }
}

pub fn place(ctx: &mut Context<'_>) {
    use site::battery_place as at;
    // SAFETY: at get_transform's start ECX is a battery, and the room for the answer is on the stack.
    let to = unsafe {
        let to = at::arguments(ctx).expect("battery: get_transform's arguments").place();
        write_floats(to, Battery::of(at::battery(ctx), ctx.thread()).place());
        to
    };
    ctx.set_reg(Reg::Eax, to as u32);
}

pub fn stand(ctx: &mut Context<'_>) {
    use site::battery_stand as at;
    // SAFETY: at set_transform's start ECX is a battery and its place is on the stack.
    unsafe {
        let place = floats(at::arguments(ctx).expect("battery: set_transform's arguments").place());
        Battery::of(at::battery(ctx), ctx.thread()).stand(&place);
    }
}

/// It comes into the physics world,
pub fn enter(ctx: &mut Context<'_>) {
    use site::battery_enter as at;
    // SAFETY: at insert's start ECX is a battery and its place is on the stack.
    unsafe {
        let place = floats(at::arguments(ctx).expect("battery: insert's arguments").place());
        Battery::of(at::battery(ctx), ctx.thread()).enter(&place);
    }
}

/// and leaves it.
pub fn leave(ctx: &mut Context<'_>) {
    // SAFETY: at remove's start ECX is a battery.
    unsafe { Battery::of(site::battery_leave::battery(ctx), ctx.thread()).leave() }
}

/// Its user has it from where it lay.
pub fn picked_up(ctx: &mut Context<'_>) {
    // SAFETY: at picked_up_by_player's start ECX is a battery that somebody has.
    unsafe { Battery::of(site::battery_picked_up::battery(ctx), ctx.thread()).picked_up() }
}

/// It lies where its carrier let it go,
pub fn drop(ctx: &mut Context<'_>) {
    // SAFETY: at drop's start ECX is a battery in no world.
    unsafe { Battery::of(site::battery_drop::battery(ctx), ctx.thread()).drop() }
}

/// and falls when they moved.
pub fn falls(ctx: &mut Context<'_>) {
    // SAFETY: at start_dropped_physics's start ECX is a battery that lies in the world.
    unsafe { Battery::of(site::battery_falls::battery(ctx), ctx.thread()).fall() }
}

/// A step of the world while it lies in it,
pub fn lies(ctx: &mut Context<'_>) {
    // SAFETY: at tick_physics's start ECX is a battery.
    unsafe { Battery::of(site::battery_lies::battery(ctx), ctx.thread()).follow_body() }
}

/// and a tick in somebody's hands.
pub fn tick(ctx: &mut Context<'_>) {
    // SAFETY: at tick's start ECX is a battery that somebody has.
    unsafe { Battery::of(site::battery_tick::battery(ctx), ctx.thread()).go_on() }
}

pub fn can_go(ctx: &mut Context<'_>) {
    // SAFETY: as `tick`.
    let answer = unsafe { Battery::of(site::battery_can_go::battery(ctx), ctx.thread()).can_go() };
    ctx.set_reg(Reg::Eax, answer.into());
}

/// Whether it is neither being taken nor put away.
pub fn is_carried(ctx: &mut Context<'_>) {
    // SAFETY: as `tick`.
    let (kind, _) = unsafe { Battery::of(site::battery_is_carried::battery(ctx), ctx.thread()) }.kind();
    ctx.set_reg(Reg::Eax, u32::from(kind == Kind::Carry));
}

pub fn save(ctx: &mut Context<'_>) {
    use site::battery_save as at;
    // SAFETY: at serialize's start ECX is a battery, and the world's writer and what its parts are given with it are on the
    // stack.
    unsafe {
        let told = at::arguments(ctx).expect("battery: where it is saved");
        Battery::of(at::battery(ctx), ctx.thread()).save(told.writer(), told.effects());
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::battery_load as at;
    // SAFETY: at deserialize's start ECX is a battery, and the world's reader and what its parts are given with it are on the
    // stack.
    unsafe {
        let told = at::arguments(ctx).expect("battery: where it is saved");
        Battery::of(at::battery(ctx), ctx.thread()).load(told.reader(), told.effects(), read(told.context()));
    }
}

/// What one that lies there is to who looks at it.
///
/// # Safety
/// Their live player is on the stack at the site.
unsafe fn is_to(user: Option<raw::UsableUser>) -> Lying {
    // SAFETY: the caller's.
    unsafe { lying(hands_of(user.and_then(|user| user.player()).expect("battery: who looks at it"))) }
}

pub fn can_use(ctx: &mut Context<'_>) {
    // SAFETY: at can_use's start who looks at it is on the stack.
    let is = unsafe { is_to(site::battery_can_use::arguments(ctx).and_then(|told| told.user())) };
    ctx.set_reg(Reg::Eax, u32::from(is == Lying::Free));
}

/// The key of the text that they read.
pub fn use_info(ctx: &mut Context<'_>) {
    // SAFETY: at use_info's start who looks at it is on the stack.
    let is = unsafe { is_to(site::battery_use_info::arguments(ctx).and_then(|told| told.user())) };
    ctx.set_reg(Reg::Eax, match is {
        Lying::Free => image::BATTERY_FREE_KEY,
        Lying::OneIsEnough => image::BATTERY_CARRIED_KEY,
        Lying::BrokenArms => image::BATTERY_BROKEN_KEY,
        Lying::Sprinting => image::EMPTY_TEXT,
    });
}

/// They begin to take it: it is what they have next.
pub fn use_begins(ctx: &mut Context<'_>) {
    use site::battery_use_begins as at;
    // SAFETY: at use_initialize's start ECX is a battery's, and who uses it and since when are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("battery: use_initialize's arguments");
        let (usable, user) = (at::usable(ctx).expect("battery: which"), told.user().expect("battery: who takes it"));
        Usable::of(usable).begin(user, GameTime(read(told.time())));
        user.player().expect("battery: who takes it").set_pending_item(Some(usable.battery().item()));
    }
}

/// A tick of who takes it.
pub fn use_goes_on(ctx: &mut Context<'_>) {
    // SAFETY: at update_use's start who uses it is on the stack.
    let answer = unsafe {
        let user = site::battery_use_goes_on::arguments(ctx).and_then(|told| told.user());
        let player = user.and_then(|user| user.player()).expect("battery: who takes it");
        broken_arms(player) == 0 && is_at_hand(player)
    };
    ctx.set_reg(Reg::Eax, answer.into());
}

/// A player sees it.
pub fn found(ctx: &mut Context<'_>) {
    use site::battery_found as at;
    // SAFETY: at set_spotted's start ECX is a battery's, and a live player is on the stack.
    unsafe {
        let battery = at::spottable(ctx).expect("battery: which").battery();
        let player = at::arguments(ctx).and_then(|told| told.user()).expect("battery: who sees it");
        Battery::of(Some(battery), ctx.thread()).found_by(player);
    }
}

/// What is done with a battery, whose carrier's clips tell something.
pub struct HearingBattery<'t> {
    state: raw::BatteryState,
    thread: &'t Thread,
}

impl<'t> HearingBattery<'t> {
    /// # Safety
    /// One of the states of a battery in the hands of a player: it stops listening before it leaves them.
    pub(in crate::vostok) unsafe fn from_raw(thread: &'t Thread, state: Option<raw::BatteryState>) -> Self {
        HearingBattery { state: state.expect("battery: who hears"), thread }
    }

    pub fn clip_is_over(&self, event: &AnimationEvent<'_>) {
        // SAFETY: `from_raw`'s contract.
        let battery = unsafe { Battery::of(self.state.battery(), self.thread) };
        Doing::of(battery, self.state).hears(event.raw());
    }
}
