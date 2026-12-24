//! A mission for one match: how many men it has hangs on the level and on the number of players.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;
use std::ops::Deref;

use crate::cast::People;
use crate::words::Relation;
use crate::{Cast, Mission, Name};

/// A mission with the men of one match. The lobby and the server that plays the match both begin with it, so they find
/// the same men in the same order. After that it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct ForMatch {
    pub(crate) mission: Mission,
    pub(crate) level: Name,
}

/// The mission does not offer this level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotOffered(pub Name);

impl Mission {
    /// The mission at this level with so many players. The level's factor is for the sides that are
    /// hostile to the players at the start: one that turns later keeps its numbers.
    pub fn for_match(mut self, level: &Name, players: u8) -> Result<ForMatch, NotOffered> {
        if !self.head.difficulties.contains(level) {
            return Err(NotOffered(level.clone()));
        }
        let factor = self.shared.difficulties[level].count;
        let Cast {
            sides,
            players: own,
            ..
        } = &self.cast;
        let is_foe = |side: &&Name| self.cast.relation(side, own) == Relation::Hostile;
        let foes: BTreeSet<Name> = sides.iter().filter(is_foe).cloned().collect();
        for group in self.cast.groups.values_mut() {
            let factor = if foes.contains(&group.side) {
                factor
            } else {
                1.0
            };
            for people in &mut group.people {
                match people {
                    People::Character(_) => {}
                    People::Unnamed {
                        count, per_player, ..
                    } => {
                        let more = per_player.take().unwrap_or(0.0);
                        let beyond_the_first = f64::from(players.saturating_sub(1));
                        let written = half_up(*count as f64 + more * beyond_the_first);
                        *count = half_up(written * factor).max(1.0) as i64;
                    }
                }
            }
        }
        Ok(ForMatch {
            mission: self,
            level: level.clone(),
        })
    }
}

/// The nearest whole number, a half up. A product can lie a hair beside the half that it has on paper: 90 times 1.15 is
/// 103.49999999999999 here.
fn half_up(number: f64) -> f64 {
    const HAIR: f64 = 1e-9;
    (number + 0.5 + HAIR).floor()
}

impl Deref for ForMatch {
    type Target = Mission;

    fn deref(&self) -> &Mission {
        &self.mission
    }
}

impl std::error::Error for NotOffered {}

impl fmt::Display for NotOffered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the mission does not offer the level '{}'", self.0)
    }
}
