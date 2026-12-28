//! Whether the squad is ready ([`mission::story::Ready`]). Each player says so on his panel and can take it back. Once
//! more than half of those who play are ready, the count to setting out runs; one alone needs none. It runs too when so
//! long has passed since the first of them said so. Once it runs, nothing stops it.
//!
//! [`Tally`] is the rule, [`ReadyCheck`] the rule in a mission as it plays, with what the panels are told of it.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::Language;
use mission::story::Ready;

use super::brief;
use super::tell::ready::ReadyLine;
use super::tell::vote::Voter;
use super::tell::{Moment, Told, filled_in};

/// So long after the first of them is ready the count begins, whoever is not.
pub const WITHOUT_THE_REST_AFTER: Duration = Duration::from_secs(90);

/// What a panel says when its player is ready, or takes that back.
const SAYS_READY: &str = "J 1";
const SAYS_NOT: &str = "J 0";

/// What a line of a panel says of being ready. None: the line is of something else.
pub fn said(line: &str) -> Option<bool> {
    match line {
        SAYS_READY => Some(true),
        SAYS_NOT => Some(false),
        _ => None,
    }
}

/// How it stands with the squad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    Waiting,
    /// It sets out at this time.
    Counting { until: Duration },
    SetOut,
}

#[derive(Debug, Default)]
pub struct Tally {
    /// The places of those who are ready.
    ready: BTreeSet<usize>,
    /// Since when somebody of them has been.
    since: Option<Duration>,
    /// When the count ends, once it runs.
    until: Option<Duration>,
}

impl Tally {
    /// The player at `place` is ready, or is not after all. Once the count runs that changes nothing.
    pub fn says(&mut self, place: usize, is_ready: bool, at: Duration) {
        if self.until.is_some() {
            return;
        }
        if is_ready {
            self.ready.insert(place);
            self.since.get_or_insert(at);
        } else {
            self.ready.remove(&place);
        }
    }

    /// Where it stands at this moment. `playing`: the places of those who live and are in the match, who alone count.
    pub fn look(&mut self, playing: &BTreeSet<usize>, countdown: Duration, at: Duration) -> Stands {
        if self.until.is_none() {
            self.ready.retain(|place| playing.contains(place));
            if self.ready.is_empty() {
                self.since = None;
            }
            let is_most = self.ready.len() * 2 > playing.len();
            let has_waited = self.since.is_some_and(|since| at >= since.saturating_add(WITHOUT_THE_REST_AFTER));
            if is_most && playing.len() == 1 {
                return Stands::SetOut;
            }
            if is_most || has_waited {
                self.until = Some(at.saturating_add(countdown));
            }
        }
        match self.until {
            Some(until) if at >= until => Stands::SetOut,
            Some(until) => Stands::Counting { until },
            None => Stands::Waiting,
        }
    }

    /// The places of those who are ready, in their order.
    pub fn ready(&self) -> impl Iterator<Item = usize> {
        self.ready.iter().copied()
    }
}

/// What a panel was last told of the card, the seconds of the count apart: it runs them down by itself.
#[derive(Clone, PartialEq, Eq)]
struct Shown {
    ready: Vec<Voter>,
    of: usize,
    is_counting: bool,
}

#[derive(Default)]
pub struct ReadyCheck {
    tally: Tally,
    /// The panels that show the card.
    told: BTreeMap<usize, Shown>,
}

/// The squad as a `ready` step finds it at one moment.
pub struct Squad<'a> {
    /// The places of those who live and are in the match.
    pub playing: BTreeSet<usize>,
    /// Each panel's language.
    pub readers: &'a BTreeMap<usize, Option<Language>>,
}

impl ReadyCheck {
    pub fn says(&mut self, place: usize, is_ready: bool, at: Duration) {
        self.tally.says(place, is_ready, at);
    }

    /// The panel of the player at this place shows nothing of the card: it is new, or gone.
    pub fn forget_panel(&mut self, place: usize) {
        self.told.remove(&place);
    }

    /// What was said counts no more: the story has gone back.
    pub fn forget_what_was_said(&mut self) {
        self.tally = Tally::default();
    }

    /// Takes it on to this moment. `asked`: what the story asks them to be ready for, if it does. Says whether the
    /// squad sets out now, and what the panels are told.
    pub fn round(&mut self, asked: Option<&Ready>, squad: &Squad, at: Duration, moment: Moment) -> (bool, Vec<Told>) {
        let Some(ready) = asked else {
            self.tally = Tally::default();
            return (false, self.take_away(|_| true));
        };
        let stands = self.tally.look(&squad.playing, ready.countdown.duration(), at);
        if stands == Stands::SetOut {
            self.tally = Tally::default();
            return (true, self.take_away(|_| true));
        }
        // Who does not play watches, and is asked nothing.
        let shows_it = |place: &usize| squad.playing.contains(place) && squad.readers.contains_key(place);
        let mut told = self.take_away(|place| !shows_it(place));
        for (&to, &language) in squad.readers.iter().filter(|(place, _)| shows_it(place)) {
            let shown = Shown {
                ready: self.tally.ready().map(|place| Voter::of(place, to)).collect(),
                of: squad.playing.len(),
                is_counting: matches!(stands, Stands::Counting { .. }),
            };
            if self.told.get(&to) == Some(&shown) {
                continue;
            }
            if !self.told.contains_key(&to) {
                told.extend(rows(ready, language, moment).map(|line| Told { to, line: line.to_string() }));
            }
            let title = filled_in(&ready.title, language, moment);
            let (ready, of) = (shown.ready.clone(), shown.of);
            let line = match stands {
                Stands::Counting { until } => {
                    let left = until.saturating_sub(at).as_millis().div_ceil(100);
                    ReadyLine::Counting { ready, of, left, title }
                }
                Stands::Waiting | Stands::SetOut => ReadyLine::Waiting { ready, of, title },
            };
            told.push(Told { to, line: line.to_string() });
            self.told.insert(to, shown);
        }
        (false, told)
    }

    fn take_away(&mut self, of: impl Fn(&usize) -> bool) -> Vec<Told> {
        let gone: Vec<usize> = self.told.keys().copied().filter(|place| of(place)).collect();
        gone.iter().for_each(|place| self.forget_panel(*place));
        gone.into_iter().map(|to| Told { to, line: ReadyLine::Gone.to_string() }).collect()
    }
}

/// The rows of the card, as one player reads them.
fn rows<'a>(ready: &'a Ready, language: Option<Language>, moment: Moment<'a>) -> impl Iterator<Item = ReadyLine> + 'a {
    let head = &moment.run.mission().head;
    ready.rows.iter().enumerate().map(move |(place, row)| {
        let (word, fact) = brief::row(row, head);
        ReadyLine::Row {
            row: place + 1,
            rows: ready.rows.len(),
            word,
            text: fact.said(language, moment),
        }
    })
}
