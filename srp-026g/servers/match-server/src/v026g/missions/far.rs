//! The men whom no player is near give up their bodies to those who wait for one.
//!
//! A mission says how far that is ([`mission::Distances`]). A man who has been farther than `far` from every player for a while,
//! with nothing on, unhurt and with all that he came with, may give his body to another: a body that his next life gets is then no
//! different from the one that he had. At least `floor` men of his group keep theirs. He comes back when a player is nearer than
//! `near` to where he was, or when the story needs him.

use std::collections::BTreeMap;

use mission::{Distances, Metres, Name};

use super::story_clock::StoryTime;

/// In metres, where the mission's line names no number.
const NEAR: f64 = 60.0;
const FAR: f64 = 90.0;
/// In men of a group, where the mission's line names no number.
const FLOOR: usize = 3;
/// In milliseconds. So long must a man be far and idle before he gives up his body, so that one at the edge does not flicker.
const RESTS_FOR: u32 = 10_000;

/// The distances of a mission and how long each of its men has been far enough to give up his body.
#[derive(Debug)]
pub struct Far {
    /// None: the mission says nothing of distances, and nobody who lives gives up his body.
    rules: Option<Rules>,
    /// By the mission's list: since when the man has been free to give up his body, and how far from the nearest player he is.
    idle: Vec<Option<Idle>>,
}

#[derive(Clone, Copy, Debug)]
struct Rules {
    near: f64,
    far: f64,
    floor: usize,
}

#[derive(Clone, Copy, Debug)]
struct Idle {
    since: StoryTime,
    away_m: f64,
}

/// What holds a man to his body.
#[derive(Clone, Copy, Debug, Default)]
pub struct Claims {
    /// The games have him, alive.
    pub is_in: bool,
    /// The story speaks of him by name.
    pub is_named: bool,
    /// The story has something for him to do, or a change of guard does.
    pub is_asked_for: bool,
    /// He has fallen and lies.
    pub lies: bool,
    /// He has nothing on and nothing has changed him ([`crate::v026g::bots::Bots::can_give_up`]).
    pub is_at_rest: bool,
}

impl Claims {
    pub fn leave_him_free(self) -> bool {
        self.is_in && self.is_at_rest && !self.is_named && !self.is_asked_for && !self.lies
    }
}

/// The men who may give up their bodies now, and how many of each group can.
#[derive(Debug, Default)]
pub struct Spare {
    /// The farthest first.
    men: Vec<(usize, Name)>,
    /// By group: how many more of it may go.
    over_floor: BTreeMap<Name, usize>,
    taken: Vec<usize>,
}

impl Far {
    pub fn of(distances: Option<Distances>, men: usize) -> Far {
        let rules = distances.map(|Distances { near, far, floor }| {
            let near = near.map_or(NEAR, |Metres(metres)| metres);
            let far = far.map_or(FAR, |Metres(metres)| metres);
            Rules {
                near,
                far: far.max(near),
                floor: floor.map_or(FLOOR, |men| usize::try_from(men).unwrap_or(0)),
            }
        });
        Far { rules, idle: vec![None; men] }
    }

    /// In metres: who was away comes back when a player is nearer than this to where he was. None: nobody is ever away.
    pub fn near(&self) -> Option<f64> {
        self.rules.map(|rules| rules.near)
    }

    /// Takes how it stands with the men at this time of the story. `away_of`: how far the nearest player is from a man who has
    /// a body and nothing on; None: he is not such a man.
    pub fn weighs(&mut self, now: StoryTime, away_of: impl Fn(usize) -> Option<f64>) {
        let Some(rules) = self.rules else { return };
        for (man, idle) in self.idle.iter_mut().enumerate() {
            let away = away_of(man).filter(|&metres| metres > rules.far);
            *idle = away.map(|away_m| Idle { since: idle.map_or(now, |idle| idle.since), away_m });
        }
    }

    /// Who may give up his body at this time. `group_of`: the group of each man who lives and has a body; None for any other.
    /// `is_unseen`: whether he can go without being seen to.
    pub fn spare<'a>(&self, now: StoryTime, group_of: impl Fn(usize) -> Option<&'a Name>, is_unseen: impl Fn(usize) -> bool) -> Spare {
        let Some(rules) = self.rules else { return Spare::default() };
        let mut living: BTreeMap<Name, usize> = BTreeMap::new();
        for group in (0..self.idle.len()).filter_map(&group_of) {
            *living.entry(group.clone()).or_default() += 1;
        }
        let over_floor = living.into_iter().map(|(group, men)| (group, men.saturating_sub(rules.floor))).collect();
        let mut men: Vec<(f64, usize, Name)> = self
            .idle
            .iter()
            .enumerate()
            .filter_map(|(man, idle)| {
                let idle = idle.filter(|idle| idle.since.saturating_add(RESTS_FOR) <= now)?;
                Some((idle.away_m, man, group_of(man)?.clone()))
            })
            .filter(|&(_, man, _)| is_unseen(man))
            .collect();
        men.sort_by(|(one, ..), (other, ..)| other.total_cmp(one));
        let men = men.into_iter().map(|(_, man, group)| (man, group)).collect();
        Spare { men, over_floor, taken: Vec::new() }
    }
}

impl Spare {
    /// The first of them whom `will_do` accepts and whose group can lose one more: he gives up his body.
    pub fn take(&mut self, will_do: impl Fn(usize) -> bool) -> Option<usize> {
        let at = self.men.iter().position(|(man, group)| will_do(*man) && self.over_floor.get(group).is_some_and(|&over| over > 0))?;
        let (man, group) = self.men.remove(at);
        if let Some(over) = self.over_floor.get_mut(&group) {
            *over -= 1;
        }
        self.taken.push(man);
        Some(man)
    }

    /// Who has given up his body.
    pub fn taken(&self) -> &[usize] {
        &self.taken
    }
}

#[cfg(test)]
mod tests;
