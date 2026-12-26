//! The story's side of a short scene with the camera ([`mission::cutscene`]). `show` begins one, once in a run. It
//! waits for the players to gather; then its shots run as a sequence under its name, with what the camera shows among
//! their steps. Without them in time, its captions-only steps run in place of that.
//!
//! **Its time is its own.** What runs the match stands the story's time while the players are held ([`Run::camera`]),
//! and takes the scene on by a time that goes on ([`Run::show_goes_on`]).

use std::collections::{BTreeSet, VecDeque};
use std::time::Duration;

use mission::condition::Reading;
use mission::cutscene::{BLACK_FOR, Cutscene, OWN_FOR, Shot};
use mission::story::{Deed, Step};
use mission::{Name, Played, Seconds, Who};

use super::live::Layer;
use super::round::{Playing, Round};
use super::sequences::{Ahead, Next, Pace, Sequence, Time};
use super::{Run, World};

/// What the players see of a short scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Camera {
    /// Each his own picture, before the black: what he had begun ends.
    Own,
    /// Black; `next` is the shot that comes out of it, at whose beginning the camera waits.
    Black { next: Option<usize> },
    /// This shot, whose camera has so long for its way.
    Shot { shot: usize, lasts: Duration },
}

/// The players as a short scene that they have gathered for finds them.
#[derive(Debug, Default)]
pub struct Gathered {
    /// The places of those who are its actors, `player_1` first; none in a scene that has none.
    pub actors: Vec<usize>,
    /// The places of those who stand so far off that they are put back there when it ends.
    pub far: Vec<usize>,
}

/// All that a short scene does from its beginning to its end, when the players have gathered for it, `actors` of them
/// its own.
fn reel(cutscene: &Cutscene, actors: u8) -> VecDeque<Ahead> {
    let wait = |time| Ahead::Step(Step::Wait(time));
    let mut reel = VecDeque::from([Ahead::Camera(Camera::Own), wait(OWN_FOR)]);
    for (nth, (place, shot)) in cutscene.shown(actors).into_iter().enumerate() {
        let is_from_black = shot.is_from_black(nth);
        let (in_black, in_shot) = split_off_what_is_placed(&shot, is_from_black);
        if is_from_black {
            reel.push_back(Ahead::Camera(Camera::Black { next: Some(place) }));
            reel.extend(in_black.into_iter().map(Ahead::Step));
            reel.push_back(wait(BLACK_FOR));
        }
        reel.push_back(Ahead::Shot(place));
        reel.extend(in_shot.into_iter().map(Ahead::Step));
        reel.push_back(Ahead::ShotEnd);
    }
    reel.push_back(Ahead::Camera(Camera::Black { next: None }));
    reel.push_back(Ahead::PutBack);
    reel.extend(cutscene.after_with(actors).into_iter().map(Ahead::Step));
    reel.push_back(wait(BLACK_FOR));
    reel
}

/// What ends the music of a scene that is broken off: so soon it falls silent.
pub(super) fn broken_off_music() -> Deed {
    Deed::MusicOff { fade: Some(Seconds(0.5)) }
}

/// The steps of a shot: those that are done while the picture is still black, which put a man where the shot needs him
/// before anything takes time, and the others.
fn split_off_what_is_placed(shot: &Shot, is_from_black: bool) -> (Vec<Step>, Vec<Step>) {
    let takes_time = |step: &Step| matches!(step, Step::Deed(Deed::Say { .. }) | Step::Wait(_) | Step::Go { .. } | Step::Sequence(_));
    let first = shot.steps.iter().position(takes_time).unwrap_or(shot.steps.len());
    let steps = shot.steps.iter().cloned().enumerate();
    let (placed, others): (Vec<_>, Vec<_>) = steps.partition(|(place, step)| {
        is_from_black && *place < first && matches!(step, Step::Deed(Deed::Bring { .. } | Deed::Teleport { .. }))
    });
    let of = |steps: Vec<(usize, Step)>| steps.into_iter().map(|(_, step)| step).collect();
    (of(placed), of(others))
}

/// Whether this step, or one inside it, puts a question to the players or opens a talk with them.
fn asks_the_players(step: &Step) -> bool {
    let any = |steps: &[Step]| steps.iter().any(asks_the_players);
    match step {
        Step::Ask(_) | Step::Deed(Deed::Talk(_)) => true,
        Step::Sequence(steps) | Step::Beside { after: _, steps } => any(steps),
        Step::If { only_if: _, then, otherwise } => any(then) || any(otherwise),
        Step::Go { on_timeout, .. } => any(on_timeout),
        _ => false,
    }
}

/// What a skipped scene still does of this step: all that changes the world, without its lines, its waits and its
/// music, which [`Run::skip`] ends.
fn kept_at_a_skip(step: &Step) -> Vec<Step> {
    let all = |steps: &[Step]| steps.iter().flat_map(kept_at_a_skip).collect::<Vec<_>>();
    match step {
        // A line's shares are steps of the world, and are done although the line is not said.
        Step::Deed(Deed::Say { shares, .. }) => shares.iter().flat_map(|share| all(&share.steps)).collect(),
        Step::Deed(Deed::Music { .. } | Deed::MusicOff { .. }) | Step::Wait(_) => Vec::new(),
        Step::Sequence(steps) | Step::Beside { after: _, steps } => all(steps),
        Step::If { only_if, then, otherwise } => vec![Step::If {
            only_if: only_if.clone(),
            then: all(then),
            otherwise: all(otherwise),
        }],
        step => vec![step.clone()],
    }
}

impl<'a> Playing<'a> {
    /// `show`: the scene begins, unless it has before. One with a post that nobody holds is skipped: it has no steps,
    /// so that it ends at once and nothing waits for it.
    pub(super) fn show_cutscene(&mut self, name: &Name, of: Layer, at: Duration) {
        let played = Played::Cutscene(name.clone());
        if !self.state.begun.insert(played.clone()) {
            return;
        }
        let cutscene = &self.mission.cutscenes[name];
        let mut sequence = Sequence::new(&[], of, at).of_play(Some(played));
        if self.take_parts(&cutscene.roles) {
            match &cutscene.needs {
                Some(needs) => sequence.next = Next::Gather(at.saturating_add(needs.wait.duration())),
                // its actors are chosen by where they stand when it starts, which the match says
                None if cutscene.players > 0 => sequence.next = Next::Gather(at),
                None => sequence.ahead = reel(cutscene, 0),
            }
        }
        self.state.sequences.push(sequence);
    }

    /// `on-dead`: a scene or a short scene of whose actors one is dead stops ([`Playing::stop_for_death`]). A part of a
    /// scene is no character of the story's: the match says who of them has died.
    pub(super) fn stop_scenes_of_the_dead(&mut self, now: Duration) {
        let mission = self.mission;
        let is_dead = |actor: &Name| self.world.number(&Reading::Killed(Who::Character(actor.clone()))) > 0.0;
        let mut playing = self.state.sequences.iter().filter_map(Sequence::play);
        let stopped = playing.find(|play| {
            let actors = match play {
                Played::Scene(name) => &mission.scenes[name].actors,
                Played::Cutscene(name) => &mission.cutscenes[name].actors,
                Played::Talk(_) => return false,
            };
            actors.iter().any(is_dead)
        });
        let Some(played) = stopped.cloned() else {
            return;
        };
        self.stop_for_death(&played, now);
        // Another one may play, or the new stage may have shown one.
        self.stop_scenes_of_the_dead(now);
    }

    /// The sequence at this place, which waits for the players, gets what it does: its shots if they have `gathered`,
    /// and else the captions.
    pub(super) fn fill_reel(&mut self, at: usize, gathered: Option<Gathered>, now: Duration) {
        let mission = self.mission;
        let sequence = &mut self.state.sequences[at];
        let Some(Played::Cutscene(name)) = sequence.play() else {
            return;
        };
        let cutscene = &mission.cutscenes[name];
        sequence.ahead = match gathered {
            Some(Gathered { mut actors, far }) => {
                actors.truncate(usize::from(cutscene.players));
                let ahead = reel(cutscene, actors.len() as u8);
                sequence.actors = actors;
                self.round.keep.extend(&far);
                sequence.far = far;
                ahead
            }
            None => cutscene.captions_only.iter().cloned().map(Ahead::Step).collect(),
        };
        sequence.next = Next::At(now);
    }
}

impl Run {
    /// The short scene that waits for the players to gather, and until when it waits.
    pub fn gathering(&self) -> Option<(&Name, Duration)> {
        let mut sequences = self.state.sequences.iter();
        sequences.find_map(|sequence| match (&sequence.next, sequence.play()) {
            (Next::Gather(until), Some(Played::Cutscene(name))) => Some((name, *until)),
            _ => None,
        })
    }

    /// The wait of the scene that [`Run::gathering`] names is over. `gathered`: the players have gathered. None: it
    /// plays as captions.
    pub fn gathered(&mut self, gathered: Option<Gathered>, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        let waits = |sequence: &Sequence| matches!(sequence.next, Next::Gather(_));
        if let Some(at) = playing.state.sequences.iter().position(waits) {
            playing.fill_reel(at, gathered, now);
        }
        playing.round
    }

    /// The short scene whose camera holds the players, and what they see; None: nobody is held.
    pub fn camera(&self) -> Option<(&Name, Camera)> {
        let mut sequences = self.state.sequences.iter();
        let shown = sequences.find_map(|sequence| match (sequence.play(), sequence.camera) {
            (Some(Played::Cutscene(name)), Some(camera)) => Some((name, camera)),
            _ => None,
        });
        shown.filter(|_| self.state.end.is_none())
    }

    /// The places of the players who are actors of the short scene whose camera holds the players: `player_1` first.
    pub fn actors(&self) -> &[usize] {
        let shown = self.state.sequences.iter().find(|sequence| sequence.camera.is_some() && !sequence.actors.is_empty());
        shown.map_or(&[], |sequence| &sequence.actors)
    }

    /// Whoever has left the match is not put anywhere any more: another may have his place by then.
    pub fn forget_the_gone(&mut self, is_present: impl Fn(usize) -> bool) {
        for sequence in &mut self.state.sequences {
            sequence.far.retain(|&place| is_present(place));
        }
    }

    /// The characters whom the short scenes that play keep from harm, with the camera or as captions.
    pub fn protected(&self) -> BTreeSet<Name> {
        let sequences = self.state.sequences.iter();
        let playing = sequences.filter_map(|sequence| match (&sequence.next, sequence.play()) {
            (Next::Gather(_), _) => None,
            (_, Some(Played::Cutscene(name))) => Some(name),
            _ => None,
        });
        playing.flat_map(|name| self.mission.cutscenes[name].protect.iter().cloned()).collect()
    }

    /// Takes the short scenes on to this time of their own.
    pub fn show_goes_on(&mut self, now: Duration, world: &dyn World) -> Round {
        let mut playing = self.playing(world);
        let story = playing.state.time;
        playing.run_due(Time::Shown(now), story, Pace::Waits);
        playing.round
    }

    /// The shots that have begun and wait to be told how long they last: the scene's name and the shot's place in it.
    pub fn shots_to_time(&self) -> impl Iterator<Item = (&Name, usize)> {
        let sequences = self.state.sequences.iter();
        sequences.filter_map(|sequence| match (&sequence.next, sequence.play()) {
            (Next::AfterShotTime(shot), Some(Played::Cutscene(name))) => Some((name, *shot)),
            _ => None,
        })
    }

    /// Says how long from `now`, the scene's own time, each of [`Run::shots_to_time`] lasts, in their order.
    pub fn time_shots(&mut self, now: Duration, lasts: impl IntoIterator<Item = Duration>) {
        let untimed = self
            .state
            .sequences
            .iter_mut()
            .filter(|sequence| matches!(sequence.next, Next::AfterShotTime(_)));
        for (sequence, lasts) in untimed.zip(lasts) {
            let Next::AfterShotTime(shot) = sequence.next else {
                continue;
            };
            sequence.camera = Some(Camera::Shot { shot, lasts });
            sequence.shot = (now, now.saturating_add(lasts));
            sequence.next = Next::At(now);
        }
    }

    /// The squad skips the scene that holds them: the picture goes black, what the rest of it changes is done at once,
    /// and the scene ends after the black.
    pub fn skip(&mut self, now: Duration, world: &dyn World) -> Round {
        let Some((name, camera)) = self.camera() else {
            return Round::default();
        };
        if camera == (Camera::Black { next: None }) {
            return Round::default();
        }
        let played = Played::Cutscene(name.clone());
        let is_of_it = |sequence: &Sequence| sequence.play() == Some(&played);
        let Some(first) = self.state.sequences.iter().find(|one| is_of_it(one)) else {
            return Round::default();
        };
        let (of, actors) = (first.of, first.actors.clone());
        let of_it = || self.state.sequences.iter().filter(|one| is_of_it(one));
        let far: Vec<usize> = of_it().flat_map(|one| one.far.iter().copied()).collect();
        // A question of the story's that is open now has left the steps ahead.
        let open = of_it().filter_map(|one| match &one.next {
            Next::AfterChoice(ask) => Some(Step::Ask(ask.clone())),
            _ => None,
        });
        // What the shots would have done, and then what `after` does: between the two a far player is put back.
        let mut of_the_shots: Vec<Step> = open.collect();
        let mut of_after = Vec::new();
        for one in of_it() {
            let mut is_after = false;
            for ahead in &one.ahead {
                match ahead {
                    Ahead::Step(step) if is_after => of_after.extend(kept_at_a_skip(step)),
                    Ahead::Step(step) => of_the_shots.extend(kept_at_a_skip(step)),
                    Ahead::PutBack => is_after = true,
                    Ahead::Camera(_) | Ahead::Shot(_) | Ahead::ShotEnd => {}
                }
            }
        }
        // A talk that the scene is waiting in goes with its pictures: its questions are dropped.
        let waited: Vec<Name> = of_it()
            .filter_map(|one| match &one.next {
                Next::Asking(talk) => Some(talk.clone()),
                _ => None,
            })
            .collect();
        // What asks the players something is never asked on a black screen: it waits until they play again.
        let (mut questions, mut kept): (Vec<Step>, Vec<Step>) = of_the_shots.into_iter().partition(asks_the_players);
        let (asked_after, of_after): (Vec<Step>, Vec<Step>) = of_after.into_iter().partition(asks_the_players);
        questions.extend(asked_after);
        if self.mission.cutscenes[name].touches_the_music() {
            kept.insert(0, Step::Deed(broken_off_music()));
        }
        self.state.sequences.retain(|one| !is_of_it(one));
        // A teleport waits for the black: it has to be done before he is taken back.
        if !far.is_empty() {
            kept.push(Step::Wait(BLACK_FOR));
        }
        let mut end = Sequence::new(&kept, of, now).of_play(Some(played.clone()));
        end.camera = Some(Camera::Black { next: None });
        end.actors = actors;
        end.far = far;
        end.ahead.push_back(Ahead::PutBack);
        end.ahead.extend(of_after.into_iter().map(Ahead::Step));
        end.ahead.push_back(Ahead::Step(Step::Wait(BLACK_FOR)));
        self.state.sequences.push(end);
        if !questions.is_empty() {
            let mut asked = Sequence::new(&questions, of, now).of_play(Some(played));
            asked.ahead.push_front(Ahead::Step(Step::Wait(BLACK_FOR)));
            self.state.sequences.push(asked);
        }
        // Its rules come by the story's time, which stands.
        let story = self.state.time;
        let mut playing = self.playing(world);
        for talk in waited {
            playing.staged_is_over(talk, story);
        }
        playing.round
    }
}
