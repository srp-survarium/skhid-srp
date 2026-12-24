//! Whether a mission can be finished (stop 5 of the checker): its rules are played without a world.
//!
//! What the story keeps itself is kept: the stage, the facts, the tasks, the clocks that run, the rules that have fired,
//! what was asked and talked, and the talk that is open. Everything else is the world's, and the world is free: whatever a
//! live rule waits for may come at any moment, and whatever a condition asks of the match may be so or not. The story is
//! played by its own engine, so the search and a match cannot read a rule in two ways. From the start every state that
//! can be reached so is visited, and each is asked whether a win can still be reached from it.
//!
//! The free world is kind: a key behind a wall or a man nobody can reach is not found here.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use mission::condition::{Condition, Quantity, Reading};
use mission::story::{Deed, Event, Fires, Happening, Step};
use mission::talk::Question;
use mission::words::{Alarm, Alert, Relation};
use mission::{Drawn, Mission, Name, Played};

use super::{End, Happened, Noted, Round, Run, State, Task, World};

#[cfg(test)]
mod tests;

/// The most states of one way to draw a mission. One that has more is not searched to its end.
pub const MOST_STATES: usize = 60_000;

/// What the search found of a mission.
#[derive(Debug)]
pub struct Report {
    /// Of each way to draw it at each level that it offers.
    pub ways: Vec<Way>,
    /// The rules that fire on no way through the mission, by stage and line.
    pub unfired: BTreeSet<(Name, u32)>,
}

/// What the search found of the mission drawn one way at one level.
#[derive(Debug)]
pub struct Way {
    pub level: Name,
    /// The option of each variant.
    pub options: BTreeMap<Name, Name>,
    pub states: usize,
    /// It stopped at [`MOST_STATES`], so a place with no way to a win may have been missed.
    pub cut_short: bool,
    /// The stages that some way reaches.
    pub stages: BTreeSet<Name>,
    pub shut: Option<Shut>,
}

/// How a mission is shut.
#[derive(Debug, PartialEq)]
pub enum Shut {
    /// No way ends in a win.
    NoWin,
    /// These moves, from the start, come to a place from which no win can be reached any more.
    DeadEnd(Vec<Move>),
}

/// Something that the world does, as the search tries it.
#[derive(Clone, Debug, PartialEq)]
pub enum Move {
    Comes(Happening),
    RunsOut(Name),
    /// Time passes: a rule that waits for a condition looks.
    Passes,
    /// The story has not moved for so long.
    StandsStill(Duration),
    Picks { talk: Name, pick: Pick },
}

/// What can come of an open talk.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Asks(Name),
    Starts(Name),
    Leaves,
    /// It is cut before its end: its speaker is gone, or the players walk away.
    Cut,
}

/// The mission searched: every way to draw it, at every level that it offers.
pub fn search(mission: &Mission) -> Report {
    let players = u8::try_from(mission.head.humans.most).unwrap_or(u8::MAX);
    let mut ways = Vec::new();
    let mut fired = BTreeSet::new();
    for level in &mission.head.difficulties {
        for options in every_draw(mission) {
            let of_match = mission.clone().for_match(level, players).expect("a level that it offers");
            let drawn = of_match.drawn(&options).expect("an option of each variant");
            ways.push(searched(Arc::new(drawn), level.clone(), options, &mut fired));
        }
    }
    let rules = mission.stages.iter().flat_map(|(stage, of)| of.rules.iter().map(move |rule| (stage.clone(), rule.line)));
    let unfired = rules.filter(|rule| !fired.contains(rule)).collect();
    Report { ways, unfired }
}

/// Every choice of an option of each variant.
fn every_draw(mission: &Mission) -> Vec<BTreeMap<Name, Name>> {
    mission.head.variants.iter().fold(vec![BTreeMap::new()], |draws, variant| {
        let with = |draw: &BTreeMap<Name, Name>| {
            let options = variant.options.iter();
            let each = options.map(|option| {
                let mut draw = draw.clone();
                draw.insert(variant.name.clone(), option.name.clone());
                draw
            });
            each.collect::<Vec<_>>()
        };
        draws.iter().flat_map(with).collect()
    })
}

/// A place the search can be at.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Going(Going),
    Won,
    Lost,
}

/// What a story that is still going remembers, without its times.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Going {
    stage: Name,
    facts: BTreeMap<Name, i64>,
    tasks: BTreeMap<Name, u8>,
    /// The clocks that run.
    clocks: BTreeSet<Name>,
    /// The rules of the stage that have fired and fire no more.
    fired: BTreeSet<usize>,
    asked: BTreeSet<Name>,
    talked: BTreeSet<Name>,
    /// The talk that is open, and the stage it was opened in.
    open: Option<(Name, Name)>,
}

const TASKS: [Task; 4] = [Task::Hidden, Task::Open, Task::Done, Task::Failed];

/// The search of one way to draw a mission.
struct Search {
    mission: Arc<Drawn>,
    /// Every rule that has fired, on any way.
    fired: BTreeSet<(Name, u32)>,
    stages: BTreeSet<Name>,
}

fn searched(mission: Arc<Drawn>, level: Name, options: BTreeMap<Name, Name>, fired: &mut BTreeSet<(Name, u32)>) -> Way {
    let values = Values::of(&mission);
    let mut search = Search { mission, fired: BTreeSet::new(), stages: BTreeSet::new() };
    let mut places: Vec<(Place, Option<(usize, Move)>)> = Vec::new();
    let mut number: BTreeMap<Place, usize> = BTreeMap::new();
    let mut next: Vec<Vec<usize>> = Vec::new();
    let mut cut_short = false;
    for start in search.starts(&values) {
        if !number.contains_key(&start) {
            number.insert(start.clone(), places.len());
            places.push((start, None));
        }
    }
    let mut at = 0;
    while at < places.len() {
        let mut leads = Vec::new();
        if let Place::Going(going) = places[at].0.clone() {
            if places.len() >= MOST_STATES {
                cut_short = true;
                break;
            }
            for one in search.moves(&going) {
                for place in search.after(&going, &one, &values) {
                    let known = number.get(&place).copied();
                    let place = known.unwrap_or_else(|| {
                        number.insert(place.clone(), places.len());
                        places.push((place, Some((at, one.clone()))));
                        places.len() - 1
                    });
                    leads.push(place);
                }
            }
        }
        next.push(leads);
        at += 1;
    }
    let shut = shut(&places, &next);
    fired.extend(search.fired);
    Way { level, options, states: places.len(), cut_short, stages: search.stages, shut }
}

/// Whether a win can be reached from every place. Of the places that were not gone on from, nothing is known.
fn shut(places: &[(Place, Option<(usize, Move)>)], next: &[Vec<usize>]) -> Option<Shut> {
    let mut before = vec![Vec::new(); places.len()];
    for (from, leads) in next.iter().enumerate() {
        for &to in leads {
            before[to].push(from);
        }
    }
    let mut can_win: Vec<bool> = places.iter().map(|(place, _)| *place == Place::Won).collect();
    can_win.iter_mut().skip(next.len()).for_each(|unknown| *unknown = true);
    let mut to_tell: VecDeque<usize> = (0..places.len()).filter(|&place| can_win[place]).collect();
    while let Some(place) = to_tell.pop_front() {
        for &from in &before[place] {
            if !can_win[from] {
                can_win[from] = true;
                to_tell.push_back(from);
            }
        }
    }
    let is_won = places.iter().any(|(place, _)| *place == Place::Won);
    let whole = next.len() == places.len();
    if !is_won && whole {
        return Some(Shut::NoWin);
    }
    // The places are in the order of the moves that lead to them, so the first one is reached by the fewest.
    let dead = (0..next.len()).find(|&place| !can_win[place] && places[place].0 != Place::Lost)?;
    let mut moves = Vec::new();
    let mut at = dead;
    while let Some((from, one)) = &places[at].1 {
        moves.push(one.clone());
        at = *from;
    }
    moves.reverse();
    Some(Shut::DeadEnd(moves))
}

/// The story as one move takes it on.
struct Playing<'a> {
    run: Run,
    world: &'a Free<'a>,
    open: Option<(Name, Name)>,
    deeds: VecDeque<Deed>,
    fired: &'a mut BTreeSet<(Name, u32)>,
    stages: &'a mut BTreeSet<Name>,
}

/// More talks opened and closed by one move than this is a mistake of the mission.
const MOST_DEEDS: usize = 64;

impl Playing<'_> {
    fn absorb(&mut self, round: Round) {
        for note in round.noted {
            match note.what {
                Noted::Fired { stage, line, .. } => {
                    self.fired.insert((stage, line));
                }
                Noted::Stage(stage) => {
                    self.stages.insert(stage);
                }
                _ => {}
            }
        }
        self.deeds.extend(round.deeds);
    }

    /// What the story had a talk do, and what a stage's end does to the open one.
    fn settle(&mut self) {
        for _ in 0..MOST_DEEDS {
            let state = self.run.state();
            let is_over = |(_, stage): &(Name, Name)| state.stage != *stage || state.end.is_some();
            if self.open.as_ref().is_some_and(is_over) {
                self.close();
                continue;
            }
            let Some(deed) = self.deeds.pop_front() else {
                return;
            };
            if let Deed::Talk(talk) = deed {
                self.opens(talk);
            }
        }
        self.deeds.clear();
    }

    fn opens(&mut self, talk: Name) {
        if self.open.as_ref().is_some_and(|(open, _)| *open == talk) || self.run.state().end.is_some() {
            return;
        }
        self.cut();
        let mission = self.run.shared_mission();
        self.open = Some((talk.clone(), self.run.state().stage.clone()));
        self.take(&mission.talks[&talk].greet);
    }

    fn take(&mut self, steps: &[Step]) {
        let round = self.run.take(steps, Duration::ZERO, self.world);
        self.absorb(round);
    }

    /// The talk is held to its end: the story hears of it.
    fn close(&mut self) {
        let Some((talk, _)) = self.open.take() else {
            return;
        };
        self.run.talk_ends(&talk);
        self.world.talked.borrow_mut().insert(talk.clone());
        let done = Happened { at: Duration::ZERO, what: Happening::Done(Played::Talk(talk)) };
        let round = self.run.round(Duration::ZERO, vec![done], self.world);
        self.absorb(round);
    }

    fn cut(&mut self) {
        if let Some((talk, _)) = self.open.take() {
            let mission = self.run.shared_mission();
            self.take(&mission.talks[&talk].cleanup);
        }
    }

    /// The pick of the open talk; false: it cannot be picked.
    fn picks(&mut self, pick: &Pick) -> bool {
        let Some((talk, _)) = self.open.clone() else {
            return false;
        };
        let mission = self.run.shared_mission();
        let talk = &mission.talks[&talk];
        match pick {
            Pick::Asks(question) => {
                let topic = talk.questions.iter().find_map(|one| match one {
                    Question::Topic(topic) if topic.name == *question => Some(topic),
                    Question::Topic(_) | Question::Job(_) => None,
                });
                let Some(topic) = topic else {
                    return false;
                };
                if topic.only_if.as_ref().is_some_and(|only_if| !self.run.holds(only_if, self.world)) {
                    return false;
                }
                self.run.ask(question);
                self.take(&topic.ask.steps);
            }
            Pick::Starts(job) => {
                let start = talk.questions.iter().find_map(|one| match one {
                    Question::Job(of) if of.name == *job => Some(&of.start),
                    Question::Topic(_) | Question::Job(_) => None,
                });
                let Some(start) = start else {
                    return false;
                };
                self.take(&start.steps);
                self.close();
            }
            Pick::Leaves => {
                self.take(&talk.leave.steps);
                self.close();
            }
            Pick::Cut => self.cut(),
        }
        true
    }
}

impl Search {
    /// Every place the story can be at once it has begun.
    fn starts(&mut self, values: &Values) -> Vec<Place> {
        let mut places = BTreeSet::new();
        let odometer = RefCell::new(Odometer::default());
        loop {
            let world = Free::new(values, &odometer, BTreeSet::new());
            let (run, round) = Run::begin(self.mission.clone(), &world).expect("a compiled mission has a stage");
            let mut playing = self.playing(run, None, &world);
            playing.absorb(round);
            playing.settle();
            places.insert(place_of(&playing));
            if !odometer.borrow_mut().turn() {
                return places.into_iter().collect();
            }
        }
    }

    /// The places that this move leads to from here, one for each way the world can answer while it is made.
    fn after(&mut self, going: &Going, one: &Move, values: &Values) -> Vec<Place> {
        let mut places = BTreeSet::new();
        let odometer = RefCell::new(Odometer::default());
        loop {
            let world = Free::new(values, &odometer, going.talked.clone());
            let (state, now) = restored(going, one);
            let run = Run { mission: self.mission.clone(), state };
            let mut playing = self.playing(run, going.open.clone(), &world);
            let comes = |what: Happening| vec![Happened { at: now, what }];
            let is_made = match one {
                Move::Comes(what) => {
                    let round = playing.run.round(now, comes(what.clone()), &world);
                    playing.absorb(round);
                    true
                }
                Move::RunsOut(_) | Move::Passes | Move::StandsStill(_) => {
                    let round = playing.run.round(now, Vec::new(), &world);
                    playing.absorb(round);
                    true
                }
                Move::Picks { pick, .. } => playing.picks(pick),
            };
            if is_made {
                playing.settle();
                places.insert(place_of(&playing));
            }
            if !odometer.borrow_mut().turn() {
                return places.into_iter().collect();
            }
        }
    }

    fn playing<'a>(&'a mut self, run: Run, open: Option<(Name, Name)>, world: &'a Free<'a>) -> Playing<'a> {
        self.stages.insert(run.state().stage.clone());
        Playing { run, world, open, deeds: VecDeque::new(), fired: &mut self.fired, stages: &mut self.stages }
    }

    /// What the world can do here.
    fn moves(&self, going: &Going) -> Vec<Move> {
        let rules = &self.mission.stages[&going.stage].rules;
        let mut moves = vec![Move::Passes];
        for (place, rule) in rules.iter().enumerate() {
            if going.fired.contains(&place) {
                continue;
            }
            let one = match &rule.on {
                // A talk's end comes with its last pick.
                Event::Happening(Happening::Done(Played::Talk(_))) => continue,
                Event::Happening(happening) => Move::Comes(happening.clone()),
                Event::Timer(clock) if going.clocks.contains(clock) => Move::RunsOut(clock.clone()),
                Event::NoProgress(apart) if apart.duration() < self.mission.head.time_limit.duration() => {
                    Move::StandsStill(apart.duration())
                }
                Event::Entered | Event::When(_) | Event::Timer(_) | Event::NoProgress(_) => continue,
            };
            if !moves.contains(&one) {
                moves.push(one);
            }
        }
        if let Some((talk, _)) = &going.open {
            let picks = self.mission.talks[talk].questions.iter().map(|question| match question {
                Question::Topic(topic) => Pick::Asks(topic.name.clone()),
                Question::Job(job) => Pick::Starts(job.name.clone()),
            });
            let picks = picks.chain([Pick::Leaves, Pick::Cut]);
            moves.extend(picks.map(|pick| Move::Picks { talk: talk.clone(), pick }));
        }
        moves
    }
}

/// The story as it is at a place, ready for a move, and the time of the move. Every clock that runs has far to go, but
/// the one that runs out now; the story has not stood still, unless the move says for how long.
fn restored(going: &Going, one: &Move) -> (State, Duration) {
    let now = match one {
        Move::StandsStill(apart) => *apart,
        _ => Duration::ZERO,
    };
    let runs_out = |clock: &Name| matches!(one, Move::RunsOut(out) if out == clock);
    let clocks = going.clocks.iter();
    let clocks = clocks.map(|clock| (clock.clone(), if runs_out(clock) { Duration::ZERO } else { Duration::MAX }));
    let tasks = going.tasks.iter();
    let state = State {
        time: Duration::ZERO,
        stage: going.stage.clone(),
        facts: going.facts.clone(),
        tasks: tasks.map(|(task, is)| (task.clone(), TASKS[usize::from(*is)])).collect(),
        end: None,
        clocks: clocks.collect(),
        moved: Duration::ZERO,
        fired: going.fired.iter().map(|&place| (place, Duration::ZERO)).collect(),
        held: BTreeSet::new(),
        asked: going.asked.iter().map(|question| (question.clone(), 1)).collect(),
        talked: going.talked.clone(),
    };
    (state, now)
}

/// Where a move has taken the story.
fn place_of(playing: &Playing) -> Place {
    let state = playing.run.state();
    match &state.end {
        Some(End::Won) => return Place::Won,
        Some(End::Lost(_)) => return Place::Lost,
        None => {}
    }
    let rules = &playing.run.mission().stages[&state.stage].rules;
    let fired = state.fired.keys().copied();
    let fired = fired.filter(|&place| !matches!(rules[place].fires, Fires::Again(_))).collect();
    let tasks = state.tasks.iter();
    let tasks = tasks.map(|(task, is)| (task.clone(), TASKS.iter().position(|one| one == is).expect("a task's state") as u8));
    Place::Going(Going {
        stage: state.stage.clone(),
        facts: state.facts.clone(),
        tasks: tasks.collect(),
        clocks: state.clocks.keys().cloned().collect(),
        fired,
        asked: state.asked.keys().cloned().collect(),
        talked: state.talked.clone(),
        open: playing.open.clone(),
    })
}

/// The choices of one playing of a move, turned like an odometer until every way the world can answer has been played.
#[derive(Default)]
struct Odometer {
    /// Each choice made, and of how many.
    picks: Vec<(usize, usize)>,
    at: usize,
}

impl Odometer {
    fn pick(&mut self, of: usize) -> usize {
        if self.at == self.picks.len() {
            self.picks.push((0, of));
        }
        self.at += 1;
        self.picks[self.at - 1].0
    }

    /// On to the next way; false: every one has been.
    fn turn(&mut self) -> bool {
        self.picks.truncate(self.at);
        self.at = 0;
        while let Some((picked, of)) = self.picks.pop() {
            if picked + 1 < of {
                self.picks.push((picked + 1, of));
                return true;
            }
        }
        false
    }
}

/// What a condition of the mission can ask of the match, and which answers can make a difference.
struct Values {
    numbers: Vec<(Reading, Vec<f64>)>,
    answers: Vec<(Name, Name)>,
}

impl Values {
    fn of(mission: &Mission) -> Values {
        let mut values = Values { numbers: Vec::new(), answers: Vec::new() };
        let rules = mission.stages.values().flat_map(|stage| &stage.rules);
        for rule in rules {
            if let Event::When(condition) = &rule.on {
                values.ask(condition);
            }
            if let Some(condition) = &rule.only_if {
                values.ask(condition);
            }
        }
        let questions = mission.talks.values().flat_map(|talk| &talk.questions);
        for question in questions {
            if let Question::Topic(topic) = question
                && let Some(condition) = &topic.only_if
            {
                values.ask(condition);
            }
        }
        values
    }

    fn ask(&mut self, condition: &Condition) {
        match condition {
            Condition::All(parts) | Condition::Any(parts) => parts.iter().for_each(|part| self.ask(part)),
            Condition::Not(part) => self.ask(part),
            Condition::Numbers { left, right, .. } => {
                for (one, other) in [(left, right), (right, left)] {
                    if let Quantity::Reading(reading) = one {
                        // Each side of every number it is held against: below it, at it and above it.
                        match other {
                            Quantity::Number(number) => self.may_be(reading, &[number - 1.0, *number, number + 1.0]),
                            _ => self.may_be(reading, &[0.0, 1.0, 2.0, 3.0]),
                        }
                    }
                }
            }
            Condition::Answered { question, answer: Some(answer) } => {
                self.answers.push((question.clone(), answer.clone()));
            }
            Condition::Alert { .. }
            | Condition::Alarm { .. }
            | Condition::Relation { .. }
            | Condition::Drawn { .. }
            | Condition::Answered { answer: None, .. }
            | Condition::Difficulty(_) => {}
        }
    }

    fn may_be(&mut self, reading: &Reading, more: &[f64]) {
        let place = self.numbers.iter().position(|(one, _)| one == reading);
        let place = place.unwrap_or_else(|| {
            self.numbers.push((reading.clone(), vec![0.0, 1.0]));
            self.numbers.len() - 1
        });
        let values = &mut self.numbers[place].1;
        for value in more {
            if *value >= 0.0 && !values.contains(value) {
                values.push(*value);
            }
        }
    }
}

/// What was asked of the free world in one playing of a move, so that it answers the same each time.
#[derive(PartialEq)]
enum Asked {
    Number(Reading),
    Alert(Name),
    Alarm(Name),
    Answer(Name),
    So(Happening),
}

/// A world in which everything may be.
struct Free<'a> {
    values: &'a Values,
    odometer: &'a RefCell<Odometer>,
    said: RefCell<Vec<(Asked, usize)>>,
    /// The talks held to their end: that they are done is so for good.
    talked: RefCell<BTreeSet<Name>>,
}

impl<'a> Free<'a> {
    fn new(values: &'a Values, odometer: &'a RefCell<Odometer>, talked: BTreeSet<Name>) -> Free<'a> {
        Free { values, odometer, said: RefCell::default(), talked: RefCell::new(talked) }
    }

    fn one_of(&self, asked: Asked, of: usize) -> usize {
        if let Some((_, picked)) = self.said.borrow().iter().find(|(one, _)| *one == asked) {
            return *picked;
        }
        let picked = self.odometer.borrow_mut().pick(of);
        self.said.borrow_mut().push((asked, picked));
        picked
    }
}

impl World for Free<'_> {
    fn number(&self, reading: &Reading) -> f64 {
        let values = self.values.numbers.iter().find(|(one, _)| one == reading);
        let values = values.map_or(&[0.0, 1.0][..], |(_, values)| values);
        values[self.one_of(Asked::Number(reading.clone()), values.len())]
    }

    fn alert(&self, group: &Name) -> Alert {
        const ALL: [Alert; 6] =
            [Alert::Calm, Alert::Wary, Alert::Suspicious, Alert::Looking, Alert::Searching, Alert::Fighting];
        ALL[self.one_of(Asked::Alert(group.clone()), ALL.len())]
    }

    fn alarm(&self, group: &Name) -> Alarm {
        const ALL: [Alarm; 3] = [Alarm::Calm, Alarm::Wary, Alarm::Fighting];
        ALL[self.one_of(Asked::Alarm(group.clone()), ALL.len())]
    }

    // No step that a compiled mission holds changes how two sides stand.
    fn relation(&self, _: &[Name; 2]) -> Relation {
        Relation::Neutral
    }

    fn answer(&self, question: &Name) -> Option<Name> {
        let answers = self.values.answers.iter().filter(|(of, _)| of == question);
        let answers: Vec<&Name> = answers.map(|(_, answer)| answer).collect();
        let picked = self.one_of(Asked::Answer(question.clone()), answers.len() + 1);
        picked.checked_sub(1).map(|place| answers[place].clone())
    }

    fn is_so(&self, happening: &Happening) -> bool {
        match happening {
            Happening::Done(Played::Talk(talk)) => self.talked.borrow().contains(talk),
            _ => self.one_of(Asked::So(happening.clone()), 2) == 1,
        }
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Move::Comes(what) => write!(f, "{}", Told(what)),
            Move::RunsOut(clock) => write!(f, "the clock '{clock}' runs out"),
            Move::Passes => f.write_str("time passes"),
            Move::StandsStill(apart) => write!(f, "nothing moves for {} s", apart.as_secs_f64()),
            Move::Picks { talk, pick } => match pick {
                Pick::Asks(question) => write!(f, "in the talk '{talk}' they ask '{question}'"),
                Pick::Starts(job) => write!(f, "in the talk '{talk}' they start '{job}'"),
                Pick::Leaves => write!(f, "they leave the talk '{talk}'"),
                Pick::Cut => write!(f, "the talk '{talk}' is cut"),
            },
        }
    }
}

struct Told<'a>(&'a Happening);

impl fmt::Display for Told<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Happening::Enter(area) => write!(f, "a player comes into '{area}'"),
            Happening::Use { spot, .. } => write!(f, "a player uses {}", Named(spot)),
            Happening::Seen(group) => write!(f, "'{group}' sees a player"),
            Happening::Done(Played::Talk(name) | Played::Scene(name) | Played::Cutscene(name)) => {
                write!(f, "'{name}' ends")
            }
            Happening::Arrived { who, at } => write!(f, "'{who}' arrives at '{at}'"),
        }
    }
}

struct Named<'a>(&'a mission::Spot);

impl fmt::Display for Named<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (mission::Spot::Point(name)
        | mission::Spot::Character(name)
        | mission::Spot::Crate(name)
        | mission::Spot::Thing(name)) = self.0;
        write!(f, "'{name}'")
    }
}
