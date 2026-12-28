//! Patch 623: a mission's part of its map (docs/notes/mission_maps.md, "Parts").
//!
//! The game builds a project from one config, so the part is composed into that config before the
//! game reads it: walls, bodies, zones, lamps and points alike are then the game's own work, and a
//! part that is off was never made. The loaded config is not written into; its root is moved to a
//! composed one and moved back when the project that holds it goes. That object is made by the call
//! we hook, so the match's end, a leave in the middle of loading and a given-up load all pass its
//! destructor.
#![forbid(unsafe_code)]

use ::map_part::MISSION;

use crate::mission_rule;
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::mission_parts::{self as native, Creating, Missed, Refusal, Root};
use crate::vostok::{Context, Flow, Lock, NoExit};

use book::Book;

mod book;

static COMPOSED: Lock<Book<Root>> = Lock::new(Book::new());
/// The last composition given back, whose records outlive its project's destructor: freed when the
/// next one is given back.
static GONE: Lock<Option<Root>> = Lock::new(None);

/// A project is about to be built of its config.
pub fn on_create(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(project) = Creating::at(ctx) else { return Flow::Continue };
    // A project of this config that still stands has it composed: this one begins from the loaded one.
    COMPOSED.with(thread, |book| {
        if let Some(root) = book.of(project.config()) {
            project.uncomposed(root);
        }
    });
    if !mission_rule::running(thread) {
        return Flow::Continue;
    }
    match project.compose(MISSION, say_missed) {
        Ok(Some((root, tally))) => match COMPOSED.with(thread, |book| book.hold(project.config(), root)) {
            Ok(()) => log::line(&[
                Text("mission parts: the map is built with the mission's part; its drops matched: "),
                Dec(tally.matched), Text(" of "), Dec(tally.named),
            ]),
            Err(root) => {
                project.uncomposed(&root);
                log::refusal(thread, &[Text("mission parts: too many projects stand, the map is built without the part")]);
            }
        },
        Ok(None) => {}
        // The data is wrong alike in every game of the match: all of them build the plain map.
        Err(Refusal::Unfit(_)) => {
            log::refusal(thread, &[Text("mission parts: the part does not fit its project, the map is built without it")]);
        }
        Err(Refusal::NoRoom) => {
            log::refusal(thread, &[Text("mission parts: no memory for the part, the map is built without it")]);
        }
    }
    Flow::Continue
}

/// A drop that matched nothing: what it names stays in the game's map and not in the server's.
fn say_missed(missed: Missed<'_>) {
    let line = [
        Text("mission parts: a drop matched nothing: "), Text(missed.list), Text(" "), Dec(missed.at), Text(" "),
        Text(missed.called), Text(", a value of the unread type "), Dec(missed.unread.map_or(0, u32::from)),
    ];
    // the last two pieces only where there is such a value
    log::line(&line[..if missed.unread.is_some() { line.len() } else { line.len() - 2 }]);
}

/// A project goes: its config gets the loaded root back before anything of it is released.
pub fn on_destroy(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(project) = native::Destroying::at(ctx) else { return Flow::Continue };
    let Some((root, last)) = COMPOSED.with(thread, |book| book.release(project.config())) else { return Flow::Continue };
    if last {
        project.uncomposed(&root);
    }
    GONE.with(thread, |gone| *gone = Some(root));
    Flow::Continue
}
