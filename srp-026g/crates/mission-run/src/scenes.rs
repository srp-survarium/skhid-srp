//! What is open on the players' panels: a talk, with its greeting, its questions and their replies and the brief; or a
//! choice that the story puts to them ([`choice`]). One of them is open at a time.
//!
//! **Steps and words.** The greeting, a reply, the brief and a pick are steps, taken from top to bottom. A line that is
//! said is shown as the talk's own words, and the steps after it wait until it has been read, or until a player goes on.
//! Every other step is the story's, and is taken at once. A line that is said elsewhere is a caption, and no business of
//! the talk.
//!
//! **Under a job's brief the squad votes** whether it starts ([`vote`]): who comes near by then hears the talk too.
//!
//! **A talk inside a short scene** has a list of its own ([`staged`]), beside all this.
//!
//! **A fight** near it closes a talk until it is quiet again ([`fight`]).
//!
//! **A talk ends** when its steps end it, or when its stage ends: then what was chosen is carried out without waits. It is
//! **cut** when its speaker is gone, when nobody is left who hears it, or when they walk away: its `cleanup` is taken, and
//! the story does not count it as held.

#![forbid(unsafe_code)]

mod choice;
mod fight;
mod staged;
#[cfg(test)]
mod tests;
mod vote;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::slice;
use std::time::Duration;

use mission::story::{Ask, Deed, Gesturing, Partners, Step};
use mission::map::Position;
use mission::talk::{BriefLine, Job, Question, Row, Talk};
use mission::{Drawn, Language, Name, Speaker, Text};

use super::in_play::Scene;
use super::run::{Note, Noted, Round, Run};
use super::vote::Squad;
use super::watch::Offer;
use super::world_scenes::has_arrived;
use super::tell::talk::{Kind, Seen, TalkLine};
use super::tell::spoken::play_line;
use super::tell::{HEARD_WITHIN, Moment, Told, filled_in, reading_time, time_to_read};
use fight::{HeldOff, is_kept_off};
use vote::{Put, Voting};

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
    /// The questions of a talk inside the short scene.
    listing: Option<staged::Listing>,
    /// How many talks have opened: a pick names one by this number.
    opened: u32,
    /// What the panels are to be told.
    told: Vec<Told>,
    /// The recordings that the games are to play, since this was last asked.
    spoken: Vec<Told>,
    /// The talks that were held to their end since this was last asked.
    ended: Vec<Name>,
    /// The gestures that the talk's speakers make as they begin their lines, since this was last asked.
    gestures: Vec<(Name, Gesturing)>,
}

struct Open {
    of: Of,
    number: u32,
    /// Who is seen to speak.
    speaker: Speaker,
    /// Who is so many metres or fewer from a speaker who has a body hears it.
    within: f64,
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
    /// It is put inside a short scene that holds the players: everybody is asked, wherever he stands, and its times
    /// are the scene's own, for the story's stand.
    in_scene: bool,
}

/// What it is that is open.
enum Of {
    /// A talk with a man of the mission, opened in this stage.
    Talk { name: Name, stage: Name },
    /// A choice that a sequence of the story waits for.
    Choice(Box<Ask>),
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
    /// The brief's small map, over this place.
    Lens(Position),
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
    /// Two make their motion, and at this time at the latest the scene goes on. While a player is one of the two the talk
    /// is off the screen: the use key is for the man, and a talk on the screen takes it.
    Pair(Partners, Duration),
    /// The list of the questions waits for a pick.
    Pick,
    /// The squad votes, under a job's brief or on a choice.
    Vote(Voting),
    /// A man has been sent somewhere and is waited for until this time; then comes `on_timeout`.
    Walk {
        who: Name,
        to: Name,
        until: Duration,
        on_timeout: Vec<Step>,
    },
    /// A choice that is not voted on waits for the first pick: the row, once it is made, and the time at which the
    /// question is read and answered for them, which runs once somebody hears it.
    First {
        lasts: Duration,
        /// The row that is taken when the time ends.
        otherwise: usize,
        until: Option<Duration>,
        picked: Option<usize>,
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
    /// Gives the story the answer at this place among the choice's.
    Offered(usize),
}

impl Scenes {
    /// Whether a talk or a choice is on: one that a fight keeps closed is not.
    pub fn is_open(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.held_off.is_none())
    }

    /// The players who hear what is open.
    pub fn hearers(&self) -> BTreeSet<usize> {
        let open = self.open.as_ref().filter(|open| !open.is_put_away());
        open.map_or_else(BTreeSet::new, |open| open.hearers.clone())
    }

    /// Takes what is open on after a round of the story: a talk that a step opens begins, a choice that the story waits
    /// for is put, one that cannot go on closes, and the next words are said. What it brings about is added to the
    /// `round`.
    pub fn round(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) -> Vec<Told> {
        let mut looked_at = 0;
        // A talk whose steps open another one opens it in the same round, but no talk twice.
        let mut opened = BTreeSet::new();
        self.holds_listing(run, scene, readers, round);
        loop {
            self.cut(run, scene, round);
            self.heed_the_fight(run, scene, readers, round);
            self.puts_the_choice(run, scene, readers, round);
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

    /// The recordings that the games are to play, since this was last asked.
    pub fn spoken(&mut self) -> Vec<Told> {
        std::mem::take(&mut self.spoken)
    }

    /// The panel of the player at this place picks a row of the open talk, or goes on.
    pub fn hears(&mut self, from: usize, pick: Pick, run: &mut Run, scene: &Scene, readers: &Readers) {
        self.picks_in_listing(from, pick, run, scene, readers);
        let Some(open) = &mut self.open else {
            return;
        };
        if pick.talk != open.number || !open.hearers.contains(&from) {
            return;
        }
        match (pick.row, &open.waits) {
            (0, Waits::Read(_)) => open.waits = Waits::Read(scene.sight.at),
            (0, Waits::Pick | Waits::Vote(_) | Waits::First { .. }) | (_, Waits::Read(_) | Waits::Pair(..) | Waits::Walk { .. }) => {}
            (row, Waits::Pick) => self.picks(row, run, scene, readers),
            (row, Waits::Vote(_)) => self.votes(from, row, scene),
            (row, Waits::First { .. }) => self.picks_first(from, row, scene),
        }
    }

    /// All that the panel of the player at this place shows of the talk, for one that has nothing of it yet. How a
    /// vote stands, he is told at the next round.
    pub fn shown_to(&mut self, place: usize, language: Option<Language>, run: &Run, scene: &Scene) -> Vec<Told> {
        let mut told = self.listing_shown_to(place, language, run, scene);
        told.extend(self.open_shown_to(place, language, run, scene));
        told
    }

    fn open_shown_to(&mut self, place: usize, language: Option<Language>, run: &Run, scene: &Scene) -> Vec<Told> {
        let Some(open) = self.open.as_mut().filter(|open| !open.is_put_away()) else {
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
        self.ends_listing();
        self.tell_the_end();
        if self.open.take().is_some() {
            self.ended.clear();
        }
    }

    /// The man who speaks in what is open, if it is open and he has a body, and one of the players who hear him.
    pub fn held(&self) -> Option<(&Name, usize)> {
        let open = self.open.as_ref().filter(|open| !open.is_put_away())?;
        let Speaker::Character(speaker) = &open.speaker else {
            return None;
        };
        Some((speaker, *open.hearers.first()?))
    }

    /// The motion of these two is over, or will never be: an open scene that waits for it goes on with its next round.
    pub fn pair_is_over(&mut self, partners: &Partners, now: Duration) {
        if let Some(open) = &mut self.open
            && let Waits::Pair(of, until) = &mut open.waits
            && of == partners
        {
            *until = now;
        }
    }

    /// Who has begun a line with a gesture since the last call, each with the gesture.
    pub fn gestures(&mut self) -> Vec<(Name, Gesturing)> {
        std::mem::take(&mut self.gestures)
    }

    /// The talks that were held to their end since the last call: the story hears of them in its next round.
    pub fn ended(&mut self) -> Vec<Name> {
        std::mem::take(&mut self.ended)
    }

    fn opens(&mut self, name: Name, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        // The story's choice holds the floor: whoever opens the talk then finds it as it was.
        if self.open.as_ref().is_some_and(|open| match &open.of {
            Of::Talk { name: open, .. } => *open == name,
            Of::Choice(_) => true,
        }) {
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
            of: Of::Talk {
                name,
                stage: run.state().stage.clone(),
            },
            speaker: speaker(talk),
            within: HEARD_WITHIN,
            number: 0,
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
            in_scene: false,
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
        if let Of::Talk { name, .. } = &open.of {
            note(round, scene, name, true);
        }
        // One that goes on again has its question to stand over the words.
        self.tell(Part::Opening, run, scene, readers);
        self.tell(Part::Question, run, scene, readers);
    }

    /// Takes the steps of the open talk as far as they go at this moment.
    fn go_on(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        while let Some(open) = self.open.as_mut().filter(|open| open.held_off.is_none()) {
            match &open.waits {
                Waits::Pair(partners, until) if *until <= scene.sight.at && partners.has_player() => {
                    self.brings_back(run, scene, readers);
                    continue;
                }
                Waits::Read(until) | Waits::Pair(_, until) if *until <= scene.sight.at => {}
                Waits::Read(_) | Waits::Pair(..) | Waits::Pick => return,
                Waits::Walk { who, to, .. } if has_arrived(run, scene, who, to) => {}
                Waits::Walk { until, on_timeout, .. } if *until <= scene.sight.at => {
                    for step in on_timeout.iter().rev() {
                        open.ahead.push_front(step.clone());
                    }
                }
                Waits::Walk { .. } => return,
                Waits::Vote(_) => {
                    if self.holds_vote(run, scene, readers, round) {
                        continue;
                    }
                    return;
                }
                Waits::First { .. } => {
                    if self.holds_first(run, scene, readers, round) {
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
                Some(Step::Deed(Deed::Say { speaker, line, gesture, shares })) => {
                    open.page += 1;
                    if let (Speaker::Character(who), Some(gesture)) = (&speaker, gesture) {
                        self.gestures.push((who.clone(), gesture));
                    }
                    let is_last = open.ahead.is_empty() && !matches!(open.then, Then::Close);
                    let lasts = self.says(speaker, line, run, scene, readers);
                    run.run_beside_talk(&shares, scene.sight.at, lasts);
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
                Some(Step::Deed(Deed::Act { who, act })) => {
                    let waited = run.shared_mission().shared.motions.acts[&act].waited();
                    open.waits = Waits::Read(scene.sight.at + waited);
                    take(&Step::Deed(Deed::Act { who, act }), run, scene, round);
                }
                Some(Step::Deed(Deed::Pair(pairing))) => {
                    let waits = Waits::Pair(pairing.partners.clone(), scene.sight.at + pairing.within.duration());
                    if pairing.partners.has_player() {
                        self.tell_the_end();
                    }
                    if let Some(open) = &mut self.open {
                        open.waits = waits;
                    }
                    take(&Step::Deed(Deed::Pair(pairing)), run, scene, round);
                }
                Some(step) => {
                    take(&step, run, scene, round);
                    self.leave_if_the_stage_ended(run, scene, round);
                }
                None => self.after_the_steps(run, scene, readers, round),
            }
        }
    }

    /// Puts a talk that was off the screen for a pair back on it, under a new number for the picks. One with nothing left
    /// to show stays away and closes.
    fn brings_back(&mut self, run: &Run, scene: &Scene, readers: &Readers) {
        let Some(open) = &mut self.open else {
            return;
        };
        open.waits = Waits::Read(scene.sight.at);
        if open.ahead.is_empty() && matches!(open.then, Then::Close) {
            return;
        }
        self.opened += 1;
        open.number = self.opened;
        self.tell(Part::Opening, run, scene, readers);
        self.tell(Part::Question, run, scene, readers);
    }

    /// How long the line stays.
    fn says(&mut self, speaker: Speaker, line: Text, run: &Run, scene: &Scene, readers: &Readers) -> Duration {
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        let Some(open) = &mut self.open else {
            return Duration::ZERO;
        };
        // All who hear it wait for the one who reads longest.
        let time = |language: Option<Language>| reading_time(&filled_in(&line, language, moment));
        let heard = readers.iter().filter(|(to, _)| open.hearers.contains(*to));
        let longest = heard.map(|(_, language)| time(*language)).max();
        let lasts = Duration::from_secs(longest.unwrap_or_else(|| time(None)));
        let until = scene.sight.at + lasts;
        let listeners = readers.keys().copied().filter(|to| open.hearers.contains(to));
        self.spoken.extend(listeners.map(|to| Told { to, line: play_line(&speaker, &line, to, moment) }));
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
        lasts
    }

    fn after_the_steps(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        let Some(open) = &mut self.open else {
            return;
        };
        let Of::Talk { name, .. } = &open.of else {
            return;
        };
        let mission = run.shared_mission();
        let talk = &mission.talks[name];
        match open.then {
            Then::Questions => {
                open.rows = question_rows(talk, run, scene);
                open.waits = Waits::Pick;
            }
            Then::Brief(place) => {
                open.rows = brief_rows(talk, place, &mission);
                let reading = open.reading(run, scene, readers);
                open.waits = Waits::Vote(Voting::new(UNDER_BRIEF, scene.sight.at, reading));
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

    /// Carries out the answer in this row, which the squad or the first pick has decided on.
    fn decides(&mut self, row: usize, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        let Some(open) = &self.open else {
            return;
        };
        let Some((_, choice)) = open.answer_in(row) else {
            return;
        };
        if let (Choice::Offered(place), Of::Choice(ask)) = (choice, &open.of) {
            let (question, answer) = (ask.question.clone(), ask.answers[place].name.clone());
            return self.answers_the_story(&question, &answer, run, scene, round);
        }
        if let Waits::Vote(voting) = &open.waits {
            self.told.extend(voting.ends());
        }
        self.chooses(choice, run, scene, readers);
        // The words are told anew: the rows of the brief go with them.
        if matches!(choice, Choice::Back) {
            self.tell(Part::Words, run, scene, readers);
        }
    }

    /// Goes on with what was chosen in a talk: by a pick in the list, or by the squad's vote under a brief.
    fn chooses(&mut self, choice: Choice, run: &mut Run, scene: &Scene, readers: &Readers) {
        let Some(open) = &mut self.open else {
            return;
        };
        let Of::Talk { name, .. } = &open.of else {
            return;
        };
        let mission = run.shared_mission();
        let talk = &mission.talks[name];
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
            // A talk offers none: the story's choice is decided in [`Scenes::decides`].
            Choice::Offered(_) => return,
        };
        open.follows(question, ahead, then, scene.sight.at);
        // A brief's answers have no words over what follows them.
        if matches!(choice, Choice::Question(_) | Choice::Leave) {
            self.tell(Part::Question, run, scene, readers);
        }
    }

    /// Whoever dies or leaves hears no more of it, and his panel has to be told.
    fn drops_the_gone(&mut self, scene: &Scene) {
        let Some(open) = &mut self.open else {
            return;
        };
        let is_gone = |place: &usize| !scene.sight.players.contains_key(place);
        let gone: Vec<usize> = open.hearers.iter().copied().filter(is_gone).collect();
        open.hearers.retain(|place| !gone.contains(place));
        let end = TalkLine::End.to_string();
        self.told
            .extend(gone.into_iter().map(|to| Told { to, line: end.clone() }));
    }

    /// Closes what cannot go on.
    fn cut(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        self.drops_the_gone(scene);
        match self.open.as_ref().map(|open| &open.of) {
            Some(Of::Talk { .. }) => self.cut_the_talk(run, scene, round),
            Some(Of::Choice(_)) => self.cut_the_choice(run, scene, round),
            None => {}
        }
    }

    fn cut_the_talk(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        self.leave_if_the_stage_ended(run, scene, round);
        let Some(open) = &mut self.open else {
            return;
        };
        let Of::Talk { name, .. } = &open.of else {
            return;
        };
        let mission = run.shared_mission();
        let talk = &mission.talks[name];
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
        let Of::Talk { stage, .. } = &open.of else {
            return;
        };
        if *stage == run.state().stage && !is_over {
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

    /// The name of the talk that is open, if a talk is.
    fn talk_name(&self) -> Option<Name> {
        match &self.open.as_ref()?.of {
            Of::Talk { name, .. } => Some(name.clone()),
            Of::Choice(_) => None,
        }
    }

    /// The talk was held to its end.
    fn close(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        let Some(name) = self.talk_name() else {
            return;
        };
        let is_on = self.open.as_ref().is_some_and(|open| open.held_off.is_none());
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
        let Some(name) = self.talk_name() else {
            return;
        };
        let held_off = self.open.as_ref().and_then(|open| open.held_off);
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
            round.deeds.push(Deed::Say { speaker, line, gesture: None, shares: Vec::new() });
        }
    }

    /// This part of the talk, to all who hear it, each in his language.
    fn tell(&mut self, part: Part, run: &Run, scene: &Scene, readers: &Readers) {
        let Some(open) = self.open.as_ref().filter(|open| !open.is_put_away()) else {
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
    /// Whether it is off the screen for a motion that one of its hearers is to begin.
    fn is_put_away(&self) -> bool {
        matches!(&self.waits, Waits::Pair(partners, _) if partners.has_player())
    }

    /// The time by which what is open waits.
    fn now(&self, scene: &Scene) -> Duration {
        match self.in_scene {
            true => scene.sight.at + scene.held_for,
            false => scene.sight.at,
        }
    }

    /// Who stands, and who of them is near enough to be asked.
    fn squad(&self, scene: &Scene) -> Squad {
        let standing = scene.sight.players.keys().copied();
        Squad {
            standing: standing.clone().collect(),
            near: standing.filter(|&place| self.is_in_earshot(place, scene)).collect(),
        }
    }

    /// Whether the player at this place is near enough to hear it. A voice on the radio is near everybody.
    fn is_in_earshot(&self, place: usize, scene: &Scene) -> bool {
        match &self.speaker {
            _ if self.in_scene => true,
            Speaker::Radio => true,
            Speaker::Character(speaker) => {
                let distance = scene.around.distance(place, speaker);
                distance.is_some_and(|metres| metres <= self.within)
            }
        }
    }

    fn speaker_place(&self, scene: &Scene) -> Option<usize> {
        match &self.speaker {
            Speaker::Radio => None,
            Speaker::Character(speaker) => scene.around.place_of(speaker),
        }
    }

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
            Shown::Brief { .. } | Shown::Lens(_) => None,
        });
        row.checked_sub(1).and_then(|place| answers.nth(place))
    }

    /// The lines of this part as a reader of this language gets them.
    fn worded(&self, part: Part, language: Option<Language>, moment: Moment) -> Vec<TalkLine> {
        let words = |text: &Text| filled_in(text, language, moment);
        match part {
            Part::Opening => {
                let with = Seen::of(&self.speaker, language, moment);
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
        let count = |is: fn(&Shown) -> bool| self.rows.iter().filter(|row| is(row)).count();
        let of_brief = count(|row| matches!(row, Shown::Brief { .. }));
        let answers = count(|row| matches!(row, Shown::Answer { .. }));
        let (mut brief, mut answer) = (0, 0);
        let lines = self.rows.iter().map(|row| match row {
            Shown::Brief { word, text } => {
                brief += 1;
                TalkLine::Brief {
                    row: brief,
                    rows: of_brief,
                    word,
                    text: match text {
                        Fact::Words(text) => words(text),
                        Fact::Number(number) => number.to_string(),
                    },
                }
            }
            Shown::Answer {
                kind,
                is_marked,
                label,
                choice: _,
            } => {
                answer += 1;
                TalkLine::Answer {
                    row: answer,
                    kind: *kind,
                    rows: answers,
                    is_marked: *is_marked,
                    label: words(label),
                }
            }
            Shown::Lens(at) => TalkLine::Lens(*at),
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
        at_work: scene.at_work,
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
    let (speaker, line, gesture) = (speaker.clone(), line.clone(), gesture.clone());
    Some(Step::Deed(Deed::Say { speaker, line, gesture, shares: Vec::new() }))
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

/// The vote under a brief: of the two answers that [`brief_rows`] lists, the second goes back.
const UNDER_BRIEF: Put = Put {
    answers: 2,
    back: Some(2),
    otherwise: None,
};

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
    let lens = job.lens.as_ref().map(|point| Shown::Lens(mission.map.points[point].position));
    brief.chain(lens).chain(rows_of(answers, 0)).collect()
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
