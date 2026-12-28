//! Patch 619's fires and smokes (docs/notes/client_patch.md): what a row of the mission's table of things in two
//! states shows and sounds like, the flame of a map's bonfire and its crackle or the smoke grenade's cloud played again
//! and again while such a row is on, and the thin smoke over a set that has been destroyed. Nothing is computed with:
//! the bots' eyes are told of a smoke by the match server, and nothing of the thin one over a wreck.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::SCENERY;

use crate::vostok::artefact_hunt::ArtefactScene;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptParticle, Serial};
use crate::vostok::sound::{Emitter, Voice};
use crate::vostok::world::GameWorld;
use crate::vostok::{Lock, Thread, mission_scenery_on_loaded_entry};

const ROWS: usize = SCENERY as usize;

/// A map's bonfire: its flame goes on by itself.
const FLAME: &CStr = c"fx/lights/bonfire";
/// What a map's fire sounds like.
const CRACKLE: &CStr = c"scapes/lobby/fire";
/// The smoke grenade's cloud, the one that the bots' eyes are told of. It is thrown once, so a smoke plays it again.
const SMOKE: &CStr = c"fx/explosions/smoke_grenade";
/// A map's exhaust smoke, thin and without end: over a wreck.
const WISP: &CStr = c"fx/environment/disel_smoke";
/// From one play of a smoke to the next, ms: its cloud is whole from 0.7 s to 17.5 s after it begins (the game's
/// data), so the next is whole before this one thins.
const SMOKE_AGAIN_MS: u32 = 14_500;
/// The plays of one row that can stand at once: a new one comes while the last is still thick.
const PLAYS: usize = 2;

// A play lasts 29 s (the game's data), so the play that is begun again has ended: no puff is cut off.
const _: () = assert!(SMOKE_AGAIN_MS as usize * PLAYS >= 29_000);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    Fire,
    Smoke,
    Wisp,
}

impl Effect {
    const ALL: [Effect; 3] = [Effect::Fire, Effect::Smoke, Effect::Wisp];

    fn path(self) -> &'static CStr {
        match self {
            Effect::Fire => FLAME,
            Effect::Smoke => SMOKE,
            Effect::Wisp => WISP,
        }
    }
}

/// An effect that is to be seen of a row, and where.
#[derive(Clone, Copy)]
pub struct Wanted {
    pub effect: Effect,
    pub at: WorldPoint,
}

/// An asset: asked for when it is first to be seen, kept for the process.
enum Asset<T> {
    Unasked,
    Asked,
    Ready(T),
    /// Not in the game's data.
    Missing,
}

/// A row's effect that is on.
struct Running {
    effect: Effect,
    /// The simulation's time at its first play, ms.
    since: u32,
    /// How many plays have been due.
    played: u32,
    /// What of it has been played: only that is taken out of the scene.
    in_scene: [Option<KeptParticle>; PLAYS],
    crackle: Option<Voice>,
}

impl Running {
    /// Nothing of it played yet.
    fn begun(effect: Effect, since: u32) -> Running {
        Running { effect, since, played: 0, in_scene: [None; PLAYS], crackle: None }
    }
}

/// A particle system stands at one place at a time, so each row has its own, of each effect and each play.
pub const INSTANCES: usize = Effect::ALL.len() * ROWS * PLAYS;

fn instance(effect: Effect, row: usize, play: usize) -> usize {
    (effect as usize * ROWS + row) * PLAYS + play
}

/// What is kept of the effects' assets.
struct Effects {
    particles: [Asset<KeptParticle>; INSTANCES],
    crackle: Asset<Emitter>,
}

static EFFECTS: Lock<Effects> = Lock::new(Effects {
    particles: [const { Asset::Unasked }; INSTANCES],
    crackle: Asset::Unasked,
});

/// Each row's effect that is on. It is taken out of its lock while the scene plays and stops it.
static RUNNING: Lock<[Option<Running>; ROWS]> = Lock::new([const { None }; ROWS]);

fn take_running(thread: &Thread) -> [Option<Running>; ROWS] {
    RUNNING.replace(thread, [const { None }; ROWS])
}

/// Where the effects are seen and heard.
struct Stage<'a, 't> {
    world: &'a GameWorld<'t>,
    scene: &'a ArtefactScene<'t>,
}

/// The scene is made to show and sound what is wanted of each row.
pub fn show<'t>(thread: &'t Thread, world: &GameWorld<'t>, wanted: [Option<Wanted>; ROWS]) {
    // A match without them, and every match that is no mission's, is not touched.
    if wanted.iter().all(Option::is_none) && !is_running(thread) {
        return;
    }
    let Some(now) = world.newest_time() else { return };
    ask(thread, &wanted);
    let Some(scene) = ArtefactScene::of(world, thread) else { return };
    let stage = Stage { world, scene: &scene };
    let mut running = take_running(thread);
    for (row, (running, wanted)) in running.iter_mut().zip(wanted).enumerate() {
        show_row(thread, &stage, running, row, wanted, now.0);
    }
    drop(RUNNING.replace(thread, running));
}

/// The match's scene is left: nothing of ours stays in it.
pub fn end<'t>(thread: &'t Thread, world: &GameWorld<'t>) {
    if !is_running(thread) {
        return;
    }
    let Some(scene) = ArtefactScene::of(world, thread) else { return };
    for running in &mut take_running(thread) {
        end_row(&scene, running);
    }
}

fn is_running(thread: &Thread) -> bool {
    RUNNING.with(thread, |running| running.iter().any(Option::is_some))
}

/// One row brought to what is wanted of it.
fn show_row(thread: &Thread, stage: &Stage<'_, '_>, row_running: &mut Option<Running>, row: usize,
            wanted: Option<Wanted>, now: u32) {
    if row_running.as_ref().map(|running| running.effect) != wanted.map(|wanted| wanted.effect) {
        end_row(stage.scene, row_running);
    }
    let Some(Wanted { effect, at }) = wanted else { return };
    let (since, played) = row_running.as_ref().map_or((now, 0), |running| (running.since, running.played));
    // A fire and a wisp go on by themselves, a smoke is played once more after every interval.
    let due = match effect {
        Effect::Fire | Effect::Wisp => 1,
        Effect::Smoke => 1 + now.saturating_sub(since) / SMOKE_AGAIN_MS,
    };
    if due > played {
        let play = (due - 1) as usize % PLAYS;
        let Some(particle) = particle(thread, instance(effect, row, play)) else { return };
        let running = row_running.get_or_insert(Running::begun(effect, since));
        // What is left of its last play goes.
        if let Some(last) = running.in_scene[play].replace(particle) {
            stage.scene.stop(last);
        }
        stage.scene.play(particle, at.coordinates());
        running.played = due;
    }
    if effect == Effect::Fire
        && let Some(running) = row_running
        && running.crackle.is_none()
        && let Some(crackle) = crackle(thread)
    {
        running.crackle = stage.world.loop_sound_at(&crackle, at);
    }
}

fn end_row(scene: &ArtefactScene<'_>, row_running: &mut Option<Running>) {
    let Some(Running { in_scene, .. }) = row_running.take() else { return };
    for particle in in_scene.into_iter().flatten() {
        scene.stop(particle);
    }
}

fn particle(thread: &Thread, instance: usize) -> Option<KeptParticle> {
    EFFECTS.with(thread, |effects| match effects.particles[instance] {
        Asset::Ready(particle) => Some(particle),
        Asset::Unasked | Asset::Asked | Asset::Missing => None,
    })
}

fn crackle(thread: &Thread) -> Option<Emitter> {
    EFFECTS.with(thread, |effects| match &effects.crackle {
        Asset::Ready(crackle) => Some(crackle.clone()),
        Asset::Unasked | Asset::Asked | Asset::Missing => None,
    })
}

fn serial(instance: usize) -> Serial {
    (0..instance).fold(Serial::FIRST, |serial, _| serial.next())
}

/// Each asset is asked for once: the crackle, and a row's particles when it first has the effect.
fn ask(thread: &Thread, wanted: &[Option<Wanted>; ROWS]) {
    for (row, wanted) in wanted.iter().enumerate() {
        let Some(Wanted { effect, .. }) = *wanted else { continue };
        for play in 0..PLAYS {
            let instance = instance(effect, row, play);
            let unasked = EFFECTS.with(thread, |effects| {
                let unasked = matches!(effects.particles[instance], Asset::Unasked);
                if unasked {
                    effects.particles[instance] = Asset::Asked;
                }
                unasked
            });
            if unasked {
                resources::query_particle(thread, effect.path(), serial(instance), mission_scenery_on_loaded_entry());
            }
        }
        let unasked = effect == Effect::Fire && EFFECTS.with(thread, |effects| {
            let unasked = matches!(effects.crackle, Asset::Unasked);
            if unasked {
                effects.crackle = Asset::Asked;
            }
            unasked
        });
        if unasked {
            resources::query_composite(thread, CRACKLE, Serial::FIRST, mission_scenery_on_loaded_entry());
        }
    }
}

/// A query of a particle system or of the crackle came back.
pub fn on_loaded(thread: &Thread, arrived: Arrived) {
    let loaded = match arrived {
        Arrived::Track(_, crackle) => {
            let loaded = crackle.is_some();
            EFFECTS.with(thread, |effects| effects.crackle = crackle.map_or(Asset::Missing, Asset::Ready));
            loaded
        }
        Arrived::Particle(arrived, particle) => {
            let Some(instance) = (0..INSTANCES).find(|&instance| serial(instance) == arrived) else { return };
            let loaded = particle.is_some();
            EFFECTS.with(thread, |effects| {
                effects.particles[instance] = particle.map_or(Asset::Missing, Asset::Ready);
            });
            loaded
        }
        _ => return,
    };
    if !loaded {
        log::line(&[Text("mission effects: a fire's, a smoke's or a wisp's asset did not load, so it is not all there")]);
    }
}
