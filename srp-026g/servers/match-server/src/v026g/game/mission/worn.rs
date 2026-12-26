//! What the mission's men wear on their backs in a mission's match: the games are told who does, as the story has it.

use mission_rule::{Command, Places};

#[derive(Debug, Default)]
pub(super) struct ToldWorn {
    /// Whose backs the games were last commanded to show with the bag; a match's worlds begin with none.
    told: Places,
    /// The run that they were told in.
    restarts: u8,
}

impl ToldWorn {
    /// The count of restarts in a world that the match trusts: a restart has taken it all from the games.
    pub(super) fn seen(&mut self, restarts: u8) {
        if restarts > self.restarts {
            self.restarts = restarts;
            self.told = Places::NONE;
        }
    }

    /// What the games are to be commanded, now that these places wear the bag.
    pub(super) fn says(&mut self, wearing: Places) -> Option<Command> {
        (wearing != self.told).then(|| {
            self.told = wearing;
            Command::BagsOn(wearing)
        })
    }
}

#[cfg(test)]
mod tests {
    use mission_rule::Place;

    use super::*;

    #[test]
    fn each_change_is_said_once_and_again_after_a_restart_that_took_it() {
        let worn: Places = Place::new(5).into_iter().collect();
        let mut told = ToldWorn::default();
        assert_eq!(told.says(Places::NONE), None);
        assert_eq!(told.says(worn), Some(Command::BagsOn(worn)));
        assert_eq!(told.says(worn), None);
        told.seen(1);
        assert_eq!(told.says(worn), Some(Command::BagsOn(worn)), "the restart had taken it from the games");
        assert_eq!(told.says(Places::NONE), Some(Command::BagsOn(Places::NONE)));
    }
}
