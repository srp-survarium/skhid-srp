//! Patch 578: what a match's first fight draws for the first time is drawn before the match is
//! seen (client_patch.md section 3.162).
//!
//! The game makes its shaders and states when a level loads, but the graphics driver prepares a
//! shader for a state, a vertex layout and a target only at the first draw that pairs them (under
//! DXVK: a pipeline). A shot's flash, smoke and sparks, a hit's blood and a grenade's blast are
//! particle systems nothing has drawn before the first of them in a process, so that work fell
//! into the fight: a frame that waited for the driver, and a tap that fired on.
//!
//! Here every particle system a load made an instance of is asked for once more, an instance of
//! ours, and played before the map's camera when the match's world is first drawn. Those frames
//! are not shown: the loading screen's last picture stays. The engine draws them by its own
//! stages, so the driver does what a fight's first draw would ask. The hud movie draws its screen
//! effects in the same frames (the pain's edges, the blood drips, the grenade's flash), whose
//! pictures became textures at a first hit. Then all of it is taken out and the match is shown and
//! the server told, as patch 499 does both.

#![forbid(unsafe_code)]

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ffi::CStr;

use crate::vostok::first_use::{self, Stage};
use crate::vostok::log::{self, Piece::*};
use crate::vostok::resources::{self, Arrived, KeptParticle, QueryResults, QueryTag, Serial};
use crate::vostok::{Context, FirstUseOnSwapPresentExit, Flow, Lock, NoExit, Reg, Thread, first_use_on_loaded_entry};

/// The paths (each with its NUL) of the particle systems the loads of this process made instances
/// of, in the order they were first asked for. The first `rehearsed` were drawn in a rehearsal, a
/// system once a process; those up to `asked` are in the rehearsal of the match that starts.
struct Systems {
    paths: Vec<Box<[u8]>>,
    rehearsed: usize,
    asked: usize,
}

static SYSTEMS: Lock<Systems> = Lock::new(Systems { paths: Vec::new(), rehearsed: 0, asked: 0 });

/// The frames the systems play in unseen: a burst's first particles live through them.
const PLAYED_FRAMES: u32 = 20;

/// The unseen frames after the systems are taken out: the render thread is at most two frames
/// behind the game's commands.
const REMOVED_FRAMES: u32 = 3;

/// Where the rehearsal of a starting match is.
enum Rehearsal {
    /// None: nothing is awaited and every frame is shown.
    Idle,
    /// `waiting` systems are asked for and not back; `systems` are.
    Asked { waiting: usize, systems: Vec<KeptParticle> },
    /// The systems play in the match's scene, for `frames` more unseen frames.
    Played { systems: Vec<KeptParticle>, frames: u32 },
    /// Their frames are drawn; the game's tick takes them out. Frames stay unseen.
    Drawn { systems: Vec<KeptParticle> },
    /// Taken out: `frames` more unseen frames, until the scene drawn is without them.
    Removed { frames: u32 },
}

enum Event {
    /// So many more systems are asked for.
    Asked(usize),
    /// One is back, or its query failed.
    Arrived(Option<KeptParticle>),
    /// The match's world is the scene drawn from now.
    Shown,
    /// The render thread is about to show a frame.
    Frame,
    /// The game's tick, the world shown.
    Tick,
    /// The lobby again, or the game's exit.
    Over,
}

enum Action {
    None,
    /// Play these in the match's scene.
    Play(Vec<KeptParticle>),
    /// The frame is not shown.
    Unseen,
    /// Take these out of the scene and give them back.
    Remove(Vec<KeptParticle>),
    /// Give these back: they play nowhere.
    Release(Vec<KeptParticle>),
}

/// What patch 499 waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Systems are asked for and not back.
    Asking,
    /// Nothing is awaited: the world can be shown, or its rehearsal is over.
    Ready,
    /// The world's frames are drawn unseen.
    Unseen,
}

impl Rehearsal {
    fn turn(&mut self, event: Event) -> Action {
        match (core::mem::replace(self, Rehearsal::Idle), event) {
            (Rehearsal::Idle, Event::Asked(count)) if count > 0 => {
                *self = Rehearsal::Asked { waiting: count, systems: Vec::new() };
                Action::None
            }
            (Rehearsal::Asked { waiting, systems }, Event::Asked(count)) => {
                *self = Rehearsal::Asked { waiting: waiting + count, systems };
                Action::None
            }
            (Rehearsal::Asked { waiting, mut systems }, Event::Arrived(system)) => {
                systems.extend(system);
                *self = Rehearsal::Asked { waiting: waiting.saturating_sub(1), systems };
                Action::None
            }
            // a system back when no rehearsal waits for it (the lobby came between): given back
            (state, Event::Arrived(Some(system))) => {
                *self = state;
                Action::Release(Vec::from([system]))
            }
            // with nothing back there is nothing to draw, and every frame is shown
            (Rehearsal::Asked { systems, .. }, Event::Shown) if systems.is_empty() => Action::None,
            (Rehearsal::Asked { systems, .. }, Event::Shown) => {
                *self = Rehearsal::Played { systems: systems.clone(), frames: PLAYED_FRAMES };
                Action::Play(systems)
            }
            (Rehearsal::Played { systems, frames }, Event::Frame) => {
                *self = match frames.saturating_sub(1) {
                    0 => Rehearsal::Drawn { systems },
                    frames => Rehearsal::Played { systems, frames },
                };
                Action::Unseen
            }
            (Rehearsal::Drawn { systems }, Event::Frame) => {
                *self = Rehearsal::Drawn { systems };
                Action::Unseen
            }
            (Rehearsal::Drawn { systems }, Event::Tick) => {
                *self = Rehearsal::Removed { frames: REMOVED_FRAMES };
                Action::Remove(systems)
            }
            (Rehearsal::Removed { frames }, Event::Frame) => {
                *self = match frames.saturating_sub(1) {
                    0 => Rehearsal::Idle,
                    frames => Rehearsal::Removed { frames },
                };
                Action::Unseen
            }
            (Rehearsal::Asked { systems, .. }, Event::Over) => Action::Release(systems),
            (Rehearsal::Played { systems, .. } | Rehearsal::Drawn { systems }, Event::Over) => Action::Remove(systems),
            (Rehearsal::Removed { .. }, Event::Over) => Action::None,
            (state, Event::Asked(_) | Event::Arrived(None) | Event::Shown | Event::Frame | Event::Tick | Event::Over) => {
                *self = state;
                Action::None
            }
        }
    }

    fn phase(&self) -> Phase {
        match self {
            Rehearsal::Asked { waiting, .. } if *waiting > 0 => Phase::Asking,
            Rehearsal::Idle | Rehearsal::Asked { .. } => Phase::Ready,
            Rehearsal::Played { .. } | Rehearsal::Drawn { .. } | Rehearsal::Removed { .. } => Phase::Unseen,
        }
    }
}

static REHEARSAL: Lock<Rehearsal> = Lock::new(Rehearsal::Idle);

fn turn(thread: &Thread, event: Event) -> Action {
    REHEARSAL.with(thread, |rehearsal| rehearsal.turn(event))
}

fn release(thread: &Thread, systems: Vec<KeptParticle>) {
    for system in systems {
        first_use::release(thread, system);
    }
}

/// A particle system instance's cook asks for its system (`first_use.particle_asked`): its path is
/// kept, once.
pub fn on_particle_asked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(path) = first_use::asked(ctx) {
        let path = path.with_nul();
        SYSTEMS.with(ctx.thread(), |systems| {
            if !systems.paths.iter().any(|known| **known == *path) {
                systems.paths.push(path.into());
            }
        });
    }
    Flow::Continue
}

/// Where the rehearsal is.
pub fn phase(thread: &Thread) -> Phase {
    REHEARSAL.with(thread, |rehearsal| rehearsal.phase())
}

/// A match is built, or loads on under the loading screen: an instance of every system no
/// rehearsal has asked for yet is asked for.
pub fn ask(thread: &Thread) {
    // the paths out of the lock: a query's cook comes back through `on_particle_asked`
    let new = SYSTEMS.with(thread, |systems| {
        let new = systems.paths[systems.asked..].to_vec();
        systems.asked = systems.paths.len();
        new
    });
    if !new.is_empty() {
        turn(thread, Event::Asked(new.len()));
        let mut serial = Serial::FIRST;
        for path in &new {
            let path = CStr::from_bytes_with_nul(path).expect("a path read to its NUL");
            resources::query_particle(thread, path, serial, first_use_on_loaded_entry());
            serial = serial.next();
        }
        log::line(&[Text("first_use: particle systems asked for a rehearsal, "), Dec(new.len() as u32)]);
    }
}

/// A system of ours is back (`resources.query_done`).
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    if let Arrived::Particle(_, system) = results.arrived(tag)
        && let Action::Release(systems) = turn(thread, Event::Arrived(system))
    {
        release(thread, systems);
    }
}

/// The systems taken out of the world's scene, the hud's screen effects with them, and given back.
fn remove(thread: &Thread, systems: Vec<KeptParticle>) {
    let stage = Stage::of_game(thread);
    for system in systems {
        if let Some(stage) = &stage {
            stage.remove(system);
        }
        first_use::release(thread, system);
    }
    if let Some(stage) = &stage {
        stage.screen_effects(false);
    }
}

/// The match's world is shown (patch 499): the systems play before its camera, and its frames are
/// unseen until they are taken out again.
pub fn shown(thread: &Thread) {
    match (turn(thread, Event::Shown), Stage::of_game(thread)) {
        (Action::Play(systems), Some(stage)) => {
            let count = systems.len() as u32;
            for system in systems {
                stage.play(system);
            }
            let hud = stage.screen_effects(true);
            log::line(&[Text("first_use: particle systems played unseen, "), Dec(count), Text("; the hud's screen effects drawn, "), Dec(u32::from(hud))]);
        }
        // no world to play them in: none is drawn, and every frame is shown
        (Action::Play(_), None) => over(thread),
        _ => {}
    }
}

/// The game's tick while the world's frames are unseen (patch 499): the drawn systems are taken out.
pub fn tick(thread: &Thread) {
    if let Action::Remove(systems) = turn(thread, Event::Tick) {
        SYSTEMS.with(thread, |systems| systems.rehearsed = systems.asked);
        remove(thread, systems);
    }
}

/// The lobby is shown again, or the game exits (patch 499's `Over`): every frame is shown.
pub fn over(thread: &Thread) {
    // what was asked for and not drawn is asked for again by the next match
    SYSTEMS.with(thread, |systems| systems.asked = systems.rehearsed);
    match turn(thread, Event::Over) {
        Action::Release(systems) => release(thread, systems),
        Action::Remove(systems) => remove(thread, systems),
        Action::None | Action::Play(_) | Action::Unseen => {}
    }
}

/// The frame's Present (`render_output.swap_present`): a frame of the rehearsal is not shown, and
/// the game goes on as after a Present that succeeded.
pub fn on_swap_present(ctx: &mut Context<'_>) -> Flow<FirstUseOnSwapPresentExit> {
    match turn(ctx.thread(), Event::Frame) {
        Action::Unseen => {
            ctx.set_reg(Reg::Eax, 0);
            Flow::Exit(FirstUseOnSwapPresentExit::Presented)
        }
        _ => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(rehearsal: &mut Rehearsal, count: u32) -> u32 {
        (0..count).filter(|_| matches!(rehearsal.turn(Event::Frame), Action::Unseen)).count() as u32
    }

    /// The systems that came back play for their frames, are taken out at the game's tick, and
    /// the frames are unseen from the world's showing until the scene is without them.
    #[test]
    fn the_systems_are_drawn_in_frames_nobody_sees() {
        let (flash, smoke) = (KeptParticle::at(0x1000), KeptParticle::at(0x2000));
        let mut rehearsal = Rehearsal::Idle;
        rehearsal.turn(Event::Asked(3));
        rehearsal.turn(Event::Arrived(Some(flash)));
        rehearsal.turn(Event::Arrived(None));
        assert_eq!(rehearsal.phase(), Phase::Asking);
        rehearsal.turn(Event::Arrived(Some(smoke)));
        assert_eq!(rehearsal.phase(), Phase::Ready);
        // the lobby's frames under the loading screen are shown
        assert_eq!(frames(&mut rehearsal, 2), 0);
        assert!(matches!(rehearsal.turn(Event::Shown), Action::Play(systems) if systems == [flash, smoke]));
        assert_eq!(rehearsal.phase(), Phase::Unseen);
        // a tick before their frames are drawn takes nothing out
        assert!(matches!(rehearsal.turn(Event::Tick), Action::None));
        assert_eq!(frames(&mut rehearsal, PLAYED_FRAMES + 4), PLAYED_FRAMES + 4);
        assert!(matches!(rehearsal.turn(Event::Tick), Action::Remove(systems) if systems == [flash, smoke]));
        assert_eq!(rehearsal.phase(), Phase::Unseen);
        assert_eq!(frames(&mut rehearsal, REMOVED_FRAMES + 4), REMOVED_FRAMES);
        assert_eq!(rehearsal.phase(), Phase::Ready);
    }

    /// The lobby again while the systems play: they are taken out and every frame is shown.
    #[test]
    fn a_close_ends_the_rehearsal() {
        let flash = KeptParticle::at(0x1000);
        let mut rehearsal = Rehearsal::Idle;
        rehearsal.turn(Event::Asked(1));
        rehearsal.turn(Event::Arrived(Some(flash)));
        rehearsal.turn(Event::Shown);
        assert_eq!(frames(&mut rehearsal, 1), 1);
        assert!(matches!(rehearsal.turn(Event::Over), Action::Remove(systems) if systems == [flash]));
        assert_eq!(frames(&mut rehearsal, 3), 0);
        // one that comes back after it is given back too
        assert!(matches!(rehearsal.turn(Event::Arrived(Some(flash))), Action::Release(systems) if systems == [flash]));
    }

    /// With nothing asked for, every frame is shown and nothing is awaited.
    #[test]
    fn nothing_to_rehearse_hides_no_frame() {
        let mut rehearsal = Rehearsal::Idle;
        assert!(matches!(rehearsal.turn(Event::Asked(0)), Action::None));
        assert_eq!(rehearsal.phase(), Phase::Ready);
        assert!(matches!(rehearsal.turn(Event::Shown), Action::None));
        assert_eq!(frames(&mut rehearsal, 5), 0);
        assert!(matches!(rehearsal.turn(Event::Tick), Action::None));
        assert_eq!(rehearsal.phase(), Phase::Ready);
    }

    /// Queries that all failed leave nothing to play.
    #[test]
    fn failed_queries_are_not_waited_for() {
        let mut rehearsal = Rehearsal::Idle;
        rehearsal.turn(Event::Asked(2));
        assert_eq!(rehearsal.phase(), Phase::Asking);
        rehearsal.turn(Event::Arrived(None));
        assert_eq!(rehearsal.phase(), Phase::Asking);
        rehearsal.turn(Event::Arrived(None));
        assert_eq!(rehearsal.phase(), Phase::Ready);
        assert!(matches!(rehearsal.turn(Event::Shown), Action::None));
        assert_eq!(frames(&mut rehearsal, 3), 0);
    }

    /// No frame is hidden before the world is shown, and none once the lobby is back.
    #[test]
    fn frames_are_shown_outside_the_rehearsal() {
        let mut rehearsal = Rehearsal::Idle;
        rehearsal.turn(Event::Asked(3));
        assert_eq!(frames(&mut rehearsal, 4), 0);
        assert!(matches!(rehearsal.turn(Event::Over), Action::Release(systems) if systems.is_empty()));
        assert_eq!(rehearsal.phase(), Phase::Ready);
        assert_eq!(frames(&mut rehearsal, 4), 0);
    }
}
