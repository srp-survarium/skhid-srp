//! A text over the middle of the screen for a while: half a second in, its
//! hold, half a second out.
use super::values::Millis;
use crate::ui::Moment;

const FADE: Millis = Millis::new(500);

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Timed<T> {
    content: T,
    told: Moment,
    /// Its alpha when it was told: one told over another goes on from there.
    from: f64,
    /// When its fade out begins. Without one it stays.
    until: Option<Moment>,
}

impl<T> Timed<T> {
    /// Told now in the place of `before`, with its whole hold again.
    pub(super) fn show(
        before: Option<&Self>,
        content: T,
        hold: Option<Millis>,
        now: Moment,
    ) -> Self {
        Self {
            content,
            told: now,
            from: before.map_or(0., |before| before.alpha(now)),
            until: hold.map(|hold| hold.past(now)),
        }
    }

    pub fn content(&self) -> &T {
        &self.content
    }

    pub fn alpha(&self, now: Moment) -> f64 {
        let rising = self.from + Millis::between(self.told, now).part_of(FADE);
        let falling = self
            .until
            .map_or(1., |until| 1. - Millis::between(until, now).part_of(FADE));
        rising.min(falling).clamp(0., 1.)
    }

    /// One that fades already goes on fading.
    pub(super) fn end(&mut self, now: Moment) {
        self.until = Some(self.until.map_or(now, |until| until.min(now)));
    }

    pub(super) fn over(&self, now: Moment) -> bool {
        self.until
            .is_some_and(|until| Millis::between(until, now) >= FADE)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::ms;
    use super::*;

    #[test]
    fn a_message_comes_in_holds_and_goes() {
        let first = Timed::show(None, "one", Some(Millis::new(4000)), ms(1000));
        let alpha = |at| first.alpha(ms(at));
        assert_eq!((alpha(1000), alpha(1250), alpha(1500)), (0., 0.5, 1.));
        assert_eq!((alpha(5000), alpha(5250), alpha(5500)), (1., 0.5, 0.));
        assert!(!first.over(ms(5499)) && first.over(ms(5500)));

        // Told again while it fades out: from its alpha, with a full hold.
        let again = Timed::show(Some(&first), "two", Some(Millis::new(4000)), ms(5250));
        assert_eq!((again.alpha(ms(5250)), again.alpha(ms(5500))), (0.5, 1.));
        assert_eq!(again.alpha(ms(9250)), 1.);
        assert!(!again.over(ms(9700)) && again.over(ms(9750)));
    }

    #[test]
    fn a_message_without_an_end_stays_until_it_is_ended_once() {
        let mut held = Timed::show(None, "held", None, ms(0));
        assert!(!held.over(ms(3_600_000)));
        held.end(ms(10_000));
        held.end(ms(10_250));
        assert_eq!(held.alpha(ms(10_250)), 0.5);
        assert!(held.over(ms(10_500)));
    }
}
