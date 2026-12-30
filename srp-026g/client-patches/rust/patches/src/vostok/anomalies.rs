//! Anomalies in the game's memory, for patch 512 (anomalies): the states that what players do brings one into, the zones
//! that are on in each, and the artefacts that it grows. All of it goes on on the match's own thread.

use engine_math::GameTime;
use game_core::anomaly::{
    Container as Place, Deed, Growth, Stirred, Turns, Wants, after_a_hit, begins, faded, fed, ms, turn,
};
use game_core::artefact::State as Artefacts;
use game_core::order::Random;

use super::artefact_base::Artefact;
use super::artefact_container::Container;
use super::artefact_hunt::RuleReader;
use super::context::Context;
use super::hook::Thread;
use super::keeper;
use super::saving::Saving;
use super::world::read;
use super::zones::Zone;
use crate::raw::{self, site};

/// What a world says for an anomaly that is in no state yet.
const NO_STATE: u8 = u8::MAX;
/// What stirred it, as a world has it.
const BY_ZONE: u8 = 1;
const BY_SHOT: u8 = 2;

#[derive(Clone, Copy)]
pub(super) struct Anomaly<'t> {
    raw: raw::GenericAnomalyCore,
    thread: &'t Thread,
}

impl<'t> Anomaly<'t> {
    /// # Safety
    /// `raw` is a live anomaly, on the thread that ticks its world.
    pub unsafe fn of(raw: raw::GenericAnomalyCore, thread: &'t Thread) -> Self {
        Anomaly { raw, thread }
    }

    fn states(self) -> impl ExactSizeIterator<Item = State<'t>> + Clone {
        // SAFETY: `of`'s contract: its states are made with it.
        let (first, end) = unsafe { (self.raw.states(), self.raw.states_end()) };
        let count = first.zip(end).and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
        (0..count).map(move |at| {
            // SAFETY: as above.
            let state = unsafe { first.and_then(|first| first.at(at).state()) };
            State { raw: state.expect("anomaly: a state"), thread: self.thread }
        })
    }

    fn state(self) -> Option<State<'t>> {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.current() }.map(|raw| State { raw, thread: self.thread })
    }

    fn set_state(self, state: Option<State<'t>>) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.set_current(state.map(|state| state.raw)) };
    }

    /// Whether what players do gives it energy.
    fn is_fed(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.raw.feels()) != 0 }
    }

    fn energy(self) -> f32 {
        // SAFETY: `of`'s contract.
        unsafe { read(self.raw.energy()) }
    }

    fn set_energy(self, energy: f32) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.energy().write(energy) };
    }

    fn feed(self, more: f32) {
        if self.is_fed() {
            // SAFETY: `of`'s contract.
            self.set_energy(fed(self.energy(), more, unsafe { read(self.raw.most_energy()) }));
        }
    }

    fn stirred(self) -> Stirred {
        // SAFETY: `of`'s contract.
        unsafe { Stirred { by_zone: read(self.raw.by_zone()) != 0, by_shot: read(self.raw.by_shot()) != 0 } }
    }

    fn set_stirred(self, stirred: Stirred) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.by_zone().write(stirred.by_zone.into());
            self.raw.by_shot().write(stirred.by_shot.into());
        }
    }

    /// Draws by its own random numbers, which every player's game has alike.
    fn draw<T>(self, by: impl FnOnce(&mut Random) -> T) -> T {
        // SAFETY: `of`'s contract.
        unsafe {
            let mut random = Random(read(self.raw.random()));
            let drawn = by(&mut random);
            self.raw.random().write(random.0);
            drawn
        }
    }

    /// A player in one of its zones does something.
    pub fn feels(self, deed: Deed) {
        // SAFETY: `of`'s contract: a number of its config for each deed.
        let number = unsafe {
            read(match deed {
                Deed::Walk(_) => self.raw.by_walk(),
                Deed::Run(_) => self.raw.by_run(),
                Deed::Sprint(_) => self.raw.by_sprint(),
                Deed::Jump => self.raw.by_jump(),
                Deed::Shot => self.raw.by_shooting(),
                Deed::Hit => self.raw.by_hit(),
            })
        };
        self.feed(deed.gives(number));
        if deed == Deed::Shot {
            self.set_stirred(Stirred { by_shot: true, ..self.stirred() });
        }
    }

    /// The state it is in or comes into now. One that lasts a while is not left before.
    fn next_state(self) -> State<'t> {
        if let Some(state) = self.state().filter(|state| state.finish().is_some()) {
            return state;
        }
        let mut stirred = self.stirred();
        let next = begins(self.states().map(State::wants), &mut stirred, self.energy());
        self.set_stirred(stirred);
        self.states().nth(next.unwrap_or(0)).expect("anomaly: a state to be in")
    }

    fn tick(self, elapsed: u32, now: GameTime) {
        if self.is_fed() {
            // SAFETY: `of`'s contract.
            self.set_energy(faded(self.energy(), elapsed, unsafe { read(self.raw.loses()) }));
        }
        let (was, state) = (self.state(), self.next_state());
        if was != Some(state) {
            if let Some(was) = was {
                was.end(false);
            }
            self.set_state(Some(state));
            state.begin(now);
        }
        state.tick(elapsed, now);
        if self.grows() && self.next_artefact().is_some_and(|next| next.0 <= now.0) {
            self.grow(now);
        }
        // SAFETY: `of`'s contract. How an artefact ticks is its own class's.
        self.artefacts().for_each(|artefact| unsafe { raw::engine_artefact_steps(Some(artefact.raw), elapsed, now.0) });
    }

    /// Whether artefacts grow in it.
    fn grows(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.raw.grows()) != 0 }
    }

    fn growth(self) -> Growth {
        // SAFETY: `of`'s contract.
        unsafe {
            Growth {
                most: read(self.raw.most_artefacts()),
                takes: read(self.raw.takes()),
                spread: read(self.raw.spread()),
                chance: read(self.raw.chance()),
            }
        }
    }

    /// When the next one grows; None while it has all that it can have.
    fn next_artefact(self) -> Option<GameTime> {
        // SAFETY: `of`'s contract.
        unsafe { (read(self.raw.waits()) != 0).then(|| GameTime(read(self.raw.grows_at()))) }
    }

    fn set_next_artefact(self, next: Option<GameTime>) {
        // SAFETY: `of`'s contract. A time stays when it waits for none any more: a world has it.
        unsafe {
            self.raw.waits().write(next.is_some().into());
            if let Some(next) = next {
                self.raw.grows_at().write(next.0);
            }
        }
    }

    fn containers(self) -> impl Iterator<Item = Container<'t>> + Clone {
        // SAFETY: `of`'s contract: its containers are made with it.
        let (first, end) = unsafe { (self.raw.containers_begin(), self.raw.containers_end()) };
        let count = first.zip(end).and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
        // SAFETY: as above.
        (0..count).map(move |at| unsafe { Container::of(first.and_then(|first| first.at(at).container()), self.thread) })
    }

    /// All that can ever grow in it, wherever each is now.
    fn artefacts(self) -> impl Iterator<Item = Artefact<'t>> + Clone {
        // SAFETY: `of`'s contract: they are made with it.
        let (first, count) = unsafe { (self.raw.pool(), read(self.raw.pool_count()) as usize) };
        (0..count).map(move |at| {
            // SAFETY: as above.
            unsafe {
                let artefact = first.expect("anomaly: its artefacts").at(at).item().expect("anomaly: an artefact").artefact();
                Artefact::of(artefact, self.thread)
            }
        })
    }

    fn grow(self, now: GameTime) {
        let places = self.containers().map(|container| match container.next_growth() {
            None => Place::Holds,
            Some(then) => Place::EmptyUntil(then),
        });
        let away = self.artefacts().map(|artefact| artefact.state() == Artefacts::Away);
        let grown = self.draw(|random| self.growth().grow(places, away, random, now));
        if let Some((container, artefact)) = grown.put {
            let container = self.containers().nth(container).expect("anomaly: a container of it");
            let artefact = self.artefacts().nth(artefact).expect("anomaly: an artefact of it");
            container.grow(artefact);
        }
        self.set_next_artefact(Some(grown.next));
        if grown.is_full {
            self.set_next_artefact(None);
        }
    }

    /// A player took an artefact out of one of its containers.
    pub fn searched(self, now: GameTime) {
        // SAFETY: `of`'s contract.
        self.feed(unsafe { read(self.raw.by_search()) } as f32);
        if self.next_artefact().is_none() {
            self.set_next_artefact(Some(self.draw(|random| self.growth().next(random, now))));
        }
    }

    /// It comes into the world with its level. Its zones do so by its states.
    fn enter(self, physics: raw::BulletPhysicsWorld) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.set_physics(Some(physics)) };
        self.set_stirred(Stirred { by_zone: false, by_shot: false });
        if self.grows() {
            self.containers().for_each(|container| container.enter(physics));
        }
    }

    fn leave(self) {
        if let Some(state) = self.state() {
            state.end(false);
            self.set_state(None);
        }
        if self.grows() {
            self.containers().for_each(Container::leave);
        }
    }

    /// Its artefacts are the world's from now on, which knows each by its number there.
    fn register(self, world: raw::CoreWorld) {
        keeper::register(self.raw, world, self.thread);
        for artefact in self.artefacts() {
            // SAFETY: `of`'s contract; the world is live, and has room for all the artefacts of its level.
            unsafe {
                let count = world.artefacts_begin().zip(world.artefacts_end()).and_then(|(first, end)| end.index_from(first));
                artefact.raw.id().write(count.unwrap_or(0) as u8);
                raw::engine_world_keeps_artefact(Some(world.artefacts()), &mut Some(artefact.raw));
                raw::engine_artefact_joins(Some(artefact.raw), Some(world));
            }
        }
    }

    fn save(self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) {
        // SAFETY: `of`'s contract; the writers are the world's that is saved.
        unsafe {
            let to = Saving::of(writer, c"survarium::generic_anomaly_core::serialize", self.thread);
            if self.grows() {
                let next = self.next_artefact();
                to.bool(c"m_need_to_spawn_artefacts", next.is_some());
                if let Some(next) = next {
                    to.time(c"m_next_artefact_spawn_time_ms", next);
                }
            }
            to.f32(c"m_energy_current", self.energy());
            let state = self.state();
            let number = state.and_then(|state| self.states().position(|one| one == state));
            to.u8(c"current_state_index", number.map_or(NO_STATE, |number| number as u8));
            if let Some(state) = state {
                state.save(writer, effects);
            }
            let Stirred { by_zone, by_shot } = self.stirred();
            to.u8(c"events_mask", if by_zone { BY_ZONE } else { 0 } | if by_shot { BY_SHOT } else { 0 });
            to.u32(c"m_random.seed()", read(self.raw.random()));
            self.containers().for_each(|container| container.save(writer));
            for artefact in self.artefacts() {
                raw::engine_artefact_saves(Some(artefact.raw), writer, effects);
            }
        }
    }

    fn load(self, reader: Option<raw::BufferReader>, effects: Option<raw::BufferReader>, third: u32) {
        const ENDS: &str = "anomaly: a world that has it whole";
        // SAFETY: `of`'s contract; the readers are the world's that is loaded.
        unsafe {
            let from = RuleReader::from_raw(self.thread, reader);
            if self.grows() {
                let next = from.parse(|from| Some(if from.u8()? != 0 { Some(GameTime(from.u32()?)) } else { None }));
                self.set_next_artefact(next.expect(ENDS));
            }
            let (energy, number) = from.parse(|from| Some((from.f32()?, from.u8()?))).expect(ENDS);
            self.set_energy(energy);
            let state = self.states().nth(number.into());
            if self.state() != state {
                if let Some(was) = self.state() {
                    was.end(true);
                }
                self.set_state(state);
                if let Some(state) = state {
                    state.begin(GameTime(1));
                }
            }
            if let Some(state) = state {
                state.load(reader, effects);
            }
            let (stirred, random) = from.parse(|from| Some((from.u8()?, from.u32()?))).expect(ENDS);
            self.set_stirred(Stirred { by_zone: stirred & BY_ZONE != 0, by_shot: stirred & BY_SHOT != 0 });
            self.raw.random().write(random);
            self.containers().for_each(|container| container.load(reader));
            for artefact in self.artefacts() {
                raw::engine_artefact_loads(Some(artefact.raw), reader, effects, third);
            }
        }
    }

    /// The players of the world that was loaded are there now.
    fn resolve(self, world: raw::CoreWorld) {
        if let Some(state) = self.state() {
            state.groups().flat_map(Group::on).for_each(|zone| zone.resolve(world));
        }
        self.containers().for_each(|container| container.usable().resolve(world, self.thread));
    }
}

/// A state of an anomaly.
#[derive(Clone, Copy)]
struct State<'t> {
    raw: raw::AnomalyState,
    thread: &'t Thread,
}

impl PartialEq for State<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<'t> State<'t> {
    fn anomaly(self) -> Anomaly<'t> {
        // SAFETY: a state's anomaly has made it.
        unsafe { Anomaly::of(self.raw.anomaly().expect("anomaly: whose state"), self.thread) }
    }

    fn wants(self) -> Wants {
        // SAFETY: a live anomaly's.
        unsafe {
            Wants {
                enabled: read(self.raw.enabled()) != 0,
                stirred: Stirred { by_zone: read(self.raw.by_zone()) != 0, by_shot: read(self.raw.by_shot()) != 0 },
                energy: read(self.raw.wants()),
            }
        }
    }

    fn groups(self) -> impl Iterator<Item = Group<'t>> {
        // SAFETY: a live anomaly's: a state's groups are made with it.
        let (first, end) = unsafe { (self.raw.groups(), self.raw.groups_end()) };
        let count = first.zip(end).and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
        (0..count).map(move |at| {
            // SAFETY: as above.
            let group = unsafe { first.and_then(|first| first.at(at).group()) };
            Group { raw: group.expect("anomaly: a group of zones"), thread: self.thread }
        })
    }

    /// When it is over; None for one that lasts until another has what it wants.
    fn finish(self) -> Option<GameTime> {
        // SAFETY: a live anomaly's.
        Some(unsafe { read(self.raw.finish()) }).filter(|&time| time != 0).map(GameTime)
    }

    fn set_finish(self, finish: Option<GameTime>) {
        // SAFETY: a live anomaly's.
        unsafe { self.raw.finish().write(finish.map_or(0, |time| time.0)) };
    }

    fn begin(self, now: GameTime) {
        for group in self.groups() {
            match group.turns() {
                Turns::Together => group.zones().for_each(|zone| group.turn_on(zone)),
                // As the game does it: its first turn is timed from the match's start, so another one follows at once.
                _ => group.turn(GameTime(0)),
            }
        }
        // SAFETY: a live anomaly's.
        let lasts = unsafe { read(self.raw.lasts()) };
        self.set_finish((lasts != 0).then(|| now.after(ms(lasts))));
    }

    fn tick(self, elapsed: u32, now: GameTime) {
        for group in self.groups() {
            group.on().for_each(|zone| zone.tick(elapsed, now, None));
            if group.turns() != Turns::Together && group.next().is_some_and(|next| next.0 <= now.0) {
                group.turn(now);
            }
        }
        if self.finish().is_some_and(|finish| finish.0 < now.0) {
            // SAFETY: a live anomaly's.
            self.anomaly().set_energy(unsafe { read(self.raw.leaves()) } as f32);
            self.set_finish(None);
        }
    }

    fn end(self, loading: bool) {
        self.groups().flat_map(Group::on).for_each(|zone| zone.turn_off(loading));
    }

    /// # Safety
    /// The writers are those of the world that is saved.
    unsafe fn save(self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) {
        // SAFETY: the caller's.
        unsafe { Saving::of(writer, c"survarium::anomaly_state::serialize", self.thread) }
            .time(c"m_finish_time_ms", self.finish().unwrap_or(GameTime(0)));
        // SAFETY: the caller's.
        self.groups().for_each(|group| unsafe { group.save(writer, effects) });
    }

    /// # Safety
    /// The readers are those of the world that is loaded.
    unsafe fn load(self, reader: Option<raw::BufferReader>, effects: Option<raw::BufferReader>) {
        // SAFETY: the caller's.
        let finish = unsafe { RuleReader::from_raw(self.thread, reader) }.parse(|from| from.u32());
        self.set_finish(Some(finish.expect("anomaly: a world with its state")).filter(|&time| time != 0).map(GameTime));
        // SAFETY: the caller's.
        self.groups().for_each(|group| unsafe { group.load(reader, effects) });
    }
}

/// Zones of a state that take turns.
#[derive(Clone, Copy)]
pub(super) struct Group<'t> {
    raw: raw::ZoneGroup,
    thread: &'t Thread,
}

impl<'t> Group<'t> {
    /// # Safety
    /// `raw` is a group of a live anomaly's, on the thread that ticks its world.
    pub unsafe fn of(raw: raw::ZoneGroup, thread: &'t Thread) -> Self {
        Group { raw, thread }
    }

    pub fn anomaly(self) -> Anomaly<'t> {
        // SAFETY: `of`'s contract: a group is a state's.
        let raw = unsafe { self.raw.state() }.expect("anomaly: whose group");
        State { raw, thread: self.thread }.anomaly()
    }

    fn turns(self) -> Turns {
        // SAFETY: `of`'s contract.
        unsafe {
            if read(self.raw.together()) != 0 {
                Turns::Together
            } else if read(self.raw.in_turn()) != 0 {
                Turns::InTurn { least: read(self.raw.least()), most: read(self.raw.most()) }
            } else {
                Turns::Some { at_once: read(self.raw.at_once()), after: read(self.raw.after()) }
            }
        }
    }

    fn zones(self) -> impl ExactSizeIterator<Item = Zone<'t>> + Clone {
        // SAFETY: `of`'s contract: its zones are made with it.
        let (first, end) = unsafe { (self.raw.zones(), self.raw.zones_end()) };
        let count = first.zip(end).and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
        (0..count).map(move |at| {
            // SAFETY: as above.
            unsafe { Zone::of(first.and_then(|first| first.at(at).zone()).expect("anomaly: a zone"), self.thread) }
        })
    }

    /// Those that are on.
    fn on(self) -> impl Iterator<Item = Zone<'t>> + Clone {
        self.zones().filter(|zone| zone.is_on())
    }

    fn turn_on(self, zone: Zone<'t>) {
        // SAFETY: `of`'s contract; an anomaly with a state is in a physics world.
        zone.turn_on(unsafe { self.anomaly().raw.physics() }.expect("anomaly: a physics world"));
    }

    /// When a zone of it goes on again, or another one.
    fn next(self) -> Option<GameTime> {
        // SAFETY: `of`'s contract.
        Some(unsafe { read(self.raw.next()) }).filter(|&time| time != 0).map(GameTime)
    }

    fn set_next(self, next: Option<GameTime>) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.next().write(next.map_or(0, |time| time.0)) };
    }

    fn turn(self, now: GameTime) {
        let turn = self.anomaly().draw(|random| turn(self.turns(), self.zones().map(Zone::is_on), random, now));
        let zone = |at: Option<usize>| at.and_then(|at| self.zones().nth(at));
        if let Some(off) = zone(turn.off) {
            off.turn_off(false);
        }
        if let Some(on) = zone(turn.on) {
            self.turn_on(on);
        }
        self.set_next(turn.next);
    }

    /// One of its zones hurt somebody. If it hurts several at once, it is off since the first.
    pub fn has_hurt(self, zone: Zone<'t>, now: GameTime) {
        let anomaly = self.anomaly();
        anomaly.set_stirred(Stirred { by_zone: true, ..anomaly.stirred() });
        if let Turns::Some { after, .. } = self.turns() {
            if zone.is_on() {
                zone.turn_off(false);
            }
            self.set_next(Some(after_a_hit(self.next(), after, now)));
        }
    }

    /// Eight zones to a byte, on or not.
    ///
    /// # Safety
    /// As [`State::save`]'s.
    unsafe fn save(self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) {
        if self.turns() != Turns::Together {
            // SAFETY: the caller's.
            let to = unsafe { Saving::of(writer, c"survarium::zone_group::serialize", self.thread) };
            to.time(c"m_next_recharge_time", self.next().unwrap_or(GameTime(0)));
            for first in (0..self.zones().len()).step_by(8) {
                let eight = self.zones().skip(first).take(8).enumerate();
                to.u8(c"current_byte_mask", eight.fold(0, |mask, (at, zone)| mask | u8::from(zone.is_on()) << at));
            }
        }
        self.on().for_each(|zone| zone.save(writer, effects));
    }

    /// # Safety
    /// As [`State::load`]'s.
    unsafe fn load(self, reader: Option<raw::BufferReader>, effects: Option<raw::BufferReader>) {
        const ENDS: &str = "anomaly: a world with its zones";
        if self.turns() != Turns::Together {
            // SAFETY: the caller's.
            let from = unsafe { RuleReader::from_raw(self.thread, reader) };
            let next = from.parse(|from| from.u32()).expect(ENDS);
            self.set_next(Some(next).filter(|&time| time != 0).map(GameTime));
            for first in (0..self.zones().len()).step_by(8) {
                let mask = from.parse(|from| from.u8()).expect(ENDS);
                for (at, zone) in self.zones().skip(first).take(8).enumerate() {
                    match (mask >> at & 1 != 0, zone.is_on()) {
                        (true, false) => self.turn_on(zone),
                        (false, true) => zone.turn_off(true),
                        _ => {}
                    }
                }
            }
        }
        self.on().for_each(|zone| zone.load(reader, effects));
    }
}

/// An anomaly by the part of it that a world saves.
fn saved<'t>(saved: Option<raw::AnomalySaved>, thread: &'t Thread) -> Anomaly<'t> {
    // SAFETY: the game saves and loads the anomalies of the world it does so with.
    Anomaly { raw: unsafe { saved.expect("anomaly: which").anomaly() }, thread }
}

/// It comes into the world with its level,
pub fn enter(ctx: &mut Context<'_>) {
    use site::anomalies_enter as at;
    // SAFETY: at activate's start ECX is a live anomaly, and the physics world on the stack.
    unsafe {
        let physics = at::arguments(ctx).and_then(|told| told.physics()).expect("anomaly: a physics world");
        Anomaly::of(at::anomaly(ctx).expect("anomaly: which"), ctx.thread()).enter(physics);
    }
}

/// and leaves with it.
pub fn leave(ctx: &mut Context<'_>) {
    // SAFETY: at deactivate's start ECX is a live anomaly.
    unsafe { Anomaly::of(site::anomalies_leave::anomaly(ctx).expect("anomaly: which"), ctx.thread()).leave() }
}

pub fn tick(ctx: &mut Context<'_>) {
    use site::anomalies_tick as at;
    // SAFETY: at tick's start ECX is a live anomaly, and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("anomaly: tick's arguments");
        let anomaly = Anomaly::of(at::anomaly(ctx).expect("anomaly: which"), ctx.thread());
        anomaly.tick(read(told.elapsed()), GameTime(read(told.time())));
    }
}

pub fn register(ctx: &mut Context<'_>) {
    use site::anomalies_register as at;
    // SAFETY: at register_artefacts' start a live anomaly and its world are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("anomaly: register_artefacts' arguments");
        let anomaly = Anomaly::of(told.anomaly().expect("anomaly: which"), ctx.thread());
        anomaly.register(told.world().expect("anomaly: whose world"));
    }
}

pub fn save(ctx: &mut Context<'_>) {
    use site::anomalies_save as at;
    // SAFETY: at serialize's start ECX is what a world saves of a live anomaly, and the writers are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("anomaly: serialize's arguments");
        saved(at::saved(ctx), ctx.thread()).save(told.writer(), told.effects());
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::anomalies_load as at;
    // SAFETY: at deserialize's start ECX is what a world loads of a live anomaly, and the readers are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("anomaly: deserialize's arguments");
        saved(at::saved(ctx), ctx.thread()).load(told.reader(), told.effects(), read(told.context()));
    }
}

pub fn resolve(ctx: &mut Context<'_>) {
    use site::anomalies_resolve as at;
    // SAFETY: at resolve_links' start ECX is what a world has loaded of a live anomaly, and the world is on the stack.
    unsafe {
        let world = at::arguments(ctx).and_then(|told| told.world()).expect("anomaly: whose world");
        saved(at::saved(ctx), ctx.thread()).resolve(world);
    }
}
