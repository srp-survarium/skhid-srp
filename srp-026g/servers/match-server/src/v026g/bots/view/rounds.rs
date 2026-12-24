//! A match of rounds as the screen shows it ([`RoundShown`]), and whether the games take the players' input now, as the bots are told
//! once a poll ([`PlayNow`]).

/// A match of rounds as the screen shows it. `P`: what the mode shows of a round while it is played. What every mode of rounds has is
/// named for rounds and not for a mode: Artifact Hunt's restart is Freeze Tag's too (`artefact_hunt_rule::Restart`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RoundShown<P> {
    /// The match's first round has not begun.
    NotBegun,
    /// A round is played.
    Play { clock: RoundClock, of: P },
    /// A round was decided, and what the screen says comes next is on its way.
    Restart(RestartShown),
    /// The match is over.
    Over,
}

impl<P> RoundShown<P> {
    /// Whether everyone, alive or dead, was put at a spawn point between this picture and `next`, a later world's: the fade ended between
    /// the two, whichever of its steps no world showed.
    pub(crate) fn placed_anew_by(&self, next: &Self) -> bool {
        use RestartStep::{Countdown, Decided, Fade};
        let countdown = matches!(next, Self::Restart(RestartShown { step: Countdown { .. }, .. }));
        match self {
            Self::Play { .. } => countdown,
            Self::Restart(RestartShown { step: Decided | Fade, .. }) => countdown || matches!(next, Self::Play { .. }),
            Self::Restart(RestartShown { step: Countdown { .. }, .. }) | Self::NotBegun | Self::Over => false,
        }
    }

    /// The time left on sudden death's own clock at `now`, ms, which the screen shows in place of the match's from the countdown to it on;
    /// none in a regular round, whose clock is the match's.
    pub(crate) fn sudden_death_left_ms(&self, now: u32) -> Option<u32> {
        match self {
            Self::Play { clock: RoundClock::SuddenDeath { until }, .. } => Some(until.saturating_sub(now)),
            Self::Restart(RestartShown { step: RestartStep::Countdown { next: NextRound::SuddenDeath { left_ms } }, .. }) => Some(*left_ms),
            Self::Play { clock: RoundClock::Regular { .. }, .. }
            | Self::Restart(RestartShown {
                step: RestartStep::Decided | RestartStep::Fade | RestartStep::Countdown { next: NextRound::Regular },
                ..
            })
            | Self::NotBegun
            | Self::Over => None,
        }
    }

    /// Whether the players are held at the moment `at`, match ms, by this picture alone: through a restart's fade and its countdown. It never
    /// opens play before a countdown's shown end: past the end of a step before it they stay held until a world shows more.
    pub(crate) fn held_at(&self, at: u32) -> bool {
        match self {
            Self::Restart(RestartShown { step, until }) => match step {
                RestartStep::Decided => at >= *until,
                RestartStep::Fade => true,
                RestartStep::Countdown { .. } => at < *until,
            },
            Self::NotBegun | Self::Play { .. } | Self::Over => false,
        }
    }
}

/// A played round's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoundClock {
    /// The dead of both teams come back together at `next_wave`, match ms, and every `every_ms` after it: the small number beside the
    /// match time.
    Regular { next_wave: u32, every_ms: u32 },
    /// Sudden death, until `until`, match ms: nobody comes back.
    SuddenDeath { until: u32 },
}

impl RoundClock {
    /// When one who died at `died`, match ms, is back: with the wave the clock counted to then, however near it was. None in sudden death.
    pub(crate) fn back_at(self, died: u32) -> Option<u32> {
        match self {
            Self::Regular { next_wave, every_ms } => {
                // The waves are `every_ms` apart; the one after `died` lies whole waves before the next one, or after it.
                let to_wave = (i64::from(next_wave) - i64::from(died) - 1).rem_euclid(i64::from(every_ms)) + 1;
                u32::try_from(i64::from(died) + to_wave).ok()
            }
            Self::SuddenDeath { .. } => None,
        }
    }
}

/// Between two rounds: "Round restarts in", the fade, the countdown; the match's end comes the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RestartShown {
    pub(crate) step: RestartStep,
    /// When this step ends, match ms.
    pub(crate) until: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestartStep {
    /// Decided: play goes on, and nobody comes back.
    Decided,
    /// The screen is black. At its end everyone, alive or dead, stands at a spawn point.
    Fade,
    /// Everyone stands at a spawn point. The `next` round begins at its end, and each side opens it now.
    Countdown { next: NextRound },
}

/// The round a countdown counts to, as the screen says it by then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NextRound {
    Regular,
    /// `left_ms`: what its clock shows, which stands at the whole of it almost to the countdown's end.
    SuddenDeath { left_ms: u32 },
}

/// Whether the games take the players' input now. A poll makes it once ([`play_now`]) and hands it to its steps. A step that is
/// about one bot asks [`Bot::may_act`](super::super::Bot::may_act), which reads it; the commanders' clock asks [`Self::opens`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayNow {
    /// Before the match's go, when the game holds the players where they stand, and after its end. The bots rest and choose no
    /// kit. Before the go each side's commander opens once.
    Off,
    /// A round's fade and countdown: a player's own game makes no input, and the match would take a bot's. The bots rest and choose no
    /// kit. Once everyone stands at a spawn point each side's commander opens the round once.
    Held,
    /// The players play, and the bots with them.
    On,
}

impl PlayNow {
    /// Whether a commander's pass now is an opening one: the plays are chosen while the bots rest.
    pub(crate) fn opens(self) -> bool {
        match self {
            Self::Off | Self::Held => true,
            Self::On => false,
        }
    }
}

/// `match_runs`: the game's time rule runs ([`super::Clock::match_runs`]), which a round's restart does not stop. `round`: where the match
/// stands by the newest world, in a mode of rounds. Until a world shows the first round the match's go is the round's.
pub(super) fn play_now<P>(match_runs: bool, round: Option<&RoundShown<P>>, now: u32) -> PlayNow {
    match (match_runs, round) {
        (false, _) | (true, Some(RoundShown::Over)) => PlayNow::Off,
        (true, Some(round)) if round.held_at(now) => PlayNow::Held,
        (true, None | Some(RoundShown::NotBegun | RoundShown::Play { .. } | RoundShown::Restart(_))) => PlayNow::On,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A death comes back with the next wave after it, the one of its own moment not among them; whichever wave the clock counts to by then.
    #[test]
    fn the_dead_come_back_with_the_wave_their_clock_counted_to() {
        for next_wave in [40_000, 60_000, 100_000] {
            let clock = RoundClock::Regular { next_wave, every_ms: 20_000 };
            for (died, back) in [(20_001, 40_000), (39_999, 40_000), (40_000, 60_000), (40_001, 60_000), (99_000, 100_000)] {
                assert_eq!(clock.back_at(died), Some(back), "died at {died}, the clock counts to {next_wave}");
            }
        }
        assert_eq!(RoundClock::SuddenDeath { until: 90_000 }.back_at(50_000), None);
    }

    #[test]
    fn the_bots_play_while_the_match_runs_and_the_commanders_open_while_it_does_not() {
        assert_eq!([false, true].map(|runs| play_now::<()>(runs, None, 5_000)), [PlayNow::Off, PlayNow::On]);
        assert_eq!([PlayNow::Off, PlayNow::Held, PlayNow::On].map(PlayNow::opens), [true, true, false]);
    }

    const REGULAR: RoundShown<()> = RoundShown::Play { clock: RoundClock::Regular { next_wave: 20_000, every_ms: 20_000 }, of: () };
    const SUDDEN: RoundShown<()> = RoundShown::Play { clock: RoundClock::SuddenDeath { until: 90_000 }, of: () };
    const COUNTDOWN: RestartStep = RestartStep::Countdown { next: NextRound::Regular };

    fn restart(step: RestartStep, until: u32) -> RoundShown<()> {
        RoundShown::Restart(RestartShown { step, until })
    }

    /// A round's restart, by a picture that may be old: the players play on for the first three seconds, are held through the fade and the
    /// countdown, and go at the end the countdown told. No picture opens play sooner; a match that does not run holds nobody.
    #[test]
    fn the_players_are_held_from_the_fade_to_the_countdowns_shown_end() {
        use PlayNow::{Held, Off, On};
        use RestartStep::{Decided, Fade};
        for (round, now, play) in [
            (RoundShown::NotBegun, 5_000, On),
            (REGULAR, 25_000, On),
            (SUDDEN, 95_000, On),
            (restart(Decided, 10_000), 9_999, On),
            (restart(Decided, 10_000), 10_000, Held),
            (restart(Decided, 10_000), 17_000, Held),
            (restart(Fade, 11_000), 10_500, Held),
            (restart(Fade, 11_000), 17_000, Held),
            (restart(COUNTDOWN, 16_000), 15_999, Held),
            (restart(COUNTDOWN, 16_000), 16_000, On),
            (RoundShown::Over, 20_000, Off),
        ] {
            assert_eq!(play_now(true, Some(&round), now), play, "{round:?} at {now}");
            assert_eq!(play_now(false, Some(&round), now), Off, "{round:?} at {now}, the match does not run");
        }
    }

    /// Everyone stands at a spawn point from the fade's end on: told once a restart, also where the worlds skip a step.
    #[test]
    fn a_restart_places_everyone_anew_once() {
        use RestartStep::{Decided, Fade};
        let (decided, fade, countdown) = (restart(Decided, 10_000), restart(Fade, 11_000), restart(COUNTDOWN, 16_000));
        let times = |worlds: &[RoundShown<()>]| worlds.windows(2).filter(|two| two[0].placed_anew_by(&two[1])).count();
        for worlds in [
            &[REGULAR, decided, fade, countdown, countdown, REGULAR][..],
            &[REGULAR, decided, countdown, REGULAR],
            &[REGULAR, fade, SUDDEN],
            &[REGULAR, countdown, REGULAR],
            &[decided, REGULAR, REGULAR],
        ] {
            assert_eq!(times(worlds), 1, "{worlds:?}");
        }
        for worlds in [&[RoundShown::NotBegun, REGULAR, REGULAR][..], &[REGULAR, decided, decided, fade, fade], &[decided, RoundShown::Over]] {
            assert_eq!(times(worlds), 0, "{worlds:?}");
        }
    }

    /// ... from the countdown to it on.
    #[test]
    fn sudden_death_alone_has_a_clock_of_its_own() {
        assert_eq!([30_000, 95_000].map(|now| SUDDEN.sudden_death_left_ms(now)), [Some(60_000), Some(0)]);
        let to_it = restart(RestartStep::Countdown { next: NextRound::SuddenDeath { left_ms: 180_000 } }, 10_000);
        assert_eq!(to_it.sudden_death_left_ms(5_000), Some(180_000));
        for round in [RoundShown::NotBegun, REGULAR, restart(RestartStep::Decided, 10_000), restart(COUNTDOWN, 10_000), RoundShown::Over] {
            assert_eq!(round.sudden_death_left_ms(5_000), None, "{round:?}");
        }
    }
}
