//! What the calm men of a site do beyond holding their posts: at each gathering one pastime after another, drawn by
//! chance and broken off at the first sign of trouble.
//!
//! The draws are the match's: each gathering has a stream of its own from the match's id and its name, so that a new
//! line in a map's file changes nothing that the others draw. The whole is a value, which a checkpoint can keep.

use std::collections::BTreeSet;
use std::time::Duration;

use mission::cast::Routine;
use mission::shared::Pastime;
use mission::words::Bark;
use mission::{Mission, Name, Span};

use super::cast::posts_held;
use crate::v026g::registry::Draws;

/// How long after trouble has passed the men wait before they take something up again, in seconds.
const PAUSE_S: Span = Span { low: 5.0, high: 20.0 };

/// The gatherings of a mission's sites.
#[derive(Clone)]
pub struct Calm {
    gatherings: Vec<Gathering>,
}

#[derive(Clone)]
struct Gathering {
    name: Name,
    /// The men who hold its posts, by their numbers in the mission's list, in the order of its posts.
    seats: Vec<usize>,
    /// Those of them who sat there at the last look at which each lived.
    sat: BTreeSet<usize>,
    /// The pastimes that it draws from, each by its name.
    pastimes: Vec<(Name, Pastime)>,
    draws: Draws,
    state: State,
}

/// What a gathering is at.
#[derive(Clone)]
enum State {
    /// Its site is not at ease.
    Troubled { last: Option<usize> },
    /// No pastime: too few men stand at its posts for any of its own, or it waits after trouble.
    Idle { not_before: Duration, last: Option<usize> },
    /// The pastime of this number, until then. `men`: who took it up; whoever comes later waits for the next.
    /// `next_line`: when the next of them says a line; `said`: how many have.
    Doing { pastime: usize, men: Vec<usize>, until: Duration, next_line: Option<Duration>, said: usize },
}

/// The match as the gatherings see it at a look. A man is named by his number in the mission's list.
pub struct Look<'a> {
    pub at: Duration,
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
    /// Its time is over, too few are left for it, or there is trouble.
    Ends { gathering: Name, pastime: Name },
    /// This man says a short line of this kind.
    Says { man: usize, line: Bark },
}

impl Calm {
    pub(crate) fn of(mission: &Mission, match_id: u32) -> Calm {
        let (men, posts) = (mission.cast.men(), posts_held(mission));
        let sites = mission.map.sites.iter();
        let gatherings = sites.flat_map(|(site, at)| {
            let lives_here = |man: &usize| matches!(&mission.cast.groups[men[*man].group].life, Some(Routine::Site(home)) if home == site);
            let residents: Vec<usize> = (0..men.len()).filter(lives_here).collect();
            let posts = &posts;
            at.gatherings.iter().map(move |(name, gathering)| {
                let holder = |post: &Name| residents.iter().copied().find(|&man| posts[man].is_some_and(|his| his.name == *post));
                let pastimes = gathering.pastimes.iter();
                let pastimes = pastimes.map(|kind| (kind.clone(), mission.shared.pastimes[kind].clone()));
                Gathering {
                    name: name.clone(),
                    seats: gathering.posts.iter().filter_map(holder).collect(),
                    sat: BTreeSet::new(),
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
}

impl Gathering {
    fn look(&mut self, look: &Look, happens: &mut Vec<Happens>) {
        let at = look.at;
        let here: Vec<usize> = self.seats.iter().copied().filter(|&man| !(look.is_sent_away)(man)).collect();
        // One who was killed is counted only where he was seen to sit: whoever fell on his way leaves an empty seat.
        self.sat.retain(|&man| !(look.is_alive)(man));
        self.sat.extend(here.iter().copied().filter(|&man| (look.is_alive)(man) && (look.is_at_his_post)(man)));
        let men: Vec<usize> = here.iter().copied().filter(|man| (look.is_at_his_post)(*man) && self.sat.contains(man)).collect();
        // The trouble of its own men alone ends it: what a guard far off has heard and told nobody, they do not know.
        if !here.iter().all(|&man| (look.is_at_ease)(man)) {
            let last = match self.state {
                State::Doing { pastime, .. } => {
                    happens.push(self.ends(pastime));
                    Some(pastime)
                }
                State::Idle { last, .. } | State::Troubled { last } => last,
            };
            self.state = State::Troubled { last };
            return;
        }
        match &mut self.state {
            &mut State::Troubled { last } => {
                let not_before = at + within(&mut self.draws, PAUSE_S);
                self.state = State::Idle { not_before, last };
            }
            &mut State::Idle { not_before, last } => {
                if at >= not_before {
                    self.begins(at, &men, last, happens);
                }
            }
            State::Doing { pastime, men: taking_part, until, next_line, said } => {
                let pastime = *pastime;
                taking_part.retain(|man| men.contains(man));
                let kind = &self.pastimes[pastime].1;
                if at >= *until || (taking_part.len() as f64) < kind.men.low {
                    happens.push(self.ends(pastime));
                    self.state = State::Idle { not_before: at, last: Some(pastime) };
                } else if let Some(due) = next_line.filter(|&due| at >= due) {
                    let (Some(line), Some(talk)) = (kind.line, kind.talk.as_ref()) else { return };
                    // The turn of one who is dead and not yet missed passes without a word.
                    let speaker = taking_part.get(*said % taking_part.len().max(1));
                    if let Some(&man) = speaker.filter(|&&man| (look.is_alive)(man)) {
                        happens.push(Happens::Says { man, line });
                    }
                    *next_line = Some(due.max(at) + within(&mut self.draws, talk.every));
                    *said += 1;
                }
            }
        }
    }

    /// One of its pastimes that those who stand there are enough for, drawn by chance; the last one only if no other is.
    fn begins(&mut self, at: Duration, men: &[usize], last: Option<usize>, happens: &mut Vec<Happens>) {
        let fits = |number: &usize| self.pastimes[*number].1.men.low <= men.len() as f64;
        let mut fitting: Vec<usize> = (0..self.pastimes.len()).filter(fits).collect();
        if fitting.len() > 1 {
            fitting.retain(|&number| Some(number) != last);
        }
        if fitting.is_empty() {
            return;
        }
        let pastime = fitting[self.draws.below(fitting.len())];
        let (name, kind) = &self.pastimes[pastime];
        let until = at + within(&mut self.draws, kind.lasts);
        let talk = kind.line.and(kind.talk.as_ref());
        let next_line = talk.map(|talk| at + within(&mut self.draws, talk.every));
        let men: Vec<usize> = men.iter().take(kind.men.high as usize).copied().collect();
        happens.push(Happens::Begins { gathering: self.name.clone(), pastime: name.clone(), men: men.clone() });
        self.state = State::Doing { pastime, men, until, next_line, said: 0 };
    }

    fn ends(&self, pastime: usize) -> Happens {
        Happens::Ends { gathering: self.name.clone(), pastime: self.pastimes[pastime].0.clone() }
    }
}

/// A time within the span, drawn to a millisecond.
fn within(draws: &mut Draws, span: Span) -> Duration {
    let millis = |seconds: f64| (seconds * 1000.0) as usize;
    let drawn = millis(span.low) + draws.below(millis(span.high).saturating_sub(millis(span.low)) + 1);
    Duration::from_millis(drawn as u64)
}

#[cfg(test)]
mod tests;
