//! The squad's night vision in a mission's match: what the games are told as the story gives it and takes it.

use mission::story::Goggled;
use mission_rule::{Command, Issue};

#[derive(Debug, Default)]
pub(super) struct ToldNightVision {
    /// What the games were last commanded; a match's worlds begin with none.
    told: Option<Issue>,
    /// The run that they were told in.
    restarts: u8,
}

impl ToldNightVision {
    /// The count of restarts in a world that the match trusts: a restart has taken it from the games.
    pub(super) fn seen(&mut self, restarts: u8) {
        if restarts > self.restarts {
            self.restarts = restarts;
            self.told = None;
        }
    }

    /// What the games are to be commanded, now that the story says this.
    pub(super) fn says(&mut self, word: Goggled) -> Option<Command> {
        let issue = match word {
            Goggled::Given { put_on } => Some(Issue { put_on }),
            Goggled::Taken => None,
        };
        (issue != self.told).then(|| {
            self.told = issue;
            Command::NightVision(issue)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_word_is_said_once_and_again_after_a_restart_that_took_it() {
        let mut told = ToldNightVision::default();
        let given = Goggled::Given { put_on: true };
        let command = Some(Command::NightVision(Some(Issue { put_on: true })));
        assert_eq!(told.says(Goggled::Taken), None);
        assert_eq!(told.says(given), command);
        assert_eq!(told.says(given), None);
        told.seen(1);
        assert_eq!(told.says(given), command, "the restart had taken it from the games");
        assert_eq!(told.says(Goggled::Taken), Some(Command::NightVision(None)));
        told.seen(2);
        assert_eq!(told.says(Goggled::Taken), None);
    }
}
