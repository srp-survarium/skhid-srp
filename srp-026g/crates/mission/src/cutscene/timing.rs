//! How long a short scene lasts: the holds and blacks around its shots, and what gives way when a line takes longer.

use std::time::Duration;

use super::{Cutscene, Shot};
use crate::Text;
use crate::story::{AtShare, Deed, Step};
use crate::units::Seconds;

/// So long the players are held with their own picture before it goes black.
pub const OWN_FOR: Seconds = Seconds(1.0);
/// So long a black that leads to a shot, or back to the match, lasts: the fade, and the wait for textures.
pub const BLACK_FOR: Seconds = Seconds(1.4);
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
}

impl Cutscene {
    /// How long it holds the players, from the hold to the end of its last black, if nobody skips it: with as many
    /// actors as make it longest.
    pub fn length(&self, read_for: &dyn Fn(&Text) -> Duration) -> Duration {
        let forms = self.forms().map(|actors| self.length_with(actors, read_for));
        forms.max().unwrap_or_default()
    }

    /// The same with `actors` of its players there.
    pub fn length_with(&self, actors: u8, read_for: &dyn Fn(&Text) -> Duration) -> Duration {
        let shots: Duration = self
            .shown(actors)
            .into_iter()
            .map(|(_, shot)| shot)
            .enumerate()
            .map(|(place, shot)| {
                let black = if shot.is_from_black(place) {
                    BLACK_FOR.duration()
                } else {
                    Duration::ZERO
                };
                black + shot.on_screen(read_for)
            })
            .sum();
        OWN_FOR.duration() + shots + BLACK_FOR.duration()
    }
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
