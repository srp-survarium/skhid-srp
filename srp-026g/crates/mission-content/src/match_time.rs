//! Whether a match on the map of a mission lasts as long as the mission can.
//!
//! The clock of the match runs on where that of the mission stands still, in a short scene, and where it goes
//! back, at a restart. When it has run out the match ends, whatever is played.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::Seconds;

use crate::files::{FileFault, Sources};

/// A mission that can last longer than a match on its map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CutShort {
    mission: Seconds,
    match_time: Seconds,
}

/// What is wrong when a match on the map of the mission ends after `match_time`.
pub fn cut_short(sources: &Sources, match_time: Seconds) -> Option<FileFault> {
    let mission = longest(sources);
    (mission > match_time).then(|| {
        let head = sources.head_file();
        let lines = head.checked.lines().once("mission").block();
        let line = lines.once("time-limit").node.line;
        head.fault(
            line,
            CutShort {
                mission,
                match_time,
            },
        )
    })
}

/// The longest that the mission can last: each time from its beginning, and with every short scene.
fn longest(sources: &Sources) -> Seconds {
    let head = sources.head();
    let scenes = sources
        .own_files()
        .filter(|file| file.checked.block() == "scene-file")
        .flat_map(|file| file.checked.lines().any("cutscene"));
    let scenes: f64 = scenes.map(|scene| scene.one::<Seconds>("most").0).sum();
    Seconds((head.restarts + 1) as f64 * (head.time_limit.0 + scenes))
}

impl fmt::Display for CutShort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "with its restarts and short scenes the mission can last {} s, and a match on its map ends after {} s",
            self.mission.0, self.match_time.0
        )
    }
}
