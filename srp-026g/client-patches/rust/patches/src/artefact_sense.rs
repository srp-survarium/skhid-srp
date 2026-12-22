//! Patch 111: Sense of Nature (503) and Gifts of Nature (514), the artefact tree's perception
//! skills (docs/notes/artefact-skills.md). Each plays copies of an anomaly artefact's stock birth
//! (its config's particle_on_spawn and sound_on_spawn; content edit artefact-sense-1) on the
//! skilled player's own game only:
//!
//! - Sense of Nature: at every birth this game shows (the stock one's sites), the birth's sound
//!   heard to 75 m (the sound only: the owner, 2026-12-17, "i think just sound is fine");
//! - Gifts of Nature: every 8 s of the match's clock, the birth a little weaker on every artefact
//!   waiting in an anomaly's container.
//!
//! Presentation only, the skilled player's game: nothing the simulation computes or a world holds
//! changes; a spectator's or a replay's game (no local player) and a dead player's play nothing.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use artefact_carry::keeper::Kind;

use crate::vostok::artefact_sense::{Birth, BirthSite, SenseScene, Viewer, for_each_waiting};
use crate::vostok::geometry::WorldPoint;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptParticle, QueryResults, QueryTag, Serial};
use crate::vostok::sound::Emitter;
use crate::vostok::types::GameTime;
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread};

/// Gifts of Nature's period in milliseconds of match time (#4205).
pub const PULSE_MS: u32 = 8_000;

/// A birth's colour: the copy of its kind's stock birth particle (its config's particle_on_spawn).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// emergence_spring: Spring's, the Coil's (its config names Spring's).
    Blue,
    /// emergence_zhivokost_single: Larkspur's, the Rattle's.
    Green,
    /// emergence_onix: Onyx's.
    Orange,
}

impl Colour {
    pub const ALL: [Colour; 3] = [Colour::Blue, Colour::Green, Colour::Orange];

    /// Sponge uses pre_mochalka1 at School and in London. Its Gifts of Nature pulse uses Spring's colour.
    pub fn of(kind: Kind) -> Colour {
        match kind {
            Kind::Spring | Kind::Coil | Kind::Sponge => Colour::Blue,
            Kind::Larkspur | Kind::Rattle => Colour::Green,
            Kind::Onyx => Colour::Orange,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// How many of each colour's pulse copies play at once: every map has at most four artefacts of
/// a kind lying at once (its anomalies' `max_artefacts_count`, maps_tab.md); past four, the
/// nearest four.
pub const PULSES_EACH: usize = 4;
const PARTICLES: usize = Colour::ALL.len() * PULSES_EACH;
// one particles query holds them all
const _: () = assert!(PARTICLES <= resources::PARTICLES_MOST);

/// The particle query's paths: each colour's pulse copies (content edit artefact-sense-1: each a
/// copy of the colour's stock birth).
const PATHS: [&CStr; PARTICLES] = [
    c"fx/artifacts/gifts_of_nature_spring",
    c"fx/artifacts/gifts_of_nature_spring",
    c"fx/artifacts/gifts_of_nature_spring",
    c"fx/artifacts/gifts_of_nature_spring",
    c"fx/artifacts/gifts_of_nature_zhivokost_single",
    c"fx/artifacts/gifts_of_nature_zhivokost_single",
    c"fx/artifacts/gifts_of_nature_zhivokost_single",
    c"fx/artifacts/gifts_of_nature_zhivokost_single",
    c"fx/artifacts/gifts_of_nature_onix",
    c"fx/artifacts/gifts_of_nature_onix",
    c"fx/artifacts/gifts_of_nature_onix",
    c"fx/artifacts/gifts_of_nature_onix",
];

/// The birth's sound heard to 75 m (content edit artefact-sense-1).
const SOUND: &CStr = c"artefacts/artefact_appear_sense";

/// Which of the query's particles a pulse plays: the `slot`th of a colour's.
fn pulse_index(colour: Colour, slot: usize) -> usize {
    colour.index() * PULSES_EACH + slot
}

/// A resource of ours: asked for at the first match frame whose player has either skill, kept for
/// the process once it came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Load<T> {
    Unasked,
    Asked,
    Ready(T),
    /// The query failed (the file is not in the game's data): none this session.
    Missing,
}

static COPIES: GameCell<Load<[KeptParticle; PARTICLES]>> = GameCell::new(Load::Unasked);
static FAR_SOUND: Lock<BirthSound<Emitter>> = Lock::new(BirthSound::Unasked);

/// What the shown match's scene holds of the pulse copies: the particles played in it (each
/// stopped before it plays again and when the scene is left).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    played: u32,
}

impl Shown {
    const NONE: Shown = Shown { played: 0 };

    /// Marks the particle at `index` played; whether it was played before (its instance to stop
    /// first).
    fn play(&mut self, index: usize) -> bool {
        let bit = 1 << index;
        let before = self.played & bit != 0;
        self.played |= bit;
        before
    }
}

static SHOWN: GameCell<Shown> = GameCell::new(Shown::NONE);

/// Gifts of Nature's pulse: the period of the match's clock (its newest time / PULSE_MS) it last
/// flashed in. A rollback plays again up to the newest time, never back past it, so a period
/// flashes once; a new match's clock starts again and its first period flashes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pulse {
    Waiting,
    Flashed(u32),
}

impl Pulse {
    /// The pulse at `now`, and whether it flashes now.
    fn step(self, now: GameTime) -> (Pulse, bool) {
        let period = now.0 / PULSE_MS;
        match self {
            Pulse::Flashed(last) if last == period => (self, false),
            Pulse::Waiting | Pulse::Flashed(_) => (Pulse::Flashed(period), true),
        }
    }
}

static PULSE: GameCell<Pulse> = GameCell::new(Pulse::Waiting);

/// The nearest `N` of what is offered, by the squared distance, nearest first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Nearest<T: Copy, const N: usize> {
    items: [Option<(f32, T)>; N],
}

impl<T: Copy, const N: usize> Nearest<T, N> {
    const EMPTY: Self = Nearest { items: [None; N] };

    fn offer(&mut self, distance: f32, item: T) {
        let at = self.items.iter().position(|kept| kept.is_none_or(|(d, _)| distance < d));
        if let Some(at) = at {
            self.items.copy_within(at..N - 1, at + 1);
            self.items[at] = Some((distance, item));
        }
    }

    fn each(&self) -> impl Iterator<Item = (usize, T)> + '_ {
        self.items.iter().enumerate().filter_map(|(slot, kept)| kept.map(|(_, item)| (slot, item)))
    }
}

fn distance_squared(eye: [f32; 3], point: [f32; 3]) -> f32 {
    (0..3).map(|k| (point[k] - eye[k]) * (point[k] - eye[k])).sum()
}

// The birth hook runs once, even if the sound is still loading. Retain only points and
// times, never a scene or player. The maps' bound is the same as for the particles.
type Pending = Nearest<(GameTime, WorldPoint), PARTICLES>;

enum BirthSound<T> {
    Unasked,
    Loading(Pending),
    Ready(T, Pending),
    Missing,
}

enum SoundEvent<T> {
    Frame(GameTime),
    Birth(GameTime, WorldPoint, f32),
    Loaded(Option<T>),
    StopListening,
}

impl<T> BirthSound<T> {
    /// True asks for the emitter after releasing the lock. A birth can precede the first
    /// eligible frame. A delayed sound must still be within the shortest spawn (1 s).
    fn step(&mut self, event: SoundEvent<T>, mut play: impl FnMut(&T, WorldPoint)) -> bool {
        let ask = matches!(self, Self::Unasked) && matches!(event, SoundEvent::Frame(_) | SoundEvent::Birth(..));
        if ask {
            *self = Self::Loading(Pending::EMPTY);
        }
        match (&mut *self, event) {
            (Self::Loading(queue), SoundEvent::Birth(time, at, distance)) => queue.offer(distance, (time, at)),
            (Self::Loading(queue), SoundEvent::Loaded(sound)) => {
                *self = sound.map_or(Self::Missing, |sound| Self::Ready(sound, *queue));
            }
            (Self::Ready(sound, _), SoundEvent::Birth(_, at, _)) => play(sound, at),
            (Self::Ready(sound, queue), SoundEvent::Frame(now)) if queue.items[0].is_some() => {
                for (_, (time, at)) in queue.each() {
                    if now.since(time) < 1_000 {
                        play(sound, at);
                    }
                }
                *queue = Pending::EMPTY;
            }
            (Self::Loading(queue) | Self::Ready(_, queue), SoundEvent::StopListening) if queue.items[0].is_some() => {
                *queue = Pending::EMPTY;
            }
            _ => {}
        }
        ask
    }
}

fn listen(thread: &Thread, world: &GameWorld<'_>, event: SoundEvent<Emitter>) {
    if FAR_SOUND.with(thread, |state| state.step(event, |sound, at| world.play_sound_at(sound, at))) {
        resources::query_composite(thread, SOUND, Serial::FIRST, crate::vostok::artefact_sense_on_loaded_entry());
    }
}

fn stop_listening(thread: &Thread) {
    FAR_SOUND.with(thread, |state| state.step(SoundEvent::StopListening, |_, _| {}));
}

/// Ask for each skill's resources on its first eligible frame.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let viewer = world.local_viewer();
    if let Some(now) = viewer.filter(|v| v.skills.sense_of_nature()).and_then(|_| world.newest_time()) {
        listen(thread, &world, SoundEvent::Frame(now));
    } else {
        stop_listening(thread);
    }
    if let Some(viewer) = viewer.filter(|v| v.skills.gifts_of_nature()) {
        if COPIES.get(thread) == Load::Unasked {
            COPIES.set(thread, Load::Asked);
            resources::query_particles(thread, &PATHS, crate::vostok::artefact_sense_on_loaded_entry());
        }
        pulse(thread, &world, viewer);
    }
    Flow::Continue
}

/// Every PULSE_MS of the match's clock, each colour's nearest PULSES_EACH artefacts waiting in the
/// anomalies flash: the pulse copy of their birth at their container.
fn pulse(thread: &Thread, world: &GameWorld<'_>, viewer: Viewer) {
    let Some(now) = world.newest_time() else { return };
    let (next, flash) = PULSE.get(thread).step(now);
    PULSE.set(thread, next);
    let Load::Ready(particles) = COPIES.get(thread) else { return };
    if !flash {
        return;
    }
    let Some(scene) = SenseScene::of(world, thread) else { return };
    let mut nearest = [Nearest::<[f32; 16], PULSES_EACH>::EMPTY; 3];
    for_each_waiting(thread, |kind, transform| {
        let distance = distance_squared(viewer.eye, [transform[12], transform[13], transform[14]]);
        nearest[Colour::of(kind).index()].offer(distance, transform);
    });
    let mut shown = SHOWN.get(thread);
    for colour in Colour::ALL {
        for (slot, transform) in nearest[colour.index()].each() {
            let index = pulse_index(colour, slot);
            let particle = particles[index];
            if shown.play(index) {
                scene.stop(particle);
            }
            scene.play(particle, &transform);
        }
    }
    SHOWN.set(thread, shown);
}

/// The stock birth at its site: for a player with Sense of Nature, its sound heard to 75 m.
fn birth(ctx: &Context<'_>, site: BirthSite) {
    let Some(birth) = Birth::at(ctx, site) else { return };
    let world = birth.world();
    let Some(viewer) = world.local_viewer().filter(|v| v.skills.sense_of_nature()) else { return };
    let Some(now) = world.newest_time() else { return };
    let distance = distance_squared(viewer.eye, birth.point.coordinates());
    listen(ctx.thread(), world, SoundEvent::Birth(now, birth.point, distance));
}

pub fn on_spring_birth(ctx: &mut Context<'_>) -> Flow<NoExit> {
    birth(ctx, BirthSite::Spring);
    Flow::Continue
}

pub fn on_lifebone_birth(ctx: &mut Context<'_>) -> Flow<NoExit> {
    birth(ctx, BirthSite::Lifebone);
    Flow::Continue
}

pub fn on_onyx_birth(ctx: &mut Context<'_>) -> Flow<NoExit> {
    birth(ctx, BirthSite::Onyx);
    Flow::Continue
}

pub fn on_rattle_birth(ctx: &mut Context<'_>) -> Flow<NoExit> {
    birth(ctx, BirthSite::Rattle);
    Flow::Continue
}

/// The match's scene is left: every pulse copy it was given out of it, the pulse forgotten (the
/// next match starts its own).
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    stop_listening(thread);
    let shown = SHOWN.get(thread);
    SHOWN.set(thread, Shown::NONE);
    PULSE.set(thread, Pulse::Waiting);
    let (Load::Ready(particles), Some(world)) = (COPIES.get(thread), GameWorld::at_deactivate(ctx)) else {
        return Flow::Continue;
    };
    let Some(scene) = SenseScene::of(&world, thread) else { return Flow::Continue };
    for (index, particle) in particles.iter().enumerate() {
        if shown.played & (1 << index) != 0 {
            scene.stop(*particle);
        }
    }
    Flow::Continue
}

/// A query of ours came back (on the game's thread): the particles or the sound.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    match results.arrived(tag) {
        Arrived::Particles(arrived) => match arrived.all::<PARTICLES>() {
            Some(particles) => COPIES.set(thread, Load::Ready(particles)),
            None => {
                log::line(&[Text("artefact_sense: the pulse's copies of the birth did not load; Gifts of Nature shows nothing this session")]);
                COPIES.set(thread, Load::Missing);
            }
        },
        Arrived::Track(_, sound) => {
            let missing = sound.is_none();
            FAR_SOUND.with(thread, |state| state.step(SoundEvent::Loaded(sound), |_, _| {}));
            if missing {
                log::line(&[Text("artefact_sense: the far birth sound did not load; Sense of Nature is silent this session")]);
            }
        }
        // this callback is only these two queries'
        Arrived::Bus(_) | Arrived::Effects(_) | Arrived::Assets(_) | Arrived::Model(..) | Arrived::Particle(..) | Arrived::Data(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_birth_can_request_the_sound_and_only_recent_births_play_once_on_arrival() {
        let mut state = BirthSound::Unasked;
        let first = WorldPoint::parse([2., 1., 0.]).unwrap();
        let next = WorldPoint::parse([3., 1., 0.]).unwrap();
        let mut played = Vec::new();
        let mut play = |sound: &u32, at| played.push((*sound, at));
        assert!(state.step(SoundEvent::Birth(GameTime(100), first, 5.), &mut play));
        assert!(!state.step(SoundEvent::Birth(GameTime(150), next, 10.), &mut play));
        assert!(!state.step(SoundEvent::Loaded(Some(3)), &mut play));
        assert!(!state.step(SoundEvent::Frame(GameTime(1100)), &mut play));
        assert!(!state.step(SoundEvent::Frame(GameTime(1100)), &mut play));
        assert_eq!(played, [(3, next)]);
    }

    #[test]
    fn a_birth_never_leaks_to_the_next_life_or_match() {
        let point = WorldPoint::parse([1., 0., 0.]).unwrap();
        for leave_before_load in [false, true] {
            let mut state = BirthSound::Unasked;
            let mut silent = |_: &u32, _| panic!("played a previous life’s birth");
            assert!(state.step(SoundEvent::Frame(GameTime(50)), &mut silent));
            state.step(SoundEvent::Birth(GameTime(100), point, 1.), &mut silent);
            if leave_before_load {
                state.step(SoundEvent::StopListening, &mut silent);
            }
            state.step(SoundEvent::Loaded(Some(3)), &mut silent);
            if !leave_before_load {
                state.step(SoundEvent::StopListening, &mut silent);
            }
            assert!(!state.step(SoundEvent::Frame(GameTime(150)), &mut silent));
        }
    }

    #[test]
    fn every_pulse_copy_has_its_own_particle_of_its_colour() {
        let mut seen = [false; PARTICLES];
        for colour in Colour::ALL {
            let stock = ["spring", "zhivokost_single", "onix"][colour.index()];
            for slot in 0..PULSES_EACH {
                let index = pulse_index(colour, slot);
                assert!(!seen[index], "{colour:?} {slot}");
                seen[index] = true;
                assert_eq!(PATHS[index].to_str().unwrap(), format!("fx/artifacts/gifts_of_nature_{stock}"));
            }
        }
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn colours_follow_each_kind_s_stock_birth() {
        assert_eq!(Colour::of(Kind::Spring), Colour::Blue);
        assert_eq!(Colour::of(Kind::Coil), Colour::Blue);
        assert_eq!(Colour::of(Kind::Larkspur), Colour::Green);
        assert_eq!(Colour::of(Kind::Rattle), Colour::Green);
        assert_eq!(Colour::of(Kind::Onyx), Colour::Orange);
    }

    #[test]
    fn the_pulse_flashes_once_a_period_and_again_in_a_new_match() {
        let (pulse, flash) = Pulse::Waiting.step(GameTime(50));
        assert_eq!((pulse, flash), (Pulse::Flashed(0), true));
        let (pulse, flash) = pulse.step(GameTime(7_999));
        assert_eq!((pulse, flash), (Pulse::Flashed(0), false));
        let (pulse, flash) = pulse.step(GameTime(8_000));
        assert_eq!((pulse, flash), (Pulse::Flashed(1), true));
        let (pulse, flash) = pulse.step(GameTime(15_999));
        assert_eq!((pulse, flash), (Pulse::Flashed(1), false));
        let (pulse, flash) = pulse.step(GameTime(16_000));
        assert_eq!((pulse, flash), (Pulse::Flashed(2), true));
        // a late join or another match: the clock starts again, its first period flashes
        let (pulse, flash) = pulse.step(GameTime(50));
        assert_eq!((pulse, flash), (Pulse::Flashed(0), true));
    }

    #[test]
    fn a_pulse_copy_played_before_is_stopped_first() {
        let mut shown = Shown::NONE;
        assert!(!shown.play(pulse_index(Colour::Orange, 3)));
        assert!(!shown.play(pulse_index(Colour::Blue, 0)));
        assert!(shown.play(pulse_index(Colour::Orange, 3)));
        assert_eq!(shown.played.count_ones(), 2);
    }

    #[test]
    fn the_nearest_are_kept_nearest_first() {
        let mut nearest = Nearest::<u8, 4>::EMPTY;
        for (distance, item) in [(9.0, 1), (1.0, 2), (25.0, 3), (4.0, 4), (16.0, 5), (0.5, 6)] {
            nearest.offer(distance, item);
        }
        let kept: [Option<u8>; 4] = core::array::from_fn(|slot| nearest.items[slot].map(|(_, item)| item));
        assert_eq!(kept, [Some(6), Some(2), Some(4), Some(1)]);
        let mut few = Nearest::<u8, 4>::EMPTY;
        few.offer(3.0, 7);
        assert_eq!(few.each().collect::<Vec<_>>(), [(0, 7)]);
    }
}
