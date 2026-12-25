//! A thing that men of a group are to wreck ([`Job`]), and by what means ([`Means`]). Work at it is done one man at a time
//! ([`Turn`]): whoever is stopped on it makes room for the next a moment later. Fire is everybody's at once ([`Mark`]).

use std::time::Duration;

use mapdata::Vec3;
use mission::Name;

use super::super::view::Place;
use super::Time;

/// The thing that a man is to wreck.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Job {
    pub(crate) target: Name,
    pub(crate) at: Vec3,
    pub(crate) means: Means,
}

/// How a thing is wrecked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Means {
    /// So long one man has to work at it without a break, which takes one of its lives.
    Work(Duration),
    /// Every man fires and throws at it from where he can; `middle`: the point that he fires at.
    Fire { middle: Vec3 },
}

/// A thing as a man fires and throws at it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mark {
    pub(crate) foot: Vec3,
    pub(crate) middle: Vec3,
}

impl Job {
    /// What he fires and throws at; none for a thing that is worked at.
    pub(crate) fn mark(&self) -> Option<Mark> {
        match self.means {
            Means::Work(_) => None,
            Means::Fire { middle } => Some(Mark { foot: self.at, middle }),
        }
    }
}

/// Whose turn it is at one thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Turn {
    /// Nobody's; the next may go from this moment on.
    Free { from: Time },
    /// This man goes to it, with this health at the last look.
    Goes { man: Place, health: f32 },
    /// He is at work on it, and has done it at this moment if nothing stops him.
    Works { man: Place, health: f32, done: Time },
}

/// How the man whose turn it is stands now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Worker {
    pub(crate) health: f32,
    pub(crate) is_at_it: bool,
}

impl Turn {
    pub(crate) fn man(self) -> Option<Place> {
        match self {
            Self::Free { .. } => None,
            Self::Goes { man, .. } | Self::Works { man, .. } => Some(man),
        }
    }

    /// How long at `now` the man at work still has to go; none while nobody works.
    pub(crate) fn work_left(self, now: Time) -> Option<Duration> {
        match self {
            Self::Works { done, .. } => Some(done.since(now)),
            Self::Free { .. } | Self::Goes { .. } => None,
        }
    }

    pub(crate) fn can_be_taken(self, now: Time) -> bool {
        matches!(self, Self::Free { from } if from <= now)
    }

    /// Gives the turn to `man`, who has this health, if it can be taken.
    pub(crate) fn taken_by(self, man: Place, health: f32, now: Time) -> Self {
        if self.can_be_taken(now) { Self::Goes { man, health } } else { self }
    }

    /// The turn at `now`, and whether its man has done his work just now. `him`: how he stands; none: he cannot go on. He who is hit
    /// loses his turn, and after him as after a work that is done the next one waits for `rest`.
    pub(crate) fn step(self, now: Time, takes: Duration, rest: Duration, him: Option<Worker>) -> (Self, bool) {
        let rested = Self::Free { from: now.after(rest) };
        match (self, him) {
            (Self::Free { .. }, _) => (self, false),
            (Self::Goes { .. } | Self::Works { .. }, None) => (rested, false),
            (Self::Goes { health, .. } | Self::Works { health, .. }, Some(him)) if him.health < health => (rested, false),
            (Self::Goes { man, .. }, Some(Worker { health, is_at_it: true })) => (Self::Works { man, health, done: now.after(takes) }, false),
            (Self::Goes { man, .. } | Self::Works { man, .. }, Some(Worker { health, is_at_it: false })) => (Self::Goes { man, health }, false),
            (Self::Works { done, .. }, Some(_)) if done <= now => (rested, true),
            (Self::Works { man, done, .. }, Some(Worker { health, .. })) => (Self::Works { man, health, done }, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAKES: Duration = Duration::from_secs(6);
    const REST: Duration = Duration::from_secs(4);

    fn at(s: u32) -> Time {
        Time::of_clock(s * 1000)
    }

    fn him(health: f32, is_at_it: bool) -> Option<Worker> {
        Some(Worker { health, is_at_it })
    }

    fn step(turn: Turn, s: u32, him: Option<Worker>) -> (Turn, bool) {
        turn.step(at(s), TAKES, REST, him)
    }

    #[test]
    fn a_man_does_the_work_by_staying_at_it_and_the_next_waits() {
        let turn = Turn::Free { from: at(0) }.taken_by(2, 1.0, at(1));
        assert_eq!(turn.man(), Some(2));
        let (turn, _) = step(turn, 3, him(1.0, false));
        let (turn, _) = step(turn, 4, him(1.0, true));
        let (turn, done) = step(turn, 9, him(1.0, true));
        assert_eq!((turn.man(), done), (Some(2), false));
        let (turn, done) = step(turn, 10, him(1.0, true));
        assert_eq!((turn, done), (Turn::Free { from: at(14) }, true));
        assert_eq!(turn.taken_by(3, 1.0, at(13)), turn);
        assert_eq!(turn.taken_by(3, 1.0, at(14)).man(), Some(3));
    }

    #[test]
    fn only_a_man_at_work_has_time_left_to_go() {
        let turn = Turn::Free { from: at(0) }.taken_by(2, 1.0, at(1));
        assert_eq!(turn.work_left(at(2)), None);
        let (turn, _) = step(turn, 4, him(1.0, true));
        assert_eq!(turn.work_left(at(6)), Some(Duration::from_secs(4)));
    }

    #[test]
    fn a_hit_loses_the_work_and_one_who_is_off_it_begins_anew() {
        let working = Turn::Works { man: 2, health: 1.0, done: at(7) };
        for stopped in [him(0.9, true), None] {
            assert_eq!(step(working, 3, stopped), (Turn::Free { from: at(7) }, false));
        }
        let (turn, _) = step(working, 3, him(1.0, false));
        assert_eq!(turn, Turn::Goes { man: 2, health: 1.0 });
        let (turn, _) = step(turn, 5, him(1.0, true));
        assert_eq!(turn, Turn::Works { man: 2, health: 1.0, done: at(11) });
    }
}
