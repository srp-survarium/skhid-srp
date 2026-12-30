//! A live match's start (patch 499, match_start; client_patch.md section 3.161): the steps of
//! network_client::on_match_ready (0x27AA20) that show the match and tell the server it is loaded,
//! and the scene the frame streams textures for.
//!
//! - `match_start.world_shown`: set_game_project (0x1F83D0) about to make the game world the active
//!   scene (game::switch_to_game_world 0x1ED170), which hides the lobby and its loading screen.
//! - `match_start.built`: on_match_ready with the match built, before its tail: the tutorial slide,
//!   the first world's upload and the 0xDA. [`BuiltMatch`].
//! - `streaming.process`: scene::process_streaming (0x154020) for the scene drawn. [`FrameStreaming`].

use super::collection::BoundedVec;
use super::context::Context;
use super::first_use::Stage;
use super::hook::Thread;
use super::respawn::{self, Side};
use super::streaming::SceneKey;
use super::world::{GameWorld, NetworkClient, Playback, floats, read};
use crate::raw;

/// What set_game_project's game plays, at `match_start.world_shown`.
pub fn playback(ctx: &Context<'_>) -> Playback {
    // SAFETY: the site's EBX, set_game_project's world, alive on its game's thread.
    let world = unsafe { raw::site::match_start_world_shown::world(ctx) }.expect("set_game_project's world");
    GameWorld::of(world, ctx.thread()).playback()
}

/// A standing player's eye above the feet, between mapdata's two (stands::EYE_STANDING).
const EYE_HEIGHT: f32 = 1.46;

/// The most respawn points of a side: a free-for-all's on Vostok has 75.
const VIEWS: usize = 256;

/// The places a match may first be seen from: the map's camera, drawn until the first world, then
/// each respawn point of the player's side.
#[derive(Clone, Copy)]
pub struct Views {
    camera: [f32; 3],
    points: BoundedVec<[f32; 3], VIEWS>,
}

impl Views {
    pub fn new(camera: [f32; 3], points: impl IntoIterator<Item = [f32; 3]>) -> Views {
        let mut views = Views { camera, points: BoundedVec::new() };
        for point in points {
            views.points.push(point).expect("a side's respawn points");
        }
        views
    }

    pub fn camera(&self) -> [f32; 3] {
        self.camera
    }

    /// `centre` moved so that it is as far from the camera as it is from the nearest of the places.
    pub fn from_camera(&self, centre: [f32; 3]) -> [f32; 3] {
        let square = |place: &[f32; 3]| (0..3).map(|i| (centre[i] - place[i]) * (centre[i] - place[i])).sum::<f32>();
        let mut nearest = (self.camera, square(&self.camera));
        for point in self.points.iter() {
            let distance = square(point);
            if distance < nearest.1 {
                nearest = (*point, distance);
            }
        }
        core::array::from_fn(|i| centre[i] + (self.camera[i] - nearest.0[i]))
    }
}

/// The render scene of the game world. The world keeps it from its first load to the game's end
/// (game::clear_resources), and a resource is deleted on the thread that made it (0xE0210), the
/// render thread for a scene.
#[derive(Clone, Copy)]
pub struct MatchScene(raw::Scene);

// SAFETY: an address: the render thread alone reads through it ([`FrameStreaming::stream`]).
unsafe impl Send for MatchScene {}

impl MatchScene {
    pub fn key(self) -> SceneKey {
        SceneKey::of(self.0)
    }

    /// A made-up scene for the patches' unit tests.
    #[cfg(test)]
    pub fn at(address: u32) -> MatchScene {
        // SAFETY: never read through: the tests compare it.
        MatchScene(unsafe { core::mem::transmute::<u32, Option<raw::Scene>>(address) }.expect("an address"))
    }
}

/// on_match_ready with the match built (`match_start.built`).
pub struct BuiltMatch<'t> {
    client: raw::NetworkClient,
    world: raw::GameWorld,
    thread: &'t Thread,
}

impl<'t> BuiltMatch<'t> {
    pub fn at(ctx: &'t Context<'_>) -> BuiltMatch<'t> {
        // SAFETY: the site's EBX, on_match_ready's client, and the world inside its game, alive on
        // the game's thread.
        let (client, world) = unsafe {
            let client = raw::site::match_start_built::client(ctx).expect("on_match_ready's client");
            (client, client.game().expect("the client's game").world())
        };
        BuiltMatch { client, world, thread: ctx.thread() }
    }

    pub fn scene(&self) -> MatchScene {
        // SAFETY: the world, alive for the hook, its project just put in its scene.
        MatchScene(unsafe { self.world.render_scene() }.expect("a loaded world's scene"))
    }

    /// The map's camera and the respawn points of the player's side; a spectator, who has no place,
    /// the camera alone.
    pub fn views(&self) -> Views {
        let client = NetworkClient::of(self.client, self.thread);
        let side = client.local_profile().and_then(|place| client.place_teams()[usize::from(place)]).map(Side::of);
        // SAFETY: the world's camera director (its transform's last row the place set_game_project
        // gave it, 0x1F84F9) and the match on_match_ready just built, alive on the game's thread.
        unsafe {
            let camera = floats::<3>(self.world.camera().expect("the world's camera").view().add(12));
            let core = self.client.pvp_match().expect("on_match_ready's match").core();
            let points = side.into_iter().flat_map(|side| respawn::points_of(core, side));
            Views::new(camera, points.map(|[x, y, z]| [x, y + EYE_HEIGHT, z]))
        }
    }

    /// The level loads on, as patch 120 asks (`match_close`): the flag set_game_project cleared.
    pub fn still_loading(&self) {
        // SAFETY: the world's own byte, on the game's thread.
        unsafe { self.world.loading().write_volatile(1) }
    }
}

/// A game whose match is built and not shown, at its tick (`game.tick`).
pub struct HeldGame<'t> {
    game: raw::Game,
    thread: &'t Thread,
}

impl<'t> HeldGame<'t> {
    pub fn at(ctx: &'t Context<'_>) -> HeldGame<'t> {
        // SAFETY: the site's EBX, the game, on its thread.
        let game = unsafe { raw::site::game_tick::game(ctx) }.expect("game::tick's game");
        HeldGame { game, thread: ctx.thread() }
    }

    /// Whether the lobby says the client is back in it (status 0), as on_project_loaded asks.
    pub fn in_lobby(&self) -> bool {
        // SAFETY: the game's client and the lobby client inside it, on the game's thread.
        unsafe { read(self.client().lobby().status()) == 0 }
    }

    /// The game world the active scene and the level loaded, as set_game_project ends
    /// (0x1F8620..0x1F862F).
    pub fn show(&self) {
        // SAFETY: on the game's thread, the lobby the active scene, as at 0x1F8626.
        unsafe {
            raw::engine_switch_to_game_world(Some(self.game));
            self.game.world().loading().write_volatile(0);
        }
    }

    /// The shown world's scene and the place before the map's camera (patch 578, `first_use`).
    pub fn stage(&self) -> Option<Stage<'t>> {
        // SAFETY: the game's world on its thread, its level in its scenes since `match_start.built`.
        unsafe { Stage::of(self.game.world(), self.thread) }
    }

    /// The rest of on_match_ready.
    pub fn finish(&self) {
        // SAFETY: on the game's thread, the match as `match_start.built` left it.
        unsafe { match_ready_tail(self.client()) }
    }

    fn client(&self) -> raw::NetworkClient {
        // SAFETY: the game's client, alive as long as the game.
        unsafe { self.game.network_client() }.expect("the game's client")
    }
}

/// on_match_ready's tail in a frame of its own: its prologue (0x27AA20..0x27AA39, the client in EBX
/// and at [esp+18h]), then `match_start.built`, whose epilogue pops it (`ret 4`).
///
/// # Safety
/// On the game's thread, `client`'s match built and its tail not run yet.
#[unsafe(naked)]
unsafe extern "stdcall" fn match_ready_tail(client: raw::NetworkClient) {
    core::arch::naked_asm!(
        "push ebp",
        "mov ebp, esp",
        "and esp, -8",
        "sub esp, 0x44",
        "push ebx",
        "mov ebx, [ebp + 8]",
        "push esi",
        "push edi",
        "mov [esp + 0x18], ebx",
        "mov eax, {tail}",
        "jmp eax",
        tail = const raw::image::MATCH_READY_TAIL,
    )
}

/// What the render thread has of a level put in its scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Nothing yet: its models are still commands behind this frame's.
    Coming,
    /// Its models, none with a streamed texture: process_streaming returns (0x1540D6).
    NothingStreamed,
    /// Its models and their textures.
    Streamed,
}

/// process_streaming at its start (`streaming.process`): the scene drawn and the eye it is seen from.
pub struct FrameStreaming<'t> {
    call: raw::ProcessStreamingCall,
    scene: raw::Scene,
    _thread: &'t Thread,
}

impl<'t> FrameStreaming<'t> {
    pub fn at(ctx: &'t Context<'_>) -> FrameStreaming<'t> {
        // SAFETY: the site's ESP, process_streaming's arguments, alive through the frame.
        let (call, scene) = unsafe {
            let call = raw::site::streaming_process::frame(ctx).expect("process_streaming's arguments");
            (call, call.scene().expect("the scene drawn"))
        };
        FrameStreaming { call, scene, _thread: ctx.thread() }
    }

    pub fn scene(&self) -> SceneKey {
        SceneKey::of(self.scene)
    }

    pub fn eye(&self) -> [f32; 3] {
        // SAFETY: the call's own arguments, three floats.
        unsafe { [read(self.call.eye_x()), read(self.call.eye_y()), read(self.call.eye_z())] }
    }

    /// This frame streams `scene`, seen from `eye`, and makes every texture read, not four of them
    /// (the scene's switch for its first loads, 0x154A92, which every empty batch clears).
    pub fn stream(&self, scene: MatchScene, eye: [f32; 3]) -> Level {
        // SAFETY: the call's own by-value arguments, read by its body after this hook; the scene,
        // alive (`MatchScene`), on the render thread that streams it.
        unsafe {
            self.call.set_scene(Some(scene.0));
            self.call.eye_x().write_volatile(eye[0]);
            self.call.eye_y().write_volatile(eye[1]);
            self.call.eye_z().write_volatile(eye[2]);
            scene.0.ready_unlimited().write_volatile(1);
            if scene.0.streamable().map(|t| t.address()) != scene.0.streamable_end().map(|t| t.address()) {
                Level::Streamed
            } else if scene.0.models().map_or(0, |m| m.address()) != read(scene.0.models_end()) {
                Level::NothingStreamed
            } else {
                Level::Coming
            }
        }
    }
}
