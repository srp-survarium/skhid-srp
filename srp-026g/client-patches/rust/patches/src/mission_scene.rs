//! Patch 616: the camera of a mission's short scenes (docs/notes/client_patch.md). Which players are held and what
//! they see since when is the rule's (`mission_rule::View`, patch 600's part of the world), where the camera then
//! is and how black the picture is the crate's (`scene_camera::Camera`). Here the game's own parts are moved: the
//! drawn camera, the held player's keys, and the two movies are told of the black. Nothing of it is in the world,
//! and a recording's viewer keeps his own camera. In any other match this patch does nothing.
//!
//! A held player is seen as others see him: patch 610's camera from outside is taken while a scene's is drawn
//! ([`takes_camera`]). That nobody is hurt meanwhile is patch 613's.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::Place;
use scene_camera::{Camera, Man};

use crate::mission_rule::with_rule;
use crate::this_match::{ThisMatch, Told};
use crate::vostok::camera::Director;
use crate::vostok::lobby_menu;
use crate::vostok::world::{GameWorld, Playback};
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, InputHandler, Movie, NoExit, Thread};

/// The camera of the scene that runs or fades out in this match.
static CAMERA: GameCell<ThisMatch<Camera>> = GameCell::new(ThisMatch::NONE);
/// The place of whoever plays here, as of the last frame.
static OWN: GameCell<ThisMatch<u8>> = GameCell::new(ThisMatch::NONE);

fn camera(thread: &Thread) -> Option<Camera> {
    CAMERA.get(thread).of(thread)
}

/// Whether the picture is drawn from a scene's camera: whoever plays here is then not behind his own eyes.
pub fn takes_camera(thread: &Thread) -> bool {
    camera(thread).is_some_and(|camera| camera.pose().is_some())
}

/// The place out of whose eyes the picture is drawn: none under a scene's camera.
pub fn own_eyes(thread: &Thread) -> Option<u8> {
    OWN.get(thread).of(thread).filter(|_| !takes_camera(thread))
}

/// Every frame after the simulation's move: where the camera is now.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let before = camera(thread);
    // a recording's viewer keeps his own camera
    let now = world.newest_time().filter(|_| world.playback() == Playback::Match);
    let own_place = world.network_client().and_then(|client| client.local_place());
    OWN.set(thread, own_place.map_or(ThisMatch::NONE, |place| ThisMatch::now(thread, place)));
    let own = own_place.and_then(Place::new);
    let next = now.and_then(|now| {
        with_rule(thread, |rule, tables| {
            Camera::step(before, rule.seen(own, now.0), tables, now.0, |place| man(&world, place))
        })?
    });
    if next.is_some_and(|camera| camera.cut()) {
        lobby_menu::reset_eye_adaptation(thread);
    }
    CAMERA.set(thread, next.map_or(ThisMatch::NONE, |camera| ThisMatch::now(thread, camera)));
    Flow::Continue
}

/// The man at `place` as the camera takes him.
fn man(world: &GameWorld<'_>, place: Place) -> Option<Man> {
    let player = world.player(srp_validate::Place::new(place.get())?).filter(|player| player.inserted())?;
    let transform = player.transform();
    Some(Man::new(player.feet(), transform[8], transform[10]))
}

/// The game is about to draw a scene: from the scene's camera while there is one.
pub fn on_camera(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let Some(pose) = camera(ctx.thread()).and_then(|camera| camera.pose()) else { return Flow::Continue };
    let Some(mut director) = Director::at_apply(ctx) else { return Flow::Continue };
    let projection = scene_camera::lens(director.projection(), pose.fov);
    director.look(scene_camera::view(pose.eye, pose.forward), projection);
    Flow::Continue
}

/// The frame's input is built: a held player's is that of one who touches nothing. It goes to every game like any
/// other, so what he had begun ends as if he had let go. A recording's viewer keeps his keys.
pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(mut handler) = InputHandler::at_builder_end(ctx) else { return Flow::Continue };
    let live = handler.game_world().filter(|world| world.playback() == Playback::Match);
    let own = live.as_ref().and_then(|world| world.network_client()?.local_place()).and_then(Place::new);
    let now = live.and_then(|world| world.newest_time());
    let held = own.zip(now).and_then(|(own, now)| with_rule(thread, |rule, tables| rule.holds_still(tables, own, now.0)));
    if held == Some(true) {
        handler.let_go();
    }
    Flow::Continue
}

/// What the movies are told of a scene: whether the match's own things are away, and how black it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    on: bool,
    /// In hundredths.
    black: u8,
}

impl Shown {
    const NOTHING: Shown = Shown { on: false, black: 0 };

    fn of(camera: Option<Camera>) -> Shown {
        camera.map_or(Shown::NOTHING, |camera| {
            let black = (camera.black() * 100.0 + 0.5) as u8;
            Shown { on: camera.pose().is_some() || black > 0, black }
        })
    }
}

/// What each movie was told last.
#[derive(Clone, Copy)]
struct Movies {
    hud: Told<Shown>,
    icons: Told<Shown>,
}

static TOLD: GameCell<Movies> = GameCell::new(Movies { hud: Told::NONE, icons: Told::NONE });

const SCENE: &CStr = c"root.mission_scene";

/// `movie` is told what has changed since `told`.
fn tell(thread: &Thread, movie: Option<Movie<'_>>, told: Told<Shown>, shown: Shown) -> Told<Shown> {
    let Some(movie) = movie else { return Told::NONE };
    if told.to(thread, movie.id()).unwrap_or(Shown::NOTHING) != shown {
        movie.invoke_numbers(SCENE, &[f64::from(u8::from(shown.on)), f64::from(shown.black) / 100.0]);
    }
    Told::now(thread, (movie.id(), shown))
}

/// Every frame of the hud.
pub fn on_hud(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let told = TOLD.get(thread);
    let shown = Shown::of(camera(thread));
    if shown == Shown::NOTHING && told.hud.of(thread).is_none() && told.icons.of(thread).is_none() {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    TOLD.set(thread, Movies {
        hud: tell(thread, ui.hud_movie(), told.hud, shown),
        icons: tell(thread, ui.icons_movie(), told.icons, shown),
    });
    Flow::Continue
}
