//! Patch 499: a match is shown with its textures loaded (client_patch.md 3.161).
//!
//! Stock, the level's load ends with the loading screen gone and every streamed texture at its
//! smallest mips; the scene is streamed from its first frame drawn, four textures made a frame,
//! first for the map's camera and then, at the first world, for the player's own eye. Here the
//! streaming runs under the loading screen, for the map's camera and every point the player may
//! spawn at, all the textures read made at once; when it has nothing left to load the world is
//! shown and the server told (0xDA), as the game does both at the load's end.
//!
//! Between the two the world's first frames are drawn unseen, with what a first fight draws in them
//! (patch 578, `first_use`): the loading screen's last picture stays until that is over.
//!
//! The wait ends for every level: a texture that cannot be read, or whose size has no slot left,
//! is not asked again for a view that stays (texture_pool's [`map_loaded`]).

#![forbid(unsafe_code)]

use crate::first_use::{self, Phase};
use crate::texture_pool::{self, cut, map_loaded};
use crate::unplayed_match;
use crate::vostok::clock::RealTime;
use crate::vostok::log::{self, Piece::*};
use crate::vostok::match_start::{self, BuiltMatch, FrameStreaming, HeldGame, MatchScene, Views};
use crate::vostok::streaming::SceneKey;
use crate::vostok::world::Playback;
use crate::vostok::{Context, Flow, Lock, MatchStartOnBuiltExit, MatchStartOnWorldShownExit, NoExit, Thread};

/// Where the match being started is.
#[derive(Clone, Copy)]
enum Start {
    /// None starts: the lobby, a replay, or a match seen from the player's own eye.
    None,
    /// The level is in its scenes, the lobby still shown; on_match_ready builds the match.
    Building,
    /// The match is built, its textures load under the loading screen (since then).
    Loading { scene: MatchScene, views: Views, since: RealTime },
    /// The world is the scene drawn, its frames unseen while patch 578 rehearses in them; the rest
    /// of on_match_ready still waits.
    Unseen { scene: MatchScene, views: Views },
    /// The match is shown, from the map's camera until its first world. The textures of the
    /// places the player may spawn at are still asked.
    Shown { scene: MatchScene, views: Views },
}

enum Event {
    /// set_game_project of a live match, about to show the world.
    Placed,
    /// on_match_ready with the match built.
    Built { scene: MatchScene, views: Views, now: RealTime },
    /// A frame streams the scene it draws, seen from `eye`.
    Frame { drawn: SceneKey, eye: [f32; 3] },
    /// The game's tick: whether the match's textures are loaded, and where patch 578's rehearsal is.
    Tick { loaded: bool, rehearsal: Phase },
    /// The lobby is shown again, or the game exits.
    Over,
}

enum Action {
    /// The game's code as it is.
    Game,
    /// The lobby stays shown.
    Keep,
    /// The rest of on_match_ready waits.
    Hold,
    /// The frame streams the match's scene from the map's camera.
    Stream(MatchScene, [f32; 3]),
    /// The match loads on: patch 578 asks for what the load made since.
    Ask,
    /// The world is shown, its frames unseen; the loading screen waited since then.
    Show(RealTime),
    /// The unseen frames go on: patch 578's tick.
    Rehearse,
    /// on_match_ready is finished: the match is seen and the server told.
    Finish,
}

impl Start {
    fn turn(&mut self, event: Event) -> Action {
        match (&*self, event) {
            (_, Event::Placed) => {
                *self = Start::Building;
                Action::Keep
            }
            (Start::Building, Event::Built { scene, views, now }) => {
                *self = Start::Loading { scene, views, since: now };
                Action::Hold
            }
            (&Start::Loading { scene, views, since }, Event::Tick { loaded: true, rehearsal: Phase::Ready }) => {
                *self = Start::Unseen { scene, views };
                Action::Show(since)
            }
            (Start::Loading { .. }, Event::Tick { .. }) => Action::Ask,
            (Start::Loading { scene, views, .. }, Event::Frame { .. }) => Action::Stream(*scene, views.camera()),
            (&Start::Unseen { scene, views }, Event::Tick { rehearsal: Phase::Ready, .. }) => {
                *self = Start::Shown { scene, views };
                Action::Finish
            }
            (Start::Unseen { .. }, Event::Tick { .. }) => Action::Rehearse,
            (Start::Unseen { scene, views }, Event::Frame { drawn, .. }) if drawn == scene.key() => {
                Action::Stream(*scene, views.camera())
            }
            (Start::Shown { scene, views }, Event::Frame { drawn, eye }) if drawn == scene.key() => {
                if cut(views.camera(), eye) {
                    *self = Start::None;
                    Action::Game
                } else {
                    Action::Stream(*scene, views.camera())
                }
            }
            (_, Event::Over) => {
                *self = Start::None;
                Action::Game
            }
            (Start::None | Start::Building | Start::Loading { .. } | Start::Unseen { .. } | Start::Shown { .. }, _) => {
                Action::Game
            }
        }
    }
}

static START: Lock<Start> = Lock::new(Start::None);

fn turn(thread: &Thread, event: Event) -> Action {
    START.with(thread, |start| start.turn(event))
}

/// The places `scene` is streamed for besides its frame's eye, the map's camera: a match's that
/// starts.
pub fn views(thread: &Thread, scene: SceneKey) -> Option<Views> {
    START.with(thread, |start| match start {
        Start::Loading { scene: started, views, .. }
        | Start::Unseen { scene: started, views }
        | Start::Shown { scene: started, views } => {
            (started.key() == scene).then_some(*views)
        }
        Start::None | Start::Building => None,
    })
}

/// set_game_project before it shows the world (`match_start.world_shown`). A replay has no
/// loading screen: its world is shown as it was.
pub fn on_world_shown(ctx: &mut Context<'_>) -> Flow<MatchStartOnWorldShownExit> {
    match match_start::playback(ctx) {
        Playback::Replay => Flow::Continue,
        Playback::Match => {
            turn(ctx.thread(), Event::Placed);
            Flow::Exit(MatchStartOnWorldShownExit::Kept)
        }
    }
}

/// on_match_ready with the match built (`match_start.built`): held until the textures are loaded,
/// and passed when [`on_tick`] finishes it.
pub fn on_built(ctx: &mut Context<'_>) -> Flow<MatchStartOnBuiltExit> {
    let thread = ctx.thread();
    if !START.with(thread, |start| matches!(start, Start::Building)) {
        return Flow::Continue;
    }
    let built = BuiltMatch::at(ctx);
    let scene = built.scene();
    built.still_loading();
    // the slots first: the lobby's phase asks every texture at its smallest
    texture_pool::turn(thread, texture_pool::Event::Hidden(Some(scene.key())));
    turn(thread, Event::Built { scene, views: built.views(), now: RealTime::now(thread) });
    first_use::ask(thread);
    Flow::Exit(MatchStartOnBuiltExit::Held)
}

/// process_streaming's start (`streaming.process`), on the render thread.
pub fn on_streaming(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let frame = FrameStreaming::at(ctx);
    if let Action::Stream(scene, eye) = turn(thread, Event::Frame { drawn: frame.scene(), eye: frame.eye() })
        && frame.stream(scene, eye) == match_start::Level::NothingStreamed
    {
        texture_pool::turn(thread, texture_pool::Event::Idle(scene.key()));
    }
    Flow::Continue
}

/// The game's tick (`game.tick`).
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    match turn(thread, Event::Tick { loaded: map_loaded(thread), rehearsal: first_use::phase(thread) }) {
        Action::Ask => {
            first_use::ask(thread);
        }
        Action::Show(since) => {
            let waited = RealTime::now(thread).since(since);
            log::line(&[Text("match_start: the loading screen waited for the match's textures, ms "), Dec(waited)]);
            let game = HeldGame::at(ctx);
            unplayed_match::load_ended(thread, game.in_lobby());
            game.show();
            first_use::shown(thread, game.stage());
        }
        Action::Rehearse => first_use::tick(thread, HeldGame::at(ctx).stage()),
        Action::Finish => HeldGame::at(ctx).finish(),
        Action::Game | Action::Keep | Action::Hold | Action::Stream(..) => {}
    }
    Flow::Continue
}

/// The lobby is shown (`lobby_menu.activated`).
pub fn on_lobby(ctx: &mut Context<'_>) -> Flow<NoExit> {
    first_use::over(ctx.thread());
    turn(ctx.thread(), Event::Over);
    Flow::Continue
}

/// The game exits (`game.clear_resources`): its scenes go.
pub fn on_exit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    first_use::over(ctx.thread());
    turn(ctx.thread(), Event::Over);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAMERA: [f32; 3] = [0.0, 30.0, 0.0];

    fn built(scene: MatchScene) -> Event {
        Event::Built { scene, views: Views::new(CAMERA, [[100.0, 0.0, 0.0]]), now: RealTime::at(5) }
    }

    /// A match is shown once its textures are loaded, and streamed from the map's camera until the
    /// player's own eye is drawn.
    #[test]
    fn a_match_is_shown_when_its_textures_are_loaded() {
        let (lobby, map) = (SceneKey::at(0x1000), MatchScene::at(0x2000));
        let frame = |drawn, eye| Event::Frame { drawn, eye };
        let tick = |loaded, rehearsal| Event::Tick { loaded, rehearsal };
        let mut start = Start::None;
        assert!(matches!(start.turn(Event::Placed), Action::Keep));
        // the lobby's frames while the match is built are its own
        assert!(matches!(start.turn(frame(lobby, [1.0; 3])), Action::Game));
        assert!(matches!(start.turn(tick(true, Phase::Ready)), Action::Game));
        assert!(matches!(start.turn(built(map)), Action::Hold));
        // the lobby is drawn, the match is streamed
        assert!(matches!(start.turn(frame(lobby, [1.0; 3])), Action::Stream(scene, CAMERA) if scene.key() == map.key()));
        // the textures and the systems patch 578 asked for are both waited for
        assert!(matches!(start.turn(tick(false, Phase::Ready)), Action::Ask));
        assert!(matches!(start.turn(tick(true, Phase::Asking)), Action::Ask));
        assert!(matches!(start.turn(tick(true, Phase::Ready)), Action::Show(since) if since == RealTime::at(5)));
        // the world is drawn unseen, streamed from the map's camera; the server is told after it
        assert!(matches!(start.turn(frame(map.key(), CAMERA)), Action::Stream(_, CAMERA)));
        assert!(matches!(start.turn(tick(true, Phase::Unseen)), Action::Rehearse));
        assert!(matches!(start.turn(tick(true, Phase::Ready)), Action::Finish));
        // on_match_ready's tail comes past the site again
        assert!(matches!(start.turn(built(map)), Action::Game));
        // a last frame of the lobby, the map's camera, the player's eye
        assert!(matches!(start.turn(frame(lobby, [1.0; 3])), Action::Game));
        assert!(matches!(start.turn(frame(map.key(), CAMERA)), Action::Stream(_, CAMERA)));
        assert!(matches!(start.turn(frame(map.key(), [100.0, 1.5, 0.0])), Action::Game));
        assert!(matches!(start, Start::None));
    }

    #[test]
    fn a_texture_is_asked_for_the_nearest_place() {
        let views = Views::new(CAMERA, [[100.0, 0.0, 0.0], [0.0, 0.0, 100.0]]);
        // nearest the camera: as it is; 3 m from a spawn point: 3 m from the camera
        assert_eq!(views.from_camera([0.0, 20.0, 1.0]), [0.0, 20.0, 1.0]);
        assert_eq!(views.from_camera([103.0, 0.0, 0.0]), [3.0, 30.0, 0.0]);
        assert_eq!(views.from_camera([0.0, 0.0, 97.0]), [0.0, 30.0, -3.0]);
    }
}
