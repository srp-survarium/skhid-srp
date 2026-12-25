//! A mission stands still while none of its players is there: its clock stands, and with it the story, the limit, the men and whatever
//! flies. So nobody dies behind a dead line, and no stage goes by unseen.
//!
//! The clock stands from when the last player's line is found dead until one of them plays again, and never longer in all than the match
//! has for it (`Timing::mission_rejoin`): nobody wins time with a pulled cable.

use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub(super) struct Standstill {
    since: Option<Instant>,
    /// So long it may still stand.
    left: Duration,
}

impl Standstill {
    pub(super) fn of_at_most(left: Duration) -> Self {
        Self { since: None, left }
    }

    pub(super) fn begin(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    pub(super) fn stands(&self) -> bool {
        self.since.is_some()
    }

    /// Whether it stands now and has no time left to.
    pub(super) fn is_spent(&self, now: Instant) -> bool {
        self.stands() && self.stood(now) == self.left
    }

    /// The moment that the match's clock shows now.
    pub(super) fn shown(&self, now: Instant) -> Instant {
        now.checked_sub(self.stood(now)).unwrap_or(now)
    }

    /// It goes on. Gives how long it stood.
    pub(super) fn end(&mut self, now: Instant) -> Duration {
        let stood = self.stood(now);
        self.left -= stood;
        self.since = None;
        stood
    }

    fn stood(&self, now: Instant) -> Duration {
        self.since.map_or(Duration::ZERO, |since| now.saturating_duration_since(since).min(self.left))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::missions::story_clock::{StoryClock, StoryTime};

    #[test]
    fn a_match_stands_still_for_no_longer_than_it_has() {
        let start = Instant::now();
        let after = |seconds: u64| start + Duration::from_secs(seconds);
        let mut still = Standstill::of_at_most(Duration::from_secs(100));
        assert_eq!(still.shown(after(5)), after(5));
        still.begin(after(10));
        still.begin(after(20));
        assert_eq!(still.shown(after(50)), after(10));
        assert_eq!(still.end(after(70)), Duration::from_secs(60));
        assert_eq!(still.shown(after(80)), after(80));
        still.begin(after(100));
        assert!(!still.is_spent(after(139)) && still.is_spent(after(140)), "it had 40 s left");
        assert_eq!(still.shown(after(200)), after(160));
        assert_eq!(still.end(after(200)), Duration::from_secs(40));
        still.begin(after(300));
        assert_eq!(still.shown(after(310)), after(310));
    }

    /// The match's clock is what a story's clock reads, so a story that is held while the match stands loses that time with the rest.
    #[test]
    fn a_story_held_while_its_match_stands_still_loses_the_time_once() {
        let start = Instant::now();
        let after = |seconds: u64| start + Duration::from_secs(seconds);
        let mut still = Standstill::of_at_most(Duration::from_secs(100));
        let mut began = start;
        let match_time = |still: &Standstill, began: Instant, seconds| {
            still.shown(after(seconds)).duration_since(began).as_millis() as u32
        };
        let mut story = StoryClock::default();
        story.begin(0);
        story.hold(match_time(&still, began, 10));
        still.begin(after(20));
        began += still.end(after(50));
        story.go_on(match_time(&still, began, 60));
        // Held for 20 s of the match, from its 10th to its 30th. The 30 s that the match stood are no part of them.
        assert_eq!(story.at(match_time(&still, began, 70)), StoryTime(20_000));
    }
}
