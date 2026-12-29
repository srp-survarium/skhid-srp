//! What every player's minimap gives of an enemy, seen or not (`HUD-LEDGER.md`, `ArtefactOnMap`): the dot of the player who carries
//! Catch the Artifact's artefact. The map is flat: it says where he is across, and on which floor there is the side's own guess
//! ([`super::marked::Marked::floor`]). A percept of [`Source::Hud`] steers routes and looks as a callout does; the motor cannot aim at it.

use mapdata::Vec3;

use super::super::tactics::Tactics;
use super::super::view::{MatchView, PlaceView};
use super::TeamKnowledge;
use super::marked::marked_man;
use super::memory::{Percept, Source};

/// How well a player reads a place off the map, metres: about the dot's own width on the Tab map (GUESS).
const DOT_ERROR_M: f32 = 2.0;
/// The floors of a dot are looked for this far round it, metres: he may stand on what no bot walks on (a crate, a ledge).
const FLOOR_WITHIN_M: f32 = 3.0;

impl TeamKnowledge {
    /// The marked dot as this side's bot `me` reads it after its senses gave `sensed` in this think; none while nobody but `me` carries
    /// the artefact. `in_sight`: whether `me` looks at a place now and would see a man who stood there; `notice_ms`: how long it takes
    /// to notice him there.
    pub(in super::super) fn carrier_dot(
        &mut self,
        view: &MatchView,
        me: &PlaceView,
        tactics: &Tactics,
        sensed: &[Percept],
        mut in_sight: impl FnMut(Vec3) -> bool,
        notice_ms: impl Fn(Vec3) -> u32,
    ) -> Option<Percept> {
        let marked = self.marked.as_mut()?;
        let carrier = marked_man(view, me.side).filter(|man| man.place == marked.who)?;
        // Of his place the map shows no height: his own is not read.
        let (x, z, now) = (carrier.feet.x, carrier.feet.z, view.clock);
        let own = |percept: &&Percept| percept.who == marked.who && matches!(percept.source, Source::Seen | Source::Heard);
        let own = sensed.iter().rfind(own).map(|percept| percept.at.y);
        if let Some(height) = own {
            marked.sensed(height);
        }
        let floors = floors_at(tactics, x, z);
        let mut floor = marked.floor(&floors, now);
        // One floor there is his, whatever is in sight.
        if own.is_none()
            && floors.len() > 1
            && let Some(guess) = floor
        {
            let there = Vec3::new(x, guess, z);
            marked.looked(guess, in_sight(there), notice_ms(there), now);
            floor = marked.floor(&floors, now);
        }
        let at = Vec3::new(x, floor.unwrap_or(me.feet.y), z);
        Some(Percept { who: marked.who, at, error_m: DOT_ERROR_M, time: now, source: Source::Hud, busy: false })
    }
}

/// The heights a dot at `x`, `z` may be on: the floors one can walk to that are the nearest to it across, over and under each other.
fn floors_at(tactics: &Tactics, x: f32, z: f32) -> Vec<f32> {
    let (grid, r, dot) = (&tactics.world.grid, FLOOR_WITHIN_M, Vec3::new(x, 0.0, z));
    let across = |floor: &Vec3| floor.distance_xz(dot);
    let floors = grid.floors_in([x - r, z - r, x + r, z + r]).filter(|&node| tactics.walkable(node)).map(|node| grid.position(node));
    let floors: Vec<Vec3> = floors.filter(|floor| across(floor) <= r).collect();
    let nearest = floors.iter().map(across).min_by(f32::total_cmp);
    floors.iter().filter(|floor| Some(across(floor)) == nearest).map(|floor| floor.y).collect()
}
