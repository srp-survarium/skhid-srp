//! One move of the search: the story taken to a place, moved on by its own engine, and looked at where it has come.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mission::story::{Deed, Event, Fires, Happening, Order, Step};
use mission::talk::Question;
use mission::{Company, Drawn, Name, Played, Spot, Who};

use super::matters::{Matters, caps, changes_the_story, only_shows_the_shown};
use super::carry::{Carrying, Early};
use super::men::{Gone, Men, man_of};
use super::reads::{Memory, Remembered};
use super::world::{Free, Odometer, Values};
use super::{Move, Pick};
use super::super::departure::Departure;
use super::super::live::{self, Clock, ClockTime, Layer, RuleAt};
use super::super::{End, Happened, Noted, Round, Run, State, Task};

/// A place the search can be at.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Place {
    Going(Going),
    Won,
    Lost,
}

/// What a story that is still going remembers, without its times, and who of its characters is not there.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Going {
    pub stage: Name,
    /// The side tracks that are switched on, in the order in which they were.
    tracks: Vec<Name>,
    facts: BTreeMap<Name, i64>,
    pub tasks: BTreeMap<Name, Task>,
    /// What each target has left.
    lives: BTreeMap<Name, u8>,
    cut_radios: BTreeSet<Name>,
    /// The clocks that run, and whose each is.
    clocks: BTreeMap<Name, Layer>,
    /// The live rules that have fired, fire no more, and are missed: whose steps change the story.
    fired: BTreeSet<RuleAt>,
    /// The story has ended the fight.
    fight_over: bool,
    /// Of the questions and the talks, those of which something asks.
    asked: BTreeSet<Name>,
    talked: BTreeSet<Name>,
    /// The scenes that were played: a move takes each to its end.
    over: BTreeSet<Played>,
    /// What each asked choice was answered with.
    answers: BTreeMap<Name, Name>,
    /// Of what the squad has found, that of which something asks.
    found: BTreeSet<Name>,
    /// The levers that are thrown.
    thrown: BTreeSet<Name>,
    /// The talk that is open, and the stage it was opened in.
    open: Option<(Name, Name)>,
    dead: BTreeSet<Name>,
    /// Those the story has not brought yet.
    unbrought: BTreeSet<Name>,
    /// By group, the encounter that it fights by, where a call for help of it changes the story.
    plans: BTreeMap<Name, Name>,
    /// Those of these calls that were made, by encounter and task.
    called: BTreeSet<(Name, Name)>,
    carrying: Carrying,
}

impl Going {
    /// A place of nothing but its stage and these facts.
    #[cfg(test)]
    pub(super) fn with_facts(stage: Name, facts: BTreeMap<Name, i64>) -> Going {
        let (tracks, tasks, lives, clocks, fired, answers) = Default::default();
        let (cut_radios, asked, talked, over, found, thrown) = Default::default();
        let (dead, unbrought) = Default::default();
        let (plans, called) = Default::default();
        let carrying = Default::default();
        let (fight_over, open) = (false, None);
        Going {
            stage, tracks, facts, tasks, lives, cut_radios, clocks, fired, fight_over, asked, talked, over, answers, found,
            thrown, open, dead, unbrought, plans, called, carrying,
        }
    }

    /// Each thing that is remembered here, by what it is called, and how it is. What stands as at the start is left out.
    pub(super) fn remembers(&self) -> Vec<(String, String)> {
        let mut all = vec![("the stage".to_owned(), self.stage.to_string())];
        all.extend(self.tracks.iter().map(|track| (format!("track '{track}'"), "on".to_owned())));
        all.extend(self.facts.iter().map(|(fact, value)| (format!("fact '{fact}'"), value.to_string())));
        all.extend(self.tasks.iter().map(|(task, is)| (format!("task '{task}'"), format!("{is:?}"))));
        all.extend(self.lives.iter().map(|(target, left)| (format!("the lives of '{target}'"), left.to_string())));
        all.extend(self.clocks.keys().map(|clock| (format!("clock '{clock}'"), "runs".to_owned())));
        all.extend(self.answers.iter().map(|(question, answer)| (format!("the answer to '{question}'"), answer.to_string())));
        let open = self.open.iter().map(|(talk, _)| (format!("the open talk '{talk}'"), "open".to_owned()));
        all.extend(open);
        let rules = self.fired.iter().map(|rule| (format!("a rule fired ({:?} {})", rule.layer, rule.place + 1), self.stage.to_string()));
        all.extend(rules);
        let so = |what: String| (what, "so".to_owned());
        all.extend(self.cut_radios.iter().map(|site| so(format!("the radio of '{site}' is cut"))));
        all.extend(self.fight_over.then(|| so("the fight is over".to_owned())));
        all.extend(self.asked.iter().map(|question| so(format!("'{question}' was asked"))));
        all.extend(self.talked.iter().map(|talk| so(format!("talk '{talk}' was held"))));
        all.extend(self.over.iter().map(|what| so(format!("{what:?} was played"))));
        all.extend(self.found.iter().map(|find| so(format!("'{find}' is found"))));
        all.extend(self.thrown.iter().map(|levers| so(format!("'{levers}' are thrown"))));
        all.extend(self.dead.iter().map(|man| so(format!("'{man}' is dead"))));
        all.extend(self.unbrought.iter().map(|man| so(format!("'{man}' is not there"))));
        all.extend(self.carrying.remembers());
        all.extend(self.plans.iter().map(|(group, plan)| (format!("the plan of '{group}'"), plan.to_string())));
        all.extend(self.called.iter().map(|(plan, _)| so(format!("'{plan}' has called for help"))));
        all
    }
}

/// What the moves have come across, on any way.
#[derive(Default)]
pub(super) struct Come {
    /// Every rule that has fired, by stage and line.
    pub fired: BTreeSet<(Name, u32)>,
    pub stages: BTreeSet<Name>,
    pub early: BTreeSet<Early>,
}

/// The search of one way to draw a mission, with so many players.
pub(super) struct Search {
    mission: Arc<Drawn>,
    players: u8,
    values: Values,
    men: Arc<Men>,
    matters: Arc<Matters>,
    /// By fact, the value from which on every one answers alike.
    caps: BTreeMap<Name, i64>,
    memory: Memory,
    /// The rules that have nothing more to tell: they change nothing, and it has been seen that they can fire.
    silenced: BTreeSet<(Name, u32)>,
    /// Of [`Come::fired`], how many there were when it was last looked at.
    looked_at: usize,
    pub found: Come,
}

impl Search {
    pub fn new(mission: Arc<Drawn>, players: u8) -> Search {
        let values = Values::of(&mission, players);
        let men = Arc::new(Men::of(&mission, values.readings()));
        let matters = Arc::new(Matters::of(&mission));
        let memory = Memory::new(mission.clone(), men.clone(), matters.clone());
        let caps = caps(&mission);
        let (silenced, looked_at, found) = (BTreeSet::new(), 0, Come::default());
        Search { mission, players, values, men, matters, caps, memory, silenced, looked_at, found }
    }

    /// A rule that changes nothing is in the story only to see whether it can fire. Once it has, what it waits for and
    /// asks would only be answered in every way, to the same end, and be remembered for nothing.
    fn silence_the_idle(&mut self) {
        if self.found.fired.len() == self.looked_at {
            return;
        }
        self.looked_at = self.found.fired.len();
        let idle = self.mission.every_rule().filter(|(within, rule)| {
            let rule_at = ((*within).clone(), rule.line);
            self.found.fired.contains(&rule_at) && !self.silenced.contains(&rule_at) && !changes_the_story(&rule.steps, &self.matters)
        });
        let idle: BTreeSet<(Name, u32)> = idle.map(|(within, rule)| (within.clone(), rule.line)).collect();
        if idle.is_empty() {
            return;
        }
        Arc::make_mut(&mut self.mission).silence(&idle);
        self.silenced.extend(idle);
        self.memory.renew(self.mission.clone());
    }

    pub fn mission(&self) -> &Drawn {
        &self.mission
    }

    /// Every place the story can be at once it has begun.
    pub fn starts(&mut self) -> Vec<Place> {
        let mut places = BTreeSet::new();
        let odometer = RefCell::new(Odometer::default());
        let dead = BTreeSet::new();
        loop {
            let gone = Gone { dead: &dead, unbrought: &self.men.unbrought };
            let carrying = Carrying::default();
            let world = Free::new(&self.values, &self.men, gone, &carrying, self.players, &odometer);
            let (run, round) = Run::begin(self.mission.clone(), &world).expect("a compiled mission has a stage");
            let mut playing = Playing::new(run, None, carrying.clone(), &self.matters, &world, &mut self.found);
            playing.absorb(round);
            playing.settle();
            let state = playing.run.state();
            let remembered = self.memory.with(&state.stage, &state.tracks);
            places.insert(playing.place(&remembered, &self.men, &self.caps));
            if !odometer.borrow_mut().turn() {
                return places.into_iter().collect();
            }
        }
    }

    /// The places that this move leads to from here, one for each way the world can answer while it is made.
    pub fn after(&mut self, going: &Going, one: &Move) -> Vec<Place> {
        let mut places = BTreeSet::new();
        let odometer = RefCell::new(Odometer::default());
        let mut dead = going.dead.clone();
        if let Move::Dies(name) = one {
            dead.insert(name.clone());
        }
        loop {
            let gone = Gone { dead: &dead, unbrought: &going.unbrought };
            // What is given is given before the story hears of it.
            let mut carrying = going.carrying.clone();
            if let Move::Comes(Happening::Delivered { thing, .. }) = one {
                carrying.give(thing);
            }
            let world = Free::new(&self.values, &self.men, gone, &carrying, self.players, &odometer);
            let (state, now) = restored(going, one);
            let run = Run::resumed(self.mission.clone(), state);
            let mut playing = Playing::new(run, going.open.clone(), carrying.clone(), &self.matters, &world, &mut self.found);
            let is_made = match one {
                Move::Comes(what) => {
                    let came = vec![Happened { at: now, what: what.clone() }];
                    let round = playing.run.round(now, came, &world);
                    playing.absorb(round);
                    true
                }
                Move::Dies(name) => {
                    let what = Happening::Killed(Who::Character(name.clone()));
                    let round = playing.run.round(now, vec![Happened { at: now, what }], &world);
                    playing.absorb(round);
                    true
                }
                Move::RunsOut(_) | Move::Passes | Move::StandsStill(_) => {
                    let round = playing.run.round(now, Vec::new(), &world);
                    playing.absorb(round);
                    true
                }
                Move::Picks { pick, .. } => playing.picks(pick),
                Move::Calls(group) => {
                    let may = playing.run.may_call(group, &world);
                    if may {
                        let round = playing.run.help_called(group, now, &world);
                        playing.absorb(round);
                    }
                    may
                }
            };
            if is_made {
                playing.settle();
                let state = playing.run.state();
                let remembered = self.memory.with(&state.stage, &state.tracks);
                places.insert(playing.place(&remembered, &self.men, &self.caps));
            }
            if !odometer.borrow_mut().turn() {
                return places.into_iter().collect();
            }
        }
    }

    /// What can happen to the targets here: each that still stands and that something asks about may be damaged, and
    /// mended if it can be. Harm that nothing asks about changes nothing.
    fn on_targets<'a>(&'a self, going: &'a Going, remembered: Rc<Remembered>) -> impl Iterator<Item = Move> + 'a {
        let standing = going.lives.iter().filter(move |(name, left)| **left > 0 && remembered.target(name));
        standing.flat_map(|(name, &left)| {
            let target = &self.mission.targets[name];
            let is_mended = target.mend.is_some() && left < target.lives;
            let mended = is_mended.then(|| Happening::Mended(name.clone()));
            [Some(Happening::Damaged(name.clone())), mended].into_iter().flatten().map(Move::Comes)
        })
    }

    /// What the world can do here.
    pub fn moves(&mut self, going: &Going) -> Vec<Move> {
        self.silence_the_idle();
        let remembered = self.memory.with(&going.stage, &going.tracks);
        let gone = Gone { dead: &going.dead, unbrought: &going.unbrought };
        let mortal = self.men.mortal.iter().filter(|name| !gone.has(name) && remembered.man(name));
        let mortal = mortal.filter(|name| !self.men.has_a_stand_in(name, gone));
        let mut moves = vec![Move::Passes];
        moves.extend(mortal.map(|name| Move::Dies(name.clone())));
        moves.extend(self.on_targets(going, remembered.clone()));
        let unfound = self.mission.finds.iter().filter(|(name, _)| !going.found.contains(*name));
        // A search that nothing asks about changes nothing: it is as time that passes.
        let unfound = unfound.filter(|(name, _)| remembered.stash(name));
        moves.extend(unfound.map(|(name, find)| {
            Move::Comes(Happening::Use { spot: Spot::Thing(name.clone()), hold: Some(find.seconds) })
        }));
        let unthrown = self.mission.levers.iter().filter(|(name, _)| !going.thrown.contains(*name));
        // One player who stands alone throws any of them, so every number of players can.
        moves.extend(unthrown.map(|(name, levers)| {
            let at = levers.at[0].clone();
            Move::Comes(Happening::Pulled { levers: name.clone(), at, by: 0, standing: 1 })
        }));
        // A plan's man may call for help whenever its own condition lets him, which is asked as the move is made.
        let may_call = going.plans.iter().filter(|(_, plan)| {
            let mut tasks = self.mission.encounters[*plan].tasks.iter();
            tasks.any(|task| matches!(task.order, Order::CallHelp { .. }) && !going.called.contains(&((*plan).clone(), task.name.clone())))
        });
        moves.extend(may_call.map(|(group, _)| Move::Calls(group.clone())));
        for live in live::rules(&self.mission, &going.stage, &going.tracks) {
            let rule = live.rule;
            if going.fired.contains(&live.at) {
                continue;
            }
            let one = match &rule.on {
                // A talk's end comes with its last pick, and a scene is played to its end as it begins.
                Event::Happening(Happening::Done(Played::Talk(_) | Played::Scene(_))) => continue,
                // A target is damaged and mended whether or not a rule waits for it, and the story destroys it itself.
                Event::Happening(Happening::Damaged(_) | Happening::Mended(_) | Happening::Destroyed(_)) => continue,
                // What is found is found by taking it, above.
                Event::Happening(Happening::Found(_)) => continue,
                // Levers are thrown by pulling them, above.
                Event::Happening(Happening::Thrown(_)) => continue,
                // A character's death is told as he dies.
                Event::Happening(Happening::Killed(Who::Character(_))) => continue,
                // A man who is not there is not used and comes nowhere.
                Event::Happening(happening) if man_of(happening).is_some_and(|name| gone.has(name)) => continue,
                // A thing is given by whoever can give it, below, whether or not a rule waits now: it stays given.
                Event::Happening(Happening::Delivered { .. }) => continue,
                Event::Happening(Happening::Taken { thing, .. } | Happening::Dropped(thing))
                    if !going.carrying.can_be_taken(&self.mission, gone, thing) =>
                {
                    continue;
                }
                Event::Happening(happening) => Move::Comes(happening.clone()),
                Event::Timer(clock) if going.clocks.contains_key(clock) => Move::RunsOut(clock.clone()),
                Event::NoProgress(apart) if apart.duration() < self.mission.head.time_limit.duration() => {
                    Move::StandsStill(apart.duration())
                }
                Event::Entered | Event::When(_) | Event::Timer(_) | Event::NoProgress(_) => continue,
            };
            if !moves.contains(&one) {
                moves.push(one);
            }
        }
        let given = self.matters.carried.iter().filter(|thing| going.carrying.can_be_given(&self.mission, gone, thing));
        moves.extend(given.map(|thing| Move::Comes(Happening::Delivered { thing: thing.clone(), by: None })));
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
    let clocks = clocks.map(|(clock, &of)| {
        let ends = if runs_out(clock) { Duration::ZERO } else { Duration::MAX };
        (clock.clone(), Clock { time: ClockTime::Runs(ends), of })
    });
    let state = State {
        // No condition asks for a pin.
        marks: Vec::new(),
        revealed: BTreeMap::new(),
        time: Duration::ZERO,
        // Nobody is waited for: the squad is ready whenever the story asks.
        departure: Departure::SetOut(Duration::ZERO),
        stage: going.stage.clone(),
        tracks: going.tracks.clone(),
        facts: going.facts.clone(),
        tasks: going.tasks.clone(),
        // Words, which no rule asks.
        why_failed: BTreeMap::new(),
        lives: going.lives.clone(),
        // What fire has taken towards a life: no rule asks.
        hurt: BTreeMap::new(),
        found: going.found.clone(),
        thrown: going.thrown.clone(),
        pulled: BTreeMap::new(),
        // Nothing that the story does goes by how enemies treat a man.
        treats: BTreeMap::new(),
        relations: BTreeMap::new(),
        end: None,
        cut_radios: going.cut_radios.clone(),
        // Seen in the match only: no rule asks.
        effects_on: BTreeSet::new(),
        night_vision: Default::default(),
        goggled: Default::default(),
        pushed_up: Default::default(),
        wearing: Default::default(),
        // Only the plans whose calls for help change the story are kept.
        encounters: going.plans.clone(),
        shaken: BTreeMap::new(),
        called: going.called.clone(),
        sprung: BTreeSet::new(),
        spent: BTreeSet::new(),
        clocks: clocks.collect(),
        moved: Duration::ZERO,
        fired: going.fired.iter().map(|&rule| (rule, Duration::ZERO)).collect(),
        held: BTreeSet::new(),
        // What a fired rule no longer wants a key for is only the panel's to show: no rule asks.
        unlocked: BTreeSet::new(),
        asked: going.asked.clone(),
        talked: going.talked.clone(),
        begun: going.over.clone(),
        over: going.over.clone(),
        parts: BTreeMap::new(),
        answers: going.answers.clone(),
        // A round that goes back to a checkpoint ends the way ([`Playing::sent_back`]).
        restarts_used: 0,
        pardon: Default::default(),
        fight_over: going.fight_over,
        // The search plays no fights: whether a way exists does not hang on how men come.
        pressures: Default::default(),
        // A move's round leaves no track waiting.
        waiting: Vec::new(),
        goes_on: None,
        // A remark takes no step: the story goes the same way with it and without.
        remarked: BTreeMap::new(),
        remarks_held: BTreeSet::new(),
        counted: BTreeMap::new(),
        // Every move ends with none left.
        sequences: Vec::new(),
    };
    (state, now)
}

/// The story as one move takes it on.
struct Playing<'a> {
    run: Run,
    world: &'a Free<'a>,
    open: Option<(Name, Name)>,
    deeds: VecDeque<Deed>,
    unbrought: BTreeSet<Name>,
    carrying: Carrying,
    matters: &'a Matters,
    /// The stage that the story was in when it was last heard of.
    stage: Name,
    /// The squad was sent back to a checkpoint: the way ends here as a lost one does, for it goes on from a place that
    /// the search has been at.
    sent_back: bool,
    found: &'a mut Come,
}

/// More talks opened and closed by one move than this is a mistake of the mission.
const MOST_DEEDS: usize = 64;

impl<'a> Playing<'a> {
    fn new(
        run: Run,
        open: Option<(Name, Name)>,
        carrying: Carrying,
        matters: &'a Matters,
        world: &'a Free<'a>,
        found: &'a mut Come,
    ) -> Playing<'a> {
        found.stages.insert(run.state().stage.clone());
        let stage = run.state().stage.clone();
        let unbrought = world.gone.unbrought.clone();
        Playing { run, world, open, deeds: VecDeque::new(), unbrought, carrying, matters, stage, sent_back: false, found }
    }

    fn absorb(&mut self, round: Round) {
        for note in round.noted {
            match note.what {
                Noted::Fired { within, line, .. } => {
                    self.found.fired.insert((within, line));
                }
                Noted::Stage(stage) => {
                    self.found.early.extend(self.carrying.early(self.run.mission(), &self.stage, &stage));
                    self.stage = stage.clone();
                    self.found.stages.insert(stage);
                }
                _ => {}
            }
        }
        self.sent_back |= round.restart.is_some();
        self.deeds.extend(round.deeds);
    }

    /// What the story had others do, and what a stage's end or its speaker's death does to the open talk.
    fn settle(&mut self) {
        for _ in 0..MOST_DEEDS {
            // The search asks what the story can come to and not when: what sequences would do later is done at once.
            let later = self.run.finish_sequences(self.run.state().time, self.world);
            self.absorb(later);
            if let Some(ask) = self.run.choice().cloned() {
                let answer = self.world.chooses(&ask);
                let chosen = self.run.choose(&ask.question, answer, self.run.state().time, self.world);
                self.absorb(chosen);
                continue;
            }
            let state = self.run.state();
            let is_over = |(_, stage): &(Name, Name)| state.stage != *stage || state.end.is_some();
            if self.open.as_ref().is_some_and(is_over) {
                self.close();
                continue;
            }
            if self.open.as_ref().is_some_and(|(talk, _)| self.lacks_speaker(talk)) {
                self.cut();
                continue;
            }
            let Some(deed) = self.deeds.pop_front() else {
                return;
            };
            match deed {
                Deed::Talk(talk) => self.opens(talk),
                Deed::Bring { who, .. } => {
                    for name in self.world.men.brought(&who) {
                        self.unbrought.remove(name);
                    }
                }
                // Its people are gone for the story: none of them talks or is used from here on.
                Deed::Dismiss(group) => {
                    let group_of = Who::Company(Company::Group(group.clone()));
                    self.carrying.told(&self.run.mission().cast, self.matters, &group_of, None);
                    let gone = Who::Company(Company::Group(group));
                    self.unbrought.extend(self.world.men.brought(&gone).iter().cloned());
                }
                Deed::Order { who, order } => self.carrying.told(&self.run.mission().cast, self.matters, &who, Some(&order)),
                Deed::Release(who) => self.carrying.told(&self.run.mission().cast, self.matters, &who, None),
                Deed::Hint(_) | Deed::Say { .. } | Deed::Sound { .. } | Deed::SoundOff { .. } | Deed::Blast { .. } | Deed::Wave { .. } | Deed::Go { .. } | Deed::EndFight | Deed::Door { .. } | Deed::Teleport { .. } | Deed::Music { .. } | Deed::MusicOff { .. } | Deed::Light { .. } | Deed::NightVision(_) | Deed::Goggles { .. } | Deed::Wear { .. } => {}
                // What a man does with his body and what the camp's men do at rest decide nothing of the story.
                Deed::Gesture { .. } | Deed::Face { .. } | Deed::Act { .. } | Deed::Pose { .. } | Deed::Pair(_) | Deed::Pastime { .. } | Deed::PastimeFree(_) => {}
                // That it is sprung is a move of its own ([`super::told`]).
                Deed::Spring(_) | Deed::Alarm(_) => {}
            }
        }
        self.deeds.clear();
    }

    fn lacks_speaker(&self, talk: &Name) -> bool {
        let speaker = &self.run.mission().talks[talk].with;
        self.world.gone.dead.contains(speaker) || self.unbrought.contains(speaker)
    }

    fn opens(&mut self, talk: Name) {
        if self.open.as_ref().is_some_and(|(open, _)| *open == talk) || self.run.state().end.is_some() {
            return;
        }
        self.cut();
        let mission = self.run.shared_mission();
        // Without its speaker a talk is cut as it opens.
        if self.lacks_speaker(&talk) {
            self.take(&mission.talks[&talk].cleanup);
            return;
        }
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
                    Question::Job(of) if of.name == *job => Some((of.only_if.as_ref(), &of.start)),
                    Question::Topic(_) | Question::Job(_) => None,
                });
                let Some((only_if, start)) = start else {
                    return false;
                };
                if only_if.is_some_and(|only_if| !self.run.holds(only_if, self.world)) {
                    return false;
                }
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

    /// Where the move has taken the story, as far as anything will ever ask.
    fn place(&self, remembered: &Remembered, men: &Men, caps: &BTreeMap<Name, i64>) -> Place {
        let matters = self.matters;
        let state = self.run.state();
        match &state.end {
            Some(End::Won) => return Place::Won,
            Some(End::Lost(_)) => return Place::Lost,
            None if self.sent_back => return Place::Lost,
            None => {}
        }
        let rules = live::rules(self.run.mission(), &state.stage, &state.tracks);
        let spent = rules.filter(|live| !matches!(live.rule.fires, Fires::Again(_)) && changes_the_story(&live.rule.steps, matters));
        let spent = spent.filter(|live| !only_shows_the_shown(&live.rule.steps, &state.tasks, matters));
        let fired = spent.map(|live| live.at).filter(|rule| state.fired.contains_key(rule)).collect();
        Place::Going(Going {
            stage: state.stage.clone(),
            tracks: state.tracks.clone(),
            fight_over: state.fight_over,
            facts: self.facts(remembered, caps),
            tasks: state.tasks.clone(),
            // Lives that nothing asks about are all there, so that no two places differ by them.
            lives: state.lives.iter().map(|(name, &left)| {
                let asked = remembered.target(name);
                (name.clone(), if asked { left } else { self.run.mission().targets[name].lives })
            }).collect(),
            cut_radios: state.cut_radios.iter().filter(|site| remembered.radio(site)).cloned().collect(),
            found: state.found.iter().filter(|find| remembered.stash(find)).cloned().collect(),
            thrown: state.thrown.clone(),
            clocks: state.clocks.iter().map(|(name, clock)| (name.clone(), clock.of)).collect(),
            fired,
            asked: state.asked.iter().filter(|question| remembered.question(question)).cloned().collect(),
            talked: state.talked.iter().filter(|talk| remembered.talk(talk)).cloned().collect(),
            over: state.over.iter().filter(|what| remembered.played(what)).cloned().collect(),
            answers: state.answers.clone(),
            open: self.open.clone(),
            dead: men.as_one_of_the_alike(&self.world.gone.dead.iter().filter(|name| remembered.man(name)).cloned().collect()),
            unbrought: self.unbrought.iter().filter(|name| remembered.man(name)).cloned().collect(),
            plans: state.encounters.iter().filter(|(_, plan)| matters.plans.contains(*plan)).map(|(group, plan)| (group.clone(), plan.clone())).collect(),
            called: state.called.iter().filter(|(plan, _)| matters.plans.contains(plan)).cloned().collect(),
            carrying: self.carrying.clone(),
        })
    }

    /// The facts as they will ever be told apart: one that nothing reads any more stands as it began.
    fn facts(&self, remembered: &Remembered, caps: &BTreeMap<Name, i64>) -> BTreeMap<Name, i64> {
        let began = self.run.mission().head.facts.iter();
        let facts = began.map(|fact| {
            let is = self.run.state().facts[&fact.name];
            let kept = if remembered.fact(&fact.name) { caps.get(&fact.name).map_or(is, |&cap| is.min(cap)) } else { fact.start };
            (fact.name.clone(), kept)
        });
        facts.collect()
    }
}
