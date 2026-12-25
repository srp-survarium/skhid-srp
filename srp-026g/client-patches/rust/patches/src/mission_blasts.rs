//! Patch 618: the blasts of a mission (docs/notes/client_patch.md): the burst and the bang of the game's own frag
//! grenade, seen and heard where the match server sets one off. The rule's state, patch 600's part of the world,
//! says when each last went off, so every game shows it at the same time. A game shows each going off once, as it
//! plays a stroke of a sound (patch 614). Nothing is hit: nobody is hurt and nothing breaks.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::tables::Point;
use mission_rule::{BLASTS, BlastRow, SOUNDS, blasts};

use crate::mission_rule::with_rule;
use crate::mission_sounds::{Asset, Strokes, unheard};
use crate::this_match::ThisMatch;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptParticle, QueryResults, QueryTag, Serial};
use crate::vostok::sound::Emitter;
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, mission_blasts_on_loaded_entry};

/// What the game's frag grenades burst with and sound like (their `particle_explosion` and `sound_explosion`).
const BURST: &CStr = c"fx/explosions/grenade_exp";
const BANG: &CStr = c"weapons/f1";

// The strokes of the sounds hold one for each blast.
const _: () = assert!(BLASTS == SOUNDS);

struct Assets {
    bang: Asset<Emitter>,
    /// An instance of the particle system for each blast, so that one does not take another's from its place.
    bursts: [Asset<KeptParticle>; BLASTS as usize],
}

static LOADED: Lock<Assets> =
    Lock::new(Assets { bang: Asset::Unasked, bursts: [const { Asset::Unasked }; BLASTS as usize] });

/// The latest going off that this game has shown of each blast of its mission.
static LAST: GameCell<ThisMatch<Strokes>> = GameCell::new(ThisMatch::NONE);

/// Every frame after the simulation's move: the blasts that go off are seen and heard at their places.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let due = world.newest_time().and_then(|now| {
        with_rule(thread, |rule, tables| {
            let places: [Option<Point>; BLASTS as usize] = row_by_row(|row| tables.blast(row));
            (places, row_by_row(|row| rule.blast_to_show(tables, row, now.0)))
        })
    });
    let Some((places, due)) = due else { return Flow::Continue };
    if places.iter().flatten().next().is_none() {
        return Flow::Continue;
    }
    ask(thread, &places);
    let last = LAST.get(thread).of(thread).unwrap_or_default();
    let new = unheard(world.playback(), last, due);
    LAST.set(thread, ThisMatch::now(thread, core::array::from_fn(|row| new[row].or(last[row]))));
    for row in 0..places.len() {
        if let (Some(_), Some(point)) = (new[row], places[row]) {
            show(thread, &world, row, point);
        }
    }
    Flow::Continue
}

fn row_by_row<T: Copy>(of: impl Fn(BlastRow) -> Option<T>) -> [Option<T>; BLASTS as usize] {
    let mut rows = [None; BLASTS as usize];
    for row in blasts() {
        rows[usize::from(row.get())] = of(row);
    }
    rows
}

fn show(thread: &Thread, world: &GameWorld<'_>, row: usize, point: Point) {
    let Some(at) = WorldPoint::parse(point.position()) else { return };
    LOADED.with(thread, |assets| {
        if let Asset::Ready(burst) = &assets.bursts[row] {
            world.play_particle_anew(*burst, at);
        }
        if let Asset::Ready(bang) = &assets.bang {
            world.play_sound_at(bang, at);
        }
    });
}

fn serial(row: usize) -> Serial {
    (0..row).fold(Serial::FIRST, |serial, _| serial.next())
}

/// The bang is asked for once, and a burst once for each row that a mission has had.
fn ask(thread: &Thread, places: &[Option<Point>; BLASTS as usize]) {
    let (bang, bursts) = LOADED.with(thread, |assets| {
        let bang = matches!(assets.bang, Asset::Unasked);
        if bang {
            assets.bang = Asset::Asked;
        }
        let bursts: [bool; BLASTS as usize] = core::array::from_fn(|row| {
            let unasked = places[row].is_some() && matches!(assets.bursts[row], Asset::Unasked);
            if unasked {
                assets.bursts[row] = Asset::Asked;
            }
            unasked
        });
        (bang, bursts)
    });
    if bang {
        resources::query_composite(thread, BANG, Serial::FIRST, mission_blasts_on_loaded_entry());
    }
    for (row, _) in bursts.iter().enumerate().filter(|&(_, &unasked)| unasked) {
        resources::query_particle(thread, BURST, serial(row), mission_blasts_on_loaded_entry());
    }
}

/// A query of the burst or the bang came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    let loaded = match results.arrived(tag) {
        Arrived::Track(_, bang) => {
            let loaded = bang.is_some();
            LOADED.with(thread, |assets| assets.bang = bang.map_or(Asset::Missing, Asset::Ready));
            loaded
        }
        Arrived::Particle(arrived, burst) => {
            let Some(row) = (0..BLASTS as usize).find(|&row| serial(row) == arrived) else { return };
            let loaded = burst.is_some();
            LOADED.with(thread, |assets| assets.bursts[row] = burst.map_or(Asset::Missing, Asset::Ready));
            loaded
        }
        _ => return,
    };
    if !loaded {
        log::line(&[Text("mission blasts: the burst or the bang did not load, so a blast is not all there")]);
    }
}
