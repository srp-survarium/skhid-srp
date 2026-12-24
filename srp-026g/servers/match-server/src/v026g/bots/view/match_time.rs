//! How far a match has come on its clock, and the end that it counts to ([`MatchTime`]).

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MatchTime {
    /// Seconds of play since the start.
    pub(crate) played_s: f32,
    /// None: nobody knows when the match ends. A mission ends with its story, which may go on past its map's match time.
    pub(crate) end: Option<KnownEnd>,
}

/// The end that a match's clock counts to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KnownEnd {
    pub(crate) left_s: f32,
    /// The whole play time.
    pub(crate) total_s: f32,
}

impl MatchTime {
    /// Whether the match is over in `ms`.
    pub(crate) fn ends_within(self, ms: u32) -> bool {
        self.left_s() * 1000.0 <= ms as f32
    }

    /// Seconds to the end, for whoever asks if there is time for something: endless when no end is known.
    pub(crate) fn left_s(self) -> f32 {
        self.end.map_or(f32::INFINITY, |end| end.left_s)
    }

    /// The share of the play time that is gone, `[0, 1]`: how late in the match it is. It is never late when no end is known.
    pub(crate) fn gone(self) -> f32 {
        match self.end {
            Some(KnownEnd { left_s, total_s }) if total_s > 0.0 => (1.0 - left_s / total_s).clamp(0.0, 1.0),
            Some(_) | None => 0.0,
        }
    }

    /// The same moment of a match that ends in `left_s`, whatever its clock counted to: the whole play time is what was played and that.
    pub(crate) fn ending_in(self, left_s: f32) -> Self {
        Self { end: Some(KnownEnd { left_s, total_s: self.played_s + left_s }), ..self }
    }
}

#[cfg(test)]
impl MatchTime {
    /// `left_s` before the end of a match of `total_s`.
    pub(crate) fn before_the_end(left_s: f32, total_s: f32) -> Self {
        Self { played_s: total_s - left_s, end: Some(KnownEnd { left_s, total_s }) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_without_a_known_end_is_never_late_and_always_has_time() {
        let endless = MatchTime { played_s: 5_000.0, end: None };
        assert_eq!((endless.left_s(), endless.gone(), endless.ends_within(u32::MAX)), (f32::INFINITY, 0.0, false));
        let late = MatchTime::before_the_end(90.0, 900.0);
        assert_eq!((late.played_s, late.left_s(), late.gone()), (810.0, 90.0, 0.9));
        assert_eq!([89_999, 90_000].map(|ms| late.ends_within(ms)), [false, true]);
        assert_eq!(MatchTime::before_the_end(0.0, 0.0).gone(), 0.0);
    }

    /// Sudden death's 180 s begin at 875 s of a match of 900: 720 s would be a time long gone.
    #[test]
    fn what_was_played_does_not_hang_on_the_end() {
        let sudden_death = MatchTime::before_the_end(25.0, 900.0).ending_in(180.0);
        assert_eq!((sudden_death.played_s, sudden_death.left_s()), (875.0, 180.0));
        assert_eq!(sudden_death.gone(), 1.0 - 180.0 / 1_055.0);
    }
}
