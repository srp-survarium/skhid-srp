//! What the calm men of a site do beyond holding their posts: at each gathering one pastime after another, drawn by
//! chance or told by the story, and broken off at the first sign of trouble.
//!
//! The draws are the match's: each gathering has a stream of its own from the match's id and its name, so that a new
//! line in a map's file changes nothing that the others draw. The whole is a value, which a checkpoint can keep.

use std::collections::BTreeSet;
use std::time::Duration;

use mission::shared::{Bearing, Pastime};
use mission::words::{Bark, Noise};
use mission::{Mission, Name, Span};

use super::posts::Posts;
use crate::v026g::registry::Draws;

/// How long after trouble has passed the men wait before they take something up again, in seconds.
const PAUSE_S: Span = Span { low: 5.0, high: 20.0 };

/// The gatherings of a mission's sites.
#[derive(Clone, Debug, PartialEq)]
pub struct Calm {
    gatherings: Vec<Gathering>,
}

#[derive(Clone, Debug, PartialEq)]
struct Gathering {
    site: Name,
    name: Name,
    /// The posts at which its men sit.
    posts: Vec<Name>,
    /// Those of its men who sat there at the last look at which each lived.
    sat: BTreeSet<usize>,
    /// The pastimes that it can take up, each by its name: first the `drawn` that it draws from by chance, then any other
    /// that the story has had it take up.
    pastimes: Vec<(Name, Pastime)>,
    drawn: usize,
    /// What the story has it take up.
    told: Option<Told>,
    draws: Draws,
    state: State,
}

/// A pastime that the story has a gathering take up, by its number in the gathering's list.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Told {
    pastime: usize,
    /// It takes up no other until it is freed, and its time does not end this one. Else it takes it up once.
    kept: bool,
}

/// What a gathering is at.
#[derive(Clone, Debug, PartialEq)]
enum State {
    /// Its site is not at ease.
    Troubled { last: Option<usize> },
    /// No pastime: too few men stand at its posts for any of its own, or it waits after trouble.
    Idle { not_before: Duration, last: Option<usize> },
    /// The pastime of this number, until then. `men`: who took it up; whoever comes later waits for the next.
    /// `next_line`: when the next of them says a line; `said`: how many have. `next_acts`: when each of the pastime's small
    /// acts is next made, in their order. `next_noises`: the same of its noises.
    Doing {
        pastime: usize,
        men: Vec<usize>,
        until: Duration,
        next_line: Option<Duration>,
        said: usize,
        next_acts: Vec<Duration>,
        next_noises: Vec<Duration>,
    },
}

/// The match as the gatherings see it at a look. A man is named by his number in the mission's list.
pub struct Look<'a> {
    pub at: Duration,
    /// Who holds which post now.
    pub posts: &'a Posts,
    /// Whether he knows of no trouble: he is calm, and his group does not stand on guard. What others know is nothing to him.
    pub is_at_ease: &'a dyn Fn(usize) -> bool,
    /// Whether the story has ordered him elsewhere: neither he nor what he knows is at his post then.
    pub is_sent_away: &'a dyn Fn(usize) -> bool,
    /// Whether, as far as his group knows, he stands at the post that he holds: also one who was killed unseen.
    pub is_at_his_post: &'a dyn Fn(usize) -> bool,
    pub is_alive: &'a dyn Fn(usize) -> bool,
}

/// What comes of a look.
#[derive(Clone, Debug, PartialEq)]
pub enum Happens {
    Begins { gathering: Name, pastime: Name, men: Vec<usize> },
    /// Its time is over, too few are left for it, or there is trouble. `men`: who were at it.
    Ends { gathering: Name, pastime: Name, men: Vec<usize> },
    /// This man says a short line of this kind to one of the others, with this gesture if the pastime has one.
    Says { man: usize, line: Bark, to: Option<usize>, gesture: Option<Name> },
    /// This man makes one of the pastime's small acts.
    Acts { man: usize, act: Name },
    /// This man is heard doing one of the pastime's noises.
    Heard { man: usize, noise: Noise },
}

impl Calm {
    pub(crate) fn of(mission: &Mission, match_id: u32) -> Calm {
        let sites = mission.map.sites.iter();
        let gatherings = sites.flat_map(|(site, at)| {
            at.gatherings.iter().map(move |(name, gathering)| {
                let pastimes = gathering.pastimes.iter();
                let pastimes = pastimes.map(|kind| (kind.clone(), mission.shared.pastimes[kind].clone()));
                Gathering {
                    site: site.clone(),
                    name: name.clone(),
                    posts: gathering.posts.clone(),
                    sat: BTreeSet::new(),
                    drawn: gathering.pastimes.len(),
                    told: None,
                    pastimes: pastimes.collect(),
                    draws: Draws::named(match_id, &[site.as_str(), name.as_str()]),
                    state: State::Idle { not_before: Duration::ZERO, last: None },
                }
            })
        });
        Calm { gatherings: gatherings.collect() }
    }

    pub(crate) fn look(&mut self, look: &Look) -> Vec<Happens> {
        let mut happens = Vec::new();
        for gathering in &mut self.gatherings {
            gathering.look(look, &mut happens);
        }
        happens
    }

    /// The men of the gathering of this name take this pastime up: now if they are at ease and enough of them are there,
    /// else as soon as they are.
    pub(crate) fn start(&mut self, gathering: &Name, name: &Name, kind: &Pastime, kept: bool) {
        if let Some(gathering) = self.gatherings.iter_mut().find(|one| one.name == *gathering) {
            gathering.start(name, kind, kept);
        }
    }

    /// How the man of this number holds himself now, for the pastime that he is at.
    pub(crate) fn bearing_of(&self, man: usize) -> Option<&Bearing> {
        self.gatherings.iter().find_map(|gathering| match &gathering.state {
            State::Doing { pastime, men, .. } if men.contains(&man) => gathering.pastimes[*pastime].1.each.as_ref(),
            State::Doing { .. } | State::Idle { .. } | State::Troubled { .. } => None,
        })
    }

    /// The gathering of this name draws its pastimes by chance again.
    pub(crate) fn free(&mut self, gathering: &Name) {
        if let Some(gathering) = self.gatherings.iter_mut().find(|one| one.name == *gathering) {
            gathering.told = None;
        }
    }
}

impl Gathering {
    fn start(&mut self, name: &Name, kind: &Pastime, kept: bool) {
        let known = self.pastimes.iter().position(|(own, _)| own == name);
        let pastime = known.unwrap_or_else(|| {
            self.pastimes.push((name.clone(), kind.clone()));
            self.pastimes.len() - 1
        });
        self.told = Some(Told { pastime, kept });
        // What the story says is not put off by the wait after the last one.
        if let State::Idle { not_before, .. } = &mut self.state {
            *not_before = Duration::ZERO;
        }
    }

    fn look(&mut self, look: &Look, happens: &mut Vec<Happens>) {
        let at = look.at;
        let table = look.posts.get(&self.site);
        let holders = self.posts.iter().filter_map(|post| table?.holder(post));
        let here: Vec<usize> = holders.filter(|&man| !(look.is_sent_away)(man)).collect();
        // One who was killed is counted only where he was seen to sit: whoever fell on his way leaves an empty seat.
        self.sat.retain(|&man| !(look.is_alive)(man));
        self.sat.extend(here.iter().copied().filter(|&man| (look.is_alive)(man) && (look.is_at_his_post)(man)));
        let men: Vec<usize> = here.iter().copied().filter(|man| (look.is_at_his_post)(*man) && self.sat.contains(man)).collect();
        // The trouble of its own men alone ends it: what a guard far off has heard and told nobody, they do not know.
        if !here.iter().all(|&man| (look.is_at_ease)(man)) {
            let last = match &self.state {
                State::Doing { pastime, men, .. } => {
                    happens.push(self.ends(*pastime, men.clone()));
                    Some(*pastime)
                }
                &State::Idle { last, .. } | &State::Troubled { last } => last,
            };
            self.state = State::Troubled { last };
            return;
        }
        match &mut self.state {
            &mut State::Troubled { last } => {
                let not_before = at + self.draws.within(PAUSE_S);
                self.state = State::Idle { not_before, last };
            }
            &mut State::Idle { not_before, last } => {
                if at >= not_before {
                    self.begins(at, &men, last, happens);
                }
            }
            State::Doing { pastime, men: taking_part, .. } if self.told.is_some_and(|told| told.pastime != *pastime) => {
                let (pastime, taking_part) = (*pastime, std::mem::take(taking_part));
                happens.push(self.ends(pastime, taking_part));
                self.state = State::Idle { not_before: at, last: Some(pastime) };
                self.begins(at, &men, Some(pastime), happens);
            }
            State::Doing { pastime, men: taking_part, until, next_line, said, next_acts, next_noises } => {
                let pastime = *pastime;
                taking_part.retain(|man| men.contains(man));
                // One that it is told to take up once, and is at, it has taken up.
                self.told = self.told.filter(|told| told.kept);
                let kind = &self.pastimes[pastime].1;
                let is_over = self.told.is_none() && at >= *until;
                if is_over || (taking_part.len() as f64) < kind.men.low {
                    let taking_part = std::mem::take(taking_part);
                    happens.push(self.ends(pastime, taking_part));
                    self.state = State::Idle { not_before: at, last: Some(pastime) };
                    return;
                }
                // Whoever holds a thing has no hand for a gesture or a small act: their clips would take it from him.
                let hands_taken = kind.each.as_ref().is_some_and(|bearing| bearing.holding.is_some());
                if let Some(due) = next_line.filter(|&due| at >= due)
                    && let (Some(line), Some(talk)) = (kind.line, kind.talk.as_ref())
                {
                    // The turn of one who is dead and not yet missed passes without a word.
                    let turn = |number: usize| taking_part.get(number % taking_part.len().max(1)).copied();
                    if let Some(man) = turn(*said).filter(|&man| (look.is_alive)(man)) {
                        let to = turn(*said + 1).filter(|&to| to != man && (look.is_alive)(to));
                        let gesture = talk.gesture.clone().filter(|_| !hands_taken);
                        happens.push(Happens::Says { man, line, to, gesture });
                    }
                    *next_line = Some(due.max(at) + self.draws.within(talk.every));
                    *said += 1;
                }
                let living: Vec<usize> = taking_part.iter().copied().filter(|&man| (look.is_alive)(man)).collect();
                for (act, due) in kind.acts.iter().zip(next_acts) {
                    if at < *due {
                        continue;
                    }
                    if !living.is_empty() && !hands_taken {
                        happens.push(Happens::Acts { man: living[self.draws.below(living.len())], act: act.act.clone() });
                    }
                    *due = at + self.draws.within(act.every);
                }
                for (noise, due) in kind.noises.iter().zip(next_noises) {
                    if at < *due {
                        continue;
                    }
                    if !living.is_empty() {
                        happens.push(Happens::Heard { man: living[self.draws.below(living.len())], noise: noise.noise });
                    }
                    *due = at + self.draws.within(noise.every);
                }
            }
        }
    }

    /// What it is told to take up, once those who stand there are enough for it. Told nothing, one of its own that they are
    /// enough for, drawn by chance; the last one only if no other is.
    fn begins(&mut self, at: Duration, men: &[usize], last: Option<usize>, happens: &mut Vec<Happens>) {
        let fits = |number: &usize| self.pastimes[*number].1.men.low <= men.len() as f64;
        let pastime = match self.told {
            Some(told) if fits(&told.pastime) => told.pastime,
            Some(_) => return,
            None => {
                let mut fitting: Vec<usize> = (0..self.drawn).filter(fits).collect();
                if fitting.len() > 1 {
                    fitting.retain(|&number| Some(number) != last);
                }
                if fitting.is_empty() {
                    return;
                }
                fitting[self.draws.below(fitting.len())]
            }
        };
        self.told = self.told.filter(|told| told.kept);
        let (name, kind) = &self.pastimes[pastime];
        let until = at + self.draws.within(kind.lasts);
        let talk = kind.line.and(kind.talk.as_ref());
        let next_line = talk.map(|talk| at + self.draws.within(talk.every));
        let next_acts = kind.acts.iter().map(|act| at + self.draws.within(act.every)).collect();
        let next_noises = kind.noises.iter().map(|noise| at + self.draws.within(noise.every)).collect();
        let men: Vec<usize> = men.iter().take(kind.men.high as usize).copied().collect();
        happens.push(Happens::Begins { gathering: self.name.clone(), pastime: name.clone(), men: men.clone() });
        self.state = State::Doing { pastime, men, until, next_line, said: 0, next_acts, next_noises };
    }

    fn ends(&self, pastime: usize, men: Vec<usize>) -> Happens {
        Happens::Ends { gathering: self.name.clone(), pastime: self.pastimes[pastime].0.clone(), men }
    }
}

#[cfg(test)]
mod tests;
