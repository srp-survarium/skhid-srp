//! Patch 632: a mission's night vision in the player's game (`docs/notes/night_vision.md`): what the world says
//! the squad has, the player's key, the click, and what the picture's patch (630) is to draw. Each switch of the
//! player's goggles is told to the match server, and whoever watches a recording sees as the man his camera is on.
//!
//! Only what a player sees and hears changes; nothing a match computes does.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::Place;
use night_vision::room::{self, Room};
use night_vision::{Click, Event, Goggles, Man, Sees, Telling, Tube, Watched, picture};
use srp_validate::goggles::Switched;
use srp_validate::report::Report;

use crate::mission_rule::with_rule;
use crate::mission_scene;
use crate::this_match::ThisMatch;
use crate::vostok::artefact_hunt::HuntWorld;
use crate::vostok::camera::Director;
use crate::vostok::packet_recovery::Connection;
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::sound::{Emitter, Voice};
use crate::vostok::step::GroundMaterial;
use crate::vostok::world::{GameWorld, PhysicsWorld, Playback};
use crate::vostok::{Action, ButtonAction, ActionState, Context, Flow, GameCell, GameWorldUi, KeyAction, KeyboardAction, Lock, NoExit, Thread, clock};

/// The game's own sound of a sight's electronics going on and off.
const SOUND: &CStr = c"weapons/show_hide_aimed_states/show_state";

enum Heard {
    Unasked,
    Asked,
    /// The last two clicks: a voice that is let go stops.
    Ready { sound: Emitter, sounding: [Option<Voice>; 2] },
    Missing,
}

static SOUNDS: Lock<Heard> = Lock::new(Heard::Unasked);
static GOGGLES: GameCell<ThisMatch<Goggles>> = GameCell::new(ThisMatch::NONE);
/// Those of the man whom a recording is watched through.
static WATCHED: GameCell<ThisMatch<Watched>> = GameCell::new(ThisMatch::NONE);
static TELLING: GameCell<ThisMatch<Telling>> = GameCell::new(ThisMatch::NONE);
/// The number of the next switch told. It goes on from match to match: a server takes a connection's first as it is.
static NUMBER: GameCell<u16> = GameCell::new(0);
/// Whether this match's player has been told that the picture's files are missing.
static TOLD_MISSING: GameCell<ThisMatch<bool>> = GameCell::new(ThisMatch::NONE);
/// The line a game without the picture shows, and for how long.
const MISSING_LINE: &CStr = c"st_srp_night_vision_missing";
const MISSING_LINE_MS: u32 = 10_000;
/// Where the scene was last drawn from, and how far that place is shut in.
static EYE: GameCell<Option<[f32; 3]>> = GameCell::new(None);
static ROOM: GameCell<ThisMatch<Room>> = GameCell::new(ThisMatch::NONE);
/// What the render thread draws the frame with.
static DRAWN: Lock<Option<View>> = Lock::new(None);

/// What is behind the goggles.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sight {
    /// The eyes, over the gun or a red dot too.
    Eyes,
    /// A magnified scope's view, which has a dark edge of its own.
    Scope,
}

/// The goggles' picture of one frame.
#[derive(Clone, Copy)]
pub struct View {
    pub tube: Tube,
    pub sight: Sight,
    /// How far the wearer's place is shut in, 0 to 1.
    pub room: f32,
}

/// The goggles in the frame being drawn: none while they show nothing.
pub fn drawn(thread: &Thread) -> Option<View> {
    DRAWN.with(thread, |drawn| *drawn)
}

fn goggles(thread: &Thread) -> Goggles {
    GOGGLES.get(thread).of(thread).unwrap_or_default()
}

fn click(thread: &Thread, world: Option<&GameWorld<'_>>, click: Option<Click>) {
    // the one sound serves both ways
    let Some((Click::On | Click::Off, world)) = click.zip(world) else { return };
    // Taken out to be played: the game may come back into ours from inside the call, so no lock is held then.
    let taken = SOUNDS.with(thread, |heard| match core::mem::replace(heard, Heard::Asked) {
        Heard::Ready { sound, sounding } => Some((sound, sounding)),
        other => {
            *heard = other;
            None
        }
    });
    let Some((sound, [older, last])) = taken else { return };
    let voice = world.play_hud_sound(&sound);
    SOUNDS.with(thread, |heard| *heard = Heard::Ready { sound, sounding: [last, voice] });
    // a voice that is let go stops, which is the game's call too: outside the lock
    drop(older);
}

fn ask_for_the_sound(thread: &Thread) {
    let ask = SOUNDS.with(thread, |heard| match heard {
        Heard::Unasked => {
            *heard = Heard::Asked;
            true
        }
        Heard::Asked | Heard::Ready { .. } | Heard::Missing => false,
    });
    if ask {
        resources::query_collection(thread, SOUND, Serial::FIRST, crate::vostok::goggles_on_loaded_entry());
    }
}

/// `resources.query_done`: the click has arrived.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Track(_, sound) = results.arrived(tag) else { return };
    SOUNDS.with(results.thread(), |heard| {
        *heard = sound.map_or(Heard::Missing, |sound| Heard::Ready { sound, sounding: [None, None] });
    });
}

/// Whether the one who plays here is there to look: alive, or a watcher of a recording.
fn is_alive(world: &GameWorld<'_>) -> bool {
    world.network_client().and_then(|client| client.local_player()).is_none_or(|player| player.alive())
}

/// The place of the player of this game; of a recording, of the man the camera is on.
fn own_place(world: &GameWorld<'_>) -> Option<Place> {
    Place::new(world.network_client()?.local_place()?)
}

/// Every frame after the simulation's move: what the world says the squad has, and what is drawn.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let place = own_place(&world);
    let said = with_rule(thread, |rule, _| (rule.night_vision(), place.map(|place| rule.goggles_down(place))));
    let Some((issue, down)) = said else {
        DRAWN.with(thread, |drawn| *drawn = None);
        return Flow::Continue;
    };
    // asked as the mission begins, so that the first click is heard
    ask_for_the_sound(thread);
    let playback = world.playback();
    let now = clock::milliseconds(thread);
    let alive = playback == Playback::Replay || is_alive(&world);
    let sees = Sees { scene: mission_scene::takes_camera(thread), alive };
    let worn = if playback == Playback::Replay {
        // the man watched: the world has his goggles where they are, so none wait for a first frame of his own
        let man = place.zip(down).map(|(place, down)| Man { place: place.get(), down });
        let (watched, heard) = WATCHED.get(thread).of(thread).unwrap_or_default().step(issue, man, now);
        WATCHED.set(thread, ThisMatch::now(thread, watched));
        click(thread, Some(&world), heard);
        watched.goggles()
    } else {
        let (mut worn, told_heard) = goggles(thread).step(Event::Told(issue), now);
        click(thread, Some(&world), told_heard);
        if sees.own_eyes() {
            let (seen, heard) = worn.step(Event::Seen, now);
            worn = seen;
            click(thread, Some(&world), heard);
        }
        GOGGLES.set(thread, ThisMatch::now(thread, worn));
        worn
    };
    // the dead one is seen from outside, whatever he aimed through
    let scoped = alive && world.network_client().and_then(|client| client.local_player()).is_some_and(|player| player.looks_through_a_scope());
    let sight = if scoped { Sight::Scope } else { Sight::Eyes };
    let view = picture(worn, sees, now).map(|tube| View { tube, sight, room: room_share(thread, now) });
    DRAWN.with(thread, |drawn| *drawn = view);
    Flow::Continue
}

/// How far the place the scene is drawn from is shut in: whoever looks, and wherever to.
fn room_share(thread: &Thread, now: u32) -> f32 {
    let Some(eye) = EYE.get(thread) else { return 0.0 };
    let Some(level) = HuntWorld::of_match(thread).and_then(|world| world.physics()) else { return 0.0 };
    let room = ROOM.get(thread).of(thread).unwrap_or_default().step(eye, now, || room::shut_in(|ray| meets(&level, eye, ray)));
    ROOM.set(thread, ThisMatch::now(thread, room));
    room.share()
}

/// Whether a ray from `eye` meets something solid of the level: a tree's leaves are none.
fn meets(level: &PhysicsWorld<'_>, eye: [f32; 3], ray: &room::Ray) -> bool {
    level.shot_ray_test_past(eye, ray.direction, ray.length_m, GroundMaterial::is_leaves).is_some()
}

/// The game is about to draw a scene: from here the player's place is judged.
pub fn on_camera(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(director) = Director::at_apply(ctx) {
        let view = director.view();
        EYE.set(ctx.thread(), Some([view[12], view[13], view[14]]));
    }
    Flow::Continue
}

/// `game.tick`: the match server is told where the player's goggles are, where the world has them otherwise. In a
/// recording there is no server to tell, and the goggles are not the watcher's.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let worn = goggles(thread);
    // nothing to say before the player has been given any
    if !worn.had() {
        TELLING.set(thread, ThisMatch::NONE);
        return Flow::Continue;
    }
    let Some(connection) = Connection::at_game_tick(ctx) else { return Flow::Continue };
    let Some(place) = connection.local_place().and_then(Place::new) else { return Flow::Continue };
    let Some(known) = with_rule(thread, |rule, _| rule.goggles_down(place)) else { return Flow::Continue };
    let now = clock::milliseconds(thread);
    let telling = TELLING.get(thread).of(thread).unwrap_or_default();
    let Some(down) = telling.due(worn.is_down(), known, now) else { return Flow::Continue };
    let number = NUMBER.get(thread);
    if connection.tell(&Report::Goggles(Switched { number, down })) {
        NUMBER.set(thread, number.wrapping_add(1));
        TELLING.set(thread, ThisMatch::now(thread, Telling::told(down, now)));
    }
    Flow::Continue
}

/// The hud's update: a game without the picture's files (patch 630) would show a night mission as darkness and no
/// reason, so it says once, as the mission first gives night vision, what is missing and what to do.
pub fn on_hud(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    if !crate::night_vision::shader_is_missing() || TOLD_MISSING.get(thread).of(thread).unwrap_or(false) {
        return Flow::Continue;
    }
    if with_rule(thread, |rule, _| rule.night_vision()).is_none() {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.hud_movie() else { return Flow::Continue };
    let mut text = [0; 0x200];
    // A message the movie does not take is owed at the next frame.
    if movie.show_message(ui.translate(MISSING_LINE, &mut text), MISSING_LINE_MS) {
        TOLD_MISSING.set(thread, ThisMatch::now(thread, true));
    }
    Flow::Continue
}

/// A press of the key or button bound to the goggles' action.
fn pressed(thread: &Thread, world: Option<GameWorld<'_>>) {
    if !world.as_ref().is_some_and(is_alive) {
        return;
    }
    let (worn, heard) = goggles(thread).step(Event::Pressed, clock::milliseconds(thread));
    GOGGLES.set(thread, ThisMatch::now(thread, worn));
    click(thread, world.as_ref(), heard);
}

pub fn on_key(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut press) = KeyAction::at(ctx) else { return Flow::Continue };
    if press.action() == Action::NIGHT_VISION_GOGGLES && matches!(press.kind(), KeyboardAction::Down) {
        let world = press.handler().game_world();
        pressed(ctx.thread(), world);
    }
    Flow::Continue
}

pub fn on_button(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut press) = ButtonAction::at(ctx) else { return Flow::Continue };
    if press.action() == Action::NIGHT_VISION_GOGGLES && press.state() == ActionState::Down {
        let world = press.handler().game_world();
        pressed(ctx.thread(), world);
    }
    Flow::Continue
}

/// The match's scene is left: nothing of it is drawn over what comes after.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    DRAWN.with(ctx.thread(), |drawn| *drawn = None);
    Flow::Continue
}
