//! The talk that is open: its greeting, its questions and their replies, the brief, and what the panels of those who
//! hear it are told. One talk is open at a time.
//!
//! **Steps and words.** The greeting, a reply, the brief and a pick are steps, taken from top to bottom. A line that is
//! said is shown as the talk's own words, and the steps after it wait until it has been read, or until a player goes on.
//! Every other step is the story's, and is taken at once. A line that is said elsewhere is a caption, and no business of
//! the talk.
//!
//! **Under a job's brief the squad votes** whether it starts ([`vote`]): who comes near by then hears the talk too.
//!
//! **A fight** near it closes a talk until it is quiet again ([`fight`]).
//!
//! **A talk ends** when its steps end it, or when its stage ends: then what was chosen is carried out without waits. It is
//! **cut** when its speaker is gone, when nobody is left who hears it, or when they walk away: its `cleanup` is taken, and
//! the story does not count it as held.

#![forbid(unsafe_code)]

mod fight;
#[cfg(test)]
mod tests;
mod vote;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::slice;
use std::time::Duration;

use mission::story::{Deed, Step};
use mission::talk::{BriefLine, Job, Question, Row, Talk};
use mission::{Drawn, Language, Name, Speaker, Text};

use super::in_play::Scene;
use super::run::{Note, Noted, Round, Run};
use super::watch::Offer;
use super::world_scenes::has_arrived;
use super::tell::talk::{Kind, Seen, TalkLine};
use super::tell::{HEARD_WITHIN, Moment, Told, filled_in, reading_time, time_to_read};
use fight::{HeldOff, is_kept_off};
use vote::Voting;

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

/// The panels that can be told something, with the language of each one's player. None: English.
pub type Readers = BTreeMap<usize, Option<Language>>;

#[derive(Default)]
pub struct Scenes {
    open: Option<Open>,
    /// How many talks have opened: a pick names one by this number.
    opened: u32,
    /// What the panels are to be told.
    told: Vec<Told>,
    /// The talks that were held to their end since this was last asked.
    ended: Vec<Name>,
    /// The gestures that the talk's speakers make as they begin their lines, since this was last asked.
    gestures: Vec<(Name, Name)>,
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
    /// What the panels show under the speaker's name: the question, the words and the rows, before they are worded for
    /// a reader.
    question: Option<Text>,
    words: Option<Said>,
    rows: Vec<Shown>,
    /// Since when all who hear it have been too far away.
    away_since: Option<Duration>,
    /// While a fight keeps it closed: then nobody hears it, and it takes no step.
    held_off: Option<HeldOff>,
}

/// A line that the talk shows as its words.
struct Said {
    speaker: Speaker,
    line: Text,
    page: usize,
    pages: usize,
}

/// A row under the words.
enum Shown {
    Answer {
        kind: Kind,
        is_marked: bool,
        label: Text,
        choice: Choice,
    },
    Brief {
        word: &'static str,
        text: Fact,
    },
}

/// What a row of the brief says: the mission's words, or a number that the panel words itself.
enum Fact {
    Words(Text),
    Number(u64),
}

/// A part of what an open talk shows.
#[derive(Clone, Copy)]
enum Part {
    Opening,
    Question,
    Words,
    Rows,
}

#[derive(Clone, Copy)]
enum Then {
    /// The list of the questions.
    Questions,
    /// The brief of the job at this place among the questions.
    Brief(usize),
    Close,
}

enum Waits {
    /// The words are being read until this time.
    Read(Duration),
    /// The list of the questions waits for a pick.
    Pick,
    /// The squad votes under a job's brief.
    Vote(Voting),
    /// A man has been sent somewhere and is waited for until this time; then comes `on_timeout`.
    Walk {
        who: Name,
        to: Name,
        until: Duration,
        on_timeout: Vec<Step>,
    },
}

/// What comes of picking an answer.
#[derive(Clone, Copy)]
enum Choice {
    /// The question at this place among the talk's.
    Question(usize),
    Leave,
    /// Starts the job at this place.
    Start(usize),
    Back,
}

impl Scenes {
    /// Whether a talk is on: one that a fight keeps closed is not.
    pub fn is_open(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.held_off.is_none())
    }

    /// The players who hear the open talk.
    pub fn hearers(&self) -> BTreeSet<usize> {
        let open = self.open.as_ref();
        open.map_or_else(BTreeSet::new, |open| open.hearers.clone())
    }

    /// Takes the talk on after a round of the story: one that a step opens begins, one that cannot go on closes, and
    /// the next words are said. What its steps bring about is added to the `round`.
    pub fn round(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) -> Vec<Told> {
        let mut looked_at = 0;
        // A talk whose steps open another one opens it in the same round, but no talk twice.
        let mut opened = BTreeSet::new();
        loop {
            self.cut(run, scene, round);
            self.heed_the_fight(run, scene, readers, round);
            self.go_on(run, scene, readers, round);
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
            self.opens(talk, run, scene, readers, round);
        }
    }

    /// The panel of the player at this place picks a row of the open talk, or goes on.
    pub fn hears(&mut self, from: usize, pick: Pick, run: &mut Run, scene: &Scene, readers: &Readers) {
        let Some(open) = &mut self.open else {
            return;
        };
        if pick.talk != open.number || !open.hearers.contains(&from) {
            return;
        }
        match (pick.row, &open.waits) {
            (0, Waits::Read(_)) => open.waits = Waits::Read(scene.sight.at),
            (0, Waits::Pick | Waits::Vote(_)) | (_, Waits::Read(_) | Waits::Walk { .. }) => {}
            (row, Waits::Pick) => self.picks(row, run, scene, readers),
            (row, Waits::Vote(_)) => self.votes(from, row, run, scene),
        }
    }

    /// All that the panel of the player at this place shows of the talk, for one that has nothing of it yet. How a
    /// vote stands, he is told at the next round.
    pub fn shown_to(&mut self, place: usize, language: Option<Language>, run: &Run, scene: &Scene) -> Vec<Told> {
        let Some(open) = &mut self.open else {
            return Vec::new();
        };
        if let Waits::Vote(voting) = &mut open.waits {
            voting.forget(place);
        }
        if !open.hearers.contains(&place) {
            return Vec::new();
        }
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        let parts = [Part::Opening, Part::Question, Part::Words, Part::Rows];
        let lines = parts.into_iter().flat_map(|part| open.worded(part, language, moment));
        let told = lines.map(|line| Told {
            to: place,
            line: line.to_string(),
        });
        told.collect()
    }

    /// The story is taken back to an earlier moment: what is open is gone, and whoever heard it is told so.
    pub fn forget(&mut self) {
        self.tell_the_end();
        if self.open.take().is_some() {
            self.ended.clear();
        }
    }

    /// The open talk, if there is one, and one of the players who hear it.
    pub fn held(&self) -> Option<(&Name, usize)> {
        let open = self.open.as_ref()?;
        Some((&open.name, *open.hearers.first()?))
    }

    /// Who has begun a line with a gesture since the last call, each with the gesture.
    pub fn gestures(&mut self) -> Vec<(Name, Name)> {
        std::mem::take(&mut self.gestures)
    }

    /// The talks that were held to their end since the last call: the story hears of them in its next round.
    pub fn ended(&mut self) -> Vec<Name> {
        std::mem::take(&mut self.ended)
    }

    fn opens(&mut self, name: Name, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        if self.open.as_ref().is_some_and(|open| open.name == name) {
            return;
        }
        let mission = run.shared_mission();
        let talk = &mission.talks[&name];
        let hearers = near_to(&talk.with, scene);
        // Nobody to talk to: whoever opens it again finds it as it was.
        if hearers.is_empty() {
            return;
        }
        self.cut_off(None, run, scene, round);
        let is_held_off = is_kept_off(talk, &hearers, scene);
        self.open = Some(Open {
            name,
            number: 0,
            stage: run.state().stage.clone(),
            hearers: BTreeSet::new(),
            pages: pages(&talk.greet),
            ahead: talk.greet.iter().cloned().collect(),
            page: 0,
            then: Then::Questions,
            waits: Waits::Read(Duration::ZERO),
            question: None,
            words: None,
            rows: Vec::new(),
            away_since: None,
            held_off: is_held_off.then(|| HeldOff::new(scene.sight.at, false)),
        });
        if !is_held_off {
            self.shows(hearers, run, scene, readers, round);
        }
    }

    /// These players hear the talk from now on, under a new number for their picks.
    fn shows(&mut self, hearers: BTreeSet<usize>, run: &Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        let Some(open) = &mut self.open else {
            return;
        };
        self.opened += 1;
        open.number = self.opened;
        open.hearers = hearers;
        note(round, scene, &open.name, true);
        // One that goes on again has its question to stand over the words.
        self.tell(Part::Opening, run, scene, readers);
        self.tell(Part::Question, run, scene, readers);
    }

    /// Takes the steps of the open talk as far as they go at this moment.
    fn go_on(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        while let Some(open) = self.open.as_mut().filter(|open| open.held_off.is_none()) {
            match &open.waits {
                Waits::Read(until) if *until <= scene.sight.at => {}
                Waits::Read(_) | Waits::Pick => return,
                Waits::Walk { who, to, .. } if has_arrived(run, scene, who, to) => {}
                Waits::Walk { until, on_timeout, .. } if *until <= scene.sight.at => {
                    for step in on_timeout.iter().rev() {
                        open.ahead.push_front(step.clone());
                    }
                }
                Waits::Walk { .. } => return,
                Waits::Vote(_) => {
                    if self.holds_vote(run, scene, readers) {
                        continue;
                    }
                    return;
                }
            }
            // A walk that is over is waited for no more.
            if let Waits::Walk { .. } = open.waits {
                open.waits = Waits::Read(scene.sight.at);
            }
            match open.ahead.pop_front() {
                Some(Step::Deed(Deed::Say { speaker, line, gesture })) => {
                    open.page += 1;
                    if let (Speaker::Character(who), Some(gesture)) = (&speaker, gesture) {
                        self.gestures.push((who.clone(), gesture));
                    }
                    let is_last = open.ahead.is_empty() && !matches!(open.then, Then::Close);
                    self.says(speaker, line, run, scene, readers);
                    // The answers come with the last page, when nothing waits behind it.
                    if is_last {
                        self.after_the_steps(run, scene, readers, round);
                    }
                }
                Some(Step::Wait(time)) => open.waits = Waits::Read(scene.sight.at + time.duration()),
                Some(Step::Go { who, to, pace, timeout, on_timeout }) => {
                    open.waits = Waits::Walk {
                        who: who.clone(),
                        to: to.clone(),
                        until: scene.sight.at + timeout.duration(),
                        on_timeout: on_timeout.clone(),
                    };
                    let step = Step::Go { who, to, pace, timeout, on_timeout };
                    take(&step, run, scene, round);
                }
                Some(step) => {
                    take(&step, run, scene, round);
                    self.leave_if_the_stage_ended(run, scene, round);
                }
                None => self.after_the_steps(run, scene, readers, round),
            }
        }
    }

    fn says(&mut self, speaker: Speaker, line: Text, run: &Run, scene: &Scene, readers: &Readers) {
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        let Some(open) = &mut self.open else {
            return;
        };
        // All who hear it wait for the one who reads longest.
        let time = |language: Option<Language>| reading_time(&filled_in(&line, language, moment));
        let heard = readers.iter().filter(|(to, _)| open.hearers.contains(*to));
        let longest = heard.map(|(_, language)| time(*language)).max();
        let until = scene.sight.at + Duration::from_secs(longest.unwrap_or_else(|| time(None)));
        // New words take the brief and the answers away.
        open.rows.clear();
        open.words = Some(Said {
            speaker,
            line,
            page: open.page,
            pages: open.pages,
        });
        open.waits = Waits::Read(until);
        self.tell(Part::Words, run, scene, readers);
    }

    fn after_the_steps(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        let Some(open) = &mut self.open else {
            return;
        };
        let mission = run.shared_mission();
        let talk = &mission.talks[&open.name];
        match open.then {
            Then::Questions => {
                open.rows = question_rows(talk, run, scene);
                open.waits = Waits::Pick;
            }
            Then::Brief(place) => {
                open.rows = brief_rows(talk, place, &mission);
                let reading = open.reading(run, scene, readers);
                open.waits = Waits::Vote(Voting::new(scene.sight.at, reading));
            }
            Then::Close => return self.close(run, scene, round),
        }
        self.tell(Part::Rows, run, scene, readers);
    }

    /// The player picks a row of the list of the questions.
    fn picks(&mut self, row: usize, run: &mut Run, scene: &Scene, readers: &Readers) {
        let Some(open) = &self.open else {
            return;
        };
        let picked = open.answer_in(row).filter(|(kind, _)| kind.can_be_picked());
        if let Some((_, choice)) = picked {
            self.chooses(choice, run, scene, readers);
        }
    }

    /// Goes on with what was chosen: by a pick in the list, or by the squad's vote under a brief.
    fn chooses(&mut self, choice: Choice, run: &mut Run, scene: &Scene, readers: &Readers) {
        let Some(open) = &mut self.open else {
            return;
        };
        let mission = run.shared_mission();
        let talk = &mission.talks[&open.name];
        let (question, ahead, then) = match choice {
            Choice::Question(place) => match &talk.questions[place] {
                Question::Topic(topic) => {
                    run.ask(&topic.name);
                    let steps = topic.ask.steps.clone();
                    (Some(&topic.ask.label), steps, Then::Questions)
                }
                Question::Job(job) => {
                    let said = job.brief.iter().filter_map(said);
                    (Some(&job.ask), said.collect(), Then::Brief(place))
                }
            },
            Choice::Leave => (None, talk.leave.steps.clone(), Then::Close),
            Choice::Start(place) => {
                let steps = job(talk, place).start.steps.clone();
                (None, steps, Then::Close)
            }
            Choice::Back => (None, Vec::new(), Then::Questions),
        };
        open.follows(question, ahead, then, scene.sight.at);
        // A brief's answers have no words over what follows them.
        if matches!(choice, Choice::Question(_) | Choice::Leave) {
            self.tell(Part::Question, run, scene, readers);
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
        // While a fight keeps it closed nobody hears it, and nobody has walked away from it.
        let is_deserted = open.held_off.is_none() && open.hearers.is_empty();
        if is_deserted || scene.around.place_of(&talk.with).is_none() {
            return self.cut_off(None, run, scene, round);
        }
        let Some(away) = talk.on_away.as_ref().filter(|_| open.held_off.is_none()) else {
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
        // One that a fight kept from opening is forgotten: nothing was said or chosen in it.
        if open.held_off.is_some_and(|held_off| !held_off.had_opened) {
            self.open = None;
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
        let Some((name, is_on)) = self.open.as_ref().map(|open| (open.name.clone(), open.held_off.is_none())) else {
            return;
        };
        self.tell_the_end();
        self.open = None;
        run.talk_ends(&name);
        if is_on {
            note(round, scene, &name, false);
        }
        self.ended.push(name);
    }

    /// The talk is cut before its end. `call`: what its speaker calls after those who walked away.
    fn cut_off(&mut self, call: Option<Text>, run: &mut Run, scene: &Scene, round: &mut Round) {
        let Some(open) = &self.open else {
            return;
        };
        let (name, held_off) = (open.name.clone(), open.held_off);
        self.tell_the_end();
        self.open = None;
        // One that never opened has nothing to leave in order, and nobody to call after.
        if held_off.is_some_and(|held_off| !held_off.had_opened) {
            return;
        }
        if held_off.is_none() {
            note(round, scene, &name, false);
        }
        let mission = run.shared_mission();
        let talk = &mission.talks[&name];
        for step in &talk.cleanup {
            if said_line(step).is_none() {
                take(step, run, scene, round);
            }
        }
        if let Some(line) = call {
            let speaker = speaker(talk);
            round.deeds.push(Deed::Say { speaker, line, gesture: None });
        }
    }

    /// This part of the talk, to all who hear it, each in his language.
    fn tell(&mut self, part: Part, run: &Run, scene: &Scene, readers: &Readers) {
        let Some(open) = &self.open else {
            return;
        };
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        for (&to, &language) in readers.iter().filter(|(to, _)| open.hearers.contains(*to)) {
            let lines = open.worded(part, language, moment);
            self.told.extend(lines.into_iter().map(|line| Told {
                to,
                line: line.to_string(),
            }));
        }
    }

    /// That the talk is over, to all who hear it.
    fn tell_the_end(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        if let Waits::Vote(voting) = &open.waits {
            self.told.extend(voting.ends());
        }
        let end = TalkLine::End.to_string();
        let told = open.hearers.iter().map(|&to| Told { to, line: end.clone() });
        self.told.extend(told);
    }
}

impl Open {
    /// Goes on with these steps, which answer this question, and then with what comes after them.
    fn follows(&mut self, question: Option<&Text>, ahead: Vec<Step>, then: Then, at: Duration) {
        self.pages = pages(&ahead);
        self.page = 0;
        // Its words answer it; a question without words has none to stand over.
        self.question = question.cloned().filter(|_| self.pages > 0);
        self.ahead = ahead.into();
        self.then = then;
        self.waits = Waits::Read(at);
    }

    /// The answer in this row of the list, as the panels number it.
    fn answer_in(&self, row: usize) -> Option<(Kind, Choice)> {
        let mut answers = self.rows.iter().filter_map(|shown| match shown {
            Shown::Answer { kind, choice, .. } => Some((*kind, *choice)),
            Shown::Brief { .. } => None,
        });
        row.checked_sub(1).and_then(|place| answers.nth(place))
    }

    /// The lines of this part as a reader of this language gets them.
    fn worded(&self, part: Part, language: Option<Language>, moment: Moment) -> Vec<TalkLine> {
        let words = |text: &Text| filled_in(text, language, moment);
        match part {
            Part::Opening => {
                let talk = &moment.run.mission().talks[&self.name];
                let with = Seen::of(&speaker(talk), language, moment);
                vec![TalkLine::Open {
                    talk: self.number,
                    with,
                }]
            }
            Part::Question => self
                .question
                .iter()
                .map(|text| TalkLine::Question(words(text)))
                .collect(),
            Part::Words => {
                let said = self.words.iter().map(|said| TalkLine::Words {
                    who: Seen::of(&said.speaker, language, moment),
                    page: said.page,
                    pages: said.pages,
                    words: words(&said.line),
                });
                said.collect()
            }
            Part::Rows => self.worded_rows(language, moment),
        }
    }

    /// The rows of the brief are numbered among themselves, and so are the answers.
    fn worded_rows(&self, language: Option<Language>, moment: Moment) -> Vec<TalkLine> {
        let words = |text: &Text| filled_in(text, language, moment);
        let of_brief = self
            .rows
            .iter()
            .filter(|row| matches!(row, Shown::Brief { .. }))
            .count();
        let answers = self.rows.len() - of_brief;
        let lines = self.rows.iter().enumerate().map(|(place, row)| match row {
            Shown::Brief { word, text } => TalkLine::Brief {
                row: place + 1,
                rows: of_brief,
                word,
                text: match text {
                    Fact::Words(text) => words(text),
                    Fact::Number(number) => number.to_string(),
                },
            },
            Shown::Answer {
                kind,
                is_marked,
                label,
                choice: _,
            } => TalkLine::Answer {
                row: place + 1 - of_brief,
                kind: *kind,
                rows: answers,
                is_marked: *is_marked,
                label: words(label),
            },
        });
        lines.collect()
    }
}

fn moment<'a>(run: &'a Run, scene: &'a Scene<'a>, offered: &'a BTreeMap<usize, Offer<'a>>) -> Moment<'a> {
    Moment {
        run,
        world: scene.world,
        around: scene.around,
        offered,
        friends: &scene.sight.friends,
        things: &scene.sight.things,
    }
}

/// One step of the story's, and what comes of it.
fn take(step: &Step, run: &mut Run, scene: &Scene, round: &mut Round) {
    let taken = run.take(slice::from_ref(step), scene.sight.at, scene.world);
    round.append(taken);
}

fn note(round: &mut Round, scene: &Scene, talk: &Name, is_open: bool) {
    let talk = talk.clone();
    round.noted.push(Note {
        at: scene.sight.at,
        what: Noted::Talk { talk, is_open },
    });
}

/// The players who are near enough to the speaker to hear him.
fn near_to(speaker: &Name, scene: &Scene) -> BTreeSet<usize> {
    let is_near = |place: &usize| {
        let distance = scene.around.distance(*place, speaker);
        distance.is_some_and(|metres| metres <= HEARD_WITHIN)
    };
    scene.sight.players.keys().copied().filter(is_near).collect()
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

fn pages<'a>(steps: impl IntoIterator<Item = &'a Step>) -> usize {
    steps.into_iter().filter_map(said_line).count()
}

/// The lines of a brief that are said, as steps.
fn said(line: &BriefLine) -> Option<Step> {
    let BriefLine::Say { speaker, line, gesture } = line else {
        return None;
    };
    Some(Step::Deed(Deed::Say { speaker: speaker.clone(), line: line.clone(), gesture: gesture.clone() }))
}

fn job(talk: &Talk, place: usize) -> &Job {
    match &talk.questions[place] {
        Question::Job(job) => job,
        Question::Topic(_) => unreachable!("only a job has a brief"),
    }
}

/// The questions that can be asked now, in the file's order, and the way out last.
fn question_rows(talk: &Talk, run: &Run, scene: &Scene) -> Vec<Shown> {
    let open = talk.questions.iter().enumerate().filter(|(_, question)| {
        let only_if = question.only_if();
        only_if.is_none_or(|only_if| run.holds(only_if, scene.world))
    });
    let mut answers: Vec<(Kind, Text, Choice)> = open
        .map(|(place, question)| {
            let (kind, label) = match question {
                Question::Topic(topic) if run.was_asked(&topic.name) => {
                    let kind = if topic.repeat { Kind::Again } else { Kind::Asked };
                    (kind, &topic.ask.label)
                }
                Question::Topic(topic) => (Kind::Other, &topic.ask.label),
                Question::Job(job) => (Kind::Takes, &job.ask),
            };
            (kind, label.clone(), Choice::Question(place))
        })
        .collect();
    // The mark begins on the first question not asked yet; on the job only if there is none, and else on the way out.
    let next = answers.iter().position(|(kind, ..)| *kind == Kind::Other);
    let takes = || answers.iter().position(|(kind, ..)| *kind == Kind::Takes);
    let marked = next.or_else(takes).unwrap_or(answers.len());
    answers.push((Kind::Other, talk.leave.label.clone(), Choice::Leave));
    rows_of(answers, marked)
}

/// What stands under a brief's words: its rows, and the answers that start the mission or go back.
fn brief_rows(talk: &Talk, place: usize, mission: &Drawn) -> Vec<Shown> {
    let job = job(talk, place);
    let brief = job.brief.iter().filter_map(|line| {
        let BriefLine::Row(row) = line else {
            return None;
        };
        let (word, text) = match row {
            Row::Where(text) => ("where", Fact::Words(text.clone())),
            Row::Who(text) => ("who", Fact::Words(text.clone())),
            Row::Time(Some(text)) => ("time", Fact::Words(text.clone())),
            Row::Pay(Some(text)) => ("pay", Fact::Words(text.clone())),
            // The panel words the number: minutes, silver.
            Row::Time(None) => {
                let minutes = mission.head.time_limit.duration().as_secs().div_ceil(60);
                ("time", Fact::Number(minutes))
            }
            Row::Pay(None) => (
                "pay",
                Fact::Number(mission.head.bonus.unwrap_or_default().unsigned_abs()),
            ),
        };
        Some(Shown::Brief { word, text })
    });
    let answers = vec![
        (Kind::Takes, job.start.label.clone(), Choice::Start(place)),
        (Kind::Other, job.back.clone(), Choice::Back),
    ];
    brief.chain(rows_of(answers, 0)).collect()
}

/// The list of answers, with the mark on the one at this place.
fn rows_of(answers: Vec<(Kind, Text, Choice)>, marked: usize) -> Vec<Shown> {
    let answers = answers.into_iter().enumerate();
    answers
        .map(|(place, (kind, label, choice))| Shown::Answer {
            kind,
            is_marked: marked == place,
            label,
            choice,
        })
        .collect()
}
