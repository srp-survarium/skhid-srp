//! A test player: he plays what a mission's trial tells him ([`Hint`]) with nothing but a player's hands and eyes.

use mission::trial::Hint;
use mission::{Mission, Name};
use survarium::v026g::match_msgs::PlayerInput;

use super::super::encode::{Decision, Encoder};
use super::acted::{Acted, vector};
use super::fight::Fight;
use super::hand::{Tell, Use};
use super::sneak::Sneak;
use super::talk::Answer;
use super::walk::{Walks, Way, floor_at};
use super::*;

/// He goes this far round the men of whom he is to keep off, metres; if there is no such way, the next.
const ROUND_M: [f32; 4] = [35.0, 25.0, 15.0, 8.0];
/// So long he stands at the beginning of the story, ms.
const LOOKS_ROUND_MS: u32 = 2_000;

pub(super) struct Player {
    place: Place,
    stages: Vec<(Name, Vec<Hint>)>,
    /// The stage whose hints he follows, and how many of them are done.
    at: Option<(Name, usize)>,
    does: Option<Task>,
    /// When the story began.
    began: Option<u32>,
    encoder: Encoder,
    /// What his panel says for him now.
    pub(super) says: Option<String>,
    /// How often he has died.
    pub(super) deaths: u32,
    was_alive: bool,
    /// Why he goes no further with the trial.
    pub(super) gave_up: Option<String>,
}

/// What he is at.
enum Task {
    Goes(Way),
    Sneaks(Box<Sneak>),
    Uses(Use),
    Fights(Fight),
    Tells(Tell),
    Answers(Answer),
}

/// How it goes on with what he is at.
pub(super) enum Now {
    Goes(Decision),
    /// He stands, and his panel says this line for him.
    Says(String),
    Done,
    /// It cannot be done, for this reason.
    Fails(String),
}

impl Player {
    pub(super) fn new(place: Place, stages: Vec<(Name, Vec<Hint>)>) -> Self {
        Self { place, stages, at: None, does: None, began: None, encoder: Encoder::default(), says: None, deaths: 0, was_alive: false, gave_up: None }
    }

    /// His input for `tick`, if his game sends one.
    pub(super) fn plays(&mut self, tick: u32, sees: &Acted) -> Option<PlayerInput> {
        let decision = self.decides(tick, sees);
        self.encoder.encode(tick, decision).0
    }

    /// He stands while he has nothing to do, and lies where he died.
    fn decides(&mut self, tick: u32, sees: &Acted) -> Decision {
        let (mission, stage) = sees.story();
        let is_alive = sees.game.bodies[self.place].alive;
        if std::mem::replace(&mut self.was_alive, is_alive) && !is_alive {
            eprintln!("{tick} ms: player {} dies at {:?}", self.place, sees.game.bodies[self.place].feet);
            self.deaths += 1;
        }
        if !is_alive {
            // Back from the start of the mission he finds his way anew.
            self.does = None;
            return Decision::default();
        }
        let Some(stage) = stage else { return Decision::default() };
        // He begins once his game shows him the people of the mission, and they have had their first thoughts.
        let began = *self.began.get_or_insert(tick);
        if tick < began + LOOKS_ROUND_MS || !sees.shows_everybody() {
            return Decision::default();
        }
        if self.at.as_ref().is_none_or(|(at, _)| at != stage) {
            (self.at, self.does) = (Some((stage.clone(), 0)), None);
        }
        while self.gave_up.is_none() && let Some(hint) = self.hint().cloned() {
            let task = match self.does.take() {
                Some(task) => Ok(task),
                None => {
                    eprintln!("{tick} ms: player {} begins {hint:?}", self.place);
                    self.begins(tick, &hint, mission, sees)
                }
            };
            match task.map(|mut task| (task.goes_on(tick, self.place, mission, sees), task)) {
                Ok((Now::Goes(decision), task)) => {
                    self.does = Some(task);
                    return decision;
                }
                Ok((Now::Says(line), task)) => {
                    (self.does, self.says) = (Some(task), Some(line));
                    return Decision::default();
                }
                Ok((Now::Done, _)) => self.at.as_mut().expect("a stage").1 += 1,
                Ok((Now::Fails(why), _)) | Err(why) => self.gave_up = Some(format!("player {}, {hint:?}: {why}", self.place)),
            }
        }
        Decision::default()
    }

    fn hint(&self) -> Option<&Hint> {
        let (stage, done) = self.at.as_ref()?;
        let (_, hints) = self.stages.iter().find(|(of, _)| of == stage)?;
        hints.get(*done)
    }

    fn begins(&self, tick: u32, hint: &Hint, mission: &Mission, sees: &Acted) -> Result<Task, String> {
        let (grid, feet) = (&sees.game.world.grid, sees.game.bodies[self.place].feet);
        let here = floor_at(grid, feet);
        let reached = Walks::from(grid, here, None, |_| true);
        let nearest = |to: &Name| {
            let to = vector(mission.map.points[to].position);
            let away = |floor: &NodeId| (grid.position(*floor) - to).length();
            reached.floors().min_by(|one, other| away(one).total_cmp(&away(other))).expect("a floor")
        };
        let no_way = || format!("no way leads there from {feet:?}");
        match hint {
            Hint::Sneak { to } => {
                let sneak = Sneak::begins(tick, self.place, sees, here, nearest(to));
                sneak.map(|sneak| Task::Sneaks(Box::new(sneak))).ok_or_else(no_way)
            }
            Hint::Walk { to, avoid } => {
                let to = nearest(to);
                let men = avoid.iter().flat_map(|group| sees.places_of(mission, group)).map(|man| &sees.game.bodies[man]);
                let off: Vec<Vec3> = men.filter(|man| man.alive).map(|man| man.feet).collect();
                let rounds = ROUND_M.into_iter().filter(|_| !off.is_empty());
                let way = rounds.chain([0.0]).find_map(|round_m| {
                    let is_off = |floor: NodeId| off.iter().all(|man| man.distance_xz(grid.position(floor)) >= round_m);
                    Way::over(tick, grid, here, to, is_off)
                });
                way.map(Task::Goes).ok_or_else(no_way)
            }
            Hint::Use(spot) => Use::begins(tick, spot, &reached, mission, sees).map(Task::Uses),
            Hint::Clear(group) => Ok(Task::Fights(Fight::with(group.clone()))),
            Hint::Tell { character, word } => Ok(Task::Tells(Tell::to(character.clone(), *word))),
            Hint::Answer(pick) => Answer::topic(tick, pick, mission).map(Task::Answers),
            Hint::Start => Ok(Task::Answers(Answer::start(tick, mission))),
            Hint::Back => Ok(Task::Answers(Answer::back(tick, mission))),
        }
    }
}

impl Task {
    /// One tick of it.
    fn goes_on(&mut self, tick: u32, player: Place, mission: &Mission, sees: &Acted) -> Now {
        match self {
            Task::Goes(way) => way.goes_on(tick, &sees.game.world.grid, &sees.game.bodies[player]).map_or(Now::Done, Now::Goes),
            Task::Sneaks(sneak) => sneak.goes_on(tick, sees),
            Task::Uses(uses) => uses.goes_on(tick, player, sees),
            Task::Fights(fight) => fight.goes_on(tick, player, mission, sees),
            Task::Tells(tell) => tell.goes_on(tick, player, mission, sees),
            Task::Answers(answer) => answer.goes_on(tick, player, sees),
        }
    }
}
