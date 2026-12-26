//! The sequences of a story: the steps of a `do`, which run one after another beside the rule that began them, and of
//! which some wait. A sequence belongs to what the rule belongs to, as a clock does, and is cut with it. It is part of the
//! story's state, so that a checkpoint keeps it where it stood.
//!
//! **A choice** is waited for until the players have answered it ([`Run::choice`], [`Run::choose`]): the steps of the
//! answer come next.
//!
//! **Setting out** is waited for until the squad has ([`Run::set_out`]); once it has, a `ready` step waits for nothing.
//!
//! **A line** is waited for as long as it takes to read. The story knows no player's language: what runs the match says
//! how long that is ([`Run::time_lines`]). The steps at a share of a line's time are a sequence of their own, which
//! waits for that share of it.
//!
//! **A short scene's** sequences ([`super::shown`]) run on the scene's own time, for the story's stands while the players
//! are held: [`Run::show_goes_on`].
//!
//! **An act** of a man is waited for to the moment at which it has happened, whatever becomes of him meanwhile.

use std::collections::VecDeque;
use std::time::Duration;

use mission::story::{Ask, AtShare, Deed, Pairing, Partners, Ready, Step};
use mission::words::Audience;
use mission::{Name, Percent, Played, Speaker, Text};

use super::Gathered;
use super::departure::Departure;
use super::live::Layer;
use super::round::{Playing, Round};
use super::shown::Camera;
use super::{Run, World};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sequence {
    pub(super) ahead: VecDeque<Ahead>,
    pub(super) of: Layer,
    pub(super) next: Next,
    /// What it is a part of, if that plays under its own name.
    play: Option<Played>,
    /// Since when it is held: it takes no step while it is.
    held_at: Option<Duration>,
    /// Who said the last line of it, the line, and whether in a low voice.
    last_said: Option<(Speaker, Text, bool)>,
    /// What the players see of the short scene that it shows.
    pub(super) camera: Option<Camera>,
    /// The places of the players who are actors of the short scene that it shows: `player_1` first.
    pub(super) actors: Vec<usize>,
    /// The places of the players who stood far from the scene's mark when it began, and are yet to be put back.
    pub(super) far: Vec<usize>,
    /// When the shot that it is in began, and when that one's time runs out.
    pub(super) shot: (Duration, Duration),
}

/// What a sequence has still to do.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ahead {
    Step(Step),
    /// From here on the players see this of a short scene.
    Camera(Camera),
    /// The shot at this place of the short scene begins: it waits until it is told how long it lasts
    /// ([`Run::time_shots`]).
    Shot(usize),
    /// The shot's time runs out.
    ShotEnd,
    /// Whoever was brought from far off stands again where he stood; what `after` does of him comes behind this.
    PutBack,
}

/// When the next step comes.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Next {
    At(Duration),
    /// When this line, said at this time of the sequence's, has been read: nobody has said yet how long that takes.
    AfterLine(Text, Duration),
    /// When the shot at this place has been told how long it lasts.
    AfterShotTime(usize),
    /// When the short scene can start: somebody holds the post of each of its parts, and the players have gathered for
    /// it, or it has waited for them until `players`. A part that nobody holds is waited for until `parts`.
    Gather { players: Duration, parts: Duration },
    /// When the man has come to the point ([`Run::arrived`]), or at `until` without that, with `on_timeout` first.
    Walk {
        who: Name,
        to: Name,
        until: Duration,
        on_timeout: Vec<Step>,
    },
    /// When the players have answered this.
    AfterChoice(Box<Ask>),
    /// When the squad has set out ([`Run::set_out`]).
    AfterReady(Box<Ready>),
    /// When so much of the time of this line has passed, said at this time of the sequence's.
    InLine(Text, Percent, Duration),
    /// When the players have asked what they wanted of this staged talk ([`Run::ends_asking`]); each question of theirs
    /// comes before it ([`Run::puts_question`]).
    Asking(Name),
    /// When the two of this step have made their motion ([`Run::pair_is_over`]), and at this time at the latest.
    AfterPair(Box<Pairing>, Duration),
}

impl Sequence {
    pub(super) fn new(steps: &[Step], of: Layer, at: Duration) -> Sequence {
        Sequence {
            ahead: steps.iter().cloned().map(Ahead::Step).collect(),
            of,
            next: Next::At(at),
            play: None,
            held_at: None,
            last_said: None,
            camera: None,
            actors: Vec::new(),
            far: Vec::new(),
            shot: (at, at),
        }
    }

    /// Whether it is of a short scene, and so goes by the scene's own time.
    fn is_shown(&self) -> bool {
        matches!(self.play, Some(Played::Cutscene(_)))
    }

    pub(super) fn of_play(self, play: Option<Played>) -> Sequence {
        Sequence { play, ..self }
    }

    pub(super) fn play(&self) -> Option<&Played> {
        self.play.as_ref()
    }

    pub(super) fn hold(&mut self, now: Duration) {
        self.held_at.get_or_insert(now);
    }

    pub(super) fn is_held(&self) -> bool {
        self.held_at.is_some()
    }

    pub(super) fn has_said(&self) -> bool {
        self.last_said.is_some()
    }

    pub(super) fn last_speaker(&self) -> Option<&Speaker> {
        self.last_said.as_ref().map(|(speaker, ..)| speaker)
    }

    /// Goes on from now. With `speaks` whoever was held says `resume`, or without one his last line again, and then what
    /// was to come. A walk goes on instead, with as long to it as was left.
    pub(super) fn take_up(&mut self, speaks: bool, resume: Option<Text>, now: Duration) {
        let Some(held_at) = self.held_at.take() else {
            return;
        };
        if let Next::Walk { until, .. } = &mut self.next {
            *until = until.saturating_add(now.saturating_sub(held_at));
            return;
        }
        // A question that was open is put again, after the line.
        if let Next::AfterChoice(ask) = &self.next {
            let ask = ask.clone();
            self.ahead.push_front(Ahead::Step(Step::Ask(ask)));
        }
        // So is a squad that had not set out yet.
        if let Next::AfterReady(ready) = &self.next {
            let ready = ready.clone();
            self.ahead.push_front(Ahead::Step(Step::Ready(ready)));
        }
        // So is a motion of two that was not over.
        if let Next::AfterPair(pairing, _) = &self.next {
            let pair = Deed::Pair((**pairing).clone());
            self.ahead.push_front(Ahead::Step(Step::Deed(pair)));
        }
        if let Some((speaker, last, low)) = self.last_said.clone().filter(|_| speaks) {
            let line = resume.unwrap_or(last);
            let again = Deed::Say {
                speaker,
                line,
                gesture: None,
                shares: Vec::new(),
                low,
            };
            self.ahead.push_front(Ahead::Step(Step::Deed(again)));
        }
        self.next = Next::At(now);
    }

    fn is_due(&self, now: Duration) -> bool {
        let due = |at: &Duration| *at <= now;
        !self.is_held() && matches!(&self.next, Next::At(at) | Next::AfterPair(_, at) | Next::Walk { until: at, .. } if due(at))
    }

    /// The man has not come in time: what its author has for that comes before what is next.
    fn gives_up_the_walk(&mut self, now: Duration) {
        if let Next::Walk { on_timeout, .. } = std::mem::replace(&mut self.next, Next::At(now)) {
            self.puts_ahead(on_timeout);
        }
    }

    /// The question that it waits to have answered.
    fn question(&self) -> Option<&Ask> {
        match &self.next {
            Next::AfterChoice(ask) => Some(ask),
            Next::At(_)
            | Next::AfterLine(..)
            | Next::AfterShotTime(_)
            | Next::Gather { .. }
            | Next::InLine(..)
            | Next::Asking(_)
            | Next::AfterPair(..)
            | Next::AfterReady(_)
            | Next::Walk { .. } => None,
        }
    }

    /// What it waits for the squad to be ready for.
    pub(super) fn ready(&self) -> Option<&Ready> {
        match &self.next {
            Next::AfterReady(ready) => Some(ready),
            Next::At(_)
            | Next::AfterLine(..)
            | Next::AfterShotTime(_)
            | Next::Gather { .. }
            | Next::InLine(..)
            | Next::Asking(_)
            | Next::AfterChoice(_)
            | Next::AfterPair(..)
            | Next::Walk { .. } => None,
        }
    }

    /// The squad has set out: a sequence that waited for that goes on at `now`.
    pub(super) fn passes_the_ready(&mut self, now: Duration) {
        if matches!(self.next, Next::AfterReady(_)) {
            self.next = Next::At(now);
        }
    }

    /// A motion of two that it was waiting for is not being made any more: it begins that step again.
    pub(super) fn begins_its_pair_again(&mut self) {
        if let Next::AfterPair(pairing, _) = &self.next {
            self.ahead.push_front(Ahead::Step(Step::Deed(Deed::Pair((**pairing).clone()))));
            self.next = Next::At(Duration::ZERO);
        }
    }

    /// The question that the players are asked: a sequence that is held asks nobody.
    fn choice(&self) -> Option<&Ask> {
        self.question().filter(|_| !self.is_held())
    }

    /// Takes these steps before all that it still holds.
    fn puts_ahead(&mut self, steps: Vec<Step>) {
        for step in steps.into_iter().rev() {
            self.ahead.push_front(Ahead::Step(step));
        }
    }
}

/// How a sequence's waits are taken.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pace {
    Waits,
    /// Every step at once, for one that asks what a sequence brings about and not when. A choice is still waited for.
    AtOnce,
}

/// By which time sequences are due.
#[derive(Clone, Copy)]
pub(super) enum Time {
    /// The story's: every sequence but those of a short scene.
    Story(Duration),
    /// A short scene's own.
    Shown(Duration),
}

impl Time {
    fn now(self) -> Duration {
        match self {
            Time::Story(now) | Time::Shown(now) => now,
        }
    }

    fn runs(self, sequence: &Sequence) -> bool {
        matches!(self, Time::Shown(_)) == sequence.is_shown()
    }
}

impl<'a> Playing<'a> {
    /// The steps at shares of the time of a line that is being said now, each share beside whatever said it.
    pub(super) fn run_beside_line(&mut self, line: &Text, shares: &[AtShare], of: Layer) {
        let beside = shares.iter().map(|share| {
            let mut sequence = Sequence::new(&share.steps, of, self.said_at).of_play(self.within.clone());
            sequence.next = Next::InLine(line.clone(), share.percent, self.said_at);
            sequence
        });
        self.state.sequences.extend(beside);
    }

    /// Takes every step that has come by the story's time `now`.
    pub(super) fn run_sequences(&mut self, now: Duration, pace: Pace) {
        self.run_due(Time::Story(now), now, pace);
        self.stop_scenes_of_the_dead(now);
    }

    /// Takes every step of the sequences of this time that has come. `story` is the story's time, by which its rules
    /// and clocks go.
    pub(super) fn run_due(&mut self, time: Time, story: Duration, pace: Pace) {
        let now = time.now();
        while self.state.end.is_none() {
            let mut sequences = self.state.sequences.iter_mut();
            let due = sequences.position(|one| match pace {
                Pace::Waits => time.runs(one) && one.is_due(now),
                Pace::AtOnce => !one.is_held() && one.question().is_none() && !matches!(one.next, Next::Asking(_)),
            });
            let Some(at) = due else {
                return;
            };
            if matches!(self.state.sequences[at].next, Next::Gather { .. }) {
                // Whoever asks what comes of it waits for nobody.
                self.fill_reel(at, Some(Gathered::default()), now);
                continue;
            }
            if pace == Pace::Waits && matches!(self.state.sequences[at].next, Next::Walk { .. }) {
                self.state.sequences[at].gives_up_the_walk(now);
                continue;
            }
            let Some(ahead) = self.state.sequences[at].ahead.pop_front() else {
                self.run_out(at, story);
                continue;
            };
            let sequence = &mut self.state.sequences[at];
            match ahead {
                Ahead::Step(step) => self.take_in_sequence(at, step, now, story),
                Ahead::Camera(camera) => sequence.camera = Some(camera),
                Ahead::Shot(shot) => sequence.next = Next::AfterShotTime(shot),
                Ahead::ShotEnd => sequence.next = Next::At(sequence.shot.1.max(now)),
                Ahead::PutBack => self.round.put_back.append(&mut sequence.far),
            }
        }
    }

    /// The sequence at this place has no step left.
    fn run_out(&mut self, at: usize, now: Duration) {
        let Some(play) = self.state.sequences.remove(at).play else {
            return;
        };
        let goes_on = self.state.sequences.iter();
        if !goes_on.map(Sequence::play).any(|other| other == Some(&play)) {
            self.played_to_end(play, now);
        }
    }

    /// One step of the sequence at this place. A step that changes the stage may cut the sequence itself.
    fn take_in_sequence(&mut self, at: usize, step: Step, now: Duration, story: Duration) {
        let sequence = &mut self.state.sequences[at];
        match step {
            Step::Wait(time) => sequence.next = Next::At(now.saturating_add(time.duration())),
            // What it decides between may wait, so its steps are the sequence's own.
            Step::If {
                only_if,
                then,
                otherwise,
            } => {
                let holds = self.asked().holds(&only_if);
                self.state.sequences[at].puts_ahead(if holds { then } else { otherwise });
            }
            Step::Beside { after, steps } => {
                let from = sequence.shot.0.saturating_add(after.duration());
                let beside = Sequence::new(&steps, sequence.of, from).of_play(sequence.play.clone());
                self.state.sequences.push(beside);
            }
            Step::Ask(ask) => sequence.next = Next::AfterChoice(ask),
            // It is held inside the scene, and nothing of it opens in the world. Where no shot holds the players, its
            // questions are dropped.
            Step::Deed(Deed::Talk(talk)) if self.mission.talks[&talk].staged.is_some() => {
                if matches!(sequence.camera, Some(Camera::Shot { .. })) {
                    sequence.next = Next::Asking(talk);
                } else {
                    self.staged_is_over(talk, story);
                }
            }
            // A squad that has set out, before a checkpoint was gone back to, is not asked again.
            Step::Ready(_) if matches!(self.state.departure, Departure::SetOut(_)) => {}
            Step::Ready(ready) => {
                sequence.next = Next::AfterReady(ready);
                self.state.departure = Departure::Asked;
            }
            step => {
                match &step {
                    Step::Deed(Deed::Say { speaker, line, low, .. }) => {
                        sequence.next = Next::AfterLine(line.clone(), now);
                        sequence.last_said = Some((speaker.clone(), line.clone(), *low));
                        if let Some(Played::Scene(name)) = &sequence.play
                            && self.mission.scenes[name].heard == Audience::Near
                        {
                            self.round.near.push((speaker.clone(), line.clone()));
                        }
                    }
                    Step::Deed(Deed::Act { who: _, act }) => {
                        let waited = self.mission.shared.motions.acts[act].waited();
                        sequence.next = Next::At(now.saturating_add(waited));
                    }
                    Step::Deed(Deed::Pair(pairing)) => {
                        let until = now.saturating_add(pairing.within.duration());
                        sequence.next = Next::AfterPair(Box::new(pairing.clone()), until);
                    }
                    Step::Go { who, to, timeout, on_timeout, .. } => {
                        sequence.next = Next::Walk {
                            who: who.clone(),
                            to: to.clone(),
                            until: now.saturating_add(timeout.duration()),
                            on_timeout: on_timeout.clone(),
                        };
                    }
                    _ => {}
                }
                let of = sequence.of;
                // A `do` among its steps is a part of the same.
                self.within = sequence.play.clone();
                self.said_at = now;
                let turn = self.take(&step, of, story);
                self.within = None;
                self.settle(turn, story);
            }
        }
    }

    /// The first sequence that waits for this question goes on with the steps of this answer, which is kept.
    fn choose(&mut self, question: &Name, answer: &Name, now: Duration) {
        let asks = |one: &&mut Sequence| one.choice().is_some_and(|ask| ask.question == *question);
        let Some(sequence) = self.state.sequences.iter_mut().find(asks) else {
            return;
        };
        // A short scene's sequence goes by the scene's own time, in which it is due at once.
        let due = if sequence.is_shown() { Duration::ZERO } else { now };
        let Next::AfterChoice(ask) = std::mem::replace(&mut sequence.next, Next::At(due)) else {
            return;
        };
        let chosen = ask.answers.into_iter().find(|offered| offered.name == *answer);
        sequence.puts_ahead(chosen.map_or_else(Vec::new, |offered| offered.answer.steps));
        self.state.answers.insert(question.clone(), answer.clone());
        self.run_sequences(now, Pace::Waits);
    }
}

impl Run {
    /// The choice that the story waits for the players to make: the first, if sequences wait for more than one.
    pub fn choice(&self) -> Option<&Ask> {
        self.state.sequences.iter().find_map(Sequence::choice)
    }

    /// Whether the choice that waits ([`Run::choice`]) is asked inside the short scene that holds the players.
    pub fn is_choice_in_scene(&self) -> bool {
        let asks = self.state.sequences.iter().find(|sequence| sequence.choice().is_some());
        self.camera().is_some() && asks.is_some_and(Sequence::is_shown)
    }

    /// The players have answered this question.
    pub fn choose(&mut self, question: &Name, answer: &Name, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        playing.choose(question, answer, now);
        playing.round
    }

    /// The motion of these two is over, or will never be: whoever waits for it goes on with the next look.
    pub fn pair_is_over(&mut self, partners: &Partners, now: Duration) {
        let waits = |one: &&mut Sequence| matches!(&one.next, Next::AfterPair(pairing, _) if pairing.partners == *partners);
        self.state.sequences.iter_mut().filter(waits).for_each(|sequence| sequence.next = Next::At(now));
    }

    /// The lines that sequences have just said and wait for.
    pub fn lines_to_time(&self) -> impl Iterator<Item = &Text> {
        self.state
            .sequences
            .iter()
            .filter_map(|sequence| match &sequence.next {
                Next::AfterLine(line, _) | Next::InLine(line, ..) => Some(line),
                Next::At(_)
                | Next::AfterShotTime(_)
                | Next::Gather { .. }
                | Next::Walk { .. }
                | Next::AfterChoice(_)
                | Next::Asking(_)
                | Next::AfterReady(_)
                | Next::AfterPair(..) => None,
            })
    }

    /// Says how long from `now` each of [`Run::lines_to_time`] is read, in their order. A short scene's lines count
    /// from when they were said, by the scene's own time.
    pub fn time_lines(&mut self, now: Duration, read_for: impl IntoIterator<Item = Duration>) {
        let untimed = self
            .state
            .sequences
            .iter_mut()
            .filter(|sequence| matches!(sequence.next, Next::AfterLine(..) | Next::InLine(..)));
        for (sequence, time) in untimed.zip(read_for) {
            let from = match &sequence.next {
                Next::AfterLine(_, said_at) | Next::InLine(_, _, said_at) if sequence.is_shown() => *said_at,
                _ => now,
            };
            let waited = match &sequence.next {
                Next::InLine(_, share, _) => share.of(time),
                _ => time,
            };
            sequence.next = Next::At(from.saturating_add(waited));
        }
    }

    /// The steps at shares of the time of a line of a talk, which has said how long its line lasts: each beside the talk,
    /// as part of the stage.
    pub(crate) fn run_beside_talk(&mut self, shares: &[AtShare], now: Duration, lasts: Duration) {
        let beside = shares
            .iter()
            .map(|share| Sequence::new(&share.steps, Layer::Stage, now.saturating_add(share.percent.of(lasts))));
        self.state.sequences.extend(beside);
    }

    /// Whom sequences have sent somewhere and wait for, each with the point.
    pub fn walks(&self) -> impl Iterator<Item = (&Name, &Name)> {
        self.state.sequences.iter().filter_map(|sequence| match &sequence.next {
            Next::Walk { who, to, .. } => Some((who, to)),
            _ => None,
        })
    }

    /// The man has come to the point: whoever waited for that goes on.
    pub fn arrived(&mut self, who: &Name, to: &Name) {
        for sequence in &mut self.state.sequences {
            if matches!(&sequence.next, Next::Walk { who: him, to: there, .. } if him == who && there == to) {
                // Due at once, by whichever time the sequence goes.
                sequence.next = Next::At(Duration::ZERO);
            }
        }
    }

    /// Takes all that the sequences still hold, without their waits.
    pub(super) fn finish_sequences(&mut self, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        playing.run_sequences(now, Pace::AtOnce);
        playing.round
    }
}
