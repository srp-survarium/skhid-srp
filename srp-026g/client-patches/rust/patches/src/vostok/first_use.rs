//! What a match's first fight draws for the first time, drawn before the match is seen (patch 578,
//! first_use; client_patch.md section 3.162).
//!
//! - `first_use.particle_asked`: particle_system_instance_cook::translate_query (0x3621C0) about to
//!   ask for its instance's particle system: the path of every particle system a load makes an
//!   instance of. [`asked`].
//! - [`Stage`]: the match's scene and the place before the map's camera, where a system of ours is
//!   played and taken out again as the game's own are (scene_renderer::play_particle_system 0x22660,
//!   remove_particle_system_instance 0x229D0); and the world's hud, whose movie draws its screen
//!   effects (the pain's red edges, the blood drips, the grenade's flash) while it is told to.

use core::sync::atomic::{AtomicU32, Ordering};

use super::carry_runtime::{Bones, Scene};
use super::context::Context;
use super::hook::Thread;
use super::hud_input::Hud;
use super::resources::KeptParticle;
use super::world::floats;
use crate::raw;

/// The longest path read, its NUL counted: the resource manager's own paths are at most 260.
const PATH_MOST: usize = 260;

/// A particle system's path as the cook's request names it, read once.
pub struct AskedPath {
    bytes: [u8; PATH_MOST],
    len: usize,
}

impl AskedPath {
    /// The path with its NUL.
    pub fn with_nul(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// The path of the particle system an instance's cook asks for (`first_use.particle_asked`); none
/// for a path longer than the resource manager's.
pub fn asked(ctx: &Context<'_>) -> Option<AskedPath> {
    // SAFETY: the site's ESP, translate_query's one request; its path the parent query's own C
    // string, alive for the call, read byte by byte to its NUL (the arena has no strlen).
    unsafe {
        let path = raw::site::first_use_particle_asked::frame(ctx)?.request().path();
        if path.is_null() {
            return None;
        }
        let mut bytes = [0; PATH_MOST];
        for (at, byte) in bytes.iter_mut().enumerate() {
            *byte = path.add(at).read_volatile();
            if *byte == 0 {
                return Some(AskedPath { bytes, len: at + 1 });
            }
        }
        None
    }
}

/// How far before the map's camera the systems are played, m: past the near plane, nearer than
/// anything the map's camera looks at, at every system's nearest level of detail.
const BEFORE_CAMERA: f32 = 3.0;

/// The game world's scene and hud, and the place before its camera where systems of ours are played.
pub struct Stage<'t> {
    scene: Scene,
    place: [f32; 16],
    hud: Hud<'t>,
}

impl<'t> Stage<'t> {
    /// On the game's thread, for a world whose level is in its scenes (patch 499's built match, shown
    /// or closing): none before the engine has its game.
    pub fn of_game(_: &'t Thread) -> Option<Stage<'t>> {
        // SAFETY: the engine world's game and the world inside it, alive on the game's thread from
        // the game's making to its end; the world's camera director's transform (row vectors:
        // right, up, forward, place), which set_game_project placed at the map's camera; its hud,
        // inside it.
        unsafe {
            let world = raw::image::engine_world().world()?.game()?.world();
            let scene = Scene::of_world(world)?;
            let camera = floats::<16>(world.camera()?.view());
            let mut place = [0.0; 16];
            (place[0], place[5], place[10], place[15]) = (1.0, 1.0, 1.0, 1.0);
            for axis in 0..3 {
                place[12 + axis] = camera[12 + axis] + BEFORE_CAMERA * camera[8 + axis];
            }
            Some(Stage { scene, place, hud: Hud::of(world.ui()) })
        }
    }

    /// Plays `system` before the map's camera, no body's bones under it.
    pub fn play(&self, system: KeptParticle) {
        // SAFETY: a system of a query of ours, our reference on it; the scene the shown world's.
        unsafe { self.scene.play_particle(system.0, &self.place, Bones::NONE) }
    }

    /// The hud movie draws every screen effect it has (`shown`), or takes those out again
    /// (hud.swf's rehearse_effects); whether the movie took it (one without it does nothing).
    pub fn screen_effects(&self, shown: bool) -> bool {
        self.hud.movie().is_some_and(|movie| movie.invoke_bool(c"root.rehearse_effects", shown))
    }

    /// Takes `system` out of the scene.
    pub fn remove(&self, system: KeptParticle) {
        // SAFETY: as play.
        unsafe { self.scene.stop_particle(system.0) }
    }
}

/// Gives back the reference a query of ours kept on `system`.
pub fn release(_: &Thread, system: KeptParticle) {
    // SAFETY: the system's atomic count, one of it ours; the last reference deletes it as the
    // game's own releases do (0xE0210).
    unsafe {
        let count = system.0.references();
        if AtomicU32::from_ptr(count).fetch_sub(1, Ordering::AcqRel) == 1 {
            raw::engine_release_particle_system(Some(system.0), count);
        }
    }
}
