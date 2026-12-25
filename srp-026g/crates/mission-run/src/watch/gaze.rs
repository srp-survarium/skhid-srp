//! What a player has his eyes on: a rule waits until one of them has looked at something for long enough.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::Mission;
use mission::story::Happening;

use super::super::run::{Happened, LookedFor};
use super::{Player, Sight};

/// Since when a player has been looking at each of these.
pub(super) type Gazes = BTreeMap<LookedFor, Gaze>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gaze {
    since: Duration,
    is_told: bool,
}

/// His gazes at this look after those of the last one, and what he has now looked at for long enough: each once until he looks
/// away.
pub(super) fn goes_on(
    before: &Gazes,
    player: &Player,
    waited_for: &BTreeSet<LookedFor>,
    sight: &Sight,
    mission: &Mission,
) -> (Gazes, Vec<Happened>) {
    let (mut gazes, mut looked) = (Gazes::new(), Vec::new());
    for one in waited_for {
        if !player.eye.sees(&one.at, one.within, sight, mission) {
            continue;
        }
        let first = Gaze { since: sight.at, is_told: false };
        let mut gaze = before.get(one).copied().unwrap_or(first);
        if !gaze.is_told && sight.at.saturating_sub(gaze.since) >= one.hold.duration() {
            gaze.is_told = true;
            let what = Happening::Look { at: one.at.clone(), within: one.within, hold: one.hold };
            looked.push(Happened { at: sight.at, what });
        }
        gazes.insert(one.clone(), gaze);
    }
    (gazes, looked)
}
