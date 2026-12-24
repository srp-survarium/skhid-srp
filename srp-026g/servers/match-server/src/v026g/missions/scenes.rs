//! The talk that is open: its greeting, its questions and their replies, the brief, and what the panels of those who
//! hear it are told. One talk is open at a time.
//!
//! **Steps and words.** The greeting, a reply, the brief and a pick are steps, taken from top to bottom. A line that is
//! said is shown as the talk's own words, and the steps after it wait until it has been read, or until a player goes on.
//! Every other step is the story's, and is taken at once. A line that is said elsewhere is a caption, and no business of
//! the talk.
//!
//! **A talk ends** when its steps end it, or when its stage ends: then what was chosen is carried out without waits. It is
//! **cut** when its speaker is gone, when nobody is left who hears it, or when they walk away: its `cleanup` is taken, and
//! the story does not count it as held.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::slice;
use std::time::Duration;

use mission::story::{Deed, Step};
use mission::talk::{BriefLine, Job, Question, Row, Talk};
use mission::{Drawn, Name, Speaker, Text};

use super::in_play::Scene;
use super::run::{Note, Noted, Round, Run, Use};
use super::tell::talk::{Kind, Seen, TalkLine};
use super::tell::{HEARD_WITHIN, Moment, Told, filled, reading_time};

/// What a panel of a player says who picks: `P <talk> <row>`, row 0 for "go on" while there is more to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub talk: u32,
    pub row: usize,
}

impl Pick {
    pub fn read(line: &str) -> Option<Pick> {
        let (talk, row) = line.strip_prefix("P ")?.split_once(' ')?;
        Some(Pick {
            talk: talk.parse().ok()?,
            row: row.parse().ok()?,
        })
    }
}

#[derive(Default)]
pub struct Scenes {
    open: Option<Open>,
    /// How many talks have opened: a pick names one by this number.
    opened: u32,
    /// What the panels are to be told.
    told: Vec<Told>,
    /// The talks that were held to their end since this was last asked.
    ended: Vec<Name>,
}

struct Open {
    name: Name,
    number: u32,
    /// The stage in which it was opened.
    stage: Name,
    /// The players who hear it, by their places in the match.
    hearers: BTreeSet<usize>,
    /// The steps that have not come yet.
    ahead: VecDeque<Step>,
    /// How many of the lines of these steps have been said, and how many there are.
    page: usize,
    pages: usize,
    /// What comes when the steps are through.
    then: Then,
    waits: Waits,
    /// What the panels show under the speaker's name: the question, the words and the rows.
    question: Option<TalkLine>,
    words: Option<TalkLine>,
    rows: Vec<TalkLine>,
    /// Since when all who hear it have been too far away.
    away_since: Option<Duration>,
}

#[derive(Clone, Copy)]
enum Then {
    /// The list of the questions.
    Questions,
    /// The brief of the job at this place among the questions.
    Brief(usize),
    Close,
}

#[derive(Clone, Copy)]
enum Waits {
    /// The words are being read until this time.
    Read(Duration),
    /// The list waits for a pick.
    Pick(List),
}

#[derive(Clone, Copy)]
enum List {
    Questions,
    Brief(usize),
}

impl Scenes {
    /// The players who hear the open talk.
    pub fn hearers(&self) -> BTreeSet<usize> {
        let open = self.open.as_ref();
        open.map_or_else(BTreeSet::new, |open| open.hearers.clone())
    }

    /// Takes the talk on after a round of the story: one that a step opens begins, one that cannot go on closes, and
    /// the next words are said. What its steps bring about is added to the `round`.
    pub fn round(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) -> Vec<Told> {
        let mut looked_at = 0;
        // A talk whose steps open another one opens it in the same round, but no talk twice.
        let mut opened = BTreeSet::new();
        loop {
            self.cut(run, scene, round);
            self.go_on(run, scene, round);
            let new = round.deeds[looked_at..].iter().find_map(|deed| match deed {
                Deed::Talk(talk) if !opened.contains(talk) => Some(talk.clone()),
                _ => None,
            });
            let Some(talk) = new else {
                return std::mem::take(&mut self.told);
            };
            looked_at += 1 + round.deeds[looked_at..]
                .iter()
                .position(|deed| *deed == Deed::Talk(talk.clone()))
                .unwrap_or_default();
            opened.insert(talk.clone());
            self.opens(talk, run, scene, round);
        }
    }

    /// The panel of the player at this place picks a row of the open talk, or goes on.
    pub fn hears(&mut self, from: usize, pick: Pick, run: &mut Run, scene: &Scene) {
        let Some(open) = &mut self.open else {
            return;
        };
        if pick.talk != open.number || !open.hearers.contains(&from) {
            return;
        }
        match (pick.row, open.waits) {
            (0, Waits::Read(_)) => open.waits = Waits::Read(scene.sight.at),
            (0, Waits::Pick(_)) => {}
            (row, Waits::Pick(list)) => self.picks(list, row, run, scene),
            (_, Waits::Read(_)) => {}
        }
    }

    /// All that the panel of the player at this place shows of the talk, for one that has nothing of it yet.
    pub fn shown_to(&self, place: usize, run: &Run, scene: &Scene) -> Vec<Told> {
        let Some(open) = self.open.as_ref().filter(|open| open.hearers.contains(&place)) else {
            return Vec::new();
        };
        let mission = run.mission();
        let with = speaker(&mission.talks[&open.name]);
        let first = TalkLine::Open {
            talk: open.number,
            with: Seen::of(&with, moment(run, scene, &BTreeMap::new())),
        };
        let lines = [Some(&first), open.question.as_ref(), open.words.as_ref()];
        let lines = lines.into_iter().flatten().chain(&open.rows);
        let told = lines.map(|line| Told {
            to: place,
            line: line.to_string(),
        });
        told.collect()
    }

    /// The talks that were held to their end since the last call: the story hears of them in its next round.
    pub fn ended(&mut self) -> Vec<Name> {
        std::mem::take(&mut self.ended)
    }

    fn opens(&mut self, name: Name, run: &mut Run, scene: &Scene, round: &mut Round) {
        if self.open.as_ref().is_some_and(|open| open.name == name) {
            return;
        }
        let mission = run.shared_mission();
        let talk = &mission.talks[&name];
        let near = |place: &usize| {
            let distance = scene.around.distance(*place, &talk.with);
            distance.is_some_and(|metres| metres <= HEARD_WITHIN)
        };
        let hearers: BTreeSet<usize> = scene.sight.players.keys().copied().filter(near).collect();
        // Nobody to talk to: whoever opens it again finds it as it was.
        if hearers.is_empty() {
            return;
        }
        self.cut_off(None, run, scene, round);
        self.opened += 1;
        let number = self.opened;
        let with = Seen::of(&speaker(talk), moment(run, scene, &BTreeMap::new()));
        note(round, scene, &name, true);
        self.open = Some(Open {
            name,
            number,
            stage: run.state().stage.clone(),
            hearers,
            pages: pages(&talk.greet),
            ahead: talk.greet.iter().cloned().collect(),
            page: 0,
            then: Then::Questions,
            waits: Waits::Read(Duration::ZERO),
            question: None,
            words: None,
            rows: Vec::new(),
            away_since: None,
        });
        self.tell(&TalkLine::Open { talk: number, with });
    }

    /// Takes the steps of the open talk as far as they go at this moment.
    fn go_on(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        while let Some(open) = &mut self.open {
            match open.waits {
                Waits::Read(until) if until <= scene.sight.at => {}
                Waits::Read(_) | Waits::Pick(_) => return,
            }
            match open.ahead.pop_front() {
                Some(Step::Deed(Deed::Say { speaker, line })) => {
                    open.page += 1;
                    let is_last = open.ahead.is_empty() && !matches!(open.then, Then::Close);
                    self.says(&speaker, &line, run, scene);
                    // The answers come with the last page, when nothing waits behind it.
                    if is_last {
                        self.after_the_steps(run, scene, round);
                    }
                }
                Some(step) => {
                    take(&step, run, scene, round);
                    self.leave_if_the_stage_ended(run, scene, round);
                }
                None => self.after_the_steps(run, scene, round),
            }
        }
    }

    fn says(&mut self, speaker: &Speaker, line: &Text, run: &Run, scene: &Scene) {
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        let words = filled(line, moment);
        let until = scene.sight.at + Duration::from_secs(reading_time(&words));
        let Some(open) = &mut self.open else {
            return;
        };
        let words = TalkLine::Words {
            who: Seen::of(speaker, moment),
            page: open.page,
            pages: open.pages,
            words,
        };
        // New words take the brief and the answers away.
        open.rows.clear();
        open.words = Some(words.clone());
        open.waits = Waits::Read(until);
        self.tell(&words);
    }

    fn after_the_steps(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        let Some(open) = &mut self.open else {
            return;
        };
        let mission = run.shared_mission();
        let talk = &mission.talks[&open.name];
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        let (rows, list) = match open.then {
            Then::Questions => (question_rows(talk, moment), List::Questions),
            Then::Brief(place) => (brief_rows(job(talk, place), moment), List::Brief(place)),
            Then::Close => return self.close(run, scene, round),
        };
        open.rows.clone_from(&rows);
        open.waits = Waits::Pick(list);
        rows.iter().for_each(|row| self.tell(row));
    }

    fn picks(&mut self, list: List, row: usize, run: &mut Run, scene: &Scene) {
        let Some(open) = &mut self.open else {
            return;
        };
        let can = |shown: &&TalkLine| matches!(shown, TalkLine::Answer { row: own, kind, .. } if *own == row && kind.can_be_picked());
        if !open.rows.iter().any(|shown| can(&shown)) {
            return;
        }
        let mission = run.shared_mission();
        let talk = &mission.talks[&open.name];
        let (question, ahead, then) = match list {
            List::Questions => match talk.questions.get(row - 1) {
                Some(Question::Topic(topic)) => {
                    run.ask(&topic.name);
                    let steps = topic.ask.steps.clone();
                    (Some(&topic.ask.label), steps, Then::Questions)
                }
                Some(Question::Job(job)) => {
                    let said = job.brief.iter().filter_map(said);
                    (Some(&job.ask), said.collect(), Then::Brief(row - 1))
                }
                None => (None, talk.leave.steps.clone(), Then::Close),
            },
            List::Brief(place) if row == 1 => {
                let steps = job(talk, place).start.steps.clone();
                (None, steps, Then::Close)
            }
            List::Brief(_) => (None, Vec::new(), Then::Questions),
        };
        let offered = BTreeMap::new();
        let question = question.map(|text| filled(text, moment(run, scene, &offered)));
        open.pages = pages(&ahead);
        open.page = 0;
        // Its words answer it; a question without words has none to stand over.
        let question = question.filter(|_| open.pages > 0).map(TalkLine::Question);
        open.question.clone_from(&question);
        open.ahead = ahead.into();
        open.then = then;
        open.waits = Waits::Read(scene.sight.at);
        if let Some(question) = question {
            self.tell(&question);
        }
    }

    /// Whether the talk cannot go on: then it is closed.
    fn cut(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        self.leave_if_the_stage_ended(run, scene, round);
        let Some(open) = &mut self.open else {
            return;
        };
        let mission = run.shared_mission();
        let talk = &mission.talks[&open.name];
        // Whoever dies or leaves hears no more of it, and his panel has to be told.
        let is_gone = |place: &usize| !scene.sight.players.contains_key(place);
        let gone: Vec<usize> = open.hearers.iter().copied().filter(is_gone).collect();
        open.hearers.retain(|place| !gone.contains(place));
        let end = TalkLine::End.to_string();
        self.told
            .extend(gone.into_iter().map(|to| Told { to, line: end.clone() }));
        if open.hearers.is_empty() || scene.around.place_of(&talk.with).is_none() {
            return self.cut_off(None, run, scene, round);
        }
        let Some(away) = &talk.on_away else {
            return;
        };
        let is_far = |place: &usize| {
            let distance = scene.around.distance(*place, &talk.with);
            distance.is_none_or(|metres| metres > away.distance.0)
        };
        if !open.hearers.iter().all(is_far) {
            open.away_since = None;
            return;
        }
        let since = *open.away_since.get_or_insert(scene.sight.at);
        if scene.sight.at.saturating_sub(since) >= away.stop_after.duration() {
            let call = away.call.clone();
            self.cut_off(call, run, scene, round);
        }
    }

    /// An open talk of a stage that has ended is closed, and what was chosen in it is carried out, without waits and
    /// without lines that were not yet shown.
    fn leave_if_the_stage_ended(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        let is_over = run.state().end.is_some();
        let Some(open) = &mut self.open else {
            return;
        };
        if open.stage == run.state().stage && !is_over {
            return;
        }
        for step in std::mem::take(&mut open.ahead) {
            if said_line(&step).is_none() {
                take(&step, run, scene, round);
            }
        }
        self.close(run, scene, round);
    }

    /// The talk was held to its end.
    fn close(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        let Some(name) = self.open.as_ref().map(|open| open.name.clone()) else {
            return;
        };
        self.tell(&TalkLine::End);
        self.open = None;
        run.talk_ends(&name);
        note(round, scene, &name, false);
        self.ended.push(name);
    }

    /// The talk is cut before its end. `call`: what its speaker calls after those who walked away.
    fn cut_off(&mut self, call: Option<Text>, run: &mut Run, scene: &Scene, round: &mut Round) {
        let Some(name) = self.open.as_ref().map(|open| open.name.clone()) else {
            return;
        };
        self.tell(&TalkLine::End);
        self.open = None;
        note(round, scene, &name, false);
        let mission = run.shared_mission();
        let talk = &mission.talks[&name];
        for step in &talk.cleanup {
            if said_line(step).is_none() {
                take(step, run, scene, round);
            }
        }
        if let Some(line) = call {
            let speaker = speaker(talk);
            round.deeds.push(Deed::Say { speaker, line });
        }
    }

    /// To all who hear the talk.
    fn tell(&mut self, line: &TalkLine) {
        let Some(open) = &self.open else {
            return;
        };
        let line = line.to_string();
        let to_each = open.hearers.iter().map(|&to| Told { to, line: line.clone() });
        self.told.extend(to_each);
    }
}

fn moment<'a>(run: &'a Run, scene: &Scene<'a>, offered: &'a BTreeMap<usize, Use<'a>>) -> Moment<'a> {
    Moment {
        run,
        world: scene.world,
        around: scene.around,
        offered,
    }
}

/// One step of the story's, and what comes of it.
fn take(step: &Step, run: &mut Run, scene: &Scene, round: &mut Round) {
    let taken = run.take(slice::from_ref(step), scene.sight.at, scene.world);
    round.deeds.extend(taken.deeds);
    round.noted.extend(taken.noted);
}

fn note(round: &mut Round, scene: &Scene, talk: &Name, is_open: bool) {
    let talk = talk.clone();
    round.noted.push(Note {
        at: scene.sight.at,
        what: Noted::Talk { talk, is_open },
    });
}

fn speaker(talk: &Talk) -> Speaker {
    Speaker::Character(talk.with.clone())
}

fn said_line(step: &Step) -> Option<&Text> {
    match step {
        Step::Deed(Deed::Say { line, .. }) => Some(line),
        _ => None,
    }
}

fn pages(steps: &[Step]) -> usize {
    steps.iter().filter_map(said_line).count()
}

/// The lines of a brief that are said, as steps.
fn said(line: &BriefLine) -> Option<Step> {
    let BriefLine::Say { speaker, line } = line else {
        return None;
    };
    Some(Step::Deed(Deed::Say {
        speaker: speaker.clone(),
        line: line.clone(),
    }))
}

fn job(talk: &Talk, place: usize) -> &Job {
    match &talk.questions[place] {
        Question::Job(job) => job,
        Question::Topic(_) => unreachable!("only a job has a brief"),
    }
}

/// The questions in the file's order, and the way out last.
fn question_rows(talk: &Talk, moment: Moment) -> Vec<TalkLine> {
    let mut answers: Vec<(Kind, String, String)> = talk
        .questions
        .iter()
        .map(|question| match question {
            Question::Topic(topic) => {
                let shut = topic
                    .only_if
                    .as_ref()
                    .is_some_and(|only_if| !moment.run.holds(only_if, moment.world));
                let kind = if shut {
                    Kind::Closed
                } else if moment.run.was_asked(&topic.name) {
                    Kind::Asked
                } else {
                    Kind::Other
                };
                let reason = topic.closed.as_ref().filter(|_| shut);
                let reason = reason.map_or_else(String::new, |why| filled(why, moment));
                (kind, filled(&topic.ask.label, moment), reason)
            }
            Question::Job(job) => (Kind::Takes, filled(&job.ask, moment), String::new()),
        })
        .collect();
    // The mark begins on the first question not asked yet; on the job only if there is none, and else on the way out.
    let next = answers.iter().position(|(kind, ..)| *kind == Kind::Other);
    let takes = || answers.iter().position(|(kind, ..)| *kind == Kind::Takes);
    let marked = next.or_else(takes).unwrap_or(answers.len());
    answers.push((Kind::Other, filled(&talk.leave.label, moment), String::new()));
    rows_of(answers, marked)
}

/// What stands under a brief's words: its rows, and the answers that start the mission or go back.
fn brief_rows(job: &Job, moment: Moment) -> Vec<TalkLine> {
    let mission: &Drawn = moment.run.mission();
    let rows: Vec<&Row> = job
        .brief
        .iter()
        .filter_map(|line| match line {
            BriefLine::Row(row) => Some(row),
            BriefLine::Say { .. } => None,
        })
        .collect();
    let brief = rows.iter().enumerate().map(|(place, row)| {
        let (word, text) = match row {
            Row::Where(text) => ("where", filled(text, moment)),
            Row::Who(text) => ("who", filled(text, moment)),
            Row::Time(Some(text)) => ("time", filled(text, moment)),
            Row::Pay(Some(text)) => ("pay", filled(text, moment)),
            // The panel words the number: minutes, silver.
            Row::Time(None) => {
                let minutes = mission.head.time_limit.duration().as_secs().div_ceil(60);
                ("time", minutes.to_string())
            }
            Row::Pay(None) => ("pay", mission.head.bonus.unwrap_or_default().to_string()),
        };
        TalkLine::Brief {
            row: place + 1,
            rows: rows.len(),
            word,
            text,
        }
    });
    let answers = vec![
        (Kind::Takes, filled(&job.start.label, moment), String::new()),
        (Kind::Other, filled(&job.back, moment), String::new()),
    ];
    brief.chain(rows_of(answers, 0)).collect()
}

/// The list of answers, with the mark on the one at this place.
fn rows_of(answers: Vec<(Kind, String, String)>, marked: usize) -> Vec<TalkLine> {
    let rows = answers.len();
    let answers = answers.into_iter().enumerate();
    answers
        .map(|(place, (kind, label, reason))| TalkLine::Answer {
            row: place + 1,
            kind,
            rows,
            is_marked: marked == place,
            label,
            reason,
        })
        .collect()
}
