//! Patch 111: Sense of Nature (503) and Gifts of Nature (514), the artefact tree's perception
//! skills (docs/notes/artefact-skills.md). Each plays copies of an anomaly artefact's stock birth
//! (its config's particle_on_spawn and sound_on_spawn; content edit artefact-sense-1) on the
//! skilled player's own game only:
//!
//! - Sense of Nature: at every birth this game shows (the stock one's sites), the birth three
//!   times as large at the container and its sound heard to 75 m;
//! - Gifts of Nature: every 12 s of the match's clock, the birth a little weaker on every artefact
//!   waiting in an anomaly's container.
//!
//! Presentation only, the skilled player's game: nothing the simulation computes or a world holds
//! changes; a spectator's or a replay's game (no local player) and a dead player's play nothing.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use artefact_carry::keeper::Kind;

use crate::vostok::artefact_sense::{Birth, BirthSite, SenseScene, Viewer, for_each_waiting};
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptParticle, QueryResults, QueryTag, Serial};
use crate::vostok::sound::Emitter;
use crate::vostok::types::GameTime;
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread};

/// Gifts of Nature's period (the owner, 2026-12-17: "flash every 12s"), ms of the match's clock.
pub const PULSE_MS: u32 = 12_000;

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

    /// The Sponge (its own pre_mochalka1), never born of an anomaly (only the Keeper's hidden pool
    /// has it, which spawns none), takes Spring's.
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

/// How many of each colour's copies play at once: a birth's (two births of a colour within its
/// seconds are rare; a third takes the older one's), and a pulse's (every map has at most four
/// artefacts of a kind lying at once: its anomalies' `max_artefacts_count`, maps_tab.md; past
/// four, the nearest four).
pub const BIRTHS_EACH: usize = 2;
pub const PULSES_EACH: usize = 4;
const PARTICLES: usize = Colour::ALL.len() * (BIRTHS_EACH + PULSES_EACH);
// one particles query holds them all
const _: () = assert!(PARTICLES <= resources::PARTICLES_MOST);

/// The particle query's paths: each colour's birth copies, then each colour's pulse copies
/// (content edit artefact-sense-1: each a copy of the colour's stock birth).
const PATHS: [&CStr; PARTICLES] = [
    c"fx/artifacts/sense_of_nature_spring",
    c"fx/artifacts/sense_of_nature_spring",
    c"fx/artifacts/sense_of_nature_zhivokost_single",
    c"fx/artifacts/sense_of_nature_zhivokost_single",
    c"fx/artifacts/sense_of_nature_onix",
    c"fx/artifacts/sense_of_nature_onix",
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

/// Which of the query's particles plays a copy: a birth's or a pulse's of a colour, the nth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Instance {
    Birth(Colour, usize),
    Pulse(Colour, usize),
}

impl Instance {
    fn index(self) -> usize {
        match self {
            Instance::Birth(colour, slot) => colour.index() * BIRTHS_EACH + slot,
            Instance::Pulse(colour, slot) => Colour::ALL.len() * BIRTHS_EACH + colour.index() * PULSES_EACH + slot,
        }
    }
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
static FAR_SOUND: Lock<Load<Emitter>> = Lock::new(Load::Unasked);

/// What the shown match's scene holds of the copies: the particles played in it (each stopped
/// before it plays again and when the scene is left), and each colour's birth copy to play next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    played: u32,
    next_birth: [usize; 3],
}

impl Shown {
    const NONE: Shown = Shown { played: 0, next_birth: [0; 3] };

    /// The copy a birth of `colour` plays: each colour's birth copies in turn.
    fn birth(&mut self, colour: Colour) -> Instance {
        let slot = self.next_birth[colour.index()];
        self.next_birth[colour.index()] = (slot + 1) % BIRTHS_EACH;
        Instance::Birth(colour, slot)
    }

    /// Marks `copy` played; whether it was played before (its instance to stop first).
    fn play(&mut self, copy: Instance) -> bool {
        let bit = 1 << copy.index();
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

fn distance_squared(eye: [f32; 3], transform: &[f32; 16]) -> f32 {
    (0..3).map(|k| (transform[12 + k] - eye[k]) * (transform[12 + k] - eye[k])).sum()
}

/// Asks for the copies (both queries call back on this, the game's thread).
fn ask(thread: &Thread) {
    if COPIES.get(thread) == Load::Unasked {
        COPIES.set(thread, Load::Asked);
        resources::query_particles(thread, &PATHS, crate::vostok::artefact_sense_on_loaded_entry());
    }
    let sound = FAR_SOUND.with(thread, |load| match load {
        Load::Unasked => {
            *load = Load::Asked;
            true
        }
        Load::Asked | Load::Ready(_) | Load::Missing => false,
    });
    if sound {
        resources::query_composite(thread, SOUND, Serial::FIRST, crate::vostok::artefact_sense_on_loaded_entry());
    }
}

/// A match frame after the simulation's move: the copies asked for at the first one whose player
/// has either skill; Gifts of Nature's pulse.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let Some(viewer) = world.local_viewer() else { return Flow::Continue };
    if viewer.skills.sense_of_nature() || viewer.skills.gifts_of_nature() {
        ask(thread);
    }
    if viewer.skills.gifts_of_nature() {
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
        nearest[Colour::of(kind).index()].offer(distance_squared(viewer.eye, &transform), transform);
    });
    let mut shown = SHOWN.get(thread);
    for colour in Colour::ALL {
        for (slot, transform) in nearest[colour.index()].each() {
            let copy = Instance::Pulse(colour, slot);
            let particle = particles[copy.index()];
            if shown.play(copy) {
                scene.stop(particle);
            }
            scene.play(particle, &transform);
        }
    }
    SHOWN.set(thread, shown);
}

/// The stock birth at its site: for a player with Sense of Nature, its copy three times as large
/// at the container and its sound heard to 75 m.
fn birth(ctx: &Context<'_>, site: BirthSite) {
    let Some(birth) = Birth::at(ctx, site) else { return };
    if !birth.world().local_viewer().is_some_and(|viewer| viewer.skills.sense_of_nature()) {
        return;
    }
    let thread = ctx.thread();
    let Some(scene) = SenseScene::of(birth.world(), thread) else { return };
    let transform = birth.transform();
    if let Load::Ready(particles) = COPIES.get(thread) {
        let mut shown = SHOWN.get(thread);
        let copy = shown.birth(Colour::of(birth.kind()));
        if shown.play(copy) {
            scene.stop(particles[copy.index()]);
        }
        scene.play(particles[copy.index()], &transform);
        SHOWN.set(thread, shown);
    }
    FAR_SOUND.with(thread, |load| {
        if let Load::Ready(sound) = load {
            scene.sound(sound, &transform);
        }
    });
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

/// The match's scene is left: every copy it was given out of it, the pulse and the turns
/// forgotten (the next match starts its own).
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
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
                log::line(&[Text("artefact_sense: the copies of the birth did not load; none this session")]);
                COPIES.set(thread, Load::Missing);
            }
        },
        Arrived::Track(_, sound) => {
            let missing = sound.is_none();
            FAR_SOUND.with(thread, |load| *load = sound.map_or(Load::Missing, Load::Ready));
            if missing {
                log::line(&[Text("artefact_sense: the far birth sound did not load; Sense of Nature is silent this session")]);
            }
        }
        // this callback is only these two queries'
        Arrived::Bus(_) | Arrived::Effects(_) | Arrived::Assets(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_copy_has_its_own_particle_of_its_colour() {
        let mut seen = [false; PARTICLES];
        for colour in Colour::ALL {
            let stock = ["spring", "zhivokost_single", "onix"][colour.index()];
            for (copy, prefix) in (0..BIRTHS_EACH).map(|s| (Instance::Birth(colour, s), "sense_of_nature_"))
                .chain((0..PULSES_EACH).map(|s| (Instance::Pulse(colour, s), "gifts_of_nature_")))
            {
                let index = copy.index();
                assert!(!seen[index], "{copy:?}");
                seen[index] = true;
                assert_eq!(PATHS[index].to_str().unwrap(), format!("fx/artifacts/{prefix}{stock}"), "{copy:?}");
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
        let (pulse, flash) = pulse.step(GameTime(11_999));
        assert_eq!((pulse, flash), (Pulse::Flashed(0), false));
        let (pulse, flash) = pulse.step(GameTime(12_000));
        assert_eq!((pulse, flash), (Pulse::Flashed(1), true));
        let (pulse, flash) = pulse.step(GameTime(23_950));
        assert_eq!((pulse, flash), (Pulse::Flashed(1), false));
        // a late join or another match: the clock starts again, its first period flashes
        let (pulse, flash) = pulse.step(GameTime(50));
        assert_eq!((pulse, flash), (Pulse::Flashed(0), true));
    }

    #[test]
    fn births_take_their_colour_s_copies_in_turn_and_stop_a_played_one_first() {
        let mut shown = Shown::NONE;
        let first = shown.birth(Colour::Orange);
        assert_eq!(first, Instance::Birth(Colour::Orange, 0));
        assert!(!shown.play(first));
        let second = shown.birth(Colour::Orange);
        assert_eq!(second, Instance::Birth(Colour::Orange, 1));
        assert!(!shown.play(second));
        assert_eq!(shown.birth(Colour::Blue), Instance::Birth(Colour::Blue, 0));
        let third = shown.birth(Colour::Orange);
        assert_eq!(third, first);
        assert!(shown.play(third));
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
