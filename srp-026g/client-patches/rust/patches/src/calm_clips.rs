//! A stand-in for a first try in the game (vostok/calm_clips.rs). Not to be merged.
#![forbid(unsafe_code)]

use mission_rule::Place;

use crate::vostok::calm_walk::List;
use crate::vostok::memory_profile::environment;
use crate::vostok::{Context, Flow, GameCell, NoExit, Thread, calm_clips as native};

/// `SKHID_CALM_TRY=<from>-<to>,...`: when the men of the list's gun are calm, ms.
const VARIABLE: &[u8] = b"SKHID_CALM_TRY\0";
const MOST: usize = 8;

static CALM: GameCell<Option<[(u32, u32); MOST]>> = GameCell::new(None);
static MEN: GameCell<u32> = GameCell::new(0);

fn parse(text: &[u8]) -> [(u32, u32); MOST] {
    let mut spans = [(0, 0); MOST];
    let text = core::str::from_utf8(text).unwrap_or("");
    for (span, part) in spans.iter_mut().zip(text.split(',')) {
        if let Some((from, to)) = part.trim().split_once('-') {
            *span = (from.parse().unwrap_or(0), to.parse().unwrap_or(0));
        }
    }
    spans
}

pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(place) = native::look(ctx) {
        MEN.update(ctx.thread(), |men| men | 1 << place);
        native::say(ctx);
    }
    Flow::Continue
}

pub fn list(thread: &Thread) -> Option<List<'_>> {
    native::list(thread)
}

pub fn calm(thread: &Thread, place: Place) -> bool {
    let spans = CALM.get(thread).unwrap_or_else(|| {
        let mut room = [0; 256];
        let spans = environment(thread, VARIABLE, &mut room).map_or([(0, 0); MOST], parse);
        CALM.set(thread, Some(spans));
        spans
    });
    let now = native::time(thread);
    MEN.get(thread) & 1 << place.get() != 0 && spans.iter().any(|(from, to)| (*from..*to).contains(&now))
}
