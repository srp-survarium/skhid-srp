//! The squad's night vision in a mission's match: what the games are told as the story gives it and takes it, and who
//! has his goggles down, as each player's game says.

use mission::story::Goggled;
use mission_rule::{Command, GogglesBook, Issue, Place, Places};

#[derive(Debug, Default)]
pub(super) struct ToldNightVision {
    /// What the games were last commanded; a match's worlds begin with none.
    told: Option<Issue>,
    /// The run that they were told in.
    restarts: u8,
    goggles: GogglesBook,
}

impl ToldNightVision {
    /// The count of restarts in a world that the match trusts: a restart has taken it all from the games.
    pub(super) fn seen(&mut self, restarts: u8) {
        if restarts > self.restarts {
            self.restarts = restarts;
            self.told = None;
            self.goggles = GogglesBook::default();
        }
    }

    /// What the games are to be commanded, now that the story says this.
    pub(super) fn says(&mut self, word: Goggled) -> Option<Command> {
        let issue = match word {
            Goggled::Given { put_on } => Some(Issue { put_on }),
            Goggled::Taken => None,
        };
        if issue == self.told {
            return None;
        }
        self.told = issue;
        if issue.is_none() {
            self.goggles.taken_away();
        }
        Some(Command::NightVision(issue))
    }

    /// The mission's men at these places wear goggles, as the story says, and those at `up` have them pushed up.
    pub(super) fn wear(&mut self, men: Places, up: Places) {
        self.goggles.wear(men, up);
    }

    /// The game of the player at `place` says where his goggles are.
    pub(super) fn hears(&mut self, place: usize, down: bool) {
        if let Some(place) = u8::try_from(place).ok().and_then(Place::new) {
            self.goggles.hears(self.told.is_some(), place, down);
        }
    }

    /// What the games are to be commanded of who has them down, at the match's `time`, with those in the match that
    /// `is_in` says.
    pub(super) fn shows(&mut self, is_in: impl Fn(usize) -> bool, time: u32) -> Option<Command> {
        self.goggles.keeps(|place| is_in(usize::from(place.get())));
        self.goggles.command(time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIVEN: Goggled = Goggled::Given { put_on: true };

    fn down(places: &[u8]) -> Option<Command> {
        Some(Command::GogglesDown(places.iter().filter_map(|&place| Place::new(place)).collect()))
    }

    #[test]
    fn each_word_is_said_once_and_again_after_a_restart_that_took_it() {
        let mut told = ToldNightVision::default();
        let command = Some(Command::NightVision(Some(Issue { put_on: true })));
        assert_eq!(told.says(Goggled::Taken), None);
        assert_eq!(told.says(GIVEN), command);
        assert_eq!(told.says(GIVEN), None);
        told.seen(1);
        assert_eq!(told.says(GIVEN), command, "the restart had taken it from the games");
        assert_eq!(told.says(Goggled::Taken), Some(Command::NightVision(None)));
        told.seen(2);
        assert_eq!(told.says(Goggled::Taken), None);
    }

    #[test]
    fn a_man_who_has_his_own_is_told_with_no_squads_night_vision_and_again_when_that_is_taken() {
        let mut told = ToldNightVision::default();
        let everybody = |_| true;
        told.says(Goggled::Taken);
        told.wear(Place::new(5).into_iter().collect::<Places>(), Places::NONE);
        assert_eq!(told.shows(everybody, 0), down(&[5]));
        told.says(GIVEN);
        told.hears(0, true);
        assert_eq!(told.shows(everybody, 1_000), down(&[0, 5]));
        // the world clears every bit as the squad's is taken away
        told.says(Goggled::Taken);
        assert_eq!(told.shows(everybody, 2_000), down(&[5]));
        // night vision that was never given takes nothing with it, look after look
        told.says(Goggled::Taken);
        assert_eq!(told.shows(everybody, 3_000), None);
    }

    #[test]
    fn who_has_them_down_is_told_and_leaves_with_him_the_night_vision_or_the_run() {
        let mut told = ToldNightVision::default();
        let everybody = |_| true;
        told.hears(0, true);
        assert_eq!(told.shows(everybody, 0), None, "none were given");
        told.says(GIVEN);
        told.hears(0, true);
        told.hears(1, true);
        assert_eq!(told.shows(everybody, 1_000), down(&[0, 1]));
        assert_eq!(told.shows(|index| index != 1, 2_000), down(&[0]));
        told.says(Goggled::Taken);
        assert_eq!(told.shows(everybody, 3_000), None, "the games took them off every eye with the night vision");
        told.says(GIVEN);
        told.hears(0, true);
        assert_eq!(told.shows(everybody, 4_000), down(&[0]));
        told.seen(1);
        told.says(GIVEN);
        assert_eq!(told.shows(everybody, 5_000), None, "a restart leaves nobody's down until his game says so");
    }
}
