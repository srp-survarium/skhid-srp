//! What every player's minimap gives of an enemy, seen or not (`HUD-LEDGER.md`, `ArtefactOnMap`): the dot of the player who carries
//! Catch the Artifact's artefact. A percept of [`Source::Hud`] steers routes and looks as a callout does; the motor cannot aim at it.

use super::super::side::Side;
use super::super::view::MatchView;
use super::memory::{Percept, Source};

/// How well a player reads a place off the map, metres: about the dot's own width on the Tab map (GUESS).
const DOT_ERROR_M: f32 = 2.0;

/// The marked dot, for a player of `side`; none while nobody but `side` itself carries the artefact.
pub(in super::super) fn carrier_dot(view: &MatchView, side: Side) -> Option<Percept> {
    let carrier = view.place(view.standing.artefact_carrier()?)?;
    (carrier.present && carrier.alive && carrier.side != side).then_some(Percept {
        who: carrier.place,
        at: carrier.feet,
        error_m: DOT_ERROR_M,
        time: view.clock,
        source: Source::Hud,
        busy: false,
    })
}
