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
use ragdoll::math::Vec3;
use scene_camera::{Camera, Frames, Man};

use crate::camera_walls::{GROUP, MASK};
use crate::mission_drawn;
use crate::mission_keys::chat::closes_chat;
use crate::mission_rule::with_rule;
use crate::{game_volume, music};
use crate::this_match::{ThisMatch, Told};
use crate::vostok::log::{self, Piece::Dec, Piece::Text};
use crate::vostok::camera::Director;
use crate::vostok::film_pass;
use crate::vostok::match_input;
use crate::vostok::Lock;
use crate::vostok::lobby_menu;
use crate::vostok::sound::Volume;
use crate::vostok::streaming;
use crate::vostok::world::{GameWorld, PhysicsWorld, Playback, Player};
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, InputHandler, Movie, NoExit, Thread};

/// The camera of the scene that runs or fades out in this match.
static CAMERA: GameCell<ThisMatch<Camera>> = GameCell::new(ThisMatch::NONE);
/// The place of whoever plays here, as of the last frame.
static OWN: GameCell<ThisMatch<u8>> = GameCell::new(ThisMatch::NONE);

/// The last cameras that were given to the game with what is seen through them, for the frame's picture pass on the
/// render thread.
static FRAMES: Lock<Frames> = Lock::new(Frames::NONE);

fn camera(thread: &Thread) -> Option<Camera> {
    CAMERA.get(thread).of(thread)
}

/// Whether the picture is drawn from a scene's camera: whoever plays here is then not behind his own eyes.
pub fn takes_camera(thread: &Thread) -> bool {
    camera(thread).is_some_and(|camera| camera.pose().is_some())
}

/// Whether a scene runs or fades: from its first black until its last fade has ended.
pub fn is_on(thread: &Thread) -> bool {
    Shown::of(camera(thread)).on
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
    let mut next = now.and_then(|now| {
        with_rule(thread, |rule, tables| {
            Camera::step(before, rule.seen(own, now.0), tables, now.0, |place| man(&world, place))
        })?
    });
    if let Some(camera) = next.as_mut() {
        let level = world.physics_world();
        camera.keep_clear(before, |from, to| level.as_ref().and_then(|level| met(level, from, to)));
    }
    log_scene(&world, thread, before, next);
    streaming::look_ahead(next.and_then(|camera| camera.ahead()).map(|eye| [eye.x, eye.y, eye.z]));
    let [music_share, world_share] = next.map_or([1.0; 2], |camera| camera.mix());
    music::set_scene_level(thread, Volume::new(music_share));
    game_volume::set_scene_level(thread, Volume::new(world_share));
    if next.is_some_and(|camera| camera.cut()) {
        lobby_menu::reset_eye_adaptation(thread);
        crate::mission_hands::on_cut(thread);
    }
    CAMERA.set(thread, next.map_or(ThisMatch::NONE, |camera| ThisMatch::now(thread, camera)));
    Flow::Continue
}

/// A line of the log as a scene begins, at each shot and as it ends: what a film of the game, and whoever reads a
/// log, can go by.
fn log_scene(world: &GameWorld<'_>, thread: &Thread, before: Option<Camera>, next: Option<Camera>) {
    let [was, is] = [before, next].map(|camera| camera.and_then(|camera| camera.shot()));
    if before.is_none() && next.is_some() {
        log::line(&[Text("mission scene: begins")]);
    }
    if let Some(row) = is.filter(|_| is != was) {
        log::line(&[Text("mission scene: shot of row "), Dec(u32::from(row.get()))]);
        mission_drawn::log_all(world, thread);
    }
    if before.is_some() && next.is_none() {
        log::line(&[Text("mission scene: over")]);
        mission_drawn::log_all(world, thread);
    }
}

fn player<'t>(world: &GameWorld<'t>, place: Place) -> Option<Player<'t>> {
    world.player(srp_validate::Place::new(place.get())?).filter(|player| player.inserted())
}

/// The man at `place` as the camera takes him.
fn man(world: &GameWorld<'_>, place: Place) -> Option<Man> {
    let player = player(world, place)?;
    let transform = player.transform();
    let man = Man::new(player.feet(), transform[8], transform[10]);
    // where his eyes are as he stands, sits or lies; a height that no man has is not taken
    let eyes = player.eye_transform()[13] - man.feet.y;
    Some(if (0.3..=2.0).contains(&eyes) { Man { eyes, ..man } } else { man })
}

/// How far along the straight way from `from` to `to` something solid stands, as a share of it.
fn met(level: &PhysicsWorld<'_>, from: Vec3, to: Vec3) -> Option<f32> {
    let way = to - from;
    let length = way.length();
    let along = way.direction()?;
    let hit = level.ray_test([from.x, from.y, from.z], [along.x, along.y, along.z], length, GROUP, MASK)?;
    Some((Vec3::new(hit.point[0], hit.point[1], hit.point[2]) - from).dot(along) / length)
}

/// The game is about to draw a scene: from the scene's camera while there is one.
pub fn on_camera(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let Some(framed) = camera(ctx.thread()).and_then(|camera| camera.framed()) else { return Flow::Continue };
    let Some(pose) = camera(ctx.thread()).and_then(|camera| camera.pose()) else { return Flow::Continue };
    let Some(mut director) = Director::at_apply(ctx) else { return Flow::Continue };
    FRAMES.with(ctx.thread(), |frames| frames.push(framed));
    let projection = scene_camera::lens(director.projection(), pose.fov);
    director.look(scene_camera::view(pose.eye, pose.forward), projection);
    Flow::Continue
}

/// The frame is composed and the post-process is about to read it, on the render thread: a scene's frame gets its
/// lamp and its focus. A frame of any other camera is left as it is.
pub fn on_post(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let frames = FRAMES.with(ctx.thread(), |frames| *frames);
    if frames != Frames::NONE {
        film_pass::draw(ctx, |view| frames.of_view(view));
    }
    Flow::Continue
}

/// One instance of a texture is about to be measured for the mips it needs, on the streaming's thread: before a cut
/// from the next shot's camera too, so that what it will show is loaded.
pub fn on_mips(ctx: &mut Context<'_>) -> Flow<NoExit> {
    streaming::nearer_eye(ctx);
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
            Shown { on: camera.is_held() || camera.pose().is_some() || camera.through_eyes() || black > 0, black }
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
    // a scene has the keys: a chat line being typed is closed, and nothing of it is sent
    if closes_chat(shown.on, match_input::text_input_open(thread)) {
        match_input::close_chat(thread);
    }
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
