//! Whether the games take the players' input now, as the bots are told once a poll ([`PlayNow`]).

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
