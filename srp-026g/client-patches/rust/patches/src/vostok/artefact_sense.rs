//! Sense of Nature (503) and Gifts of Nature (514), patch 111 (artefact-skills.md): an anomaly's
//! artefact born as this game shows it, the skills of this game's own player, and the world scene
//! this game plays their copies of the birth in. Presentation only: what is read is where an
//! artefact lies and its state, as every game has them; nothing of the world is written.
//!
//! The birth is the stock one: each artefact class's client update (update_client_state, the four
//! template copies 0x25EBB0, 0x25F100, 0x25F640, 0x25FB80, called by base_game_scene::tick
//! 0x23DD47 every frame on the game's thread) at the transition of its artefact into state 1 (the
//! anomaly's spawn, artefact_base::start_spawn_in_container 0x313522) gets its container's
//! transform (the project +1D88h's container by the artefact's +284h, its get_transform), adds the
//! model, plays the config's particle_on_spawn with that transform and sound_on_spawn at its
//! translation (game_world::play_sound 0x25B940), and only then writes the state it showed. The
//! sites are right after the sound, where every game that shows the birth passes once a birth.

use super::carry_runtime::{Bones, Scene};
use super::context::Context;
use super::geometry::WorldPoint;
use super::hook::Thread;
use super::resources::KeptParticle;
use super::sound::Emitter;
use super::world::{GameWorld, floats, read};
use crate::artefact_skills::Skills;
use crate::raw;
use artefact_carry::keeper::Kind;

/// Which class's client update a birth's site is in (update_client_state's four copies: the
/// Sponge and the Coil are Rattle's object, drawn by Rattle's update).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BirthSite {
    Spring,
    Lifebone,
    Onyx,
    Rattle,
}

/// An artefact's birth this game has just shown: its kind and its container's transform (the
/// stock birth's).
pub struct Birth<'t> {
    world: GameWorld<'t>,
    kind: Kind,
    transform: [f32; 16],
}

impl<'t> Birth<'t> {
    /// The birth at its site.
    pub fn at(ctx: &'t Context<'_>, site: BirthSite) -> Option<Birth<'t>> {
        // SAFETY: each site's EBX is its class's client callback, alive for its update (the
        // site's type gives its artefact's offset), and ESP its frame, whose +60h is the
        // container's transform get_transform wrote before the stock birth played with it.
        let (client, item, frame) = unsafe {
            match site {
                BirthSite::Spring => {
                    let c = raw::site::sense_spring_birth::client(ctx)?;
                    (c.callback(), c.base(), raw::site::sense_spring_birth::frame(ctx)?)
                }
                BirthSite::Lifebone => {
                    let c = raw::site::sense_lifebone_birth::client(ctx)?;
                    (c.callback(), c.base(), raw::site::sense_lifebone_birth::frame(ctx)?)
                }
                BirthSite::Onyx => {
                    let c = raw::site::sense_onyx_birth::client(ctx)?;
                    (c.callback(), c.base(), raw::site::sense_onyx_birth::frame(ctx)?)
                }
                BirthSite::Rattle => {
                    let c = raw::site::sense_rattle_birth::client(ctx)?;
                    (c.callback(), c.base(), raw::site::sense_rattle_birth::frame(ctx)?)
                }
            }
        };
        // SAFETY: the client's world (+0Ch, the update's own), the artefact's vtable (its kind)
        // and the frame's 16 f32, all alive for the update.
        let (world, kind, transform) = unsafe {
            (client.world()?, super::artefact::kind(item.item())?, floats(frame.transform().value()))
        };
        Some(Birth { world: GameWorld::of(world, ctx.thread()), kind, transform })
    }

    pub fn world(&self) -> &GameWorld<'t> {
        &self.world
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn transform(&self) -> [f32; 16] {
        self.transform
    }
}

/// This game's own player as these skills see it: its current kit's packed artefact skills and
/// where its eyes are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewer {
    pub skills: Skills,
    pub eye: [f32; 3],
}

impl GameWorld<'_> {
    /// This game's own player, for what the game shows it: its place's current kit's player (each
    /// kit of a place is a player object of its own; the network client's local player may be an
    /// earlier kit's, effect.rs viewer_artefact_skills), its packed skills (modifier 40) and its
    /// eye, while it is alive. None without a local player (a spectator's game, a replay) and
    /// while it is dead.
    pub fn local_viewer(&self) -> Option<Viewer> {
        let local = self.network_client()?.local_player()?;
        // SAFETY: the local player's world core (0 without one).
        let core = unsafe { local.this.world_core() };
        let current = super::medical::Player::in_core(local.thread, core, local.place());
        let player = current.as_ref().map_or(local.this, |current| current.get().get());
        // SAFETY: the live player's alive byte and its computed eye matrix (16 f32).
        let (alive, eye): (u8, [f32; 16]) = unsafe { (read(player.alive()), floats(player.eye())) };
        if alive == 0 {
            return None;
        }
        Some(Viewer { skills: super::artefact_skills::skills(player), eye: [eye[12], eye[13], eye[14]] })
    }
}

/// The world scene and the sound scene a game world draws and plays in (the artefacts' clients'
/// renderer and scene, `[[[world+9Ch]+5360h]+200064h]` and world+4; play_sound's world).
pub struct SenseScene<'t> {
    scene: Scene,
    world: raw::GameWorld,
    _thread: &'t Thread,
}

impl<'t> SenseScene<'t> {
    pub fn of(world: &GameWorld<'t>, thread: &'t Thread) -> Option<SenseScene<'t>> {
        // SAFETY: the live game world of the hook, its game's renderer and its scene.
        let scene = unsafe { Scene::of_world(world.this) }?;
        Some(SenseScene { scene, world: world.this, _thread: thread })
    }

    /// `particle` played once at `transform` (row-major, its translation the fourth row), as the
    /// stock birth plays its particle (no body: its emitters start at the matrix's origin).
    pub fn play(&self, particle: KeptParticle, transform: &[f32; 16]) {
        // SAFETY: a particle system kept for the process; the live scene.
        unsafe { self.scene.play_particle(particle.0, transform, Bones::NONE) }
    }

    /// The scene's instance of `particle` removed (nothing when it has none: a finished one).
    pub fn stop(&self, particle: KeptParticle) {
        // SAFETY: as play.
        unsafe { self.scene.stop_particle(particle.0) }
    }

    /// `sound` played once at the translation of `transform`, a point sound of the world's
    /// scene, as the stock birth plays its own (heard as far as its spl preset carries).
    pub fn sound(&self, sound: &Emitter, transform: &[f32; 16]) {
        let Some(at) = WorldPoint::parse([transform[12], transform[13], transform[14]]) else { return };
        let slot = sound.handle().address();
        // SAFETY: the live game world, on the game's thread (its own sounds play there);
        // play_sound takes a reference of the emitter for the call, the proxy it makes its own;
        // the point is three f32.
        unsafe { raw::engine_world_play_sound(Some(self.world), &slot, at.coordinates().as_ptr()) }
    }
}

/// Each artefact waiting in an anomaly's container of the world the hook's game shows: its kind
/// and its container's transform ([`super::world::ArtefactPlace::waiting`]).
pub fn for_each_waiting(thread: &Thread, mut visit: impl FnMut(Kind, [f32; 16])) {
    super::world::for_each_artefact_place(thread, |place| {
        if let Some((kind, transform)) = place.waiting() {
            visit(kind, transform);
        }
    });
}
