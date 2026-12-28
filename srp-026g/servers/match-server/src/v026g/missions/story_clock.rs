//! The one place that turns the match's clock into the time of a mission's story. Whatever a mission waits for is kept in that time, so
//! what holds or sets back the story's clock holds or brings back all of it at once. The ticks of commands and of worlds stay the match's.
//!
//! The match's time is handed in as a number of milliseconds: a match whose own clock stands holds the story too.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

/// A moment of a story, in milliseconds since it began, the times that it was held not counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct StoryTime(pub u32);

impl StoryTime {
    /// So many milliseconds later; what is too long from now never comes.
    pub fn saturating_add(self, ms: u32) -> StoryTime {
        StoryTime(self.0.saturating_add(ms))
    }

    pub fn duration(self) -> Duration {
        Duration::from_millis(self.0.into())
    }
}

impl fmt::Display for StoryTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ms of the story", self.0)
    }
}

/// How far a mission's story has come in time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoryClock(Course);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Course {
    #[default]
    NotBegun,
    /// At the match's time `zero` the story's time was zero, as it counts now.
    Runs { zero: u32 },
    /// `awaits`: since this time the scene that plays meanwhile has waited for its people, and it still does.
    Held { at: StoryTime, since: u32, awaits: Option<u32> },
}

impl StoryClock {
    /// The story begins at this time of the match. One that has begun goes on as it was.
    pub fn begin(&mut self, time: u32) {
        if self.0 == Course::NotBegun {
            self.0 = Course::Runs { zero: time };
        }
    }

    /// The story's time at this time of the match: zero until it begins.
    pub fn at(&self, time: u32) -> StoryTime {
        match self.0 {
            Course::NotBegun => StoryTime::default(),
            Course::Runs { zero } => StoryTime(time.saturating_sub(zero)),
            Course::Held { at, .. } => at,
        }
    }

    /// The time of the match at which the story, going on from `now` of the match, comes to `story`: `now` for a time it has passed.
    pub fn match_time(&self, story: StoryTime, now: u32) -> u32 {
        now.saturating_add(story.0.saturating_sub(self.at(now).0))
    }

    /// How long it has stood by this time of the match, the time that its scene waited for its people not counted; zero
    /// while it runs.
    pub fn held_for(&self, time: u32) -> Duration {
        match self.0 {
            Course::NotBegun | Course::Runs { .. } => Duration::ZERO,
            Course::Held { since, awaits, .. } => Duration::from_millis(awaits.unwrap_or(time).saturating_sub(since).into()),
        }
    }

    /// The story stands from this time of the match on, until it goes on.
    pub fn hold(&mut self, time: u32) {
        if let Course::Runs { .. } = self.0 {
            self.0 = Course::Held {
                at: self.at(time),
                since: time,
                awaits: None,
            };
        }
    }

    /// A story that is held goes on from this time of the match, from where it stood.
    pub fn go_on(&mut self, time: u32) {
        if let Course::Held { at, .. } = self.0 {
            self.0 = Course::Runs { zero: time.saturating_sub(at.0) };
        }
    }

    /// From this time of the match on the scene of a held story waits for its people, or does no more: it goes on by the
    /// time for which the story is held, which does not grow meanwhile. A story that runs has no scene to wait.
    pub fn await_people(&mut self, time: u32, are_awaited: bool) {
        let Course::Held { since, awaits, .. } = &mut self.0 else {
            return;
        };
        match *awaits {
            None if are_awaited => *awaits = Some(time),
            Some(from) if !are_awaited => {
                *since = since.saturating_add(time.saturating_sub(from));
                *awaits = None;
            }
            _ => {}
        }
    }

    /// The story's time is `to` again at this time of the match, as after a restart. A held one stays held.
    pub fn set_back(&mut self, to: StoryTime, time: u32) {
        match self.0 {
            Course::NotBegun => {}
            Course::Runs { .. } => self.0 = Course::Runs { zero: time.saturating_sub(to.0) },
            Course::Held { since, awaits, .. } => self.0 = Course::Held { at: to, since, awaits },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clock whose story began at 2 s of the match.
    fn begun() -> StoryClock {
        let mut clock = StoryClock::default();
        clock.begin(2_000);
        clock
    }

    #[test]
    fn a_story_counts_from_its_beginning_once() {
        let mut clock = StoryClock::default();
        assert_eq!(clock.at(5_000), StoryTime(0), "not begun");
        clock.begin(2_000);
        clock.begin(4_000);
        assert_eq!((clock.at(1_000), clock.at(2_500), clock.at(9_000)), (StoryTime(0), StoryTime(500), StoryTime(7_000)));
    }

    #[test]
    fn the_time_for_which_a_story_is_held_is_not_counted() {
        let mut clock = begun();
        clock.hold(5_000);
        clock.hold(8_000);
        assert_eq!(clock.at(65_000), StoryTime(3_000), "it stands where it was first held");
        clock.go_on(65_000);
        clock.go_on(70_000);
        assert_eq!(clock.at(66_000), StoryTime(4_000));
    }

    #[test]
    fn a_held_story_says_how_long_it_has_stood() {
        let mut clock = begun();
        assert_eq!(clock.held_for(3_000), Duration::ZERO);
        clock.hold(3_000);
        clock.set_back(StoryTime(500), 4_000);
        assert_eq!(clock.held_for(4_500), Duration::from_millis(1_500));
        clock.go_on(5_000);
        assert_eq!(clock.held_for(6_000), Duration::ZERO);
    }

    #[test]
    fn a_scene_that_waits_for_its_people_does_not_go_on_meanwhile() {
        let mut clock = begun();
        clock.await_people(2_500, true);
        clock.hold(3_000);
        clock.await_people(4_000, true);
        clock.await_people(4_500, true);
        assert_eq!(clock.held_for(9_000), Duration::from_millis(1_000));
        clock.await_people(9_000, false);
        clock.await_people(9_100, false);
        assert_eq!(clock.held_for(9_500), Duration::from_millis(1_500));
        clock.go_on(10_000);
        assert_eq!(clock.at(10_000), StoryTime(1_000), "the story stood all the while");
    }

    #[test]
    fn a_story_set_back_goes_on_from_there_and_a_held_one_stands_there() {
        let mut clock = begun();
        clock.set_back(StoryTime(1_000), 20_000);
        assert_eq!(clock.at(20_500), StoryTime(1_500));
        clock.hold(21_000);
        clock.set_back(StoryTime(500), 25_000);
        assert_eq!(clock.at(30_000), StoryTime(500));
        clock.go_on(30_000);
        assert_eq!(clock.at(31_000), StoryTime(1_500));
    }

    /// What is kept in story time comes to the match as the story goes on from now, past the times it was held.
    #[test]
    fn a_time_of_the_story_is_told_by_the_matchs_clock_as_it_goes_on() {
        let mut clock = begun();
        assert_eq!(clock.match_time(StoryTime(10_000), 3_000), 12_000);
        assert_eq!(clock.match_time(StoryTime(0), 3_000), 3_000, "passed already");
        clock.hold(3_000);
        clock.go_on(63_000);
        assert_eq!(clock.match_time(StoryTime(10_000), 64_000), 72_000);
    }

    #[test]
    fn a_story_that_has_not_begun_is_neither_held_nor_set_back() {
        let mut clock = StoryClock::default();
        clock.hold(1_000);
        clock.set_back(StoryTime(5_000), 1_000);
        clock.begin(2_000);
        assert_eq!(clock.at(3_000), StoryTime(1_000));
    }
}
