//! Freeze Tag: who is frozen, what the round does, and the mode's own
//! messages. The game tells all of it every frame, so its times do not run
//! on between two calls.
use super::round;
use super::timed::Timed;
use super::values::{Goal, Millis, Places, Points, Seconds, Span, goal};
use crate::Value;
use crate::native::hud::read::{at_most, exactly, uint};
use crate::ui::Moment;
use ui_model::{Fault, Reply};

/// A popup is fully shown for this long.
const POPUP: Millis = Millis::new(4000);

/// How far a thaw is, 0 to 100.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Percent(u8);

impl Percent {
    pub fn get(self) -> u8 {
        self.0
    }
}

/// The viewed player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Viewed {
    /// Up, and thawing a teammate or not.
    Free { thawing: Option<Percent> },
    /// Frozen, as far thawed by a teammate, and the time to the thaw that
    /// needs none.
    Frozen { thawed: Percent, alone: Millis },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Outcome {
    Won,
    Lost,
    Drawn,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    Playing,
    MatchOver(Outcome),
    /// The next round begins after the time left.
    RoundOver {
        outcome: Outcome,
        left: Millis,
    },
    Fade(Span),
    Countdown(Span),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Report {
    pub viewed: Viewed,
    pub phase: Phase,
}

impl Report {
    /// Plain play, before the first call.
    const NEW: Self = Self {
        viewed: Viewed::Free { thawing: None },
        phase: Phase::Playing,
    };

    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        let [frozen, thawed, status, left, thaw, alone, whole] = exactly(args)?;
        let thaw = uint(thaw)?;
        let thawed = at_most(thawed, thaw)?;
        let percent = Percent(
            (u64::from(thawed) * 100)
                .checked_div(u64::from(thaw))
                .ok_or(Fault::Argument)? as u8,
        );
        let alone = Millis::parse(alone)?;
        let viewed = match (uint(frozen)?, alone.get()) {
            (0, 0) => Viewed::Free {
                thawing: (thawed > 0).then_some(percent),
            },
            (1, 1..) => Viewed::Frozen {
                thawed: percent,
                alone,
            },
            _ => return Err(Fault::Argument),
        };
        let time = Span::parse(left, whole)?;
        let outcome = |status| match status {
            0 => Outcome::Won,
            1 => Outcome::Lost,
            _ => Outcome::Drawn,
        };
        let phase = match uint(status)? {
            0 if time.whole() == Millis::default() => Phase::Playing,
            status @ 1..=3 => Phase::MatchOver(outcome(status - 1)),
            status @ 4..=6 => Phase::RoundOver {
                outcome: outcome(status - 4),
                left: time.left(),
            },
            7 => Phase::Fade(time),
            8 => Phase::Countdown(time),
            _ => return Err(Fault::Argument),
        };
        Ok(Self { viewed, phase })
    }

    fn verdict(&self) -> Option<Verdict> {
        match self.phase {
            Phase::MatchOver(outcome) => Some(Verdict::Match(outcome)),
            Phase::RoundOver { outcome, left } => Some(Verdict::Round {
                outcome,
                next: left.seconds_up(),
            }),
            Phase::Playing | Phase::Fade(_) | Phase::Countdown(_) => None,
        }
    }
}

/// What stands in the use prompt's place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Line {
    Frozen { thawed: Percent, alone: Millis },
    Thawing(Percent),
    Countdown(Millis),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Verdict {
    Match(Outcome),
    Round { outcome: Outcome, next: Seconds },
}

/// The last one of a team who still fights: the other team sees him on its
/// maps a while after his team is down to him.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reveal {
    In(Millis),
    Done,
}

/// Whose reveal it is, as the viewed player reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Who {
    Viewer,
    Teammate,
    Enemy,
}

/// Both sides' reveals, the own one first.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Reveals([Option<(Who, Reveal)>; 2]);

impl Reveals {
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        let [own, own_left, enemy, enemy_left] = exactly(args)?;
        let side = |who, left: &Value| {
            let left = Millis::parse(left)?;
            match (who, left.get()) {
                (None, 0) => Ok(None),
                (None, _) => Err(Fault::Argument),
                (Some(who), 0) => Ok(Some((who, Reveal::Done))),
                (Some(who), _) => Ok(Some((who, Reveal::In(left)))),
            }
        };
        let own = match uint(own)? {
            0 => None,
            1 => Some(Who::Viewer),
            2 => Some(Who::Teammate),
            _ => return Err(Fault::Argument),
        };
        let enemy = match uint(enemy)? {
            0 => None,
            3 => Some(Who::Enemy),
            _ => return Err(Fault::Argument),
        };
        Ok(Self([side(own, own_left)?, side(enemy, enemy_left)?]))
    }

    /// The lines of one popup: of each side that begins to count down, and
    /// of each whose last one is revealed. The frames between say nothing.
    fn news(self, before: Self) -> Vec<Revealed> {
        self.0
            .into_iter()
            .zip(before.0)
            .filter_map(|(now, before)| {
                let (who, reveal) = now?;
                let said = matches!(
                    (reveal, before),
                    (Reveal::In(_), Some((_, Reveal::In(_))))
                        | (Reveal::Done, Some((_, Reveal::Done)))
                );
                (!said).then_some(Revealed {
                    who,
                    after: match reveal {
                        Reveal::In(left) => Some(rounded(left)),
                        Reveal::Done => None,
                    },
                })
            })
            .collect()
    }
}

/// To the nearest second, and never none.
fn rounded(left: Millis) -> Seconds {
    Seconds::new((left.get() / 1000 + u32::from(left.get() % 1000 >= 500)).max(1))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Revealed {
    pub who: Who,
    /// Without it he is on the map now.
    pub after: Option<Seconds>,
}

/// The mode's own message, beside the game's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Message {
    /// Held while the round or the match stands decided.
    Verdict(Verdict),
    /// A line a side, the own one first.
    Reveals(Vec<Revealed>),
}

/// What a call changed of what shows.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) struct Changed {
    pub line: bool,
    pub black: bool,
    /// Another message was told.
    pub message: bool,
    /// The viewed player froze.
    pub froze: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct FreezeTag {
    /// The round wins of a match, once told.
    wins: Option<Goal>,
    report: Report,
    frozen: Places,
    revealed: Places,
    reveals: Reveals,
    message: Option<Timed<Message>>,
}

impl FreezeTag {
    pub(super) fn new() -> Self {
        Self {
            wins: None,
            report: Report::NEW,
            frozen: Places::default(),
            revealed: Places::default(),
            reveals: Reveals::default(),
            message: None,
        }
    }

    pub(super) fn play_to(&mut self, wins: Goal) {
        self.wins = Some(wins);
    }

    pub(super) fn report(&mut self, report: Report, now: Moment) -> Changed {
        let before = std::mem::replace(&mut self.report, report);
        let is_frozen = |report: &Report| matches!(report.viewed, Viewed::Frozen { .. });
        Changed {
            line: line(&before) != self.line(),
            black: black(&before) != self.black(),
            message: self.decide(before.verdict(), now),
            // The last freeze of a round is heard too.
            froze: is_frozen(&report) && !is_frozen(&before),
        }
    }

    /// Whether a verdict was told: its seconds follow it, and a popup in its
    /// place gives way. One that is over fades by the clock.
    fn decide(&mut self, before: Option<Verdict>, now: Moment) -> bool {
        let shows = |verdict| {
            self.message
                .as_ref()
                .is_some_and(|shown| *shown.content() == Message::Verdict(verdict))
        };
        match (self.report.verdict(), before) {
            (Some(verdict), _) if !shows(verdict) => {
                self.say(Message::Verdict(verdict), None, now);
                true
            }
            (None, Some(verdict)) if shows(verdict) => {
                if let Some(shown) = &mut self.message {
                    shown.end(now);
                }
                false
            }
            _ => false,
        }
    }

    fn say(&mut self, message: Message, hold: Option<Millis>, now: Moment) {
        self.message = Some(Timed::show(self.message.as_ref(), message, hold, now));
    }

    /// Whether a popup came of it. One told while another shows takes its
    /// place with a full hold.
    pub(super) fn reveal(&mut self, reveals: Reveals, now: Moment) -> bool {
        let news = reveals.news(std::mem::replace(&mut self.reveals, reveals));
        let any = !news.is_empty();
        if any {
            self.say(Message::Reveals(news), Some(POPUP), now);
        }
        any
    }

    /// Whether the set is another.
    pub(super) fn freeze(&mut self, places: Places) -> bool {
        std::mem::replace(&mut self.frozen, places) != places
    }

    /// Whether the set is another.
    pub(super) fn mark(&mut self, places: Places) -> bool {
        std::mem::replace(&mut self.revealed, places) != places
    }

    /// Whether its message ended.
    pub(super) fn frame(&mut self, now: Moment) -> bool {
        self.message.take_if(|message| message.over(now)).is_some()
    }

    pub fn wins(&self) -> Option<Goal> {
        self.wins
    }

    pub fn frozen(&self) -> Places {
        self.frozen
    }

    pub fn revealed(&self) -> Places {
        self.revealed
    }

    pub fn message(&self) -> Option<&Timed<Message>> {
        self.message.as_ref()
    }

    pub fn line(&self) -> Option<Line> {
        line(&self.report)
    }

    pub(super) fn black(&self) -> f64 {
        black(&self.report)
    }
}

/// Plain play leaves the prompt to the game, and a verdict is a message.
fn line(report: &Report) -> Option<Line> {
    match (report.phase, report.viewed) {
        (Phase::Countdown(time), _) => Some(Line::Countdown(time.left())),
        (Phase::Playing, Viewed::Frozen { thawed, alone }) => Some(Line::Frozen { thawed, alone }),
        (Phase::Playing, Viewed::Free { thawing }) => thawing.map(Line::Thawing),
        (Phase::MatchOver(_) | Phase::RoundOver { .. } | Phase::Fade(_), _) => None,
    }
}

fn black(report: &Report) -> f64 {
    match report.phase {
        Phase::Fade(time) => round::falling(time),
        Phase::Countdown(time) => round::lifting(time),
        Phase::Playing | Phase::MatchOver(_) | Phase::RoundOver { .. } => 0.,
    }
}

/// The two counts and the wins they go to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Score {
    pub points: Points,
    pub wins: Goal,
}

impl Score {
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        let [own, enemy, wins] = exactly(args)?;
        let wins = goal(wins)?;
        Ok(Self {
            points: Points {
                own: at_most(own, wins.get())?,
                enemy: at_most(enemy, wins.get())?,
            },
            wins,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::ms;
    use super::*;
    use crate::native::hud::read::testing::numbers;

    const PLAY: [f64; 7] = [0., 0., 0., 0., 4000., 0., 0.];
    const FROZEN: [f64; 7] = [1., 0., 0., 0., 4000., 65_500., 0.];

    fn report(values: [f64; 7]) -> Report {
        Report::parse(&numbers(&values)).unwrap()
    }

    fn status(status: f64, left: f64, whole: f64) -> Report {
        report([0., 0., status, left, 4000., 0., whole])
    }

    fn reveals(values: [f64; 4]) -> Reply<Reveals> {
        Reveals::parse(&numbers(&values))
    }

    #[test]
    fn the_viewed_player_and_the_round_are_read_whole_or_refused() {
        assert_eq!(report(PLAY), Report::NEW);
        assert_eq!(
            report([1., 3999., 0., 0., 4000., 1., 0.]).viewed,
            Viewed::Frozen {
                thawed: Percent(99),
                alone: Millis::new(1)
            }
        );
        // A thaw that just began has its line and no bar yet.
        assert_eq!(
            report([0., 10., 0., 0., 4000., 0., 0.]).viewed,
            Viewed::Free {
                thawing: Some(Percent(0))
            }
        );
        for values in [
            [2., 0., 0., 0., 4000., 1., 0.],
            [1., 0., 0., 0., 4000., 0., 0.],
            [0., 0., 0., 0., 4000., 1., 0.],
            [0., 4001., 0., 0., 4000., 0., 0.],
            [0., 0., 0., 0., 0., 0., 0.],
            [0., 0., 9., 0., 4000., 0., 0.],
            [0., 0., 0., 5., 4000., 0., 5.],
            [0., 0., 7., 1001., 4000., 0., 1000.],
            [0., 0.5, 0., 0., 4000., 0., 0.],
        ] {
            let parsed = Report::parse(&numbers(&values));
            assert_eq!(parsed, Err(Fault::Argument), "{values:?}");
        }
        // The sender always gives the whole length.
        assert_eq!(Report::parse(&numbers(&PLAY[..6])), Err(Fault::Argument));

        let score = |values: &[f64]| Score::parse(&numbers(values));
        assert!(score(&[1., 5., 5.]).is_ok());
        for values in [&[6., 1., 5.][..], &[0., 0., 0.], &[1., 2.]] {
            assert_eq!(score(values), Err(Fault::Argument), "{values:?}");
        }
        for values in [
            [3., 0., 0., 0.],
            [0., 0., 1., 0.],
            [0., 0., 2., 0.],
            [0., 5., 0., 0.],
            [0., 0., 0., 5.],
        ] {
            assert_eq!(reveals(values), Err(Fault::Argument), "{values:?}");
        }
    }

    #[test]
    fn the_line_is_empty_in_plain_play_and_while_a_verdict_stands() {
        let line = |values| line(&report(values));
        assert_eq!(line(PLAY), None);
        assert_eq!(
            line(FROZEN),
            Some(Line::Frozen {
                thawed: Percent(0),
                alone: Millis::new(65_500)
            })
        );
        assert_eq!(
            line([0., 2000., 0., 0., 4000., 0., 0.]),
            Some(Line::Thawing(Percent(50)))
        );
        // A frozen player reads the countdown, and nothing in the others.
        assert_eq!(
            line([1., 0., 8., 4200., 4000., 9., 5000.]),
            Some(Line::Countdown(Millis::new(4200)))
        );
        for status in [1., 4., 7.] {
            assert_eq!(line([1., 0., status, 500., 4000., 9., 1000.]), None);
        }
    }

    #[test]
    fn a_freeze_is_heard_once_also_the_one_that_ends_the_round() {
        let mut state = FreezeTag::new();
        assert!(!state.report(report(PLAY), ms(0)).froze);
        assert!(state.report(report(FROZEN), ms(10)).froze);
        assert!(!state.report(report(FROZEN), ms(20)).froze);
        assert!(!state.report(report(PLAY), ms(30)).froze);
        let last = report([1., 0., 5., 3000., 4000., 9., 3000.]);
        let changed = state.report(last, ms(40));
        assert!(changed.froze && changed.message);
    }

    #[test]
    fn a_verdict_is_held_with_its_seconds_and_fades_when_the_round_goes_on() {
        let mut state = FreezeTag::new();
        let shown = |state: &FreezeTag| match state.message()?.content() {
            Message::Verdict(verdict) => Some(*verdict),
            Message::Reveals(_) => panic!("a popup"),
        };
        let round = |next| {
            Some(Verdict::Round {
                outcome: Outcome::Won,
                next: Seconds::new(next),
            })
        };
        assert!(state.report(status(4., 3000., 3000.), ms(0)).message);
        assert_eq!(shown(&state), round(3));
        assert!(!state.report(status(4., 2001., 3000.), ms(999)).message);
        assert!(state.report(status(4., 2000., 3000.), ms(1000)).message);
        assert_eq!(shown(&state), round(2));
        // Another second is no new message: no dip of its alpha.
        assert_eq!(state.message().unwrap().alpha(ms(1000)), 1.);

        assert!(!state.report(status(7., 1000., 1000.), ms(3000)).message);
        assert_eq!(state.message().unwrap().alpha(ms(3250)), 0.5);
        assert!(!state.report(status(7., 700., 1000.), ms(3300)).message);
        assert!(!state.frame(ms(3499)));
        assert!(state.frame(ms(3500)));
        assert_eq!(state.message(), None);

        // The match's stands for as long as it is told.
        assert!(state.report(status(2., 0., 0.), ms(4000)).message);
        assert!(!state.frame(ms(400_000)));
        assert_eq!(shown(&state), Some(Verdict::Match(Outcome::Lost)));
    }

    #[test]
    fn a_side_pops_up_when_it_begins_to_count_and_when_it_is_revealed() {
        let mut state = FreezeTag::new();
        let mut tell = |values, at| {
            state.reveal(reveals(values).unwrap(), ms(at)).then(|| {
                match state.message().unwrap().content() {
                    Message::Reveals(lines) => lines
                        .iter()
                        .map(|line| (line.who, line.after.map(Seconds::get)))
                        .collect::<Vec<_>>(),
                    Message::Verdict(_) => panic!("a verdict"),
                }
            })
        };
        use Who::{Enemy, Teammate, Viewer};
        assert_eq!(tell([0., 0., 0., 0.], 0), None);
        assert_eq!(
            tell([0., 0., 3., 14_980.], 0),
            Some(vec![(Enemy, Some(15))])
        );
        assert_eq!(tell([0., 0., 3., 13_900.], 1080), None);
        assert_eq!(
            tell([2., 14_499., 3., 9000.], 5980),
            Some(vec![(Teammate, Some(14))])
        );
        // The viewed player changed, not the side.
        assert_eq!(tell([1., 7400., 3., 1900.], 13_080), None);
        assert_eq!(tell([1., 5500., 3., 0.], 14_980), Some(vec![(Enemy, None)]));
        assert_eq!(tell([1., 5400., 3., 0.], 15_080), None);
        // The game says it only for a while: no news when it stops.
        assert_eq!(tell([0., 0., 0., 0.], 18_000), None);
        // A thaw, then down to one again. A late joiner reads the rest.
        assert_eq!(
            tell([2., 400., 3., 0.], 20_000),
            Some(vec![(Teammate, Some(1)), (Enemy, None)])
        );
        assert_eq!(tell([1., 0., 0., 0.], 20_400), Some(vec![(Viewer, None)]));

        // It is fully shown for four seconds after its rise.
        let popup = state.message().unwrap();
        assert_eq!(popup.alpha(ms(24_400)), 1.);
        assert!(popup.over(ms(24_900)));
    }

    #[test]
    fn a_verdict_takes_a_popups_place() {
        let mut state = FreezeTag::new();
        assert!(state.reveal(reveals([0., 0., 3., 15_000.]).unwrap(), ms(0)));
        assert!(state.report(status(6., 3000., 3000.), ms(250)).message);
        let shown = state.message().unwrap();
        assert!(matches!(shown.content(), Message::Verdict(_)));
        assert_eq!(shown.alpha(ms(250)), 0.5, "from the popup's");
        // A popup over a verdict that ends is not ended with it.
        assert!(state.reveal(reveals([1., 0., 3., 14_000.]).unwrap(), ms(300)));
        assert!(!state.report(report(PLAY), ms(310)).message);
        assert_eq!(state.message().unwrap().alpha(ms(2000)), 1.);
    }
}
