//! What every player's minimap gives of an enemy, seen or not (`HUD-LEDGER.md`, `ArtefactOnMap`): the dot of the player who carries
//! Catch the Artifact's artefact. The map is flat: it says where he is across, and on which floor there is the bot's own guess
//! ([`height_at`]). A percept of [`Source::Hud`] steers routes and looks as a callout does; the motor cannot aim at it.

use mapdata::Vec3;

use super::super::tactics::Tactics;
use super::super::view::{MatchView, PlaceView};
use super::memory::{Memory, Percept, Source};

/// How well a player reads a place off the map, metres: about the dot's own width on the Tab map (GUESS).
const DOT_ERROR_M: f32 = 2.0;
/// The floors of a dot are looked for this far round it, metres: he may stand on what no bot walks on (a crate, a ledge).
const FLOOR_WITHIN_M: f32 = 3.0;

/// The marked dot, as `me` reads it with what it knows of him in `memory`; none while nobody but `me` carries the artefact.
/// `in_sight`: whether `me` looks at a place now and would see a man who stood there.
pub(in super::super) fn carrier_dot(
    view: &MatchView,
    me: &PlaceView,
    memory: &Memory,
    tactics: &Tactics,
    in_sight: impl FnMut(Vec3) -> bool,
) -> Option<Percept> {
    let carrier = view.place(view.standing.artefact_carrier()?)?;
    if !carrier.present || !carrier.alive || carrier.side == me.side {
        return None;
    }
    // Of his place the map shows no height: his own is not read.
    let (x, z) = (carrier.feet.x, carrier.feet.z);
    let last = memory.tracks().iter().find(|track| track.who == carrier.place).map(|track| track.at.y);
    let y = height_at(tactics, x, z, last, in_sight).or(last).unwrap_or(me.feet.y);
    Some(Percept { who: carrier.place, at: Vec3::new(x, y, z), error_m: DOT_ERROR_M, time: view.clock, source: Source::Hud, busy: false })
}

/// The floor a bot takes a dot at `x`, `z` to be on, by its height, among those it can walk to there: the nearest to `last`, the height
/// it last had him at (its own sight or hearing, a dot since: so the guess goes up a stair with him); with none, the lowest, where
/// one looks first. A floor it has `in_sight`, and so without him, gives way to the next; no such floor is kept in mind, so his own
/// sound from it brings the guess back there. None: no floor there.
fn height_at(tactics: &Tactics, x: f32, z: f32, last: Option<f32>, mut in_sight: impl FnMut(Vec3) -> bool) -> Option<f32> {
    let (grid, r, dot) = (&tactics.world.grid, FLOOR_WITHIN_M, Vec3::new(x, 0.0, z));
    let across = |floor: &Vec3| floor.distance_xz(dot);
    let floors = grid.floors_in([x - r, z - r, x + r, z + r]).filter(|&node| tactics.walkable(node)).map(|node| grid.position(node));
    let floors: Vec<Vec3> = floors.filter(|floor| across(floor) <= r).collect();
    // The nearest of them across, and those over and under it.
    let nearest = floors.iter().map(across).min_by(f32::total_cmp)?;
    let mut heights: Vec<f32> = floors.iter().filter(|floor| across(floor) == nearest).map(|floor| floor.y).collect();
    let order = |height: f32| last.map_or(height, |last| (height - last).abs());
    heights.sort_by(|&a, &b| order(a).total_cmp(&order(b)));
    // One floor there is his, whatever is in sight.
    if heights.len() == 1 {
        return Some(heights[0]);
    }
    heights.iter().copied().find(|&height| !in_sight(Vec3::new(x, height, z))).or_else(|| heights.first().copied())
}
