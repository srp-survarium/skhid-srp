//! When a man who goes with the players is at ease ([`Ease`]): he walks calmly or jogs calmly, his rifle low. And the
//! gestures that such a man, or any other, is to make ([`Gestures`]): the games play them only for a man who is calm and stands.

use std::time::Duration;

use super::Time;

/// What such a man has around him now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Around {
    /// The players fight, or an enemy of whom he knows is near.
    pub(crate) danger: bool,
    /// When he last saw or heard an enemy, by the stamp of his memory. None: he knows of none.
    pub(crate) sensed_ms: Option<u32>,
    /// He and the players beside him hold a pace for which there is a calm gait.
    pub(crate) calm_paced: bool,
    /// He is about to make a gesture, or makes one: he need not have stood for a while.
    pub(crate) gestures: bool,
}

/// At first he has had no trouble, and is at ease once everybody has held such a pace for a while.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ease {
    /// So long after a trouble he stays on his guard: his own.
    rest: Duration,
    troubled: Option<Time>,
    calm_since: Option<Time>,
    sensed_ms: Option<u32>,
    is_at_ease: bool,
}

impl Ease {
    pub(crate) fn resting(rest: Duration) -> Self {
        Self { rest, troubled: None, calm_since: None, sensed_ms: None, is_at_ease: false }
    }

    pub(crate) fn step(&mut self, now: Time, around: Around, settles: Duration) {
        let senses_anew = around.sensed_ms > self.sensed_ms;
        self.sensed_ms = self.sensed_ms.max(around.sensed_ms);
        if around.danger || senses_anew {
            self.troubled = Some(now);
        }
        self.calm_since = around.calm_paced.then(|| self.calm_since.unwrap_or(now));
        let has_settled = self.calm_since.is_some_and(|since| now >= since.after(settles));
        let has_rested = !self.minds_a_trouble(now);
        self.is_at_ease = has_rested && (has_settled || around.gestures);
    }

    pub(crate) fn is_at_ease(&self) -> bool {
        self.is_at_ease
    }

    /// Whether he has seen or heard an enemy, or been in danger, within his time of rest.
    pub(crate) fn minds_a_trouble(&self, now: Time) -> bool {
        self.troubled.is_some_and(|troubled| now < troubled.after(self.rest))
    }
}

/// What a man whose post has a pose does about it now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Posing {
    /// He has none, or something worries him.
    #[default]
    No,
    /// Nothing worries him: he takes it once he is at his post.
    Takes,
    /// He stands still in it, and the games can show its motion.
    Holds,
}

/// A sign that a man who goes before the players gives them with his arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArmSignal {
    Come,
    Halt,
}

impl ArmSignal {
    /// The name of its row among the gestures of a mission's motions.
    pub(crate) fn gesture(self) -> &'static str {
        match self {
            ArmSignal::Come => "come",
            ArmSignal::Halt => "halt",
        }
    }
}

/// A signal that has not been made after this long is no news any more.
const LAPSES: Duration = Duration::from_secs(4);

/// The signal that a man wants to give, and the gesture that he makes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Gestures {
    wanted: Option<(ArmSignal, Time)>,
    signalled: Option<Time>,
    /// Until then he stands still: his gesture plays.
    holds_until: Option<Time>,
    /// What plays is a motion of a man who sits: he stays in his seat's pose through it.
    sitting: bool,
}

impl Gestures {
    /// He wants to give this signal now, unless he gave one less than `again` ago.
    pub(crate) fn wants(&mut self, signal: ArmSignal, now: Time, again: Duration) {
        if self.signalled.is_none_or(|then| now >= then.after(again)) {
            self.wanted = Some((signal, now));
        }
    }

    pub(crate) fn wanted(&self, now: Time) -> Option<ArmSignal> {
        self.wanted.filter(|&(_, since)| now < since.after(LAPSES)).map(|(signal, _)| signal)
    }

    /// The games have been told to play the gesture of the signal that he wanted to give.
    pub(crate) fn has_signalled(&mut self, now: Time) {
        (self.wanted, self.signalled) = (None, Some(now));
    }

    /// The mission has no gesture for it: it goes unsigned.
    pub(crate) fn gives_up(&mut self) {
        self.wanted = None;
    }

    pub(crate) fn plays_until(&mut self, until: Time) {
        (self.holds_until, self.sitting) = (Some(until), false);
    }

    pub(crate) fn plays_sitting_until(&mut self, until: Time) {
        (self.holds_until, self.sitting) = (Some(until), true);
    }

    pub(crate) fn plays_sitting(&self, now: Time) -> bool {
        self.sitting && self.plays(now)
    }

    /// What he played is over before its time: the games show a man who is calm no more no motion.
    pub(crate) fn breaks_off(&mut self) {
        self.holds_until = None;
    }

    pub(crate) fn plays(&self, now: Time) -> bool {
        self.holds_until.is_some_and(|until| now < until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTLES: Duration = Duration::from_secs(3);

    struct Man {
        ease: Ease,
        ms: u32,
    }

    impl Man {
        fn goes(&mut self, seconds: u32, around: Around) -> bool {
            for _ in 0..seconds * 10 {
                self.ms += 100;
                self.ease.step(Time::of_clock(self.ms), around, SETTLES);
            }
            self.ease.is_at_ease()
        }
    }

    #[test]
    fn a_signal_lapses_and_is_not_given_again_at_once() {
        let at = |s: u32| Time::of_clock(s * 1000);
        let again = Duration::from_secs(30);
        let mut gestures = Gestures::default();
        gestures.wants(ArmSignal::Come, at(10), again);
        assert_eq!((gestures.wanted(at(13)), gestures.wanted(at(14))), (Some(ArmSignal::Come), None));
        gestures.has_signalled(at(12));
        gestures.wants(ArmSignal::Halt, at(41), again);
        assert_eq!(gestures.wanted(at(41)), None);
        gestures.wants(ArmSignal::Halt, at(42), again);
        assert_eq!(gestures.wanted(at(42)), Some(ArmSignal::Halt));
    }

    #[test]
    fn he_is_at_ease_after_a_while_at_a_calm_pace_and_long_after_a_trouble() {
        let mut man = Man { ease: Ease::resting(Duration::from_secs(9)), ms: 0 };
        let quiet = Around { calm_paced: true, ..Around::default() };
        assert!(!man.goes(2, quiet));
        assert!(man.goes(2, quiet), "after three seconds");
        assert!(!man.goes(1, Around { calm_paced: false, ..quiet }), "somebody runs");
        assert!(man.goes(4, quiet));
        for trouble in [Around { danger: true, ..quiet }, Around { sensed_ms: Some(7), ..quiet }] {
            assert!(!man.goes(1, trouble), "at once: {trouble:?}");
            assert!(!man.goes(7, quiet), "{trouble:?}");
            assert!(man.goes(3, quiet), "{trouble:?}");
        }
    }
}
