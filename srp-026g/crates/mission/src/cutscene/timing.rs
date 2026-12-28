//! How long a short scene lasts: the holds and blacks around its shots, and what gives way when a line takes longer.

use std::collections::BTreeSet;
use std::time::Duration;

use super::{Asked, Cutscene, PartShot, Shot};
use crate::{Name, Text};
use crate::story::{Ask, AtShare, Deed, Step};
use crate::units::Seconds;

/// So long the players are held with their own picture before it goes black.
pub const OWN_FOR: Seconds = Seconds(1.0);
/// So long a black that leads to a shot, or back to the match, lasts: the fade, and the wait for textures.
pub const BLACK_FOR: Seconds = Seconds(1.4);
/// So long after it is ordered the black of a scene's end stands whole in every game: the fade and the way of the
/// server's word. It is a part of [`BLACK_FOR`].
pub const BLACK_STANDS_AFTER: Seconds = Seconds(0.9);
/// A scene with players as actors opens on the black itself, and its first shot comes after these two: the fade and
/// the way of the server's word to the games, after which whoever stands elsewhere for the shot is moved unseen; then
/// the wait for the actors' commands, poses (incl. crouch transitions), and the textures behind black. A move of a
/// player's that has not landed holds the scene's time.
pub const ACTORS_BLACK_LEAD: Seconds = Seconds(0.6);
pub const ACTORS_BLACK_AFTER: Seconds = Seconds(0.9);
/// So long a question that the squad votes on, or that waits for the first pick, stays open beyond the time it takes to
/// read.
pub const OPEN_FOR: Duration = Duration::from_secs(15);
/// The answer that has won a vote stays lit for so long before it is carried out.
pub const LIT_FOR: Duration = Duration::from_secs(1);
/// After its last line a shot goes on for so long.
const AFTER_A_LINE: Duration = Duration::from_millis(500);
/// The longest time of a shot that can be said to the games.
const SHOT_AT_MOST: Duration = Duration::from_millis(25_500);

/// What the steps of a shot take, from its beginning.
struct Taken {
    /// One after another: the lines and the waits that the shot's end comes after.
    in_turn: Duration,
    /// When the last line has been read, those beside the others counted; None: nothing is said.
    spoken: Option<Duration>,
}

/// So many parts with two forms are counted each way; a scene has a few at the most.
const MOST_FORMS_PARTS: usize = 10;

impl Shot {
    /// How long its camera has for its way, when `read_for` says how long a line stays: what the shot says, or longer
    /// where its lines need it.
    pub fn camera_time(&self, read_for: &dyn Fn(&Text) -> Duration) -> Duration {
        let spoken = taken(&self.steps, read_for).spoken;
        let needed = spoken.map_or(Duration::ZERO, |spoken| spoken + AFTER_A_LINE);
        self.lasts.duration().max(needed).min(SHOT_AT_MOST)
    }

    /// Whether the picture goes black before the shot at this place in its scene.
    pub fn is_from_black(&self, place: usize) -> bool {
        place == 0 || self.through_black
    }

    /// How long the shot is on the screen: its camera's time, or longer where its waits are.
    fn on_screen(&self, read_for: &dyn Fn(&Text) -> Duration) -> Duration {
        self.camera_time(read_for)
            .max(taken(&self.steps, read_for).in_turn)
    }

    /// The same with the longest that its talks and questions can wait for the players, and what they can bring about.
    fn on_screen_at_most(&self, asked: &[Asked], read_for: &dyn Fn(&Text) -> Duration) -> Duration {
        self.on_screen(read_for) + waits_for_players(&self.steps, asked, read_for)
    }
}

impl Cutscene {
    /// How long it holds the players at the most, from the hold to the end of its last black, if nobody skips it: with
    /// as many actors as make it longest, and with talks and questions that nobody answers early.
    pub fn length(&self, read_for: &dyn Fn(&Text) -> Duration) -> Duration {
        let forms = self.forms().map(|actors| self.length_with(actors, read_for));
        forms.max().unwrap_or_default()
    }

    /// The same with `actors` of its players there, and with the parts that have a man as make it longest.
    pub fn length_with(&self, actors: u8, read_for: &dyn Fn(&Text) -> Duration) -> Duration {
        // Of the two forms of a picture only one is ever shown.
        let asked: BTreeSet<&Name> = self.shots.iter().filter_map(|shot| shot.part.as_ref().map(PartShot::part)).collect();
        let forms = 0..1u32 << asked.len().min(MOST_FORMS_PARTS);
        let lengths = forms.map(|form| {
            let is_there = |part: &Name| asked.iter().position(|one| *one == part).is_some_and(|at| form >> at & 1 == 1);
            self.length_of(actors, &is_there, read_for)
        });
        lengths.max().unwrap_or_default()
    }

    fn length_of(&self, actors: u8, is_there: &dyn Fn(&Name) -> bool, read_for: &dyn Fn(&Text) -> Duration) -> Duration {
        let shots: Duration = self
            .shown(actors)
            .into_iter()
            .map(|(_, shot)| shot)
            .filter(|shot| match &shot.part {
                Some(PartShot::There(part)) => is_there(part),
                Some(PartShot::Missing(part)) => !is_there(part),
                None => true,
            })
            .enumerate()
            .map(|(place, shot)| {
                let black = if shot.is_from_black(place) {
                    BLACK_FOR.duration()
                } else {
                    Duration::ZERO
                };
                black + shot.on_screen_at_most(&self.asked, read_for)
            })
            .sum();
        OWN_FOR.duration() + shots + BLACK_FOR.duration()
    }
}

/// How long these steps can wait for the players beyond their own lines and waits. A talk takes new questions for its
/// time and hears the last answer to its end; a question is read, voted on and answered.
fn waits_for_players(steps: &[Step], asked: &[Asked], read_for: &dyn Fn(&Text) -> Duration) -> Duration {
    let of = |steps: &[Step]| waits_for_players(steps, asked, read_for);
    let one = |step: &Step| match step {
        Step::Deed(Deed::Talk(talk)) => asked.iter().find(|one| one.talk == *talk).map_or(Duration::ZERO, |one| {
            let answers = one.shots.iter().map(|topic| topic.shot.on_screen(read_for));
            one.lasts.duration() + answers.max().unwrap_or_default()
        }),
        Step::Ask(ask) => question_takes(ask, asked, read_for),
        Step::Sequence(steps) | Step::Beside { after: _, steps } => of(steps),
        Step::If { only_if: _, then, otherwise } => of(then).max(of(otherwise)),
        _ => Duration::ZERO,
    };
    steps.iter().map(one).sum()
}

fn question_takes(ask: &Ask, asked: &[Asked], read_for: &dyn Fn(&Text) -> Duration) -> Duration {
    let labels = ask.answers.iter().map(|offered| read_for(&offered.answer.label));
    let read = read_for(&ask.text) + labels.sum::<Duration>();
    let answers = ask.answers.iter().map(|offered| {
        let steps = &offered.answer.steps;
        taken(steps, read_for).in_turn + waits_for_players(steps, asked, read_for)
    });
    OPEN_FOR + read + LIT_FOR + answers.max().unwrap_or_default()
}

/// The lines come one after another, and those beside them from the moment at which they begin.
fn taken(steps: &[Step], read_for: &dyn Fn(&Text) -> Duration) -> Taken {
    let mut in_turn = Duration::ZERO;
    // The end of the last line so far, of those in turn and of those beside them.
    let mut spoken: Option<Duration> = None;
    for step in steps {
        match step {
            Step::Deed(Deed::Say { line, shares, .. }) => {
                let takes = read_for(line);
                for AtShare { percent, steps } in shares {
                    let from = in_turn + percent.of(takes);
                    spoken = spoken.max(taken(steps, read_for).spoken.map(|end| from + end));
                }
                in_turn += takes;
                spoken = spoken.max(Some(in_turn));
            }
            Step::Wait(time) => in_turn += time.duration(),
            // As long as he may take: he is waited for no longer.
            Step::Go { timeout, .. } => in_turn += timeout.duration(),
            Step::If {
                only_if: _,
                then,
                otherwise,
            } => {
                let (then, otherwise) = (taken(then, read_for), taken(otherwise, read_for));
                spoken = spoken.max(then.spoken.max(otherwise.spoken).map(|end| in_turn + end));
                in_turn += then.in_turn.max(otherwise.in_turn);
            }
            Step::Sequence(steps) => {
                spoken = spoken.max(taken(steps, read_for).spoken.map(|end| in_turn + end))
            }
            Step::Beside { after, steps } => {
                let from = after.duration();
                spoken = spoken.max(taken(steps, read_for).spoken.map(|end| from + end));
            }
            _ => {}
        }
    }
    // A shot with a line ends after its waits, too: they stand between its lines.
    let spoken = spoken.map(|end| end.max(in_turn));
    Taken { in_turn, spoken }
}
