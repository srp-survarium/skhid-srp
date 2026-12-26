//! What a player has his eyes on: a rule waits until one of them has looked at something for long enough.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::Mission;
use mission::story::{Happening, Regard};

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
        let Some(hold) = holds(one, player, sight, mission) else {
            continue;
        };
        let first = Gaze { since: sight.at, is_told: false };
        let mut gaze = before.get(one).copied().unwrap_or(first);
        if !gaze.is_told && sight.at.saturating_sub(gaze.since) >= hold {
            gaze.is_told = true;
            let what = Happening::Look { at: one.at.clone(), how: one.how.clone() };
            looked.push(Happened { at: sight.at, what });
        }
        gazes.insert(one.clone(), gaze);
    }
    (gazes, looked)
}

/// How long what he does now has to last, if he does what is waited for.
fn holds(one: &LookedFor, player: &Player, sight: &Sight, mission: &Mission) -> Option<Duration> {
    let (does, hold) = match &one.how {
        Regard::Eyes { within, hold } => (player.eye.sees(&one.at, *within, sight, mission), hold.duration()),
        Regard::Sights { within, hold } => {
            (player.aims && player.eye.sees(&one.at, *within, sight, mission), hold.duration())
        }
        Regard::Line { from } => (
            mission.map.is_inside(from, &player.feet) && player.eye.has_line_to(&one.at, sight, mission),
            Duration::ZERO,
        ),
        Regard::Harm => (false, Duration::ZERO),
    };
    does.then_some(hold)
}
