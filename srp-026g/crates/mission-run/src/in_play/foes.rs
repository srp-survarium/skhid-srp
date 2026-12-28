//! An enemy's remarks ([`mission::remark::Remark`]): which of those due in a round he calls, and whether he can say it
//! truly. A friend's lines and the story's go first; the pause between his own is the panels' ([`super::super::tell`]).

use std::time::Duration;

use mission::map::Position;

use super::super::run::{Run, Said};
use super::super::watch::Sight;

/// So far he, or one of his group, makes out a player who lies, in metres.
const SEEN_WITHIN: f64 = 40.0;
/// The heights of the eyes of a man who stands and of the middle of one who lies, in metres over their feet.
const EYES: f64 = 1.6;
const LIES: f64 = 0.4;

/// Takes the enemies' remarks out of those of a round.
pub(super) fn take(remarks: &mut Vec<Said>) -> Vec<Said> {
    let (foes, friends) = std::mem::take(remarks).into_iter().partition(|said| said.foe.is_some());
    *remarks = friends;
    foes
}

/// Those that can be said truly, the one that matters most first; of two that matter as much the first by name.
pub(super) fn in_turn(mut foes: Vec<Said>, sight: &Sight, run: &Run) -> Vec<Said> {
    foes.retain(|said| said.foe.as_ref().is_some_and(|foe| !foe.of_the_fallen) || sees_the_fallen(said, sight, run));
    foes.sort_by_key(|said| said.foe.as_ref().map(|foe| (std::cmp::Reverse(foe.rank), foe.remark.clone())));
    foes
}

/// Whether the speaker or a man of his group sees a player who lies.
fn sees_the_fallen(said: &Said, sight: &Sight, run: &Run) -> bool {
    let men = run.mission().cast.men();
    let his = men.iter().find(|man| man.character.is_some_and(|character| character.name == said.speaker));
    let Some(group) = his.map(|man| &man.group) else {
        return false;
    };
    let raised = |at: Position, by: f64| Position { y: at.y + by, ..at };
    let mates = sight.men.iter().filter(|&(&man, _)| men.get(man).is_some_and(|man| man.group == *group));
    mates.into_iter().any(|(_, &from)| {
        sight.down.values().any(|lying| {
            let is_near = (lying.feet.x - from.x).hypot(lying.feet.z - from.z) <= SEEN_WITHIN;
            is_near && (sight.is_clear)(raised(from, EYES), raised(lying.feet, LIES))
        })
    })
}

/// How long after the last of its own an enemy's line of this rank may come.
pub(crate) fn pause(rank: u8, last: u8) -> Duration {
    if rank > last { Duration::from_secs(4) } else { Duration::from_secs(12) }
}
