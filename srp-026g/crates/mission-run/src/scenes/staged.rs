//! The list of the questions of a talk held inside a short scene ([`mission::talk::Staged`]). Every player sees the same
//! list and the first press takes it away, so one question is asked at a time, and its answer plays for all in the
//! scene's own pictures. "Done" is each player's own. Times are the scene's own, for the story's stands.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::condition::Condition;
use mission::talk::{Staged, Topic};
use mission::{Language, Name, Speaker};

use super::*;
use crate::run::Camera;
use crate::tell::asked::AskedLine;
use crate::tell::vote::{VoteLine, Voter};

pub(super) struct Listing {
    talk: Name,
    opened_at: Duration,
    /// The players who have no more to ask.
    done: BTreeSet<usize>,
    /// The panels that have been told of it.
    told_to: BTreeSet<usize>,
    now: Now,
}

enum Now {
    /// The list is up: its number for the picks, its topics, and since when nobody has pressed.
    Listed { number: u32, topics: Vec<Name>, quiet_since: Duration },
    /// An answer plays, to the question of the player at this place.
    Answering { asker: usize, topic: Name },
}

/// The scene's own time.
fn clock(scene: &Scene) -> Duration {
    scene.sight.at + scene.held_for
}

fn staged(run: &Run, talk: &Name) -> Staged {
    run.mission().talks[talk].staged.expect("a staged talk")
}

fn topic<'a>(mission: &'a Drawn, talk: &Name, name: &Name) -> &'a Topic {
    let mut topics = mission.talks[talk].questions.iter().filter_map(Question::topic);
    topics.find(|topic| topic.name == *name).expect("a topic of the talk")
}

/// The topics that the list shows now, in the file's order.
fn in_the_list(talk: &Name, run: &Run, scene: &Scene) -> Vec<Name> {
    let topics = run.mission().talks[talk].questions.iter().filter_map(Question::topic);
    let holds = |only_if: &Condition| run.holds(only_if, scene.world);
    let shown = topics.filter(|topic| topic.only_if.as_ref().is_none_or(holds));
    shown.map(|topic| topic.name.clone()).collect()
}

impl Listing {
    /// What the panel of the player at `to` shows of it.
    fn lines(&self, to: usize, language: Option<Language>, panels: &BTreeSet<usize>, run: &Run, scene: &Scene) -> Vec<String> {
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        let mission = run.mission();
        let talk = &mission.talks[&self.talk];
        match &self.now {
            Now::Answering { asker, topic: name } => {
                let question = filled_in(&topic(mission, &self.talk, name).ask.label, language, moment);
                vec![AskedLine::By { who: Voter::of(*asker, to), question }.to_string()]
            }
            Now::Listed { number, topics, .. } => {
                let with = Seen::of(&Speaker::Character(talk.with.clone()), language, moment);
                let mut lines = vec![TalkLine::Open { talk: *number, with }.to_string()];
                let rows = topics.len() + 1;
                // The mark begins on the first question not asked yet, and else on "done".
                let marked = topics.iter().position(|name| !run.was_asked(name)).unwrap_or(topics.len());
                let labels = topics.iter().map(|name| {
                    let kind = if run.was_asked(name) { Kind::Asked } else { Kind::Other };
                    (kind, &topic(mission, &self.talk, name).ask.label)
                });
                let done = if self.done.contains(&to) { Kind::Asked } else { Kind::Other };
                for (place, (kind, label)) in labels.chain([(done, &talk.leave.label)]).enumerate() {
                    let line = TalkLine::Answer {
                        row: place + 1,
                        kind,
                        rows,
                        is_marked: place == marked && kind == Kind::Other,
                        label: filled_in(label, language, moment),
                    };
                    lines.push(line.to_string());
                }
                lines.extend(self.done_lines(to, panels, rows));
                lines
            }
        }
    }

    /// Who has pressed "done", beside its row, and to one of them who has not yet.
    fn done_lines(&self, to: usize, panels: &BTreeSet<usize>, row: usize) -> Vec<String> {
        if self.done.is_empty() {
            return Vec::new();
        }
        let by = self.done.intersection(panels).map(|&place| Voter::of(place, to)).collect();
        let mut lines = vec![VoteLine::Picked { answer: row, by }.to_string()];
        if self.done.contains(&to) {
            let awaited = panels.difference(&self.done).map(|&place| Voter::of(place, to)).collect();
            lines.push(AskedLine::Awaited(awaited).to_string());
        }
        lines
    }

    /// Whether nothing more is to be waited for: by the players' own word, by what is left to ask, or by time.
    fn is_over(&self, panels: &BTreeSet<usize>, run: &Run, at: Duration) -> bool {
        let Now::Listed { topics, quiet_since, .. } = &self.now else {
            return false;
        };
        let Staged { lasts, idle } = staged(run, &self.talk);
        let has_no_more = !panels.is_empty() && panels.is_subset(&self.done);
        has_no_more
            || topics.iter().all(|topic| run.was_asked(topic))
            || at.saturating_sub(*quiet_since) >= idle.duration()
            || at.saturating_sub(self.opened_at) >= lasts.duration()
    }
}

impl Scenes {
    /// Takes the talk inside the scene on to this moment: the list comes up when the scene waits for a question, and
    /// the scene goes on when the talk is over.
    pub(super) fn holds_listing(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        // Only a shot holds a talk: a scene that is skipped, stopped or over has none.
        let is_shown = matches!(run.camera(), Some((_, Camera::Shot { .. })));
        let asking = run.asking().cloned();
        let is_another = asking.as_ref().is_some_and(|talk| self.listing.as_ref().is_some_and(|listing| listing.talk != *talk));
        if !is_shown || is_another {
            self.ends_listing();
        }
        let Some(talk) = asking.filter(|_| is_shown) else {
            return;
        };
        // What was open in the world when the scene took the players is off their screens.
        self.cut_off(None, run, scene, round);
        let at = clock(scene);
        let panels: BTreeSet<usize> = readers.keys().copied().collect();
        let listing = self.listing.get_or_insert_with(|| Listing {
            talk: talk.clone(),
            opened_at: at,
            done: BTreeSet::new(),
            told_to: BTreeSet::new(),
            now: Now::Answering { asker: 0, topic: talk.clone() },
        });
        if matches!(listing.now, Now::Listed { .. }) {
            if listing.is_over(&panels, run, at) {
                self.ends_listing();
                round.append(run.ends_asking(at, scene.world));
            }
            return;
        }
        // The list comes up, or back after an answer.
        self.opened += 1;
        listing.now = Now::Listed {
            number: self.opened,
            topics: in_the_list(&talk, run, scene),
            quiet_since: at,
        };
        // With nothing left to ask, or its time over, it does not come up at all.
        if listing.is_over(&panels, run, at) {
            self.ends_listing();
            round.append(run.ends_asking(at, scene.world));
            return;
        }
        for (&to, &language) in readers {
            listing.told_to.insert(to);
            let clear = AskedLine::None.to_string();
            let lines = std::iter::once(clear).chain(listing.lines(to, language, &panels, run, scene));
            self.told.extend(lines.map(|line| Told { to, line }));
        }
    }

    /// The panel of the player at this place picks a row of the list. A press while an answer plays, or on a list that
    /// is gone, is dropped.
    pub(super) fn picks_in_listing(&mut self, from: usize, pick: Pick, run: &mut Run, scene: &Scene, readers: &Readers) {
        let Some(listing) = &mut self.listing else {
            return;
        };
        let Now::Listed { number, topics, quiet_since } = &mut listing.now else {
            return;
        };
        if pick.talk != *number || !readers.contains_key(&from) {
            return;
        }
        let at = clock(scene);
        let panels: BTreeSet<usize> = readers.keys().copied().collect();
        if pick.row == topics.len() + 1 {
            if listing.done.insert(from) {
                *quiet_since = at;
                let row = topics.len() + 1;
                for &to in &panels {
                    let lines = listing.done_lines(to, &panels, row).into_iter();
                    self.told.extend(lines.map(|line| Told { to, line }));
                }
            }
            return;
        }
        let Some(name) = pick.row.checked_sub(1).and_then(|place| topics.get(place)).cloned() else {
            return;
        };
        if run.was_asked(&name) {
            return;
        }
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        let question = topic(run.mission(), &listing.talk, &name).ask.label.clone();
        for &to in &panels {
            let line = play_player_line(Some(from), &question, moment);
            self.spoken.push(Told { to, line });
        }
        run.puts_question(&name, at, scene.world);
        listing.now = Now::Answering { asker: from, topic: name };
        let end = TalkLine::End.to_string();
        for (&to, &language) in readers {
            let asked = listing.lines(to, language, &panels, run, scene);
            let lines = std::iter::once(end.clone()).chain(asked);
            self.told.extend(lines.map(|line| Told { to, line }));
        }
    }

    /// All that a new panel shows of it.
    pub(super) fn listing_shown_to(&mut self, place: usize, language: Option<Language>, run: &Run, scene: &Scene) -> Vec<Told> {
        let Some(listing) = &mut self.listing else {
            return Vec::new();
        };
        listing.told_to.insert(place);
        let lines = listing.lines(place, language, &listing.told_to, run, scene).into_iter();
        lines.map(|line| Told { to: place, line }).collect()
    }

    /// Takes the list and what is said of it off the panels.
    pub(super) fn ends_listing(&mut self) {
        let Some(listing) = self.listing.take() else {
            return;
        };
        for to in listing.told_to {
            let lines = [TalkLine::End.to_string(), AskedLine::None.to_string()];
            self.told.extend(lines.map(|line| Told { to, line }));
        }
    }
}
