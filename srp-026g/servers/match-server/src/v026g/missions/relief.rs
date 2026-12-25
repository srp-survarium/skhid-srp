//! The change of guard: so often another man of a site walks over to a post, stands with its holder for some seconds and
//! takes it from him, who goes to the post that the new one has left. The post is never empty meanwhile.
//!
//! Who comes and when is drawn ahead, so that it can be asked. Nothing is relieved while either of the two knows of
//! trouble, or has another thing to do: the relief is off then, and the next one comes in its time.
//!
//! A man who was killed unseen changes no post. The match does not say so to anybody: the one who comes stands at the post
//! as with a man who lives, and while they are to stand together the two are each other's mates, so that he misses the one
//! who gives no answer. The one for whom nobody comes stays. Where his group says how long it takes to miss a man
//! (`missing`), he misses the other after that time: see [`Missed`].

use std::time::Duration;

use mission::cast::Missing;
use mission::map::{PostPlace, Relief, Site};
use mission::{Mission, Name, Span};

use super::posts::{PostTable, Posts};
use crate::v026g::registry::Draws;

/// So long before he sets out it is drawn who comes.
const NOTICE: Duration = Duration::from_secs(30);
/// So long the two stand together before the post changes hands.
const CHANGE: Duration = Duration::from_secs(6);
/// So long the one who comes may take to be there, where nobody misses him. After that nothing is waited for any more.
const GIVE_UP: Duration = Duration::from_secs(120);

/// The reliefs of a mission's sites.
#[derive(Clone, Debug, PartialEq)]
pub struct Reliefs {
    lines: Vec<Line>,
}

/// One post of a site that is relieved.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    site: Name,
    post: Name,
    /// So often, in seconds.
    every: Span,
    /// The posts from which a man may come, each with its priority.
    others: Vec<(Name, i64)>,
    draws: Draws,
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Until it is time to draw who comes.
    Waits { until: Duration },
    /// This man sets out at that time.
    Named { by: usize, at: Duration },
    /// He is on his way, and the post is still its holder's.
    Walking { by: usize, wait: Wait },
    /// The two stand together.
    Changing { by: usize, until: Duration },
}

/// How long the holder waits for the one who comes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wait {
    /// After that nothing is waited for any more, and nothing is made of it.
    GivesUp { at: Duration },
    /// Then he misses the other, and his group sends so many to look.
    Misses { at: Duration, send: i64 },
}

/// What a look at the reliefs brings.
#[must_use = "each of these men needs another duty"]
#[derive(Debug, Default, PartialEq)]
pub struct Looked {
    /// The men whose duty is another one from now on.
    pub changed: Vec<usize>,
    pub missed: Vec<Missed>,
}

/// The holder of a post has waited in vain for the one who was to take it over.
#[derive(Clone, Debug, PartialEq)]
pub struct Missed {
    /// The holder.
    pub by: usize,
    /// The one who did not come.
    pub mate: usize,
    pub site: Name,
    /// The post of the site that he was to come from: whoever looks for him goes there.
    pub from: Name,
    /// So many go to look.
    pub send: i64,
}

/// The match as the reliefs see it at a look. A man is named by his number in the mission's list.
pub struct Look<'a> {
    pub at: Duration,
    /// Whether, as far as his group knows, he has a body, knows of no trouble and has nothing else to do.
    pub is_at_ease: &'a dyn Fn(usize) -> bool,
    pub is_alive: &'a dyn Fn(usize) -> bool,
    /// Whether the first man has come to where he stands at the post of this site and this name, which the second holds.
    pub has_come: &'a dyn Fn(usize, usize, &Name, &Name) -> bool,
    /// How the man's group misses one who does not come. None: it does not.
    pub missing: &'a dyn Fn(usize) -> Option<Missing>,
}

impl Reliefs {
    /// As a mission begins to be played at this time, in the match with this id.
    pub(crate) fn of(mission: &Mission, match_id: u32, begins: Duration) -> Reliefs {
        let lines = mission.map.sites.iter().flat_map(|(site, at)| {
            at.reliefs.iter().map(move |relief| Line::of(match_id, site, at, relief, begins))
        });
        Reliefs { lines: lines.collect() }
    }

    /// Takes every relief on to this look.
    pub(crate) fn look(&mut self, look: &Look, posts: &mut Posts) -> Looked {
        let mut looked = Looked::default();
        for index in 0..self.lines.len() {
            // Of one site one relief at a time.
            let site = &self.lines[index].site;
            let is_another_under_way = self.lines.iter().enumerate().any(|(other, line)| other != index && line.site == *site && line.man().is_some());
            let line = &mut self.lines[index];
            if let Some(table) = posts.get_mut(&line.site) {
                line.look(look, table, is_another_under_way, &mut looked);
            }
        }
        looked
    }

    /// The site and the post to which this man is on his way, or at which he stands to take it over.
    pub(crate) fn goes_to(&self, man: usize) -> Option<(&Name, &Name)> {
        let is_on_his_way = |line: &&Line| matches!(line.state, State::Walking { by, .. } | State::Changing { by, .. } if by == man);
        self.lines.iter().find(is_on_his_way).map(|line| (&line.site, &line.post))
    }

    /// The man with whom this one stands while the post changes hands.
    pub(crate) fn changing_with(&self, man: usize, posts: &Posts) -> Option<usize> {
        self.lines.iter().find_map(|line| {
            let State::Changing { by, .. } = line.state else { return None };
            let holder = posts.get(&line.site)?.holder(&line.post)?;
            (man == by).then_some(holder).or_else(|| (man == holder).then_some(by))
        })
    }

    /// From what time on this man takes part in a relief, as far as it is drawn: he who comes, and he whose post it is.
    /// None: he takes part in none.
    pub(crate) fn takes_part(&self, man: usize, posts: &Posts) -> Option<Duration> {
        self.lines.iter().find_map(|line| {
            let holder = posts.get(&line.site)?.holder(&line.post);
            let from = match line.state {
                State::Named { at, .. } => at,
                State::Walking { .. } | State::Changing { .. } => Duration::ZERO,
                State::Waits { .. } => return None,
            };
            (line.man() == Some(man) || holder == Some(man)).then_some(from)
        })
    }
}

impl Line {
    fn of(match_id: u32, site: &Name, at: &Site, relief: &Relief, begins: Duration) -> Line {
        let Relief { post, every } = relief;
        let others = at.posts.iter().filter(|other| other.name != *post && other.place != PostPlace::Inside);
        let mut draws = Draws::named(match_id, &[site.as_str(), post.as_str(), "relief"]);
        let every = *every;
        let until = begins + draws.within(every).saturating_sub(NOTICE);
        Line {
            site: site.clone(),
            post: post.clone(),
            every,
            others: others.map(|other| (other.name.clone(), other.priority)).collect(),
            draws,
            state: State::Waits { until },
        }
    }

    /// The man who comes. None: nobody is drawn.
    fn man(&self) -> Option<usize> {
        match self.state {
            State::Waits { .. } => None,
            State::Named { by, .. } | State::Walking { by, .. } | State::Changing { by, .. } => Some(by),
        }
    }

    fn look(&mut self, look: &Look, table: &mut PostTable, is_another_under_way: bool, looked: &mut Looked) {
        let at = look.at;
        let holder = table.holder(&self.post);
        // Both know of no trouble, and the post is still the one's to whom the other comes.
        let may_go_on = |by: usize| holder.is_some_and(|holder| holder != by && (look.is_at_ease)(holder)) && (look.is_at_ease)(by);
        match self.state {
            State::Waits { until } if at >= until && !is_another_under_way => match self.draw(table, look) {
                Some(by) if may_go_on(by) => self.state = State::Named { by, at: at + NOTICE },
                _ => self.waits_again(at),
            },
            State::Named { by, at: sets_out } if at >= sets_out => {
                if may_go_on(by) && table.claim(&self.post, by) {
                    let wait = self.wait(holder.and_then(look.missing), at);
                    self.state = State::Walking { by, wait };
                    looked.changed.push(by);
                } else {
                    self.waits_again(at);
                }
            }
            State::Walking { by, wait } => self.walks(look, table, holder, by, wait, looked),
            State::Changing { by, until } => {
                if !may_go_on(by) || table.claimant(&self.post) != Some(by) {
                    self.is_off(by, at, table, &mut looked.changed);
                } else if at >= until {
                    // No post is handed to or from a dead man.
                    if holder.is_some_and(look.is_alive) && (look.is_alive)(by) {
                        looked.changed.extend(table.hand_over(&self.post));
                        self.waits_again(at);
                    } else {
                        self.is_off(by, at, table, &mut looked.changed);
                    }
                }
            }
            State::Waits { .. } | State::Named { .. } => {}
        }
    }

    /// The man `by` is on his way to the post of `holder`, who waits for him as `wait` says.
    fn walks(&mut self, look: &Look, table: &mut PostTable, holder: Option<usize>, by: usize, wait: Wait, looked: &mut Looked) {
        let at = look.at;
        // One who was killed on the way says nothing: a holder who counts the time knows only that the other does not come.
        let is_silent = matches!(wait, Wait::Misses { .. }) && !(look.is_alive)(by);
        let waiting = holder.filter(|&holder| holder != by && (look.is_at_ease)(holder));
        let may_come = is_silent || (look.is_at_ease)(by);
        let Some(holder) = waiting.filter(|_| may_come && table.claimant(&self.post) == Some(by)) else {
            return self.is_off(by, at, table, &mut looked.changed);
        };
        // Also to a holder who is dead: the one who comes knows no better.
        if !is_silent && (look.has_come)(by, holder, &self.site, &self.post) {
            self.state = State::Changing { by, until: at + CHANGE };
            looked.changed.extend([holder, by]);
            return;
        }
        match wait {
            Wait::GivesUp { at: until } if at >= until => self.is_off(by, at, table, &mut looked.changed),
            Wait::Misses { at: until, send } if at >= until => {
                if let Some(from) = table.post_of(by) {
                    let (site, from) = (self.site.clone(), from.post().clone());
                    looked.missed.push(Missed { by: holder, mate: by, site, from, send });
                }
                self.is_off(by, at, table, &mut looked.changed);
            }
            Wait::GivesUp { .. } | Wait::Misses { .. } => {}
        }
    }

    /// How long the holder waits for one who sets out at this time.
    fn wait(&mut self, missing: Option<Missing>, at: Duration) -> Wait {
        match missing {
            Some(Missing { after, send }) => Wait::Misses { at: at + self.draws.within(after), send },
            None => Wait::GivesUp { at: at + GIVE_UP },
        }
    }

    /// A man from the post of the lowest priority at which one at ease stands; of several of them, by chance.
    fn draw(&mut self, table: &PostTable, look: &Look) -> Option<usize> {
        let at_ease = |(post, priority): &(Name, i64)| Some((*priority, table.holder(post).filter(|&man| (look.is_at_ease)(man))?));
        let holders: Vec<(i64, usize)> = self.others.iter().filter_map(at_ease).collect();
        let lowest = holders.iter().map(|&(priority, _)| priority).min()?;
        let holders: Vec<usize> = holders.into_iter().filter(|&(priority, _)| priority == lowest).map(|(_, man)| man).collect();
        holders.get(self.draws.below(holders.len())).copied()
    }

    fn is_off(&mut self, by: usize, at: Duration, table: &mut PostTable, changed: &mut Vec<usize>) {
        if table.claimant(&self.post) == Some(by) {
            table.drop_claim(&self.post);
        }
        changed.push(by);
        self.waits_again(at);
    }

    fn waits_again(&mut self, at: Duration) {
        self.state = State::Waits { until: at + self.draws.within(self.every).saturating_sub(NOTICE) };
    }
}

#[cfg(test)]
mod tests;
