//! A mission for one match: how many men it has hangs on the level and on the number of players.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::fmt;
use std::ops::Deref;

use match_place::PLACES;

use crate::bodies::{NoBody, Wardrobe};
use crate::cast::{Mix, People};
use crate::story::{Deed, Step, Timing};
use crate::{Mission, Name};

/// A mission with the men of one match. The lobby and the server that plays the match both begin with it, so they find
/// the same men in the same order. After that it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct ForMatch {
    pub(crate) mission: Mission,
    pub(crate) level: Name,
    players: u8,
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
        let foes = self.cast.foes();
        let of_match = |count, per_player, factor| men_of_line(count, per_player, players, factor);
        // A count of things is the same at every level: the level's factor is for men alone.
        for tally in self.objectives.values_mut().filter_map(|objective| objective.count.as_mut()) {
            tally.of = of_match(tally.of, tally.per_player.take(), 1.0);
        }
        let waves = self.waves();
        // How many a pressure keeps in the fight is a count of men like any other.
        let groups = &self.cast.groups;
        let factor_of = |group: &Name| if groups.get(group).is_some_and(|group| foes.contains(&group.side)) { factor } else { 1.0 };
        let factors: Vec<f64> = waves.iter().map(|wave| factor_of(&wave.group)).collect();
        self.each_step(&mut |step| {
            if let Step::Deed(Deed::Wave { wave, timing: Timing::Pressure(pressure), .. }) = step {
                pressure.keep = of_match(pressure.keep, pressure.per_player.take(), factors[usize::from(*wave)]);
            }
        });
        // A wave that is lost here would leave a match short of its men, and nothing would say so.
        for wave in &waves {
            assert!(
                self.cast.groups.contains_key(&wave.group),
                "the wave {} is of '{}', which is no group of the cast",
                wave.wave,
                wave.group
            );
        }
        for group in self.cast.groups.values_mut() {
            // Whoever can return is in the cast from the start, as a wave's men are.
            let of_returns = group.returns.iter_mut().filter_map(|returns| {
                let seats = returns.seats(players);
                (returns.count, returns.per_player, returns.most) = (seats, None, seats);
                (seats > 0).then(|| People::Wave { wave: returns.wave, count: seats, person: returns.person.clone() })
            });
            let of_returns: Vec<People> = of_returns.collect();
            group.people.extend(of_returns);
        }
        for (name, group) in &mut self.cast.groups {
            let factor = if foes.contains(&group.side) {
                factor
            } else {
                1.0
            };
            for people in &mut group.people {
                match people {
                    People::Character(_) | People::Wave { .. } => {}
                    People::Unnamed {
                        count, per_player, ..
                    } => *count = of_match(*count, per_player.take(), factor),
                }
            }
            for wave in waves.iter().filter(|wave| wave.group == *name) {
                let factor = if wave.takes_factor { factor } else { 1.0 };
                let size = of_match(wave.count, wave.per_player, factor);
                let of_wave = split(size, &group.mix).into_iter();
                group
                    .people
                    .extend(of_wave.map(|(count, mix)| People::Wave {
                        wave: wave.wave,
                        count,
                        person: mix.person.clone(),
                    }));
            }
        }
        Ok(ForMatch {
            mission: self,
            level: level.clone(),
            players,
        })
    }
}

/// How many men a line of `count` brings to a match of so many players, with `per_player` more for each player beyond
/// the first and then the level's `factor`: each step rounded, a half up, and never under one. The checker counts a
/// mission's largest match by this too, so there is one sum.
pub fn men_of_line(count: i64, per_player: Option<f64>, players: u8, factor: f64) -> i64 {
    let beyond_the_first = f64::from(players.saturating_sub(1));
    let written = half_up(count as f64 + per_player.unwrap_or(0.0) * beyond_the_first);
    half_up(written * factor).max(1.0) as i64
}

/// So many men as the shares say: each kind its share rounded down, and the men who are left one each to the kinds
/// that were cut the most, the earlier line first. A kind of whom nobody comes is left out.
fn split(size: i64, mix: &[Mix]) -> Vec<(i64, &Mix)> {
    let shares: i64 = mix.iter().map(|mix| mix.share).sum();
    let cut = mix.iter().map(|mix| (size * mix.share) % shares);
    let mut counts: Vec<i64> = mix.iter().map(|mix| size * mix.share / shares).collect();
    let left = size - counts.iter().sum::<i64>();
    let mut order: Vec<(usize, i64)> = cut.enumerate().collect();
    order.sort_by_key(|(line, cut)| (Reverse(*cut), *line));
    for (line, _) in order.into_iter().take(left.try_into().unwrap_or(0)) {
        counts[line] += 1;
    }
    let counts = counts.into_iter().zip(mix);
    counts.filter(|(count, _)| *count > 0).collect()
}

/// The nearest whole number, a half up. A product can lie a hair beside the half that it has on paper: 90 times 1.15 is
/// 103.49999999999999 here.
pub(crate) fn half_up(number: f64) -> f64 {
    const HAIR: f64 = 1e-9;
    (number + 0.5 + HAIR).floor()
}

impl ForMatch {
    /// The level that the match is played at.
    pub fn level(&self) -> &Name {
        &self.level
    }

    /// The bodies of its match: every place that is no player's can be one.
    pub fn wardrobe(&self) -> Result<Wardrobe, NoBody> {
        Wardrobe::deal(&self.cast, PLACES.saturating_sub(self.players).into())
    }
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
