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

/// A played round's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoundClock {
    /// The dead of both teams come back together at `next_wave`, match ms, and every `every_ms` after it: the small number beside the
    /// match time.
    Regular { next_wave: u32, every_ms: u32 },
    /// Sudden death, until `until`, match ms: nobody comes back. `alive`: by team, those still in, which the score bar shows now alone.
    SuddenDeath { until: u32, alive: [u8; 2] },
}

/// Between two rounds: "Round restarts in", the fade, the countdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RestartShown {
    pub(crate) step: RestartStep,
    /// When this step ends, match ms.
    pub(crate) until: u32,
    /// What the screen says comes after the restart.
    pub(crate) then: Then,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestartStep {
    /// Decided: play goes on, and nobody comes back.
    Decided,
    /// The screen is black. At its end everyone, alive or dead, stands at a spawn point.
    Fade,
    /// Everyone stands at a spawn point. The round begins at its end.
    Countdown,
}

/// What comes after a restart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Then {
    Round,
    SuddenDeath,
    End,
}

/// Whether the games take the players' input now. A poll makes it once ([`play_now`]) and hands it to its steps. A step that is
/// about one bot asks [`Bot::may_act`](super::super::Bot::may_act), which reads it; the commanders' clock asks [`Self::opens`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayNow {
    /// Before the match's go, when the game holds the players where they stand, and after its end. The bots rest and choose no
    /// kit. Before the go each side's commander opens once.
    Off,
    /// The players play, and the bots with them.
    On,
}

impl PlayNow {
    /// Whether a commander's pass now is an opening one: the plays are chosen while the bots rest.
    pub(crate) fn opens(self) -> bool {
        match self {
            Self::Off => true,
            Self::On => false,
        }
    }
}

/// `match_runs`: the game's time rule runs ([`super::Clock::match_runs`]).
pub(crate) fn play_now(match_runs: bool) -> PlayNow {
    if match_runs { PlayNow::On } else { PlayNow::Off }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bots_play_while_the_match_runs_and_the_commanders_open_while_it_does_not() {
        assert_eq!([false, true].map(play_now), [PlayNow::Off, PlayNow::On]);
        assert_eq!([PlayNow::Off, PlayNow::On].map(PlayNow::opens), [true, false]);
    }
}
